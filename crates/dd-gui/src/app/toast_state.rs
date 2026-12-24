//! Toast 与确认对话框状态（意图类型、时长策略）。

use crate::app::state::OverlayState;
use crate::app::PaletteApp;
use crate::result::PendingConfirm;
use crate::theme;
use eframe::egui;
use std::time::Duration;
use std::time::Instant;

/// Toast 默认显示时长（扩展未指定 `duration_ms` 时）。
pub(crate) const TOAST_DEFAULT_MS: u64 = 2_000;

/// 失败路径(Error) Toast 固定时长：设计稿 §9.1 明令「执行失败路径固定 3000ms」。
/// Error 为宿主侧语义（扩展只能发 Info，见 [`DdGui::show_toast`]），故强制固定、忽略调用方传入值。
pub(crate) const TOAST_ERROR_MS: u64 = 3_000;

/// 解析 Toast 最终显示时长（毫秒）。
/// - Error 失败路径强制 [`TOAST_ERROR_MS`]，调用方传入值无效（设计稿 §9.1）；
/// - 其余（Info/Success）默认 [`TOAST_DEFAULT_MS`]，扩展显式 `duration_ms` 时尊重。
pub(crate) fn toast_duration_ms(kind: ToastKind, requested: Option<u64>) -> u64 {
    match kind {
        ToastKind::Error => TOAST_ERROR_MS,
        _ => requested.unwrap_or(TOAST_DEFAULT_MS),
    }
}

/// Toast 意图（设计稿 §09，C 组批次 C3）：success / error / info 三意图。
///
/// 协议层**不携带**意图字段（`ShowToast` 结果仅 message + duration）——
/// 扩展产生的 Toast 默认 info（C2 验收口径「未接意图字段前默认 info」）；
/// 宿主自身路径按语义标注（命令失败 → Error 等）。意图字段即"留接口"：
/// 后续协议若扩展意图，只需在此枚举加映射。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastKind {
    /// 成功意图（O17 起宿主侧启用：更新下载校验通过；协议扩展意图字段落地后
    /// 供扩展 `ShowToast` 用——枚举即留接口）。
    Success,
    Error,
    Info,
}

impl ToastKind {
    /// 意图图标（§9.1：success E73E / error E783 / info E946，16px）。
    pub(crate) fn glyph(self) -> char {
        match self {
            ToastKind::Success => '\u{E73E}',
            ToastKind::Error => '\u{E783}',
            ToastKind::Info => '\u{E946}',
        }
    }

    /// 意图语义色（§9.1：success → --success / error → --danger / info → --text-2）。
    pub(crate) fn color(self, p: &theme::Palette) -> egui::Color32 {
        match self {
            ToastKind::Success => p.success,
            ToastKind::Error => p.danger,
            ToastKind::Info => p.text2,
        }
    }
}

/// Toast 提示条（过期即清除）。
pub(crate) struct ToastState {
    pub(crate) message: String,
    pub(crate) expires: Instant,
    pub(crate) kind: ToastKind,
    /// S-17：悬停暂停的起始时刻（`Some` = 计时冻结，deadline 不参与到期判定）。
    /// 离开悬停时把这段时长整体顺延给 `expires`，恢复的是**剩余**时间而非重新计时。
    pub(crate) paused_at: Option<Instant>,
}

impl ToastState {
    /// S-17：计时是否被悬停冻结（冻结期间 `expires` 不参与到期判定）。
    pub(crate) fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// S-17：悬停暂停。`hovered = true` 时记下首次进入的时刻（重复调用不重置，
    /// 否则指针在条内微动就会把暂停时长吃掉）；离开时把这段时长**整体顺延**给
    /// `expires`，也就是恢复的仍是剩余时间，而不是从满时长重新计时。
    /// 返回是否需要续帧（暂停期间没有 `animate_bool` 驱动重绘）。
    pub(crate) fn set_hovered(&mut self, hovered: bool) -> bool {
        if hovered {
            self.paused_at.get_or_insert_with(Instant::now);
            true
        } else {
            if let Some(since) = self.paused_at.take() {
                self.expires += since.elapsed();
            }
            false
        }
    }
}

/// F-04 出场：Toast 关闭瞬间的内容快照。
///
/// 与 [`ToastState`] **刻意分离**：`overlay.toast` 的移除时机保持原语义（到期 /
/// 点关闭即 `None`），到期清理与既有单测都不受影响；淡出只是额外画一层不接交互、
/// 不做无障碍播报的副本，播完自行丢弃。
pub(crate) struct ToastExit {
    pub(crate) message: String,
    pub(crate) kind: ToastKind,
    pub(crate) started: Instant,
}

