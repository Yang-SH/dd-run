//! `PaletteApp` 的六个子状态与相关辅助类型（原 `app/mod.rs` 内联定义，纯搬移）。
//!
//! 可见性约定：仅 `crate::app` 内使用的字段为 `pub(in crate::app)`；`ui/` 与
//! crate 根测试文件直读的字段暂留 `pub(crate)`（1-C 第 1 步显式状态传递后收口）。

use crate::aggregator;
use crate::app::aggregate_job::AggregateEvent;
use crate::app::clipboard_worker;
use crate::app::ctx_menu::CtxMenuExit;
use crate::app::ctx_menu::CtxMenuState;
use crate::app::e2e::E2eSample;
use crate::app::fallback_flow::FallbackFetchOutcome;
use crate::app::inline_files::DeferredPage;
use crate::app::inline_files::InlineFileState;
use crate::app::invoke::InvokeOutcome;
use crate::app::open_worker;
use crate::app::page::PageOutcome;
use crate::app::recent_icons;
use crate::app::refresh::RefreshState;
use crate::app::toast_state::ConfirmDialog;
use crate::app::toast_state::ConfirmExit;
use crate::app::toast_state::ToastExit;
use crate::app::toast_state::ToastState;
use crate::ext_client::ExtClient;
use crate::fast_path::FastCtx;
use crate::hotkey::HotkeyThread;
use crate::navigation::PageStack;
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

