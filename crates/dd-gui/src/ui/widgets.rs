//! 通用绘制原语：键帽、键位组、齿轮、返回键等。

use crate::settings::Lang;
use crate::theme;
use eframe::egui;

/// 页脚键位组：若干**键帽** + 说明文本（设计稿 01 `.panel-footer .keys`）。
pub(crate) struct KeyGroup {
    pub(crate) caps: &'static [&'static str],
    pub(crate) desc: &'static str,
}

/// `<b>Enter</b> 执行` ｜ `<b>Esc</b> 返回·隐藏`
/// （v4.11 修订：用户反馈底部栏信息冗余，移除「↑↓ 选择」提示）。
/// `desc` 存 i18n key（v4.13 D38），绘制/量宽时经 `text::t(lang, …)` 解析。
pub(crate) const KEY_GROUPS: [KeyGroup; 2] = [
    KeyGroup {
        caps: &["Enter"],
        desc: "footer.key_execute",
    },
    KeyGroup {
        caps: &["Esc"],
        desc: "footer.key_hide",
    },
];

/// 文本单行宽度（不改布局，只量尺寸）。
pub(crate) fn text_width(ui: &egui::Ui, text: &str, font_id: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font_id, egui::Color32::TRANSPARENT)
        .size()
        .x
}

/// 单个键帽宽度 = 文本宽 + 左右各 8px padding + 左右各 1px 描边（v4.10 D35）。
pub(crate) fn keycap_width(ui: &egui::Ui, cap: &str) -> f32 {
    text_width(ui, cap, egui::FontId::proportional(theme::KEYCAP_FONT))
        + 2.0 * theme::KEYCAP_PAD_X
        + 2.0
}

/// 键位组宽度 = 说明文本 + 帽-文距 6 + 各键帽 + 帽间 4px（v4.10 D35：说明在前）。
pub(crate) fn key_group_width(ui: &egui::Ui, lang: Lang, group: &KeyGroup) -> f32 {
    let desc = crate::text::t(lang, group.desc);
    let caps: f32 = group.caps.iter().map(|c| keycap_width(ui, c)).sum();
    let gaps = theme::KEYCAP_GAP * group.caps.len().saturating_sub(1) as f32;
    text_width(ui, desc, egui::FontId::proportional(theme::FOOTER_FONT))
        + theme::KEYCAP_DESC_GAP
        + caps
        + gaps
}

/// 键位区总宽（组间 `FOOTER_GAP` 14px）。
pub(crate) fn keys_width(ui: &egui::Ui, lang: Lang) -> f32 {
    let sum: f32 = KEY_GROUPS
        .iter()
        .map(|g| key_group_width(ui, lang, g))
        .sum();
    sum + theme::FOOTER_GAP * (KEY_GROUPS.len() - 1) as f32
}

/// 统一**小图标按钮**（B7 悬停体系，v5.2 方案）：`size`×`size` 热区 +
/// `glyph` 16px 图标字体 + `shrink` 内缩的 hover 底。悬停语言：
/// hover = `row_hover` 底 + glyph text2→text 提亮；按下 = `row_pressed`；
/// PointingHand 光标（导航语义——齿轮/返回键均为"跳转到另一视图"）。
/// 返回是否被点击。
///
/// 真机 2026-09-12 修订：`Response::hovered()` 在本应用上不生效（列表行
/// 同款几何判定 [`Ui::rect_contains_pointer`] 已验证有效——两者同为 egui
/// hover 链路，唯独后者工作），悬停/按下态改用几何判定。
/// A-13：`label` = 可见名称（悬停/聚焦 tooltip，空串 = 无名称）。
pub(crate) fn draw_icon_button(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    size: f32,
    glyph: char,
    shrink: f32,
    label: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    // A-08：有可见名称才建节点（A-13 口径同源）。
    if !label.is_empty() {
        crate::ui::focus::a11y_label(&resp, egui::WidgetType::Button, label);
    }
    // A-4：模态/禁用经 `hover_ok` 阻断。
    let hovered_now = crate::ui::focus::hover_ok(ui, rect);
    if hovered_now {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // 三态底：hover 底缩进 `shrink`（返回键 28×28 热区视觉 24 的历史口径），
    // 齿轮 24×24 恰好满格传 0。按下态仅在指针仍位于按钮上时呈现。
    // B7 修订：亮色 row_hover(#f5f5f5) 与底部同灰阶不可辨 → control_hover。
    let pressed_now = hovered_now && resp.is_pointer_button_down_on();
    // M2a：hover 底与 glyph 提亮走 0.10s 过渡（FASTER）；按下态仍直出
    // row_pressed + text（即时反馈不延迟）。关闭动效 / 快照下直出 0/1，
    // 与旧三态分支逐字节一致。
    let ht = theme::anim_bool(
        ui.ctx(),
        resp.id.with("hover"),
        hovered_now && !pressed_now,
        theme::FASTER,
    );
    if pressed_now || ht > 0.001 {
        let fill = if pressed_now {
            p.row_pressed
        } else {
            theme::mix(egui::Color32::TRANSPARENT, p.control_hover, ht)
        };
        ui.painter()
            .rect_filled(rect.shrink(shrink), egui::CornerRadius::same(4), fill);
    }
    let fg = if pressed_now {
        p.text
    } else {
        theme::mix(p.text2, p.text, ht)
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(theme::GEAR_FONT),
        fg,
    );
    // A-4/A-01：焦点环（图标按钮的键盘入口走快捷键：齿轮 Ctrl+, / 返回 Esc）。
    if resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, egui::CornerRadius::same(4), p);
    }
    if !label.is_empty() {
        show_fluent_tooltip(ui, &resp, label);
    }
    resp.clicked()
}

