use super::*;
use dd_protocol::model::{CommandItem, CommandRef, Icon, IconKind};

fn file_cmd(id: &str, name: &str, path: &str, dir: bool) -> CommandItem {
    CommandItem {
        id: id.into(),
        title: name.into(),
        subtitle: Some(path.into()),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: "F".into(),
        }),
        section: Some("文件".into()),
        tags: Some(if dir {
            vec!["files".into(), "dir".into()]
        } else {
            vec!["files".into()]
        }),
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

fn result(items: Vec<CommandItem>) -> GetItemsResult {
    GetItemsResult {
        items,
        has_more_items: false,
        is_loading: false,
    }
}

/// 只保留真实文件行、过滤目录与提示行、截断 10 条并追加「查看更多」。
#[test]
fn inline_items_filter_truncate_and_more_row() {
    let mut items = Vec::new();
    for i in 0..13 {
        items.push(file_cmd(
            &format!("files.open.{i}"),
            &format!("f{i}.txt"),
            &format!(r"C:\f{i}.txt"),
            false,
        ));
    }
    items.push(file_cmd("files.open.99", "dir", r"C:\dir", true));
    items.push(file_cmd("files.hint", "输入关键词", "", false));
    let out = inline_items_from_result(&result(items), Lang::ZhCn);
    assert_eq!(out.len(), INLINE_RESULT_LIMIT + 1, "10 条文件 + 查看更多");
    assert!(out[..INLINE_RESULT_LIMIT]
        .iter()
        .all(|it| it.id.starts_with("files.open.")));
    assert_eq!(out[INLINE_RESULT_LIMIT].id, INLINE_MORE_ITEM_ID);
    assert!(
        matches!(
            out[INLINE_RESULT_LIMIT].icon.as_ref(),
            Some(Icon { kind: IconKind::Glyph, value }) if value == "\u{E721}"
        ),
        "查看更多行须带已登记的搜索图标，避免空方框占位"
    );
    assert!(
        !out[INLINE_RESULT_LIMIT].subtitle.contains(r"C:\"),
        "查看更多不使用原始查询/路径副标题"
    );
    assert_eq!(out[0].section, "文件");
    assert_eq!(out[0].result_category.as_deref(), Some("文件"));
}

/// 目录行 / 引导行 / 错误行 / 本地索引截断提示不进入根页内联分组；
/// 全被过滤时无「查看更多」。
#[test]
fn inline_items_no_files_returns_empty() {
    let items = vec![
        file_cmd("files.open.1", "dir", r"C:\dir", true),
        file_cmd("files.hint", "hint", "", false),
        file_cmd("files.error", "err", "", false),
        file_cmd("files.index_truncated", "limit", "", false),
    ];
    assert!(inline_items_from_result(&result(items), Lang::ZhCn).is_empty());
}

/// 本地索引截断提示项必须被内联文件分组静默过滤，只保留 `files.open.*`。
#[test]
fn inline_items_skips_index_truncated() {
    let items = vec![
        file_cmd("files.open.1", "a.txt", r"C:\a.txt", false),
        file_cmd("files.index_truncated", "本地索引已达条目上限", "", false),
        file_cmd("files.open.2", "b.txt", r"C:\b.txt", false),
    ];
    let out = inline_items_from_result(&result(items), Lang::ZhCn);
    assert_eq!(out.len(), 3, "2 条文件 + 查看更多");
    assert!(out[..2].iter().all(|it| it.id.starts_with("files.open.")));
    assert!(
        out.iter().all(|it| it.id != "files.index_truncated"),
        "截断提示不得进入内联文件分组"
    );
}

/// 去抖状态：查询变化重置代次与到期时刻；reset_scheduling 保留在途接收端。
#[test]
fn inline_state_query_change_resets_generation_and_keeps_rx() {
    let mut st = InlineFileState {
        rx: Some(mpsc::channel().1),
        ..Default::default()
    };
    let g = st.generation;
    st.last_query = Some("old".into());
    st.due = Some(Instant::now());
    st.reset_scheduling();
    assert_eq!(st.generation, g.wrapping_add(1));
    assert!(st.last_query.is_none());
    assert!(st.due.is_none());
    assert!(st.rx.is_some(), "离开根页不得丢弃在途接收端");
    st.reset_for_aggregation();
    assert!(st.rx.is_none(), "聚合重启丢弃旧环境在途请求");
}

/// 超时后同查询只自动补发一次：第一次排定重试，第二次交给留痕。
#[test]
fn inline_failure_retries_once_then_gives_up() {
    let mut st = InlineFileState::default();
    assert_eq!(st.retries, 0);
    assert!(st.schedule_retry("readme"), "首次失败应排定自动重试");
    assert_eq!(st.retries, 1);
    assert_eq!(st.last_query.as_deref(), Some("readme"));
    assert!(st.due.is_some(), "重试必须有自己的到期时刻，不能立刻重发");
    assert!(!st.schedule_retry("readme"), "同一查询不重复重试");
    assert_eq!(st.retries, 1);
    // 改查询 → 重置 → 新查询重新拥有一次重试额度。
    st.reset_scheduling();
    assert_eq!(st.retries, 0);
    assert!(st.schedule_retry("cargo"));
    assert_eq!(st.retries, 1);
}

/// 失败占位行：走宿主内部分发（Enter 重试），且不能被当成文件行。
#[test]
fn failed_item_is_clickable_host_row() {
    let it = failed_item(Lang::ZhCn);
    assert_eq!(it.id, INLINE_FAILED_ITEM_ID);
    assert_eq!(it.ext_id, HOST_CUSTOM_EXT_ID);
    assert!(!it.title.is_empty());
    assert!(!it.subtitle.contains('\\'), "提示行副标题不得是路径");
    assert!(
        matches!(
            it.icon.as_ref(),
            Some(Icon { kind: IconKind::Glyph, value }) if value == "\u{E721}"
        ),
        "失败重试行同样须带搜索图标"
    );
    assert!(
        it.tags.iter().any(|t| t == "hint"),
        "提示行须带 hint 标签（ui/row.rs 据此把副标题放右列）"
    );
    assert!(matches!(it.command, CommandRef::Invoke));
    assert_eq!(it.section, "文件");
    let en = failed_item(Lang::EnUs);
    assert_eq!(en.section, "Files");
    assert_ne!(en.title, it.title);
}

/// A1：文件页首屏缓存随调度重置 / 失败重试 / 唤起 / 聚合重启清空（不得跨查询
/// 或跨进程复用旧查询的完整结果）。
#[test]
fn page_seed_cleared_by_reset_and_retry() {
    let seed = || InlinePageSeed {
        query: "补丁".into(),
        items: vec![PanelItem::new("汉化补丁.zip")],
    };
    let mut st = InlineFileState {
        seed: Some(seed()),
        ..Default::default()
    };
    st.reset_scheduling();
    assert!(st.seed.is_none(), "reset_scheduling 必须清空文件页首屏缓存");
    st.seed = Some(seed());
    assert!(st.schedule_retry("补丁"), "首次失败排定重试");
    assert!(st.seed.is_none(), "失败重试期间不得保留旧首屏缓存");
    st.seed = Some(seed());
    st.on_show();
    assert!(st.seed.is_none(), "重新显示清空缓存");
    st.seed = Some(seed());
    st.reset_for_aggregation();
    assert!(st.seed.is_none(), "聚合重启清空缓存");
}

/// A1：`is_loading` 的占位结果不写成文件页首屏缓存（占位列表不是权威结果）；
/// 正常结果按**完整**条目缓存（未被内联的目录过滤裁剪）。
#[test]
fn page_seed_skipped_for_loading_placeholder_and_keeps_full_items() {
    let loading = GetItemsResult {
        items: vec![file_cmd("files.open.1", "a.txt", r"C:\a.txt", false)],
        has_more_items: false,
        is_loading: true,
    };
    assert!(
        page_seed_from_result("补丁", &loading, Lang::ZhCn).is_none(),
        "is_loading 占位结果不得成为文件页首屏缓存"
    );
    let ok = result(vec![
        file_cmd("files.open.1", "a.txt", r"C:\a.txt", false),
        file_cmd("files.open.2", "dir", r"C:\dir", true),
    ]);
    let seed = page_seed_from_result("补丁", &ok, Lang::ZhCn).expect("正常结果应缓存");
    assert_eq!(seed.query, "补丁");
    assert_eq!(
        seed.items.len(),
        2,
        "缓存保留完整结果（含目录行，不按内联口径裁剪）"
    );
    assert!(seed
        .items
        .iter()
        .any(|it| it.tags.iter().any(|t| t == "dir")));
}