/// 改绑确认在途记录（「保存」/「恢复默认」发出注册请求到结果回发之间挂起）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HotkeyConfirm {
    /// 请求序号（与 [`crate::hotkey::HotkeyEvent::ReRegistered`] 的 seq 配对）。
    pub(in crate::app) seq: u32,
    /// 候选组合（成功后才写入 settings）。
    pub(in crate::app) mods: u32,
    /// 候选主键。
    pub(in crate::app) vk: u32,
    /// 发起时刻（确认超时兜底：线程死亡/消息丢失时不至于永久「应用中」）。
    pub(in crate::app) started: std::time::Instant,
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
    pub(in crate::app) toast_queue: std::collections::VecDeque<ToastState>,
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
    pub(in crate::app) hotkey: HotkeyThread,
    /// 热键捕获候选（PowerToys 式对话框，2026-09-30）：捕获期录到的组合键，
    /// **仅预览**——点「保存」走确认流成功后才写设置（真机 bug 修复：旧实现
    /// 先写设置靠单槽快照异步回滚，重试场景错位配对致「冲突第二次假成功」）。
    pub(crate) hotkey_pending: Option<(u32, u32)>,
    /// 改绑确认在途（「保存」/「恢复默认」已发出注册请求、结果未达）。
    /// `ReRegistered{seq}` 按 seq 配对：成功 → 写设置 + toast；失败/超时 →
    /// 行内报错（对话框开着）或 toast（对话框已关），**设置永不提前写入**。
    pub(crate) hotkey_confirm: Option<HotkeyConfirm>,
    /// 改绑请求序号计数器（发号器；0 保留给启动注册结果）。
    pub(in crate::app) hotkey_seq: u32,
    /// 最近一次改绑确认失败（对话框内红色占用提示行依据；发起新确认时清除）。
    pub(crate) hotkey_apply_failed: bool,
    /// 热键捕获模式（设置页「更改」后开启：下一组合键被拦截为新热键）。
    pub(crate) hotkey_capturing: bool,
    /// B 方案（2026-09-29）：捕获期的 LL 键盘钩子守卫（Drop 卸载）。
    pub(in crate::app) capture_hook: Option<crate::platform::capture_hook::CaptureHookGuard>,
    /// 捕获钩子事件端（`Ready` / `Failed` / `Combo` / `Cancel`）；
    /// `None` = 钩子不可用（回落 egui 基础捕获路径）。
    pub(in crate::app) capture_rx:
        Option<std::sync::mpsc::Receiver<crate::platform::capture_hook::CaptureEvent>>,
    /// 捕获开始时刻（`CAPTURE_TIMEOUT` 超时兜底）。
    pub(in crate::app) capture_started: Option<std::time::Instant>,
    /// v3：钩子 Failed 后置位——设置页捕获提示切红色降级口径
    /// （基础捕获不支持 Win / Ctrl+Esc 等系统组合；Alt+Space 由捕获期
    /// 临时接管热键兜底，见 `HotkeyThread::capture_sink`）。
    pub(crate) capture_failed: bool,
    /// R-15：全局热键**未注册**（启动注册失败 / 热键线程死亡）——设置页
    /// 热键卡「未注册」徽标与错误 toast 的依据；重注册成功后复位。
    pub(crate) hotkey_unregistered: bool,
    /// N17：命令热键槽批量注册 generation（发号器；配对回发事件）。
    pub(in crate::app) slots_generation: u32,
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
    pub(in crate::app) settings_save_warned: bool,
    /// 扩展启停脏标记：离开设置页时与 engines_dirty 一起触发重聚合。
    pub(in crate::app) exts_dirty: bool,
    /// M5 批次 4.0：宿主本地设置（当前仅主题偏好；启动加载、设置页改选即存）。
    pub(crate) settings: crate::settings::Settings,
    /// 搜索引擎配置脏标记：设置页改动置位，**离开设置页**时消费并全量重聚合
    /// （websearch 进程须以新环境变量重启，逐帧开关勾选只聚合一次）。
    pub(crate) engines_dirty: bool,
    /// 生效语言脏标记（批次 D，2026-09-06）：设置页切换语言置位，**离开设置页**时
    /// 消费并全量重聚合——扩展进程须以新 `DDRUN_LANG` 环境变量重启才能生效
    /// （GUI 文字当帧即变，扩展文案随下次进程重生生效，语义一致）。
    pub(in crate::app) lang_dirty: bool,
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
    pub(in crate::app) clipboard_tx:
        Option<std::sync::mpsc::Sender<clipboard_worker::ClipboardRequest>>,
    pub(in crate::app) clipboard_rx: Receiver<clipboard_worker::ClipboardOutcome>,
    /// 2026-12-22：宿主「打开」动作常驻工作线程——请求发送端（线程创建失败时
    /// `None`，调用方直接提示失败）与结果接收端（`poll_open_worker` 消费 →
    /// 失败时重新唤起面板 + 对应 toast）；`open_worker_pending` = 已入队未回结果
    /// 数（>0 时 `logic()` 预约 30ms 重绘驱动轮询，归零即停）。
    pub(in crate::app) open_worker_tx: Option<std::sync::mpsc::Sender<open_worker::OpenRequest>>,
    pub(in crate::app) open_worker_rx: Receiver<open_worker::OpenOutcome>,
    pub(in crate::app) open_worker_pending: usize,
    /// T9（2026-10-05）：背景图纹理缓存（(路径, mtime) 门控 + 解码失败负缓存，
    /// 见 `ui::backdrop_image::BackdropImageCache`）。
    pub(crate) backdrop_cache: crate::ui::backdrop_image::BackdropImageCache,
    /// `items_changed` 合并刷新调度。
    pub(crate) refresh: Option<RefreshState>,
    /// 嵌套页**页内二次输入**的去抖调度：query 变化时记录到期时刻，到期后
    /// `tick_refresh` 用当前页 query 重新拉 `get_items`（v3.3：边打边搜）。
    /// `None` = 无待拉取；`Some(t)` = 在 `t` 之后拉取。仅在嵌套页输入非空时调度。
    pub(in crate::app) page_query_debounce: Option<Instant>,
    /// E2E 首屏计时（A-33-05 感知指标，见 [`crate::app::e2e`]）：页内 query
    /// 最后一次输入变化的时刻（`panel.rs` 变化检测 / 带词进页回填）。
    pub(crate) e2e_input_at: Option<Instant>,
    /// E2E：最近一次 `get_items` 真实分派时刻（busy / 熔断 gate 之后）。
    pub(in crate::app) e2e_dispatch_at: Option<Instant>,
    /// E2E：已落地、待本帧绘制完成即结算的样本（`e2e_report` 帧尾消费）。
    pub(in crate::app) e2e_pending: Option<E2eSample>,
    /// T5（2026-09-20）：「恢复默认外观」两步确认的武装时刻——`Some` 且 5s 内
    /// 显示「确认重置」，超时自动撤销（避免误触一次性重置外观）。
    pub(crate) appearance_reset_armed: Option<Instant>,
    /// v4.13 D38：当前生效语言（`settings.lang` 为 FollowSystem 时已按系统
    /// UI 语言解析为具体语言，见 [`PaletteApp::resolve_lang`]）。设置页切换经
    /// `apply_lang` 更新——egui immediate mode 下一帧全量重绘即生效。
    pub(crate) lang_effective: crate::settings::Lang,
    /// §5.1：使用频次排序快照（`pool.usage` 的不可变投影）。Root 列表重建
    /// （聚合到达）/ 记录 / 重置后经 `sync_usage_index` 重新注入 `PanelState`。
    pub(in crate::app) usage_scores: Option<crate::usage::UsageScores>,
    /// §5.2：检查更新结果接收端（`Some` = 检查在途；结果消费后置 None）。
    pub(crate) update_rx: Option<Receiver<crate::update_check::UpdateStatus>>,
    /// O17：最近一次检查到的可用新版本（`Available` 态留存，关于卡「下载新版」
    /// 按钮数据源；`UpToDate` / `Failed` 消费时清空）。
    pub(crate) update_available: Option<String>,
    /// O17：更新下载在途（curl 后台线程；期间关于卡不渲染下载按钮）。
    pub(crate) update_downloading: bool,
    /// N20：搜索历史（history.json 装载；去重置顶、上限 50）。
    pub(in crate::app) search_history: Vec<String>,
    /// N20：历史回填游标（`Some(i)` = 当前框内容来自 `search_history[i]`；
    /// 用户手输或隐藏即失效）。Ctrl+↑ = 更旧（i+1）、Ctrl+↓ = 更新（i-1，
    /// 越过最新回空框）。
    pub(in crate::app) history_nav: Option<usize>,
    /// A-06：上次系统 HC 轮询的 egui 时间（秒）；1Hz 节流（1-C：原 PaletteApp 散字段）。
    pub(in crate::app) hc_poll_at: f64,
    /// P2-4/N14：IME 是否处于组词态（跨帧，见 `handle_keys` 的归并逻辑）。
    pub(in crate::app) ime_composing: bool,
}

