//! O12（2026-10-11）拆分自 `settings_view.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：设置页自绘控件族（chip / 卡片容器 / radio-card / 密度 pill / 滑杆 / 按钮 / 键帽 / 下拉框）。

use super::*;

pub(crate) fn draw_ext_chip(ui: &mut egui::Ui, text: &str, p: &theme::Palette) -> egui::Rect {
    // T-11：徽标去 monospace，10/14 语义 600（painter 单行，行高不适用）。
    let chip_font = theme::semibold(10.0);
    let text_w = text_width(ui, text, chip_font.clone());
    let w = text_w + 16.0;
    let h = 16.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(8), p.chip_bg);
    // S-12：Fluent Badge 描边透明（只靠 chip 底分层）。
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        chip_font,
        p.text3,
    );
    rect
}

/// 版本徽标 chip（设计稿 §08 mockup `.ext-chip`）：`v{version}` 文字。
/// 方案 v3.2 §8：轻染底 `wash_soft_on_panel` + 文字 `accent_stroke`（HC 回退
/// 中性 `chip_bg` / `text3`）；**不改** `draw_ext_chip`（页脚嵌套页 ext 徽标
/// 仍走中性 chip）。
pub(crate) fn draw_version_chip(
    ui: &mut egui::Ui,
    version: &str,
    p: &theme::Palette,
) -> egui::Rect {
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    let text = format!("v{version}");
    let chip_font = theme::semibold(10.0);
    let text_w = text_width(ui, &text, chip_font.clone());
    let w = text_w + 16.0;
    let h = 16.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let (bg, fg) = if s.hc {
        (p.chip_bg, p.text3)
    } else {
        (s.wash_soft_on_panel, p.accent_stroke)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(8), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        chip_font,
        fg,
    );
    rect
}

/// L1 卡头彩色徽章（方案 v3.2 §5.2）：28×28、圆角 6；底 = 色相浅染
/// （不透明卡走 `SurfacePalette::hue_*_badge_bg` = `mix(card, hue_fg, .22/.12)`；
/// 玻璃卡走色相前景未预乘 α .22/.12 叠在卡面上，保留透光）；glyph 16px 居中
/// +1px 光学下移、色 = 色相前景。HC 回退为纯 glyph 20px `text2`（无底块）。
pub(crate) fn draw_card_badge(
    ui: &mut egui::Ui,
    glyph: char,
    hue: theme::PageHue,
    p: &theme::Palette,
    glass_card: bool,
) -> egui::Rect {
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(CARD_BADGE, CARD_BADGE), egui::Sense::hover());
    let center = rect.center();
    if s.hc {
        ui.painter().text(
            center + egui::vec2(0.0, 1.0),
            egui::Align2::CENTER_CENTER,
            glyph,
            egui::FontId::proportional(CARD_ICON),
            p.text2,
        );
        return rect;
    }
    let fg = s.hue_fg(hue);
    let bg = if glass_card {
        let a: f32 = if dark { 0.22 } else { 0.12 };
        egui::Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), (a * 255.0).round() as u8)
    } else {
        s.hue_badge_bg(hue).unwrap_or(s.wash_soft_on_panel)
    };
    let radius = egui::CornerRadius::same(6);
    ui.painter().rect_filled(rect, radius, bg);
    ui.painter().text(
        center + egui::vec2(0.0, 1.0),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(16.0),
        fg,
    );
    rect
}

/// 统一卡头（方案 v3.2 §5.2 / §5.4）：彩色徽章（28×28）+ 12px 间距 + 标题列
/// （上行 L1 16/22 `semibold_title` `text`，下行 12/18 描述 `text3`）。
/// 全站所有 `draw_settings_card_frame` 卡（含隐藏卡与新拆卡）都经此绘制卡头。
pub(crate) fn draw_card_header(
    ui: &mut egui::Ui,
    glyph: char,
    title: &str,
    desc: &str,
    hue: theme::PageHue,
    p: &theme::Palette,
    glass_card: bool,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        draw_card_badge(ui, glyph, hue, p, glass_card);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.set_min_height(36.0);
            ui.label(crate::theme::semibold_title(title, 16.0).color(p.text));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(desc)
                        .size(12.0)
                        .line_height(Some(theme::DESC_LINE_H))
                        .color(p.text3),
                )
                .wrap(),
            );
        });
    });
}

/// L2 小标题 / 分区标题（方案 v3.2 §5.3）：**无图标**；12/16 `semibold_title`
/// `text` + 8px + 1px 横向渐隐线（`mix(border, TRANSPARENT, t)`，t 自左 0 →
/// 右 1）；槽位高 20px，上下留白 4 / 6。HC 下不画渐隐线（`l2_divider = None`）。
pub(crate) fn draw_section_title(ui: &mut egui::Ui, text: &str, p: &theme::Palette) {
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 20.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(crate::theme::semibold_title(text, 12.0).color(p.text));
            ui.add_space(8.0);
            let avail = ui.available_width().max(0.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, 20.0), egui::Sense::hover());
            if let Some(base) = s.l2_divider {
                let y = rect.center().y;
                let line = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), y - 0.5),
                    egui::pos2(rect.right(), y + 0.5),
                );
                let left = base;
                let right = theme::mix(base, egui::Color32::TRANSPARENT, 1.0);
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(line.left_top(), left);
                mesh.colored_vertex(line.right_top(), right);
                mesh.colored_vertex(line.right_bottom(), right);
                mesh.colored_vertex(line.left_bottom(), left);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(mesh));
            }
        },
    );
    ui.add_space(6.0);
}

