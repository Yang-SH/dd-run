//! 宿主「打开」动作常驻工作线程（2026-12-22 真机反馈：最近文件打开 txt 卡一顿）。
//!
//! 根因：宿主多个打开入口原在 UI 线程同步调用 `ShellExecuteW` / `webbrowser::open`。
//! Windows 11 的 `.txt` 默认关联到 Store 版记事本（AppX 激活），实测冷启
//! `ShellExecuteW` 耗时 450ms 上下，期间 egui 帧循环被顶住，面板表现为「按下去
//! 僵一会儿才消失」。同类排查后一并迁入本线程的入口：
//! - `recent:` 最近文件（`open_recent_file`）；
//! - `host/open_url` 的 `file://`（文件搜索回车「打开」）与 `http(s)`（浏览器）；
//! - `custom:` / `direct:` 自定义直达命令（URL / 路径）；
//! - 诊断「打开日志目录」；
//! - 右键菜单「以管理员身份运行」（`ShellExecuteW(verb="runas")`，UAC 期间不冻 UI）。
//!
//! 设计：单个常驻工作线程 `dd-open` 顺序消费请求；UI 线程只入队并立即返回（最近
//! 文件 / 自定义直达还会先收起面板，与 2026-12-03 应用激活修复同口径）。结果经
//! channel 回传，由 `PaletteApp::poll_open_worker` 在 `logic()` 消费：成功记日志；
//! 失败重新唤起面板（若已隐藏）并弹对应错误 toast（R-16 失败不静默）。
//!
//! 线程创建失败对齐 R-05 降级口径：`log::error!` 后发送端为 `None`，调用方直接
//! 提示失败（最近文件/自定义直达不收起面板），不阻塞、不静默。

use std::sync::mpsc::{Receiver, Sender};

/// 一条宿主打开的语义任务（入参在入队前已完成校验/分类；工作线程只执行）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OpenTask {
    /// 最近文件条目（`recent:<路径>`）。
    RecentFile { path: String },
    /// 扩展 `host/open_url` 的 `file://` 分支（已解析为本地路径；`source` 溯源）。
    HostFileUrl { source: String, path: String },
    /// 扩展/自定义/直达的 `http(s)` 分支（已过 S-03 scheme 白名单）。
    HostWebUrl { source: String, url: String },
    /// `custom:{keyword}` 路径型自定义命令（`path` 已确认存在）。
    CustomPath { keyword: String, path: String },
    /// `direct:<路径>` 路径型直达条目。
    DirectPath { path: String },
    /// 设置页「打开日志目录」。
    LogsDir { dir: String },
    /// 右键「以管理员身份运行」。
    RunAsAdmin { path: String },
}

/// 执行后端（纯分类，单测锚点）：决定工作线程调用哪个系统入口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenBackend {
    /// `platform::open_path`（`ShellExecuteW(verb="open")`）。
    Path,
    /// `webbrowser::open`（系统默认浏览器）。
    Url,
    /// `platform::run_as_admin`（`ShellExecuteW(verb="runas")`）。
    Admin,
}

impl OpenTask {
    /// 该任务走哪个系统入口。
    pub(crate) fn backend(&self) -> OpenBackend {
        match self {
            OpenTask::RecentFile { .. }
            | OpenTask::HostFileUrl { .. }
            | OpenTask::CustomPath { .. }
            | OpenTask::DirectPath { .. }
            | OpenTask::LogsDir { .. } => OpenBackend::Path,
            OpenTask::HostWebUrl { .. } => OpenBackend::Url,
            OpenTask::RunAsAdmin { .. } => OpenBackend::Admin,
        }
    }

    /// 目标串（路径 / URL），用于日志与失败定位。
    pub(crate) fn target(&self) -> &str {
        match self {
            OpenTask::RecentFile { path }
            | OpenTask::HostFileUrl { path, .. }
            | OpenTask::CustomPath { path, .. }
            | OpenTask::DirectPath { path }
            | OpenTask::RunAsAdmin { path } => path,
            OpenTask::HostWebUrl { url, .. } => url,
            OpenTask::LogsDir { dir } => dir,
        }
    }

    /// 在工作线程执行真实的系统打开动作。
    pub(crate) fn execute(&self) -> Result<(), String> {
        match self.backend() {
            OpenBackend::Path => crate::platform::open_path(self.target()),
            OpenBackend::Url => webbrowser::open(self.target())
                .map(|_| ())
                .map_err(|e| e.to_string()),
            OpenBackend::Admin => crate::platform::run_as_admin(self.target()),
        }
    }
}

/// 一条待执行的打开任务（UI 线程 → 工作线程）。
pub(crate) struct OpenRequest(pub(crate) OpenTask);

/// 打开结果（工作线程 → UI 线程）。
pub(crate) struct OpenOutcome {
    pub(crate) task: OpenTask,
    pub(crate) result: Result<(), String>,
}

/// 启动常驻工作线程，返回 (请求发送端, 结果接收端)。
///
/// 线程创建失败（R-05 降级口径）→ 发送端为 `None`（调用方直接提示失败），
/// 接收端恒可用（空）。
pub(crate) fn spawn() -> (Option<Sender<OpenRequest>>, Receiver<OpenOutcome>) {
    spawn_with(OpenTask::execute)
}

/// 可注入执行实现（单测不触真实 Shell / 浏览器）。
fn spawn_with(
    run: impl Fn(&OpenTask) -> Result<(), String> + Send + 'static,
) -> (Option<Sender<OpenRequest>>, Receiver<OpenOutcome>) {
    crate::app::worker::spawn_named("dd-open", "打开", "", move |req_rx, out_tx| {
        run_worker_loop(req_rx, out_tx, run)
    })
}

/// 工作线程主循环（执行函数可注入，单测用假实现）：逐条消费请求、执行、把
/// 结果与原任务一并回传 UI 线程；请求端全部 drop（进程退出中）后自然退出。
pub(crate) fn run_worker_loop(
    rx: Receiver<OpenRequest>,
    out_tx: Sender<OpenOutcome>,
    run: impl Fn(&OpenTask) -> Result<(), String>,
) {
    crate::app::worker::run_worker_loop(rx, out_tx, move |req| {
        let result = run(&req.0);
        OpenOutcome {
            task: req.0,
            result,
        }
    });
}

#[cfg(test)]
mod tests;
