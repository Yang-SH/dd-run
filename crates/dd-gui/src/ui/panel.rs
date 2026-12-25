//! 主面板：搜索栏 + 列表 + 页脚。

use std::time::Instant;

use crate::app::{ExtPool, HotkeyState, OverlayState, SettingsDraft, UiViewState, WindowState};
use crate::state::PanelItem;
use crate::text::footer_action_text;
use crate::text::nested_search_placeholder;
use crate::theme;
use crate::ui::row::draw_item_row;
use crate::ui::settings_view::{draw_ext_chip, SettingsAction, SettingsUi};
use crate::ui::states::draw_empty_state;
use crate::ui::states::draw_loading_state;
use crate::ui::widgets::draw_back_btn;
use crate::ui::widgets::draw_settings_gear;
use crate::ui::widgets::keycap_width;
use crate::ui::widgets::keys_width;
use crate::ui::widgets::paint_keycap;
use crate::ui::widgets::paint_keys_at;
use crate::ui::widgets::text_width;
use eframe::egui;

/// 面板绘制层显式状态视图（1-C 第 1 步）：替代 `PaletteApp` 直读字段。
///
/// 绘制函数只拿到显式子状态引用；少数需要跨子状态/宿主副作用的动作收集到
/// `actions`（面板交互）或 `settings_actions`（设置页交互），由 `app` 层在
/// 绘制返回后按序执行。
pub(crate) struct PanelUi<'a> {
    pub(crate) overlay: &'a mut OverlayState,
    pub(crate) hotkeys: &'a mut HotkeyState,
    pub(crate) draft: &'a mut SettingsDraft,
    pub(crate) view: &'a mut UiViewState,
    pub(crate) pool: &'a mut ExtPool,
    pub(crate) window: &'a mut WindowState,
    pub(crate) actions: Vec<PanelAction>,
    pub(crate) settings_actions: Vec<SettingsAction>,
}

/// 面板交互动作（绘制层 → app 层）。
#[derive(Debug)]
pub(crate) enum PanelAction {
    ConfirmSelected,
}

impl PanelUi<'_> {
    fn tr(&self, key: &'static str) -> &'static str {
        crate::text::t(self.view.lang_effective, key)
    }

    fn open_settings(&mut self) {
        crate::app::keys::open_settings_in(self.draft, self.view, self.window);
    }

    fn go_back_focused(&mut self) {
        crate::app::page::go_back_focused_in(self.view, self.window, self.pool);
    }

    fn schedule_page_query_debounce(&mut self) {
        crate::app::refresh::schedule_page_query_debounce_in(self.view, self.pool);
    }

    fn sync_inline_files(&mut self, ctx: &egui::Context) {
        crate::app::inline_files::sync_inline_files_in(ctx, self.draft, self.view, self.pool);
    }

    fn sync_fallback(&mut self) {
        crate::app::fallback_flow::sync_fallback_in(self.view, self.pool);
    }

    fn open_ctx_menu(&mut self, idx: usize, item: &PanelItem, anchor: egui::Pos2) {
        crate::app::ctx_menu::open_ctx_menu_in(
            self.overlay,
            self.view,
            self.draft,
            idx,
            item,
            anchor,
        );
    }

    fn confirm_selected(&mut self, _ctx: &egui::Context) {
        self.actions.push(PanelAction::ConfirmSelected);
    }
}

/// 搜索栏前缀搜索图标（Segoe MDL2 "Search" U+E721；设计稿 01 searchbar glyph）。
pub(crate) const SEARCH_GLYPH: char = '\u{E721}';

/// N20：查询框稳定 id 字符串（TextEdit `.id()` 绑定；page_keys 的 Ctrl+↑/↓
/// 回填经 `TextEditState::load` 读光标在行首判定——egui 默认按位置派生 id，
/// 跨帧不稳定，显式固定）。
pub(crate) const QUERY_BOX_ID_STR: &str = "query_box";

/// 把搜索框 TextEdit 光标移到文本末尾（R-23 截断与 Ctrl+F 回填共用）。
fn move_text_cursor_to_end(ctx: &egui::Context, id: egui::Id, char_count: usize) {
    if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
        let tail = egui::text::CCursor::new(char_count);
        st.cursor
            .set_char_range(Some(egui::text_selection::CCursorRange::one(tail)));
        egui::TextEdit::store_state(ctx, id, st);
    }
}

// ── 渲染 ─────────────────────────────────────────────────

/// A-07：界面动效开关 **且** 系统未开启「减少动画」时才播放动效。
fn animations_enabled(app: &PanelUi<'_>) -> bool {
    app.draft.settings.ui_animations && crate::platform::system_animations_enabled()
}

pub(crate) fn draw_panel(app: &mut PanelUi<'_>, ui: &mut egui::Ui) {
    restore_panel_focus(app, ui);
    // A-6/A-05：确认框/热键捕获期间背景整体禁用——不可聚焦、不显示
    // hover（模态层由遮罩设置，另行阻断命中测试）。
    if app.overlay.confirm.is_some() || app.hotkeys.hotkey_capturing {
        ui.disable();
    }
    let p = theme::Palette::of(ui.visuals().dark_mode);
    let bg_active = draw_panel_backdrop(app, ui, &p);
    // 批次 4.0：页脚最左齿轮按钮的点击旗标（面板结束后消费）。
    if draw_panel_footer(app, ui, &p, bg_active) {
        app.open_settings();
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::default()
                // T9：背景图生效 → 中央填充透明（背景图层透出）
                .fill(if bg_active {
                    egui::Color32::TRANSPARENT
                } else {
                    ui.style().visuals.panel_fill
                })
                // 设计稿 00.1 顶行 padding（v4）：8px 12px 4px —— 顶部 8 +
                // 搜索栏 40 + 下方 4 = 52px；底部 8 由 `.results` padding-bottom 承担。
                .inner_margin(egui::Margin {
                    left: 12,
                    right: 12,
                    top: 8,
                    bottom: 8,
                }),
        )
        .show(ui, |ui| draw_panel_center(app, ui, &p));
}

