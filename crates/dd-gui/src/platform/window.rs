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

/// 工作区 + 逻辑尺寸 → 物理窗口矩形（纯函数，热键线程与 UI 线程同一口径）。
///
/// 调用点只有 Windows 的 `target_rect` / `center_on_cursor`；非 Windows 下
/// 本文件按 `cfg(any(windows, test))` 只在测试里编译出来，故这里压掉 `dead_code`
/// （不给整段加 `cfg(windows)`：单测要跨平台覆盖这段纯几何）。
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
fn rect_at_area(area: TargetWorkArea, logical: (f32, f32)) -> (i32, i32, i32, i32) {
    let (w_px, h_px) = physical_window_size(logical, area.ppp);
    let (x, y) = centered_position(area.work, w_px, h_px);
    let xi = x.round() as i32;
    let yi = y.round() as i32;
    (
        xi,
        yi,
        xi + w_px.round().max(1.0) as i32,
        yi + h_px.round().max(1.0) as i32,
    )
}

/// 光标点 + 逻辑尺寸 → 目标屏居中的物理窗口矩形。
///
/// 热键线程（快速路径定位）与 UI 线程（fallback 定位）**必须**共用本函数，
/// 否则出现"快速路径按 A 口径放、show() 又按 B 口径搬"的抖动（方案 D5）。
#[cfg(windows)]
pub fn target_rect(
    cursor: (i32, i32),
    logical: (f32, f32),
    fallback_ppp: f32,
) -> Option<(i32, i32, i32, i32)> {
    target_work_area_at(cursor, fallback_ppp).map(|area| rect_at_area(area, logical))
}

#[cfg(not(windows))]
pub fn target_rect(
    _cursor: (i32, i32),
    _logical: (f32, f32),
    _fallback_ppp: f32,
) -> Option<(i32, i32, i32, i32)> {
    None
}

/// 当前鼠标位置（屏幕物理坐标）；失败返回 `None`。
#[cfg(windows)]
pub fn cursor_point() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut point = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut point) } != 0).then_some((point.x, point.y))
}

#[cfg(not(windows))]
pub fn cursor_point() -> Option<(i32, i32)> {
    None
}

/// 跨线程移动窗口（方案 §6.6）：`SWP_ASYNCWINDOWPOS` 必带——调用方是热键
/// 线程、窗口归 UI 线程所有；UI 线程处于原生拖拽/缩放模态循环时，同步
/// `SetWindowPos` 会跨线程阻塞（甚至死锁），异步标志让系统排队后立即返回。
#[cfg(windows)]
pub fn place_window(hwnd: isize, rect: (i32, i32, i32, i32)) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    };
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            std::ptr::null_mut(),
            rect.0,
            rect.1,
            (rect.2 - rect.0).max(1),
            (rect.3 - rect.1).max(1),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        ) != 0
    }
}

#[cfg(not(windows))]
pub fn place_window(_hwnd: isize, _rect: (i32, i32, i32, i32)) -> bool {
    false
}

/// 当前窗口矩形（屏幕物理坐标，`GetWindowRect`）。跨线程只读，安全。
#[cfg(windows)]
pub fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let mut rect: RECT = unsafe { std::mem::zeroed() };
    (unsafe { GetWindowRect(hwnd as HWND, &mut rect) } != 0).then_some((
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
    ))
}

#[cfg(not(windows))]
pub fn window_rect(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    None
}

/// 跨线程定位并**确认落地**（最多等 `budget_ms`）。
///
/// `SetWindowPos(SWP_ASYNCWINDOWPOS)` 只是排队给窗口所属线程（§6.6 的防死锁
/// 要求），返回时位置/尺寸可能还没生效。快速路径在 cloak off 之后立刻就会被
/// DWM 合成，若此刻位置还是旧的，用户会看到面板先出现在上一次的位置再跳。
/// 这里以毫秒级预算轮询 `GetWindowRect`：落地即返回 true；超预算说明 UI 线程
/// 正卡在原生模态循环里，调用方应保持 cloak on 交回 fallback（宁慢不脏）。
#[cfg(windows)]
pub fn place_window_verified(hwnd: isize, rect: (i32, i32, i32, i32), budget_ms: u32) -> bool {
    let want_w = (rect.2 - rect.0).max(1);
    let want_h = (rect.3 - rect.1).max(1);
    let matches = |got: (i32, i32, i32, i32)| {
        (got.0 - rect.0).abs() <= 1
            && (got.1 - rect.1).abs() <= 1
            && (got.2 - got.0 - want_w).abs() <= 1
            && (got.3 - got.1 - want_h).abs() <= 1
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(budget_ms as u64);
    loop {
        let _ = place_window(hwnd, rect);
        if window_rect(hwnd).is_some_and(matches) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            log::warn!(
                "[dd-gui] 快速路径：窗口定位 {budget_ms}ms 内未落地 → 保持 cloak，交 fallback"
            );
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[cfg(not(windows))]
pub fn place_window_verified(_hwnd: isize, _rect: (i32, i32, i32, i32), _budget_ms: u32) -> bool {
    false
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
    let Some(point) = cursor_point() else {
        log::warn!("[dd-gui] 窗口定位：GetCursorPos 失败，保持原位显示");
        return None;
    };
    target_work_area_at(point, fallback_ppp)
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
        // 与热键线程同一个矩形函数（方案 D5）：两处口径必须完全一致。
        let rect = rect_at_area(area, target);
        let (x, y) = viewport_position((rect.0 as f32, rect.1 as f32), window_ppp);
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
