//! 常驻工作线程样板（R-05 降级口径统一）。
//!
//! `clipboard_worker` / `open_worker` / `recent_icons` 三个常驻工作线程都需要：
//! 建请求/结果通道 → 命名线程消费请求并回传结果 → 线程创建失败时
//! `log::error!` 并把发送端降级为 `None`（调用方据此提示失败或回落占位）。
//! 本模块只收敛这套通道/线程/失败降级样板，请求/结果类型与执行逻辑仍归各
//! 模块所有。

use std::sync::mpsc::{self, Receiver, Sender};

/// 启动一个命名工作线程，返回 `(请求发送端, 结果接收端)`。
///
/// - `name`：线程名（如 `dd-clipboard`），便于日志/调试定位；
/// - `label`：中文模块名，用于线程创建失败日志；
/// - `degrade_note`：失败日志后缀，说明降级表现（可为空）；
/// - `loop_fn`：线程主体（通常是对应模块的 `run_worker_loop` 闭包）。
///
/// 线程创建失败（R-05 降级口径）→ `log::error!` 后请求发送端为 `None`，
/// 结果接收端恒可用（空）。
pub(crate) fn spawn_named<Req, Out>(
    name: &str,
    label: &str,
    degrade_note: &str,
    loop_fn: impl FnOnce(Receiver<Req>, Sender<Out>) + Send + 'static,
) -> (Option<Sender<Req>>, Receiver<Out>)
where
    Req: Send + 'static,
    Out: Send + 'static,
{
    let (req_tx, req_rx) = mpsc::channel::<Req>();
    let (out_tx, out_rx) = mpsc::channel::<Out>();
    match std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || loop_fn(req_rx, out_tx))
    {
        Ok(_handle) => (Some(req_tx), out_rx),
        Err(e) => {
            log::error!("[dd-gui] {label}工作线程创建失败：{e}{degrade_note}");
            (None, out_rx)
        }
    }
}

/// 通用工作线程消费循环：逐条消费请求并回传结果；请求端全部 drop（进程退出
/// 或线程关闭）或结果接收端已关闭（UI 端退出中）后自然退出。
pub(crate) fn run_worker_loop<Req, Out>(
    rx: Receiver<Req>,
    out_tx: Sender<Out>,
    mut handle: impl FnMut(Req) -> Out,
) {
    for req in rx.iter() {
        let outcome = handle(req);
        if out_tx.send(outcome).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::run_worker_loop;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};

    /// 通用循环：请求按序处理并回传结果，请求端 drop 后线程自然退出。
    #[test]
    fn run_worker_loop_roundtrips_in_order_and_exits_on_close() {
        let (req_tx, req_rx) = mpsc::channel::<i32>();
        let (out_tx, out_rx) = mpsc::channel::<i32>();
        let handle = std::thread::spawn(move || {
            run_worker_loop(req_rx, out_tx, |value| value * 2);
        });
        req_tx.send(1).unwrap();
        req_tx.send(2).unwrap();
        drop(req_tx);
        assert_eq!(out_rx.recv().unwrap(), 2);
        assert_eq!(out_rx.recv().unwrap(), 4);
        assert!(out_rx.recv().is_err(), "请求端关闭后循环应退出并释放发送端");
        handle.join().unwrap();
    }

    /// 结果接收端先关闭：循环在下一次回传失败时退出，不再消费后续请求。
    #[test]
    fn run_worker_loop_stops_when_result_receiver_closed() {
        let processed = Arc::new(AtomicUsize::new(0));
        let (req_tx, req_rx) = mpsc::channel::<i32>();
        let (out_tx, out_rx) = mpsc::channel::<i32>();
        drop(out_rx);
        let count = Arc::clone(&processed);
        let handle = std::thread::spawn(move || {
            run_worker_loop(req_rx, out_tx, move |value| {
                count.fetch_add(1, Ordering::SeqCst);
                value + 1
            });
        });
        req_tx.send(7).unwrap();
        req_tx.send(8).unwrap();
        // 关掉请求端保证循环必然退出；若回传失败没有 break，后续请求也会被消费。
        drop(req_tx);
        handle.join().unwrap();
        assert_eq!(processed.load(Ordering::SeqCst), 1, "回传失败后应停止消费");
    }
}
