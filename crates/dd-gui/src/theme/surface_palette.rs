//! `SurfacePalette`：设置页与启动面板共用的 **Brand Wash** 派生色层（方案 v3.2）。
//!
//! 原则：**不动 Fluent token 真值**——[`Palette`] 的既有字段与 parity 守卫保持原样，
//! 这里只做加法：所有有色表面由 [`Palette`] 经 [`mix`] 按固定比例推导（面用
//! `accent`，描边 / 光晕 / 顶栏起色等「线」用 `accent_stroke`），分栏目色相只用于
//! 图标徽章与启动面板类别 chip。
//!
//! 高对比度：`of()` 内**先判** [`high_contrast`]，为 `Some` 时逐项回退到现行
//! [`Palette`] 等价物（`Palette::of` 在 HC 下返回的是 HC 板，不能拿它反推 mix 公式；
//! 但回退字段本身就读 HC 板），并关闭全部装饰性新元素（`topbar_wash` / `glow` /
//! `l2_divider` 为 `None`、`hue_*_badge_bg` 为 `None`）。

use super::palette::{high_contrast, mix, Palette};
use eframe::egui::Color32;

/// 页面色相（每页一个主色相，全页 L1 卡头徽章共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageHue {
    /// 外观：紫。
    Appearance,
    /// 常规：蓝。
    Basic,
    /// 搜索：青。
    Search,
    /// 扩展：橙。
    Extensions,
    /// 成功 / 计算点缀：绿（沿用现行 `Palette::success`，不做徽章）。
    Success,
}

/// 启动面板类别 chip 的类别（5 组）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatKind {
    /// 应用（蓝）。
    App,
    /// 命令（青）。
    Command,
    /// 网页（紫）。
    Web,
    /// 文件（橙）。
    File,
    /// 计算（绿）。
    Calc,
}

