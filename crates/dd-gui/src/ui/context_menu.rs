//! 右键菜单浮层绘制（设计稿 10B）。

use crate::app::ctx_menu::CtxRow;
use crate::app::PaletteApp;
use crate::theme;
use crate::ui::widgets::text_width;
use eframe::egui;

impl PaletteApp {
    /// 右键菜单绘制（10B.1）：
    /// - **透明点击捕获层**（Foreground）：点击面板其他区域即关闭（D19），
    ///   点击不穿透（原生菜单语义：第一次点击只关菜单）；
    /// - **菜单本体**（Tooltip 层）：`--panel` 底 + 1px border + 圆角 4 +
    ///   shadow8（theme::menu_shadow）；项高 32、圆角 4、hover/键盘焦点 =
    ///   bg1Hover；图标 16px（fg2）+ 名称 body1（fg1）+ 快捷键 caption1（fg3 右对齐）；
    ///   分隔线 1px、垂直 margin 4 / 内缩 8。
    /// - 定位（D20）：指针锚点 +2,2（键盘 = 选中行底边左缘）；下越界先向上翻转、
    ///   再在面板内 8px 边距内夹紧，绝不溢出。尺寸绘制前经 `ctx.fonts` 确定性
    ///   预量（复用 [`text_width`]），同帧完成 clamp（无首帧闪烁）。
    pub(crate) fn draw_context_menu(&mut self, ctx: &egui::Context, ui: &egui::Ui) {
        // F-04：入场 200ms 淡入 + 8px 下滑；缺席帧先播种 false。
        let present = self.overlay.ctx_menu.is_some();
        let entrance = theme::entrance(ctx, egui::Id::new("ctx-menu-entrance"), present);
        // D19：列表滚动/改选即关闭——滚动会使锚点与行的对应关系漂移。
        if present {
            let scrolled = ctx.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO);
            if scrolled {
                self.close_ctx_menu_with_exit();
            }
        }

        // F-04 出场：与 Toast 同款——关闭瞬间留绘制快照，淡出 200ms 后丢弃。
        // 快照**不铺点击捕获层**、不接 hover/点击/播报；动画关闭时直接丢弃。
        let present = self.overlay.ctx_menu.is_some();
        let exit = if present || !theme::ui_animations_enabled() {
            self.overlay.ctx_menu_exit = None;
            None
        } else {
            let progress = self
                .overlay
                .ctx_menu_exit
                .as_ref()
                .and_then(|ghost| ghost.progress());
            if progress.is_none() {
                self.overlay.ctx_menu_exit = None;
            }
            progress
        };
        if exit.is_some() {
            ctx.request_repaint();
        }

        let (rows, anchor, focus) = match (&self.overlay.ctx_menu, &self.overlay.ctx_menu_exit) {
            (Some(state), _) => (state.rows.clone(), state.anchor, state.focus),
            (None, Some(ghost)) => (ghost.rows.clone(), ghost.anchor, ghost.focus),
            (None, None) => return,
        };
        let exiting = exit.is_some();
        // 入场：透明度 `entrance`、位移 +8 → 0；出场：透明度 1-p、位移继续下滑到 +8。
        let (opacity, slide) = match exit {
            Some(p) => (1.0 - p, 8.0 * p),
            None => (entrance, theme::entrance_offset(entrance)),
        };
        let dark = ctx.theme() == egui::Theme::Dark;
        let p = theme::Palette::of(dark);

        // 预量尺寸与定位（D20）：下越界先向上翻转，再在面板内 8px 边距内夹紧。
        let (menu_w, menu_h) = measure_ctx_menu(ui, &rows);
        let screen = ctx.viewport_rect();
        let pos = position_ctx_menu(anchor, menu_w, menu_h, slide, screen);

        // D19 修正：菜单开着时右键另一行 → 关闭并就地重开。捕获层吞掉了该行的
        // `secondary_clicked`，此处接管：记录右键点，收尾时按本帧行矩形命中。
        // 出场淡出期间不再铺层：菜单已关闭，再吞 200ms 点击就是缺陷。
        let (dismissed, secondary_at) = draw_ctx_menu_capture_layer(ctx, screen, exiting);

        // ── 菜单本体（Tooltip 层，高于捕获层）──
        let item_w = menu_w - 2.0 * theme::CTX_MENU_PAD - 2.0; // 扣描边 2×1px
        let (activated, hover_focus) = draw_ctx_menu_body(
            ctx, &rows, pos, item_w, menu_h, &p, dark, opacity, focus, exiting,
        );

