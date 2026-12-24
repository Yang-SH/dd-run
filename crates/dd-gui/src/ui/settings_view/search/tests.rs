use super::history_toggle_state;

#[test]
fn history_toggle_off_clears_and_on_preserves() {
    let mut enabled = true;
    assert!(history_toggle_state(true, &mut enabled));
    assert!(!enabled, "关闭开关后记录状态应为 false");

    enabled = false;
    assert!(!history_toggle_state(false, &mut enabled));
    assert!(enabled, "开启开关后记录状态应为 true");
}
