//! A-3（fluent2-ui-remediation-plan.md）：焦点与键盘激活原语。
//!
//! 只提供无业务状态的绘制/输入助手，供 A-4 在设置页、对话框、菜单与列表行
//! 接入。egui 0.36 的 `Sense::click()` 已含 `FOCUSABLE`，本轮不新增焦点系统，
//! 缺的是可见焦点环、Space/Enter 激活与模态下的几何 hover 阻断。

use crate::theme;
use eframe::egui;

/// Fluent 2 双色焦点环（2px `focus1` + 1px `focus2`），沿控件圆角内缩绘制。
pub(crate) fn paint_focus_ring(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: egui::CornerRadius,
    p: &theme::Palette,
) {
    painter.rect_stroke(
        rect.shrink(1.0),
        radius,
        egui::Stroke::new(theme::FOCUS_RING_W, p.focus1),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(3.0),
        inset_radius(radius, 2),
        egui::Stroke::new(1.0, p.focus2),
        egui::StrokeKind::Inside,
    );
}

/// 控件获得焦点时，Space/Enter 触发一次激活（消费按键，避免继续冒泡）。
///
/// 调用方仍需叠加控件自身的 `enabled` / `dim` / `save_enabled` 状态。
pub(crate) fn keyboard_activated(ui: &mut egui::Ui, resp: &egui::Response) -> bool {
    if !ui.is_enabled() || !resp.has_focus() {
        return false;
    }
    ui.input_mut(|i| {
        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
    })
}

/// 几何 hover 判定：仅控件启用时生效。
///
/// 该应用 `Response::hovered()` 链路已知失效（列表行/设置控件统一用
/// `rect_contains_pointer`）；模态期间宿主会把内容 `set_enabled(false)`，
/// 此处随之返回 false，避免遮罩下方继续显示 hover。
pub(crate) fn hover_ok(ui: &egui::Ui, rect: egui::Rect) -> bool {
    ui.is_enabled() && ui.rect_contains_pointer(rect)
}

/// 圆角按内缩量收缩（逐角饱和减，防 u8 下溢）。
fn inset_radius(radius: egui::CornerRadius, inset: u8) -> egui::CornerRadius {
    egui::CornerRadius {
        nw: radius.nw.saturating_sub(inset),
        ne: radius.ne.saturating_sub(inset),
        sw: radius.sw.saturating_sub(inset),
        se: radius.se.saturating_sub(inset),
    }
}

// ── A-08：AccessKit 语义接线 ────────────────────────────────────────────────
//
// 自绘控件（列表行、导航、开关、滑杆等）没有 egui 标准 widget 的
// `WidgetInfo`，启用 `eframe/accesskit` 后 UIA/朗读器只能读到空节点。以下两个
// 助手把「角色 + 名称 + 选中/开关态」写给 AccessKit；未启用 feature 时
// `widget_info` 只登记事件，不产生绘制/布局副作用（金图零像素变化）。

/// 纯动作类自绘控件（按钮/菜单项/下拉触发）→ 角色 + 名称。
pub(crate) fn a11y_label(resp: &egui::Response, typ: egui::WidgetType, label: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(typ, resp.enabled(), label));
}

/// 带选中/开关态的自绘控件（单选卡、pill、开关、复选框、菜单选中项）。
pub(crate) fn a11y_selected(
    resp: &egui::Response,
    typ: egui::WidgetType,
    selected: bool,
    label: &str,
) {
    resp.widget_info(|| egui::WidgetInfo::selected(typ, resp.enabled(), selected, label));
}

/// 已带标准 `WidgetInfo` 的控件（如 TextEdit）只补可访问名称：
/// 不清空其 value / 选中态，只给节点写 label。
pub(crate) fn a11y_name(resp: &egui::Response, name: &str) {
    resp.ctx
        .accesskit_node_builder(resp.id, |node| node.set_label(name));
}

/// A-09：Toast 这类「出现即播报」的浮层 → `Role::Alert` + ARIA live。
///
/// 节点 id 由调用方固定（同一条 Toast 复用），消息变化时 UIA 按 live 语义
/// 播报；`assertive` 仅用于错误类 Toast，其余走 polite。
pub(crate) fn a11y_live_region(resp: &egui::Response, message: &str, assertive: bool) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, message));
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_role(egui::accesskit::Role::Alert);
        // WidgetInfo 只落 value，名称需显式写 label（朗读器读 label）。
        node.set_label(message);
        node.set_live(if assertive {
            egui::accesskit::Live::Assertive
        } else {
            egui::accesskit::Live::Polite
        });
    });
}

#[cfg(test)]
mod tests {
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
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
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
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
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
}
