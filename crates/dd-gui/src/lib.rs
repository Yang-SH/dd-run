//! dd-gui：dd-run 宿主面板 UI。
//!
//! 分层：
//! - [`state`]：面板状态机纯逻辑（不依赖 egui，可单测）——R1 尖峰的
//!   "逻辑自动化"部分；
//! - [`hotkey`]：Windows 全局热键（`RegisterHotKey`，独立线程消息循环）；
//! - [`tray`]：Windows 系统托盘（设计稿 10C：左键 toggle / 右键原生菜单 /
//!   唯一退出入口，独立线程隐藏窗口 + `Shell_NotifyIconW`）；
//! - [`aggregator`]：首屏聚合（扫描扩展 → 并行拉取 `top_level_commands`
//!   → 合并为可渲染项），错误隔离 + 示例扩展兜底；
//! - [`navigation`]：页面栈（Root / 嵌套页，`GoBack`/`GoHome` 导航，A5）；
//! - [`result`]：8 种 `CommandResultKind` 裁决（A4）+ `Confirm` 挂起重发
//!   + `invoke` 参数构造；
//! - [`fallback`]：M4 兜底命令模板缓存与渲染（协议 §6.2：`{query}` 占位符
//!   替换；每扩展只拉一次，全局无匹配时展示）；
//! - [`fuzzy`]：M4 P5 nucleo 模糊匹配封装（D3-A：子序列打分，多字段取最高，
//!   大小写不敏感；拼音留作后续独立项）；
//! - [`robustness`]：M4 崩溃保护状态机（协议 §11：连续崩溃 N 次 → 熔断"暂时
//!   不可用"，恢复后清零；验收 A8）；
//! - [`theme`]：M5 批次 3 ueli 皮肤 token 源（设计稿 05 表 → 亮/暗双 `Visuals`；
//!   绘制层经 [`theme::Palette`] 取组件色，本模块是唯一 token 源）；
//! - [`embedded`]：M6 单文件分发——把 5 个内置扩展 exe 内嵌进宿主（build.rs +
//!   `assets/embed/`），运行时物化到缓存目录供 spawn（进程隔离不变）；
//! - [`app`]：业务编排（PaletteApp 状态机、进程池、协议时序；拆分自 main.rs）；
//! - [`ui`]：绘制层（面板/列表/设置页/浮层；拆分自 main.rs）；
//! - [`platform`]：系统副作用（字体加载、窗口定位、提权/资源管理器动作）；
//! - [`text`]：纯文本函数（路径/URL 形态、glyph 映射，零 egui 依赖）；
//! - `main`（bin）：eframe/egui 窗口骨架（无边框、置顶、失焦隐藏、
//!   初始隐藏），FilterBox + 分组列表 + 页脚键位提示，对应设计稿界面 01。

// ── 2026-09-05 分层重构（docs/refactor-layering-plan.md 方案 1）──────────

// 配置序列化（`settings.rs::to_json_string`）的 `json!` 键数已顶到默认递归
// 上限（128）：2026-12-07 加 `file_search_use_everything` 后触发 E0275
// 「recursion limit reached while expanding `json_internal!`」。放宽一次；
// 若后续再逼近，应改成分段构造（先 `json!` 基础块再逐键 insert），不要再加码。
#![recursion_limit = "256"]

pub mod aggregator;
pub mod app;
/// R-25：崩溃取证——panic hook 追加写 `%APPDATA%\dd-run\logs\panic.log`。
pub mod crashlog;
pub mod embedded;
/// M9 B3：扩展客户端统一抽象（内置 in-process / 第三方·sidecar 子进程）。
pub mod ext_client;
/// M9 B2：内置扩展 in-process 适配器（直接 `serve_line`，不 spawn 子进程）。
pub mod ext_inprocess;
pub mod fallback;
/// 2026-12-07：热键线程快速路径（常驻窗口 + DWM cloak，见
/// `docs/cloak-launcher-2026-12-07.md`）。跨线程共享上下文 + 准入判定。
pub mod fast_path;
/// P2-5.3①：日志落盘双后端（stderr 口径不变 + 文件滚动 5×1MB，仅 bin 入口装配）。
pub mod file_log;
pub mod fuzzy;
pub mod hotkey;
pub mod navigation;
pub mod platform;
/// N20（2026-11-22）：搜索历史——`history.json` 独立文件（个人态不随设置
/// 迁移，文件隔离承载 N5 剥离语义）；去重置顶、上限 50。
pub mod query_history;
pub mod result;
pub mod robustness;
pub mod settings;
pub mod state;
pub mod text;
pub mod theme;
pub mod tray;
pub mod ui;
/// §5.2（dd-run-改进分析.md）：检查更新——GitHub Releases `latest` 比对
/// （系统 curl，零新依赖；不做自动安装）。
pub mod update_check;
/// §5.1（dd-run-改进分析.md）：使用频次（frecency）——`usage.json` 持久化 +
/// 排序快照注入（空查询按 count 降序 / 同分 tiebreak）。
pub mod usage;

#[cfg(test)]
pub(crate) mod test_support;

// B1（dd-run-改进分析.md §3.2）：UI 快照金图（egui_kittest，仅测试编译）。
#[cfg(test)]
mod snapshot_tests;

// A-08/A-09（2026-12-06）：AccessKit 语义树断言（无 GPU，kittest 树自检）。
#[cfg(test)]
mod a11y_tests;

// B2②（dd-run-改进分析.md §3.3）：GUI 宿主侧现状注的 doc 契约锚点（仅测试编译）。
#[cfg(test)]
mod doc_contract_tests;
