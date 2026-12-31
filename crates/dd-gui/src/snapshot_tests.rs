//! B1（dd-run-改进分析.md §3.2）：UI 快照金图测试（egui_kittest，仅 `cfg(test)`）。
//!
//! **金图职责边界**：只回归「布局 / 间距 / 配色 / 层级」——真实字体栈（msyh/
//! segoeui 是否有字、缺字码位）由 §4.9 的字体单测与真机走查覆盖，两者互补。
//!
//! **确定性设计**（金图跨机器 / 跨 runner 逐字节稳定的三个前提）：
//! 1. **字体（2026-12-06 改）**：egui 内置字体 + 系统 `msyh.ttc`（face 1 =
//!    Microsoft YaHei UI，与生产同一个 face）+ 系统图标字体（Segoe Fluent
//!    Icons，Win10 回落 MDL2）。此前刻意只用内置字体，代价是中文与图标全画成
//!    方块——**中文排版零覆盖**，且本机 zh-CN / runner en-US 两套文案两套宽度。
//!    现在语言钉死 `Lang::ZhCn`（见 `snapshot_app_with`），字体取系统真字形，
//!    缺中文字体时 `install_test_fonts` 直接 panic（宁可红，也不把 tofu 烘成
//!    正典）。
//! 2. **动画**：`ui_animations = false`（Settings 覆盖）+ 空查询静态态。
//! 3. **数据**：预发一条**完整** `AggregatePayload`（聚合已完成语义），
//!    避免 Loading 转圈等逐帧变化；列表内容为固定夹具项。
//!
//! 代价：正典因此钉在「runner 镜像的雅黑版本」上，镜像换字体版本会整体漂移，
//! 需按 §7.2 的 `update_snapshots` 轮重生成——这与 WARP 光栅化漂移同一性质，
//! 由 CI 正典机制兜住，换来的是中文界面终于进了回归网。
//!
//! 出图 / 更新金图（**必须带 `-- --ignored`**：十八测试已标 `#[ignore]`，
//! 不加则不会执行）：
//! `UPDATE_SNAPSHOTS=1 cargo test -p dd-gui --lib snapshot -- --ignored`；
//! 快照文件在 `crates/dd-gui/tests/snapshots/`（kittest 默认位置）。
//! 与产品体积零关联：dev-dependencies 不进任何产物。
//!
//! **金图正典环境（2026-10-31 迁移，CI 基建攻坚记档）**：GH Windows 镜像
//! 10-25 轮换后，runner WARP 文字光栅化漂移（对 10-25 金图 ~700-9900 像素/
//! 图失配，阈值 10.0 仍 700+ 失败 = 非 AA 噪音；本机同工作副本对旧金图
//! 6/6 全绿 → 漂移在 runner 侧；windows-2022 与 windows-latest 同款 →
//! 钉扎方案不成立）。现行金图 = CI runner 重生成正典（R9 run
//! 41157013020 重生成，base64 落日志回传入库）；**本地 opt-in 比对自此
//! 失配**（~700px 同幅镜像反向失配，逐图直方图与 runner 侧对称，本机
//! 实测记档）——属已知环境差异，金图护栏职责由 CI snapshot job 独担。
//!
//! **R10（2026-12-08）**：镜像再次轮换（`windows-2022` 底层换代），四张
//! 设置页金图（general / appearance / extensions / high_contrast_settings）
//! 出现 18k–26k 像素的纯光栅化漂移（`.diff.png` 只压文字与卡片描边，无
//! 内容位移），`settings_search` 另有真实改动（新增「索引范围」卡片）。
//! 按本文件既定流程以 `workflow_dispatch`（`update_snapshots=true`，
//! run 48062274658）在本 job 环境重生成全部金图并入库——换代即迁移正典，
//! 不是调宽容差。
//!
//! **R11（2026-12-09）**：搜索设置「搜索行为」卡新增第 4 行「Everything 搜索」
//! 开关（`file-search-everything-switch-plan-2026-12-07.md`），`settings_search`
//! 出现真实内容改动（117,391 → 115,928 B，其余 18 张逐字节未变）。同流程
//! `workflow_dispatch`（`update_snapshots=true`，run 48225059464）重生成，
//! 只回写这一张。
//!
//! **R12（2026-12-28）**：搜索框底边改为「有输入停呼吸满宽、失焦蓝条不消失」，
//! 静态路径（`ui_animations=false`）同样失焦满宽。`confirm_critical` 模态框
//! 抢走搜索框焦点，底边由原先未聚焦不画变为常显（差异 1173px，集中于搜索框
//! 底边），其余场景因搜索框本身聚焦而金图不变。同流程 `workflow_dispatch`
//! （`update_snapshots=true`）重生成，只回写 `confirm_critical.png`。

use crate::app::aggregate_job::{AggregateEvent, AggregatePayload};
use crate::settings::{Settings, ThemePref};
use crate::state::PanelItem;
use crate::test_support::item_with;
use crate::tray::TrayEvent;
use dd_protocol::model::CommandRef;
use eframe::egui;
use std::sync::mpsc;
use std::sync::Arc;

/// 快照面板尺寸：与真机默认 650×440 一致（分析文档 §3.2 口径）。
const SNAPSHOT_SIZE: egui::Vec2 = egui::vec2(650.0, 440.0);

/// 固定夹具列表项：一条拉丁行名 + 一条中文行名（后者压 YaHei 的字宽、基线
/// 与省略行为）。两行 id/标题必须不同：egui 对重复 widget ID 会在画布上叠加
/// 调试告警（debug 构建），毁掉金图。
fn fixture_items() -> Vec<PanelItem> {
    let mut calc = item_with("com.ddrun.calc", CommandRef::Invoke);
    calc.id = "Calculator".to_string();
    calc.title = "Calculator".to_string();
    calc.pinyin = crate::state::pinyin_haystack(&calc.title);
    let mut apps = item_with(
        "com.ddrun.apps",
        CommandRef::Page {
            page_id: "apps".to_string(),
        },
    );
    apps.id = "All Apps".to_string();
    // 中文行名（2026-12-06）：夹具要压中文行名的宽度与省略行为，纯 ASCII
    // 标题测不出 YaHei 的字宽问题。
    apps.title = "所有应用".to_string();
    apps.pinyin = crate::state::pinyin_haystack(&apps.title);
    vec![calc, apps]
}

