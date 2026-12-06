//! 窗口定位：光标所在显示器工作区与唤起居中。

use crate::app::PaletteApp;
use eframe::egui;

#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct TargetWorkArea {
    work: (f32, f32, f32, f32),
    ppp: f32,
}

#[cfg(any(windows, test))]
fn logical_work_size(work: (f32, f32, f32, f32), ppp: f32) -> (f32, f32) {
    let ppp = ppp.max(0.5);
    ((work.2 - work.0) / ppp, (work.3 - work.1) / ppp)
}

#[cfg(any(windows, test))]
fn physical_window_size(target: (f32, f32), ppp: f32) -> (f32, f32) {
    let ppp = ppp.max(0.5);
    (target.0 * ppp, target.1 * ppp)
}

#[cfg(any(windows, test))]
fn centered_position(work: (f32, f32, f32, f32), win_w: f32, win_h: f32) -> (f32, f32) {
    let work_w = (work.2 - work.0).max(0.0);
    let work_h = (work.3 - work.1).max(0.0);
    (
        work.0 + (work_w - win_w) * 0.5,
        work.1 + (work_h - win_h) * 0.5,
    )
}

#[cfg(any(windows, test))]
fn viewport_position(physical: (f32, f32), window_ppp: f32) -> (f32, f32) {
    let window_ppp = window_ppp.max(0.5);
    (physical.0 / window_ppp, physical.1 / window_ppp)
}

#[cfg(windows)]
fn target_work_area_at(point: (i32, i32), fallback_ppp: f32) -> Option<TargetWorkArea> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    let monitor = unsafe {
        MonitorFromPoint(
            POINT {
                x: point.0,
                y: point.1,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    };
    if monitor.is_null() {
        log::debug!("[dd-gui] 窗口定位：MonitorFromPoint 无结果，保持原位显示");
        return None;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        log::warn!("[dd-gui] 窗口定位：GetMonitorInfoW 失败，保持原位显示");
        return None;
    }
    let mut dpi_x = 0u32;
    let mut dpi_y = 0u32;
    let hr = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let ppp = if hr >= 0 && dpi_x > 0 && dpi_y > 0 {
        ((dpi_x + dpi_y) as f32 / 2.0) / 96.0
    } else {
        log::debug!("[dd-gui] 窗口定位：GetDpiForMonitor 失败，回落当前窗口 ppp");
        fallback_ppp.max(0.5)
    };
    Some(TargetWorkArea {
        work: (
            info.rcWork.left as f32,
            info.rcWork.top as f32,
            info.rcWork.right as f32,
            info.rcWork.bottom as f32,
        ),
        ppp,
    })
}

#[cfg(windows)]
fn cursor_target_work_area(fallback_ppp: f32) -> Option<TargetWorkArea> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut point = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut point) } == 0 {
        log::warn!("[dd-gui] 窗口定位：GetCursorPos 失败，保持原位显示");
        return None;
    }
    target_work_area_at((point.x, point.y), fallback_ppp)
}

impl PaletteApp {
    /// 光标所在显示器工作区的逻辑尺寸；换算使用目标屏 DPI。
    #[cfg(windows)]
    pub(crate) fn cursor_work_area(&self, ctx: &egui::Context) -> Option<(f32, f32)> {
        let target = cursor_target_work_area(ctx.pixels_per_point())?;
        Some(logical_work_size(target.work, target.ppp))
    }

    /// 非 Windows 占位：取不到工作区，返回 `None`。
    #[cfg(not(windows))]
    pub(crate) fn cursor_work_area(&self, _ctx: &egui::Context) -> Option<(f32, f32)> {
        None
    }

    /// 以目标屏 DPI 换算窗口物理尺寸，再用当前窗口 ppp 转换 egui 逻辑位置。
    #[cfg(windows)]
    pub(crate) fn center_on_cursor(&self, ctx: &egui::Context, target: (f32, f32)) {
        let window_ppp = ctx.pixels_per_point().max(0.5);
        let Some(area) = cursor_target_work_area(window_ppp) else {
            return;
        };
        let (win_w, win_h) = physical_window_size(target, area.ppp);
        let (cx, cy) = centered_position(area.work, win_w, win_h);
        let (x, y) = viewport_position((cx, cy), window_ppp);
        log::debug!(
            "[dd-gui] 唤起居中：目标屏 ppp={:.2} 窗口 ppp={:.2} 工作区={:?} 目标={}x{} → ({}, {})",
            area.ppp,
            window_ppp,
            area.work,
            target.0,
            target.1,
            x,
            y
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }

    /// 非 Windows 占位：退化为 egui 自带当前屏居中。
    #[cfg(not(windows))]
    pub(crate) fn center_on_cursor(&self, ctx: &egui::Context, _target: (f32, f32)) {
        if let Some(cmd) = egui::ViewportCommand::center_on_screen(ctx) {
            ctx.send_viewport_cmd(cmd);
        }
    }
}

#[cfg(test)]
mod tests {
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
}
