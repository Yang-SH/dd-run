//! dd-gui 宿主面板（bin 入口）：egui 窗口骨架 + 页面栈渲染 + 命令执行链路。
//!
//! M1–M3 职责（见 [`docs/implementation.md`](../../docs/implementation.md)）：
//! 1. **键盘焦点**：FilterBox 有焦点时，`↑↓/Tab/Enter/Esc` 仍能经
//!    `ctx.input_mut(|i| i.consume_key(...))` 在应用层可靠拦截（A11）；
//! 2. **窗口行为**：无边框、置顶、初始隐藏、失焦自动隐藏、热键唤起（A1）；
//! 3. **Root View（界面 01）**：FilterBox + 分组列表（Section）+ tags chip + 页脚键位提示；
//!    数据来自首屏聚合（扫描扩展 → 并行拉取 `top_level_commands`），失败扩展不阻塞整体；
//! 4. **页面栈**（M2）：`CommandRef::Page` 命令进入嵌套页（后台 `get_items`），
//!    `Esc` 非 Root 先返回、Root 再隐藏；`GoBack`/`GoHome` 由结果类型驱动（A5）；
//! 5. **命令执行**（M2）：Enter → 后台 `invoke` → 8 种 `CommandResultKind` 裁决为
//!    宿主动作（关闭/隐藏/回首页/返回/保持/跳页/Toast/确认，A4）；`Confirm` 弹确认框，
//!    确认后带 `context.confirmed = true` 重发（协议 §8.3 注）；
//! 6. **列表刷新**（M2）：`items_changed` 通知 → 100ms 合并 → 全量重拉 `get_items`
//!    （协议 §6.3 + 验收 A9：协议层不做增量推送）；
//! 7. **缓存与懒加载**（M3）：冷启动按 `frozen` 分流——磁盘桩命中直接渲染、**不拉起进程**
//!    （A6，桩缓存由 `dd-host::cache::FrozenCache` 落盘）；点击桩项走**复热链路**
//!    （spawn → initialize → `get_command` → 执行，协议 §6.4）；warm 进程经
//!    `LruWarmSet` 保活、超容驱逐回落 stub（A7）；`ColdStartTimer` 埋点供 A2 实测。
//!
//! eframe 0.36 的 `App` trait 为 `ui()` + `logic()` 两个回调：
//! - `logic`：窗口**隐藏时也会被调用**（经 `request_repaint` 唤醒）→ 热键与失焦；
//! - `ui`：窗口可见/需重绘时调用 → 后台结果轮询、键盘导航与绘制。

// 发布版（release）不弹命令行控制台（GUI 程序，日志随 stderr 丢弃）；
// debug / 测试构建保留控制台，便于看 eprintln 探针与冷启动计时。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//!
//! 2026-09-05 分层重构（方案 1，docs/refactor-layering-plan.md）：实现已拆分至
//! dd_gui::{app, ui, platform, text}（业务/绘制/系统副作用/纯函数），
//! 本文件仅保留进程入口 main()。

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

use eframe::egui;

use dd_gui::app::{spawn_aggregation, PaletteApp, APP_H, APP_W, OFFSCREEN_X, OFFSCREEN_Y};
use dd_gui::crashlog;
use dd_gui::fast_path::FastCtx;
use dd_gui::hotkey::HotkeyThread;
use dd_gui::platform::{enforce_single_instance, setup_cjk_fonts};
use dd_gui::theme;
use dd_gui::tray::TrayThread;
use dd_host::cache::{ColdStartTimer, FrozenCache};
use dd_host::manifest;

