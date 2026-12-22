//! 批次 C（refactor-structure-2026-10-21.md §4.3）：亮/暗语义色板与阴影 / 遮罩。
//! 自 `theme.rs` 原块（132–329 行）逐字节搬入、零逻辑改动；
//! 外部路径经 `theme.rs` 的 `pub use` 桥保持不变。

use std::sync::{OnceLock, RwLock};

use eframe::egui::{self, Color32};

use super::visuals::{glass, rgb};

/// A-06：Windows 高对比度方案的系统色（HC 主题的**唯一**配色来源）。
///
/// 只取中性面/文本/边框 + 系统高亮色；语义色（success/danger）沿用基准
/// 亮暗色板（两者在对应底上均 ≥4.5:1），避免 HC 下丢失「危险」语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HcColors {
    /// `COLOR_WINDOW`：面板/卡片/输入框底
    pub window: Color32,
    /// `COLOR_WINDOWTEXT`：主/次/三级文本与描边
    pub window_text: Color32,
    /// `COLOR_HIGHLIGHT`：选中/强调（indicator、focus、compound）
    pub highlight: Color32,
    /// `COLOR_HIGHLIGHTTEXT`：强调底上的文字/图形
    pub highlight_text: Color32,
    /// `COLOR_BTNFACE`：hover / 选中行 / chip 等次级面
    pub button_face: Color32,
    /// `COLOR_GRAYTEXT`：禁用文本
    pub gray_text: Color32,
}

impl HcColors {
    /// 窗口底为浅色 → 语义色取亮色基准（反之取暗色基准）。
    pub fn is_light(self) -> bool {
        relative_luminance(self.window) > 0.5
    }
}

/// WCAG 相对亮度（sRGB → 线性）。
fn relative_luminance(c: Color32) -> f32 {
    fn channel(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// WCAG 对比度（1..21）。A-06 验收：正文 ≥4.5、描边/图形 ≥3。
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// 进程级 HC 覆盖（`None` = 常规主题）。A-06 起支持运行期热刷新，
/// 故用可写槽位而非 set-once；读取方每帧一次、写方仅状态变化时。
static HIGH_CONTRAST: OnceLock<RwLock<Option<HcColors>>> = OnceLock::new();

fn hc_slot() -> &'static RwLock<Option<HcColors>> {
    HIGH_CONTRAST.get_or_init(|| RwLock::new(None))
}

/// 写入 / 清除 HC 方案（启动检测与运行期轮询共用；可重复调用）。
pub fn set_high_contrast(hc: Option<HcColors>) {
    if let Ok(mut slot) = hc_slot().write() {
        *slot = hc;
    }
}

#[cfg(test)]
thread_local! {
    /// 线程本地 HC 覆盖（A-06 金图夹具专用）。进程级槽位是全局态，
    /// `cargo test` 并行时其他测试会读到本测试设置的 HC 方案；金图在
    /// 固定线程内渲染，故覆盖只作用于当前线程。
    static TEST_HC: std::cell::Cell<Option<Option<HcColors>>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn test_hc_override() -> Option<Option<HcColors>> {
    TEST_HC.with(std::cell::Cell::get)
}

/// A-06：在测试线程内临时覆盖 HC 方案，离开作用域自动还原。
#[cfg(test)]
pub(crate) fn with_test_high_contrast<R>(hc: Option<HcColors>, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Option<HcColors>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_HC.with(|cell| cell.set(self.0));
        }
    }
    let prev = TEST_HC.with(|cell| {
        let prev = cell.get();
        cell.set(Some(hc));
        prev
    });
    let _restore = Restore(prev);
    f()
}

/// 当前 HC 方案（`None` = 常规亮/暗主题）。测试线程的覆盖优先于进程级槽位。
pub fn high_contrast() -> Option<HcColors> {
    #[cfg(test)]
    if let Some(hc) = test_hc_override() {
        return hc;
    }
    hc_slot().read().ok().and_then(|slot| *slot)
}