/// 构造「聚合已完成 + 指定主题 + 关动画」的 `PaletteApp`（快照专用夹具）：
/// 空 channel 注入同 [`crate::test_support`]，但聚合通道预发一条完整 payload
/// （`payload_items` = 首帧落地后的 Root 列表内容），使首帧即「首屏就绪」态
/// （无 Loading 动画）；`configure` 在 `visible` 置真后对应用做最后的状态
/// 摆放（页面栈 / 右键菜单等）。
///
/// **注意时序**：payload 在首帧被 [`poll`](crate::app::poll_aggregate) 消费并
/// **重置 Root 列表**——configure 里对 `stack.root_mut().list` 的摆放会被
/// 覆盖（results_selected 首版即踩中，两图逐字节相同）；跨首帧的状态（如
/// 选中行）须经 `harness.state_mut()` 在首帧后摆放。
fn snapshot_app_with(
    theme: ThemePref,
    payload_items: Vec<PanelItem>,
    configure: impl FnOnce(&mut crate::app::PaletteApp),
) -> crate::app::PaletteApp {
    use dd_host::cache::ColdStartTimer;

    let settings = Settings {
        theme,
        // 快照固定布局，不继承产品默认隐藏 Apps 的首屏过滤。
        open_view: crate::settings::OpenView::All,
        ui_animations: false,
        // 语言钉死在 zh-CN（2026-12-06）：`FollowSystem` 会让金图随机器 locale
        // 漂移（本机 zh-CN、runner en-US，两套文案两套宽度）。中文才是产品的
        // 主界面，金图就按它出，跨机器也不再取决于系统语言。
        lang: crate::settings::Lang::ZhCn,
        ..Settings::default()
    };

    let (_ttx, tray_rx) = mpsc::channel::<TrayEvent>();
    let (atx, agg_rx) = mpsc::channel::<crate::app::aggregate_job::AggregateEvent>();
    // 预发完整聚合结果：空查询首屏 = 固定夹具项 + 单一 Warm 源摘要。
    let _ = atx.send(AggregateEvent::Full(AggregatePayload {
        items: payload_items,
        sources: vec![],
        processes: vec![],
        exts: vec![],
        trust: Default::default(),
        ledger_state: dd_host::trust::LedgerState::Ok,
        skipped: vec![],
        inproc_specs: Default::default(),
    }));

    let mut app = crate::app::PaletteApp::new(
        crate::hotkey::HotkeyThread::dummy(),
        tray_rx,
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        agg_rx,
        ColdStartTimer::new(),
        None,
        settings,
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        crate::fast_path::FastCtx::new(Arc::new(std::sync::atomic::AtomicBool::new(false))),
    );
    // 构造点 visible = false（等热键唤起）——快照要画首屏，显式置真。
    // 直构不触 main.rs 的窗口显现链路（Show 队列等），仅应用态布尔。
    app.window_mut().visible = true;
    configure(&mut app);
    app
}

/// 金图 16（loading_dark）专用夹具：**不**投递聚合结果，并保留发送端，
/// 让 channel 始终「连接但空」——`poll_aggregate` 不会走 Disconnected 兜底，
/// 首帧稳定停在「聚合中 + 零项」骨架态。动画关闭 → 骨架时间固定为 0。
fn snapshot_app_loading(theme: ThemePref) -> crate::app::PaletteApp {
    use dd_host::cache::ColdStartTimer;

    let settings = Settings {
        theme,
        open_view: crate::settings::OpenView::All,
        ui_animations: false,
        // 语言钉死在 zh-CN（2026-12-06）：`FollowSystem` 会让金图随机器 locale
        // 漂移（本机 zh-CN、runner en-US，两套文案两套宽度）。中文才是产品的
        // 主界面，金图就按它出，跨机器也不再取决于系统语言。
        lang: crate::settings::Lang::ZhCn,
        ..Settings::default()
    };
    let (_ttx, tray_rx) = mpsc::channel::<TrayEvent>();
    let (atx, agg_rx) = mpsc::channel::<crate::app::aggregate_job::AggregateEvent>();
    // 泄漏发送端（测试进程级）：断开会让聚合通道判 Disconnected 并停加载态。
    std::mem::forget(atx);
    let mut app = crate::app::PaletteApp::new(
        crate::hotkey::HotkeyThread::dummy(),
        tray_rx,
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        agg_rx,
        ColdStartTimer::new(),
        None,
        settings,
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        crate::fast_path::FastCtx::new(Arc::new(std::sync::atomic::AtomicBool::new(false))),
    );
    app.window_mut().visible = true;
    app.pool_mut().aggregating = true;
    app
}

/// 金图生成时的产品版本（金图正典 = 2026-10-31 R9 于 CI runner 重生成，
/// 当时版本 0.2.1）。钉扎后**发版 bump 不再触发 settings_appearance 金图
/// 漂移**（v0.3.0 发版实测：版本徽标换字导致 34 px 失配）。
const SNAPSHOT_UI_VERSION: &str = "0.2.1";

/// 测试态 UI 版本钉扎（OnceLock：同一测试进程内一次性生效）。
static PINNED_UI_VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// 供设置页版本徽标读取的钉扎值（无钉扎时返回 `None`，生产路径不受影响）。
pub(crate) fn pinned_ui_version() -> Option<&'static str> {
    PINNED_UI_VERSION.get().copied()
}

