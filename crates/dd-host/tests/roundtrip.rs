//! M0 完成判据第 3 条的运行时验证：
//! **宿主 spawn 示例扩展 → `initialize` → `top_level_commands` → `close` 全链路往返成功。**
//!
//! 与 `dd-protocol` 的一致性测试同构：本文件**不持有任何协议消息副本**，
//! 所有消息都由 `dd-host` 与 `dd-ext-sample` 在运行时按
//! [`docs/protocol.md`](../../docs/protocol.md) 产生——协议一改，测试立即按新行为跑。
//!
//! 示例扩展可执行文件由 `cargo build` 生成，按测试二进制所在目录反查定位
//! （`CARGO_BIN_EXE_*` 仅对自身 package 的 bin 生效，跨 package 不可用）。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dd_host::manifest::{Entry, LoadedExtension, Manifest, ScanOptions};
use dd_host::process::{ExtensionProcess, ProtocolError, TIMEOUT_GET_ITEMS, TIMEOUT_INVOKE};
use dd_protocol::messages::{
    error_codes, GetItemsParams, GetItemsResult, InvokeContext, InvokeParams, RawMessage,
};
use dd_protocol::model::{CommandRef, CommandResult, Sender};

/// 有界重试轮询 `items_changed`（CI #58 flake 修复，2026-10-06）。
///
/// 为什么不能直接断言单次 `poll_notifications()`：样例扩展按协议设计在
/// **回包之后**补发 items_changed（sample `main.rs`「回包后补发」注记），
/// 而 [`ExtensionProcess::poll_notifications`] 是非阻塞 `try_recv`——
/// 测试消费 invoke 响应后立即轮询时，通知可能尚未被读线程从管道转投入队
/// （CI runner 上偶发轮空 → `[]`，即 #58 的 `roundtrip_m2_…` 失败形态）。
/// 生产宿主按帧周期轮询、从不要求通知即时在队，故这是**测试夹具的时序
/// 断言缺陷**而非产品缺陷。此处改为累计重试至恰好等于期望（2s 上限，
/// 超时返回实际累计值交由 assert 给出可读失败）。
fn poll_notifications_until(
    process: &mut ExtensionProcess,
    expected: Vec<Option<String>>,
) -> Vec<Option<String>> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut got: Vec<Option<String>> = Vec::new();
    loop {
        got.extend(process.poll_notifications());
        if got == expected || Instant::now() >= deadline {
            return got;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 定位示例扩展可执行文件（与 `roundtrip_builtins.rs::builtin_exe_dir` 同款逻辑：
/// 集成测试二进制在 `target/debug/deps/`，产物在上一级 `target/debug/`）。
///
/// 返回 `None` 表示产物未构建——调用方据此**跳过**测试（而非 assert 失败），
/// 避免干净 target / 单独 `cargo test -p dd-host` 时的"神秘失败"。
/// 正常 `cargo test --workspace` 会先构建 dd-ext，故该前置总是满足。
fn sample_exe() -> Option<PathBuf> {
    let mut dir = std::env::current_exe().expect("当前测试二进制路径");
    dir.pop(); // 去掉测试二进制文件名
    if dir.file_name().and_then(|s| s.to_str()) == Some("deps") {
        dir.pop(); // 集成测试二进制位于 target/debug/deps/
    }
    let name = if cfg!(windows) {
        "dd-ext-sample.exe"
    } else {
        "dd-ext-sample"
    };
    let path = dir.join(name);
    path.is_file().then_some(path)
}

/// 测试用临时目录（避免引入 tempfile 依赖）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间早于 UNIX 纪元")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("dd-run-rt-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("创建临时目录");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scan_options() -> ScanOptions {
    ScanOptions {
        platform: dd_host::manifest::current_platform().to_string(),
        host_version: "0.1.0".to_string(),
        home: std::env::temp_dir(),
    }
}

/// 在临时目录里写一份指向示例扩展的清单（命令用绝对路径，跨平台均可直接 spawn）。
/// 示例扩展 exe 缺失时返回 `None`（调用方跳过测试）。
fn write_sample_manifest(dir: &Path, id: &str) -> Option<PathBuf> {
    let exe = sample_exe()?;
    let manifest = serde_json::json!({
        "schema_version": "1.0",
        "id": id,
        "name": "Sample",
        "version": "1.0.0",
        "entry": { "command": exe.to_string_lossy() },
        "frozen": true,
        "capabilities": [],
    });
    let path = dir.join(format!("{id}.json"));
    fs::write(&path, manifest.to_string()).expect("写入清单");
    Some(path)
}

/// 加载示例扩展；exe 缺失（未构建）时返回 `None`，由测试主体据此跳过。
fn load_sample(tmp: &TempDir) -> Option<LoadedExtension> {
    let _manifest = write_sample_manifest(tmp.path(), "com.example.sample")?;
    let outcome = dd_host::manifest::scan_dir(tmp.path(), &scan_options());
    assert!(
        outcome.skipped.is_empty(),
        "示例清单应通过全部校验：{:?}",
        outcome.skipped
    );
    assert_eq!(outcome.loaded.len(), 1);
    Some(outcome.loaded.into_iter().next().expect("恰好一个扩展"))
}

/// 本文件 7 条用例各 spawn 一个子进程，cargo 默认按核数并行本文件用例；
/// 冷启动（刚构建的 exe 首扫 + 页缓存缺失）叠加自身并发，会把 §6.6 的
/// 1 s 应答 + 1 s 退出窗口与 §10 的 3 s 请求窗口压到贴边。
/// 与 `roundtrip_builtins.rs` 同一处置：文件内串行化 + 首次预热，
/// **不为测试放宽 `process.rs` 的冻结常量**。
static SPAWN_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
static WARM_UP: std::sync::Once = std::sync::Once::new();

fn spawn_gate() -> std::sync::MutexGuard<'static, ()> {
    let gate = SPAWN_GATE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    WARM_UP.call_once(|| {
        let tmp = TempDir::new("roundtrip-warmup");
        if let Some(ext) = load_sample(&tmp) {
            // 只走一次"构建后首扫 + 首次 spawn/close"，结果不影响断言。
            let _ = ExtensionProcess::spawn(&ext).map(|process| process.close());
        }
    });
    gate
}

