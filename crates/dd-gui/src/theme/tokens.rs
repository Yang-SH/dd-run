//! 批次 C（refactor-structure-2026-10-21.md §4.3）：几何 / 排印 / 页脚键帽 / 设置按钮 token 与 `ListMetrics`。
//! 自 `theme.rs` 原块（16–130 行）逐字节搬入、零逻辑改动；
//! 外部路径经 `theme.rs` 的 `pub use` 桥保持不变。
use std::sync::atomic::{AtomicBool, Ordering};

/// 面板逻辑尺寸外的行/搜索栏几何常量（与设计稿 v4 00.1/05 note 对齐：
/// D8 全 Fluent 控件高——搜索栏 40 / 行 40 / 页脚 32）。
pub const ROW_H: f32 = 40.0; // 行高（D8；44→40，一屏 9 行）
pub const ROW_RADIUS: u8 = 4; // 行圆角（G-04：6 → 4，与 Fluent card/menu 行同档）
pub const ACCENT_BAR_W: f32 = 3.0; // 选中左侧指示条宽（CSS 3px）
pub const SEARCHBAR_H: f32 = 40.0; // 搜索栏高（Fluent Input large = 40，D17 filled-darker）
pub const SEARCHBAR_RADIUS: u8 = 4; // 搜索框圆角（radius-m，filled-darker 无边框）

// ── F1 列表排印 token（icons-typography-plan.md F2/F1；初值 = 091c765
// 现状硬编码值，纯收拢零观感变化；F2 密度档经 ListMetrics 引用）──────────
/// 列表行名字号（B1 semibold 族，设计稿 `.name` 14）。
pub const LIST_TITLE_PT: f32 = 14.0;
/// 列表类型标签字号（caption1 12，设计稿 05.1）。
pub const LIST_CAT_PT: f32 = 12.0;
/// 图标列与标题间距（CSS `.row` gap 12px）。
pub const LIST_ICON_GAP: f32 = 12.0;
/// 列表图标格边长（设计稿 v2 20 → 真机反馈 2026-09-12 放大到 24）。
pub const LIST_ICON_CELL: f32 = 24.0;
/// glyph 图标字号（随图标格 24 的 20/24 比例）。
pub const LIST_GLYPH_PT: f32 = 20.0;

// ── F2 列表密度（icons-typography-plan.md，参考 DeskBox「图标/文字大小
// 可调」）────────────────────────────────────────────────────────────────
/// 列表密度档 → 行几何/排印指标。一档联动五值（不拆孤立设置项）；
/// **标准档硬性等于上方各常量**（parity 单测守卫），紧凑/宽松档按 ±1 字号、
/// ±4px 行高的同节奏派生。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListMetrics {
    /// 行高（标准档 = [`ROW_H`]）。
    pub row_h: f32,
    /// 行名字号（标准档 = [`LIST_TITLE_PT`]）。
    pub title_pt: f32,
    /// 类型标签字号（标准档 = [`LIST_CAT_PT`]）。
    pub cat_pt: f32,
    /// 图标格边长（标准档 = [`LIST_ICON_CELL`]）。
    pub icon_cell: f32,
    /// glyph 图标字号（标准档 = [`LIST_GLYPH_PT`]）。
    pub glyph_pt: f32,
}

impl ListMetrics {
    pub const fn of(density: crate::settings::ListDensity) -> Self {
        use crate::settings::ListDensity;
        match density {
            ListDensity::Compact => Self {
                row_h: 36.0,
                title_pt: 13.0,
                cat_pt: 11.0,
                icon_cell: 20.0,
                glyph_pt: 16.0,
            },
            ListDensity::Standard => Self {
                row_h: ROW_H,
                title_pt: LIST_TITLE_PT,
                cat_pt: LIST_CAT_PT,
                icon_cell: LIST_ICON_CELL,
                glyph_pt: LIST_GLYPH_PT,
            },
            ListDensity::Relaxed => Self {
                row_h: 44.0,
                title_pt: 15.0,
                cat_pt: 13.0,
                icon_cell: 28.0,
                glyph_pt: 24.0,
            },
        }
    }
}

