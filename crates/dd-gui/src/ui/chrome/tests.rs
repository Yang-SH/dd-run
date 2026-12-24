use super::{current_screen_rect, edge_zone, resize_press_anchor};
use eframe::egui::{pos2, vec2, Context, CursorIcon, RawInput, Rect, ResizeDirection as D};

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 460.0))
}

#[test]
fn edge_segments_only_within_edge_band() {
    let r = screen();
    let cases = [
        (pos2(3.0, 230.0), D::West),
        (pos2(557.0, 230.0), D::East),
        (pos2(280.0, 3.0), D::North),
        (pos2(280.0, 457.0), D::South),
    ];
    for (pos, dir) in cases {
        assert_eq!(edge_zone(r, pos).unwrap().0, dir, "{pos:?}");
    }
    // EDGE(6) 与 CORNER(12) 之间的单轴带 = 非热区（边只认 6px）
    assert_eq!(edge_zone(r, pos2(8.0, 230.0)), None);
    assert_eq!(edge_zone(r, pos2(280.0, 8.0)), None);
}

#[test]
fn corner_zones_win_over_edges() {
    let r = screen();
    let cases = [
        (pos2(3.0, 3.0), D::NorthWest),
        (pos2(557.0, 3.0), D::NorthEast),
        (pos2(3.0, 457.0), D::SouthWest),
        (pos2(557.0, 457.0), D::SouthEast),
        // 距角 <12 但距边 >6（如 (9,9)）：仍在 CORNER 角带内 → 角生效
        (pos2(9.0, 9.0), D::NorthWest),
    ];
    for (pos, dir) in cases {
        assert_eq!(edge_zone(r, pos).unwrap().0, dir, "{pos:?}");
    }
}

/// v4.17 回归：按下帧的判定锚点必须是**按下点**，不是同帧已移动到的
/// 指针位置——否则「边缘起手 + 快速拖动」会被判成内部按下而不缩放
/// （2026-12-06 真机走查登记项）。
#[test]
fn resize_press_anchor_prefers_press_origin_on_press_frame() {
    let edge = pos2(557.0, 230.0); // 距右边缘 3 px，在 6 px 热区内
    let dragged_inside = pos2(500.0, 230.0);
    assert_eq!(
        resize_press_anchor(true, Some(edge), dragged_inside),
        edge,
        "按下帧用按下点"
    );
    assert_eq!(
        resize_press_anchor(false, Some(edge), dragged_inside),
        dragged_inside,
        "非按下帧跟实时指针"
    );
    assert_eq!(
        resize_press_anchor(true, None, dragged_inside),
        dragged_inside,
        "缺 origin 时回退实时指针（不 panic）"
    );
    let r = screen();
    let anchored = resize_press_anchor(true, Some(edge), dragged_inside);
    assert_eq!(edge_zone(r, anchored).unwrap().0, D::East);
    assert_eq!(edge_zone(r, dragged_inside), None, "移动后的点已不在热区");
}

#[test]
fn interior_and_outside_are_none() {
    let r = screen();
    assert_eq!(edge_zone(r, pos2(280.0, 230.0)), None, "内部非热区");
    assert_eq!(edge_zone(r, pos2(-1.0, 230.0)), None, "窗外左侧");
    assert_eq!(edge_zone(r, pos2(280.0, 461.0)), None, "窗外下方");
}

#[test]
fn cursor_icons_match_directions() {
    let r = screen();
    assert_eq!(
        edge_zone(r, pos2(3.0, 230.0)).unwrap().1,
        CursorIcon::ResizeWest
    );
    assert_eq!(
        edge_zone(r, pos2(3.0, 3.0)).unwrap().1,
        CursorIcon::ResizeNorthWest
    );
    assert_eq!(
        edge_zone(r, pos2(557.0, 3.0)).unwrap().1,
        CursorIcon::ResizeNorthEast
    );
}

/// R-01：`raw.screen_rect` 有值时辅助函数优先取 `raw`（防语义漂移）。
#[test]
fn r01_screen_rect_prefers_raw() {
    let ctx = Context::default();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 460.0));
    ctx.begin_pass(RawInput {
        screen_rect: Some(rect),
        ..Default::default()
    });
    assert_eq!(current_screen_rect(&ctx), rect);
}

/// R-01：最小化帧 egui-winit 将 `raw.screen_rect` 置 `None` →
/// 回落本帧已解析矩形（上一帧值），不 panic。
#[test]
fn r01_screen_rect_fallback_raw_none() {
    let ctx = Context::default();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 460.0));
    // 正常帧：screen_rect 有值
    ctx.begin_pass(RawInput {
        screen_rect: Some(rect),
        ..Default::default()
    });
    // 测试上下文无渲染器，帧输出（纹理增量）显式丢弃
    ctx.end_pass().textures_delta.clear();
    // 最小化帧：screen_rect = None → 回落上一帧已解析矩形
    ctx.begin_pass(RawInput {
        screen_rect: None,
        ..Default::default()
    });
    assert_eq!(current_screen_rect(&ctx), rect);
}
