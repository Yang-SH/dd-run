    use super::*;

    #[test]
    fn catalog_has_five_known_commands() {
        assert_eq!(commands().len(), 5);
        let ids: Vec<&str> = commands().iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![
                "system.lock",
                "system.sleep",
                "system.shutdown",
                "system.restart",
                "system.logoff"
            ]
        );
        // 危险项恰好三项（与 Windows 表同构）
        assert_eq!(commands().iter().filter(|c| c.dangerous).count(), 3);
    }

    #[test]
    fn command_programs_follow_platform() {
        if cfg!(target_os = "macos") {
            assert!(commands()
                .iter()
                .all(|c| c.program == "osascript" || c.program == "pmset"));
        } else {
            assert!(commands()
                .iter()
                .all(|c| c.program == "systemctl" || c.program == "loginctl"));
        }
    }

    #[test]
    fn dangerous_command_first_invoke_confirms() {
        let p = dd_protocol::messages::InvokeParams {
            id: "system.shutdown".into(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: None,
        };
        let result = decide(&p);
        assert!(matches!(
            result,
            Err(CommandResult::Confirm {
                is_critical: true,
                ..
            })
        ));
    }

    #[test]
    fn dangerous_command_confirmed_then_passes_gate() {
        let ctx = dd_protocol::messages::InvokeContext {
            query: None,
            selected_item_id: None,
            form_data: None,
            confirmed: Some(true),
        };
        let p = dd_protocol::messages::InvokeParams {
            id: "system.shutdown".into(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: Some(ctx),
        };
        let cmd = decide(&p).expect("confirmed=true 应绕过确认门禁");
        assert_eq!(cmd.id, "system.shutdown");
    }

    #[test]
    fn safe_command_passes_gate_without_confirm() {
        let p = dd_protocol::messages::InvokeParams {
            id: "system.lock".into(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: None,
        };
        let cmd = decide(&p).expect("安全命令无需确认");
        assert_eq!(cmd.id, "system.lock");
    }

    #[test]
    fn unknown_id_toasts() {
        let p = dd_protocol::messages::InvokeParams {
            id: "system.nope".into(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: None,
        };
        let result = decide(&p);
        assert!(matches!(result, Err(CommandResult::ShowToast { .. })));
    }
