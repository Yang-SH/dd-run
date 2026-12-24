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