/// A-6/A-05：热键捕获框关闭后的焦点归还（目标已消失 → 搜索框）。
fn restore_panel_focus(app: &mut PanelUi<'_>, ui: &mut egui::Ui) {
    if let Some(target) = app.hotkeys.focus_restore.take() {
        let id = if ui.ctx().read_response(target).is_some() {
            target
        } else {
            egui::Id::new(QUERY_BOX_ID_STR)
        };
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
}

/// T9（2026-10-05）：背景图层（互斥语义）——帧首先把图铺满整窗，页脚 /
/// CentralPanel 的 Frame 填充在背景图生效时置透明让图层透出。返回背景图是否生效。
fn draw_panel_backdrop(app: &mut PanelUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) -> bool {
    let bg_path = app.draft.settings.background_image_path.clone();
    let bg_tex = bg_path.and_then(|path| {
        app.view
            .backdrop_cache
            .texture(ui.ctx(), Some(&path))
            .cloned()
    });
    let bg_active = bg_tex.is_some();
    if let Some(tex) = &bg_tex {
        let rect = ui.max_rect();
        // 先铺**不透明面板色**底：低不透明度时透出的必须是面板色——直接
        // 透 clear_color 会在材质未生效路径（clear = 半透明暗色
        // `from_rgba_unmultiplied(12,12,12,180)`）上得到暗浊底（T9 走查
        // 腿 C 像素取样实证：底色 (81,80,80) 而非面板色）。
        ui.painter_at(rect).rect_filled(rect, 0.0, p.panel);
        crate::ui::backdrop_image::paint_backdrop_image(
            ui,
            rect,
            tex,
            app.draft.settings.background_image_fit,
            app.draft.settings.background_image_opacity,
            app.draft.settings.background_image_tint_intensity,
            p.panel,
        );
    }
    bg_active
}

/// 底部固定栏：源状态 + 键位提示（始终贴窗口底，不受中央列表高度影响）。
/// 返回齿轮按钮是否被点击。
fn draw_panel_footer(
    app: &mut PanelUi<'_>,
    ui: &mut egui::Ui,
    p: &theme::Palette,
    bg_active: bool,
) -> bool {
    // 材质态页脚填充（P2 v5 修复「底部栏未同步修复效果」，2026-09-13）：
    // D31 时代页脚 = 纯 TRANSPARENT（彼时面板也没有浓淡层，透明对透明一致）；
    // M1 起面板有了浓淡层（panel_fill = tint 基色 × alpha，只由 CentralPanel
    // 绘制、不覆盖页脚矩形），页脚带露出的就成了**未 tint 的原始 DWM 材质**
    // ——面板 tint 越重底部色差带越明显。现改为与面板**同源** `panel_fill`
    // （同一份浓淡层），材质态页脚与面板一体；全关/回退时仍为 --panel-2 不
    // 透明（fallback 观感不变）。
    let footer_fill = if bg_active {
        // T9：背景图生效 → 页脚透明（背景图层透出）
        egui::Color32::TRANSPARENT
    } else if app.window.backdrop_active {
        ui.style().visuals.panel_fill
    } else {
        p.panel_2
    };
    let mut open_settings = false;
    let footer = egui::containers::Panel::bottom("status_footer")
        // 关掉内建分隔线：它用 `widgets.noninteractive.bg_stroke`（默认灰），
        // 颜色与 `--border` 不一致，下面按设计稿手绘 1px `--border` 顶边。
        .show_separator_line(false)
        // CSS `.panel-footer`：background `--panel-2` + padding 8px 16px。
        // `Panel` 默认 frame 是 `Frame::side_top_panel`：fill 取 `--panel`
        // （页脚与列表区同色，失去区隔）且 margin 仅 (8,2)。
        .frame(
            egui::Frame::default()
                .fill(footer_fill)
                .inner_margin(egui::Margin::symmetric(
                    theme::FOOTER_PAD_X as i8,
                    theme::FOOTER_PAD_Y as i8,
                )),
        )
        .show(ui, |ui| {
            open_settings = draw_status_footer(app, ui);
        });
    // 顶部 1px 顶边（CSS `.panel-footer` border-top）；贴面板外框上沿，
    // 因此用返回的 response.rect（= 面板外矩形），而非闭包内被 margin 收缩过的 max_rect。
    // 方案 v3.2 §9：常规主题改 1px 品牌渐变顶边（accent_stroke → 88% 处透明，
    // 整体 70% 强度）；HC 回退现行 `border` 实线（逐像素不变）。
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let top = footer.response.rect.top();
    let xr = footer.response.rect.x_range();
    if s.hc {
        ui.painter()
            .hline(xr, top, egui::Stroke::new(1.0, p.border));
    } else {
        let base = egui::Color32::from_rgba_unmultiplied(
            p.accent_stroke.r(),
            p.accent_stroke.g(),
            p.accent_stroke.b(),
            (f32::from(p.accent_stroke.a()) * 0.7).round() as u8,
        );
        crate::ui::widgets::paint_gradient_hline(ui.painter(), xr, top, base, 0.88);
    }
    open_settings
}

/// 中央区域：设置页直出；否则顶行搜索栏 + 内联文件/fallback 同步 + 列表。
fn draw_panel_center(app: &mut PanelUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    // ── 设置页（批次 4.0）：独立视图，不走 searchbar/列表链路 ──
    if app.view.stack.current().is_settings {
        let mut settings = SettingsUi {
            draft: &mut *app.draft,
            view: &mut *app.view,
            window: &mut *app.window,
            hotkeys: &mut *app.hotkeys,
            pool: &mut *app.pool,
            actions: Vec::new(),
        };
        crate::ui::settings_view::draw_settings(&mut settings, ui);
        let actions = std::mem::take(&mut settings.actions);
        drop(settings);
        app.settings_actions.extend(actions);
        return;
    }
    draw_search_area(app, ui, p);
    // 根页内联文件结果：查询变化后同步尾部分组/去抖派发。
    // 必须位于 `set_query` 之后、`sync_fallback` 之前，保证同一帧
    // 的 fallback 判定看到最新文件结果。
    app.sync_inline_files(ui.ctx());
    // M4 宿主 fallback：查询变化后同步兜底展示/拉取（页面借用已释放）
    app.sync_fallback();
    ui.add_space(4.0);

    // ── 列表区 ───────────────────────────────────
    // C2（§4.1）：流式聚合——加载骨架只挡**零项期**；部分结果已
    // 到达即画列表（快扩展先回先渲染，不被 spawn 序里的慢扩展扣住）。
    if app.pool.aggregating && app.view.stack.root().list.visible_count() == 0 {
        // C 组批次 C2（§07.2）：首屏聚合加载与子页拉取共用同一
        // Loading 组件（Spinner 22px accent + 3 条骨架行），替换
        // 旧纯文本占位「正在加载扩展…」（2026-09-05 真机核对不一致）。
        // 动画驱动：egui 按需重绘，加载期间 ~30fps 轮询重绘。
        let dark = ui.visuals().dark_mode;
        // A-07：系统「减少动画」/界面动效关闭 → 骨架静态（time=0），
        // 且不再按 30fps 轮询重绘。
        let animations = animations_enabled(app);
        let time = if animations { ui.ctx().time() } else { 0.0 };
        // F2：骨架行与结果行同源密度（与 draw_list 内一致）
        let metrics = theme::ListMetrics::of(app.draft.settings.density);
        draw_loading_state(ui, app.view.lang_effective, p, dark, time, metrics);
        if animations {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
    } else {
        draw_list(app, ui);
    }
}

/// 统一顶行（设计稿 §07.1 v4）：嵌套页返回按钮 + 搜索框；处理查询写回、
/// 光标置尾、返回点击与页内查询去抖。
fn draw_search_area(app: &mut PanelUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    // ── 统一顶行（设计稿 §07.1 v4，C 组批次 C1）──────────────
    // Root = 搜索框占满；嵌套页 = 返回按钮 28×28 + 搜索框 flex:1，
    // 页标题进 placeholder、ext_id 徽标移页脚右端（D2）。
    // 三页顶行完全同构（同 40px 高），切换零位移（验收 A1/A5）。
    // 旧实现（嵌套页独立标题行 + "[Esc] 返回" 文本）已废弃。
    let page = app.view.stack.current();
    let is_nested = page.page_id.is_some() && !page.is_settings;
    let page_title = if is_nested {
        page.title.clone()
    } else {
        String::new()
    };
    let mut go_back_clicked = false;
    let (row_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::SEARCHBAR_H),
        egui::Sense::hover(),
    );
    let mut search_rect = row_rect;
    if is_nested {
        // 返回按钮：32×32 子区垂直居中（G-11，与设置页顶行同构，
        // `draw_back_btn` 恰好填满子区）
        let back_rect = egui::Rect::from_min_size(
            egui::pos2(row_rect.min.x, row_rect.center().y - theme::BACK_SIZE / 2.0),
            egui::vec2(theme::BACK_SIZE, theme::BACK_SIZE),
        );
        let mut back_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(back_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        go_back_clicked = draw_back_btn(&mut back_ui, p, app.tr("ui.tooltip.back"));
        search_rect.min.x = back_rect.right() + 8.0;
    }
    let mut query = app.view.stack.current().list.query().to_owned();
    let prev_query = query.clone(); // 渲染前页内查询（v3.3 变化检测基线）
    let placeholder = if is_nested {
        nested_search_placeholder(app.view.lang_effective, &page_title)
    } else {
        crate::text::t(app.view.lang_effective, "ph.root").to_string()
    };
    // 补拉在飞指示（真机 2026-09-14）：当前嵌套页有 get_items 在途
    // → 搜索框右端小 spinner。有旧结果 / 延迟骨架窗口内都不闪骨架
    // （见 PageState::begin_refetch），spinner 是这段时间唯一的「正在搜索」信号。
    let cur_ext = app.view.stack.current().ext_id.clone();
    let page_busy = is_nested && !cur_ext.is_empty() && app.pool.inflight.contains(&cur_ext);
    let search_ui = &mut ui.new_child(
        egui::UiBuilder::new()
            .max_rect(search_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let animations = animations_enabled(app);
    let resp = draw_searchbar(
        search_ui,
        &mut query,
        &placeholder,
        page_busy,
        animations,
        app.window.backdrop_active,
        app.tr("ui.tooltip.clear"),
    );
    let query_changed = query != prev_query; // v3.3：渲染后变化检测（set_query 会 move query）
    {
        let page = app.view.stack.current_mut();
        // N10 真机核对轮修正（2026-11-22）：根页直达条目**逐键维护**——
        // 聚合重建仅在启动/配置脏时发生，其查询恒为空，wave-1 挂在
        // rebuild 上的注入实践中永不出现（真机抓出）。查询为 URL/路径
        // 形态 → 维护「打开 …」直达条目；其余查询 → 清除。嵌套页
        // （page_id 有值）不受影响——条目语义归扩展侧。
        if page.page_id.is_none() {
            let direct = crate::aggregator::url_path_direct_item(&query, app.view.lang_effective);
            page.list.set_direct_item(direct);
        }
        // R-23：截断发生时把输入框光标置尾（粘贴 300 字符 → 显示
        // 前 256、光标落在文本末，续接输入语义自然）。
        let truncated = page.list.set_query(query);
        if truncated {
            move_text_cursor_to_end(ui.ctx(), resp.id, page.list.query().chars().count());
        }
        if app.window.want_focus {
            resp.request_focus();
            app.window.want_focus = false;
            // Ctrl+F 带词进页：query 经 `set_query` 绕过输入框回填数据模型，
            // TextEditState 的光标不随之外移（新档默认行首 / 旧档留在根页
            // 位置）——回填非空时显式置尾，续接输入语义自然（2026-10-07
            // 真机反馈「光标跑到最前面」）。与上方 R-23 截断置尾同一手法。
            if !page.list.query().is_empty() {
                move_text_cursor_to_end(ui.ctx(), resp.id, page.list.query().chars().count());
            }
        }
    }
    if go_back_clicked {
        app.go_back_focused(); // 返回 + 聚焦回落后页面的搜索框
    }
    // v3.3：页内二次输入 → 去抖重拉 get_items（嵌套页边打边搜）。
    // set_query 内部 q == self.state.query 时早退，故 query 未变（非按键帧）
    // 不会误触发；连续打字会持续刷新去抖到期时刻。
    if is_nested && query_changed {
        app.view.stack.current_mut().mark_query_scroll_pending();
        app.view.e2e_input_at = Some(Instant::now()); // E2E：页内输入变化 = 感知计时起点
        app.schedule_page_query_debounce();
    }
}

/// 底部固定栏内容：**设置按钮**（最左常驻，§6.1）+ **上下文动作提示**
/// （批次 4.1，§6.3）+ 键位图例。
///
/// 布局（§6.3 + C6 + **D15 v4.3 修订**）：
/// - **严格单行**（`FOOTER_PAD_Y 8 + KEYCAP_H + FOOTER_PAD_Y 8`；v4.10 D35：
///   KEYCAP_H 16→20 ⇒ 页脚总高 32→36，D8 原值 32）：
///   `allocate_exact_size` 锁一行 + 手动锚定行中心线（混合高度内容下
///   egui 自动居中逐项漂移，真机 2026-09-04 修复），**禁止 `horizontal_wrapped`**。
/// - **有选中项**：左侧 = 齿轮 + 选中项默认动作文本（[`footer_action_text`]
///   实时推导，C7）；**无选中 / 空态**：左侧仅齿轮；拉取中显示「正在加载…」
///   （§07 loading mockup）。
/// - **右侧键位图例恒定完整**（v4.11 修订：Enter 执行 / Esc 返回·隐藏，
///   移除 ↑↓ 选择；不再随选中态退化为单键帽）；嵌套页右端追加 `ext_id` 徽标
///   （§07.1，C 组批次 C1）。
/// - **源健康诊断整体移除**（v4.3 修订，2026-09-04 用户决策）：stub/err
///   状态点与聚合 note 不再进页脚（原 C8"仅异常时显示"规格废止）。
/// - 批次 4.0：齿轮在最左（Root/子页/空态恒定，设置页除外，§6.1）；
///   返回值 = 本帧齿轮是否被点击（调用方在面板闭包结束后 `open_settings`）。
pub(crate) fn draw_status_footer(app: &PanelUi<'_>, ui: &mut egui::Ui) -> bool {
    let p = theme::Palette::of(ui.visuals().dark_mode);

    if app.view.stack.current().is_settings {
        return draw_settings_footer(app, ui, &p);
    }

    // C7：动作文本随选中项实时变化（含 fallback 模式——filtered() 覆盖兜底集）。
    // 用户决策（2026-09-04）：页脚不再显示源状态诊断（stub 状态点 / failed
    // 报错 / 聚合 note）——左块 = 齿轮 + 上下文动作，右块 = 完整键位图例
    // （Enter 执行 / Esc 返回·隐藏，v4.11 移除 ↑↓ 选择）。
    // C 组批次 C1（§07.1）：嵌套页页脚右端常驻 ext_id 徽标——键位图例
    // 整体左移 chip 宽 + 间距让位。
    let page = app.view.stack.current();
    // T-11：徽标渲染已改 semibold 10，测宽必须同源（否则 chip 被裁）。
    let ext_chip_w = if page.page_id.is_some() && !page.is_settings {
        text_width(ui, &page.ext_id, theme::semibold(10.0)) + 16.0
    } else {
        0.0
    };
    // C7：动作文本随选中项实时变化（含 fallback 模式——filtered() 覆盖兜底集）。
    // §07 loading mockup：拉取中（无选中项）页脚左侧显示「正在加载…」提示。
    let action = page
        .list
        .selected_item()
        .map(|item| footer_action_text(app.view.lang_effective, item))
        .or_else(|| {
            page.is_loading
                .then(|| crate::text::t(app.view.lang_effective, "panel.loading").to_string())
        })
        // S-05：无选中项且非加载中时，复用左块**空位**提示「有 N 个扩展待批准」。
        // 页脚是严格单行的几何契约（v4.10 D35），故不新增行、不改高度——只在
        // 「本该空白」时占用。有选中项时该提示让位给上下文动作文本（C7），
        // 由设置页卡片头与启动一次性 toast 兜底可见性。
        .or_else(|| {
            let n = crate::aggregator::pending_count(&app.pool.trust);
            (n > 0).then(|| {
                crate::text::t(app.view.lang_effective, "footer.ext_pending")
                    .replace("{n}", &n.to_string())
            })
        });
    let keys_w = keys_width(ui, app.view.lang_effective)
        + if ext_chip_w > 0.0 {
            theme::FOOTER_GAP + ext_chip_w
        } else {
            0.0
        };
    let total_w = ui.available_width();

    // 严格单行：分配 KEYCAP_H 高的行矩形，所有元素锚定中心线 cy
    let (row, _) =
        ui.allocate_exact_size(egui::vec2(total_w, theme::KEYCAP_H), egui::Sense::hover());
    let cy = row.center().y;
    let split_x = row.right() - keys_w;

    // 左 1：齿轮（24×24 子区恰好填满，中心 = cy）
    let gear_rect = egui::Rect::from_min_size(
        egui::pos2(row.min.x, cy - theme::GEAR_SIZE / 2.0),
        egui::vec2(theme::GEAR_SIZE, theme::GEAR_SIZE),
    );
    let mut gear_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(gear_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    let clicked = draw_settings_gear(&mut gear_ui, &p, app.tr("ui.tooltip.settings"));

    // 左 2：上下文动作文本（16px 高子区，首控件垂直居中无漂移；`Label::truncate`
    // 让超宽文本在左块边界处省略号截断，不溢出盖到右侧键位区）。
    if let Some(text) = &action {
        let text_rect = egui::Rect::from_min_max(
            egui::pos2(gear_rect.right() + theme::FOOTER_GAP, cy - 8.0),
            egui::pos2(split_x - theme::FOOTER_GAP, cy + 8.0),
        );
        if text_rect.width() > 24.0 {
            let mut text_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            // 动作文本用 text2（较键位图例的 text3 略强调一级）
            text_ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .size(theme::FOOTER_FONT)
                        .color(p.text2),
                )
                .truncate(),
            );
        }
    }

    // 右：完整键位图例，全部手绘锚定 cy（Enter 执行 / Esc 返回·隐藏）
    paint_keys_at(ui, app.view.lang_effective, egui::pos2(split_x, cy), &p);
    // 嵌套页：ext_id 徽标贴右缘垂直居中（draw_ext_chip 恰好填满其子区）
    if ext_chip_w > 0.0 {
        let chip_rect = egui::Rect::from_min_size(
            egui::pos2(row.right() - ext_chip_w, cy - 8.0),
            egui::vec2(ext_chip_w, 16.0),
        );
        let mut chip_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(chip_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        draw_ext_chip(&mut chip_ui, &app.view.stack.current().ext_id, &p);
    }
    clicked
}

/// 设置页页脚：左说明文案 + 右 Esc 返回键位（不渲染齿轮）。
fn draw_settings_footer(app: &PanelUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) -> bool {
    // §08 设计稿 D15（line 595、line 971、line 1449）：设置页**不渲染齿轮**，
    // 左 = "修改主题立即生效并持久化" 说明文案，右 = "Esc 返回" 键位。
    // 此分支早返回 false（设置页无齿轮点击）。
    //
    // 对齐策略（真机 2026-09-04 修复"底栏不在一条线上"）：egui 自动垂直居中
    // （`Align::Center`）把每个控件居中于**剩余**空间，混合高度内容（24px 齿轮 /
    // 16px 键帽 / 文本）会逐项漂移。因此本函数所有元素改为**手动锚定行中心线
    // `cy`**：键帽/文本用 `paint_keycap` / `painter.text` 显式定位，齿轮用
    // 24×24 精确 max_rect 子区（恰好填满，无漂移），动作文本用 16px 高子区
    // （首控件居中无漂移）。
    let total_w = ui.available_width();
    let (row, _) =
        ui.allocate_exact_size(egui::vec2(total_w, theme::KEYCAP_H), egui::Sense::hover());
    let cy = row.center().y;
    // 左：说明文案（与齿轮同 x 起点——Panel 内边距已含 16px，不再额外缩进）
    ui.painter().text(
        egui::pos2(row.min.x, cy),
        egui::Align2::LEFT_CENTER,
        crate::text::t(app.view.lang_effective, "footer.settings_hint"),
        egui::FontId::proportional(theme::FOOTER_FONT),
        p.text3,
    );
    // 右：`返回 [Esc]`——v4.10 D35 组内顺序 = 说明在前、键帽在后；
    // Esc 键帽贴右缘，「返回」右对齐其左 KEYCAP_DESC_GAP 处。
    let esc_w = keycap_width(ui, "Esc");
    let esc_left = row.right() - esc_w;
    let krect = egui::Rect::from_min_size(
        egui::pos2(esc_left, cy - theme::KEYCAP_H / 2.0),
        egui::vec2(esc_w, theme::KEYCAP_H),
    );
    paint_keycap(ui, krect, "Esc", p);
    ui.painter().text(
        egui::pos2(esc_left - theme::KEYCAP_DESC_GAP, cy),
        egui::Align2::RIGHT_CENTER,
        crate::text::t(app.view.lang_effective, "footer.back"),
        egui::FontId::proportional(theme::FOOTER_FONT),
        p.text2,
    );
    false
}

/// 当前页的列表渲染（Loading / 空态 / 按 `section` 分组）。
///
/// 选中项通过 `scroll_to_me(None)` 滚入可视区（仅键盘选中时跟随，`scroll_follow`；
/// 鼠标选中不滚动，避免内容在静止指针下位移造成错位）；鼠标 hover 高亮、单击执行
/// （与 `Enter` 等价）。回写规则（修复鼠标/键盘选择互相干扰）：
/// - `clicked`：选中并直接执行，不受 hover 冲突规则影响；
/// - `hovered`：**仅当鼠标指针本帧真正移动过**（`hover_pos` 与上帧不同）且悬停行
///   与基准不同才接管选中——静止不动的鼠标不抢占键盘（Tab/↓/↑）选中，修复
///   「一直按 ↑ 滚到顶部时，内容从静止鼠标下方滑过把选中抢回鼠标所在行」。
pub(crate) fn draw_list(app: &mut PanelUi<'_>, ui: &mut egui::Ui) {
    let frame = prepare_list_frame(app, ui);
    let p = frame.p;
    let metrics = frame.metrics;
    let row_fills = frame.row_fills;
    let current_hover_pos = frame.current_hover_pos;
    let is_loading = frame.is_loading;
    let empty = frame.empty;
    let selected = frame.selected;
    let query_empty = frame.query_empty;
    let scroll_to_top = frame.scroll_to_top;
    // F8：可见项**借用表**（不 clone 项数据，消除每帧深拷贝）；借用存活至
    // ScrollArea 闭包结束（NLL），期间禁止 `&mut self`（写回全部后置）。
    // 置于骨架/空态分支前——`items.is_empty()` 空态判定即消费它。
    let items: Vec<(usize, &PanelItem)> = app.view.stack.current().list.filtered().collect();
    let items_empty = items.is_empty();

    if draw_list_placeholder(
        app,
        ui,
        &p,
        metrics,
        is_loading,
        empty.as_deref(),
        query_empty,
        items_empty,
    ) {
        return;
    }

    // 按 section 分组（借用形式：section 借自项的 String，项借用 items）
    //
    // 例外——有查询时**不分组**（2026-12-07）：内联文件行与命令行同榜排序，
    // 按 section 收拢会把同 section 的行重新聚到一起，混排随即失效；而「文件
    // 行没到时有标题、到了标题又消失」也会让列表跳一下。故非空查询一律扁平
    // 渲染：一份按相关性排好的结果，行右侧类别徽标（应用/命令/网页/文件…）
    // 承担来源标识；分组标题只留给空查询的首屏启动器。
    let flat = !query_empty;
    let groups = build_list_groups(&items, flat);

    // M5 批次 2：ScrollArea 闭包外预解析图标（F8：只读解析 + 缓存写收集
    // 后置——`&self` 只读与 items 不可变借用共存；`ingest_icon_writes` 在
    // 闭包结束、借用结束后统一落盘）
    let (icon_views, icon_writes) =
        crate::ui::icons::resolve_icons_readonly(app.view, ui.ctx(), &items);

    let single_click = app.draft.settings.single_click_activation;
    let scroll_follow = app.window.scroll_follow;
    // 2026-12-03 真机反馈：用户主动唤起复位后，本次实际绘制直接把
    // ScrollArea 偏移置 0（`vertical_scroll_offset` 在 begin 即生效，本帧
    // 内容按顶部布局），否则会从上次底部偏移经 `scroll_to_me` **带动画**
    // 滚回顶部（「滚到底部关闭再打开，从下面滚到上面」）。取走旗标：只对
    // 复位后的首次绘制生效；加载/空态在上面已提前返回，不消费、留待下帧。
    let reset_scroll_instant = std::mem::take(&mut app.window.scroll_reset_instant);
    // v4.17a：鼠标自唤起后**尚未活动过**时抑制 hover 视觉。指针可能恰好停
    // 在结果行上（唤起前的残留位置），此时画 hover 会让用户以为"那行被选中了"，
    // 而实际选中是第一项（键盘流）。一旦鼠标真正动过即恢复常驻 hover。
    // A-6/A-05：模态/捕获期间背景 ui 已 disable，行 hover 一并关闭。
    // 2026-12-11 真机反馈：键盘 ↓ 移走后，静止指针所在行仍画 hover 填充，
    // 与选中行一起形成「两行都选中」的错觉——键盘主导期间一并关掉 hover
    // 视觉（含行 tooltip），指针一真实移动就交还鼠标。
    app.window.keyboard_leading = keyboard_leads(
        app.window.keyboard_leading,
        pointer_active_now(ui, app.window.last_pointer_pos),
        any_key_pressed(ui),
    );
    let hover_visual = ui.is_enabled()
        && !app.window.keyboard_leading
        && app
            .window
            .mouse_hide
            .as_ref()
            .is_none_or(|s| s.pointer_engaged());
    let outcome = draw_list_scroll(
        ui,
        DrawListScrollArgs {
            groups: &groups,
            list: &app.view.stack.current().list,
            icon_views: &icon_views,
            selected,
            hover_visual,
            row_fills,
            metrics,
            keyboard_nav_visible: app.window.keyboard_nav_visible,
            flat,
            single_click,
            scroll_follow,
            scroll_to_top,
            reset_scroll_instant,
        },
    );
    if scroll_to_top {
        app.view.stack.current_mut().take_scroll_to_top();
    }
    app.overlay.ctx_row_rects = outcome.row_rects;
    // F8：图标缓存写落盘（items 借用已随 ScrollArea 闭包结束，`&mut self` 合法）
    crate::ui::icons::ingest_icon_writes(app.view, icon_writes);

    write_back_list_selection(
        app,
        ui,
        current_hover_pos,
        outcome.select_only,
        outcome.clicked,
        outcome.hovered,
    );
    apply_list_context_menu_triggers(app, ui, outcome.right_clicked, outcome.selected_rect);
}

struct ListFrameState {
    p: theme::Palette,
    metrics: theme::ListMetrics,
    row_fills: theme::RowFills,
    current_hover_pos: Option<egui::Pos2>,
    is_loading: bool,
    empty: Option<String>,
    selected: Option<usize>,
    query_empty: bool,
    scroll_to_top: bool,
}

fn prepare_list_frame(app: &mut PanelUi<'_>, ui: &mut egui::Ui) -> ListFrameState {
    // M5 批次 3：本帧主题色板（组件色统一经 Palette，不写裸色值）
    let p = theme::Palette::of(ui.visuals().dark_mode);
    // F2：列表密度档 → 行几何/排印指标（行高/字号/图标格一档联动）
    let metrics = theme::ListMetrics::of(app.draft.settings.density);
    // F7（2026-10-10）：PgUp/PgDn 页步长 = 本帧可视行数（面板可用高 /
    // 行高实测，三档密度 metrics.row_h——**不能用常量 ROW_H**，见 D8 契约）。
    // 用面板可用高近似 ScrollArea 可视高（页脚/边距占比小，翻页步长允许
    // 粗粒度）；下限钳制在 set_page_step 内。须在下方 `self.view.stack.current()`
    // 不可变借用前完成回写。
    let page_rows = (ui.available_height() / metrics.row_h.max(1.0)) as usize;
    app.view.stack.current_mut().list.set_page_step(page_rows);
    // P2 v5：行填充材质适配（hover 分档 + selected 玻璃化治扫动闪烁，
    // 见 `theme::row_fills`——循环外一次解析，行内直用）。
    let row_fills = theme::row_fills(
        ui.visuals().dark_mode,
        app.draft.settings.backdrop,
        app.window.backdrop_active,
    );
    // 本帧鼠标指针屏幕坐标（用于区分「鼠标真的动了」vs「内容在静止鼠标下滚动」）。
    let current_hover_pos = ui.input(|i| i.pointer.hover_pos());

    // 先把需要的状态拷贝出来（释放对 `self` 的不可变借用），
    // 以便循环结束后可写回 hover/click 结果，避免借用冲突。
    let (is_loading, empty, selected, query_empty) = {
        let page = app.view.stack.current();
        (
            // 首拉 Loading（`open_page` 置位）或**延迟骨架到期**——快速补拉
            // （Everything 温热 ~50ms）在延迟窗口内落地则全程无骨架闪烁；
            // 慢补拉到期才显示骨架（真机 2026-09-14：输入后删一个字「页面闪一下」）。
            page.is_loading || page.skeleton_due(std::time::Instant::now()),
            page.empty.clone(),
            page.list.selected_index(),
            page.list.query().is_empty(),
        )
    };
    let scroll_to_top = app.view.stack.current().scroll_to_top;
    // 延迟骨架未到期 → 预约到点重绘（无输入事件时也能按时切骨架）。
    if let Some(deadline) = app.view.stack.current().skeleton_after {
        let now = std::time::Instant::now();
        if now < deadline {
            ui.ctx().request_repaint_after(deadline - now);
        }
    }
    ListFrameState {
        p,
        metrics,
        row_fills,
        current_hover_pos,
        is_loading,
        empty,
        selected,
        query_empty,
        scroll_to_top,
    }
}

/// 绘制列表占位态（Loading 骨架 / 各类空态）；返回 `true` 表示本帧已结束。
#[allow(clippy::too_many_arguments)]
fn draw_list_placeholder(
    app: &PanelUi<'_>,
    ui: &mut egui::Ui,
    p: &theme::Palette,
    metrics: theme::ListMetrics,
    is_loading: bool,
    empty: Option<&str>,
    query_empty: bool,
    items_empty: bool,
) -> bool {
    if is_loading {
        // C 组批次 C2（§07.2）：Spinner + 3 条骨架行替换纯文本；
        // 动画驱动：egui 按需重绘，加载期间 ~30fps 轮询重绘。
        let dark = ui.visuals().dark_mode;
        // A-07：同首屏骨架——系统减少动画时静态展示。
        let animations = animations_enabled(app);
        let time = if animations { ui.ctx().time() } else { 0.0 };
        draw_loading_state(ui, app.view.lang_effective, p, dark, time, metrics);
        if animations {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        return true;
    }
    if let Some(empty) = empty {
        draw_empty_state(ui, p, empty, None);
        return true;
    }
    if items_empty {
        if query_empty {
            // 设计稿 02 屏纯空态：图标 + 标题 + 描述
            draw_empty_state(
                ui,
                p,
                app.tr("empty.no_commands"),
                Some(app.tr("empty.no_commands_hint")),
            );
        } else {
            draw_empty_state(
                ui,
                p,
                app.tr("empty.no_match"),
                Some(app.tr("empty.no_match_hint")),
            );
        }
        return true;
    }
    false
}

/// 回写列表的鼠标选择结果（单击/双击/悬停接管）。
fn write_back_list_selection(
    app: &mut PanelUi<'_>,
    ui: &mut egui::Ui,
    current_hover_pos: Option<egui::Pos2>,
    select_only: Option<usize>,
    clicked: Option<usize>,
    hovered: Option<usize>,
) {
    // 回写鼠标结果：
    // - clicked：选中并直接执行（与 Enter 等价），不受 hover 冲突规则影响；
    // - hovered：**仅当鼠标指针本帧真正移动过**（`current_hover_pos` ≠ 上一帧），
    //   且悬停行与基准不同，才接管选中——静止的鼠标不抢占键盘（Tab/↓/↑）选中，
    //   修复「一直按 ↑ 滚到顶部时，内容从静止鼠标下滚过把选中抢回鼠标所在行」。
    // v4.17a：`None` 基准 = 面板刚唤起（或指针刚回到窗口内），本帧**只采样**
    // 不判活动。否则"唤起面板"这一动作本身会被当成鼠标移动，让 hover 行
    // 抢走第一项选中（用户反馈：鼠标在面板中时默认选中了鼠标所在项）。
    let pointer_moved = match (app.window.last_pointer_pos, current_hover_pos) {
        (None, _) => false,
        (Some(prev), Some(cur)) => prev != cur,
        (Some(_), None) => false,
    };
    let last_hovered = app.window.last_hovered_index;
    if let Some(idx) = select_only {
        // T7：单击仅选中（不执行）；hover 基准同步，避免下一帧被鼠标抢回
        app.view.stack.current_mut().list.set_selected(idx);
        app.window.last_hovered_index = Some(idx);
        app.window.scroll_follow = false;
        app.window.keyboard_nav_visible = false; // A-4：指针驱动 → 收焦点环
        ui.ctx().request_repaint();
    }
    if let Some(idx) = clicked {
        app.view.stack.current_mut().list.set_selected(idx);
        app.confirm_selected(ui.ctx());
        app.window.last_hovered_index = clicked; // 点击位置即新的 hover 基准
        app.window.scroll_follow = false; // 鼠标驱动选中：不滚动跟随
        app.window.keyboard_nav_visible = false; // A-4：指针驱动 → 收焦点环
    } else if pointer_moved && hovered != last_hovered {
        if let Some(idx) = hovered {
            if app.view.stack.current_mut().list.set_selected(idx) {
                app.window.keyboard_nav_visible = false; // A-4：指针驱动 → 收焦点环
                                                         // 选中确实变化：滚随关闭 + **强制下一帧重绘**。
                                                         // egui 按需重绘——选中在帧末回写、高亮下一帧才绘制，
                                                         // 鼠标停下后没有新输入事件就不会再有下一帧，
                                                         // 高亮会「卡」在旧行直到再动鼠标。
                app.window.scroll_follow = false;
                ui.ctx().request_repaint();
            }
        }
        app.window.last_hovered_index = hovered;
    }
    // 更新指针坐标基准（无论是否移动都记录，供下一帧比较）。
    app.window.last_pointer_pos = current_hover_pos;
}

/// 右键行 / `Shift+F10` 触发上下文菜单。
fn apply_list_context_menu_triggers(
    app: &mut PanelUi<'_>,
    ui: &mut egui::Ui,
    right_clicked: Option<(usize, egui::Pos2)>,
    selected_rect: Option<egui::Rect>,
) {
    // ── v4.4 右键菜单触发（D19）───────────────────────────────
    // 右键行：置选中（与键盘选中视觉一致）+ 打开菜单（锚点 = 右键点 + 2,2）。
    if let Some((idx, pos)) = right_clicked {
        if let Some(item) = filtered_item_clone(app, idx) {
            app.view.stack.current_mut().list.set_selected(idx);
            app.window.last_hovered_index = Some(idx);
            app.window.scroll_follow = false;
            app.window.keyboard_nav_visible = false; // A-4：指针驱动 → 收焦点环
            app.open_ctx_menu(
                idx,
                &item,
                pos + egui::vec2(theme::CTX_ANCHOR_OFFSET, theme::CTX_ANCHOR_OFFSET),
            );
            ui.ctx().request_repaint();
        }
    }
    // 键盘触发（Shift+F10）：锚定选中行底边左缘（D20）。
    if app.overlay.want_ctx_menu_for_selected {
        app.overlay.want_ctx_menu_for_selected = false;
        let selected_now = app.view.stack.current().list.selected_index();
        if let (Some(sel), Some(rect)) = (selected_now, selected_rect) {
            if let Some(item) = filtered_item_clone(app, sel) {
                let anchor = egui::pos2(rect.left(), rect.bottom());
                app.open_ctx_menu(sel, &item, anchor);
                ui.ctx().request_repaint();
            }
        }
    }
}

/// F8：按 index 重查可见项并 clone（仅在真实右键 / Shift+F10 时发生）。
fn filtered_item_clone(app: &PanelUi<'_>, idx: usize) -> Option<PanelItem> {
    app.view
        .stack
        .current()
        .list
        .filtered()
        .find(|(i, _)| *i == idx)
        .map(|(_, it)| it.clone())
}

/// 按 section 分组；非空查询一律扁平渲染（见 `draw_list` 中的说明）。
fn build_list_groups<'a>(
    items: &[(usize, &'a PanelItem)],
    flat: bool,
) -> Vec<(&'a str, Vec<(usize, &'a PanelItem)>)> {
    if flat {
        return vec![("", items.to_vec())];
    }
    let mut groups: Vec<(&str, Vec<(usize, &PanelItem)>)> = Vec::new();
    for (idx, item) in items {
        match groups.iter_mut().find(|(s, _)| *s == item.section.as_str()) {
            Some((_, list)) => list.push((*idx, *item)),
            None => groups.push((item.section.as_str(), vec![(*idx, *item)])),
        }
    }
    groups
}

struct DrawListScrollArgs<'a> {
    groups: &'a [(&'a str, Vec<(usize, &'a PanelItem)>)],
    list: &'a crate::state::PanelState,
    icon_views: &'a std::collections::HashMap<usize, crate::ui::icons::IconView>,
    selected: Option<usize>,
    hover_visual: bool,
    row_fills: theme::RowFills,
    metrics: theme::ListMetrics,
    keyboard_nav_visible: bool,
    flat: bool,
    single_click: bool,
    scroll_follow: bool,
    scroll_to_top: bool,
    reset_scroll_instant: bool,
}

#[derive(Default)]
struct DrawListScrollOutcome {
    hovered: Option<usize>,
    clicked: Option<usize>,
    // T7（2026-09-20）：单击激活关闭时，单击只选中（不激活）——收集后单独回写。
    select_only: Option<usize>,
    // v4.4（D19）：右键行 → 打开菜单（锚点 = 右键点）；选中行矩形仅在
    // 键盘触发（Shift+F10）时用于锚定行底边左缘（D20）。
    right_clicked: Option<(usize, egui::Pos2)>,
    selected_rect: Option<egui::Rect>,
    // 本帧行矩形存档（菜单开着时右键另一行的命中依据，见 `reopen_ctx_menu_at`）。
    row_rects: Vec<(usize, egui::Rect)>,
}

/// 绘制滚动区内的分组与行，收集本帧鼠标交互结果（不触碰 `&mut PanelUi<'_>`）。
fn draw_list_scroll(ui: &mut egui::Ui, args: DrawListScrollArgs<'_>) -> DrawListScrollOutcome {
    let p = theme::Palette::of(ui.visuals().dark_mode);
    let DrawListScrollArgs {
        groups,
        list,
        icon_views,
        selected,
        hover_visual,
        row_fills,
        metrics,
        keyboard_nav_visible,
        flat,
        single_click,
        scroll_follow,
        scroll_to_top,
        reset_scroll_instant,
    } = args;
    let mut outcome = DrawListScrollOutcome::default();
    let mut scroll_area = egui::ScrollArea::vertical();
    if reset_scroll_instant {
        scroll_area = scroll_area.vertical_scroll_offset(0.0);
    }
    scroll_area.show(ui, |ui| {
        if scroll_to_top {
            let content_top = ui.min_rect().min;
            ui.scroll_to_rect(
                egui::Rect::from_min_size(content_top, egui::Vec2::ZERO),
                Some(egui::Align::TOP),
            );
        }
        // `.results` 容器：padding 6px 6px 8px（CSS 简写 = 上 6 / 左右 6 /
        // 下 8；行相对搜索栏再内收 6px、列表底部留 8px。egui Frame
        // inner_margin 承担——与顶行 padding-bottom 4 合计 10px，同设计稿）。
        egui::Frame::default()
            .inner_margin(egui::Margin {
                left: 6,
                right: 6,
                top: 6,
                bottom: 8,
            })
            .show(ui, |ui| {
                for (section, group_items) in groups {
                    if !section.is_empty() {
                        // 分组标题（CSS `.section-label` v4/D14：caption1Strong
                        // 12/16·600、text-3、上方留白 12、下方 4；组间留白无分隔线）。
                        // B1：600 字重经 semibold 字体族真实呈现（原 .strong() 只变色）。
                        ui.add_space(12.0);
                        crate::ui::widgets::draw_list_group_header(ui, section, &p);
                        ui.add_space(4.0);
                    } else {
                        ui.add_space(4.0);
                    }
                    for (idx, item) in group_items {
                        let resp = draw_item_row(
                            ui,
                            item,
                            Some(*idx) == selected,
                            icon_views.get(idx),
                            hover_visual,
                            row_fills,
                            metrics,
                            // N6：Root 列表的标题命中下标（空查询/嵌套页/fallback
                            // 恒空切片；嵌套页本就走 passthrough 无本地模糊）。
                            list.title_highlight(*idx),
                            // A-4：键盘导航可见性（选中行焦点环；不抢搜索框焦点）。
                            keyboard_nav_visible,
                            // U1：分组态（空查询）不画与组标题重复的类别徽标；
                            // 扁平（非空查询）照旧回落到类别标签。
                            flat,
                        );
                        outcome.row_rects.push((*idx, resp.rect));
                        if Some(*idx) == selected {
                            if scroll_follow && !scroll_to_top {
                                // 选中项滚入可视区（仅键盘选中时跟随；鼠标选中不滚动，
                                // 避免内容在静止指针下移动造成高亮与光标错位）
                                resp.scroll_to_me(None);
                            }
                            // v4.4：记录选中行矩形（Shift+F10 菜单锚定用）
                            outcome.selected_rect = Some(resp.rect);
                        }
                        if resp.hovered() {
                            outcome.hovered = Some(*idx);
                        }
                        if resp.clicked() {
                            // T7（2026-09-20）：单击激活开关——开（默认）= 单击即
                            // 执行（既有行为）；关 = 单击仅选中、双击才执行。
                            if single_click {
                                outcome.clicked = Some(*idx);
                            } else {
                                outcome.select_only = Some(*idx);
                            }
                        }
                        if !single_click && resp.double_clicked() {
                            outcome.clicked = Some(*idx);
                        }
                        if resp.secondary_clicked() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                outcome.right_clicked = Some((*idx, pos));
                            }
                        }
                    }
                }
            });
    });
    outcome
}

/// 键盘主导判定（纯函数，可单测）：指针本帧**有活动**（移动/按下/滚轮）→ 交还
/// 鼠标（`false`）；否则本帧**有按键按下** → 键盘主导（`true`）；两者都没有 →
/// 保持上一帧状态。
///
/// 为什么不「一有按键就永远关掉 hover」、也不「只看键盘是否改过选中」：前者会
/// 让鼠标悬停失效，后者漏掉「输入过滤词导致选中复位」这类键盘行为。用「指针
/// 活动」作为唯一交还条件，与既有的「静止鼠标不抢占键盘选中」同一口径
/// （本模块 `pointer_moved` 回写逻辑、`platform::MouseHideScope` 的活动定义）。
fn keyboard_leads(prev: bool, pointer_active: bool, key_pressed: bool) -> bool {
    if pointer_active {
        false
    } else if key_pressed {
        true
    } else {
        prev
    }
}

/// 本帧指针是否有**用户活动**：窗口内真实移动、按下、滚轮。
///
/// 只算移动会漏掉「滚轮滚动/单击」这类明确的鼠标交互——那时也不该再压着键盘
/// 主导态。口径与 `platform::MouseHideScope::apply` 的 `pointer_activity` 一致；
/// 首次采样（`None`）与指针离开窗口都不算活动（`last_pointer_pos` 的既有语义）。
///
/// 事件一律读 `i.raw.events` 而不是 `i.events`：后者会被 `consume_key` /
/// TextEdit **删除**已处理的事件（egui 的输入消费机制），列表绘制跑到此时
/// 已经看不到 ↓ 与文字键——2026-12-11 用例 `keyboard_input_suppresses_hover_…`
/// 就是靠这一点抓出「按键根本不算数」的。
fn pointer_active_now(ui: &egui::Ui, last: Option<egui::Pos2>) -> bool {
    ui.input(|i| {
        let moved = match (last, i.pointer.hover_pos()) {
            (Some(prev), Some(cur)) => prev != cur,
            _ => false,
        };
        moved
            || i.pointer.any_pressed()
            || i.raw
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::MouseWheel { .. }))
    })
}

/// 本帧是否有键盘输入（键按下含按住重复，或输入法/键盘提交了文字）。
///
/// 同样读 `i.raw.events`：键盘事件在页面键位处理 / 搜索框里被消费后，
/// `i.events` 已被清掉（见 [`pointer_active_now`] 的说明）。
/// 除 `Key` 之外也算 `Text`：中文走输入法时先出的就是 `Text`（打拼音时没有
/// 对应的 `Key` 事件），漏了它会让「打字过滤」这条最常见的键盘路径不生效。
fn any_key_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        i.raw.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
            )
        })
    })
}

