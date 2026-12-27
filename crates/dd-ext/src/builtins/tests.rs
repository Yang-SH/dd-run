use super::*;

#[test]
fn disabled_builtin_specs_are_not_returned() {
    let ids: Vec<_> = builtin_specs().into_iter().map(|spec| spec.id).collect();
    let mut expected = vec![
        "com.ddrun.apps",
        "com.ddrun.calc",
        "com.ddrun.websearch",
        "com.ddrun.shell",
        "com.ddrun.windows",
    ];
    if cfg!(windows) {
        expected.push("com.ddrun.filesearch");
    }
    assert_eq!(ids, expected);
}

/// 停用扩展默认不编译（`retired-builtins` feature 门控）；打开 feature 后
/// 其规格与回归测试照常可用。
#[cfg(feature = "retired-builtins")]
#[test]
fn retired_builtin_specs_keep_expected_ids() {
    assert_eq!(bookmarks::spec().id, "com.ddrun.bookmarks");
    assert_eq!(system::spec().id, "com.ddrun.system");
}
