//! dd-ext 内置扩展集合（M9：集中内置 `ExtensionSpec`，运行期按生效语言构造）。
//!
//! 原各 `bin/*.rs` 的 `spec()` 已上移至此（见 `apps.rs` / `calc.rs` / `system.rs` /
//! `websearch.rs` / `shell.rs`；N3 起新增 `bookmarks.rs`——该扩展仅 in-process、
//! 无独立 bin 薄壳）。内置扩展仅以 in-process 注册（`builtin_specs()`）；
//! 进程模式 `dd_ext::run` 仅保留给 `dd-ext-system`（retired 回归）与自建进程模式扩展。
//! 宿主（dd-gui）将经 [`builtin_specs`] 拿到规格做 in-process 调用（B2）。
//! 2026-11-29 起 `bookmarks` / `system` 产品停用：0-D 将二者置于
//! `retired-builtins` feature 门控下，默认构建不编译（测试请加
//! `--features retired-builtins`）。

use crate::ExtensionSpec;

pub mod apps;
#[cfg(feature = "retired-builtins")]
pub mod bookmarks;
pub mod calc;
/// 2026-12-25：文件搜索扩展由独立 sidecar（`dd-ext-search`）迁入内置 in-process
/// （仅 in-process、无独立 bin；仅 Windows 在注册表启用，模块本体保持全平台可编译）。
pub mod filesearch;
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
    let mut specs = vec![
        apps::spec(),
        calc::spec(),
        websearch::spec(),
        shell::spec(),
        windows::spec(),
    ];
    // 文件搜索为 Windows 专属（Everything / Shell 图标 / 本地索引均 Windows 语义）；
    // 非 Windows 产品保持「文件搜索缺席」，模块与单测仍随 crate 全平台编译。
    if cfg!(windows) {
        specs.push(filesearch::spec());
    }
    specs
}

#[cfg(test)]
mod tests;
