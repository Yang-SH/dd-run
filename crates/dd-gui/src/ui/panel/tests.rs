use super::*;

/// 2026-12-11 真机反馈（键盘移走后静止指针所在行仍有 hover 选中感）：
/// 键盘主导状态机——指针活动优先交还鼠标，其次按键置键盘主导，无输入不翻转。
#[test]
fn keyboard_leads_gives_pointer_priority_and_holds_without_input() {
    // 按键 → 键盘主导（hover 视觉关闭）
    assert!(keyboard_leads(false, false, true), "按键应置键盘主导");
    // 之后没有任何输入：保持键盘主导（不逐帧抖动回鼠标）
    assert!(keyboard_leads(true, false, false), "无输入应保持上一帧");
    // 指针活动（移动/按下/滚轮）：立即交还鼠标，即便同帧还有按键
    assert!(!keyboard_leads(true, true, false), "指针活动交还鼠标");
    assert!(!keyboard_leads(true, true, true), "指针活动优先于按键");
    // 初始态 + 无输入：保持非键盘主导（hover 正常）
    assert!(!keyboard_leads(false, false, false));
}