/// 页脚最左**设置按钮**（设计稿 §6.1 line 970）：齿轮 `\u{E713}`、16px、
/// 24×24 热区；悬停语言统一走 [`draw_icon_button`]（B7：hover 底 + glyph
/// 提亮 + 手型光标）。返回是否被点击。
///
/// glyph 经图标字体渲染（`SegoeIcons.ttf` → `segmdl2.ttf` 已在字体回退链，
/// 与列表行图标同链路）；键盘可达经 `Ctrl+,` 快捷键（批次 4.0 决策）。
///
/// A-13：`label` = 可见名称（悬停/聚焦 tooltip），由调用方传已翻译文案。
pub(crate) fn draw_settings_gear(ui: &mut egui::Ui, p: &theme::Palette, label: &str) -> bool {
    draw_icon_button(ui, p, theme::GEAR_SIZE, theme::GEAR_GLYPH, 0.0, label)
}

/// 设置页顶行返回按钮（G-11/I-01）：32×32 热区、ChevronLeft `\u{E72B}`
/// 20px 图标、hover 底内缩 2。与 [`draw_settings_gear`] 同链路。
/// A-13：`label` = 可见名称。返回是否被点击。
pub(crate) fn draw_back_btn(ui: &mut egui::Ui, p: &theme::Palette, label: &str) -> bool {
    draw_icon_button(ui, p, theme::BACK_SIZE, '\u{E72B}', 2.0, label)
}

/// 按最大像素宽截断文本并补 `…`（G-05：菜单超 300 时的标签截断）。
/// 逐字累加测量，菜单项数量级下开销可忽略；空文本原样返回。
pub(crate) fn truncate_to_width(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    max_w: f32,
) -> String {
    if text_width(ui, text, font.clone()) <= max_w {
        return text.to_owned();
    }
    let ell = "…";
    let ell_w = text_width(ui, ell, font.clone());
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        if text_width(ui, &candidate, font.clone()) + ell_w > max_w {
            break;
        }
        out = candidate;
    }
    out.push('…');
    out
}

/// S-05：Fluent Tooltip——r4 + 透明描边 + shadow8 + padding 11/11/6/4、
/// 最大宽 240、12/16 文本。**不改全局 style**（menu_margin / window_corner_radius
/// / popup_shadow 保持原样），避免波及其他 popup。
///
/// 触发条件：几何悬停（`rect_contains_pointer`，本应用 `hovered()` 链路已知
/// 失效）或键盘焦点（A-12：标签类控件的键盘 tooltip）。
pub(crate) fn show_fluent_tooltip(ui: &mut egui::Ui, resp: &egui::Response, text: &str) {
    use egui::containers::{Popup, PopupKind};
    let show = ui.rect_contains_pointer(resp.rect) || resp.has_focus();
    if !show {
        return;
    }
    let p = theme::Palette::of(ui.visuals().dark_mode);
    if let Some(inner) = Popup::from_response(resp)
        .kind(PopupKind::Tooltip)
        .gap(4.0)
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::NONE)
                .corner_radius(egui::CornerRadius::same(4))
                .shadow(theme::toast_shadow(ui.visuals().dark_mode))
                .inner_margin(egui::Margin {
                    left: 11,
                    right: 11,
                    top: 6,
                    bottom: 4,
                }),
        )
        .show(|ui| {
            ui.set_max_width(240.0);
            ui.label(
                egui::RichText::new(text)
                    .font(egui::FontId::proportional(12.0))
                    .line_height(Some(16.0))
                    .color(p.text),
            );
        })
    {
        // S-05 尾项（2026-12-06）：Fluent tooltip 的上/下/左/右指示箭头。
        // 之前只做「圆角 + 阴影 + 内距」，缺这个楔形箭头就把 tooltip 和普通
        // 弹层混为一谈。画在 Tooltip 层，底边贴弹层、尖角朝锚点，横向按锚点
        // 中心对齐并在圆角内夹紧。
        paint_tooltip_arrow(ui, inner.response.rect, resp.rect, &p);
    }
}

