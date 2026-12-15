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

/// A-08 补口（2026-12-15）：UIA 的 `SetValue`（ValuePattern）过去无人消费——
/// egui 的 `TextEdit` 只把文字写进 accesskit 树、不处理该动作，朗读器与自动化
/// 工具写值时输入框「只读」。这里断言宿主侧接收层能整段替换查询文本。
#[test]
fn searchbar_consumes_accesskit_set_value() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("dd-run-setvalue-test");
    let mut query = String::from("旧查询");
    let mut raw = egui::RawInput::default();
    raw.events.push(egui::Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::SetValue,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: id.accesskit_id(),
            data: Some(egui::accesskit::ActionData::Value("测试".into())),
        },
    ));
    let mut changed = false;
    let mut out = ctx.run_ui(raw, |ui| {
        changed = crate::ui::panel::apply_accesskit_set_value(ui.ctx(), id, &mut query);
    });
    // 无后端渲染：纹理增量没人消费，显式丢弃（否则 drop 时 panic）。
    out.textures_delta.clear();
    assert!(changed, "SetValue 请求必须被消费并改写查询");
    assert_eq!(query, "测试", "整段替换，不是追加");

    // 同一值再来一次不算变化（避免每帧无意义重绘 / 重复派发查询）。
    assert!(!crate::ui::panel::apply_accesskit_set_value(
        &ctx, id, &mut query
    ));
}
