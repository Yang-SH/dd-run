//! M4 P4 内置扩展（`dd-ext-*`）的全链路往返测试（支撑 m4-record.md P4 / A10）。
//!
//! 与 `roundtrip.rs` 同构：不持有协议消息副本，全部由 `dd-host` 与 4 个有独立 exe 的内置
//! 扩展在运行时按 [`docs/protocol.md`](../../docs/protocol.md) 产生。
//!
//! 覆盖点（P4 决策「扩展侧先行」+ Task #4）：
//! 1. **握手**：`initialize` 返回的 `ProviderInfo`（id / display_name / frozen）
//!    与 [`dd_host::builtin::BUILTINS`] 注册表一致（防注册表与扩展自述漂移）；
//! 2. **顶层命令**：`top_level_commands` 每扩展可取回（非空）；
//! 3. **兜底契约**（§6.2）：calc / websearch / shell 的 `fallback_commands` 非空
//!    且模板含 `{query}`；apps / windows 无兜底 → 空列表；
//! 4. **invoke 关键链路**：
//!    - calc：表达式求值 → `ShowToast("= 2")` + `host/set_clipboard` 被记录；
//!    - websearch：fallback query → `Dismiss` + `host/open_url` URL 正确（编码）；
//!    - apps / shell：**不 invoke**（会真启动应用 / 真执行命令，属 A10 真机核对项）。
//!
//! 运行前置：正常 `cargo test --workspace` 会先构建 4 个启用扩展的独立 exe。
//! 产物缺失时跳过而非失败；停用扩展不进入本往返测试。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use dd_host::builtin::BUILTINS;
use dd_host::manifest::{from_builtin, LoadedExtension};
use dd_host::process::{ExtensionProcess, ProtocolError, ProtocolErrorKind};
use dd_protocol::messages::{InvokeContext, InvokeParams};
use dd_protocol::model::{CommandRef, CommandResult, Sender};

/// 本文件内 spawn 的串行闸门。
///
/// 5 条用例各自 spawn 4 个内置扩展；`cargo test` 默认按核数并行本文件内的用例，
/// 峰值约 20 个并发子进程（`apps` 每次请求都要枚举开始菜单 + PATH）。协议 §10 的
/// 请求窗口（3 s）与 §6.6 的退出窗口都是**冻结常量**，无法为测试放宽，于是并行度
/// 本身会把它们压穿：本机实测并行连跑 8 轮有 6 轮因 `Timeout` / `CloseError::ForceKilled`
/// 失败，`--test-threads=1` 后 5/5 全绿，耗时只从约 3.5 s 涨到约 4.8 s。
///
/// 因此只在**本文件内**串行化，不改仓库级测试并行度：
/// 闸门在每条用例开头取、用例结束释放；互斥量中毒时取回内层值，避免一条用例
/// panic 后连带其余用例全部失败（那会把真实回归藏进噪音里）。
static SPAWN_GATE: Mutex<()> = Mutex::new(());

/// 首次 spawn 的预热只做一次。
///
/// 刚构建出的 exe 首扫（Defender / AMSI）与前几次页缓存缺失，会让 §6.6 的
/// 关闭窗口（应答 1 s + 退出 1 s，`process.rs` 冻结常量）以及 §10 的 3 s 请求窗口
/// 在**第一轮**就贴边——本机整包连跑实测失败全部落在每个 exe 的首次 spawn 上。
/// 预热一轮 spawn + close（结果忽略）后，断言跑在已热路径上，窗口仍按原值校验。
static WARM_UP: std::sync::Once = std::sync::Once::new();

fn spawn_gate() -> MutexGuard<'static, ()> {
    let gate = SPAWN_GATE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    WARM_UP.call_once(|| {
        let exe_dir = builtin_exe_dir();
        if all_builtins_present(&exe_dir) {
            for spec in executable_builtins() {
                let _ = spawn_builtin(&exe_dir, spec).close();
            }
        }
    });
    gate
}

/// 定位内置扩展可执行文件所在目录（与 `roundtrip.rs::sample_exe` 同款逻辑：
/// 集成测试二进制在 `target/debug/deps/`，产物在上一级 `target/debug/`）。
fn builtin_exe_dir() -> PathBuf {
    let mut dir = std::env::current_exe().expect("当前测试二进制路径");
    dir.pop();
    if dir.file_name().and_then(|s| s.to_str()) == Some("deps") {
        dir.pop();
    }
    dir
}