/// Tooltip 箭头几何：底宽 12、进深 4（正好吃掉 `gap(4.0)`，尖角抵到锚点）。
const TOOLTIP_ARROW_W: f32 = 12.0;
const TOOLTIP_ARROW_H: f32 = 4.0;

/// 箭头落在弹层哪条边：由弹层中心相对锚点中心的位移决定（主轴优先）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TooltipSide {
    Above,
    Below,
    Left,
    Right,
}

/// 纯函数：算出箭头的三个顶点 + 贴哪条边（抽出来是为了可单测——真机悬停
/// 截图取证会被别的窗口抢焦点，不可靠）。
fn tooltip_arrow(popup: egui::Rect, anchor: egui::Rect) -> (TooltipSide, [egui::Pos2; 3]) {
    let (ac, pc) = (anchor.center(), popup.center());
    let (dx, dy) = (pc.x - ac.x, pc.y - ac.y);
    // 夹紧量＝圆角半径 + 三角底边**半宽**：底边两端都不得落进圆角。
    // 旧口径用整条底宽（TOOLTIP_ARROW_W = 12）当内缩，弹层短于 32px 时
    // 夹紧区间反转（单行 tooltip 盒高 26 = 16 行高 + 6/4 内边距），
    // `f32::clamp` 直接 panic —— 2026-12-06 闪退即此。
    const CORNER_INSET: f32 = 4.0;
    let inset = CORNER_INSET + TOOLTIP_ARROW_W / 2.0;
    // 弹层某一轴仍短于两倍内缩时（极端窄条）退回中心——绝不把 min > max
    // 交给 `f32::clamp`。
    let clamp_axis = |v: f32, lo: f32, hi: f32, fallback: f32| {
        if lo <= hi {
            v.clamp(lo, hi)
        } else {
            fallback
        }
    };
    let clamp_x = |x: f32| clamp_axis(x, popup.left() + inset, popup.right() - inset, pc.x);
    let clamp_y = |y: f32| clamp_axis(y, popup.top() + inset, popup.bottom() - inset, pc.y);
    let half = TOOLTIP_ARROW_W / 2.0;
    if dy.abs() >= dx.abs() {
        let x = clamp_x(ac.x);
        if dy > 0.0 {
            // 弹层在锚点下方 → 箭头贴顶边、朝上
            (
                TooltipSide::Below,
                [
                    egui::pos2(x, popup.top() - TOOLTIP_ARROW_H),
                    egui::pos2(x - half, popup.top()),
                    egui::pos2(x + half, popup.top()),
                ],
            )
        } else {
            // 弹层在锚点上方 → 箭头贴底边、朝下
            (
                TooltipSide::Above,
                [
                    egui::pos2(x - half, popup.bottom()),
                    egui::pos2(x + half, popup.bottom()),
                    egui::pos2(x, popup.bottom() + TOOLTIP_ARROW_H),
                ],
            )
        }
    } else {
        let y = clamp_y(ac.y);
        if dx > 0.0 {
            // 弹层在锚点右侧 → 箭头贴左边、朝左
            (
                TooltipSide::Right,
                [
                    egui::pos2(popup.left() - TOOLTIP_ARROW_H, y),
                    egui::pos2(popup.left(), y - half),
                    egui::pos2(popup.left(), y + half),
                ],
            )
        } else {
            (
                TooltipSide::Left,
                [
                    egui::pos2(popup.right(), y - half),
                    egui::pos2(popup.right(), y + half),
                    egui::pos2(popup.right() + TOOLTIP_ARROW_H, y),
                ],
            )
        }
    }
}

