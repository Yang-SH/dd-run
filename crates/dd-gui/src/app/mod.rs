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
pub(crate) mod pool;
/// N11 补缺：最近文件条目图标解析（Shell 文件类型图标后台抽取 + Root 回填）。
pub(crate) mod recent_icons;
pub(crate) mod refresh;
pub(crate) mod toast_state;
pub(crate) mod update_check;
pub(crate) mod usage;

/// bin 入口（main.rs）需要的两个跨 crate 符号（facade 再导出）。
pub use aggregate_job::{spawn_aggregation, AggregateEvent, AggregatePayload};

use crate::aggregator;
use crate::app::ctx_menu::CtxMenuExit;
use crate::app::ctx_menu::CtxMenuState;
use crate::app::e2e::E2eSample;
use crate::app::fallback_flow::FallbackFetchOutcome;
use crate::app::inline_files::{DeferredPage, InlineFileState};
use crate::app::invoke::InvokeOutcome;
use crate::app::page::PageOutcome;
use crate::app::pool::WARM_IDLE_HIDDEN_TICK;
use crate::app::refresh::RefreshState;
use crate::app::toast_state::ConfirmDialog;
use crate::app::toast_state::ConfirmExit;
use crate::app::toast_state::ToastExit;
use crate::app::toast_state::ToastState;
use crate::ext_client::ExtClient;
use crate::fast_path::FastCtx;
use crate::hotkey::HotkeyThread;
use crate::navigation::PageStack;
use crate::navigation::PageState;
use crate::robustness::CrashGuard;
use crate::tray::TrayEvent;
use crate::ui::settings_view::SettingsCategory;
use dd_ext::ExtensionSpec;
use dd_host::cache::ColdStartTimer;
use dd_host::cache::FrozenCache;
use dd_host::cache::LruWarmSet;
use dd_host::manifest::LoadedExtension;
use dd_protocol::messages::InvokeParams;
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

/// 改绑确认在途记录（「保存」/「恢复默认」发出注册请求到结果回发之间挂起）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HotkeyConfirm {
    /// 请求序号（与 [`crate::hotkey::HotkeyEvent::ReRegistered`] 的 seq 配对）。
    pub(crate) seq: u32,
    /// 候选组合（成功后才写入 settings）。
    pub(crate) mods: u32,
    /// 候选主键。
    pub(crate) vk: u32,
    /// 发起时刻（确认超时兜底：线程死亡/消息丢失时不至于永久「应用中」）。
    pub(crate) started: std::time::Instant,
}

/// 确认超时：正常回发为毫秒级；超过即视同失败（含热键线程死亡场景）。
pub(crate) const HOTKEY_CONFIRM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// C1 拆片①（dd-run-改进分析.md §3.1）：浮层状态——Toast / 确认对话框 / 右键菜单。
/// 同一时刻至多一个浮层语义位（单槽 Toast、单确认框、单菜单）。
pub(crate) struct OverlayState {
    /// Toast 提示条。
    pub(crate) toast: Option<ToastState>,
    /// F-04 出场副本：Toast 消失后 200ms 的淡出绘制（不参与交互与断言）。
    pub(crate) toast_exit: Option<ToastExit>,
    /// S-17：等待显示的 Toast 队列（单槽绘制下依次播放，后来的不覆盖前一条）。
    pub(crate) toast_queue: std::collections::VecDeque<ToastState>,
    /// 待确认的二次确认对话框。
    pub(crate) confirm: Option<ConfirmDialog>,
    /// F-04 出场副本：确认框关闭后 200ms 的淡出绘制（确认动作已在关闭瞬间执行）。
    pub(crate) confirm_exit: Option<ConfirmExit>,
    /// 打开中的右键菜单（设计稿 10B，v4.4；`None` = 关闭）。
    pub(crate) ctx_menu: Option<CtxMenuState>,
    /// F-04 出场副本：菜单关闭后 200ms 的淡出绘制（不接交互、不参与断言）。
    pub(crate) ctx_menu_exit: Option<CtxMenuExit>,
    /// 键盘触发旗标：Shift+F10 请求对选中行开菜单（D19）。行矩形只在绘制期
    /// 可得，`handle_keys` 置位、`draw_list` 在绘制选中行后消费落位。
    pub(crate) want_ctx_menu_for_selected: bool,
    /// 本帧各列表行矩形（`draw_list` 每帧重建）：菜单开着时右键另一行，全屏
    /// 捕获层会吞掉该行的 `secondary_clicked`（D19 修正），据此命中行就地重开。
    pub(crate) ctx_row_rects: Vec<(usize, egui::Rect)>,
}

/// C1 拆片②（dd-run-改进分析.md §3.1）：全局热键与捕获状态——热键线程句柄、
/// 改绑确认流（候选 / 在途 / 序号 / 行内错误）与 LL 键盘钩子捕获（B 方案）。
pub(crate) struct HotkeyState {
    /// 热键事件接收端。
    /// 热键线程句柄（M6 批次 6.3：事件接收 + 设置页更改热键后经它重注册）。
    pub(crate) hotkey: HotkeyThread,
    /// 热键捕获候选（PowerToys 式对话框，2026-09-30）：捕获期录到的组合键，
    /// **仅预览**——点「保存」走确认流成功后才写设置（真机 bug 修复：旧实现
    /// 先写设置靠单槽快照异步回滚，重试场景错位配对致「冲突第二次假成功」）。
    pub(crate) hotkey_pending: Option<(u32, u32)>,
    /// 改绑确认在途（「保存」/「恢复默认」已发出注册请求、结果未达）。
    /// `ReRegistered{seq}` 按 seq 配对：成功 → 写设置 + toast；失败/超时 →
    /// 行内报错（对话框开着）或 toast（对话框已关），**设置永不提前写入**。
    pub(crate) hotkey_confirm: Option<HotkeyConfirm>,
    /// 改绑请求序号计数器（发号器；0 保留给启动注册结果）。
    pub(crate) hotkey_seq: u32,
    /// 最近一次改绑确认失败（对话框内红色占用提示行依据；发起新确认时清除）。
    pub(crate) hotkey_apply_failed: bool,
    /// 热键捕获模式（设置页「更改」后开启：下一组合键被拦截为新热键）。
    pub(crate) hotkey_capturing: bool,
    /// B 方案（2026-09-29）：捕获期的 LL 键盘钩子守卫（Drop 卸载）。
    pub(crate) capture_hook: Option<crate::platform::capture_hook::CaptureHookGuard>,
    /// 捕获钩子事件端（`Ready` / `Failed` / `Combo` / `Cancel`）；
    /// `None` = 钩子不可用（回落 egui 基础捕获路径）。
    pub(crate) capture_rx:
        Option<std::sync::mpsc::Receiver<crate::platform::capture_hook::CaptureEvent>>,
    /// 捕获开始时刻（`CAPTURE_TIMEOUT` 超时兜底）。
    pub(crate) capture_started: Option<std::time::Instant>,
    /// v3：钩子 Failed 后置位——设置页捕获提示切红色降级口径
    /// （基础捕获不支持 Win / Ctrl+Esc 等系统组合；Alt+Space 由捕获期
    /// 临时接管热键兜底，见 `HotkeyThread::capture_sink`）。
    pub(crate) capture_failed: bool,
    /// R-15：全局热键**未注册**（启动注册失败 / 热键线程死亡）——设置页
    /// 热键卡「未注册」徽标与错误 toast 的依据；重注册成功后复位。
    pub(crate) hotkey_unregistered: bool,
    /// N17：命令热键槽批量注册 generation（发号器；配对回发事件）。
    pub(crate) slots_generation: u32,
    /// N17：捕获目标（slot 0 面板热键 / 命令槽新绑定——捕获模态共用）。
    pub(crate) capture_target: CaptureTarget,
    /// N17：命令槽绑定对话框的关键词选择缓冲（ComboBox 选中项主关键词）。
    pub(crate) command_slot_keyword: String,
    /// N17：命令槽绑定行内错误（校验失败原因；成功绑定/取消时清除）。
    pub(crate) command_slot_err: Option<String>,
    /// A-6/A-05：捕获对话框打开前持有焦点的控件（关闭后归还）。
    pub(crate) capture_focus_return: Option<egui::Id>,
    /// A-6/A-05：捕获对话框已做首帧焦点初始化（首帧把焦点交给「保存」）。
    pub(crate) capture_focus_init: bool,
    /// A-6/A-05：待归还焦点——`end_hotkey_capture` 置位、`draw_panel` 消费。
    pub(crate) focus_restore: Option<egui::Id>,
}

/// N17：捕获目标——捕获模态共用，保存按目标路由（slot 0 走 seq 确认流、
/// 命令槽走校验 + 槽位同步）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CaptureTarget {
    /// 面板唤起热键（slot 0，既有路径）。
    #[default]
    Slot0,
    /// 命令热键槽新绑定（N17）。
    CommandSlot,
}

