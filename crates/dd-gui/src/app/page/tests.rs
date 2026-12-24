use super::landing_is_stale;
use crate::app::inline_files::{sync_inline_files_in, InlineOutcome, InlinePageSeed};
use crate::app::{FILE_SEARCH_EXT_ID, FILE_SEARCH_PAGE_ID};
use crate::state::PanelItem;
use crate::test_support::{ctx, dying_client, exiting_ext, make_app};
use dd_protocol::messages::GetItemsResult;
use dd_protocol::model::{CommandItem, CommandRef, Icon, IconKind};
use std::sync::mpsc;

/// E2E 埋点回归锚（2026-10-07 首次真机采样暴露）：v3.11 原插桩
/// `e2e_dispatch_at` 全仓从未赋 `Some` → 落地 `zip` 恒 `None` → 样本
/// 永不创建（死代码 18 天，「真机采样待做」因此一直无人发现）。
/// 带词进页 + warm 分派后，input / dispatch 两起点必须**同时**在位。
#[test]
fn e2e_dispatch_at_set_on_warm_fetch() {
    let mut app = make_app();
    app.pool
        .processes
        .push(("com.ddrun.test".to_string(), dying_client("com.ddrun.test")));
    app.open_page(
        "com.ddrun.test",
        "files.results",
        Some("q".to_string()),
        None,
        None,
    );
    assert!(
        app.view.e2e_input_at.is_some(),
        "带词进页应设 input 感知起点"
    );
    assert!(
        app.view.e2e_dispatch_at.is_some(),
        "warm 分派应设 dispatch 起点——缺失即 E2E 样本永不创建（v3.11 漏赋值回归）"
    );
}

/// 请求期间用户又输入（当前 query ≠ 请求查询）→ 过期，不得落地。
/// 真机 2026-09-14：文件搜索输入后 ~1s 误显「该页暂无内容」即此路径。
#[test]
fn stale_when_current_query_differs_from_request() {
    assert!(landing_is_stale("报告", Some("报")));
    assert!(landing_is_stale("abc", Some("ab")));
}

/// 请求查询与页内当前一致 → 非过期，正常落地。
#[test]
fn not_stale_when_queries_match() {
    assert!(!landing_is_stale("报告", Some("报告")));
}

/// 页内框为空属合法初始态（GoToPage 无查询进页）→ 非过期，
/// 保留扩展初始过滤结果（既有语义不回退）。
#[test]
fn not_stale_when_current_query_empty() {
    assert!(!landing_is_stale("", Some("anything")));
    assert!(!landing_is_stale("", None));
}

/// 请求无查询（search=None）但页内已有输入 → 过期（用户进页后立即输入）。
#[test]
fn stale_when_request_had_no_search_but_page_has_query() {
    assert!(landing_is_stale("报告", None));
}

// ── A1（2026-12-24）：文件页首屏复用根页内联结果 ──────────────────────────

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

fn inline_get_items(items: Vec<CommandItem>) -> GetItemsResult {
    GetItemsResult {
        items,
        has_more_items: false,
        is_loading: false,
    }
}

