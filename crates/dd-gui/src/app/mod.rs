//! PaletteApp：宿主面板的业务编排中枢（状态容器 + eframe 调度入口）。
//!
//! 拆分自原 main.rs（docs/refactor-layering-plan.md 方案 1）：方法体逐字未改，
//! 仅按职责物理分文件——业务编排在 app/，绘制在 [`crate::ui`]，系统副作用在
//! [`crate::platform`]，纯函数在 [`crate::text`]。

pub(crate) mod aggregate_job;
/// R-07：剪贴板写入常驻工作线程（`host/set_clipboard` 不再阻塞 UI 线程）。
pub(crate) mod clipboard_worker;
pub(crate) mod ctx_menu;
pub(crate) mod diagnostic;
pub(crate) mod e2e;
pub(crate) mod fallback_flow;
pub(crate) mod health;
/// N14 子项（2026-11-22）：`?` 键位速查页（宿主静态页，PageStack 推页）。
pub(crate) mod help_page;
pub(crate) mod host_actions;
/// 根页内联文件搜索结果调度（复用池内文件搜索客户端）。
pub(crate) mod inline_files;
pub(crate) mod invoke;
pub(crate) mod keys;
pub(crate) mod lifecycle;
/// 2026-12-22：宿主「打开」动作常驻工作线程（ShellExecuteW / 浏览器移出 UI 线程）。
pub(crate) mod open_worker;
pub(crate) mod page;
mod panel_actions;
pub(crate) mod pool;
/// N11 补缺：最近文件条目图标解析（Shell 文件类型图标后台抽取 + Root 回填）。
pub(crate) mod recent_icons;
pub(crate) mod refresh;
/// 进程启动装配（原 bin `main.rs` 的辅助函数；`main.rs` 只留 `main()`）。
pub mod startup;
pub(crate) mod toast_state;
pub(crate) mod update_check;
pub(crate) mod usage;
pub(crate) mod worker;

/// bin 入口（main.rs）需要的两个跨 crate 符号（facade 再导出）。
pub use aggregate_job::{spawn_aggregation, AggregateEvent, AggregatePayload};

use crate::app::inline_files::InlineFileState;
use crate::app::pool::WARM_IDLE_HIDDEN_TICK;
use crate::app::toast_state::ToastExit;
use crate::fast_path::FastCtx;
use crate::hotkey::HotkeyThread;
use crate::navigation::PageStack;
use crate::navigation::PageState;
use crate::tray::TrayEvent;
use crate::ui::settings_view::SettingsCategory;
use dd_host::cache::ColdStartTimer;
use dd_host::cache::FrozenCache;
use dd_host::cache::LruWarmSet;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

/// 面板逻辑尺寸**基准**（v4.12 D37：宽 650；高 440——初定 420，真机反馈
/// 2026-09-06 用户要求 +20；原 560×460 作废）。
/// 实际有效尺寸 = 基准或记忆值（`settings.panel_size`）按光标所在屏工作区
/// clamp（[`root_panel_size`]）；`show()` 居中定位与启动 `with_inner_size` 用。
/// B8（v5.2 方案）：高度基准仅作**回落**——用户无记忆值且取得到显示器信息时，
/// 基准高改由工作区推导（[`base_height_for_workarea`]）。
pub const APP_W: f32 = 650.0;

pub const APP_H: f32 = 440.0;

/// 设置页窗口尺寸**基准**（§08 v4.12 D37 定 650×640；2026-09-30 真机反馈
/// "设置页宽高需优化"修订为 **780×700**——表单型界面比根页列表需要更宽，
/// 内容列 450→584px，主题三卡/材质四键/滑杆不再贴边，外观首屏多显 ~1.5 卡；
/// 幅度对齐 PowerToys CmdPal 设置窗（~896 宽）保守一档，保持 launcher 内嵌
/// 设置页语境）。有效尺寸 = max(基准, 根页有效尺寸) 逐轴取大再按工作区
/// clamp（[`settings_panel_size`]）；进/出设置页仍按栈顶帧间 diff 放大/缩回，
/// 并同步抬高/恢复 `MinInnerSize`（设置页内拉不小、根页语义不变）。
pub(crate) const SETTINGS_W: f32 = 780.0;

pub(crate) const SETTINGS_H: f32 = 700.0;

/// 启动期窗口的屏幕外坐标（远离所有显示器的负象限）——实现"物理不可见"：
/// eframe 0.36 首帧渲染后**无条件** `set_visible(true)`（egui PR #2279"画完才
/// 显示"），`with_visible(false)` 拦不住；把窗口放屏幕外，即使被强制显示也
/// 不可能被用户看到，彻底消除启动黑框/跳动毛刺（设计稿 03 验收）。
pub const OFFSCREEN_X: f32 = -20_000.0;

pub const OFFSCREEN_Y: f32 = -20_000.0;

/// 面板最小逻辑尺寸（v4.10 D36 `with_min_inner_size`；v4.12 D37 记忆/自适应
/// 的 clamp **下限，恒成立**——极小工作区时允许窗口超出工作区）。
pub(crate) const PANEL_MIN_W: f32 = 460.0;

pub(crate) const PANEL_MIN_H: f32 = 400.0;

/// 工作区安全边距（v4.12 D37：clamp 上限 = 工作区每轴减 16 逻辑点，四周各留 8）。
pub(crate) const WORKAREA_MARGIN: f32 = 16.0;

/// 尺寸相等判定阈值（逻辑点）：小于该值的差异视为未变化（浮点/取整噪声）。
pub(crate) const SIZE_EPSILON: f32 = 0.5;

/// 唤起亮窗闸门（`DWMWA_CLOAK`）的解开条件：**窗口在屏上**且按目标尺寸
/// 画满的连续帧数。取 2 是为了让 `ShowWindow` 之后新建的重定向表面至少被
/// 填过一次（实测 1 帧判据下唤起瞬间仍有 1 帧 ~254 纯白）。
pub(crate) const SHOW_CLOAK_READY_FRAMES: u8 = 1;

/// v4.12 D37 ①：把期望尺寸按目标屏工作区（逻辑点）clamp——工作区充裕时
/// 原样返回；不足时先**等比收缩**到可用区（每轴减 [`WORKAREA_MARGIN`]），
/// 再 clamp 到 [`PANEL_MIN_W/H`] 下限（下限恒成立）。
pub(crate) fn clamp_to_workarea(w: f32, h: f32, work_w: f32, work_h: f32) -> (f32, f32) {
    let avail_w = (work_w - WORKAREA_MARGIN).max(0.0);
    let avail_h = (work_h - WORKAREA_MARGIN).max(0.0);
    let scale = 1.0f32.min(avail_w / w).min(avail_h / h);
    ((w * scale).max(PANEL_MIN_W), (h * scale).max(PANEL_MIN_H))
}

/// B8（v5.2 方案）：无记忆值时的基准高度推导——面板 chrome 固定占用 =
/// 顶行 52（padding 8 + 搜索栏 40 + 下方 4）+ 页脚 36 + 列表区纵向边距 4。
pub(crate) const SIZE_BASE_CHROME: f32 = 92.0;

/// 基准行数下限/上限（B8）：9 行 ≈ 原 440 基准的最小体验（小屏不再低于它）；
/// 12 行为大屏收益上限（更多结果以滚动承担，launcher 保持克制）。
pub(crate) const BASE_ROWS_MIN: f32 = 9.0;
pub(crate) const BASE_ROWS_MAX: f32 = 12.0;