/// 消费本帧落在搜索框上的 AccessKit `SetValue` 请求（整段替换语义）。
///
/// 缘起（2026-12-15 真机/AX 实测）：egui 0.36 的 `TextEdit` 只把文本与光标写进
/// accesskit 树（`TextInput` 角色 + 运行段），**不处理 `Action::SetValue`**；而
/// Windows 的 UIA 适配层对 `TextInput` 一律暴露 ValuePattern —— 于是朗读器、
/// `InvokePattern`/`SetValue` 类自动化工具调用时请求打进来无人消费，输入框对外
/// 表现为「只读」（值不变、无任何反馈）。这里在控件侧补一层接收：读到就整段
/// 替换（语义等同全选后键入），返回文本是否真的变化。
///
/// `Slider` / `DragValue` 在 egui 内部自带同类处理（见 `widgets/drag_value.rs`），
/// 文本控件没有，故由宿主补。
pub(crate) fn apply_accesskit_set_value(
    ctx: &egui::Context,
    id: egui::Id,
    query: &mut String,
) -> bool {
    let requested = ctx.input_mut(|i| {
        let mut value: Option<String> = None;
        i.consume_accesskit_action_requests(id, |req| {
            if req.action != egui::accesskit::Action::SetValue {
                return false;
            }
            if let Some(egui::accesskit::ActionData::Value(v)) = &req.data {
                value = Some(v.to_string());
                return true;
            }
            false
        });
        value
    });
    let Some(value) = requested else {
        return false;
    };
    if value == *query {
        return false;
    }
    query.clear();
    query.push_str(&value);
    true
}

