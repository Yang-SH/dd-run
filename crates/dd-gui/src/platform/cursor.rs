//! 鼠标闲置隐藏守卫。

use eframe::egui;

/// 指针静止多久后重新隐藏光标（亚克力面板：不挡视线）。
///
/// 命令面板是短驻留工具（唤起→输入→回车），阈值取 1.5s：键盘流中鼠标一动
/// 就恢复、静止片刻再隐藏，不会频繁闪烁。
pub const CURSOR_IDLE_HIDE: std::time::Duration = std::time::Duration::from_millis(1500);

/// 面板显示期间的鼠标闲置隐藏守卫（v4.17 亚克力体验优化）。
///
/// **语义（v4.17a 真机修复）**：静止隐藏、移动即恢复——不是"面板期间一直隐藏"。
/// - 面板唤起后鼠标尚未动过 → 隐藏（满足"启动面板默认隐藏鼠标、第一项高亮"）；
/// - 鼠标一动 → **立即恢复** `Default`（用户主动用鼠标时看得见指针）；
/// - 静止超过 [`CURSOR_IDLE_HIDE`] → 重新隐藏（不挡亚克力背景）。
///
/// 设计：
/// - `new()` 仅标记 active（不立即改 egui——chrome_end 每帧尾会按缩放热区
///   重设 `cursor_icon`，直接设一次会被覆盖）。
/// - `apply(ctx)`：**每帧 ui() 早期调用**（chrome_begin 之前），内部采样指针
///   位置判定"本帧是否活动"，再决定光标图标。
/// - `enforce_launch_hide(ctx)`：**帧尾调用**（全部控件绘制之后、chrome_end
///   之前）。启动后用户尚未真实移动时，控件的 Text/PointingHand/Default 光标
///   会把早段设置覆盖掉；此处再强制一次 `None`，保证首帧主体区域隐藏。用户
///   真实移动后不再强制，控件 hover 光标恢复原行为。
///
/// 为什么需要 per-frame apply：
/// - egui 0.36 没有 `set_cursor_visible`，只有 `set_cursor_icon`。
/// - `chrome_end` 每帧尾根据缩放热区重设光标（`ResizeNs` 等），会覆盖本帧
///   设置 → 必须每帧重设。覆盖优先级正确：缩放热区显 Resize（拖拽反馈优先），
///   主体区域才隐藏。
///
/// 安全性：即便守卫意外泄漏，egui 每帧由 chrome_end 兜底，不存在
/// Win32 `ShowCursor` 计数器那种"永久丢失鼠标"的坑。
///
/// 用法：
/// - PaletteApp 持有 `Option<MouseHideScope>`；
///   - `show()` 时 `Some(MouseHideScope::new())`
///   - `ui()` 早期：`scope.apply(&ctx)`；
///   - 绘制完成后、chrome_end 前：`scope.enforce_launch_hide(&ctx)`；
///   - `hide()` 时 `take()` 并立即 `set_cursor_icon(Default)`。
pub struct MouseHideScope {
    active: bool,
    /// 首帧基准是否已建立。首帧只采样指针位置，不把唤起动作本身的按下/滚轮
    /// 误判为用户活动。
    primed: bool,
    /// 上次检测到指针活动（移动/滚动/按下）的时刻；`None` = 唤起后尚未动过。
    last_activity: Option<std::time::Instant>,
    /// 上一帧指针位置（`None` = 尚未采样；首帧只采样不判活动，避免"唤起面板"
    /// 这一动作本身被误判成用户移动鼠标）。
    last_pos: Option<egui::Pos2>,
    /// 帧尾 enforce 是否处于生效态（仅用于状态切换日志，防逐帧刷屏）。
    last_enforced: bool,
    /// 上一帧视口左上角。窗口在指针下方移动时，egui 的窗口内坐标会整体
    /// 平移；曾把它误判成用户移动，导致首帧隐藏被解除。窗口移动的那一帧
    /// 只重设基准、不计活动（仅在尚未活动时启用，避免拖拽窗口时误伤）。
    last_viewport_min: Option<egui::Pos2>,
}

impl MouseHideScope {
    /// 进入面板：标记 active，下一帧起每帧 `apply()` 按闲置时长决定光标。
    pub fn new() -> Self {
        Self {
            active: true,
            primed: false,
            last_activity: None,
            last_pos: None,
            last_enforced: false,
            last_viewport_min: None,
        }
    }