/// C1 拆片③（dd-run-改进分析.md §3.1）：设置草稿——宿主设置本体、离开设置页
/// 消费的各类脏标记（engines / exts / lang）、设置页各输入缓冲与行内错误、
/// 两步确认武装位与左栏栏目。
pub(crate) struct SettingsDraft {
    /// R-17：设置保存失败已提醒过（**每会话至多一次**）——不可写目录下所有
    /// 修改「看似成功」、重启回滚，首次失败弹一次错误 toast 后不再重复轰炸；
    /// 会话内不复位（恢复可写后的修改本就会成功，无需再提示）。
    pub(crate) settings_save_warned: bool,
    /// 扩展启停脏标记：离开设置页时与 engines_dirty 一起触发重聚合。
    pub(crate) exts_dirty: bool,
    /// M5 批次 4.0：宿主本地设置（当前仅主题偏好；启动加载、设置页改选即存）。
    pub(crate) settings: crate::settings::Settings,
    /// 搜索引擎配置脏标记：设置页改动置位，**离开设置页**时消费并全量重聚合
    /// （websearch 进程须以新环境变量重启，逐帧开关勾选只聚合一次）。
    pub(crate) engines_dirty: bool,
    /// 生效语言脏标记（批次 D，2026-09-06）：设置页切换语言置位，**离开设置页**时
    /// 消费并全量重聚合——扩展进程须以新 `DDRUN_LANG` 环境变量重启才能生效
    /// （GUI 文字当帧即变，扩展文案随下次进程重生生效，语义一致）。
    pub(crate) lang_dirty: bool,
    /// 设置页「添加搜索引擎」输入缓冲与校验错误（绘制层状态跨帧存活）。
    pub(crate) engine_url_buf: String,
    pub(crate) engine_add_err: Option<String>,
    /// 索引范围下拉的**待应用**选择（2026-12-08）：Custom 需点「应用」且校验
    /// 通过才写入 `settings.index_scope`；三个预设档选择即生效。
    pub(crate) index_scope_ui: crate::settings::IndexScope,
    /// 自定义索引根输入缓冲（`; ` 连接；仅 UI 使用，落盘走 `settings.index_roots`）。
    pub(crate) index_roots_buf: String,
    /// 自定义索引根校验错误（`None` = 无错误）。
    pub(crate) index_roots_err: Option<crate::settings::IndexRootsError>,
    /// 设置页「自定义命令」卡的输入缓冲、类型选择与校验错误（N1，2026-10-04；
    /// 绘制层状态跨帧存活）。
    pub(crate) custom_title_buf: String,
    pub(crate) custom_keyword_buf: String,
    pub(crate) custom_target_buf: String,
    /// 目标类型下拉选择：0 = URL / 1 = 本地路径。
    pub(crate) custom_kind_idx: usize,
    pub(crate) custom_add_err: Option<String>,
    /// N2（2026-10-04）：扩展卡 apps 行内「设置」入口展开态 + 屏蔽名单
    /// 输入缓冲（绘制层状态跨帧存活，不落盘）。
    pub(crate) apps_cfg_open: bool,
    pub(crate) apps_blocklist_buf: String,
    /// N5（2026-10-04）：「导入并覆盖」两步确认武装置位（同
    /// `appearance_reset_armed` 范式：5s 未确认自动撤销）。
    pub(crate) settings_import_armed: Option<std::time::Instant>,
    /// 加固②：备份环一键恢复的两步武装确认时刻（同 import armed 口径）。
    pub(crate) backup_restore_armed: Option<std::time::Instant>,
    /// N18：片段添加表单缓冲（名称 / 关键词 / 多行正文）与行内错误。
    pub(crate) snippet_name_buf: String,
    pub(crate) snippet_keyword_buf: String,
    pub(crate) snippet_text_buf: String,
    pub(crate) snippet_err: Option<String>,
    /// T9：背景图卡路径输入缓冲（绘制层状态跨帧存活，不落盘；reset / 导入
    /// 在 apply 链内同步）。
    pub(crate) bg_path_buf: String,
    /// T9：背景图卡错误行（路径不存在等，UI 操作时置位、成功后清除）。
    pub(crate) bg_err: Option<String>,
    /// 设置页左栏当前栏目（§08 v4.6 D27）：纯视图状态、不落盘；
    /// `open_settings` 每次进入重置为「外观」（B5）。
    pub(crate) settings_category: SettingsCategory,
}

/// C1 拆片④（dd-run-改进分析.md §3.1）：UI 视图状态——页面栈、图标/背景纹理
/// 缓存、剪贴板工作线程通道、生效语言、E2E 计时与刷新调度。
pub(crate) struct UiViewState {
    /// 页面栈：栈底为 Root（首屏聚合），其上为嵌套页。
    pub(crate) stack: PageStack,
    /// path 图标纹理缓存：路径 → TextureHandle（每路径只读盘+解码一次，
    /// 避免列表每次重绘都重复 I/O 与解码——设计稿 04"按路径缓存 textureId"）。
    pub(crate) icon_cache: HashMap<String, (egui::TextureHandle, bool)>,
    /// Path 图标读盘/解码失败的负缓存（路径集）：失败只报一次 + 回落占位 glyph，
    /// 否则每帧重读盘 → eprintln 刷屏（真机 2026-09-05 反馈）。
    pub(crate) icon_failed: HashSet<String>,
    /// 默认图标档纹理缓存（2026-12-11）：字形码位 → 已建纹理，见
    /// [`crate::ui::fluent`]。与 `icon_cache` 分开存放：键是码位而非路径，
    /// 且只有宿主内置的那几张（≤ 8 张、单张 < 2 KB），隐藏帧不清空。
    pub(crate) fluent_glyph_cache: HashMap<char, egui::TextureHandle>,
    /// R-07：剪贴板常驻工作线程——请求发送端（线程创建失败时 `None`，
    /// `host/set_clipboard` 降级不可用）与结果接收端（`poll_clipboard_results`
    /// 消费 → toast 反馈）。
    pub(crate) clipboard_tx: Option<std::sync::mpsc::Sender<clipboard_worker::ClipboardRequest>>,
    pub(crate) clipboard_rx: Receiver<clipboard_worker::ClipboardOutcome>,
    /// 2026-12-22：宿主「打开」动作常驻工作线程——请求发送端（线程创建失败时
    /// `None`，调用方直接提示失败）与结果接收端（`poll_open_worker` 消费 →
    /// 失败时重新唤起面板 + 对应 toast）；`open_worker_pending` = 已入队未回结果
    /// 数（>0 时 `logic()` 预约 30ms 重绘驱动轮询，归零即停）。
    pub(crate) open_worker_tx: Option<std::sync::mpsc::Sender<open_worker::OpenRequest>>,
    pub(crate) open_worker_rx: Receiver<open_worker::OpenOutcome>,
    pub(crate) open_worker_pending: usize,
    /// T9（2026-10-05）：背景图纹理缓存（(路径, mtime) 门控 + 解码失败负缓存，
    /// 见 `ui::backdrop_image::BackdropImageCache`）。
    pub(crate) backdrop_cache: crate::ui::backdrop_image::BackdropImageCache,
    /// `items_changed` 合并刷新调度。
    pub(crate) refresh: Option<RefreshState>,
    /// 嵌套页**页内二次输入**的去抖调度：query 变化时记录到期时刻，到期后
    /// `tick_refresh` 用当前页 query 重新拉 `get_items`（v3.3：边打边搜）。
    /// `None` = 无待拉取；`Some(t)` = 在 `t` 之后拉取。仅在嵌套页输入非空时调度。
    pub(crate) page_query_debounce: Option<Instant>,
    /// E2E 首屏计时（A-33-05 感知指标，见 [`crate::app::e2e`]）：页内 query
    /// 最后一次输入变化的时刻（`panel.rs` 变化检测 / 带词进页回填）。
    pub(crate) e2e_input_at: Option<Instant>,
    /// E2E：最近一次 `get_items` 真实分派时刻（busy / 熔断 gate 之后）。
    pub(crate) e2e_dispatch_at: Option<Instant>,
    /// E2E：已落地、待本帧绘制完成即结算的样本（`e2e_report` 帧尾消费）。
    pub(crate) e2e_pending: Option<E2eSample>,
    /// T5（2026-09-20）：「恢复默认外观」两步确认的武装时刻——`Some` 且 5s 内
    /// 显示「确认重置」，超时自动撤销（避免误触一次性重置外观）。
    pub(crate) appearance_reset_armed: Option<Instant>,
    /// v4.13 D38：当前生效语言（`settings.lang` 为 FollowSystem 时已按系统
    /// UI 语言解析为具体语言，见 [`PaletteApp::resolve_lang`]）。设置页切换经
    /// `apply_lang` 更新——egui immediate mode 下一帧全量重绘即生效。
    pub(crate) lang_effective: crate::settings::Lang,
    /// §5.1：使用频次排序快照（`pool.usage` 的不可变投影）。Root 列表重建
    /// （聚合到达）/ 记录 / 重置后经 `sync_usage_index` 重新注入 `PanelState`。
    pub(crate) usage_scores: Option<crate::usage::UsageScores>,
    /// §5.2：检查更新结果接收端（`Some` = 检查在途；结果消费后置 None）。
    pub(crate) update_rx: Option<Receiver<crate::update_check::UpdateStatus>>,
    /// O17：最近一次检查到的可用新版本（`Available` 态留存，关于卡「下载新版」
    /// 按钮数据源；`UpToDate` / `Failed` 消费时清空）。
    pub(crate) update_available: Option<String>,
    /// O17：更新下载在途（curl 后台线程；期间关于卡不渲染下载按钮）。
    pub(crate) update_downloading: bool,
    /// N20：搜索历史（history.json 装载；去重置顶、上限 50）。
    pub(crate) search_history: Vec<String>,
    /// N20：历史回填游标（`Some(i)` = 当前框内容来自 `search_history[i]`；
    /// 用户手输或隐藏即失效）。Ctrl+↑ = 更旧（i+1）、Ctrl+↓ = 更新（i-1，
    /// 越过最新回空框）。
    pub(crate) history_nav: Option<usize>,
}

