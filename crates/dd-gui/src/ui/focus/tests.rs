use super::*;

#[test]
fn inset_radius_shrinks_each_corner_and_saturates() {
    let r = egui::CornerRadius {
        nw: 8,
        ne: 4,
        sw: 2,
        se: 1,
    };
    assert_eq!(
        inset_radius(r, 2),
        egui::CornerRadius {
            nw: 6,
            ne: 2,
            sw: 0,
            se: 0,
        },
        "逐角减 2，低于 0 饱和"
    );
}

/// A-4：Space/Enter 仅在控件持有焦点时触发一次；其他控件/无焦点时
/// 不消费按键（留给真正聚焦的控件或输入框）。
#[test]
fn keyboard_activated_requires_focus_and_consumes_once() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("focus-test-btn");
    ctx.memory_mut(|m| m.request_focus(id));
    let mut activated = false;
    let mut out = ctx.run_ui(
        egui::RawInput {
            events: vec![space_key()],
            ..Default::default()
        },
        |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
            let resp = ui.interact(rect, id, egui::Sense::click());
            assert!(resp.has_focus(), "显式 request_focus 的控件应持焦点");
            activated = keyboard_activated(ui, &resp);
            assert!(!keyboard_activated(ui, &resp), "同帧第二次调用不得重复激活");
        },
    );
    out.textures_delta.clear();
    assert!(activated, "聚焦 + Space → 激活一次");

    // 无焦点：即使按下 Space 也不激活、不消费。
    let ctx = egui::Context::default();
    let mut activated = false;
    let mut out = ctx.run_ui(
        egui::RawInput {
            events: vec![space_key()],
            ..Default::default()
        },
        |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
            let resp = ui.interact(rect, egui::Id::new("unfocused"), egui::Sense::click());
            activated = keyboard_activated(ui, &resp);
        },
    );
    out.textures_delta.clear();
    assert!(!activated, "无焦点不得激活");
}

fn space_key() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn paint_focus_ring_handles_tiny_rects() {
    // 16×16 复选框/20×20 开关也不得 panic（shrink 后仍为合法矩形或退化）。
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let p = theme::Palette::dark();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        paint_focus_ring(ui.painter(), rect, egui::CornerRadius::same(2), &p);
    });
    // headless 无渲染后端：丢弃字体纹理增量（与 settings_view 测宽同一手法）。
    out.textures_delta.clear();
}