/// 在 `popup` 朝向 `anchor` 的那条边上画一枚实心三角（同色填充、无描边）。
fn paint_tooltip_arrow(ui: &egui::Ui, popup: egui::Rect, anchor: egui::Rect, p: &theme::Palette) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("ddrun-tooltip-arrow"),
    ));
    let (_, pts) = tooltip_arrow(popup, anchor);
    painter.add(egui::Shape::convex_polygon(
        pts.to_vec(),
        p.panel,
        egui::Stroke::NONE,
    ));
}

// ── 现有页脚键位区 ────────────────────────────────────────────────

/// 在 `(x, cy)` 起点向右**手绘**完整键位图例（[`KEY_GROUPS`]），所有键帽与
/// 说明文本统一垂直锚定 `cy`——egui 自动居中在混合高度内容下逐项漂移
/// （真机 2026-09-04 修复"底栏不在一条线上"），页脚键位区弃用光标布局。
///
/// 组内顺序 = **说明在前、键帽在后**（v4.10 D35，对齐真机截图）。
/// 宽度推进与 [`keys_width`] / [`key_group_width`] 的口径完全一致
/// （组间 `FOOTER_GAP`、说明与键帽间 `KEYCAP_DESC_GAP`、键帽间 `KEYCAP_GAP`），
/// 保证 `split_x = row.right() - keys_width()` 后恰好从 `split_x` 起排。
pub(crate) fn paint_keys_at(ui: &mut egui::Ui, lang: Lang, origin: egui::Pos2, p: &theme::Palette) {
    let font = egui::FontId::proportional(theme::FOOTER_FONT);
    let mut x = origin.x;
    for (i, group) in KEY_GROUPS.iter().enumerate() {
        if i > 0 {
            x += theme::FOOTER_GAP;
        }
        // 说明文本在前（v4.10 D35），色 text-2（较页脚默认 text-3 强调一级）
        let desc = crate::text::t(lang, group.desc);
        ui.painter().text(
            egui::pos2(x, origin.y),
            egui::Align2::LEFT_CENTER,
            desc,
            font.clone(),
            p.text2,
        );
        x += text_width(ui, desc, font.clone()) + theme::KEYCAP_DESC_GAP;
        for (j, cap) in group.caps.iter().enumerate() {
            if j > 0 {
                x += theme::KEYCAP_GAP;
            }
            let kw = keycap_width(ui, cap);
            let krect = egui::Rect::from_min_size(
                egui::pos2(x, origin.y - theme::KEYCAP_H / 2.0),
                egui::vec2(kw, theme::KEYCAP_H),
            );
            paint_keycap(ui, krect, cap, p);
            x += kw;
        }
    }
}