/// C1 拆片⑤（dd-run-改进分析.md §3.1）：扩展池——聚合通道与进行态、保活客户端、
/// 扫描清单、信任判定、in-process 规格、LRU 保活集、冷启动计时、在途请求、
/// 崩溃熔断、fallback 轮与磁盘桩缓存。
pub(crate) struct ExtPool {
    /// R-03：已对哪些扩展弹过「入站队列溢出」toast——每扩展每会话至多一次
    ///（连续溢出只刷日志不重复轰炸；与 settings_save_warned 同口径）。
    pub(in crate::app) overflow_warned: HashSet<String>,
    /// N11：Recent 枚举 30 s 门控快照（空查询首屏「最近文件」分组）。
    pub(crate) recent_cache: Option<(Instant, Vec<crate::aggregator::RecentEntry>)>,
    /// N11 补缺：最近文件条目图标解析器（Shell 文件类型图标 → PNG 落盘缓存；
    /// 未命中时后台单线程抽取，结果由 `poll_recent_icons` 原地回填 Root 列表）。
    pub(in crate::app) recent_icons: recent_icons::RecentIconResolver,
    /// 首屏聚合事件接收端（C2 三段式流：Meta → Ext×N → Done）。
    pub(in crate::app) aggregate_rx: Option<Receiver<AggregateEvent>>,
    /// 聚合是否仍在进行（列表区显示加载态——C2 起仅**零项期**显示骨架，
    /// 部分结果到达即画列表）。
    pub(crate) aggregating: bool,
    /// 最近一次首屏聚合发起时刻；首次聚合缺值时由完成阶段补写。
    /// 用于聚合耗时观测，不参与 N15 刷新门控。
    pub(in crate::app) aggregation_started_at: Option<Instant>,
    /// 最近一次首屏聚合完成时刻。N15 以此对齐 Apps 枚举完成时刻，
    /// 避免宿主早于扩展 30 秒窗口触发重聚合、实际跳过枚举而需再次唤起。
    pub(in crate::app) aggregation_completed_at: Option<Instant>,
    /// C2：本轮流式聚合已到达的扩展结果（Meta 起清零、Done 后释放；
    /// 每次到达以其为源全量重跑 flatten 重建 Root 列表）。
    pub(in crate::app) arrived: Vec<aggregator::ExtItems>,
    /// 2026-12-10 真机反馈（唤起时列表先只剩「计算器」再刷成整表）：**刷新轮**
    /// （列表已有上一轮的完整内容）逐扩展到达时不重建列表——屏幕继续显示旧表
    /// 且照常可交互，Done 时一次性换新。冷启动（列表为空）仍走逐项流式。
    pub(in crate::app) refresh_coalesce: bool,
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
    pub(in crate::app) pending_notified: bool,
    /// M9：内置 in-process 规格表（`id → ExtensionSpec`）——复热链路据此重建
    /// 内置客户端（`ExtClient::open_builtin`），不依赖 `exts` 里的名义 exe 路径。
    pub(in crate::app) inproc_specs: HashMap<String, ExtensionSpec>,
    /// M3 LRU 保活集（容量 = `settings.warm_capacity`，N4 起可配置 1–16、
    /// 默认 8）：超容驱逐 → close + 命令回落 stub（A7）。
    pub(in crate::app) lru: LruWarmSet,
    /// M3 冷启动计时（A2 实测：`spawn_start` → 首屏数据就绪）。
    pub(in crate::app) cold: ColdStartTimer,
    /// 有请求在途（进程被 take / 桩复热线程未回）的扩展 id——防止同扩展二次并发。
    pub(crate) inflight: HashSet<String>,
    /// 最近一次 `invoke` 的命令 id（`Confirm` 重发时用）。
    pub(in crate::app) last_command_id: Option<String>,
    /// 后台 `invoke` 结果接收端。
    pub(in crate::app) invoke_rx: Option<Receiver<InvokeOutcome>>,
    /// 最近一次发起的 `invoke` 完整参数（Confirm 重发时沿用其 sender/context，
    /// 仅补 `confirmed=true`，见 `result::pending_confirm_for` 与协议 §8.3）。
    pub(in crate::app) last_invoke: Option<InvokeParams>,
    /// 后台 `get_items` 结果接收端。
    pub(in crate::app) page_rx: Option<Receiver<PageOutcome>>,
    /// M4：连续崩溃保护状态机（协议 §11）——键 = 扩展清单 id。
    pub(crate) crash_guards: HashMap<String, CrashGuard>,
    /// M4 宿主 fallback 轮：兜底模板缓存与渲染状态（协议 §6.2）。
    pub(in crate::app) fallback_store: crate::fallback::FallbackStore,
    /// 后台 `fallback_commands` 拉取结果接收端（`Some` = 有拉取在途）。
    pub(in crate::app) fallback_rx: Option<Receiver<FallbackFetchOutcome>>,
    /// 磁盘桩缓存（聚合用；设置页搜索引擎变更触发重聚合时复用）。
    /// 测试构建不启动后台聚合线程（`restart_aggregation` 的 cfg(test) 分支），
    /// 故仅生产路径读取该字段。
    #[cfg_attr(test, allow(dead_code))]
    pub(in crate::app) cache: Option<FrozenCache>,
    /// §5.1：使用频次表（`usage.json` 权威副本）。进程内权威 = 本字段；
    /// `PanelState` 只持有 [`crate::usage::Usage::scores`] 快照参与排序。
    pub(in crate::app) usage: crate::usage::Usage,
    /// 根页内联文件搜索结果调度状态（复用池内文件搜索客户端）。
    pub(in crate::app) inline_files: InlineFileState,
    /// Ctrl+F 文件页请求在内联查询在途时的延迟补发槽（单槽）。
    pub(in crate::app) deferred_page: Option<DeferredPage>,
}