/// B8：无记忆值时按光标屏工作区推导基准高度。`work_h` = 工作区高（逻辑点），
/// `row_h` = 当前列表行高（F2 密度档，标准档 40）。内部口径与
/// [`clamp_to_workarea`] 一致（先减 [`WORKAREA_MARGIN`]）：
/// `rows = clamp(floor((avail_h − 92) × 0.5 ÷ row_h), 9, 12)`，返回 rows×row_h + 92。
/// 标准档：1080p → 11 行 532；1440p+ → 12 行 572；768p → 9 行 452。
pub(crate) fn base_height_for_workarea(work_h: f32, row_h: f32) -> f32 {
    let avail_h = (work_h - WORKAREA_MARGIN).max(0.0);
    let rows = ((avail_h - SIZE_BASE_CHROME) * 0.5 / row_h).floor();
    rows.clamp(BASE_ROWS_MIN, BASE_ROWS_MAX) * row_h + SIZE_BASE_CHROME
}

/// v4.12 D37 ③：根页有效尺寸 = 记忆值（`settings.panel_size`；`None` =
/// 从未手动拉伸——B8 起基准高按光标屏工作区推导、宽仍用基准），再按
/// 光标所在屏工作区 clamp。`work` 为 `None`（取不到显示器信息）时不
/// 推导不 clamp，原样返回（高度回落 [`APP_H`]）。`row_h` = 当前列表行高
/// （F2 密度档 `theme::ListMetrics::of(density).row_h`，标准档 40）。
pub(crate) fn root_panel_size(
    work: Option<(f32, f32)>,
    remembered: Option<(u32, u32)>,
    row_h: f32,
) -> (f32, f32) {
    let (w, h) = remembered
        .map(|(w, h)| (w as f32, h as f32))
        .unwrap_or_else(|| {
            let h = match work {
                Some((_, wh)) => base_height_for_workarea(wh, row_h),
                None => APP_H,
            };
            (APP_W, h)
        });
    match work {
        Some((ww, wh)) => clamp_to_workarea(w, h, ww, wh),
        None => (w, h),
    }
}

/// v4.12 D37 ④：设置页有效尺寸 = max(`SETTINGS_W/H`, 根页有效尺寸) 逐轴取大
/// （根页拉伸超过基准时设置页不缩小），再按工作区 clamp。
pub(crate) fn settings_panel_size(
    work: Option<(f32, f32)>,
    remembered: Option<(u32, u32)>,
    row_h: f32,
) -> (f32, f32) {
    let (rw, rh) = root_panel_size(work, remembered, row_h);
    let (w, h) = (rw.max(SETTINGS_W), rh.max(SETTINGS_H));
    match work {
        Some((ww, wh)) => clamp_to_workarea(w, h, ww, wh),
        None => (w, h),
    }
}

/// 面板最小尺寸按页面语义取值（2026-09-30「设置页拉小即布局崩坏」的收口）：
/// 设置页 = 本页 clamp 后有效尺寸（面板拉不小；小屏等比收缩后 min 随之收缩，
/// 恒 ≤ 实际尺寸，不会反向撑大窗口）；根页 = 全局下限 [`PANEL_MIN_W`]/[`PANEL_MIN_H`]。
pub(crate) fn panel_min_size(is_settings: bool, target: (f32, f32)) -> (f32, f32) {
    if is_settings {
        target
    } else {
        (PANEL_MIN_W, PANEL_MIN_H)
    }
}

/// v4.12 D37 ②：面板尺寸记忆的落盘决策（纯函数，`persist_panel_size` 的唯一判据）。
///
/// 返回 `Some(next)` = 需要写入（`next = None` 表示清除记忆）；`None` = 跳过本次。
/// 判定顺序（任一条命中即跳过）：
/// - `at_settings`：窗口当前处于**设置页几何**（含隐藏后尚未收回根页尺寸的
///   残余态）→ 尺寸属设置页，不入根页记忆；
/// - `cur ≈ settings_size`：硬护栏——设置页尺寸因 resize 未落地 / 被最小尺寸
///   顶住而残留时，绝不当成用户拉伸（2026-12-10 真机：780×700 = 设置页基准
///   被写进 `panel_size`，根页此后永久按设置页尺寸打开）；
/// - 参照缺失（`shown` = 本进程尚未 show 过 / `cur` = 取不到 `inner_rect`）→
///   无参照不落盘；
/// - `cur ≈ shown`：未偏离程序设定值 = 用户未拉伸。
///
/// 通过上述闸门后：等于基准 `APP_W/APP_H` 时存 `None`（「从未拉伸」语义，基准
/// 日后调整不残留旧记录），否则存取整后的当前尺寸。
pub(crate) fn size_memory_write(
    shown: Option<(f32, f32)>,
    cur: Option<(f32, f32)>,
    settings_size: Option<(f32, f32)>,
    at_settings: bool,
) -> Option<Option<(u32, u32)>> {
    if at_settings {
        return None;
    }
    let shown = shown?;
    let (w, h) = cur?;
    if let Some((sw, sh)) = settings_size {
        if (w - sw).abs() <= SIZE_EPSILON && (h - sh).abs() <= SIZE_EPSILON {
            return None;
        }
    }
    if (w - shown.0).abs() <= SIZE_EPSILON && (h - shown.1).abs() <= SIZE_EPSILON {
        return None;
    }
    let rounded = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
    let baseline = (APP_W.round() as u32, APP_H.round() as u32);
    Some(if rounded == baseline {
        None
    } else {
        Some(rounded)
    })
}

pub(crate) const FILE_SEARCH_EXT_ID: &str = "com.ddrun.filesearch";
pub(crate) const FILE_SEARCH_PAGE_ID: &str = "files.results";

/// 纯决策：`Ctrl+F` 进页时**带入的查询**（`None` = 空查询进页）。
///
/// 抽成模块级纯函数便于单测（无宿主状态）。规则：
/// - 来源不是 Root → `None`（设置页 / 其他嵌套页的 query 语义属于该页）；
/// - Root 查询 trim 后为空 → `None`；非空则**原样**带入（无任何前缀语义）。
pub(crate) fn file_search_source_query(at_root: bool, root_query: &str) -> Option<String> {
    if !at_root {
        return None;
    }
    let q = root_query.trim();
    if q.is_empty() {
        None
    } else {
        Some(q.to_string())
    }
}

mod state;

// 六个子状态与辅助类型（详文档见 `state.rs`）；`pub(crate) use` 保持原有
// `crate::app::XxxState` 路径不变。
pub(crate) use state::{
    CaptureTarget, ExtPool, HotkeyConfirm, HotkeyState, OverlayState, SettingsDraft, UiViewState,
    WindowState, HOTKEY_CONFIRM_TIMEOUT,
};

pub struct PaletteApp {
    /// 浮层状态（Toast / 确认对话框 / 右键菜单）。
    pub(in crate::app) overlay: OverlayState,
    /// 全局热键与捕获状态。
    pub(in crate::app) hotkeys: HotkeyState,
    /// 设置草稿（设置本体 + 脏标记 + 设置页输入缓冲）。
    pub(in crate::app) draft: SettingsDraft,
    /// UI 视图状态（页面栈 / 纹理缓存 / 生效语言 / 刷新调度）。
    pub(in crate::app) view: UiViewState,
    /// 扩展池（聚合 / 保活客户端 / 信任 / 熔断 / fallback / 桩缓存）。
    pub(in crate::app) pool: ExtPool,
    /// 窗口状态（可见性 / 焦点 / 托盘 / 材质 / 尺寸记忆）。
    pub(in crate::app) window: WindowState,
}

