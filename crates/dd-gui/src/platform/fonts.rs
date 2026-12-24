//! 字体加载与内存工作集：CJK / 符号 / 图标字体栈装配。

use eframe::egui;

/// 内存优化 M1（docs/memory-optimization-plan.md §3.M1）：隐藏后修剪进程
/// 工作集——提示 OS 把当前物理页移出工作集（`(-1,-1)` = EmptyWorkingSet 语义）。
/// 页按需软故障回（µs 级），唤起首帧无感；**私有提交不变**，收益 = 后台常驻
/// 物理内存与 Task Manager「内存」数字的真实下降（启动器隐藏期是常驻态）。
/// 调用点：`ui()` 隐藏帧绘制收尾（`paint_hide_frame` 消费后）+ 隐藏期
/// `warm_idle_reclaim` 驱逐之后（`health.rs`）。
#[cfg(windows)]
pub fn trim_working_set() {
    use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        // 伪句柄（GetCurrentProcess），min/max = (SIZE_T)-1 + Flags=0 =
        // EmptyWorkingSet 语义（等价旧 API SetProcessWorkingSetSize(-1,-1)）
        SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
    }
}

/// 非 Windows 平台无对应语义，空实现（调用点恒安全）。
#[cfg(not(windows))]
pub fn trim_working_set() {}

/// 加载本地字体栈：CJK 主字（msyh / SimHei / Deng）、Segoe UI Symbol 符号后援、
/// Segoe UI 拉丁/符号扩展后援、Segoe Fluent/MDL2 图标字体（§8.6 glyph 图标，M5 UI 批次 2）。
///
/// msyh.ttc 覆盖 CJK 与 ✓/✗（Dingbats 区），但**缺** Geometric Shapes 的 ◌ (U+25CC)
/// ——M3 桩态页脚会渲染成方框。seguisym.ttf（Win 7+ 必装）补 Geometric Shapes /
/// Misc Symbols，把 ◌/○/· 等符号路由到它去渲染。
///
/// **segoeui.ttf（v4.12 真机修复 2026-09-06）**：AMD Software 等应用的
/// AppsFolder 显示名含 U+A78B（MODIFIER LETTER COLON「꞉」，AMD 用它规避
/// Windows 文件名非法字符 `:`）——msyh/seguisym 的 cmap 均无此码位（已用
/// fonttools 核验），egui 渲染为缺字方块「AMD Software□ Adrenalin」。
/// Segoe UI 覆盖该码位（开始菜单即用 Segoe UI 渲染正常），补为拉丁后援；
/// 其 cmap **零 PUA 码位**（已核验），插在图标字体之前不会抢 §8.6 glyph 字形。
///
/// 图标字体按两代兼容顺序加载：Win11 的 `SegoeIcons.ttf`（Segoe Fluent Icons）优先，
/// Win10 无此文件时回落 `segmdl2.ttf`（Segoe MDL2 Assets）——码位（U+E700–U+E8FF
/// 一带）两代基本兼容；两个都不存在时 glyph 图标显示为方块（记录日志，不致命）。
/// 追加在字体族**末尾**：egui 字形回退按族内顺序查，CJK/符号字体缺的 PUA 码位
/// 自然落到图标字体（PUA 区 U+E000+ 两字体均无覆盖，无抢字形问题）。
///
/// **M6 批次 6.2（L10）：后台线程加载**——22MB 级字体（msyh.ttc ~19.7MB +
/// seguisym 2.5MB）的读盘 + 解析是冷启动 GUI 初始化的最大瓶颈（A2 实测
/// total ~2.8s，其中数据就绪仅 ~2ms）。本函数**立即返回**：首帧用 egui 默认
/// 字体渲染，字体在后台线程就绪后 `ctx.set_fonts` 原子热替换并请求重绘。
/// 已知取舍（记档）：若用户在字体就绪前（约 2.5s 内）唤起面板，CJK 文本
/// 短暂显示方块后自动恢复（字体热替换为原子操作，无半新半旧帧）。
pub fn setup_cjk_fonts(ctx: &egui::Context) {
    // B1 语义字重：先**同步**注册 semibold 族（映射 egui 默认 Proportional）
    // 作为占位，避免首帧引用未知族；SEMIBOLD_READY=false 期间 semibold() 仍
    // 回落 proportional，不引用该占位空族。后台字体栈就绪后该族被重建为
    // bold 链（seguisb/msyhbd）并置 ready（A-2，2026-12-05）。
    // 小字号族（`semibold(size)` 的低于 21px 分支）同步占位，同一时刻生效。
    let mut fonts = egui::FontDefinitions::default();
    let prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_FAMILY.into()),
        prop.clone(),
    );
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_TEXT_FAMILY.into()),
        prop,
    );
    ctx.set_fonts(fonts);

    let ctx = ctx.clone();
    // R-05：线程创建失败降级为默认字体（中文可能显示为方块），不 panic。
    if let Err(e) = std::thread::Builder::new()
        .name("cjk-fonts".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            match load_cjk_font_definitions() {
                Some(fonts) => {
                    ctx.set_fonts(fonts);
                    // 真实 600 族已随本次 set_fonts 注册完成；此前的
                    // semibold() 一律回落 proportional（首帧安全）。
                    crate::theme::mark_semibold_ready();
                    ctx.request_repaint();
                    log::debug!(
                        "[dd-gui] CJK 字体后台加载完成（{} ms），已热替换；首帧为默认字体",
                        started.elapsed().as_millis()
                    );
                }
                None => log::warn!("[dd-gui] 未找到任何 CJK 字体，中文可能显示为方块"),
            }
        })
    {
        log::error!(
            "[dd-gui] CJK 字体加载线程创建失败：{e} —— 以默认字体继续（中文可能显示为方块）"
        );
    }
}