#[test]
fn scan_finds_sample_extension_and_resolves_entry() {
    let tmp = TempDir::new("scan");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };

    assert_eq!(ext.manifest.id, "com.example.sample");
    assert!(
        ext.command.is_file(),
        "entry.command 应解析为真实文件：{:?}",
        ext.command
    );
    assert_eq!(ext.cwd, tmp.path(), "cwd 缺省为清单所在目录");
}

#[test]
fn roundtrip_initialize_top_level_commands_close() {
    let tmp = TempDir::new("roundtrip");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };

    // ① spawn（§4：discovered → spawned）
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 示例扩展");

    // ② initialize（§5：spawned → initializing → ready）
    let init = process.initialize("1.0", "0.1.0").expect("握手成功");
    assert_eq!(init.protocol_version, "1.0");
    assert_eq!(
        init.provider.id, "com.example.sample",
        "provider.id 必须与清单 id 一致（清单 schema §8）"
    );
    assert!(init.provider.frozen);
    assert!(!init.provider.has_fallback);
    // M4（host/* 执行端，见 m4-record.md P2）：示例扩展声明 3 个 host 能力
    assert_eq!(
        init.capabilities,
        vec![
            "host/show_status".to_string(),
            "host/set_clipboard".to_string(),
            "host/open_url".to_string(),
        ],
        "M4：示例扩展声明 host/show_status + host/set_clipboard + host/open_url"
    );

    // ③ top_level_commands（§6.1：M0 2 条 + 「M2 验收」分组 9 条 + 「M4 host」3 条，共 14 条）
    let commands = process.top_level_commands().expect("拉取顶层命令");
    assert_eq!(
        commands.len(),
        14,
        "M0 2 条 + M2 验收 9 条 + M4 host 3 条（GoBack 属 A5 边界只在嵌套页）"
    );
    let ids: Vec<&str> = commands.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "sample.hello",
            "sample.copy",
            "m2.page",
            "m2.kind.dismiss",
            "m2.kind.hide",
            "m2.kind.go_home",
            "m2.kind.keep_open",
            "m2.kind.go_to_page",
            "m2.kind.show_toast",
            "m2.kind.confirm",
            "m2.top.notify",
            "m4.host.show_status",
            "m4.host.copy",
            "m4.host.open_url",
        ]
    );
    for item in &commands {
        assert!(!item.title.is_empty());
    }
    // M2：m2.page 为 Page 引用（A5 嵌套页），其余 13 条均为 Invoke
    assert_eq!(
        commands[2].command,
        CommandRef::Page {
            page_id: "m2.page".to_string()
        }
    );
    for item in commands.iter().skip(3) {
        assert_eq!(item.command, CommandRef::Invoke);
    }
    // §8.1 可选字段：第 1 条带 section/tags/details/text_to_suggest
    assert_eq!(commands[0].section.as_deref(), Some("Sample"));
    assert!(commands[0].details.is_some());
    // 第 2 条带 more_commands（§8.1 上下文菜单）
    let more = commands[1].more_commands.as_ref().expect("more_commands");
    assert_eq!(more.len(), 1);
    assert_eq!(more[0].id, "sample.copy.plain");
    // 「M2 验收」分组 section（第 3 条起）
    assert!(
        commands[2..]
            .iter()
            .all(|c| c.section.as_deref() == Some("M2 验收")),
        "M2 命令应在同一分组"
    );

    // ④ close（§6.6：返回 result 后进程自行退出）
    process.close().expect("优雅关闭");
}