pub(crate) fn draw_searchbar(
    ui: &mut egui::Ui,
    query: &mut String,
    placeholder: &str,
    busy: bool,
    animations: bool,
    glass: bool,
    clear_label: &str,
) -> egui::Response {
    let p = theme::Palette::of(ui.visuals().dark_mode);

    // 1) 在父 Ui 里**先**预留 40px 高的精确矩形（Fluent Input large，D8；这一步
    //    决定了 searchbar 真实占位高度，后面 child Ui 只能在这 40px 里横排，
    //    不会再把父 Ui 撑高）。
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::SEARCHBAR_H),
        egui::Sense::hover(),
    );

    // 2) filled-darker 外观（D17）：无材质时用**不透明** input_fill（C-10：否
    //    则输入框与 panel 同灰、边界消失）；材质生效时才用 alpha=64 的通透底，
    //    让桌面 / 材质透出来。圆角 4、**无边框**——Fluent 三种外观互斥。
    let radius = egui::CornerRadius::same(theme::SEARCHBAR_RADIUS);
    let input_fill_glass = egui::Color32::from_rgba_unmultiplied(
        p.input_fill.r(),
        p.input_fill.g(),
        p.input_fill.b(),
        64,
    );
    ui.painter().rect_filled(
        rect,
        radius,
        if glass {
            input_fill_glass
        } else {
            p.input_fill
        },
    );

    // 3) 在 40px 矩形内开 child Ui：左右各留 12px padding（设计稿 searchbar
    //    padding 0 12px），内容用 left_to_right + Align::Center 垂直居中。
    let content_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top()),
        egui::pos2(rect.right() - 12.0, rect.bottom()),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );

    // 4) glyph 前缀（S-06：20px text-2；方案 v3.2 §9：聚焦或有输入 → accent_stroke，
    //    HC 回退 text2；与输入框间距 = `.searchbar` gap 8px）
    let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
    let focused_now = ui
        .ctx()
        .memory(|m| m.has_focus(egui::Id::new(QUERY_BOX_ID_STR)));
    let glyph_color = if !s.hc && (focused_now || !query.is_empty()) {
        p.accent_stroke
    } else {
        p.text2
    };
    content_ui.label(
        egui::RichText::new(SEARCH_GLYPH.to_string())
            .size(20.0)
            .color(glyph_color),
    );
    content_ui.add_space(8.0);

    // 5) TextEdit：在 child_ui（限定 40px 高度）里扩展宽度撑满，高度由
    //    font(14px, body1) 自定 ~20px，居中显示。补拉在飞时右侧预留 16px
    //    给 spinner；有文字（非 busy）时右侧预留 4px 间隙 + 24px 清除按钮（M3）：
    //    文本不再占满整行（避免与尾部件重叠），末端光标不被按钮盖住。二者互斥。
    let trailing_w = if busy {
        16.0
    } else if !query.is_empty() {
        28.0
    } else {
        0.0
    };
    let resp = content_ui.add(
        egui::TextEdit::singleline(query)
            // N20：稳定 id——page_keys 的 Ctrl+↑/↓ 回填需读光标在行首判定。
            .id(egui::Id::new(QUERY_BOX_ID_STR))
            .frame(egui::Frame::new()) // 空 Frame：无底无边框，外观由外层 Frame 承担
            .hint_text(egui::RichText::new(placeholder).color(p.text4))
            .desired_width(if trailing_w > 0.0 {
                (content_ui.available_width() - trailing_w).max(40.0)
            } else {
                f32::INFINITY
            })
            .font(egui::FontId::proportional(14.0)),
    );
    // A-08：TextEdit 默认只带 hint text，UIA 侧读不到名称——补 label。
    crate::ui::focus::a11y_name(&resp, placeholder);

    // 5.1) UIA `SetValue` 补位（egui 的 TextEdit 不消费该动作，见函数文档）。
    apply_searchbar_set_value(ui, &resp, query);
    draw_searchbar_trailing(ui, rect, &p, query, busy, clear_label, &resp);
    draw_searchbar_ime(ui, &content_ui, &resp, query);
    draw_searchbar_underlines(ui, rect, &p, &resp, animations);
    resp
}

