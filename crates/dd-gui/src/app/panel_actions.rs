//! 面板绘制层视图装配与交互动作回放（1-C 第 1 步）。
//!
//! `ui/panel.rs` 只拿到显式子状态引用；本模块负责从 `PaletteApp` 借用六个
//! 子状态构造 [`PanelUi`]，并在绘制返回后按序执行收集到的动作。

use crate::app::PaletteApp;
use crate::ui::panel::{PanelAction, PanelUi};
use eframe::egui;

impl PaletteApp {
    /// 绘制一帧面板并回放绘制层收集的动作（可见帧与隐藏就绪帧共用）。
    pub(crate) fn draw_panel_frame(&mut self, ui: &mut egui::Ui) {
        let mut panel_ui = self.panel_ui();
        crate::ui::panel::draw_panel(&mut panel_ui, ui);
        let settings_actions = std::mem::take(&mut panel_ui.settings_actions);
        let panel_actions = std::mem::take(&mut panel_ui.actions);
        drop(panel_ui);
        let ctx = ui.ctx().clone();
        self.apply_settings_actions(&ctx, settings_actions);
        self.apply_panel_actions(&ctx, panel_actions);
    }

    /// 面板绘制层视图（显式子状态引用 + 动作队列）。
    pub(crate) fn panel_ui(&mut self) -> PanelUi<'_> {
        PanelUi {
            overlay: &mut self.overlay,
            hotkeys: &mut self.hotkeys,
            draft: &mut self.draft,
            view: &mut self.view,
            pool: &mut self.pool,
            window: &mut self.window,
            actions: Vec::new(),
            settings_actions: Vec::new(),
        }
    }

    /// 按序执行面板绘制层收集的动作。
    pub(crate) fn apply_panel_actions(&mut self, ctx: &egui::Context, actions: Vec<PanelAction>) {
        for action in actions {
            match action {
                PanelAction::ConfirmSelected => self.confirm_selected(ctx),
            }
        }
    }
}
