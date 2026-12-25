use super::*;
// O12：extension_rows 随扩展管理拆入 extensions 子模块（pub(super)）
use extensions::extension_rows;

#[test]
fn settings_category_default_is_appearance() {
    // §08 v4.6（B5）：默认选中首栏「外观」；open_settings 每次进入重置到
    // default（与 go_home 复位语义一致），栏目不落盘。
    assert_eq!(SettingsCategory::default(), SettingsCategory::Appearance);
}

/// B-2（X-2）：控件 32 / body1 14 / 下拉选项 32（Fluent medium 档）。
#[test]
fn control_typography_constants() {
    assert_eq!(CONTROL_H, 32.0);
    assert_eq!(CONTROL_FONT_PT, 14.0);
    assert_eq!(POPUP_ITEM_H, 32.0);
    assert_eq!(CARD_ICON, 20.0, "卡头图标 20（I-01）");
}

/// S-08：导航几何 = 图标 20 / 图标-文字距 16 / 指示条 4×20。
#[test]
fn nav_geometry_constants() {
    assert_eq!(NAV_ICON, 20.0);
    assert_eq!(NAV_ICON_GAP, 16.0);
    assert_eq!(NAV_BAR_W, 4.0);
    assert_eq!(NAV_BAR_H, 20.0);
    // 图标槽起点 12 + 20 + 16 = 文字左缘 48（与 S-08 规格一致）
    assert_eq!(12.0 + NAV_ICON + NAV_ICON_GAP, 48.0);
}

/// B-2：按钮宽预算——标准档最小 96（短文案不再收窄成「小胶囊」），
/// 小档最小 32；调用方排版预算与绘制宽度同源。
#[test]
fn fluent_button_width_has_fluent_minimum() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            assert_eq!(fluent_button_width(ui, "", 32.0), 96.0);
            assert_eq!(fluent_button_width(ui, "", 24.0), 32.0);
            assert!(fluent_button_width(ui, "恢复默认", 32.0) >= 96.0);
        });
    });
    out.textures_delta.clear();
}

/// D42/K3：下拉宽度自适应——①下限/上限两分支精确断言（短选项 = 180、
/// 超长选项 = 260）；②真实 zh/en 选项集落在 (180, 260] 区间内且不溢出。
/// 注：方案 §3.3「zh 常态落 180」估宽前提不成立——Esc 卡最长选项实为
/// 「先清除搜索内容，然后返回」（13 全角字 ≈188+），非「返回上一级
/// （默认）」；zh 按 fallback 字形计宽。
/// O5-a（2026-10-07）：`default_fonts` 移除后 headless 上下文字体集为空、
/// 测宽恒 0——装入系统 segoeui.ttf 复现「有拉丁字形」的测宽前提（测试仅
/// 在 windows CI / 真机跑，该文件必有）。
#[test]
fn dropdown_width_clamps_zh_and_en() {
    let ctx = egui::Context::default();
    let Ok(segoeui) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") else {
        // O6：非 Windows 平台无该系统字体——测宽前提不成立，优雅跳过
        // （Windows CI / 真机保持全覆盖）。
        eprintln!("skip: C:\\Windows\\Fonts\\segoeui.ttf 不可读（非 Windows 平台）");
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "segoeui".to_owned(),
        std::sync::Arc::new(egui::FontData::from_owned(segoeui)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("segoeui".to_owned());
    ctx.set_fonts(fonts);
    let mut out = ctx.run_ui(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            // ① 分支行为：短选项 → 下限 180；超长选项 → 上限 260。
            assert_eq!(dropdown_width(ui, &["Go"]), 180.0);
            assert_eq!(
                dropdown_width(
                    ui,
                    &["Clear the search first, then go back and then go back again"],
                ),
                260.0
            );
            // ② 真实选项集：zh/en 均在区间内（en 按最长英文选项撑宽）。
            let zh_labels = [
                "返回上一级（默认）",
                "先清除搜索内容，然后返回",
                "始终隐藏面板",
            ];
            let en_labels = [
                "Go back (default)",
                "Clear the search first, then go back",
                "Always hide the panel",
            ];
            let zh = dropdown_width(ui, &zh_labels);
            let en = dropdown_width(ui, &en_labels);
            assert!((180.0..=260.0).contains(&zh), "zh width = {zh}");
            assert!(en > 180.0 && en <= 260.0, "en width = {en}");
        });
    });
    // headless 无渲染后端：丢弃字体纹理增量（不消费会在 Drop 时 panic）。
    out.textures_delta.clear();
}

