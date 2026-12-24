//! 宿主默认图标集：Fluent 2 官方图标（[microsoft/fluentui-system-icons]，MIT）。
//!
//! **动机（2026-12-11 真机反馈）**：内置扩展/宿主只发 Segoe MDL2 字形码位，
//! 列表行图标落在 `Segoe Fluent Icons` 上但取的是老 MDL2 造型——「计算」是一台
//! 糊掉的计算器、「终端」是一块方框、「窗口」全行都是同一个 Windows 四格徽标，
//! 文件搜索结果的文件类型图标也是一整套线条粗细不一的旧图形，观感单调且与
//! Fluent 2 设计语言不一致。宿主统一把这些**默认/兜底**码位换成 Fluent 2 官方
//! 图标，字形渲染保留为未知码位的兜底。
//!
//! **为什么用位图而不是字形**：`Segoe Fluent Icons` 的可用字形随系统版本漂移
//! （Win10 只有 MDL2），同一码位在不同机器上不是同一张图；内置 PNG 与系统字体
//! 解耦，跨机器一致。
//!
//! **本表只作用于「扩展发来的单个图标码位」**（`IconKind::Glyph` 的
//! `resolve_icons_readonly` 分支）。宿主自己的静态字形——设置页齿轮与分类导航
//! （`theme::GEAR_GLYPH`）、右键菜单各项（`text::CTX_GLYPH_*`，在
//! `ui/context_menu.rs` 直接画文本）、path 解码失败的占位
//! （`icons::PLACEHOLDER_GLYPH`，解析阶段就构造成 `IconView::Glyph`）——都不经过
//! 这里，因此给 `E713`/`E8C8`/`E8DA`/`E7C3` 登记位图不会改变它们的观感。
//!
//! **资产口径**：24 格 SVG（`*_24_regular`）→ 64px、纯白、透明底 PNG（Chrome
//! headless 光栅化，`tools/fluent_icons/fetch.ps1` 可整套复现），渲染时按主题
//! token tint（见 [`crate::ui::icons::draw_icon_cell`]），因此亮/暗/高对比主题
//! 共用同一份资产。单张 0.6–2.0 KB。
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
/// windows / search）在真机上会出现的默认图标，逐个对齐：
///
/// - 头 5 条是首屏默认/兜底图标（2026-12-11 第一批）；
/// - 后 12 条是文件搜索的**回落档**文件类型图标（`dd-ext-search/src/search/icons.rs` 的
///   `GLYPH_*` 常量；默认档取 Windows Shell 真实图标，抽取失败才落到这些码位）。
///   其中 `E943` 与终端共用 `</>`、`E7C3`（未收录扩展名）与文档共用 `document`、
///   `E71D`（可执行）与应用兜底共用 `app_generic`——同语义共用一张图，不额外拆。
const SLOTS: &[(char, &[u8])] = &[
    // ── 首屏默认图标 ───────────────────────────────────────────────
    // Segoe MDL2 "Calculator" —— calc 扩展（计算器命令）
    (
        '\u{E8EF}',
        include_bytes!("../../assets/icons/fluent/calculator.png"),
    ),
    // Segoe MDL2 "CommandPrompt" —— shell 扩展（终端 / cmd / PowerShell）；
    // 也用于文件搜索的代码文件（E943）：官方图标集没有 terminal/console 造型，
    // `</>` 是最接近「命令行/脚本」的一张。
    (
        '\u{E756}',
        include_bytes!("../../assets/icons/fluent/code.png"),
    ),
    // Segoe MDL2 "AppIconDefault" —— apps 扩展的兜底（取不到真实应用图标时）
    (
        '\u{E7C4}',
        include_bytes!("../../assets/icons/fluent/app_generic.png"),
    ),
    // Segoe MDL2 "Search" —— 文件搜索入口行 / 网络搜索行
    (
        '\u{E721}',
        include_bytes!("../../assets/icons/fluent/search.png"),
    ),
    // Segoe MDL2 "Windows 徽标" —— windows 扩展（窗口切换行）
    (
        '\u{E7F4}',
        include_bytes!("../../assets/icons/fluent/window.png"),
    ),
    // ── 文件类型（文件搜索结果回落档）─────────────────────────────
    // Folder —— 目录行
    (
        '\u{E8B7}',
        include_bytes!("../../assets/icons/fluent/folder.png"),
    ),
    // ZipFolder —— 压缩包（zip/7z/rar/tar/iso…）
    (
        '\u{E8B8}',
        include_bytes!("../../assets/icons/fluent/folder_zip.png"),
    ),
    // Document —— 文档（doc/xls/ppt/pdf/txt/md/csv…）
    (
        '\u{E8A5}',
        include_bytes!("../../assets/icons/fluent/document.png"),
    ),
    // Page —— 未收录扩展名 / 无扩展名的兜底：与文档同形（都是「一页纸」），
    // 不为它单造一张图。注意本码位同时是 path 解码失败的占位（见模块注释），
    // 那条路径不经过本表，不受影响。
    (
        '\u{E7C3}',
        include_bytes!("../../assets/icons/fluent/document.png"),
    ),
    // Code —— 代码文件（rs/py/js/ts/go/sh/html/css…）
    (
        '\u{E943}',
        include_bytes!("../../assets/icons/fluent/code.png"),
    ),
    // AppIconDefault —— 可执行/安装包（exe/msi/dll/appx…），与 apps 兜底同形
    (
        '\u{E71D}',
        include_bytes!("../../assets/icons/fluent/app_generic.png"),
    ),
    // Photo —— 图片（png/jpg/gif/svg/psd/heic…）
    (
        '\u{E8B9}',
        include_bytes!("../../assets/icons/fluent/image.png"),
    ),
    // Audio —— 音频（mp3/wav/flac/m4a/ogg…）
    (
        '\u{EC4F}',
        include_bytes!("../../assets/icons/fluent/music_note.png"),
    ),
    // Video —— 视频（mp4/mkv/avi/mov/webm…）
    (
        '\u{E714}',
        include_bytes!("../../assets/icons/fluent/video.png"),
    ),
    // Settings —— 配置文件（json/yaml/toml/ini/xml/env…）
    (
        '\u{E713}',
        include_bytes!("../../assets/icons/fluent/settings.png"),
    ),
    // Font —— 字体（ttf/otf/woff/woff2…）
    (
        '\u{E8D2}',
        include_bytes!("../../assets/icons/fluent/text_font.png"),
    ),
    // ReadingMode —— 电子书（epub/mobi/azw3/fb2…）
    (
        '\u{E736}',
        include_bytes!("../../assets/icons/fluent/book_open.png"),
    ),
];

/// 查码位对应的默认图标。未登记 → `None`（调用方回落字形）。
///
/// 线性查找：表 ≤ 17 条、每帧每行一次，逐条比 `char` 的成本可忽略；不用
/// `HashMap` 是为了「表即清单」（用例直接遍历 `SLOTS` 校验全部资产）。
pub(crate) fn fluent_icon_for(ch: char) -> Option<&'static [u8]> {
    SLOTS
        .iter()
        .find(|(slot, _)| *slot == ch)
        .map(|(_, bytes)| *bytes)
}

/// 已登记的全部码位（用例遍历用；顺序即 [`SLOTS`] 顺序）。
#[cfg(test)]
pub(crate) fn mapped_codepoints() -> impl Iterator<Item = char> {
    SLOTS.iter().map(|(c, _)| *c)
}

#[cfg(test)]
mod tests {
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
}