/// 1-C 第 1 步：`PaletteApp` 六个顶层子状态字段收紧为 `pub(in crate::app)`；
/// crate 根级测试文件通过以下 `#[cfg(test)]` 访问器读取/改写子状态。
#[cfg(test)]
impl PaletteApp {
    pub(crate) fn overlay(&self) -> &OverlayState {
        &self.overlay
    }
    pub(crate) fn overlay_mut(&mut self) -> &mut OverlayState {
        &mut self.overlay
    }
    pub(crate) fn draft(&self) -> &SettingsDraft {
        &self.draft
    }
    pub(crate) fn draft_mut(&mut self) -> &mut SettingsDraft {
        &mut self.draft
    }
    pub(crate) fn view(&self) -> &UiViewState {
        &self.view
    }
    pub(crate) fn view_mut(&mut self) -> &mut UiViewState {
        &mut self.view
    }
    pub(crate) fn pool(&self) -> &ExtPool {
        &self.pool
    }
    pub(crate) fn pool_mut(&mut self) -> &mut ExtPool {
        &mut self.pool
    }
    pub(crate) fn window(&self) -> &WindowState {
        &self.window
    }
    pub(crate) fn window_mut(&mut self) -> &mut WindowState {
        &mut self.window
    }
    pub(crate) fn hotkeys(&self) -> &HotkeyState {
        &self.hotkeys
    }
    pub(crate) fn hotkeys_mut(&mut self) -> &mut HotkeyState {
        &mut self.hotkeys
    }
}

/// `DDRUN_LEGACY_HIDE` → 运行时回滚到旧 `Visible` 显隐路径（方案 §11）。
///
/// 只在构造期读一次；除空串 / `0` / `false` 外都算开启（`set DDRUN_LEGACY_HIDE=1`
/// 是最常见写法，但任何真值都应生效）。用于「快速路径在个别机器上有回归时
/// 不重装即可退回」——代价是回到每帧 `Visible` 显隐的旧时序。
fn legacy_hide_from_env() -> bool {
    std::env::var_os("DDRUN_LEGACY_HIDE")
        .is_some_and(|raw| legacy_flag_truthy(&raw.to_string_lossy()))
}

/// 回滚开关取值判定：空串 / `0` / `false` 视为关闭，其余视为开启。
fn legacy_flag_truthy(v: &str) -> bool {
    let v = v.trim();
    !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false"))
}

/// `DDRUN_STAY_VISIBLE` → 调试/自动化用「面板常驻可见」（2026-12-15）。
///
/// 开启后两处刹车同时松掉：① `show()` 不挂 cloak 亮窗闸门，直接 cloak off；
/// ② 失焦不自动隐藏。**取舍**：首帧完整性让位给可见性——用户可能看到「表面
/// 还没画」的一瞬间，所以只在调试/自动化里开，不要作为发布默认。
///
/// 为什么需要：面板「唤起即显、失焦即藏」的标准语义与 UI 自动化天然互斥——
/// 截图、无障碍/AX 扫描、点击注入都会夺焦，面板随即被藏起来，窗口不再重绘，
/// 连兜底行都不会出现（2026-12-15 实测：PIP 里能读 AX、能输入，却刷不出兜底）。
///
/// 与 [`legacy_hide_from_env`] 同口径：构造期读一次，空串 / `0` / `false`
/// 之外都算开启。
fn stay_visible_from_env() -> bool {
    std::env::var_os("DDRUN_STAY_VISIBLE")
        .is_some_and(|raw| legacy_flag_truthy(&raw.to_string_lossy()))
}

impl PaletteApp {
    /// 捕获主面板窗口 Win32 HWND（v4.7 D31：DWM 材质调用句柄）。
    /// 仅在 `hwnd` 尚空时执行（首个 ui 帧）；非 Win32 平台保持 None。
    pub(crate) fn capture_hwnd(&mut self, frame: &mut eframe::Frame) {
        if self.window.hwnd.is_some() {
            return;
        }
        use raw_window_handle::HasWindowHandle;
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        if let raw_window_handle::RawWindowHandle::Win32(w) = handle.as_raw() {
            self.window.hwnd = Some(w.hwnd.get());
        }
    }

