use super::confirm_enter_cancels;
use crate::ui::confirm::dialog_button_id;

#[test]
fn enter_on_cancel_button_cancels_instead_of_confirming() {
    assert!(
        confirm_enter_cancels(Some(dialog_button_id("cancel"))),
        "焦点在「取消」时 Enter 必须取消"
    );
    assert!(
        !confirm_enter_cancels(Some(dialog_button_id("confirm"))),
        "焦点在「执行」时 Enter 仍是确认（默认焦点）"
    );
    assert!(
        !confirm_enter_cancels(Some(dialog_button_id("save"))),
        "其它对话框按钮不参与确认框判定"
    );
    assert!(!confirm_enter_cancels(None), "无焦点时按确认路径处理");
}