/// 读单个字体文件为 egui 字体数据（内存优化 M2，docs/memory-optimization-plan.md
/// §3.M2）：**只读内存映射**接入——文件页不计私有提交、可被系统随时回收重读
/// （字体「大而偶用」的理想形态）。上游事实（epaint 0.36.1 已核）：
/// `FontData::from_static(&'static [u8])` + skrifa `FontRef` 纯借用解析 ⇒ mmap
/// 切片贯穿 FontData → skrifa → set_fonts 热替换重解析全链路，零私有拷贝。
/// mmap 常驻进程全程（`Box::leak` 有意为之——字体生命周期即进程生命周期）；
/// 映射失败回落整读 `from_owned`（行为与 M6 批次 6.2 完全一致）。
fn load_font_file(path: &str) -> Option<egui::FontData> {
    load_font_file_with(path, |_| 0)
}

/// 读文件并按 `pick_face` 选 face（TTC 多面体用）。
///
/// `pick_face` 拿到字节后返回 face 索引，**只在新建 `FontData` 时**写一次，
/// mmap 与整读两条路径同口径（mmap 切片仍是零拷贝，`FontData::index` 只是
/// 一个小整数）。
fn load_font_file_with(path: &str, pick_face: impl Fn(&[u8]) -> u32) -> Option<egui::FontData> {
    let apply = |mut data: egui::FontData| {
        data.index = pick_face(&data.font);
        data
    };
    match std::fs::File::open(path) {
        Ok(file) => match unsafe { memmap2::Mmap::map(&file) } {
            Ok(mmap) => {
                let len = mmap.len();
                let leaked: &'static [u8] = &*Box::leak(Box::new(mmap));
                log::debug!("[dd-gui] 字体 mmap 化：{path}（{len} B，文件页，不计私有提交）");
                Some(apply(egui::FontData::from_static(leaked)))
            }
            Err(e) => {
                let bytes = std::fs::read(path).ok()?;
                log::debug!(
                    "[dd-gui] 字体 mmap 失败（{e}），回落整读：{path}（{} B）",
                    bytes.len()
                );
                Some(apply(egui::FontData::from_owned(bytes)))
            }
        },
        Err(_) => None,
    }
}

/// TTC（TrueType Collection）里的 face 数；非 TTC（单面 ttf/otf）返回 1。
///
/// 解析本身与平台无关（单测在 Linux/macOS 也跑），但**唯一的生产调用者**是
/// Windows 的 `msyh*.ttc`，所以非 Windows 构建里显式放行 dead_code——否则
/// `clippy -D warnings` 在三平台门禁上会红（2026-12-06 CI 实测）。
#[cfg_attr(not(windows), allow(dead_code))]
fn ttc_face_count(bytes: &[u8]) -> u32 {
    if bytes.len() < 12 || &bytes[0..4] != b"ttcf" {
        return 1;
    }
    u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]).max(1)
}

/// CJK 首选 face：`msyh.ttc` / `msyhbd.ttc` 是双面集合——face 0 = **Microsoft
/// YaHei**、face 1 = **Microsoft YaHei UI**（Fluent 2 的 zh-CN 首选族）。
///
/// epaint 的 `FontData` 默认 `index = 0`，等于一直在用非 UI 变体；这里按 name
/// 表实测结果（2026-12-06，Win11：两文件 face 顺序一致）改取 face 1。集合只有
/// 一面（异常/精简系统）时回落 0，行为与改动前相同。
#[cfg_attr(not(windows), allow(dead_code))]
fn cjk_face_index(bytes: &[u8]) -> u32 {
    if ttc_face_count(bytes) >= 2 {
        1
    } else {
        0
    }
}

