//! 内置「文件搜索」扩展（`com.ddrun.filesearch`，Windows-only，host in-process）。
//!
//! 原 `crates/dd-ext-search` sidecar 迁入 `dd-ext::builtins::filesearch`：宿主经
//! `ExtClient::InProcess` 直接调 [`crate::serve_line`]，不再有独立 exe 与清单。
//! 运行期配置（Everything 开关 / 本地索引范围）走 [`runtime::apply_host_config`]
//! 的内存通道（保留 `DDRUN_*` / `DD_EXT_CFG_*` 环境变量作独立运行/CLI 兜底）；
//! 后台 `items_changed` 通知走 [`install_host_notifier`] 注入的宿主出口。
//!
//! **传输层（P2，2026-09-10）**：以 `everything-ipc` crate 直连 Everything 的 IPC
//! （WM_COPYDATA，纯 Rust，**无外部进程、无 DLL 随包**）为**主通道**；`es.exe` 仅在
//! 主通道不可用时作为**回落**（§9.2 P2）。主通道不可用 / 查询失败 / 超时 → 自动回落
//! `es.exe`；两者均不可用 → 引导项。P0/P1 已发布的 `es.exe` 单通道保留为回落路径。
//!
//! 功能（便捷 + 速度优化版）：
//! - **顶层**：一条「文件搜索」入口（`CommandRef::Page` → `files.results`）；
//! - **兜底**（§6.2）：每查询一条模板 `files.search.query`（title 含 `{query}`）；
//! - **子页**（§6.3，运行时 `PageHandler` 补齐）：`get_items(files.results, search_text)`
//!   经 everything-ipc（主）/ `es.exe`（回落）返回前 N 条文件项；
//! - **invoke**：回车经 `host/open_url`（`file://`）打开文件；上下文菜单三动作
//!   （v3.3 P1，协议零改动）：打开（默认主命令）/ `files.reveal.{pid}` 显示所在
//!   目录（扩展直接 `explorer /select`）/ `files.copy.{pid}` 复制路径
//!   （`ShowToast` + `host/set_clipboard`）。
//!
//! 图标（2026-09-19；2026-12-07 修 COM 口径）：文件结果**优先显示 Windows Shell 真实图标**
//! ——`crate::shell_icon` 抽 32×32 → PNG 落盘缓存（`%APPDATA%\dd-run\cache\file-icons-v2\`），
//! 经协议**零改动**的 `Icon::Path` 回传宿主；抽取失败回落**按扩展名的 12 类 Segoe glyph**
//! （`entry_glyph`，零退化）。缓存键分级见 `icon_cache_key_for`；抽图前每线程做一次
//! COM 初始化（缺则真实路径静默降级为「通用空白页」图标）。引导/入口项统一搜索图标。
//!
//! 速度打磨（扩展侧）：
//! 1. **探测缓存**：`available()` 探测结果按 TTL 缓存（默认 3s），避免每次按键
//!    都探测 Everything（IPC 轻量探活优先，回落 `es.exe -get-everything-version`）；
//!    用户在设置页关掉「Everything 搜索」（`DDRUN_DISABLE_EVERYTHING=1`）时
//!    闸门直接返回 `false`，不探测、不调用 Everything。
//! 2. **超时收紧**：探活与查询统一 `ES_TIMEOUT = 1200ms`（宿主 `get_items` 超时 2000ms，留余量）。
//! 3. **结果数自适应**：默认 30 条，评分排序稳定；海量结果只取前 N。
//! 4. **查询直透**：Everything 全部搜索语法（`ext:`/`dm:`/`path:`/通配符/正则）
//!    原样透传（例外：`-`/`/` 开头的查询前置 `^` 转义），无需扩展侧解析。
//!
//! 依赖：`fuzzy-matcher`（纯 Rust）+ `chrono` + `everything-ipc`（P2，仅 Windows）。
//! **不使用 Everything HTTP / TcpStream**（v3.1 计划期方案，v3.3 起废弃，历史见
//! `docs/search-file.md`）。协议 v1.0 冻结：**未新增任何协议方法**，完全复用 provider 模型。

pub(crate) mod runtime;
mod search;
// 本地索引回落：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），或其 IPC
// 与 es.exe 都不可用时，由该模块接管。
mod search_index;

#[cfg(test)]
use crate::{i18n::tr, Effect};
#[cfg(test)]
use dd_protocol::messages::{GetItemsParams, GetItemsResult, InvokeParams};
#[cfg(test)]
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Icon, IconKind};
#[cfg(test)]
use fuzzy_matcher::skim::SkimMatcherV2;
#[cfg(test)]
use search::*;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::{Arc, LazyLock, Mutex};
#[cfg(test)]
use std::time::Duration;

/// 扩展规格（宿主 `builtin_specs()` 使用；`dd-ext` 为唯一事实源）。
pub fn spec() -> crate::ExtensionSpec {
    search::spec()
}

/// 宿主注入运行期配置（`DDRUN_DISABLE_EVERYTHING` + `DD_EXT_CFG_*`），返回是否变化。
pub use runtime::apply_host_config;
/// 宿主注入 `items_changed` 出口（写入按 ext id 分键的有界队列）。
pub use runtime::install_host_notifier;

/// 进程启动预热（宿主聚合入口调用；幂等）：读取当前配置，后台检查 Everything /
/// 加载缓存 / 按需扫描本地索引。
pub fn warm_start() {
    search_index::warm_start();
}

#[cfg(test)]
mod tests;