/// C1 拆片⑤（dd-run-改进分析.md §3.1）：扩展池——聚合通道与进行态、保活客户端、
/// 扫描清单、信任判定、in-process 规格、LRU 保活集、冷启动计时、在途请求、
/// 崩溃熔断、fallback 轮与磁盘桩缓存。
pub(crate) struct ExtPool {
    /// R-03：已对哪些扩展弹过「入站队列溢出」toast——每扩展每会话至多一次
    ///（连续溢出只刷日志不重复轰炸；与 settings_save_warned 同口径）。
    pub(crate) overflow_warned: HashSet<String>,
    /// N11：Recent 枚举 30 s 门控快照（空查询首屏「最近文件」分组）。
    pub(crate) recent_cache: Option<(Instant, Vec<crate::aggregator::RecentEntry>)>,
    /// N11 补缺：最近文件条目图标解析器（Shell 文件类型图标 → PNG 落盘缓存；
    /// 未命中时后台单线程抽取，结果由 `poll_recent_icons` 原地回填 Root 列表）。
    pub(crate) recent_icons: recent_icons::RecentIconResolver,
    /// 首屏聚合事件接收端（C2 三段式流：Meta → Ext×N → Done）。
    pub(crate) aggregate_rx: Option<Receiver<AggregateEvent>>,
    /// 聚合是否仍在进行（列表区显示加载态——C2 起仅**零项期**显示骨架，
    /// 部分结果到达即画列表）。
    pub(crate) aggregating: bool,
    /// 最近一次首屏聚合发起时刻；首次聚合缺值时由完成阶段补写。
    /// 用于聚合耗时观测，不参与 N15 刷新门控。
    pub(crate) aggregation_started_at: Option<Instant>,
    /// 最近一次首屏聚合完成时刻。N15 以此对齐 Apps 枚举完成时刻，
    /// 避免宿主早于扩展 30 秒窗口触发重聚合、实际跳过枚举而需再次唤起。
    pub(crate) aggregation_completed_at: Option<Instant>,
    /// C2：本轮流式聚合已到达的扩展结果（Meta 起清零、Done 后释放；
    /// 每次到达以其为源全量重跑 flatten 重建 Root 列表）。
    pub(crate) arrived: Vec<aggregator::ExtItems>,
    /// 2026-12-10 真机反馈（唤起时列表先只剩「计算器」再刷成整表）：**刷新轮**
    /// （列表已有上一轮的完整内容）逐扩展到达时不重建列表——屏幕继续显示旧表
    /// 且照常可交互，Done 时一次性换新。冷启动（列表为空）仍走逐项流式。
    pub(crate) refresh_coalesce: bool,
    /// 扩展源状态（健康检查/LRU 复热逻辑用；**页脚不再展示**，用户决策 2026-09-04）。
    pub(crate) sources: Vec<aggregator::SourceSummary>,
    /// 保活客户端：`(扩展 id, 客户端)`。发起请求时 take、结果归还，
    /// 保证同一扩展同一时刻最多 1 个 in-flight 请求（协议 §4 串行化）。
    /// M9：可能是内置 in-process 客户端（无子进程）或第三方子进程客户端。
    pub(crate) processes: Vec<(String, ExtClient)>,
    /// 已扫描扩展（含 manifest frozen/entry），供桩复热 spawn（M3）。
    /// M9：内置扩展条目也在其中（元数据/展示用；其 `command` 为名义路径）。
    pub(crate) exts: Vec<LoadedExtension>,
    /// S-05 信任判定表（`id → 判定`）：设置页据此渲染来源标识与「待批准 / 已阻止」，
    /// 面板页脚据此给出待批准提示。**全集**（含未获信任者）。
    pub(crate) trust: HashMap<String, dd_host::trust::Assessment>,
    /// S-05 信任台账读取状态（`Corrupt` → 设置页给出可操作提示，不静默）。
    pub(crate) ledger_state: dd_host::trust::LedgerState,
    /// R-20：解析失败的清单（路径, 原因）——扩展卡顶部警告行（只读、不可
    /// Retry）。仅 `SkipReason::is_error()` 条目；重聚合整体替换。
    pub(crate) skipped_manifests: Vec<(String, String)>,
    /// S-05：是否已就「待批准」提示过一次（每次运行至多一次，避免反复打扰）。
    pub(crate) pending_notified: bool,
    /// M9：内置 in-process 规格表（`id → ExtensionSpec`）——复热链路据此重建
    /// 内置客户端（`ExtClient::open_builtin`），不依赖 `exts` 里的名义 exe 路径。
    pub(crate) inproc_specs: HashMap<String, ExtensionSpec>,
    /// M3 LRU 保活集（容量 = `settings.warm_capacity`，N4 起可配置 1–16、
    /// 默认 8）：超容驱逐 → close + 命令回落 stub（A7）。
    pub(crate) lru: LruWarmSet,
    /// M3 冷启动计时（A2 实测：`spawn_start` → 首屏数据就绪）。
    pub(crate) cold: ColdStartTimer,
    /// 有请求在途（进程被 take / 桩复热线程未回）的扩展 id——防止同扩展二次并发。
    pub(crate) inflight: HashSet<String>,
    /// 最近一次 `invoke` 的命令 id（`Confirm` 重发时用）。
    pub(crate) last_command_id: Option<String>,
    /// 后台 `invoke` 结果接收端。
    pub(crate) invoke_rx: Option<Receiver<InvokeOutcome>>,
    /// 最近一次发起的 `invoke` 完整参数（Confirm 重发时沿用其 sender/context，
    /// 仅补 `confirmed=true`，见 `result::pending_confirm_for` 与协议 §8.3）。
    pub(crate) last_invoke: Option<InvokeParams>,
    /// 后台 `get_items` 结果接收端。
    pub(crate) page_rx: Option<Receiver<PageOutcome>>,
    /// M4：连续崩溃保护状态机（协议 §11）——键 = 扩展清单 id。
    pub(crate) crash_guards: HashMap<String, CrashGuard>,
    /// M4 宿主 fallback 轮：兜底模板缓存与渲染状态（协议 §6.2）。
    pub(crate) fallback_store: crate::fallback::FallbackStore,
    /// 后台 `fallback_commands` 拉取结果接收端（`Some` = 有拉取在途）。
    pub(crate) fallback_rx: Option<Receiver<FallbackFetchOutcome>>,
    /// 磁盘桩缓存（聚合用；设置页搜索引擎变更触发重聚合时复用）。
    pub(crate) cache: Option<FrozenCache>,
    /// §5.1：使用频次表（`usage.json` 权威副本）。进程内权威 = 本字段；
    /// `PanelState` 只持有 [`crate::usage::Usage::scores`] 快照参与排序。
    pub(crate) usage: crate::usage::Usage,
    /// 根页内联文件搜索结果调度状态（复用池内文件搜索客户端）。
    pub(crate) inline_files: InlineFileState,
    /// Ctrl+F 文件页请求在内联查询在途时的延迟补发槽（单槽）。
    pub(crate) deferred_page: Option<DeferredPage>,
}

