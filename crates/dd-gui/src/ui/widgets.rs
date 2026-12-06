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
    let fill = if pressed_now {
        Some((p.row_pressed, shrink))
    } else if hovered_now {
        Some((p.control_hover, shrink))
    } else {
        None
    };
    if let Some((fill, inset)) = fill {
        ui.painter()
            .rect_filled(rect.shrink(inset), egui::CornerRadius::same(4), fill);
    }
    let fg = if hovered_now || pressed_now {
        p.text
    } else {
        p.text2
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
    Popup::from_response(resp)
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
        });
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
