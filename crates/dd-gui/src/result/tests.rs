use super::*;
use dd_protocol::model::CommandResult;

#[test]
fn resolves_all_eight_kinds() {
    // A4：8 种 Kind 一一裁决
    assert_eq!(resolve(&CommandResult::Dismiss), HostAction::Dismiss);
    assert_eq!(resolve(&CommandResult::GoHome), HostAction::GoHome);
    assert_eq!(resolve(&CommandResult::GoBack), HostAction::GoBack);
    assert_eq!(resolve(&CommandResult::Hide), HostAction::Hide);
    assert_eq!(resolve(&CommandResult::KeepOpen), HostAction::KeepOpen);
    assert_eq!(
        resolve(&CommandResult::GoToPage {
            page_id: "p1".to_string()
        }),
        HostAction::GoToPage {
            page_id: "p1".to_string()
        }
    );
    assert_eq!(
        resolve(&CommandResult::ShowToast {
            message: "hi".to_string(),
            duration_ms: Some(2000),
        }),
        HostAction::ShowToast {
            message: "hi".to_string(),
            duration_ms: Some(2000),
        }
    );
    assert_eq!(
        resolve(&CommandResult::ShowToast {
            message: "hi".to_string(),
            duration_ms: None,
        }),
        HostAction::ShowToast {
            message: "hi".to_string(),
            duration_ms: None,
        }
    );
    assert_eq!(
        resolve(&CommandResult::Confirm {
            title: "删除？".to_string(),
            description: "不可恢复".to_string(),
            confirm_label: "删除".to_string(),
            is_critical: true,
        }),
        HostAction::Confirm {
            title: "删除？".to_string(),
            description: "不可恢复".to_string(),
            confirm_label: "删除".to_string(),
            is_critical: true,
        }
    );
}

#[test]
fn pending_confirm_reinvokes_with_confirmed_flag() {
    let pending = PendingConfirm {
        command_id: "file.delete".to_string(),
        sender: Sender::ListItem,
        context: Some(InvokeContext {
            query: Some("del".to_string()),
            selected_item_id: Some("file.1".to_string()),
            form_data: None,
            confirmed: None,
        }),
    };
    let params = pending.confirmed_params();
    assert_eq!(params.id, "file.delete");
    assert_eq!(params.sender, Sender::ListItem);
    let ctx = params.context.expect("重发必带 context");
    assert_eq!(ctx.confirmed, Some(true), "确认后 confirmed=true");
    assert_eq!(ctx.query.as_deref(), Some("del"), "原始查询保留");
    assert_eq!(
        ctx.selected_item_id.as_deref(),
        Some("file.1"),
        "目标项 id 保留"
    );
}

#[test]
fn pending_confirm_without_context_still_confirms() {
    let pending = PendingConfirm {
        command_id: "x".to_string(),
        sender: Sender::TopLevel,
        context: None,
    };
    let params = pending.confirmed_params();
    assert_eq!(
        params.context.as_ref().and_then(|c| c.confirmed),
        Some(true)
    );
}

#[test]
fn invoke_params_carry_id_sender_and_query() {
    let params = invoke_params("calc.eval", "1+1");
    assert_eq!(params.id, "calc.eval");
    assert_eq!(params.sender, Sender::TopLevel);
    assert_eq!(
        params.context.as_ref().and_then(|c| c.query.as_deref()),
        Some("1+1")
    );
    assert_eq!(
        params.context.as_ref().and_then(|c| c.confirmed),
        None,
        "首次 invoke 不带 confirmed"
    );
}

#[test]
fn context_menu_invoke_params_carry_sender_and_selected_item() {
    // v3.3 P1：上下文菜单动作 → sender=context_menu + selected_item_id
    let params = context_menu_invoke_params("files.copy.42", "files.open.42", "report");
    assert_eq!(params.id, "files.copy.42");
    assert_eq!(params.sender, Sender::ContextMenu);
    let ctx = params.context.expect("上下文菜单 invoke 必带 context");
    assert_eq!(ctx.selected_item_id.as_deref(), Some("files.open.42"));
    assert_eq!(ctx.query.as_deref(), Some("report"));
    assert_eq!(ctx.confirmed, None);
}

#[test]
fn pending_confirm_for_preserves_original_sender_and_context() {
    // P1 修复回归（协议 §8.3）：确认重发必须保留原始 sender + context
    let invoke = InvokeParams {
        id: "file.delete".to_string(),
        sender: Sender::ListItem,
        context: Some(InvokeContext {
            query: Some("del".to_string()),
            selected_item_id: Some("file.1".to_string()),
            form_data: None,
            confirmed: None,
        }),
    };
    let pending = pending_confirm_for("file.delete", Some(&invoke));
    assert_eq!(pending.sender, Sender::ListItem, "保留原 sender");
    assert_eq!(
        pending.context.as_ref().and_then(|c| c.query.as_deref()),
        Some("del"),
        "保留原 query"
    );
    assert_eq!(
        pending
            .context
            .as_ref()
            .and_then(|c| c.selected_item_id.as_deref()),
        Some("file.1"),
        "保留原 selected_item_id"
    );
    // 重发仍仅补 confirmed=true（不覆盖原 context）
    assert_eq!(
        pending.confirmed_params().context.unwrap().confirmed,
        Some(true)
    );
}

#[test]
fn pending_confirm_for_falls_back_when_no_history() {
    let pending = pending_confirm_for("x", None);
    assert_eq!(pending.sender, Sender::TopLevel);
    assert_eq!(pending.context, None);
}