// ── 页脚（`.panel-footer` / `.keys` / `.dot`）几何 ─────────────────────────
// v4：padding 8px 16px、字号 caption1 12/16、键帽 mini 10/14（页脚总高 32px）。
pub const FOOTER_PAD_X: f32 = 16.0; // `.panel-footer` padding: 8px 16px
pub const FOOTER_PAD_Y: f32 = 8.0;
pub const FOOTER_FONT: f32 = 12.0; // caption1（05.1 base200）
pub const FOOTER_GAP: f32 = 16.0; // `.panel-footer` gap（v4.10 D35：12→16，对齐截图组距）
pub const KEYCAP_FONT: f32 = 12.0; // v4.10 D35：proportional 12（原 mono mini 10）
pub const KEYCAP_H: f32 = 20.0; // 键帽盒高（12/18 文本行 + 上下描边 → 页脚 8+20+8=36）
pub const KEYCAP_PAD_X: f32 = 5.0; // G-12/S-13：8 → 5（Tag extra-small 口径）
pub const KEYCAP_GAP: f32 = 4.0; // 同组键帽之间的间隙（v4.10 D35：2→4）
/// 键帽圆角（G-12/S-13：5 → 4，radius-m）。
pub const KEYCAP_RADIUS: u8 = 4;
/// 说明文本与键帽间距（v4.10 D35：4→6；组内顺序 = 说明在前、键帽在后）。
pub const KEYCAP_DESC_GAP: f32 = 6.0;
pub const DOT_SIZE: f32 = 6.0; // `.dot` 6×6
pub const DOT_GAP: f32 = 5.0; // `.dot` margin-right 5px

// ── B1 语义字重：恢复真实 600（2026-12-05 用户决策，覆盖 2026-09-13
// 「不用加粗字体」；正文/描述仍 400）────────────────────────────────────
/// 语义字重族名（platform.rs 将其绑定到 `seguisb` / `msyhbd` 等 bold 文件）。
pub const SEMIBOLD_FAMILY: &str = "semibold";

/// 小字号语义族名：拉丁仍用真 600（`seguisb`），**CJK 回到 regular**。
///
/// 2026-12-06 真机反馈「设置页加粗字体看不清」的修法：Windows 没有雅黑 Semibold，
/// CJK 的「600」只能落到 `msyhbd`（**Bold 700**）；700 在小字号、1x 灰度抗锯齿
/// 下笔画粘连（「质」「框」的内框会被填死）。故按字号分族：低于
/// [`SEMIBOLD_CJK_MIN_PT`] 走本族（中文 regular、拉丁 600），达到阈值才用
/// [`SEMIBOLD_FAMILY`]（CJK bold）。
///
/// **2026-12-13 阈值 16 → 21**：设置页标题「设置」（subtitle1 20px）用 700 时
/// 「置」的多横并笔（内横间隙被灰度抗锯齿填实），用户复报「还是有点看不清楚」，
/// 改由本族渲染（CJK regular、笔画 1px）。
///
/// 影响面就是「低于 21px 的全部 CJK 加粗」：20px 档两处（设置页标题、确认框标题）
/// 回落到本族；16px 档（空态标题 16/600）也一并回落——v1.24 曾假设「16px 以上 700
/// 仍清晰」，20px 的复报推翻了它，且阈值是单调的（`< T` 即 regular），要救 20px 就
/// 不可能同时把 16px 留在 bold。CJK 的 bold 自此只留给 title2（24px）以上。
pub const SEMIBOLD_TEXT_FAMILY: &str = "semibold-text";

/// 语义加粗转 regular 的字号上限（不含）：低于此值 CJK 不加粗。
///
/// 取 21 = subtitle1（20px）之上、title2（24px）之下：只切割真实存在的 ramp
/// 档位，不用 21–23 这类不存在的字号制造歧义。
pub const SEMIBOLD_CJK_MIN_PT: f32 = 21.0;

