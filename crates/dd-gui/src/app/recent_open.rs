//! 最近文件打开常驻工作线程（2026-12-22 真机反馈：最近文件打开 txt 会卡一下）。
//!
//! 根因：`open_recent_file` 原在 UI 线程同步调用 `platform::open_path`
//!（`ShellExecuteW(verb="open")`）。Windows 11 的 `.txt` 默认关联到 Store 版
//! 记事本（AppX 激活），实测冷启 `ShellExecuteW` 耗时 400–500ms 以上，期间
//! egui 帧循环被顶住，面板表现为「点下去僵一会儿才消失」。与 2026-12-03 应用
//! 激活修复（先收起面板 + 后台执行）同口径：本模块把打开动作移出 UI 线程，
//! 调用方入队后立即收起面板；失败经 outcome 回传，由 `poll_recent_open` 重新
//! 唤起面板并复用 `toast.recent_open_fail` 报错（R-16 失败不静默）。
//!
//! 线程创建失败对齐 R-05 降级口径：`log::error!` 后发送端为 `None`，调用方
//! 不收起面板并直接提示失败（不阻塞、不静默）。

use std::sync::mpsc::{self, Receiver, Sender};

/// 一条待打开的最近文件请求（UI 线程 → 工作线程）。
pub(crate) struct RecentOpenRequest {
    pub(crate) path: String,
}

/// 打开结果（工作线程 → UI 线程）。
pub(crate) struct RecentOpenOutcome {
    pub(crate) path: String,
    pub(crate) result: Result<(), String>,
}

/// 启动常驻工作线程，返回 (请求发送端, 结果接收端)。
///
/// 线程创建失败（R-05 降级口径）→ 发送端为 `None`（调用方提示失败并保持面板
/// 可见），接收端恒可用（空）。
pub(crate) fn spawn() -> (
    Option<Sender<RecentOpenRequest>>,
    Receiver<RecentOpenOutcome>,
) {
    spawn_with(crate::platform::open_path)
}

/// 可注入打开实现（单测不触真实 Shell）。
fn spawn_with(
    open: impl Fn(&str) -> Result<(), String> + Send + 'static,
) -> (
    Option<Sender<RecentOpenRequest>>,
    Receiver<RecentOpenOutcome>,
) {
    let (req_tx, req_rx) = mpsc::channel::<RecentOpenRequest>();
    let (out_tx, out_rx) = mpsc::channel::<RecentOpenOutcome>();
    match std::thread::Builder::new()
        .name("dd-recent-open".into())
        .spawn(move || run_worker_loop(req_rx, out_tx, open))
    {
        Ok(_handle) => (Some(req_tx), out_rx),
        Err(e) => {
            log::error!("[dd-gui] 最近文件打开工作线程创建失败：{e}");
            (None, out_rx)
        }
    }
}

/// 工作线程主循环（打开函数可注入，单测用假打开）：逐条消费请求、执行、
/// 把结果回传 UI 线程；请求端全部 drop（进程退出中）后自然退出。
pub(crate) fn run_worker_loop(
    rx: Receiver<RecentOpenRequest>,
    out_tx: Sender<RecentOpenOutcome>,
    open: impl Fn(&str) -> Result<(), String>,
) {
    for req in rx.iter() {
        let result = open(&req.path);
        let outcome = RecentOpenOutcome {
            path: req.path,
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

    /// 打开动作在工作线程执行（不阻塞调用方）：假打开阻塞在 gate 上时
    /// `send` 仍立即返回、结果尚未产生；放行后成功/失败结果按序回传，路径原样携带。
    #[test]
    fn open_runs_off_caller_thread_and_roundtrips_outcomes() {
        let (req_tx, req_rx) = mpsc::channel::<RecentOpenRequest>();
        let (out_tx, out_rx) = mpsc::channel::<RecentOpenOutcome>();
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let handle = std::thread::spawn(move || {
            run_worker_loop(req_rx, out_tx, |path| {
                let _ = gate_rx.recv();
                if path.ends_with("bad.txt") {
                    Err("ShellExecuteW = 2".to_string())
                } else {
                    Ok(())
                }
            })
        });

        req_tx
            .send(RecentOpenRequest {
                path: r"C:\Users\Demo\提示词.txt".into(),
            })
            .unwrap();
        assert!(
            out_rx.recv_timeout(Duration::from_millis(50)).is_err(),
            "打开动作阻塞时调用方不应被同步拖住（无结果提前回流）"
        );
        gate_tx.send(()).unwrap();
        let ok = out_rx.recv().unwrap();
        assert_eq!(ok.path, r"C:\Users\Demo\提示词.txt");
        assert!(ok.result.is_ok());

        req_tx
            .send(RecentOpenRequest {
                path: r"C:\Users\Demo\bad.txt".into(),
            })
            .unwrap();
        gate_tx.send(()).unwrap();
        let err = out_rx.recv().unwrap();
        assert_eq!(err.path, r"C:\Users\Demo\bad.txt");
        assert_eq!(err.result.unwrap_err(), "ShellExecuteW = 2");

        drop(req_tx); // 关闭请求端 → 工作线程自然退出
        handle.join().unwrap();
    }

    /// spawn 出的真实通道：注入假打开验证请求 → 结果闭环（不触真实 Shell）。
    #[test]
    fn spawn_with_fake_open_roundtrip() {
        let (tx, rx) = spawn_with(|_path| Ok(()));
        let tx = tx.expect("工作线程应创建成功");
        tx.send(RecentOpenRequest {
            path: r"C:\tmp\a.md".into(),
        })
        .unwrap();
        drop(tx);
        let out = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(out.path, r"C:\tmp\a.md");
        assert!(out.result.is_ok());
    }
}
