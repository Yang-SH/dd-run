use super::*;

/// 经典「高对比度黑」代表值（Win10/11 默认黑底白字 + 青高亮）。
fn hc_black() -> HcColors {
    HcColors {
        window: rgb(0x00_00_00),
        window_text: rgb(0xff_ff_ff),
        highlight: rgb(0x1a_eb_ff),
        highlight_text: rgb(0x00_00_00),
        button_face: rgb(0x00_00_00),
        gray_text: rgb(0x3f_f2_3f),
    }
}

/// 「高对比度白」代表值（白底黑字 + 深蓝高亮 + 灰面）。
fn hc_white() -> HcColors {
    HcColors {
        window: rgb(0xff_ff_ff),
        window_text: rgb(0x00_00_00),
        highlight: rgb(0x00_00_9f),
        highlight_text: rgb(0xff_ff_ff),
        button_face: rgb(0xc0_c0_c0),
        gray_text: rgb(0x6d_6d_6d),
    }
}

/// A-06 验收：HC 下正文/次级文本/描边/焦点/强调底前景全部满足 WCAG。
#[test]
fn hc_palette_text_and_borders_meet_wcag() {
    for hc in [hc_black(), hc_white()] {
        let p = Palette::high_contrast(hc);
        for (name, fg) in [
            ("text", p.text),
            ("text2", p.text2),
            ("text3", p.text3),
            ("text4", p.text4),
        ] {
            assert!(
                contrast_ratio(fg, p.card) >= 7.0,
                "{name} 在 HC 卡片底上应 ≥7:1"
            );
            assert!(
                contrast_ratio(fg, p.panel) >= 7.0,
                "{name} 在 HC 面板底上应 ≥7:1"
            );
        }
        assert!(
            contrast_ratio(p.border, p.panel) >= 4.5,
            "HC 描边应 ≥4.5:1（远高于 3:1 下限）"
        );
        assert!(
            contrast_ratio(p.stroke_accessible, p.card) >= 4.5,
            "HC 控件描边应 ≥4.5:1"
        );
        assert!(
            contrast_ratio(p.accent_stroke, p.panel) >= 3.0,
            "HC 指示条/聚焦线应 ≥3:1"
        );
        assert!(
            contrast_ratio(p.focus1, p.panel) >= 3.0,
            "HC 焦点外环应 ≥3:1"
        );
        assert!(
            contrast_ratio(p.text, p.row_selected) >= 4.5,
            "HC 选中行文字应 ≥4.5:1"
        );
        assert!(
            contrast_ratio(hc.highlight_text, hc.highlight) >= 4.5,
            "系统 highlight 对（highlightText/highlight）应 ≥4.5:1"
        );
        assert!(
            contrast_ratio(p.text_disabled, p.panel) >= 4.5,
            "HC 禁用文本仍应可读（≥4.5:1）"
        );
    }
}

/// A-06：HC 色板的亮/暗基准选择与窗口底亮度一致（语义色继承正确一侧）。
#[test]
fn hc_palette_inherits_status_colors_from_matching_base() {
    let black = Palette::high_contrast(hc_black());
    assert_eq!(black.danger_text, Palette::dark().danger_text);
    let white = Palette::high_contrast(hc_white());
    assert_eq!(white.danger_text, Palette::light().danger_text);
    assert!(!hc_black().is_light());
    assert!(hc_white().is_light());
}

/// 串行化进程级 HC 全局的测试（其他测试并行时避免读到半状态）。
fn hc_global_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// A-06：HC 覆盖不改动常规主题（无 HC 时 `of` 仍是既有亮/暗板）。
#[test]
fn palette_of_falls_back_to_normal_theme_without_hc() {
    let _g = hc_global_guard();
    let prev = high_contrast();
    set_high_contrast(None);
    assert_eq!(Palette::of(true), Palette::dark());
    assert_eq!(Palette::of(false), Palette::light());
    set_high_contrast(prev);
}

/// A-06：运行期热刷新——方案可替换、可清除，`of` 随之切换。
#[test]
fn high_contrast_scheme_can_be_hot_swapped_and_cleared() {
    let _g = hc_global_guard();
    let prev = high_contrast();
    set_high_contrast(Some(hc_black()));
    assert_eq!(high_contrast(), Some(hc_black()));
    assert_eq!(Palette::of(true), Palette::high_contrast(hc_black()));
    set_high_contrast(Some(hc_white()));
    assert_eq!(high_contrast(), Some(hc_white()));
    assert_eq!(Palette::of(false), Palette::high_contrast(hc_white()));
    set_high_contrast(None);
    assert_eq!(high_contrast(), None);
    assert_eq!(Palette::of(true), Palette::dark());
    set_high_contrast(prev);
}
