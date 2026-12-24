//! 系统副作用：字体加载、窗口居中定位、UAC 提权、资源管理器定位。
//!
//! 拆分自原 main.rs（docs/refactor-layering-plan.md 方案 1），方法体逐字未改。

/// 热键捕获的低级键盘钩子（2026-09-29 B 方案：Win 键可录 + 开始菜单不弹）。
pub mod capture_hook;

mod autostart;
mod cursor;
mod dwm;
mod fonts;
mod lang;
mod paths;
mod shell;
mod single_instance;
mod window;

mod animation;
mod contrast;

pub use animation::system_animations_enabled;
pub use autostart::set_autostart;
pub use contrast::high_contrast_colors;
pub use cursor::{MouseHideScope, CURSOR_IDLE_HIDE};
pub use dwm::{
    activate_window, apply_system_backdrop, apply_window_chrome, foreground_window,
    get_window_cloaked, is_window_iconic, restore_foreground_if_ours, restore_iconic_window,
    set_immersive_dark, set_window_border, set_window_cloaked, set_window_cloaked_verified,
    show_without_activate, system_accent_color, SystemBackdrop,
};
#[cfg(test)]
pub(crate) use fonts::install_test_fonts;
pub use fonts::{setup_cjk_fonts, trim_working_set};
pub use lang::system_ui_lang;
pub use single_instance::enforce_single_instance;
pub(crate) use window::{center_on_cursor, cursor_work_area};
/// 快速路径（热键线程）共用的窗口定位/移动。
pub use window::{cursor_point, place_window, place_window_verified, target_rect, window_rect};

pub(crate) use paths::resolve_file_url_to_path;
pub(crate) use shell::{is_allowed_open_url, open_path, reveal_in_folder, run_as_admin};

#[cfg(test)]
use cursor::cursor_should_hide;
#[cfg(test)]
use paths::file_url_candidates;
// reveal_path_allowed 仅 Windows 有实现体（explorer 参数门控），测试亦为
// Windows 腿——非 Windows 下该 use 引用不存在的项会直接编译错误。
#[cfg(all(test, windows))]
use shell::reveal_path_allowed;

#[cfg(test)]
mod tests;
