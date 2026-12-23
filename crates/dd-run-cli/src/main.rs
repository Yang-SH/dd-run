//! dd-run 开发自检 CLI（M0 范围；产物名 `dd-run-cli`——对外 `dd-run.exe` 已由
//! GUI 宿主入口（`crates/dd-gui`）占用）。
//!
//! | 子命令 | 对应 M0 任务 | 说明 |
//! |---|---|---|
//! | `--list-extensions` | CLI | 扫描扩展目录，打印可用扩展与校验错误 |
//! | `--roundtrip` | 完成判据第 3 条 | spawn → `initialize` → `top_level_commands` → `close` 全链路自检 |
//! | `--conformance` | **M8（扩展生态验证）** | **全表面**一致性自检：在 `--roundtrip` 基础上补 `fallback_commands` / `get_command` / `get_items` / `invoke` / `host/*` 往返 —— 第三方扩展「绿灯即合规」 |
//!
//! **M9 B5**：`--conformance --ext-id <内置 id>`（`com.ddrun.*`）改走 **in-process**
//! （直驱 `dd_ext::serve_line`，不 spawn 子进程），与 GUI 宿主的内置运行方式一致；
//! 磁盘扩展（第三方 / sidecar）仍走子进程。两条路径共用 `dd_host::process::route_messages`
//! 的路由规则，故判据一致。
//!
//! 契约来源：[`docs/manifest-schema.md`](../../docs/manifest-schema.md)（扫描与校验）、
//! [`docs/protocol.md`](../../docs/protocol.md)（握手与全链路）。

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use dd_ext::builtins::builtin_specs;
use dd_ext::{serve_line, ExtensionSpec};
use dd_host::manifest::{
    self, LoadedExtension, ScanOptions, ScanOutcome, SkipReason, HOST_CAPABILITIES,
};
use dd_host::process::{self, route_messages, ExtensionProcess};
use dd_protocol::framing::DEFAULT_MAX_MESSAGE_BYTES;
use dd_protocol::messages::{
    HostInfo, InitializeParams, InitializeResult, RawMessage, TransportInfo, JSONRPC_VERSION,
};
use dd_protocol::methods::{
    METHOD_CLOSE, METHOD_FALLBACK_COMMANDS, METHOD_GET_COMMAND, METHOD_GET_ITEMS,
    METHOD_INITIALIZE, METHOD_INVOKE, METHOD_TOP_LEVEL_COMMANDS,
};
use serde_json::Value;

mod scaffold;

/// 协议版本（§5.1：宿主发送它支持的**最高**版本）。
const PROTOCOL_VERSION: &str = "1.0";
/// 宿主版本，用于清单校验规则 6 与 `initialize` 的 `host.version`。
const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");
/// 仓库内示例扩展目录（M0 默认；发布后回落到 §2 的平台目录）。
const SAMPLE_DIR: &str = "examples/extensions.d";
/// 首方文件搜索扩展的实际 id（sidecar 清单 `com.ddrun.filesearch.json` 与
/// `search.rs` 的 `EXT_ID` 一致）。加固⑤ 的 `section` 机检按此门控；单测
/// `b5_files_ext_id_matches_sidecar_manifest` 锚定清单防漂移（初版曾误写
/// 为不存在的 `com.ddrun.search`，断言恒不触发）。
const FILES_EXT_ID: &str = "com.ddrun.filesearch";
/// §8.3 `CommandResult` 的 8 种 `kind`（`--conformance` 据此校验 `invoke` 返回值）。
const RESULT_KINDS: [&str; 8] = [
    "Dismiss",
    "GoHome",
    "GoBack",
    "Hide",
    "KeepOpen",
    "GoToPage",
    "ShowToast",
    "Confirm",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    List,
    Roundtrip,
    Conformance,
    /// O14/F12 批次二：生成发行方 Ed25519 密钥对（公钥打印 stdout、种子写文件）。
    GenSignKey,
    /// O14/F12 批次二：对清单+exe 签发 `.sig`。
    SignExt,
    /// O14/F12 批次二：离线校验 `.sig`（缺省内置公钥，轮换前可显式预演）。
    VerifyExtSig,
    /// §5.4（dd-run-改进分析.md）：扩展开发脚手架——生成清单 + 最小实现 +
    /// 双平台启动器 + conformance CI 模板（flag 式子命令，与既有解析风格一致）。
    ExtNew,
}

/// O14/F12 批次二签名子命令的共享参数（清单 / exe / 密钥或公钥）。
#[derive(Debug, Default)]
struct SigArgs {
    manifest: Option<PathBuf>,
    exe: Option<PathBuf>,
    key_file: Option<PathBuf>,
    pubkey_hex: Option<String>,
}

/// 命令行解析结果（`main` 与 `dispatch` 之间的传递体）。
struct ParsedArgs {
    command: Option<Command>,
    dir: Option<PathBuf>,
    ext_id: Option<String>,
    do_invoke: bool,
    sig_args: SigArgs,
    ext_new_id: Option<String>,
}

/// 参数解析结局：`Run` 进入子命令分派；`Exit` 直接以该退出码结束
/// （`--help` 或参数错误）。
enum ParseOutcome {
    Run(Box<ParsedArgs>),
    Exit(ExitCode),
}

fn main() -> ExitCode {
    // O4：装配日志后端（级别取 `DDRUN_LOG`，未设 = debug）。自检 CLI 的协议输出走
    // stdout，日志恒走 stderr，两者互不污染。
    dd_protocol::logging::init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match parse_args(&args) {
        ParseOutcome::Run(parsed) => *parsed,
        ParseOutcome::Exit(code) => return code,
    };
    dispatch(parsed)
}

