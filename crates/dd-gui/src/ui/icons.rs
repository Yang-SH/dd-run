//! 图标：IconView 解析、纹理缓存、glyph/path 绘制。

use crate::app::PaletteApp;
use crate::state::PanelItem;
use crate::theme;
use dd_protocol::model::IconKind;
use eframe::egui;
use std::collections::HashMap;

/// 图标格边长/glyph 字号按密度档运行时传入（`theme::ListMetrics`；标准档
/// 锚点 = `theme::LIST_ICON_CELL` 24 / `LIST_GLYPH_PT` 20，原真机反馈
/// 2026-09-12 从 20×20 放大到 24×24）。F2 前为本模块常量，随 F2 上移。
/// path 图标解码失败时的占位 glyph（Segoe MDL2 "Page" U+E7C3；
/// 设计稿 04：加载失败回落占位 glyph）。
pub(crate) const PLACEHOLDER_GLYPH: char = '\u{E7C3}';

/// 列表行图标的**已解析**渲染形态（M5 批次 2）。
///
/// 在 `ScrollArea` 闭包之外统一解析（需要 `&mut self` 写纹理缓存与 `ctx`），
/// 闭包内只读借用本表渲染，避免借用冲突。
pub(crate) enum IconView {
    /// 无图标 / url（本态暂缓）：弱色占位 glyph（I1：与解码失败占位区分层级
    /// ——「本来就没有」用 text4 极弱色，「加载失败」走 Glyph 态 text2 色），
    /// 占满图标格保持各行对齐。
    Empty,
    /// glyph 码位文本（§8.6 glyph 值本身；path 解码失败回落占位 glyph 也走此态）。
    Glyph { text: String },
    /// 默认图标档（2026-12-11）：扩展发的字形码位命中宿主 Fluent 2 图标表
    /// （见 [`crate::ui::fluent`]）时改画官方图标位图，按主题 token tint 到
    /// 字形同色——比字形更贴近 Fluent 2，且不随系统图标字体版本漂移。
    Fluent { tex: egui::TextureHandle },
    /// path 本地文件解码成功后的纹理；`dark` = 图标本体偏暗（暗色主题下
    /// 需垫浅色圆角底，否则黑 glyph 贴暗背景不可见——真机反馈 ChatGPT 图标）。
    Texture {
        tex: egui::TextureHandle,
        dark: bool,
    },
}

/// 判断图标是否"本体偏暗"：不透明像素（α≥32）的 **max(r,g,b) 均值** < 90。
/// 全透明图（无有效像素）不算暗。纯函数，可无窗口单测。
/// 用 max 通道而非感知亮度：暗底可见性取决于最亮通道——饱和红（AMD，
/// max=224、感知亮度仅 ~60）在暗底上清晰可见，不该垫底；黑/深灰 glyph
/// （ChatGPT，max≈32）不可见，该垫底。
pub(crate) fn icon_is_dark(img: &egui::ColorImage) -> bool {
    let mut sum = 0u32;
    let mut n = 0u32;
    for px in &img.pixels {
        // ColorImage 存 unmultiplied RGBA
        let [r, g, b, a] = px.to_array();
        if a < 32 {
            continue;
        }
        sum += r.max(g).max(b) as u32;
        n += 1;
    }
    if n == 0 {
        return false;
    }
    (sum / n) < 90
}

/// path 图标读盘的**文件大小上限**（S-04，2026-09-23）。
///
/// 图标本体是 24–48 px 的小图，正常 PNG/ICO 远小于 64 KB；512 KB 已是极大宽松值。
/// 为什么需要：`icon.value` 完全由扩展响应决定（§8.6），加固前直接 `fs::read`
/// 整文件读入 → 不受信扩展给一个 10 GB 路径即可让宿主 OOM
/// （见 `docs/security-audit-2026-09-23.md` §4.3）。
const MAX_ICON_BYTES: u64 = 512 * 1024;

