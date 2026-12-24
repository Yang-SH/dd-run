use super::landing_is_stale;
use crate::test_support::{dying_client, make_app};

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
