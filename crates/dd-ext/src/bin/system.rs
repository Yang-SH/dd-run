//! dd-ext-system —— 薄壳：保留扩展 `spec()` 的独立进程入口（仅开发/回归使用）。
//!
//! in-process 调用由宿主（dd-gui）经 `dd_ext::builtins::system::spec()` 走，不 spawn 此进程。
//! 2026-11-29 起产品已停用 System；本入口仅供开发与保留代码回归使用。

use dd_ext::run;

fn main() {
    run(&dd_ext::builtins::system::spec());
}
