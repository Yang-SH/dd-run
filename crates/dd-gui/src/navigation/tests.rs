use super::*;

fn item(id: &str) -> PanelItem {
    PanelItem::new(id)
}

fn root() -> PageStack {
    PageStack::new(PageState::root(vec![item("r1"), item("r2")]))
}

#[test]
fn root_starts_at_depth_one() {
    let stack = root();
    assert_eq!(stack.depth(), 1);
    assert!(stack.at_root());
    assert_eq!(stack.current().page_id, None);
}

#[test]
fn push_enters_nested_page_and_back_returns() {
    let mut stack = root();
    stack.push(PageState::nested(
        "p1",
        "Page One",
        "ext.a",
        vec![item("p1a")],
    ));
    assert_eq!(stack.depth(), 2);
    assert!(!stack.at_root());
    assert_eq!(stack.current().page_id.as_deref(), Some("p1"));
    assert_eq!(stack.current().title, "Page One");
    assert_eq!(stack.current().ext_id, "ext.a", "嵌套页记录来源扩展");

    let popped = stack.go_back().expect("嵌套页可返回");
    assert_eq!(popped.page_id.as_deref(), Some("p1"));
    assert_eq!(stack.depth(), 1);
    assert!(stack.at_root());
}

#[test]
fn go_back_on_root_returns_none() {
    let mut stack = root();
    assert_eq!(stack.go_back(), None, "Root 不可再返回，关闭由 UI 决定");
    assert_eq!(stack.depth(), 1);
}

/// 补拉预备：列表为空 → **不**立即切骨架，而是延迟到期
///（二轮 2026-09-14：快速补拉立即切骨架只闪几帧 → 延迟化）。
#[test]
fn begin_refetch_empty_list_defers_skeleton() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![]);
    let t0 = Instant::now();
    page.begin_refetch(t0);
    assert!(!page.is_loading, "不立即切骨架（保持原展示）");
    assert!(!page.skeleton_due(t0), "刚发起：延迟未到 → 不画骨架");
    assert!(
        !page.skeleton_due(t0 + PAGE_LOADING_DELAY - Duration::from_millis(1)),
        "差 1ms 仍未到期"
    );
    assert!(
        page.skeleton_due(t0 + PAGE_LOADING_DELAY),
        "到期 → 画骨架（慢补拉）"
    );
}

/// 补拉预备：**不清 `empty`**（清空会瞬时渲染出另一种空态 → 闪烁）。
#[test]
fn begin_refetch_keeps_empty_until_landing() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![]);
    page.empty = Some("该页暂无内容".to_string());
    page.begin_refetch(Instant::now());
    assert_eq!(
        page.empty.as_deref(),
        Some("该页暂无内容"),
        "空态文案交由落地替换，不在发起时清空"
    );
}

/// 补拉预备：有旧结果 → 保留展示（stale-while-revalidate），不闪骨架。
#[test]
fn begin_refetch_keeps_stale_results_without_skeleton() {
    let mut page = PageState::nested(
        "p1",
        "文件搜索",
        "com.ddrun.filesearch",
        vec![item("f1"), item("f2")],
    );
    let t0 = Instant::now();
    page.begin_refetch(t0);
    assert!(!page.is_loading, "有旧结果 → 不进骨架，继续展示");
    assert!(page.skeleton_after.is_none(), "有旧结果 → 无延迟骨架");
    assert!(!page.skeleton_due(t0 + PAGE_LOADING_DELAY));
}

/// 落地清除延迟骨架标记（无论成功 / 失败）。
#[test]
fn clear_refetch_drops_deferred_skeleton() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![]);
    page.begin_refetch(Instant::now());
    assert!(page.skeleton_after.is_some());
    page.clear_refetch();
    assert!(page.skeleton_after.is_none());
    assert!(!page.skeleton_due(Instant::now() + PAGE_LOADING_DELAY * 4));
}

/// 补拉预备：首拉已在 Loading（`open_page`）→ 不改动 `is_loading`，不回退。
#[test]
fn begin_refetch_keeps_existing_loading_state() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![]);
    page.is_loading = true;
    page.begin_refetch(Instant::now());
    assert!(page.is_loading, "首拉 Loading 不被预备逻辑改动");
}

#[test]
fn query_scroll_waits_for_final_results_and_is_consumed_once() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![item("f1")]);
    page.mark_query_scroll_pending();

    page.finish_query_scroll(true);
    assert!(page.scroll_to_top_pending, "加载中的结果不能提前触发回顶");
    assert!(!page.scroll_to_top);

    page.finish_query_scroll(false);
    assert!(!page.scroll_to_top_pending);
    assert!(page.take_scroll_to_top());
    assert!(!page.take_scroll_to_top(), "回顶请求只能消费一次");
}

#[test]
fn query_scroll_does_not_request_top_for_empty_results_or_failure() {
    let mut page = PageState::nested("p1", "文件搜索", "com.ddrun.filesearch", vec![]);
    page.mark_query_scroll_pending();
    page.finish_query_scroll(false);
    assert!(!page.scroll_to_top_pending);
    assert!(!page.take_scroll_to_top(), "空列表不需要回顶");

    page.mark_query_scroll_pending();
    page.cancel_query_scroll();
    assert!(!page.scroll_to_top_pending);
    assert!(!page.take_scroll_to_top(), "失败不得遗留回顶请求");
}

#[test]
fn go_home_clears_all_nested_pages() {
    let mut stack = root();
    stack.push(PageState::nested("p1", "One", "ext.a", vec![]));
    stack.push(PageState::nested("p2", "Two", "ext.a", vec![]));
    stack.go_home();
    assert_eq!(stack.depth(), 1);
    assert!(stack.at_root());
    assert_eq!(stack.current().page_id, None);
}

#[test]
fn root_mut_replaces_items_keeping_stack() {
    let mut stack = root();
    stack.push(PageState::nested("p1", "One", "ext.a", vec![]));
    let root = stack.root_mut();
    root.list = PanelState::new(vec![item("new")]);
    assert_eq!(stack.depth(), 2, "替换 Root 列表不影响嵌套页");
    assert_eq!(stack.root_mut().list.visible_count(), 1);
}

#[test]
fn settings_page_pushes_and_pops_like_nested_page() {
    // M5 批次 4.0：设置页复用页面栈——Esc（go_back）返回原页面
    let mut stack = root();
    stack.push(PageState::nested("p1", "One", "ext.a", vec![item("x")]));
    stack.push(PageState::settings());
    assert_eq!(stack.depth(), 3);
    assert!(stack.current().is_settings, "栈顶为设置页");
    assert_eq!(stack.current().page_id.as_deref(), Some("__settings__"));
    assert_eq!(stack.current().list.visible_count(), 0, "设置页列表恒为空");

    let popped = stack.go_back().expect("设置页可返回");
    assert!(popped.is_settings);
    assert!(!stack.current().is_settings);
    assert_eq!(
        stack.current().page_id.as_deref(),
        Some("p1"),
        "回到原嵌套页"
    );
}

#[test]
fn settings_page_never_confused_with_nested_page() {
    // 设置页不是扩展嵌套页：is_settings 标记与 page_id 双重区分
    let nested = PageState::nested("p1", "One", "ext.a", vec![]);
    assert!(!nested.is_settings);
    let settings = PageState::settings();
    assert!(settings.is_settings);
    assert_ne!(settings, nested);
}
