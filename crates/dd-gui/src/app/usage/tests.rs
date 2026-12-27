use crate::state::PanelItem;
use crate::state::PanelState;
use crate::test_support::{ctx, make_app};
use dd_protocol::model::CommandRef;

/// 激活记录：confirm_selected（找不到扩展、invoke 不发）仍计数 + 快照注入。
#[test]
fn confirm_selected_records_usage_and_syncs_snapshot() {
    let mut app = make_app();
    let mut item = PanelItem::new("cmd1");
    item.ext_id = "ext.a".into();
    item.command = CommandRef::Invoke;
    app.view.stack.root_mut().list = PanelState::new(vec![item]);

    app.confirm_selected(&ctx());

    assert_eq!(app.pool.usage.count("ext.a", "cmd1"), 1, "激活应计数");
    assert!(app.view.usage_scores.is_some(), "记录后应注入排序快照");
    // 重复激活累计
    app.confirm_selected(&ctx());
    assert_eq!(app.pool.usage.count("ext.a", "cmd1"), 2);
}

/// 重置：清表 + 快照回退为 None（排序行为回到引入前）。
#[test]
fn reset_usage_data_clears_and_unsets_snapshot() {
    let mut app = make_app();
    let mut item = PanelItem::new("cmd1");
    item.ext_id = "ext.a".into();
    app.view.stack.root_mut().list = PanelState::new(vec![item.clone()]);
    app.record_usage_for_item(&item);
    assert!(app.view.usage_scores.is_some());

    app.reset_usage_data();

    assert!(app.pool.usage.is_empty(), "重置应清空记录");
    assert!(app.view.usage_scores.is_none(), "重置后快照应回 None");
    assert!(app.pool.usage.scores(0).is_empty());
}

/// 2026-12-26 排序方案 §5.1：激活记录用稳定身份键——应用按标题、文件按完整路径；
/// 窗口切换器 / 内联提示行 / 最近文件等无稳定身份条目不记录。
#[test]
fn confirm_selected_records_stable_identity_keys() {
    let mut app = make_app();
    // 应用：应用枚举 id 漂移仍归同一 `app:{标题}` 键。
    for id in ["apps-enum-1", "apps-enum-7"] {
        let mut item = PanelItem::new("Notepad");
        item.id = id.into();
        item.ext_id = "com.ddrun.apps".into();
        app.view.stack.root_mut().list = PanelState::new(vec![item]);
        app.confirm_selected(&ctx());
    }
    assert_eq!(app.pool.usage.count_key("app:Notepad"), 2);

    // 文件：id（files.open.<序号>）漂移仍归同一 `file:{完整路径}` 键。
    for id in ["files.open.1", "files.open.9"] {
        let mut item = PanelItem::new("report.pdf");
        item.id = id.into();
        item.ext_id = "com.ddrun.filesearch".into();
        item.subtitle = "C:\\docs\\report.pdf".into();
        app.view.stack.root_mut().list = PanelState::new(vec![item]);
        app.confirm_selected(&ctx());
    }
    assert_eq!(app.pool.usage.count_key("file:C:\\docs\\report.pdf"), 2);

    // 窗口切换器 / 内联提示行 / 最近文件：不记录。
    let skipped: Vec<(&str, &str, &str)> = vec![
        ("com.ddrun.windows", "hwnd:1", "cmd"),
        (
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "inlinefiles:more",
            "more",
        ),
        (
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "recent:C:\\a.lnk",
            "a",
        ),
    ];
    for (ext_id, id, title) in skipped {
        let mut item = PanelItem::new(title);
        item.id = id.into();
        item.ext_id = ext_id.into();
        app.view.stack.root_mut().list = PanelState::new(vec![item]);
        app.confirm_selected(&ctx());
    }
    assert_eq!(
        app.pool
            .usage
            .count_key(&crate::usage::usage_key("com.ddrun.windows", "hwnd:1")),
        0
    );
    assert_eq!(
        app.pool.usage.count_key(&crate::usage::usage_key(
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "inlinefiles:more"
        )),
        0
    );
    assert_eq!(
        app.pool.usage.count_key(&crate::usage::usage_key(
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "recent:C:\\a.lnk"
        )),
        0
    );
}

#[test]
fn frecency_observation_captures_empty_query_root_top5_and_actual_hit() {
    let mut app = make_app();
    let items = (1..=7)
        .map(|n| {
            let mut item = PanelItem::new(format!("cmd{n}"));
            item.ext_id = "ext.a".into();
            item
        })
        .collect();
    app.view.stack.root_mut().list = PanelState::new(items);

    app.view
        .stack
        .root_mut()
        .list
        .select_by_identity("ext.a", "cmd6");
    let miss = app
        .capture_frecency_observation(1_700_000_000, "2026-11-27")
        .expect("空查询 Root 且选中项可见应产生样本");
    assert_eq!(
        miss.top5,
        vec![
            crate::usage::usage_key("ext.a", "cmd1"),
            crate::usage::usage_key("ext.a", "cmd2"),
            crate::usage::usage_key("ext.a", "cmd3"),
            crate::usage::usage_key("ext.a", "cmd4"),
            crate::usage::usage_key("ext.a", "cmd5"),
        ]
    );
    assert_eq!(miss.selected, crate::usage::usage_key("ext.a", "cmd6"));
    assert_eq!(miss.selected_rank, 6);
    assert_eq!(miss.visible_count, 7);
    assert!(!miss.hit, "Top5 外激活只计入分母");

    app.view
        .stack
        .root_mut()
        .list
        .select_by_identity("ext.a", "cmd3");
    let hit = app
        .capture_frecency_observation(1_700_000_001, "2026-11-27")
        .unwrap();
    assert_eq!(hit.selected_rank, 3);
    assert!(hit.hit, "Top5 内激活计入分子");

    app.view.stack.root_mut().list.set_query("   ");
    let whitespace = app
        .capture_frecency_observation(1_700_000_002, "2026-11-27")
        .expect("纯空白查询与空查询呈现相同 Top5，应计入样本");
    assert_eq!(whitespace.selected_rank, 3);
    assert!(whitespace.hit);

    app.view.stack.root_mut().list.set_query("cmd");
    assert!(
        app.capture_frecency_observation(1_700_000_003, "2026-11-27")
            .is_none(),
        "非空查询不进入空查询 Top5 观测"
    );

    app.view.stack.root_mut().list.set_query("");
    app.view.stack.push(crate::navigation::PageState::nested(
        "page.a",
        "Page A",
        "ext.a",
        Vec::new(),
    ));
    assert!(
        app.capture_frecency_observation(1_700_000_004, "2026-11-27")
            .is_none(),
        "嵌套页不进入 Root 空查询观测"
    );
}
