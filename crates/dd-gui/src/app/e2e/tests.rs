use super::*;
use std::time::Duration;

fn sample() -> E2eSample {
    let t0 = Instant::now();
    E2eSample {
        page_id: "files.results".to_string(),
        query_chars: 3,
        items: 30,
        input_at: t0,
        dispatch_at: t0 + Duration::from_millis(200),
        landed_at: t0 + Duration::from_millis(230),
    }
}

/// 三段分解：等待 = 分派 − 输入，往返 = 落地 − 分派，渲染 = 绘制 − 落地。
#[test]
fn breakdown_splits_wait_rtt_paint() {
    let s = sample();
    let painted = s.input_at + Duration::from_millis(233);
    assert_eq!(
        s.breakdown_ms(painted),
        (200, 30, 3),
        "等待 200 + 往返 30 + 渲染 3"
    );
    assert_eq!(s.total_ms(painted), 233);
}

/// painted_at 不晚于 landed_at（不该发生）→ 各段饱和为 0，不 panic。
#[test]
fn breakdown_saturates_instead_of_panicking() {
    let s = sample();
    let (wait, rtt, paint) = s.breakdown_ms(s.input_at);
    assert_eq!((wait, rtt, paint), (200, 30, 0));
    assert_eq!(s.total_ms(s.input_at), 0);
}

/// 系统发起的刷新（无输入起点 → input_at == dispatch_at）等待段为 0。
#[test]
fn wait_is_zero_when_input_equals_dispatch() {
    let t0 = Instant::now();
    let s = E2eSample {
        page_id: "files.results".to_string(),
        query_chars: 0,
        items: 10,
        input_at: t0,
        dispatch_at: t0,
        landed_at: t0 + Duration::from_millis(25),
    };
    let (wait, rtt, paint) = s.breakdown_ms(s.landed_at + Duration::from_millis(1));
    assert_eq!((wait, rtt, paint), (0, 25, 1));
}