/// 真实 600 字体是否已就绪（后台字体热替换成功后置 true）。
///
/// O5-a 之后 `FontDefinitions::default()` 可能为空，`setup_cjk_fonts` 同步段
/// 注册的 semibold 别名也可能为空集；首帧/加载失败必须回落 proportional，
/// 否则引用空命名族会渲染异常。
static SEMIBOLD_READY: AtomicBool = AtomicBool::new(false);

/// A-07/F-08：本帧是否允许界面动效（设置开关 ∧ 系统「减少动画」）。
/// 由 `PaletteApp::update` 每帧写入，绘制层经 [`ui_animations_enabled`] 读取，
/// 避免把 animations 参数穿透到每个自绘控件。
static UI_ANIMATIONS: AtomicBool = AtomicBool::new(true);

/// 设置本帧动画开关（`update` 开头调用）。
pub(crate) fn set_ui_animations(on: bool) {
    UI_ANIMATIONS.store(on, Ordering::Relaxed);
}

/// 本帧是否播放界面动效。
pub fn ui_animations_enabled() -> bool {
    UI_ANIMATIONS.load(Ordering::Relaxed)
}

/// 后台字体栈安装成功后调用（`platform::fonts` 热替换完成点）。
pub(crate) fn mark_semibold_ready() {
    SEMIBOLD_READY.store(true, Ordering::Release);
}

/// 标题字重 `FontId`：分组标题 / 行名 / 空态标题 / 设置卡头等。
/// 字体未就绪时回落 regular（首帧安全）；就绪后使用真实 600 族。
///
/// **按字号分族**：低于 [`SEMIBOLD_CJK_MIN_PT`]（21px）走 [`SEMIBOLD_TEXT_FAMILY`]
/// ——拉丁仍 600，CJK 回落 regular（Windows 无雅黑 Semibold，700 在小字号会糊）；
/// 达到阈值才用 [`SEMIBOLD_FAMILY`]（CJK = YaHei UI Bold）。
pub fn semibold(size: f32) -> eframe::egui::FontId {
    if SEMIBOLD_READY.load(Ordering::Acquire) {
        eframe::egui::FontId::new(
            size,
            eframe::egui::FontFamily::Name(semibold_family_for(size).into()),
        )
    } else {
        eframe::egui::FontId::proportional(size)
    }
}

/// 语义字重该用哪个族：低于阈值 → 小字号族（中文 regular），否则 CJK bold 族。
/// 纯函数，便于单测钉住阈值而不触碰全局 ready 标志。
pub fn semibold_family_for(size: f32) -> &'static str {
    if size < SEMIBOLD_CJK_MIN_PT {
        SEMIBOLD_TEXT_FAMILY
    } else {
        SEMIBOLD_FAMILY
    }
}

/// Fluent 2 行高 ramp（T-08）：10/14、12/16、14/20、16/22、20/28、24/32、
/// 28/36、32/40；非 ramp 字号按四舍五入就近落到档位（18→28、22→32、
/// 26→36、>28→40）。
pub fn line_height_for(size: f32) -> f32 {
    match size.round() as u32 {
        0..=10 => 14.0,
        11..=12 => 16.0,
        13..=14 => 20.0,
        15..=16 => 22.0,
        17..=20 => 28.0,
        21..=24 => 32.0,
        25..=28 => 36.0,
        _ => 40.0,
    }
}

/// 是否含 CJK（汉字 + 全角标点）：字距仅对 CJK 生效，拉丁标题保持 0 tracking。
pub fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0x3000..=0x303F | 0x4E00..=0x9FFF))
}

/// 标题类 CJK 字距（0.05em，T4）：仅对含 CJK 的标题类文字生效（[`semibold_title`]
/// 与设置页标题 LayoutJob 两处同源）；列表行名不加字距（保持列表紧凑）。
pub fn title_tracking(size: f32) -> f32 {
    size * 0.05
}

