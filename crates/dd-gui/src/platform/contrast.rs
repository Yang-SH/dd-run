//! A-06（fluent2-ui-remediation-plan.md）：Windows 高对比度方案检测与系统色读取。
//!
//! 启动时检测一次：`SPI_GETHIGHCONTRAST` 判定开关，`GetSysColor` 取中性面
//! （Window / WindowText / ButtonFace / GrayText）与系统高亮对（Highlight /
//! HighlightText）。运行期切换由 `app::ui` 的 1Hz 轮询热刷新（见
//! `PaletteApp::update`），无需重启。
//!
//! 失败/未开启一律返回 `None`，调用方保持常规亮/暗主题。

use crate::theme::HcColors;

/// 系统是否处于高对比度模式；是则返回其关键系统色。
#[cfg(windows)]
pub fn high_contrast_colors() -> Option<HcColors> {
    use eframe::egui::Color32;
    use windows_sys::Win32::Graphics::Gdi::{
        GetSysColor, COLOR_BTNFACE, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
        COLOR_WINDOW, COLOR_WINDOWTEXT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST};

    /// Win32 `HIGHCONTRASTW` 的等价布局（`Win32_UI_Accessibility` 特性未启用，
    /// 避免为一次查询扩大 windows-sys 特性面；字段序与 ABI 一致）。
    #[repr(C)]
    struct HighContrastW {
        cb_size: u32,
        flags: u32,
        default_scheme: *mut u16,
    }

    /// `HCF_HIGHCONTRASTON`
    const HCF_HIGHCONTRAST_ON: u32 = 0x0000_0001;

    let mut hc = HighContrastW {
        cb_size: std::mem::size_of::<HighContrastW>() as u32,
        flags: 0,
        default_scheme: std::ptr::null_mut(),
    };
    // SAFETY：pvParam 指向本地 `HighContrastW`（cbSize 已填）；uiParam 传结构
    // 大小；fWinIni=0 表示纯查询，不写回系统设置。
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cb_size,
            (&mut hc) as *mut HighContrastW as *mut core::ffi::c_void,
            0,
        )
    };
    if ok == 0 || (hc.flags & HCF_HIGHCONTRAST_ON) == 0 {
        return None;
    }
    // COLORREF = 0x00BBGGRR。
    let sys = |index: i32| -> Color32 {
        let v = unsafe { GetSysColor(index) };
        Color32::from_rgb(
            (v & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            ((v >> 16) & 0xff) as u8,
        )
    };
    Some(HcColors {
        window: sys(COLOR_WINDOW),
        window_text: sys(COLOR_WINDOWTEXT),
        highlight: sys(COLOR_HIGHLIGHT),
        highlight_text: sys(COLOR_HIGHLIGHTTEXT),
        button_face: sys(COLOR_BTNFACE),
        gray_text: sys(COLOR_GRAYTEXT),
    })
}

/// 非 Windows：无系统 HC 概念，恒为常规主题。
#[cfg(not(windows))]
pub fn high_contrast_colors() -> Option<HcColors> {
    None
}

#[cfg(test)]
mod tests {
    /// A-06：查询可重复调用且无副作用（Windows 腿实际走 FFI；常规桌面应返回 None）。
    #[test]
    fn high_contrast_query_is_repeatable() {
        let a = super::high_contrast_colors();
        let b = super::high_contrast_colors();
        assert_eq!(a, b, "同一会话内 HC 查询结果应稳定");
    }
}
