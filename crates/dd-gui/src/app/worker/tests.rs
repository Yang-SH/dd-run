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