/// 亮/暗语义色板（05 表 Fluent 2 alias token；数值逐一有 parity 单测守卫）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// 面板背景（05 `colorNeutralBackground1`）
    pub panel: Color32,
    /// 下沉层：页脚背景（05 `colorNeutralBackground2`；暗色比面板更暗）
    pub panel_2: Color32,
    /// 面板外框 1px 描边（`DWMWA_BORDER_COLOR`，材质态「中性」档，2026-12-22）：
    /// 亮 `#d1d1d1`（= 亮色 `border_strong`）；暗 `#333333`——比控件描边
    /// `border_strong`（暗 `#666666`）低一档亮度。暗色面板底约 `#222528`，
    /// `#666666` 在近黑底上仍被真机看成「一圈白框」；外框改取 Fluent 暗色
    /// 轻描边同类的深灰，只留极淡轮廓分隔，不再发白。
    pub window_border: Color32,
    /// 强边框：面板/按钮描边（05 `colorNeutralStroke1`）
    pub border_strong: Color32,
    /// 弱边框：页脚顶边、键帽/卡片/Toast 描边（05 `colorNeutralStroke2`）
    pub border: Color32,
    /// 主文本（05 `colorNeutralForeground1`）
    pub text: Color32,
    /// 次级文本：图标/Tag 文本/页脚动作（05 `colorNeutralForeground2`）
    pub text2: Color32,
    /// 三级文本：描述/分组标题/类型标签/placeholder（05 `colorNeutralForeground3`）
    pub text3: Color32,
    /// 四级文本：stub 状态点等更弱文本（05 `colorNeutralForeground4`）
    pub text4: Color32,
    /// 禁用态文本：设置页占位项（05 `colorNeutralForegroundDisabled`）
    pub text_disabled: Color32,
    /// 可辨识描边（Fluent `colorNeutralStrokeAccessible`）：开关/复选框/单选的
    /// 未选描边、滑杆未选轨（C-04；对卡片 ≥3:1）
    pub stroke_accessible: Color32,
    /// 卡片表面：设置卡片/Toast/按钮底（05 `colorNeutralCardBackground`；
    /// 暗 grey[20] #333333 / 亮 grey[98] #fafafa，Fluent 2 卡面比画布
    /// 亮一档（暗）或灰一档（亮）以与 `--panel` 区分）
    pub card: Color32,
    /// 卡片 hover（05 `colorNeutralCardBackgroundHover`：卡面同族内偏移一档、
    /// 方向同 hover 语义——暗比卡面更亮 grey[24]、亮比卡面更灰 grey[96]，
    /// 非纯白/纯黑跳变；当前为预留 token，绘制层按需引用）
    pub card_hover: Color32,
    /// 强调色：选中指示条/聚焦下划线/主按钮（05 `colorBrandBackground`）
    pub accent: Color32,
    /// 强调色 hover：功能态开关开启态悬停底（B7，v4 设计稿 CSS `--accent-hover`；
    /// 暗 brand[80] #2886de / 亮 brand[70] #115ea3——与 colorBrandBackgroundHover
    /// 同阶，亮暗取值互换同 v4.13 口径）
    pub accent_hover: Color32,
    /// 小控件悬停底（B7 真机修订 2026-09-12）：齿轮/返回键/导航项/设置行等
    /// 小面积控件的 hover 填充。亮色主题 row_hover(#f5f5f5) 与面板/卡片底
    /// 同灰阶不可辨（真机反馈"没有悬浮效果"的根因），取 grey[94] #f0f0f0
    /// ——介于 bg1Hover(#f5f5f5) 与 bg1Selected(#ebebeb) 之间，与选中态可区分；
    /// 暗色沿用 row_hover #3d3d3d（对 #292929 明显）。
    pub control_hover: Color32,
    /// 小面积强调色（B2，v5.2 方案）：3px 选中指示条 / 2px 聚焦下划线 /
    /// Spinner 弧 / 导航指示条 / radio-card 选中边框等**线状小元素**专用。
    /// Fluent colorBrandStroke1 语义：暗 = brand[100] #479ef5（对 #292929
    /// 对比度 5.2:1；brand[70] 仅 2.2:1 几乎不可辨）、亮 = brand[80] #0f6cbd
    /// （= 原值不变）。大面积 accent 底色（主按钮等）仍用 [`Self::accent`]。
    pub accent_stroke: Color32,
    /// Compound 品牌底（Fluent `colorCompoundBrandBackground`）：开关开启、
    /// 复选框选中、滑杆拇指/已选轨（S-03/S-14）
    pub accent_compound: Color32,
    /// 焦点环外层 2px（Fluent `colorStrokeFocus1`；暗白/亮黑）
    pub focus1: Color32,
    /// 焦点环内层 1px（Fluent `colorStrokeFocus2`；暗黑/亮白）
    pub focus2: Color32,
    /// 成功语义色（05 `colorStatusSuccessForeground1`；暗色待核，暂用派生值）
    pub success: Color32,
    /// 危险语义色（05 `colorStatusDangerForeground1`；暗色待核，暂用派生值）
    pub danger: Color32,
    /// 危险文本（Fluent `colorStatusDangerForeground3`）：错误/失败/占用提示，
    /// 保证暗色卡面 ≥4.5:1（C-11）
    pub danger_text: Color32,
    /// 危险主按钮填充（Fluent `colorStatusDangerBackground3`；C-05）
    pub danger_bg: Color32,
    /// 危险主按钮 hover（Fluent `colorStatusDangerBackground3Hover`）
    pub danger_bg_hover: Color32,
    /// 危险主按钮 pressed（Fluent `colorStatusDangerBackground3Pressed`）
    pub danger_bg_pressed: Color32,
    /// 行 hover 填充（05 `colorNeutralBackground1Hover`；v4 改实色）
    pub row_hover: Color32,
    /// 行 hover 玻璃填充：`row_hover` alpha=80，专供结果列表（亚克力下通透）。
    /// 其他用 `row_hover` 的场景（卡片 hover/设置项/icon 按钮/确认按钮/菜单）维持实色不变。
    pub row_hover_glass: Color32,
    /// 行按下填充（05 `colorNeutralBackground1Pressed`）
    pub row_pressed: Color32,
    /// 选中行填充（05 `colorNeutralBackground1Selected`；v4 改实色）
    pub row_selected: Color32,
    /// 搜索框填充（05 `colorNeutralBackground3`；filled-darker 外观）
    pub input_fill: Color32,
    /// 骨架 shimmer 亮端（Fluent `colorNeutralStencil1`；C-02）
    pub stencil1: Color32,
    /// 骨架 shimmer 暗端（Fluent `colorNeutralStencil2`；C-02）
    pub stencil2: Color32,
    /// Tag/键帽底（暗 = cardBackground，亮 = bg3；05 `--chip-bg`）
    pub chip_bg: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            panel: rgb(0x29_29_29),
            panel_2: rgb(0x1f_1f_1f),
            window_border: rgb(0x33_33_33),
            border_strong: rgb(0x66_66_66),
            border: rgb(0x52_52_52),
            text: rgb(0xff_ff_ff),
            text2: rgb(0xd6_d6_d6),
            text3: rgb(0xad_ad_ad),
            text4: rgb(0x99_99_99),
            text_disabled: rgb(0x5c_5c_5c),
            stroke_accessible: rgb(0xad_ad_ad), // colorNeutralStrokeAccessible（暗）
            card: rgb(0x33_33_33),
            card_hover: rgb(0x3d_3d_3d),
            accent: rgb(0x11_5e_a3), // brand[70] · colorBrandBackground（暗；#479ef5=brand[100] 属 Foreground/Compound 系）
            accent_hover: rgb(0x28_86_de), // brand[80] · colorBrandBackgroundHover（暗，v4 CSS --accent-hover）
            accent_stroke: rgb(0x47_9e_f5), // brand[100] · colorBrandStroke1（暗，2026-09 按 @fluentui/tokens 口径）
            accent_compound: rgb(0x28_99_f5), // brand[100] · colorCompoundBrandBackground（暗）
            focus1: rgb(0xff_ff_ff),        // colorStrokeFocus1（暗：白）
            focus2: rgb(0x00_00_00),        // colorStrokeFocus2（暗：黑）
            control_hover: rgb(0x3d_3d_3d), // = row_hover（暗色对 #292929 足够可辨）
            success: rgb(0x54_b0_54), // green[tint30] · colorStatusSuccessForeground1（暗，2026-09 按 @fluentui/tokens 核实）
            danger: rgb(0xdc_62_6d),  // cranberry[tint30] · colorStatusDangerForeground1（暗）
            danger_text: rgb(0xff_99_a4), // cranberry[tint60] · colorStatusDangerForeground3（暗）
            danger_bg: rgb(0xc5_0f_1f), // colorStatusDangerBackground3
            danger_bg_hover: rgb(0xb1_0e_1c), // colorStatusDangerBackground3Hover
            danger_bg_pressed: rgb(0x96_0b_12), // colorStatusDangerBackground3Pressed
            row_hover: rgb(0x3d_3d_3d),
            row_hover_glass: glass(0x3d_3d_3d, 80), // 玻璃：等色 alpha=80
            row_pressed: rgb(0x1f_1f_1f),
            row_selected: rgb(0x38_38_38),
            input_fill: rgb(0x14_14_14),
            stencil1: rgb(0x57_57_57), // colorNeutralStencil1（暗，比画布亮）
            stencil2: rgb(0x33_33_33), // colorNeutralStencil2（暗）
            chip_bg: rgb(0x33_33_33),
        }
    }

    pub fn light() -> Self {
        Self {
            panel: rgb(0xff_ff_ff),
            panel_2: rgb(0xfa_fa_fa),
            window_border: rgb(0xd1_d1_d1),
            border_strong: rgb(0xd1_d1_d1),
            border: rgb(0xe0_e0_e0),
            text: rgb(0x24_24_24),
            text2: rgb(0x42_42_42),
            text3: rgb(0x61_61_61),
            text4: rgb(0x70_70_70),
            text_disabled: rgb(0xbd_bd_bd),
            stroke_accessible: rgb(0x61_61_61), // colorNeutralStrokeAccessible（亮）
            card: rgb(0xfa_fa_fa),
            card_hover: rgb(0xf5_f5_f5), // 亮卡面 grey[98] → hover grey[96]（Fluent 卡面 hover 同族偏移）
            accent: rgb(0x0f_6c_bd),
            accent_hover: rgb(0x11_5e_a3), // brand[70] · colorBrandBackgroundHover（亮，v4 CSS --accent-hover）
            accent_stroke: rgb(0x0f_6c_bd), // brand[80] · colorBrandStroke1（亮 = 原 --accent 值不变）
            accent_compound: rgb(0x00_78_d4), // brand[80] · colorCompoundBrandBackground（亮）
            focus1: rgb(0x00_00_00),        // colorStrokeFocus1（亮：黑）
            focus2: rgb(0xff_ff_ff),        // colorStrokeFocus2（亮：白）
            control_hover: rgb(0xf0_f0_f0), // grey[94]（亮：介于 bg1Hover #f5f5f5 与 bg1Selected #ebebeb 之间）
            success: rgb(0x0e_70_0e), // green[shade10] · colorStatusSuccessForeground1（亮；#107c10 实为 primary）
            danger: rgb(0xb1_0e_1c), // cranberry[shade10] · colorStatusDangerForeground1（亮；#c50f1f 实为 primary）
            danger_text: rgb(0xc5_0f_1f), // colorStatusDangerForeground3（亮）
            danger_bg: rgb(0xc5_0f_1f), // colorStatusDangerBackground3
            danger_bg_hover: rgb(0xb1_0e_1c), // colorStatusDangerBackground3Hover
            danger_bg_pressed: rgb(0x96_0b_12), // colorStatusDangerBackground3Pressed
            row_hover: rgb(0xf5_f5_f5),
            row_hover_glass: glass(0xf5_f5_f5, 80), // 玻璃：等色 alpha=80
            row_pressed: rgb(0xe0_e0_e0),
            row_selected: rgb(0xeb_eb_eb),
            input_fill: rgb(0xf5_f5_f5),
            stencil1: rgb(0xe6_e6_e6), // colorNeutralStencil1（亮）
            stencil2: rgb(0xfa_fa_fa), // colorNeutralStencil2（亮）
            chip_bg: rgb(0xf5_f5_f5),
        }
    }

    /// 按当前主题取色板（egui `Visuals::dark_mode` 为唯一真源）。
    /// A-06：系统高对比度开启时忽略亮/暗，统一走 [`Self::high_contrast`]。
    pub fn of(dark_mode: bool) -> Self {
        if let Some(hc) = high_contrast() {
            return Self::high_contrast(hc);
        }
        if dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }

    /// A-06：由系统 HC 色构造色板。
    ///
    /// 映射原则：
    /// - 所有中性面 = `window`（面板/卡片/输入框同底，靠 `window_text` 描边分层）；
    /// - 全部文本层级 = `window_text`（HC 不保留次级灰阶），禁用态用 `gray_text`；
    /// - 强调/指示/焦点外环 = `highlight`，焦点内环 = `window_text`；
    /// - hover/选中行/chip = `button_face`（选中仍以左侧 `highlight` 指示条区分）；
    /// - success/danger 语义色继承基准板（`is_light` 选亮/暗），保证红绿仍可辨。
    pub fn high_contrast(hc: HcColors) -> Self {
        let mut p = if hc.is_light() {
            Self::light()
        } else {
            Self::dark()
        };
        p.panel = hc.window;
        p.panel_2 = hc.window;
        p.card = hc.window;
        p.card_hover = hc.button_face;
        p.input_fill = hc.window;
        p.text = hc.window_text;
        p.text2 = hc.window_text;
        p.text3 = hc.window_text;
        p.text4 = hc.window_text;
        p.text_disabled = hc.gray_text;
        p.border = hc.window_text;
        p.border_strong = hc.window_text;
        p.window_border = hc.window_text;
        p.stroke_accessible = hc.window_text;
        p.accent = hc.highlight;
        p.accent_hover = hc.highlight;
        p.accent_stroke = hc.highlight;
        p.accent_compound = hc.highlight;
        p.focus1 = hc.highlight;
        p.focus2 = hc.window_text;
        p.control_hover = hc.button_face;
        p.row_hover = hc.button_face;
        p.row_hover_glass = hc.button_face;
        p.row_pressed = hc.button_face;
        p.row_selected = hc.button_face;
        p.stencil1 = hc.button_face;
        p.stencil2 = hc.window;
        p.chip_bg = hc.button_face;
        p
    }

    /// 强调底上的前景色（常规 = 白；HC = `highlight_text`）。
    pub fn on_accent(&self) -> Color32 {
        high_contrast()
            .map(|hc| hc.highlight_text)
            .unwrap_or(Color32::WHITE)
    }
}