/// C1 拆片⑥（dd-run-改进分析.md §3.1）：窗口状态——可见性/焦点、托盘通道、
/// 隐藏与拖拽时序、DWM 材质、chrome、原生缩放/尺寸记忆与指针选择接管。
pub(crate) struct WindowState {
    /// 托盘事件接收端（设计稿 10C：Toggle / OpenSettings / Exit）。
    pub(crate) tray_events: Receiver<TrayEvent>,
    /// 托盘 Toggle 点击在途旗标（tray.rs 置位 / 本模块消费后复位）：
    /// 失焦自动隐藏遇旗标跳过一次，避免「闪黑又展示」竞态（真机 2026-09-05）。
    pub(crate) tray_click_flag: Arc<AtomicBool>,
    /// 隐藏当帧是否仍需绘制面板内容一次（**首帧隐藏收尾**标记）。
    ///
    /// eframe 0.36 每帧先 clear + present 再跑应用逻辑；隐藏期若 `ui()` 直接
    /// 早返回，present 的就是纯色底（暗色主题下 = 黑）。`hide()` 置位后，
    /// 下一帧仍绘制一次真实面板内容（不做交互处理）——这也是「就绪帧」的
    /// 唯一绘制时机；画完才做图标纹理释放 + 工作集修剪（内存口径不变）。
    pub(crate) paint_hide_frame: bool,
    /// 唤起亮窗闸门（`DWMWA_CLOAK`）——**仅 fallback 路径使用**（方案 §4.4）。
    ///
    /// 常驻窗口方案下窗口自首帧起一直 `WS_VISIBLE`，显隐只切 cloak；正常
    /// 唤起由热键线程走快速路径（P1），本闸门只在「没有有效就绪帧 / 尺寸
    /// 不符 / cloak 调用失败」时兜底：保持 cloak on → 画满一帧 → 再解开。
    ///
    /// 缘起（真机 2026-12-07「启动后有一瞬间白色空白面板」）：eframe 0.36 每帧
    /// 先 `paint_and_update_textures`（present）再 `handle_viewport_output`（应用
    /// 视口命令），同帧 `Visible+InnerSize` 会先亮出未绘制的表面（实测 220ms
    /// 均匀灰白）。
    pub(crate) show_cloak_pending: bool,
    /// 已按目标尺寸画满的帧数（`logic()` 据此解 cloak）。
    ///
    /// 判据已从 `IsWindowVisible` 换成「本帧确实画满目标尺寸」：常驻窗口下
    /// 前者恒真，统计会失真（见方案 §8 C1）。
    pub(crate) show_cloak_painted_frames: u8,
    /// cloak 起始时刻：兜底截止，杜绝「解不开 → 面板永不出现」。
    pub(crate) show_cloak_since: Instant,
    /// DWM cloak 是否可用（首帧一次探测）。`false` = 本机 DWM 不支持 cloak
    /// （极老系统/特殊策略）→ **回退旧 `ViewportCommand::Visible` 显隐路径**，
    /// 行为与 v0.3 一致（方案 §7 #12）。
    pub(crate) cloak_supported: bool,
    /// `DDRUN_LEGACY_HIDE=1`（方案 §11 运行时回滚）：整体走旧 `Visible` 显隐，
    /// 等价于「cloak 不可用」分支，但不做 cloak 探测、不做首帧显形调用。
    /// 进程启动读一次（`PaletteApp::new`），运行期不可变。
    pub(crate) legacy_hide: bool,
    /// `DDRUN_STAY_VISIBLE=1`（2026-12-15 调试/自动化开关）：面板常驻可见——
    /// `show()` 不挂 cloak 亮窗闸门（立即 cloak off），失焦也不自动隐藏。
    /// 进程启动读一次（`PaletteApp::new`），运行期不可变。见
    /// [`stay_visible_from_env`] 的取舍说明。
    pub(crate) stay_visible: bool,
    /// 应用侧期望的 cloak 状态（真 = 对 DWM 隐藏）。`logic()` 每秒读回校验一次。
    pub(crate) cloaked: bool,
    /// 首次 `ui()` 是否已完成「cloak + 一次性 SW_SHOWNOACTIVATE」。
    pub(crate) shown_once: bool,
    /// `DWMWA_CLOAK` 读回是否可用（非文档化 API）：一旦不可用即永久跳过校验。
    pub(crate) cloak_readback_ok: bool,
    /// cloak 读回校验的上次时刻（1Hz 节流）。
    pub(crate) cloak_check_at: Option<Instant>,
    /// 就绪帧尺寸（物理像素）：上次隐藏期绘制的「下次唤起该看到的那一帧」。
    /// P0 仅登记与日志；P1 快速路径以它做尺寸准入判定（方案 D3/D4）。
    pub(crate) ready_frame: Option<(u32, u32)>,
    /// 隐藏期需要重绘就绪帧（`hide()` 末尾或隐藏期外观变更时置位）。
    pub(crate) ready_dirty: bool,
    /// 与热键线程共享的快速路径上下文（§6.3）。
    pub(crate) fast: Arc<FastCtx>,
    /// 外观指纹（主题/高对比度/密度/材质/透明度/背景图/DPI）：变化即递增
    /// `READY_EPOCH` 并作废就绪帧（D6 的全部写点统一挂在这里）。
    pub(crate) appearance_fp: u64,
    /// 本次 `hide()` 是否来自扩展 `Hide`（保留状态）：影响外观复位与
    /// `reset_on_show`，必须在 `hide()` 之前置位（`hide_keep_state`）。
    pub(crate) keep_state_on_next_show: bool,
    /// `show()` 之前的系统前台窗口：`hide()` 时归还前台用（cloak 不改变焦点，
    /// 不补这一步用户按 Esc 后键盘输入会落到隐形窗口里）。
    pub(crate) foreground_before_show: Option<isize>,
    /// 最近一次「失焦自动隐藏」的时刻。托盘 Toggle 到达时若面板刚因失焦隐藏
    /// （<300ms，即本次托盘点击夺焦抢先触发），隐藏意图已由失焦路径完成，
    /// 维持隐藏不再 show——兜底鼠标按下（夺焦）早于抬起（WM_LBUTTONUP）的时序。
    pub(crate) last_focus_loss_hide: Option<Instant>,
    /// 窗口是否可见。
    pub(crate) visible: bool,
    /// 下次显示时请求 FilterBox 获得焦点。
    pub(crate) want_focus: bool,
    /// 是否已经取得过窗口焦点（用于失焦隐藏的防误触）。
    pub(crate) ever_focused: bool,
    /// 鼠标上一帧悬停的行索引。仅当本帧悬停行与它**不同**时才接管选中，
    /// 静止不动的鼠标不再每帧抢占键盘（Tab/↓）选中——修复鼠标/键盘选择互相干扰。
    pub(crate) last_hovered_index: Option<usize>,
    /// 鼠标上一帧的指针屏幕坐标。**仅当本帧指针位置与它不同（鼠标真正移动）
    /// 时才允许 hover 接管选中**——区分「键盘滚动使内容从静止鼠标下方滑过」
    /// 与「鼠标主动移到别的行」，修复「一直按 ↑ 滚到顶部时被鼠标抢回鼠标所在行」。
    pub(crate) last_pointer_pos: Option<egui::Pos2>,
    /// 选中项是否需要滚动跟随（`scroll_to_me`）。键盘导航（↑↓/Tab）置 true；
    /// 鼠标 hover/点击驱动选中置 false——鼠标滑到边缘半可见行时若仍滚动，
    /// 内容会在静止的指针下移动、高亮与光标错位一格（"不跟手"）。
    pub(crate) scroll_follow: bool,
    /// 键盘导航可见性（A-4/A-01）：键盘移动选中置 true、指针点选/文本输入
    /// 清零；驱动列表选中行的焦点环绘制。**不 request_focus**——根页搜索框
    /// 必须持续持有输入焦点，否则按一次 `↓` 后无法继续键入过滤。
    pub(crate) keyboard_nav_visible: bool,
    /// 键盘是否「主导」当前交互（2026-12-11 真机反馈：键盘 ↓ 移走后，静止指针
    /// 所在行仍带 hover 高亮，看起来像两行同时选中）。
    ///
    /// 规则：指针本帧真实移动 → false（交还鼠标）；否则有按键按下 → true。
    /// 为 true 时列表行**不画 hover 填充与 hover tooltip**，只保留选中行的高亮
    /// 与焦点环；鼠标一动立刻恢复常驻 hover。
    pub(crate) keyboard_leading: bool,
    /// 设置页首次绘制时把焦点交给当前栏目导航项（A-5/A-02）。`open_settings`
    /// 置位、`draw_settings` 首帧取走——避免每帧重复抢焦点。
    pub(crate) settings_focus_pending: bool,
    /// 用户主动唤起复位后，列表下一次实际绘制时**立即**把滚动偏移清零。
    ///
    /// egui `ScrollArea` 状态按 widget Id 跨隐藏周期持久化；若仅靠选中项
    /// `scroll_to_me`，会从上次底部偏移**带动画**滚回顶部（真机反馈
    /// 2026-12-03：「滚到底部关闭再打开会从下面滚到上面」）。show 复位时置位，
    /// `draw_list` 首次绘制取走并 `vertical_scroll_offset(0.0)`，首帧即顶部。
    pub(crate) scroll_reset_instant: bool,
    /// 下次 `show()` 是否复位查询与选中：用户主动隐藏（Esc/热键/失焦）为 true
    /// （M1 清单第 10 项）；扩展 `Hide`（保留状态，协议 §8.3）置 false；
    /// 扩展 `Dismiss`（关闭）已清空状态，保持 true 无碍。
    pub(crate) reset_on_show: bool,
    /// 主面板窗口 Win32 HWND（v4.7 D31：DWM 材质调用句柄；首个 ui 帧捕获一次，
    /// 非 Win32 平台保持 None → 材质功能静默不可用、回退不透明）。
    pub(crate) hwnd: Option<isize>,
    /// 材质当前是否已成功生效（面板底为浓淡层）。驱动 `clear_color` 与
    /// panel_fill 浓淡注册；失败回退时保持 false，视觉与 v4.6 一致。
    pub(crate) backdrop_active: bool,
    /// DWM 着色/描边最近一次应用的主题明暗（`set_immersive_dark` +
    /// `DWMWA_BORDER_COLOR`，见 `apply_dwm_theme`）。`None` = 材质未生效或未应用。
    /// `sync_backdrop_theme` 每帧比对它，运行期主题明暗变化时重写 DWM 属性
    /// （2026-12-22：跟随系统主题切换后暗色面板残留亮色白框）。
    pub(crate) dwm_dark: Option<bool>,
    /// 材质切换防闪倒计时（v4.7 真机反馈）：切到「无材质」时置 3，`ui()` 末尾
    /// 逐帧递减，归零时才向 DWM 清材质——保证清材质发生时窗口已呈现≥2 帧
    /// 不透明面板，消除「一瞬透明」闪烁。
    pub(crate) backdrop_clear_countdown: u32,
    /// M3/M4（2026-09-13）：窗口 chrome（圆角 + 禁过渡）是否已应用——HWND
    /// 捕获后由 `refresh_backdrop` 一次性设置（属性幂等，旗标避免重复发送）。
    pub(crate) chrome_applied: bool,
    /// 当前窗口是否已按设置页尺寸调整（帧间 diff，仅在进/出设置页时发
    /// `InnerSize`，避免每帧塞 ViewportCommand）。
    pub(crate) settings_sized: bool,
    /// v4.10 D36：原生缩放模态循环在途（`BeginResize` 后 winit 捕获事件
    /// 循环，egui 收不到输入；`primary_down()==false` 首帧清除，见
    /// `ui/chrome.rs`）。v4.12 扩展：也覆盖 `StartDrag` 窗口拖动模态循环。
    pub(crate) native_resize: bool,
    /// v4.16 真机修复（拖拽后面板空白）：原生模态循环开始时刻。winit 吞掉
    /// 左键释放的极端场景下旗标永不清除（上游 winit #2192/#2999 一类）→
    /// chrome 永久禁用；超 3s 由 `chrome_begin` 强制清除兜底。
    pub(crate) native_resize_since: Option<Instant>,
    /// v4.16 真机修复（拖拽后面板空白）：模态循环在途时被推迟的 hide
    /// （`Visible(false)` 在 SC_MOVE 循环内会被 Windows 静默忽略 → 应用态
    /// 与 OS 态脱钩）；循环结束后由 `chrome_begin` 补执行。
    pub(crate) hide_pending: bool,
    /// v4.16 真机修复（拖拽后面板空白）：面板「应用态打开」共享旗标——
    /// 看门狗线程仅在其为真期间 1Hz 强制重绘（自愈模态循环内 present
    /// 失败遗留的空白表面）；隐藏期间零唤醒。
    ///
    /// 常驻窗口方案（2026-12-07）起它同时是热键线程判断「当前是否已打开」
    /// 的唯一真相：`show()` 置 true、`hide()` 置 false（旧实现只在自愈块里
    /// 写过 true，看门狗实际从未工作——方案 D1 的修复点）。
    pub(crate) panel_open: Arc<AtomicBool>,
    /// v4.11 修正：拖拽候选起点。在「空白区」按下主键时记录起点，指针移动
    /// 超过阈值后发 `StartDrag`；落在前台交互控件或缩放热区时不记录，从而
    /// 不与控件 click 争夺 press（避免全屏 drag widget 抢占导致 click 被
    /// `is_decidedly_dragging` 抑制）。`None` = 当前无待定拖拽。
    pub(crate) drag_candidate: Option<egui::Pos2>,
    /// 面板显示期间的鼠标隐藏守卫（v4.17 亚克力体验优化）：`Some` = 面板已
    /// 显示且鼠标已隐藏；`None` = 面板未显示或已释放。`show()` 构造并 `Some`，
    /// `hide()` `take()` 触发 `Drop` 调 `set_cursor_visible(true)` 恢复可见。
    pub(crate) mouse_hide: Option<crate::platform::MouseHideScope>,
    /// v4.12 D37：最近一次 `show()` 时程序设定的窗口逻辑尺寸（根页或设置页，
    /// 随栈顶而定）。`persist_panel_size` 以此判定「用户真拉伸了」——只有当前
    /// 尺寸偏离它（> [`SIZE_EPSILON`]）才把偏离值落盘为记忆，防止小屏 clamp 的
    /// 程序尺寸被误存为用户记忆。
    pub(crate) shown_size: Option<(f32, f32)>,
    /// v4.12 D37：最近一次 `show()` 取到的光标所在屏工作区尺寸（逻辑点；
    /// 取不到为 `None`）。`ui()` 的 settings_sized diff 收口点按它动态计算
    /// 根页/设置页目标尺寸（不再用固定常量）。
    pub(crate) last_work_area: Option<(f32, f32)>,
    /// v4.12 D37 补强：面板可见期间尺寸偏离程序设定值的起始时刻（去抖）。
    /// 持续偏离 ≥500ms 即落盘（拖拽缩放期间原生模态循环无 egui 帧，松手
    /// 后才开始计时——天然去抖）。兜底强杀进程不走 hide() 的丢档场景。
    pub(crate) resize_pending_since: Option<Instant>,
}

