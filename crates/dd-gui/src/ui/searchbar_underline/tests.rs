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

/// 初始未聚焦稳态：底边直接满宽常显、无光晕、不请求重绘（不做启动展开动画）。
#[test]
fn initial_unfocused_is_full_static_bar() {
    let mut st = UnderlineAnim {
        last_time: 0.0,
        ..Default::default()
    };
    let (f, needs) = advance(&mut st, false, false, 0.016);
    assert!((f.env - 1.0).abs() < 1e-6);
    assert!((f.width_ratio - 1.0).abs() < 1e-6);
    assert_eq!(f.glow, 0.0, "未聚焦不显示光晕");
    assert!(!needs, "未聚焦静态底边不预约重绘");
}

/// 空查询聚焦：每次从中心展开（包络归零），展开后进入余弦呼吸并持续预约重绘。
#[test]
fn empty_focus_expands_then_breathes() {
    let mut st = anim_at(0.0);
    let (f, needs) = advance(&mut st, true, false, 0.0);
    assert_eq!(f.env, 0.0, "聚焦上升沿从 0 开始展开");
    assert_eq!(f.width_ratio, 0.0);
    assert!(needs);

    // +0.04s → raw=0.25，env=cubic_out(0.25)=0.578125
    let (f, needs) = advance(&mut st, true, false, 0.04);
    assert!((st.raw - 0.25).abs() < 1e-4);
    assert!((f.env - 0.578125).abs() < 1e-3);
    assert!(needs);

    // 展开完成后推进到半周期：宽度收缩到呼吸下限
    let mut now = 0.04;
    for _ in 0..10 {
        now += 0.02;
        let _ = advance(&mut st, true, false, now);
    }
    assert!((st.raw - 1.0).abs() < 1e-6, "0.24s 后已展开满宽");
    st.phase_elapsed = f64::from(theme::SEARCHBAR_BREATH_PERIOD) / 2.0 - 0.001;
    let (f, needs) = advance(&mut st, true, false, now + 0.001);
    assert!(
        (f.width_ratio - theme::SEARCHBAR_BREATH_MIN).abs() < 1e-3,
        "无输入聚焦时持续呼吸"
    );
    assert!(needs, "呼吸循环持续预约重绘");
    assert!((f.glow - 1.0).abs() < 1e-6);
}

/// 输入内容后：停止呼吸、全部展开满宽并停止预约重绘；清空输入后从满宽平滑恢复呼吸。
#[test]
fn input_stops_breathing_full_width_and_clear_resumes() {
    let mut st = anim_at(0.0);
    let _ = advance(&mut st, true, false, 0.0);
    // 推进到收缩状态（半周期、已展开完毕）
    st.raw = 1.0;
    st.phase_elapsed = f64::from(theme::SEARCHBAR_BREATH_PERIOD) / 2.0;
    let (before, _) = advance(&mut st, true, false, 0.016);
    assert!((before.width_ratio - theme::SEARCHBAR_BREATH_MIN).abs() < 1e-3);

    // 输入内容：立即满宽、相位归零、不再请求重绘（即使原本处于 32% 收缩点）
    let (typed, needs) = advance(&mut st, true, true, 0.032);
    assert!((typed.env - 1.0).abs() < 1e-6);
    assert!(
        (typed.width_ratio - 1.0).abs() < 1e-6,
        "有输入时全部展开为满宽"
    );
    assert_eq!(st.phase_elapsed, 0.0, "有输入时呼吸相位不推进");
    assert!(!needs, "有输入满宽后不再为呼吸预约重绘");

    // 再过半个周期（按 0.05s 以内小步推进，避免触发单帧步长夹取）：宽度保持满宽不变
    let mut now = 0.032;
    for _ in 0..24 {
        now += 0.05;
        let (f, needs) = advance(&mut st, true, true, now);
        assert!((f.width_ratio - 1.0).abs() < 1e-6, "输入期间宽度不再变化");
        assert!(!needs);
    }

    // 清空输入仍聚焦：从满宽起振恢复呼吸（无宽度跳变）并恢复预约重绘
    let (cleared, needs) = advance(&mut st, true, false, now);
    assert!(
        (cleared.width_ratio - 1.0).abs() < 1e-6,
        "恢复呼吸首帧从满宽开始"
    );
    assert!(needs, "恢复呼吸后重新预约重绘");
    let (next, _) = advance(&mut st, true, false, now + 0.03);
    assert!(next.width_ratio < 1.0, "恢复呼吸后宽度继续按周期收缩");
}