/// Toast 阴影（F-02：Toast 归 shadow8 档，D10 旧档位已按组件语义重新落档）。
/// Fluent：key 层不透明度暗 28% / 亮 14%，offset (0,4) blur 8。
pub fn toast_shadow(dark: bool) -> eframe::egui::Shadow {
    let a: f32 = if dark { 0.28 } else { 0.14 };
    eframe::egui::Shadow {
        offset: [0, 4],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha((a * 255.0).round() as u8),
    }
}

/// 对话框阴影（05 `--shadow` = shadow64，D10：面板/对话框级）。
/// Fluent：dark `0 32px 64px rgba(0,0,0,.28)` / light `0 32px 64px rgba(0,0,0,.24)`；
/// ambient 层（0 0 2px）由面板 1px 描边替代（Windows 约定，egui Shadow 单层）。
pub fn dialog_shadow(dark: bool) -> eframe::egui::Shadow {
    let a: f32 = if dark { 0.28 } else { 0.24 };
    eframe::egui::Shadow {
        offset: [0, 32],
        blur: 64,
        spread: 0,
        color: Color32::from_black_alpha((a * 255.0).round() as u8),
    }
}

// ── 右键菜单（设计稿 10B，v4.4）────────────────────────────────────────
/// 容器 min-width（10B.1：200px）。
pub const CTX_MENU_MIN_W: f32 = 138.0;
/// 菜单最大宽（G-05：超宽时截断标签，不无限撑开）。
pub const CTX_MENU_MAX_W: f32 = 300.0;
/// 菜单项高（10B.1：32px）。
pub const CTX_ITEM_H: f32 = 32.0;
/// 菜单容器内边距（10B.1：padding 4px）。
pub const CTX_MENU_PAD: f32 = 4.0;
/// 菜单项水平内边距（10B.1：padding 0 10px）。
pub const CTX_ITEM_PAD_X: f32 = 6.0;
/// 菜单项内部间距（图标↔名称↔快捷键，CSS `.ctx-item` gap 10px）。
pub const CTX_ITEM_GAP: f32 = 4.0;
/// 菜单项图标尺寸（I-01：glyph 16 → 20，与导航/卡头同档）。
pub const CTX_ICON: f32 = 20.0;
/// 分隔线总占高（1px 线 + 上下各 4px margin）。
pub const CTX_SEP_H: f32 = 9.0;
/// 分隔线水平内缩（10B.1：左右内缩 8px）。
pub const CTX_SEP_INSET: f32 = 8.0;
/// 面板内夹紧边距（D20：菜单绝不溢出面板，越界先翻转后夹紧）。
pub const CTX_MENU_MARGIN: f32 = 8.0;
/// 指针锚点偏移（D20：右键点即菜单左上角偏移 2,2）。
pub const CTX_ANCHOR_OFFSET: f32 = 2.0;