/// 标题富文本：[`semibold`] + Fluent 行高；仅 CJK 额外加 0.05em 字距
/// （T-10：拉丁标题不加 tracking）。painter 直绘不走此函数（painter.text
/// 不支持字距，见 settings_view 页标题的 LayoutJob 用法）。
pub fn semibold_title(text: impl Into<String>, size: f32) -> eframe::egui::RichText {
    let text = text.into();
    let mut rich = eframe::egui::RichText::new(text.clone())
        .font(semibold(size))
        .line_height(Some(line_height_for(size)));
    if has_cjk(&text) {
        rich = rich.extra_letter_spacing(title_tracking(size));
    }
    rich
}

/// Fluent 2 排印 ramp helper（§2.2 / T-02~T-08）：统一「字号 + 行高 + 字重」，
/// 供可换行文本直接使用（`strong = true` 走语义 600）。
///
/// **现状**：绘制层仍逐点手写 `.size() + .line_height()`（历史原因：这些站点
/// 需要与 painter 直绘、宽度预算同源），故本组函数在生产代码里无调用者；它们
/// 保留为 ramp 的**参考实现**，由 `type_ramp_line_heights` 钉住输出。真正的
/// 防回退门禁是 `no_off_ramp_font_sizes_in_ui_sources`——新字号必须落在 ramp 上。
fn ramp(text: impl Into<String>, size: f32, strong: bool) -> eframe::egui::RichText {
    let font = if strong {
        semibold(size)
    } else {
        eframe::egui::FontId::proportional(size)
    };
    eframe::egui::RichText::new(text)
        .font(font)
        .line_height(Some(line_height_for(size)))
}

/// caption2：10/14 · 400（徽标 / 来源等最小字级）。
pub fn caption2(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 10.0, false)
}
/// caption1：12/16 · 400（描述 / 辅助说明）。
pub fn caption1(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 12.0, false)
}
/// caption1Strong：12/16 · 600（分组标题等）。
pub fn caption1_strong(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 12.0, true)
}
/// body1：14/20 · 400（正文）。
pub fn body1(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 14.0, false)
}
/// body1Strong：14/20 · 600（卡头 / 字段标签 / 行名）。
pub fn body1_strong(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 14.0, true)
}
/// body2：16/22 · 400。
pub fn body2(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 16.0, false)
}
/// subtitle2：16/22 · 600。
pub fn subtitle2(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 16.0, true)
}
/// subtitle1：20/28 · 600（对话框标题 / 页面标题）。
pub fn subtitle1(text: impl Into<String>) -> eframe::egui::RichText {
    ramp(text, 20.0, true)
}

// ── 设置按钮（设计稿 §6.1，批次 4.0；B-2/G-11 放大到 Fluent medium）──
/// 齿轮热区边长：32×32 px（视觉 glyph 20 + 可点击扩展）。
pub const GEAR_SIZE: f32 = 32.0;
/// 齿轮视觉字号 20px（G-11/I-01）。
pub const GEAR_FONT: f32 = 20.0;
/// 设置页/嵌套页返回键热区边长（G-11：28 → 32，图标 16 → 20）。
pub const BACK_SIZE: f32 = 32.0;
/// 焦点环外圈宽度（A-3/A-01；§2.3 可断言常量）。
pub const FOCUS_RING_W: f32 = 2.0;