/// 金图 harness：固定尺寸 + 固定主题 + 固定 pixels_per_point（1.0，屏蔽
/// 环境 DPI 差异）+ wgpu 渲染（`egui_kittest` `wgpu` feature，CI 走软件
/// 适配器：Windows = WARP / Linux = lavapipe）。
fn snapshot_harness(
    theme: egui::Theme,
    payload_items: Vec<PanelItem>,
    configure: impl FnOnce(&mut crate::app::PaletteApp),
) -> egui_kittest::Harness<'static, crate::app::PaletteApp> {
    let _ = PINNED_UI_VERSION.set(SNAPSHOT_UI_VERSION);
    egui_kittest::Harness::builder()
        .with_size(SNAPSHOT_SIZE)
        .with_theme(theme)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_eframe(move |cc| {
            // T-01：注册 semibold 别名并置 ready，让金图覆盖命名族布局
            // （默认字体无 CJK，但仍验证字体族绑定与行高/字距逻辑）。
            crate::platform::install_test_fonts(&cc.egui_ctx, true);
            snapshot_app_with(
                match theme {
                    egui::Theme::Light => ThemePref::Light,
                    egui::Theme::Dark => ThemePref::Dark,
                },
                payload_items,
                configure,
            )
        })
}

/// 金图 1：空查询暗色（首屏基准态——搜索框 / 空态提示 / 页脚三段）。
///
/// `#[ignore]`：**不进常规三关**。三平台 CI job 的 `cargo test` 无 GPU 保障
/// （linux runner 无 lavapipe 预装时 wgpu 建适配器即 panic），且金图当前为
/// 本机 GPU 生成、WARP 像素一致性待首跑验证——由专用 `snapshot` job 显式
/// `-- --ignored` 运行（ci.yml），本地出图 / 更新见模块文档。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_empty_query_dark() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |_| {});
    harness.run();
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 2);
    harness.snapshot("empty_query_dark");
}

/// 金图 2：空查询亮色（配色回归的第二主题腿；布局与暗色同构，只换 token）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_empty_query_light() {
    let mut harness = snapshot_harness(egui::Theme::Light, fixture_items(), |_| {});
    harness.run();
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 2);
    harness.snapshot("empty_query_light");
}

/// 金图 16：首屏聚合 Loading（Spinner 24/2/1.5s + 3 条骨架行）——
/// 回归 C 批 Loading 几何；`ui_animations=false` 下骨架静态（time=0）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_loading_dark() {
    let _ = PINNED_UI_VERSION.set(SNAPSHOT_UI_VERSION);
    let mut harness = egui_kittest::Harness::builder()
        .with_size(SNAPSHOT_SIZE)
        .with_theme(egui::Theme::Dark)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_eframe(|cc| {
            crate::platform::install_test_fonts(&cc.egui_ctx, true);
            snapshot_app_loading(ThemePref::Dark)
        });
    // 聚合在途 = 每帧 request_repaint（mod.rs），`run()` 会因持续重绘超步数
    // 上限；用固定两帧步进（骨架在动效关闭下是静态的，帧数不影响像素）。
    harness.run_steps(2);
    assert!(
        harness.state().pool().aggregating,
        "空通道应保持聚合中（未走 Disconnected 兜底）"
    );
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 0);
    harness.snapshot("loading_dark");
}

/// 5 条结果夹具（金图 3 / 6 用）：标题 ASCII、id 互异（重复 widget ID 会在
/// 画布叠加 debug 告警，见模块教训记档）。
fn fixture_results() -> Vec<PanelItem> {
    ["Calculator", "All Apps", "Clock", "Notepad", "Terminal"]
        .into_iter()
        .map(|t| {
            let mut it = PanelItem::new(t);
            it.ext_id = "com.ddrun.apps".to_string();
            it
        })
        .collect()
}

/// 金图 3：有结果 + 选中第三行（5 条结果 + `move_down` ×2）——回归选中
/// 高亮条在列表中段的绘制。选中必须在**首帧后**经 `state_mut` 摆放：
/// payload 在首帧被消费并重置 Root 列表，首帧前摆的会被覆盖（首版踩中）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_results_selected() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_results(), |_| {});
    harness.run(); // 首帧：消费 payload，Root 列表落地
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 5);
    let app = harness.state_mut();
    let root = app.view_mut().stack.root_mut();
    root.list.move_down();
    root.list.move_down();
    assert_eq!(root.list.selected_index(), Some(2));
    harness.run(); // 次帧：中段选中态渲染
    harness.snapshot("results_selected");
}

/// 金图 4：嵌套页（Calculator 页，placeholder = 页标题、列表 3 项、
/// 页脚含 GoBack 键帽）——回归嵌套页 chrome 与 Root 的差异面。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_nested_page() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        let mut items: Vec<PanelItem> = ["sin(0)", "cos(0)", "2+2"]
            .into_iter()
            .map(PanelItem::new)
            .collect();
        for it in &mut items {
            it.ext_id = "com.ddrun.calc".to_string();
        }
        app.view_mut()
            .stack
            .push(crate::navigation::PageState::nested(
                "calc",
                "Calculator",
                "com.ddrun.calc",
                items,
            ));
    });
    harness.run();
    harness.snapshot("nested_page");
}

/// 金图 5：设置-外观页（`is_settings` 页 + 默认分类 = Appearance）——
/// 回归设置视图卡片的排版基线（标题行 / pill 组 / 控件列）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_appearance() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        let mut page = crate::navigation::PageState::root(Vec::new());
        page.is_settings = true;
        app.view_mut().stack.push(page);
    });
    harness.run();
    harness.snapshot("settings_appearance");
}

/// 设置页指定栏目的快照夹具（§7.2 新增三张：常规 / 搜索 / 扩展）。
fn settings_page_harness(
    cat: crate::ui::settings_view::SettingsCategory,
) -> egui_kittest::Harness<'static, crate::app::PaletteApp> {
    snapshot_harness(egui::Theme::Dark, fixture_items(), move |app| {
        let mut page = crate::navigation::PageState::root(Vec::new());
        page.is_settings = true;
        app.view_mut().stack.push(page);
        app.draft_mut().settings_category = cat;
    })
}