/// 颜色线性插值（F-08 状态过渡：hover/选中/开关填充按 t 在两 token 间插值）。
/// t 截断到 0..1；输入均为不透明色时输出保持不透明。
pub fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    // egui 的 `Color32` 分量是**预乘**的：直接按分量插值等价于标准 over 合成插值
    // （透明 → 实色即「该色 × t 不透明度」）。若走 `from_rgba_unmultiplied`
    // 再反解，半程会二次衰减（透明→不透明过渡偏暗）。
    egui::Color32::from_rgba_premultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// 右键菜单阴影（F-01：菜单归 shadow16 档——与下拉 popup / 右键菜单的
/// 浮层层级一致；原 shadow8 档已交换给 Toast）。官方 elevation 高层 ramp：
/// 暗 28% / 亮 14%，offset (0,8) blur 16。
pub fn menu_shadow(dark: bool) -> eframe::egui::Shadow {
    let a: f32 = if dark { 0.28 } else { 0.14 };
    eframe::egui::Shadow {
        offset: [0, 8],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha((a * 255.0).round() as u8),
    }
}

/// Dialog 遮罩（§10.1 `colorBackgroundOverlay`）：
/// 暗 blackAlpha[50]、亮 blackAlpha[40]。
pub fn overlay(dark: bool) -> Color32 {
    Color32::from_black_alpha(if dark { 128 } else { 102 })
}

#[cfg(test)]
mod tests {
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
}
