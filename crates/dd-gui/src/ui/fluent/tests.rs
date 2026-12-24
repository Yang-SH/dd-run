use super::*;
use crate::ui::icons::decode_icon_image;

/// 每个登记的码位都能解码成 64×64 的正方形资产——防止换图时改错尺寸
/// （宿主按 24 格绘制，非方图会被拉扁）。
#[test]
fn every_mapped_glyph_decodes_to_square_64() {
    let mut count = 0;
    for ch in mapped_codepoints() {
        let code = ch as u32;
        let bytes = fluent_icon_for(ch).unwrap_or_else(|| panic!("{code:04X} 应已登记"));
        let img = decode_icon_image(bytes).unwrap_or_else(|| panic!("{code:04X} 应可解码"));
        assert_eq!(img.size, [64, 64], "{code:04X} 资产应为 64×64");
        assert!(
            img.pixels.iter().any(|p| p.a() > 16),
            "{code:04X} 资产不应为全透明"
        );
        count += 1;
    }
    assert_eq!(count, SLOTS.len(), "码位清单不应有重复登记");
}

/// 未登记的码位一律回落字形渲染（`None`），不做「猜图标」。
#[test]
fn unknown_glyph_has_no_fluent_icon() {
    // 右键菜单专用字形（`text::CTX_GLYPH_OPEN`）：菜单直接画文本，不该登记
    assert!(fluent_icon_for('\u{E8E5}').is_none(), "菜单字形不登记");
    // system 扩展的 PowerButton：同一码位兼作电源项与设置项，语义不唯一
    assert!(fluent_icon_for('\u{E7E8}').is_none(), "语义复用码位不登记");
    assert!(fluent_icon_for('A').is_none());
}
