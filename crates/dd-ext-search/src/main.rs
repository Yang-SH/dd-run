//! dd-ext-search —— 内置「文件搜索」扩展（`com.ddrun.filesearch`，Windows-only）。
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
//!   目录（扩展进程直接 `explorer /select`）/ `files.copy.{pid}` 复制路径
//!   （`ShowToast` + `host/set_clipboard`）。
//!
//! 图标（2026-09-19；2026-12-07 修 COM 口径）：文件结果**优先显示 Windows Shell 真实图标**
//! ——`dd_ext::shell_icon` 抽 32×32 → PNG 落盘缓存（`%APPDATA%\dd-run\cache\file-icons-v2\`），
//! 经协议**零改动**的 `Icon::Path` 回传宿主；抽取失败回落**按扩展名的 12 类 Segoe glyph**
//! （`entry_glyph`，零退化）。缓存键分级见 [`icon_cache_key_for`]；抽图前每线程做一次
//! COM 初始化（缺则真实路径静默降级为「通用空白页」图标）。引导/入口项统一搜索图标。
//!
//! 速度打磨（扩展侧，零宿主改动即可生效）：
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
//! [`docs/search-file.md`](../../../docs/search-file.md)）。协议 v1.0 冻结：
//! **未新增任何协议方法**，完全复用 provider 模型。

mod search;
// 本地索引回落：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），或其 IPC
// 与 es.exe 都不可用时，由该 sidecar 私有模块接管。
mod search_index;

use dd_ext::run;
#[cfg(test)]
use dd_ext::{i18n::tr, Effect};
#[cfg(test)]
use dd_protocol::messages::{GetItemsParams, GetItemsResult, InvokeParams};
#[cfg(test)]
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Icon, IconKind};
#[cfg(test)]
use fuzzy_matcher::skim::SkimMatcherV2;
use search::*;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::{Arc, LazyLock, Mutex};
#[cfg(test)]
use std::time::Duration;

fn main() {
    // T7：日志后端先初始化（幂等），再启动本地索引预热，避免预热线程早期日志丢失。
    dd_protocol::logging::init();
    // 真机核对生效状态用（用户可在设置页切换 Everything 搜索）。
    log::info!(
        "[dd-ext-filesearch] Everything 搜索：{}",
        if everything_disabled() {
            "关闭（使用内置索引）"
        } else {
            "开启"
        }
    );
    search_index::warm_start();
    run(&spec());
}

#[cfg(test)]
mod tests;