/// 金图 12a：设置-外观页亮色（方案 v3.2：亮色 wash / 顶栏渐变 / 紫徽章，
/// 暗色金图无法覆盖亮色专属值 #d9e7f4 / #d1d1d1 / #7aa4c8）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_appearance_light() {
    let mut harness = snapshot_harness(egui::Theme::Light, fixture_items(), |app| {
        let mut page = crate::navigation::PageState::root(Vec::new());
        page.is_settings = true;
        app.view_mut().stack.push(page);
    });
    harness.run();
    harness.snapshot("settings_appearance_light");
}

/// 金图 12b：设置-常规页亮色（6 分区 + 亮色卡片描边 / wash 选中底）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_general_light() {
    let mut harness = snapshot_harness(egui::Theme::Light, fixture_items(), |app| {
        let mut page = crate::navigation::PageState::root(Vec::new());
        page.is_settings = true;
        app.view_mut().stack.push(page);
        app.draft_mut().settings_category = crate::ui::settings_view::SettingsCategory::General;
    });
    harness.run();
    harness.snapshot("settings_general_light");
}

/// 金图 11：设置-常规页（打开视图 radio 卡 / 热键卡 / 自启占位 / 片段与自定义命令）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_general() {
    let mut harness = settings_page_harness(crate::ui::settings_view::SettingsCategory::General);
    harness.run();
    assert_eq!(
        harness.state().draft().settings_category,
        crate::ui::settings_view::SettingsCategory::General
    );
    harness.snapshot("settings_general");
}

/// 金图 12：设置-搜索页（搜索引擎卡：默认引擎行 / URL 模板输入 / 添加与重置）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_search() {
    let mut harness = settings_page_harness(crate::ui::settings_view::SettingsCategory::Search);
    harness.run();
    assert_eq!(
        harness.state().draft().settings_category,
        crate::ui::settings_view::SettingsCategory::Search
    );
    harness.snapshot("settings_search");
}

/// 金图 13：设置-扩展页（来源标识 / 信任状态 / 只读面板；夹具无扩展 → 空列表卡）。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_settings_extensions() {
    let mut harness = settings_page_harness(crate::ui::settings_view::SettingsCategory::Extensions);
    harness.run();
    assert_eq!(
        harness.state().draft().settings_category,
        crate::ui::settings_view::SettingsCategory::Extensions
    );
    harness.snapshot("settings_extensions");
}

/// 金图 6：右键菜单（锚定首行、锚点固定窗口坐标）——回归菜单卡片的
/// 分层 / 行排布 / 分隔线 / 快捷键右对齐。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_ctx_menu() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        use crate::app::ctx_menu::{CtxAction, CtxEntry, CtxMenuState, CtxRow};
        use crate::text::{CTX_GLYPH_COPY, CTX_GLYPH_FOLDER, CTX_GLYPH_OPEN};
        app.overlay_mut().ctx_menu = Some(CtxMenuState {
            visible_idx: 0,
            item_id: "Calculator".to_string(),
            rows: vec![
                CtxRow::Entry(CtxEntry {
                    glyph: CTX_GLYPH_OPEN,
                    label: "Open".to_string(),
                    shortcut: "Enter",
                    action: CtxAction::Default,
                }),
                CtxRow::Separator,
                CtxRow::Entry(CtxEntry {
                    glyph: CTX_GLYPH_FOLDER,
                    label: "Reveal in folder".to_string(),
                    shortcut: "",
                    action: CtxAction::RevealInFolder {
                        path: r"C:\Windows\System32\calc.exe".to_string(),
                    },
                }),
                CtxRow::Entry(CtxEntry {
                    glyph: CTX_GLYPH_COPY,
                    label: "Copy path".to_string(),
                    shortcut: "",
                    action: CtxAction::CopyText {
                        text: r"C:\Windows\System32\calc.exe".to_string(),
                    },
                }),
            ],
            anchor: egui::pos2(180.0, 118.0),
            focus: 0,
        });
    });
    harness.run();
    harness.snapshot("ctx_menu");
}

/// 金图 14：严重确认框（危险主按钮 / 两段说明 / 焦点环 / 遮罩）——
/// 回归 Dialog 600·24 几何与按钮排布。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_confirm_critical() {
    use crate::app::toast_state::ConfirmDialog;
    use crate::result::PendingConfirm;
    use dd_protocol::model::Sender;

    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        app.overlay_mut().confirm = Some(ConfirmDialog {
            ext_id: "com.ddrun.calc".to_string(),
            title: "Delete profile".to_string(),
            description: "This removes the saved profile and cannot be undone.".to_string(),
            confirm_label: "Delete".to_string(),
            is_critical: true,
            pending: PendingConfirm {
                command_id: "delete-profile".to_string(),
                sender: Sender::TopLevel,
                context: None,
            },
            focus_return: None,
        });
    });
    harness.run();
    assert!(harness.state().overlay().confirm.is_some());
    harness.snapshot("confirm_critical");
}

/// 金图 15：Error Toast（右下 292 宽 / 关闭按钮 / shadow8）——回归 C 批
/// Toast 重写后的几何与意图色。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_toast_error() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        app.show_error_toast("Command failed: access denied");
    });
    harness.run();
    assert!(harness.state().overlay().toast.is_some());
    harness.snapshot("toast_error");
}

/// 金图 7：`?` 速查页（定位到文件搜索导航键，覆盖 Ctrl+Backspace / Right
/// 双语说明与选中态）——回归帮助页分组、键位列与说明列排版。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_help_page() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_items(), |app| {
        app.open_help_page();
    });
    harness.run();
    let selected = harness
        .state()
        .view()
        .stack
        .current()
        .list
        .filtered()
        .position(|(_, item)| item.title == "Right")
        .expect("速查页应包含 Right 键位");
    harness
        .state_mut()
        .view_mut()
        .stack
        .current_mut()
        .list
        .set_selected(selected);
    harness.run();
    harness.snapshot("help_page");
}