pub struct PaletteApp {
    /// 浮层状态（Toast / 确认对话框 / 右键菜单）。
    pub(crate) overlay: OverlayState,
    /// 全局热键与捕获状态。
    pub(crate) hotkeys: HotkeyState,
    /// 设置草稿（设置本体 + 脏标记 + 设置页输入缓冲）。
    pub(crate) draft: SettingsDraft,
    /// UI 视图状态（页面栈 / 纹理缓存 / 生效语言 / 刷新调度）。
    pub(crate) view: UiViewState,
    /// 扩展池（聚合 / 保活客户端 / 信任 / 熔断 / fallback / 桩缓存）。
    pub(crate) pool: ExtPool,
    /// 窗口状态（可见性 / 焦点 / 托盘 / 材质 / 尺寸记忆）。
    pub(crate) window: WindowState,
    /// A-06：上次系统 HC 轮询的 egui 时间（秒）；1Hz 节流。
    pub(crate) hc_poll_at: f64,
    /// P2-4/N14：IME 是否处于**组词态**（跨帧）。egui 只给 `Ime` 事件、不给状态，
    /// 故由 `handle_keys` 每帧归并 Preedit/Commit 维护；`Ctrl+数字` 等「组词中按
    /// 修饰键」的帧里没有任何 Ime 事件，必须靠这个状态而不是单帧事件来守卫。
    pub(crate) ime_composing: bool,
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
        mix(s.background_image_path.is_some() as u64);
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
        // FollowSystem 在此一次性解析为具体语言（每帧取用零探测开销）。
        let lang_effective = Self::resolve_lang(&settings);
        // R-07：剪贴板常驻工作线程（随 app 生命周期；创建失败降级见模块文档）
        let (clipboard_tx, clipboard_rx) = clipboard_worker::spawn();
        // 2026-12-22：宿主「打开」动作常驻工作线程（ShellExecuteW / 浏览器移出 UI 线程）
        let (open_worker_tx, open_worker_rx) = open_worker::spawn();
        // `settings` 值移入 draft 前先取 warm_capacity（LruWarmSet 容量）。
        let warm_capacity = settings.warm_capacity;
        // 2026-12-08 索引范围：`draft` 是结构体字面量，字段间不能插 `let`，
        // 待应用值与输入缓冲必须在 `Self {` 之前算好。
        let index_scope_ui = settings.index_scope;
        let index_roots_buf = settings.index_roots.join("; ");
        Self {
            hotkeys: HotkeyState {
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
            },
            draft: SettingsDraft {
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
            },
            pool: ExtPool {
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
                lru: LruWarmSet::new(warm_capacity as usize),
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
            },
            window: WindowState {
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
            },
            overlay: OverlayState {
                toast: None,
                toast_exit: None,
                toast_queue: std::collections::VecDeque::new(),
                confirm: None,
                confirm_exit: None,
                ctx_menu: None,
                ctx_menu_exit: None,
                want_ctx_menu_for_selected: false,
                ctx_row_rects: Vec::new(),
            },
            view: UiViewState {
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
            },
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
        self.report_settings_save_failure(self.draft.settings.save());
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
        // 唤起闸门期间的帧耗时诊断（只在唤起那一两帧采样，常态零开销）：
        // 用来区分「首帧真在画」与「首帧迟迟不来」（后者 = 唤醒/调度问题）。
        let prime_frame_t0 = self.window.show_cloak_pending.then(std::time::Instant::now);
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
        if now - self.hc_poll_at >= 1.0 {
            self.hc_poll_at = now;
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
        if !self.window.visible {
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
            self.draw_panel(ui);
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
            return;
        }
        let ctx = ui.ctx().clone();
        self.poll_invoke(&ctx);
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
        self.poll_inline_files(&ctx);
        self.poll_notifications();
        self.poll_host_requests(&ctx); // M4 P2：host/* 副作用（Toast/剪贴板/开 URL）
        self.poll_clipboard_results(); // R-07：剪贴板写入结果 → toast 反馈
        self.poll_fallback(&ctx); // M4 宿主 fallback：兜底模板拉取结果
        self.tick_refresh();
        self.cleanup_inline_files();
        self.try_dispatch_deferred_page(&ctx);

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

        self.handle_keys(&ctx);
        // 设置页与根页窗口尺寸不同：按当前栈顶页帧间 diff 同步 `InnerSize`。
        // 进设置页放大、返回/出栈/清栈缩回——所有路径（Esc/Dismiss/show 复位）
        // 都经此处收口，不依赖各转换点逐一接线。
        // v4.12 D37：目标尺寸不再用固定常量——根页 = 基准/记忆值按工作区
        // clamp；设置页 = max(650×640, 根页有效尺寸) 再 clamp（work area 缺失
        // 时不 clamp）。
        let want_settings = self.view.stack.current().is_settings;
        if want_settings != self.window.settings_sized {
            // 尺寸 + 最小尺寸 + 参照三者由单一收口点下发（见
            // [`Self::apply_panel_geometry`]：min 先于 size，避免返回根页的
            // 收缩被上一页的最小尺寸顶住）。
            let (w, h) = self.apply_panel_geometry(&ctx, want_settings);
            // v4.15 真机反馈修（2026-09-06）：程序性尺寸变化（进/出设置页）
            // 同时**重新居中**——否则移动过的窗口按原左上角缩放，移动设置页
            // 后退回再进，面板出现在移动后的位置而非默认居中位置。隐藏态
            // 不发（下次 show() 会统一居中）。
            if self.window.visible {
                self.center_on_cursor(&ctx, (w, h));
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
                        self.persist_panel_size(&ctx);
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
        // v4.11 修正：帧首判定空白区拖拽候选（不再注册占屏拖拽 widget——
        // 全屏 drag widget 会令前台控件 click 被 is_decidedly_dragging 抑制）。
        // 仅当指针落在非交互空白区才记候选，移动超阈值发 StartDrag，前台
        // 控件点击零干扰；缩放热区内则不发起拖拽（缩放优先，见 chrome_end）。
        // v4.17a：按「指针闲置」动态决定光标——静止隐藏、移动即恢复（每帧
        // 重设，因 chrome_end 会按缩放热区覆盖为 Resize 光标；守卫必须早于
        // chrome_begin 才能稳定隐藏主体区域、边缘仍显 Resize 反馈）。
        if let Some(scope) = self.window.mouse_hide.as_mut() {
            scope.apply(&ctx);
        }
        crate::ui::chrome::chrome_begin(self, &ctx);
        self.draw_panel(ui);
        self.e2e_report(); // E2E：本帧绘制完成 → 结算首屏样本（若落地发生在本帧）
        self.draw_toast(&ctx);
        self.draw_confirm(&ctx);
        self.draw_context_menu(&ctx, ui);
        // 启动首帧强制隐藏：搜索框 TextEdit、结果行 hover、图标按钮会在绘制
        // 阶段把早段 `None` 覆盖成 Text/Default/PointingHand。用户真实移动前
        // 在此再压一次 `None`；移动后不再强制，控件 hover 光标恢复。
        if let Some(scope) = self.window.mouse_hide.as_mut() {
            scope.enforce_launch_hide(&ctx);
        }
        // v4.10 D36：帧尾缩放热区光标覆盖 + 按下发起 BeginResize（帧尾调用
        // 让光标图标覆盖任何控件 hover 光标，如输入框 Text）。
        crate::ui::chrome::chrome_end(self, &ctx);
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

/// v4.12 D37 尺寸纯函数单测（设计稿 G1–G4 的可量化口径）。
#[cfg(test)]
mod legacy_hide_tests {
    /// §11 回滚开关取值口径：只有明确关闭值才算关闭，避免 `=false` 误开。
    #[test]
    fn legacy_flag_parsing() {
        for off in ["", "0", " false ", "FALSE"] {
            assert!(!super::legacy_flag_truthy(off), "{off:?} 应为关闭");
        }
        for on in ["1", "true", "yes", " 1 "] {
            assert!(super::legacy_flag_truthy(on), "{on:?} 应为开启");
        }
    }
}

#[cfg(test)]
mod appearance_epoch_tests {
    /// D6：外观指纹只随外观设置变，不随逐帧抖动；变化时才作废就绪帧。
    #[test]
    fn fingerprint_is_stable_until_appearance_changes() {
        let app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        let fp = app.appearance_fp_for_test(&ctx);
        assert_eq!(fp, app.appearance_fp_for_test(&ctx), "同帧两次取样必须一致");
        let mut changed = crate::test_support::make_app();
        changed.draft.settings.density = crate::settings::ListDensity::Compact;
        assert_ne!(fp, changed.appearance_fp_for_test(&ctx), "密度档必须进指纹");
        let mut tinted = crate::test_support::make_app();
        tinted.draft.settings.material_opacity =
            tinted.draft.settings.material_opacity.wrapping_add(1);
        assert_ne!(
            fp,
            tinted.appearance_fp_for_test(&ctx),
            "材质不透明度必须进指纹"
        );
    }

    /// D6：变化 → 递增 READY_EPOCH + 作废就绪帧 + 隐藏期预约重画。
    #[test]
    fn change_bumps_epoch_and_drops_ready_frame() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        app.window.visible = false;
        app.sync_appearance_epoch(&ctx); // 首帧登记基线
        let base = crate::fast_path::ready_epoch();
        app.window
            .fast
            .publish_ready((650, 532), base, ctx.pixels_per_point());
        app.window.ready_frame = Some((650, 532));
        // 未变化：不推进、不作废
        app.sync_appearance_epoch(&ctx);
        assert_eq!(crate::fast_path::ready_epoch(), base);
        assert!(app.window.fast.has_ready());
        // 变化：推进 + 作废 + 预约重画
        app.draft.settings.density = crate::settings::ListDensity::Compact;
        app.sync_appearance_epoch(&ctx);
        assert_ne!(crate::fast_path::ready_epoch(), base);
        assert!(!app.window.fast.has_ready());
        assert_eq!(app.window.ready_frame, None);
        assert!(app.window.ready_dirty);
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    fn assert_close(a: (f32, f32), b: (f32, f32)) {
        assert!(
            (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01,
            "{a:?} != {b:?}"
        );
    }

    // F2：尺寸推导函数新增 row_h 参数（密度档）。测试便捷包装 = 标准档 40
    // （F2 前唯一行为）；本地定义遮蔽 `use super::*` 的 glob 导入。
    fn root_panel_size(work: Option<(f32, f32)>, remembered: Option<(u32, u32)>) -> (f32, f32) {
        super::root_panel_size(work, remembered, crate::theme::ROW_H)
    }
    fn settings_panel_size(work: Option<(f32, f32)>, remembered: Option<(u32, u32)>) -> (f32, f32) {
        super::settings_panel_size(work, remembered, crate::theme::ROW_H)
    }
    fn base_height_for_workarea(work_h: f32) -> f32 {
        super::base_height_for_workarea(work_h, crate::theme::ROW_H)
    }

    #[test]
    fn baseline_used_when_workarea_plentiful() {
        // G1（B8 修订）：无记忆值时基准高按工作区推导（宽恒基准 650）——
        // 1080p → 11 行 532；2K / 4K → 12 行上限 572
        assert_close(
            root_panel_size(Some((1920.0, 1040.0)), None),
            (650.0, 532.0),
        );
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), None),
            (650.0, 572.0),
        );
        assert_close(
            root_panel_size(Some((3840.0, 2160.0)), None),
            (650.0, 572.0),
        );
        // 800×600 小本屏：可用区 (784, 584) → 9 行下限 452 原样容纳
        assert_close(root_panel_size(Some((800.0, 600.0)), None), (650.0, 452.0));
    }

    #[test]
    fn remembered_used_over_baseline() {
        // G2：有记忆值且工作区充裕 → 用记忆值
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), Some((900, 700))),
            (900.0, 700.0),
        );
        // 无 work area 信息（取不到显示器）→ 不 clamp 原样返回
        assert_close(root_panel_size(None, Some((900, 700))), (900.0, 700.0));
        assert_close(root_panel_size(None, None), (APP_W, APP_H));
    }

