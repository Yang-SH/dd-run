use super::*;

fn anim_at(now: f64) -> UnderlineAnim {
    UnderlineAnim {
        last_time: now,
        ..Default::default()
    }
}

/// 呼吸比例：τ=0 满宽，半周期收缩到 32%，整周期回到满宽；包络为 0 时全 0。
#[test]
fn breath_ratio_full_min_full_and_env_scales() {
    let period = f64::from(theme::SEARCHBAR_BREATH_PERIOD);
    let min = theme::SEARCHBAR_BREATH_MIN;
    assert!((breath_ratio(1.0, 0.0) - 1.0).abs() < 1e-6, "τ=0 满宽");
    assert!(
        (breath_ratio(1.0, period / 2.0) - min).abs() < 1e-6,
        "τ=T/2 收缩到下限"
    );
    assert!(
        (breath_ratio(1.0, period) - 1.0).abs() < 1e-6,
        "τ=T 回到满宽"
    );
    assert!(
        (breath_ratio(1.0, period * 1.5) - min).abs() < 1e-6,
        "跨周期取模"
    );
    let quarter = breath_ratio(1.0, period / 4.0);
    assert!(
        (quarter - (min + (1.0 - min) * 0.5)).abs() < 1e-6,
        "τ=T/4 中点"
    );
    assert!((breath_ratio(0.5, period / 4.0) - quarter * 0.5).abs() < 1e-6);
    assert_eq!(breath_ratio(0.0, 0.0), 0.0, "包络 0 时宽度为 0");
    assert!(
        (breath_ratio(1.0, -period / 2.0) - min).abs() < 1e-6,
        "负相位按周期取模"
    );
    assert!(breath_ratio(-1.0, 0.0) == 0.0, "包络下限截断");
}

/// 每次获得焦点都从 0 重播：即使在上一次失焦收回到一半时重新聚焦，
/// 也先归零再从中心展开；失焦期间呼吸相位冻结。
#[test]
fn focus_gain_restarts_from_zero_even_mid_shrink() {
    let mut st = UnderlineAnim {
        raw: 1.0,
        phase_elapsed: 1.2,
        last_time: 0.0,
        focused: true,
    };
    let (env, phase, needs) = advance(&mut st, false, 0.04);
    assert!(
        (st.raw - 0.75).abs() < 1e-4,
        "失焦 0.04s 线性包络回落到 0.75"
    );
    assert!(
        (env - 0.421875).abs() < 1e-3,
        "失焦收回走翻转后的 cubic-out"
    );
    assert!((phase - 1.2).abs() < 1e-6, "失焦收回期间呼吸相位冻结");
    assert!(needs, "收回过渡期间仍需重绘");

    // 失焦中途再次获得焦点（同一时刻）：包络与相位必须归零（不是从 0.75 续接）
    let (env, phase, needs) = advance(&mut st, true, 0.04);
    assert_eq!(st.raw, 0.0);
    assert_eq!(phase, 0.0);
    assert_eq!(env, 0.0);
    assert!(needs);

    // 从 0 开始按 0.16s cubic-out 重新展开：+0.04s → raw=0.25
    let (env, phase, _) = advance(&mut st, true, 0.08);
    assert!((st.raw - 0.25).abs() < 1e-4);
    assert!((env - 0.578125).abs() < 1e-3);
    assert!((phase - 0.04).abs() < 1e-6);

    // +0.04s → raw=0.5，env=0.875；+0.04s → raw=0.75；再 +0.04s → 满宽
    let (env, _, _) = advance(&mut st, true, 0.12);
    assert!((env - 0.875).abs() < 1e-3);
    let (env, _, _) = advance(&mut st, true, 0.16);
    assert!((st.raw - 0.75).abs() < 1e-4);
    assert!((env - 0.984375).abs() < 1e-3);
    let (env, _, _) = advance(&mut st, true, 0.20);
    assert!((env - 1.0).abs() < 1e-5);
}

/// 失焦收回走完后包络归零、停止请求重绘；再次获得焦点仍从 0 开始。
#[test]
fn blur_completes_then_stops_repaint_and_next_focus_expands() {
    let mut st = UnderlineAnim {
        raw: 0.1,
        phase_elapsed: 0.5,
        last_time: 0.0,
        focused: false,
    };
    let (env, phase, needs) = advance(&mut st, false, 0.04);
    assert_eq!(st.raw, 0.0);
    assert_eq!(env, 0.0);
    assert_eq!(phase, 0.0);
    assert!(!needs, "收回完成后不再请求重绘");

    let (env, phase, needs) = advance(&mut st, true, 0.04);
    assert_eq!(st.raw, 0.0);
    assert_eq!(env, 0.0);
    assert_eq!(phase, 0.0);
    assert!(needs);
    let (env, phase, _) = advance(&mut st, true, 0.08);
    assert!(
        (st.raw - 0.25).abs() < 1e-4,
        "从 0 重新展开，而非从 0.1 续接"
    );
    assert!((env - 0.578125).abs() < 1e-3);
    assert!((phase - 0.04).abs() < 1e-6);
}

/// 长停顿（隐藏 / 卡顿恢复）单帧推进被限制在 50ms 内，不跳帧。
#[test]
fn long_stall_dt_is_clamped() {
    let mut st = anim_at(0.0);
    let _ = advance(&mut st, true, 0.0);
    let (_, phase, _) = advance(&mut st, true, 100.0);
    assert!((st.raw - 0.05 / theme::SEARCHBAR_FOCUS_ENV).abs() < 1e-3);
    assert!((phase - MAX_FRAME_DT).abs() < 1e-6);
}

/// 静态终态：关闭动效 / 高对比度下聚焦满宽、未聚焦无底边。
#[test]
fn static_frame_is_full_or_zero() {
    let on = static_frame(true);
    assert_eq!(on.env, 1.0);
    assert_eq!(on.width_ratio, 1.0);
    let off = static_frame(false);
    assert_eq!(off.env, 0.0);
    assert_eq!(off.width_ratio, 0.0);
}

/// 呼吸循环持续请求重绘，以保持 2.4s 周期推进（仅本帧逻辑，不发真实重绘）。
#[test]
fn focused_breathing_keeps_requesting_frames() {
    let mut st = UnderlineAnim {
        raw: 1.0,
        phase_elapsed: 0.0,
        last_time: 0.0,
        focused: true,
    };
    let (env, _, needs) = advance(&mut st, true, 0.016);
    assert!((env - 1.0).abs() < 1e-6);
    assert!(needs, "满宽后仍需持续重绘以推进呼吸循环");
}