/// 图标解码的**尺寸上限**（宽/高各自，S-04）：超过即拒绝，不再分配像素缓冲。
///
/// 为什么需要：`image` 的默认 `Limits` 只限制总分配（512 MiB）、**不限尺寸**——
/// 一张 8000×8000 的 PNG（256 MB RGBA）会被完整解出，对图标格（≤ 24 px）纯属浪费
/// 且构成解压炸弹面。512 覆盖 256/512 px 高清图标，留足余量。
const MAX_ICON_DIM: u32 = 512;

/// 图标解码的**总分配上限**（S-04）：512×512×4 ≈ 1 MiB，限 16 MiB 足够容纳
/// 解码中间态，同时把单张图的分配面收在两个数量级以内。
const MAX_ICON_ALLOC: u64 = 16 * 1024 * 1024;

/// 读图标文件：**先看元数据后读内容**，超限/非普通文件直接拒绝（S-04）。
///
/// 与 `fs::read` 的差别在于：拒绝发生在**读盘之前**，故超大文件不产生任何分配。
fn read_icon_limited(path: &str) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_ICON_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

/// 解码 PNG/ICO 字节 → egui 颜色纹理数据（§8.6 path 图标）。
/// 独立函数便于无窗口单测（不依赖 egui Context）。
/// 失败返回 `None`——调用方回落占位 glyph（设计稿 04）。
///
/// S-04：解码前**显式收紧 `image::Limits`**（宽/高 ≤ [`MAX_ICON_DIM`]、
/// 总分配 ≤ [`MAX_ICON_ALLOC`]）——默认 `Limits` 只限分配不限尺寸，超大尺寸图仍会
/// 被完整解出。
pub(crate) fn decode_icon_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_ICON_DIM);
    limits.max_image_height = Some(MAX_ICON_DIM);
    limits.max_alloc = Some(MAX_ICON_ALLOC);
    reader.limits(limits);

    let img = reader.decode().ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    ))
}

