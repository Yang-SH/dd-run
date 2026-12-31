//! 搜索框底边动效：每次获得焦点从中心展开，聚焦且无输入时余弦呼吸；
//! 有输入时停止呼吸并全部展开为满宽，失焦时底边保持满宽不消失（关闭动效 /
//! 高对比度同样直出恒满宽静态条，仅光晕随焦点显隐）。
//!
//! 状态存 egui temp data（不持久化）：`raw` 为线性展开包络进度（只进不退，
//! 满宽后保持），`phase_elapsed` 为呼吸相位；每次聚焦上升沿强制归零，保证
//! 「每次都从中心展开」而不是接续上一次动画的中间值。

use std::time::Duration;

use eframe::egui;

use crate::theme;

const ID_STR: &str = "dd-searchbar-focus-underline-breath";
/// 呼吸期间预约重绘的帧间隔（约 60fps）。
const REPAINT_INTERVAL: Duration = Duration::from_millis(16);
/// 单帧最大推进步长：窗口隐藏 / 卡顿恢复后不跳帧。
const MAX_FRAME_DT: f64 = 0.05;

#[derive(Clone, Copy)]
struct UnderlineAnim {
    raw: f32,
    phase_elapsed: f64,
    last_time: f64,
    focused: bool,
}

impl Default for UnderlineAnim {
    /// 初始即未聚焦稳态：底边满宽常显，不发生启动时的多余展开动画。
    fn default() -> Self {
        Self {
            raw: 1.0,
            phase_elapsed: 0.0,
            last_time: 0.0,
            focused: false,
        }
    }
}

/// 本帧底边的绘制参数。
#[derive(Clone, Copy)]
pub(crate) struct UnderlineFrame {
    /// 底边不透明度包络 0..1：每次聚焦展开时从 0 升到 1，满宽后（含有输入与失焦）保持 1。
    pub(crate) env: f32,
    /// 底边宽度占搜索框宽度的比例 0..1（中心对称居中绘制）。
    pub(crate) width_ratio: f32,
    /// 聚焦光晕强度 0..1：仅聚焦时非零，失焦归零（蓝条保留但光晕不残留）。
    pub(crate) glow: f32,
}

/// 推进底边动效并返回本帧参数；仅在初始展开过渡或呼吸循环期间且窗口处于
/// 前台时预约重绘（有输入满宽、失焦满宽后均不预约，避免后台空转）。
pub(crate) fn pump(ctx: &egui::Context, focused: bool, has_input: bool) -> UnderlineFrame {
    let now = ctx.input(|i| i.time);
    let foreground = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let (frame, needs_frame) = ctx.data_mut(|d| {
        let st = d.get_temp_mut_or_insert_with(egui::Id::new(ID_STR), || UnderlineAnim {
            last_time: now,
            ..Default::default()
        });
        advance(st, focused, has_input, now)
    });
    if needs_frame && foreground {
        ctx.request_repaint_after(REPAINT_INTERVAL);
    }
    frame
}

/// 清理动效状态（关闭动效 / 高对比度时）：再次开启动效若仍聚焦，
/// 按新的聚焦上升沿从中心重新展开。
pub(crate) fn clear(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<UnderlineAnim>(egui::Id::new(ID_STR)));
}

/// 静态终态（关闭动效 / 高对比度）：底边恒满宽不消失，光晕仅聚焦时显示。
pub(crate) fn static_frame(focused: bool) -> UnderlineFrame {
    UnderlineFrame {
        env: 1.0,
        width_ratio: 1.0,
        glow: f32::from(focused),
    }
}

/// 纯状态推进：返回 `(绘制参数, 是否仍需重绘)`。
fn advance(
    st: &mut UnderlineAnim,
    focused: bool,
    has_input: bool,
    now: f64,
) -> (UnderlineFrame, bool) {
    let dt = (now - st.last_time).clamp(0.0, MAX_FRAME_DT);
    st.last_time = now;
    if focused && !st.focused {
        // 每次获得焦点：包络与相位强制归零，底边从中心重新展开。
        st.raw = 0.0;
        st.phase_elapsed = 0.0;
    }
    st.focused = focused;
    let step = (dt as f32) / theme::SEARCHBAR_FOCUS_ENV;
    // 底边只进不退：初始展开到满宽后恒保持满宽，失焦不收回也不淡出。
    st.raw = (st.raw + step).min(1.0);
    let breathing = focused && !has_input;
    if breathing {
        st.phase_elapsed += dt;
        let period = f64::from(theme::SEARCHBAR_BREATH_PERIOD);
        if st.phase_elapsed >= period {
            st.phase_elapsed %= period;
        }
    } else {
        // 非呼吸态相位归零：清空输入恢复呼吸时从满宽平滑起振，不从收缩处跳变。
        st.phase_elapsed = 0.0;
    }
    let env = egui::emath::easing::cubic_out(st.raw);
    let width_ratio = if breathing {
        breath_ratio(env, st.phase_elapsed)
    } else {
        // 有输入或失焦：停止呼吸，全部展开为满宽（不乘呼吸收缩系数）。
        env
    };
    let frame = UnderlineFrame {
        env,
        width_ratio,
        glow: if focused { env } else { 0.0 },
    };
    (frame, st.raw < 1.0 || breathing)
}

/// 呼吸宽度比例：`env × (MIN + (1 - MIN) × (0.5 + 0.5·cos(2π·τ/周期)))`。
/// τ=0 为满宽，τ=周期/2 收缩到下限，τ=周期回到满宽。
fn breath_ratio(env: f32, phase_elapsed: f64) -> f32 {
    let period = f64::from(theme::SEARCHBAR_BREATH_PERIOD);
    let tau = phase_elapsed.rem_euclid(period);
    let wave = (0.5 + 0.5 * (std::f64::consts::TAU * tau / period).cos()) as f32;
    env.clamp(0.0, 1.0) * (theme::SEARCHBAR_BREATH_MIN + (1.0 - theme::SEARCHBAR_BREATH_MIN) * wave)
}

#[cfg(test)]
mod tests;
