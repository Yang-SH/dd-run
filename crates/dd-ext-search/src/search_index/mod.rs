//! 文件搜索本地索引回落（sidecar 私有模块）。
//!
//! **定位**：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），或其 IPC 与
//! `es.exe` 都不可用时接管文件搜索；Everything 可用时不读索引、不扫描、不改变
//! 现有排序（方案 v0.4 §1.1）。
//!
//! **落点**：本模块位于独立 crate `crates/dd-ext-search` 的 `src/search_index/`，
//! 由同 crate 的 `src/main.rs` 以普通模块 `mod search_index;` 引用，
//! 不进入 `dd-ext` lib、不增大宿主 exe。
//!
//! **阶段**：配置/根目录解析、索引内核、缓存、搜索与状态机均已就绪，并由
//! 同 crate `main.rs` 的 `available=false` 分支接入。

use dd_ext::index_scope::IndexScope;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ─── 子模块（1-E：纯搬移，对外经 glob 再导出保持原调用面）──────────
mod cache;
mod config;
mod index;
mod query;
mod roots;
mod scan;
mod state;

pub(crate) use cache::*;
pub(crate) use config::*;
pub(crate) use index::*;
pub(crate) use query::*;
pub(crate) use roots::*;
pub(crate) use scan::*;
pub(crate) use state::*;

#[cfg(test)]
mod tests;