    #[test]
    fn workarea_insufficient_shrinks_proportionally() {
        // G1：工作区不足 → 等比收缩（每轴留 16 边距）。
        // B8 起无记忆值时基准高先按工作区推导（本组样本均落 9 行下限 452）。
        // work (660, 470)：推导 rows=(454−92)×0.5÷40=4.525 → 9 行 → 基准 452；
        // 可用 (644, 454)；scale = min(644/650=0.99077, 454/452=1.00442)
        //   = 0.99077 → (644.0, 447.83)（宽先触界）
        assert_close(
            root_panel_size(Some((660.0, 470.0)), None),
            (644.0, 452.0 * 644.0 / 650.0),
        );
        // (700, 470)：基准 452；可用 (684, 454)；scale = min(1.0523, 1.0044) = 1.0
        //   → 未缩（宽 684≥650 且高 454≥452）
        assert_close(root_panel_size(Some((700.0, 470.0)), None), (650.0, 452.0));
        // 真高度触界 (660, 456)：推导基准 452；可用 (644, 440)；
        // scale = min(0.99077, 440/452) = 0.97345 → (632.74, 440.0)
        assert_close(
            root_panel_size(Some((660.0, 456.0)), None),
            (650.0 * 0.97345, 452.0 * 0.97345),
        );
        // 记忆值超屏同样等比收缩：work (800,800)，记忆 (900,700)
        // 可用 (784,784)；scale = 784/900 = 0.87111 → (784, 609.78)
        assert_close(
            root_panel_size(Some((800.0, 800.0)), Some((900, 700))),
            (784.0, 700.0 * 784.0 / 900.0),
        );
    }