/// 色相前景 / 徽章底（暗色值，方案 §5.1）。
const HUE_APPEARANCE_DARK: (u32, u32) = (0xb1_8c_f7, 0x4f_47_5e);
const HUE_BASIC_DARK: (u32, u32) = (0x47_9e_f5, 0x37_4b_5e);
const HUE_SEARCH_DARK: (u32, u32) = (0x4c_c9_d6, 0x39_54_57);
const HUE_EXTENSIONS_DARK: (u32, u32) = (0xf5_a9_3f, 0x5e_4d_36);
/// 亮色值（方案 §5.1；徽章底 = mix(card, hue_fg, 0.12) 的结果）。
const HUE_APPEARANCE_LIGHT: (u32, u32) = (0x7a_52_c4, 0xeb_e6_f4);
const HUE_BASIC_LIGHT: (u32, u32) = (0x0f_6c_bd, 0xde_e9_f3);
const HUE_SEARCH_LIGHT: (u32, u32) = (0x0e_78_87, 0xde_ea_ec);
const HUE_EXTENSIONS_LIGHT: (u32, u32) = (0xa8_5c_00, 0xf0_e7_dc);

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn alpha(color: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// 派生表面色板：`SurfacePalette::of(dark)` 一次算齐设置页 + 启动面板所需 token。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfacePalette {
    /// 当前是否高对比度（HC 下新装饰一律回退）。
    pub hc: bool,
    /// 选中底（画布 / 面板底上）：`mix(panel, accent, 0.36 / 0.16)`。
    pub wash_strong_on_panel: Color32,
    /// 选中底（卡片底上）：`mix(card, accent, 0.36 / 0.16)`。
    pub wash_strong_on_card: Color32,
    /// 悬停 / 氛围底（面板底上）：`mix(panel, accent, 0.10 / 0.06)`。
    pub wash_soft_on_panel: Color32,
    /// 顶栏渐变起色：`mix(panel, accent_stroke, 0.10 / 0.05)`（终点 = `panel`）。HC = `None`。
    pub topbar_wash: Option<Color32>,
    /// 聚焦光晕：`accent_stroke` α 18%（暗）/ 14%（亮）。HC = `None`。
    pub glow: Option<Color32>,
    /// 卡片静态描边：暗 `border` / 亮 `border_strong`。
    pub card_stroke: Color32,
    /// 卡片 hover 描边：`mix(card_stroke, accent_stroke, 0.45)`。
    pub card_stroke_hover: Color32,
    /// 未选控件底：暗 `#2b2b2b` / 亮 `#ededed`。
    pub ctl_fill: Color32,
    /// 未选控件描边：暗 `#5a5a5a` / 亮 `#d1d1d1`。
    pub ctl_stroke: Color32,
    /// 控件 hover 底（= 现行 `control_hover`）。
    pub ctl_hover: Color32,
    /// 左栏导航选中底（= `wash_strong_on_panel`）。
    pub nav_sel: Color32,
    /// 左栏导航 hover 底（= `wash_soft_on_panel`）。
    pub nav_hover: Color32,
    /// 列表选中行（= `wash_strong_on_panel`）。
    pub row_sel: Color32,
    /// 列表选中行（玻璃 / 材质档）：`accent_stroke` α18%（暗）/ `accent` α12%（亮）。
    pub row_sel_glass: Color32,
    /// 匹配高亮：暗 `#70b3fa` / 亮 `#0b5ea8`（全行态 ≥ 4.5）。
    pub row_sel_highlight: Color32,
    /// 禁用文本：暗 `#808080` / 亮 `#8f8f8f`。
    pub disabled_text: Color32,
    /// 辅助 / 元信息文本：暗 `#a3a3a3` / 亮 `#707070`。
    pub hint_text: Color32,
    /// L2 渐隐线基色（= `border`）；渐隐到透明由绘制层完成。HC = `None`。
    pub l2_divider: Option<Color32>,
    /// 外观页色相前景（紫）。
    pub hue_appearance_fg: Color32,
    /// 外观页徽章底；HC = `None`（不画底块）。
    pub hue_appearance_badge_bg: Option<Color32>,
    /// 常规页色相前景（蓝）。
    pub hue_basic_fg: Color32,
    /// 常规页徽章底；HC = `None`。
    pub hue_basic_badge_bg: Option<Color32>,
    /// 搜索页色相前景（青）。
    pub hue_search_fg: Color32,
    /// 搜索页徽章底；HC = `None`。
    pub hue_search_badge_bg: Option<Color32>,
    /// 扩展页色相前景（橙）。
    pub hue_extensions_fg: Color32,
    /// 扩展页徽章底；HC = `None`。
    pub hue_extensions_badge_bg: Option<Color32>,
    /// 成功 / 计算点缀前景（= 现行 `Palette::success`）。
    pub hue_success_fg: Color32,
    /// 类别 chip 底：应用（`mix(panel, 蓝, 0.16 / 0.10)`）。
    pub cat_chip_app: Color32,
    /// 类别 chip 底：命令（青）。
    pub cat_chip_cmd: Color32,
    /// 类别 chip 底：网页（紫）。
    pub cat_chip_web: Color32,
    /// 类别 chip 底：文件（橙）。
    pub cat_chip_file: Color32,
    /// 类别 chip 底：计算（绿）。
    pub cat_chip_calc: Color32,
    /// HC 下类别 chip 文字回退色（`text3`）。
    pub cat_chip_text_hc: Color32,
}

