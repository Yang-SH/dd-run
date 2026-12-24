use super::*;

fn ctx() -> (Arc<FastCtx>, Arc<AtomicBool>) {
    let open = Arc::new(AtomicBool::new(false));
    (FastCtx::new(Arc::clone(&open)), open)
}

#[test]
fn size_pack_roundtrip_and_zero_is_invalid() {
    assert_eq!(unpack_size(pack_size(650, 532)), Some((650, 532)));
    assert_eq!(unpack_size(0), None);
    assert_eq!(unpack_size(pack_size(0, 532)), None);
    assert_eq!(unpack_size(pack_size(650, 0)), None);
}

/// D3 第一条：没有就绪帧 → 快速路径必须拒绝，并把 panel_open 回滚。
#[cfg(windows)]
#[test]
fn fast_path_requires_ready_frame() {
    let (fast, open) = ctx();
    assert!(!fast.try_reveal());
    assert!(!open.load(Ordering::Relaxed), "拒绝后必须回滚 panel_open");
    assert_eq!(fast.fast_fallbacks.load(Ordering::Relaxed), 1);
}

/// D3 第三条：外观代号变化 → 拒绝。
#[cfg(windows)]
#[test]
fn fast_path_rejects_stale_epoch() {
    let (fast, open) = ctx();
    fast.publish_window(1, true);
    fast.publish_size_snapshot((650.0, 532.0));
    fast.publish_ready((650, 532), ready_epoch(), 1.0);
    bump_ready_epoch(); // 主题/密度变了
    assert!(!fast.try_reveal());
    assert!(!open.load(Ordering::Relaxed));
}

/// D1：面板已打开时 CAS 失败 → 不抢显示方向（返回 false 让调用方发 Toggle）。
#[test]
fn cas_rejects_when_already_open_and_keeps_state() {
    let (fast, open) = ctx();
    open.store(true, Ordering::Relaxed);
    assert!(!fast.try_reveal());
    assert!(open.load(Ordering::Relaxed), "已打开状态不得被回滚");
    assert_eq!(fast.fast_fallbacks.load(Ordering::Relaxed), 0);
}

/// 就绪帧发布/作废的基本不变量。
#[test]
fn publish_and_invalidate_ready_tick() {
    let (fast, _open) = ctx();
    assert!(!fast.has_ready());
    fast.publish_ready((650, 532), ready_epoch(), 1.0);
    assert!(fast.has_ready());
    assert_eq!(
        unpack_size(fast.ready_size.load(Ordering::Relaxed)),
        Some((650, 532))
    );
    fast.invalidate_ready();
    assert!(!fast.has_ready());
}

/// 像素比随就绪帧公布：定位的回落 DPI 不再是写死的 1.0。
#[test]
fn ready_ppp_is_published_with_ready_frame() {
    let (fast, _open) = ctx();
    assert_eq!(fast.ready_ppp(), None, "未登记时就绪帧像素比未知");
    fast.publish_ready((1300, 1064), ready_epoch(), 2.0);
    assert_eq!(fast.ready_ppp(), Some(2.0));
    // 非法值不覆盖已登记值（读取侧继续用上一次的有效值）。
    fast.publish_ready((1300, 1064), ready_epoch(), 0.0);
    assert_eq!(fast.ready_ppp(), Some(2.0));
    fast.publish_ready((1300, 1064), ready_epoch(), f32::NAN);
    assert_eq!(fast.ready_ppp(), Some(2.0));
}

#[test]
fn prev_foreground_take_is_one_shot() {
    let (fast, _open) = ctx();
    assert_eq!(fast.take_prev_foreground(), None);
    fast.prev_foreground.store(0x1234, Ordering::Relaxed);
    assert_eq!(fast.take_prev_foreground(), Some(0x1234));
    assert_eq!(fast.take_prev_foreground(), None);
}