    #[test]
    fn min_size_wins_on_tiny_workarea() {
        // G3：极小工作区 → 下限 460×400 恒成立（允许超出工作区）
        assert_close(root_panel_size(Some((470.0, 410.0)), None), (460.0, 400.0));
        assert_close(root_panel_size(Some((100.0, 100.0)), None), (460.0, 400.0));
    }

    #[test]
    fn settings_size_is_max_of_baseline_and_root() {
        // G4：未拉伸 → 设置页 = 780×700（2026-09-30 尺寸优化后基准）
        assert_close(
            settings_panel_size(Some((2560.0, 1440.0)), None),
            (780.0, 700.0),
        );
        // 根页拉伸 (900,700) → max(780×700, 900×700) = 900×700（不缩小）
        assert_close(
            settings_panel_size(Some((2560.0, 1440.0)), Some((900, 700))),
            (900.0, 700.0),
        );
        // 设置页超屏等比收缩 + 下限成立
        assert_close(
            settings_panel_size(Some((600.0, 700.0)), None),
            (584.0, 700.0 * 584.0 / 780.0),
        );
        assert_close(
            settings_panel_size(Some((100.0, 100.0)), None),
            (460.0, 400.0),
        );
    }

    #[test]
    fn clamp_baseline_itself_is_noop_on_plentiful() {
        assert_close(
            clamp_to_workarea(650.0, 420.0, 1920.0, 1040.0),
            (650.0, 420.0),
        );
    }

    #[test]
    fn min_size_follows_page_semantics() {
        // 设置页：min = 本页 clamp 后有效尺寸（面板拉不小）
        assert_eq!(panel_min_size(true, (780.0, 700.0)), (780.0, 700.0));
        // 根页：恢复全局下限（460×400），与目标尺寸无关
        assert_eq!(
            panel_min_size(false, (650.0, 532.0)),
            (PANEL_MIN_W, PANEL_MIN_H)
        );
        assert_eq!(
            panel_min_size(false, (900.0, 640.0)),
            (PANEL_MIN_W, PANEL_MIN_H)
        );
    }

    /// 2026-12-10 真机回归：设置页 780×700 曾被当成用户拉伸写进 `panel_size`，
    /// 根页此后永久按设置页尺寸打开（且因 root = max 恒等，尺寸差消失而固化）。
    #[test]
    fn settings_geometry_is_never_remembered() {
        let root = Some((650.0, 532.0));
        let settings = Some((780.0, 700.0));
        // ① 窗口恰为设置页尺寸（resize 未落地 / 被旧 min 顶住）→ 不落盘
        assert_eq!(
            size_memory_write(root, Some((780.0, 700.0)), settings, false),
            None
        );
        // ② 窗口仍处于设置页几何（隐藏后尚未收回根页尺寸）→ 不落盘
        assert_eq!(
            size_memory_write(root, Some((900.0, 640.0)), settings, true),
            None
        );
        // ③ 未偏离程序设定值 = 用户未拉伸 → 不落盘
        assert_eq!(size_memory_write(root, root, settings, false), None);
        // ④ 用户真拉伸 → 落盘取整值
        assert_eq!(
            size_memory_write(root, Some((900.0, 640.4)), settings, false),
            Some(Some((900, 640)))
        );
        // ⑤ 缩回基准 → 清除记忆（「从未拉伸」语义）
        assert_eq!(
            size_memory_write(root, Some((APP_W, APP_H)), settings, false),
            Some(None)
        );
        // ⑥ 参照缺失 → 跳过（本进程尚未 show / 取不到 inner_rect）
        assert_eq!(
            size_memory_write(None, Some((900.0, 640.0)), settings, false),
            None
        );
        assert_eq!(size_memory_write(root, None, settings, false), None);
    }