/// 单个键帽（设计稿 `.panel-footer b`，v4.10 D35）：card 底 + 1px border-strong
/// 描边 + 圆角 5 + proportional 12px + 左右 8px padding（盒高 20，`KEYCAP_H`）。
/// 组内顺序（说明在前）由 [`paint_keys_at`] 负责，本函数只画单帽。
///
/// 历史修订保留：v4.7 ① `↑↓` 合并单枚键帽；② 描边 `--border-strong`；
/// ③ 下边线统一 1px（扁平化）。v4.10：chip 灰底 → card 白底、mono 10 →
/// proportional 12、圆角 4 → 5、padding 6 → 8（真机截图对齐）。
pub(crate) fn paint_keycap(ui: &mut egui::Ui, rect: egui::Rect, cap: &str, p: &theme::Palette) {
    let r = rect.shrink(0.5); // 给 1px 描边留位置
    ui.painter()
        .rect_filled(r, egui::CornerRadius::same(theme::KEYCAP_RADIUS), p.panel);
    ui.painter().rect_stroke(
        r,
        egui::CornerRadius::same(theme::KEYCAP_RADIUS),
        egui::Stroke::new(1.0, p.border_strong),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        cap,
        egui::FontId::proportional(theme::KEYCAP_FONT),
        p.text2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    /// 箭头贴在弹层朝向锚点的那条边，且尖角向外伸出一个 `TOOLTIP_ARROW_H`。
    #[test]
    fn tooltip_arrow_points_at_the_anchor_on_all_four_sides() {
        let anchor = rect(100.0, 100.0, 20.0, 20.0); // 中心 (110,110)

        // 弹层在下方：贴顶边、朝上
        let below = rect(60.0, 124.0, 120.0, 40.0);
        let (side, pts) = tooltip_arrow(below, anchor);
        assert_eq!(side, TooltipSide::Below);
        assert!((pts[0].y - (below.top() - TOOLTIP_ARROW_H)).abs() < 0.01);
        assert!((pts[0].x - 110.0).abs() < 0.01, "按锚点中心对齐");
        assert!((pts[1].y - below.top()).abs() < 0.01);

        // 弹层在上方：贴底边、朝下
        let above = rect(60.0, 40.0, 120.0, 40.0);
        let (side, pts) = tooltip_arrow(above, anchor);
        assert_eq!(side, TooltipSide::Above);
        assert!((pts[2].y - (above.bottom() + TOOLTIP_ARROW_H)).abs() < 0.01);
        assert!((pts[0].y - above.bottom()).abs() < 0.01);

        // 弹层在右侧：贴左边、朝左
        let right = rect(150.0, 90.0, 120.0, 40.0);
        let (side, pts) = tooltip_arrow(right, anchor);
        assert_eq!(side, TooltipSide::Right);
        assert!((pts[0].x - (right.left() - TOOLTIP_ARROW_H)).abs() < 0.01);
        assert!((pts[0].y - 110.0).abs() < 0.01);

        // 弹层在左侧：贴右边、朝右
        let left = rect(-40.0, 90.0, 120.0, 40.0);
        let (side, pts) = tooltip_arrow(left, anchor);
        assert_eq!(side, TooltipSide::Left);
        assert!((pts[2].x - (left.right() + TOOLTIP_ARROW_H)).abs() < 0.01);
    }

    /// 锚点靠近弹层边角时三角必须留在直边上（不得压进圆角），且整枚三角
    /// 都在弹层横向范围内。
    #[test]
    fn tooltip_arrow_clamps_inside_the_rounded_edge() {
        let popup = rect(0.0, 200.0, 200.0, 40.0);
        // 锚点远在弹层上方偏左：主轴是纵向（弹层在下），横向需夹紧
        let anchor = rect(-60.0, -100.0, 20.0, 20.0);
        let (side, pts) = tooltip_arrow(popup, anchor);
        assert_eq!(side, TooltipSide::Below);
        assert!(pts.iter().all(|p| p.x >= popup.left()));
        assert!(pts.iter().all(|p| p.x <= popup.right()));
        assert!(
            (pts[0].x - (popup.left() + 4.0 + TOOLTIP_ARROW_W / 2.0)).abs() < 0.01,
            "夹紧到圆角内侧：{}",
            pts[0].x
        );
    }

    /// R-27 回归（2026-12-07 闪退）：单行 Fluent tooltip 盒高 26（16 行高 +
    /// 6/4 内边距），侧向摆放时旧口径按 `4 + 12` 内缩 → `min > max`，
    /// `f32::clamp` panic（panic.log 实录 min=484 max=478）。这里锁死两侧
    /// 摆放都不得 panic，且三角底边仍在可见边上。
    #[test]
    fn tooltip_arrow_tolerates_single_line_popup() {
        let popup_h = 26.0; // 16 行高 + 上下 6/4 内边距
        let anchor = rect(500.0, 462.0, 20.0, 20.0); // 中心 (510,472)

        // 弹层在右侧：主轴横向 → 纵向夹紧（旧代码在此 panic）
        let right = rect(530.0, 468.0, 120.0, popup_h);
        let (side, pts) = tooltip_arrow(right, anchor);
        assert_eq!(side, TooltipSide::Right);
        assert!(pts.iter().all(|p| p.y >= right.top() - 0.01));
        assert!(pts.iter().all(|p| p.y <= right.bottom() + 0.01));

        // 弹层在左侧：同样走纵向夹紧
        let left = rect(330.0, 468.0, 120.0, popup_h);
        let (side, pts) = tooltip_arrow(left, anchor);
        assert_eq!(side, TooltipSide::Left);
        assert!(pts.iter().all(|p| p.y >= left.top() - 0.01));
        assert!(pts.iter().all(|p| p.y <= left.bottom() + 0.01));

        // 极端窄条（两轴都短于两倍内缩）：退回中心，同样不得 panic
        let sliver = rect(500.0, 468.0, 16.0, 16.0);
        let (_, pts) = tooltip_arrow(sliver, anchor);
        assert!(pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