/// 读盘并构建字体定义（纯函数，供 [`setup_cjk_fonts`] 的后台线程调用）；
/// `None` = 无任何 CJK 字体可用（维持 egui 默认字体）。
///
/// **F3 拉丁主字纠偏（2026-09-13）**：最终 Proportional 族序由下方**显式重排**
/// 为 `[segoe, NotoEmoji-Regular, emoji-icon-font, cjk, sym, icons]`——拉丁/
/// 数字主字 = Segoe UI（Windows 原生排印；参考 DeskBox = WinUI 3 系统管线的
/// 默认观感），并消除「semibold 拉丁 = Segoe UI Semibold / regular 拉丁 =
/// Ubuntu-Light」的同屏异字体混排。重排原则**仅拉丁一处变化**：CJK/emoji/
/// Geometric Shapes/PUA 的回退路由与重排前逐一相同；缺文件的成员被剔除
/// （降级安全，如无 segoe → 回到旧观感）。Ubuntu-Light 移出 Proportional
/// （Hack 仍留在 Monospace 族——该族全仓无调用者，零行为变化）。
#[cfg(windows)]
fn load_cjk_font_definitions() -> Option<egui::FontDefinitions> {
    let cjk_candidates = [
        // 优先 msyh.ttc（YaHei **UI**，Win7+ 必装且完整含 U+2713 ✓ 与 CJK；
        // face 1 = YaHei UI，见 `cjk_face_index`）
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\Deng.ttf",
    ];
    let sym_candidate = r"C:\Windows\Fonts\seguisym.ttf";
    // M5 批次 2：glyph 图标字体（按 Win11→Win10 顺序尝试，两代码位兼容）
    let icon_candidates = [
        r"C:\Windows\Fonts\SegoeIcons.ttf", // Win11（Segoe Fluent Icons）
        r"C:\Windows\Fonts\segmdl2.ttf",    // Win10 回退（Segoe MDL2 Assets）
    ];
    // 真实 600（2026-12-05）：Latin semibold + CJK bold。仅注册进 semibold
    // 命名族，不进 Proportional/Monospace 主链（正文仍 regular）。
    let latin_semibold = r"C:\Windows\Fonts\seguisb.ttf";
    let cjk_bold = r"C:\Windows\Fonts\msyhbd.ttc";

    let mut fonts = egui::FontDefinitions::default();
    let mut any_loaded = false;
    any_loaded |= load_primary_cjk_font(&mut fonts, &cjk_candidates);
    any_loaded |= load_symbol_font(&mut fonts, sym_candidate);
    load_latin_fonts(&mut fonts);
    load_semibold_font_data(&mut fonts, latin_semibold, cjk_bold);
    any_loaded |= load_icon_font(&mut fonts, &icon_candidates);
    apply_font_family_orders(&mut fonts);

    if !any_loaded {
        log::warn!("[dd-gui] 未找到任何 CJK 字体，中文可能显示为方块");
        return None;
    }
    Some(fonts)
}