/// 设置页卡片容器（Fluent 2 Card + 方案 v3.2 §8 品牌化）：
/// card 底（玻璃卡半透明）+ 1px `card_stroke` 描边 + 圆角 4 + padding 12；
/// 悬停时填充切 `card_hover`、描边切 `card_stroke_hover`（`Frame::begin/end`
/// 自带 hover 重绘）。`body` 在卡内绘制内容；调用方需自己管理各 section 的间距。
pub(crate) fn draw_settings_card_frame(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    glass_card: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    let mut prepared = egui::Frame::new()
        // 玻璃卡（材质生效时，2026-09-13 真机反馈）：材质从卡面透出；
        // 回退路径 = 实色 card（theme::card_fill 内部裁决）。
        .fill(theme::card_fill(dark, glass_card))
        .stroke(egui::Stroke::new(1.0, s.card_stroke))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::same(12))
        .begin(ui);
    prepared.content_ui.vertical(|ui| {
        // 卡片恒等宽（真机 2026-09-04 修复）：egui Frame 默认按内容最小宽
        // 收缩——内容只有短文本+checkbox 的卡片（「打开面板时显示」）实测窄
        // 84px（449 vs 533）。设计稿 §08.1 `.settings-card` 是 block 级全宽
        // 卡片，这里把内层 min_width 钉到可用宽，使所有卡片恒为全宽。
        ui.set_min_width(ui.available_width());
        body(ui);
    });
    // 悬停反馈：填充 card_hover + 描边 card_stroke_hover（玻璃卡保持原 alpha）。
    let content_rect = prepared.content_ui.min_rect();
    let outer = content_rect.expand(13.0); // inner_margin 12 + 1px 描边
    if crate::ui::focus::hover_ok(ui, outer) {
        let hover_fill = if glass_card {
            let a = if dark {
                theme::CARD_GLASS_ALPHA_DARK
            } else {
                theme::CARD_GLASS_ALPHA_LIGHT
            };
            egui::Color32::from_rgba_unmultiplied(
                p.card_hover.r(),
                p.card_hover.g(),
                p.card_hover.b(),
                a,
            )
        } else {
            p.card_hover
        };
        prepared.frame.fill = hover_fill;
        prepared.frame.stroke = egui::Stroke::new(1.0, s.card_stroke_hover);
    }
    let _ = prepared.end(ui);
}

/// 选中态 radio-card 的填充色（§08.1 line 486 `.radio-card.sel`）：
/// accent 软色叠加于 card 底之上。暗色 0.28 / 亮色 0.08 不透明度。
///
/// 绘制时由 `draw_radio_card` 直接 `rect_filled` 此色一次完成，不必先填
/// card 再叠 alpha——egui `rect_filled` 单色 + 边框即可等价视觉（卡片本身
/// 已 `draw_settings_card_frame` 在外层填过 card 底，此处填 alpha-多重 accent
/// 在视觉上与"accent_soft over card"等价）。
pub(crate) fn accent_soft(dark: bool, p: &theme::Palette) -> egui::Color32 {
    let alpha = if dark { 0.28 } else { 0.08 };
    p.accent.gamma_multiply(alpha)
}

/// 主题缩略图种类（B6③）：跟随系统 = 亮暗左右拼接、亮/暗 = 单色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeThumb {
    System,
    Light,
    Dark,
}

/// 单个迷你面板缩略图区域（B6③）：搜索栏条 + 选中行条（accent_stroke）+
/// 普通行条，全部取目标主题 `pal` 的现有 token 值，零魔法色值。
fn draw_thumb_region(painter: &egui::Painter, pal: &theme::Palette, r: egui::Rect) {
    // 搜索栏条（input_fill 底 + 1px border 描边）
    let sb = egui::Rect::from_min_size(
        egui::pos2(r.left() + 4.0, r.top() + 5.0),
        egui::vec2(r.width() - 8.0, 6.0),
    );
    painter.rect_filled(sb, egui::CornerRadius::same(2), pal.input_fill);
    painter.rect_stroke(
        sb,
        egui::CornerRadius::same(2),
        egui::Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
    // 选中行条（accent_stroke）
    let r1 = egui::Rect::from_min_size(
        egui::pos2(r.left() + 4.0, r.top() + 15.0),
        egui::vec2((r.width() - 8.0) * 0.62, 4.0),
    );
    painter.rect_filled(r1, egui::CornerRadius::same(2), pal.accent_stroke);
    // 普通行条
    let r2 = egui::Rect::from_min_size(
        egui::pos2(r.left() + 4.0, r.top() + 22.0),
        egui::vec2((r.width() - 8.0) * 0.45, 4.0),
    );
    painter.rect_filled(r2, egui::CornerRadius::same(2), pal.row_selected);
}

/// 主题缩略图（B6③）：34px 高圆角块，替换原双色块 swatch——直观呈现目标
/// 主题的面板观感。跟随系统 = 左半亮右半暗拼接。
fn draw_theme_thumb(ui: &mut egui::Ui, thumb: ThemeThumb, rect: egui::Rect, p: &theme::Palette) {
    let lp = theme::Palette::light();
    let dp = theme::Palette::dark();
    let radius4 = egui::CornerRadius::same(4);
    let painter = ui.painter();
    match thumb {
        ThemeThumb::Light => {
            painter.rect_filled(rect, radius4, lp.panel);
            draw_thumb_region(painter, &lp, rect);
        }
        ThemeThumb::Dark => {
            painter.rect_filled(rect, radius4, dp.panel);
            draw_thumb_region(painter, &dp, rect);
        }
        ThemeThumb::System => {
            // 左半亮右半暗拼接：整块先铺亮底，再叠右半暗底（radius 4 只在
            // 右缘起作用，中缝为直边拼接线）。
            let mid = rect.left() + rect.width() * 0.5;
            painter.rect_filled(rect, radius4, lp.panel);
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(mid, rect.top()), rect.max),
                radius4,
                dp.panel,
            );
            let left_half =
                egui::Rect::from_min_max(rect.min, egui::pos2(mid - 2.0, rect.bottom()));
            let right_half = egui::Rect::from_min_max(egui::pos2(mid + 2.0, rect.top()), rect.max);
            draw_thumb_region(painter, &lp, left_half);
            draw_thumb_region(painter, &dp, right_half);
        }
    }
    // 外描边用当前主题 border（缩略图属于当前 UI 的 chrome）
    painter.rect_stroke(
        rect,
        radius4,
        egui::Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
}

