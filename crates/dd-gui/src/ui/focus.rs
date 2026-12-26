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

/// 结果列表行的键盘焦点环（轻量中性双色环）：亮色 1px `text2`（#424242）
/// 外环 + 1px 白色内环，暗色 1px `#d6d6d6` + 1px 黑色内环（`focus2` 随主题
/// 反转）。保留双色可访问性结构但比全局 2px+1px 环更细、更轻；HC 模式仍
/// 回落到原高对比双色焦点环。
pub(crate) fn paint_row_focus_ring(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: egui::CornerRadius,
    p: &theme::Palette,
) {
    if theme::high_contrast().is_some() {
        paint_focus_ring(painter, rect, radius, p);
        return;
    }
    painter.rect_stroke(
        rect.shrink(1.0),
        radius,
        egui::Stroke::new(1.0, p.text2),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(2.0),
        inset_radius(radius, 1),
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
mod tests;
