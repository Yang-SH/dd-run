use super::*;

/// 分组标题圆点后缩进随密度档图标格联动：标准 30 / 紧凑 26 / 宽松 34。
#[test]
fn group_header_label_gap_follows_icon_cell() {
    assert_eq!(group_header_label_gap(crate::theme::LIST_ICON_CELL), 30.0);
    assert_eq!(group_header_label_gap(20.0), 26.0);
    assert_eq!(group_header_label_gap(28.0), 34.0);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

/// 箭头贴在弹层朝向锚点的那条边，且尖角向外伸出一个 `TOOLTIP_ARROW_H`。
#[test]
fn tooltip_arrow_points_at_the_anchor_on_all_four_sides() {
    let anchor = rect(100.0, 100.0, 20.0, 20.0); // 中心 (110,110)

    // 弹层在下方：贴顶边、朝上
    let below = rect(60.0, 124.0, 120.0, 40.0);
    let (side, pts) = tooltip_arrow(below, anchor);
    assert_eq!(side, TooltipSide::Below);
    assert!((pts[0].y - (below.top() - TOOLTIP_ARROW_H)).abs() < 0.01);
    assert!((pts[0].x - 110.0).abs() < 0.01, "按锚点中心对齐");
    assert!((pts[1].y - below.top()).abs() < 0.01);

    // 弹层在上方：贴底边、朝下
    let above = rect(60.0, 40.0, 120.0, 40.0);
    let (side, pts) = tooltip_arrow(above, anchor);
    assert_eq!(side, TooltipSide::Above);
    assert!((pts[2].y - (above.bottom() + TOOLTIP_ARROW_H)).abs() < 0.01);
    assert!((pts[0].y - above.bottom()).abs() < 0.01);

    // 弹层在右侧：贴左边、朝左
    let right = rect(150.0, 90.0, 120.0, 40.0);
    let (side, pts) = tooltip_arrow(right, anchor);
    assert_eq!(side, TooltipSide::Right);
    assert!((pts[0].x - (right.left() - TOOLTIP_ARROW_H)).abs() < 0.01);
    assert!((pts[0].y - 110.0).abs() < 0.01);

    // 弹层在左侧：贴右边、朝右
    let left = rect(-40.0, 90.0, 120.0, 40.0);
    let (side, pts) = tooltip_arrow(left, anchor);
    assert_eq!(side, TooltipSide::Left);
    assert!((pts[2].x - (left.right() + TOOLTIP_ARROW_H)).abs() < 0.01);
}

/// 锚点靠近弹层边角时三角必须留在直边上（不得压进圆角），且整枚三角
/// 都在弹层横向范围内。
#[test]
fn tooltip_arrow_clamps_inside_the_rounded_edge() {
    let popup = rect(0.0, 200.0, 200.0, 40.0);
    // 锚点远在弹层上方偏左：主轴是纵向（弹层在下），横向需夹紧
    let anchor = rect(-60.0, -100.0, 20.0, 20.0);
    let (side, pts) = tooltip_arrow(popup, anchor);
    assert_eq!(side, TooltipSide::Below);
    assert!(pts.iter().all(|p| p.x >= popup.left()));
    assert!(pts.iter().all(|p| p.x <= popup.right()));
    assert!(
        (pts[0].x - (popup.left() + 4.0 + TOOLTIP_ARROW_W / 2.0)).abs() < 0.01,
        "夹紧到圆角内侧：{}",
        pts[0].x
    );
}

/// R-27 回归（2026-12-07 闪退）：单行 Fluent tooltip 盒高 26（16 行高 +
/// 6/4 内边距），侧向摆放时旧口径按 `4 + 12` 内缩 → `min > max`，
/// `f32::clamp` panic（panic.log 实录 min=484 max=478）。这里锁死两侧
/// 摆放都不得 panic，且三角底边仍在可见边上。
#[test]
fn tooltip_arrow_tolerates_single_line_popup() {
    let popup_h = 26.0; // 16 行高 + 上下 6/4 内边距
    let anchor = rect(500.0, 462.0, 20.0, 20.0); // 中心 (510,472)

    // 弹层在右侧：主轴横向 → 纵向夹紧（旧代码在此 panic）
    let right = rect(530.0, 468.0, 120.0, popup_h);
    let (side, pts) = tooltip_arrow(right, anchor);
    assert_eq!(side, TooltipSide::Right);
    assert!(pts.iter().all(|p| p.y >= right.top() - 0.01));
    assert!(pts.iter().all(|p| p.y <= right.bottom() + 0.01));

    // 弹层在左侧：同样走纵向夹紧
    let left = rect(330.0, 468.0, 120.0, popup_h);
    let (side, pts) = tooltip_arrow(left, anchor);
    assert_eq!(side, TooltipSide::Left);
    assert!(pts.iter().all(|p| p.y >= left.top() - 0.01));
    assert!(pts.iter().all(|p| p.y <= left.bottom() + 0.01));

    // 极端窄条（两轴都短于两倍内缩）：退回中心，同样不得 panic
    let sliver = rect(500.0, 468.0, 16.0, 16.0);
    let (_, pts) = tooltip_arrow(sliver, anchor);
    assert!(pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
}