/// 单张 radio-card（§08.1 "主题单选"）：圆点 12×12 + 名称 (body1 14/20)
/// + 副标题 (caption1 12/16 fg-3) + 迷你面板缩略图（B6③，原双色块 swatch）。
///
/// 规格（§08.1 line 1236）：
/// - 未选：1px `--border-strong` + `--input-fill` 底 + 圆点 1.5px stroke 空心；
/// - 选中：2px accent 边 + accent_soft 底 + 圆点实心 (5.5px accent)；
/// - padding 10 12（line 482）；等宽由调用方按 `(avail - 2*gap) / 3` 计算。
///
/// 返回是否被点击。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_radio_card(
    ui: &mut egui::Ui,
    w: f32,
    label: &str,
    sub: &str,
    thumb: ThemeThumb,
    selected: bool,
    p: &theme::Palette,
    dark: bool,
) -> bool {
    // 高度 = padding 10 top + name 20 + sub 14 + gap 8 + 缩略图 34 + padding 10 bot = 96
    //（B6③：缩略图 16→34，卡体随之增高）
    let h = 96.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    // A-08：主题单选卡 → RadioButton + 名称 + 选中态。
    crate::ui::focus::a11y_selected(
        &resp,
        egui::WidgetType::RadioButton,
        selected,
        &format!("{label}，{sub}"),
    );
    let radius = egui::CornerRadius::same(8);
    let s = theme::SurfacePalette::of(dark);

    // 底色：未选 = ctl_fill；选中 = wash_strong_on_card（方案 v3.2 §8）
    // F-08：未选 hover 叠色用 0.10s 插值（ctl_fill → ctl_hover）。
    let hovered_now = crate::ui::focus::hover_ok(ui, rect);
    point_cursor(ui, hovered_now);
    // 动画态只跟控件身份（Response id）：坐标键在滚动时逐帧变化，同一像素带
    // 会被另一控件复用，过渡从对方状态重启（滚动时底色闪动）。
    let ht = theme::anim_bool(
        ui.ctx(),
        resp.id.with("hover"),
        !selected && hovered_now,
        theme::FASTER,
    );
    if selected {
        ui.painter()
            .rect_filled(rect, radius, s.wash_strong_on_card);
    } else {
        ui.painter()
            .rect_filled(rect, radius, theme::mix(s.ctl_fill, s.ctl_hover, ht));
    }
    // 边框（B2：2px 选中边框为线状小元素，走 accent_stroke）
    let stroke = if selected {
        egui::Stroke::new(2.0, p.accent_stroke)
    } else {
        egui::Stroke::new(1.0, s.ctl_stroke)
    };
    ui.painter()
        .rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);

    // 圆点（S-02：外径 16 / 内点 10）：圆心不变，半径 6 → 8、内点 3.5 → 5。
    let dot_cx = rect.left() + 18.0;
    let dot_cy = rect.top() + 18.0;
    if selected {
        ui.painter().circle_stroke(
            egui::pos2(dot_cx, dot_cy),
            8.0,
            egui::Stroke::new(1.5, p.accent_stroke),
        );
        ui.painter()
            .circle_filled(egui::pos2(dot_cx, dot_cy), 5.0, p.accent_stroke);
    } else {
        ui.painter().circle_stroke(
            egui::pos2(dot_cx, dot_cy),
            8.0,
            egui::Stroke::new(1.5, s.ctl_stroke),
        );
    }
    // 名称（v4.9：12 → 14 body，text 色）
    let name_x = dot_cx + 14.0; // 圆点右缘 8 + 文字前内 padding 6
    let name_y = rect.top() + 12.0;
    ui.painter().text(
        egui::pos2(name_x, name_y),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(14.0),
        p.text,
    );
    // 副标题：T-08 归一后的 caption1 12/16（原 mini 11——11 不在 Fluent ramp 上）
    ui.painter().text(
        egui::pos2(name_x, name_y + 20.0),
        egui::Align2::LEFT_TOP,
        sub,
        egui::FontId::proportional(12.0),
        p.text3,
    );
    // 迷你面板缩略图（B6③，34px 高 + gap 4）
    let thumb_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.bottom() - 10.0 - 34.0),
        egui::vec2(rect.width() - 24.0, 34.0),
    );
    draw_theme_thumb(ui, thumb, thumb_rect, p);
    // A-4/A-01：焦点环 + Space/Enter 选中。
    if resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, radius, p);
    }
    resp.clicked() || crate::ui::focus::keyboard_activated(ui, &resp)
}

/// 密度三选 pill（F2）：radio-card 的无缩略图变体——选中 = accent_soft 底 +
/// 2px accent_stroke 边框；未选 = input_fill + 1px border_strong，hover 叠
/// control_hover（B7 几何判定口径）。返回是否被点击。
pub(crate) fn draw_density_pill(
    ui: &mut egui::Ui,
    w: f32,
    label: &str,
    selected: bool,
    p: &theme::Palette,
    dark: bool,
    dim: bool,
) -> bool {
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    // A-08：pill → RadioButton + 名称 + 选中态。
    crate::ui::focus::a11y_selected(&resp, egui::WidgetType::RadioButton, selected, label);
    let radius = egui::CornerRadius::same(6);
    let s = theme::SurfacePalette::of(dark);
    // F-08：选中 0.20s、hover 0.10s 插值（禁用态 dim 直出底色）。
    let hovered = !dim && crate::ui::focus::hover_ok(ui, rect);
    point_cursor(ui, hovered);
    // 动画态只跟控件身份（Response id），理由同 radio-card。
    let sel_t = theme::anim_bool(
        ui.ctx(),
        resp.id.with("sel"),
        selected && !dim,
        theme::NORMAL,
    );
    let ho_t = theme::anim_bool(ui.ctx(), resp.id.with("hover"), hovered, theme::FASTER);
    let base = theme::mix(s.ctl_fill, s.wash_strong_on_card, sel_t);
    ui.painter().rect_filled(
        rect,
        radius,
        theme::mix(base, s.ctl_hover, ho_t * (1.0 - sel_t)),
    );
    // 边框同 radio-card：选中 2px 走 accent_stroke（B2 线状小元素口径）；
    // 禁用态去 accent（结构性提示改用 ctl_stroke 描边 + text2 标签）
    let stroke = if dim {
        egui::Stroke::new(1.0, s.ctl_stroke)
    } else if selected {
        egui::Stroke::new(2.0, p.accent_stroke)
    } else {
        egui::Stroke::new(1.0, s.ctl_stroke)
    };
    ui.painter()
        .rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    let label_color = if dim {
        if selected {
            p.text2
        } else {
            p.text3
        }
    } else if selected {
        p.text
    } else {
        p.text2
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        label_color,
    );
    // A-4/A-01：焦点环 + Space/Enter 选中（dim 禁用态不响应键盘）。
    if !dim && resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, radius, p);
    }
    resp.clicked() || (!dim && crate::ui::focus::keyboard_activated(ui, &resp))
}