fn main() -> eframe::Result {
    // R-25：panic 取证 hook（进程入口最早挂上——后续任何阶段的未知崩溃都
    // 追加写 `%APPDATA%\dd-run\logs\panic.log`；hook 内失败静默放弃，默认
    // panic 流程不变，见 crashlog 模块文档）。
    crashlog::install();

    // O4 + P2-5.3：装配日志后端。stderr 口径不变（级别取 `DDRUN_LOG`，未设时 =
    // debug，与接入前等价）；P2-5.3 起增加文件腿 `%APPDATA%\dd-run\logs\dd-run.log`
    // （默认 Info，滚动 5×1 MB）——release GUI 子系统无控制台，日志自此**留存**。
    // 排障仍可终端重定向 stderr：`dd-run.exe 2> dd-run.log`。
    dd_gui::file_log::init();

    // R-26：单实例互斥（方案：O4 init 之后、eframe 创建之前）——双开第二实例
    // 弹「已在运行」提示后退出，见函数文档。
    enforce_single_instance();

    // A-06：系统高对比度 —— 启动时检测一次并覆盖全部语义色板。
    // 运行期切换由 `app::ui` 的 1Hz 轮询热刷新（见 `PaletteApp::update`），
    // 此处只负责首帧之前的初值，无需重启。
    let hc = dd_gui::platform::high_contrast_colors();
    if let Some(colors) = hc {
        log::info!("高对比度模式已启用：{:?}", colors);
    }
    dd_gui::theme::set_high_contrast(hc);

    // A2 冷启动计时起点：**进程进入 main 即开始**，覆盖 eframe 窗口创建 +
    // 聚合全过程（M6 批次 6.2 起 CJK 字体改为后台线程加载，不在主路径上——
    // 旧注释"覆盖字体加载 22MB"已随异步化失效，首帧用 egui 默认字体）。
    let mut cold = ColdStartTimer::new();
    cold.mark_spawn_start();
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([APP_W, APP_H])
        // v4.7 D31：透明视觉恒创建——材质生效时 DWM 系统材质从面板半透明
        // 浓淡层下透出（M1 2026-09-13）；未生效（Win10 / 22621 以下回退）时
        // 面板不透明填充完整覆盖，视觉与既往一致。
        .with_transparent(true)
        // 启动静默双保险之二（其一为 with_visible(false)）：初始位置屏幕外 +
        // 初始不活跃。屏幕外位置保证 eframe 首帧强制 set_visible(true) 时
        // 用户看不到任何窗口；with_active(false) 防止强制显示瞬间夺取焦点
        // （焦点要等用户热键唤起时才给，设计稿 03 验收行）。
        .with_position([OFFSCREEN_X, OFFSCREEN_Y])
        .with_active(false)
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        // v4.10 D36：程序化允许缩放（原生边框仍隐藏，缩放由 ui/chrome.rs 的
        // 8 方向边缘热区接管，BeginResize 原生循环）；下限防缩破布局。
        .with_resizable(true)
        .with_min_inner_size([460.0, 400.0])
        .with_visible(false); // 初始隐藏，热键唤起
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "dd-run",
        options,
        Box::new(|cc| {
            setup_cjk_fonts(&cc.egui_ctx);
            // M5 批次 3：注册亮/暗双视觉 + 主题偏好（批次 4.0 起偏好来自
            // 持久化配置，缺省跟随系统；须在任何绘制前应用，egui 会按
            // 系统亮暗自动在两套 Style 间 re-resolve）。
            let settings = dd_gui::settings::Settings::load();
            // v4.13 D38：托盘菜单语言与生效语言同步（菜单每次右键即席创建，
            // 读共享原子量；此处设初值，设置页切换经 apply_lang 更新）。
            let resolved_lang = match settings.lang {
                dd_gui::settings::Lang::FollowSystem => dd_gui::platform::system_ui_lang(),
                l => l,
            };
            dd_gui::tray::set_tray_lang(resolved_lang);
            // R-19：托盘 tooltip / 菜单尾缀跟随当前热键组合（托盘线程 spawn 前
            // 写入初值；改绑注册成功后由 poll_hotkey 同步）。
            dd_gui::tray::set_tray_hotkey_label(dd_gui::settings::hotkey_combo_label(
                settings.hotkey_mods,
                settings.hotkey_vk,
            ));
            // v4.7 D31：启动先按不透明注册（HWND 未捕获、材质成败未知）；
            // 首个 ui 帧捕获 HWND 后由 refresh_backdrop 按结果切换浓淡层（M1）。
            theme::apply(
                &cc.egui_ctx,
                theme::theme_preference(settings.theme),
                None,
                theme::Colorization::from_settings(&settings),
            );
            // 常驻窗口方案（docs/cloak-launcher-2026-12-07.md §4.3）：不再发
            // 运行期 `Visible(false)`——窗口自首帧起一直 `WS_VISIBLE`，显隐唯一
            // 开关是 DWM cloak（首帧 ui 内先 cloak 再一次性 SW_SHOWNOACTIVATE）。
            // `with_visible(false)` 保留：它只决定「创建时不激活、不抢焦点」。
            //
            // P1 快速路径（§4.1 / §6.3）：`FastCtx` 与热键线程、UI 线程共持——
            // 热键线程读就绪帧/目标尺寸并直接 cloak off，UI 线程只写这些原子量。
            let panel_open = Arc::new(AtomicBool::new(false));
            let fast = FastCtx::new(Arc::clone(&panel_open));
            let hotkey = HotkeyThread::spawn(
                cc.egui_ctx.clone(),
                settings.hotkey_mods,
                settings.hotkey_vk,
                Arc::clone(&fast),
            );
            // 系统托盘（设计稿 10C：常驻图标 + 左键 toggle + 右键原生菜单 +
            // 唯一退出入口；失败线程内降级，不影响面板）。click_flag = Toggle
            // 点击在途旗标（修复失焦隐藏与 Toggle 的「闪黑又展示」竞态）。
            let tray_click_flag = Arc::new(AtomicBool::new(false));
            let tray = TrayThread::spawn(cc.egui_ctx.clone(), Arc::clone(&tray_click_flag));
            // v4.16 真机修复（拖拽后面板空白）重绘看门狗：面板打开期间每秒
            // 强制重绘一次——自愈「GL surface 在原生拖拽/缩放模态循环内
            // present 失败遗留的空白表面」（循环内无输入事件时 egui 不会自行
            // 重绘，空白会一直停留）。隐藏期间（panel_open=false）零唤醒。
            {
                let ctx = cc.egui_ctx.clone();
                let open = Arc::clone(&panel_open);
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    if open.load(std::sync::atomic::Ordering::Relaxed) {
                        ctx.request_repaint();
                    }
                });
            }
            // M3 磁盘桩缓存（读桩不拉起进程 A6；目录 = 数据根目录/cache）
            // PaletteApp 持有一份副本：设置页搜索引擎变更触发重聚合时复用。
            let cache = manifest::cache_dir().map(FrozenCache::new);
            // M3 A2 冷启动计时起点：进程就绪即开始（聚合线程随后启动）
            let mut cold = ColdStartTimer::new();
            cold.mark_spawn_start();
            // 可配置搜索引擎（2026-09-05）：spawn 前把引擎表注入 websearch
            // 扩展环境（DD_WEBSEARCH_ENGINES），面板「网络搜索」按配置渲染。
            let engines_env = settings.search_engines_env();
            let disabled = settings.disabled_extensions.clone();
            // 2026-12-08 索引范围：冷启动也走覆盖副本，否则 sidecar 读不到
            // DD_EXT_CFG_INDEX_SCOPE，范围设置要等首次重聚合才生效。
            let ext_settings = settings.ext_settings_with_index_scope();
            // 2026-12-07 文件搜索后端：冷启动也要带 DDRUN_DISABLE_EVERYTHING。
            let file_search_use_everything = settings.file_search_use_everything;
            let (agg_tx, agg_rx) = mpsc::channel();
            spawn_aggregation(
                agg_tx,
                cache.clone(),
                engines_env,
                disabled,
                resolved_lang,
                file_search_use_everything,
                ext_settings,
            );
            let mut app = PaletteApp::new(
                hotkey,
                tray.events,
                tray_click_flag,
                agg_rx,
                cold,
                cache,
                settings,
                panel_open,
                fast,
            );
            // §5.1：装载使用频次（usage.json → pool.usage → Root 排序快照）。
            // 保持 PaletteApp::new 纯注入（8 参数不变），文件系统副作用在此显式装配。
            app.load_usage();
            // N20：装载搜索历史（history.json → 内存表；R-02 读写惯例同上）。
            app.load_query_history();
            // 加固②：启动骤降检测（config 命令数较备份环最新档骤降 → toast
            // 指引设置页恢复；备份缺失/为空/损坏静默不虚警）。
            app.check_startup_config_drop();
            // N17：命令热键槽启动同步（settings.command_hotkeys → 线程批量
            // 注册；slot 0 已在 spawn 时按 settings 注册）。
            app.sync_command_hotkey_slots();
            // §5.2：启动时检查更新（settings.check_updates，默认关；结果落地为
            // toast——面板隐藏期间暂存，下次唤起可见）。
            app.maybe_autostart_update_check();
            // 常驻窗口方案（§4.3 缺口 A2）：现有代码没有任何启动期 hide()，
            // 不补这一步「就绪帧」恒为空、首次唤起永远走 fallback，且启动窗口
            // 尺寸是 viewport 默认值。在聚合已 kicked off 之后按记忆/基准尺寸
            // 预约一帧就绪帧（窗口仍在屏幕外）。
            app.prime_ready_frame(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
