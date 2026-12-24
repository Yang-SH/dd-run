use super::*;

// ── C 组批次 C3：Error Toast 失败路径固定 3000ms（设计稿 §9.1） ──

#[test]
fn error_toast_is_fixed_at_3000ms_regardless_of_requested() {
    // §9.1：执行失败路径固定 3000ms；Error 是宿主侧语义、扩展只能发 Info，
    // 故强制覆盖任何传入值（杜绝此前 6 条 Error 路径 3000/4000/2000/2500/2000/2000 偏离）。
    assert_eq!(toast_duration_ms(ToastKind::Error, None), 3_000);
    assert_eq!(toast_duration_ms(ToastKind::Error, Some(2_000)), 3_000);
    assert_eq!(toast_duration_ms(ToastKind::Error, Some(9_999)), 3_000);
}

#[test]
fn non_error_toasts_respect_default_or_explicit() {
    // Info/Success 默认 2000ms，显式值被尊重（扩展 ShowToast 可自定义时长）。
    assert_eq!(toast_duration_ms(ToastKind::Info, None), 2_000);
    assert_eq!(toast_duration_ms(ToastKind::Info, Some(5_000)), 5_000);
    assert_eq!(toast_duration_ms(ToastKind::Success, None), 2_000);
    assert_eq!(toast_duration_ms(ToastKind::Success, Some(1_500)), 1_500);
}

// ── F-04：Toast 出场进度 ──

#[test]
fn toast_exit_progress_spans_normal_duration_then_expires() {
    // 起点贴近 0；副本超过 `NORMAL`（= 入场同款 200ms）即视为播完、可丢弃。
    let ghost = ToastExit::new("已复制".to_string(), ToastKind::Info);
    let first = ghost.progress().expect("刚建副本应处于淡出中");
    assert!((0.0..0.05).contains(&first), "起点应贴近 0，实际 {first}");

    // 不 sleep：直接构造一份「已经过了 250ms」的副本。
    let expired = ToastExit {
        message: String::new(),
        kind: ToastKind::Info,
        started: Instant::now() - Duration::from_millis(250),
    };
    assert!(expired.progress().is_none(), "超过 200ms 应视为播完");
}

// ── S-17：排队与悬停暂停 ──

#[test]
fn later_toasts_queue_instead_of_replacing_and_promote_in_order() {
    // 单槽绘制下「后来的覆盖前一条」会让连续提示只剩最后一句；
    // 改为排队后，每次只顶一条，顺序与调用顺序一致。
    let mut app = crate::test_support::make_app();
    app.show_toast("第一条", None);
    app.show_toast("第二条", None);
    app.show_toast_kind(ToastKind::Success, "第三条", None);

    assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第一条");
    assert_eq!(app.overlay.toast_queue.len(), 2);

    // 当前条在场时 promote 不得插队。
    app.promote_queued_toast();
    assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第一条");

    // 到期清除（`toast = None`）后逐条顶上。
    app.overlay.toast = None;
    app.promote_queued_toast();
    assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第二条");
    assert_eq!(app.overlay.toast_queue.len(), 1);

    app.overlay.toast = None;
    app.promote_queued_toast();
    let last = app.overlay.toast.as_ref().unwrap();
    assert_eq!(last.message, "第三条");
    assert_eq!(last.kind, ToastKind::Success);
    assert!(app.overlay.toast_queue.is_empty());

    app.overlay.toast = None;
    app.promote_queued_toast();
    assert!(app.overlay.toast.is_none(), "队列空时不得凭空造一条");
}

#[test]
fn hover_pause_defers_deadline_instead_of_restarting_it() {
    // 语义：悬停期间冻结，离开时把暂停时长顺延给 deadline → 恢复的是
    // 剩余时间，而不是重新计时。
    let base = Instant::now();
    let mut toast = ToastState {
        message: "已保存".to_string(),
        expires: base + Duration::from_millis(2_000),
        kind: ToastKind::Info,
        paused_at: None,
    };

    // 未悬停：不改 deadline。
    assert!(!toast.set_hovered(false));
    assert_eq!(toast.expires, base + Duration::from_millis(2_000));

    // 进入悬停 → 冻结，且重复进入不重置起点（否则暂停时长被吃掉）。
    assert!(toast.set_hovered(true));
    let first = toast.paused_at.expect("悬停后应记下起点");
    assert!(toast.is_paused());
    assert!(toast.set_hovered(true));
    assert_eq!(toast.paused_at, Some(first));

    // 模拟「已经悬停了 300ms」后离开。
    toast.paused_at = Some(Instant::now() - Duration::from_millis(300));
    assert!(!toast.set_hovered(false));
    assert!(!toast.is_paused());
    let remaining = toast.expires.saturating_duration_since(Instant::now());
    assert!(
        remaining > Duration::from_millis(2_200),
        "剩余时间应≈原 2000ms + 已暂停的 300ms，实际 {remaining:?}"
    );
}