impl SurfacePalette {
    /// 构造入口：常规主题按方案 §3 / §5 / §8 公式推导；HC 下逐项回退现行取值。
    pub fn of(dark: bool) -> Self {
        if high_contrast().is_some() {
            return Self::high_contrast_of(dark);
        }
        let p = if dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        let hc = false;
        // §3 Brand Wash：面用 accent，线用 accent_stroke。
        let wash_strong_on_panel = mix(p.panel, p.accent, if dark { 0.36 } else { 0.16 });
        let wash_strong_on_card = mix(p.card, p.accent, if dark { 0.36 } else { 0.16 });
        let wash_soft_on_panel = mix(p.panel, p.accent, if dark { 0.10 } else { 0.06 });
        let topbar_wash = Some(mix(
            p.panel,
            p.accent_stroke,
            if dark { 0.10 } else { 0.05 },
        ));
        let glow = Some(alpha(p.accent_stroke, if dark { 0.18 } else { 0.14 }));
        // §8 设置页：卡描边沿用「现行卡描边」口径（暗 border / 亮 border_strong）。
        let card_stroke = if dark { p.border } else { p.border_strong };
        let card_stroke_hover = mix(card_stroke, p.accent_stroke, 0.45);
        // 未选控件底 / 描边：方案 §8 给定的中性档（不新增调色板真值）。
        let (ctl_fill, ctl_stroke) = if dark {
            (rgb(0x2b_2b_2b), rgb(0x5a_5a_5a))
        } else {
            (rgb(0xed_ed_ed), p.border_strong)
        };
        let ctl_hover = p.control_hover;
        // 选中行 wash（画布底）+ 玻璃档（未预乘 alpha 保留透光）。
        let row_sel = wash_strong_on_panel;
        let row_sel_glass = if dark {
            alpha(p.accent_stroke, 0.18)
        } else {
            alpha(p.accent, 0.12)
        };
        // 匹配高亮：避开「选中蓝底上蓝字对比跌破 4.5」。
        let row_sel_highlight = if dark {
            rgb(0x70_b3_fa)
        } else {
            rgb(0x0b_5e_a8)
        };
        let (disabled_text, hint_text) = if dark {
            (rgb(0x80_80_80), rgb(0xa3_a3_a3))
        } else {
            (rgb(0x8f_8f_8f), rgb(0x70_70_70))
        };
        let l2_divider = Some(p.border);
        // §5.1 栏目色相（徽章底 = mix(card, hue_fg, 0.22 / 0.12)）。
        let (ap_fg, ap_bg) = if dark {
            HUE_APPEARANCE_DARK
        } else {
            HUE_APPEARANCE_LIGHT
        };
        let (ba_fg, ba_bg) = if dark {
            HUE_BASIC_DARK
        } else {
            HUE_BASIC_LIGHT
        };
        let (se_fg, se_bg) = if dark {
            HUE_SEARCH_DARK
        } else {
            HUE_SEARCH_LIGHT
        };
        let (ex_fg, ex_bg) = if dark {
            HUE_EXTENSIONS_DARK
        } else {
            HUE_EXTENSIONS_LIGHT
        };
        let hue_appearance_fg = rgb(ap_fg);
        let hue_basic_fg = rgb(ba_fg);
        let hue_search_fg = rgb(se_fg);
        let hue_extensions_fg = rgb(ex_fg);
        let hue_success_fg = p.success;
        // 类别 chip 底 = mix(panel, 对应色相前景, 0.16 / 0.10)。
        let ratio = if dark { 0.16 } else { 0.10 };
        Self {
            hc,
            wash_strong_on_panel,
            wash_strong_on_card,
            wash_soft_on_panel,
            topbar_wash,
            glow,
            card_stroke,
            card_stroke_hover,
            ctl_fill,
            ctl_stroke,
            ctl_hover,
            nav_sel: wash_strong_on_panel,
            nav_hover: wash_soft_on_panel,
            row_sel,
            row_sel_glass,
            row_sel_highlight,
            disabled_text,
            hint_text,
            l2_divider,
            hue_appearance_fg,
            hue_appearance_badge_bg: Some(rgb(ap_bg)),
            hue_basic_fg,
            hue_basic_badge_bg: Some(rgb(ba_bg)),
            hue_search_fg,
            hue_search_badge_bg: Some(rgb(se_bg)),
            hue_extensions_fg,
            hue_extensions_badge_bg: Some(rgb(ex_bg)),
            hue_success_fg,
            cat_chip_app: mix(p.panel, hue_basic_fg, ratio),
            cat_chip_cmd: mix(p.panel, hue_search_fg, ratio),
            cat_chip_web: mix(p.panel, hue_appearance_fg, ratio),
            cat_chip_file: mix(p.panel, hue_extensions_fg, ratio),
            cat_chip_calc: mix(p.panel, hue_success_fg, ratio),
            cat_chip_text_hc: p.text3,
        }
    }

