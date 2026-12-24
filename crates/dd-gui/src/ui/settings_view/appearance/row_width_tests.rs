use super::bg_path_row_widths;

/// 中文「设为背景」「清除」都触发 96 最小宽：96+96+2×8 = 208 固定占用。
#[test]
fn bg_path_row_fits_available_width() {
    let (path_w, row_w) = bg_path_row_widths(390.0, 96.0, 96.0, 8.0);
    assert!((path_w - 182.0).abs() < 0.01, "path_w = {path_w}");
    assert!(row_w <= 390.0 + 0.01, "整行溢出会撑宽卡片：row_w = {row_w}");
}

/// 设置页内容列实测 438～584：都不能溢出。
#[test]
fn bg_path_row_fits_real_settings_column() {
    for available in [438.0_f32, 520.0, 584.0] {
        let (_, row_w) = bg_path_row_widths(available, 96.0, 96.0, 8.0);
        assert!(
            row_w <= available + 0.01,
            "available={available} row_w={row_w}"
        );
    }
}

/// 极窄时保底 160（输入框不再压缩），允许溢出，由外层裁切。
#[test]
fn bg_path_row_keeps_floor_when_narrow() {
    let (path_w, row_w) = bg_path_row_widths(200.0, 96.0, 96.0, 8.0);
    assert_eq!(path_w, 160.0);
    assert!(row_w > 200.0);
}