    #[test]
    fn base_height_derives_rows_from_workarea() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} != {b}");
        // B8：无记忆值时基准高按工作区推导（avail_h = work_h − 16）
        // 1080p（工作区 1040）：(1024−92)×0.5÷40 = 11.65 → 11 行 → 532
        close(base_height_for_workarea(1040.0), 532.0);
        // 1440p / 4K（充裕）：12 行上限 → 572
        close(base_height_for_workarea(1400.0), 572.0);
        close(base_height_for_workarea(2100.0), 572.0);
        // 768 小屏（工作区 728）：7.75 → 9 行下限 → 452
        close(base_height_for_workarea(728.0), 452.0);
        // 极小工作区：同样落 9 行下限（最终由 clamp 兜底 460×400）
        close(base_height_for_workarea(120.0), 452.0);
        // 派生接入根页：无记忆值 + 充裕屏 → (650, 572)
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), None),
            (650.0, 572.0),
        );
        // 记忆值优先：推导不参与
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), Some((650, 440))),
            (650.0, 440.0),
        );
    }

    #[test]
    fn base_height_follows_density_row_h() {
        // F2：行高随密度档联动。工作区 1040 → avail 1024 → 折算空间 466：
        // 紧凑 36 → floor(466/36)=12 行 → 524；宽松 44 → floor(466/44)=10 行 → 532。
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} != {b}");
        close(
            super::base_height_for_workarea(
                1040.0,
                crate::theme::ListMetrics::of(crate::settings::ListDensity::Compact).row_h,
            ),
            524.0,
        );
        close(
            super::base_height_for_workarea(
                1040.0,
                crate::theme::ListMetrics::of(crate::settings::ListDensity::Relaxed).row_h,
            ),
            532.0,
        );
    }

    // ── Ctrl+F 一键直达（2026-09-19，方案 §3/§6.1 A-CF-01~07）─────────────

    /// 注入一个「按下」键事件（headless：直接写 input 事件队列）。
    fn press_key(ctx: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            })
        });
    }

    /// A-CF-01：Root 页 `Ctrl+F` → 进文件搜索页、栈深 2、Root 查询带入、
    /// 页标题为宿主本地化文案（不得泄漏原始 `page_id`）。
    #[test]
    fn ctrl_f_from_root_opens_file_search_page() {
        let mut app = crate::test_support::make_app();
        app.pool
            .exts
            .push(crate::test_support::dying_ext(super::FILE_SEARCH_EXT_ID));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("报告".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.depth(),
            2,
            "Ctrl+F 应推入一页（Root + 文件搜索）"
        );
        let page = app.view.stack.current();
        assert_eq!(page.page_id.as_deref(), Some(super::FILE_SEARCH_PAGE_ID));
        assert_eq!(page.list.query(), "报告", "Root 查询应带入页内搜索框");
        assert!(!page.title.is_empty());
        assert_ne!(
            page.title,
            super::FILE_SEARCH_PAGE_ID,
            "页标题必须是本地化文案，不得是原始 page_id（placeholder 会泄漏 id）"
        );
    }

    /// A-CF-02：已在文件搜索页再按 `Ctrl+F` → 栈深不变、已输入内容不变。
    #[test]
    fn ctrl_f_in_file_search_page_is_idempotent() {
        let mut app = crate::test_support::make_app();
        app.pool
            .exts
            .push(crate::test_support::dying_ext(super::FILE_SEARCH_EXT_ID));
        app.view.stack.push(crate::navigation::PageState::nested(
            super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abc".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "幂等：不重复进页");
        assert_eq!(
            app.view.stack.current().list.query(),
            "abc",
            "已输入内容保留"
        );
    }

    /// A-CF-03：从其他嵌套页 `Ctrl+F` → 收敛到 Root 之上单页（栈深 2）、
    /// 且**不带入**该页 query。
    #[test]
    fn ctrl_f_from_nested_page_converges_stack_and_drops_query() {
        let mut app = crate::test_support::make_app();
        app.pool
            .exts
            .push(crate::test_support::dying_ext(super::FILE_SEARCH_EXT_ID));
        app.view.stack.push(crate::navigation::PageState::nested(
            "other.page",
            "别页",
            "com.ddrun.calc",
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("789".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.depth(),
            2,
            "其他页进入也收敛为 Root + 文件搜索"
        );
        assert_eq!(
            app.view.stack.current().page_id.as_deref(),
            Some(super::FILE_SEARCH_PAGE_ID)
        );
        assert_eq!(
            app.view.stack.current().list.query(),
            "",
            "其他页的 query 语义属于该页，不得当作文件搜索词"
        );
    }

    /// A-CF-04：无修饰 `F` 不触发进页（保持既有键位语义）。
    #[test]
    fn plain_f_does_not_open_file_search() {
        let mut app = crate::test_support::make_app();
        app.pool
            .exts
            .push(crate::test_support::dying_ext(super::FILE_SEARCH_EXT_ID));
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::NONE);
        app.handle_keys(&ctx);
        assert!(app.view.stack.at_root(), "无修饰 F 不得进页");
    }

    /// A-CF-05：扩展缺失（未加载）时 `Ctrl+F` → 不进页 + Error Toast。
    #[test]
    fn ctrl_f_without_extension_shows_toast_and_stays() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert!(app.view.stack.at_root(), "扩展不可用不得产生空页");
        let toast = app.overlay.toast.as_ref().expect("应给出明确失败反馈");
        assert!(
            toast.message.contains("文件搜索") || toast.message.contains("File Search"),
            "Toast 文案应指明文件搜索不可用：{}",
            toast.message
        );
    }

    // ── 退格键回归（2026-09-23）────────────────────────────────────────
    // B2 引入 `backspace_go_back` 时，把 Backspace 在 `handle_keys` 开头无条件
    // `consume_key`，导致默认关时输入框也收不到退格 —— 文件搜索页无法删除已
    // 输入内容。以下三例锁定修复后的语义：仅「开关开 + 嵌套页 + 空查询」才消费。

    /// 判定某键的「按下」事件是否仍在 input 队列中（未被 `consume_key` 移除）。
    fn key_still_in_queue(ctx: &egui::Context, key: egui::Key) -> bool {
        ctx.input(|i| {
            i.events.iter().any(|e| match e {
                egui::Event::Key {
                    pressed: true,
                    key: k,
                    ..
                } => *k == key,
                _ => false,
            })
        })
    }

    fn press_text(ctx: &egui::Context, text: &str) {
        ctx.input_mut(|i| i.events.push(egui::Event::Text(text.to_owned())));
    }

    fn text_still_in_queue(ctx: &egui::Context, text: &str) -> bool {
        ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == text))
        })
    }

    /// 默认关（`backspace_go_back=false`）：Backspace **不消费** → 留在事件队列
    /// 交给 FilterBox 的 TextEdit 删字；且不得返回。
    #[test]
    fn backspace_not_consumed_when_go_back_disabled() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abc".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "默认关：退格不得返回");
        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "默认关时 Backspace 必须留给输入框（不得被 consume_key 吞掉）"
        );
    }

    /// 开关开 + 嵌套页 + 搜索框为空：Backspace 被消费并返回上一级。
    #[test]
    fn backspace_go_back_enabled_nested_empty_pops() {
        let mut app = crate::test_support::make_app();
        app.draft.settings.backspace_go_back = true;
        app.view.stack.push(crate::navigation::PageState::nested(
            super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "嵌套页空查询：退格应返回上一级");
        assert!(
            !key_still_in_queue(&ctx, egui::Key::Backspace),
            "返回时 Backspace 应被消费（不穿透到输入框）"
        );
    }

    /// 开关开但搜索框**非空**：不得返回，Backspace 留给输入框删字。
    #[test]
    fn backspace_go_back_enabled_but_query_nonempty_keeps_editing() {
        let mut app = crate::test_support::make_app();
        app.draft.settings.backspace_go_back = true;
        app.view.stack.push(crate::navigation::PageState::nested(
            super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abcd".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "非空查询：退格不得返回");
        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "非空查询时 Backspace 必须留给输入框"
        );
    }

    #[test]
    fn ctrl_backspace_not_consumed_off_file_search_page() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::CTRL);

        app.handle_keys(&ctx);

        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "非文件搜索页的 Ctrl+Backspace 必须留给 TextEdit"
        );
    }

    #[test]
    fn ctrl_backspace_on_file_search_page_consumed_and_backs_path() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query(r"C:\Windows\System".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::CTRL);

        app.handle_keys(&ctx);

        assert!(
            !key_still_in_queue(&ctx, egui::Key::Backspace),
            "文件搜索页应消费 Ctrl+Backspace"
        );
        assert_eq!(
            app.view.stack.current().list.query(),
            r"C:\Windows\",
            "文件搜索页应回退最后一段路径"
        );
    }

    #[test]
    fn question_mark_empty_root_opens_help_and_consumes_text() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.current().page_id.as_deref(),
            Some(super::help_page::HELP_PAGE_ID),
            "空根页的 ? 应打开速查页"
        );
        assert!(!text_still_in_queue(&ctx, "?"), "打开速查页后 ? 不得再上屏");
    }

    #[test]
    fn question_mark_nonempty_root_query_remains_text() {
        let mut app = crate::test_support::make_app();
        app.view
            .stack
            .current_mut()
            .list
            .set_query("report".to_string());
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "非空根页不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "非空根页的 ? 必须留给 TextEdit"
        );
    }

    #[test]
    fn question_mark_nested_page_remains_text() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            "nested.page",
            "嵌套页",
            "com.example.nested",
            Vec::new(),
        ));
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "嵌套页不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "嵌套页的 ? 必须留给 TextEdit"
        );
    }

    #[test]
    fn question_mark_ime_composition_remains_text() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
                text: "?组词".to_string(),
                active_range_chars: None,
            }));
        });
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "IME 组词期不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "IME 组词期的 ? 必须留给 TextEdit"
        );
    }

    /// 纯决策：仅 Root 带入；首尾空白 trim；**不做前缀剥离**（`f ` 已是普通搜索
    /// 词）；空 / 仅空白 → 空查询进页。
    #[test]
    fn ctrl_f_query_source_rules() {
        use super::file_search_source_query as q;
        assert_eq!(q(true, "报告"), Some("报告".to_string()));
        assert_eq!(
            q(true, "f 测试"),
            Some("f 测试".to_string()),
            "前缀语义已移除：`f ` 开头也原样带入"
        );
        assert_eq!(q(true, " 报告 "), Some("报告".to_string()));
        assert_eq!(q(false, "报告"), None, "非 Root 不带入");
        assert_eq!(q(true, ""), None);
        assert_eq!(q(true, "   "), None);
    }

    /// R-17：设置保存失败**每会话只提醒一次**——① 首次失败弹错误 toast + 置位；
    /// ② toast 过期后再次失败不重复弹（V-2「恰出现一次、不重复轰炸」）；
    /// ③ 成功路径静默（正常保存无 toast，回归锚定）；flag 会话内不复位。
    #[test]
    fn r17_settings_save_failure_toasts_once_per_session() {
        let mut app = crate::test_support::make_app();
        assert!(!app.draft.settings_save_warned);

        // ① 首次失败：错误 toast（settings_save_fail 键文案）+ 置位
        app.report_settings_save_failure(false);
        assert!(app.draft.settings_save_warned, "首次失败应置一次性提醒位");
        {
            let t = app.overlay.toast.as_ref().expect("首次失败应有错误 toast");
            assert_eq!(t.kind, toast_state::ToastKind::Error, "失败口径 = Error");
            assert!(
                t.message.contains("设置保存失败") || t.message.contains("Failed to save settings"),
                "文案应取 toast.settings_save_fail（zh/en），实得：{}",
                t.message
            );
        }

        // ② toast 过期清掉后再失败：不重复弹
        app.overlay.toast = None;
        app.report_settings_save_failure(false);
        assert!(app.overlay.toast.is_none(), "已提醒过不得重复轰炸");

        // ③ 成功：静默，flag 不动
        app.report_settings_save_failure(true);
        assert!(app.overlay.toast.is_none(), "成功路径不应有 toast");
        assert!(app.draft.settings_save_warned, "flag 每会话不复位");
    }
}

/// 2026-11-22（真机腿抓出的第二处同类缺陷）：`FILE_SEARCH_EXT_ID` 必须与仓库内
/// sidecar 清单 `id` 逐字一致——N12 的宿主键位门控与 conformance 的 `section`
/// 断言都曾误写成不存在的 `com.ddrun.search`，导致整条链路静默失效。
#[cfg(test)]
mod file_search_id_tests {
    use super::*;

    #[test]
    fn file_search_ext_id_matches_sidecar_manifest() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/extensions.d/com.ddrun.filesearch.json"
        );
        let text = std::fs::read_to_string(path).expect("sidecar 清单应存在（仓库内）");
        let v: serde_json::Value = serde_json::from_str(&text).expect("清单应为合法 JSON");
        assert_eq!(
            v.get("id").and_then(|x| x.as_str()),
            Some(FILE_SEARCH_EXT_ID),
            "清单 id 与 dd-gui 门控常量漂移"
        );
        assert_eq!(
            FILE_SEARCH_PAGE_ID, "files.results",
            "页 id 与 search.rs 对齐"
        );
    }

    /// 2026-12-08 走查缺陷：`pool.trust` 是聚合期快照，sidecar 在池外被替换后
    /// 页面仍显示旧判定。切进「扩展」栏必须重算判定表（不重聚合）。
    #[test]
    fn entering_extensions_refreshes_stale_trust_map() {
        let mut app = crate::test_support::make_app();
        app.pool.exts = vec![crate::test_support::dying_ext("com.example.stale")];
        app.pool.trust.clear();
        app.set_settings_category(SettingsCategory::Extensions);
        assert!(
            app.pool.trust.contains_key("com.example.stale"),
            "进入扩展栏必须重算信任表，否则用户看不到「允许」"
        );
    }

    /// 切到别的栏目不得顺手重算（避免每帧 / 每次切页做哈希）。
    #[test]
    fn other_categories_leave_trust_map_alone() {
        let mut app = crate::test_support::make_app();
        app.pool.exts = vec![crate::test_support::dying_ext("com.example.stale")];
        app.pool.trust.clear();
        app.set_settings_category(SettingsCategory::General);
        assert!(app.pool.trust.is_empty(), "非扩展栏目不应触发重判");
    }
}
