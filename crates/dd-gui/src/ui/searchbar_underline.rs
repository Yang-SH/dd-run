//! 搜索框聚焦底边动效：每次获得焦点从中心展开，保持聚焦时余弦呼吸，
//! 失焦时向中心收回并淡出（关闭动效 / 高对比度直出满宽静态条）。
//!
//! 状态存 egui temp data（不持久化）：`raw` 为线性包络进度，`phase_elapsed`
//! 为呼吸相位；每次聚焦上升沿强制归零，保证「每次都从中心展开」而不是接续
//! 上一次动画的中间值。

use std::time::Duration;

use eframe::egui;

use crate::theme;

const ID_STR: &str = "dd-searchbar-focus-underline-breath";
/// 呼吸期间预约重绘的帧间隔（约 60fps）。
const REPAINT_INTERVAL: Duration = Duration::from_millis(16);
/// 单帧最大推进步长：窗口隐藏 / 卡顿恢复后不跳帧。
const MAX_FRAME_DT: f64 = 0.05;

#[derive(Clone, Copy, Default)]
struct UnderlineAnim {
    raw: f32,
    phase_elapsed: f64,
    last_time: f64,
    focused: bool,
}

/// 本帧聚焦底边的绘制参数。
#[derive(Clone, Copy)]
pub(crate) struct UnderlineFrame {
    /// 包络 0..1：同时驱动底色透明度、光晕强度与宽度比例。
    pub(crate) env: f32,
    /// 底边宽度占搜索框宽度的比例 0..1（中心对称居中绘制）。
    pub(crate) width_ratio: f32,
}

/// 推进聚焦底边动效并返回本帧参数；仅聚焦中或收回过渡期间预约重绘，
/// 窗口不在前台时不预约（避免隐藏 / 驻留面板后台空转）。
pub(crate) fn pump(ctx: &egui::Context, focused: bool) -> UnderlineFrame {
    let now = ctx.input(|i| i.time);
    let foreground = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let (env, phase, needs_frame) = ctx.data_mut(|d| {
        let st = d.get_temp_mut_or_insert_with(egui::Id::new(ID_STR), || UnderlineAnim {
            last_time: now,
            ..Default::default()
        });
        advance(st, focused, now)
    });
    if needs_frame && foreground {
        ctx.request_repaint_after(REPAINT_INTERVAL);
    }
    UnderlineFrame {
        env,
        width_ratio: breath_ratio(env, phase),
    }
}

/// 清理动效状态（关闭动效 / 高对比度时）：再次开启动效若仍聚焦，
/// 按新的聚焦上升沿从中心重新展开。
pub(crate) fn clear(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<UnderlineAnim>(egui::Id::new(ID_STR)));
}

/// 静态终态（关闭动效 / 高对比度）：聚焦满宽、未聚焦无底边。
pub(crate) fn static_frame(focused: bool) -> UnderlineFrame {
    let v = f32::from(focused);
    UnderlineFrame {
        env: v,
        width_ratio: v,
    }
}

/// 纯状态推进：返回 `(包络, 呼吸相位秒, 是否仍需重绘)`。
fn advance(st: &mut UnderlineAnim, focused: bool, now: f64) -> (f32, f64, bool) {
    let dt = (now - st.last_time).clamp(0.0, MAX_FRAME_DT);
    st.last_time = now;
    if focused && !st.focused {
        // 每次获得焦点：包络与相位强制归零，底边从中心重新展开。
        st.raw = 0.0;
        st.phase_elapsed = 0.0;
    }
    st.focused = focused;
    let step = (dt as f32) / theme::SEARCHBAR_FOCUS_ENV;
    if focused {
        st.raw = (st.raw + step).min(1.0);
        st.phase_elapsed += dt;
        let period = f64::from(theme::SEARCHBAR_BREATH_PERIOD);
        if st.phase_elapsed >= period {
            st.phase_elapsed %= period;
        }
    } else {
        st.raw = (st.raw - step).max(0.0);
        if st.raw <= 0.0 {
            st.phase_elapsed = 0.0;
        }
    }
    let env = if focused {
        egui::emath::easing::cubic_out(st.raw)
    } else {
        // 失焦收回与进入对称：缓动翻转（egui animate_bool 同口径）。
        1.0 - egui::emath::easing::cubic_out(1.0 - st.raw)
    };
    (env, st.phase_elapsed, focused || st.raw > 0.0)
}

/// 呼吸宽度比例：`env × (MIN + (1 - MIN) × (0.5 + 0.5·cos(2π·τ/周期)))`。
/// τ=0 为满宽，τ=周期/2 收缩到下限，τ=周期回到满宽；失焦收回期间相位冻结。
fn breath_ratio(env: f32, phase_elapsed: f64) -> f32 {
    let period = f64::from(theme::SEARCHBAR_BREATH_PERIOD);
    let tau = phase_elapsed.rem_euclid(period);
    let wave = (0.5 + 0.5 * (std::f64::consts::TAU * tau / period).cos()) as f32;
    env.clamp(0.0, 1.0) * (theme::SEARCHBAR_BREATH_MIN + (1.0 - theme::SEARCHBAR_BREATH_MIN) * wave)
}

#[cfg(test)]
mod tests;