    /// HC 回退：颜色字段逐项取现行 [`Palette`] 等价物；装饰性新元素关闭。
    ///
    /// 注意 `Palette::of(dark)` 在 HC 下返回的是 HC 调色板，因此基准板
    /// （`Palette::dark/light`）只用于取与 HC 无关的值（如 `row_fills` 的判定输入）。
    fn high_contrast_of(dark: bool) -> Self {
        let base = if dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        let p = Palette::of(dark);
        // 现行 row_fills 玻璃分支值（云母加权档）：暗白 26α / 亮黑 26α。
        // 直接写常量而非调用 `row_fills`——后者内部会再调 `SurfacePalette::of`，
        // HC 下会回调本函数形成无限递归（栈溢出）。
        let row_sel_glass = if dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 26)
        };
        Self {
            hc: true,
            wash_strong_on_panel: p.row_selected,
            wash_strong_on_card: p.row_selected,
            wash_soft_on_panel: p.control_hover,
            topbar_wash: None,
            glow: None,
            card_stroke: p.border_strong,
            card_stroke_hover: p.border_strong,
            ctl_fill: p.input_fill,
            ctl_stroke: p.border_strong,
            ctl_hover: p.control_hover,
            nav_sel: p.row_selected,
            nav_hover: p.control_hover,
            row_sel: p.row_selected,
            row_sel_glass,
            row_sel_highlight: p.accent_stroke,
            disabled_text: p.text_disabled,
            hint_text: p.text4,
            l2_divider: None,
            hue_appearance_fg: p.text2,
            hue_appearance_badge_bg: None,
            hue_basic_fg: p.text2,
            hue_basic_badge_bg: None,
            hue_search_fg: p.text2,
            hue_search_badge_bg: None,
            hue_extensions_fg: p.text2,
            hue_extensions_badge_bg: None,
            hue_success_fg: base.success,
            cat_chip_app: p.chip_bg,
            cat_chip_cmd: p.chip_bg,
            cat_chip_web: p.chip_bg,
            cat_chip_file: p.chip_bg,
            cat_chip_calc: p.chip_bg,
            cat_chip_text_hc: p.text3,
        }
    }

    /// 色相前景（HC 下统一 `text2`）。
    pub fn hue_fg(&self, hue: PageHue) -> Color32 {
        match hue {
            PageHue::Appearance => self.hue_appearance_fg,
            PageHue::Basic => self.hue_basic_fg,
            PageHue::Search => self.hue_search_fg,
            PageHue::Extensions => self.hue_extensions_fg,
            PageHue::Success => self.hue_success_fg,
        }
    }

    /// 色相徽章底；HC 下 `None`（不画底块，仅纯 glyph）。
    pub fn hue_badge_bg(&self, hue: PageHue) -> Option<Color32> {
        match hue {
            PageHue::Appearance => self.hue_appearance_badge_bg,
            PageHue::Basic => self.hue_basic_badge_bg,
            PageHue::Search => self.hue_search_badge_bg,
            PageHue::Extensions => self.hue_extensions_badge_bg,
            PageHue::Success => None,
        }
    }

    /// 类别 chip 前景（HC 下回退 `text3`）。
    pub fn cat_fg(&self, kind: CatKind) -> Color32 {
        if self.hc {
            return self.cat_chip_text_hc;
        }
        match kind {
            CatKind::App => self.hue_basic_fg,
            CatKind::Command => self.hue_search_fg,
            CatKind::Web => self.hue_appearance_fg,
            CatKind::File => self.hue_extensions_fg,
            CatKind::Calc => self.hue_success_fg,
        }
    }

    /// 类别 chip 底（HC 下回退 `chip_bg`）。
    pub fn cat_bg(&self, kind: CatKind) -> Color32 {
        match kind {
            CatKind::App => self.cat_chip_app,
            CatKind::Command => self.cat_chip_cmd,
            CatKind::Web => self.cat_chip_web,
            CatKind::File => self.cat_chip_file,
            CatKind::Calc => self.cat_chip_calc,
        }
    }
}

#[cfg(test)]
mod tests;