/// 有独立 exe 的已启用内置扩展（Windows 窗口切换器仅 in-process，无 bin）。
fn executable_builtins() -> impl Iterator<Item = &'static dd_host::builtin::BuiltinSpec> {
    BUILTINS.iter().filter(|spec| spec.exe != "dd-ext-windows")
}

/// 4 个独立 exe 是否全部已构建；未全部构建时跳过，避免干净 target 下误报。
fn all_builtins_present(exe_dir: &Path) -> bool {
    executable_builtins().all(|spec| {
        let name = if cfg!(windows) {
            format!("{}.exe", spec.exe)
        } else {
            spec.exe.to_string()
        };
        exe_dir.join(name).is_file()
    })
}

/// 按注册表构造某个内置扩展的 [`LoadedExtension`]（指向真实 exe）。
///
/// 注入 `DDRUN_LANG=en_us`：注册表名（`spec.name`）是英文常量，而扩展自述
/// `display_name` 经 dd-ext i18n `tr()` 随语言本地化（M6 批次 D；缺失 env 时
/// 无条件回落 zh_cn）。固定 en_us 使握手自述名与注册表可精确比较——否则
/// `builtin_initialize_matches_registry` 在任何环境都必然失配（真机中文运行时
/// 由 GUI 注入设置语言，显示本地化名，属预期行为，与本测试的注册表一致性
/// 检查语义不同）。
fn load_builtin(exe_dir: &Path, spec: &dd_host::builtin::BuiltinSpec) -> LoadedExtension {
    let exe = if cfg!(windows) {
        format!("{}.exe", spec.exe)
    } else {
        spec.exe.to_string()
    };
    let command = exe_dir.join(exe);
    assert!(
        command.is_file(),
        "找不到内置扩展：{}（请先执行 `cargo build`）",
        command.display()
    );
    let mut ext = from_builtin(
        command,
        spec.id,
        spec.name,
        spec.host_frozen(), // 与 ensure_builtins 同口径（宿主缓存策略）
        spec.capabilities,
        env!("CARGO_PKG_VERSION"),
    );
    ext.manifest
        .entry
        .env
        .insert("DDRUN_LANG".to_string(), "en_us".to_string());
    ext
}

/// helper：spawn + 握手一个内置扩展。
fn spawn_builtin(exe_dir: &Path, spec: &dd_host::builtin::BuiltinSpec) -> ExtensionProcess {
    let ext = load_builtin(exe_dir, spec);
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 内置扩展");
    process.initialize("1.0", "0.1.0").expect("握手成功");
    process
}

/// 在内置扩展上执行一次 RPC，**仅对 `Timeout` 做有界重试**（3 次）。
///
/// 主因已由 [`SPAWN_GATE`] 消除（本文件内不再自相争抢 3 s 窗口）；这里兜的是**外部负载**：
/// 用户桌面本身繁忙或 CI runner 高载时，单个扩展仍可能压在 §10 冻结的
/// `TIMEOUT_TOP_LEVEL_COMMANDS`（3 s）边界上。按
/// `roundtrip.rs::stdout_eof_is_reported_as_process_exited` 的「CI #58」先例重试：
/// 超时后旧进程可能残留 in-flight 响应，直接丢弃并重新 spawn，比复用更干净。
///
/// 只兜「偶发抖动」：若某扩展**稳定**超过 3 s，三次仍会失败并暴露真实问题。
fn with_retry_on_timeout<T>(
    spec: &dd_host::builtin::BuiltinSpec,
    exe_dir: &Path,
    what: &str,
    call: impl Fn(&mut ExtensionProcess) -> Result<T, ProtocolError>,
) -> T {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut process = spawn_builtin(exe_dir, spec);
        match call(&mut process) {
            Ok(value) => {
                process.close().expect("优雅关闭");
                return value;
            }
            Err(err) if err.kind() == ProtocolErrorKind::Timeout && attempt < 3 => {
                eprintln!(
                    "{} 第 {attempt} 次 {what} 超时（{err}）——高载抖动，重试",
                    spec.id
                );
                let _ = process.close();
            }
            Err(err) => panic!("{} {what} 失败：{err}", spec.id),
        }
    }
}

