use super::*;

/// 用 `image`（dev-dependency）解码——**独立权威解码器**，非自证。
fn decode(png: &[u8]) -> (usize, usize, Vec<u8>) {
    let img = image::load_from_memory(png).expect("自产 PNG 必须能被 image 解码");
    let rgba = img.to_rgba8();
    (
        rgba.width() as usize,
        rgba.height() as usize,
        rgba.into_raw(),
    )
}

fn roundtrip(w: usize, h: usize, pixels: Vec<u8>) {
    let png = encode_rgba(w as u32, h as u32, &pixels).expect("编码成功");
    let (dw, dh, back) = decode(&png);
    assert_eq!((dw, dh), (w, h), "尺寸往返一致");
    assert_eq!(back, pixels, "像素逐字节往返一致");
}

/// 确定性 PRNG（避免为测试引入 rand 依赖）。
fn lcg(seed: u32) -> impl FnMut() -> u8 {
    let mut state = seed;
    move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    }
}

fn image_of(w: usize, h: usize, mut f: impl FnMut(usize, usize) -> [u8; 4]) -> Vec<u8> {
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            v.extend_from_slice(&f(x, y));
        }
    }
    v
}

#[test]
fn roundtrip_flat_48x48() {
    let px = image_of(48, 48, |_, _| [30, 120, 200, 255]);
    roundtrip(48, 48, px);
}

#[test]
fn roundtrip_gradient_32x32() {
    let px = image_of(32, 32, |x, y| {
        [(x * 8) as u8, (y * 8) as u8, ((x + y) * 4) as u8, 255]
    });
    roundtrip(32, 32, px);
}

#[test]
fn roundtrip_icon_like_with_transparency() {
    // 圆形「图标」：中心不透明、四角全透明 + 边缘半透明。
    let px = image_of(32, 32, |x, y| {
        let (dx, dy) = (x as i32 - 16, y as i32 - 16);
        let d = dx * dx + dy * dy;
        let a = if d < 120 {
            255
        } else if d < 240 {
            128
        } else {
            0
        };
        [(x * 7) as u8, (y * 5) as u8, 200, a]
    });
    roundtrip(32, 32, px);
}

#[test]
fn roundtrip_noise_27x13_is_incompressible_but_valid() {
    // 非整字节对齐的行宽 + 随机像素：走「几乎全是字面量」的分支。
    let mut gen = lcg(0x1234_5678);
    let px = image_of(27, 13, |_, _| [gen(), gen(), gen(), gen()]);
    roundtrip(27, 13, px);
}

#[test]
fn roundtrip_single_pixel_and_tall_thin() {
    roundtrip(1, 1, vec![1, 2, 3, 4]);
    roundtrip(1, 300, image_of(1, 300, |_, y| [y as u8, 0, 0, 255]));
}

#[test]
fn flat_image_is_actually_compressed() {
    // 平坦图像：`Up` 滤波后除首行外几乎全 0 → 产物应远小于未压缩扫描线（4,128 B）。
    let px = image_of(32, 32, |_, _| [0, 0, 0, 0]);
    let png = encode_rgba(32, 32, &px).expect("编码成功");
    let raw = 32 * (1 + 32 * 4);
    assert!(
        png.len() < raw / 8,
        "平坦图像应被显著压缩：png={} raw={raw}",
        png.len()
    );
}

#[test]
fn structure_is_well_formed() {
    let px = image_of(4, 2, |x, y| [x as u8, y as u8, 9, 255]);
    let png = encode_rgba(4, 2, &px).expect("编码成功");
    assert_eq!(&png[..8], &PNG_MAGIC, "PNG 魔数");
    // 逐块走一遍：长度 + 类型 + 数据 + CRC，且 CRC 自洽（用独立实现复算）。
    let mut off = 8;
    let mut kinds: Vec<String> = Vec::new();
    while off < png.len() {
        let len = u32::from_be_bytes(png[off..off + 4].try_into().unwrap()) as usize;
        let kind = &png[off + 4..off + 8];
        let data = &png[off + 8..off + 8 + len];
        let stored = u32::from_be_bytes(png[off + 8 + len..off + 12 + len].try_into().unwrap());
        let mut crc = Crc32::new();
        crc.update(kind);
        crc.update(data);
        assert_eq!(stored, crc.finish(), "块 CRC 自洽：{:?}", kind);
        kinds.push(String::from_utf8_lossy(kind).into_owned());
        if kind == b"IHDR" {
            assert_eq!(&data[..8], &[0, 0, 0, 4, 0, 0, 0, 2], "IHDR 宽高 = 4×2");
            assert_eq!(&data[8..], &[8, 6, 0, 0, 0], "位深 8 / RGBA / 非隔行");
        }
        off += 12 + len;
    }
    assert_eq!(kinds, vec!["IHDR", "IDAT", "IEND"], "块序列");
    assert_eq!(off, png.len(), "无尾随字节");
}

#[test]
fn rejects_mismatched_dimensions() {
    assert!(encode_rgba(0, 1, &[]).is_none(), "宽 0");
    assert!(encode_rgba(1, 0, &[]).is_none(), "高 0");
    assert!(encode_rgba(2, 2, &[0; 15]).is_none(), "缓冲区长度不符");
    assert!(encode_rgba(2, 2, &[0; 17]).is_none(), "缓冲区长度不符");
    assert!(encode_rgba(2, 2, &[0; 16]).is_some(), "长度正确则成功");
}

#[test]
fn length_and_distance_index_tables_cover_full_range() {
    assert_eq!(len_index(3), 0);
    assert_eq!(len_index(4), 1);
    assert_eq!(len_index(10), 7);
    assert_eq!(len_index(11), 8);
    assert_eq!(len_index(257), 27);
    assert_eq!(len_index(258), 28, "258 = 长度码 285（无额外位）");
    assert_eq!(dist_index(1), 0);
    assert_eq!(dist_index(2), 1);
    assert_eq!(dist_index(4), 3);
    assert_eq!(dist_index(5), 4);
    assert_eq!(dist_index(32768), 29, "最大距离");
}

#[test]
fn checksums_match_known_vectors() {
    assert_eq!(adler32(b""), 1, "空输入");
    assert_eq!(adler32(b"abc"), 0x024D_0127, "RFC 1950 示例值");
    // CRC-32："123456789" 的标准值 0xCBF43926（PNG/zip 同一多项式）。
    let mut crc = Crc32::new();
    crc.update(b"123456789");
    assert_eq!(crc.finish(), 0xCBF4_3926);
}