#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_n6_title_highlight() {
    let mut harness = snapshot_harness(egui::Theme::Dark, fixture_results(), |_| {});
    harness.run();
    harness
        .state_mut()
        .view_mut()
        .stack
        .root_mut()
        .list
        .set_query("cal");
    harness.run();

    let root = harness.state().view().stack.root();
    assert_eq!(root.list.query(), "cal");
    assert_eq!(root.list.filtered().count(), 1);
    assert_eq!(root.list.title_highlight(0), &[0, 1, 2]);
    harness.snapshot("n6_title_highlight");
}

fn fixture_window_items() -> Vec<PanelItem> {
    ["Notepad - note.txt", "Explorer - Projects", "Terminal"]
        .into_iter()
        .enumerate()
        .map(|(idx, title)| {
            let cmd = dd_protocol::model::CommandItem {
                id: format!("window-{idx}"),
                title: title.to_string(),
                subtitle: Some(format!("process{idx}.exe")),
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            };
            crate::aggregator::to_panel_item(
                &cmd,
                "com.ddrun.windows",
                "Window",
                crate::settings::Lang::EnUs,
            )
        })
        .collect()
}

#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_n16_window_category() {
    let items = fixture_window_items();
    assert!(items.iter().all(|item| {
        item.ext_id == "com.ddrun.windows"
            && item.result_category.as_deref() == Some("Windows")
            && item.subtitle.ends_with(".exe")
    }));
    let mut harness = snapshot_harness(egui::Theme::Dark, items, |_| {});
    harness.run();
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 3);
    harness.snapshot("n16_window_category");
}

#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_n19_invalid_direct_marker() {
    let missing = std::env::temp_dir().join(format!(
        "ddrun-p2-4-missing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let items = crate::aggregator::custom_command_items(
        &[
            crate::settings::CustomCommand {
                title: "Missing tool".to_string(),
                keyword: "missing".to_string(),
                kind: crate::settings::CustomCommandKind::Path,
                target: missing.to_string_lossy().into_owned(),
            },
            crate::settings::CustomCommand {
                title: "Valid tool".to_string(),
                keyword: "valid".to_string(),
                kind: crate::settings::CustomCommandKind::Path,
                target: std::env::temp_dir().to_string_lossy().into_owned(),
            },
        ],
        crate::settings::Lang::EnUs,
    );
    assert!(items[0].tags.iter().any(|tag| tag == "invalid"));
    assert!(items[0].subtitle.starts_with("Path not found "));
    assert!(!items[1].tags.iter().any(|tag| tag == "invalid"));

    let mut harness = snapshot_harness(egui::Theme::Dark, items, |_| {});
    harness.run();
    assert_eq!(harness.state().view().stack.root().list.visible_count(), 2);
    harness.snapshot("n19_invalid_direct_marker");
}

/// A-06 金图夹具：经典「高对比度黑」系统色（黑底白字 + 青高亮，与
/// `theme::palette` 的 WCAG 单测同源）。`button_face` 取真实 HC 的纯黑面——
/// HC 下 hover/选中不靠底色区分，靠左侧 `highlight` 指示条。
fn hc_black() -> crate::theme::HcColors {
    crate::theme::HcColors {
        window: egui::Color32::from_rgb(0x00, 0x00, 0x00),
        window_text: egui::Color32::from_rgb(0xff, 0xff, 0xff),
        highlight: egui::Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: egui::Color32::from_rgb(0x00, 0x00, 0x00),
        button_face: egui::Color32::from_rgb(0x00, 0x00, 0x00),
        gray_text: egui::Color32::from_rgb(0x3f, 0xf2, 0x3f),
    }
}

/// 「高对比度白」夹具（白底黑字 + 深蓝高亮 + 灰面），覆盖 `is_light` 分支。
fn hc_white() -> crate::theme::HcColors {
    crate::theme::HcColors {
        window: egui::Color32::from_rgb(0xff, 0xff, 0xff),
        window_text: egui::Color32::from_rgb(0x00, 0x00, 0x00),
        highlight: egui::Color32::from_rgb(0x00, 0x00, 0x9f),
        highlight_text: egui::Color32::from_rgb(0xff, 0xff, 0xff),
        button_face: egui::Color32::from_rgb(0xc0, 0xc0, 0xc0),
        gray_text: egui::Color32::from_rgb(0x6d, 0x6d, 0x6d),
    }
}

/// 金图 17：高对比度（HC）黑方案的根页（A-06 收尾）——回归 HC 色板映射：
/// 面板/卡片同 `window` 底、全部文本 `windowText`、选中行靠左侧青色指示条、
/// 焦点/强调 `highlight`、Toast 在 HC 下补 1px 描边。
///
/// HC 覆盖走**线程本地**测试钩子（`theme::with_test_high_contrast`），
/// 不用进程级 `set_high_contrast`：金图并行执行时后者会污染其他图。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_high_contrast_root() {
    let hc = hc_black();
    crate::theme::with_test_high_contrast(Some(hc), || {
        assert_eq!(crate::theme::Palette::of(true).panel, hc.window);
        let mut harness = snapshot_harness(egui::Theme::Dark, fixture_results(), |app| {
            app.show_error_toast("Command failed: access denied");
        });
        harness.run();
        assert_eq!(harness.state().view().stack.root().list.visible_count(), 5);
        harness
            .state_mut()
            .view_mut()
            .stack
            .root_mut()
            .list
            .move_down();
        harness.run();
        assert_eq!(
            harness.state().view().stack.root().list.selected_index(),
            Some(1)
        );
        harness.snapshot("high_contrast_root");
    });
}