/// 失焦：蓝条不消失（env / width_ratio 保持满宽），光晕归零；若在初始展开中途
/// 失焦，底边继续展开到满宽后停住，而不是收回淡出；再次聚焦仍从 0 重播中心展开。
#[test]
fn blur_keeps_full_blue_bar_and_focus_gain_replays() {
    let mut st = anim_at(0.0);
    let _ = advance(&mut st, true, false, 0.0);
    let (f, needs_mid) = advance(&mut st, true, false, 0.08);
    assert!(needs_mid);
    assert!(f.width_ratio < 1.0, "0.08s 时仍在中心展开途中");

    // 展开中途失焦：底边继续展开到满宽（包络只进不退），光晕立即消失
    let (blur_f, needs_blur) = advance(&mut st, false, false, 0.10);
    assert!(blur_f.width_ratio >= f.width_ratio, "失焦后底边不收缩");
    assert_eq!(blur_f.glow, 0.0, "失焦光晕消失");
    assert!(needs_blur, "未满宽时继续过渡以补全到满宽");

    let _ = advance(&mut st, false, false, 0.15);
    let _ = advance(&mut st, false, false, 0.20);
    let (blur_done, needs_done) = advance(&mut st, false, false, 0.25);
    assert!((blur_done.env - 1.0).abs() < 1e-6);
    assert!(
        (blur_done.width_ratio - 1.0).abs() < 1e-6,
        "失焦完成后蓝条满宽保留不消失"
    );
    assert!(!needs_done, "满宽后停止重绘");

    // 再次聚焦：包络与相位归零，从中心重新展开；展开完成后正常呼吸
    let (refocus, needs_re) = advance(&mut st, true, false, 0.25);
    assert_eq!(refocus.env, 0.0, "重新聚焦仍从中心 0 展开");
    assert_eq!(refocus.width_ratio, 0.0);
    assert!(needs_re);
}

/// 有输入时失焦再聚焦：聚焦上升沿仍做一次中心展开，但展开后停在满宽不呼吸。
#[test]
fn focus_gain_with_existing_input_expands_then_stays_full() {
    let mut st = anim_at(0.0);
    let _ = advance(&mut st, false, true, 0.0);
    let (f0, _) = advance(&mut st, true, true, 0.0);
    assert_eq!(f0.env, 0.0, "聚焦仍保留中心展开入场");
    let mut now = 0.0;
    for _ in 0..10 {
        now += 0.02;
        let _ = advance(&mut st, true, true, now);
    }
    let (f_end, needs_end) = advance(&mut st, true, true, now + 0.02);
    assert!((f_end.width_ratio - 1.0).abs() < 1e-6);
    assert!(!needs_end, "有输入时展开结束后停住不呼吸");
}

/// 长停顿（隐藏 / 卡顿恢复）单帧推进被限制在 50ms 内，不跳帧。
#[test]
fn long_stall_dt_is_clamped() {
    let mut st = UnderlineAnim {
        raw: 0.0,
        last_time: 0.0,
        ..Default::default()
    };
    let _ = advance(&mut st, true, false, 0.0);
    let (f, _) = advance(&mut st, true, false, 100.0);
    assert!((st.raw - 0.05 / theme::SEARCHBAR_FOCUS_ENV).abs() < 1e-3);
    assert!((st.phase_elapsed - MAX_FRAME_DT).abs() < 1e-6);
    assert!(f.env < 1.0);
}

/// 静态终态：关闭动效 / 高对比度下底边恒满宽不消失（聚焦/失焦均然），光晕随焦点。
#[test]
fn static_frame_bar_always_full_glow_follows_focus() {
    let on = static_frame(true);
    assert_eq!(on.env, 1.0);
    assert_eq!(on.width_ratio, 1.0);
    assert_eq!(on.glow, 1.0);
    let off = static_frame(false);
    assert_eq!(off.env, 1.0);
    assert_eq!(off.width_ratio, 1.0);
    assert_eq!(off.glow, 0.0);
}
