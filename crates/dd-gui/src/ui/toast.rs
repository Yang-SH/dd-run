//! Toast 浮层绘制。

use crate::app::toast_state::ToastExit;
use crate::app::PaletteApp;
use crate::theme;
use eframe::egui;

impl PaletteApp {
    /// Toast 提示条（浮层，bottom-end 距边 24）。
    /// 必须画在独立 `Area`（ctx 层）：若在 `CentralPanel` 之后追加到根 `Ui`，
    /// 布局会落到面板矩形之外被裁剪——真机表现为「Toast 永远不显示」
    /// （M2 真机反馈 #1/#5/#6/#8 的共同根因）。
    ///
    /// C 批（§2.4 Toast 配方 / G-10 / S-17）：固定宽 292、panel 底、无描边、
    /// r4、shadow8、padding 12、图标 20、正文 14/20 600、右上关闭按钮
    /// （`Sense::CLICK` 非 focusable，不插入设置页 Tab 序）。
    pub(crate) fn draw_toast(&mut self, ctx: &egui::Context) {
        let present = self.overlay.toast.is_some();

        // F-04 出场：Toast 已移除（到期 / 点关闭）但出场副本还在 → 再画一帧淡出。
        // 新 Toast 出现、或全局动画关闭（A-07）时丢弃副本，直接消失。
        let exit = if present || !theme::ui_animations_enabled() {
            if !present {
                self.overlay.toast_exit = None;
            }
            None
        } else {
            let progress = self
                .overlay
                .toast_exit
                .as_ref()
                .and_then(|ghost| ghost.progress());
            if progress.is_none() {
                self.overlay.toast_exit = None;
            }
            progress
        };
        // S-17：出场播完 → 把排队的第一条顶上；本帧即按入场起点绘制，
        // 因此下面重新取一次 `present` / 入场进度（否则会先闪一帧空窗）。
        if !present && exit.is_none() {
            self.promote_queued_toast();
        }
        let present = self.overlay.toast.is_some();
        // F-04：入场 200ms 淡入 + 8px 滑入；缺席帧先播种 false。
        let enter = theme::entrance(ctx, egui::Id::new("toast-entrance"), present);
        if exit.is_some() {
            // 淡出没有 `animate_bool` 驱动重绘，自己续帧。
            ctx.request_repaint();
        }

        let Some((message, kind)) = self
            .overlay
            .toast
            .as_ref()
            .map(|t| (t.message.clone(), t.kind))
            .or_else(|| {
                self.overlay
                    .toast_exit
                    .as_ref()
                    .map(|ghost| (ghost.message.clone(), ghost.kind))
            })
        else {
            return;
        };
        let exiting = exit.is_some();
        // 入场：透明度 `enter`、位移 +8 → 0；出场：透明度 1-p、位移继续下滑到 +8。
        let (opacity, offset) = match exit {
            Some(p) => (1.0 - p, 8.0 * p),
            None => (enter, theme::entrance_offset(enter)),
        };
        let mut close_clicked = false;
        // S-17：模态（确认框/热键捕获）期间关闭按钮禁用，避免越过模态层。
        let modal_open = self.overlay.confirm.is_some() || self.hotkeys.hotkey_capturing;
        let area = egui::Area::new(egui::Id::new("dd-gui-toast"))
            .order(egui::Order::Foreground)
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                [-theme::TOAST_MARGIN, -theme::TOAST_BOTTOM + offset],
            )
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                ui.set_width(theme::TOAST_W);
                // A-09：Toast 属「出现即播报」的浮层。固定 id 的 1×1 节点，
                // 角色 Alert + ARIA live（错误 assertive，其余 polite），消息
                // 一变 UIA/朗读器即刻播报，且不依赖焦点。淡出副本不再播报。
                let live_resp = ui.interact(
                    egui::Rect::from_min_size(ui.next_widget_position(), egui::vec2(1.0, 1.0)),
                    egui::Id::new("toast-live-region"),
                    egui::Sense::hover(),
                );
                if !exiting {
                    crate::ui::focus::a11y_live_region(
                        &live_resp,
                        &message,
                        kind == crate::app::toast_state::ToastKind::Error,
                    );
                }
                let p = theme::Palette::of(ui.visuals().dark_mode);
                // A-06：HC 下阴影不可见、且 Toast 与面板同底——改用 1px
                // windowText 描边保证可辨；常规主题维持 S-12 无描边。
                let stroke = if theme::high_contrast().is_some() {
                    egui::Stroke::new(1.0, p.border)
                } else {
                    egui::Stroke::NONE
                };
                egui::Frame::default()
                    .fill(p.panel)
                    .stroke(stroke)
                    .corner_radius(4.0)
                    .shadow(theme::toast_shadow(ui.visuals().dark_mode))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(theme::TOAST_W - 24.0);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                egui::RichText::new(kind.glyph().to_string())
                                    .size(20.0)
                                    .color(kind.color(&p)),
                            );
                            // 关闭按钮 24×24（右侧，非 focusable）
                            let close_w = 24.0;
                            let text_w = (ui.available_width() - close_w - 8.0).max(40.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(text_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    // 锁死文本列宽：`allocate_ui_with_layout` 结束后会
                                    // 回缩到内容宽度，不锁则关闭按钮贴着文字尾巴走
                                    // （2026-12-10 真机：两行消息时 × 落在卡片中间、
                                    // 右侧空出 100px 死白）。
                                    ui.set_min_width(text_w);
                                    ui.add(
                                        egui::Label::new(
                                            theme::semibold_title(&message, 14.0).color(p.text),
                                        )
                                        .wrap(),
                                    );
                                },
                            );
                            let (close_rect, close_resp) = ui.allocate_exact_size(
                                egui::vec2(close_w, close_w),
                                egui::Sense::CLICK,
                            );
                            // A-08：纯图标按钮补可访问名称。
                            crate::ui::focus::a11y_label(
                                &close_resp,
                                egui::WidgetType::Button,
                                crate::text::t(self.view.lang_effective, "ui.tooltip.close"),
                            );
                            let hovered = !modal_open
                                && !exiting
                                && crate::ui::focus::hover_ok(ui, close_rect);
                            if hovered {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                ui.painter().rect_filled(
                                    close_rect,
                                    egui::CornerRadius::same(4),
                                    p.row_hover,
                                );
                            }
                            ui.painter().text(
                                close_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                '\u{E711}',
                                egui::FontId::proportional(12.0),
                                if hovered { p.text } else { p.text2 },
                            );
                            if !modal_open && !exiting && close_resp.clicked() {
                                close_clicked = true;
                            }
                        });
                    });
            });
        // S-17：悬停暂停——指针落在这条 Toast 上时冻结计时（`mod.rs` 的到期
        // 判定被 `paused_at` 短路），离开时把暂停时长整体顺延，恢复的是**剩余**
        // 时间而不是重新计时。淡出副本不参与（它已经是历史帧）。
        if !exiting {
            let toast_rect = area.response.rect;
            let hovered = ctx
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|pos| toast_rect.contains(pos));
            if let Some(toast) = self.overlay.toast.as_mut() {
                if toast.set_hovered(hovered) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
        if close_clicked {
            if let Some(toast) = self.overlay.toast.take() {
                self.overlay.toast_exit = Some(ToastExit::new(toast.message, toast.kind));
            }
        }
    }
}