/// UIA `SetValue` 补位：整段替换后保焦点、光标置尾并请求重绘。
fn apply_searchbar_set_value(ui: &egui::Ui, resp: &egui::Response, query: &mut String) {
    if apply_accesskit_set_value(ui.ctx(), resp.id, query) {
        resp.request_focus();
        // 光标置尾（同 R-23 截断处置）——不置的话下一次键入会插到文本开头。
        move_text_cursor_to_end(ui.ctx(), resp.id, query.chars().count());
        ui.ctx().request_repaint();
    }
}

/// 搜索框尾部：补拉 spinner 与清除按钮（二者互斥）。
fn draw_searchbar_trailing(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    p: &theme::Palette,
    query: &mut String,
    busy: bool,
    clear_label: &str,
    resp: &egui::Response,
) {
    // 5.2) 补拉在飞 spinner（搜索框右端，Fluent 进度环语义）：仅在 busy 时
    // 绘制；egui Spinner 自带按需重绘（动画期 ~30fps，空闲不耗帧）。
    if busy {
        let sp_rect = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 12.0 - 16.0, rect.top()),
            egui::pos2(rect.right() - 12.0, rect.bottom()),
        );
        let mut sp_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(sp_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        sp_ui.add(egui::Spinner::new().size(16.0).color(p.accent_stroke));
    }

    // 5.3) 清除按钮（M3）：有文字且不在补拉时出现在右端 24×24 热区（`shrink 2`
    //      让 20 视觉底与搜索框右内边距对齐；与 spinner 互斥）。点击 → 清空并
    //      把焦点还给输入框（光标归零）→ 请求重绘；UIA 名称（悬停 tooltip 同源）
    //      由 draw_icon_button 的 a11y_label 承担。
    if !query.is_empty() && !busy {
        let clear_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 12.0 - 24.0, rect.center().y - 12.0),
            egui::vec2(24.0, 24.0),
        );
        let mut clear_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(clear_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if crate::ui::widgets::draw_icon_button(
            &mut clear_ui,
            p,
            24.0,
            '\u{E711}',
            2.0,
            clear_label,
        ) {
            query.clear();
            resp.request_focus();
            ui.ctx().request_repaint();
        }
    }
}

