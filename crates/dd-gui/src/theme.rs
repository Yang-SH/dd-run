//! UI 视觉主题层：设计稿 v4 token → egui `Style`/`Visuals`。
//!
//! 契约来源：`cmdpal-ui-mockups.html`（v4，Fluent 2 token 驱动）05「alias token
//! 映射表」+ 05.1 字号 ramp + CSS 组件派生值（searchbar / Tag / 键帽 / 页脚状态点）。
//! 亮暗两套视觉分别注册到 egui（`set_visuals_of(Theme::Dark|Light)`），主题偏好
//! `System` 跟随系统；无系统主题信息时 egui 回落暗色（设计稿 05 note「默认暗色」）。
//!
//! 语义：本模块是**唯一 token 源**——绘制层不写裸色值（`Visuals` 覆盖不了的
//! 场景：行 hover/选中填充、左侧 accent 指示条、Tag/键帽底、搜索框聚焦下划线、
//! 页脚状态点等，统一经 [`Palette`] 取色）。

// 本 crate 未直接依赖 `egui`（bin 层经 `eframe::egui` re-export 使用）；
// lib 层统一走同一路径，避免重复声明 egui 依赖。
//
// 批次 C（refactor-structure-2026-10-21.md §4.3）目录化：tokens / palette / backdrop /
// visuals 四子模块按主题切分，公开项经 `pub use` 桥再导出，调用方的既有路径保持
// 不变（批次 E 起 lib 内自引用统一写 `crate::`）；tests 原位保留在本文件。
mod backdrop;
mod palette;
mod surface_palette;
mod tokens;
mod visuals;

pub use backdrop::{
    backdrop_config, card_fill, panel_tint_cap, panel_tint_with_opacity, row_fills,
    BackdropStyleConfig, RowFillProfile, RowFills, CARD_GLASS_ALPHA_DARK, CARD_GLASS_ALPHA_LIGHT,
    TINT_CAP_ACRYLIC, TINT_CAP_MICA,
};
#[cfg(test)]
pub(crate) use palette::with_test_high_contrast;
pub use palette::{
    contrast_ratio, dialog_shadow, high_contrast, menu_shadow, mix, overlay, set_high_contrast,
    toast_shadow, HcColors, Palette, CTX_ANCHOR_OFFSET, CTX_ICON, CTX_ITEM_GAP, CTX_ITEM_H,
    CTX_ITEM_PAD_X, CTX_MENU_MARGIN, CTX_MENU_MAX_W, CTX_MENU_MIN_W, CTX_MENU_PAD, CTX_SEP_H,
    CTX_SEP_INSET,
};
pub use surface_palette::{CatKind, PageHue, SurfacePalette};
pub(crate) use tokens::mark_semibold_ready;
pub(crate) use tokens::set_ui_animations;
pub use tokens::ui_animations_enabled;
pub use tokens::{
    body1, body1_strong, body2, caption1, caption1_strong, caption2, has_cjk, line_height_for,
    semibold, semibold_family_for, semibold_title, subtitle1, subtitle2, title_tracking,
    ListMetrics, ACCENT_BAR_W, BACK_SIZE, DESC_LINE_H, DIALOG_MAX_W, DOT_GAP, DOT_SIZE, EMPTY_ICON,
    EMPTY_TOP, FASTER, FOCUS_RING_W, FOOTER_FONT, FOOTER_GAP, FOOTER_PAD_X, FOOTER_PAD_Y,
    GEAR_FONT, GEAR_GLYPH, GEAR_SIZE, KEYCAP_DESC_GAP, KEYCAP_FONT, KEYCAP_GAP, KEYCAP_H,
    KEYCAP_PAD_X, KEYCAP_RADIUS, LIST_CAT_PT, LIST_GLYPH_PT, LIST_ICON_CELL, LIST_ICON_GAP,
    LIST_TITLE_PT, LOADING_TOP, NORMAL, ROW_H, ROW_RADIUS, SEARCHBAR_BREATH_MIN,
    SEARCHBAR_BREATH_PERIOD, SEARCHBAR_FOCUS_ENV, SEARCHBAR_H, SEARCHBAR_RADIUS,
    SEMIBOLD_CJK_MIN_PT, SEMIBOLD_FAMILY, SEMIBOLD_TEXT_FAMILY, SETTINGS_CARD_GAP, SETTINGS_PAD_X,
    SPINNER_PERIOD, SPINNER_SIZE, SPINNER_STROKE, TOAST_BOTTOM, TOAST_MARGIN, TOAST_W, ULTRA_FAST,
};

/// F-08：状态过渡进度（0→1）。动画关闭时直出目标值；开启时按 `dur` 插值。
pub fn anim_bool(ctx: &eframe::egui::Context, id: eframe::egui::Id, on: bool, dur: f32) -> f32 {
    if ui_animations_enabled() {
        ctx.animate_bool_with_time(id, on, dur)
    } else if on {
        1.0
    } else {
        0.0
    }
}

/// F-04：浮层入场进度。浮层**缺席帧**必须先以 `false` 播种（egui 首次调用
/// `animate_bool_with_time` 会直接返回目标值，不播种就没有 0→1 过程）。
pub fn entrance(ctx: &eframe::egui::Context, id: eframe::egui::Id, present: bool) -> f32 {
    if present {
        anim_bool(ctx, id, true, NORMAL)
    } else {
        let _ = anim_bool(ctx, id, false, NORMAL);
        0.0
    }
}

/// F-04：入场滑入位移（8px → 0）。
pub fn entrance_offset(t: f32) -> f32 {
    (1.0 - t.clamp(0.0, 1.0)) * 8.0
}
pub use visuals::{apply, apply_panel_tint, theme_preference, tint_color, visuals, Colorization};

#[cfg(test)]
mod tests;