        // 焦点/激活回写：悬停接管焦点（Windows 菜单惯例，Enter 激活悬停项）；
        // 激活 → 关闭菜单并执行动作；点击菜单外 → 仅关闭。淡出副本不改状态。
        if exiting {
            return;
        }
        if let Some(i) = hover_focus {
            if let Some(state) = self.overlay.ctx_menu.as_mut() {
                state.focus = i;
            }
        }
        if let Some(i) = activated {
            if let Some(state) = self.overlay.ctx_menu.as_mut() {
                state.focus = i;
            }
            self.activate_ctx_menu(ctx);
        } else if let Some(pos) = secondary_at {
            self.close_ctx_menu_with_exit();
            self.reopen_ctx_menu_at(ctx, pos);
        } else if dismissed {
            self.close_ctx_menu_with_exit();
        }
    }
}

/// 预量右键菜单尺寸：w = max(200, 内容宽 + 项 padding×2 + 容器 padding×2 + 描边×2)，
/// h = 容器 padding×2 + Σ(项 32 / 分隔线 9)。
fn measure_ctx_menu(ui: &egui::Ui, rows: &[CtxRow]) -> (f32, f32) {
    let font14 = egui::FontId::proportional(14.0);
    let font12 = egui::FontId::proportional(12.0);
    let measure = |text: &str, font: egui::FontId| -> f32 { text_width(ui, text, font) };
    let mut content_w = 0.0f32;
    for row in rows {
        if let CtxRow::Entry(e) = row {
            let mut w = theme::CTX_ICON + theme::CTX_ITEM_GAP + measure(&e.label, font14.clone());
            if !e.shortcut.is_empty() {
                w += theme::CTX_ITEM_GAP + measure(e.shortcut, font12.clone());
            }
            content_w = content_w.max(w);
        }
    }
    // G-05：min 138 / max 300；超上限时标签按可用宽截断（见绘制处）。
    let menu_w = (content_w + 2.0 * theme::CTX_ITEM_PAD_X + 2.0 * theme::CTX_MENU_PAD + 2.0)
        .clamp(theme::CTX_MENU_MIN_W, theme::CTX_MENU_MAX_W);
    let menu_h = 2.0 * theme::CTX_MENU_PAD
        + rows
            .iter()
            .map(|r| match r {
                CtxRow::Entry(_) => theme::CTX_ITEM_H,
                CtxRow::Separator => theme::CTX_SEP_H,
            })
            .sum::<f32>();
    (menu_w, menu_h)
}

/// D20 定位：先在锚点试放 → 下越界先向上翻转 → 8px 边距夹紧（水平不翻转、
/// 仅夹紧——菜单贴指针右侧展开与 Windows 惯例一致）。
fn position_ctx_menu(
    anchor: egui::Pos2,
    menu_w: f32,
    menu_h: f32,
    slide: f32,
    screen: egui::Rect,
) -> egui::Pos2 {
    let mut x = anchor.x;
    let mut y = anchor.y + slide;
    if y + menu_h > screen.bottom() - theme::CTX_MENU_MARGIN {
        let flipped = anchor.y - menu_h - 2.0 * theme::CTX_ANCHOR_OFFSET;
        if flipped >= screen.top() + theme::CTX_MENU_MARGIN {
            y = flipped;
        }
    }
    x = x.clamp(
        screen.left() + theme::CTX_MENU_MARGIN,
        (screen.right() - theme::CTX_MENU_MARGIN - menu_w)
            .max(screen.left() + theme::CTX_MENU_MARGIN),
    );
    y = y.clamp(
        screen.top() + theme::CTX_MENU_MARGIN,
        (screen.bottom() - theme::CTX_MENU_MARGIN - menu_h)
            .max(screen.top() + theme::CTX_MENU_MARGIN),
    );
    egui::pos2(x, y)
}

/// 透明点击捕获层（D19：点击面板其他区域即关闭，不穿透）；返回 `(是否关闭, 右键点)`。
fn draw_ctx_menu_capture_layer(
    ctx: &egui::Context,
    screen: egui::Rect,
    exiting: bool,
) -> (bool, Option<egui::Pos2>) {
    if exiting {
        return (false, None);
    }
    let mut dismissed = false;
    let mut secondary_at = None;
    egui::Area::new(egui::Id::new("dd-gui-ctx-overlay"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::LEFT_TOP, [0.0, 0.0])
        .show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            if resp.clicked() {
                dismissed = true;
            }
            if resp.secondary_clicked() {
                dismissed = true;
                secondary_at = resp.interact_pointer_pos();
            }
        });
    (dismissed, secondary_at)
}