/// 中文输入法候选框位置修正：聚焦时手动报告 IME 光标区域。
fn draw_searchbar_ime(ui: &egui::Ui, content_ui: &egui::Ui, resp: &egui::Response, query: &str) {
    // 5.5) 中文输入法候选框位置修正：手动报告 IME 光标区域。
    // egui TextEdit 内部也会设置 ime，但实测 Microsoft Pinyin 候选窗会漂到屏幕左上角；
    // 在聚焦时显式覆盖为搜索框响应矩形，强制 winit 更新 set_ime_cursor_area。
    if resp.has_focus() {
        let text_w = text_width(content_ui, query, egui::FontId::proportional(14.0));
        let cursor_x = (resp.rect.min.x + text_w).min(resp.rect.right() - 2.0);
        let cursor_y = resp.rect.center().y;
        let cursor_rect =
            egui::Rect::from_min_size(egui::pos2(cursor_x, cursor_y - 8.0), egui::vec2(1.0, 16.0));
        ui.ctx().output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                purpose: egui::IMEPurpose::Normal,
                rect: resp.rect,
                cursor_rect,
                should_interrupt_composition: false,
            });
        });
    }
}

/// 悬停底边与聚焦下划线（M3 / G-13 / T8）。
fn draw_searchbar_underlines(
    ui: &egui::Ui,
    rect: egui::Rect,
    p: &theme::Palette,
    resp: &egui::Response,
    animations: bool,
) {
    // 6.0) 悬停底边（M3）：未聚焦且可交互时，搜索框底边 1px border_strong，0.10s
    //      淡入淡出（与聚焦下划线同走 animations 口径，关闭动效直出终态）。聚焦时
    //      hovered 目标已为 0，且 2px accent 下划线绘制在其上方，不会叠出双线。
    let hovered = ui.rect_contains_pointer(rect) && ui.is_enabled() && !resp.has_focus();
    let hover_t = if animations {
        ui.ctx()
            .animate_bool_with_time(egui::Id::new("dd-searchbar-hover"), hovered, theme::FASTER)
    } else {
        f32::from(hovered)
    };
    if hover_t > 0.001 {
        let hover_bar = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - 1.0),
            egui::pos2(rect.right(), rect.bottom()),
        );
        ui.painter().rect_filled(
            hover_bar,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: theme::SEARCHBAR_RADIUS,
                se: theme::SEARCHBAR_RADIUS,
            },
            theme::mix(egui::Color32::TRANSPARENT, p.border_strong, hover_t),
        );
    }

    // 6) 聚焦指示（filled-darker）：输入框**底边** 2px accent_stroke，随底部
    //    圆角；G-13：不再做 0→1 的独立胶囊条，仅以 0.05s 透明度过渡（F-07）。
    // T8（2026-09-20）：界面动效开关——关闭时直出终态。
    let underline_target = if resp.has_focus() { 1.0 } else { 0.0 };
    let underline_t = if animations {
        ui.ctx().animate_value_with_time(
            egui::Id::new("dd-searchbar-focus-underline"),
            underline_target,
            theme::ULTRA_FAST,
        )
    } else {
        underline_target
    };
    if underline_t > 0.001 {
        let s = theme::SurfacePalette::of(ui.visuals().dark_mode);
        // 方案 v3.2 §9：聚焦叠 `glow` 外环（暗 18% / 亮 14%）；HC 不绘制。
        if let Some(glow) = s.glow {
            let ring = theme::mix(egui::Color32::TRANSPARENT, glow, underline_t);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(theme::SEARCHBAR_RADIUS.saturating_add(3)),
                egui::Stroke::new(3.0, ring),
                egui::StrokeKind::Outside,
            );
        }
        let a = (underline_t * f32::from(p.accent_stroke.a())).round() as u8;
        let color = egui::Color32::from_rgba_unmultiplied(
            p.accent_stroke.r(),
            p.accent_stroke.g(),
            p.accent_stroke.b(),
            a,
        );
        let bottom_bar = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - 2.0),
            egui::pos2(rect.right(), rect.bottom()),
        );
        if s.hc {
            // HC 回退现行绘制（圆角底条整条实色，逐像素不变）。
            ui.painter().rect_filled(
                bottom_bar,
                egui::CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: theme::SEARCHBAR_RADIUS,
                    se: theme::SEARCHBAR_RADIUS,
                },
                color,
            );
        } else {
            // 方案 v3.2 §9：底线两端 20px 渐隐（中段实色）。
            crate::ui::widgets::paint_hline_fade(ui.painter(), bottom_bar, color, 20.0);
        }
    }
}

#[cfg(test)]
mod tests;
