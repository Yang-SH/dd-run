use super::*;
use crate::test_support::make_app;

/// L3（M6.4）：顶层 `items_changed`（合并窗口到期）应触发 Root 全量重聚合，
/// 而非仅弹 Toast。验证 `tick_refresh` 顶层分支正确调用 `restart_aggregation`。
#[test]
fn tick_refresh_top_triggers_restart_aggregation() {
    let mut app = make_app();
    app.pool.aggregating = false; // 明确初始态，验证顶层分支确实触发重聚合
                                  // 模拟已收到顶层 items_changed 且合并窗口已到期
    app.view.refresh = Some(RefreshState {
        page_id: String::new(),
        ready_at: Instant::now(),
        top: true,
    });
    app.tick_refresh();
    assert!(
        app.pool.aggregating,
        "顶层 items_changed 到期应触发 Root 全量重聚合（restart_aggregation）"
    );
    assert!(
        app.pool.aggregate_rx.is_some(),
        "重聚合应建立聚合结果接收端（poll_aggregate 落地新 Root）"
    );
}

/// 页级刷新到期走原单页重拉路径，不触发全量重聚合（与顶层分支区分）。
#[test]
fn tick_refresh_page_does_not_restart_aggregation() {
    let mut app = make_app();
    app.pool.aggregating = false; // 明确初始态，验证页级分支不触发重聚合
    app.view.refresh = Some(RefreshState {
        page_id: "some.page".to_string(),
        ready_at: Instant::now(),
        top: false,
    });
    app.tick_refresh();
    assert!(
        !app.pool.aggregating,
        "页级 items_changed 刷新不应触发全量重聚合（走 dispatch_fetch_page）"
    );
}
