use super::backdrop_theme_needs_sync;
use crate::settings::BorderMode;
use eframe::egui;

/// 2026-12-22 真机反馈「暗色模式，面板有一圈白色的框」回归：
/// 材质生效时，实际明暗与最近一次写入 DWM 的明暗不一致就必须重写属性；
/// 一致则零调用；材质未生效时不由本路径介入。
#[test]
fn sync_only_when_active_theme_differs_from_applied() {
    // 系统亮 → 暗：上次写的是亮色描边 #D1D1D1，必须按暗色重写（否则白框）。
    assert!(backdrop_theme_needs_sync(true, Some(false), true));
    // 暗 → 亮：同样要跟随。
    assert!(backdrop_theme_needs_sync(true, Some(true), false));
    // 明暗未变：不重复发 DWM 调用（每帧调用零开销）。
    assert!(!backdrop_theme_needs_sync(true, Some(true), true));
    assert!(!backdrop_theme_needs_sync(true, Some(false), false));
    // 材质未生效：无描边/染色可改，交 refresh_backdrop 全量应用。
    assert!(!backdrop_theme_needs_sync(false, Some(true), false));
    assert!(!backdrop_theme_needs_sync(false, None, true));
    // 异常兜底：材质生效但尚无记录 → 补写一次。
    assert!(backdrop_theme_needs_sync(true, None, true));
}

/// 中性描边色必须随明暗切换：暗色取外框专用 `window_border` #333333（近黑
/// 面板上不再像白框——亮色 #D1D1D1 与暗底 border_strong #666666 都曾被真机
/// 反馈为「白框」）；边框模式「关」时恒停画，不随主题变化。
#[test]
fn neutral_border_color_follows_theme_and_off_stops_drawing() {
    let mut app = crate::test_support::make_app();
    app.draft.settings.border_mode = BorderMode::Neutral;
    assert_eq!(
        app.border_color(true),
        Some(egui::Color32::from_rgb(0x33, 0x33, 0x33)),
        "暗色主题中性描边 = window_border 深灰弱描边"
    );
    assert_eq!(
        app.border_color(false),
        Some(egui::Color32::from_rgb(0xD1, 0xD1, 0xD1)),
        "亮色主题中性描边 = window_border（= 亮调 border_strong）"
    );
    app.draft.settings.border_mode = BorderMode::None;
    assert_eq!(app.border_color(true), None);
    assert_eq!(app.border_color(false), None);
}