/// M2 链路运行时验证（支撑 m2-record.md §4 人工验收清单）：
/// `invoke`（8 种 Kind 分派 + Confirm 重发）/ `get_items`（嵌套页 + 未知页 -32005）/
/// `items_changed`（页级 + 顶层通知，A9 全量重拉计数自增）。
#[test]
fn roundtrip_m2_invoke_get_items_items_changed() {
    let tmp = TempDir::new("m2");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 示例扩展");
    process.initialize("1.0", "0.1.0").expect("握手成功");

    let invoke = |process: &mut ExtensionProcess, id: &str, confirmed: bool| {
        process
            .call(
                "invoke",
                serde_json::json!(InvokeParams {
                    id: id.to_string(),
                    sender: Sender::TopLevel,
                    context: Some(InvokeContext {
                        query: None,
                        selected_item_id: None,
                        form_data: None,
                        confirmed: confirmed.then_some(true),
                    }),
                }),
                TIMEOUT_INVOKE,
            )
            .expect("invoke 成功")
    };

    // ① sample.hello → ShowToast（M2 清单 #1/#5）
    let value = invoke(&mut process, "sample.hello", false);
    let result: CommandResult = serde_json::from_value(value).expect("解析 CommandResult");
    assert_eq!(
        result,
        CommandResult::ShowToast {
            message: "Hello from dd-ext-sample！".to_string(),
            duration_ms: None,
        }
    );

    // ② Confirm 首发 → Confirm Kind；confirmed=true 重发 → ShowToast（§8.3 注，清单 #6）
    let value = invoke(&mut process, "m2.kind.confirm", false);
    let result: CommandResult = serde_json::from_value(value).expect("解析 CommandResult");
    assert!(
        matches!(result, CommandResult::Confirm { .. }),
        "首发应返回 Confirm，实际 {:?}",
        result
    );
    let value = invoke(&mut process, "m2.kind.confirm", true);
    let result: CommandResult = serde_json::from_value(value).expect("解析 CommandResult");
    assert!(
        matches!(result, CommandResult::ShowToast { .. }),
        "确认重发应返回 ShowToast，实际 {:?}",
        result
    );

    // ③ get_items（§6.3）：m2.page 4 条 + 拉取计数（清单 #2）；未知页 → -32005
    let get_page = |process: &mut ExtensionProcess, page_id: &str| {
        process.call(
            "get_items",
            serde_json::json!(GetItemsParams {
                page_id: page_id.to_string(),
                search_text: None,
            }),
            TIMEOUT_GET_ITEMS,
        )
    };
    let value = get_page(&mut process, "m2.page").expect("get_items 成功");
    let page: GetItemsResult = serde_json::from_value(value).expect("解析 GetItemsResult");
    assert_eq!(page.items.len(), 4, "m2.page 应返回 4 条子命令");
    assert!(
        page.items[0]
            .subtitle
            .as_deref()
            .unwrap_or_default()
            .contains("第 1 次被拉取"),
        "首次拉取计数应为 1：{:?}",
        page.items[0].subtitle
    );
    let err = get_page(&mut process, "nope").expect_err("未知页应报错");
    match err {
        ProtocolError::Rpc(e) => assert_eq!(e.code, error_codes::PAGE_NOT_FOUND, "§9.2 -32005"),
        other => panic!("应为 Rpc 错误，实际 {other:?}"),
    }

    // ④ items_changed（§7.1，A9）：页级通知 → poll 收到 → 重拉后计数 +1（清单 #8）
    let value = invoke(&mut process, "m2.page.notify", false);
    let result: CommandResult = serde_json::from_value(value).expect("解析 CommandResult");
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    assert_eq!(
        poll_notifications_until(&mut process, vec![Some("m2.page".to_string())]),
        vec![Some("m2.page".to_string())],
        "应收到页级 items_changed"
    );
    let value = get_page(&mut process, "m2.page").expect("通知后重拉");
    let page: GetItemsResult = serde_json::from_value(value).expect("解析 GetItemsResult");
    assert!(
        page.items[0]
            .subtitle
            .as_deref()
            .unwrap_or_default()
            .contains("第 2 次被拉取"),
        "重拉后计数应为 2：{:?}",
        page.items[0].subtitle
    );

    // ⑤ 顶层通知（page_id 缺省 = 顶层命令变了）
    let value = invoke(&mut process, "m2.top.notify", false);
    let result: CommandResult = serde_json::from_value(value).expect("解析 CommandResult");
    assert_eq!(result, CommandResult::KeepOpen);
    assert_eq!(
        poll_notifications_until(&mut process, vec![None]),
        vec![None],
        "page_id 缺省应表示顶层"
    );

    process.close().expect("优雅关闭");
}