/// C1 拆片⑥（dd-run-改进分析.md §3.1）：窗口状态——可见性/焦点、托盘通道、
/// 隐藏与拖拽时序、DWM 材质、chrome、原生缩放/尺寸记忆与指针选择接管。
pub(crate) struct WindowState {
    /// 托盘事件接收端（设计稿 10C：Toggle / OpenSettings / Exit）。
    pub(in crate::app) tray_events: Receiver<TrayEvent>,
    /// 托盘 Toggle 点击在途旗标（tray.rs 置位 / 本模块消费后复位）：
    /// 失焦自动隐藏遇旗标跳过一次，避免「闪黑又展示」竞态（真机 2026-09-05）。
    pub(in crate::app) tray_click_flag: Arc<AtomicBool>,
    /// 隐藏当帧是否仍需绘制面板内容一次（**首帧隐藏收尾**标记）。
    ///
    /// eframe 0.36 每帧先 clear + present 再跑应用逻辑；隐藏期若 `ui()` 直接
    /// 早返回，present 的就是纯色底（暗色主题下 = 黑）。`hide()` 置位后，
    /// 下一帧仍绘制一次真实面板内容（不做交互处理）——这也是「就绪帧」的
    /// 唯一绘制时机；画完才做图标纹理释放 + 工作集修剪（内存口径不变）。
    pub(in crate::app) paint_hide_frame: bool,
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
    pub(in crate::app) show_cloak_pending: bool,
    /// 已按目标尺寸画满的帧数（`logic()` 据此解 cloak）。
    ///
    /// 判据已从 `IsWindowVisible` 换成「本帧确实画满目标尺寸」：常驻窗口下
    /// 前者恒真，统计会失真（见方案 §8 C1）。
    pub(in crate::app) show_cloak_painted_frames: u8,
    /// cloak 起始时刻：兜底截止，杜绝「解不开 → 面板永不出现」。
    pub(in crate::app) show_cloak_since: Instant,
    /// DWM cloak 是否可用（首帧一次探测）。`false` = 本机 DWM 不支持 cloak
    /// （极老系统/特殊策略）→ **回退旧 `ViewportCommand::Visible` 显隐路径**，
    /// 行为与 v0.3 一致（方案 §7 #12）。
    pub(in crate::app) cloak_supported: bool,
    /// `DDRUN_LEGACY_HIDE=1`（方案 §11 运行时回滚）：整体走旧 `Visible` 显隐，
    /// 等价于「cloak 不可用」分支，但不做 cloak 探测、不做首帧显形调用。
    /// 进程启动读一次（`PaletteApp::new`），运行期不可变。
    pub(in crate::app) legacy_hide: bool,
    /// `DDRUN_STAY_VISIBLE=1`（2026-12-15 调试/自动化开关）：面板常驻可见——
    /// `show()` 不挂 cloak 亮窗闸门（立即 cloak off），失焦也不自动隐藏。
    /// 进程启动读一次（`PaletteApp::new`），运行期不可变。见
    /// [`stay_visible_from_env`] 的取舍说明。
    pub(in crate::app) stay_visible: bool,
    /// 应用侧期望的 cloak 状态（真 = 对 DWM 隐藏）。`logic()` 每秒读回校验一次。
    pub(in crate::app) cloaked: bool,
    /// 首次 `ui()` 是否已完成「cloak + 一次性 SW_SHOWNOACTIVATE」。
    pub(in crate::app) shown_once: bool,
    /// `DWMWA_CLOAK` 读回是否可用（非文档化 API）：一旦不可用即永久跳过校验。
    pub(in crate::app) cloak_readback_ok: bool,
    /// cloak 读回校验的上次时刻（1Hz 节流）。
    pub(in crate::app) cloak_check_at: Option<Instant>,
    /// 就绪帧尺寸（物理像素）：上次隐藏期绘制的「下次唤起该看到的那一帧」。
    /// P0 仅登记与日志；P1 快速路径以它做尺寸准入判定（方案 D3/D4）。
    pub(in crate::app) ready_frame: Option<(u32, u32)>,
    /// 隐藏期需要重绘就绪帧（`hide()` 末尾或隐藏期外观变更时置位）。
    pub(in crate::app) ready_dirty: bool,
    /// 与热键线程共享的快速路径上下文（§6.3）。
    pub(in crate::app) fast: Arc<FastCtx>,
    /// 外观指纹（主题/高对比度/密度/材质/透明度/背景图/DPI）：变化即递增
    /// `READY_EPOCH` 并作废就绪帧（D6 的全部写点统一挂在这里）。
    pub(in crate::app) appearance_fp: u64,
    /// 本次 `hide()` 是否来自扩展 `Hide`（保留状态）：影响外观复位与
    /// `reset_on_show`，必须在 `hide()` 之前置位（`hide_keep_state`）。
    pub(in crate::app) keep_state_on_next_show: bool,
    /// `show()` 之前的系统前台窗口：`hide()` 时归还前台用（cloak 不改变焦点，
    /// 不补这一步用户按 Esc 后键盘输入会落到隐形窗口里）。
    pub(in crate::app) foreground_before_show: Option<isize>,
    /// 最近一次「失焦自动隐藏」的时刻。托盘 Toggle 到达时若面板刚因失焦隐藏
    /// （<300ms，即本次托盘点击夺焦抢先触发），隐藏意图已由失焦路径完成，
    /// 维持隐藏不再 show——兜底鼠标按下（夺焦）早于抬起（WM_LBUTTONUP）的时序。
    pub(in crate::app) last_focus_loss_hide: Option<Instant>,
    /// 窗口是否可见。
    pub(crate) visible: bool,
    /// 下次显示时请求 FilterBox 获得焦点。
    pub(crate) want_focus: bool,
    /// 是否已经取得过窗口焦点（用于失焦隐藏的防误触）。
    pub(in crate::app) ever_focused: bool,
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
    pub(in crate::app) reset_on_show: bool,
    /// 主面板窗口 Win32 HWND（v4.7 D31：DWM 材质调用句柄；首个 ui 帧捕获一次，
    /// 非 Win32 平台保持 None → 材质功能静默不可用、回退不透明）。
    pub(in crate::app) hwnd: Option<isize>,
    /// 材质当前是否已成功生效（面板底为浓淡层）。驱动 `clear_color` 与
    /// panel_fill 浓淡注册；失败回退时保持 false，视觉与 v4.6 一致。
    pub(crate) backdrop_active: bool,
    /// DWM 着色/描边最近一次应用的主题明暗（`set_immersive_dark` +
    /// `DWMWA_BORDER_COLOR`，见 `apply_dwm_theme`）。`None` = 材质未生效或未应用。
    /// `sync_backdrop_theme` 每帧比对它，运行期主题明暗变化时重写 DWM 属性
    /// （2026-12-22：跟随系统主题切换后暗色面板残留亮色白框）。
    pub(in crate::app) dwm_dark: Option<bool>,
    /// 材质切换防闪倒计时（v4.7 真机反馈）：切到「无材质」时置 3，`ui()` 末尾
    /// 逐帧递减，归零时才向 DWM 清材质——保证清材质发生时窗口已呈现≥2 帧
    /// 不透明面板，消除「一瞬透明」闪烁。
    pub(in crate::app) backdrop_clear_countdown: u32,
    /// M3/M4（2026-09-13）：窗口 chrome（圆角 + 禁过渡）是否已应用——HWND
    /// 捕获后由 `refresh_backdrop` 一次性设置（属性幂等，旗标避免重复发送）。
    pub(in crate::app) chrome_applied: bool,
    /// 当前窗口是否已按设置页尺寸调整（帧间 diff，仅在进/出设置页时发
    /// `InnerSize`，避免每帧塞 ViewportCommand）。
    pub(in crate::app) settings_sized: bool,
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
    pub(in crate::app) panel_open: Arc<AtomicBool>,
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
    pub(in crate::app) shown_size: Option<(f32, f32)>,
    /// v4.12 D37：最近一次 `show()` 取到的光标所在屏工作区尺寸（逻辑点；
    /// 取不到为 `None`）。`ui()` 的 settings_sized diff 收口点按它动态计算
    /// 根页/设置页目标尺寸（不再用固定常量）。
    pub(in crate::app) last_work_area: Option<(f32, f32)>,
    /// v4.12 D37 补强：面板可见期间尺寸偏离程序设定值的起始时刻（去抖）。
    /// 持续偏离 ≥500ms 即落盘（拖拽缩放期间原生模态循环无 egui 帧，松手
    /// 后才开始计时——天然去抖）。兜底强杀进程不走 hide() 的丢档场景。
    pub(in crate::app) resize_pending_since: Option<Instant>,
}