/// A1：根页内联结果落地后缓存**完整**副本（含目录行）；`Ctrl+F` 带同查询进文件页
/// 直接用缓存作首屏——不发起 `get_items`、不占 `inflight`、客户端留在池内，首屏
/// 文件行可立即回车打开（pid 指向同一个 warm 进程）。
#[test]
fn file_page_seeded_from_inline_cache_without_second_fetch() {
    let mut app = make_app();
    app.pool.aggregating = false; // 聚合已完成
    app.window.visible = true;
    app.pool.exts.push(exiting_ext(FILE_SEARCH_EXT_ID, 0));
    app.pool.processes.push((
        FILE_SEARCH_EXT_ID.to_string(),
        dying_client(FILE_SEARCH_EXT_ID),
    ));
    app.view.stack.root_mut().list.set_query("补丁");
    let generation = app.pool.inline_files.generation;
    let (tx, rx) = mpsc::channel();
    tx.send(InlineOutcome {
        generation,
        query: "补丁".into(),
        proc: None,
        result: Ok(inline_get_items(vec![
            file_cmd(
                "files.open.1",
                "汉化补丁.zip",
                r"G:\补丁\汉化补丁.zip",
                false,
            ),
            file_cmd("files.open.2", "补丁目录", r"G:\补丁", true),
            file_cmd(
                "files.open.3",
                "补丁工具.exe",
                r"G:\补丁\补丁工具.exe",
                false,
            ),
        ])),
        reheat: false,
    })
    .unwrap();
    app.pool.inline_files.rx = Some(rx);
    app.poll_inline_files(&ctx());

    // 根页内联分组：只留非目录文件（2 条）+「查看更多」
    assert_eq!(app.view.stack.root().list.inline_len(), 3);
    // 缓存 = 完整结果（3 条，含目录行，供文件页目录浏览/右键动作）
    let seed = app
        .pool
        .inline_files
        .seed
        .as_ref()
        .expect("内联落地应写入文件页首屏缓存");
    assert_eq!(seed.query, "补丁");
    assert_eq!(seed.items.len(), 3);
    assert!(
        seed.items
            .iter()
            .any(|it| it.tags.iter().any(|t| t == "dir")),
        "缓存必须保留目录行"
    );

    app.open_file_search_from_panel();

    let page = app.view.stack.current();
    assert_eq!(page.page_id.as_deref(), Some(FILE_SEARCH_PAGE_ID));
    assert_eq!(page.list.query(), "补丁");
    assert!(!page.is_loading, "复用缓存进页不进入加载态");
    assert!(page.empty.is_none());
    let ids: Vec<&str> = page.list.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        ids,
        ["files.open.1", "files.open.2", "files.open.3"],
        "首屏 = 内联完整结果（含目录行）"
    );
    assert_eq!(
        page.list.confirm().map(|it| it.id.as_str()),
        Some("files.open.1"),
        "首行文件默认选中，Enter 直接打开"
    );
    assert!(app.pool.page_rx.is_none(), "不得发起二次 get_items");
    assert!(
        !app.pool.inflight.contains(FILE_SEARCH_EXT_ID),
        "首屏不占 inflight，回车不会被判「扩展忙」"
    );
    assert!(
        app.pool
            .processes
            .iter()
            .any(|(id, _)| id == FILE_SEARCH_EXT_ID),
        "客户端留在池内（pid 有效）"
    );

    // 下一帧绘制（离根页）：根页分组与首屏缓存一并清空
    let c = ctx();
    sync_inline_files_in(&c, &app.draft, &mut app.view, &mut app.pool);
    assert_eq!(app.view.stack.root().list.inline_len(), 0);
    assert!(app.pool.inline_files.seed.is_none(), "离根页后缓存清空");
}

/// A1 回退条件：查询不一致 / 客户端不在池内 → 不复用缓存，走既有拉取路径。
#[test]
fn file_page_falls_back_to_fetch_when_seed_mismatch_or_client_gone() {
    // 查询不一致：带 seed 但进页查询不同 → 正常 warm 拉取（占 inflight / page_rx）
    let mut app = make_app();
    app.pool.aggregating = false; // 聚合已完成
    app.pool.processes.push((
        FILE_SEARCH_EXT_ID.to_string(),
        dying_client(FILE_SEARCH_EXT_ID),
    ));
    app.pool.inline_files.seed = Some(InlinePageSeed {
        query: "补丁".into(),
        items: vec![PanelItem::new("汉化补丁.zip")],
    });
    app.open_page(
        FILE_SEARCH_EXT_ID,
        FILE_SEARCH_PAGE_ID,
        Some("其他".into()),
        None,
        None,
    );
    assert!(app.pool.page_rx.is_some(), "查询不一致 → 走正常 get_items");
    assert!(app.pool.inflight.contains(FILE_SEARCH_EXT_ID));

    // 客户端不在池内（被驱逐/崩溃）：即使查询一致也不得复用（pid 已失效）
    let mut app = make_app();
    app.pool.aggregating = false; // 聚合已完成
    app.pool.inline_files.seed = Some(InlinePageSeed {
        query: "补丁".into(),
        items: vec![PanelItem::new("汉化补丁.zip")],
    });
    app.open_page(
        FILE_SEARCH_EXT_ID,
        FILE_SEARCH_PAGE_ID,
        Some("补丁".into()),
        None,
        None,
    );
    assert!(app.pool.page_rx.is_none(), "无客户端不复用缓存也不派发");
    assert!(
        app.view.stack.current().empty.is_some(),
        "无客户端时走既有「扩展缺失」提示"
    );
}
