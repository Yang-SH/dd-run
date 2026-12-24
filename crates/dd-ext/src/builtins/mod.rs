//! dd-ext 内置扩展集合（M9：集中内置 `ExtensionSpec`，运行期按生效语言构造）。
//!
//! 原各 `bin/*.rs` 的 `spec()` 已上移至此（见 `apps.rs` / `calc.rs` / `system.rs` /
//! `websearch.rs` / `shell.rs`；N3 起新增 `bookmarks.rs`——该扩展仅 in-process、
//! 无独立 bin 薄壳）；各 `bin/*.rs` 退化为 `dd_ext::run(&spec())` 薄壳。
//! 宿主（dd-gui）将经 [`builtin_specs`] 拿到规格做 in-process 调用（B2）。
//! 2026-11-29 起 `bookmarks` / `system` 产品停用：0-D 将二者置于
//! `retired-builtins` feature 门控下，默认构建不编译（测试请加
//! `--features retired-builtins`）。

use crate::ExtensionSpec;

pub mod apps;
#[cfg(feature = "retired-builtins")]
pub mod bookmarks;
pub mod calc;
pub mod shell;
#[cfg(feature = "retired-builtins")]
pub mod system;
pub mod websearch;
/// N16（2026-11-22）：窗口切换器（仅 in-process、无独立 bin 薄壳——bookmarks
/// 同款；非 Windows 构建空表）。
pub mod windows;

/// 运行期构造已启用的内置扩展规格（按生效语言 `DDRUN_LANG` 选文案）。
/// Bookmarks / System 的实现与单测保留，但不在产品中注册。
pub fn builtin_specs() -> Vec<ExtensionSpec> {
    vec![
        apps::spec(),
        calc::spec(),
        websearch::spec(),
        shell::spec(),
        windows::spec(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_builtin_specs_are_not_returned() {
        let ids: Vec<_> = builtin_specs().into_iter().map(|spec| spec.id).collect();
        assert_eq!(
            ids,
            [
                "com.ddrun.apps",
                "com.ddrun.calc",
                "com.ddrun.websearch",
                "com.ddrun.shell",
                "com.ddrun.windows",
            ]
        );
    }

    /// 停用扩展默认不编译（`retired-builtins` feature 门控）；打开 feature 后
    /// 其规格与回归测试照常可用。
    #[cfg(feature = "retired-builtins")]
    #[test]
    fn retired_builtin_specs_keep_expected_ids() {
        assert_eq!(bookmarks::spec().id, "com.ddrun.bookmarks");
        assert_eq!(system::spec().id, "com.ddrun.system");
    }
}