/// P2 v6：自绘滑杆的指针→档位纯函数——映射、越界钳制与零宽防除零。
#[test]
fn opacity_slider_value_maps_and_clamps() {
    assert_eq!(super::slider_value(0.0, 100.0, 0.0), 0);
    assert_eq!(super::slider_value(0.0, 100.0, 40.0), 40);
    assert_eq!(super::slider_value(0.0, 100.0, 100.0), 100);
    // 越界指针钳制到 0–100
    assert_eq!(super::slider_value(0.0, 100.0, -20.0), 0);
    assert_eq!(super::slider_value(0.0, 100.0, 150.0), 100);
    // 零宽防除零
    assert_eq!(super::slider_value(10.0, 0.0, 10.0), 0);
}

/// A-5/A-02：导航栏焦点循环——±1 四栏回绕；Home/End 的跳转由调用方
/// 直接给绝对下标（此处只验循环函数本身）。
#[test]
fn nav_next_index_wraps_four_categories() {
    let n = NAV_CATS.len();
    assert_eq!(n, 4);
    assert_eq!(nav_next_index(0, 1, n), 1);
    assert_eq!(nav_next_index(3, 1, n), 0, "末栏 ↓ 回绕到首栏");
    assert_eq!(nav_next_index(0, -1, n), 3, "首栏 ↑ 回绕到末栏");
    assert_eq!(nav_next_index(2, -1, n), 1);
    // 防御：空栏表不除零
    assert_eq!(nav_next_index(0, 1, 0), 0);
}

/// A-5/A-03：滑杆键盘步进与钳制——←/→ ±1、PgUp/PgDn ±10、Home/End
/// 0/100；非数值键返回 None。
#[test]
fn slider_key_steps_and_clamps() {
    use super::slider_key_step;
    assert_eq!(slider_key_step(50, egui::Key::ArrowLeft), Some(49));
    assert_eq!(slider_key_step(50, egui::Key::ArrowRight), Some(51));
    assert_eq!(slider_key_step(50, egui::Key::PageUp), Some(60));
    assert_eq!(slider_key_step(50, egui::Key::PageDown), Some(40));
    assert_eq!(slider_key_step(50, egui::Key::Home), Some(0));
    assert_eq!(slider_key_step(50, egui::Key::End), Some(100));
    // 边界钳制
    assert_eq!(slider_key_step(0, egui::Key::ArrowLeft), Some(0));
    assert_eq!(slider_key_step(100, egui::Key::ArrowRight), Some(100));
    assert_eq!(slider_key_step(5, egui::Key::PageDown), Some(0));
    assert_eq!(slider_key_step(95, egui::Key::PageUp), Some(100));
    // 非步进键
    assert_eq!(slider_key_step(50, egui::Key::Enter), None);
    assert_eq!(slider_key_step(50, egui::Key::ArrowUp), None);
}

#[test]
fn nav_cats_order_labels_unique() {
    // B5：左栏四栏与 8.1「栏目与内容映射」逐项一致（顺序 = 枚举声明序），
    // 标签互不重复（渲染按 NAV_CATS 顺序逐项绘制）。
    // v4.13：NAV_CATS 存 i18n key——按 zh 解析后断言（D38）。
    let labels: Vec<&str> = NAV_CATS
        .iter()
        .map(|(_, _, k)| crate::text::t(crate::settings::Lang::ZhCn, k))
        .collect();
    assert_eq!(labels, ["外观", "常规", "搜索", "扩展"]);
    let cats: Vec<SettingsCategory> = NAV_CATS.iter().map(|(c, _, _)| *c).collect();
    assert_eq!(
        cats,
        [
            SettingsCategory::Appearance,
            SettingsCategory::General,
            SettingsCategory::Search,
            SettingsCategory::Extensions,
        ],
        "栏目不得重复或缺漏"
    );
}

