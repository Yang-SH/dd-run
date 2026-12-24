//! 测试共享夹具（仅 `cfg(test)` 编译）：应用构造器与死进程桩。

use crate::app::PaletteApp;
use crate::state::PanelItem;
use crate::tray::TrayEvent;
use dd_host::cache::ColdStartTimer;
use dd_host::manifest::{Entry, LoadedExtension, Manifest};
use dd_host::process::ExtensionProcess;
use dd_protocol::model::CommandRef;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

/// 构造指定 ext_id + 命令的列表项。
pub(crate) fn item_with(ext_id: &str, command: CommandRef) -> PanelItem {
    PanelItem {
        ext_id: ext_id.to_string(),
        command,
        ..PanelItem::new("x")
    }
}

// ── 夹具 ───────────────────────────────────────────────

/// 构造「立即退出（exit 1）」的扩展进程夹具（A8 崩溃 / A10 拉取失败回路）。
/// 与 `dd-host/tests/roundtrip.rs::stdout_eof_is_reported_as_process_exited` 同款约定。
pub(crate) fn dying_ext(id: &str) -> LoadedExtension {
    let (command, args): (String, Vec<String>) = if cfg!(windows) {
        (
            "cmd.exe".to_string(),
            vec!["/c".to_string(), "exit 1".to_string()],
        )
    } else {
        (
            "/bin/sh".to_string(),
            vec!["-c".to_string(), "exit 1".to_string()],
        )
    };
    LoadedExtension {
        manifest: Manifest {
            schema_version: "1.0".to_string(),
            id: id.to_string(),
            name: "Dying".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            author: String::new(),
            license: String::new(),
            homepage: String::new(),
            icon: None,
            entry: Entry {
                command: command.clone(),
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
    }
}

/// 已退出的**子进程客户端**（M9 起进程池持 [`ExtClient`]，供保活集/复热链路夹具）。
pub(crate) fn dying_client(id: &str) -> crate::ext_client::ExtClient {
    crate::ext_client::ExtClient::Subprocess(dying_process(id))
}

/// spawn 一个已退出的进程（返回前等待其确实退出，确保 refresh_health / poll 稳定检测）。
pub(crate) fn dying_process(id: &str) -> ExtensionProcess {
    exiting_process(id, 1)
}

/// 构造「立即以指定退出码退出」的扩展进程（doc_contract §11 锚点：
/// 1 = 崩溃口径（`dying_process` 同款），0 = EOF/正常退出口径）。
pub(crate) fn exiting_ext(id: &str, code: i32) -> LoadedExtension {
    let (command, args): (String, Vec<String>) = if cfg!(windows) {
        (
            "cmd.exe".to_string(),
            vec!["/c".to_string(), format!("exit {code}")],
        )
    } else {
        (
            "/bin/sh".to_string(),
            vec!["-c".to_string(), format!("exit {code}")],
        )
    };
    LoadedExtension {
        manifest: Manifest {
            schema_version: "1.0".to_string(),
            id: id.to_string(),
            name: "Exiting".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            author: String::new(),
            license: String::new(),
            homepage: String::new(),
            icon: None,
            entry: Entry {
                command: command.clone(),
                args,
                env: Default::default(),
                cwd: None,
            },
            frozen: true,
            capabilities: vec![],
            platforms: None,
            min_host_version: None,
        },
        path: PathBuf::from("exiting.json"),
        dir: PathBuf::from("."),
        command: PathBuf::from(command),
        cwd: PathBuf::from("."),
    }
}

/// spawn 并等待其以 `code` 退出（与 `dying_process` 同款等待约定）。
pub(crate) fn exiting_process(id: &str, code: i32) -> ExtensionProcess {
    let mut proc = ExtensionProcess::spawn(&exiting_ext(id, code)).expect("spawn 指定退出码的进程");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !proc.has_exited() {
        if std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    proc
}

/// 不依赖真实扩展 / 聚合的 PaletteApp（空 channel 注入）。
pub(crate) fn make_app() -> PaletteApp {
    make_app_with_settings(crate::settings::Settings::default())
}

/// 隔离开发机的真实 `%APPDATA%\Microsoft\Windows\Recent`：空查询首屏会尾追最近
/// 文件条目（N11），数量随本机 Recent 目录内容变化——有 `.lnk` 的开发机上，
/// 断言「可见行数」的用例（如 `aggregate_job` 的流式到达用例，期望 3 得 5）会
/// 成批假红，CI 的空目录则绿。这里预先注入一份空快照（30 s TTL 内复用），
/// 让计数只取决于用例自己塞的项；需要验证条目形状的用例直接调
/// [`crate::aggregator::recent_file_item`] / `enumerate_recent`。
fn isolate_real_recents(app: &mut PaletteApp) {
    app.pool_mut().recent_cache = Some((std::time::Instant::now(), Vec::new()));
}

/// 指定 Settings 的 PaletteApp（N4：验证 warm 保活容量等配置在构造点被消费；
/// 同 `make_app` 空 channel 注入，不触真实扩展 / 聚合 / 落盘）。
pub(crate) fn make_app_with_settings(settings: crate::settings::Settings) -> PaletteApp {
    let (_ttx, tray_rx) = mpsc::channel::<TrayEvent>();
    let (_atx, agg_rx) = mpsc::channel::<crate::app::aggregate_job::AggregateEvent>();
    let mut app = PaletteApp::new(
        crate::hotkey::HotkeyThread::dummy(),
        tray_rx,
        Arc::new(AtomicBool::new(false)),
        agg_rx,
        ColdStartTimer::new(),
        None,
        settings,
        Arc::new(AtomicBool::new(false)),
        crate::fast_path::FastCtx::new(Arc::new(AtomicBool::new(false))),
    );
    isolate_real_recents(&mut app);
    app
}

/// 指定热键事件通道的 PaletteApp（R-15：外部注入 `ReRegistered` / `Died`
/// 驱动 `poll_hotkey` 状态位流转，不触真实 `RegisterHotKey`）。
pub(crate) fn make_app_with(hotkey_rx: mpsc::Receiver<crate::hotkey::HotkeyEvent>) -> PaletteApp {
    let (_ttx, tray_rx) = mpsc::channel::<TrayEvent>();
    let (_atx, agg_rx) = mpsc::channel::<crate::app::aggregate_job::AggregateEvent>();
    let mut app = PaletteApp::new(
        crate::hotkey::HotkeyThread::for_events(hotkey_rx),
        tray_rx,
        Arc::new(AtomicBool::new(false)),
        agg_rx,
        ColdStartTimer::new(),
        None,
        crate::settings::Settings::default(),
        Arc::new(AtomicBool::new(false)),
        crate::fast_path::FastCtx::new(Arc::new(AtomicBool::new(false))),
    );
    isolate_real_recents(&mut app);
    app
}

/// headless egui Context（无窗口/渲染后端，仅供 request_repaint 等无副作用调用）。
pub(crate) fn ctx() -> egui::Context {
    let ctx = egui::Context::default();
    // T-01：注册 semibold 别名，避免测试用命名族时未绑定 panic；普通单测
    // 不置 ready，保持 semibold() = regular，避免跨测试全局状态污染。
    crate::platform::install_test_fonts(&ctx, false);
    ctx
}
