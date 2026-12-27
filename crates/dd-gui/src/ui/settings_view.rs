//! 设置页视图与设置卡片族（设计稿 08，v4.6 左右布局：左栏分组 + 右侧设置项）。

// O12（2026-10-11）：巨型文件拆分——卡片族按设置栏目拆入子模块（appearance/
// general/search/extensions），热键捕获对话框独立（hotkey_dialog），自绘控件族
// 独立（widgets），本文件保留页面入口（draw_settings + 左栏导航）、共享常量与
// 单测。纪律：搬运单位 = 完整定义块（含文档注释），函数体一字不改；仅将跨
// 子模块项 `pub(super)` 化（编译器指示的最小可见性改动）。

pub(crate) use crate::aggregator::{SourceStatus, SourceSummary};
pub(crate) use crate::app::PaletteApp;
pub(crate) use crate::app::{ExtPool, HotkeyState, SettingsDraft, UiViewState, WindowState};
pub(crate) use crate::theme;
pub(crate) use crate::ui::widgets::draw_back_btn;
pub(crate) use crate::ui::widgets::text_width;
pub(crate) use dd_host::manifest::LoadedExtension;
pub(crate) use dd_host::trust::{Assessment, Decision, ExtOrigin, Trust};
pub(crate) use eframe::egui;
pub(crate) use std::collections::HashMap;

mod appearance;
mod extensions;
mod general;
mod hotkey_dialog;
mod search;
mod widgets;

// 卡片族为子模块自由函数，由本文件显式路径调用；widgets 供兄弟模块
// （states.rs 取 accent_soft、panel.rs 取 draw_ext_chip）与单测取用
pub(crate) use widgets::*;

/// 设置页版本徽标的文字来源。**发版 bump 不应触发金图漂移**：金图职责 =
/// 布局 / 排版回归，版本串属元数据——测试态由 `snapshot_tests` 钉扎为金图
/// 生成时的版本（金图正典 2026-10-31 R9 重生成，当时产品版本 0.2.1）。
fn ui_version() -> &'static str {
    #[cfg(test)]
    if let Some(v) = crate::snapshot_tests::pinned_ui_version() {
        return v;
    }
    env!("CARGO_PKG_VERSION")
}

// 设置页自绘控件排印（X-2：D42 的 28/12 compact 档已被 Fluent 2 整改取代）。
// B-2：控件 32/14（G-01/G-02/T-05），下拉 popup 选项行 32（S-04）；
// pill 作为分段控件保留 12（登记）。
pub(crate) const CONTROL_H: f32 = 32.0; // 下拉框/标准按钮/输入框盒高（Fluent medium）
pub(crate) const CONTROL_FONT_PT: f32 = 14.0; // 控件文字（body1 14/20）
const POPUP_ITEM_H: f32 = 32.0; // 下拉 popup 选项行高（S-04）
/// 设置卡片头图标边长（I-01：16 → 20，与导航/菜单图标同档）。
/// 方案 v3.2 起仅作 HC 回退的纯 glyph 尺寸（常规主题的卡头 glyph 16 在
/// [`CARD_BADGE`] 徽章内）；保留常量供既有单测与 HC 回退共用。
pub(crate) const CARD_ICON: f32 = 20.0;
/// L1 卡头彩色徽章边长（方案 v3.2 §5.2：28×28 圆角 6）。
pub(crate) const CARD_BADGE: f32 = 28.0;
/// 卡内内容行左槽缩进（方案 v3.2 §6.1：徽章 28 + gap 12 = 40）。
pub(crate) const ROW_INDENT: f32 = CARD_BADGE + 12.0;

/// 设置页左栏栏目（设计稿 08 v4.6，D27）：**纯视图状态**——不落盘、不改协议；
/// 每次进入设置页经 `open_settings` 重置到首栏「外观」（B5）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsCategory {
    /// 外观：主题三选。
    #[default]
    Appearance,
    /// 常规：打开面板时显示 + 热键/自启占位。
    General,
    /// 搜索：搜索引擎配置。
    Search,
    /// 扩展：扩展管理占位（后续扩展配置的预留归组位）。
    Extensions,
}

/// 设置页绘制层显式状态视图：替代 `&mut SettingsUi<'_>`，不直接持有应用整体。
///
/// 1-C 第 1 步：绘制函数只拿到本页需要的子状态引用；需要跨子状态/宿主副作用
/// 的写入统一收集到 [`SettingsAction`]，由 `PaletteApp::apply_settings_actions`
/// 在绘制返回后按序执行（保持原调用顺序与状态语义）。
pub(crate) struct SettingsUi<'a> {
    pub(crate) draft: &'a mut SettingsDraft,
    pub(crate) view: &'a mut UiViewState,
    pub(crate) window: &'a mut WindowState,
    pub(crate) hotkeys: &'a mut HotkeyState,
    pub(crate) pool: &'a mut ExtPool,
    pub(crate) actions: Vec<SettingsAction>,
}