impl PaletteApp {
    /// F8（2026-10-10）：只读图标解析（原 `resolve_icons` 的借用化重构，M5 批次 2 演进）——
    /// 参数改借用 `&PanelItem`（内部只读 `icon` 字段，从不拥有项数据），且**不写
    /// 缓存**：miss 项的读盘/解码产物收集进返回值 [`IconCacheWrites`]，由调用方在
    /// items 借用结束后经 [`Self::ingest_icon_writes`] 统一落盘。这样 `&self`
    /// 只读与调用方的 `items` 不可变借用共存合法（绘制段全借用的前提）。
    ///
    /// 缓存语义不变（M3/M5 口径）：
    /// - `glyph` → 原文直接渲染（图标字体已在 `setup_cjk_fonts` 装入字形回退链）；
    /// - `path` → 查 [`Self::icon_cache`]；未命中则读盘 + [`decode_icon_image`]；
    ///   读盘/解码失败 → 占位 glyph（[`PLACEHOLDER_GLYPH`]）+ 负缓存记档；
    /// - `url` → 留接口暂缓（M5 决策：不做网络下载），弱色占位 glyph（I1）；
    /// - 无 icon → 弱色占位 glyph（I1 修订设计稿 04：原「空列」改为占位符，
    ///   对齐不变、观感不再像「图标缺失」）。
    pub(crate) fn resolve_icons_readonly(
        &self,
        ctx: &egui::Context,
        items: &[(usize, &PanelItem)],
    ) -> (HashMap<usize, IconView>, IconCacheWrites) {
        let mut views = HashMap::new();
        let mut writes = IconCacheWrites::default();
        for (idx, item) in items {
            let Some(icon) = &item.icon else {
                continue;
            };
            let view = match icon.kind {
                IconKind::Glyph => {
                    // 默认图标档：单码位且命中 Fluent 表 → 画官方图标位图；
                    // 未命中（多码位串等）仍走字形，行为与旧版一致。占位 glyph
                    // 在这里不会出现——它在下面 path 分支直接构造成 `Glyph`。
                    let mapped = {
                        let mut it = icon.value.chars();
                        match (it.next(), it.next()) {
                            (Some(ch), None) => {
                                crate::ui::fluent::fluent_icon_for(ch).map(|bytes| (ch, bytes))
                            }
                            _ => None,
                        }
                    };
                    match mapped {
                        Some((ch, bytes)) => {
                            // 同帧常有多行同码位（窗口行整列同图标）：先查本帧
                            // 已建的纹理，避免同一张图重复解码 + 上传。
                            if let Some((_, tex)) = writes.fluent.iter().find(|(c, _)| *c == ch) {
                                IconView::Fluent { tex: tex.clone() }
                            } else if let Some(tex) = self.view.fluent_glyph_cache.get(&ch) {
                                IconView::Fluent { tex: tex.clone() }
                            } else {
                                match decode_icon_image(bytes) {
                                    Some(img) => {
                                        let tex = ctx.load_texture(
                                            format!("dd-fluent://{:04X}", ch as u32),
                                            img,
                                            egui::TextureOptions::LINEAR,
                                        );
                                        writes.fluent.push((ch, tex.clone()));
                                        IconView::Fluent { tex }
                                    }
                                    // 内置资产解码失败属实现缺陷，但不该让图标列消失：
                                    // 退回原字形（用户看到的仍是旧图标，不是空框）。
                                    None => IconView::Glyph {
                                        text: icon.value.clone(),
                                    },
                                }
                            }
                        }
                        None => IconView::Glyph {
                            text: icon.value.clone(),
                        },
                    }
                }
                IconKind::Path => {
                    if let Some((tex, dark)) = self.view.icon_cache.get(&icon.value) {
                        IconView::Texture {
                            tex: tex.clone(),
                            dark: *dark,
                        }
                    } else if self.view.icon_failed.contains(&icon.value) {
                        // 负缓存命中：读盘/解码已失败过，直接回落占位 glyph，
                        // 不再每帧重试（避免失败 eprintln 刷屏）。
                        IconView::Glyph {
                            text: PLACEHOLDER_GLYPH.to_string(),
                        }
                    } else {
                        match read_icon_limited(&icon.value)
                            .and_then(|bytes| decode_icon_image(&bytes))
                        {
                            Some(img) => {
                                let dark = icon_is_dark(&img);
                                let name = format!("dd-path-icon://{}", icon.value);
                                let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
                                // F8：缓存写收集后置（原在此处直接 &mut self 写入）
                                writes.cache.push((icon.value.clone(), (tex.clone(), dark)));
                                IconView::Texture { tex, dark }
                            }
                            None => {
                                writes.failed.push(icon.value.clone());
                                log::debug!(
                                    "[dd-gui] path 图标读盘/解码失败：{}（回落占位 glyph，本次会话不再重试）",
                                    icon.value
                                );
                                IconView::Glyph {
                                    text: PLACEHOLDER_GLYPH.to_string(),
                                }
                            }
                        }
                    }
                }
                // url：M5 决策"留接口暂缓"——不做网络下载/缓存，本态渲染空列
                IconKind::Url => IconView::Empty,
            };
            views.insert(*idx, view);
        }
        (views, writes)
    }

    /// F8：把只读解析阶段收集的缓存产物落盘（items 借用结束后调用，`&mut self`）。
    /// 语义与原 `resolve_icons` 的即时写入一致（cache 正缓存 / failed 负缓存）。
    pub(crate) fn ingest_icon_writes(&mut self, writes: IconCacheWrites) {
        for (key, entry) in writes.cache {
            self.view.icon_cache.insert(key, entry);
        }
        for key in writes.failed {
            self.view.icon_failed.insert(key);
        }
        for (ch, tex) in writes.fluent {
            self.view.fluent_glyph_cache.insert(ch, tex);
        }
    }
}

/// F8：[`PaletteApp::resolve_icons_readonly`] 收集的缓存写（借用段内不可
/// `&mut self`，故先收集、借用结束后由 [`PaletteApp::ingest_icon_writes`] 统一写入）。
#[derive(Default)]
pub(crate) struct IconCacheWrites {
    /// 正缓存：路径 → (纹理, 是否深色)
    cache: Vec<(String, (egui::TextureHandle, bool))>,
    /// 负缓存：读盘/解码失败过的路径（本会话不再重试）
    failed: Vec<String>,
    /// 默认图标档：码位 → 已建纹理（每码位只解码一次）
    fluent: Vec<(char, egui::TextureHandle)>,
}