/// 带行名的设置滑杆行（效果页 `.row`）：左 40 缩进 + 14/20 行名 + 12/18 描述，
/// 右列固定 220px 滑杆区（滑杆 + 12px + 百分比 36px 栏贴右）。禁用态行名 / 百分比走
/// `disabled_text`、滑杆整条置灰不响应；几何与返回语义同 `draw_opacity_slider`。
/// 用于外观页材质与背景图卡片的「强度」「不透明度」等设置行。
pub(super) fn draw_slider_setting_row(
    ui: &mut egui::Ui,
    name: &str,
    desc: &str,
    enabled: bool,
    value: &mut u8,
    label: &str,
    p: &theme::Palette,
) -> (bool, bool) {
    const CTL_W: f32 = 220.0;
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    let mut out = (false, false);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(ROW_INDENT);
        let left_w = (ui.available_width() - CTL_W - 16.0).max(160.0);
        ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
            ui.vertical(|ui| {
                ui.set_min_height(40.0);
                ui.label(
                    egui::RichText::new(name)
                        .size(14.0)
                        .line_height(Some(20.0))
                        .font(egui::FontId::proportional(14.0))
                        .color(if enabled { p.text } else { s.disabled_text }),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(desc)
                            .size(12.0)
                            .line_height(Some(theme::DESC_LINE_H))
                            .color(p.text3),
                    )
                    .wrap(),
                );
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            out = ui
                .allocate_ui_with_layout(
                    egui::vec2(CTL_W, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let pct_w =
                            text_width(ui, "100%", egui::FontId::proportional(12.0)).max(36.0);
                        let slider_w = (CTL_W - pct_w - 12.0).max(120.0);
                        let result = draw_opacity_slider(ui, enabled, value, slider_w, label, p);
                        let pct = format!("{}%", *value);
                        ui.allocate_ui_with_layout(
                            egui::vec2(pct_w, 16.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    egui::RichText::new(pct)
                                        .size(12.0)
                                        .line_height(Some(16.0))
                                        .color(if enabled { p.text2 } else { s.disabled_text }),
                                );
                            },
                        );
                        result
                    },
                )
                .inner;
        });
    });
    out
}

/// 不透明度滑杆（P2 v6，2026-09-13 设计风格对齐）：egui 默认 Slider 的细灰
/// 轨 + 行内百分比后缀与整套 Fluent 控件（pill/开关）风格脱节，按设计 token
/// 自绘——轨 4px 圆角 2（未选段 `--border` / 已选段 accent_stroke，与搜索框
/// 聚焦下划线同源的小面积强调口径）、钮 16px 白底 border-strong 描边（悬停
/// /拖动加粗 2px）；禁用态（材质关/未生效）置灰且不响应。返回 (changed,
/// released)：拖动中 changed 即时生效不落盘，released（松手/单击跳值）落盘。
/// `width`：轨占宽，由调用方预算（同行放百分比时扣除其预留宽）。
fn draw_opacity_slider(
    ui: &mut egui::Ui,
    enabled: bool,
    value: &mut u8,
    width: f32,
    label: &str,
    p: &theme::Palette,
) -> (bool, bool) {
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let id = ui.id().with("opacity_slider");
    let resp = ui.interact(rect, id, egui::Sense::click_and_drag());
    // A-08：滑杆 → Slider + 行名 + 当前百分比（UIA 读得到位置与可调范围）。
    resp.widget_info(|| egui::WidgetInfo {
        value: Some(f64::from(*value)),
        ..egui::WidgetInfo::labeled(egui::WidgetType::Slider, enabled, label)
    });
    let mut changed = false;
    let mut released = false;
    if enabled {
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let v = slider_value(rect.left(), rect.width(), pos.x);
                if v != *value {
                    *value = v;
                    changed = true;
                }
            }
        }
        released = resp.drag_stopped() || resp.clicked();
    }
    // A-5/A-03：键盘步进——←/→ ±1、PgUp/PgDn ±10、Home/End 0/100。键盘
    // 没有「松手」事件，每次值变化同时置 changed + released（立即生效并落盘）；
    // 指针拖拽语义不变（拖动 changed、松手 released）。
    if enabled && resp.has_focus() {
        ui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let mut pressed = None;
        ui.input_mut(|i| {
            for key in [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::PageUp,
                egui::Key::PageDown,
                egui::Key::Home,
                egui::Key::End,
            ] {
                if i.consume_key(egui::Modifiers::NONE, key) {
                    pressed = Some(key);
                    break;
                }
            }
        });
        if let Some(key) = pressed {
            if let Some(v) = slider_key_step(*value, key) {
                if v != *value {
                    *value = v;
                    changed = true;
                    released = true; // 每次键盘步进立即落盘（无松手事件）
                }
            }
        }
    }
    let thumb_r = slider_thumb_radius(enabled, ui, rect, &resp);
    // 轨：4px 圆角 2，垂直居中（S-14 medium 档：行 32 / 轨 4 / 拇指 20）
    let rail_y = rect.center().y;
    let rail = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rail_y - 2.0),
        egui::pos2(rect.right(), rail_y + 2.0),
    );
    let rail_radius = egui::CornerRadius::same(2);
    // 未选轨：可辨识描边 token（对卡片 ≥3:1）；禁用态回落弱描边
    ui.painter().rect_filled(
        rail,
        rail_radius,
        if enabled {
            p.stroke_accessible
        } else {
            p.border
        },
    );
    // 已选段：compound 品牌底（S-14 与开关/复选框同源）
    let t = f32::from((*value).min(100)) / 100.0;
    let fill_right = rect.left() + rect.width() * t;
    if fill_right - rail.left() > 2.0 {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(rail.min, egui::pos2(fill_right, rail.max.y)),
            rail_radius,
            if enabled {
                p.accent_compound
            } else {
                p.border_strong
            },
        );
    }
    // 钮：无描边；拇指色 = compound（禁用置灰）；半径随活动态 10 / 11 切换。
    let thumb_center = egui::pos2(
        fill_right.clamp(rail.left() + thumb_r, rail.right() - thumb_r),
        rail_y,
    );
    let thumb_fill = if enabled { p.accent_compound } else { p.border };
    ui.painter()
        .circle_filled(thumb_center, thumb_r, thumb_fill);
    // A-4/A-01：焦点环（数值键步进见上方 A-5/A-03 块）。
    if enabled && resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, egui::CornerRadius::same(4), p);
    }
    (changed, released)
}