/// 加载主 CJK 字体并追加到 Proportional / Monospace 族。
#[cfg(windows)]
fn load_primary_cjk_font(fonts: &mut egui::FontDefinitions, cjk_candidates: &[&str]) -> bool {
    let Some(path) = cjk_candidates
        .iter()
        .copied()
        .find(|p| std::path::Path::new(p).is_file())
    else {
        return false;
    };
    if let Some(data) = load_font_file_with(path, cjk_face_index) {
        fonts
            .font_data
            .insert("cjk".to_owned(), std::sync::Arc::new(data));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("cjk".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("cjk".to_owned());
        true
    } else {
        log::warn!("[dd-gui] 读 CJK 字体 {path} 失败");
        false
    }
}

/// 加载符号回退字体（append 在 cjk 之后）。
#[cfg(windows)]
fn load_symbol_font(fonts: &mut egui::FontDefinitions, sym_candidate: &str) -> bool {
    if let Some(data) = load_font_file(sym_candidate) {
        // 符号后援：append 在 cjk 之后，egui 字形回退按字体族顺序查找，
        // cjk 缺的 Geometric Shapes/Misc Symbols 落到 seguisym。
        fonts
            .font_data
            .insert("sym".to_owned(), std::sync::Arc::new(data));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("sym".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("sym".to_owned());
        true
    } else {
        log::debug!(
            "[dd-gui] 未找到 {sym_candidate}（符号字体）；M3 桩态 ◌ 等符号可能仍显示为方块"
        );
        false
    }
}

/// 加载拉丁 regular 字体（SegUIVar 优先、segoeui 兜底）。
#[cfg(windows)]
fn load_latin_fonts(fonts: &mut egui::FontDefinitions) {
    // T-09：拉丁 regular 优先 SegUIVar.ttf（variable），segoeui.ttf 紧随兜底。
    // epaint 0.36 不暴露 variable 字重轴（Semibold 仍用静态 seguisb.ttf）；
    // 缺 SegUIVar 的机器自动落到 segoeui，缺文件仅记日志、族首不 panic。
    // U+A78B 等拉丁修饰符由族首（seguisym 缺失时）命中，缺字形逐字回退下一项。
    let latin_candidates = [
        (r"C:\Windows\Fonts\SegUIVar.ttf", "segui-var"),
        (r"C:\Windows\Fonts\segoeui.ttf", "segoe"),
    ];
    let mut latin_loaded = false;
    for (path, key) in latin_candidates {
        if let Some(data) = load_font_file(path) {
            fonts
                .font_data
                .insert(key.to_owned(), std::sync::Arc::new(data));
            // 载入顺序仅决定 font_data 注册；最终族序由下方 F3 重排统一确定。
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push(key.to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push(key.to_owned());
            latin_loaded = true;
            log::info!("[dd-gui] 已加载拉丁字体（{key}）：{path}");
        }
    }
    if !latin_loaded {
        log::debug!("[dd-gui] 未找到 SegUIVar/segoeui（Latin 回退默认字形）");
    }
}

/// 真实 600 字体（拉丁 semibold + CJK bold）仅注册 font_data。
#[cfg(windows)]
fn load_semibold_font_data(
    fonts: &mut egui::FontDefinitions,
    latin_semibold: &str,
    cjk_bold: &str,
) {
    if let Some(data) = load_font_file(latin_semibold) {
        fonts
            .font_data
            .insert("segoe-sb".to_owned(), std::sync::Arc::new(data));
        log::info!("[dd-gui] 已加载 semibold 拉丁字体：{latin_semibold}");
    } else {
        log::debug!("[dd-gui] 未找到 {latin_semibold}（Latin semibold 回退 regular）");
    }
    if let Some(data) = load_font_file_with(cjk_bold, cjk_face_index) {
        fonts
            .font_data
            .insert("cjk-bold".to_owned(), std::sync::Arc::new(data));
        log::info!("[dd-gui] 已加载 semibold CJK 字体：{cjk_bold}");
    } else {
        log::debug!("[dd-gui] 未找到 {cjk_bold}（CJK semibold 回退 regular）");
    }
}

/// 加载 glyph 图标字体并追加到族末。
#[cfg(windows)]
fn load_icon_font(fonts: &mut egui::FontDefinitions, icon_candidates: &[&str]) -> bool {
    let Some(path) = icon_candidates
        .iter()
        .copied()
        .find(|p| std::path::Path::new(p).is_file())
    else {
        log::debug!("[dd-gui] 未找到图标字体（SegoeIcons/segmdl2）；glyph 图标将显示为方块");
        return false;
    };
    if let Some(data) = load_font_file(path) {
        fonts
            .font_data
            .insert("icons".to_owned(), std::sync::Arc::new(data));
        // 追加在族末（cjk/sym 之后）：PUA 码位（§8.6 glyph 值）落到图标字体。
        // 加入 Proportional + Monospace 两个族（列表副标题/键位提示同源显示）。
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("icons".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("icons".to_owned());
        log::info!("[dd-gui] 已加载图标字体：{path}");
        true
    } else {
        log::warn!("[dd-gui] 读图标字体 {path} 失败");
        false
    }
}

/// 按 F3/真实 600/小字号语义族规则重排字体族序。
#[cfg(windows)]
fn apply_font_family_orders(fonts: &mut egui::FontDefinitions) {
    // F3 拉丁主字纠偏（2026-09-13）：显式重排 Proportional 族序——只做两个
    // 动作：`segoe` 提到最前（拉丁/数字主字 = Segoe UI，见函数 doc）、
    // `Ubuntu-Light` 移出，其余成员相对次序一字不动 ⇒ 除拉丁外零路由变化：
    //   旧：[Ubuntu-Light, NotoEmoji, emoji-icon, cjk, sym, segoe, icons]
    //   新：[segoe,       NotoEmoji, emoji-icon, cjk, sym,        icons]
    // CJK 汉字/全角标点 → msyh（segoe/NotoEmoji/emoji-icon 均无 CJK 不截胡）；
    // emoji → NotoEmoji（相对 sym 次序不变）；◌ → seguisym；PUA → 图标字体。
    // U+A78B（AMD 显示名）由族首 segoe 直接命中（v4.12 修复语义不变）。
    // 缺文件成员剔除：retain 按 font_data 实际注册过滤，降级安全。
    // semibold 族由下方独立注册（优先 segoe-sb/cjk-bold，缺文件回退本链）；
    // regular 与 semibold 分属两套字形，语义字重可真实加粗。
    let mut prop_order: Vec<String> = [
        "segui-var",
        "segoe",
        "NotoEmoji-Regular",
        "emoji-icon-font",
        "cjk",
        "sym",
        "icons",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    prop_order.retain(|k| fonts.font_data.contains_key(k.as_str()));
    fonts
        .families
        .insert(egui::FontFamily::Proportional, prop_order);

    // 真实 600（2026-12-05 用户决策，覆盖 2026-09-13「不用加粗字体」）：
    // semibold 族优先 bold 文件，缺文件时回退 regular 链——族必须非空，
    // 否则 egui 引用空族会渲染异常；缺 bold 时仅退化字重，不影响可读性。
    let mut sb_order: Vec<String> = [
        "segoe-sb",
        "cjk-bold",
        "segui-var",
        "segoe",
        "cjk",
        "sym",
        "icons",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    sb_order.retain(|k| fonts.font_data.contains_key(k.as_str()));
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_FAMILY.into()),
        sb_order.clone(),
    );

    // 小字号语义族（2026-12-06 可读性修复）：拉丁仍 600，**CJK 用 regular**。
    // 雅黑没有 Semibold，700 在 12–14px 的 1x 灰度抗锯齿下笔画粘连；层级改由
    // 字号与颜色承担。仅把 `cjk-bold` 换成 `cjk`，拉丁与其它回退顺序不变。
    let mut sb_text_order: Vec<String> = sb_order
        .iter()
        .map(|k| if k == "cjk-bold" { "cjk" } else { k.as_str() })
        .map(String::from)
        .collect();
    sb_text_order.retain(|k| fonts.font_data.contains_key(k.as_str()));
    if sb_text_order.is_empty() {
        sb_text_order = sb_order;
    }
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_TEXT_FAMILY.into()),
        sb_text_order,
    );
}

/// 非 Windows 系统字体发现（D1，dd-run-改进分析.md §4.9）：O5-a 移除 egui
/// 内置字体三件套后，`FontDefinitions::default()` 在非 Windows 上是**空集**
/// （Windows 侧有 msyh/segoeui 兜底，非 Windows 侧此前界面文字必然不可读）。
/// 本实现扫描标准字体目录：CJK 命中优先（至多 3 个，egui 回退链按序查找）；
/// 无 CJK 时回落任意系统字体（拉丁可读、中文方块）并 warn；空集 = 极端
/// 精简环境，warn 后维持 `None`（首帧默认字体，与 Windows 降级口径一致）。
/// 与 O5-a 不冲突：O5-a 移除的是 Windows 产物内嵌三件套；本实现只读系统
/// 目录，不内嵌任何字体。
#[cfg(not(windows))]
fn load_cjk_font_definitions() -> Option<egui::FontDefinitions> {
    let mut candidates = Vec::new();
    for dir in system_font_dirs() {
        collect_font_files(&dir, &mut candidates, 0);
    }
    if candidates.is_empty() {
        log::warn!("[dd-gui] 未在标准目录找到任何系统字体——界面文字将不可读（空字体集）");
        return None;
    }
    let (cjk, rest): (Vec<_>, Vec<_>) = candidates.into_iter().partition(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(is_cjk_font_name)
    });

    let mut fonts = egui::FontDefinitions::default();
    let mut any_loaded = false;
    for (i, path) in cjk.iter().take(3).enumerate() {
        register_font(&mut fonts, &format!("cjk{i}"), path, &mut any_loaded);
    }
    if !any_loaded {
        if let Some(path) = rest.first() {
            register_font(&mut fonts, "sys-fallback", path, &mut any_loaded);
            log::warn!(
                "[dd-gui] 未找到 CJK 系统字体，回落 {}（拉丁可读，中文可能显示为方块）——建议安装 Noto Sans CJK",
                path.display()
            );
        }
    }

    // semibold 语义族：非 Windows 无系统 bold 候选，回退 regular 链；ready 后
    // 仅命名族包装 regular（不改变字重），避免未知族 panic。热替换会整体
    // 重建 FontDefinitions，必须显式注册。
    let regular_chain = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_FAMILY.into()),
        regular_chain.clone(),
    );
    // 小字号语义族同口径（非 Windows 无 bold 文件，两者等价）。
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_TEXT_FAMILY.into()),
        regular_chain,
    );

    if !any_loaded {
        log::warn!("[dd-gui] 标准目录有字体文件但全部读取失败——界面文字不可读（空字体集）");
        return None;
    }
    Some(fonts)
}