/// 设置页交互动作（绘制层 → app 层）。
#[derive(Debug)]
pub(crate) enum SettingsAction {
    GoBack,
    SetExtensionTrust {
        id: String,
        decision: Decision,
    },
    ApplyExtensionEnabled {
        id: String,
        enabled: bool,
    },
    AppsBlocklistAdd,
    AppsBlocklistRemove(String),
    ResetCrash(String),
    RestartAggregation,
    ShowToast {
        message: String,
        duration_ms: Option<u64>,
    },
    ApplyOpenView(bool),
    StartHotkeyCapture,
    ApplyHotkeyDefault,
    ApplyAutostart(bool),
    ApplyLang(crate::settings::Lang),
    ApplyWarmCapacity(u8),
    SaveSettingsWithFeedback,
    SyncCommandHotkeySlots,
    StartCommandHotkeyCapture,
    StartUpdateCheck,
    StartUpdateDownload,
    ResetUsageData,
    ExportSettingsBackup,
    ImportSettingsBackup,
    RestoreFromBackupRing,
    DeleteCustomCommand(String),
    OpenLogsDir,
    ExportDiagnostic,
    ApplyThemePref(crate::settings::ThemePref),
    ApplyBackdrop(crate::settings::Backdrop),
    ApplyMaterialOpacity(u8),
    ApplyColorization(crate::settings::ColorizationMode),
    ApplyCustomTintColor([u8; 3]),
    ApplyCustomTintIntensity(u8),
    ApplyCornerPref(crate::settings::CornerPref),
    ApplyBorderMode(crate::settings::BorderMode),
    ApplyBackgroundPath(Option<String>),
    ApplyBackgroundFit(crate::settings::BgImageFit),
    ApplyBackgroundOpacity(u8),
    ApplyBackgroundTint(u8),
    ApplyResetAppearance,
    EndHotkeyCapture,
    ApplyCommandSlot {
        mods: u32,
        vk: u32,
    },
    ApplyCapturedHotkey {
        mods: u32,
        vk: u32,
    },
    ApplySearchApps(bool),
    ApplySearchSteamGames(bool),
    ApplyInlineFileSearch(bool),
    ApplyFileSearchUseEverything(bool),
    ApplyIndexScope {
        scope: crate::settings::IndexScope,
        roots: Vec<String>,
    },
    ClearQueryHistory,
    ApplyEscBehavior(crate::settings::EscBehavior),
    ApplyBackspaceGoBack(bool),
    ApplySingleClickActivation(bool),
    ApplyUiAnimations(bool),
    ApplySearchEngines,
}

