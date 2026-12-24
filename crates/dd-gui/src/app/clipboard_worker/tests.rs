use super::{run_worker_loop, ClipboardOrigin, ClipboardOutcome, ClipboardRequest};
use std::sync::mpsc;

/// R-07：请求入队 → 工作线程消费 → 成功/失败结果回传 UI 线程
/// （假写入注入：含 "bad" 触发失败、其余成功）；origin 原样透传
/// （扩展写入 vs 宿主内部复制的 toast 口径不同）。
#[test]
fn r07_clipboard_worker_roundtrip() {
    let (req_tx, req_rx) = mpsc::channel::<ClipboardRequest>();
    let (out_tx, out_rx) = mpsc::channel::<ClipboardOutcome>();
    let handle = std::thread::spawn(move || {
        run_worker_loop(req_rx, out_tx, |text| {
            if text == "bad" {
                Err("clipboard busy".to_string())
            } else {
                Ok(())
            }
        })
    });

    req_tx
        .send(ClipboardRequest {
            ext_id: "ext.a".into(),
            text: "hello 剪贴板".into(),
            origin: ClipboardOrigin::Extension,
        })
        .unwrap();
    req_tx
        .send(ClipboardRequest {
            ext_id: "ext.b".into(),
            text: "bad".into(),
            origin: ClipboardOrigin::Host,
        })
        .unwrap();
    drop(req_tx); // 关闭请求端 → 工作线程自然退出

    match out_rx.recv().unwrap() {
        ClipboardOutcome::Written {
            ext_id,
            len,
            origin,
        } => {
            assert_eq!(ext_id, "ext.a");
            assert_eq!(len, "hello 剪贴板".len(), "成功结果携带实际字节数");
            assert_eq!(origin, ClipboardOrigin::Extension, "扩展来源透传");
        }
        ClipboardOutcome::Failed { .. } => panic!("成功写入不应回传 Failed"),
    }
    match out_rx.recv().unwrap() {
        ClipboardOutcome::Failed {
            ext_id,
            error,
            origin,
        } => {
            assert_eq!(ext_id, "ext.b");
            assert_eq!(error, "clipboard busy");
            assert_eq!(origin, ClipboardOrigin::Host, "宿主来源透传");
        }
        ClipboardOutcome::Written { .. } => panic!("失败写入不应回传 Written"),
    }

    handle.join().unwrap(); // 请求端 drop 后循环退出（常驻线程可终止）
}
