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
    let fonts = load_cjk_font_definitions()
        .expect("标准机器必有系统字体：Windows = C:\\Windows\\Fonts，非 Windows = 标准字体目录");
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