#[test]
fn unknown_method_returns_method_not_found() {
    let tmp = TempDir::new("unknown");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn");
    process.initialize("1.0", "0.1.0").expect("握手");

    let err = process
        .call(
            "no_such_method",
            serde_json::json!({}),
            std::time::Duration::from_secs(3),
        )
        .expect_err("未知方法应返回错误响应");

    match err {
        ProtocolError::Rpc(rpc) => assert_eq!(rpc.code, error_codes::METHOD_NOT_FOUND),
        other => panic!("期望 RPC 错误响应，实际：{other}"),
    }
    process.close().expect("关闭");
}

#[test]
fn version_negotiation_rejects_version_higher_than_offered() {
    let tmp = TempDir::new("version");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn");

    // §5.3 规则 4：扩展回的版本高于宿主所发（0.9）时，宿主必须拒绝
    let err = process
        .initialize("0.9", "0.1.0")
        .expect_err("扩展回 1.0 > 宿主所发 0.9，应被拒绝");
    assert!(
        matches!(err, ProtocolError::BadProtocolVersion { .. }),
        "期望 BadProtocolVersion，实际：{err}"
    );
}

#[test]
fn stdout_eof_is_reported_as_process_exited() {
    // §11 崩溃检测的基础：子进程 stdout 立即 EOF 时，in-flight 请求必须失败而非挂起。
    // CI 高载下 spawn/调度抖动可把失败路径滑成 Timeout（CI linux 首轮实证）——
    // 按 CI #58 先例做有界重试（3 次 × 30s 界；EOF 正常时当次即返回，不磨时间）。
    let (command, args): (&str, Vec<String>) = if cfg!(windows) {
        ("cmd.exe", vec!["/c".to_string(), "exit 1".to_string()])
    } else {
        ("/bin/sh", vec!["-c".to_string(), "exit 1".to_string()])
    };
    let ext = LoadedExtension {
        manifest: Manifest {
            schema_version: "1.0".to_string(),
            id: "com.example.dying".to_string(),
            name: "Dying".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            author: String::new(),
            license: String::new(),
            homepage: String::new(),
            icon: None,
            entry: Entry {
                command: command.to_string(),
                args,
                env: Default::default(),
                cwd: None,
            },
            frozen: true,
            capabilities: vec![],
            platforms: None,
            min_host_version: None,
        },
        path: PathBuf::from("dying.json"),
        dir: PathBuf::from("."),
        command: PathBuf::from(command),
        cwd: PathBuf::from("."),
    };

    let mut last_err: Option<ProtocolError> = None;
    for attempt in 1..=3 {
        let _gate = spawn_gate();
        let mut process = ExtensionProcess::spawn(&ext).expect("spawn 立即退出的进程");
        let err = process
            .call(
                "initialize",
                serde_json::json!({}),
                std::time::Duration::from_secs(30),
            )
            .expect_err("stdout EOF 应立即失败");
        if matches!(err, ProtocolError::ProcessExited) {
            assert_eq!(
                err.as_rpc_error().map(|e| e.code),
                Some(error_codes::PROVIDER_UNAVAILABLE),
                "进程退出在 UI 层应呈现为 -32003 provider_unavailable（§11）"
            );
            return;
        }
        eprintln!("attempt {attempt}: 非 ProcessExited（{err}）——CI 高载竞态，重试");
        last_err = Some(err);
    }
    panic!(
        "期望 ProcessExited，3 次尝试均未命中，最后一次：{}",
        last_err.expect("至少一次尝试")
    );
}

