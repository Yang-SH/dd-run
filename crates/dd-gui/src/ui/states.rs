//! 列表空态/加载态绘制与辅助色计算。

use crate::theme;
use crate::ui::panel::SEARCH_GLYPH;
use crate::ui::settings_view::accent_soft;
use eframe::egui;

/// 单个列表项行（设计稿 01 ueli 式布局）：**图标 20px 列 + 名称 + 描述徽标
/// （名称右侧）+ Tag chips（贴右）**；40px 高（[`theme::ROW_H`]，D8）。
///
/// 行态（设计稿 CSS `.row`）：
/// - hover → [`theme::Palette::row_hover`] 填充；
/// - 选中 → [`theme::Palette::row_selected`] 填充 + 左侧 3px accent 指示条
///   （top/bottom 8px、圆角 2）；
/// - subtitle 从第二行改为**描述徽标**（badge 底、圆角 4、text-2 11px、限宽 220）；
/// - tags 为 pill chip（chip 底、text-3 10.5px）。
///
/// 返回整行可交互响应（hover + click 感知），供 `draw_list` 做
/// 「悬停高亮 / 单击执行」与「选中项滚入可视区」。
/// `icon` = [`crate::ui::icons::resolve_icons_readonly`] 预解析结果（`None` 项 = 弱色占位
/// glyph，对齐不变——I1 修订原「空列」决策）。
///
/// 行背景在 Frame 之前按**预算行矩形**判定 hover（`ui.rect_contains_pointer`），
/// 避免依赖交互响应回读的帧延迟；预算矩形与实际分配矩形一致的前提是行前无
/// 其它布局消耗（ScrollArea 内逐行调用，成立）。
/// 纯空态（设计稿 02 屏 `.empty`）：搜索图标 glyph 30px/text-3 + 标题
/// 16px/600/text（base400）+ 可选描述 12px/text-3（caption1），居中、间距 10px。
pub(crate) fn draw_empty_state(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    title: &str,
    desc: Option<&str>,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(theme::EMPTY_TOP);
        ui.label(
            egui::RichText::new(SEARCH_GLYPH.to_string())
                .size(theme::EMPTY_ICON)
                .color(p.text3),
        );
        ui.add_space(10.0);
        // B1：空态标题 16px/600（base400）走 semibold 族；2026-09-13 追加
        // 0.05em 字距（semibold_title，缓解雅黑 Bold 小字号「压缩」观感）。
        ui.label(crate::theme::semibold_title(title, 16.0).color(p.text));
        if let Some(desc) = desc {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(desc)
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.text3),
            );
        }
    });
}

// ── Loading 态（设计稿 §07.2，C 组批次 C2）────────────────────────────

/// 骨架行名称条宽度占行宽比例（行 `idx` 决定、确定性）。设计稿 §07 mockup：
/// 三行 name 34%（CSS 默认）/26%/30%。B5：行内两段式后骨架行只保留名称条
/// （右列描述条移除，保证 Loading → 内容无布局跳动，A3 口径）。
pub(crate) fn skeleton_name_fraction(idx: usize) -> f32 {
    const NAME: [f32; 3] = [0.34, 0.26, 0.30];
    NAME[idx % 3]
}

/// 两色按 `s`（0..1）线性插值。
pub(crate) fn lerp_color(a: egui::Color32, b: egui::Color32, s: f32) -> egui::Color32 {
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * s.clamp(0.0, 1.0)).round() as u8
    };
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// shimmer 颜色：Fluent stencil1 ↔ stencil2 按 1.4s 周期平滑往返（C-02）。
/// 暗色两端均比画布亮、亮色两端比画布灰——骨架在两种主题下都有可见差。
/// `time` 秒。
pub(crate) fn shimmer_color(p: &theme::Palette, time: f64) -> egui::Color32 {
    let t = (time % 1.4) / 1.4;
    let s = (0.5 - 0.5 * (std::f64::consts::TAU * t).cos()) as f32;
    lerp_color(p.stencil1, p.stencil2, s)
}