impl IconCacheWrites {
    /// 本帧新建的默认图标纹理数（用例核对「每码位只建一次 / 缓存命中不再建」）。
    #[cfg(test)]
    pub(crate) fn fluent_textures_created(&self) -> usize {
        self.fluent.len()
    }

    /// 本帧待落盘的 path 图标写数（正缓存, 负缓存）——用例核对「二次解析不再读盘」。
    #[cfg(test)]
    pub(crate) fn path_writes_created(&self) -> (usize, usize) {
        (self.cache.len(), self.failed.len())
    }
}

/// 渲染列表行图标单元格（边长 `m.icon_cell`，行首固定列，垂直居中）。
/// - `None` / [`IconView::Empty`]：弱色占位 glyph（I1：保持图标列对齐，观感
///   为「本来就没有」，与解码失败的 text2 占位区分层级）；
/// - [`IconView::Glyph`]：码位文本（图标字体渲染，I2：text2 次级色——与彩色
///   path 图标视觉重量对齐；已核 091c765 visuals.weak_text_color = text2，
///   本处显式取 token，行为等价）；
/// - [`IconView::Texture`]：纹理贴满图标格（UV 缩放，不裁剪、不变形）。
pub(crate) fn draw_icon_cell(ui: &mut egui::Ui, icon: Option<&IconView>, m: theme::ListMetrics) {
    let p = theme::Palette::of(ui.visuals().dark_mode);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(m.icon_cell, m.icon_cell), egui::Sense::hover());
    match icon {
        None | Some(IconView::Empty) => {
            // I-05：无图标占位 = 20px 圆角方框描边（text4），不再用 E7C3
            // 文档 glyph 冒充图标。
            let s = 20.0;
            let box_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(s, s));
            ui.painter().rect_stroke(
                box_rect,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, p.text4),
                egui::StrokeKind::Inside,
            );
        }
        Some(IconView::Glyph { text }) => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(m.glyph_pt),
                p.text2,
            );
        }
        Some(IconView::Fluent { tex }) => {
            // 默认图标位图：按图标格边长绘制——Fluent 24 格自带 2px 内边距，
            // 铺满 24 格后内容约 20px，与 20pt 字形的光学大小对齐（按 20 画会
            // 比同排字形小一圈）。tint 取 text2（与字形同 token），故亮/暗/高
            // 对比主题自动跟随，无需额外深色底（资产是白色单色，不是彩色图标）。
            let side = m.icon_cell;
            let r = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), r, uv, p.text2);
        }
        Some(IconView::Texture { tex, dark }) => {
            // 暗色主题 + 暗色本体图标：垫浅色圆角底（ueli/Start 菜单式白底 tile），
            // 否则黑 glyph 贴暗背景不可见（真机反馈 ChatGPT 图标）。亮色主题不需要
            // （浅底上深 glyph 本就清晰）。底比图标区外扩 2px、圆角 4，贴近 Fluent。
            if *dark && ui.visuals().dark_mode {
                let bg = egui::Rect::from_center_size(
                    rect.center(),
                    egui::vec2(m.icon_cell + 2.0, m.icon_cell + 2.0),
                );
                ui.painter().rect_filled(
                    bg,
                    egui::CornerRadius::same(4),
                    egui::Color32::from_rgb(0xf5, 0xf5, 0xf5),
                );
            }
            // uv = 全图 [0,1]×[0,1]；大于图标格的原图由渲染缩放，不做预缩放
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), rect, uv, egui::Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── 暗色图标检测（真机反馈 2026-09-04：ChatGPT 黑 glyph 暗主题不可见） ──

    fn solid_image(r: u8, g: u8, b: u8, a: u8) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied(
            [4, 4],
            &[
                r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a,
                r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a, r, g, b, a,
                r, g, b, a, r, g, b, a,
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
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60,
        0x60, 0x60, 0xf8, 0x0f, 0x00, 0x01, 0x04, 0x01, 0x00, 0x5f, 0xe5, 0xc3, 0x4b, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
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
        let png =
            dd_ext::png::encode_rgba(MAX_ICON_DIM, MAX_ICON_DIM, &rgba).expect("编码器应成功");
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
}