/// ① 注册表与握手一致性：4 个有独立 exe 的内置扩展全部能 spawn + 握手，且 `ProviderInfo`
/// 与 [`BUILTINS`] **扩展自述侧**逐字段一致（id / display_name / frozen /
/// has_fallback / capabilities——宿主落桩策略 `host_frozen` 是宿主侧编排，
/// 见 dd-host builtin.rs 单测，不在此断言）。
#[test]
fn builtin_initialize_matches_registry() {
    let _gate = spawn_gate();
    let exe_dir = builtin_exe_dir();
    if !all_builtins_present(&exe_dir) {
        eprintln!(
            "SKIP: 内置扩展未全部构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    }

    for spec in executable_builtins() {
        // 每次 spawn + 握手并读回 ProviderInfo
        let ext = load_builtin(&exe_dir, spec);
        let mut p2 = ExtensionProcess::spawn(&ext).expect("spawn");
        let init = p2.initialize("1.0", "0.1.0").expect("握手");
        assert_eq!(init.provider.id, spec.id, "provider.id 与注册表一致");
        assert_eq!(init.provider.display_name, spec.name);
        // 扩展自述 frozen / has_fallback（与 dd-ext 各 bin spec() 一致）
        assert_eq!(
            init.provider.frozen, spec.frozen,
            "provider.frozen 为扩展自述（与 spec() 对齐）"
        );
        assert_eq!(
            init.provider.has_fallback, spec.has_fallback,
            "provider.has_fallback 与注册表一致"
        );
        assert_eq!(
            init.capabilities,
            spec.capabilities.to_vec(),
            "capabilities 与注册表一致（能力前置白名单）"
        );
        p2.close().expect("优雅关闭");
    }
}

/// ② 顶层命令：每扩展可取回且**非空**（apps 在测试机枚举开始菜单 + PATH，
/// 与 `dd-ext-apps` 自身单测同环境，可断言非空）。
#[test]
fn builtin_top_level_commands_non_empty() {
    let _gate = spawn_gate();
    let exe_dir = builtin_exe_dir();
    if !all_builtins_present(&exe_dir) {
        eprintln!(
            "SKIP: 内置扩展未全部构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    }
    for spec in executable_builtins() {
        let cmds = with_retry_on_timeout(spec, &exe_dir, "top_level_commands", |p| {
            p.top_level_commands()
        });
        assert!(
            !cmds.is_empty(),
            "{} 顶层命令不应为空（id={}）",
            spec.id,
            spec.name
        );
        // 顶层的 command 引用必须是 Invoke 或 Page（可执行/可导航）
        for cmd in &cmds {
            assert!(
                matches!(cmd.command, CommandRef::Invoke | CommandRef::Page { .. }),
                "{} 顶层命令 command 应为 Invoke/Page：{:?}",
                spec.id,
                cmd.command
            );
        }
    }
}

/// ③ 兜底契约（§6.2）：有兜底的 3 个扩展 → 模板非空含 `{query}`；
/// 无兜底的 apps → 空列表（宿主据此判定"无兜底能力"）。
#[test]
fn builtin_fallback_commands_contract() {
    let _gate = spawn_gate();
    let exe_dir = builtin_exe_dir();
    if !all_builtins_present(&exe_dir) {
        eprintln!(
            "SKIP: 内置扩展未全部构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    }
    let expects_fallback = ["com.ddrun.calc", "com.ddrun.websearch", "com.ddrun.shell"];
    let no_fallback = ["com.ddrun.apps"];

    for spec in executable_builtins() {
        let templates = with_retry_on_timeout(spec, &exe_dir, "fallback_commands", |p| {
            p.fallback_commands()
        });
        if expects_fallback.contains(&spec.id) {
            assert!(
                !templates.is_empty(),
                "{} 应有兜底模板（has_fallback=true）",
                spec.id
            );
            for t in &templates {
                assert!(
                    t.title.contains("{query}"),
                    "{} 兜底模板 title 必须含 {{query}}：{:?}",
                    spec.id,
                    t.title
                );
                assert!(
                    matches!(t.command, CommandRef::Invoke),
                    "{} 兜底模板必须是 Invoke：{:?}",
                    spec.id,
                    t.command
                );
            }
            // 2026-12-14：机读标签（协议 §6.2）——宿主据此按查询形态过滤兜底项。
            // 走真实扩展进程序列化，防止「宿主认的标签」与「扩展写的标签」漂移。
            let expected_tag = match spec.id {
                "com.ddrun.calc" => Some("fallback:expr"),
                "com.ddrun.shell" => Some("fallback:cmd"),
                _ => None, // websearch 等恒展示，不带过滤标签
            };
            if let Some(tag) = expected_tag {
                assert!(
                    templates.iter().all(|t| t
                        .tags
                        .as_ref()
                        .is_some_and(|tags| tags.iter().any(|x| x == tag))),
                    "{} 兜底模板应声明机读标签 {tag}（否则宿主无法按查询形态过滤）",
                    spec.id
                );
            }
        } else {
            assert!(no_fallback.contains(&spec.id), "未知扩展 id：{}", spec.id);
            assert!(
                templates.is_empty(),
                "{} 无兜底（has_fallback=false）→ 空列表，实际 {} 条",
                spec.id,
                templates.len()
            );
        }
    }
}

/// ④ calc：fallback invoke（query 求值）→ `ShowToast("= 2")` +
/// `host/set_clipboard` 请求被宿主应答并记录（text="= 2"，M4 P2 记录语义）。
#[test]
fn builtin_calc_invoke_evaluates_and_requests_clipboard() {
    let _gate = spawn_gate();
    let exe_dir = builtin_exe_dir();
    if !all_builtins_present(&exe_dir) {
        eprintln!(
            "SKIP: 内置扩展未全部构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    }
    let spec = &BUILTINS[1]; // com.ddrun.calc
    let mut process = spawn_builtin(&exe_dir, spec);

    let params = InvokeParams {
        id: "calc.eval.query".to_string(),
        sender: Sender::TopLevel,
        context: Some(InvokeContext {
            query: Some("1+1".to_string()),
            selected_item_id: None,
            form_data: None,
            confirmed: None,
        }),
    };
    let result = process.invoke(&params).expect("invoke 成功");
    assert_eq!(
        result,
        CommandResult::ShowToast {
            message: "= 2".to_string(),
            duration_ms: Some(3_000),
        },
        "1+1 应计算为 = 2"
    );

    // host/set_clipboard：invoke 响应后扩展异步发请求，轮询应答 + drain 取走
    let mut requests = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        let _ = process.poll_notifications();
        requests = process.drain_host_requests();
        if !requests.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        requests.iter().any(|m| {
            m.method.as_deref() == Some("host/set_clipboard")
                && m.params
                    .as_ref()
                    .and_then(|p| p.get("text"))
                    .and_then(|v| v.as_str())
                    == Some("= 2")
        }),
        "应记录 host/set_clipboard(text=\"= 2\")：{requests:?}"
    );

    // 求值错误：ShowToast 报错且无副作用
    let bad = InvokeParams {
        id: "calc.eval.query".to_string(),
        sender: Sender::TopLevel,
        context: Some(InvokeContext {
            query: Some("1/0".to_string()),
            selected_item_id: None,
            form_data: None,
            confirmed: None,
        }),
    };
    let result = process.invoke(&bad).expect("invoke 成功");
    assert!(
        matches!(result, CommandResult::ShowToast { ref message, .. } if message.contains("除以 0")),
        "1/0 应报错"
    );

    process.close().expect("优雅关闭");
}

/// ⑤ websearch：fallback query → `Dismiss` + `host/open_url`（q 参数 RFC 3986 编码）。
#[test]
fn builtin_websearch_fallback_invoke_builds_encoded_url() {
    let _gate = spawn_gate();
    let exe_dir = builtin_exe_dir();
    if !all_builtins_present(&exe_dir) {
        eprintln!(
            "SKIP: 内置扩展未全部构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    }
    let spec = &BUILTINS[2]; // com.ddrun.websearch
    let mut process = spawn_builtin(&exe_dir, spec);

    let params = InvokeParams {
        id: "websearch.google.query".to_string(),
        sender: Sender::TopLevel,
        context: Some(InvokeContext {
            query: Some("rust command palette".to_string()),
            selected_item_id: None,
            form_data: None,
            confirmed: None,
        }),
    };
    let result = process.invoke(&params).expect("invoke 成功");
    assert_eq!(result, CommandResult::Dismiss, "有 query 搜索后关闭面板");

    let mut requests = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        let _ = process.poll_notifications();
        requests = process.drain_host_requests();
        if !requests.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        requests.iter().any(|m| {
            m.method.as_deref() == Some("host/open_url")
                && m.params
                    .as_ref()
                    .and_then(|p| p.get("url"))
                    .and_then(|v| v.as_str())
                    == Some("https://www.google.com/search?q=rust%20command%20palette")
        }),
        "应记录 host/open_url（编码后的 URL）：{requests:?}"
    );

    process.close().expect("优雅关闭");
}
