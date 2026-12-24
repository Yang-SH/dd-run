use super::history_nav_target;

/// 回归（UI 走查 2026-12-16）：Ctrl+↓ 从最新历史项（0）必须回空框，
/// 旧实现 `saturating_sub` 把 0 钳成 Some(0) 永远回不去。
#[test]
fn history_nav_returns_to_empty_past_newest_and_clamps_oldest() {
    assert_eq!(
        history_nav_target(None, 2, true),
        Some(0),
        "空框 ↑ 从最新起步"
    );
    assert_eq!(history_nav_target(Some(0), 2, true), Some(1), "↑ 更旧");
    assert_eq!(
        history_nav_target(Some(1), 2, true),
        Some(1),
        "↑ 到最旧封顶"
    );
    assert_eq!(history_nav_target(Some(1), 2, false), Some(0), "↓ 更新");
    assert_eq!(
        history_nav_target(Some(0), 2, false),
        None,
        "↓ 越过最新回空框"
    );
    assert_eq!(history_nav_target(None, 2, false), None, "空框 ↓ 不动");
    assert_eq!(history_nav_target(None, 0, true), None, "无历史不设游标");
}
