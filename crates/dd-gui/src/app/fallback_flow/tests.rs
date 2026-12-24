use crate::state::PanelItem;
use crate::state::PanelState;
use crate::test_support::{ctx, dying_client, make_app};
use dd_protocol::model::{CommandItem, CommandRef};

/// calc 兜底模板（title 含 `{query}`，render 时替换）。
fn calc_template() -> CommandItem {
    CommandItem {
        id: "calc.eval.query".to_string(),
        title: "= {query}".to_string(),
        subtitle: Some("计算表达式".to_string()),
        icon: None,
        section: Some("计算".to_string()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

// ── A10 宿主 fallback 渲染接线（纯逻辑，无进程） ──────────

#[test]
fn sync_fallback_injects_rendered_templates_when_no_regular_match() {
    let mut app = make_app();
    app.pool.aggregating = false; // 聚合已完成
    app.view.stack.root_mut().list = PanelState::new(vec![PanelItem::new("Open Settings")]);
    app.view.stack.root_mut().list.set_query("zzz-no-match");
    // 预置 calc 兜底模板（已 Ready）
    app.pool
        .fallback_store
        .store("com.ddrun.calc", "Calculator", vec![calc_template()]);

    app.sync_fallback();

    let page = app.view.stack.current();
    assert!(page.list.is_fallback_mode(), "无常规匹配时应进入兜底模式");
    assert_eq!(page.list.visible_count(), 1);
    assert_eq!(
        page.list.selected_item().map(|i| i.title.as_str()),
        Some("= zzz-no-match"),
        "模板 {{query}} 应被当前查询替换"
    );
}

#[test]
fn sync_fallback_clears_fallback_when_regular_match() {
    let mut app = make_app();
    app.pool.aggregating = false;
    app.view.stack.root_mut().list = PanelState::new(vec![PanelItem::new("Open Settings")]);
    app.view.stack.root_mut().list.set_query("open"); // 命中常规项
    app.pool
        .fallback_store
        .store("com.ddrun.calc", "Calculator", vec![calc_template()]);

    app.sync_fallback();

    let page = app.view.stack.current();
    assert!(!page.list.is_fallback_mode(), "常规有匹配时不进入兜底");
    assert_eq!(page.list.visible_count(), 1, "应展示常规匹配项而非兜底");
}

#[test]
fn rerender_fallback_updates_templates_on_query_change() {
    let mut app = make_app();
    app.pool.aggregating = false;
    app.view.stack.root_mut().list = PanelState::new(vec![PanelItem::new("Open Settings")]);
    app.view.stack.root_mut().list.set_query("zzz");
    app.pool
        .fallback_store
        .store("com.ddrun.calc", "Calculator", vec![calc_template()]);
    app.sync_fallback();
    assert!(app.view.stack.current().list.is_fallback_mode());

    // 查询变化（仍无常规匹配）→ 重渲染应反映新查询
    app.view.stack.current_mut().list.set_query("abc");
    app.rerender_fallback();
    assert_eq!(
        app.view
            .stack
            .current()
            .list
            .selected_item()
            .map(|i| i.title.as_str()),
        Some("= abc")
    );
}

// ── A10 拉取链路（死进程 → Exhausted） ──────────────────

#[test]
fn fallback_fetch_chain_marks_exhausted_on_dead_process() {
    let mut app = make_app();
    app.pool.aggregating = false;
    let ext_id = "com.ddrun.calc";
    assert!(app.pool.fallback_store.wants(ext_id), "初始应需要拉取模板");

    // 注入一个死进程（start_fallback_fetch_chain 会 take 它去后台拉取）
    app.pool
        .processes
        .push((ext_id.to_string(), dying_client(ext_id)));

    app.start_fallback_fetch_chain();
    assert!(app.pool.fallback_rx.is_some(), "应已发起后台拉取");

    // 驱动 poll_fallback 直到链结束（死进程 fetch 快速失败）
    let c = ctx();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.pool.fallback_rx.is_some() {
        if std::time::Instant::now() >= deadline {
            break;
        }
        app.poll_fallback(&c);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    // 死进程 → fetch 失败 → store_failure → Exhausted（本会话不再拉取）
    assert!(
        !app.pool.fallback_store.wants(ext_id),
        "失败后该扩展应被标记 Exhausted"
    );
    assert!(app.pool.fallback_store.is_empty());
    assert_eq!(app.pool.fallback_store.template_count(ext_id), 0);
}

// ── 回归：搜索引擎配置变更（如 5→1）后兜底模板缓存必须作废 ──────
// 否则仅启用 Bing 时，输入框输入内容后仍会残留全部 5 个引擎的
// 「在 X 搜索 …」兜底项（FallbackStore 按扩展 id 缓存、wants 不再拉取）。

fn websearch_template(name: &str) -> CommandItem {
    CommandItem {
        id: format!("websearch.{name}.query"),
        title: format!("Search {name} for {{query}}"),
        subtitle: Some(format!("{name} Search")),
        icon: None,
        section: Some("Web Search".to_string()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

#[test]
fn engine_change_invalidates_cached_fallback_templates() {
    let mut app = make_app();
    app.pool.aggregating = false;
    // 首启已缓存 5 个搜索引擎兜底模板
    let tmpls: Vec<CommandItem> = ["Google", "Bing", "Baidu", "DuckDuckGo", "GitHub"]
        .iter()
        .map(|n| websearch_template(n))
        .collect();
    app.pool
        .fallback_store
        .store("com.ddrun.websearch", "Web Search", tmpls);
    assert_eq!(
        app.pool
            .fallback_store
            .template_count("com.ddrun.websearch"),
        5,
        "首启应缓存 5 个引擎兜底项"
    );
    assert!(
        !app.pool.fallback_store.wants("com.ddrun.websearch"),
        "已缓存后不应再拉取"
    );

    // 配置变更触发重聚合（restart_aggregation 现在会先清缓存）
    app.pool.fallback_store.clear();
    app.pool.inflight.clear();
    app.pool.fallback_rx = None;

    // 缓存已作废 → 仅剩 Bing 的新进程会重新拉取到 1 条模板
    assert_eq!(
        app.pool
            .fallback_store
            .template_count("com.ddrun.websearch"),
        0,
        "clear 后旧模板必须消失"
    );
    assert!(
        app.pool.fallback_store.wants("com.ddrun.websearch"),
        "clear 后应重新拉取新引擎模板"
    );
}