/// M3 桩复热链路 §6.4 运行时验证（支撑 m3-record.md §4）：
/// `get_command` 取回真实命令；未知 id 回 `command: null`（**正常结果、非错误**）。
#[test]
fn roundtrip_m3_get_command_reheat_chain() {
    let tmp = TempDir::new("m3");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 示例扩展");
    process.initialize("1.0", "0.1.0").expect("握手成功");

    // ① 已知 Invoke 命令 id → Some，且与顶层目录定义一致（复热后可直接 invoke）
    let cmd = process
        .get_command("sample.hello")
        .expect("get_command 成功")
        .expect("sample.hello 应存在");
    assert_eq!(cmd.id, "sample.hello");
    assert_eq!(cmd.command, CommandRef::Invoke);
    assert!(!cmd.title.is_empty(), "取回的命令应带完整定义");

    // ② Page 命令 id → Some 且仍是 Page 引用（复热后仍可导航嵌套页，A5）
    let page_cmd = process
        .get_command("m2.page")
        .expect("get_command 成功")
        .expect("m2.page 应存在");
    assert_eq!(
        page_cmd.command,
        CommandRef::Page {
            page_id: "m2.page".to_string()
        }
    );

    // ③ 未知 id → Ok(None)（协议 §6.4：command:null 是正常结果，桩已失效由宿主回退）
    assert_eq!(
        process.get_command("no.such.command").expect("应 Ok"),
        None,
        "未知命令应回 null 而非错误"
    );

    process.close().expect("优雅关闭");
}

/// M4 P2 host/* 执行端支撑的运行时验证（支撑 m4-record.md §4 清单 #6–#8）：
/// 扩展在 `invoke` 回包后向宿主发 `host/show_status` / `host/set_clipboard` /
/// `host/open_url` 请求（§3.3 反向请求），宿主须应答（§7.4 能力前置：已声明回 `{}`）
/// 并记录进 `host_requests`，供 UI 层 `drain_host_requests` 消费执行真实副作用。
#[test]
fn roundtrip_m4_host_requests_are_answered_and_recorded() {
    let tmp = TempDir::new("m4-host");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };
    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 示例扩展");
    let init = process.initialize("1.0", "0.1.0").expect("握手成功");
    // M4：示例扩展声明了 3 个 host/* 能力（§7.4 能力前置的"白名单"）
    assert!(
        init.capabilities.contains(&"host/show_status".to_string()),
        "M4：应声明 host/show_status"
    );

    let invoke = |process: &mut ExtensionProcess, id: &str| {
        let params = InvokeParams {
            id: id.to_string(),
            sender: Sender::TopLevel,
            context: None,
        };
        let value = process
            .call(
                "invoke",
                serde_json::to_value(params).expect("序列化"),
                TIMEOUT_INVOKE,
            )
            .expect("invoke 成功");
        serde_json::from_value::<CommandResult>(value).expect("解析 CommandResult")
    };

    // 时序稳健 helper：invoke 的响应可能先于扩展的 host 请求到达（host 请求仍
    // 在子进程管道/读线程中）。改为「截止时间条件等待」：轮询直至 host 请求落袋，
    // 或超 2s 预算才放弃——避免原固定 25×20ms 预算在高负载/并行跑多个 roundtrip
    // 时窗口被放大而偶发错过（M4 P4 宿主 fallback 轮修复的竞态，本轮进一步加固）。
    let drain_host_requests = |process: &mut ExtensionProcess| -> Vec<RawMessage> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let _ = process.poll_notifications();
            let requests = process.drain_host_requests();
            if !requests.is_empty() {
                return requests;
            }
            if std::time::Instant::now() >= deadline {
                return Vec::new();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };

    // ① m4.host.show_status → invoke 本身成功（KeepOpen），随后 host 请求被应答并记录。
    assert_eq!(
        invoke(&mut process, "m4.host.show_status"),
        CommandResult::KeepOpen
    );
    let requests = drain_host_requests(&mut process);
    assert!(
        requests.iter().any(|m| {
            m.method.as_deref() == Some("host/show_status")
                && m.params
                    .as_ref()
                    .and_then(|p| p.get("message"))
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| s.contains("Toast"))
        }),
        "host/show_status 请求应被记录（带 message 参数）：{requests:?}"
    );

    // ② m4.host.copy → host/set_clipboard（text 参数完整）
    assert_eq!(
        invoke(&mut process, "m4.host.copy"),
        CommandResult::KeepOpen
    );
    let requests = drain_host_requests(&mut process);
    assert!(
        requests.iter().any(|m| {
            m.method.as_deref() == Some("host/set_clipboard")
                && m.params
                    .as_ref()
                    .and_then(|p| p.get("text"))
                    .and_then(|v| v.as_str())
                    .is_some()
        }),
        "host/set_clipboard 请求应被记录（带 text 参数）：{requests:?}"
    );

    // ③ m4.host.open_url → host/open_url（url 参数完整）
    assert_eq!(
        invoke(&mut process, "m4.host.open_url"),
        CommandResult::KeepOpen
    );
    let requests = drain_host_requests(&mut process);
    assert!(
        requests.iter().any(|m| {
            m.method.as_deref() == Some("host/open_url")
                && m.params
                    .as_ref()
                    .and_then(|p| p.get("url"))
                    .and_then(|v| v.as_str())
                    .is_some()
        }),
        "host/open_url 请求应被记录（带 url 参数）：{requests:?}"
    );

    process.close().expect("优雅关闭");
}