/// 扩展管理行：失败原因只在 `SourceStatus::Failed` 时给出（warm / stub → `None`），
/// 且停用集决定开关态。2026-09-10 增补——此前 `Failed.error` 从未被渲染，
/// 用户只能看到「暂时不可用」而无从得知原因。
#[test]
fn extension_rows_surface_failure_reason() {
    let exts = vec![
        dd_host::manifest::from_executable("a.exe".into(), "com.example.a", "Ext A"),
        dd_host::manifest::from_executable("b.exe".into(), "com.example.b", "Ext B"),
        dd_host::manifest::from_executable("c.exe".into(), "com.example.c", "Ext C"),
    ];
    let sources = vec![
        SourceSummary {
            id: "com.example.a".into(),
            name: "Ext A".into(),
            status: SourceStatus::Failed {
                error: "spawn 失败：os error 2（命令：a.exe）".into(),
            },
        },
        SourceSummary {
            id: "com.example.b".into(),
            name: "Ext B".into(),
            status: SourceStatus::Warm { commands: 2 },
        },
    ];
    let disabled = vec!["com.example.c".to_string()];
    // S-05：传空判定表 → 全部按 fail-closed 渲染（Pending / UserDir），
    // 本用例只关心失败原因与停用集，故同时锁定 fail-closed 口径。
    let trust: HashMap<String, Assessment> = HashMap::new();

    let rows = extension_rows(&exts, &disabled, &sources, &trust);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].enabled, "a 未停用 → 开关开");
    assert_eq!(
        rows[0].failed_reason.as_deref(),
        Some("spawn 失败：os error 2（命令：a.exe）"),
        "失败原因应透出（含被尝试的命令路径）"
    );
    assert!(rows[1].enabled, "b 未停用 → 开关开");
    assert_eq!(rows[1].failed_reason, None, "warm 态无失败原因");
    assert!(!rows[2].enabled, "c 在停用集内 → 开关关");
    assert_eq!(
        rows[2].failed_reason, None,
        "无运行态记录（未扫描到）→ 无失败原因"
    );
    // fail-closed：判定表缺项不得被渲染成「可信」
    assert_eq!(rows[0].trust, Trust::Pending, "缺项 → 待批准");
    assert_eq!(rows[0].origin, ExtOrigin::UserDir, "缺项 → 按用户安装显示");
    assert!(rows[0].needs_approval());
    // `from_executable("a.exe")` → dir = "" → 清单路径 = "<id>.json"
    assert_eq!(rows[0].manifest_path, "com.example.a.json");
    assert_eq!(rows[0].exe_path, "a.exe");
}

/// O14/F12：Assessment.sig_invalid（发行方签名校验失败）应透传到行数据，
/// 驱动设置页告警行（沿 R-12 sidecar_tampered 先例）。
#[test]
fn extension_rows_propagate_sig_invalid() {
    let exts = vec![dd_host::manifest::from_executable(
        "a.exe".into(),
        "com.example.a",
        "Ext A",
    )];
    let trust: HashMap<String, Assessment> = HashMap::new();
    // 无判定记录：sig_invalid 缺省 false
    let rows = extension_rows(&exts, &[], &[], &trust);
    assert!(!rows[0].sig_invalid);
    // 有记录且 sig_invalid 置位 → 透传
    let mut trust2 = HashMap::new();
    trust2.insert(
        "com.example.a".to_string(),
        Assessment {
            id: "com.example.a".to_string(),
            trust: Trust::Pending,
            origin: ExtOrigin::UserDir,
            sidecar_tampered: false,
            sig_invalid: true,
        },
    );
    let rows = extension_rows(&exts, &[], &[], &trust2);
    assert!(rows[0].sig_invalid, "sig_invalid 应透传到行数据");
}