// ── C 批几何常量（§2.3，绘制层唯一定义处）────────────────────────────────
/// Toast 宽度（G-10：292 固定，不再 250–420 自适应）。
pub const TOAST_W: f32 = 292.0;
/// Toast bottom-end 距面板边距（G-08/G-10：24，4px ramp）。
pub const TOAST_MARGIN: f32 = 24.0;
/// Toast **底边**距（右侧仍走 [`TOAST_MARGIN`]）。
///
/// 面板底部有一条固定页脚（`FOOTER_PAD_Y × 2 + KEYCAP_H` = 36 高，键位图例
/// 「执行 Enter / 返回 隐藏 Esc」所在）。Toast 若照旧贴窗口底 24，就会压在页脚
/// 上把图例切掉一半（2026-12-10 真机反馈：截图里 Toast 正盖住 `返回 隐藏 Esc`）。
/// 故底边距 = 页脚高 36 + 8 留白 = 44，Toast 浮在页脚之上。
pub const TOAST_BOTTOM: f32 = 44.0;
/// 编译期自检：底边距必须大于右边距（否则又会压回页脚）。
const _: () = assert!(TOAST_BOTTOM > TOAST_MARGIN);
/// Dialog 外宽上限（G-06：≤600；内容 380–552）。
pub const DIALOG_MAX_W: f32 = 600.0;
/// 空态图标边长（G-09：32 → 48）。
pub const EMPTY_ICON: f32 = 48.0;
/// 空态距容器顶部（G-08：34 → 32）。
pub const EMPTY_TOP: f32 = 32.0;
/// 加载态距容器顶部（G-08：24）。
pub const LOADING_TOP: f32 = 24.0;
/// 设置内容左右边距（S-10：12 → 24）。
pub const SETTINGS_PAD_X: f32 = 24.0;
/// 设置卡片间距（S-10：8 → 12）。
pub const SETTINGS_CARD_GAP: f32 = 12.0;
/// 设置卡说明段落的中文行高（12/18，1.5×，T2）：对 Fluent 行高 ramp `12/16`
/// 的唯一有意偏离，只用于可换行的说明段落（卡标题下的描述句、卡片内注释句）。
/// 控件数值 / 键帽组合键 / 等宽路径 / 单行错误行保持 16，不走此常量。
pub const DESC_LINE_H: f32 = 18.0;
/// Spinner 直径 / 线宽 / 周期（S-11：24 / 2 / 1.5s）。
pub const SPINNER_SIZE: f32 = 24.0;
pub const SPINNER_STROKE: f32 = 2.0;
pub const SPINNER_PERIOD: f32 = 1.5;

