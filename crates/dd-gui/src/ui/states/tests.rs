use super::*;

// ── C 组批次 C2：Loading 骨架（§07.2，验收 A3） ────────────────

#[test]
fn skeleton_name_fraction_is_deterministic_and_in_design_range() {
    // 设计稿 §07 mockup：name 34/26/30（B5：描述条移除，仅保留名称条）
    let expected = [0.34, 0.26, 0.30];
    for idx in 0..6usize {
        assert_eq!(
            skeleton_name_fraction(idx),
            expected[idx % 3],
            "行 {idx} 宽度确定且符合设计稿"
        );
    }
}

#[test]
fn shimmer_color_oscillates_between_stencil_tokens() {
    // C-02：骨架 shimmer = stencil1 ↔ stencil2（Fluent colorNeutralStencil）。
    for dark in [true, false] {
        let p = theme::Palette::of(dark);
        assert_eq!(shimmer_color(&p, 0.0), p.stencil1, "t=0 → stencil1（亮端）");
        assert_eq!(
            shimmer_color(&p, 0.7),
            p.stencil2,
            "t=半周期 → stencil2（暗端）"
        );
        let mid = shimmer_color(&p, 0.35);
        assert_ne!(mid, p.stencil1, "中间相位 ≠ 两端色");
        assert_ne!(mid, p.stencil2, "中间相位 ≠ 两端色");
    }
    // 验收：暗色骨架比画布亮；亮色骨架比画布灰（可见差）。
    let d = theme::Palette::dark();
    assert_ne!(d.stencil1, d.panel, "暗色 stencil1 应区别于画布");
    assert_ne!(d.stencil2, d.panel, "暗色 stencil2 应区别于画布");
    let l = theme::Palette::light();
    assert_ne!(l.stencil1, l.panel, "亮色 stencil1 应区别于画布");
    assert_ne!(l.stencil2, l.panel, "亮色 stencil2 应区别于画布");
}
