use super::*;
use crate::test_support::{ctx, make_app};
use std::sync::mpsc;

/// 在途时重复触发 no-op（真实拉取不能进测试——curl 会打真网络；
/// 去重逻辑本身极简，这里只验证状态位）。
#[test]
fn poll_consumes_result_and_clears_inflight() {
    let mut app = make_app();
    let c = ctx();
    // Disconnected（发送端已弃）→ 清位、不出 toast
    let (tx, rx) = mpsc::channel::<UpdateStatus>();
    drop(tx);
    app.view.update_rx = Some(rx);
    app.poll_update_check(&c);
    assert!(app.view.update_rx.is_none(), "断开通道应清位");

    // Empty（仍在途）→ 保留（注意：`_` 模式会立即 drop 发送端——须命名保活）
    let (_tx_keep, rx) = mpsc::channel::<UpdateStatus>();
    app.view.update_rx = Some(rx);
    app.poll_update_check(&c);
    assert!(app.view.update_rx.is_some(), "空轮询应保持在途");
}

// ── O17：下载编排轮询 ────────────────────────────────────────────────────

/// 进度消息保持通道 + 置进行位；终态清位（下载线程两段发送的消费语义）。
#[test]
fn poll_keeps_channel_on_progress_and_clears_on_terminal() {
    let mut app = make_app();
    let c = ctx();
    let (tx, rx) = mpsc::channel::<UpdateStatus>();
    app.view.update_rx = Some(rx);
    tx.send(UpdateStatus::Downloading).unwrap();
    app.poll_update_check(&c);
    assert!(app.view.update_rx.is_some(), "进度消息不清通道");
    assert!(app.view.update_downloading, "进行位置位");

    tx.send(UpdateStatus::VerifyFailed("模拟失败".into()))
        .unwrap();
    app.poll_update_check(&c);
    assert!(app.view.update_rx.is_none(), "终态清通道");
    assert!(!app.view.update_downloading, "进行位清零");
}

/// Available 结果留存版本号供下载按钮；UpToDate 清空。
#[test]
fn poll_retains_available_version_for_download_button() {
    let mut app = make_app();
    let c = ctx();
    let (tx, rx) = mpsc::channel::<UpdateStatus>();
    app.view.update_rx = Some(rx);
    tx.send(UpdateStatus::Available {
        version: "9.9.9".into(),
    })
    .unwrap();
    app.poll_update_check(&c);
    assert_eq!(
        app.view.update_available.as_deref(),
        Some("9.9.9"),
        "Available 留存版本号"
    );

    let (tx, rx) = mpsc::channel::<UpdateStatus>();
    app.view.update_rx = Some(rx);
    tx.send(UpdateStatus::UpToDate).unwrap();
    app.poll_update_check(&c);
    assert!(app.view.update_available.is_none(), "UpToDate 清留存");
}
