use super::*;

#[test]
fn p1_17_mixed_dpi_geometry_uses_target_and_window_scales_separately() {
    let work = (-1920.0, 0.0, 0.0, 1080.0);
    assert_eq!(logical_work_size(work, 2.0), (960.0, 540.0));
    assert_eq!(physical_window_size((650.0, 440.0), 2.0), (1300.0, 880.0));
    let centered = centered_position(work, 1300.0, 880.0);
    assert_eq!(centered, (-1610.0, 100.0));
    assert_eq!(viewport_position(centered, 1.0), (-1610.0, 100.0));
    assert_eq!(viewport_position(centered, 1.25), (-1288.0, 80.0));
}

#[test]
fn p1_17_default_center_baseline_is_unchanged() {
    let work = (0.0, 0.0, 2880.0, 1800.0);
    let (win_w, win_h) = physical_window_size((650.0, 440.0), 1.5);
    let centered = centered_position(work, win_w, win_h);
    assert_eq!(centered, (952.5, 570.0));
    assert_eq!(viewport_position(centered, 1.5), (635.0, 380.0));
}

#[cfg(windows)]
#[test]
fn p1_17_primary_monitor_dpi_query_returns_usable_work_area() {
    let target = target_work_area_at((0, 0), 1.0).expect("主屏工作区可查询");
    assert!(target.ppp >= 1.0);
    assert!(logical_work_size(target.work, target.ppp).0 > 0.0);
    assert!(logical_work_size(target.work, target.ppp).1 > 0.0);
}