impl SettingsUi<'_> {
    pub(crate) fn tr(&self, key: &'static str) -> &'static str {
        crate::text::t(self.view.lang_effective, key)
    }

    pub(crate) fn apps_blocklist_fragments(&self) -> Vec<String> {
        crate::app::keys::blocklist_fragments_of(self.draft)
    }

    /// 设置页切换栏目：状态就地更新（内容区同帧读到新栏目）；切入「扩展」栏
    /// 时刷新信任判定（仅依赖 `pool`，同样就地完成）。
    pub(crate) fn set_settings_category(&mut self, cat: SettingsCategory) {
        if self.draft.settings_category == cat {
            return;
        }
        self.draft.settings_category = cat;
        if cat == SettingsCategory::Extensions {
            crate::app::keys::refresh_extension_trust_in_pool(self.pool);
        }
    }

    pub(crate) fn go_back_focused(&mut self) {
        self.actions.push(SettingsAction::GoBack);
    }

    pub(crate) fn apply_extension_enabled(&mut self, id: &str, enabled: bool) {
        self.actions.push(SettingsAction::ApplyExtensionEnabled {
            id: id.to_string(),
            enabled,
        });
    }

    pub(crate) fn apps_blocklist_remove(&mut self, frag: &str) {
        self.actions
            .push(SettingsAction::AppsBlocklistRemove(frag.to_string()));
    }

    pub(crate) fn apps_blocklist_add(&mut self) {
        self.actions.push(SettingsAction::AppsBlocklistAdd);
    }

    pub(crate) fn set_extension_trust(&mut self, id: &str, decision: Decision) {
        self.actions.push(SettingsAction::SetExtensionTrust {
            id: id.to_string(),
            decision,
        });
    }

    pub(crate) fn reset_crash(&mut self, id: &str) {
        self.actions
            .push(SettingsAction::ResetCrash(id.to_string()));
    }

    pub(crate) fn restart_aggregation(&mut self) {
        self.actions.push(SettingsAction::RestartAggregation);
    }

    pub(crate) fn show_toast(&mut self, message: impl Into<String>, duration_ms: Option<u64>) {
        self.actions.push(SettingsAction::ShowToast {
            message: message.into(),
            duration_ms,
        });
    }

    pub(crate) fn apply_open_view(&mut self, _ctx: &egui::Context, show_all: bool) {
        self.actions.push(SettingsAction::ApplyOpenView(show_all));
    }

    pub(crate) fn start_hotkey_capture(&mut self) {
        self.actions.push(SettingsAction::StartHotkeyCapture);
    }

    pub(crate) fn start_command_hotkey_capture(&mut self) {
        self.actions.push(SettingsAction::StartCommandHotkeyCapture);
    }

    pub(crate) fn apply_hotkey_default(&mut self) {
        self.actions.push(SettingsAction::ApplyHotkeyDefault);
    }

    pub(crate) fn apply_autostart(&mut self, on: bool) {
        self.actions.push(SettingsAction::ApplyAutostart(on));
    }

    pub(crate) fn apply_lang(&mut self, lang: crate::settings::Lang) {
        self.actions.push(SettingsAction::ApplyLang(lang));
    }

    pub(crate) fn apply_warm_capacity(&mut self, cap: u8) {
        self.actions.push(SettingsAction::ApplyWarmCapacity(cap));
    }

    pub(crate) fn save_settings_with_feedback(&mut self) {
        self.actions.push(SettingsAction::SaveSettingsWithFeedback);
    }

    pub(crate) fn sync_command_hotkey_slots(&mut self) {
        self.actions.push(SettingsAction::SyncCommandHotkeySlots);
    }

    pub(crate) fn start_update_check(&mut self) {
        self.actions.push(SettingsAction::StartUpdateCheck);
    }

    pub(crate) fn start_update_download(&mut self) {
        self.actions.push(SettingsAction::StartUpdateDownload);
    }

    pub(crate) fn reset_usage_data(&mut self) {
        self.actions.push(SettingsAction::ResetUsageData);
    }

    pub(crate) fn export_settings_backup(&mut self) {
        self.actions.push(SettingsAction::ExportSettingsBackup);
    }

    pub(crate) fn import_settings_backup(&mut self, _ctx: &egui::Context) {
        self.actions.push(SettingsAction::ImportSettingsBackup);
    }

    pub(crate) fn restore_from_backup_ring(&mut self, _ctx: &egui::Context) {
        self.actions.push(SettingsAction::RestoreFromBackupRing);
    }

    pub(crate) fn delete_custom_command(&mut self, keyword: &str) {
        self.actions
            .push(SettingsAction::DeleteCustomCommand(keyword.to_string()));
    }

    pub(crate) fn open_logs_dir(&mut self, _ctx: &egui::Context) {
        self.actions.push(SettingsAction::OpenLogsDir);
    }

    pub(crate) fn export_diagnostic(&mut self) {
        self.actions.push(SettingsAction::ExportDiagnostic);
    }

    pub(crate) fn apply_theme_pref(
        &mut self,
        _ctx: &egui::Context,
        pref: crate::settings::ThemePref,
    ) {
        self.actions.push(SettingsAction::ApplyThemePref(pref));
    }

    pub(crate) fn apply_backdrop(
        &mut self,
        _ctx: &egui::Context,
        backdrop: crate::settings::Backdrop,
    ) {
        self.actions.push(SettingsAction::ApplyBackdrop(backdrop));
    }

    pub(crate) fn apply_background_path(&mut self, _ctx: &egui::Context, path: Option<String>) {
        self.actions.push(SettingsAction::ApplyBackgroundPath(path));
    }

    pub(crate) fn apply_background_opacity(&mut self, pct: u8) {
        self.actions
            .push(SettingsAction::ApplyBackgroundOpacity(pct));
    }

    pub(crate) fn apply_background_fit(&mut self, fit: crate::settings::BgImageFit) {
        self.actions.push(SettingsAction::ApplyBackgroundFit(fit));
    }

    pub(crate) fn apply_background_tint(&mut self, pct: u8) {
        self.actions.push(SettingsAction::ApplyBackgroundTint(pct));
    }

    pub(crate) fn apply_material_opacity(&mut self, _ctx: &egui::Context, pct: u8) {
        self.actions.push(SettingsAction::ApplyMaterialOpacity(pct));
    }

    pub(crate) fn apply_corner_pref(&mut self, pref: crate::settings::CornerPref) {
        self.actions.push(SettingsAction::ApplyCornerPref(pref));
    }

    pub(crate) fn apply_border_mode(
        &mut self,
        _ctx: &egui::Context,
        mode: crate::settings::BorderMode,
    ) {
        self.actions.push(SettingsAction::ApplyBorderMode(mode));
    }

    pub(crate) fn apply_colorization(
        &mut self,
        _ctx: &egui::Context,
        mode: crate::settings::ColorizationMode,
    ) {
        self.actions.push(SettingsAction::ApplyColorization(mode));
    }

    pub(crate) fn apply_custom_tint_color(&mut self, _ctx: &egui::Context, rgb: [u8; 3]) {
        self.actions.push(SettingsAction::ApplyCustomTintColor(rgb));
    }

    pub(crate) fn apply_custom_tint_intensity(&mut self, _ctx: &egui::Context, pct: u8) {
        self.actions
            .push(SettingsAction::ApplyCustomTintIntensity(pct));
    }

    pub(crate) fn apply_reset_appearance(&mut self, _ctx: &egui::Context) {
        self.actions.push(SettingsAction::ApplyResetAppearance);
    }

    pub(crate) fn end_hotkey_capture(&mut self) {
        self.actions.push(SettingsAction::EndHotkeyCapture);
    }

    pub(crate) fn apply_command_slot(&mut self, mods: u32, vk: u32) {
        self.actions
            .push(SettingsAction::ApplyCommandSlot { mods, vk });
    }

    pub(crate) fn apply_captured_hotkey(&mut self, mods: u32, vk: u32) {
        self.actions
            .push(SettingsAction::ApplyCapturedHotkey { mods, vk });
    }

    pub(crate) fn apply_search_apps(&mut self, _ctx: &egui::Context, on: bool) {
        self.actions.push(SettingsAction::ApplySearchApps(on));
    }

    pub(crate) fn apply_search_steam_games(&mut self, _ctx: &egui::Context, on: bool) {
        self.actions.push(SettingsAction::ApplySearchSteamGames(on));
    }

    pub(crate) fn apply_inline_file_search(&mut self, _ctx: &egui::Context, on: bool) {
        self.actions.push(SettingsAction::ApplyInlineFileSearch(on));
    }

    pub(crate) fn apply_file_search_use_everything(&mut self, _ctx: &egui::Context, on: bool) {
        self.actions
            .push(SettingsAction::ApplyFileSearchUseEverything(on));
    }

    pub(crate) fn apply_index_scope(
        &mut self,
        _ctx: &egui::Context,
        scope: crate::settings::IndexScope,
        roots: Vec<String>,
    ) {
        self.actions
            .push(SettingsAction::ApplyIndexScope { scope, roots });
    }

    pub(crate) fn clear_query_history(&mut self) {
        self.actions.push(SettingsAction::ClearQueryHistory);
    }

    pub(crate) fn apply_esc_behavior(&mut self, b: crate::settings::EscBehavior) {
        self.actions.push(SettingsAction::ApplyEscBehavior(b));
    }

    pub(crate) fn apply_backspace_go_back(&mut self, on: bool) {
        self.actions.push(SettingsAction::ApplyBackspaceGoBack(on));
    }

    pub(crate) fn apply_single_click_activation(&mut self, on: bool) {
        self.actions
            .push(SettingsAction::ApplySingleClickActivation(on));
    }

    pub(crate) fn apply_ui_animations(&mut self, on: bool) {
        self.actions.push(SettingsAction::ApplyUiAnimations(on));
    }

    pub(crate) fn apply_search_engines(&mut self, _ctx: &egui::Context) {
        self.actions.push(SettingsAction::ApplySearchEngines);
    }
}

