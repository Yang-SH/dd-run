use super::*;

/// A-6：按钮 id 只由角色决定——语言切换 / 「应用中」文案变化不改变
/// 焦点身份；不同角色的 id 互不相同。
#[test]
fn dialog_button_ids_are_stable_and_distinct() {
    assert_eq!(
        dialog_button_id("confirm"),
        egui::Id::new(("dd-dialog-btn", "confirm"))
    );
    assert_eq!(
        dialog_button_id("save"),
        egui::Id::new(("dd-dialog-btn", "save")),
        "「应用中」等动态 label 不参与 id"
    );
    assert_ne!(dialog_button_id("confirm"), dialog_button_id("cancel"));
}

/// A-6：关闭模态后目标控件已消失 → 焦点回落搜索框。
#[test]
fn restore_focus_falls_back_to_query_box_when_target_gone() {
    let ctx = egui::Context::default();
    restore_focus(&ctx, Some(egui::Id::new("gone-widget")));
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(egui::Id::new(crate::ui::panel::QUERY_BOX_ID_STR))
    );
}

/// F-04：确认框出场快照只携带「还原面板」所需字段，且 200ms 后过期。
/// 关键点：快照**不含** `pending`——动作在关闭瞬间就执行了，淡出不能重放。
#[test]
fn confirm_exit_snapshot_expires_and_keeps_copy() {
    let dialog = ConfirmDialog {
        ext_id: "com.ddrun.shell".to_string(),
        title: "以管理员身份运行".to_string(),
        description: "即将执行危险命令".to_string(),
        confirm_label: String::new(),
        is_critical: true,
        pending: crate::result::PendingConfirm {
            command_id: "shell.run".to_string(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: None,
        },
        focus_return: None,
    };
    let ghost = ConfirmExit::new(&dialog);
    assert_eq!(ghost.title, "以管理员身份运行");
    assert!(
        ghost.is_critical,
        "危险态必须随快照保留（红底不能淡成蓝底）"
    );
    let first = ghost.progress().expect("刚建副本应处于淡出中");
    assert!((0.0..0.05).contains(&first), "起点应贴近 0，实际 {first}");

    let expired = ConfirmExit {
        title: String::new(),
        description: String::new(),
        confirm_label: String::new(),
        is_critical: false,
        started: std::time::Instant::now() - std::time::Duration::from_millis(250),
    };
    assert!(expired.progress().is_none(), "超过 200ms 应视为播完");
}
