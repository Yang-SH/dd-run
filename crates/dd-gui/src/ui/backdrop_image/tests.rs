use super::*;
use crate::settings::BgImageFit;

fn uv(fit: BgImageFit, sw: f32, sh: f32, dw: f32, dh: f32) -> [[f32; 2]; 2] {
    backdrop_uv(fit, (sw, sh), (dw, dh))
}

#[test]
fn t9_uv_stretch_is_full_and_degenerate_falls_back_full() {
    assert_eq!(
        uv(BgImageFit::Stretch, 1920.0, 1080.0, 800.0, 600.0),
        [[0.0, 0.0], [1.0, 1.0]],
        "Stretch = UV 全域"
    );
    assert_eq!(
        uv(BgImageFit::Fill, 0.0, 100.0, 800.0, 600.0),
        [[0.0, 0.0], [1.0, 1.0]],
        "源宽 0（防御）→ 全域"
    );
    assert_eq!(
        uv(BgImageFit::Fill, 100.0, 100.0, 0.0, 0.0),
        [[0.0, 0.0], [1.0, 1.0]],
        "目标尺寸 0（防御）→ 全域"
    );
}

#[test]
fn t9_uv_fill_crops_horizontally_when_source_wider() {
    // 源 16:9、目标 4:3 → 源更宽 → 水平居中裁：可见宽 = (4/3)/(16/9) = 0.75
    let [[u0, v0], [u1, v1]] = uv(BgImageFit::Fill, 1920.0, 1080.0, 800.0, 600.0);
    assert_eq!(v0, 0.0);
    assert_eq!(v1, 1.0, "垂直不裁");
    assert!((u0 - 0.125).abs() < 1e-6, "u0 居中裁 12.5%，得 {u0}");
    assert!((u1 - 0.875).abs() < 1e-6, "u1 得 {u1}");
    // resize 方向回归：目标变宽（16:9 同比）→ 无裁剪
    let [[u0, v0], [u1, v1]] = uv(BgImageFit::Fill, 1920.0, 1080.0, 1280.0, 720.0);
    assert!(
        (u0 - v0).abs() < 1e-6 && (u1 - 1.0).abs() < 1e-6 && (v1 - 1.0).abs() < 1e-6,
        "同比 Fill = 无裁剪"
    );
}

#[test]
fn t9_uv_fill_crops_vertically_when_source_taller() {
    // 源 4:3、目标 16:9 → 源更高 → 垂直居中裁：可见高 = (4/3)/(16/9) = 0.75
    let [[u0, v0], [u1, v1]] = uv(BgImageFit::Fill, 800.0, 600.0, 1280.0, 720.0);
    assert_eq!(u0, 0.0);
    assert_eq!(u1, 1.0, "水平不裁");
    assert!((v0 - 0.125).abs() < 1e-6, "v0 居中裁 12.5%，得 {v0}");
    assert!((v1 - 0.875).abs() < 1e-6, "v1 得 {v1}");
}

/// 解码健壮性：垃圾字节 / 截断 PNG → None；合法小 PNG → 尺寸正确且
/// 超限缩略生效。PNG 由 `image` 编码器现做（零 fixture 依赖）。
#[test]
fn t9_decode_tolerates_garbage_and_thumbnails_oversize() {
    assert!(decode_backdrop_image(b"not an image").is_none());
    assert!(decode_backdrop_image(&[]).is_none());
    // 合法 PNG（4×3 红块）
    let small = image::DynamicImage::new_rgb8(4, 3);
    let mut buf = std::io::Cursor::new(Vec::new());
    small
        .write_to(&mut buf, image::ImageFormat::Png)
        .expect("png encode");
    let decoded = decode_backdrop_image(buf.get_ref()).expect("合法 PNG 可解码");
    assert_eq!(decoded.size, [4, 3]);
    // 超限缩略：4096×4096 → 最长边 ≤ TEX_MAX_SIDE
    let big = image::DynamicImage::new_rgb8(4096, 4096);
    let mut buf = std::io::Cursor::new(Vec::new());
    big.write_to(&mut buf, image::ImageFormat::Png)
        .expect("png encode");
    let thumb = decode_backdrop_image(buf.get_ref()).expect("超限 PNG 缩略后解码");
    assert!(
        thumb.size[0].max(thumb.size[1]) <= TEX_MAX_SIDE as usize,
        "缩略后最长边 ≤ {TEX_MAX_SIDE}，得 {:?}",
        thumb.size
    );
}
