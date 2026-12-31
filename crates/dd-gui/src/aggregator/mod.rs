//! 首屏聚合层：扫描扩展 → 并行拉取 → 合并为可渲染的 [`PanelItem`] 列表。
//!
//! 对齐 [`docs/protocol.md`](../../docs/protocol.md) §5（握手）/ §6.1（顶层命令）
//! 与 [`docs/implementation.md`](../../docs/implementation.md) M1「首屏聚合」任务：
//! - **并行**：每扩展一个线程（进程对象线程独占），互不阻塞（A12 能力调用不阻塞 UI）；
//! - **错误隔离**：单个扩展失败只记入 [`SourceSummary`]，不影响其他扩展与整体渲染；
//! - **内置扩展常驻**（M4 P4 → M9 in-process）：当前启用的内置扩展
//!   （Windows 6 个 / 其他平台 5 个；apps/calc/websearch/shell/windows，Windows 另含
//!   filesearch），由宿主**内存自注册**（manifest-schema §10：
//!   内置不通过清单文件注册 → 宿主启动时直接内存构造 `LoadedExtension`）。
//!   System/Bookmarks 已停用、实现保留，不参与当前注册与聚合。**M9 起内置扩展以 in-process 方式运行**
//!   （宿主进程内直接调 `dd_ext::serve_line`，见 [`crate::ext_client`]），注册不再
//!   依赖磁盘 `dd-ext-*.exe`（[`dd_host::builtin::builtin_registrations`]），也
//!   不再物化内嵌 exe；第三方 / sidecar 仍为子进程，扩展目录中的清单与其**并存**，
//!   同 id 以内置优先。
//! - **扩展清单扫描双位置**（M7 批次 7.5）：用户数据目录 `extensions.d/`（manifest-schema
//!   §2 主位置）+ **宿主 exe 同目录 `extensions.d/` 便携 sidecar**（免安装 zip「解压即用」）；
//!   两处按 id 去重——用户目录优先覆盖分发版，sidecar 独有追加，内置仍最优先。
//! - **信任门禁**（S-05，2026-09-24）：扫描到的每个扩展经 [`dd_host::trust::assess`] 判定
//!   （来源 + 首方白名单 + 台账哈希），**只有 `AutoTrusted` 才进入 spawn 集合**——与既有的
//!   「停用集」同一手法：`exts` 保留全集（设置页要展示并允许用户批准），`active` 只留放行者。
//!   第二道门在 [`spawn_and_initialize_with_info`]（**所有子进程 spawn 的唯一入口**，含桩复热），
//!   故不存在旁路。完整方案见 `docs/security-audit-2026-09-23.md` §4.4.1。
//!
//! M3 缓存与懒加载（见 [`docs/implementation.md`](../../docs/implementation.md) §M3）：
//! - **frozen + 磁盘桩命中** → [`ExtItems::Stub`]：**不拉起进程**（A6），首屏读桩渲染；
//! - **frozen 无桩**（首次运行）→ 照常 spawn 拉取并**落盘**（下次冷启动读桩）；
//! - **fresh**（`frozen=false`）→ spawn 拉取，**不落盘**；
//! - M4 宿主 fallback 轮补充：握手后 `provider.has_fallback == true`（设计文档 §6.3
//!   "含兜底能力者一律视为 fresh"）→ **即使清单标 frozen 也不落盘**，并清除历史桩，
//!   保证进程恒 warm 可响应 `fallback_commands`；
//! - 源状态三态：Warm（进程活）/ Stub（仅桩）/ Failed（失败），供页脚展示与 A6 观察。

mod env;
mod items;
mod model;
mod scan;
mod spawn;

// 批次 B（refactor-structure-2026-10-21.md §4.2）目录化桥接：公开项经
// `pub use` 再导出，调用方的既有路径（含 benches/hot_paths.rs 的 bench 引用）
// 保持不变。
pub use env::{
    apply_filesearch_host_config, filesearch_host_env, inject_ext_settings, inject_websearch_env,
};
pub use items::{
    canonical_ext_order, custom_command_items, enumerate_recent, extract_pinned, flatten,
    pin_key_for, recent_file_item, snippet_items, to_panel_item, url_path_direct_item, RecentEntry,
};
pub use model::{
    CollectResult, ExtItems, SourceStatus, SourceSummary, CUSTOM_ITEM_PREFIX, DIRECT_ITEM_PREFIX,
    HOST_CUSTOM_EXT_ID, HOST_VERSION, PROTOCOL_VERSION,
};
pub use scan::{
    is_trusted, load_extension_sources, origin_of, pending_count, reassess_trust,
    sidecar_extensions_dir, ExtensionSources,
};
pub use spawn::{
    collect_top_level, collect_top_level_streaming, spawn_and_initialize,
    spawn_and_initialize_with_info,
};

#[cfg(test)]
mod tests;