/// 左栏栏目表（§08.1 v4.6「栏目与内容映射」）：顺序 = 栏目序（B5 验收），
/// 图标码位与对应卡片图标一致（外观 E790 / 搜索 E721 / 扩展 E74E）。
/// 第三元 = i18n key（v4.13 D38），绘制时经 `text::t` 按生效语言解析。
const NAV_CATS: [(SettingsCategory, char, &str); 4] = [
    (SettingsCategory::Appearance, '\u{E790}', "nav.appearance"),
    (SettingsCategory::General, '\u{E713}', "nav.general"),
    (SettingsCategory::Search, '\u{E721}', "nav.search"),
    (SettingsCategory::Extensions, '\u{E74E}', "nav.extensions"),
];

/// 左栏几何（§08.1 v4.6，B4 像素规格）：宽 168、项高 40、项间距 4。
/// 栏与内容区的横向间隔不再单列常量：由 `SETTINGS_PAD_X`（24）一次承担
/// （S-10 修正：旧 `SPLIT_GAP 8` 与 24 叠加 → 左 32 / 右 36 不对称）。
/// S-08：图标 20 / 图标-文字距 16 / 选中 600 / 指示条 4×20（G-07：项高 40）。
const NAV_W: f32 = 168.0;
pub(crate) const NAV_ITEM_H: f32 = 40.0;
const NAV_GAP: f32 = 4.0;
/// 导航图标边长（S-08：16 → 20）。
pub(crate) const NAV_ICON: f32 = 20.0;
/// 导航图标-文字间距（S-08：12 → 16）。
pub(crate) const NAV_ICON_GAP: f32 = 16.0;
/// 导航选中指示条（S-08：3×16 → 4×20）。
pub(crate) const NAV_BAR_W: f32 = 4.0;
pub(crate) const NAV_BAR_H: f32 = 20.0;

/// 设置页顶栏高度：40px 标题行上下各留 12px；比效果页原 72px 收紧 8px，
/// 避免顶部留白偏多，同时与左栏/内容区的 4px 顶距保持紧凑衔接。
const TOPBAR_H: f32 = 64.0;