/// 非 Windows 标准字体目录（发行版目录 → 用户目录）。
#[cfg(not(windows))]
fn system_font_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    {
        dirs.push(std::path::PathBuf::from("/System/Library/Fonts"));
        dirs.push(std::path::PathBuf::from(
            "/System/Library/Fonts/Supplemental",
        ));
        dirs.push(std::path::PathBuf::from("/Library/Fonts"));
    }
    #[cfg(not(target_os = "macos"))]
    {
        dirs.push(std::path::PathBuf::from("/usr/share/fonts"));
        dirs.push(std::path::PathBuf::from("/usr/local/share/fonts"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = std::path::PathBuf::from(home);
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library").join("Fonts"));
        #[cfg(not(target_os = "macos"))]
        {
            dirs.push(home.join(".local").join("share").join("fonts"));
            dirs.push(home.join(".fonts"));
        }
    }
    dirs
}

/// CJK 字体文件名命中判定（小写包含任一已知标识即认为提供 CJK 字形）。
#[cfg(not(windows))]
fn is_cjk_font_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "noto sans cjk",
        "notoserifcjk",
        "noto sans sc",
        "source han",
        "sourcehansans",
        "sourcehanserif",
        "wenquanyi",
        "wqy",
        "droidsansfallback",
        "pingfang",
        "hiragino",
        "heiti",
        "simhei",
        "yahei",
        "msyh",
        "ukai",
        "uming",
        "arphic",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// 递归收集字体文件（`.ttf` / `.otf` / `.ttc`）。上限防护：深度 ≤ 6、
/// 至多 512 个文件（防御异常大的字体树拖慢启动；512 远超注册上限 3+1）。
#[cfg(not(windows))]
fn collect_font_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: u8) {
    if depth > 6 || out.len() >= 512 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_font_files(&path, out, depth + 1);
        } else if matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("ttf") | Some("otf") | Some("ttc")
        ) {
            out.push(path);
            if out.len() >= 512 {
                return;
            }
        }
    }
}