/// Loading 态（§07.2）：Spinner（22×22、环宽 2.5px、accent 旋转弧 +
/// accent-soft 底环、0.9s/圈）+ caption「正在加载…」+ 3 条骨架行
/// （行高 `m.row_h`：图标块 `m.icon_cell`×`m.icon_cell` 圆角 6 + 名称条
/// 12px 高 + 描述条 10px 高右对齐，shimmer 底色）。加载完成行高一致 →
/// 无布局跳动（A3）——骨架行随密度档（F2）与结果行同源。
///
/// 占位设计：不改拉取时序与超时语义（`TIMEOUT_GET_ITEMS` 不变）。
/// 动画由调用方 `request_repaint_after` 驱动（egui 按需重绘）。
pub(crate) fn draw_loading_state(
    ui: &mut egui::Ui,
    lang: crate::settings::Lang,
    p: &theme::Palette,
    dark: bool,
    time: f64,
    m: theme::ListMetrics,
) {
    // ── Spinner + 文案（`.loading`：居中、gap 12；S-11：24/2/1.5s） ──
    ui.vertical_centered(|ui| {
        ui.add_space(theme::LOADING_TOP);
        let size = theme::SPINNER_SIZE;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let center = rect.center();
        let stroke = theme::SPINNER_STROKE;
        let radius = size / 2.0 - stroke / 2.0; // 环中径
                                                // 底环：accent-soft 全圆
        ui.painter().circle_stroke(
            center,
            radius,
            egui::Stroke::new(stroke, accent_soft(dark, p)),
        );
        // 旋转弧：1.5s/圈 + 弧长 30°–255° 呼吸（S-11，平滑往返）
        let t = (time % theme::SPINNER_PERIOD as f64) / theme::SPINNER_PERIOD as f64;
        let a0 = t * std::f64::consts::TAU;
        let breathe = 0.5 - 0.5 * (std::f64::consts::TAU * t).cos();
        let deg = |d: f64| d.to_radians();
        let arc = deg(30.0) + (deg(255.0) - deg(30.0)) * breathe;
        const SEGS: usize = 24;
        let pts: Vec<egui::Pos2> = (0..=SEGS)
            .map(|i| {
                let a = a0 + arc * i as f64 / SEGS as f64;
                egui::pos2(
                    center.x + (radius as f64 * a.cos()) as f32,
                    center.y + (radius as f64 * a.sin()) as f32,
                )
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            pts,
            egui::Stroke::new(stroke, p.accent_stroke),
        ));
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(crate::text::t(lang, "panel.loading"))
                .size(14.0)
                .line_height(Some(20.0))
                .color(p.text3),
        );
    });

    // ── 3 条骨架行（`.skel-row`：min-height 40、padding 8 10 8 8、gap 12）──
    // B5：与结果行两段式同构——图标块 + 名称条，无右列描述条。
    for idx in 0..3usize {
        let name_frac = skeleton_name_fraction(idx);
        let c = shimmer_color(p, time + idx as f64 * 0.18); // 各行相位微错开
        let (row, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), m.row_h),
            egui::Sense::hover(),
        );
        let cy = row.center().y;
        // 图标块 m.icon_cell×m.icon_cell 圆角 6（与结果行图标格同源，F2）
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(row.min.x + 8.0 + m.icon_cell / 2.0, cy),
            egui::vec2(m.icon_cell, m.icon_cell),
        );
        ui.painter()
            .rect_filled(icon_rect, egui::CornerRadius::same(6), c);
        // 名称条 12px 高
        let name_rect = egui::Rect::from_min_size(
            egui::pos2(icon_rect.right() + 12.0, cy - 6.0),
            egui::vec2(row.width() * name_frac, 12.0),
        );
        ui.painter()
            .rect_filled(name_rect, egui::CornerRadius::same(3), c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── C 组批次 C2：Loading 骨架（§07.2，验收 A3） ────────────────

    #[test]
    fn skeleton_name_fraction_is_deterministic_and_in_design_range() {
        // 设计稿 §07 mockup：name 34/26/30（B5：描述条移除，仅保留名称条）
        let expected = [0.34, 0.26, 0.30];
        for idx in 0..6usize {
            assert_eq!(
                skeleton_name_fraction(idx),
                expected[idx % 3],
                "行 {idx} 宽度确定且符合设计稿"
            );
        }
    }

    #[test]
    fn shimmer_color_oscillates_between_stencil_tokens() {
        // C-02：骨架 shimmer = stencil1 ↔ stencil2（Fluent colorNeutralStencil）。
        for dark in [true, false] {
            let p = theme::Palette::of(dark);
            assert_eq!(shimmer_color(&p, 0.0), p.stencil1, "t=0 → stencil1（亮端）");
            assert_eq!(
                shimmer_color(&p, 0.7),
                p.stencil2,
                "t=半周期 → stencil2（暗端）"
            );
            let mid = shimmer_color(&p, 0.35);
            assert_ne!(mid, p.stencil1, "中间相位 ≠ 两端色");
            assert_ne!(mid, p.stencil2, "中间相位 ≠ 两端色");
        }
        // 验收：暗色骨架比画布亮；亮色骨架比画布灰（可见差）。
        let d = theme::Palette::dark();
        assert_ne!(d.stencil1, d.panel, "暗色 stencil1 应区别于画布");
        assert_ne!(d.stencil2, d.panel, "暗色 stencil2 应区别于画布");
        let l = theme::Palette::light();
        assert_ne!(l.stencil1, l.panel, "亮色 stencil1 应区别于画布");
        assert_ne!(l.stencil2, l.panel, "亮色 stencil2 应区别于画布");
    }
}