/// 金图 18：高对比度（HC）白方案的设置-常规页——覆盖 `is_light` 分支：
/// 白底黑字、深蓝高亮、卡片与面板同底靠 `windowText` 描边分层、导航选中
/// 仍由指示条承担；同时验证 HC 覆盖在亮色 egui 主题下不产生低对比文字。
#[test]
#[ignore = "需 GPU/wgpu 适配器，由 CI snapshot job 显式运行（-- --ignored）"]
fn snapshot_high_contrast_settings() {
    let hc = hc_white();
    crate::theme::with_test_high_contrast(Some(hc), || {
        assert_eq!(crate::theme::Palette::of(false).panel, hc.window);
        let mut harness = snapshot_harness(egui::Theme::Light, fixture_items(), |app| {
            let mut page = crate::navigation::PageState::root(Vec::new());
            page.is_settings = true;
            app.view_mut().stack.push(page);
            app.draft_mut().settings_category = crate::ui::settings_view::SettingsCategory::General;
        });
        harness.run();
        assert_eq!(
            harness.state().draft().settings_category,
            crate::ui::settings_view::SettingsCategory::General
        );
        harness.snapshot("high_contrast_settings");
    });
}

/// 默认图标夹具（预览出图与解析层用例共用）：当前产品实际启用的内置扩展在真机
/// 会发出的全部默认/兜底字形码位——首屏 5 条（calc / shell / apps 兜底 / 文件与
/// 网络搜索 / 窗口行）+ 文件搜索回落档的 12 类文件类型，标题取真机形态。
fn fluent_fixture_items() -> Vec<PanelItem> {
    use dd_protocol::model::{CommandRef, Icon, IconKind};
    let rows: [(char, &str, &str); 17] = [
        ('\u{E8EF}', "Calculator", "计算"),
        ('\u{E756}', "打开终端", "Shell"),
        ('\u{E7C4}', "Notepad", "应用"),
        ('\u{E721}', "文件搜索", "文件"),
        ('\u{E7F4}', "新版本启动面板宽高变化", "窗口"),
        ('\u{E8B7}', "Downloads", "文件夹"),
        ('\u{E8B8}', "dd-run-0.4.2-portable.zip", "压缩包"),
        ('\u{E8A5}', "报价单-2026-Q3-最终版-已审核.xlsx", "文档"),
        ('\u{E7C3}', "settings.bak", "文件"),
        ('\u{E943}', "search.rs", "代码"),
        ('\u{E71D}', "dd-run-0.4.2.exe", "可执行"),
        ('\u{E8B9}', "壁纸_项目发布_final_v2.png", "图片"),
        ('\u{EC4F}', "meeting-2026-12-11.m4a", "音频"),
        ('\u{E714}', "demo-fluent-icons.mp4", "视频"),
        ('\u{E713}', "config.json", "配置"),
        ('\u{E8D2}', "Inter-Variable.ttf", "字体"),
        ('\u{E736}', "Fluent 2 设计指南.epub", "电子书"),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (ch, title, section))| {
            let mut it = PanelItem::new(*title);
            it.id = format!("row-{i}");
            it.ext_id = "com.ddrun.calc".to_string();
            it.icon = Some(Icon {
                kind: IconKind::Glyph,
                value: ch.to_string(),
            });
            it.section = (*section).to_string();
            it.pinyin = crate::state::pinyin_haystack(title);
            it.command = CommandRef::Invoke;
            it
        })
        .collect()
}

/// 解析层用例（不需要 GPU、不进金图）：`ui::fluent` 登记的每个码位都必须解析成
/// `IconView::Fluent`，未登记码位与多码位串必须回落 `IconView::Glyph`——金图只
/// 证明「画出来是什么样」，这一条证明「映射本身对、且每个码位只建一次纹理」。
#[test]
fn default_glyphs_resolve_to_fluent_textures() {
    use crate::ui::icons::IconView;
    use dd_protocol::model::{Icon, IconKind};

    let ctx = egui::Context::default();
    let mut app = snapshot_app_with(ThemePref::Dark, Vec::new(), |_| {});

    // 全部登记码位（直接从表里取，避免用例与映射表各写一份清单）
    let mapped: Vec<char> = crate::ui::fluent::mapped_codepoints().collect();
    assert!(mapped.len() >= 17, "映射表至少覆盖默认 5 + 文件类型 12");
    let mut values: Vec<String> = mapped.iter().map(|ch| ch.to_string()).collect();
    // 追加两条必须回落字形的：未登记码位（菜单专用字形）、多码位串
    values.push("\u{E8E5}".to_string());
    values.push("\u{E721}\u{E8EF}".to_string());
    let fallback_start = mapped.len();

    let items: Vec<PanelItem> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut it = PanelItem::new("x");
            it.id = format!("case-{i}");
            it.icon = Some(Icon {
                kind: IconKind::Glyph,
                value: v.clone(),
            });
            it
        })
        .collect();
    let refs: Vec<(usize, &PanelItem)> = items.iter().enumerate().collect();

    let (views, writes) = crate::ui::icons::resolve_icons_readonly(app.view(), &ctx, &refs);
    for (idx, ch) in mapped.iter().enumerate() {
        assert!(
            matches!(views.get(&idx), Some(IconView::Fluent { .. })),
            "码位 U+{:04X} 应走 Fluent 位图",
            *ch as u32
        );
    }
    for (idx, value) in values.iter().enumerate().skip(fallback_start) {
        assert!(
            matches!(views.get(&idx), Some(IconView::Glyph { .. })),
            "未登记/多码位 {value} 必须回落字形"
        );
    }
    assert_eq!(
        writes.fluent_textures_created(),
        fallback_start,
        "每个登记码位各建一次纹理"
    );

    // 落盘后再解析：必须命中缓存、不再新建纹理（否则每帧都会重传 GPU 纹理）
    crate::ui::icons::ingest_icon_writes(app.view_mut(), writes);
    let (views2, writes2) = crate::ui::icons::resolve_icons_readonly(app.view(), &ctx, &refs);
    assert_eq!(
        writes2.fluent_textures_created(),
        0,
        "缓存命中不应重复建纹理"
    );
    assert!(matches!(views2.get(&0), Some(IconView::Fluent { .. })));
}