/// 设置页导航项的稳定焦点 id（A-5/A-02）：不随语言/文案漂移。
fn nav_id(cat: SettingsCategory) -> egui::Id {
    egui::Id::new(("settings-nav", cat as u8))
}

/// 导航栏焦点循环（A-5/A-02）：`delta` 为 ±1 或 Home/End 的绝对值下标；
/// 越界按四栏循环回绕。纯函数供单测。
fn nav_next_index(cur: usize, delta: i32, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let n_i = n as i32;
    (((cur as i32 + delta) % n_i + n_i) % n_i) as usize
}

/// 设置页（方案 v3.2 效果页）：顶行 64px 三段式（返回 + 标题 + 版本徽标）+
/// `[左栏 168px][间距 24][内容区 flex 1]` 水平两栏。顶栏渐变与 1px 品牌线
/// 满幅贴窗口边缘；左栏贴左缘，内容区右侧留 24px；无底部页脚（Esc 返回与
/// 左上返回键仍可用），内容区独立滚动。
pub(crate) fn draw_settings(app: &mut SettingsUi<'_>, ui: &mut egui::Ui) {
    let p = theme::Palette::of(ui.visuals().dark_mode);
    // 方案 v3.2 §8：顶栏 64px 品牌渐变氛围（`topbar_wash` → `panel`）+ 1px
    // 品牌渐变细线；HC 下 `topbar_wash = None`，不绘制（根页 HC 金图不变）。
    draw_settings_topbar_wash(ui, &p);
    if draw_settings_header(app, ui, &p) {
        app.go_back_focused(); // 返回 + 聚焦回落后页面的搜索框
    }
    ui.add_space(1.0); // 1px 品牌分界线下方

    // ── A-14：只读横幅（更高版本写入的配置 → 保存被拒）──
    // 放在 ScrollArea 之外、顶行下方：四栏常显，滚动内容不带走这条前提。
    if app.draft.settings.read_only {
        draw_readonly_banner(app, ui, &p);
        ui.add_space(8.0);
    }

    // ── 左右分栏（效果页）：[左栏 168][24 内容边距][内容区 flex 1] ──
    // ctx 句柄预克隆：引擎卡片的 |card| 闭包内不能再用外层 `ui`（已被
    // draw_settings_card_frame 的 &mut 借用），改用克隆的 Context 句柄。
    let ctx = ui.ctx().clone();
    let split = ui.available_rect_before_wrap();
    let top = split.min.y + 4.0;
    let nav_rect = egui::Rect::from_min_max(
        egui::pos2(split.min.x, top),
        egui::pos2(split.min.x + NAV_W, split.max.y),
    );
    let content_rect = egui::Rect::from_min_max(
        egui::pos2(split.min.x + NAV_W + theme::SETTINGS_PAD_X, top),
        egui::pos2(split.right() - theme::SETTINGS_PAD_X, split.max.y),
    );
    draw_settings_nav(app, ui, nav_rect, &p);
    draw_settings_content(app, ui, content_rect, &p, &ctx);

    // ── PowerToys 式热键捕获对话框（2026-09-30 seq 确认流配套）：ctx 层
    // Area/Window，滚动内容之后绘制保证置顶；遮罩吞下层交互（模态语义）。
    hotkey_dialog::draw_hotkey_capture_dialog(app, ui.ctx(), &p);
}

/// 设置页顶栏品牌渐变氛围（方案 v3.2 §8）：满幅 64px 竖向渐变 `topbar_wash` →
/// `panel`；底部 1px 品牌细线（自左 `accent_stroke` 渐隐到 88% 处透明）。
/// HC 下 `topbar_wash` 为 `None`，整段不绘制。
fn draw_settings_topbar_wash(ui: &egui::Ui, p: &theme::Palette) {
    let dark = ui.visuals().dark_mode;
    let s = theme::SurfacePalette::of(dark);
    let Some(top) = s.topbar_wash else {
        return;
    };
    const H: f32 = TOPBAR_H;
    let avail = ui.available_rect_before_wrap();
    let rect = egui::Rect::from_min_max(avail.min, egui::pos2(avail.max.x, avail.min.y + H));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), p.panel);
    mesh.colored_vertex(rect.left_bottom(), p.panel);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    // 1px 品牌渐变线：左端 55% 强调色 → 88% 处透明（满幅）。
    let left = egui::Color32::from_rgba_unmultiplied(
        p.accent_stroke.r(),
        p.accent_stroke.g(),
        p.accent_stroke.b(),
        (f32::from(p.accent_stroke.a()) * 0.55).round() as u8,
    );
    crate::ui::widgets::paint_gradient_hline(
        ui.painter(),
        rect.x_range(),
        rect.bottom() - 1.0,
        left,
        0.88,
    );
}