/// 滑杆拇指半径：启用态下 hover / 按下 / 拖动中放大一档（10 → 11）；禁用态与
/// 其余状态保持 10。
fn slider_thumb_radius(
    enabled: bool,
    ui: &egui::Ui,
    rect: egui::Rect,
    resp: &egui::Response,
) -> f32 {
    if enabled
        && (crate::ui::focus::hover_ok(ui, rect)
            || resp.dragged()
            || resp.is_pointer_button_down_on())
    {
        11.0
    } else {
        10.0
    }
}

/// 指针横坐标 → 0–100 档位（纯函数，供单测；宽度非正防除零）。
pub(super) fn slider_value(left: f32, width: f32, x: f32) -> u8 {
    if width <= 0.0 {
        return 0;
    }
    ((x - left) / width)
        .clamp(0.0, 1.0)
        .mul_add(100.0, 0.5)
        .floor() as u8
}

/// 滑杆键盘步进（A-5/A-03；纯函数供单测）：←/→ ∓1、PgUp/PgDn ±10、
/// Home/End 0/100；结果钳制 0–100。其他键返回 None。
pub(super) fn slider_key_step(value: u8, key: egui::Key) -> Option<u8> {
    let v = i32::from(value);
    let next = match key {
        egui::Key::ArrowLeft => v - 1,
        egui::Key::ArrowRight => v + 1,
        egui::Key::PageUp => v + 10,
        egui::Key::PageDown => v - 10,
        egui::Key::Home => 0,
        egui::Key::End => 100,
        _ => return None,
    };
    Some(next.clamp(0, 100) as u8)
}

/// A-10：可点控件在几何 hover 时统一 `PointingHand`。
/// `Response::hovered()` 在本应用失效（B7 结论），故由调用方传入几何判定结果。
pub(super) fn point_cursor(ui: &egui::Ui, active: bool) {
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// 功能态 ToggleSwitch（S-03 Fluent medium）：40×20 轨、18px 拇指（r9、边距 1）；
/// 开 = `accent_compound` 底 + hover `accent_hover` + 白拇指居右；
/// 关 = `input_fill` 底 + 1px `stroke_accessible` 描边 + 同色拇指居左。
/// 返回是否被点击。
pub(crate) fn draw_switch_fn(ui: &mut egui::Ui, on: bool, label: &str, p: &theme::Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::click());
    // A-08：开关对 AccessKit 暴露为 CheckBox + 行名 + 开/关态（名称由调用
    // 方传入行标题——自绘开关本身不带文字，A-13 只认控件可读名称）。
    crate::ui::focus::a11y_selected(&resp, egui::WidgetType::Checkbox, on, label);
    // B7 真机修订（2026-09-12）：hovered() 不生效，几何判定同列表行。
    // A-4：模态/禁用经 `hover_ok` 阻断。
    let hovered_now = crate::ui::focus::hover_ok(ui, rect);
    point_cursor(ui, hovered_now);
    // 按压反馈：hover 且指针保持按下；HC 跳过压暗（高对比仅用现行 token）。
    let pressed_now = hovered_now && resp.is_pointer_button_down_on();
    let radius = egui::CornerRadius::same(10);
    // F-08：开/关与 hover 两维 0.10s 插值（轨道色 + 拇指位置同步）。
    // 动画态只跟控件身份（Response id）：不能用屏幕坐标——滚动时坐标逐帧变化，
    // 同一像素带会被上方不同状态的开关复用，开合过渡反复从对方状态重启
    // （真机：滚动时开关拇指开合闪动）。
    let id = resp.id.with("switch");
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let t = theme::anim_bool(ui.ctx(), id.with("on"), on, theme::FASTER);
    let ht = theme::anim_bool(ui.ctx(), id.with("hover"), hovered_now, theme::FASTER);
    let off_fill = theme::mix(s.ctl_fill, s.ctl_hover, ht);
    let on_fill = theme::mix(p.accent_compound, p.accent_hover, ht);
    let track = theme::mix(off_fill, on_fill, t);
    // 按下态轨道向黑混 10% 压暗一档（HC 跳过，保持现行描边/填充对比）。
    // 注意不能用 `gamma_multiply(0.9)`：egui 的 gamma_multiply 会连 alpha 一起
    // 乘（变半透明）；浅色关态轨道叠在近白卡面上反而看不出压暗，开态则被
    // 背景提亮。`theme::mix(.., BLACK, 0.10)` 只压 RGB、保持原 alpha。
    let track = if pressed_now && !s.hc {
        theme::mix(track, egui::Color32::BLACK, 0.10)
    } else {
        track
    };
    ui.painter().rect_filled(rect, radius, track);
    let off_cx = rect.left() + 1.0 + 9.0;
    let on_cx = rect.right() - 1.0 - 9.0;
    let knob_cx = off_cx + (on_cx - off_cx) * t;
    // 关态描边（C-04）：随 on 进度淡出，避免开态残留灰边。
    if t < 0.999 {
        let stroke_color = theme::mix(s.ctl_stroke, p.accent_stroke, ht).gamma_multiply(1.0 - t);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().circle_filled(
        egui::pos2(knob_cx, rect.center().y),
        9.0,
        theme::mix(s.ctl_stroke, p.on_accent(), t),
    );
    // A-4/A-01：焦点环 + Space/Enter 切换。
    if resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, radius, p);
    }
    resp.clicked() || crate::ui::focus::keyboard_activated(ui, &resp)
}