impl ToastExit {
    pub(crate) fn new(message: String, kind: ToastKind) -> Self {
        Self {
            message,
            kind,
            started: Instant::now(),
        }
    }

    /// 出场进度 0→1；达到 [`theme::NORMAL`] 即视为播完（`None` = 可丢弃）。
    pub(crate) fn progress(&self) -> Option<f32> {
        let p = self.started.elapsed().as_secs_f32() / theme::NORMAL;
        (p < 1.0).then_some(p)
    }
}

/// 待用户二次确认的对话框。
pub(crate) struct ConfirmDialog {
    /// 发起该命令的扩展（确认后据此重发 `invoke`）。
    pub(crate) ext_id: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) confirm_label: String,
    pub(crate) is_critical: bool,
    /// 确认后重发 `invoke` 所需的原始请求。
    pub(crate) pending: PendingConfirm,
    /// A-6/A-05：打开前持有焦点的控件（关闭后归还；目标消失则回落搜索框）。
    pub(crate) focus_return: Option<egui::Id>,
}

/// F-04 出场：确认框关闭瞬间的绘制快照。
///
/// 用户裁决：**确认动作在淡出开始时立即执行**，淡出只是画——因此快照里没有
/// `pending`（命令早已重发），只有还原面板所需的文案与危险态。
/// `confirm_label` 存**原始值**（可能为空），绘制期再按 i18n 兜底，语言切换
/// 在淡出窗口内也保持一致口径。
pub(crate) struct ConfirmExit {
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) confirm_label: String,
    pub(crate) is_critical: bool,
    pub(crate) started: Instant,
}

impl ConfirmExit {
    pub(crate) fn new(dialog: &ConfirmDialog) -> Self {
        Self {
            title: dialog.title.clone(),
            description: dialog.description.clone(),
            confirm_label: dialog.confirm_label.clone(),
            is_critical: dialog.is_critical,
            started: Instant::now(),
        }
    }

    /// 出场进度 0→1；达到 [`theme::NORMAL`] 即视为播完（`None` = 可丢弃）。
    pub(crate) fn progress(&self) -> Option<f32> {
        let p = self.started.elapsed().as_secs_f32() / theme::NORMAL;
        (p < 1.0).then_some(p)
    }
}

impl OverlayState {
    /// S-17：出场播完（或被动画开关跳过）后，把排队的第一条顶上。
    pub(crate) fn promote_queued_toast(&mut self) {
        if self.toast.is_none() && self.toast_exit.is_none() {
            if let Some(next) = self.toast_queue.pop_front() {
                self.toast = Some(next);
            }
        }
    }
}

impl PaletteApp {
    pub(crate) fn show_toast(&mut self, message: impl Into<String>, duration_ms: Option<u64>) {
        self.show_toast_kind(ToastKind::Info, message, duration_ms);
    }

    /// 失败路径 Toast：固定 [`TOAST_ERROR_MS`] = 3000ms（设计稿 §9.1），
    /// 不接收时长参数，杜绝调用方传入偏离值。
    pub(crate) fn show_error_toast(&mut self, message: impl Into<String>) {
        self.show_toast_kind(ToastKind::Error, message, None);
    }

    /// 带意图的 Toast（C 组批次 C3）：宿主自身路径按语义标注意图；
    /// 扩展 `ShowToast` 路径走默认 info 的 [`Self::show_toast`]。
    pub(crate) fn show_toast_kind(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        duration_ms: Option<u64>,
    ) {
        let ms = toast_duration_ms(kind, duration_ms);
        let toast = ToastState {
            message: message.into(),
            expires: Instant::now() + Duration::from_millis(ms),
            kind,
            paused_at: None,
        };
        // S-17：正在显示时不打断、也不丢——排队等当前条播完再上。
        // 单槽浮层的绘制语义不变（同一时刻只画一条），变的只是「后来的不覆盖前一条」。
        if self.overlay.toast.is_some() || self.overlay.toast_exit.is_some() {
            self.overlay.toast_queue.push_back(toast);
        } else {
            self.overlay.toast = Some(toast);
        }
    }

    /// S-17：出场播完（或被动画开关跳过）后，把排队的第一条顶上。
    #[cfg(test)]
    pub(crate) fn promote_queued_toast(&mut self) {
        self.overlay.promote_queued_toast();
    }
}

#[cfg(test)]
mod tests;