    /// 每帧 ui() 早期调用（chrome_begin 之前）：采样指针活动 → 设置光标图标。
    ///
    /// 非 active 时 no-op（守卫已释放，光标由 `hide()` 立即恢复，不依赖本帧）。
    pub fn apply(&mut self, ctx: &egui::Context) {
        if !self.active {
            return;
        }
        let now = std::time::Instant::now();
        let mut moved = false;
        ctx.input(|i| {
            // 只用窗口内坐标 `hover_pos`：`latest_pos` 可能是屏幕坐标，与
            // `hover_pos` 混用会在窗口出现/尺寸变化时产生一次大跳变，被误判
            // 为用户移动。窗口外（None）保持上一帧基准，移回后正常触发。
            let pos = i.pointer.hover_pos();
            let viewport_min = i.viewport().inner_rect.map(|r| r.min);
            let viewport_moved = match (self.last_viewport_min, viewport_min) {
                (Some(prev), Some(cur)) => (prev - cur).length() > 0.5,
                _ => false,
            };
            self.last_viewport_min = viewport_min;
            if !self.primed {
                // 首帧：只建立基准，不把唤起动作本身（托盘点击/残留滚轮）算活动。
                self.primed = true;
                if let Some(cur) = pos {
                    self.last_pos = Some(cur);
                }
                log::debug!("[dd-gui] cursor：首帧基准 pos={pos:?}");
                return;
            }
            if self.last_activity.is_none() && viewport_moved {
                // 首次唤起时窗口从屏幕外移到目标位置：指针未动，但窗口内坐标
                // 整体平移；只重设基准，不计用户活动。
                self.last_pos = pos;
                log::debug!("[dd-gui] cursor：窗口移动重设基准 pos={pos:?}");
                return;
            }
            // 滚动用原始事件判定：`smooth_scroll_delta` 是平滑值，可能在首帧后
            // 残留，导致"启动即隐藏"被第二帧误解除；且会被 ScrollArea 绘制时消费。
            let pressed = i.pointer.any_pressed();
            let wheel = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::MouseWheel { .. }));
            if pointer_activity(self.last_pos, pos, pressed, wheel) {
                moved = true;
                if self.last_activity.is_none() {
                    log::debug!(
                        "[dd-gui] cursor：首次活动 pos={pos:?} pressed={pressed} wheel={wheel}"
                    );
                }
            }
            if let Some(cur) = pos {
                self.last_pos = Some(cur);
            }
        });
        if moved {
            self.last_activity = Some(now);
        }
        let hide = cursor_should_hide(self.last_activity, now);
        ctx.set_cursor_icon(if hide {
            egui::CursorIcon::None
        } else {
            egui::CursorIcon::Default
        });
    }

    /// 帧尾强制隐藏（全部控件绘制之后、chrome_end 之前）。
    ///
    /// 仅在“唤起后尚未真实移动过”时生效：搜索框 TextEdit、结果行 hover、
    /// 图标按钮等会在绘制阶段把早段设置覆盖成 Text/Default/PointingHand。
    /// 用户一旦真实移动，本方法不再强制，控件 hover 光标恢复原行为。
    pub fn enforce_launch_hide(&mut self, ctx: &egui::Context) {
        let enforce = self.active && !self.pointer_engaged();
        if enforce {
            if !self.last_enforced {
                log::debug!("[dd-gui] cursor：帧尾强制隐藏生效");
                self.last_enforced = true;
            }
            ctx.set_cursor_icon(egui::CursorIcon::None);
        } else if self.last_enforced {
            log::debug!("[dd-gui] cursor：帧尾强制隐藏解除");
            self.last_enforced = false;
        }
    }

    /// 指针自面板唤起后**是否活动过**（移动/滚动/按下）。
    ///
    /// 供列表 hover 抑制使用：鼠标未动过时，指针可能恰好停在结果行上（唤起前
    /// 的残留位置），此时不应显示 hover 高亮、也不应让 hover 行抢走键盘选中
    /// ——否则用户看到的是"鼠标所在行被选中"而非第一项。
    pub fn pointer_engaged(&self) -> bool {
        self.last_activity.is_some()
    }

    /// 主动退出面板：active=false（后续 `apply()` 变 no-op）。
    pub fn release(mut self) {
        self.active = false;
    }
}

/// 单帧指针活动判定（便于单测）：位移 > 0.5px / 按下 / 原始滚轮事件。
fn pointer_activity(
    last_pos: Option<egui::Pos2>,
    pos: Option<egui::Pos2>,
    pressed: bool,
    wheel: bool,
) -> bool {
    let moved = match (last_pos, pos) {
        (Some(prev), Some(cur)) => (prev - cur).length() > 0.5,
        _ => false,
    };
    moved || pressed || wheel
}

/// 纯判定（便于单测）：`None` = 从未活动 → 隐藏；否则静止满 [`CURSOR_IDLE_HIDE`] → 隐藏。
pub(super) fn cursor_should_hide(
    last_activity: Option<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    match last_activity {
        None => true,
        Some(t) => now.saturating_duration_since(t) >= CURSOR_IDLE_HIDE,
    }
}

impl Default for MouseHideScope {
    fn default() -> Self {
        Self::new()
    }
}