/// 设置页顶行（效果页）：64px 高、左右 20/24px 内边距，40px 行垂直居中：
/// 返回按钮 32×32 / 品牌蓝竖条 + 标题 / 版本徽标贴右。返回是否点击了返回。
fn draw_settings_header(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) -> bool {
    let total_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, TOPBAR_H), egui::Sense::hover());
    let row_top = bar_rect.top() + (TOPBAR_H - theme::SEARCHBAR_H) / 2.0;
    let row_rect = egui::Rect::from_min_max(
        egui::pos2(bar_rect.left() + 20.0, row_top),
        egui::pos2(bar_rect.right() - 24.0, row_top + theme::SEARCHBAR_H),
    );
    let cy = row_rect.center().y;

    // 返回按钮：32×32 子区恰好填满（G-11，中心 = cy）
    let back_rect = egui::Rect::from_min_size(
        egui::pos2(row_rect.min.x, cy - theme::BACK_SIZE / 2.0),
        egui::vec2(theme::BACK_SIZE, theme::BACK_SIZE),
    );
    let mut back_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(back_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    let back_clicked = draw_back_btn(&mut back_ui, p, app.tr("ui.tooltip.back"));

    // 页标题：painter 直绘锚定 cy。T-02：Fluent subtitle1 20/28·600，
    // 0.05em 字距仅对 CJK 生效（拉丁标题保持 0 tracking）。
    let title_text = app.tr("page.settings").to_owned();
    let mut title_job = egui::text::LayoutJob::single_section(
        title_text.clone(),
        egui::TextFormat::simple(crate::theme::semibold(20.0), p.text),
    );
    title_job.sections[0].format.line_height = Some(28.0);
    if crate::theme::has_cjk(&title_text) {
        // T4：0.05em 字距收口到 theme::title_tracking（与 semibold_title 同源）。
        title_job.sections[0].format.extra_letter_spacing = crate::theme::title_tracking(20.0);
    }
    let title_galley = ui.ctx().fonts_mut(|f| f.layout_job(title_job));
    // 方案 v3.2 §4 L0 专属标识：左侧 4×20 圆角 2 品牌蓝竖条（accent_stroke）。
    let bar_rect = egui::Rect::from_min_size(
        egui::pos2(back_rect.right() + 8.0, cy - 10.0),
        egui::vec2(4.0, 20.0),
    );
    ui.painter()
        .rect_filled(bar_rect, egui::CornerRadius::same(2), p.accent_stroke);
    ui.painter().galley(
        egui::pos2(bar_rect.right() + 10.0, cy - title_galley.size().y / 2.0),
        title_galley,
        p.text,
    );

    // 版本徽标：精确尺寸子区贴右缘垂直居中（draw_version_chip 恰好填满）
    let ver_text = format!("v{}", ui_version());
    // 宽度估算必须与 draw_ext_chip 的渲染字体一致（T-11：semibold 10）。
    let chip_w = text_width(ui, &ver_text, crate::theme::semibold(10.0)) + 16.0;
    let chip_rect = egui::Rect::from_min_size(
        egui::pos2(row_rect.right() - chip_w, cy - 8.0),
        egui::vec2(chip_w, 16.0),
    );
    let mut chip_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(chip_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    draw_version_chip(&mut chip_ui, ui_version(), p);
    back_clicked
}

/// A-14：只读横幅（更高版本写入的配置 → 保存被拒）。
fn draw_readonly_banner(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let (outer, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
    let bar = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 16.0, outer.top()),
        egui::pos2(outer.right() - 16.0, outer.bottom()),
    );
    ui.painter()
        .rect_filled(bar, egui::CornerRadius::same(4), p.danger_bg);
    ui.painter().text(
        egui::pos2(bar.left() + 12.0, bar.center().y),
        egui::Align2::LEFT_CENTER,
        app.tr("set.readonly.banner"),
        egui::FontId::proportional(12.0),
        p.danger_text,
    );
}

