//! 二次确认对话框绘制。

use crate::app::toast_state::{ConfirmDialog, ConfirmExit};
use crate::app::PaletteApp;
use crate::theme;
use crate::ui::settings_view::fluent_button_width;
use crate::ui::widgets::keycap_width;
use crate::ui::widgets::paint_keycap;
use crate::ui::widgets::text_width;
use eframe::egui;

/// 确认框的只读视图：**在场态与淡出副本共用同一套绘制**，保证
/// 「关闭前最后一帧」与「淡出第一帧」像素一致（否则淡出起点会跳一下）。
struct ConfirmView {
    title: String,
    description: String,
    /// 已解析的按钮文案（自定义优先，空则回落到 i18n）。
    confirm_label: String,
    cancel_label: String,
    is_critical: bool,
}

impl ConfirmView {
    fn from_dialog(app: &PaletteApp, dialog: &ConfirmDialog) -> Self {
        Self {
            title: dialog.title.clone(),
            description: dialog.description.clone(),
            confirm_label: if dialog.confirm_label.is_empty() {
                app.tr("dialog.confirm").to_string()
            } else {
                dialog.confirm_label.clone()
            },
            cancel_label: app.tr("dialog.cancel").to_string(),
            is_critical: dialog.is_critical,
        }
    }

    fn from_exit(app: &PaletteApp, ghost: &ConfirmExit) -> Self {
        Self {
            title: ghost.title.clone(),
            description: ghost.description.clone(),
            confirm_label: if ghost.confirm_label.is_empty() {
                app.tr("dialog.confirm").to_string()
            } else {
                ghost.confirm_label.clone()
            },
            cancel_label: app.tr("dialog.cancel").to_string(),
            is_critical: ghost.is_critical,
        }
    }
}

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
    ///
    /// F-04 出场（用户裁决 2026-12-06）：**确认动作在淡出开始时立即执行**——
    /// 关闭瞬间照旧 `take` + 重发 invoke + 归还焦点，然后留一份文案快照画
    /// 200ms 淡出；淡出副本不铺遮罩、不设模态层、不请求焦点、不接点击。
    pub(crate) fn draw_confirm(&mut self, ctx: &egui::Context) {
        // F-04：入场 200ms 淡入 + 8px 滑入；缺席帧先播种 false。
        let present = self.overlay.confirm.is_some();
        let enter = theme::entrance(ctx, egui::Id::new("confirm-entrance"), present);

        // F-04 出场：关闭后仍有一份文案快照 → 再画一帧淡出；动画关闭时直出。
        let exit = if present || !theme::ui_animations_enabled() {
            self.overlay.confirm_exit = None;
            None
        } else {
            let progress = self
                .overlay
                .confirm_exit
                .as_ref()
                .and_then(|ghost| ghost.progress());
            if progress.is_none() {
                self.overlay.confirm_exit = None;
            }
            progress
        };
        if exit.is_some() {
            ctx.request_repaint();
        }

        if !present {
            // 只画淡出副本：动作早就在关闭那一帧执行完了，这里不允许有任何副作用。
            if let (Some(p), Some(ghost)) = (exit, self.overlay.confirm_exit.as_ref()) {
                let view = ConfirmView::from_exit(self, ghost);
                let _ = self.draw_confirm_area(ctx, &view, 1.0 - p, 8.0 * p, false);
            }
            return;
        }

        let (view, focus_return) = {
            let dialog = self.overlay.confirm.as_ref().expect("present 分支已确认");
            (ConfirmView::from_dialog(self, dialog), dialog.focus_return)
        };
        let dark = ctx.theme() == egui::Theme::Dark;

        // A-6/A-05：对话框内无焦点时把焦点交给主按钮（打开首帧/焦点被背景
        // 夺回时）。确认框只有 confirm/cancel 两个焦点停靠点。
        let confirm_id = dialog_button_id("confirm");
        let cancel_id = dialog_button_id("cancel");
        let has_dialog_focus =
            ctx.memory(|m| matches!(m.focused(), Some(id) if id == confirm_id || id == cancel_id));
        if !has_dialog_focus {
            ctx.memory_mut(|m| m.request_focus(confirm_id));
        }

        let (confirmed, mut cancelled, dialog_rect) =
            self.draw_confirm_area(ctx, &view, enter, theme::entrance_offset(enter), true);

        // ── 全屏遮罩（Foreground 层：盖住列表/页脚，Tooltip 层对话框在其上）──
        // 只在**在场**时铺：淡出副本已无模态语义（见上方分支）。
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
            // 取走对话框并真正重发 invoke（带 context.confirmed = true）。
            // F-04：动作走完立刻留快照，随后两帧只负责把「已关闭」画完。
            let taken = self.overlay.confirm.take().expect("对话框仍应在位");
            self.overlay.confirm_exit = Some(ConfirmExit::new(&taken));
            let params = taken.pending.confirmed_params();
            self.dispatch_invoke(ctx, &taken.ext_id, params);
            restore_focus(ctx, focus_return);
        } else if cancelled {
            self.begin_confirm_exit();
            restore_focus(ctx, focus_return);
        }
    }

    /// 关闭确认框并留一份淡出快照（取消 / Esc / 点遮罩统一走这里）。
    pub(crate) fn begin_confirm_exit(&mut self) {
        if let Some(dialog) = self.overlay.confirm.take() {
            self.overlay.confirm_exit = Some(ConfirmExit::new(&dialog));
        }
    }

    /// 画确认面板本体。`interactive = false` 时按钮**只绘制不注册**：
    /// 不接点击、不注册 UIA 节点、不绘焦点环，避免淡出窗口里多出可点/可朗读的幽灵按钮。
    fn draw_confirm_area(
        &self,
        ctx: &egui::Context,
        view: &ConfirmView,
        opacity: f32,
        slide: f32,
        interactive: bool,
    ) -> (bool, bool, egui::Rect) {
        let dark = ctx.theme() == egui::Theme::Dark;
        let p = theme::Palette::of(dark);
        let mut confirmed = false;
        let mut cancelled = false;
        let mut dialog_rect = egui::Rect::NOTHING;

        egui::Area::new(egui::Id::new("dd-gui-dialog"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, slide])
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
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
                        ui.label(theme::semibold_title(&view.title, 20.0).color(p.text));
                        ui.add_space(8.0);
                        // 正文 T-13：14/20 fg1（原 text2）
                        ui.label(
                            egui::RichText::new(&view.description)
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
                        let confirm_w = fluent_button_width(ui, &view.confirm_label, 32.0);
                        let cancel_w = fluent_button_width(ui, &view.cancel_label, 32.0);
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
                        let que_w =
                            text_width(ui, &view.confirm_label, egui::FontId::proportional(12.0));
                        let qux_w =
                            text_width(ui, &view.cancel_label, egui::FontId::proportional(12.0));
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
                                &view.confirm_label,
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
                                &view.cancel_label,
                                egui::FontId::proportional(12.0),
                                p.text3,
                            );
                        }
                        // 确认按钮：默认 accent 底白字；critical → C-05 改用
                        // `danger_bg` 危险填充（白字 ≥4.5:1）+ hover/pressed 三态。
                        let (fill, hover_fill, pressed_fill) = if view.is_critical {
                            (p.danger_bg, p.danger_bg_hover, p.danger_bg_pressed)
                        } else {
                            (p.accent, p.accent_hover, p.accent.gamma_multiply(0.8))
                        };
                        // A-06：强调底前景 = `on_accent()`（常规白 / HC 的
                        // highlightText）；危险填充仍用白（红底配对已 ≥4.5:1）。
                        let confirm_text = if view.is_critical {
                            egui::Color32::WHITE
                        } else {
                            p.on_accent()
                        };
                        if interactive {
                            if draw_dialog_button(
                                ui,
                                confirm_rect,
                                "confirm",
                                &view.confirm_label,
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
                                &view.cancel_label,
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
                        } else {
                            paint_dialog_button(
                                ui,
                                confirm_rect,
                                &view.confirm_label,
                                fill,
                                confirm_text,
                                false,
                                &p,
                            );
                            paint_dialog_button(
                                ui,
                                cancel_rect,
                                &view.cancel_label,
                                p.card,
                                p.text,
                                true,
                                &p,
                            );
                        }
                    });
                dialog_rect = frame.response.rect;
            });

        (confirmed, cancelled, dialog_rect)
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

