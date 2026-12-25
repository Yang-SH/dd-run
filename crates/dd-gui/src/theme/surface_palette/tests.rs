use super::*;
use crate::theme::{contrast_ratio, with_test_high_contrast, HcColors};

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

/// S-01 对比度：wash 表面上的文本 / 指示条 / 控件区分全部达标（暗 + 亮）。
#[test]
fn wash_texts_and_indicators_meet_wcag() {
    for dark in [true, false] {
        let p = Palette::of(dark);
        let s = SurfacePalette::of(dark);
        for (name, bg) in [
            ("wash_strong_on_panel", s.wash_strong_on_panel),
            ("wash_strong_on_card", s.wash_strong_on_card),
            ("wash_soft_on_panel", s.wash_soft_on_panel),
        ] {
            for (tname, fg) in [("text", p.text), ("text2", p.text2), ("text3", p.text3)] {
                assert!(
                    contrast_ratio(fg, bg) >= 4.5,
                    "dark={dark} {tname} on {name} 应 ≥4.5（实测 {:.2}）",
                    contrast_ratio(fg, bg)
                );
            }
            assert!(
                contrast_ratio(p.accent_stroke, bg) >= 3.0,
                "dark={dark} accent_stroke on {name} 应 ≥3.0（实测 {:.2}）",
                contrast_ratio(p.accent_stroke, bg)
            );
        }
        // 顶栏起色与面板底一致可读。
        let top = s.topbar_wash.expect("常规主题应有顶栏渐变起色");
        assert!(contrast_ratio(p.text, top) >= 4.5);
        assert!(contrast_ratio(p.accent_stroke, top) >= 3.0);
        // 卡面静态/悬停描边、未选控件 fill 与卡面可区分。
        assert!(contrast_ratio(s.card_stroke_hover, p.card) >= 2.0);
        assert!(
            contrast_ratio(s.wash_strong_on_card, s.ctl_fill) >= 1.10,
            "dark={dark} 选中控件底对未选控件底需可区分"
        );
        assert!(contrast_ratio(p.text, s.ctl_fill) >= 4.5);
        // L2 小标题 text2 对卡面 ≥4.5（§12）。
        assert!(contrast_ratio(p.text2, p.card) >= 4.5);
        // 禁用 / 辅助文本（§12：disabled_text ≥3.0、hint_text ≥4.5）。
        assert!(contrast_ratio(s.disabled_text, p.panel) >= 3.0);
        assert!(contrast_ratio(s.disabled_text, p.card) >= 3.0);
        assert!(contrast_ratio(s.hint_text, p.card) >= 4.5);
        assert!(contrast_ratio(s.hint_text, p.panel) >= 4.5);
        // 主键帽白字 on accent ≥4.5（Enter 实心键帽）。
        assert!(
            contrast_ratio(Color32::WHITE, p.accent) >= 4.5,
            "dark={dark} Enter 主键帽白字应 ≥4.5（实测 {:.2}）",
            contrast_ratio(Color32::WHITE, p.accent)
        );
    }
}

/// S-02 对比度：选中行匹配高亮在全行态下仍 ≥4.5；悬停中性底同样达标。
#[test]
fn highlight_and_row_states_meet_wcag() {
    for dark in [true, false] {
        let p = Palette::of(dark);
        let s = SurfacePalette::of(dark);
        for (name, bg) in [
            ("row_sel", s.row_sel),
            ("row_hover", p.row_hover),
            ("nav_sel", s.nav_sel),
            ("panel", p.panel),
        ] {
            let r = contrast_ratio(s.row_sel_highlight, bg);
            assert!(
                r >= 4.5,
                "dark={dark} row_sel_highlight on {name} 应 ≥4.5（实测 {r:.2}）"
            );
        }
        // 非高亮字在选中行上保持主文本对比。
        assert!(contrast_ratio(p.text, s.row_sel) >= 7.0);
        assert!(contrast_ratio(p.text2, s.row_sel) >= 4.5);
    }
}

/// S-03 对比度：栏目色相前景 / 徽章底 ≥3（大图标），类别 chip 前景 / 底 ≥3.0（方案 §12）。
#[test]
fn hue_badges_and_category_chips_meet_wcag() {
    let hues = [
        PageHue::Appearance,
        PageHue::Basic,
        PageHue::Search,
        PageHue::Extensions,
    ];
    let cats = [
        CatKind::App,
        CatKind::Command,
        CatKind::Web,
        CatKind::File,
        CatKind::Calc,
    ];
    for dark in [true, false] {
        let p = Palette::of(dark);
        let s = SurfacePalette::of(dark);
        for hue in hues {
            let fg = s.hue_fg(hue);
            let bg = s.hue_badge_bg(hue).expect("常规主题应有徽章底");
            let r = contrast_ratio(fg, bg);
            assert!(
                r >= 3.0,
                "dark={dark} {hue:?} 徽章对比应 ≥3.0（实测 {r:.2}）"
            );
            let r = contrast_ratio(fg, p.card);
            assert!(
                r >= 3.0,
                "dark={dark} {hue:?} 前景对 card 应 ≥3.0（实测 {r:.2}）"
            );
            let r = contrast_ratio(fg, p.panel);
            assert!(
                r >= 3.0,
                "dark={dark} {hue:?} 前景对 panel 应 ≥3.0（实测 {r:.2}）"
            );
        }
        for cat in cats {
            let fg = s.cat_fg(cat);
            let bg = s.cat_bg(cat);
            let r = contrast_ratio(fg, bg);
            assert!(
                r >= 3.0,
                "dark={dark} {cat:?} chip 对比应 ≥3.0（实测 {r:.2}）"
            );
            let r = contrast_ratio(fg, p.panel);
            assert!(
                r >= 4.5,
                "dark={dark} {cat:?} chip 前景对 panel 应 ≥4.5（实测 {r:.2}）"
            );
        }
        // 版本 chip：accent_stroke 字 on wash_soft_on_panel。
        let r = contrast_ratio(p.accent_stroke, s.wash_soft_on_panel);
        assert!(r >= 4.5, "dark={dark} 版本 chip 对比应 ≥4.5（实测 {r:.2}）");
    }
}

