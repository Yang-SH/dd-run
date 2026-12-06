//! 二次确认对话框绘制。

use crate::app::PaletteApp;
use crate::theme;
use crate::ui::settings_view::fluent_button_width;
use crate::ui::widgets::keycap_width;
use crate::ui::widgets::paint_keycap;
use crate::ui::widgets::text_width;
use eframe::egui;

impl PaletteApp {
    /// 二次确认对话框（设计稿 §10 Fluent Dialog 语义，C 组批次 C3）：
    /// 全屏遮罩（blackAlpha .50 暗 / .40 亮，点击遮罩 = 取消）+ 420px 面板
    /// （panel 底 + 1px border + 圆角 8 + shadow64、padding 20/20/16）+
    /// 右对齐按钮区（键位提示最左 + 取消 secondary + 确认 accent/critical
    /// danger 底，高 32 圆角 4）。
    ///
    /// 键盘语义不变（`handle_keys`：对话框活跃时 Enter=确认、Esc=取消、
    /// 其余键不穿透 → 遮罩期间列表键盘选择冻结）。鼠标点击确认同样触发。
    /// 渲染只读借用 `self.overlay.confirm`，点击后再取走并真正发起请求。
    pub(crate) fn draw_confirm(&mut self, ctx: &egui::Context) {
        // F-04：入场 200ms 淡入 + 8px 滑入；缺席帧先播种 false。
        let present = self.overlay.confirm.is_some();
        let t = theme::entrance(ctx, egui::Id::new("confirm-entrance"), present);
        let dialog = match self.overlay.confirm.as_ref() {
            Some(d) => d,
            None => return,
        };
        let title = dialog.title.clone();
        let description = dialog.description.clone();
        let confirm_label = if dialog.confirm_label.is_empty() {
            self.tr("dialog.confirm").to_string()
        } else {
            dialog.confirm_label.clone()
        };
        let is_critical = dialog.is_critical;
        let dark = ctx.theme() == egui::Theme::Dark;
        let p = theme::Palette::of(dark);

        let mut confirmed = false;
        let mut cancelled = false;
        let mut dialog_rect = egui::Rect::NOTHING;

        // A-6/A-05：对话框内无焦点时把焦点交给主按钮（打开首帧/焦点被背景
        // 夺回时）。确认框只有 confirm/cancel 两个焦点停靠点。
        let confirm_id = dialog_button_id("confirm");
        let cancel_id = dialog_button_id("cancel");
        let has_dialog_focus =
            ctx.memory(|m| matches!(m.focused(), Some(id) if id == confirm_id || id == cancel_id));
        if !has_dialog_focus {
            ctx.memory_mut(|m| m.request_focus(confirm_id));
        }
        // A-6/A-05：关闭后归还打开前的焦点（目标消失则回落搜索框）。
        let focus_return = dialog.focus_return;

        // ── 对话框面板（Tooltip 层：高于遮罩 Foreground，面板自动按内容定高） ──
        egui::Area::new(egui::Id::new("dd-gui-dialog"))
            .order(egui::Order::Tooltip)
            .anchor(
                egui::Align2::CENTER_CENTER,
                [0.0, theme::entrance_offset(t)],
            )
            .show(ctx, |ui| {
                ui.set_opacity(t);
                let frame = egui::Frame::default()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(8.0)
                    .shadow(theme::dialog_shadow(dark))
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        // G-06：外宽 ≤600（padding 24×2 → 内容 ≤552；下限 380），
                        // 窄屏时 clamp 到可用宽度（max-width:100%）。
                        ui.set_min_width(380.0f32.min(ui.available_width()));
                        ui.set_max_width(552.0);
                        // 标题 T-06：20/28·600（CJK 自动带 0.05em 字距）
                        ui.label(theme::semibold_title(&title, 20.0).color(p.text));
                        ui.add_space(8.0);
                        // 正文 T-13：14/20 fg1（原 text2）
                        ui.label(
                            egui::RichText::new(&description)
                                .size(14.0)
                                .line_height(Some(20.0))
                                .color(p.text),
                        );
                        ui.add_space(20.0);
                        // ── 按钮区（右对齐、间距 8、高 32 圆角 4；提示最左） ──
                        let row_w = ui.available_width();
                        let (row, _) =
                            ui.allocate_exact_size(egui::vec2(row_w, 32.0), egui::Sense::hover());
                        // B-2：与按钮绘制同源预算（14/600 + 2×12，最小 96）
                        let confirm_w = fluent_button_width(ui, &confirm_label, 32.0);
                        let cancel_label = self.tr("dialog.cancel");
                        let cancel_w = fluent_button_width(ui, cancel_label, 32.0);
                        let confirm_rect = egui::Rect::from_min_size(
                            egui::pos2(row.right() - confirm_w, row.min.y),
                            egui::vec2(confirm_w, 32.0),
                        );
                        let cancel_rect = egui::Rect::from_min_size(
                            egui::pos2(confirm_rect.left() - 8.0 - cancel_w, row.min.y),
                            egui::vec2(cancel_w, 32.0),
                        );
                        // 键位提示（最左，hint margin-right auto）：Enter 键帽 +
                        // 确认 + Esc 键帽 + 取消（caption1 12 text-3）。
                        let esc_kw = keycap_width(ui, "Esc");
                        // §10.1 键帽行「↵ Enter 确认 / Esc 取消」：↵ 入键帽
                        let enter_cap = "↵ Enter";
                        let enter_kw = keycap_width(ui, enter_cap);
                        let que_w = text_width(
                            ui,
                            self.tr("dialog.confirm"),
                            egui::FontId::proportional(12.0),
                        );
                        let qux_w = text_width(ui, cancel_label, egui::FontId::proportional(12.0));
                        let hint_w = enter_kw + 4.0 + que_w + 12.0 + esc_kw + 4.0 + qux_w;
                        let cy = row.center().y;
                        if cancel_rect.left() - row.min.x > hint_w + 12.0 {
                            let mut x = row.min.x;
                            paint_keycap(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(x, cy - theme::KEYCAP_H / 2.0),
                                    egui::vec2(enter_kw, theme::KEYCAP_H),
                                ),
                                enter_cap,
                                &p,
                            );
                            x += enter_kw + 4.0;
                            ui.painter().text(
                                egui::pos2(x, cy),
                                egui::Align2::LEFT_CENTER,
                                self.tr("dialog.confirm"),
                                egui::FontId::proportional(12.0),
                                p.text3,
                            );
                            x += que_w + 12.0;
                            paint_keycap(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(x, cy - theme::KEYCAP_H / 2.0),
                                    egui::vec2(esc_kw, theme::KEYCAP_H),
                                ),
                                "Esc",
                                &p,
                            );
                            x += esc_kw + 4.0;
                            ui.painter().text(
                                egui::pos2(x, cy),
                                egui::Align2::LEFT_CENTER,
                                cancel_label,
                                egui::FontId::proportional(12.0),
                                p.text3,
                            );
                        }
                        // 确认按钮：默认 accent 底白字；critical → C-05 改用
                        // `danger_bg` 危险填充（白字 ≥4.5:1）+ hover/pressed 三态。
                        let (fill, hover_fill, pressed_fill) = if is_critical {
                            (p.danger_bg, p.danger_bg_hover, p.danger_bg_pressed)
                        } else {
                            (p.accent, p.accent_hover, p.accent.gamma_multiply(0.8))
                        };
                        // A-06：强调底前景 = `on_accent()`（常规白 / HC 的
                        // highlightText）；危险填充仍用白（红底配对已 ≥4.5:1）。
                        let confirm_text = if is_critical {
                            egui::Color32::WHITE
                        } else {
                            p.on_accent()
                        };
                        if draw_dialog_button(
                            ui,
                            confirm_rect,
                            "confirm",
                            &confirm_label,
                            fill,
                            confirm_text,
                            false,
                            true,
                            true,
                            hover_fill,
                            pressed_fill,
                        ) {
                            confirmed = true;
                        }
                        // 取消按钮：secondary 形态（card 底 + border-strong 描边）
                        if draw_dialog_button(
                            ui,
                            cancel_rect,
                            "cancel",
                            cancel_label,
                            p.card,
                            p.text,
                            true,
                            true,
                            true,
                            p.control_hover,
                            p.row_pressed,
                        ) {
                            cancelled = true;
                        }
                    });
                dialog_rect = frame.response.rect;
            });

        // ── 全屏遮罩（Foreground 层：盖住列表/页脚，Tooltip 层对话框在其上）──
        let screen = ctx.viewport_rect();
        egui::Area::new(egui::Id::new("dd-gui-confirm-overlay"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::LEFT_TOP, [0.0, 0.0])
            .show(ctx, |ui| {
                // A-6/A-05：遮罩层即模态层——背景层不可交互/不可聚焦；
                // Sense::CLICK 非 focusable，遮罩自身不进入 Tab 顺序。
                ctx.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
                ui.painter().rect_filled(screen, 0.0, theme::overlay(dark));
                let resp = ui.allocate_exact_size(screen.size(), egui::Sense::CLICK);
                if resp.1.clicked() {
                    // 点击遮罩 = 取消（§10.1）；落在对话框面板内的点击不算
                    if let Some(pos) = resp.1.interact_pointer_pos() {
                        if !dialog_rect.contains(pos) {
                            cancelled = true;
                        }
                    }
                }
            });

        if confirmed {
            // 取走对话框并真正重发 invoke（带 context.confirmed = true）
            let taken = self.overlay.confirm.take().expect("对话框仍应在位");
            let params = taken.pending.confirmed_params();
            self.dispatch_invoke(&taken.ext_id, params);
            restore_focus(ctx, focus_return);
        } else if cancelled {
            self.overlay.confirm = None;
            restore_focus(ctx, focus_return);
        }
    }
}