/// 按钮外观的唯一绘制口径（无交互、无 UIA）——在场态与淡出副本共用，
/// 保证淡出时按钮的填充/描边/字重与关闭前完全一致。
fn paint_dialog_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    label: &str,
    bg: egui::Color32,
    text_color: egui::Color32,
    stroked: bool,
    p: &theme::Palette,
) {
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
}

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
    paint_dialog_button(ui, rect, label, bg, text_color, stroked, &p);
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

    /// F-04：确认框出场快照只携带「还原面板」所需字段，且 200ms 后过期。
    /// 关键点：快照**不含** `pending`——动作在关闭瞬间就执行了，淡出不能重放。
    #[test]
    fn confirm_exit_snapshot_expires_and_keeps_copy() {
        let dialog = ConfirmDialog {
            ext_id: "com.ddrun.shell".to_string(),
            title: "以管理员身份运行".to_string(),
            description: "即将执行危险命令".to_string(),
            confirm_label: String::new(),
            is_critical: true,
            pending: crate::result::PendingConfirm {
                command_id: "shell.run".to_string(),
                sender: dd_protocol::model::Sender::TopLevel,
                context: None,
            },
            focus_return: None,
        };
        let ghost = ConfirmExit::new(&dialog);
        assert_eq!(ghost.title, "以管理员身份运行");
        assert!(
            ghost.is_critical,
            "危险态必须随快照保留（红底不能淡成蓝底）"
        );
        let first = ghost.progress().expect("刚建副本应处于淡出中");
        assert!((0.0..0.05).contains(&first), "起点应贴近 0，实际 {first}");

        let expired = ConfirmExit {
            title: String::new(),
            description: String::new(),
            confirm_label: String::new(),
            is_critical: false,
            started: std::time::Instant::now() - std::time::Duration::from_millis(250),
        };
        assert!(expired.progress().is_none(), "超过 200ms 应视为播完");
    }
}