/// 解析命令行参数（`args` 已去掉 argv[0]）。
fn parse_args(args: &[String]) -> ParseOutcome {
    let mut parsed = ParsedArgs {
        command: None,
        dir: None,
        ext_id: None,
        do_invoke: false,
        sig_args: SigArgs::default(),
        ext_new_id: None,
    };
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return ParseOutcome::Exit(ExitCode::SUCCESS);
            }
            "--list-extensions" => parsed.command = Some(Command::List),
            "--roundtrip" => parsed.command = Some(Command::Roundtrip),
            "--conformance" => parsed.command = Some(Command::Conformance),
            "--gen-sign-key" => parsed.command = Some(Command::GenSignKey),
            "--sign-ext" => parsed.command = Some(Command::SignExt),
            "--verify-ext-sig" => parsed.command = Some(Command::VerifyExtSig),
            // §5.4：`--ext-new <ID>` 生成扩展脚手架（目标目录 = `--extensions-dir`
            // 或当前目录；布局与宿主扫描同构——清单平铺在目录根部）。
            "--ext-new" => match iter.next() {
                Some(value) => {
                    parsed.command = Some(Command::ExtNew);
                    parsed.ext_new_id = Some(value.clone());
                }
                None => {
                    log::warn!("错误：`--ext-new` 缺少扩展 id");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            // §6.5 `invoke` 有真实副作用（改剪贴板 / 开浏览器 / 关机…）
            // → `--conformance` 默认**不**调用它，必须显式打开。
            "--invoke" => parsed.do_invoke = true,
            "--ext-id" => match iter.next() {
                Some(value) => parsed.ext_id = Some(value.clone()),
                None => {
                    log::warn!("错误：`--ext-id` 缺少扩展 id");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "--extensions-dir" => match iter.next() {
                Some(value) => parsed.dir = Some(PathBuf::from(value)),
                None => {
                    log::warn!("错误：`--extensions-dir` 缺少目录参数");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "--manifest" => match iter.next() {
                Some(value) => parsed.sig_args.manifest = Some(PathBuf::from(value)),
                None => {
                    log::warn!("错误：`--manifest` 缺少路径参数");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "--exe" => match iter.next() {
                Some(value) => parsed.sig_args.exe = Some(PathBuf::from(value)),
                None => {
                    log::warn!("错误：`--exe` 缺少路径参数");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "--key" => match iter.next() {
                Some(value) => parsed.sig_args.key_file = Some(PathBuf::from(value)),
                None => {
                    log::warn!("错误：`--key` 缺少路径参数");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            "--pubkey" => match iter.next() {
                Some(value) => parsed.sig_args.pubkey_hex = Some(value.clone()),
                None => {
                    log::warn!("错误：`--pubkey` 缺少 hex 参数");
                    return ParseOutcome::Exit(ExitCode::FAILURE);
                }
            },
            other => {
                log::warn!("错误：未知参数 `{other}`");
                print_usage();
                return ParseOutcome::Exit(ExitCode::FAILURE);
            }
        }
    }
    ParseOutcome::Run(Box::new(parsed))
}

/// 按解析结果分派子命令。
fn dispatch(parsed: ParsedArgs) -> ExitCode {
    let Some(command) = parsed.command else {
        print_usage();
        return ExitCode::FAILURE;
    };

    let explicit_dir = parsed.dir.is_some();
    let dir = parsed.dir.unwrap_or_else(default_extensions_dir);
    let opts = ScanOptions {
        platform: manifest::current_platform().to_string(),
        host_version: HOST_VERSION.to_string(),
        home: manifest::home_dir().unwrap_or_default(),
    };

    match command {
        Command::List => list_extensions(&dir, &opts, explicit_dir),
        Command::Roundtrip => roundtrip(&dir, &opts, explicit_dir),
        Command::Conformance => conformance(
            &dir,
            &opts,
            explicit_dir,
            parsed.do_invoke,
            parsed.ext_id.as_deref(),
        ),
        Command::GenSignKey => gen_sign_key(parsed.sig_args.key_file.as_deref()),
        Command::SignExt => sign_ext_cmd(&parsed.sig_args),
        Command::VerifyExtSig => verify_ext_sig_cmd(&parsed.sig_args),
        // §5.4：脚手架目标目录 = 显式 `--extensions-dir`（此时不作扫描目录语义，
        // 仅作落点）或当前工作目录——**不**用默认示例目录（那是自检扫描语境）。
        Command::ExtNew => {
            let Some(id) = parsed.ext_new_id.as_deref() else {
                log::warn!("错误：`--ext-new` 缺少扩展 id");
                return ExitCode::FAILURE;
            };
            ext_new_cmd(id, explicit_dir.then_some(dir.as_path()))
        }
    }
}

// ── O14/F12 批次二：发行方签名签发与校验工具链 ─────────────────────────

/// `--gen-sign-key <种子文件>`：生成发行方 Ed25519 密钥对——**64 字符 hex 种子
/// 写入指定文件**（密钥仪式：该文件即私钥本体，离线保管、不入库不入 CI 日志），
/// 公钥 hex 打印 stdout（轮换 `signing::PUBLISHER_PUBLIC_KEY_HEX` 用）。
fn gen_sign_key(key_file: Option<&Path>) -> ExitCode {
    use ed25519_dalek::SigningKey;
    use getrandom::{rand_core::UnwrapErr, SysRng};
    let Some(key_file) = key_file else {
        log::warn!("错误：`--gen-sign-key` 需要 `--key <种子文件路径>`");
        return ExitCode::FAILURE;
    };
    let sk = SigningKey::generate(&mut UnwrapErr(SysRng));
    let seed_hex: String = sk.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    if std::fs::write(key_file, &seed_hex).is_err() {
        log::warn!("错误：种子文件写入失败（{}）", key_file.display());
        return ExitCode::FAILURE;
    }
    println!("✅ 密钥对已生成");
    println!(
        "  种子（私钥）→ {}（64 字符 hex，离线保管，切勿入库/入日志）",
        key_file.display()
    );
    println!("  公钥（轮换 signing::PUBLISHER_PUBLIC_KEY_HEX 用）：");
    println!(
        "    {}",
        sk.verifying_key()
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    ExitCode::SUCCESS
}

fn read_seed_hex(key_file: &Path) -> Result<ed25519_dalek::SigningKey, String> {
    use ed25519_dalek::SigningKey;
    let text = std::fs::read_to_string(key_file).map_err(|e| format!("读取种子失败：{e}"))?;
    let hex = text.trim();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "种子文件应为 64 字符 hex（实际 {} 字符）",
            hex.len()
        ));
    }
    let mut seed = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let hi = (chunk[0] as char).to_digit(16).ok_or("种子含非 hex 字符")? as u8;
        let lo = (chunk[1] as char).to_digit(16).ok_or("种子含非 hex 字符")? as u8;
        seed[i] = (hi << 4) | lo;
    }
    Ok(SigningKey::from_bytes(&seed))
}

/// `--sign-ext <清单> --exe <exe> --key <种子文件>`：签发 `.sig` 到清单旁。
fn sign_ext_cmd(args: &SigArgs) -> ExitCode {
    let (Some(manifest), Some(exe), Some(key)) = (&args.manifest, &args.exe, &args.key_file) else {
        log::warn!("错误：`--sign-ext` 需要 `--manifest <清单> --exe <exe> --key <种子文件>`");
        return ExitCode::FAILURE;
    };
    let sk = match read_seed_hex(key) {
        Ok(sk) => sk,
        Err(e) => {
            log::warn!("错误：{e}");
            return ExitCode::FAILURE;
        }
    };
    match dd_host::signing::sign_ext(manifest, exe, &sk) {
        Ok(text) => {
            let sig_path = dd_host::signing::sig_path_for(manifest);
            if let Err(e) = std::fs::write(&sig_path, text) {
                log::warn!("错误：.sig 写入失败（{}）：{e}", sig_path.display());
                return ExitCode::FAILURE;
            }
            println!("✅ 已签发：{}", sig_path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            log::warn!("错误：签发失败：{e}");
            ExitCode::FAILURE
        }
    }
}

/// `--verify-ext-sig <清单> --exe <exe> [--pubkey <hex>]`：离线三态校验
/// （缺省使用内置发行方公钥；密钥仪式轮换时可显式覆盖）。
fn verify_ext_sig_cmd(args: &SigArgs) -> ExitCode {
    let (Some(manifest), Some(exe)) = (&args.manifest, &args.exe) else {
        log::warn!("错误：`--verify-ext-sig` 需要 `--manifest <清单> --exe <exe>`");
        return ExitCode::FAILURE;
    };
    let pubkey_hex = args
        .pubkey_hex
        .as_deref()
        .unwrap_or(dd_host::signing::PUBLISHER_PUBLIC_KEY_HEX);
    let Some(vk) = dd_host::signing::verifying_key_from_hex(pubkey_hex) else {
        log::warn!("错误：--pubkey 不是合法的 64 字符 Ed25519 公钥 hex");
        return ExitCode::FAILURE;
    };
    match dd_host::signing::check_signature_parts(manifest, exe, &vk) {
        dd_host::signing::SigCheck::Valid => {
            println!("✅ 签名校验通过（清单与 exe 双哈希锚一致）");
            ExitCode::SUCCESS
        }
        dd_host::signing::SigCheck::Invalid(reason) => {
            println!("❌ 签名校验失败：{reason}");
            ExitCode::FAILURE
        }
        dd_host::signing::SigCheck::Absent => {
            println!("⚠️ 未发现 .sig（清单旁无签名文件）");
            ExitCode::FAILURE
        }
    }
}

/// §5.4：`--ext-new <ID>` —— 生成扩展脚手架并打印三步上手指引。
/// 落点 = 显式 `--extensions-dir <DIR>` 或当前工作目录（**不**用默认示例目录
/// ——那是自检扫描语境，与"生成到哪"是两回事）。
fn ext_new_cmd(id: &str, out_dir: Option<&Path>) -> ExitCode {
    let target = out_dir
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    match scaffold::ext_new(id, &target) {
        Ok(dir) => {
            println!("✅ 脚手架已生成：{}", dir.display());
            println!("\n自检（三步）：");
            println!(
                "  1) Linux/macOS：dd-run-cli --conformance --extensions-dir {} --ext-id {id}",
                dir.display()
            );
            println!(
                "     Windows    ：python install.py ./installed && dd-run-cli --conformance --extensions-dir ./installed --ext-id {id}"
            );
            println!("  2) 本机试用：python install.py（装到用户数据 extensions.d，重启 dd-run）");
            println!("  3) CI：把 conformance.yml 拷到仓库 .github/workflows/");
            println!("\n文件说明、扩展面与已知坑见生成的 README.md；实现从 main.py 开始。");
            ExitCode::SUCCESS
        }
        Err(e) => {
            log::warn!("错误：{e}");
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    println!(
        "dd-run {HOST_VERSION}（扩展自检 CLI）\n\
         \n\
         用法：\n\
         \x20 dd-run --list-extensions    [--extensions-dir <DIR>]\n\
         \x20 dd-run --roundtrip          [--extensions-dir <DIR>]\n\
         \x20 dd-run --conformance        [--extensions-dir <DIR>] [--ext-id <ID>] [--invoke]\n\
         \x20 dd-run --ext-new <ID>        [--extensions-dir <DIR>]\n\
         \x20 dd-run --help\n\
         \n\
         \x20 --list-extensions   扫描扩展目录，打印可用扩展与校验错误\n\
         \x20 --roundtrip         spawn 首个可用扩展，走 initialize → top_level_commands → close\n\
         \x20 --conformance       全表面一致性自检（补 fallback / get_command / get_items / invoke / host/*）\n\
         \x20 --ext-new <ID>      扩展脚手架（§5.4）：清单 + 最小实现（Python）+ 启动器/安装器\n\
         \x20                     + conformance CI 模板；落点 = --extensions-dir 或当前目录\n\
         \x20 --invoke            --conformance 时也执行一次 invoke（**有真实副作用**，默认跳过）\n\
         \x20 --ext-id <ID>       指定要自检的扩展 id（目录内有多个时用；内置 id 如\n\
         \x20                     com.ddrun.calc → --conformance 走 in-process，不 spawn 子进程）\n\
         \x20 --extensions-dir    覆盖扫描目录（默认 {SAMPLE_DIR}，不存在时回落到平台目录）\n\
         \n\
         \x20 --gen-sign-key      生成发行方 Ed25519 密钥对（O14/F12）：--key <种子文件>\n\
         \x20                     （种子即私钥，离线保管；公钥 hex 打印 stdout 供轮换常量）\n\
         \x20 --sign-ext          签发 .sig（O14/F12）：--manifest <清单> --exe <exe> --key <种子文件>\n\
         \x20 --verify-ext-sig    离线校验 .sig（O14/F12）：--manifest <清单> --exe <exe>\n\
         \x20                     [--pubkey <hex>]（缺省用内置发行方公钥）"
    );
}

/// 内置示例扩展：与 `dd-run` 同目录的 `dd-ext-sample`
///（cargo 把 workspace 所有 bin 产物放在同一目录）。
fn builtin_sample() -> Option<LoadedExtension> {
    let mut dir = std::env::current_exe().ok()?;
    dir.pop();
    let name = if cfg!(windows) {
        "dd-ext-sample.exe"
    } else {
        "dd-ext-sample"
    };
    let command = dir.join(name);
    if !command.is_file() {
        return None;
    }
    Some(manifest::from_executable(
        command,
        "com.example.sample",
        "Sample",
    ))
}

/// 默认扫描目录：优先仓库内示例目录，否则按 §2 取平台目录。
fn default_extensions_dir() -> PathBuf {
    let sample = PathBuf::from(SAMPLE_DIR);
    if sample.is_dir() {
        sample
    } else {
        manifest::extensions_dir().unwrap_or(sample)
    }
}

/// M0 任务表「CLI」：`dd-run --list-extensions`。
///
/// 与 `--roundtrip` 一致：未显式指定 `--extensions-dir` 且扫描无可用扩展时，
/// 兜底显示内置示例扩展（示例清单的 `entry.command` 指向部署形态的同目录
/// 二进制，仓库里不含构建产物，属预期报错）。
fn list_extensions(dir: &Path, opts: &ScanOptions, explicit_dir: bool) -> ExitCode {
    println!("扩展目录：{}", dir.display());
    let outcome = manifest::scan_dir(dir, opts);
    print_scan(&outcome);

    if !outcome.loaded.is_empty() {
        return ExitCode::SUCCESS;
    }
    if !explicit_dir {
        if let Some(ext) = builtin_sample() {
            println!(
                "\n（示例目录无可用扩展，兜底使用内置示例扩展：{}）",
                ext.command.display()
            );
            println!(
                "✓  {:<24} {:<16} v{:<10} frozen={:<5} caps={}",
                ext.manifest.id,
                ext.manifest.name,
                ext.manifest.version,
                ext.manifest.frozen,
                ext.manifest.capabilities.len()
            );
            println!("     入口：{}", ext.command.display());
            return ExitCode::SUCCESS;
        }
    }
    ExitCode::FAILURE
}

fn print_scan(outcome: &ScanOutcome) {
    if let Some(err) = &outcome.dir_error {
        println!("!  目录不可读（视为无扩展）：{err}");
    }
    for ext in &outcome.loaded {
        println!(
            "✓  {:<24} {:<16} v{:<10} frozen={:<5} caps={}",
            ext.manifest.id,
            ext.manifest.name,
            ext.manifest.version,
            ext.manifest.frozen,
            ext.manifest.capabilities.len()
        );
        println!("     清单：{}", ext.path.display());
        println!("     入口：{}", ext.command.display());
    }
    for skipped in &outcome.skipped {
        let mark = if skipped.reason.is_error() {
            "✗"
        } else {
            "-"
        };
        println!("{mark}  {} → {}", skipped.path.display(), skipped.reason);
        if let SkipReason::EntryNotExecutable(_) = skipped.reason {
            println!("     提示：entry.command 需指向已构建的扩展可执行文件");
        }
    }
    let errors = outcome
        .skipped
        .iter()
        .filter(|s| s.reason.is_error())
        .count();
    println!(
        "共 {} 个可用，{} 个被跳过（其中 {} 个为错误）",
        outcome.loaded.len(),
        outcome.skipped.len(),
        errors
    );
}

/// M0 完成判据第 3 条：宿主 spawn 示例扩展 → `initialize` → `top_level_commands`
/// → `close` 全链路往返成功。
///
/// `explicit_dir` 为 `false`（未传 `--extensions-dir`）且扫描无可用扩展时，
/// 兜底使用与 `dd-run` 同目录的内置示例扩展——保证自检开箱可跑。
fn roundtrip(dir: &Path, opts: &ScanOptions, explicit_dir: bool) -> ExitCode {
    println!("扩展目录：{}", dir.display());
    let outcome = manifest::scan_dir(dir, opts);
    print_scan(&outcome);

    let (ext, from_builtin) = match pick_extension(outcome, explicit_dir, None) {
        Some(pair) => pair,
        None => {
            println!("\n✗ 没有可用扩展，无法进行全链路自检");
            return ExitCode::FAILURE;
        }
    };
    if from_builtin {
        println!(
            "\n（示例目录无可用扩展，兜底使用内置示例扩展：{}）",
            ext.command.display()
        );
    }

    println!("\n全链路自检：{}", ext.manifest.id);
    let started = Instant::now();

    // ① spawn（§4 discovered → spawned）
    let mut process = match ExtensionProcess::spawn(&ext) {
        Ok(process) => process,
        Err(e) => {
            println!("  1) spawn         ✗ {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "  1) spawn         ✓ {}（{} ms）",
        ext.command.display(),
        started.elapsed().as_millis()
    );

    // ② initialize（§5 spawned → initializing → ready）
    let step = Instant::now();
    let init = match process.initialize(PROTOCOL_VERSION, HOST_VERSION) {
        Ok(result) => result,
        Err(e) => {
            println!("  2) initialize    ✗ {e}");
            if !process.stderr().is_empty() {
                println!("     扩展 stderr：{}", process.stderr().trim());
            }
            return ExitCode::FAILURE;
        }
    };
    if init.provider.id != ext.manifest.id {
        // 清单 schema §8：不一致时宿主以清单为准并记警告
        println!(
            "  2) initialize    ⚠ provider.id `{}` 与清单 id 不一致（以清单为准）",
            init.provider.id
        );
    }
    println!(
        "  2) initialize    ✓ 协议 {} · provider {} · frozen={} · has_fallback={}（{} ms）",
        init.protocol_version,
        init.provider.id,
        init.provider.frozen,
        init.provider.has_fallback,
        step.elapsed().as_millis()
    );

    // ③ top_level_commands（§6.1）
    let step = Instant::now();
    let commands = match process.top_level_commands() {
        Ok(commands) => commands,
        Err(e) => {
            println!("  3) top_level     ✗ {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "  3) top_level     ✓ {} 条命令（{} ms）",
        commands.len(),
        step.elapsed().as_millis()
    );
    for item in &commands {
        println!(
            "       - {:<16} {}{}",
            item.id,
            item.title,
            item.section
                .as_ref()
                .map(|s| format!("  [{s}]"))
                .unwrap_or_default()
        );
    }

    // ④ close（§6.6：发 close → 等 result → 等进程自行退出，超时强杀）
    let step = Instant::now();
    match process.close() {
        Ok(()) => {
            println!(
                "  4) close         ✓ 进程已退出（{} ms）",
                step.elapsed().as_millis()
            );
        }
        Err(e) => {
            println!("  4) close         ✗ {e}");
            return ExitCode::FAILURE;
        }
    }

    println!(
        "\n✓ 全链路往返成功（总耗时 {} ms）",
        started.elapsed().as_millis()
    );
    ExitCode::SUCCESS
}

/// 从扫描结果挑出要自检的扩展。
///
/// 顺序：`--ext-id` 精确匹配 → 第一个可用扩展 → （未显式指定目录时）内置示例扩展兜底。
/// 返回 `(扩展, 是否来自内置兜底)`——兜底路径绕过了 §7 磁盘校验，调用方**必须**注明。
fn pick_extension(
    outcome: ScanOutcome,
    explicit_dir: bool,
    ext_id: Option<&str>,
) -> Option<(LoadedExtension, bool)> {
    let mut loaded = outcome.loaded;
    if let Some(wanted) = ext_id {
        let pos = loaded.iter().position(|e| e.manifest.id == wanted)?;
        return Some((loaded.swap_remove(pos), false));
    }
    if !loaded.is_empty() {
        return Some((loaded.swap_remove(0), false));
    }
    if explicit_dir {
        return None;
    }
    builtin_sample().map(|ext| (ext, true))
}

/// 按 id 查内置扩展规格（M9 B5）：命中即用 in-process `serve_line` 自检。
///
/// 内置扩展不在磁盘上（B1 起规格上移到 `dd_ext::builtins`，B3 起宿主 in-process），
/// 故 `--conformance --ext-id com.ddrun.<x>` 无法经目录扫描找到——这里优先解析。
fn builtin_spec_by_id(ext_id: Option<&str>) -> Option<ExtensionSpec> {
    let wanted = ext_id?;
    builtin_specs().into_iter().find(|spec| spec.id == wanted)
}

/// 取出 `catch_unwind` 的 panic 载荷为可读字符串。
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "未知 panic 载荷".to_string()
    }
}

// ── M9 B5：in-process 后端（内置扩展）──────────────────────────────────

/// CLI 侧 in-process 扩展客户端（内置 5 扩展）。
///
/// 与 `dd-gui::InProcessExtension` **同路由规则**——直接驱动 [`dd_ext::serve_line`]
/// 并把批次输出经共享的 [`dd_host::process::route_messages`] 路由，两条路径因此
/// 语义一致（M9 R1）。仅暴露 `--conformance` 所需表面（返回**原始 JSON**）。
///
/// 崩溃策略：每次 `serve_line` 以 [`std::panic::catch_unwind`] 包裹，扩展 panic →
/// 该次调用返回 `Err`，CLI 存活（M9 R2）。
struct InProcessExt {
    spec: ExtensionSpec,
    next_id: u64,
    /// 累计的 `host/*` 反向请求（§7.4），由 `--conformance` 第 8 步取走。
    host_requests: Vec<RawMessage>,
}

impl InProcessExt {
    fn new(spec: ExtensionSpec) -> Self {
        Self {
            spec,
            next_id: 1,
            host_requests: Vec::new(),
        }
    }

    /// §5.1 握手（与子进程 `ExtensionProcess::initialize` 同语义）。
    fn initialize(
        &mut self,
        protocol_version: &str,
        host_version: &str,
    ) -> Result<InitializeResult, String> {
        let params = InitializeParams {
            protocol_version: protocol_version.to_string(),
            host: HostInfo {
                name: "dd-run".to_string(),
                version: host_version.to_string(),
                platform: manifest::current_platform().to_string(),
            },
            transport: TransportInfo {
                framing: "ndjson".to_string(),
                max_message_bytes: DEFAULT_MAX_MESSAGE_BYTES as u64,
            },
            capabilities: HOST_CAPABILITIES.iter().map(|s| (*s).to_string()).collect(),
            locale: None,
        };
        let value = self.call_json(
            METHOD_INITIALIZE,
            serde_json::to_value(params).map_err(|e| e.to_string())?,
        )?;
        serde_json::from_value(value).map_err(|e| e.to_string())
    }

    /// 发起一次请求并返回匹配响应的**裸 `result`**（与子进程 `call` 同语义）。
    fn call_json(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let request = serde_json::json!({
            "jsonrpc": JSONRPC_VERSION,
            "id": id,
            "method": method,
            "params": params,
        });
        let line = serde_json::to_string(&request).map_err(|e| e.to_string())?;
        let outputs = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            serve_line(&self.spec, &line)
        }))
        .map_err(|payload| format!("内置扩展 panic：{}", panic_message(&*payload)))?
        .0;
        // 路由规则与子进程路径**共用** `dd_host::process::route_messages`（单一事实来源）。
        let routed = route_messages(id, outputs);
        self.host_requests.extend(routed.host_requests);
        match routed.response {
            Some(Ok(value)) => Ok(value),
            Some(Err(err)) => Err(format!("协议错误 {}：{}", err.code, err.message)),
            None => Err("serve_line 未返回匹配的响应".to_string()),
        }
    }

    /// 取走并清空累计的 `host/*` 请求。
    fn drain_host_requests(&mut self) -> Vec<RawMessage> {
        std::mem::take(&mut self.host_requests)
    }

    /// §6.6 关闭：in-process 无进程可退，触发一次 close 以贴合协议后返回。
    fn close(self) -> Result<(), String> {
        let line = serde_json::to_string(&serde_json::json!({
            "jsonrpc": JSONRPC_VERSION,
            "id": 0,
            "method": METHOD_CLOSE,
            "params": {},
        }))
        .map_err(|e| e.to_string())?;
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            serve_line(&self.spec, &line)
        }));
        Ok(())
    }
}

/// 自检后端（M9 B5）：子进程（第三方 / sidecar）或 in-process（内置 5 扩展）。
///
/// `conformance` 对后端无感知——两种后端语义一致，路由差异由共享的
/// [`dd_host::process::route_messages`] 与 [`call_json`] 分发抹平。
enum Backend {
    Subprocess(ExtensionProcess),
    InProcess(InProcessExt),
}

impl Backend {
    fn initialize(
        &mut self,
        protocol_version: &str,
        host_version: &str,
    ) -> Result<InitializeResult, String> {
        match self {
            Backend::Subprocess(p) => p
                .initialize(protocol_version, host_version)
                .map_err(|e| e.to_string()),
            Backend::InProcess(p) => p.initialize(protocol_version, host_version),
        }
    }

    fn drain_host_requests(&mut self) -> Vec<RawMessage> {
        match self {
            Backend::Subprocess(p) => p.drain_host_requests(),
            Backend::InProcess(p) => p.drain_host_requests(),
        }
    }

    /// 子进程扩展的 stderr 末尾诊断；in-process 无子进程 → 空串。
    fn stderr(&self) -> String {
        match self {
            Backend::Subprocess(p) => p.stderr(),
            Backend::InProcess(_) => String::new(),
        }
    }

    fn close(self) -> Result<(), String> {
        match self {
            Backend::Subprocess(p) => p.close().map_err(|e| e.to_string()),
            Backend::InProcess(p) => p.close(),
        }
    }
}

// ── M8：`--conformance` 全表面一致性自检 ────────────────────────────────

/// 自检结果计数器：任何 `✗` 都让退出码非 0；`⚠` 仅提示，不算失败。
struct Check {
    failures: usize,
}

impl Check {
    fn pass(&self, label: &str, detail: impl AsRef<str>) {
        println!("  {:<18} ✓ {}", label, detail.as_ref());
    }

    fn warn(&self, label: &str, detail: impl AsRef<str>) {
        println!("  {:<18} ⚠ {}", label, detail.as_ref());
    }

    fn fail(&mut self, label: &str, detail: impl AsRef<str>) {
        self.failures += 1;
        println!("  {:<18} ✗ {}", label, detail.as_ref());
    }
}

/// 发起一次请求并取回 `result` 的**原始 JSON**（后端无关：子进程 / in-process）。
///
/// `--conformance` 刻意不用强类型封装：一致性检查的对象是**线上的 JSON 形状**
/// （协议 §6/§8 逐字规定），强类型反序列化成功反而会掩盖「多字段/错类型」类问题。
fn call_json(
    backend: &mut Backend,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, String> {
    match backend {
        Backend::Subprocess(p) => p.call(method, params, timeout).map_err(|e| e.to_string()),
        Backend::InProcess(p) => p.call_json(method, params),
    }
}

/// §6.2 一致性判据：`fallback_commands` **非空** ⟺ `provider.has_fallback`。
///
/// 两个方向都要拦：声明了却没给（宿主取不到兜底项）与给了却没声明
/// （宿主按 `has_fallback=false` 落盘桩，兜底项永远不会被展示）。
fn fallback_is_consistent(template_count: usize, has_fallback: bool) -> bool {
    (template_count > 0) == has_fallback
}

/// §6.5：`invoke` 成功响应**解开 JSON-RPC 信封后的内层 `result`** 就是 §8.3
/// `CommandResult` 本体，判别字段是 `kind`。
///
/// 特意把「多包了一层 `{"result": ...}`」单独识别出来**并指名**：这是最容易被
/// 文档示例带偏的一步。首版自检器读的是 `v["result"]["kind"]`——与错误形状
/// **恰好吻合**，于是对不合规的扩展判绿（真机才暴露）。纯函数 + 单测锁死。
fn command_result_kind(value: &Value) -> Result<&str, String> {
    let Some(obj) = value.as_object() else {
        return Err(format!("result 不是对象（§8.3）：{value}"));
    };
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        return Ok(kind);
    }
    if obj.get("result").is_some_and(Value::is_object) {
        return Err(
            "result 被多包了一层 `{\"result\": ...}`——§6.5 信封的 `result` 就是 \
             CommandResult 本体，不要再嵌套"
                .to_string(),
        );
    }
    Err("result 缺 `kind` 字段（§8.3 CommandResult）".to_string())
}

/// 全表面一致性自检（M8）：把协议 §5–§8 的每个方法与数据模型逐条走一遍。
///
/// 与 `--roundtrip` 的差别：后者只证明「能拉起、能握手、能列命令、能关闭」；
/// 本命令额外覆盖 **兜底 / 桩复热取命令 / 嵌套页 / 执行 / 反向 host 请求**，
/// 让第三方扩展作者在**没有 GUI** 的情况下判断自己是否合规（绿灯即合规）。
///
/// `do_invoke` 默认 `false`：`invoke` 会产生**真实副作用**，必须显式打开。
fn conformance(
    dir: &Path,
    opts: &ScanOptions,
    explicit_dir: bool,
    do_invoke: bool,
    ext_id: Option<&str>,
) -> ExitCode {
    // M9 B5：内置扩展（in-process）优先——`--ext-id` 命中内置 id 即走 `serve_line` 直调，
    // 与 GUI 宿主的内置运行方式一致；其余（第三方 / sidecar）仍走子进程。
    if let Some(spec) = builtin_spec_by_id(ext_id) {
        let expected_id = spec.id;
        println!("目标：内置扩展（M9 in-process）：{expected_id}");
        println!("契约：docs/protocol.md · docs/manifest-schema.md");
        let check = Check { failures: 0 };
        let started = Instant::now();
        check.pass(
            "1) open",
            format!("内置 {expected_id} · in-process（不 spawn 子进程）"),
        );
        return conformance_after_open(
            Backend::InProcess(InProcessExt::new(spec)),
            check,
            started,
            do_invoke,
            expected_id,
        );
    }

    // —— 磁盘扩展（第三方 / sidecar）：子进程 ——
    println!("扩展目录：{}", dir.display());
    let outcome = manifest::scan_dir(dir, opts);
    print_scan(&outcome);

    let total = outcome.loaded.len();
    let (ext, from_builtin) = match pick_extension(outcome, explicit_dir, ext_id) {
        Some(pair) => pair,
        None => {
            println!("\n✗ 没有可自检的扩展（检查 `--ext-id` 或目录内容）");
            return ExitCode::FAILURE;
        }
    };
    if from_builtin {
        println!(
            "\n（示例目录无可用扩展，兜底使用内置示例扩展：{}）",
            ext.command.display()
        );
    }
    if ext_id.is_none() && total > 1 {
        println!("（目录内有 {total} 个扩展，本命令只自检第一个；用 `--ext-id <ID>` 指定其他）");
    }

    println!("\n一致性自检（协议全表面）：{}", ext.manifest.id);
    println!("契约：docs/protocol.md · docs/manifest-schema.md");
    let mut check = Check { failures: 0 };
    let started = Instant::now();

    // ① spawn（§4 discovered → spawned）
    let proc = match ExtensionProcess::spawn(&ext) {
        Ok(p) => {
            check.pass("1) spawn", ext.command.display().to_string());
            p
        }
        Err(e) => {
            check.fail("1) spawn", e.to_string());
            return summarize(check, started);
        }
    };

    conformance_after_open(
        Backend::Subprocess(proc),
        check,
        started,
        do_invoke,
        &ext.manifest.id,
    )
}

/// 自检主体（步骤 ②–⑨），**后端无关**：子进程与 in-process 共用同一套判据，
/// 路由差异由 [`Backend`] 抹平（M9 B5）。
fn conformance_after_open(
    mut backend: Backend,
    mut check: Check,
    started: Instant,
    do_invoke: bool,
    expected_id: &str,
) -> ExitCode {
    let Some(init) = conformance_initialize(&mut backend, &mut check, expected_id) else {
        return summarize(check, started);
    };
    let Some(commands) = conformance_top_level(&mut backend, &mut check, expected_id) else {
        return summarize(check, started);
    };
    if conformance_fallback(&mut backend, &mut check, &init).is_none() {
        return summarize(check, started);
    }
    conformance_get_command(&mut backend, &mut check, &commands);
    conformance_get_items(&mut backend, &mut check, &commands, expected_id);
    conformance_invoke(&mut backend, &mut check, &commands, do_invoke);
    conformance_host_requests(&mut backend, &mut check, &init);
    conformance_close(backend, &mut check);
    summarize(check, started)
}

/// 步骤 ② initialize（§5 握手 + §5.3 版本协商）：失败时打印 stderr 末尾并返回 `None`。
fn conformance_initialize(
    backend: &mut Backend,
    check: &mut Check,
    expected_id: &str,
) -> Option<InitializeResult> {
    let init = match backend.initialize(PROTOCOL_VERSION, HOST_VERSION) {
        Ok(r) => r,
        Err(e) => {
            check.fail("2) initialize", e);
            let err = backend.stderr();
            if !err.trim().is_empty() {
                println!("     扩展 stderr 末尾：{}", tail(&err, 400));
            }
            return None;
        }
    };
    check.pass(
        "2) initialize",
        format!(
            "协议 {} · provider {} · frozen={} · has_fallback={}",
            init.protocol_version,
            init.provider.id,
            init.provider.frozen,
            init.provider.has_fallback
        ),
    );
    if init.provider.id != expected_id {
        check.warn(
            "2a) provider.id",
            format!(
                "`{}` 与清单 `{}` 不一致（宿主以清单为准并记警告，§7 规则注释）",
                init.provider.id, expected_id
            ),
        );
    }
    for cap in &init.capabilities {
        if !HOST_CAPABILITIES.contains(&cap.as_str()) {
            check.fail(
                "2b) capabilities",
                format!("自述能力 `{cap}` 不在宿主白名单内（§7.4 只会回 -32601）"),
            );
        }
    }
    Some(init)
}

/// 步骤 ③ top_level_commands（§6.1）+ 结构校验（§8.1 / §8.2）；
/// 请求失败或缺 `commands` 数组时返回 `None`。
fn conformance_top_level(
    backend: &mut Backend,
    check: &mut Check,
    expected_id: &str,
) -> Option<Vec<Value>> {
    let commands = match call_json(
        backend,
        METHOD_TOP_LEVEL_COMMANDS,
        serde_json::json!({}),
        process::TIMEOUT_TOP_LEVEL_COMMANDS,
    ) {
        Ok(v) => match v.get("commands").and_then(Value::as_array) {
            Some(list) => list.clone(),
            None => {
                check.fail("3) top_level", "result 缺少 `commands` 数组（§6.1）");
                return None;
            }
        },
        Err(e) => {
            check.fail("3) top_level", e);
            return None;
        }
    };
    if commands.is_empty() {
        check.warn("3) top_level", "空数组（合法，但首屏不会出现本扩展的命令）");
    } else {
        check.pass("3) top_level", format!("{} 条命令", commands.len()));
    }
    let mut structure: Vec<String> = Vec::new();
    for (index, item) in commands.iter().enumerate() {
        let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if id.trim().is_empty() {
            structure.push(format!("#{index} 缺 `id` 或 id 为空"));
        }
        if title.trim().is_empty() {
            structure.push(format!("`{id}` 缺 `title` 或 title 为空"));
        }
        match item.get("command") {
            None => structure.push(format!("`{id}` 缺必填字段 `command`（§8.1）")),
            Some(cmd) => match cmd.get("kind").and_then(Value::as_str) {
                // 注意：这里的 `invoke` / `page` 是 §8.2 `CommandRef.kind` 的判别值
                // （`{"kind":"invoke"}` / `{"kind":"page","page_id":…}`），**不是**
                // 协议方法名——不要替换成 `METHOD_INVOKE`（同形不同义，见 §1.3 与 §8.2）。
                Some("invoke") => {}
                Some("page") => {
                    let page_ok = cmd
                        .get("page_id")
                        .and_then(Value::as_str)
                        .is_some_and(|p| !p.trim().is_empty());
                    if !page_ok {
                        structure.push(format!("`{id}` 的 page 命令缺有效 `page_id`（§8.2）"));
                    }
                }
                Some(other) => structure.push(format!(
                    "`{id}` 的 `command.kind` = `{other}` 非法（只允许 invoke / page）"
                )),
                None => structure.push(format!("`{id}` 的 `command` 缺 `kind`")),
            },
        }
    }
    if structure.is_empty() {
        check.pass("3a) items", format!("{} 项字段齐全", commands.len()));
    } else {
        for issue in structure {
            check.fail("3a) items", issue);
        }
    }
    // 加固⑤（2026-11-22）：文件类扩展顶层命令 `section` 机检——N10 真机走查
    // 踩坑固化（sidecar 只设 section、宿主类别门控曾失配；断言反向锁数据
    // 质量：宿主 fallback 兜底仅容错、非契约）。**id 口径修正（2026-11-22
    // 核对轮）**：首方文件搜索扩展的实际 id 是 `com.ddrun.filesearch`
    // （sidecar manifest 与 `search.rs` 的 `EXT_ID` 一致）；初版误写成
    // `com.ddrun.search`（不存在）→ 断言恒不触发。调用方式（需先装配扩展
    // 目录，search 是 sidecar 不在 `builtin_specs`）：
    // `--conformance --extensions-dir <dir> --ext-id com.ddrun.filesearch`。
    // CI conformance smoke 未含 search 腿（装配链随收口评估）。
    if expected_id == FILES_EXT_ID {
        let no_section = count_blank_section(&commands);
        if no_section > 0 {
            check.fail(
                "3b) section",
                format!("{no_section} 条顶层命令缺非空 `section`（文件类扩展 N10 固化）"),
            );
        } else {
            check.pass(
                "3b) section",
                format!("{} 条顶层命令 section 齐全", commands.len()),
            );
        }
    }
    Some(commands)
}

/// 步骤 ④ fallback_commands（§6.2）—— 非空 ⟺ has_fallback；调用失败返回 `None`。
fn conformance_fallback(
    backend: &mut Backend,
    check: &mut Check,
    init: &InitializeResult,
) -> Option<Vec<Value>> {
    // ⚠️ `has_fallback=false` 时**跳过调用**：宿主按声明不会调用该方法，扩展不实现该分发臂
    // 是**合法**的（`dd-ext-sample` 即如此，清单 `has_fallback: false`）。旧实现无条件调用，
    // 把合法示例判成 `-32601` 红灯 —— 属「工具 ↔ 契约」判据不一致（2026-09-17 修）。
    let fallback = if !init.provider.has_fallback {
        check.pass(
            "4) fallback",
            "has_fallback=false → 宿主不调用该方法，跳过（§6.2）",
        );
        Vec::new()
    } else {
        match call_json(
            backend,
            METHOD_FALLBACK_COMMANDS,
            serde_json::json!({}),
            process::TIMEOUT_FALLBACK_COMMANDS,
        ) {
            Ok(v) => v
                .get("commands")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            Err(e) => {
                check.fail("4) fallback", e);
                return None;
            }
        }
    };
    if init.provider.has_fallback {
        if fallback_is_consistent(fallback.len(), init.provider.has_fallback) {
            check.pass(
                "4) fallback",
                format!(
                    "{} 条模板 · has_fallback={} · 一致",
                    fallback.len(),
                    init.provider.has_fallback
                ),
            );
        } else {
            check.fail(
                "4) fallback",
                format!(
                    "返回 {} 条但 has_fallback={} —— §6.2 要求两者一致（非空 ⟺ 具备兜底能力）",
                    fallback.len(),
                    init.provider.has_fallback
                ),
            );
        }
    }
    for item in &fallback {
        let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !title.contains("{query}") {
            check.warn(
                "4a) template",
                format!("兜底项 `{id}` 的 title 不含 `{{query}}`（§6.2 占位符约定在 title）"),
            );
        }
    }
    Some(fallback)
}

/// 步骤 ⑤ get_command（§6.4）—— 顶层 id 必须可复热，否则桩态点击必失败。
fn conformance_get_command(backend: &mut Backend, check: &mut Check, commands: &[Value]) {
    let mut not_reheatable: Vec<String> = Vec::new();
    for item in commands {
        let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        match call_json(
            backend,
            METHOD_GET_COMMAND,
            serde_json::json!({ "id": id }),
            process::TIMEOUT_GET_COMMAND,
        ) {
            Ok(v) => {
                let found = v.get("command").is_some_and(|c| !c.is_null());
                if !found {
                    not_reheatable.push(id.to_string());
                }
            }
            Err(e) => check.fail("5) get_command", format!("`{id}`：{e}")),
        }
    }
    if not_reheatable.is_empty() {
        check.pass(
            "5) get_command",
            format!("{} 个顶层 id 均可复热", commands.len()),
        );
    } else {
        check.fail(
            "5) get_command",
            format!(
                "以下顶层 id 返回 `command: null` —— 桩复热会失败：{}",
                not_reheatable.join(", ")
            ),
        );
    }
}

/// 步骤 ⑥ get_items（§6.3）—— 把每个 page 命令走一遍。
fn conformance_get_items(
    backend: &mut Backend,
    check: &mut Check,
    commands: &[Value],
    expected_id: &str,
) {
    let pages: Vec<String> = commands
        .iter()
        .filter_map(|item| {
            let cmd = item.get("command")?;
            if cmd.get("kind").and_then(Value::as_str) != Some("page") {
                return None;
            }
            cmd.get("page_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .collect();
    if pages.is_empty() {
        check.warn("6) get_items", "无 page 命令 —— 未覆盖嵌套页路径");
    } else {
        let mut problems: Vec<String> = Vec::new();
        for page_id in &pages {
            match call_json(
                backend,
                METHOD_GET_ITEMS,
                serde_json::json!({ "page_id": page_id }),
                process::TIMEOUT_GET_ITEMS,
            ) {
                Ok(v) => {
                    let items = match v.get("items").and_then(Value::as_array) {
                        Some(items) => items,
                        None => {
                            problems.push(format!("`{page_id}`：result 缺 `items` 数组（§6.3）"));
                            continue;
                        }
                    };
                    if v.get("has_more_items").and_then(Value::as_bool).is_none() {
                        problems.push(format!("`{page_id}`：result 缺布尔 `has_more_items`"));
                    }
                    if v.get("is_loading").and_then(Value::as_bool).is_none() {
                        problems.push(format!("`{page_id}`：result 缺布尔 `is_loading`"));
                    }
                    let blank = items
                        .iter()
                        .filter(|it| {
                            it.get("id")
                                .and_then(Value::as_str)
                                .is_none_or(|s| s.trim().is_empty())
                        })
                        .count();
                    if blank > 0 {
                        problems.push(format!("`{page_id}`：{blank} 项的 `id` 缺失或为空"));
                    }
                    // 加固⑤：文件类扩展 page items 同口径（section 非空；id 口径
                    // 同 3b 段——首方文件搜索扩展实为 `com.ddrun.filesearch`）。
                    if expected_id == FILES_EXT_ID {
                        let no_section = count_blank_section(items);
                        if no_section > 0 {
                            problems.push(format!(
                                "`{page_id}`：{no_section} 项缺非空 `section`（加固⑤ N10 固化）"
                            ));
                        }
                    }
                }
                Err(e) => problems.push(format!("`{page_id}`：{e}")),
            }
        }
        if problems.is_empty() {
            check.pass("6) get_items", format!("{} 个页结构合规", pages.len()));
        } else {
            for issue in problems {
                check.fail("6) get_items", issue);
            }
        }
    }
}

/// 步骤 ⑦ invoke（§6.5 + §8.3）—— 默认跳过（真实副作用）。
fn conformance_invoke(
    backend: &mut Backend,
    check: &mut Check,
    commands: &[Value],
    do_invoke: bool,
) {
    if do_invoke {
        match commands
            .first()
            .and_then(|item| item.get("id"))
            .and_then(Value::as_str)
        {
            Some(id) => {
                let params = serde_json::json!({
                    "id": id,
                    "sender": "top_level",
                    "context": { "query": "dd-run-conformance" }
                });
                match call_json(backend, METHOD_INVOKE, params, process::TIMEOUT_INVOKE) {
                    // 注意：`call` 已解开信封，直接拿内层 result 判 `kind`
                    // （**不是** `result.kind`——那正是漏检过的错误形状）。
                    Ok(v) => match command_result_kind(&v) {
                        Ok(kind) if RESULT_KINDS.contains(&kind) => {
                            check.pass("7) invoke", format!("`{id}` → {kind}"))
                        }
                        Ok(kind) => check.fail(
                            "7) invoke",
                            format!("返回的 `kind` = `{kind}` 不在 §8.3 的 8 种之内"),
                        ),
                        Err(issue) => check.fail("7) invoke", issue),
                    },
                    Err(e) => check.fail("7) invoke", format!("`{id}`：{e}")),
                }
            }
            None => check.warn("7) invoke", "无顶层命令可执行"),
        }
    } else {
        check.warn("7) invoke", "已跳过（有真实副作用；需要时加 --invoke）");
    }
}

/// 步骤 ⑧ host/* 反向请求（§7）—— dd-host 已自动应答（已声明回 {}，未声明回 -32601）。
fn conformance_host_requests(backend: &mut Backend, check: &mut Check, init: &InitializeResult) {
    let used = backend.drain_host_requests();
    if used.is_empty() {
        check.pass(
            "8) host/*",
            "本次未发起反向请求（扩展不需要 host 能力时属正常）",
        );
    } else {
        let mut names: Vec<String> = used.iter().filter_map(|msg| msg.method.clone()).collect();
        names.sort();
        names.dedup();
        let undeclared: Vec<String> = names
            .iter()
            .filter(|m| !init.capabilities.contains(m))
            .cloned()
            .collect();
        if undeclared.is_empty() {
            check.pass(
                "8) host/*",
                format!(
                    "{} 次反向请求：{}（均已声明）",
                    used.len(),
                    names.join(", ")
                ),
            );
        } else {
            check.fail(
                "8) host/*",
                format!(
                    "使用了未在 initialize 中声明的能力：{}（§7.4 会被回 -32601）",
                    undeclared.join(", ")
                ),
            );
        }
    }
}

/// 步骤 ⑨ close（§6.6）。
fn conformance_close(backend: Backend, check: &mut Check) {
    match backend.close() {
        Ok(()) => check.pass("9) close", "连接已优雅关闭"),
        Err(e) => check.fail("9) close", e),
    }
}

/// 输出结论并按失败数决定退出码。
fn summarize(check: Check, started: Instant) -> ExitCode {
    let ms = started.elapsed().as_millis();
    if check.failures == 0 {
        println!("\n✓ 一致性自检通过（{ms} ms）—— 该扩展可用于 dd-run");
        ExitCode::SUCCESS
    } else {
        println!("\n✗ 一致性自检失败：{} 项不合规（{ms} ms）", check.failures);
        ExitCode::FAILURE
    }
}

/// 取字符串末尾 `n` 个**字符**（诊断输出截断，避免刷屏）。
fn tail(text: &str, n: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= n {
        text.to_string()
    } else {
        chars[chars.len() - n..].iter().collect()
    }
}

/// 加固⑤：统计缺非空 `section` 的条目数（纯函数可单测——conformance 机检
/// 只锁 sidecar 数据质量；宿主 fallback 兜底规则仅容错非契约）。
fn count_blank_section(items: &[Value]) -> usize {
    items
        .iter()
        .filter(|it| {
            it.get("section")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M9 B5：内置 id 解析——命中返回规格；未知 id / 无 id → `None`。
    #[test]
    fn builtin_spec_resolves_only_known_ids() {
        let spec = builtin_spec_by_id(Some("com.ddrun.calc")).expect("calc 应为内置");
        assert_eq!(spec.id, "com.ddrun.calc");
        assert!(builtin_spec_by_id(Some("com.ddrun.nope")).is_none());
        assert!(builtin_spec_by_id(Some("com.example.sample")).is_none());
        assert!(builtin_spec_by_id(None).is_none());
    }

    /// M9 B5：in-process 后端对内置扩展跑通「握手 → 顶层命令 → 关闭」，
    /// 全程不 spawn 子进程（直驱 `serve_line`）。
    #[test]
    fn in_process_backend_conforms_on_builtin() {
        let spec = builtin_spec_by_id(Some("com.ddrun.calc")).expect("calc 应为内置");
        let mut backend = Backend::InProcess(InProcessExt::new(spec));

        let init = backend
            .initialize(PROTOCOL_VERSION, HOST_VERSION)
            .expect("in-process initialize");
        assert_eq!(init.protocol_version, "1.0");
        assert_eq!(init.provider.id, "com.ddrun.calc");

        let top = call_json(
            &mut backend,
            "top_level_commands",
            serde_json::json!({}),
            process::TIMEOUT_TOP_LEVEL_COMMANDS,
        )
        .expect("top_level_commands");
        assert!(
            top.get("commands").and_then(Value::as_array).is_some(),
            "应返回 commands 数组（§6.1）"
        );

        assert!(backend.stderr().is_empty(), "in-process 无子进程 stderr");
        assert!(backend.close().is_ok(), "in-process close 应成功（noop）");
    }

    /// M9 B5：`conformance` 对内置扩展端到端**走 in-process 分支**并返回成功。
    ///
    /// 给一个不存在的目录 + `explicit_dir=true`，证明内置分支在**扫描磁盘之前**短路
    /// （否则会因目录空/不存在而失败），即确实没有 spawn 子进程、没有扫盘。
    #[test]
    fn conformance_dispatch_routes_builtin_in_process() {
        let opts = ScanOptions {
            platform: manifest::current_platform().to_string(),
            host_version: HOST_VERSION.to_string(),
            home: manifest::home_dir().unwrap_or_default(),
        };
        let code = conformance(
            Path::new("no-such-dir-for-builtin"),
            &opts,
            true,
            false,
            Some("com.ddrun.calc"),
        );
        assert_eq!(
            code,
            ExitCode::SUCCESS,
            "内置 calc 的 in-process 自检应全绿"
        );
    }

    /// §6.2 一致性判据的四象限——两个「不一致」方向都必须被拦下。
    ///
    /// 该用例的存在理由：`--conformance` 首版把判据写反（`is_empty() ==
    /// has_fallback`），对**完全正确**的示例报了红。纯函数 + 单测消费掉这类反转。
    #[test]
    fn fallback_consistency_matrix() {
        assert!(
            fallback_is_consistent(1, true),
            "非空 + has_fallback → 一致"
        );
        assert!(fallback_is_consistent(0, false), "空 + 无兜底 → 一致");
        assert!(
            !fallback_is_consistent(1, false),
            "给了兜底项却没声明 has_fallback → 不一致"
        );
        assert!(
            !fallback_is_consistent(0, true),
            "声明了 has_fallback 却没给兜底项 → 不一致"
        );
    }

    /// §8.3 规定 `CommandResult` 恰 8 种 `kind`，且互不重复。
    #[test]
    fn result_kinds_cover_all_eight() {
        assert_eq!(RESULT_KINDS.len(), 8, "§8.3 CommandResult 共 8 种");
        let unique: std::collections::HashSet<&str> = RESULT_KINDS.iter().copied().collect();
        assert_eq!(unique.len(), 8, "8 种 kind 不得重复");
    }

    /// §6.5 的 `invoke` 形状判据——**单层才对**，双层必须被拦下并指名。
    ///
    /// 该用例的存在理由：首版自检器读 `v["result"]["kind"]`，与错误形状吻合，
    /// 于是对双层响应的扩展判了绿，直到真机 GUI 才报
    /// `非法 JSON-RPC 信封：missing field \`kind\``。
    #[test]
    fn invoke_result_must_be_single_wrapped() {
        let single = serde_json::json!({
            "kind": "ShowToast",
            "args": {"message": "hi", "duration_ms": 2000}
        });
        assert_eq!(command_result_kind(&single).unwrap(), "ShowToast");

        let double = serde_json::json!({
            "result": {"kind": "ShowToast", "args": {"message": "hi"}}
        });
        let err = command_result_kind(&double).unwrap_err();
        assert!(
            err.contains("多包了一层"),
            "双层必须被指名拦下，实得：{err}"
        );

        let no_kind = serde_json::json!({ "args": {} });
        assert!(command_result_kind(&no_kind).is_err(), "缺 kind 必须报错");

        for not_object in [serde_json::Value::Null, serde_json::json!("ShowToast")] {
            assert!(
                command_result_kind(&not_object).is_err(),
                "非对象必须报错：{not_object}"
            );
        }
    }

    /// 诊断截断按**字符**计数（中文不应被按字节截断成乱码）。
    #[test]
    fn tail_slices_by_chars() {
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("abc", 5), "abc");
        assert_eq!(tail("", 5), "");
        assert_eq!(tail("中文诊断日志", 2), "日志");
    }

    /// 加固⑤：缺 section 计数（缺失 / 空白 / null 三形态；非空不计）。
    #[test]
    fn b5_count_blank_section_shapes() {
        assert_eq!(
            count_blank_section(&[serde_json::json!({"section": "文件"})]),
            0
        );
        assert_eq!(
            count_blank_section(&[serde_json::json!({}), serde_json::json!({"section": "  "})]),
            2,
            "缺失 + 纯空白均计"
        );
        assert_eq!(
            count_blank_section(&[serde_json::json!({"section": null})]),
            1
        );
    }

    /// 加固⑤ 防漂移：门控用的 `FILES_EXT_ID` 必须与仓库内 sidecar 清单
    /// 的 `id` 逐字一致（初版误写 `com.ddrun.search` → 断言恒不触发）。
    #[test]
    fn b5_files_ext_id_matches_sidecar_manifest() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/extensions.d/com.ddrun.filesearch.json"
        );
        let text = std::fs::read_to_string(path).expect("sidecar 清单应存在（仓库内）");
        let v: Value = serde_json::from_str(&text).expect("清单应为合法 JSON");
        assert_eq!(
            v.get("id").and_then(Value::as_str),
            Some(FILES_EXT_ID),
            "清单 id 与 conformance 门控常量漂移"
        );
    }
}
