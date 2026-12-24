    use super::*;
    use dd_protocol::model::Sender;

    fn invoke(id: &str, confirmed: bool) -> InvokeParams {
        InvokeParams {
            id: id.into(),
            sender: Sender::TopLevel,
            context: Some(dd_protocol::messages::InvokeContext {
                query: None,
                selected_item_id: None,
                form_data: None,
                confirmed: Some(confirmed),
            }),
        }
    }

    #[test]
    fn windows_table_shape() {
        let cmds = commands();
        // 五件套 + Windows 设置页 + 清空回收站 + 音量/媒体 ×7 = 14
        assert_eq!(cmds.len(), 14);
        let ids: Vec<&str> = cmds.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![
                "system.settings",
                "system.lock",
                "system.sleep",
                "system.shutdown",
                "system.restart",
                "system.logoff",
                "system.emptybin",
                "system.volume.mute",
                "system.volume.down",
                "system.volume.up",
                "system.media.playpause",
                "system.media.next",
                "system.media.prev",
                "system.media.stop",
            ]
        );
        // id 全局唯一
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "命令 id 必须唯一");
        // 危险项 = 关机/重启/注销/清空回收站 四项
        assert_eq!(cmds.iter().filter(|c| c.dangerous).count(), 4);
        // 音量/媒体段 7 条且全部 SendVk、非危险
        let media: Vec<&SystemCommand> = cmds
            .iter()
            .filter(|c| c.id.starts_with("system.media.") || c.id.starts_with("system.volume."))
            .collect();
        assert_eq!(media.len(), 7);
        assert!(media.iter().all(|c| !c.dangerous));
        assert!(media.iter().all(|c| matches!(c.exec, Exec::SendVk(_))));
    }

    #[test]
    fn settings_invoke_goes_to_page() {
        let (result, effects) = handle_invoke(&invoke("system.settings", false));
        assert!(effects.is_empty());
        match result {
            CommandResult::GoToPage { page_id } => {
                assert_eq!(page_id, WIN_SETTINGS_PAGE);
            }
            other => panic!("settings 应回 GoToPage，实得 {other:?}"),
        }
    }

    #[test]
    fn settings_page_slug_lookup_and_uri() {
        assert_eq!(win_setting_slug("system.ms.display"), Some("display"));
        assert_eq!(
            win_setting_slug("system.ms.delivery-optimization"),
            Some("delivery-optimization")
        );
        assert_eq!(win_setting_slug("system.ms.nope"), None, "表外 slug 拒绝");
        assert_eq!(
            win_setting_slug("system.lock"),
            None,
            "非 ms.* 前缀不进设置页路径"
        );
        assert_eq!(ms_settings_uri("display"), "ms-settings:display");
    }

    #[test]
    fn settings_page_item_ids_route_before_decide() {
        // 拦截层存在性：表内 slug 经白名单先行（真实 spawn 不进单测，真机腿
        // 验证）；表外 `system.ms.*` 落 decide 的未知 toast（防御纵深双保险）
        assert!(win_setting_slug("system.ms.display").is_some());
        let result = decide(&invoke("system.ms.nope", false));
        assert!(matches!(result, Err(CommandResult::ShowToast { .. })));
    }

    #[test]
    fn destructive_new_command_requires_confirm() {
        // 清空回收站与关机同门禁：首次 invoke 必回 Confirm{is_critical}
        for id in ["system.shutdown", "system.emptybin"] {
            let result = decide(&invoke(id, false));
            assert!(
                matches!(
                    result,
                    Err(CommandResult::Confirm {
                        is_critical: true,
                        ..
                    })
                ),
                "{id} 首次 invoke 应回 Confirm"
            );
        }
    }

    #[test]
    fn destructive_confirmed_then_passes_gate() {
        for id in ["system.shutdown", "system.emptybin"] {
            let cmd = decide(&invoke(id, true)).expect("confirmed=true 应绕过确认门禁");
            assert_eq!(cmd.id, id);
        }
    }

    #[test]
    fn safe_commands_pass_gate_without_confirm() {
        for id in ["system.lock", "system.volume.mute", "system.media.next"] {
            let cmd = decide(&invoke(id, false)).expect("安全命令无需确认");
            assert_eq!(cmd.id, id);
        }
    }

    #[test]
    fn media_vk_values_match_user32() {
        // user32 标准虚拟键取值（windows-sys KeyboardAndMouse 同值）
        let expect: &[(&str, u16)] = &[
            ("system.volume.mute", 0xAD),
            ("system.volume.down", 0xAE),
            ("system.volume.up", 0xAF),
            ("system.media.next", 0xB0),
            ("system.media.prev", 0xB1),
            ("system.media.stop", 0xB2),
            ("system.media.playpause", 0xB3),
        ];
        for (id, code) in expect {
            let cmd = commands().into_iter().find(|c| c.id == *id).unwrap();
            assert_eq!(cmd.exec, Exec::SendVk(*code), "{id} 虚拟键取值");
        }
    }

    #[test]
    fn settings_page_table_shape() {
        assert_eq!(WIN_SETTINGS.len(), 52);
        let mut slugs: Vec<&str> = WIN_SETTINGS.iter().map(|(s, _, _)| *s).collect();
        slugs.sort();
        let unique = slugs.len();
        slugs.dedup();
        assert_eq!(unique, slugs.len(), "设置页 slug 必须唯一");
        assert!(WIN_SETTINGS
            .iter()
            .all(|(_, zh, en)| !zh.is_empty() && !en.is_empty()));
    }

    #[test]
    fn settings_page_get_items_full_and_filtered() {
        // 全量 52 条，id 前缀与 slug 一致
        let full = handle_get_items(&GetItemsParams {
            page_id: WIN_SETTINGS_PAGE.into(),
            search_text: None,
        });
        assert_eq!(full.items.len(), 52);
        assert!(full.items.iter().all(|it| it.id.starts_with("system.ms.")));
        assert!(!full.has_more_items && !full.is_loading);
        // 过滤：英文大小写不敏感 + slug 命中
        let filtered = handle_get_items(&GetItemsParams {
            page_id: WIN_SETTINGS_PAGE.into(),
            search_text: Some("  WIFI ".into()),
        });
        assert_eq!(filtered.items.len(), 1);
        assert_eq!(filtered.items[0].id, "system.ms.wifi");
        let by_title = handle_get_items(&GetItemsParams {
            page_id: WIN_SETTINGS_PAGE.into(),
            search_text: Some("显示".into()),
        });
        assert!(by_title.items.iter().any(|it| it.id == "system.ms.display"));
        // 空白搜索词 = 不过滤
        let blank = handle_get_items(&GetItemsParams {
            page_id: WIN_SETTINGS_PAGE.into(),
            search_text: Some("   ".into()),
        });
        assert_eq!(blank.items.len(), 52);
    }

    #[test]
    fn unknown_page_returns_empty() {
        let empty = handle_get_items(&GetItemsParams {
            page_id: "system.nope".into(),
            search_text: None,
        });
        assert!(empty.items.is_empty());
    }

    #[test]
    fn unknown_id_toasts() {
        let result = decide(&invoke("system.nope", false));
        assert!(matches!(result, Err(CommandResult::ShowToast { .. })));
    }