/// 左栏：四类栏目（NavigationView pane 语义，§08.1 v4.6）。
fn draw_settings_nav(
    app: &mut SettingsUi<'_>,
    ui: &mut egui::Ui,
    nav_rect: egui::Rect,
    p: &theme::Palette,
) {
    // 项高 36、圆角 4、图标 16 + 文字 14/20（B4）；点击切换栏目，A-5 起
    // 支持键盘：进入设置页聚焦当前栏目，↑↓/Home/End 在左栏内循环并即时
    // 切页（焦点锁在垂直方向，不进入右侧内容区）。
    let mut nav_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(nav_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    nav_ui.spacing_mut().item_spacing.y = NAV_GAP;
    // A-5（A-02）：进入设置页首帧把焦点交给当前栏目（open_settings 置位）。
    if std::mem::take(&mut app.window.settings_focus_pending) {
        nav_ui
            .ctx()
            .memory_mut(|m| m.request_focus(nav_id(app.draft.settings_category)));
    }
    // 键盘导航结果在绘制后统一应用，避免中途改选中导致同一帧两栏同时高亮。
    let mut nav_focus_request: Option<SettingsCategory> = None;
    for (idx, (cat, icon, label_key)) in NAV_CATS.iter().enumerate() {
        let cat = *cat;
        let icon = *icon;
        let label_key = *label_key;
        let selected = app.draft.settings_category == cat;
        let label = crate::text::t(app.view.lang_effective, label_key);
        let (resp, item_rect, radius) =
            draw_settings_nav_item(&mut nav_ui, p, cat, icon, label, selected);
        // A-4/A-01：焦点环（Tab 停靠点可见）+ Space/Enter 切换栏目。
        if resp.has_focus() {
            crate::ui::focus::paint_focus_ring(nav_ui.painter(), item_rect, radius, p);
            // A-5/A-02：焦点锁在垂直箭头——↑↓ 只在左栏内循环，不进入
            // 右侧内容区（Tab 仍可离开导航栏）。
            nav_ui.ctx().memory_mut(|m| {
                m.set_focus_lock_filter(
                    resp.id,
                    egui::EventFilter {
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let (mut delta, mut jump) = (0_i32, None::<usize>);
            nav_ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    delta = 1;
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    delta = -1;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
                    jump = Some(0);
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::End) {
                    jump = Some(NAV_CATS.len() - 1);
                }
            });
            let next = match jump {
                Some(j) => Some(j),
                None if delta != 0 => Some(nav_next_index(idx, delta, NAV_CATS.len())),
                None => None,
            };
            if let Some(next) = next {
                nav_focus_request = Some(NAV_CATS[next].0);
            }
        }
        if resp.clicked() || crate::ui::focus::keyboard_activated(&mut nav_ui, &resp) {
            app.set_settings_category(cat);
        }
    }
    // A-5/A-02：统一应用键盘导航——切页 + 焦点跟随（同一帧请求，下一帧
    // 呈现），保持「选中」与「焦点」同步移动。
    if let Some(cat) = nav_focus_request {
        app.set_settings_category(cat);
        nav_ui.ctx().memory_mut(|m| m.request_focus(nav_id(cat)));
        nav_ui.ctx().request_repaint();
    }
}

/// 绘制单个设置页左栏导航项（交互、hover/选中过渡、指示条、图标与文字）。
fn draw_settings_nav_item(
    nav_ui: &mut egui::Ui,
    p: &theme::Palette,
    cat: SettingsCategory,
    icon: char,
    label: &str,
    selected: bool,
) -> (egui::Response, egui::Rect, egui::CornerRadius) {
    // A-4：稳定 id 的焦点停靠点（Tab 顺序 = 栏目声明序；id 不随语言
    // 切换漂移）。占位用 hover sense，点击/焦点由下方 interact 承担。
    let (item_rect, _) =
        nav_ui.allocate_exact_size(egui::vec2(NAV_W, NAV_ITEM_H), egui::Sense::hover());
    let resp = nav_ui.interact(item_rect, nav_id(cat), egui::Sense::click());
    // A-08：导航项 → Button + 栏目名 + 选中态。
    crate::ui::focus::a11y_selected(&resp, egui::WidgetType::Button, selected, label);
    // B7 真机修订（2026-09-12）：`Response::hovered()` 在本应用不生效，
    // 悬停/光标改用与列表行同款的几何判定（rect_contains_pointer）；
    // A-4：模态/禁用时统一由 `hover_ok` 阻断。
    let hovered_now = crate::ui::focus::hover_ok(nav_ui, item_rect);
    if hovered_now && !selected {
        nav_ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let pressed_now = hovered_now && resp.is_pointer_button_down_on();
    let radius = egui::CornerRadius::same(4);
    // B7 悬停语言：选中项不铺 hover（避免盖过选中语义，沿用原分支）；
    // 未选项 hover = control_hover、按下 = row_pressed。
    // F-08：未选 hover 填充 0.10s 插值（透明 → control_hover）。
    let ht = theme::anim_bool(
        nav_ui.ctx(),
        nav_id(cat).with("hover"),
        hovered_now && !selected,
        theme::FASTER,
    );
    // M2b：选中填充与 accent 指示条 0.10s 过渡（FASTER）。目标值仍由
    // 既有分支决定：未选按下直出 row_pressed；其余把 hover 混合层再向
    // row_selected 插值（关闭动效 / 快照下直出 0/1，与旧分支逐字节一致）。
    let st = theme::anim_bool(
        nav_ui.ctx(),
        nav_id(cat).with("sel"),
        selected,
        theme::FASTER,
    );
    if pressed_now && !selected {
        nav_ui
            .painter()
            .rect_filled(item_rect, radius, p.row_pressed);
    } else if ht > 0.001 || st > 0.001 {
        // 方案 v3.2 §8：未选 hover = wash_soft（nav_hover）、选中 = wash_strong
        // （nav_sel）；按下仍为 row_pressed。
        let s = theme::SurfacePalette::of(nav_ui.visuals().dark_mode);
        let hover_layer = theme::mix(egui::Color32::TRANSPARENT, s.nav_hover, ht);
        nav_ui
            .painter()
            .rect_filled(item_rect, radius, theme::mix(hover_layer, s.nav_sel, st));
    }
    if st > 0.004 {
        // 左缘 4×20 accent 指示条（radius 2，垂直居中）——S-08 与
        // 导航图标/文字档位同步加粗加长。M2b：随 `st` 淡入淡出。
        let indicator = egui::Rect::from_min_size(
            egui::pos2(item_rect.left(), item_rect.center().y - NAV_BAR_H / 2.0),
            egui::vec2(NAV_BAR_W, NAV_BAR_H),
        );
        nav_ui.painter().rect_filled(
            indicator,
            egui::CornerRadius::same(2),
            theme::mix(egui::Color32::TRANSPARENT, p.accent_stroke, st),
        );
    }
    // S-08：图标 20（内边距 12 + 槽位 20 居中）；文字距 16（左+48）；
    // 选中项走语义 600，未选中 400。
    // B7：未选项 hover 时图标/文字 text2→text 提亮。
    let fg = if selected || hovered_now {
        p.text
    } else {
        p.text2
    };
    let cy = item_rect.center().y;
    nav_ui.painter().text(
        egui::pos2(item_rect.left() + 12.0 + NAV_ICON / 2.0, cy),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(NAV_ICON),
        fg,
    );
    let label_font = if selected {
        crate::theme::semibold(14.0)
    } else {
        egui::FontId::proportional(14.0)
    };
    nav_ui.painter().text(
        egui::pos2(item_rect.left() + 12.0 + NAV_ICON + NAV_ICON_GAP, cy),
        egui::Align2::LEFT_CENTER,
        label,
        label_font,
        fg,
    );
    (resp, item_rect, radius)
}

/// 内容区：按栏目分发（独立 ScrollArea；卡片族规格沿用 v4.2）。
fn draw_settings_content(
    app: &mut SettingsUi<'_>,
    ui: &mut egui::Ui,
    content_rect: egui::Rect,
    p: &theme::Palette,
    ctx: &egui::Context,
) {
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // v4.9（真机反馈"整体文字偏小"）：设置页内**未显式指定字号**的控件文本
    // （checkbox / ComboBox / TextEdit / 弹出菜单项等 egui 默认 12.5）统一提到
    // 14（Fluent body 档）；显式 `.size()` 的标题/描述不受影响。
    {
        let styles = content_ui.style_mut();
        styles
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        styles
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    }
    // 各栏目独立滚动偏移：避免在长页底部切栏后新栏目沿用旧偏移，直接落在页中段。
    let scroll_salt = match app.draft.settings_category {
        SettingsCategory::Appearance => 0u8,
        SettingsCategory::General => 1,
        SettingsCategory::Search => 2,
        SettingsCategory::Extensions => 3,
    };
    egui::ScrollArea::vertical()
        .id_salt(("settings_content", scroll_salt))
        .show(&mut content_ui, |ui| {
            match app.draft.settings_category {
                SettingsCategory::Appearance => {
                    // 方案 v3.2 §6.2：主题外观 → 窗口材质 → 背景图卡（总开关关闭时隐藏）→ 窗口圆角与边框 → 列表密度 → 恢复默认外观（置底）。
                    appearance::draw_appearance_card(app, ui, p);
                    appearance::draw_material_card(app, ui, p, ctx);
                    // 2026-12-25：背景图设置关闭期间隐藏「背景图」卡（总开关见 settings.rs）。
                    if crate::settings::BACKGROUND_IMAGE_ENABLED {
                        appearance::draw_background_image_card(app, ui, p, ctx);
                    }
                    appearance::draw_shape_card(app, ui, p, ctx);
                    appearance::draw_density_card(app, ui, p);
                    ui.add_space(theme::SETTINGS_CARD_GAP); // S-10：卡片间距 12
                    appearance::draw_reset_appearance_card(app, ui, p);
                }
                SettingsCategory::General => {
                    // 方案 v3.2 §6.3：常规页统一 6 分区（启动 / 按键 / 扩展 / 工具 /
                    // 数据 / 关于，诊断并入关于区置底），分区间距 24。
                    general::draw_general_cards(app, ui, p);
                }
                SettingsCategory::Search => {
                    // 方案 v3.2 §6.4：搜索内容（三行）→ 文件搜索（Everything + 索引范围）
                    // → 搜索引擎 → 搜索历史，四卡间距统一 12。
                    search::draw_search_content_card(app, ui, p);
                    ui.add_space(theme::SETTINGS_CARD_GAP); // S-10：卡片间距 12
                    search::draw_file_search_card(app, ui, p);
                    ui.add_space(theme::SETTINGS_CARD_GAP);
                    search::draw_search_engine_card(app, ui, p, ctx);
                    ui.add_space(theme::SETTINGS_CARD_GAP);
                    search::draw_history_card(app, ui, p);
                }
                SettingsCategory::Extensions => extensions::draw_extensions_card(app, ui, p),
            }
            ui.add_space(18.0); // 效果页内容区底部留白
        });
}

#[cfg(test)]
mod tests;
