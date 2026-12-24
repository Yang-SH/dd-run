//! 键盘导航与设置页动作入口。

// O12（2026-10-11）：巨型文件拆分——键盘导航（navigation）/ 热键捕获与预设
// （hotkey_capture）/ 设置页动作入口（settings_actions）拆入子模块；本文件
// 保留模块接线与单测。纪律：搬运单位 = 完整定义块（含文档注释），函数体
// 一字不改；仅将跨子模块项 `pub(super)` 化（编译器指示的最小可见性改动）。

pub(crate) use crate::app::ctx_menu::ctx_entry_count;
pub(crate) use crate::app::PaletteApp;
pub(crate) use crate::navigation::PageState;
pub(crate) use crate::theme;
pub(crate) use crate::ui::settings_view::{SettingsAction, SettingsCategory};
pub(crate) use dd_host::trust::{Decision, TrustLedger};
pub(crate) use eframe::egui;
pub(crate) use std::sync::mpsc;
pub(crate) use std::time::Instant;

mod hotkey_capture;
mod page_keys;
mod settings_actions;

pub(crate) use settings_actions::{
    blocklist_fragments_of, open_settings_in, refresh_extension_trust_in_pool,
};

#[cfg(test)]
mod tests;
