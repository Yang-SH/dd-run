use super::*;

// ── v4.4 10B：右键菜单映射（D18）与数据门控 ────────────────────

// ── F-04：菜单出场进度 ──
#[test]
fn ctx_menu_exit_progress_spans_normal_duration_then_expires() {
    let state = CtxMenuState {
        visible_idx: 0,
        item_id: "app.1".to_string(),
        rows: vec![CtxRow::Separator],
        anchor: egui::pos2(10.0, 10.0),
        focus: 0,
    };
    let ghost = CtxMenuExit::new(&state);
    let first = ghost.progress().expect("刚建副本应处于淡出中");
    assert!((0.0..0.05).contains(&first), "起点应贴近 0，实际 {first}");
    assert_eq!(ghost.focus, 0, "快照应带上关闭时的焦点项");
    assert_eq!(ghost.rows.len(), 1, "快照应带上关闭时的菜单内容");

    // 不 sleep：直接构造一份「已经过了 250ms」的副本。
    let expired = CtxMenuExit {
        rows: Vec::new(),
        anchor: egui::pos2(0.0, 0.0),
        focus: 0,
        started: std::time::Instant::now() - std::time::Duration::from_millis(250),
    };
    assert!(expired.progress().is_none(), "超过 200ms 应视为播完");
}

/// 构造指定类别 + subtitle 的列表项。
fn ctx_item(category: &str, subtitle: &str) -> PanelItem {
    PanelItem {
        result_category: Some(category.to_string()),
        subtitle: subtitle.to_string(),
        ext_id: "com.ddrun.apps".to_string(),
        ..PanelItem::new("app.1")
    }
}

/// v3.3 P1 夹具：构造一条最小 `more_commands` 菜单项（§8.1）。
fn more_cmd(id: &str, title: &str, glyph: char) -> CommandItem {
    CommandItem {
        id: id.to_string(),
        title: title.to_string(),
        subtitle: None,
        icon: Some(dd_protocol::model::Icon {
            kind: dd_protocol::model::IconKind::Glyph,
            value: glyph.to_string(),
        }),
        section: None,
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: dd_protocol::model::CommandRef::Invoke,
    }
}
/// 菜单行中的动作标签序列（跳过分隔线）。
fn entry_labels(rows: &[CtxRow]) -> Vec<&str> {
    rows.iter()
        .filter_map(|r| match r {
            CtxRow::Entry(e) => Some(e.label.as_str()),
            CtxRow::Separator => None,
        })
        .collect()
}

#[test]
fn ctx_menu_app_with_path_gets_full_mapping() {
    // 10B.2 应用 + N13：打开 / 以管理员身份运行 / 打开所在位置 / ─ / 复制路径 / ─ / 屏蔽此应用
    let item = ctx_item("应用", r"C:\WINDOWS\system32\AgentService.exe");
    let rows = context_menu_rows(Lang::ZhCn, &item);
    assert_eq!(
        entry_labels(&rows),
        vec![
            "打开应用",
            "以管理员身份运行",
            "打开所在位置",
            "复制路径",
            "屏蔽此应用"
        ]
    );
    // 分隔线在「复制路径」前（默认/高频组与复制组之间，10B.0 解剖图）
    assert!(
        matches!(rows[rows.len() - 4], CtxRow::Separator),
        "分隔线在复制路径之前"
    );
    // 分隔线在「屏蔽此应用」前（N13 独立分隔组）
    assert!(
        matches!(rows[rows.len() - 2], CtxRow::Separator),
        "分隔线在屏蔽此应用之前"
    );
    // 第一项 = 默认动作，快捷键 ↵ Enter（10B.1 默认动作行）
    match &rows[0] {
        CtxRow::Entry(e) => {
            assert_eq!(e.shortcut, "↵ Enter");
            assert_eq!(e.action, CtxAction::Default);
        }
        CtxRow::Separator => panic!("首项必须是动作"),
    }
    // N13 载荷 = 显示名（屏蔽名单按显示名片段匹配）
    match &rows[rows.len() - 1] {
        CtxRow::Entry(e) => match &e.action {
            CtxAction::HideApp { title } => assert_eq!(title, "app.1"),
            other => panic!("应为 HideApp 动作，实际 {other:?}"),
        },
        CtxRow::Separator => panic!("末项应为动作"),
    }
}

