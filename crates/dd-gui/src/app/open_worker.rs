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

use std::sync::mpsc::{self, Receiver, Sender};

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
    let (req_tx, req_rx) = mpsc::channel::<OpenRequest>();
    let (out_tx, out_rx) = mpsc::channel::<OpenOutcome>();
    match std::thread::Builder::new()
        .name("dd-open".into())
        .spawn(move || run_worker_loop(req_rx, out_tx, run))
    {
        Ok(_handle) => (Some(req_tx), out_rx),
        Err(e) => {
            log::error!("[dd-gui] 打开工作线程创建失败：{e}");
            (None, out_rx)
        }
    }
}

/// 工作线程主循环（执行函数可注入，单测用假实现）：逐条消费请求、执行、把
/// 结果与原任务一并回传 UI 线程；请求端全部 drop（进程退出中）后自然退出。
pub(crate) fn run_worker_loop(
    rx: Receiver<OpenRequest>,
    out_tx: Sender<OpenOutcome>,
    run: impl Fn(&OpenTask) -> Result<(), String>,
) {
    for req in rx.iter() {
        let result = run(&req.0);
        let outcome = OpenOutcome {
            task: req.0,
            result,
        };
        // UI 端已关闭（进程退出中）时丢弃结果即可，不算错误
        if out_tx.send(outcome).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// 任务分类：路径型（含日志目录）/ http(s) URL / 管理员运行 各走正确入口。
    #[test]
    fn task_backend_routes_each_kind() {
        let path_tasks = [
            OpenTask::RecentFile {
                path: r"C:\x.txt".into(),
            },
            OpenTask::HostFileUrl {
                source: "com.ddrun.search".into(),
                path: r"C:\x.txt".into(),
            },
            OpenTask::CustomPath {
                keyword: "proj".into(),
                path: r"C:\proj".into(),
            },
            OpenTask::DirectPath {
                path: r"C:\proj".into(),
            },
            OpenTask::LogsDir {
                dir: r"C:\logs".into(),
            },
        ];
        for t in &path_tasks {
            assert_eq!(
                t.backend(),
                OpenBackend::Path,
                "应走 ShellExecute open：{t:?}"
            );
            assert!(
                !t.target().is_empty(),
                "目标串不得丢失（日志/失败定位依赖）：{t:?}"
            );
        }
        let web = OpenTask::HostWebUrl {
            source: "com.ddrun.websearch".into(),
            url: "https://example.com/?q=1".into(),
        };
        assert_eq!(web.backend(), OpenBackend::Url, "http(s) 走默认浏览器");
        assert_eq!(web.target(), "https://example.com/?q=1");
        let admin = OpenTask::RunAsAdmin {
            path: r"C:\app\a.exe".into(),
        };
        assert_eq!(admin.backend(), OpenBackend::Admin, "管理员运行走 runas");
        assert_eq!(admin.target(), r"C:\app\a.exe");
    }

    /// 执行在工作线程而非调用线程：假实现阻塞在 gate 上时调用方 `send` 立即
    /// 返回、结果尚未产生；放行后成功/失败结果按序回传，任务原样携带。
    #[test]
    fn open_runs_off_caller_thread_and_roundtrips_outcomes() {
        let (req_tx, req_rx) = mpsc::channel::<OpenRequest>();
        let (out_tx, out_rx) = mpsc::channel::<OpenOutcome>();
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let handle = std::thread::spawn(move || {
            run_worker_loop(req_rx, out_tx, |task| {
                let _ = gate_rx.recv();
                if task.target().ends_with("bad.txt") {
                    Err("ShellExecuteW = 2".to_string())
                } else {
                    Ok(())
                }
            })
        });

        let ok_task = OpenTask::RecentFile {
            path: r"C:\Users\Demo\提示词.txt".into(),
        };
        req_tx
            .send(OpenRequest(ok_task.clone()))
            .expect("入队不得被阻塞中的打开动作拖住");
        assert!(
            out_rx.recv_timeout(Duration::from_millis(50)).is_err(),
            "打开动作阻塞时调用方不应收到提前结果（证实在工作线程执行）"
        );
        gate_tx.send(()).unwrap();
        let ok = out_rx.recv().unwrap();
        assert_eq!(ok.task, ok_task, "成功结果原样携带任务");
        assert!(ok.result.is_ok());

        let err_task = OpenTask::HostFileUrl {
            source: "com.ddrun.search".into(),
            path: r"C:\Users\Demo\bad.txt".into(),
        };
        req_tx.send(OpenRequest(err_task.clone())).unwrap();
        gate_tx.send(()).unwrap();
        let err = out_rx.recv().unwrap();
        assert_eq!(err.task, err_task, "失败结果原样携带任务（供 toast 归因）");
        assert_eq!(err.result.unwrap_err(), "ShellExecuteW = 2");

        drop(req_tx); // 关闭请求端 → 工作线程自然退出
        handle.join().unwrap();
    }

    /// spawn 出的真实通道：注入假执行验证请求 → 结果闭环（不触真实系统入口）。
    #[test]
    fn spawn_with_fake_open_roundtrip() {
        let (tx, rx) = spawn_with(|task| match task {
            OpenTask::HostWebUrl { .. } => Err("no browser".to_string()),
            _ => Ok(()),
        });
        let tx = tx.expect("工作线程应创建成功");
        tx.send(OpenRequest(OpenTask::LogsDir {
            dir: r"C:\tmp\logs".into(),
        }))
        .unwrap();
        tx.send(OpenRequest(OpenTask::HostWebUrl {
            source: "custom".into(),
            url: "https://example.com".into(),
        }))
        .unwrap();
        drop(tx);
        let ok = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(ok.result.is_ok());
        let err = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(err.result.unwrap_err(), "no browser");
    }
}
