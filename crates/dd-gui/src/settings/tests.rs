//! O12（2026-10-11）拆分自 `settings.rs`：单测（原 1325–2299 行）。本文件即
//! `#[cfg(test)] mod tests`（由 mod.rs 声明），仅去除原文件的内层 `mod tests { }`
//! 包装与整体缩进之外的包装行，测试项零改动。

use super::*;

#[test]
fn theme_pref_json_roundtrip() {
    for pref in [ThemePref::System, ThemePref::Light, ThemePref::Dark] {
        let s = Settings {
            theme: pref,
            ..Settings::default()
        };
        let parsed = Settings::parse_json(&s.to_json_string());
        assert_eq!(parsed, s, "{} 往返一致", pref.label());
    }
}

#[test]
fn parse_json_defaults_on_garbage() {
    // 损坏/空/字段未知/未知值 → 一律回落默认 System，永不失败
    assert_eq!(Settings::parse_json(""), Settings::default());
    assert_eq!(Settings::parse_json("not json"), Settings::default());
    assert_eq!(Settings::parse_json("{}"), Settings::default());
    assert_eq!(
        Settings::parse_json(r#"{"theme": 42}"#),
        Settings::default()
    );
    assert_eq!(
        Settings::parse_json(r#"{"theme": "neon"}"#),
        Settings::default(),
        "未知主题值回落默认"
    );
    // 亮/暗可正确解析
    assert_eq!(
        Settings::parse_json(r#"{"theme": "dark"}"#).theme,
        ThemePref::Dark
    );
    assert_eq!(
        Settings::parse_json(r#"{"theme": "light"}"#).theme,
        ThemePref::Light
    );
}

#[test]
fn parse_json_tolerates_unknown_fields() {
    // 向后兼容：多出的字段忽略不报错
    let s = Settings::parse_json(r#"{"theme":"dark","future":"x"}"#);
    assert_eq!(s.theme, ThemePref::Dark);
}

#[test]
fn open_view_json_roundtrip_and_default() {
    // 默认 = Default（首屏默认功能，不铺全部应用——真机反馈 2026-09-04）
    assert_eq!(Settings::default().open_view, OpenView::Default);
    assert_eq!(Settings::parse_json("{}").open_view, OpenView::Default);
    for view in [OpenView::Default, OpenView::All] {
        let s = Settings {
            open_view: view,
            ..Settings::default()
        };
        assert_eq!(
            Settings::parse_json(&s.to_json_string()).open_view,
            view,
            "{} 往返一致",
            view.label()
        );
    }
    // 未知值回落默认
    assert_eq!(
        Settings::parse_json(r#"{"open_view":"neon"}"#).open_view,
        OpenView::Default
    );
}

#[test]
fn settings_page_id_has_reserved_prefix() {
    // 设置页 id 属 GUI 保留值，不得与协议 page_id 命名空间混淆：
    // 协议 id 由扩展提供（§6.3），约定不含双下划线保留前缀。
    assert!(SETTINGS_PAGE_ID.starts_with("__"));
    assert_eq!(SETTINGS_PAGE_ID, "__settings__");
}

#[test]
fn search_engines_default_is_google_only() {
    // 2026-09-12 用户决策：默认只启用 Google；其余预设可在设置页手动添加。
    let defaults = Settings::default().search_engines;
    assert_eq!(defaults.len(), 1);
    assert_eq!(defaults[0].name, "Google");
    // 配置缺字段（含 "{}" 与旧版本配置）→ 同样回落仅 Google
    assert_eq!(Settings::parse_json("{}").search_engines, defaults);
    assert_eq!(
        Settings::parse_json(r#"{"theme":"dark"}"#).search_engines,
        defaults
    );
    // 可添加目录仍是完整 5 预设（设置页下拉用）
    assert_eq!(preset_search_engines().len(), 5);
    assert_eq!(default_search_engines(), defaults);
}

#[test]
fn search_engines_json_roundtrip_with_custom() {
    let mut s = Settings::default();
    s.search_engines.retain(|e| e.name == "Baidu");
    s.search_engines.push(
        SearchEngine::new("Stack Overflow", "https://stackoverflow.com/search?q={q}").unwrap(),
    );
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed, s);
}

#[test]
fn search_engines_invalid_entries_skipped_and_empty_respected() {
    // 非法条目（缺字段 / 缺 {q} / 非 http）逐条跳过
    let parsed = Settings::parse_json(
        r#"{"search_engines":[
                {"name":"Good","template":"https://a.com/?q={q}"},
                {"name":"NoQ","template":"https://b.com/"},
                {"template":"https://c.com/?q={q}"},
                {"name":"Ftp","template":"ftp://d.com/?q={q}"}
            ]}"#,
    );
    assert_eq!(parsed.search_engines.len(), 1);
    assert_eq!(parsed.search_engines[0].name, "Good");
    // 空数组 = 用户全部关闭（尊重意图，不回落预设）
    assert!(Settings::parse_json(r#"{"search_engines":[]}"#)
        .search_engines
        .is_empty());
    // 字段类型损坏（非数组）→ 保持默认（仅 Google）
    assert_eq!(
        Settings::parse_json(r#"{"search_engines":42}"#).search_engines,
        default_search_engines()
    );
}

#[test]
fn search_engines_env_is_compact_json_array() {
    let s = Settings::parse_json(
        r#"{"search_engines":[{"name":"Bing","template":"https://www.bing.com/search?q={q}"}]}"#,
    );
    let env = s.search_engines_env();
    assert_eq!(
        env,
        r#"[{"name":"Bing","template":"https://www.bing.com/search?q={q}"}]"#
    );
    assert!(Settings::default().search_engines_env().starts_with('['));
}

#[test]
fn search_engine_new_validates() {
    assert!(SearchEngine::new("", "https://a.com/?q={q}").is_none());
    assert!(
        SearchEngine::new("X", "https://a.com/").is_none(),
        "缺 {{q}}"
    );
    assert!(SearchEngine::new("X", "ftp://a.com/?q={q}").is_none());
    let e = SearchEngine::new("  Bing  ", " https://a.com/?q={q} ").unwrap();
    assert_eq!(e.name, "Bing");
    assert_eq!(e.template, "https://a.com/?q={q}");
}

#[test]
fn backdrop_default_is_mica_and_roundtrips() {
    // v4.7 D30：默认云母；三值往返一致；未知值回落云母
    assert_eq!(Settings::default().backdrop, Backdrop::Mica);
    assert_eq!(Settings::parse_json("{}").backdrop, Backdrop::Mica);
    // 旧版本配置（无 backdrop 字段）→ 云母，其余字段正常解析
    let old = Settings::parse_json(r#"{"theme":"dark","open_view":"all"}"#);
    assert_eq!(old.backdrop, Backdrop::Mica);
    assert_eq!(old.theme, ThemePref::Dark);
    assert_eq!(old.open_view, OpenView::All);
    for b in Backdrop::ALL {
        let s = Settings {
            backdrop: b,
            ..Settings::default()
        };
        let parsed = Settings::parse_json(&s.to_json_string());
        assert_eq!(parsed.backdrop, b, "{} 往返一致", b.label());
    }
    // M2（2026-09-20）：云母 Alt 档往返 + 稳定标识
    assert_eq!(Backdrop::MicaAlt.as_str(), "mica_alt");
    assert_eq!(Backdrop::parse("mica_alt"), Some(Backdrop::MicaAlt));
    assert_eq!(
        Settings::parse_json(r#"{"backdrop":"mica_alt"}"#).backdrop,
        Backdrop::MicaAlt
    );
    // 未知值 / 类型损坏 → 回落默认云母
    assert_eq!(
        Settings::parse_json(r#"{"backdrop":"frosted"}"#).backdrop,
        Backdrop::Mica
    );
    assert_eq!(
        Settings::parse_json(r#"{"backdrop":42}"#).backdrop,
        Backdrop::Mica
    );
}

/// B1/B2（2026-09-20）：Esc 行为与退格键返回——默认、往返、未知回落，
/// 以及 `decide` 的完整决策矩阵。
#[test]
fn esc_behavior_and_backspace_defaults_roundtrip_and_decide() {
    let d = Settings::default();
    assert_eq!(d.esc_behavior, EscBehavior::GoBack, "默认 = 既有行为");
    assert!(!d.backspace_go_back, "默认关 = 既有行为");
    for b in EscBehavior::ALL {
        let s = Settings {
            esc_behavior: b,
            backspace_go_back: true,
            ..Settings::default()
        };
        let parsed = Settings::parse_json(&s.to_json_string());
        assert_eq!(parsed.esc_behavior, b, "{} 往返一致", b.label());
        assert!(parsed.backspace_go_back, "退格开关往返一致");
    }
    assert_eq!(
        Settings::parse_json(r#"{"esc_behavior":"nope"}"#).esc_behavior,
        EscBehavior::GoBack
    );
    assert_eq!(
        Settings::parse_json(r#"{"esc_behavior":7}"#).esc_behavior,
        EscBehavior::GoBack
    );
    assert!(
        !Settings::parse_json(r#"{"backspace_go_back":"yes"}"#).backspace_go_back,
        "类型损坏 → 默认关"
    );
    // 决策矩阵：三档 × {Root, 非 Root} × {空, 非空}
    use EscAction::{ClearSearch, GoBack as GoBackAct, Hide};
    let m = |b: EscBehavior, root: bool, empty: bool| b.decide(root, empty);
    assert_eq!(m(EscBehavior::GoBack, true, false), Hide, "Root → 隐藏");
    assert_eq!(m(EscBehavior::GoBack, false, false), GoBackAct);
    assert_eq!(m(EscBehavior::GoBack, false, true), GoBackAct);
    assert_eq!(
        m(EscBehavior::ClearThenGoBack, false, false),
        ClearSearch,
        "非空 → 先清搜索"
    );
    assert_eq!(
        m(EscBehavior::ClearThenGoBack, true, false),
        ClearSearch,
        "非空优先于层级"
    );
    assert_eq!(m(EscBehavior::ClearThenGoBack, false, true), GoBackAct);
    assert_eq!(m(EscBehavior::ClearThenGoBack, true, true), Hide);
    assert_eq!(m(EscBehavior::AlwaysHide, false, false), Hide);
    assert_eq!(m(EscBehavior::AlwaysHide, false, true), Hide);
    assert_eq!(m(EscBehavior::AlwaysHide, true, false), Hide);
}

/// T6（2026-09-20）：着色三档——默认、往返、未知/非法回落、强度 clamp。
#[test]
fn colorization_defaults_roundtrip_and_sanitize() {
    let d = Settings::default();
    assert_eq!(
        d.colorization,
        ColorizationMode::SystemAccent,
        "默认 = 既有行为"
    );
    assert_eq!(d.custom_tint_color, CUSTOM_TINT_DEFAULT);
    assert_eq!(d.custom_tint_intensity, 100);
    for m in ColorizationMode::ALL {
        let s = Settings {
            colorization: m,
            custom_tint_color: [12, 34, 56],
            custom_tint_intensity: 42,
            ..Settings::default()
        };
        let parsed = Settings::parse_json(&s.to_json_string());
        assert_eq!(parsed.colorization, m, "{} 往返一致", m.label());
        assert_eq!(parsed.custom_tint_color, [12, 34, 56]);
        assert_eq!(parsed.custom_tint_intensity, 42);
    }
    let bad = Settings::parse_json(
        r#"{"colorization":"rainbow","custom_tint_color":[1,2],"custom_tint_intensity":300}"#,
    );
    assert_eq!(
        bad.colorization,
        ColorizationMode::SystemAccent,
        "未知模式 → 默认"
    );
    assert_eq!(
        bad.custom_tint_color, CUSTOM_TINT_DEFAULT,
        "长度不符 → 默认色"
    );
    assert_eq!(bad.custom_tint_intensity, 100, "越界 clamp 到 100");
    let bad2 =
        Settings::parse_json(r#"{"custom_tint_color":[1,2,"x"],"custom_tint_intensity":-5}"#);
    assert_eq!(
        bad2.custom_tint_color, CUSTOM_TINT_DEFAULT,
        "元素非法 → 默认色"
    );
    // 负数不是 u64 → 走「类型损坏 → 默认 100」口径（与 material_opacity 一致），
    // 而非 clamp 到 0；越界**正数**才 clamp（上方 300 → 100 已覆盖）
    assert_eq!(
        bad2.custom_tint_intensity, 100,
        "负数按类型损坏口径回落默认"
    );
}

/// T7/T8（2026-09-20）：单击激活与界面动效——默认 true（= 既有行为）、
/// 往返一致、类型损坏回落 true。
#[test]
fn click_and_animation_defaults_roundtrip() {
    let d = Settings::default();
    assert!(d.single_click_activation, "默认单击激活（既有行为）");
    assert!(d.ui_animations, "默认开动效（既有行为）");
    let s = Settings {
        single_click_activation: false,
        ui_animations: false,
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert!(!parsed.single_click_activation, "关档往返一致");
    assert!(!parsed.ui_animations, "关档往返一致");
    let bad = Settings::parse_json(r#"{"single_click_activation":"yes","ui_animations":3}"#);
    assert!(bad.single_click_activation, "类型损坏 → 默认开");
    assert!(bad.ui_animations, "类型损坏 → 默认开");
    // 旧配置（两字段缺失）→ 默认开，其余字段不受影响
    let old = Settings::parse_json(r#"{"theme":"dark"}"#);
    assert!(old.single_click_activation && old.ui_animations);
}

// ── P2–P4（窗口材质与边框方案，2026-09-13）────────────────────────

#[test]
fn material_window_defaults_and_roundtrip() {
    // 默认值：40 / 圆角 / 中性（40% = M1 真机调定锚点观感）
    assert_eq!(Settings::default().material_opacity, 40);
    assert_eq!(Settings::default().corner_pref, CornerPref::Round);
    assert_eq!(Settings::default().border_mode, BorderMode::Neutral);
    // 旧版本配置（三个字段均缺失）→ 默认值
    let old = Settings::parse_json(r#"{"backdrop":"acrylic"}"#);
    assert_eq!(old.material_opacity, 40);
    assert_eq!(old.corner_pref, CornerPref::Round);
    assert_eq!(old.border_mode, BorderMode::Neutral);
    // 合法值往返
    let s = Settings {
        material_opacity: 40,
        corner_pref: CornerPref::Small,
        border_mode: BorderMode::Accent,
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed.material_opacity, 40);
    assert_eq!(
        parsed.corner_pref,
        CornerPref::Small,
        "{} 往返一致",
        CornerPref::Small.label()
    );
    assert_eq!(
        parsed.border_mode,
        BorderMode::Accent,
        "{} 往返一致",
        BorderMode::Accent.label()
    );
}

#[test]
fn material_opacity_out_of_range_and_type_corruption() {
    // 越界 clamp 到 0–100（滑杆口径）；负数/类型损坏 → 默认 40
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":57}"#).material_opacity,
        57
    );
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":0}"#).material_opacity,
        0
    );
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":100}"#).material_opacity,
        100
    );
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":255}"#).material_opacity,
        100
    );
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":-3}"#).material_opacity,
        40
    );
    assert_eq!(
        Settings::parse_json(r#"{"material_opacity":"half"}"#).material_opacity,
        40
    );
}

#[test]
fn corner_and_border_unknown_values_fall_back() {
    // 未知字符串 → 默认（与 backdrop 未知回落口径一致）；合法值单独解析
    assert_eq!(
        Settings::parse_json(r#"{"corner_pref":"huge"}"#).corner_pref,
        CornerPref::Round
    );
    assert_eq!(
        Settings::parse_json(r#"{"border_mode":"thick"}"#).border_mode,
        BorderMode::Neutral
    );
    assert_eq!(
        Settings::parse_json(r#"{"corner_pref":"square"}"#).corner_pref,
        CornerPref::Square
    );
    assert_eq!(
        Settings::parse_json(r#"{"border_mode":"none"}"#).border_mode,
        BorderMode::None
    );
    // 类型损坏 → 默认
    assert_eq!(
        Settings::parse_json(r#"{"corner_pref":3}"#).corner_pref,
        CornerPref::Round
    );
    assert_eq!(
        Settings::parse_json(r#"{"border_mode":true}"#).border_mode,
        BorderMode::Neutral
    );
}

#[test]
fn hotkey_fields_default_sanitize_and_roundtrip() {
    // M6 批次 6.3：默认 Alt + Space；掩码剔除非法位；纯 Shift 无效回落
    let s = Settings::parse_json(
        r#"{"hotkey_mods":10,"hotkey_vk":80}"#, // Ctrl(2)+Win(8) + 'P'
    );
    assert_eq!(s.hotkey_mods, 0b1010);
    assert_eq!(s.hotkey_vk, 80);
    assert_eq!(hotkey_mods_label(s.hotkey_mods), "Ctrl+Win");
    assert_eq!(hotkey_vk_label(80), "P");
    // 纯 Shift（4）→ 无 Ctrl/Alt/Win → 回落默认；字段缺失 → 默认
    assert_eq!(
        Settings::parse_json(r#"{"hotkey_mods":4}"#).hotkey_mods,
        HOTKEY_MODS_DEFAULT
    );
    assert_eq!(Settings::parse_json("{}").hotkey_mods, HOTKEY_MODS_DEFAULT);
    assert_eq!(Settings::parse_json("{}").hotkey_vk, HOTKEY_VK_DEFAULT);
    // 往返 + 非法位剔除
    let s2 = Settings {
        hotkey_mods: 0b1010 | 0b0100_0000, // 含非法位 64
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s2.to_json_string());
    assert_eq!(parsed.hotkey_mods, 0b1010, "非法位被剔除");
    // Space 标签 + F 键标签
    assert_eq!(hotkey_vk_label(0x20), "Space");
    assert_eq!(hotkey_vk_label(0x70), "F1");
}

#[test]
fn autostart_and_disabled_extensions_roundtrip() {
    // M6 批次 6.3：开机自启默认关、停用扩展默认空；往返一致；类型损坏回落
    assert!(!Settings::default().autostart);
    assert!(Settings::default().disabled_extensions.is_empty());
    let s = Settings {
        autostart: true,
        disabled_extensions: vec!["com.ddrun.calc".into()],
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert!(parsed.autostart);
    assert_eq!(parsed.disabled_extensions, vec!["com.ddrun.calc"]);
    // 字段缺失 → 默认；类型损坏 → 默认
    let old = Settings::parse_json(r#"{"theme":"dark"}"#);
    assert!(!old.autostart);
    assert!(old.disabled_extensions.is_empty());
    assert!(!Settings::parse_json(r#"{"autostart":"yes"}"#).autostart);
    assert!(Settings::parse_json(r#"{"disabled_extensions":42}"#)
        .disabled_extensions
        .is_empty());
}

#[test]
fn lang_roundtrip_and_unknown_fallback() {
    // v4.13 D38：默认跟随系统；往返一致；未知值/旧配置缺字段 → 默认
    assert_eq!(Settings::default().lang, Lang::FollowSystem);
    let s = Settings {
        lang: Lang::EnUs,
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed.lang, Lang::EnUs, "lang 往返保留");
    assert_eq!(
        Settings::parse_json(r#"{"lang":"fr_fr"}"#).lang,
        Lang::FollowSystem,
        "未知值回落跟随系统"
    );
    assert_eq!(Settings::parse_json("{}").lang, Lang::FollowSystem);
    assert_eq!(Lang::parse("zh_cn"), Some(Lang::ZhCn));
    assert_eq!(Lang::parse("follow_system"), Some(Lang::FollowSystem));
    assert_eq!(Lang::parse("nope"), None);
    assert_eq!(Lang::ZhCn.as_str(), "zh_cn");
    assert_eq!(Lang::EnUs.as_str(), "en_us");
}

#[test]
fn density_default_missing_and_roundtrip() {
    // F2：默认标准档；字段缺失（旧版本配置）/ 未知值 / 类型损坏 → 标准档
    assert_eq!(Settings::default().density, ListDensity::Standard);
    assert_eq!(Settings::parse_json("{}").density, ListDensity::Standard);
    let old = Settings::parse_json(r#"{"lang":"en_us"}"#);
    assert_eq!(old.density, ListDensity::Standard, "旧配置无该字段");
    assert_eq!(old.lang, Lang::EnUs, "其余字段解析不受影响");
    assert_eq!(
        Settings::parse_json(r#"{"density":"roomy"}"#).density,
        ListDensity::Standard
    );
    assert_eq!(
        Settings::parse_json(r#"{"density":3}"#).density,
        ListDensity::Standard
    );
    // 三档往返一致
    for d in [
        ListDensity::Compact,
        ListDensity::Standard,
        ListDensity::Relaxed,
    ] {
        let s = Settings {
            density: d,
            ..Settings::default()
        };
        let parsed = Settings::parse_json(&s.to_json_string());
        assert_eq!(parsed, s, "{} 往返一致", d.label());
    }
    assert_eq!(ListDensity::parse("compact"), Some(ListDensity::Compact));
    assert_eq!(ListDensity::parse("relaxed"), Some(ListDensity::Relaxed));
    assert_eq!(ListDensity::parse("nope"), None);
}

#[test]
fn search_apps_roundtrip() {
    // 2026-09-12：默认开；字段缺失（旧版本配置）/ 类型损坏 → 默认开；
    // 显式值往返一致。（「优先搜索文件」已撤销——配置中残留的该字段按
    // 未知字段忽略，不报错。）
    assert!(Settings::default().search_apps);
    assert!(Settings::parse_json("{}").search_apps);
    assert!(Settings::parse_json(r#"{"prioritize_files":true}"#).search_apps);
    let s = Settings {
        search_apps: false,
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed, s, "search_apps 往返一致");
    // 类型损坏（非布尔）→ 回落默认开
    assert!(Settings::parse_json(r#"{"search_apps":1}"#).search_apps);
}

/// 2026-12-03：根页内联文件搜索默认开；旧配置缺失字段保持默认开；
/// 显式关闭/开启可往返。
#[test]
fn inline_file_search_roundtrip() {
    assert!(Settings::default().inline_file_search);
    assert!(Settings::parse_json("{}").inline_file_search);
    assert!(Settings::parse_json(r#"{"theme":"dark"}"#).inline_file_search);
    assert!(Settings::parse_json(r#"{"inline_file_search":1}"#).inline_file_search);
    let off = Settings {
        inline_file_search: false,
        ..Settings::default()
    };
    assert!(!Settings::parse_json(&off.to_json_string()).inline_file_search);
    assert!(
        !Settings::import_backup(&off.export_backup(), &Settings::default())
            .unwrap()
            .inline_file_search
    );
}

/// 2026-12-07：文件搜索后端开关默认开；旧配置缺失字段保持默认开；
/// 显式关闭/开启可往返（含设置备份迁移）。
#[test]
fn file_search_use_everything_roundtrip() {
    assert!(Settings::default().file_search_use_everything);
    assert!(Settings::parse_json("{}").file_search_use_everything);
    assert!(Settings::parse_json(r#"{"theme":"dark"}"#).file_search_use_everything);
    assert!(Settings::parse_json(r#"{"file_search_use_everything":1}"#).file_search_use_everything);
    let off = Settings {
        file_search_use_everything: false,
        ..Settings::default()
    };
    assert!(!Settings::parse_json(&off.to_json_string()).file_search_use_everything);
    assert!(
        !Settings::import_backup(&off.export_backup(), &Settings::default())
            .unwrap()
            .file_search_use_everything
    );
}

#[test]
fn search_steam_games_roundtrip() {
    // 2026-10-07：默认关（Steam 游戏默认不参与搜索）；字段缺失（旧版本
    // 配置）/ 类型损坏 → 默认关；显式值往返一致。
    assert!(!Settings::default().search_steam_games);
    assert!(!Settings::parse_json("{}").search_steam_games);
    assert!(!Settings::parse_json(r#"{"theme":"dark"}"#).search_steam_games);
    let s = Settings {
        search_steam_games: true,
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed, s, "search_steam_games 往返一致");
    // 类型损坏（非布尔）→ 回落默认关
    assert!(!Settings::parse_json(r#"{"search_steam_games":1}"#).search_steam_games);
}

#[test]
fn panel_size_default_missing_and_roundtrip() {
    // v4.12 D37：默认 / 字段缺失（旧版本配置）/ 类型损坏 / 越界值 → None
    assert_eq!(Settings::default().panel_size, None);
    assert_eq!(Settings::parse_json("{}").panel_size, None);
    assert_eq!(
        Settings::parse_json(r#"{"theme":"dark"}"#).panel_size,
        None,
        "旧版本配置无该字段"
    );
    assert_eq!(
        Settings::parse_json(r#"{"panel_size":42}"#).panel_size,
        None
    );
    assert_eq!(
        Settings::parse_json(r#"{"panel_size":[1]}"#).panel_size,
        None,
        "缺高度"
    );
    assert_eq!(
        Settings::parse_json(r#"{"panel_size":[0,400]}"#).panel_size,
        None,
        "非法宽度"
    );
    assert_eq!(
        Settings::parse_json(r#"{"panel_size":[999999,400]}"#).panel_size,
        None,
        "越界尺寸"
    );
    // 往返一致（含 None 与 Some 两态）
    let s = Settings {
        panel_size: Some((900, 700)),
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed.panel_size, Some((900, 700)), "Some 往返一致");
    assert!(
        Settings::default()
            .to_json_string()
            .contains("\"panel_size\":null"),
        "None 序列化为 null"
    );
}

/// 与仓库既有测试同口径的临时目录（进程级唯一，测试负责清理）。
fn r02_temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "dd-gui-r02-{tag}-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// R-02：目标已存在时整体替换，不留旧内容片段。
#[test]
fn r02_atomic_write_replaces_existing() {
    let dir = r02_temp_dir("replace");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("config.json");
    std::fs::write(&target, b"{\"old\": 1}").unwrap();
    atomic_write(&target, b"{\"new\": 2}").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"{\"new\": 2}");
    assert!(!dir.join("config.json.tmp").exists(), "无 .tmp 残留");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-02：目标目录缺失时先创建再写入（对齐 `save` 原有 create_dir_all 口径）。
#[test]
fn r02_atomic_write_missing_dir() {
    let dir = r02_temp_dir("missing");
    let target = dir.join("a/b/config.json");
    atomic_write(&target, b"ok").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"ok");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-14：>1 MiB config.json → 视为损坏回落默认设置，不 panic、不整读。
#[test]
fn r14_config_over_limit_defaults() {
    let dir = r02_temp_dir("r14");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    // 外形是 JSON 开头 + 2 MiB 填充（校验在读入前，内容不参与）
    std::fs::write(
        &path,
        format!(
            "{{\"theme\":0,{}\"}}",
            "\"x\":\"".to_string() + &"y".repeat(2 * 1024 * 1024)
        ),
    )
    .unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() > Settings::CONFIG_MAX_BYTES);
    assert_eq!(Settings::load_from(&path), Settings::default());
    // 限内正常文件照常解析（theme 为字符串枚举）
    let ok = dir.join("ok.json");
    std::fs::write(&ok, "{\"theme\":\"light\"}").unwrap();
    assert_eq!(Settings::load_from(&ok).theme, ThemePref::Light);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-02：写入失败 → 返回 `Err`、原文件保持完整旧内容、无 `.tmp` 残留。
///
/// 失败注入（A4）：writer 桩恒 `Err`——不再依赖 OS 权限语义（root 容器
/// 无视 `chmod`、`share_mode(0)` 仅 Windows 可用），root/非 root 一致。
#[test]
fn r02_atomic_write_failure_keeps_old() {
    let dir = r02_temp_dir("failure");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("config.json");
    std::fs::write(&target, b"original").unwrap();

    let seen_tmp = std::cell::RefCell::new(None);
    let err = atomic_write_with(&target, b"new", |tmp, _| {
        *seen_tmp.borrow_mut() = Some(tmp.to_path_buf());
        Err(std::io::Error::other("injected"))
    })
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::Other);
    assert!(
        seen_tmp
            .borrow()
            .as_deref()
            .is_some_and(|p| p.to_string_lossy().ends_with(".tmp")),
        "writer 收到的必须是 .tmp 路径（目标本体不可被触碰）"
    );

    assert_eq!(std::fs::read(&target).unwrap(), b"original");
    assert!(!dir.join("config.json.tmp").exists(), "无 .tmp 残留");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-17：`save` 返回**是否持久化成功**——可写目录 `true`（成功路径零变化，
/// 回归锚定）；写盘失败 `false`（A4：writer 桩恒 `Err` 注入，与 r02 同源，
/// 不再依赖 OS 权限语义）。调用方据此做「每会话首次失败」一次性反馈。
#[test]
fn r17_save_to_reports_persisted_and_failure() {
    let dir = r02_temp_dir("r17");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("config.json");
    assert!(Settings::default().save_to(&target), "可写目录应返回 true");
    assert!(target.exists(), "写盘真实发生");
    let persisted = std::fs::read(&target).unwrap();

    let ok = Settings::default().save_to_with(&target, |tmp, bytes| std::fs::write(tmp, bytes));
    assert!(ok, "注入成功 writer 应与真实路径同语义返回 true");

    assert!(
        !Settings::default().save_to_with(&target, |_, _| Err(std::io::Error::other("injected"))),
        "写盘失败应返回 false（而非静默「看似成功」）"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        persisted,
        "失败注入后目标保持完整旧内容"
    );
    assert!(
        !dir.join("config.json.tmp").exists(),
        "失败注入无 .tmp 残留"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// N4：`warm_capacity` 默认 / 钳位 / 往返三态——字段缺失（旧版本配置）
/// 或类型损坏 → 默认 8；0 与 99 等越界值 clamp 到 1–16；合法值经
/// `to_json_string` → `parse_json` 往返保真（`Settings::save` 覆盖依据）。
#[test]
fn n4_warm_capacity_defaults_clamps_and_roundtrips() {
    // 默认值 = 原 LRU_WARM_CAPACITY 常量值（M1–M4 基线口径不变）
    assert_eq!(Settings::default().warm_capacity, WARM_CAPACITY_DEFAULT);
    assert_eq!(WARM_CAPACITY_DEFAULT, 8);
    // 字段缺失（旧版本配置）→ 默认
    assert_eq!(Settings::parse_json("{}").warm_capacity, 8);
    // 类型损坏 → 默认
    assert_eq!(
        Settings::parse_json(r#"{"warm_capacity":"x"}"#).warm_capacity,
        8
    );
    // 越界 clamp 到 1–16
    assert_eq!(
        Settings::parse_json(r#"{"warm_capacity":0}"#).warm_capacity,
        1
    );
    assert_eq!(
        Settings::parse_json(r#"{"warm_capacity":99}"#).warm_capacity,
        16
    );
    // 合法值往返保真
    let s = Settings {
        warm_capacity: 3,
        ..Settings::default()
    };
    assert_eq!(Settings::parse_json(&s.to_json_string()), s);
    assert_eq!(Settings::parse_json(&s.to_json_string()).warm_capacity, 3);
}

/// N1：`CustomCommand` 构造规范化 + `custom_commands` 序列化往返与
/// 兼容——① 构造 trim/小写化/空白关键词拒绝/空字段拒绝；② 配置解析逐条
/// 校验、非法条目跳过、字段缺失（旧版本配置）默认空；③ 合法值往返保真。
#[test]
fn n1_custom_commands_validate_roundtrip_and_compat() {
    use CustomCommandKind::{Path, Url};
    // ① 构造规范化
    let c = CustomCommand::new(" GitHub ", " GH ", Url, " https://github.com ").unwrap();
    assert_eq!(c.keyword, "gh");
    assert_eq!(c.title, "GitHub");
    assert!(CustomCommand::new("", "gh", Url, "https://x").is_none());
    assert!(CustomCommand::new("t", "", Url, "https://x").is_none());
    assert!(CustomCommand::new("t", "gh", Url, " ").is_none());
    assert!(CustomCommand::new("t", "两个 词", Url, "https://x").is_none());
    assert_eq!(CustomCommandKind::parse("url"), Some(Url));
    assert_eq!(CustomCommandKind::parse("path"), Some(Path));
    assert_eq!(CustomCommandKind::parse("exe"), None);
    // ② 配置解析：非法条目跳过、kind 未知跳过、字段缺失默认空
    let s = Settings::parse_json(
        r#"{"custom_commands":[
                {"title":"GitHub","keyword":"gh","kind":"url","target":"https://github.com"},
                {"title":"坏条目","keyword":"","kind":"url","target":"https://x"},
                {"title":"报告","keyword":"rep","kind":"folder","target":"C:\\doc"}
            ]}"#,
    );
    assert_eq!(s.custom_commands.len(), 1, "非法条目跳过");
    assert_eq!(s.custom_commands[0].keyword, "gh");
    assert_eq!(
        Settings::parse_json("{}").custom_commands,
        Vec::<CustomCommand>::new(),
        "旧版本配置默认空"
    );
    // ③ 往返保真
    let s = Settings {
        custom_commands: vec![
            CustomCommand::new("GitHub", "gh", Url, "https://github.com").unwrap(),
            CustomCommand::new("报告", "rep", Path, r"C:\Users\doc").unwrap(),
        ],
        ..Settings::default()
    };
    let back = Settings::parse_json(&s.to_json_string());
    assert_eq!(back, s);
}

/// N19：多关键词（逗号分隔）规范化——段独立 trim/小写、段重复拒绝、空白段
/// 跳过、主关键词 = 第一段、单关键词形态与 N1 逐字节一致、往返保真。
#[test]
fn n19_custom_command_multi_keyword_normalize() {
    use CustomCommandKind::Url;
    // 多段规范化：trim + 小写 + 主键 = 第一段
    let c = CustomCommand::new("GitHub", " GH , github-x ", Url, "https://github.com").unwrap();
    assert_eq!(c.keyword, "gh,github-x", "规范化段以逗号连接");
    assert_eq!(c.primary_keyword(), "gh", "主关键词 = 第一段");
    let segs: Vec<&str> = c.keyword_segments().collect();
    assert_eq!(segs, vec!["gh", "github-x"]);
    // 段重复拒绝（跨段）
    assert!(CustomCommand::new("t", "gh, GH", Url, "https://x").is_none());
    // 空段跳过后仍需非空
    assert!(CustomCommand::new("t", ",,", Url, "https://x").is_none());
    // 段内空白仍拒绝
    assert!(CustomCommand::new("t", "gh, 两个 词", Url, "https://x").is_none());
    // 单关键词形态与 N1 逐字节一致（存储无逗号变化）
    let single = CustomCommand::new(" GitHub ", " GH ", Url, "https://github.com").unwrap();
    assert_eq!(single.keyword, "gh");
    // 多关键词往返保真
    let s = Settings {
        custom_commands: vec![c],
        ..Settings::default()
    };
    let back = Settings::parse_json(&s.to_json_string());
    assert_eq!(back, s);
}

/// N21 移除后：旧配置键仍可被解析，但不得进入 unknown / 不得回写。
#[test]
fn legacy_panel_pos_keys_are_ignored_and_dropped() {
    let raw = r#"{"theme":"dark","panel_pos_mode":"remember","panel_last_pos":[-1500,200],"panel_last_pos_physical":[2000,100]}"#;
    let s = Settings::parse_json(raw);
    assert_eq!(s.theme, ThemePref::Dark, "业务字段照常解析");
    assert!(
        s.unknown.is_empty(),
        "旧 N21 键不得进入 unknown：{:?}",
        s.unknown
    );
    let out = s.to_json_string();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    for key in [
        "panel_pos_mode",
        "panel_last_pos",
        "panel_last_pos_physical",
    ] {
        assert!(v.get(key).is_none(), "旧键 {key} 不得回写");
    }
}

/// N2：`ext_settings` 通道——字段缺失（旧版本配置）默认空；逐条校验
/// （ext_id 非空、值仅收字符串，非字符串值跳过）；合法值往返保真。
#[test]
fn n2_ext_settings_roundtrip_and_compat() {
    // 默认空 + 旧版本配置兼容
    assert!(Settings::default().ext_settings.is_empty());
    assert!(Settings::parse_json("{}").ext_settings.is_empty());
    // 解析：非字符串值 / 空 ext_id / 非对象值跳过；合法条目保留
    let s = Settings::parse_json(
        r#"{"ext_settings":{
                "com.ddrun.apps":{"blocklist":"卸载, update"},
                "com.ddrun.calc":{"answer":42},
                "":{"k":"v"},
                "com.ddrun.shell":"not-an-object"
            }}"#,
    );
    assert_eq!(s.ext_settings.len(), 1);
    assert_eq!(
        s.ext_settings
            .get("com.ddrun.apps")
            .unwrap()
            .get("blocklist"),
        Some(&"卸载, update".to_string())
    );
    // 往返保真
    let back = Settings::parse_json(&s.to_json_string());
    assert_eq!(back, s);
}

/// N5：导出/导入迁移备份——① 导出剔除机器态（无 autostart / panel_size
/// 键）且写 `exported_from`，业务字段保留；② 垃圾文件 → `Err`（不得静默
/// 回落默认——那等于清空用户设置）；③ 导入保留本机机器态（autostart /
/// panel_size / 热键不随导入）；④ 旧版本导出物（exported_from 任意值）
/// 与未知字段兼容；⑤ 导出→导入往返还原业务字段。
#[test]
fn n5_backup_export_strips_and_import_tolerates() {
    use CustomCommandKind::Url;
    // ① 导出裁剪
    let s = Settings {
        custom_commands: vec![
            CustomCommand::new("GitHub", "gh", Url, "https://github.com").unwrap(),
        ],
        ..Settings::default()
    };
    let backup = s.export_backup();
    let v: serde_json::Value = serde_json::from_str(&backup).unwrap();
    assert!(v.get("autostart").is_none(), "机器态剔除：autostart");
    assert!(v.get("panel_size").is_none(), "机器态剔除：panel_size");
    for key in [
        "panel_pos_mode",
        "panel_last_pos",
        "panel_last_pos_physical",
    ] {
        assert!(v.get(key).is_none(), "N21 已移除：{key}");
    }
    assert_eq!(
        v.get(BACKUP_VERSION_KEY).and_then(|x| x.as_str()),
        Some(crate::aggregator::HOST_VERSION),
        "导出物带宿主版本标记"
    );
    assert_eq!(
        v.get("theme").and_then(|x| x.as_str()),
        Some(s.theme.as_str()),
        "业务字段保留"
    );
    // ② 垃圾文件 → Err（非 JSON / 非对象）
    assert!(Settings::import_backup("not json", &Settings::default()).is_err());
    assert!(Settings::import_backup("[1,2]", &Settings::default()).is_err());
    // ③ 机器态保留本机现值（备份里即使带了也覆盖回去）
    let current = Settings {
        autostart: true,
        panel_size: Some((800, 600)),
        hotkey_mods: 0b0110,
        hotkey_vk: 0x50,
        ..Settings::default()
    };
    let backup_with_machine = r#"{
            "theme": "light", "autostart": false, "panel_size": [100, 100],
            "panel_last_pos": [1, 1], "panel_pos_mode": "cursor",
            "hotkey_mods": 1, "hotkey_vk": 32,
            "exported_from": "0.0.9", "future_field": true
        }"#;
    let imported = Settings::import_backup(backup_with_machine, &current).unwrap();
    assert_eq!(imported.theme.as_str(), "light", "业务字段随导入");
    assert!(imported.autostart, "autostart 保留本机现值");
    assert_eq!(
        imported.panel_size,
        Some((800, 600)),
        "panel_size 保留本机现值"
    );
    for key in [
        "panel_pos_mode",
        "panel_last_pos",
        "panel_last_pos_physical",
    ] {
        assert!(
            !imported.unknown.contains_key(key),
            "旧 N21 键不得进入 unknown：{key}"
        );
        assert!(
            !imported.to_json_string().contains(&format!("\"{key}\"")),
            "旧 N21 键不得回写：{key}"
        );
    }
    assert_eq!(
        imported.hotkey_mods, 0b0110,
        "热键不随导入（改绑须走捕获流程）"
    );
    assert_eq!(imported.hotkey_vk, 0x50);
    // ④ 未知字段容忍（parse_json 惯例 ②）+ 旧版本 exported_from 不设门槛
    assert_eq!(
        imported.unknown.get("future_field").map(String::as_str),
        Some("true"),
        "未知字段照常保真"
    );
    // ⑤ 导出 → 导入往返还原业务字段（机器态按 current 保留）
    let other = Settings {
        warm_capacity: 3,
        search_apps: false,
        ..Settings::default()
    };
    let restored = Settings::import_backup(&other.export_backup(), &current).unwrap();
    assert_eq!(restored.warm_capacity, 3);
    assert!(!restored.search_apps);
    assert!(restored.autostart, "往返后机器态仍为本机现值");
    assert_eq!(restored, {
        let mut expect = other.clone();
        expect.autostart = current.autostart;
        expect.panel_size = current.panel_size;
        expect.hotkey_mods = current.hotkey_mods;
        expect.hotkey_vk = current.hotkey_vk;
        expect
    });
}

/// T9（2026-10-05）：背景图字段——默认值 / 类型损坏回落 / 越界 clamp /
/// 旧版本兼容（字段缺失 → None）/ trim 归一 / 往返保真。
#[test]
fn t9_background_image_defaults_clamp_and_roundtrip() {
    // ① 默认：无图 / 不透明度 20（对齐 CmdPal）/ Fill / 着色 0
    let d = Settings::default();
    assert_eq!(d.background_image_path, None, "默认无背景图");
    assert_eq!(d.background_image_opacity, BG_IMAGE_OPACITY_DEFAULT);
    assert_eq!(d.background_image_fit, BgImageFit::Fill);
    assert_eq!(d.background_image_tint_intensity, BG_IMAGE_TINT_DEFAULT);
    // ② 完整字段解析：路径保留、越界 clamp、合法 fit
    let parsed = Settings::parse_json(
        r#"{"background_image_path":"C:\\pic\\bg.png",
                "background_image_opacity":250,
                "background_image_fit":"stretch",
                "background_image_tint_intensity":33}"#,
    );
    assert_eq!(
        parsed.background_image_path.as_deref(),
        Some("C:\\pic\\bg.png")
    );
    assert_eq!(parsed.background_image_opacity, 100, "越界 clamp 0–100");
    assert_eq!(parsed.background_image_fit, BgImageFit::Stretch);
    assert_eq!(parsed.background_image_tint_intensity, 33);
    // ③ 类型损坏 / 未知 fit / 非字符串路径 → 回落默认（None / Fill / 20 / 0）
    let bad = Settings::parse_json(
        r#"{"background_image_path":42,"background_image_opacity":"x",
                "background_image_fit":"cover","background_image_tint_intensity":-1}"#,
    );
    assert_eq!(bad.background_image_path, None, "非字符串路径 → None");
    assert_eq!(bad.background_image_opacity, BG_IMAGE_OPACITY_DEFAULT);
    assert_eq!(
        bad.background_image_fit,
        BgImageFit::Fill,
        "未知 fit → Fill"
    );
    assert_eq!(bad.background_image_tint_intensity, BG_IMAGE_TINT_DEFAULT);
    // ④ 旧版本配置（字段缺失）→ 默认，零迁移
    let old = Settings::parse_json(r#"{"theme":"dark"}"#);
    assert_eq!(old.background_image_path, None);
    assert_eq!(old.background_image_opacity, BG_IMAGE_OPACITY_DEFAULT);
    // ⑤ trim 归一：空白路径 → None
    let blank = Settings::parse_json(r#"{"background_image_path":"   "}"#);
    assert_eq!(blank.background_image_path, None, "空白路径归一为 None");
    // ⑥ 往返保真（None 与 Some 两态）
    let roundtrip_none = Settings::parse_json(&Settings::default().to_json_string());
    assert_eq!(roundtrip_none.background_image_path, None);
    let with_bg = Settings {
        background_image_path: Some("D:/wall.jpg".into()),
        background_image_opacity: 55,
        background_image_fit: BgImageFit::Stretch,
        background_image_tint_intensity: 10,
        ..Settings::default()
    };
    let roundtrip = Settings::parse_json(&with_bg.to_json_string());
    assert_eq!(roundtrip.background_image_path, Some("D:/wall.jpg".into()));
    assert_eq!(roundtrip.background_image_opacity, 55);
    assert_eq!(roundtrip.background_image_fit, BgImageFit::Stretch);
    assert_eq!(roundtrip.background_image_tint_intensity, 10);
}

/// 2026-12-25：背景图功能关闭——历史配置里已保存的路径不再生效（材质链路不被顶掉）。
#[test]
fn background_image_disabled_ignores_saved_path() {
    let with_bg = Settings {
        background_image_path: Some("D:/wall.jpg".into()),
        ..Settings::default()
    };
    if BACKGROUND_IMAGE_ENABLED {
        assert_eq!(with_bg.active_background_image_path(), Some("D:/wall.jpg"));
    } else {
        assert_eq!(
            with_bg.active_background_image_path(),
            None,
            "功能关闭时必须忽略已保存的背景图路径"
        );
    }
    assert_eq!(Settings::default().active_background_image_path(), None);
}

// ── C4（dd-run-改进分析.md §4.8）：schema_version + 未知字段保真 ─────────

/// 验收①：写入未知字段 → 读→写一轮后文件仍含该字段（对象/数字/布尔类型保真）。
#[test]
fn c4_unknown_fields_survive_read_write_roundtrip() {
    let raw = r#"{"future_field":1,"future_obj":{"a":[true,null]},"theme":"dark"}"#;
    let parsed = Settings::parse_json(raw);
    assert_eq!(
        parsed.unknown.get("future_field").map(String::as_str),
        Some("1"),
        "未知标量进 unknown（JSON 编码文本）"
    );
    assert_eq!(
        parsed.unknown.get("future_obj").map(String::as_str),
        Some(r#"{"a":[true,null]}"#)
    );
    assert_eq!(parsed.theme, ThemePref::Dark, "已知键照常解析");

    // 读→写一轮：未知字段回到线上（且类型还原，不是字符串包裹）
    let out = parsed.to_json_string();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["future_field"], 1, "数字类型还原");
    assert_eq!(v["future_obj"]["a"][0], true, "对象/数组/布尔还原");
    assert_eq!(v["theme"], "dark");

    // 二轮解析仍保真（往返稳定）
    let again = Settings::parse_json(&out);
    assert_eq!(again.unknown, parsed.unknown);
}

/// 验收①对照：已知键不进 unknown。
#[test]
fn c4_known_keys_not_captured_as_unknown() {
    let raw = r#"{"theme":"light","warm_capacity":5,"exported_from":"9.9.9"}"#;
    let parsed = Settings::parse_json(raw);
    assert!(
        parsed.unknown.is_empty(),
        "已知键与导出标记不得进 unknown，实际 {:?}",
        parsed.unknown
    );
}

/// 验收②：schema_version 高于当前支持值 → 只读模式；同值/缺失/更低 → 正常。
#[test]
fn c4_higher_schema_version_enters_read_only() {
    let future = Settings::parse_json(r#"{"schema_version":99,"theme":"dark"}"#);
    assert!(future.read_only, "更高版本 → 只读（防旧版保存抹字段）");
    assert_eq!(future.theme, ThemePref::Dark, "只读模式仍解析（渲染正常）");

    for (label, raw) in [
        ("同值", r#"{"schema_version":1}"#),
        ("缺失", r#"{"theme":"dark"}"#),
        ("更低", r#"{"schema_version":0}"#),
    ] {
        assert!(
            !Settings::parse_json(raw).read_only,
            "{label} schema_version 必须放行"
        );
    }
}

/// 验收②：写盘恒落当前 `schema_version`（升级路径的锚）。
#[test]
fn c4_write_stamps_current_schema_version() {
    let out = Settings::default().to_json_string();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schema_version"], Settings::SCHEMA_VERSION);
}

// ── N11：置顶键表（2026-11-22）──────────────────────────────────────────────

#[test]
fn n11_pinned_keys_parse_missing_defaults_and_cap() {
    // 字段缺失（旧版本配置）→ 默认空
    assert!(Settings::parse_json("{}").pinned_keys.is_empty());
    // clamp：>20 截前 20
    let keys: Vec<String> = (0..25).map(|i| format!("k{i:02}")).collect();
    let json = format!(r#"{{"pinned_keys": {}}}"#, serde_json::json!(keys));
    let s = Settings::parse_json(&json);
    assert_eq!(s.pinned_keys.len(), PINNED_KEYS_CAP);
    assert_eq!(s.pinned_keys[0], "k00", "保留前 20");
    assert_eq!(s.pinned_keys[19], "k19");
    // 空串过滤
    let s = Settings::parse_json(r#"{"pinned_keys": ["", "ok"]}"#);
    assert_eq!(s.pinned_keys, vec!["ok".to_string()]);
}

#[test]
fn n11_toggle_pinned_key_idempotent_and_evicts_oldest() {
    let mut keys = Vec::new();
    assert!(toggle_pinned_key(&mut keys, "a"));
    assert_eq!(keys, vec!["a".to_string()]);
    assert!(!toggle_pinned_key(&mut keys, "a"), "再切 = 取消置顶");
    assert!(keys.is_empty());
    for i in 0..PINNED_KEYS_CAP {
        assert!(toggle_pinned_key(&mut keys, &format!("k{i:02}")));
    }
    assert!(toggle_pinned_key(&mut keys, "new"));
    assert_eq!(keys.len(), PINNED_KEYS_CAP, "上限不破");
    assert_eq!(keys[0], "k01", "最旧 k00 淘汰腾位");
    assert_eq!(keys[19], "new");
}

#[test]
fn n11_pinned_keys_survive_export_import_roundtrip() {
    // N5 口径：pinned_keys 属业务态随导出迁移（非机器态剥离）
    let s = Settings {
        pinned_keys: vec!["a".into(), "b".into()],
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.export_backup());
    assert_eq!(parsed.pinned_keys, vec!["a".to_string(), "b".to_string()]);
    // 往返再落 config（to_json_string）同样保真
    let parsed = Settings::parse_json(&parsed.to_json_string());
    assert_eq!(parsed.pinned_keys, vec!["a".to_string(), "b".to_string()]);
}

// ── 加固①：fsync 分层 + 滚动备份环（2026-11-22）────────────────────────────

#[test]
fn b1_durable_write_content_correct() {
    let dir = std::env::temp_dir().join(format!("ddrun-b1a-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("x.json");
    assert!(atomic_write_durable(&p, b"hello").is_ok());
    assert_eq!(std::fs::read(&p).unwrap(), b"hello");
    // tmp 残留清理断言（rename 成功后 .tmp 不在）
    assert!(!dir.join("x.json.tmp").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn b1_rotate_backup_ring_order_cap_and_noop() {
    let dir = std::env::temp_dir().join(format!("ddrun-b1b-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (b1, b2, b3) = (
        dir.join(BACKUP_RING[0]),
        dir.join(BACKUP_RING[1]),
        dir.join(BACKUP_RING[2]),
    );
    for p in [&b1, &b2, &b3] {
        let _ = std::fs::remove_file(p);
    }
    let cc_of = |t: &str, k: &str| {
        vec![CustomCommand::new(t, k, CustomCommandKind::Path, "C:\\x").unwrap()]
    };
    let snap = |cc: &Vec<CustomCommand>| {
        Settings {
            custom_commands: cc.clone(),
            ..Settings::default()
        }
        .to_json_string()
    };
    // 轮转 1：cc 变更 → bak1 = 旧全文
    let cc0 = cc_of("T0", "t0");
    let old0 = snap(&cc0);
    let cc1 = cc_of("T1", "t1");
    assert!(rotate_settings_backup(&b1, &b2, &b3, &old0, &cc1));
    assert_eq!(std::fs::read_to_string(&b1).unwrap(), old0);
    assert!(!b2.exists() && !b3.exists(), "环未满：仅 bak1");
    // 轮转 2：bak1=新旧、bak2=上轮 bak1
    let old1 = snap(&cc1);
    let cc2 = cc_of("T2", "t2");
    assert!(rotate_settings_backup(&b1, &b2, &b3, &old1, &cc2));
    assert_eq!(std::fs::read_to_string(&b1).unwrap(), old1);
    assert_eq!(std::fs::read_to_string(&b2).unwrap(), old0);
    // 无变更 → no-op（返回 false，环不动）——旧盘文本 cc == 当前 cc
    let old2 = snap(&cc2);
    assert!(!rotate_settings_backup(&b1, &b2, &b3, &old2, &cc2));
    assert_eq!(std::fs::read_to_string(&b1).unwrap(), old1, "环未动");
    // cap 3：再轮转 2 次 → bak3 出现；最旧内容（old0）已被挤出
    let cc3 = cc_of("T3", "t3");
    let old3 = snap(&cc3);
    let cc4 = cc_of("T4", "t4");
    assert!(rotate_settings_backup(&b1, &b2, &b3, &old2, &cc3));
    assert!(rotate_settings_backup(&b1, &b2, &b3, &old3, &cc4));
    assert!(b3.exists(), "环满：bak3 出现");
    assert_eq!(std::fs::read_to_string(&b1).unwrap(), old3);
    assert_eq!(std::fs::read_to_string(&b2).unwrap(), old2);
    assert_eq!(
        std::fs::read_to_string(&b3).unwrap(),
        old1,
        "最旧 old0 已挤出环"
    );
    for p in [&b1, &b2, &b3] {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ── 加固②：骤降检测（2026-11-22）────────────────────────────────────────────

#[test]
fn b2_drop_detection_threshold_and_baseline() {
    let cc_of = |n: usize| {
        (0..n)
            .map(|i| {
                CustomCommand::new(
                    &format!("T{i}"),
                    &format!("t{i}"),
                    CustomCommandKind::Path,
                    "C:\\x",
                )
                .unwrap()
            })
            .collect::<Vec<_>>()
    };
    // 备份 10 条、当前 4 条（<一半）→ Some(10)
    let bak = Settings {
        custom_commands: cc_of(10),
        ..Settings::default()
    }
    .to_json_string();
    assert_eq!(detect_custom_commands_drop(&cc_of(4), Some(&bak)), Some(10));
    // 50% 边界（5/10 = 恰半）→ 不告警（阈值 = 严格小于一半）
    assert_eq!(detect_custom_commands_drop(&cc_of(5), Some(&bak)), None);
    // 备份空表 / 缺失 / 损坏 → None（不虚警）
    let empty_bak = Settings::default().to_json_string();
    assert_eq!(
        detect_custom_commands_drop(&cc_of(0), Some(&empty_bak)),
        None
    );
    assert_eq!(detect_custom_commands_drop(&cc_of(4), None), None);
    assert_eq!(
        detect_custom_commands_drop(&cc_of(4), Some("garbage")),
        None
    );
}

// ── N20：搜索历史（2026-11-22）──────────────────────────────────────────────

#[test]
fn n20_record_search_history_default_on_and_roundtrip() {
    assert!(Settings::default().record_search_history, "默认开");
    let s = Settings {
        record_search_history: false,
        ..Settings::default()
    };
    // 开关属用户偏好随导出迁移
    assert!(!Settings::parse_json(&s.export_backup()).record_search_history);
    // 历史本体 = 独立 history.json，不在设置/备份序列化链路（文件隔离承载
    // N5 剥离语义——导出物不含查询历史）
    let v: serde_json::Value = serde_json::from_str(&s.export_backup()).unwrap();
    assert!(v.get("queries").is_none() && v.get("search_history").is_none());
}

// ── N17：命令热键绑定（2026-11-22）──────────────────────────────────────────

#[test]
fn n17_command_hotkeys_parse_clamp_and_machine_state_preserved() {
    // 字段缺失（旧版本配置）→ 默认空
    assert!(Settings::parse_json("{}").command_hotkeys.is_empty());
    // clamp：>3 截前 3；非法条目（vk 0 / keyword 空）跳过
    let entries: Vec<String> = (0..5)
        .map(|i| format!(r#"{{"mods": 3, "vk": {}, "keyword": "k{}"}}"#, 0x41 + i, i))
        .collect();
    let json = format!(r#"{{"command_hotkeys": [{}]}}"#, entries.join(","));
    let s = Settings::parse_json(&json);
    assert_eq!(s.command_hotkeys.len(), COMMAND_HOTKEY_CAP, "上限 3");
    assert_eq!(s.command_hotkeys[0].keyword, "k0");
    let s = Settings::parse_json(
        r#"{"command_hotkeys": [{"mods": 3, "vk": 0, "keyword": "x"}, {"mods": 3, "vk": 65, "keyword": ""}]}"#,
    );
    assert!(s.command_hotkeys.is_empty(), "非法条目跳过");
    // 机器态：导入保留本机现值（导出物含字段供参考）
    let s = Settings {
        command_hotkeys: vec![CommandHotkey {
            mods: 3,
            vk: 65,
            keyword: "gh".into(),
        }],
        ..Settings::default()
    };
    let imported = Settings::import_backup(&s.export_backup(), &s).unwrap();
    assert_eq!(
        imported.command_hotkeys,
        vec![CommandHotkey {
            mods: 3,
            vk: 65,
            keyword: "gh".into()
        }],
        "导出含字段 + 导入保留本机现值（同 hotkey_mods/vk 族）"
    );
}

#[test]
fn n17_validate_command_hotkey_rules() {
    let cc_of = |kw: &str| {
        CustomCommand::new("GH", kw, CustomCommandKind::Url, "https://github.com").unwrap()
    };
    let mut s = Settings {
        custom_commands: vec![cc_of("gh"), cc_of("gh2"), cc_of("gh3")],
        ..Settings::default()
    };
    let err = s
        .validate_command_hotkey(&CommandHotkey {
            mods: 3,
            vk: 0x47,
            keyword: "nope".into(),
        })
        .unwrap_err();
    assert!(err.contains("未命中"), "关键词校验：{err}");
    // 命中 → Ok
    assert!(s
        .validate_command_hotkey(&CommandHotkey {
            mods: 3,
            vk: 0x47,
            keyword: "gh".into(),
        })
        .is_ok());
    // 与主热键重复（默认 Alt+Space：HOTKEY_MODS_DEFAULT = MOD_ALT = 1）
    let main = Settings::default();
    let _ = main;
    assert!(
        s.validate_command_hotkey(&CommandHotkey {
            mods: crate::settings::HOTKEY_MODS_DEFAULT,
            vk: crate::settings::HOTKEY_VK_DEFAULT,
            keyword: "gh".into(),
        })
        .is_err(),
        "与面板唤起热键重复"
    );
    // 绑满 3 槽 → 上限；组合键重复 / 关键词重复（各槽关键词须互异——
    // 关键词重复校验先于槽位上限触发）
    for (i, (vk, kw)) in [(0x41u32, "gh"), (0x42, "gh2"), (0x43, "gh3")]
        .iter()
        .enumerate()
    {
        assert!(
            s.validate_command_hotkey(&CommandHotkey {
                mods: 3,
                vk: *vk,
                keyword: (*kw).into(),
            })
            .is_ok(),
            "槽 {i} 可绑"
        );
        s.command_hotkeys.push(CommandHotkey {
            mods: 3,
            vk: *vk,
            keyword: (*kw).into(),
        });
    }
    assert!(
        s.validate_command_hotkey(&CommandHotkey {
            mods: 3,
            vk: 0x44,
            keyword: "gh".into(),
        })
        .is_err(),
        "槽位已满"
    );
    assert!(
        s.validate_command_hotkey(&CommandHotkey {
            mods: 3,
            vk: 0x41,
            keyword: "gh3".into(),
        })
        .is_err(),
        "组合键重复"
    );
}

// ── N18：文本片段（2026-11-22）──────────────────────────────────────────────

#[test]
fn n18_snippet_add_remove_and_caps() {
    let mut s = Settings::default();
    // 规范化 + 正常添加
    assert!(s
        .add_snippet("  邮箱签名  ", "  Mail ", "  Best regards.\n多行正文  ")
        .is_ok());
    assert_eq!(s.snippets[0].keyword, "mail", "keyword 小写归一");
    assert_eq!(s.snippets[0].text, "Best regards.\n多行正文", "trim");
    // 关键词重复
    assert!(s.add_snippet("x", "mail", "y").is_err(), "关键词唯一");
    // 空必填 / 含空白关键词
    assert!(s.add_snippet("", "k", "v").is_err());
    assert!(s.add_snippet("n", "a b", "v").is_err(), "关键词拒空白");
    // 单条 5000 字符截断
    let long = "x".repeat(6000);
    assert!(s.add_snippet("long", "long", &long).is_ok());
    assert_eq!(
        s.snippets.iter().last().unwrap().text.chars().count(),
        SNIPPET_TEXT_CAP
    );
    // 删除
    assert!(s.remove_snippet("mail"));
    assert!(!s.remove_snippet("mail"), "再删 = false");
}

#[test]
fn n18_snippets_parse_clamp_and_export_roundtrip() {
    assert!(Settings::parse_json("{}").snippets.is_empty());
    // clamp：>200 截前 200
    let entries: Vec<String> = (0..205)
        .map(|i| format!(r#"{{"name": "n{i}", "keyword": "k{i}", "text": "t{i}"}}"#))
        .collect();
    let json = format!(r#"{{"snippets": [{}]}}"#, entries.join(","));
    let s = Settings::parse_json(&json);
    assert_eq!(s.snippets.len(), SNIPPET_CAP, "上限 200");
    // 业务态随 N5 导出迁移
    let s = Settings {
        snippets: vec![Snippet::new("签名", "mail", "Best regards.").unwrap()],
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.export_backup());
    assert_eq!(
        parsed.snippets,
        vec![Snippet::new("签名", "mail", "Best regards.").unwrap()],
        "随导出迁移"
    );
}

// ── 索引范围（2026-12-08，search settings v1.4）────────────────────────────
//
// 本组只覆盖宿主侧纯逻辑（枚举 / 自定义根校验）；`Settings` 字段与
// `ext_settings_with_index_scope` 的用例随持久化步骤补入。

#[test]
fn index_scope_parse_and_default() {
    assert_eq!(IndexScope::default(), IndexScope::Default, "默认档");
    assert_eq!(IndexScope::ALL.len(), 4, "四档");
    assert_eq!(
        IndexScope::ALL.map(IndexScope::as_str),
        ["default", "home", "all_fixed", "custom"],
        "持久化值稳定（sidecar 按此解析）"
    );
    for scope in IndexScope::ALL {
        assert_eq!(
            IndexScope::parse(scope.as_str()),
            Some(scope),
            "{} 往返",
            scope.as_str()
        );
        assert!(
            scope.name_key().starts_with("set.search.index.scope."),
            "{} 文案键前缀",
            scope.as_str()
        );
    }
    // 大小写 / 首尾空白等价（手改 config.json 容错）
    assert_eq!(IndexScope::parse(" HOME "), Some(IndexScope::Home));
    assert_eq!(IndexScope::parse(" All_Fixed "), Some(IndexScope::AllFixed));
    // 未知值 / 空串 → None（调用方回落 Default）
    assert_eq!(IndexScope::parse("drives"), None);
    assert_eq!(IndexScope::parse(""), None);

    // Settings 层：缺字段 / 类型损坏 / 未知值 → 默认档（旧配置零迁移）
    assert_eq!(Settings::default().index_scope, IndexScope::Default);
    let empty = Settings::parse_json("{}");
    assert_eq!(empty.index_scope, IndexScope::Default);
    assert!(empty.index_roots.is_empty());
    assert_eq!(
        Settings::parse_json(r#"{"index_scope": 42}"#).index_scope,
        IndexScope::Default,
        "类型损坏回落默认"
    );
    assert_eq!(
        Settings::parse_json(r#"{"index_scope": "drives"}"#).index_scope,
        IndexScope::Default,
        "未知值回落默认"
    );
    // 四档往返（含大小写变体）
    for raw in ["home", "HOME", " All_Fixed ", "custom"] {
        let json = format!(r#"{{"index_scope": "{raw}"}}"#);
        let parsed = Settings::parse_json(&json);
        assert_eq!(
            Settings::parse_json(&parsed.to_json_string()).index_scope,
            parsed.index_scope,
            "{raw} 写盘后往返一致"
        );
    }
}

#[test]
fn index_roots_roundtrip_and_compat() {
    // 数组往返（顺序保持：设置页回显按首次出现顺序）
    let s = Settings {
        index_scope: IndexScope::Custom,
        index_roots: vec!["C:\\Work".to_string(), "D:\\Projects".to_string()],
        ..Settings::default()
    };
    let parsed = Settings::parse_json(&s.to_json_string());
    assert_eq!(parsed.index_scope, IndexScope::Custom);
    assert_eq!(parsed.index_roots, s.index_roots);
    // 导入导出迁移（N5 备份 = to_json_string 减去机器态）
    let imported =
        Settings::import_backup(&s.export_backup(), &Settings::default()).expect("合法备份");
    assert_eq!(imported.index_scope, IndexScope::Custom, "备份保留范围");
    assert_eq!(imported.index_roots, s.index_roots, "备份保留自定义根");
    // trim / 去空串 / 非字符串项跳过
    let parsed = Settings::parse_json(
        r#"{"index_roots": ["  C:\\Work  ", "", "   ", 42, null, "D:\\Projects"]}"#,
    );
    assert_eq!(
        parsed.index_roots,
        vec!["C:\\Work".to_string(), "D:\\Projects".to_string()]
    );
    // 导入膨胀 clamp 到 16（只截断，不校验绝对路径——校验在 UI / sidecar）
    let many: Vec<String> = (0..40).map(|i| format!("\"C:\\\\Root{i}\"")).collect();
    let json = format!(r#"{{"index_roots": [{}]}}"#, many.join(","));
    let parsed = Settings::parse_json(&json);
    assert_eq!(parsed.index_roots.len(), MAX_INDEX_ROOTS, "上限 16");
    assert_eq!(parsed.index_roots[0], "C:\\Root0", "保留前 16 项");
    // 类型损坏 → 空数组（不阻断启动）
    assert!(Settings::parse_json(r#"{"index_roots": "C:\\Work"}"#)
        .index_roots
        .is_empty());
}

#[test]
fn ext_settings_with_index_scope_overrides() {
    // 默认档：仍显式下发 scope，roots 置空（避免旧自定义根残留）
    let s = Settings::default();
    let cfg = s.ext_settings_with_index_scope();
    let entry = cfg
        .get("com.ddrun.filesearch")
        .expect("始终下发文件搜索配置");
    assert_eq!(
        entry.get("INDEX_SCOPE").map(String::as_str),
        Some("default")
    );
    assert_eq!(entry.get("INDEX_ROOTS").map(String::as_str), Some(""));
    assert!(s.ext_settings.is_empty(), "不写回持久化 ext_settings");

    // Custom：roots 以 `;` 连接
    let s = Settings {
        index_scope: IndexScope::Custom,
        index_roots: vec!["C:\\Work".to_string(), "D:\\Projects".to_string()],
        ..Settings::default()
    };
    let cfg = s.ext_settings_with_index_scope();
    assert_eq!(
        cfg["com.ddrun.filesearch"]["INDEX_ROOTS"].as_str(),
        "C:\\Work;D:\\Projects"
    );

    // 非 Custom 档同样发空 roots（切档后旧自定义根不得生效）
    for scope in [IndexScope::Home, IndexScope::AllFixed] {
        let s = Settings {
            index_scope: scope,
            index_roots: vec!["C:\\Stale".to_string()],
            ..Settings::default()
        };
        let cfg = s.ext_settings_with_index_scope();
        let entry = &cfg["com.ddrun.filesearch"];
        assert_eq!(entry["INDEX_SCOPE"].as_str(), scope.as_str());
        assert_eq!(
            entry["INDEX_ROOTS"].as_str(),
            "",
            "{} 档 roots 为空",
            scope.as_str()
        );
        assert_eq!(
            s.index_roots,
            vec!["C:\\Stale".to_string()],
            "持久化根不清空，便于切回 Custom"
        );
    }

    // 用户手改 ext_settings 的大小写变体被清除，只留 canonical 两键
    let mut ext_settings = BTreeMap::new();
    let mut user_entry = BTreeMap::new();
    user_entry.insert("index_scope".to_string(), "home".to_string());
    user_entry.insert("Index_Roots".to_string(), "Z:\\Hijack".to_string());
    user_entry.insert("OTHER_KEY".to_string(), "keep".to_string());
    ext_settings.insert("com.ddrun.filesearch".to_string(), user_entry);
    let s = Settings {
        ext_settings,
        ..Settings::default()
    };
    let cfg = s.ext_settings_with_index_scope();
    let entry = &cfg["com.ddrun.filesearch"];
    assert_eq!(entry.get("index_scope"), None, "小写变体被清除");
    assert_eq!(entry.get("Index_Roots"), None, "混合大小写变体被清除");
    assert_eq!(entry["INDEX_SCOPE"].as_str(), "default");
    assert_eq!(entry["INDEX_ROOTS"].as_str(), "");
    assert_eq!(entry["OTHER_KEY"].as_str(), "keep", "其它用户配置原样保留");
    // 原 ext_settings 不被就地修改
    assert_eq!(
        s.ext_settings["com.ddrun.filesearch"]["index_scope"],
        "home"
    );
}

#[test]
fn index_roots_error_keys_are_stable() {
    // 文案键随卡片一起被 `text::t` 消费；改键名会让设置页出现裸键。
    for (err, key) in [
        (IndexRootsError::Empty, "set.search.index.roots_err.empty"),
        (
            IndexRootsError::NotAbsolute,
            "set.search.index.roots_err.not_absolute",
        ),
        (IndexRootsError::Unc, "set.search.index.roots_err.unc"),
        (
            IndexRootsError::TooMany,
            "set.search.index.roots_err.too_many",
        ),
    ] {
        assert_eq!(err.text_key(), key);
    }
}

#[test]
fn parse_index_roots_rejects_empty_relative_and_unc() {
    assert_eq!(parse_index_roots(""), Err(IndexRootsError::Empty));
    assert_eq!(
        parse_index_roots("  ;  ; "),
        Err(IndexRootsError::Empty),
        "全空项"
    );
    assert_eq!(
        parse_index_roots("Work; D:\\Projects"),
        Err(IndexRootsError::NotAbsolute),
        "相对路径（裸目录名）"
    );
    assert_eq!(
        parse_index_roots("C:\\Work; Projects"),
        Err(IndexRootsError::NotAbsolute),
        "混入相对路径即整体拒绝"
    );
    assert_eq!(
        parse_index_roots("\\\\server\\share"),
        Err(IndexRootsError::Unc),
        "UNC"
    );
    // 前缀取平台各自的绝对形式：`C:\Work` 在 Linux/macOS 上不是绝对路径，
    // 会先命中 NotAbsolute，测不到「混入正斜杠 UNC」这条判据。
    let absolute = if cfg!(windows) { "C:\\Work" } else { "/work" };
    assert_eq!(
        parse_index_roots(&format!("{absolute}; //server/share")),
        Err(IndexRootsError::Unc),
        "正斜杠 UNC"
    );
    assert_eq!(
        parse_index_roots("%USERPROFILE%\\Work"),
        Err(IndexRootsError::NotAbsolute),
        "不做环境变量展开"
    );
}

#[test]
fn parse_index_roots_caps_at_limit() {
    // 只构造「相对路径」之外的数量错误不可能（相对路径先报 NotAbsolute），
    // 因此在 Windows 上用 17 个盘符式绝对路径验证上限。
    #[cfg(windows)]
    {
        let raw: Vec<String> = (0..=MAX_INDEX_ROOTS)
            .map(|i| format!("C:\\Root{i}"))
            .collect();
        assert_eq!(
            parse_index_roots(&raw.join(";")),
            Err(IndexRootsError::TooMany),
            "上限 {MAX_INDEX_ROOTS}"
        );
        let ok: Vec<String> = (0..MAX_INDEX_ROOTS)
            .map(|i| format!("C:\\Root{i}"))
            .collect();
        assert_eq!(
            parse_index_roots(&ok.join(";")).map(|v| v.len()),
            Ok(MAX_INDEX_ROOTS),
            "正好 {MAX_INDEX_ROOTS} 项可用"
        );
    }
}

#[cfg(windows)]
#[test]
fn parse_index_roots_trims_dedupes_and_keeps_order() {
    let raw = "  C:\\Work ; C:/Work ; c:\\work\\ ;D:\\Projects; D:\\Projects  ";
    let roots = parse_index_roots(raw).expect("合法输入");
    assert_eq!(
        roots,
        vec!["C:\\Work".to_string(), "D:\\Projects".to_string()],
        "trim + 大小写/斜杠/尾分隔符归一后去重，保留首次出现顺序（供回显）"
    );
    // 纯根（盘符根）去尾分隔符后仍是独立项，不与同盘子目录混淆
    let roots = parse_index_roots("C:\\; C:\\Work").expect("合法输入");
    assert_eq!(roots, vec!["C:\\".to_string(), "C:\\Work".to_string()]);
}

/// 1-A 金样：旧版 config.json（缺新字段 + 未知字段）→ 加载 → 写回 → 再加载，
/// 两次加载结果字段级等价且新字段取默认值。
#[test]
fn old_config_roundtrip_is_fieldwise_stable() {
    let legacy = r#"{"theme":"dark","open_view":"all","backdrop":"acrylic","material_opacity":55,"future_flag":{"v":[1,2]},"panel_pos_mode":"remember"}"#;
    let first = Settings::parse_json(legacy);
    assert_eq!(first.theme, ThemePref::Dark);
    assert_eq!(first.open_view, OpenView::All);
    assert_eq!(first.backdrop, Backdrop::Acrylic);
    assert_eq!(first.material_opacity, 55);
    assert!(first.search_apps, "缺失新字段回落默认 true");
    assert!(first.file_search_use_everything);
    assert_eq!(
        first.unknown.len(),
        1,
        "仅 future_flag 保真，元数据/旧键被剔除"
    );
    let written = first.to_json_string();
    let v: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert_eq!(v["schema_version"], Settings::SCHEMA_VERSION);
    assert_eq!(v["future_flag"]["v"][1], 2);
    assert!(v.get("panel_pos_mode").is_none());
    let second = Settings::parse_json(&written);
    assert_eq!(second, first);
}