/// Fluent 2 标准次级按钮（B-2：高 32 / 字 14/20·600 / padding 12 / 最小宽 96 /
/// 圆角 4 / 1px `border_strong` 描边 / card 底；hover = control_hover、
/// pressed = 底色 gamma 0.8）。返回是否被点击。
pub(crate) fn fluent_button(ui: &mut egui::Ui, text: &str, p: &theme::Palette) -> bool {
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    fluent_button_sized(
        ui,
        text,
        p,
        CONTROL_H,
        CONTROL_FONT_PT,
        12.0,
        p.text,
        s.ctl_stroke,
    )
}

/// 按钮宽预算（B-2）：标准按钮 = 文本宽 + 2×12，最小 96；小按钮 =
/// 文本宽 + 2×8，最小 32。调用方排版按钮区时统一走此函数，避免手写
/// `text_width + 24` 与实际绘制宽度漂移。
pub(crate) fn fluent_button_width(ui: &egui::Ui, text: &str, h: f32) -> f32 {
    let strong = h >= CONTROL_H;
    let font_size = if strong { CONTROL_FONT_PT } else { 12.0 };
    let font = if strong {
        theme::semibold(font_size)
    } else {
        egui::FontId::proportional(font_size)
    };
    let pad_x = if strong { 12.0 } else { 8.0 };
    let min_w = if strong { 96.0 } else { 32.0 };
    (text_width(ui, text, font) + 2.0 * pad_x).max(min_w)
}

/// Fluent 2 小按钮（列表行内动作，如引擎「删除」）：高 24 / 文字 12 / padding 8。
pub(crate) fn fluent_button_small(ui: &mut egui::Ui, text: &str, p: &theme::Palette) -> bool {
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    fluent_button_sized(ui, text, p, 24.0, 12.0, 8.0, p.text, s.ctl_stroke)
}

/// C-05：危险次级按钮——**不填充**，文字 `danger_text` + 描边 `danger_bg`
/// （搜索历史「清空」等破坏性但非主操作的动作）。
pub(crate) fn fluent_button_danger(ui: &mut egui::Ui, text: &str, p: &theme::Palette) -> bool {
    fluent_button_sized(ui, text, p, 24.0, 12.0, 8.0, p.danger_text, p.danger_bg)
}

/// 标准尺寸（32px）危险次级按钮——恢复默认外观等整行操作：不填充，
/// 文字 `danger_text` + 描边 `danger_bg`，其余几何同 [`fluent_button`]。
pub(crate) fn fluent_button_danger_strong(
    ui: &mut egui::Ui,
    text: &str,
    p: &theme::Palette,
) -> bool {
    fluent_button_sized(
        ui,
        text,
        p,
        CONTROL_H,
        CONTROL_FONT_PT,
        12.0,
        p.danger_text,
        p.danger_bg,
    )
}

/// Fluent 2 单行文本框（N1 自定义命令卡；自绘口径同搜索引擎卡「添加自定义
/// 引擎」：card 底 / 1px border-strong / 圆角 4 / 高 CONTROL_H + frameless
/// TextEdit 内嵌垂直居中；聚焦 = 底边 2px accent 下划线）。`width` 为外框
/// 总宽，`id` 须全页唯一（focus 判定键）。
pub(crate) fn draw_fluent_textbox(
    ui: &mut egui::Ui,
    width: f32,
    id: &str,
    buf: &mut String,
    hint: &str,
    p: &theme::Palette,
) {
    let (box_rect, _) = ui.allocate_exact_size(egui::vec2(width, CONTROL_H), egui::Sense::hover());
    let edit_id = egui::Id::new(id);
    let focused = ui.ctx().memory(|m| m.has_focus(edit_id));
    let radius = egui::CornerRadius::same(4);
    // 背景与描边先画（TextEdit 文字绘制在其上层）。
    // 方案 v3.2 §8：默认底 `ctl_fill`、hover 底 `ctl_hover`、描边 `ctl_stroke`。
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let hovered = crate::ui::focus::hover_ok(ui, box_rect);
    ui.painter().rect_filled(
        box_rect,
        radius,
        if hovered { s.ctl_hover } else { s.ctl_fill },
    );
    ui.painter().rect_stroke(
        box_rect,
        radius,
        egui::Stroke::new(1.0, s.ctl_stroke),
        egui::StrokeKind::Inside,
    );
    if focused {
        // Fluent 聚焦态：底边 2px accent 下划线（内缩 1px 避让描边）。
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(box_rect.left() + 1.0, box_rect.bottom() - 3.0),
                egui::pos2(box_rect.right() - 1.0, box_rect.bottom() - 1.0),
            ),
            egui::CornerRadius::same(1),
            p.accent_stroke,
        );
    }
    ui.put(
        box_rect,
        egui::TextEdit::singleline(buf)
            .id(edit_id)
            .desired_width(width - 24.0)
            .font(egui::FontId::proportional(CONTROL_FONT_PT))
            .text_color(p.text)
            .vertical_align(egui::Align::Center)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)))
            .hint_text(egui::RichText::new(hint).color(p.text4)),
    );
}

/// S-18：多行 Fluent 文本框（片段正文）——3×20 行高 + 12×2 padding ≈ 84px，
/// 外观与 [`draw_fluent_textbox`] 完全同源（card 底 / 1px border-strong /
/// 圆角 4 / 聚焦底边 2px accent）。`width` 为外框总宽。
pub(crate) fn draw_fluent_textbox_multiline(
    ui: &mut egui::Ui,
    width: f32,
    id: &str,
    buf: &mut String,
    hint: &str,
    p: &theme::Palette,
) {
    const BOX_H: f32 = 84.0;
    let (box_rect, _) = ui.allocate_exact_size(egui::vec2(width, BOX_H), egui::Sense::hover());
    let edit_id = egui::Id::new(id);
    let focused = ui.ctx().memory(|m| m.has_focus(edit_id));
    let radius = egui::CornerRadius::same(4);
    // 方案 v3.2 §8：默认底 `ctl_fill`、hover 底 `ctl_hover`、描边 `ctl_stroke`。
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let hovered = crate::ui::focus::hover_ok(ui, box_rect);
    ui.painter().rect_filled(
        box_rect,
        radius,
        if hovered { s.ctl_hover } else { s.ctl_fill },
    );
    ui.painter().rect_stroke(
        box_rect,
        radius,
        egui::Stroke::new(1.0, s.ctl_stroke),
        egui::StrokeKind::Inside,
    );
    if focused {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(box_rect.left() + 1.0, box_rect.bottom() - 3.0),
                egui::pos2(box_rect.right() - 1.0, box_rect.bottom() - 1.0),
            ),
            egui::CornerRadius::same(1),
            p.accent_stroke,
        );
    }
    ui.put(
        box_rect,
        egui::TextEdit::multiline(buf)
            .id(edit_id)
            .desired_width(width - 24.0)
            .desired_rows(3)
            .font(egui::FontId::proportional(CONTROL_FONT_PT))
            .text_color(p.text)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 12)))
            .hint_text(egui::RichText::new(hint).color(p.text4)),
    );
}

