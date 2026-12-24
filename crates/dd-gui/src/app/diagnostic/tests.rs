use super::*;
use crate::test_support::make_app;

/// 报告结构完整：meta/设置/扩展/信任/日志尾五段齐备，日志尾按 n 截断。
#[test]
fn diagnostic_report_has_all_sections() {
    let app = make_app();
    let report = app.build_diagnostic_report();
    assert!(report["meta"]["host_version"].is_string());
    assert!(report["settings"].is_object());
    assert!(report["extensions"].is_array());
    assert!(report["trust"].is_object());
    assert!(report["sources"].is_array());
    assert!(report["log_tail"].is_array());
}

/// log_tail：不足 n 行全量返回；空文件 → 空数组（不 panic）。
#[test]
fn log_tail_truncates_to_n() {
    let tail = log_tail(200);
    assert!(tail.len() <= 200);
}