#[test]
fn ctx_menu_english_app_gets_hide_app() {
    let item = ctx_item("Apps", r"C:\Windows\System32\notepad.exe");
    let rows = context_menu_rows(Lang::EnUs, &item);
    assert_eq!(
        entry_labels(&rows),
        vec![
            "Open app",
            "Run as administrator",
            "Open file location",
            "Copy path",
            "Hide this app"
        ]
    );
    assert!(matches!(
        &rows[rows.len() - 1],
        CtxRow::Entry(CtxEntry {
            action: CtxAction::HideApp { title },
            ..
        }) if title == "app.1"
    ));
}

#[test]
fn ctx_menu_gates_secondary_actions_on_data_availability() {
    // subtitle 无路径形态（如无目标路径的项）→ 路径型动作不出现；
    // N13 屏蔽动作不依赖路径数据，仍然提供
    let item = ctx_item("应用", "");
    assert_eq!(
        entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
        vec!["打开应用", "屏蔽此应用"]
    );
    let item = ctx_item("应用", "快捷方式");
    assert_eq!(
        entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
        vec!["打开应用", "屏蔽此应用"]
    );
}

#[test]
fn ctx_menu_hide_app_gated_on_apps_ext() {
    // N13 防御门：屏蔽动作只对 apps 扩展的行提供（写入目标是 apps
    // 屏蔽名单；类别映射未来变更时不误挂）
    let mut item = ctx_item("应用", r"C:\x\y.exe");
    item.ext_id = "com.ddrun.somefuture".to_string();
    assert_eq!(
        entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
        vec!["执行", "以管理员身份运行", "打开所在位置", "复制路径"],
        "非 apps 扩展无屏蔽项（默认动作文案随 ext 映射回退「执行」）"
    );
}

#[test]
fn ctx_menu_file_category_has_no_admin_entry() {
    // 10B.2 文件：无管理员运行项（非可执行语义）；N19 尾部 + 存为自定义命令
    let item = ctx_item("文件", r"G:\AI\dd-run\Cargo.toml");
    assert_eq!(
        entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
        vec!["打开应用", "打开所在位置", "复制路径", "存为自定义命令"]
    );
    // SaveAsCommand 载荷：path 型 + 目标 = 副标题路径
    let rows = context_menu_rows(Lang::ZhCn, &item);
    match &rows[rows.len() - 1] {
        CtxRow::Entry(e) => match &e.action {
            CtxAction::SaveAsCommand {
                title,
                target,
                kind,
            } => {
                assert_eq!(title, "app.1");
                assert_eq!(target, r"G:\AI\dd-run\Cargo.toml");
                assert_eq!(*kind, crate::settings::CustomCommandKind::Path);
            }
            other => panic!("应为 SaveAsCommand，实际 {other:?}"),
        },
        CtxRow::Separator => panic!("末项应为动作"),
    }
}

#[test]
fn ctx_menu_web_url_gets_copy_link_hint_text_does_not() {
    // 10B.2 网页：URL 形态 subtitle → 复制链接；提示文案（现行 websearch
    // 顶层项）不含 URL → 仅默认动作（门控规则，偏离记档见函数 doc）
    let mut item = ctx_item("网页", "https://example.com/search?q=dd");
    item.ext_id = "com.ddrun.websearch".to_string();
    let rows = context_menu_rows(Lang::ZhCn, &item);
    assert_eq!(
        entry_labels(&rows),
        vec!["打开网页", "复制链接", "存为自定义命令"]
    );
    assert!(matches!(rows[rows.len() - 3], CtxRow::Separator));
    let mut item = ctx_item("Web", "https://example.com/search?q=dd");
    item.ext_id = "com.ddrun.websearch".to_string();
    let rows = context_menu_rows(Lang::EnUs, &item);
    assert_eq!(
        entry_labels(&rows),
        vec!["Open web", "Copy link", "Save as custom command"]
    );
    assert!(matches!(
        &rows[rows.len() - 1],
        CtxRow::Entry(CtxEntry {
            action: CtxAction::SaveAsCommand { target, kind, .. },
            ..
        }) if target == "https://example.com/search?q=dd"
            && *kind == crate::settings::CustomCommandKind::Url
    ));
    let mut item = ctx_item("网页", "输入关键词后在浏览器中搜索");
    item.ext_id = "com.ddrun.websearch".to_string();
    assert_eq!(
        entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
        vec!["打开网页"]
    );
}

