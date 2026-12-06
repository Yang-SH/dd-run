//! A-07（fluent2-ui-remediation-plan.md）：系统「减少动画」偏好。
//!
//! Windows 无障碍设置「动画效果」关闭时，`SPI_GETCLIENTAREAANIMATION`
//! 返回 0。界面动效 = 设置开关 **且** 系统允许，二者任一关闭都不播放
//! 过渡/骨架/轮询重绘。

/// 系统是否允许界面动画（查询失败时按允许处理，保持既有行为）。
#[cfg(windows)]
pub fn system_animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut enabled: i32 = 1;
    // SAFETY：pvparam 指向本地 i32；uiParam 取 0、fWinIni 取 0 表示纯查询，
    // 不写回系统设置；返回值仅用于判断查询是否成功。
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled) as *mut i32 as *mut core::ffi::c_void,
            0,
        )
    };
    if ok == 0 {
        log::debug!("SPI_GETCLIENTAREAANIMATION 查询失败，按允许动画处理");
        true
    } else {
        enabled != 0
    }
}

#[cfg(not(windows))]
pub fn system_animations_enabled() -> bool {
    true
}

#[cfg(test)]
mod tests {
    /// A-07：本机查询必须可重复调用且无副作用（Windows 腿实际走 FFI）。
    #[test]
    fn system_animations_query_is_repeatable() {
        let a = super::system_animations_enabled();
        let b = super::system_animations_enabled();
        assert_eq!(a, b, "同一会话内查询结果应稳定");
    }
}
