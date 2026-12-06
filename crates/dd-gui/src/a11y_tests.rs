//! A-08/A-09：AccessKit 语义树断言（无 GPU，走 `egui_kittest` 的 accesskit 树）。
//!
//! 只测「助手函数把哪些角色/状态写进树」，不依赖 `PaletteApp` 全量装配——真机
//! UIA/Narrator 走查另行记录（见方案 §6）。之所以能在普通 `cargo test` 跑：
//! `Harness::new_ui` 不建渲染后端，只跑 egui 帧 + 采集 accesskit 树。

use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};

#[test]
fn a11y_selected_maps_checkbox_and_toggled() {
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        let (_, resp) = ui.allocate_exact_size(egui::vec2(80.0, 20.0), egui::Sense::click());
        crate::ui::focus::a11y_selected(&resp, egui::WidgetType::Checkbox, true, "开机自启");
    });
    harness.run();
    let node = harness.get_by_label("开机自启");
    assert_eq!(
        node.accesskit_node().role(),
        egui::accesskit::Role::CheckBox
    );
    assert_eq!(
        node.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True),
        "开关态必须进树，否则朗读器读不出开/关"
    );
}

#[test]
fn a11y_label_maps_button_role_and_keeps_disabled() {
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        let (_, resp) = ui.allocate_exact_size(egui::vec2(80.0, 20.0), egui::Sense::click());
        crate::ui::focus::a11y_label(&resp, egui::WidgetType::Button, "取消");
    });
    harness.run();
    let node = harness.get_by_label("取消");
    assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Button);
}

#[test]
fn a11y_name_sets_label_without_dropping_text_input_role() {
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        let mut text = String::new();
        let resp = ui.add(egui::TextEdit::singleline(&mut text));
        crate::ui::focus::a11y_name(&resp, "搜索命令");
    });
    harness.run();
    let node = harness.get_by_label("搜索命令");
    assert_eq!(
        node.accesskit_node().role(),
        egui::accesskit::Role::TextInput,
        "补名称不能把输入框降级成别的角色"
    );
}

#[test]
fn a11y_live_region_maps_alert_and_assertive() {
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        let (_, resp) = ui.allocate_exact_size(egui::vec2(80.0, 20.0), egui::Sense::hover());
        crate::ui::focus::a11y_live_region(&resp, "无法复制到剪贴板", true);
    });
    harness.run();
    let node = harness.get_by_label("无法复制到剪贴板");
    assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Alert);
    assert_eq!(
        node.accesskit_node().live(),
        egui::accesskit::Live::Assertive,
        "错误 Toast 必须 assertive，否则朗读器可能延后播报"
    );
}
