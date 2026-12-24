/// A-07：本机查询必须可重复调用且无副作用（Windows 腿实际走 FFI）。
#[test]
fn system_animations_query_is_repeatable() {
    let a = super::system_animations_enabled();
    let b = super::system_animations_enabled();
    assert_eq!(a, b, "同一会话内查询结果应稳定");
}