/// 出图（非金图）：默认图标 Fluent 2 化的**人工核对**工具（2026-12-11）。
///
/// 与上面十八张金图不同，这里**不比对、不落正典**：只把「列表行会渲染成什么样」
/// 写成 PNG，供换图/调尺寸时肉眼核对（不必装包、不必等 CI 快照 job）。
/// 跑法（**必须带 `-- --ignored`**）：
/// `cargo test -p dd-gui --lib fluent_icon_preview -- --ignored --nocapture`
/// 产物：`target/fluent-trial/fluent-{dark,light,hc}.png`
#[test]
#[ignore = "手动出图（不比对金图）"]
fn fluent_icon_preview() {
    let items = fluent_fixture_items();

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fluent-trial");
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(650.0, 1560.0))
            .with_theme(theme)
            .with_pixels_per_point(1.0)
            .wgpu()
            .build_eframe({
                let items = items.clone();
                move |cc| {
                    crate::platform::install_test_fonts(&cc.egui_ctx, true);
                    snapshot_app_with(
                        match theme {
                            egui::Theme::Light => ThemePref::Light,
                            egui::Theme::Dark => ThemePref::Dark,
                        },
                        items,
                        |_| {},
                    )
                }
            });
        harness.run();
        let img = harness.render().expect("渲染应成功");
        let path = dir.join(format!("fluent-{name}.png"));
        img.save(&path).expect("写 PNG");
        println!("wrote {}", path.display());
    }

    // 高对比度腿（CI 金图未覆盖 HC 下的位图图标）：确认 tint 走 HC 的 windowText，
    // 而不是被亮/暗主题色写死。
    let hc = hc_black();
    crate::theme::with_test_high_contrast(Some(hc), || {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(650.0, 1560.0))
            .with_theme(egui::Theme::Dark)
            .with_pixels_per_point(1.0)
            .wgpu()
            .build_eframe({
                let items = items.clone();
                move |cc| {
                    crate::platform::install_test_fonts(&cc.egui_ctx, true);
                    snapshot_app_with(ThemePref::Dark, items, |_| {})
                }
            });
        harness.run();
        let img = harness.render().expect("渲染应成功");
        let path = dir.join("fluent-hc.png");
        img.save(&path).expect("写 PNG");
        println!("wrote {}", path.display());
    });
}

/// 输入模态（2026-12-11 真机反馈）：键盘按键后 hover 视觉必须让位，指针一动立刻还回。
/// 用 kittest 真事件驱动，断言落在 `window.keyboard_leading`（行渲染直接消费它）。
///
/// **不挂 wgpu**：断言只看输入状态机，不需要像素——CI 的 linux/macos runner 没有
/// GPU adapter，挂了就会在 `Harness::wgpu()` 处 panic（run `48737740995` 实测）。
/// **`ready = false`**：`install_test_fonts(..., true)` 会置进程级 `SEMIBOLD_READY`，
/// 别的单测随后用裸 `egui::Context`（没绑命名族）调 `semibold()` 就会 panic
/// （同一 run 的 macos `fluent_button_width_has_fluent_minimum` 即此）。
#[test]
fn keyboard_input_suppresses_hover_until_pointer_moves() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(650.0, 560.0))
        .with_theme(egui::Theme::Light)
        .with_pixels_per_point(1.0)
        .build_eframe(|cc| {
            crate::platform::install_test_fonts(&cc.egui_ctx, false);
            snapshot_app_with(ThemePref::Light, fixture_results(), |_| {})
        });
    harness.run();

    // 指针进入列表行：hover 可用
    harness.hover_at(egui::pos2(400.0, 200.0));
    harness.run();
    assert!(
        !harness.state().window().keyboard_leading,
        "指针活动后应回到鼠标主导（hover 可用）"
    );

    // 键盘 ↓：选中移动，hover 视觉让位
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert!(
        harness.state().window().keyboard_leading,
        "按键后应进入键盘主导（hover 填充/tooltip 关闭）"
    );

    // 没有任何输入：保持键盘主导（不逐帧抖回）
    harness.run();
    assert!(
        harness.state().window().keyboard_leading,
        "无输入应保持上一帧状态"
    );

    // 指针移动 1px：立即交还鼠标
    harness.hover_at(egui::pos2(401.0, 200.0));
    harness.run();
    assert!(
        !harness.state().window().keyboard_leading,
        "指针真实移动应交还鼠标主导"
    );

    // 输入法/键盘提交文字（没有 Key 事件、只出 Text）：同样算键盘输入
    harness.event(egui::Event::Text("t".into()));
    harness.run();
    assert!(
        harness.state().window().keyboard_leading,
        "打字（含输入法 Text）也应进入键盘主导"
    );
}