#[test]
fn ctx_menu_command_and_settings_default_only() {
    // 10B.2 命令 / 设置：仅默认动作，菜单保持单项
    for category in ["命令", "设置"] {
        let item = ctx_item(category, "任意副标题");
        assert_eq!(
            entry_labels(&context_menu_rows(Lang::ZhCn, &item)),
            vec!["打开应用"],
            "{category} 仅默认动作"
        );
    }
}

#[test]
fn ctx_menu_focus_count_skips_separators() {
    // 键盘焦点循环只在动作项上进行（Separator 不占焦点位）
    let item = ctx_item("应用", r"C:\x\y.exe");
    let rows = context_menu_rows(Lang::ZhCn, &item);
    let state = CtxMenuState {
        visible_idx: 0,
        item_id: "app.1".to_string(),
        rows,
        anchor: egui::Pos2::ZERO,
        focus: 0,
    };
    assert_eq!(ctx_entry_count(Some(&state)), 5, "5 个动作项 + 2 条分隔线");
    assert_eq!(ctx_entry_count(None), 0, "菜单关闭 = 无焦点项");
}

// ── v3.3 P1：扩展 more_commands 渲染（§8.1）────────────────────

#[test]
fn ctx_menu_more_commands_override_static_mapping() {
    // 扩展自带 more_commands → 渲染扩展动作，静态类别映射让位（避免
    // 与 文件搜索 的 显示所在目录/复制路径 重复）
    let mut item = ctx_item("命令", r"G:\AI\dd-run\报告.txt");
    item.ext_id = "com.ddrun.filesearch".to_string();
    item.more_commands = vec![
        more_cmd("files.reveal.7", "显示所在目录", '\u{E8DA}'),
        more_cmd("files.copy.7", "复制路径", '\u{E8C8}'),
    ];
    let rows = context_menu_rows(Lang::ZhCn, &item);
    assert_eq!(
        entry_labels(&rows),
        vec!["打开文件", "显示所在目录", "复制路径"],
        "默认动作（filesearch 走 footer.invoke=打开文件）+ 扩展两动作，无静态类别动作"
    );
    // 分隔线隔开默认动作组；扩展项带 Extension 动作与命令 id
    assert!(matches!(rows[1], CtxRow::Separator));
    match &rows[2] {
        CtxRow::Entry(e) => match &e.action {
            CtxAction::Extension { command_id } => {
                assert_eq!(command_id, "files.reveal.7");
                assert_eq!(e.glyph, '\u{E8DA}', "字形取自扩展 Icon");
            }
            other => panic!("应为 Extension 动作，实际 {other:?}"),
        },
        CtxRow::Separator => panic!("第 3 行应为动作"),
    }
}

#[test]
fn ctx_menu_more_commands_fallback_glyph_for_path_icons() {
    // 非 Glyph 图标（如 Path）→ 回退通用动作字形，不 panic
    let mut item = ctx_item("命令", "");
    item.more_commands = vec![more_cmd("x.do", "做点事", '\u{E721}')];
    item.more_commands[0].icon = Some(dd_protocol::model::Icon {
        kind: dd_protocol::model::IconKind::Path,
        value: "C:\\i.png".to_string(),
    });
    let rows = context_menu_rows(Lang::ZhCn, &item);
    match &rows[2] {
        CtxRow::Entry(e) => {
            assert_eq!(
                e.glyph,
                crate::text::CTX_GLYPH_PLAY,
                "非 Glyph 回退通用字形"
            )
        }
        CtxRow::Separator => panic!("应为动作"),
    }
}