/// S-04 派生确定性：手填公式与 mix 结果逐项一致（防后续误改配方）。
#[test]
fn derived_values_match_recipe() {
    for dark in [true, false] {
        let p = Palette::of(dark);
        let s = SurfacePalette::of(dark);
        let (strong, soft) = if dark { (0.36, 0.10) } else { (0.16, 0.06) };
        assert_eq!(s.wash_strong_on_panel, mix(p.panel, p.accent, strong));
        assert_eq!(s.wash_strong_on_card, mix(p.card, p.accent, strong));
        assert_eq!(s.wash_soft_on_panel, mix(p.panel, p.accent, soft));
        assert_eq!(
            s.topbar_wash,
            Some(mix(
                p.panel,
                p.accent_stroke,
                if dark { 0.10 } else { 0.05 }
            ))
        );
        assert_eq!(
            s.glow,
            Some(alpha(p.accent_stroke, if dark { 0.18 } else { 0.14 }))
        );
        assert_eq!(s.card_stroke, if dark { p.border } else { p.border_strong });
        assert_eq!(
            s.card_stroke_hover,
            mix(s.card_stroke, p.accent_stroke, 0.45)
        );
        assert_eq!(s.ctl_hover, p.control_hover);
        assert_eq!(s.nav_sel, s.wash_strong_on_panel);
        assert_eq!(s.nav_hover, s.wash_soft_on_panel);
        assert_eq!(s.row_sel, s.wash_strong_on_panel);
        assert_eq!(s.l2_divider, Some(p.border));
        assert_eq!(s.hue_success_fg, p.success);
        // 未选控件底 / 描边（§8：暗 #2b2b2b / #5a5a5a；亮 #ededed / border_strong）。
        if dark {
            assert_eq!(s.ctl_fill, rgb(0x2b_2b_2b));
            assert_eq!(s.ctl_stroke, rgb(0x5a_5a_5a));
        } else {
            assert_eq!(s.ctl_fill, rgb(0xed_ed_ed));
            assert_eq!(s.ctl_stroke, p.border_strong);
        }
        // 选中行玻璃档：暗 accent_stroke α18% / 亮 accent α12%（未预乘保留透光）。
        assert_eq!(
            s.row_sel_glass,
            alpha(p.accent_stroke, if dark { 0.18 } else { 0.12 })
        );
        // 徽章底 = mix(card, hue_fg, 0.22 暗 / 0.12 亮)。
        let badge_ratio = if dark { 0.22 } else { 0.12 };
        for hue in [
            PageHue::Appearance,
            PageHue::Basic,
            PageHue::Search,
            PageHue::Extensions,
        ] {
            assert_eq!(
                s.hue_badge_bg(hue),
                Some(mix(p.card, s.hue_fg(hue), badge_ratio)),
                "dark={dark} {hue:?} 徽章底应等于 mix 配方"
            );
        }
        // 类别 chip 底 = mix(panel, 对应前景, 0.16 暗 / 0.10 亮)。
        let chip_ratio = if dark { 0.16 } else { 0.10 };
        for (kind, chip) in [
            (CatKind::App, s.cat_chip_app),
            (CatKind::Command, s.cat_chip_cmd),
            (CatKind::Web, s.cat_chip_web),
            (CatKind::File, s.cat_chip_file),
            (CatKind::Calc, s.cat_chip_calc),
        ] {
            assert_eq!(
                chip,
                mix(p.panel, s.cat_fg(kind), chip_ratio),
                "dark={dark} {kind:?} chip 底应等于 mix 配方"
            );
        }
        // 反复调用确定。
        assert_eq!(s, SurfacePalette::of(dark));
    }
    // 方案 §3 给定色值（暗 / 亮）。
    let d = SurfacePalette::of(true);
    assert_eq!(d.wash_strong_on_panel, rgb(0x20_3c_55));
    assert_eq!(d.wash_strong_on_card, rgb(0x27_42_5b));
    assert_eq!(d.wash_soft_on_panel, rgb(0x27_2e_35));
    assert_eq!(d.topbar_wash, Some(rgb(0x2c_35_3d)));
    assert_eq!(d.card_stroke, rgb(0x52_52_52));
    assert_eq!(d.card_stroke_hover, rgb(0x4d_74_9b));
    assert_eq!(d.row_sel_highlight, rgb(0x70_b3_fa));
    let l = SurfacePalette::of(false);
    assert_eq!(l.wash_strong_on_panel, rgb(0xd9_e7_f4));
    assert_eq!(l.wash_strong_on_card, rgb(0xd4_e3_f0));
    assert_eq!(l.wash_soft_on_panel, rgb(0xf1_f6_fb));
    assert_eq!(l.topbar_wash, Some(rgb(0xf3_f8_fc)));
    assert_eq!(l.card_stroke, rgb(0xd1_d1_d1));
    assert_eq!(l.card_stroke_hover, rgb(0x7a_a4_c8));
    assert_eq!(l.row_sel_highlight, rgb(0x0b_5e_a8));
}