/// 热键捕获对话框（命令槽）内嵌下拉：物理指针点击选项必须落值且**不关闭**
/// 对话框；点遮罩外仍取消。回归 2026-12-31 QA 的 b2（双 Area：面板 Tooltip +
/// 遮罩 Foreground 夹住 Popup → 选项点不到且遮罩 outside-click 关窗）。
#[test]
fn hotkey_dialog_command_slot_dropdown_click_keeps_dialog_open() {
    use egui_kittest::kittest::Queryable;
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(780.0, 700.0))
        .with_theme(egui::Theme::Light)
        .with_pixels_per_point(1.0)
        .build_eframe(|cc| {
            crate::platform::install_test_fonts(&cc.egui_ctx, false);
            snapshot_app_with(ThemePref::Light, Vec::new(), |app| {
                let mut page = crate::navigation::PageState::root(Vec::new());
                page.is_settings = true;
                app.view_mut().stack.push(page);
                app.draft_mut().settings_category =
                    crate::ui::settings_view::SettingsCategory::General;
                app.draft_mut().settings.custom_commands = vec![
                    crate::settings::CustomCommand::new(
                        "打开记事本",
                        "notepad",
                        crate::settings::CustomCommandKind::Url,
                        "https://example.com/1",
                    )
                    .unwrap(),
                    crate::settings::CustomCommand::new(
                        "打开计算器",
                        "calc",
                        crate::settings::CustomCommandKind::Url,
                        "https://example.com/2",
                    )
                    .unwrap(),
                ];
                app.hotkeys_mut().hotkey_capturing = true;
                app.hotkeys_mut().capture_target = crate::app::CaptureTarget::CommandSlot;
                app.hotkeys_mut().hotkey_pending = Some((0x0002, 0x41));
                app.hotkeys_mut().command_slot_keyword = "notepad".to_string();
            })
        });
    harness.run_steps(4);
    assert!(harness.state().hotkeys().hotkey_capturing);

    // 点开下拉（物理指针：节点中心）。
    harness.get_by_label("打开记事本（notepad）").click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label("打开计算器（calc）").is_some(),
        "下拉弹层应展开且选项进入可访问树"
    );

    // 物理点击弹层选项：应落值、弹层关闭、对话框保持打开。
    harness.get_by_label("打开计算器（calc）").click();
    harness.run_steps(4);
    let hot = harness.state().hotkeys();
    assert!(hot.hotkey_capturing, "点下拉选项不得关闭热键对话框");
    assert_eq!(hot.command_slot_keyword, "calc", "选中项关键词应落值");
    assert!(
        harness.query_by_label("打开记事本（notepad）").is_none(),
        "选中后下拉弹层应收起（未选中的选项不再在树中）"
    );
    assert!(
        harness.query_by_label("打开计算器（calc）").is_some(),
        "触发按钮标签应更新为已选关键词"
    );
    assert_eq!(hot.hotkey_pending, Some((0x0002, 0x41)), "候选热键不丢");

    // 点遮罩外侧 (4,4)：仍按模态语义取消并关闭对话框。
    let outside = egui::pos2(4.0, 4.0);
    harness.event(egui::Event::PointerMoved(outside));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    harness.run_steps(4);
    assert!(
        !harness.state().hotkeys().hotkey_capturing,
        "点遮罩外部应取消并关闭对话框"
    );
}

/// 出图（非金图）：键盘主导前后各出一张，用于肉眼核对「不会两行同时亮」。
/// 跑法：`cargo test -p dd-gui --lib hover_modal_preview -- --ignored --nocapture`
/// 产物：`target/fluent-trial/hover-{pointer,after-key,after-move}.png`
#[test]
#[ignore = "手动出图（不比对金图）"]
fn hover_modal_preview() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fluent-trial");
    std::fs::create_dir_all(&dir).unwrap();

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(650.0, 560.0))
        .with_theme(egui::Theme::Light)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_eframe(|cc| {
            crate::platform::install_test_fonts(&cc.egui_ctx, true);
            snapshot_app_with(ThemePref::Light, fixture_results(), |_| {})
        });
    harness.run();

    let shoot = |harness: &mut egui_kittest::Harness<'static, crate::app::PaletteApp>,
                 name: &str| {
        let img = harness.render().expect("渲染应成功");
        let path = dir.join(format!("hover-{name}.png"));
        img.save(&path).expect("写 PNG");
        println!("wrote {}", path.display());
    };

    harness.hover_at(egui::pos2(400.0, 200.0));
    harness.run();
    shoot(&mut harness, "pointer");

    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    shoot(&mut harness, "after-key");

    harness.hover_at(egui::pos2(401.0, 200.0));
    harness.run();
    shoot(&mut harness, "after-move");
}

/// `IconKind::Path` 解析层：真实 PNG → `IconView::Texture`；不存在的路径 →
/// 占位 glyph + 负缓存（窗口行图标就是这条链路，不能只靠应用行的真机现状）。
#[test]
fn path_icon_resolves_to_texture_and_missing_file_falls_back() {
    use crate::ui::icons::IconView;
    use dd_protocol::model::{Icon, IconKind};

    let dir = std::env::temp_dir().join(format!("dd-run-path-icon-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("win-test.png");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([0x2b, 0x8c, 0xff, 0xff]))
        .save(&png)
        .expect("写测试 PNG");

    let ctx = egui::Context::default();
    let mut app = snapshot_app_with(ThemePref::Dark, Vec::new(), |_| {});
    let make = |id: &str, value: String| {
        let mut it = PanelItem::new("x");
        it.id = id.to_string();
        it.icon = Some(Icon {
            kind: IconKind::Path,
            value,
        });
        it
    };
    let items = [
        make("ok", png.to_string_lossy().to_string()),
        make(
            "missing",
            dir.join("nope.png").to_string_lossy().to_string(),
        ),
    ];
    let refs: Vec<(usize, &PanelItem)> = items.iter().enumerate().collect();
    let (views, writes) = crate::ui::icons::resolve_icons_readonly(app.view(), &ctx, &refs);
    assert!(
        matches!(views.get(&0), Some(IconView::Texture { .. })),
        "存在的 PNG 应解析成纹理（窗口行图标走的就是这条）"
    );
    assert!(
        matches!(views.get(&1), Some(IconView::Glyph { .. })),
        "缺失文件应回落占位 glyph"
    );

    // 落盘后第二次解析：存在项命中缓存、缺失项命中负缓存（都不再读盘）
    crate::ui::icons::ingest_icon_writes(app.view_mut(), writes);
    let (views2, writes2) = crate::ui::icons::resolve_icons_readonly(app.view(), &ctx, &refs);
    assert!(matches!(views2.get(&0), Some(IconView::Texture { .. })));
    assert!(matches!(views2.get(&1), Some(IconView::Glyph { .. })));
    assert_eq!(writes2.path_writes_created(), (0, 0));

    std::fs::remove_dir_all(&dir).ok();
}