/// 对话框按钮的稳定 id（A-4/A-6）：`confirm`/`cancel`/`save`/`reset` 不随
/// 语言与动态文案变化。
pub(crate) fn dialog_button_id(id: &str) -> egui::Id {
    egui::Id::new(("dd-dialog-btn", id))
}

/// 关闭模态后归还焦点（A-6/A-05）：目标控件已消失则回落到搜索框。
pub(crate) fn restore_focus(ctx: &egui::Context, target: Option<egui::Id>) {
    let id = match target {
        Some(id) if ctx.read_response(id).is_some() => id,
        _ => egui::Id::new(crate::ui::panel::QUERY_BOX_ID_STR),
    };
    ctx.memory_mut(|m| m.request_focus(id));
}

// ── 设置页（§08 v4.2）─────────────────────────────────────────────────

/// Dialog 按钮（§10.1，C 组批次 C3）：高 32、圆角 4、padding 0 12、
/// body1 14px。`stroked` = secondary 形态（card 底 + border-strong 描边，
/// hover → row-hover）；主按钮 accent/danger 底白字无描边。
/// 用 `ui.interact` 在给定绝对矩形上注册点击（矩形已由调用方排定）。
///
/// A-4：`id` 为稳定身份（`confirm`/`cancel`/`save`/`reset`）——语言切换或
/// 「应用中」等动态文案不改变 id，焦点不丢；`label` 只负责绘制。`enabled`
/// 控制禁用态（不 hover、不绘焦点环、不响应键盘）；`keyboard` 决定是否接受
/// Space/Enter 激活（确认框开；热键捕获框关——捕获期按键用于候选，见 A-4
/// 平台例外）。`hover_fill` / `pressed_fill`（C-05/S-16）给主/危险/次级按钮
/// 统一的三态反馈。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dialog_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: &str,
    label: &str,
    fill: egui::Color32,
    text_color: egui::Color32,
    stroked: bool,
    enabled: bool,
    keyboard: bool,
    hover_fill: egui::Color32,
    pressed_fill: egui::Color32,
) -> bool {
    let resp = ui.interact(rect, dialog_button_id(id), egui::Sense::click());
    // A-08：按钮文字即无障碍名称。
    crate::ui::focus::a11y_label(&resp, egui::WidgetType::Button, label);
    let p = theme::Palette::of(ui.visuals().dark_mode);
    // B7 修订：几何判定（亮色 row_hover 与卡底不可辨）；C-05：主/危险按钮
    // 也有 hover/pressed 反馈。
    let hovered_now = enabled && crate::ui::focus::hover_ok(ui, rect);
    if hovered_now {
        // A-10：对话框按钮几何 hover → PointingHand。
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if hovered_now && resp.is_pointer_button_down_on() {
        pressed_fill
    } else if hovered_now {
        hover_fill
    } else {
        fill
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(4), bg);
    if stroked {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, p.border_strong),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        // B-2：标准按钮语义 600（与 fluent_button / 宽度预算一致）
        theme::semibold(14.0),
        text_color,
    );
    if enabled && resp.has_focus() {
        crate::ui::focus::paint_focus_ring(ui.painter(), rect, egui::CornerRadius::same(4), &p);
    }
    if !enabled {
        return false;
    }
    resp.clicked() || (keyboard && crate::ui::focus::keyboard_activated(ui, &resp))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A-6：按钮 id 只由角色决定——语言切换 / 「应用中」文案变化不改变
    /// 焦点身份；不同角色的 id 互不相同。
    #[test]
    fn dialog_button_ids_are_stable_and_distinct() {
        assert_eq!(
            dialog_button_id("confirm"),
            egui::Id::new(("dd-dialog-btn", "confirm"))
        );
        assert_eq!(
            dialog_button_id("save"),
            egui::Id::new(("dd-dialog-btn", "save")),
            "「应用中」等动态 label 不参与 id"
        );
        assert_ne!(dialog_button_id("confirm"), dialog_button_id("cancel"));
    }

    /// A-6：关闭模态后目标控件已消失 → 焦点回落搜索框。
    #[test]
    fn restore_focus_falls_back_to_query_box_when_target_gone() {
        let ctx = egui::Context::default();
        restore_focus(&ctx, Some(egui::Id::new("gone-widget")));
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(egui::Id::new(crate::ui::panel::QUERY_BOX_ID_STR))
        );
    }
}
