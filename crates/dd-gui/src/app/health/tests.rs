use super::*;
use crate::aggregator::SourceSummary;
use crate::test_support::{dying_client, make_app};

// ── A8 崩溃恢复接线（进程退出 → 回落 stub + 记崩溃 + 熔断） ──

#[test]
fn refresh_health_drops_to_stub_and_records_crash() {
    let mut app = make_app();
    let ext_id = "com.example.dying";
    app.pool.sources.push(SourceSummary {
        id: ext_id.to_string(),
        name: "Dying".to_string(),
        status: SourceStatus::Warm { commands: 5 },
    });
    app.pool
        .processes
        .push((ext_id.to_string(), dying_client(ext_id)));

    app.refresh_health();

    assert!(
        app.pool.processes.iter().all(|(id, _)| id != ext_id),
        "崩溃进程应从保活集移除（回落 stub）"
    );
    assert!(
        app.pool
            .crash_guards
            .get(ext_id)
            .map(|g| g.consecutive())
            .unwrap_or(0)
            >= 1,
        "应记录一次崩溃"
    );
    let s = app.pool.sources.iter().find(|s| s.id == ext_id).unwrap();
    assert!(s.status.is_stub(), "源状态应回落 Stub，实际 {:?}", s.status);
}

#[test]
fn consecutive_crashes_trip_circuit_breaker() {
    let mut app = make_app();
    let ext_id = "com.example.dying";
    app.pool.sources.push(SourceSummary {
        id: ext_id.to_string(),
        name: "Dying".to_string(),
        status: SourceStatus::Warm { commands: 3 },
    });

    // 前 N-1 次不熔断
    for _ in 0..(MAX_CONSECUTIVE_CRASHES - 1) {
        app.pool
            .processes
            .push((ext_id.to_string(), dying_client(ext_id)));
        app.refresh_health();
        assert!(!app.is_crash_tripped(ext_id), "未达阈值不应熔断");
    }
    // 第 N 次触发熔断
    app.pool
        .processes
        .push((ext_id.to_string(), dying_client(ext_id)));
    app.refresh_health();
    assert!(
        app.is_crash_tripped(ext_id),
        "连续 N 次崩溃应熔断（暂时不可用）"
    );
    let s = app.pool.sources.iter().find(|s| s.id == ext_id).unwrap();
    assert!(s.status.is_failed(), "熔断后源状态应为 Failed");
}

/// 崩溃诊断（2026-09-10 增补）：熔断时把**诊断摘要**并入 Failed 原因，
/// 设置页扩展卡片据此直接展示根因（用户无需再翻日志）。
#[test]
fn crashed_failed_reason_carries_diagnostics() {
    let mut app = make_app();
    let ext_id = "com.example.dying";
    app.pool.sources.push(SourceSummary {
        id: ext_id.to_string(),
        name: "Dying".to_string(),
        status: SourceStatus::Warm { commands: 1 },
    });

    for _ in 0..MAX_CONSECUTIVE_CRASHES {
        app.record_crash(ext_id, Some("退出码 1；stderr: boom"));
    }

    let s = app.pool.sources.iter().find(|s| s.id == ext_id).unwrap();
    match &s.status {
        SourceStatus::Failed { error } => {
            assert!(error.contains("诊断"), "应含诊断段：{error}");
            assert!(error.contains("stderr: boom"), "应含 stderr 末行：{error}");
        }
        other => panic!("应熔断为 Failed，实际 {other:?}"),
    }
}

/// L2（M6.4）：熔断后 `reset_crash` 解除熔断态，使扩展管理页「重试」按钮
/// 可恢复该扩展（解除后重聚合会重新 spawn，成功则 Warm、失败则再次熔断）。
#[test]
fn reset_crash_clears_trip() {
    let mut app = make_app();
    let ext_id = "com.example.dying";
    let mut g = CrashGuard::new(ext_id);
    for _ in 0..MAX_CONSECUTIVE_CRASHES {
        g.record_crash();
    }
    app.pool.crash_guards.insert(ext_id.to_string(), g);
    assert!(app.is_crash_tripped(ext_id), "应先处于熔断态");

    app.reset_crash(ext_id);
    assert!(!app.is_crash_tripped(ext_id), "reset_crash 应解除熔断");
    assert_eq!(
        app.pool
            .crash_guards
            .get(ext_id)
            .map(|g| g.consecutive())
            .unwrap_or(0),
        0,
        "reset_crash 应清零连续崩溃计数"
    );
}

// ── C 批次：warm 空闲超时回收 ──

/// 隐藏态下仅回收「空闲 ≥ `WARM_IDLE_TTL`」的保活进程（复用 evict_warm 同路径：
/// 保活集 + LRU 移除、源回落 stub）；刚触达者与在途（进程已 take）不受影响。
#[test]
fn warm_idle_reclaim_evicts_only_idle_when_hidden() {
    let mut app = make_app();
    let (idle, fresh, inflight) = (
        "com.example.idle",
        "com.example.fresh",
        "com.example.inflight",
    );
    for id in [idle, fresh, inflight] {
        app.pool.sources.push(SourceSummary {
            id: id.to_string(),
            name: id.to_string(),
            status: SourceStatus::Warm { commands: 2 },
        });
        app.pool.processes.push((id.to_string(), dying_client(id)));
    }
    let now = std::time::Instant::now();
    let stale = now - WARM_IDLE_TTL - std::time::Duration::from_secs(5);
    app.pool.lru.access_at(idle, stale);
    app.pool.lru.access_at(fresh, now);
    app.pool.lru.access_at(inflight, stale);
    // 模拟 in-flight 请求：进程已 take 出保活集（结果未归还）
    app.pool.processes.retain(|(pid, _)| pid != inflight);

    app.warm_idle_reclaim();

    assert!(
        app.pool.processes.iter().all(|(id, _)| id != idle),
        "空闲超阈值者应被回收（移出保活集）"
    );
    assert!(
        app.pool.processes.iter().any(|(id, _)| id == fresh),
        "刚触达者不应被回收"
    );
    assert!(!app.pool.lru.contains(idle), "被回收者应从 LRU 集移除");
    assert!(app.pool.lru.contains(fresh), "未回收者仍在 LRU 集内");
    assert!(
        app.pool.lru.contains(inflight),
        "在途扩展（无进程）应跳过回收，仍留在 LRU 集"
    );
    let s = app.pool.sources.iter().find(|s| s.id == idle).unwrap();
    assert!(s.status.is_stub(), "被回收者源状态应回落 Stub");
    let s = app.pool.sources.iter().find(|s| s.id == fresh).unwrap();
    assert!(!s.status.is_stub(), "未回收者源状态保持 Warm");
}

/// 面板**可见**时不回收（用户正在看列表，避免"看着就变慢"）。
#[test]
fn warm_idle_reclaim_skipped_when_panel_visible() {
    let mut app = make_app();
    let id = "com.example.idle";
    app.pool.sources.push(SourceSummary {
        id: id.to_string(),
        name: id.to_string(),
        status: SourceStatus::Warm { commands: 1 },
    });
    app.pool.processes.push((id.to_string(), dying_client(id)));
    app.pool.lru.access_at(
        id,
        std::time::Instant::now() - WARM_IDLE_TTL - std::time::Duration::from_secs(5),
    );
    app.window.visible = true;

    app.warm_idle_reclaim();

    assert!(
        app.pool.processes.iter().any(|(pid, _)| pid == id),
        "可见时不应回收保活进程"
    );
    assert!(app.pool.lru.contains(id), "可见时 LRU 记录不变");
}