/// S-05 顺序守卫（S-01 / S-02 修订）：派生值不得坍缩回既有灰阶或 accent 实底。
#[test]
fn surface_order_guard() {
    for dark in [true, false] {
        let p = Palette::of(dark);
        let s = SurfacePalette::of(dark);
        assert_ne!(s.wash_strong_on_panel, p.accent, "wash 不是 accent 实底");
        assert_ne!(s.wash_strong_on_panel, p.accent_compound);
        assert_ne!(s.wash_strong_on_panel, p.row_hover);
        assert_ne!(s.wash_strong_on_panel, p.row_selected);
        assert_ne!(s.wash_strong_on_panel, s.wash_strong_on_card);
        assert_ne!(s.wash_soft_on_panel, s.wash_strong_on_panel);
        assert_ne!(s.topbar_wash, Some(s.wash_soft_on_panel));
        // 四栏目色相两两不同（Search 与主强调 blue 同源，故不与 accent_stroke 比较）。
        let hues = [
            s.hue_appearance_fg,
            s.hue_basic_fg,
            s.hue_search_fg,
            s.hue_extensions_fg,
        ];
        for i in 0..hues.len() {
            for j in (i + 1)..hues.len() {
                assert_ne!(hues[i], hues[j], "色相 {i}/{j} 不可相同");
            }
        }
        // 五类 chip 底各不相同。
        let chips = [
            s.cat_chip_app,
            s.cat_chip_cmd,
            s.cat_chip_web,
            s.cat_chip_file,
            s.cat_chip_calc,
        ];
        for i in 0..chips.len() {
            for j in (i + 1)..chips.len() {
                assert_ne!(chips[i], chips[j], "类别 chip {i}/{j} 不可相同");
            }
        }
    }
}

/// S-06 HC 回退：逐项取现行 Palette 等价物，装饰性新元素全关。
#[test]
fn high_contrast_falls_back_to_current_tokens() {
    for hc in [hc_black(), hc_white()] {
        for dark in [true, false] {
            with_test_high_contrast(Some(hc), || {
                let p = Palette::of(dark);
                let base = if dark {
                    Palette::dark()
                } else {
                    Palette::light()
                };
                let s = SurfacePalette::of(dark);
                assert!(s.hc, "HC 下应标记 hc");
                assert_eq!(s.wash_strong_on_panel, p.row_selected);
                assert_eq!(s.wash_strong_on_card, p.row_selected);
                assert_eq!(s.wash_soft_on_panel, p.control_hover);
                assert_eq!(s.topbar_wash, None);
                assert_eq!(s.glow, None);
                assert_eq!(s.card_stroke, p.border_strong);
                assert_eq!(s.card_stroke_hover, p.border_strong);
                assert_eq!(s.ctl_fill, p.input_fill);
                assert_eq!(s.ctl_stroke, p.border_strong);
                assert_eq!(s.ctl_hover, p.control_hover);
                assert_eq!(s.nav_sel, p.row_selected);
                assert_eq!(s.nav_hover, p.control_hover);
                assert_eq!(s.row_sel, p.row_selected);
                assert_eq!(s.row_sel_highlight, p.accent_stroke);
                assert_eq!(s.disabled_text, p.text_disabled);
                assert_eq!(s.hint_text, p.text4);
                assert_eq!(s.l2_divider, None);
                for hue in [
                    PageHue::Appearance,
                    PageHue::Basic,
                    PageHue::Search,
                    PageHue::Extensions,
                ] {
                    assert_eq!(s.hue_fg(hue), p.text2);
                    assert_eq!(s.hue_badge_bg(hue), None);
                }
                assert_eq!(s.hue_success_fg, base.success);
                for cat in [
                    CatKind::App,
                    CatKind::Command,
                    CatKind::Web,
                    CatKind::File,
                    CatKind::Calc,
                ] {
                    assert_eq!(s.cat_bg(cat), p.chip_bg);
                    assert_eq!(s.cat_fg(cat), p.text3);
                }
                // 玻璃选中行沿用现行 row_fills 玻璃分支（云母加权档）。
                let expected = if dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 26)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 26)
                };
                assert_eq!(s.row_sel_glass, expected);
            });
        }
    }
}