// ── 动效时长（F-05：交互过渡三档；Spinner/骨架为独立节奏）──────────────
/// 极快档：聚焦底边、即时反馈。
pub const ULTRA_FAST: f32 = 0.05;
/// 快档：hover / 选中 / 开关等状态过渡。
pub const FASTER: f32 = 0.10;
/// 常规档：浮层进场（F-04）、较大区域状态切换。
pub const NORMAL: f32 = 0.20;
/// 齿轮 glyph（Segoe Fluent/MDL2 "Settings" U+E713）。
pub const GEAR_GLYPH: char = '\u{E713}';

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RichText;

    /// T-08：Fluent 行高 ramp（10/14、12/16、14/20、16/22、20/28、24/32、
    /// 28/36、32/40）；非 ramp 字号就近落档。
    #[test]
    fn type_line_heights_follow_fluent_ramp() {
        for (size, expected) in [
            (10.0, 14.0),
            (12.0, 16.0),
            (14.0, 20.0),
            (16.0, 22.0),
            (20.0, 28.0),
            (24.0, 32.0),
            (28.0, 36.0),
            (32.0, 40.0),
        ] {
            assert_eq!(line_height_for(size), expected, "size={size}");
        }
        assert_eq!(line_height_for(18.0), 28.0, "非 ramp 18 → 20 档行高");
    }

    /// T-10：0.05em 字距仅对 CJK（含全角标点）生效；拉丁标题保持 0 tracking。
    /// T-08：标题始终带 Fluent 行高。
    #[test]
    fn semibold_title_tracks_only_cjk_and_sets_line_height() {
        let latin = semibold_title("Open Settings", 14.0);
        let expected_latin = RichText::new("Open Settings")
            .font(semibold(14.0))
            .line_height(Some(20.0));
        assert_eq!(latin, expected_latin, "拉丁标题不加字距");

        let cjk = semibold_title("设置", 14.0);
        let expected_cjk = RichText::new("设置")
            .font(semibold(14.0))
            .line_height(Some(20.0))
            .extra_letter_spacing(14.0 * 0.05);
        assert_eq!(cjk, expected_cjk, "CJK 标题加 0.05em 字距");

        let punct = semibold_title("设置、外观", 12.0);
        let expected_punct = RichText::new("设置、外观")
            .font(semibold(12.0))
            .line_height(Some(16.0))
            .extra_letter_spacing(12.0 * 0.05);
        assert_eq!(punct, expected_punct, "全角标点按 CJK 处理");
    }

    /// §2.2 / B-1：排印 ramp helper 输出（字号 / 行高 / 字重）。
    #[test]
    fn type_ramp_line_heights() {
        let regular = |size: f32, lh: f32| {
            RichText::new("x")
                .font(eframe::egui::FontId::proportional(size))
                .line_height(Some(lh))
        };
        let strong = |size: f32, lh: f32| {
            RichText::new("x")
                .font(semibold(size))
                .line_height(Some(lh))
        };
        assert_eq!(caption2("x"), regular(10.0, 14.0));
        assert_eq!(caption1("x"), regular(12.0, 16.0));
        assert_eq!(caption1_strong("x"), strong(12.0, 16.0));
        assert_eq!(body1("x"), regular(14.0, 20.0));
        assert_eq!(body1_strong("x"), strong(14.0, 20.0));
        assert_eq!(body2("x"), regular(16.0, 22.0));
        assert_eq!(subtitle2("x"), strong(16.0, 22.0));
        assert_eq!(subtitle1("x"), strong(20.0, 28.0));
    }

    /// Fluent 2 ramp 门禁：`src` 里写死的字面量字号必须落在 ramp 上
    /// （10 / 12 / 14 / 16 / 20 / 24 / 28 / 32 / 40）。
    ///
    /// 11 号这类"差不多"的字号是 T-08 最容易漏掉的一种回退——主题单选卡的
    /// 副标题就漏过一次（一字面量 11 混在 12 号正文里），
    /// 静态 review 很难看出来，所以在这里钉死：新增字号要么走 ramp，要么先
    /// 改这张表并说明理由。
    #[test]
    fn no_off_ramp_font_sizes_in_ui_sources() {
        const RAMP: [u32; 9] = [10, 12, 14, 16, 20, 24, 28, 32, 40];
        const NEEDLES: [&str; 4] = [
            ".size(",
            "FontId::proportional(",
            "FontId::monospace(",
            "semibold(",
        ];

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut dirs = vec![root];
        let mut offenders = Vec::new();
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("读取源码目录") {
                let path = entry.expect("读取目录项").path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("读取源码");
                for (index, line) in text.lines().enumerate() {
                    for needle in NEEDLES {
                        let mut rest = line;
                        while let Some(hit) = rest.find(needle) {
                            rest = &rest[hit + needle.len()..];
                            // 只认 `12.0)` / `12)` 这种字面量，动态值（`size`）跳过。
                            let digits: String = rest
                                .chars()
                                .take_while(|c| c.is_ascii_digit() || *c == '.')
                                .collect();
                            let Ok(size) = digits.parse::<f32>() else {
                                continue;
                            };
                            if !RAMP.contains(&(size.round().abs() as u32)) {
                                offenders.push(format!(
                                    "{}:{} 字号 {size}（{needle}）",
                                    path.file_name().unwrap().to_string_lossy(),
                                    index + 1
                                ));
                            }
                        }
                    }
                }
            }
        }
        offenders.sort();
        offenders.dedup();
        assert!(
            offenders.is_empty(),
            "以下字号不在 Fluent ramp（10/12/14/16/20/24/28/32/40）上：\n{}",
            offenders.join("\n")
        );
    }
}