/// [`fluent_button`] / [`fluent_button_small`] 共用绘制核心。
#[allow(clippy::too_many_arguments)]
fn fluent_button_sized(
    ui: &mut egui::Ui,
    text: &str,
    p: &theme::Palette,
    h: f32,
    font_size: f32,
    pad_x: f32,
    text_color: egui::Color32,
    stroke_color: egui::Color32,
) -> bool {
    // B-2：标准按钮语义 600、小按钮 400；宽度统一走 `fluent_button_width`
    // （标准档最小 96、小档最小 32），与调用方预算同源。
    let strong = h >= CONTROL_H;
    let font = if strong {
        theme::semibold(font_size)
    } else {
        egui::FontId::proportional(font_size)
    };
    let w = fluent_button_width(ui, text, h).max(text_width(ui, text, font.clone()) + 2.0 * pad_x);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    // A-08：按钮文字即名称（标准/次级/危险三档同源）。
    crate::ui::focus::a11y_label(&resp, egui::WidgetType::Button, text);
    let radius = egui::CornerRadius::same(4);
    // B7 修订：几何判定 + control_hover（亮色 row_hover 与 card 底不可辨）
    // A-4：模态/禁用经 `hover_ok` 阻断。pressed = 底色 gamma 0.8（§2.4）。
    let hovered_now = crate::ui::focus::hover_ok(ui, rect);
    point_cursor(ui, hovered_now);
    // F-08：hover 底 0.10s 插值（pressed 仍直出 gamma 0.8）。
    // 动画态只跟控件身份（Response id），理由同 radio-card。
    let t = theme::anim_bool(ui.ctx(), resp.id.with("hover"), hovered_now, theme::FASTER);
    let fill = if hovered_now && resp.is_pointer_button_down_on() {
        p.card.gamma_multiply(0.8)
    } else {
        theme::mix(p.card, p.control_hover, t)
    };
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter().rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, stroke_color),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        text_color,
    );
    // A-4/A-01：焦点环 + Space/Enter 激活。
    if resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, radius, p);
    }
    resp.clicked() || crate::ui::focus::keyboard_activated(ui, &resp)
}

/// 设置页大号键帽（v4.9：热键组合展示专用）——monospace 12 / 24px 高 / 左右
/// 8px padding / chip 底 + 1px border-strong 描边 + 圆角 4。页脚键帽
/// （10px/16px 高）在设置页正文中过小（真机反馈"文字偏小"），放大一档。
/// 捕获对话框实时修饰键（PowerToys 徽章预览）：每帧轮询 `GetAsyncKeyState`
/// 高位（µs 级查询，仅对话框打开时每帧 5 次，无性能顾虑）。Win 键 L/R 归一。
#[cfg(windows)]
pub(super) fn held_modifier_labels() -> Vec<&'static str> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    let down = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) & 0x8000u16 as i16 != 0 };
    let mut v = Vec::with_capacity(4);
    if down(VK_LWIN) || down(VK_RWIN) {
        v.push("Win");
    }
    if down(VK_CONTROL) {
        v.push("Ctrl");
    }
    if down(VK_MENU) {
        v.push("Alt");
    }
    if down(VK_SHIFT) {
        v.push("Shift");
    }
    v
}

pub(super) fn draw_keycap(ui: &mut egui::Ui, cap: &str, p: &theme::Palette) {
    // S-13：键帽 r4 / padding 5 / bg1 + stroke1 / 12-16（不再 monospace）。
    let font = egui::FontId::proportional(12.0);
    let w = text_width(ui, cap, font.clone()) + 2.0 * theme::KEYCAP_PAD_X + 2.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, theme::KEYCAP_H), egui::Sense::hover());
    let radius = egui::CornerRadius::same(theme::KEYCAP_RADIUS);
    ui.painter().rect_filled(rect, radius, p.panel);
    ui.painter().rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, p.border_strong),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        cap,
        font,
        p.text2,
    );
}

/// 下拉宽度自适应（D42/K3）：`clamp(最长选项宽 + 左右 pad 24 + 箭头区 16,
/// 180, 260)`。zh 选项集常态落下限 180（与语言卡 D38 规格一致）；长英文
/// 选项撑宽、至上限 260 封顶（消除硬编码宽下英文文案溢出盒外）。极端超
/// 上限文案不做字符截断——现有选项集实测均 ≤260，上限即兜底。
pub(super) fn dropdown_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let font = egui::FontId::proportional(CONTROL_FONT_PT);
    let longest = labels
        .iter()
        .map(|l| text_width(ui, l, font.clone()))
        .fold(0.0_f32, f32::max);
    (longest + 24.0 + 16.0).clamp(180.0, 260.0)
}