/// S-05：信任状态与来源驱动行内按钮与标签（纯视图逻辑，不依赖 egui）。
#[test]
fn extension_rows_expose_trust_and_origin() {
    let exts = vec![
        dd_host::manifest::from_executable("x.exe".into(), "com.example.p", "P"),
        dd_host::manifest::from_executable("y.exe".into(), "com.ddrun.filesearch", "F"),
    ];
    let mut trust: HashMap<String, Assessment> = HashMap::new();
    trust.insert(
        "com.example.p".to_string(),
        Assessment {
            id: "com.example.p".to_string(),
            trust: Trust::Blocked,
            origin: ExtOrigin::UserDir,
            sidecar_tampered: false,
            sig_invalid: false,
        },
    );
    trust.insert(
        "com.ddrun.filesearch".to_string(),
        Assessment {
            id: "com.ddrun.filesearch".to_string(),
            trust: Trust::AutoTrusted,
            origin: ExtOrigin::Builtin,
            sidecar_tampered: false,
            sig_invalid: false,
        },
    );

    let rows = extension_rows(&exts, &[], &[], &trust);
    // 已阻止：需要审批按钮（撤销路径），标签键为 blocked
    assert!(rows[0].needs_approval());
    assert_eq!(rows[0].trust_key(), "set.ext.trust.blocked");
    assert_eq!(rows[0].origin_key(), "set.ext.origin.user");
    // 自动信任：无按钮、无状态标签（常态不占版面）
    assert!(!rows[1].needs_approval());
    assert_eq!(rows[1].trust_key(), "");
    assert_eq!(rows[1].origin_key(), "set.ext.origin.builtin");
}

/// 方案 v3.2 §12 卡头 / L2 守卫（源码扫描）：设置页所有 `draw_settings_card_frame`
/// 调用点都必须在闭包内经统一卡头（`draw_card_header` / `draw_card_badge` 或已知
/// 卡头助手）；所有 12/16 L2 小标题都经 `draw_section_title` 且其实现不绘制 glyph。
#[test]
fn settings_cards_and_section_titles_use_unified_helpers() {
    const SOURCES: [(&str, &str); 5] = [
        ("appearance.rs", include_str!("appearance.rs")),
        ("general.rs", include_str!("general.rs")),
        ("search.rs", include_str!("search.rs")),
        ("extensions.rs", include_str!("extensions.rs")),
        ("settings_view.rs", include_str!("../settings_view.rs")),
    ];
    const HEADERS: [&str; 9] = [
        "draw_card_header(",
        "draw_card_badge(",
        "draw_material_header(",
        "draw_bg_header(",
        "draw_keys_card_header(",
        "draw_extensions_header(",
        "draw_backup_card_header(",
        "draw_custom_commands_header(",
        "draw_engine_header_list(",
    ];
    let mut total = 0usize;
    for (file, src) in SOURCES {
        let mut rest = src;
        while let Some(pos) = rest.find("draw_settings_card_frame(") {
            total += 1;
            let tail = &rest[pos..];
            let end = tail
                .find("\n    });")
                .map(|i| i + "\n    });".len())
                .unwrap_or_else(|| panic!("{file}: 未能定位 draw_settings_card_frame 闭包结尾"));
            let body = &tail[..end];
            assert!(
                HEADERS.iter().any(|h| body.contains(h)),
                "{file}: draw_settings_card_frame 调用点缺少统一卡头"
            );
            rest = &rest[pos + "draw_settings_card_frame(".len()..];
        }
        // L2 小标题一律走 draw_section_title：设置页源码不得再手写 12px 卡题。
        for line in src.lines() {
            assert!(
                !(line.contains("semibold_title(") && line.contains("12.0")),
                "{file}: 12px L2 标题必须经 draw_section_title: {line}"
            );
        }
    }
    assert_eq!(
        total, 24,
        "设置页卡片调用点数量变化（当前 24），请确认新卡已挂统一卡头并同步本守卫"
    );
    // draw_section_title 不带 glyph（无图标）。
    let widgets = include_str!("widgets.rs");
    let start = widgets
        .find("pub(crate) fn draw_section_title")
        .expect("draw_section_title 定义存在");
    let end = widgets[start..]
        .find("\n/// 设置页卡片容器")
        .expect("draw_section_title 之后紧邻卡片容器定义")
        + start;
    let l2_src = &widgets[start..end];
    assert!(!l2_src.contains("glyph"), "L2 小标题不得绘制 glyph");
    assert!(!l2_src.contains("'\\u{"), "L2 小标题不得绘制 glyph 字符");
}