/// 菜单本体（Tooltip 层，高于捕获层）；返回 `(激活项, 悬停项)`。
#[allow(clippy::too_many_arguments)]
fn draw_ctx_menu_body(
    ctx: &egui::Context,
    rows: &[CtxRow],
    pos: egui::Pos2,
    item_w: f32,
    menu_h: f32,
    p: &theme::Palette,
    dark: bool,
    opacity: f32,
    focus: usize,
    exiting: bool,
) -> (Option<usize>, Option<usize>) {
    let font14 = egui::FontId::proportional(14.0);
    let font12 = egui::FontId::proportional(12.0);
    let mut activated: Option<usize> = None;
    let mut hover_focus: Option<usize> = None;
    egui::Area::new(egui::Id::new("dd-gui-ctx-menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            egui::Frame::default()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(4.0)
                .shadow(theme::menu_shadow(dark))
                .inner_margin(egui::Margin::same(theme::CTX_MENU_PAD as i8))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(item_w, menu_h - 2.0 * theme::CTX_MENU_PAD - 2.0));
                    let mut entry_i = 0usize;
                    for row in rows {
                        match row {
                            CtxRow::Separator => {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(item_w, theme::CTX_SEP_H),
                                    egui::Sense::hover(),
                                );
                                ui.painter().hline(
                                    (r.min.x + theme::CTX_SEP_INSET)
                                        ..=(r.max.x - theme::CTX_SEP_INSET),
                                    r.center().y,
                                    egui::Stroke::new(1.0, p.border),
                                );
                            }
                            CtxRow::Entry(e) => {
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(item_w, theme::CTX_ITEM_H),
                                    egui::Sense::click(),
                                );
                                // A-08：菜单项 → Button + 文案（淡出副本不再注册，
                                // 否则同一项会在退出窗口里重复暴露给 UIA）。
                                if !exiting {
                                    crate::ui::focus::a11y_label(
                                        &resp,
                                        egui::WidgetType::Button,
                                        &e.label,
                                    );
                                }
                                // C-07：hover 用几何判定（`Response::hovered()`
                                // 在本应用链路已知失效）；hover 与键盘焦点同为
                                // row_hover 底（10B.1）。淡出期间不再响应 hover。
                                let hovered = !exiting && ui.rect_contains_pointer(rect);
                                if hovered || (!exiting && entry_i == focus) {
                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(4),
                                        p.row_hover,
                                    );
                                }
                                if hovered {
                                    hover_focus = Some(entry_i);
                                }
                                if !exiting && resp.clicked() {
                                    activated = Some(entry_i);
                                }
                                // C-07：hover/键盘焦点时图标转 accent_stroke，
                                // 形成「当前项」的双通道提示（底 + 图标）。
                                ui.painter().text(
                                    egui::pos2(rect.min.x + theme::CTX_ITEM_PAD_X, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    e.glyph,
                                    egui::FontId::proportional(theme::CTX_ICON),
                                    if hovered || entry_i == focus {
                                        p.accent_stroke
                                    } else {
                                        p.text2
                                    },
                                );
                                // C-07：菜单标签 text → text2；G-05：超 300
                                // 时按可用宽截断并补省略号（快捷键优先保位）。
                                let shortcut_w = if e.shortcut.is_empty() {
                                    0.0
                                } else {
                                    theme::CTX_ITEM_GAP
                                        + crate::ui::widgets::text_width(
                                            ui,
                                            e.shortcut,
                                            font12.clone(),
                                        )
                                };
                                let label_avail = (rect.width()
                                    - 2.0 * theme::CTX_ITEM_PAD_X
                                    - theme::CTX_ICON
                                    - theme::CTX_ITEM_GAP
                                    - shortcut_w)
                                    .max(24.0);
                                let label = crate::ui::widgets::truncate_to_width(
                                    ui,
                                    &e.label,
                                    font14.clone(),
                                    label_avail,
                                );
                                ui.painter().text(
                                    egui::pos2(
                                        rect.min.x
                                            + theme::CTX_ITEM_PAD_X
                                            + theme::CTX_ICON
                                            + theme::CTX_ITEM_GAP,
                                        rect.center().y,
                                    ),
                                    egui::Align2::LEFT_CENTER,
                                    &label,
                                    font14.clone(),
                                    p.text2,
                                );
                                if !e.shortcut.is_empty() {
                                    ui.painter().text(
                                        egui::pos2(
                                            rect.max.x - theme::CTX_ITEM_PAD_X,
                                            rect.center().y,
                                        ),
                                        egui::Align2::RIGHT_CENTER,
                                        e.shortcut,
                                        font12.clone(),
                                        p.text3,
                                    );
                                }
                                entry_i += 1;
                            }
                        }
                    }
                });
        });
    (activated, hover_focus)
}