/// Fluent 2 标准下拉控件（v4.15；D42 改 compact 档）：高 28（原 32）、宽
/// `width`、圆角 4、1px
/// `--border-strong` 描边、`card` 底；左侧文字（12）+ 右侧 ▼ 字符（Segoe Fluent
/// Icons `E70D` ChevronDown）；hover/press 三态（card → row_hover →
/// row_pressed，与 fluent_button 同链路）；点击展开 popup
///（egui `Popup::from_toggle_button_response` 自管 toggle + 内置点击外部收起
/// `CloseOnClickOutside`），popup 内各选项 hover = row_hover、选中 =
/// row_selected 底。返回被点击的索引；None = 关闭未选。
///
/// `enabled = false`（禁用态）：文字/箭头降为 `text3`、无 hover 反馈、不弹
/// popup（搜索引擎「预设全部已添加」占位用）。
///
/// 真机 2026-09-06 反馈：egui `ComboBox` 视觉过于 native、且和左侧描述文字
/// 重叠时无法用宽度约束解决（控件自身高度变化盖住标题）。改自绘后宽度/
/// 高度/边框/箭头字符全可断言，Fluent 2 控件库口径一致（与 fluent_button/
/// draw_switch_fn 同画法）。
///
/// 真机 2026-09-06 二轮反馈：popup 被「套在一个框里」——根因 egui `Popup`
/// 默认自带 `Frame::popup(ui.style())`（自带底色/描边/阴影），内层再画一个
/// Frame = 双层框。改用 `Popup::frame(...)` 覆盖为 Fluent 配方（`panel` 底 +
/// 1px border-strong + 圆角 4 + shadow16 `theme::menu_shadow`），选项行直接
/// 平铺不再嵌 Frame。
///
/// 实现注：egui 0.36 `Memory::toggle_popup`/`is_popup_open`/`close_popup` 全
/// 是 `pub(crate)`——外部不可调；公开 API 走 `egui::containers::Popup`
/// + 静态助手 `Popup::close_id(ctx, id)`。
///
/// 本控件用 `from_toggle_button_response` 派生 popup id 并把 open 状态落
/// `Memory`，关闭时显式调 `close_id`。
pub(super) fn draw_fluent_dropdown(
    ui: &mut egui::Ui,
    selected: usize,
    labels: &[&str],
    width: f32,
    p: &theme::Palette,
    enabled: bool,
) -> Option<usize> {
    use egui::containers::{Popup, PopupCloseBehavior};
    let h: f32 = CONTROL_H;
    let font = egui::FontId::proportional(CONTROL_FONT_PT);

    // ── 按钮：rect_filled + 描边 + 文字 + ▼ ──
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    // A-08：下拉触发 → ComboBox + 当前值。
    crate::ui::focus::a11y_label(
        &resp,
        egui::WidgetType::ComboBox,
        labels.get(selected).copied().unwrap_or(""),
    );
    let radius = egui::CornerRadius::same(4);
    // B7 修订：几何判定 + control_hover；A-4：模态/禁用经 `hover_ok` 阻断。
    let hovered_now = crate::ui::focus::hover_ok(ui, rect);
    point_cursor(ui, hovered_now && enabled);
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let (fill, text_color, arrow_color) = if !enabled {
        (s.ctl_fill, s.disabled_text, s.disabled_text)
    } else if hovered_now && resp.is_pointer_button_down_on() {
        (p.row_pressed, p.text, p.text2)
    } else if hovered_now {
        (s.ctl_hover, p.text, p.text2)
    } else {
        (s.ctl_fill, p.text, p.text2)
    };
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter().rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, s.ctl_stroke),
        egui::StrokeKind::Inside,
    );
    let sel_text = labels.get(selected).copied().unwrap_or("");
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        sel_text,
        font.clone(),
        text_color,
    );
    // ▼ 字符：右侧 12px padding，Segoe Fluent Icons E70D ChevronDown。
    // I-03：箭头 10 → 20（与控件图标同档）。
    ui.painter().text(
        egui::pos2(rect.right() - 12.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        '\u{E70D}',
        egui::FontId::proportional(20.0),
        arrow_color,
    );

    // A-4/A-01：焦点环（禁用态不画）。
    if enabled && resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, radius, p);
    }
    if !enabled {
        return None;
    }

    // ── popup：从 button response 派生 id，自管 toggle（用 Memory 存开闭态），
    // ── CloseOnClickOutside 让外部点击（除按钮外）自动收起 ──
    let popup_id = Popup::default_response_id(&resp);
    let ctx = ui.ctx().clone();
    // A-4：Space/Enter 展开/收起（选项选择仍以指针为主，登记）。
    if crate::ui::focus::keyboard_activated(ui, &resp) {
        Popup::toggle_id(&ctx, popup_id);
    }
    let mut picked = None;
    Popup::from_toggle_button_response(&resp)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .gap(4.0)
        .width(width)
        .frame(
            // Fluent 菜单层配方（S-04：popup 底 `panel` + 1px border-strong
            // + 圆角 4 + shadow16）。覆盖 egui 默认 Frame::popup，避免双层框。
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.border_strong))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::same(4))
                .shadow(theme::menu_shadow(ui.visuals().dark_mode)),
        )
        .show(|ui| {
            // 选项行平铺（无嵌套 Frame/无行间距）：内容宽 = width − 左右
            // inner_margin 各 4。
            let item_w = width - 8.0;
            for (i, label) in labels.iter().enumerate() {
                let is_sel = i == selected;
                if draw_fluent_dropdown_item(ui, p, label, is_sel, item_w, &font) {
                    picked = Some(i);
                    // CloseOnClickOutside 不响应选项内点击 → 显式 close
                    Popup::close_id(&ctx, popup_id);
                }
            }
        });
    picked
}

/// 绘制下拉弹层中的单个选项行；返回是否点击。
fn draw_fluent_dropdown_item(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    label: &str,
    is_sel: bool,
    item_w: f32,
    font: &egui::FontId,
) -> bool {
    let (item_rect, item_resp) =
        ui.allocate_exact_size(egui::vec2(item_w, POPUP_ITEM_H), egui::Sense::click());
    // A-08：选项 → Button + 选中态。
    crate::ui::focus::a11y_selected(&item_resp, egui::WidgetType::Button, is_sel, label);
    // S-04：选中 = wash 轻染底；hover = ctl_hover；行圆角 4。
    let hovered = ui.rect_contains_pointer(item_rect);
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let item_fill = if is_sel {
        s.wash_strong_on_panel
    } else if hovered {
        s.ctl_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(item_rect, egui::CornerRadius::same(4), item_fill);
    ui.painter().text(
        egui::pos2(item_rect.left() + 8.0, item_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        (*font).clone(),
        p.text,
    );
    // 选中勾：右侧预留 24px 勾选区（长标签不压勾）。
    if is_sel {
        ui.painter().text(
            egui::pos2(item_rect.right() - 8.0, item_rect.center().y),
            egui::Align2::RIGHT_CENTER,
            '\u{E73E}',
            egui::FontId::proportional(16.0),
            p.text,
        );
    }
    item_resp.clicked()
}

#[cfg(test)]
mod tests;
