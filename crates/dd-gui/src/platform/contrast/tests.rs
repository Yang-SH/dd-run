/// A-06：查询可重复调用且无副作用（Windows 腿实际走 FFI；常规桌面应返回 None）。
#[test]
fn high_contrast_query_is_repeatable() {
    let a = super::high_contrast_colors();
    let b = super::high_contrast_colors();
    assert_eq!(a, b, "同一会话内 HC 查询结果应稳定");
}