/// 注册单个字体到 Proportional + Monospace 两个族（族末追加，回退链按序
/// 查找）；读盘失败静默跳过（调用方按 `any_loaded` 汇总判定降级路径）。
#[cfg(not(windows))]
fn register_font(
    fonts: &mut egui::FontDefinitions,
    key: &str,
    path: &std::path::Path,
    any_loaded: &mut bool,
) {
    if let Some(data) = load_font_file(&path.to_string_lossy()) {
        fonts
            .font_data
            .insert(key.to_owned(), std::sync::Arc::new(data));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(key.to_owned());
        }
        *any_loaded = true;
        log::info!("[dd-gui] 已加载系统字体：{key} = {}", path.display());
    }
}

/// 测试字体上下文：注册 semibold 别名（默认 Proportional），避免命名族未绑定
/// 时 panic。`ready = true` 同时置 `SEMIBOLD_READY`，让 semibold() 使用命名族
/// （snapshot 金图用）；普通单测传 false，保持 semibold() = regular 的旧行为。
#[cfg(test)]
pub(crate) fn install_test_fonts(ctx: &egui::Context, ready: bool) {
    let mut fonts = egui::FontDefinitions::default();
    // 金图覆盖中文界面（2026-12-06）：egui 内置字体无 CJK，此前中文一律画成
    // 方块，等于中文排版零覆盖。这里补一份系统 CJK 作回退——取与生产同一个
    // face（`msyh.ttc` face 1 = Microsoft YaHei UI），字形与产品一致。
    //
    // 缺失即 panic，**不**静默退化成方块：金图应当红，而不是把一整页 tofu
    // 烘成正典（runner 镜像若砍掉中文补丁组件，必须立刻暴露）。
    #[cfg(windows)]
    {
        let path = r"C:\Windows\Fonts\msyh.ttc";
        match load_font_file_with(path, cjk_face_index) {
            Some(data) => {
                fonts
                    .font_data
                    .insert("cjk-test".to_owned(), std::sync::Arc::new(data));
                for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    fonts
                        .families
                        .entry(fam)
                        .or_default()
                        .push("cjk-test".to_owned());
                }
            }
            None => panic!(
                "金图夹具需要中文字体 {path}（Microsoft YaHei UI）。\
                 缺它时中文会整片渲染成方块，金图失去意义，故直接失败。"
            ),
        }
        // 图标同理：缺图标字体时导航/齿轮/卡头全画成方框，虽然宽度稳定，
        // 但金图就没法用来核对图形与对齐。取生产同款（Segoe Fluent Icons，
        // Win10 回落 MDL2）；缺失只降级不 panic——布局仍可回归。
        for (key, path) in [
            ("icons-test", r"C:\Windows\Fonts\SegoeIcons.ttf"),
            ("mdl2-test", r"C:\Windows\Fonts\segmdl2.ttf"),
        ] {
            if let Some(data) = load_font_file(path) {
                fonts
                    .font_data
                    .insert(key.to_owned(), std::sync::Arc::new(data));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .push(key.to_owned());
                break;
            }
        }
    }
    let prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_FAMILY.into()),
        prop.clone(),
    );
    // `semibold(size)` 低于 21px 走小字号族，测试上下文同样要绑定，否则命名族
    // 未注册会 panic。
    fonts.families.insert(
        egui::FontFamily::Name(crate::theme::SEMIBOLD_TEXT_FAMILY.into()),
        prop,
    );
    ctx.set_fonts(fonts);
    if ready {
        crate::theme::mark_semibold_ready();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CJK face 选择：`msyh.ttc`/`msyhbd.ttc` 是双面集合，face 0 = Microsoft
    /// YaHei、face 1 = **Microsoft YaHei UI**（Fluent 2 zh-CN 首选）。epaint 默认
    /// 取 face 0，等于一直用非 UI 变体，故这里钉住「有第二面就取 1」。
    #[test]
    fn cjk_face_index_prefers_the_ui_face_in_a_collection() {
        // 最小 TTC 头：'ttcf' + version + numFonts。
        let mut two = Vec::from(*b"ttcf");
        two.extend_from_slice(&[0, 1, 0, 0]);
        two.extend_from_slice(&2u32.to_be_bytes());
        assert_eq!(ttc_face_count(&two), 2);
        assert_eq!(cjk_face_index(&two), 1, "双面集合取 YaHei UI");

        let mut one = Vec::from(*b"ttcf");
        one.extend_from_slice(&[0, 1, 0, 0]);
        one.extend_from_slice(&1u32.to_be_bytes());
        assert_eq!(cjk_face_index(&one), 0, "单面集合回落 face 0");

        // 普通单面 sfnt（ttf/otf）没有集合头。
        assert_eq!(ttc_face_count(b"\x00\x01\x00\x00\x00\x09\x00\x80"), 1);
        assert_eq!(cjk_face_index(b"\x00\x01\x00\x00\x00\x09\x00\x80"), 0);
        // 截断数据不得 panic。
        assert_eq!(ttc_face_count(b"ttcf"), 1);
        assert_eq!(cjk_face_index(b""), 0);
    }

    /// face 索引必须真的能落成字形：把 CJK 双面集合按 face 1 装进上下文，
    /// 排一次中文。索引选错（含越界）时 skrifa 解析失败、字号塌成 0 或回落
    /// 到无 CJK 字形的拉丁字体——宽度断言会立刻报出来。
    #[cfg(windows)]
    #[test]
    fn cjk_text_lays_out_through_the_ui_face() {
        let fonts = load_cjk_font_definitions().expect("Windows 系统字体栈应可加载");
        assert_eq!(
            fonts.font_data.get("cjk").map(|data| data.index),
            Some(1),
            "msyh.ttc 应取 face 1（Microsoft YaHei UI），实际未取到"
        );

        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        // 无渲染后端：第一趟只为把字体装进上下文；字形图集增量必须手动清掉，
        // 否则 `TexturesDelta` 的 Drop 会 debug_assert（没有渲染器消费它）。
        let mut output = ctx.run_ui(Default::default(), |_ui| {});
        output.textures_delta.clear();
        let galley = ctx.fonts_mut(|fonts| {
            fonts.layout_no_wrap(
                "设置外观".to_owned(),
                egui::FontId::proportional(14.0),
                egui::Color32::WHITE,
            )
        });
        assert!(
            galley.rect.width() > 40.0,
            "中文排版宽度异常（face 索引可能无效）：{:?}",
            galley.rect
        );
    }

    /// 2026-12-06 可读性修复：`semibold(size)` 按字号分族——低于 `SEMIBOLD_CJK_MIN_PT`
    /// （2026-12-13 起 21px）走 `semibold-text`（拉丁 600 / CJK regular），达到阈值
    /// 才走 `semibold`（CJK = YaHei UI Bold）。同时钉住小字号族的 CJK 成员是 regular `cjk`。
    #[cfg(windows)]
    #[test]
    fn small_semibold_keeps_cjk_regular() {
        let fonts = load_cjk_font_definitions().expect("Windows 系统字体栈应可加载");
        let text_family = fonts
            .families
            .get(&egui::FontFamily::Name(
                crate::theme::SEMIBOLD_TEXT_FAMILY.into(),
            ))
            .expect("小字号语义族必须注册");
        assert!(
            !text_family.iter().any(|k| k == "cjk-bold"),
            "小字号族不得含 CJK bold：{text_family:?}"
        );
        assert!(
            text_family.iter().any(|k| k == "cjk"),
            "小字号族必须能覆盖 CJK（regular）：{text_family:?}"
        );
        assert!(
            text_family.iter().any(|k| k == "segoe-sb"),
            "拉丁仍应保留 600：{text_family:?}"
        );

        // 字号阈值（2026-12-13 由 16 上调至 21）：14 / 16 / 20 走小字号族，24 走 CJK
        // bold 族（纯函数，不动全局 ready）。16 一并回落是阈值的必然结果——要救 20px
        // 就救不了 16px，详见 `SEMIBOLD_TEXT_FAMILY` 的注释。
        assert_eq!(
            crate::theme::semibold_family_for(14.0),
            crate::theme::SEMIBOLD_TEXT_FAMILY
        );
        assert_eq!(
            crate::theme::semibold_family_for(16.0),
            crate::theme::SEMIBOLD_TEXT_FAMILY,
            "空态标题 16px 随阈值回落 regular（700 在 16px 同样并笔）"
        );
        assert_eq!(
            crate::theme::semibold_family_for(20.0),
            crate::theme::SEMIBOLD_TEXT_FAMILY,
            "subtitle1 20px 的 CJK 必须回落 regular（「设置」标题复报糊）"
        );
        assert_eq!(
            crate::theme::semibold_family_for(24.0),
            crate::theme::SEMIBOLD_FAMILY
        );
    }

    /// D1（dd-run-改进分析.md §4.9 验收①）：字体加载器在三平台都必须产出
    /// **非空**字体集——Windows 走 msyh/segoeui 系统栈；非 Windows 走系统
    /// 字体发现。空集 = 界面文字不可读（探针实测 `default()` 为 0 的回归
    /// 锚）。设字体后 `set_fonts` 语义不变，此处直接断言加载器产物。
    #[test]
    fn d1_font_definitions_nonempty_on_all_platforms() {
        let fonts = load_cjk_font_definitions().expect(
            "标准机器必有系统字体：Windows = C:\\Windows\\Fonts，非 Windows = 标准字体目录",
        );
        assert!(
            !fonts.font_data.is_empty(),
            "字体集为空 = 界面文字不可读（D1 回归锚）"
        );
        // Proportional 主族必须有成员（首帧渲染依赖）。
        assert!(
            !fonts
                .families
                .get(&egui::FontFamily::Proportional)
                .is_none_or(|v| v.is_empty()),
            "Proportional 族为空"
        );
    }

    /// A-2（T-01）：Windows 上 semibold 族必须绑定真实 bold 文件（seguisb /
    /// msyhbd）；首成员不是 regular `segoe`/`cjk`。族不得为空（空族会渲染异常）。
    #[cfg(windows)]
    #[test]
    fn semibold_family_binds_bold_files() {
        let fonts = load_cjk_font_definitions().expect("Windows 系统字体栈应可加载");
        let family = fonts
            .families
            .get(&egui::FontFamily::Name(
                crate::theme::SEMIBOLD_FAMILY.into(),
            ))
            .expect("semibold 族必须注册");
        assert!(!family.is_empty(), "semibold 族不得为空");
        assert!(
            matches!(
                family.first().map(String::as_str),
                Some("segoe-sb") | Some("cjk-bold")
            ),
            "semibold 族首成员应为 segoe-sb/cjk-bold，实际 {family:?}"
        );
        assert!(
            fonts.font_data.contains_key("segoe-sb") || fonts.font_data.contains_key("cjk-bold"),
            "至少应加载一个 bold 字体文件"
        );
    }

    /// T-09：Latin regular 优先级——存在 SegUIVar.ttf 时族首为 `segui-var`，
    /// 否则回落 `segoe`（segoeui）；两者都缺时族序由后续 CJK 成员兜底。
    #[cfg(windows)]
    #[test]
    fn latin_regular_prefers_segui_var_when_present() {
        let fonts = load_cjk_font_definitions().expect("Windows 系统字体栈应可加载");
        let prop = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("Proportional 族必须注册");
        let first = prop.first().map(String::as_str);
        if std::path::Path::new(r"C:\Windows\Fonts\SegUIVar.ttf").is_file() {
            assert_eq!(first, Some("segui-var"), "SegUIVar 存在时应居首");
        } else {
            assert_eq!(first, Some("segoe"), "无 SegUIVar 时回落 segoeui");
        }
        assert!(
            fonts.font_data.contains_key("segui-var") || fonts.font_data.contains_key("segoe"),
            "至少应加载一个 Latin regular 字体"
        );
    }
}
