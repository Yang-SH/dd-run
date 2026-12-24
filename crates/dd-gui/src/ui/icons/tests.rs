use super::*;

// ── 暗色图标检测（真机反馈 2026-09-04：ChatGPT 黑 glyph 暗主题不可见） ──

fn solid_image(r: u8, g: u8, b: u8, a: u8) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [4, 4],
        &[
            r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r,
            g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g,
            b, a, r, g, b, a,
        ],
    )
}

#[test]
fn icon_darkness_detection() {
    assert!(
        icon_is_dark(&solid_image(0x20, 0x20, 0x20, 255)),
        "黑 glyph → 暗"
    );
    assert!(
        !icon_is_dark(&solid_image(0xe0, 0x10, 0x10, 255)),
        "红（AMD）→ 不暗"
    );
    assert!(
        !icon_is_dark(&solid_image(0xff, 0xff, 0xff, 255)),
        "白 → 不暗"
    );
    assert!(!icon_is_dark(&solid_image(0, 0, 0, 0)), "全透明 → 不算暗");
    // 半透明（α<32）像素不计入
    assert!(
        !icon_is_dark(&solid_image(0, 0, 0, 16)),
        "α=16 视为透明 → 不暗"
    );
}

// ── M5 UI 批次 2：path 图标解码（§8.6，纯字节层，无窗口依赖） ─────────

/// 1×1 最小合法 PNG（RGBA 黑色不透明），python zlib/struct 生成。
/// 注意：IDAT 解压后必须含完整扫描线（1 filter 字节 + 4 RGBA 字节 = 5 字节），
/// 早期版本只写了 2 字节导致 png crate 报 `NoMoreImageData`。
const PNG_1PX: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x60, 0x60, 0xf8,
    0x0f, 0x00, 0x01, 0x04, 0x01, 0x00, 0x5f, 0xe5, 0xc3, 0x4b, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn decode_icon_image_parses_minimal_png() {
    let img = decode_icon_image(PNG_1PX).expect("1×1 合法 PNG 应解码成功");
    assert_eq!(img.size, [1, 1]);
    assert_eq!(img.pixels.len(), 1);
}

#[test]
fn decode_icon_image_rejects_garbage() {
    assert!(decode_icon_image(b"this is definitely not a png").is_none());
    assert!(decode_icon_image(&[]).is_none());
}

// ── S-04（2026-09-23）：读盘与解码双上限 ─────────────────────────

/// 超限文件在读盘**之前**被拒（不产生分配）；缺失/目录同样拒绝。
#[test]
fn read_icon_limited_rejects_oversize_without_reading() {
    let dir = std::env::temp_dir().join(format!("dd-gui-icon-s04-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let small = dir.join("small.png");
    std::fs::write(&small, PNG_1PX).unwrap();
    assert!(
        read_icon_limited(&small.to_string_lossy()).is_some(),
        "小文件应放行"
    );

    // 超限文件：600 KB（> 512 KB 上限）——写入用 set_len 稀疏落盘，不实际占盘
    let big = dir.join("big.png");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(600 * 1024)
        .unwrap();
    assert!(
        read_icon_limited(&big.to_string_lossy()).is_none(),
        "超限文件应在读盘前被拒"
    );

    assert!(
        read_icon_limited(&dir.to_string_lossy()).is_none(),
        "目录不是图标文件"
    );
    assert!(
        read_icon_limited(&dir.join("nope.png").to_string_lossy()).is_none(),
        "不存在的路径 → None"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 512×512 合法 PNG 正常解码（尺寸上限的正向边界）。
#[test]
fn decode_icon_image_accepts_up_to_dimension_limit() {
    let side = MAX_ICON_DIM as usize;
    let rgba = vec![0x80u8; side * side * 4];
    let png = dd_ext::png::encode_rgba(MAX_ICON_DIM, MAX_ICON_DIM, &rgba).expect("编码器应成功");
    let img = decode_icon_image(&png).expect("512×512 应可解码");
    assert_eq!(img.size, [side, side]);
}

/// 超过尺寸上限的合法 PNG 被拒（**合法性无误，仅因超限**）——解压炸弹面收敛。
#[test]
fn decode_icon_image_rejects_over_dimension() {
    let side = (MAX_ICON_DIM + 88) as usize; // 600×600
    let rgba = vec![0u8; side * side * 4];
    let png = dd_ext::png::encode_rgba(side as u32, side as u32, &rgba).expect("编码器应成功");
    assert!(
        decode_icon_image(&png).is_none(),
        "{side}×{side} 超过 {MAX_ICON_DIM} 上限应被拒"
    );
}