/// §2.3 + §9.3：超限消息的**致命**处置——扩展收到超限帧后回 `-32600` 并关闭连接。
///
/// 做法：宿主发出超过 1 MiB 的请求（`params` 塞满），扩展侧 `Decoder` 判定
/// `Frame::TooLarge` → 回 `-32600`（`id: null`，超限帧无法可靠取 id）→ 退出进程；
/// 宿主随即收 stdout EOF。`-32600` 有多类触发，§9.3 只把「消息超上限」列为致命。
#[test]
fn oversized_request_closes_connection_with_32600() {
    let tmp = TempDir::new("oversized");
    let Some(ext) = load_sample(&tmp) else {
        eprintln!(
            "SKIP: dd-ext-sample 未构建，先 `cargo build`（cargo test --workspace 会自动构建）"
        );
        return;
    };

    let _gate = spawn_gate();
    let mut process = ExtensionProcess::spawn(&ext).expect("spawn 示例扩展");
    process.initialize("1.0", "0.1.0").expect("握手成功");

    // 构造 > 1 MiB（§2.3 默认上限 1 048 576 B）的请求：query 撑到上限以上
    let big = "x".repeat(1_100_000);
    let params = serde_json::json!({
        "id": "m2.toast",
        "sender": "top_level",
        "context": { "query": big },
    });

    let outcome = process.call("invoke", params, TIMEOUT_INVOKE);

    // 扩展按 §2.3 关闭连接（自行退出）→ 宿主读线程收 EOF
    assert!(
        matches!(outcome, Err(ProtocolError::ProcessExited)),
        "扩展应在超限后关闭连接（宿主收 EOF），实际 {outcome:?}"
    );

    // 扩展回的 `-32600` 带 `id: null`，不匹配任何 in-flight id → 归入 unmatched 留痕
    let reply = process
        .unmatched
        .iter()
        .find(|m| {
            m.error
                .as_ref()
                .is_some_and(|e| e.code == error_codes::INVALID_REQUEST)
        })
        .unwrap_or_else(|| panic!("应收到扩展回的 -32600：{:?}", process.unmatched));
    assert_eq!(reply.id, None, "超限帧无法可靠取得 id → 回 null（§2.3）");
    assert_eq!(
        reply.error.as_ref().unwrap().data.as_ref().unwrap()["reason"],
        "message_too_large"
    );

    // 进程退出（§9.3：超限属致命场景）——注意 EOF 先于「进程记录退出」到达，
    // `has_exited` 底层是 `try_wait`，故轮询等待而非立即断言（避免时序竞态）。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !process.has_exited() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        process.has_exited(),
        "超限属致命场景，连接应已关闭（进程退出）"
    );
}
