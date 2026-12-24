use super::*;

#[test]
fn starts_clear() {
    let g = CrashGuard::new("ext.a");
    assert_eq!(g.id(), "ext.a");
    assert!(!g.is_tripped());
    assert_eq!(g.consecutive(), 0);
}

#[test]
fn trips_after_n_consecutive_crashes() {
    let mut g = CrashGuard::new("ext.a");
    // 前 N-1 次不熔断
    for _ in 0..(MAX_CONSECUTIVE_CRASHES - 1) {
        assert!(!g.record_crash());
        assert!(!g.is_tripped());
    }
    // 第 N 次触发熔断，且 record_crash 返回 true 表示"新触发"
    assert!(g.record_crash());
    assert!(g.is_tripped());
    assert_eq!(g.consecutive(), MAX_CONSECUTIVE_CRASHES);
}

#[test]
fn record_after_trip_is_noop() {
    let mut g = CrashGuard::new("ext.a");
    for _ in 0..MAX_CONSECUTIVE_CRASHES {
        g.record_crash();
    }
    assert!(g.is_tripped());
    // 熔断后再崩溃：计数不再涨、状态不变、返回 false
    assert!(!g.record_crash());
    assert_eq!(g.consecutive(), MAX_CONSECUTIVE_CRASHES);
    assert!(g.is_tripped());
}

#[test]
fn reset_clears_count_and_trip() {
    let mut g = CrashGuard::new("ext.a");
    for _ in 0..MAX_CONSECUTIVE_CRASHES {
        g.record_crash();
    }
    assert!(g.is_tripped());
    g.reset();
    assert!(!g.is_tripped());
    assert_eq!(g.consecutive(), 0);
    // 复位后可重新计数
    assert!(!g.record_crash());
    assert!(!g.is_tripped());
}

#[test]
fn one_crash_then_recovery_does_not_trip() {
    // 崩一次 → 恢复 → 崩一次 → 恢复：永远不熔断（计数被清零）
    let mut g = CrashGuard::new("ext.a");
    for _ in 0..4 {
        assert!(!g.record_crash());
        g.reset();
    }
    assert!(!g.is_tripped());
}
