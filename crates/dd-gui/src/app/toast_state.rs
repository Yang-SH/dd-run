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
mod tests {
    use super::*;

    // ── C 组批次 C3：Error Toast 失败路径固定 3000ms（设计稿 §9.1） ──

    #[test]
    fn error_toast_is_fixed_at_3000ms_regardless_of_requested() {
        // §9.1：执行失败路径固定 3000ms；Error 是宿主侧语义、扩展只能发 Info，
        // 故强制覆盖任何传入值（杜绝此前 6 条 Error 路径 3000/4000/2000/2500/2000/2000 偏离）。
        assert_eq!(toast_duration_ms(ToastKind::Error, None), 3_000);
        assert_eq!(toast_duration_ms(ToastKind::Error, Some(2_000)), 3_000);
        assert_eq!(toast_duration_ms(ToastKind::Error, Some(9_999)), 3_000);
    }

    #[test]
    fn non_error_toasts_respect_default_or_explicit() {
        // Info/Success 默认 2000ms，显式值被尊重（扩展 ShowToast 可自定义时长）。
        assert_eq!(toast_duration_ms(ToastKind::Info, None), 2_000);
        assert_eq!(toast_duration_ms(ToastKind::Info, Some(5_000)), 5_000);
        assert_eq!(toast_duration_ms(ToastKind::Success, None), 2_000);
        assert_eq!(toast_duration_ms(ToastKind::Success, Some(1_500)), 1_500);
    }

    // ── F-04：Toast 出场进度 ──

    #[test]
    fn toast_exit_progress_spans_normal_duration_then_expires() {
        // 起点贴近 0；副本超过 `NORMAL`（= 入场同款 200ms）即视为播完、可丢弃。
        let ghost = ToastExit::new("已复制".to_string(), ToastKind::Info);
        let first = ghost.progress().expect("刚建副本应处于淡出中");
        assert!((0.0..0.05).contains(&first), "起点应贴近 0，实际 {first}");

        // 不 sleep：直接构造一份「已经过了 250ms」的副本。
        let expired = ToastExit {
            message: String::new(),
            kind: ToastKind::Info,
            started: Instant::now() - Duration::from_millis(250),
        };
        assert!(expired.progress().is_none(), "超过 200ms 应视为播完");
    }

    // ── S-17：排队与悬停暂停 ──

    #[test]
    fn later_toasts_queue_instead_of_replacing_and_promote_in_order() {
        // 单槽绘制下「后来的覆盖前一条」会让连续提示只剩最后一句；
        // 改为排队后，每次只顶一条，顺序与调用顺序一致。
        let mut app = crate::test_support::make_app();
        app.show_toast("第一条", None);
        app.show_toast("第二条", None);
        app.show_toast_kind(ToastKind::Success, "第三条", None);

        assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第一条");
        assert_eq!(app.overlay.toast_queue.len(), 2);

        // 当前条在场时 promote 不得插队。
        app.promote_queued_toast();
        assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第一条");

        // 到期清除（`toast = None`）后逐条顶上。
        app.overlay.toast = None;
        app.promote_queued_toast();
        assert_eq!(app.overlay.toast.as_ref().unwrap().message, "第二条");
        assert_eq!(app.overlay.toast_queue.len(), 1);

        app.overlay.toast = None;
        app.promote_queued_toast();
        let last = app.overlay.toast.as_ref().unwrap();
        assert_eq!(last.message, "第三条");
        assert_eq!(last.kind, ToastKind::Success);
        assert!(app.overlay.toast_queue.is_empty());

        app.overlay.toast = None;
        app.promote_queued_toast();
        assert!(app.overlay.toast.is_none(), "队列空时不得凭空造一条");
    }

    #[test]
    fn hover_pause_defers_deadline_instead_of_restarting_it() {
        // 语义：悬停期间冻结，离开时把暂停时长顺延给 deadline → 恢复的是
        // 剩余时间，而不是重新计时。
        let base = Instant::now();
        let mut toast = ToastState {
            message: "已保存".to_string(),
            expires: base + Duration::from_millis(2_000),
            kind: ToastKind::Info,
            paused_at: None,
        };

        // 未悬停：不改 deadline。
        assert!(!toast.set_hovered(false));
        assert_eq!(toast.expires, base + Duration::from_millis(2_000));

        // 进入悬停 → 冻结，且重复进入不重置起点（否则暂停时长被吃掉）。
        assert!(toast.set_hovered(true));
        let first = toast.paused_at.expect("悬停后应记下起点");
        assert!(toast.is_paused());
        assert!(toast.set_hovered(true));
        assert_eq!(toast.paused_at, Some(first));

        // 模拟「已经悬停了 300ms」后离开。
        toast.paused_at = Some(Instant::now() - Duration::from_millis(300));
        assert!(!toast.set_hovered(false));
        assert!(!toast.is_paused());
        let remaining = toast.expires.saturating_duration_since(Instant::now());
        assert!(
            remaining > Duration::from_millis(2_200),
            "剩余时间应≈原 2000ms + 已暂停的 300ms，实际 {remaining:?}"
        );
    }
}