    /// 外观指纹（D6 的统一写点）：主题、高对比度、密度、材质、透明度、
    /// 背景图、DPI 任一项变化 → 递增 `READY_EPOCH` 并作废就绪帧。
    ///
    /// 为什么不是逐个 UI 写点挂钩：外观有十几个入口（设置页 pill、系统主题、
    /// 系统 HC、DPI 迁移、背景图选择、面板尺寸），漏一个就会出现「揭开旧
    /// 外观」的脏帧。这里只在每帧比较一个哈希指纹，代价是 10 次字段读取。
    fn appearance_fingerprint(&self, ctx: &egui::Context) -> u64 {
        let s = &self.draft.settings;
        let ppp = ctx.pixels_per_point();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x100_0000_01b3);
        };
        mix((ctx.theme() == egui::Theme::Dark) as u64);
        mix(crate::theme::high_contrast().is_some() as u64);
        mix(s.theme as u64);
        mix(s.backdrop as u64);
        mix(s.density as u64);
        mix(s.material_opacity as u64);
        mix(s.background_image_opacity as u64);
        mix(s.active_background_image_path().is_some() as u64);
        mix(self.window.backdrop_active as u64);
        mix(match s.panel_size {
            Some((w, h)) => ((w as u64) << 32) | h as u64,
            None => 0,
        });
        mix(ppp.to_bits() as u64);
        h
    }

    /// 每帧同步外观代号（D6）：变化 → 作废就绪帧 + 隐藏期预约重画。
    pub(crate) fn sync_appearance_epoch(&mut self, ctx: &egui::Context) {
        let fp = self.appearance_fingerprint(ctx);
        let prev = std::mem::replace(&mut self.window.appearance_fp, fp);
        if prev == 0 || prev == fp {
            // 首帧只登记基线（此帧内容本身就是按当前外观画的）。
            return;
        }
        let epoch = crate::fast_path::bump_ready_epoch();
        self.window.fast.invalidate_ready();
        self.window.ready_frame = None;
        if !self.window.visible {
            self.window.ready_dirty = true;
            ctx.request_repaint();
        }
        log::debug!("[dd-gui] 外观变化 → READY_EPOCH={epoch}，就绪帧作废并重画");
    }

    /// 测试：外观指纹是否只随外观变化而变（不含逐帧抖动）。
    #[cfg(test)]
    pub(crate) fn appearance_fp_for_test(&self, ctx: &egui::Context) -> u64 {
        self.appearance_fingerprint(ctx)
    }

    /// bench / 外部测试钩子：置面板窗口可见。`window` 字段为 `pub(crate)`，
    /// `benches/` 独立 crate 触不到（快照测试在同 crate 直赋
    /// `app.window.visible`，本钩子为等价入口）。P2-4.5 `FuzzyMatcher`
    /// 放宽 `pub` 同款偏差记档；`#[doc(hidden)]` 不进公开文档面。
    #[doc(hidden)]
    pub fn set_window_visible(&mut self, visible: bool) {
        self.window.visible = visible;
    }

    #[allow(clippy::too_many_arguments)] // 构造注入依赖多（v4.16 增看门狗旗标）
    pub fn new(
        hotkey: HotkeyThread,
        tray_events: Receiver<TrayEvent>,
        tray_click_flag: Arc<AtomicBool>,
        aggregate_rx: Receiver<AggregateEvent>,
        cold: ColdStartTimer,
        cache: Option<FrozenCache>,
        settings: crate::settings::Settings,
        panel_open: Arc<AtomicBool>,
        fast: Arc<FastCtx>,
    ) -> Self {
        // 文件搜索（内置 in-process）的后台通知出口：图标补齐 / 索引状态机变化
        // 经宿主有界队列送达 `poll_notifications`（幂等）。
        crate::ext_inprocess::install_filesearch_notifier();
        // FollowSystem 在此一次性解析为具体语言（每帧取用零探测开销）。
        let lang_effective = Self::resolve_lang(&settings);
        // R-07：剪贴板常驻工作线程（随 app 生命周期；创建失败降级见模块文档）
        let (clipboard_tx, clipboard_rx) = clipboard_worker::spawn();
        // 2026-12-22：宿主「打开」动作常驻工作线程（ShellExecuteW / 浏览器移出 UI 线程）
        let (open_worker_tx, open_worker_rx) = open_worker::spawn();
        let warm_capacity = settings.warm_capacity as usize;
        Self {
            hotkeys: Self::init_hotkeys(hotkey),
            draft: Self::init_draft(settings),
            pool: Self::init_pool(aggregate_rx, cold, cache, warm_capacity),
            window: Self::init_window(tray_events, tray_click_flag, fast, panel_open),
            overlay: Self::init_overlay(),
            view: Self::init_view(
                lang_effective,
                clipboard_tx,
                clipboard_rx,
                open_worker_tx,
                open_worker_rx,
            ),
        }
    }

    /// 1-D：PaletteApp::new 拆出的子状态构造器（纯搬移，字段口径与原先逐项一致）。
    fn init_hotkeys(hotkey: HotkeyThread) -> HotkeyState {
        HotkeyState {
            hotkey,
            hotkey_pending: None,
            hotkey_confirm: None,
            hotkey_seq: 0,
            hotkey_apply_failed: false,
            hotkey_capturing: false,
            capture_hook: None,
            capture_rx: None,
            capture_started: None,
            capture_failed: false,
            hotkey_unregistered: false,
            // N17：命令热键槽（generation 发号器 / 捕获目标 / 对话框缓冲）。
            slots_generation: 0,
            capture_target: CaptureTarget::Slot0,
            command_slot_keyword: String::new(),
            command_slot_err: None,
            capture_focus_return: None,
            capture_focus_init: false,
            focus_restore: None,
        }
    }

    fn init_draft(settings: crate::settings::Settings) -> SettingsDraft {
        // 2026-12-08 索引范围：先取值再移动 settings。
        let index_scope_ui = settings.index_scope;
        let index_roots_buf = settings.index_roots.join("; ");
        SettingsDraft {
            settings_save_warned: false,
            exts_dirty: false,
            settings,
            engines_dirty: false,
            lang_dirty: false,
            engine_url_buf: String::new(),
            engine_add_err: None,
            index_scope_ui,
            index_roots_buf,
            index_roots_err: None,
            custom_title_buf: String::new(),
            custom_keyword_buf: String::new(),
            custom_target_buf: String::new(),
            custom_kind_idx: 0,
            custom_add_err: None,
            apps_cfg_open: false,
            apps_blocklist_buf: String::new(),
            settings_import_armed: None,
            backup_restore_armed: None,
            // N18：片段添加表单缓冲（初始空）。
            snippet_name_buf: String::new(),
            snippet_keyword_buf: String::new(),
            snippet_text_buf: String::new(),
            snippet_err: None,
            bg_path_buf: String::new(),
            bg_err: None,
            settings_category: SettingsCategory::default(),
        }
    }

    fn init_pool(
        aggregate_rx: Receiver<AggregateEvent>,
        cold: ColdStartTimer,
        cache: Option<FrozenCache>,
        warm_capacity: usize,
    ) -> ExtPool {
        ExtPool {
            overflow_warned: HashSet::new(),
            recent_cache: None,
            recent_icons: recent_icons::RecentIconResolver::new(),
            aggregate_rx: Some(aggregate_rx),
            aggregating: true,
            aggregation_started_at: None,
            aggregation_completed_at: None,
            arrived: Vec::new(),
            refresh_coalesce: false,
            sources: Vec::new(),
            processes: Vec::new(),
            exts: Vec::new(),
            inproc_specs: HashMap::new(),
            trust: HashMap::new(),
            ledger_state: dd_host::trust::LedgerState::Missing,
            skipped_manifests: Vec::new(),
            pending_notified: false,
            lru: LruWarmSet::new(warm_capacity),
            cold,
            inflight: HashSet::new(),
            last_command_id: None,
            invoke_rx: None,
            page_rx: None,
            last_invoke: None,
            crash_guards: HashMap::new(),
            fallback_store: crate::fallback::FallbackStore::new(),
            fallback_rx: None,
            cache,
            // §5.1：默认空表；bin 入口 `load_usage` 从 usage.json 装载。
            usage: crate::usage::Usage::default(),
            inline_files: InlineFileState::default(),
            deferred_page: None,
        }
    }

    fn init_window(
        tray_events: Receiver<TrayEvent>,
        tray_click_flag: Arc<AtomicBool>,
        fast: Arc<FastCtx>,
        panel_open: Arc<AtomicBool>,
    ) -> WindowState {
        WindowState {
            tray_events,
            tray_click_flag,
            last_focus_loss_hide: None,
            paint_hide_frame: false,
            show_cloak_pending: false,
            show_cloak_painted_frames: 0,
            show_cloak_since: Instant::now(),
            cloak_supported: true, // 首帧实际调用后按结果改写（失败即回退 Visible 路径）
            legacy_hide: legacy_hide_from_env(),
            stay_visible: stay_visible_from_env(),
            cloaked: false, // 创建时未 cloak；首帧手动 cloak(on) 后再显形
            shown_once: false,
            cloak_readback_ok: true,
            cloak_check_at: None,
            ready_frame: None,
            ready_dirty: false,
            fast,
            appearance_fp: 0,
            keep_state_on_next_show: false,
            foreground_before_show: None,
            visible: false,
            want_focus: true,
            ever_focused: false,
            last_hovered_index: None,
            last_pointer_pos: None,
            scroll_follow: true, // 键盘是主输入：初始允许滚动跟随
            keyboard_nav_visible: false,
            keyboard_leading: false,
            settings_focus_pending: false,
            scroll_reset_instant: false,
            reset_on_show: true,
            hwnd: None,
            backdrop_active: false,
            dwm_dark: None,
            backdrop_clear_countdown: 0,
            chrome_applied: false,
            settings_sized: false,
            native_resize: false,
            native_resize_since: None,
            hide_pending: false,
            panel_open,
            drag_candidate: None,
            mouse_hide: None,
            shown_size: None,
            last_work_area: None,
            resize_pending_since: None,
        }
    }

    fn init_overlay() -> OverlayState {
        OverlayState {
            toast: None,
            toast_exit: None,
            toast_queue: std::collections::VecDeque::new(),
            confirm: None,
            confirm_exit: None,
            ctx_menu: None,
            ctx_menu_exit: None,
            want_ctx_menu_for_selected: false,
            ctx_row_rects: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn init_view(
        lang_effective: crate::settings::Lang,
        clipboard_tx: Option<std::sync::mpsc::Sender<clipboard_worker::ClipboardRequest>>,
        clipboard_rx: Receiver<clipboard_worker::ClipboardOutcome>,
        open_worker_tx: Option<std::sync::mpsc::Sender<open_worker::OpenRequest>>,
        open_worker_rx: Receiver<open_worker::OpenOutcome>,
    ) -> UiViewState {
        UiViewState {
            stack: PageStack::new(PageState::root(Vec::new())),
            refresh: None,
            page_query_debounce: None,
            e2e_input_at: None,
            e2e_dispatch_at: None,
            e2e_pending: None,
            appearance_reset_armed: None,
            icon_cache: HashMap::new(),
            icon_failed: HashSet::new(),
            fluent_glyph_cache: HashMap::new(),
            clipboard_tx,
            clipboard_rx,
            open_worker_tx,
            open_worker_rx,
            open_worker_pending: 0,
            backdrop_cache: crate::ui::backdrop_image::BackdropImageCache::new(),
            lang_effective,
            // §5.1：启动后由 `load_usage`（bin 入口装配）填充。
            usage_scores: None,
            // §5.2：检查更新在途接收端（按钮/启动自动检查触发）。
            update_rx: None,
            // O17：Available 版本留存与下载进行位（初始无）。
            update_available: None,
            update_downloading: false,
            // N20：搜索历史（bin 装载 load_query_history；游标帧态）。
            search_history: Vec::new(),
            history_nav: None,
            hc_poll_at: 0.0,
            ime_composing: false,
        }
    }

    /// 解析生效语言（v4.13 D38）：偏好为 FollowSystem → 平台探测系统 UI
    /// 语言；用户已显式选择 → 原样。`new()` 与 `apply_lang` 共用。
    pub(crate) fn resolve_lang(settings: &crate::settings::Settings) -> crate::settings::Lang {
        match settings.lang {
            crate::settings::Lang::FollowSystem => crate::platform::system_ui_lang(),
            l => l,
        }
    }

    /// 按当前生效语言取文案（v4.13 D38）：`self.tr("key")` —
    /// 大多数绘制/动作方法持有 `&self`，比逐处写 `t(self.view.lang_effective, _)`
    /// 更省样板。后台线程闭包请先 `let lang = self.view.lang_effective;` 再捕获
    /// （`Lang: Copy`），线程内直接 `t(lang, key)`。
    pub(crate) fn tr(&self, key: &'static str) -> &'static str {
        crate::text::t(self.view.lang_effective, key)
    }

    /// R-17：设置保存 + 用户可见反馈——保存失败时**每会话至多弹一次**错误
    /// toast（不可写目录下所有修改「看似成功」、重启回滚且无解释，V-2 判据
    /// 「恰出现一次，不重复轰炸」）。全部 `settings.save()` 调用点统一走本方法。
    pub(crate) fn save_settings_with_feedback(&mut self) {
        // C4（§4.8）：配置来自更高 schema 版本 → 只读模式，保存被拒且有
        // UI 提示（防旧版保存一次把新字段永久抹掉）。
        if self.draft.settings.read_only {
            log::warn!("[dd-gui] 配置来自更高版本（schema_version 只读模式），保存被拒");
            self.show_error_toast(self.tr("toast.settings_read_only").to_string());
            return;
        }
        // 单测不触真实 config.json（与 usage.rs 的 record_usage_for_item 同口径）：
        // `make_app` 夹具无路径注入，`settings.save()` 写的是开发者真实数据根。
        #[cfg(not(test))]
        let saved = self.draft.settings.save();
        #[cfg(test)]
        let saved = true;
        self.report_settings_save_failure(saved);
    }

    /// [`Self::save_settings_with_feedback`] 的可注入核心（单测不触真实
    /// config.json）：失败且未提醒过 → 置位并弹错误 toast；成功或已提醒 → 静默。
    pub(crate) fn report_settings_save_failure(&mut self, ok: bool) {
        if ok || self.draft.settings_save_warned {
            return;
        }
        self.draft.settings_save_warned = true;
        let msg = self.tr("toast.settings_save_fail").to_string();
        self.show_error_toast(msg);
    }

    /// R-19：把当前热键设置同步给托盘（tooltip / 菜单尾缀动态化）。改绑注册
    /// 成功后（`poll_hotkey` 成功分支，save+reset 共用该唯一写点）调用；
    /// 启动初值在 `main.rs`（托盘线程 spawn 前）写入。
    pub(crate) fn sync_tray_hotkey_label(&self) {
        crate::tray::set_tray_hotkey_label(crate::settings::hotkey_combo_label(
            self.draft.settings.hotkey_mods,
            self.draft.settings.hotkey_vk,
        ));
    }

    /// 文件搜索「一键直达」（2026-09-19，`Ctrl+F`）：面板内**任意页**进入文件搜索页。
    ///
    /// 语义（方案 `docs/search-file-ctrl-f-icons-plan.md` §3.2 状态转移表）：
    /// - 已在文件搜索页 → **幂等**：不重复进页，仅请求聚焦（输入与列表保持不变）；
    /// - 其他位置 → 先 `go_home()` 收敛到 Root 再进页 → 栈深恒为 2，连按不累积；
    /// - 查询带入：仅**来源为 Root** 且 trim 后非空时**原样**带入（见
    ///   [`file_search_source_query`]）；设置页 / 其他嵌套页进**空查询**——那些页的
    ///   query 语义属于该页，当作文件搜索词会误导；
    /// - 扩展不可用（未加载 / 被禁用）→ Error Toast 明确反馈，**不**产生空页；
    ///   连续崩溃熔断仍由 `dispatch_fetch_page` 既有判定承担（不重复实现）。
    ///
    /// 离开设置页的脏标记（`engines_dirty` / `exts_dirty` / `lang_dirty`）由 `ui()`
    /// 既有 size-diff 收口点（`!want_settings` 分支）消费，本路径**无需新接线**。
    pub(crate) fn open_file_search_from_panel(&mut self) {
        if self.view.stack.current().page_id.as_deref() == Some(FILE_SEARCH_PAGE_ID) {
            self.window.want_focus = true;
            log::debug!("[dd-gui] Ctrl+F：已在文件搜索页 → 幂等（仅聚焦）");
            return;
        }
        if !self.file_search_present() {
            log::warn!("[dd-gui] Ctrl+F：文件搜索扩展不可用（未加载或已禁用）");
            let msg = self.tr("toast.filesearch_unavailable").to_string();
            self.show_error_toast(msg);
            return;
        }
        let at_root = self.view.stack.at_root();
        let root_query = self.view.stack.current().list.query().to_string();
        let query = file_search_source_query(at_root, &root_query);
        // 查询已在 `open_page` 内写入页内搜索框（落地时由 poll_page 的 v3.3
        // 保留逻辑沿用），本路径无需额外的回填接线。
        self.view.stack.go_home();
        log::debug!("[dd-gui] Ctrl+F：进入文件搜索页（at_root={at_root} query={query:?}）");
        let title = self.tr("ext.name.filesearch").to_string();
        self.open_page(
            FILE_SEARCH_EXT_ID,
            FILE_SEARCH_PAGE_ID,
            query,
            None,
            Some(title),
        );
    }

    /// 文件搜索扩展是否已加载且未被禁用。
    pub(crate) fn file_search_present(&self) -> bool {
        self.pool
            .exts
            .iter()
            .any(|e| e.manifest.id == FILE_SEARCH_EXT_ID)
            && !self
                .draft
                .settings
                .disabled_extensions
                .iter()
                .any(|d| d == FILE_SEARCH_EXT_ID)
    }
}

impl eframe::App for PaletteApp {
    /// v4.7 D31：材质生效时清除色全透明（DWM 系统材质画在窗口表面之后，
    /// 面板必须留出透明底才可见）；未生效保持 eframe 默认半透明值——窗口虽
    /// 以透明视觉创建，未生效时面板不透明填充完整覆盖，视觉与既往一致。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.window.backdrop_active {
            egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
        } else {
            egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
        }
    }

    /// 窗口隐藏时也会被调用（热键线程 `request_repaint` 唤醒）。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 注意：启动期不再有 recenter 逐帧轮询（旧 `recenter_if_needed` 已删）。
        // 窗口初始在屏幕外物理不可见（OFFSCREEN_*），首次及每次唤起由
        // `show() → center_on_cursor` 一次性定位到光标屏——隐藏期间
        // 不发任何位置命令（设计稿 03 验收：窗口隐藏期间不发送位置命令）。
        self.poll_hotkey(ctx);
        self.poll_tray(ctx);
        self.poll_update_check(ctx); // §5.2：检查更新结果 → toast
        self.handle_focus_loss(ctx);
        // 常驻窗口方案（2026-12-07）：窗口自首帧起恒为 `WS_VISIBLE`，
        // `is_window_visible` 恒真——旧的「可见性自愈」判据（`!visible &&
        // IsWindowVisible` 持续 500ms 即强行恢复）在新模型下必然误触发，已
        // 删除（方案 §8 C3）。取而代之的是 cloak 状态读回校验：
        self.verify_cloak_state();
        // Win+D / 系统最小化会销毁 DWM 重定向表面（方案 §7 #21，常驻窗口
        // 引入的新风险）：检测到最小化立即恢复，并作废就绪帧（缓冲已丢，
        // 下次唤起必须走 fallback 闸门重新画满）。
        if let Some(hwnd) = self.window.hwnd {
            if crate::platform::is_window_iconic(hwnd) {
                log::warn!("[dd-gui] 窗口被系统最小化（Win+D？）→ 恢复 + 就绪帧作废");
                if self.window.visible {
                    // 用户按 Win+D 想要「看桌面」：面板不参与桌面，视同隐藏。
                    // 走完整 hide()（落盘尺寸/记历史/复位/归还前台），但窗口
                    // 已最小化，位置类命令先跳过，恢复后由下次 show 统一定位。
                    self.hide(ctx);
                }
                if crate::platform::restore_iconic_window(hwnd) {
                    self.window.ready_frame = None;
                    self.window.ready_dirty = true;
                    self.window.paint_hide_frame = true;
                    // SW_SHOWNOACTIVATE 会让窗口重新参与合成：必须重新 cloak
                    if self.window.cloak_supported {
                        self.set_cloaked(hwnd, true);
                    }
                    ctx.request_repaint();
                } else {
                    // 恢复失败（极罕见）：1s 后重试，避免逐帧空转
                    log::warn!("[dd-gui] 恢复最小化窗口失败（1s 后重试）");
                    ctx.request_repaint_after(std::time::Duration::from_secs(1));
                }
            }
        }
        // 唤起亮窗闸门解扣（见 `WindowState::show_cloak_pending`）：上一帧的
        // `ui()` 已按目标尺寸画满并 present，此刻解 cloak——用户第一眼即完整
        // 面板，不会看到「表面还没画」的均匀灰白。兜底：600ms 内始终没等到
        // 满尺寸帧（尺寸被系统改写 / 取不到 inner_rect）就无条件揭开——宁可
        // 露出旧内容，也绝不能留下一个永远不显示的面板。
        if self.window.show_cloak_pending {
            let painted = self.window.show_cloak_painted_frames;
            let forced =
                self.window.show_cloak_since.elapsed() >= std::time::Duration::from_millis(600);
            if !self.window.visible {
                // 唤起途中被隐藏（Esc/失焦早于内容帧）：撤销闸门但保持 cloak on
                self.window.show_cloak_pending = false;
                self.window.show_cloak_painted_frames = 0;
                log::debug!("[dd-gui] 亮窗闸门撤销（面板已隐藏，保持 cloak on）");
            } else if painted >= SHOW_CLOAK_READY_FRAMES || forced {
                self.window.show_cloak_pending = false;
                self.window.show_cloak_painted_frames = 0;
                if self.window.cloak_supported {
                    if let Some(hwnd) = self.window.hwnd {
                        self.set_cloaked(hwnd, false);
                    }
                }
                // 焦点必须在 cloak off **之后**要（方案 D7：cloaked 窗口无法被
                // 激活）。P0 的 cloak off 发生在 logic，故这里补一次 Focus；
                // P1 由热键线程 activate_window 接手。
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                log::debug!(
                    "[dd-gui] 亮窗闸门解开（painted={painted}, forced={forced}）→ cloak off，耗时 {}ms",
                    self.window.show_cloak_since.elapsed().as_millis()
                );
            }
            ctx.request_repaint();
        }
        // A8：每帧健康检查——面板可见期间扩展崩溃也能及时移除（此前仅 show() 时查一次，
        // 面板一直开着时崩溃的进程会滞留到下次唤起才被清理）。
        self.refresh_health();
        // A2 计时的正确性：聚合结果**必须**在窗口隐藏时也安装并完成计时。
        // 此前 poll_aggregate 只在 ui() 里调用，而 ui() 在 !visible 时直接 return
        // ——面板初始隐藏 ⇒ 冷启动计时会一直等到用户按下热键才触发，
        // 实测值里混入了"用户何时按 Win+Alt+Space"的人肉延迟（1936–3214 ms 乱跳的真因）。
        self.poll_aggregate();
        // N11 补缺：最近文件图标后台结果回填（在途期间由本方法预约 30ms 后
        // 的下一次 logic 轮询，清空即停；隐藏期同样落地）。
        self.poll_recent_icons(ctx);
        // 2026-12-22：宿主「打开」动作结果（成功记日志；失败重新唤起面板 + 对应 toast）。
        // 放在 logic 而非 ui：最近文件/自定义直达会乐观收起面板，之后 ui 早返回，
        // 只有 logic 仍会被 request_repaint 驱动。
        self.poll_open_worker(ctx);
        // 聚合未完成时持续请求重绘以驱动本回调（隐藏窗口下否则可能不产生帧）。
        if self.pool.aggregate_rx.is_some() {
            ctx.request_repaint();
        }
        // C 批次：隐藏期按 `WARM_IDLE_HIDDEN_TICK` 驱动 warm 空闲回收巡检
        // （egui 隐藏窗口默认不产帧）；保活集被回收清空后不再请求，恢复静默。
        if !self.window.visible && !self.pool.processes.is_empty() {
            ctx.request_repaint_after(WARM_IDLE_HIDDEN_TICK);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let prime_frame_t0 = self.ui_frame_prelude(ui, frame);
        if !self.window.visible {
            self.paint_hidden_frame(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        self.ui_background_pumps(&ctx);
        self.expire_toast(&ctx);
        self.handle_keys(&ctx);
        // 设置页与根页窗口尺寸不同：按当前栈顶页帧间 diff 同步 `InnerSize`。
        let want_settings = self.view.stack.current().is_settings;
        self.sync_panel_geometry_and_dirty_state(&ctx, want_settings);
        self.ui_frame_tail(ui, &ctx, prime_frame_t0);
    }
}

impl PaletteApp {
    /// 帧首准备：诊断采样、首帧 HWND/材质、动画与高对比度刷新、窗口首次显形。
    /// 返回唤起首帧计时起点（仅 cloaking 待揭开的首帧有值）。
    fn ui_frame_prelude(
        &mut self,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
    ) -> Option<Instant> {
        // 唤起闸门期间的帧耗时诊断（只在唤起那一两帧采样，常态零开销）：
        // 用来区分「首帧真在画」与「首帧迟迟不来」（后者 = 唤醒/调度问题）。
        let prime_frame_t0 = self.window.show_cloak_pending.then(Instant::now);
        // v4.7 D31：首个 ui 帧捕获 HWND 并按已加载设置应用材质（成功 → 面板
        // 透明化；失败 → 回退不透明，后续帧不再重复调用）。
        let had_hwnd = self.window.hwnd.is_some();
        self.capture_hwnd(frame);
        // A-07/C-3：本帧动画开关 = 设置开关 ∧ 系统「减少动画」。写入
        // theme 全局供各自绘控件读取（避免逐控件透传参数）。
        crate::theme::set_ui_animations(
            self.draft.settings.ui_animations && crate::platform::system_animations_enabled(),
        );
        // A-06：系统 HC 运行期热刷新。主题切换没有 egui 事件入口，用 1Hz
        // 轻量轮询（1 次 SPI + 6 次 GetSysColor）代替 Subclass WndProc；
        // 仅在状态变化时写全局并立刻重绘。隐藏期不排程（无帧），下次
        // 显示的首帧按 `now - hc_poll_at ≥ 1s` 自然补检。
        let now = ui.input(|i| i.time);
        if now - self.view.hc_poll_at >= 1.0 {
            self.view.hc_poll_at = now;
            let hc = crate::platform::high_contrast_colors();
            if crate::theme::high_contrast() != hc {
                crate::theme::set_high_contrast(hc);
                ui.ctx().request_repaint();
            }
        }
        if self.window.visible {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        if !had_hwnd && self.window.hwnd.is_some() {
            if let Some(hwnd) = self.window.hwnd {
                if !self.window.shown_once {
                    if self.window.legacy_hide {
                        // 运行时回滚（方案 §11）：不做 cloak、不做首帧显形调用，
                        // 整体退回 v0.3 的 `ViewportCommand::Visible` 显隐。
                        self.window.cloak_supported = false;
                        self.window.cloaked = false;
                        log::warn!(
                            "[dd-gui] DDRUN_LEGACY_HIDE 生效 → 显隐走旧 ViewportCommand::Visible（回滚路径）"
                        );
                    } else {
                        // 常驻窗口启动（方案 §4.3）：**先 cloak 再显形**。
                        // 窗口创建属性仍是 `with_visible(false)`（开机自启不抢焦），
                        // eframe 首帧后会自行 set_visible(true)；这里在首帧内抢先
                        // cloak，再显式 `SW_SHOWNOACTIVATE`（全流程唯一一次显形调用），
                        // 用户一像素也看不到（位置还在屏幕外）。
                        let ok = crate::platform::set_window_cloaked_verified(hwnd, true);
                        self.window.cloak_supported = ok;
                        self.window.cloaked = ok;
                        if ok {
                            crate::platform::show_without_activate(hwnd);
                        } else {
                            // DWM 不可用：回退旧 Visible 显隐路径（方案 §7 #12）。
                            log::warn!(
                                "[dd-gui] DWMWA_CLOAK 不可用 → 显隐回退为 ViewportCommand::Visible（旧路径）"
                            );
                        }
                    }
                    self.window.shown_once = true;
                    if self.window.stay_visible {
                        log::warn!(
                            "[dd-gui] DDRUN_STAY_VISIBLE 生效 → 面板常驻可见（不挂 cloak 闸门、失焦不隐藏；仅调试/自动化）"
                        );
                    }
                    // 快速路径（P1）：把 HWND 与 cloak 探测结果公布给热键线程。
                    self.window
                        .fast
                        .publish_window(hwnd, self.window.cloak_supported);
                }
            }
            self.refresh_backdrop(ui.ctx());
        }
        // 外观指纹（D6 统一写点）：主题/高对比度/密度/材质/透明度/DPI/面板
        // 尺寸任一变化 → 递增 READY_EPOCH 并作废就绪帧。放在隐藏分支之前，
        // 保证隐藏期变化也能当帧重画（`ready_dirty`）。
        self.sync_appearance_epoch(ui.ctx());
        // 2026-12-22 真机反馈「暗色模式，面板有一圈白色的框」：主题 = 跟随系统
        // 时运行期系统切暗，egui 面板自动换暗色 Style，但 DWM 描边/着色只在首帧
        // 应用过一次 → 描边色停在亮色 #D1D1D1。每帧比对实际明暗，变了才重写。
        self.sync_backdrop_theme(ui.ctx());
        prime_frame_t0
    }

    /// 隐藏帧：继续绘制「就绪帧」，并在收尾释放图标纹理 / 按需修剪工作集。
    fn paint_hidden_frame(&mut self, ui: &mut egui::Ui) {
        // 真隐藏路径（`DDRUN_LEGACY_HIDE` 回滚 / DWM 不支持 cloak）：窗口是
        // `Visible(false)`，DWM 里没有「就绪帧」可揭开，隐藏帧画了也没人看到。
        if !self.window.cloak_supported {
            return;
        }
        // 隐藏期每个被唤醒的帧都重画「就绪帧」。
        //
        // 为什么不早返回：eframe 每帧先 clear + present 再跑 ui()，早返回
        // 会把缓冲 present 成纯色空表面——DWM 里那张「就绪帧」就被换掉了，
        // 快速路径揭开时用户会看到空白（P0 真机已验证该风险，见方案 §15.4）。
        // 隐藏期本来只在有唤醒源时出帧（聚合 tick / warm 回收 tick /
        // 外观变更），多这一次 1ms 级绘制不新增唤醒。
        let paint_hide_frame = std::mem::take(&mut self.window.paint_hide_frame);
        self.window.ready_dirty = false;
        let ctx = ui.ctx().clone();
        self.draw_panel_frame(ui);
        self.mark_ready_frame(&ctx);
        self.e2e_report(); // E2E：隐藏帧同样结算，避免隐藏期计入下次可见帧
                           // 内存优化 M3+M1（docs/memory-optimization-plan.md §3）：每张隐藏帧画完
                           // 立即释放图标纹理（下一张从落盘 PNG 惰性重解码，读的是缓存）；
                           // 工作集修剪只在 hide() 的收尾帧做，避免聚合/回收 tick 反复 trim。
        let icon_n = self.view.icon_cache.len();
        if icon_n > 0 {
            self.view.icon_cache.clear();
            log::debug!("[dd-gui] 隐藏帧收尾：icon_cache 清空（{icon_n} 项纹理）");
        }
        if paint_hide_frame {
            crate::platform::trim_working_set();
        }
    }

    /// 可见帧：后台轮询与清理（invoke 唤醒、页面/内联文件/宿主/剪贴板/fallback）。
    fn ui_background_pumps(&mut self, ctx: &egui::Context) {
        self.poll_invoke(ctx);
        // invoke 在途轮询唤醒：egui 按需重绘，invoke 结果经 channel 返回不会自动
        // 触发重绘——若此刻无输入事件，Dismiss 等裁决会滞留到下一次外部事件
        // （典型：被启动应用夺焦）或过滤框光标 blink 节拍（≤0.5s，附带依赖、
        // 失焦即消失）才应用，表现为「回车启动应用后面板卡一段时间才关闭」。
        // 在途期间以 30ms 间隔预约重绘（与列表 Loading 态 33ms 轮询同范式），
        // 结果消费后自动停止；面板隐藏期 ui() 早返回，不会空转。
        if self.pool.invoke_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        if self.pool.inline_files.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        self.poll_page();
        self.poll_inline_files(ctx);
        self.poll_notifications();
        self.poll_host_requests(ctx); // M4 P2：host/* 副作用（Toast/剪贴板/开 URL）
        self.poll_clipboard_results(); // R-07：剪贴板写入结果 → toast 反馈
        self.poll_fallback(ctx); // M4 宿主 fallback：兜底模板拉取结果
        self.tick_refresh();
        self.cleanup_inline_files();
        self.try_dispatch_deferred_page(ctx);
    }

    /// Toast 到期清除；未到期则预约重绘。
    fn expire_toast(&mut self, ctx: &egui::Context) {
        // Toast 到期清除；未到期则预约重绘。F-04：清除时留一份出场副本，
        // `overlay.toast` 的语义（到期即 `None`）保持不变。
        // S-17：悬停暂停期间不计到期（deadline 由 `draw_toast` 在离开时顺延）；
        // 排队的下一条在出场副本播完后由 `promote_queued_toast` 顶上。
        if let Some(toast) = &self.overlay.toast {
            let now = Instant::now();
            if toast.is_paused() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            } else if now >= toast.expires {
                if let Some(toast) = self.overlay.toast.take() {
                    self.overlay.toast_exit = Some(ToastExit::new(toast.message, toast.kind));
                }
            } else {
                ctx.request_repaint_after(toast.expires - now);
            }
        }
    }

    /// 设置页与根页窗口尺寸同步、拖拽落盘防抖、离开设置页时消费配置脏标记。
    fn sync_panel_geometry_and_dirty_state(&mut self, ctx: &egui::Context, want_settings: bool) {
        // 设置页与根页窗口尺寸不同：按当前栈顶页帧间 diff 同步 `InnerSize`。
        // 进设置页放大、返回/出栈/清栈缩回——所有路径（Esc/Dismiss/show 复位）
        // 都经此处收口，不依赖各转换点逐一接线。
        // v4.12 D37：目标尺寸不再用固定常量——根页 = 基准/记忆值按工作区
        // clamp；设置页 = max(650×640, 根页有效尺寸) 再 clamp（work area 缺失
        // 时不 clamp）。
        if want_settings != self.window.settings_sized {
            // 尺寸 + 最小尺寸 + 参照三者由单一收口点下发（见
            // [`Self::apply_panel_geometry`]：min 先于 size，避免返回根页的
            // 收缩被上一页的最小尺寸顶住）。
            let (w, h) = self.apply_panel_geometry(ctx, want_settings);
            // v4.15 真机反馈修（2026-09-06）：程序性尺寸变化（进/出设置页）
            // 同时**重新居中**——否则移动过的窗口按原左上角缩放，移动设置页
            // 后退回再进，面板出现在移动后的位置而非默认居中位置。隐藏态
            // 不发（下次 show() 会统一居中）。
            if self.window.visible {
                crate::platform::center_on_cursor(ctx, (w, h));
            }
        }
        // v4.12 D37 补强：面板可见期间，尺寸偏离程序设定值（shown_size）持续
        // ≥500ms 即落盘。拖拽缩放由 BeginResize 原生模态循环接管、期间 egui
        // 无帧，松手后才有下一帧——计时天然从松手开始，去抖无需额外逻辑。
        // 兜底「进程被强杀（不走 hide()/托盘退出）」场景：最多丢最后 500ms
        // 的调整。设置页尺寸不参与（persist_panel_size 内部同样跳过）。
        if !want_settings {
            let cur = ctx.input(|i| i.viewport().inner_rect.map(|r| (r.width(), r.height())));
            if let Some((w, h)) = cur {
                let drifted = match self.window.shown_size {
                    Some((sw, sh)) => {
                        (w - sw).abs() > SIZE_EPSILON || (h - sh).abs() > SIZE_EPSILON
                    }
                    None => false,
                };
                if drifted {
                    let since = *self
                        .window
                        .resize_pending_since
                        .get_or_insert(Instant::now());
                    if since.elapsed() >= std::time::Duration::from_millis(500) {
                        self.persist_panel_size(ctx);
                        // 重新对齐参照：已落盘的尺寸即新的「程序已知值」，防重复触发
                        self.window.shown_size = Some((w, h));
                        self.window.resize_pending_since = None;
                    }
                } else {
                    self.window.resize_pending_since = None;
                }
            }
        }
        // 搜索引擎（2026-09-05）与扩展启停（M6 批次 6.3）配置变更：离开设置页时
        // 统一消费脏标记并全量重聚合——size-diff 收口点覆盖所有离开路径
        // （Esc / 返回按钮 / Dismiss / show 复位），逐帧勾选只触发一次。
        if !want_settings
            && (self.draft.engines_dirty || self.draft.exts_dirty || self.draft.lang_dirty)
        {
            self.draft.engines_dirty = false;
            self.draft.exts_dirty = false;
            self.draft.lang_dirty = false;
            self.restart_aggregation();
        }
    }

    /// 可见帧收尾：鼠标隐藏/光标、面板与覆盖层绘制、帧尾 chrome、材质防闪、
    /// 唤起亮窗闸门。
    fn ui_frame_tail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        prime_frame_t0: Option<Instant>,
    ) {
        // v4.11 修正：帧首判定空白区拖拽候选（不再注册占屏拖拽 widget——
        // 全屏 drag widget 会令前台控件 click 被 is_decidedly_dragging 抑制）。
        // 仅当指针落在非交互空白区才记候选，移动超阈值发 StartDrag，前台
        // 控件点击零干扰；缩放热区内则不发起拖拽（缩放优先，见 chrome_end）。
        // v4.17a：按「指针闲置」动态决定光标——静止隐藏、移动即恢复（每帧
        // 重设，因 chrome_end 会按缩放热区覆盖为 Resize 光标；守卫必须早于
        // chrome_begin 才能稳定隐藏主体区域、边缘仍显 Resize 反馈）。
        if let Some(scope) = self.window.mouse_hide.as_mut() {
            scope.apply(ctx);
        }
        let fx = crate::ui::chrome::chrome_begin(&mut self.window, ctx);
        if fx.refresh_backdrop {
            self.refresh_backdrop(ctx);
        }
        if fx.hide {
            self.hide(ctx);
        }
        self.draw_panel_frame(ui);
        self.e2e_report(); // E2E：本帧绘制完成 → 结算首屏样本（若落地发生在本帧）
        crate::ui::toast::draw_toast(&mut self.overlay, &self.view, &self.hotkeys, ctx);
        let confirm =
            crate::ui::confirm::draw_confirm(&mut self.overlay, self.view.lang_effective, ctx);
        if let Some((ext_id, params)) = confirm.invoke {
            self.dispatch_invoke(ctx, &ext_id, params);
        }
        if let Some(target) = confirm.restore_focus {
            crate::ui::confirm::restore_focus(ctx, target);
        }
        match crate::ui::context_menu::draw_context_menu(&mut self.overlay, ctx, ui) {
            crate::ui::context_menu::CtxMenuAction::None => {}
            crate::ui::context_menu::CtxMenuAction::Close => {
                self.overlay.close_ctx_menu_with_exit()
            }
            crate::ui::context_menu::CtxMenuAction::Reopen(pos) => {
                self.overlay.close_ctx_menu_with_exit();
                self.reopen_ctx_menu_at(ctx, pos);
            }
            crate::ui::context_menu::CtxMenuAction::Activate => self.activate_ctx_menu(ctx),
        }
        // 启动首帧强制隐藏：搜索框 TextEdit、结果行 hover、图标按钮会在绘制
        // 阶段把早段 `None` 覆盖成 Text/Default/PointingHand。用户真实移动前
        // 在此再压一次 `None`；移动后不再强制，控件 hover 光标恢复。
        if let Some(scope) = self.window.mouse_hide.as_mut() {
            scope.enforce_launch_hide(ctx);
        }
        // v4.10 D36：帧尾缩放热区光标覆盖 + 按下发起 BeginResize（帧尾调用
        // 让光标图标覆盖任何控件 hover 光标，如输入框 Text）。
        crate::ui::chrome::chrome_end(&mut self.window, ctx);
        // v4.7 材质切换防闪：本帧绘制/呈现完毕后递减倒计时，归零时窗口已连续
        // 呈现多个不透明帧，此时清 DWM 材质不可见（材质在不透明面板后面）。
        if self.window.backdrop_clear_countdown > 0 {
            self.window.backdrop_clear_countdown -= 1;
            if self.window.backdrop_clear_countdown == 0 {
                if let Some(hwnd) = self.window.hwnd {
                    crate::platform::apply_system_backdrop(
                        hwnd,
                        crate::platform::SystemBackdrop::None,
                    );
                }
            }
        }
        // 唤起亮窗闸门（见 `show_cloak_pending`）：本帧内容已按当前尺寸画完，
        // 记一笔；下一帧 `logic()`（此时本帧已 present）再解 cloak，用户第一眼
        // 即完整面板。未达目标尺寸则继续预约重绘，直到画满或兜底超时。
        if self.window.show_cloak_pending {
            if self.window.show_cloak_painted_frames < SHOW_CLOAK_READY_FRAMES {
                let cur = ctx.input(|i| i.viewport().inner_rect.map(|r| (r.width(), r.height())));
                let sized = match (self.window.shown_size, cur) {
                    (Some((w, h)), Some((cw, ch))) => {
                        (cw - w).abs() <= SIZE_EPSILON && (ch - h).abs() <= SIZE_EPSILON
                    }
                    // 取不到尺寸信息时不阻塞亮窗（宁可露出旧内容，也不能不显示）
                    _ => true,
                };
                // 判据（方案 §8 C1）：不再用 `IsWindowVisible`（常驻窗口下恒真），
                // 改为「本帧确实画满了目标尺寸」+「闸门仍持有 cloak」——后者保证
                // 统计的是 cloak 期间画进去的帧，而不是揭开后的旧表面帧。
                let gate_held = !self.window.cloak_supported || self.window.cloaked;
                if sized && gate_held {
                    self.window.show_cloak_painted_frames += 1;
                    if let Some(t0) = prime_frame_t0 {
                        log::debug!(
                            "[dd-gui] 唤起首帧：ui() 全程 {}ms（frames={}）",
                            t0.elapsed().as_millis(),
                            self.window.show_cloak_painted_frames
                        );
                    }
                }
            }
            ctx.request_repaint();
        }
    }
}

// v4.12 D37 尺寸纯函数单测（设计稿 G1–G4 的可量化口径）。

#[cfg(test)]
mod tests;
