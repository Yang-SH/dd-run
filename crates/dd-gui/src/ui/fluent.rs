//! 宿主默认图标集：Fluent 2 官方图标（[microsoft/fluentui-system-icons]，MIT）。
//!
//! **动机（2026-12-11 真机反馈）**：内置扩展/宿主只发 Segoe MDL2 字形码位，
//! 列表行图标落在 `Segoe Fluent Icons` 上但取的是老 MDL2 造型——「计算」是一台
//! 糊掉的计算器、「终端」是一块方框、「窗口」全行都是同一个 Windows 四格徽标，
//! 观感单调且与 Fluent 2 设计语言不一致。宿主统一把这几个**默认/兜底**码位换成
//! Fluent 2 官方图标，字形渲染保留为未知码位的兜底。
//!
//! **为什么用位图而不是字形**：`Segoe Fluent Icons` 的可用字形随系统版本漂移
//! （Win10 只有 MDL2），同一码位在不同机器上不是同一张图；内置 PNG 与系统字体
//! 解耦，跨机器一致。
//!
//! **资产口径**：24 格 SVG（`*_24_regular`）→ 64px、纯白、透明底 PNG（Chrome
//! headless 光栅化，`tools/fluent_icons/` 有复现脚本），渲染时按主题 token
//! tint（见 [`crate::ui::icons::draw_icon_cell`]），因此亮/暗/高对比主题共用
//! 同一份资产。单张 0.6–1.7 KB。
//!
//! **许可**：Fluent UI System Icons 为 MIT（Copyright (c) Microsoft
//! Corporation），随仓库保留同一许可，见 `assets/icons/fluent/LICENSE`。
//!
//! [microsoft/fluentui-system-icons]: https://github.com/microsoft/fluentui-system-icons

/// 码位 → 图标 PNG（64×64，白色，alpha 通道承担形状）。
///
/// 只收**语义确定**的码位：同一码位被复用成两种含义时（如 system 扩展把
/// `PowerButton` 同时发给电源项与设置项）不在这里猜，交给扩展侧修数据。
/// 清单依据「当前产品实际启用的内置扩展」（apps / calc / websearch / shell /
/// windows）在真机上会出现的默认图标，逐个对齐。
pub(crate) fn fluent_icon_for(ch: char) -> Option<&'static [u8]> {
    Some(match ch {
        // Segoe MDL2 "Calculator" —— calc 扩展（计算器命令）
        '\u{E8EF}' => include_bytes!("../../assets/icons/fluent/calculator.png"),
        // Segoe MDL2 "CommandPrompt" —— shell 扩展（终端 / cmd / PowerShell）
        '\u{E756}' => include_bytes!("../../assets/icons/fluent/code.png"),
        // Segoe MDL2 "AppIconDefault" —— apps 扩展的兜底（取不到真实应用图标时）
        '\u{E7C4}' => include_bytes!("../../assets/icons/fluent/app_generic.png"),
        // Segoe MDL2 "Search" —— 文件搜索入口行 / 网络搜索行
        '\u{E721}' => include_bytes!("../../assets/icons/fluent/search.png"),
        // Segoe MDL2 "Windows 徽标" —— windows 扩展（窗口切换行）
        '\u{E7F4}' => include_bytes!("../../assets/icons/fluent/window.png"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::icons::decode_icon_image;

    /// 每个登记的码位都能解码成 64×64 的正方形资产——防止换图时改错尺寸
    /// （宿主按 20px 方框绘制，非方图会被拉扁）。
    #[test]
    fn every_mapped_glyph_decodes_to_square_64() {
        for ch in ['\u{E8EF}', '\u{E756}', '\u{E7C4}', '\u{E721}', '\u{E7F4}'] {
            let code = ch as u32;
            let bytes = fluent_icon_for(ch).unwrap_or_else(|| panic!("{code:04X} 应已登记"));
            let img = decode_icon_image(bytes).unwrap_or_else(|| panic!("{code:04X} 应可解码"));
            assert_eq!(img.size, [64, 64], "{code:04X} 资产应为 64×64");
            assert!(
                img.pixels.iter().any(|p| p.a() > 16),
                "{code:04X} 资产不应为全透明"
            );
        }
    }

    /// 未登记的码位一律回落字形渲染（`None`），不做「猜图标」。
    #[test]
    fn unknown_glyph_has_no_fluent_icon() {
        assert!(
            fluent_icon_for('\u{E7C3}').is_none(),
            "占位 Page 码位保持字形"
        );
        assert!(fluent_icon_for('A').is_none());
    }
}
