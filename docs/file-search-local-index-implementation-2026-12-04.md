# 文件搜索本地索引回落 · 实施任务分解（Agent 可执行版）

> **状态**：已完成（T0–T14 全部完成 + 腿 14 修复复测；体积例外已接受） ｜ **版本**：v2.8 ｜ **日期**：2026-12-04
> **决策来源**：[file-search-local-index-plan-2026-12-03.md](./file-search-local-index-plan-2026-12-03.md) v0.4（方案定案）——本文只做任务拆分，不新增产品决策、不改变方案边界。
> **关联**：[search-file.md](./search-file.md)（权威技术口径）· [search.md](./search.md)（用户指南）· [implementation.md](./implementation.md)（测试台账）· [protocol.md](./protocol.md)（冻结契约）· [manifest-schema.md](./manifest-schema.md)（冻结契约）· [INDEX.md](./INDEX.md)

---

## 1. 文档定位与执行口径

### 1.1 本文解决什么

把方案 v0.4 的 P1/P2/P3 批次拆成 **15 个可独立执行、可独立验收** 的任务（T0–T14）。每个任务给出：

1. 目标、前置依赖、允许改动的文件白名单；
2. 具体实施步骤（含必须实现的接口/符号）；
3. 必须新增或适配的测试用例清单；
4. 可复制的验收命令与量化断言；
5. 完成定义（DoD）、回滚方式、需要上报的阻塞条件。

任务之外的内容（协议、宿主生产代码、清单、依赖）**一律不允许顺带修改**。方案 §1.3 / §12 的不做项（拼音、全盘索引、内容搜索、Everything 语法、父目录匹配、实时监视、设置页 UI、网络/UNC 根、自动刷新根页内联、自动删除用户缓存）不因本实施文档解冻；P4 可选增强（附录 D）另立项，不在 T0–T14 内实现。

### 1.2 Agent 工作协议（每个任务都必须遵守）

| # | 约定 |
|---:|---|
| 1 | **一次只做一个任务**：开工前读本任务 + 对应方案章节，结束前跑完本任务验收命令。 |
| 2 | **改动白名单**：`git diff --name-only` 必须是本任务「改动面」列出的文件；出现白名单外文件立即回退并上报。 |
| 3 | **不自动 commit / push**：只改工作副本，由人工审核提交。 |
| 4 | **零新增依赖**：`Cargo.toml` 与 `Cargo.lock` 必须零 diff；禁止新增 crate、dev-dependency、build script。 |
| 5 | **零冻结契约改动**：不新增协议方法/字段/错误码，不改 sidecar 清单与能力声明。 |
| 6 | **测试先失败后通过**：行为型任务先写/改断言（红），再实现到绿；纯数据格式任务可先写格式测试。 |
| 7 | **测试确定性**：单测不得读取真实桌面/文档/下载、不得依赖本机 Everything/es.exe、不得写真实 APPDATA；全部用注入临时根与显式路径。 |
| 8 | **不写行号锚**：文档与注释用「文件 + 符号名」引用，禁止 `x.rs:行号`（docscan 会 fail）。 |
| 9 | **日志隐私**：只记计数、耗时、状态，不记文件名/路径。 |
| 10 | **阻塞即停**：遇到方案未覆盖的接口歧义、Windows API 不可用、测试环境不可用，停止并输出「现象 + 已尝试步骤 + 需要决策的问题」，不要猜测实现。 |

### 1.3 任务状态总表

> 执行者每完成一个任务，把对应行状态改为「已完成（日期 / 关键数字）」。

| 任务 | 批次 | 名称 | 前置 | 状态 |
|---|---|---|---|---|
| T0 | 准备 | 基线冻结与开工自检 | 无 | 已完成（2026-12-04；UNIT 55/0/0，WS 827/0/13，sidecar 868,352 B） |
| T1 | P1 | 配置与根目录解析 | T0 | 已完成（2026-12-04；13 条配置测试，sidecar 68/0/0） |
| T2 | P1 | 索引数据模型与扫描构建 | T1 | 已完成（2026-12-04；26 条 P1 测试，sidecar 81/0/0） |
| T3 | P1 | 缓存格式与严格校验 | T2 | 已完成（2026-12-04；12 条缓存测试，sidecar 93/0/0） |
| T4 | P1 | 搜索候选筛选与便宜预排 | T2 | 已完成（2026-12-04；12 条搜索测试，sidecar 105/0/0） |
| T5 | P1 | 状态机、生命周期、并发与通知 | T1–T4 | 已完成（2026-12-04；18 条状态测试，sidecar 123/0/0） |
| T6 | P1 | P1 边界闭合与单测审计 | T5 | 已完成（2026-12-04；73 条 P1 测试，sidecar 128/0/0） |
| T7 | P2 | search.rs 接线、文案与计时 | T6 | 已完成（2026-12-04；3 个既有用例改为 Disabled 注入，`available=false` 接本地索引） |
| T8 | P2 | 本地结果渲染与截断提示 | T7 | 已完成（2026-12-04；9 条 T8 测试，bin 141/0/0） |
| T9 | P2 | 回落决策、提示副标题与宿主内联测试 | T8 | 已完成（2026-12-04；3 条 T9 测试 + dd-gui 内联过滤 2 条，bin 144/0/0） |
| T10 | P2 | CI / 验收工具的环境豁免口径 | T7 | 已完成（2026-12-04；conformance/fault 注入禁用变量；GNU 门禁受本机 mingw 空格路径阻塞，已用 MSVC 工具链等效验证 conformance 通过） |
| T11 | P2 | P2 全量门禁与体积实测 | T8–T10 | 已完成（2026-12-04；门禁全绿，UNIT 144/0/0、WS 917/0/13；体积 **例外**：868,352 → 1,039,360 B（+171,008 B ≈ 167 KB），超 64 KB 硬门，维护者决定接受并另立项优化；GNU 打包口径受本机 mingw 空格路径阻塞） |
| T12 | P3 | 文档回写批 | T11 | 已完成（2026-12-04；`search-file.md` v3.18 §11、`search.md` v1.5、双语 README、ALTRun 对照 §3.1/§8、功能总览 §2.4、清单 §3.5、implementation、路线图 S6、INDEX、CHANGELOG 与方案/实施文档自身；docscan 四联检 0） |
| T13 | P3 | 真机验收矩阵（15 腿） | T11 | 已完成（2026-12-04；隔离 APPDATA 真机 **15/15 通过**。腿 14 首次复现定位为「边车重生首请求先于缓存加载返回 Building，缓存命中未通知」→ 补 `notify_page()` + 回归测试后复测通过；证据 `target/acceptance/t13-20261204/T13-evidence.md`） |
| T14 | P3 | 性能实测与台账收口 | T13 | 已完成（2026-12-04；release 合成 3 万条：缓存写 22.03 ms / 读 6.78 ms、搜索 p50 6.34 ms / p95 8.01 ms、全命中截断 3000（7.89 ms）；真机 30,010 文件扫描 55 ms、稳态索引内存增量 6.22 MB；首次查询无缓存 130 ms 返回 Building；有缓存首查竞态已由 `notify_page()` 修复；sidecar 体积 1,039,872 B（+171,520 B，例外延续）） |

### 1.4 依赖图与可并行关系

```text
T0 → T1 → T2 ──┬→ T3 ─┐
               └→ T4 ─┴→ T5 → T6 → T7 ──┬→ T8 → T9 ─┐
                                        └→ T10 ─────┴→ T11 → T12
                                                          └→ T13 → T14
```

- T3 与 T4 在 T2 完成后可并行（互不引用）。
- T10 只改 `tools/`，与 T8/T9 无文件交集，可在 T7 后并行。
- T12 文档批与 T13 真机批都在 T11 之后；T14 必须等 T13 的数据。

### 1.5 通用门禁命令（各任务按需引用）

| 代号 | 命令 | 用途 |
|---|---|---|
| G-FMT | `cargo fmt --all --check` | 格式 |
| G-CLIPPY | `cargo clippy --workspace --all-targets -- -D warnings` | 静态检查（含测试目标） |
| G-UNIT | `cargo test -p dd-ext --bin dd-ext-search` | sidecar 单测（含 `search_index` 模块内测试） |
| G-UNIT-INDEX | `cargo test -p dd-ext --bin dd-ext-search search_index::` | 只跑索引模块测试 |
| G-WS | `cargo test --workspace` | 全仓单测 |
| G-DOC | `node tools/docscan.mjs` | 文档链接 / INDEX 行数 / 路径 / 行号锚四联检 |
| G-CLI | `node tools/test-suite.mjs run cli-integration --platform windows` | Windows CLI conformance 腿 |
| G-SIZE | `cargo build -p dd-ext --release --bin dd-ext-search` 后比对产物体积 | 体积门 |

> Windows 本机产物路径以 `target/release/dd-ext-search.exe` 为准；若使用自定义 `CARGO_TARGET_DIR`，以实际产物为准并记录。

---

## 2. P1：索引内核（`src/search_index.rs`）

> **模块落点**：新增 crates/dd-ext/src/search_index.rs（仓库根相对全路径仅在此处用普通文本表述；文档内反引号统一用短形式 `src/search_index.rs`，避免 docscan 把未创建文件判为缺失）。
> **编译方式**：由 `crates/dd-ext/src/bin/search.rs` 顶部 `#[path = "../search_index.rs"] mod search_index;` 纳入 `dd-ext-search` bin；不进入 `dd-ext` lib，不增大宿主 exe。
> **P1 临时约定**：T1 建文件时在模块头加 `#![allow(dead_code)] // P1 临时：T7 接线后删除`。T7 必须删除该行，最终代码不允许残留。

### T0 · 基线冻结与开工自检

| 项 | 内容 |
|---|---|
| 目标 | 在改任何代码前冻结可对比基线，确认方案假设与仓库现状一致。 |
| 前置 | 无 |
| 改动面 | **无文件改动**（只读 + 记录） |
| 交付 | 一份基线记录（任务报告或临时笔记），含下列数字与结论 |

**实施步骤**

1. 记录 `git rev-parse --short HEAD`、当前分支、`git status --porcelain`（工作副本必须干净；不干净先上报）。
2. 跑 G-UNIT、G-WS，记录 passed / failed / ignored 三个数字。
3. 跑 `cargo build -p dd-ext --release --bin dd-ext-search`，记录 `dd-ext-search.exe` 字节数（体积基线）。
4. 核对 `crates/dd-ext/Cargo.toml` 的 windows-sys 特性位是否已含：`Win32_UI_Shell`、`Win32_System_Com`、`Win32_System_Threading`、`Win32_Storage_FileSystem`、`Win32_Foundation`。缺任何一项 → **停止并上报**（方案 §9.2 明确本方案不改 Cargo）。
5. 确认 `src/search_index.rs` 不存在、`search.rs` 中没有 `mod search_index`。
6. 确认方案 §5.5 的缓存目录 `%APPDATA%\dd-run\cache\` 在本机存在或可创建（只检查，不写入）。

**验收标准**

- [ ] 基线记录含 HEAD、单测三数、sidecar 字节数、特性位核对结论。
- [ ] 工作副本零改动（`git status --porcelain` 为空）。
- [ ] 若任一前提不成立，已在任务报告中列为阻塞，未继续 T1。

**完成定义**：基线数字已记录且可复现；无代码改动。

**回滚**：无需回滚。

---

### T1 · 配置与根目录解析

| 项 | 内容 |
|---|---|
| 目标 | 实现 `Config` 的默认值、环境变量覆盖、钳制、根目录解析与规范化、范围签名；全部为纯函数或可注入，测试不写进程环境。 |
| 前置 | T0 |
| 改动面 | 新增 `src/search_index.rs`（模块头、`Config`、根解析、FNV 辅助、本任务测试）；`src/bin/search.rs` 仅加 `#[path] mod search_index;` 一行（T7 之前模块未接线，需临时 `allow(dead_code)`） |
| 交付 | 可编译的配置层 + 本任务单测全绿 |

**必须实现的接口（名称可按实现微调，语义不得变）**

```rust
pub(super) struct Config {
    pub roots: Vec<PathBuf>,
    pub max_depth: usize,        // 1..=16
    pub max_entries: usize,      // 1_000..=200_000
    pub refresh_minutes: u64,    // 5..=10_080
    pub excludes: Vec<String>,   // 小写目录名
    pub disabled: bool,
}

/// 纯函数：从注入的键值对构造配置。测试只调用它，不触碰进程环境。
fn config_from_pairs<'a>(
    pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    home: &Path,
    known: &KnownFolders,
) -> Config;

fn config_from_env() -> Config;                 // 生产：读取进程环境 + 系统已知文件夹
fn scope_sig(cfg: &Config) -> u64;              // FNV-1a 64：规范化根 + 深度 + 上限 + 小写排除项（排序）
fn fnv1a64(bytes: &[u8]) -> u64;

struct KnownFolders { desktop: PathBuf, documents: PathBuf, downloads: PathBuf }

fn normalize_roots(raw: &[PathBuf], drive_type: impl Fn(&Path) -> Option<u32>) -> Vec<PathBuf>;
fn is_local_root(path: &Path, drive_type: Option<u32>) -> bool; // DRIVE_REMOTE(4) 拒绝
```

**实施步骤**

1. 模块头写清「sidecar 私有、仅 Everything 不可用时启用、P1 不接线」。
2. 实现环境优先级：`DD_EXT_CFG_INDEX_*`（宿主预留）> `DDRUN_INDEX_*` > 默认值；`DDRUN_DISABLE_LOCAL_INDEX=1` 与 `DD_EXT_CFG_INDEX_DISABLE=1` 等价关闭。环境变量在 sidecar 进程启动时读取，改变后需重启 dd-run（sidecar 被回收后下次 spawn 也会重新读取）。环境读取与根解析只在 loader / 扫描线程执行；`search` / `status` 不读环境、不碰磁盘。
3. 默认根 = 桌面 / 文档 / 下载（不含 `%USERPROFILE%` 本身）；Windows 用 `SHGetKnownFolderPath(FOLDERID_Desktop / Documents / Downloads)`，失败回落 `%USERPROFILE%\Desktop` 等；非 Windows 用 `$HOME` 同名子目录（仅供测试路径）。若用户显式把根设为 `%USERPROFILE%`，文档建议同时把 `AppData` 加入排除（提示，不强制）。
4. `DDRUN_INDEX_ROOTS`：`;` 分隔；仅展开 `~/` 前缀；不做 `%VAR%` 展开；相对路径与 UNC（`\\`）拒绝；`\\?\C:\...` 先剥离 `\\?\`，`\\?\UNC\...` 仍拒绝；Windows 对盘符根用 `GetDriveTypeW`，`DRIVE_REMOTE` 拒绝；未设或空 → 默认三项（关闭索引请用 `DDRUN_DISABLE_LOCAL_INDEX=1`）。若企业环境把桌面/文档/下载重定向到 UNC，则视为无可用根 → 后续 `Failed` → 引导项；用户可用 `DDRUN_INDEX_ROOTS` 指向本地目录。所有 Win32 调用集中在 `cfg(windows)` 小函数并附 `// SAFETY:` 注释。
5. 根去重：规范化（Windows 小写、去尾分隔符）后去重；嵌套根（一个根在另一个根下）跳过较深者。
6. 深度 1–16、上限 1,000–200,000、刷新 5–10,080 分钟，越界钳制；非法字符串记 `warn` 并回落默认。
7. `DDRUN_INDEX_EXCLUDE`：`;` 分隔目录名，最多 32 项、每项 ≤64 字符；未设/空 = 默认排除表；显式 `none` = 不排除。默认表见方案 §5.3。
8. 实现 `scope_sig`，对象 = 实际存在且被接受的根（规范化 + 排序）+ 深度 + 上限 + 小写排除项（排序）。
9. 解析根目录的线程在调用 `SHGetKnownFolderPath` 前 `CoInitializeEx(NULL, COINIT_APARTMENTTHREADED)`（`RPC_E_CHANGED_MODE` 视为已初始化），成功则结束时 `CoUninitialize`；失败走回落路径。
10. `search.rs` 顶部加模块声明；模块头临时 `allow(dead_code)`。

**必须新增的测试（`src/search_index.rs` 内 `#[cfg(test)]`）**

- [ ] `config_defaults_when_env_unset`：三根、深度 4、上限 30000、60 分钟、默认排除表。
- [ ] `config_env_priority_dd_ext_over_ddrun`：同一键两前缀并给，取 `DD_EXT_CFG_INDEX_*`。
- [ ] `config_invalid_values_fall_back_to_defaults`：非数字、负数、空串。
- [ ] `config_clamps_depth_entries_refresh`：0 / 极大值 → 边界值。
- [ ] `config_exclude_default_none_and_semicolon_cap`：默认 / `none` / 超 32 项 / 单项超 64 字符。
- [ ] `config_roots_tilde_expansion_and_semicolon`：`~/Docs;D:\Work`。
- [ ] `config_roots_reject_unc_and_relative`：`\\server\share`、`..\x`、`\\?\UNC\...`。
- [ ] `config_nested_roots_dedupe_and_skip_deeper`：`C:\A` 与 `C:\A\B` 只留前者；大小写重复只留一个。
- [ ] `config_scope_sig_changes_on_roots_depth_max_excludes`：逐项改一个 → 签名变化；无关项不变。
- [ ] `config_disable_flag_both_forms`：两个禁用变量各自生效。
- [ ] `config_local_root_rejects_remote_drive_type`：注入 `Some(4)` 拒绝、`Some(3)` 接受。

**验收标准**

- [ ] G-UNIT-INDEX 中 `config_` 前缀用例全绿。
- [ ] 测试代码中无 `std::env::set_var` / `remove_var`（`rg "env::set_var|env::remove_var" src/search_index.rs` 为空）。
- [ ] `Cargo.toml` / `Cargo.lock` 零 diff。
- [ ] G-CLIPPY 对 `dd-ext` 零警告（临时 `allow(dead_code)` 只允许出现在模块头且标注 T7 删除）。

**完成定义**：配置层可独立测试；生产路径未调用（T5 才接 loader 线程）。

**回滚**：删除 `src/search_index.rs` 与 `search.rs` 的 `mod` 行，工作副本回到 T0。

---

### T2 · 索引数据模型与扫描构建

| 项 | 内容 |
|---|---|
| 目标 | 实现紧凑索引结构、显式栈扫描、深度/上限/排除/隐藏/系统/reparse/不可读目录处理、根去重后的构建；可注入取消回调。 |
| 前置 | T1 |
| 改动面 | `src/search_index.rs`（数据模型、扫描、构建、本任务测试） |
| 交付 | `build_index` 产出 `Index`，本任务单测全绿 |

**必须实现的接口**

```rust
pub(super) struct LocalHit { pub name: String, pub dir: String, pub size: u64,
                             pub modified: i64, pub is_dir: bool }

pub(super) struct Index {
    lower_names: String,       // 名称小写，'\n' 分隔
    display_names: String,     // 显示名称，'\n' 分隔（与 lower 独立偏移）
    info: Vec<EntryInfo>,      // 按 lower_start 升序
    dirs: Vec<Box<str>>,       // dir_id 共享
    built_at: u64,
    scope_sig: u64,
    truncated: bool,
    max_entries: usize,
    incomplete: bool,
    unreadable: u32,
    roots_readable: usize,     // 成功打开的根数（运行期字段，不参与缓存）
}

#[repr(C)]
struct EntryInfo {
    // 按 8 字节对齐重排（size/modified 在前），保证 size_of == 32；
    // 缓存按字段逐项读写，不依赖裸切片 cast。
    size: u64, modified: i64,
    lower_start: u32, name_start: u32, dir_id: u32,
    char_len: u16, flags: u8, _pad: u8,
}

enum BuildOutcome { Completed(Index), Cancelled }

fn build_index(cfg: &Config, cancel: &dyn Fn() -> bool) -> BuildOutcome;
fn skip_dir_reparse(is_dir: bool, is_reparse: bool) -> bool;   // 纯谓词，测试注入
fn is_hidden_or_system(attrs: u32, is_windows: bool, name: &str) -> bool; // 纯谓词，测试注入

/// 仅测试：由现成命中构造 Index，供 T4/T8/T9 的 Prebuilt 用例使用。
#[cfg(test)]
pub(super) fn index_from_hits(hits: Vec<LocalHit>, truncated: bool, max_entries: usize) -> Index;
```

**实施步骤**

1. 实现 `Index` / `EntryInfo`，加编译期断言 `const _: () = assert!(size_of::<EntryInfo>() == 32);`。
2. 扫描用显式栈 `(PathBuf, depth)`；根的直接子项 depth 0；仅当 `depth + 1 < max_depth` 才下钻（默认 4 → 根下最多 4 级名称）。
3. `read_dir` 失败：子目录 `unreadable += 1` 后继续；**根目录本身**不可读 → `incomplete = true`（索引仍可用，但不写缓存，由 T5 处理）。
4. 每个目录的子项按小写名称排序，保证索引顺序与平局行为可复现。
5. 逐项：非 UTF-8 / 含控制字符名称跳过；`metadata()` 失败跳过；Windows `FILE_ATTRIBUTE_HIDDEN(0x2)` / `SYSTEM(0x4)` 跳过（非 Windows `.` 前缀视为隐藏）；目录 reparse point 跳过（junction / symlink 环）；文件级 reparse 仍收录（OneDrive 占位符）。
6. 目录名命中排除表（大小写不敏感）跳过；文件不参与排除。
7. 达到 `max_entries` 立即停止全部扫描（后续根不再扫描），`truncated = true`。
8. `dirs` 去重：父目录完整路径按 `dir_id` 共享。
9. 每 2048 个条目 `yield_now()`；Windows 扫描线程 `SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL)`，失败忽略。
10. 取消：扫描循环定期调用注入的 `cancel()`；该回调**必须廉价**（是否探测 Everything、如何节流由调用方 T5 决定）；生产实现由 T5 传入「距上次检查 ≥2 秒才探测一次 `everything_available()`」的闭包；测试传 `|| true` / 计数器。
11. 名称合法性：Windows 文件名不含 `\n` / `\r` / NUL；扫描仍防御性跳过。

**必须新增的测试**

- [ ] `scan_depth_semantics_includes_four_levels_only`：根下第 1–4 级名称收录，第 4 级目录的子项（第 5 级）不收录（对应方案 §5.3「a/b/c/d」语义）。
- [ ] `scan_records_files_and_dirs_with_flags`：`is_dir`、`size`、`modified`、`dir` 正确。
- [ ] `scan_skips_hidden_and_system`：Windows 创建文件后用 `SetFileAttributesW` 置 `FILE_ATTRIBUTE_HIDDEN` / `SYSTEM` 再扫描，断言跳过；非 Windows 用 `.` 前缀（`#[cfg]` 双实现）。
- [ ] `scan_skips_excluded_dirs_case_insensitive`：`node_modules` / `.GIT` 不收录。
- [ ] `scan_stops_at_max_entries_sets_truncated`：上限 10 → 恰好 10 条且 `truncated=true`。
- [ ] `scan_unreadable_subdir_counts_and_continues`：Unix 权限夹具验证子目录不可读时继续；Windows 由 T6 / 真机覆盖（ACL 夹具另计）。
- [ ] `scan_unreadable_root_marks_incomplete`：根不可读 → `incomplete=true`。
- [ ] `scan_skips_dir_reparse_predicate`：`(is_dir=true, reparse=true)` 跳过；文件 reparse 收录。
- [ ] `scan_cancel_callback_stops_build`：第 N 次调用返回 true → `BuildOutcome::Cancelled`，半成品索引不返回。
- [ ] `scan_orders_children_deterministically`：同一目录多次构建条目顺序一致。
- [ ] `entry_info_is_32_bytes`：编译期 + 运行时双断言。
- [ ] `scan_skips_non_utf8_and_control_names`：非 UTF-8 名称由 `name_os.to_str()` 跳过；纯函数锁定空名/控制字符规则。

**验收标准**

- [ ] G-UNIT-INDEX 中 `scan_` / `entry_info_` 用例全绿。
- [ ] 测试只使用临时目录辅助器（见 §3.2），不读真实桌面/文档/下载。
- [ ] G-CLIPPY 零警告（Win32 unsafe 均有 `// SAFETY:`）。
- [ ] 代码中无 `unwrap()` 直接作用于 `read_dir` / `metadata` 返回值（允许 `unwrap_or` / `ok()?`）。

**完成定义**：给定临时目录树，构建出的条目数量、层级、标志与预期逐项一致；取消/上限/不可读路径不 panic。

**回滚**：回退到 T1 的 `search_index.rs` 版本。

---

### T3 · 缓存格式与严格校验

| 项 | 内容 |
|---|---|
| 目标 | 按方案 §5.5 实现 96 字节头 + 四段载荷的二进制缓存；原子替换写入；加载逐字段校验，任何失败都回落重建且绝不 panic。 |
| 前置 | T2 |
| 改动面 | `src/search_index.rs`（缓存读写、校验、本任务测试） |
| 交付 | `save_cache` / `load_cache` + 校验器 + 单测全绿 |

**必须实现的接口**

```rust
fn cache_path(appdata: &Path) -> PathBuf;             // <appdata>/dd-run/cache/file-index/index.bin
fn save_cache(path: &Path, index: &Index) -> io::Result<()>;
fn load_cache(path: &Path, expected_sig: u64, now: u64, max_entries: usize) -> Option<Index>;

#[cfg(test)]
fn load_cache_bytes(bytes: &[u8], expected_sig: u64, now: u64, max_entries: usize) -> Option<Index>; // 便于构造坏样本
```

**实施步骤**

1. 头部 96 字节按方案 §5.5 表逐字段小端写入；保留 16 字节全 0；`checksum` = FNV-1a 覆盖 `96..EOF`。
2. 载荷顺序固定：`dirs`（每条 `u32 len + UTF-8 bytes`，整区含 4 字节前缀等于 `dirs_len`）→ `lower_names`（名称 + `\n`）→ `display_names`（同上）→ `info`（`entry_count × 32`）。
3. 写入：同目录临时文件 `index.bin.tmp.<pid>` → `write_all` → `sync_all`（可选）→ `rename` 原子替换；失败只记日志。两个 sidecar 实例短暂重叠时各写各的临时文件，最后完成者胜出，内容等价、无损坏。进程在 `rename` 前被杀时，旧 `index.bin` 保持不变，残留临时文件由加载前清理。
4. 加载前清理同目录**超过 1 小时**的 `index.bin.tmp.*`；不删新鲜临时文件。
5. 读取先 `metadata().len()` 拒绝 >64 MB，再 `Read::take(64 MB + 1)` 读取并核对实际字节数；禁止把字节切片直接 cast 成 `&[EntryInfo]`，必须逐字段小端读取并 `checked_add` / `checked_mul`。
6. 逐项校验（任一失败返回 `None` 并记 `debug` 原因）：文件大小恒等式、魔数/版本、校验和、`info_len == entry_count × 32`、偏移严格递增且 < 对应长度、每个名称区段最后字节为 `\n`、UTF-8 解码、`dir_id < dir_count`、`char_len ∈ 1..=4096`、未知标志位、`built_at <= now + 300`、`scope_sig` 匹配、`entry_count <= 200_000`、各长度 <= 64 MB。校验和只用于**损坏检测**，不承担对抗性完整性；所有字段仍做边界校验，缓存是当前用户本地数据，不构成新的权限边界。
7. 过期不由本层判定（T5 用 `built_at` + `refresh_minutes`）；`max_entries` 不落盘，由加载参数传入当前配置值。
8. APPDATA 缺失 / 目录只读：`save_cache` 返回 `Err`，调用方只记日志；`load_cache` 返回 `None`。

**必须新增的测试**

- [ ] `cache_roundtrip_preserves_all_fields`：名称/目录/大小/mtime/is_dir/truncated/scope_sig/built_at/上限。
- [ ] `cache_loads_empty_index`：零条目索引可往返。
- [ ] `cache_rejects_bad_magic_and_version`：改字节后 `None`。
- [ ] `cache_rejects_size_identity_mismatch`：截断 / 追加 1 字节。
- [ ] `cache_rejects_info_len_and_offset_bounds`：`info_len` 不匹配、首偏移非 0、`name_start` 越界。
- [ ] `cache_rejects_checksum_and_unknown_flags`：逐位翻转、置未知位。
- [ ] `cache_rejects_invalid_utf8_and_char_len`：名称区非法 UTF-8、`char_len` 与实际字符数不符。
- [ ] `cache_rejects_scope_mismatch_and_future_built_at`：签名不同；`built_at = now + 301`。
- [ ] `cache_rejects_oversized_declared_lengths_without_allocation`：头部声明 `lower_len` / `display_len` / `info_len` 超上限但文件很小 → `None`，不按声明长度分配内存。
- [ ] `cache_reader_bounded_by_64mb`（可选，当前未纳入）：用惰性 `Read` 桩验证读取上限；避免在普通单测中分配超大缓冲。
- [ ] `cache_atomic_write_and_stale_tmp_cleanup`：写后无 `.tmp` 残留；预置 2 小时前临时文件被清、新鲜临时文件保留。
- [ ] `cache_write_failure_keeps_target`：父路径不可创建 / 写入失败 → 返回 `Err`，不破坏原有文件。

**验收标准**

- [ ] G-UNIT-INDEX 中 `cache_` 用例全绿。
- [ ] 所有坏样本路径均返回 `None` / `Err`，无 panic、无 OOM（测试内不构造 >64 MB 实文件，用头部声明伪造）。
- [ ] 缓存写入只在显式路径发生；测试不写真实 APPDATA。
- [ ] `rg "as_slice|from_raw_parts" src/search_index.rs` 无缓存反序列化用法。

**完成定义**：好样本往返逐字段一致；坏样本逐项被拒；临时文件与原子替换行为可测。

**回滚**：回退到 T2 版本（缓存函数可整体删除，不影响扫描）。

---

### T4 · 搜索候选筛选与便宜预排

| 项 | 内容 |
|---|---|
| 目标 | 在长串上做一次扫描式命中、多词 AND、候选上限与确定性预排；不实现最终评分（由 search.rs 的 `score()` 负责）。 |
| 前置 | T2（可与 T3 并行） |
| 改动面 | `src/search_index.rs`（`search_in` / `search` / `status` / 预排 / 本任务测试） |
| 交付 | `LocalSearch` / `LocalStatus` 可独立测试；本任务单测全绿 |

**必须实现的接口**

```rust
pub(super) enum LocalSearch {
    Ready { hits: Vec<LocalHit>, truncated: bool, max_entries: usize },
    Building,
    Unavailable,
    Disabled,
}
pub(super) enum LocalStatus { Deferred, Loading, Ready, ReadyTruncated, Failed, Disabled }

pub(super) const CANDIDATE_LIMIT: usize = 3_000;

pub(super) fn search_in(index: &Index, query: &str) -> LocalSearch; // 纯函数，Global 与测试共用
/// 内部实现：limit 由 `search_in` 传 `CANDIDATE_LIMIT`；测试用 0/1 覆盖边界。
fn search_candidates(index: &Index, query: &str, limit: usize) -> LocalSearch;
pub(super) fn search(query: &str) -> LocalSearch;        // Global 状态入口（T5 接状态机）
pub(super) fn status() -> LocalStatus;
pub(super) fn status_of(index: &Index) -> LocalStatus;    // 纯函数：Ready / ReadyTruncated（供 Prebuilt 测试模式）
```

**实施步骤**

1. 查询规范化：`trim` + 截断到 256 字符（宿主已限长，双保险）+ 小写；空 → 空候选。
2. 分词：去掉双引号后按空白切分；单引号保留为普通字符；去重；最多 8 个 token；全空 → 空候选（不是 hint）。
3. 每个 token 在 `lower_names` 上 `match_indices`，用 `partition_point(info, |e| e.lower_start <= pos) - 1` 映射到条目 id；升序去重。
4. 多 token = AND：按集合大小升序取最小集合，再与其余集合双指针/二分求交；交集为空提前结束。
5. 候选 > `CANDIDATE_LIMIT` 时执行便宜预排（方案 §5.4.2 四档 + 长度惩罚），排序 `rank desc, id asc`，截断到 3000；候选 ≤3000 **不预排**，保持交给 `score()`。分值表：
   - 名称与查询完全相同（单词查询）→ 100；
   - 命中位置在名称开头 → 90；
   - 前一字符属于 `" -_.()[]"` → 80；
   - 其他位置 → `60 - min(char_pos, 20) × 0.25`；
   - 长度惩罚 → `min(char_len - query_chars, 40) × 0.1`，`query_chars` = 去掉空白与双引号后的整条查询字符数。
   - 预排对每个候选取名称切片上的首个命中位置；多词时用「命中数最少的 token」近似，不额外维护位置表。
6. 返回 `LocalSearch::Ready` 前把候选映射为 `LocalHit`；`truncated` / `max_entries` 从 `Index` 透传。
7. `search()` / `status()` 全局入口在本任务只放最小占位（未接线时 `search()` 返回 `Building`、`status()` 返回 `Deferred`），完整等待/重建/通知语义在 T5 替换实现；本任务测试只覆盖 `search_in` 与 `search_candidates`。
8. `status()` 只读状态，不触发构建；`Ready` 且 `truncated` → `ReadyTruncated`。
9. 不识别 `ext:` / `path:` / 通配符 / 正则，按字面匹配。

**必须新增的测试**

- [ ] `search_exact_prefix_word_and_contains_inputs`：四类命中都能进入候选。
- [ ] `search_is_case_insensitive`：`REPORT` 命中 `report.txt`。
- [ ] `search_chinese_substring_and_mixed`：中文子串、中英混合。
- [ ] `search_unicode_lowercase_expansion`：名称含 `İ` 时 lower / display 偏移不串位，仍可命中。
- [ ] `search_multi_token_and_dedup_cap8`：AND、顺序无关、重复词去重、第 9 个 token 被截断。
- [ ] `search_each_entry_once_and_no_cross_name`：同名多次只一条；token 不跨名称误命中。
- [ ] `search_empty_blank_and_quotes_returns_no_hits`：空 / 空白 / 仅双引号。
- [ ] `search_candidate_limit_truncation_deterministic`：构造 >3000 命中，结果 ≤3000 且多次运行顺序一致。
- [ ] `search_candidate_limit_zero_and_one`：`search_candidates(..., 0)` 返回空、`..., 1` 恰好 1 条，不 panic。
- [ ] `search_query_truncated_to_256_chars`：超长查询不 panic 且按前 256 字符处理。

**验收标准**

- [ ] G-UNIT-INDEX 中 `search_` / `status_` 用例全绿。
- [ ] 候选上限与确定性可复现（同输入 10 次结果 id 序列一致）。
- [ ] 单次搜索不调用任何文件系统 API（纯内存）。
- [ ] 3 万条全命中场景在单测中不出现秒级耗时（用合成 `Index`，断言 `elapsed < 200ms` 作为粗保护，不设 CI 硬门）。

**完成定义**：给定合成 `Index`，候选筛选、AND、上限、预排与空查询行为符合方案 §5.4；无全局状态依赖的 `search_in` 可被 T5/T8 复用。

**回滚**：回退到 T2 版本（保留 `Index` 与扫描）。

---

### T5 · 状态机、生命周期、并发与通知

| 项 | 内容 |
|---|---|
| 目标 | 把配置/扫描/缓存/搜索串成进程级状态机：预热、按需构建、250 ms 等待、过期后台重建、失败保留旧索引、取消、60 s 重试、通知恰好一次、锁中毒恢复、panic 兜底。 |
| 前置 | T1–T4 |
| 改动面 | `src/search_index.rs`（`Cell` / `State` / `warm_start` / `ensure_started` / 通知 / 日志 / 本任务测试） |
| 交付 | `warm_start()` / `search()` / `status()` 的真实实现；本任务单测全绿 |

**必须实现的接口与状态**

```rust
enum State { Deferred, Loading, Ready(Arc<Index>), Failed, Disabled }

struct Cell {
    state: State,
    building: bool,
    last_error: Option<String>,
    last_attempt: Option<Instant>,
    cfg: Option<Config>,          // warm_start 时缓存；configured_max_entries 只读这里
    cache_path: Option<PathBuf>,  // APPDATA 缺失时为 None
}
static CELL: LazyLock<(Mutex<Cell>, Condvar)> = ...;

pub(super) fn warm_start();
pub(super) fn search(query: &str) -> LocalSearch;
pub(super) fn status() -> LocalStatus;
pub(super) fn configured_max_entries() -> usize;  // 截断提示 Toast 用；只读 warm_start 缓存的配置，不重新读环境
pub(super) fn status_of(index: &Index) -> LocalStatus;

fn ensure_started(cell: &mut Cell) -> bool;  // 只允许一个构建；失败 60 s 内不重试
fn spawn_build_thread(cfg: Config, cache: Option<PathBuf>, previous: Option<Arc<Index>>) -> io::Result<JoinHandle<()>>;
fn release_building();                       // 通知完成后清 building（保证观察顺序确定）

/// 仅测试：重置全局状态 / 注入配置、缓存路径与构建闭包（避免读真实环境与 APPDATA）。
#[cfg(test)]
pub(super) fn reset_for_test();
#[cfg(test)]
pub(super) fn warm_start_with(
    cfg: Config,
    cache_path: Option<PathBuf>,
    build: Box<dyn Fn(&Config) -> BuildOutcome + Send + Sync>,
);
```

**实施步骤**

1. 启动：`warm_start()` 在后台线程检查 `everything_available()`（通过 `super::everything_available`，子模块可访问父模块私有项）；可用 → `Deferred`，不可用 → 加载缓存/扫描。预热可能早于 `run()` 安装 notifier，此时通知丢失无影响（页后续查询直接得到 `Ready`）。
2. 缓存命中且未过期 → `Ready`；过期 → 先服务旧 `Ready`，后台重建，完成后原子替换并发通知。
3. 无缓存 / 缓存损坏 → `Loading`；`search()` 最多等待 250 ms（`Condvar::wait_timeout`），超时返回 `Building`（`items=[]`、`is_loading=true`）。若已有旧 `Ready`（过期重建 / 失败重试期间），`search()` 继续返回旧结果，`is_loading=false`，不返回 `Building`。
4. 构建线程：调用 `build_index(cfg, &cancel)`；`cancel` 每 2 秒检查一次 `everything_available()`，可用则取消、丢弃半成品、状态回 `Deferred`，并**发一次** `items_changed`。
5. 构建完成：`incomplete=false` 且未取消 → `save_cache`；原子换 `Arc<Index>`；`Ready`；发一次 `notify_items_changed(Some("files.results"))`。
6. 构建完成但 `incomplete=true`：无旧索引 → `Ready(incomplete)`（内存可用、不写缓存）；有旧索引 → 保留旧 `Ready`，不替换，60 s 后重试。
7. 构建失败 / 线程 spawn 失败 / 线程 panic：`catch_unwind` 捕获；无旧索引 → `Failed` + 通知；有旧索引 → 保留 `Ready(old)` + 日志 + 60 s 后重试。清 `building`，避免 `Condvar` 永久等待。
8. 并发：所有锁用 `unwrap_or_else(|e| e.into_inner())` 取回中毒数据；通知在锁外发送。`search()` 只在取 `Arc<Index>` 时持锁，候选筛选/评分期间不持锁；扫描线程写缓存时不持状态锁，完成后一次性 `swap`。
9. 日志沿用 `dd-ext-filesearch` 前缀，字段按方案 §5.9：启动延迟、缓存 `hit/miss/invalid(reason)`、扫描 `roots/depth/max/entries/dirs/truncated/unreadable/elapsed_ms`、取消原因、就绪 `cache_saved`、搜索 `tokens/candidates/returned/elapsed_ms`。
10. 进程启动时 `logging::init()` 由 T7 的 `main()` 负责；本任务不调用（模块内预热线程的早期日志依赖 T7 顺序）。

**必须新增的测试（统一持 `INDEX_TEST_LOCK` 串行锁并在用例开始 `reset_for_test()`）**

- [ ] `state_disabled_never_builds`：禁用 → `Disabled`，构建计数器 0，且不读/不写/不删缓存。
- [ ] `state_no_roots_failed`：注入空根 → `Failed`，通知 1 次。
- [ ] `state_cache_hit_ready`：预置合法缓存 → `Ready`，`cache=hit`，不扫描。
- [ ] `state_expired_keeps_ready_and_rebuilds`：过期缓存 → 先 `Ready`，后台重建标记为真。
- [ ] `state_rebuild_failure_keeps_old_ready`：旧索引 + 重建失败 → 仍 `Ready`，不降级 `Failed`。
- [ ] `state_incomplete_root_no_cache_write`：根不可读 → 不写缓存（用注入的缓存写入计数器）。
- [ ] `state_ensure_started_single_builder`：并发调用 `ensure_started` 只启动一个构建（注入计数器）。
- [ ] `state_search_waits_at_most_250ms_then_building`：`Loading` 下 `search` 返回 `Building`，耗时 ≤ ~300 ms。
- [ ] `state_loading_with_old_index_serves_old`：过期重建期间 `search` 返回旧 `Ready` 结果，`is_loading=false`。
- [ ] `state_notifies_once_on_build_complete`：安装测试 notifier，断言恰好 1 次且 `page_id=files.results`。
- [ ] `state_notifies_once_on_build_failure`：构建失败且无旧索引 → `Failed` + 恰好 1 次通知。
- [ ] `state_incomplete_with_old_index_keeps_old`：旧索引 + 新构建 `incomplete` → 仍是旧 `Ready`，不替换、不写缓存。
- [ ] `state_notifies_once_on_cancel`：构建中 Everything 变可用 → 取消 + 1 次通知。
- [ ] `state_panic_guard_recovers`：注入 panic 构建 → 无旧索引 `Failed`；有旧索引仍 `Ready`；`building=false`。
- [ ] `state_retry_after_60s`：失败后立即 `ensure_started` 不再启动；把 `last_attempt` 回拨 61 s 后允许重试。
- [ ] `state_status_ready_truncated`：`Ready` 且 `truncated=true` → `status()` 返回 `ReadyTruncated`；否则 `Ready`。

**验收标准**

- [ ] G-UNIT-INDEX 中 `state_` 用例全绿且串行稳定（连续跑 10 次无 flaky）。
- [ ] 通知测试与 `PATH_INDEX_TEST_LOCK` 同惯例：独立 `INDEX_TEST_LOCK` + `reset_for_test()`。
- [ ] 无测试残留线程：每个用例结束前等待构建线程退出或注入同步点。
- [ ] 生产路径无 `panic!` / `expect`；全部错误落日志。
- [ ] `search` / `status` / `configured_max_entries` 在主线程只读内存，不读环境、不做磁盘 IO（代码审阅）。

**完成定义**：状态迁移与方案 §4.2 / §5.6 表逐行一致；所有失败路径都有确定终态且不会永久骨架。

**回滚**：回退到 T4 版本（`warm_start`/`search`/`status` 可整体删除，T7 不接线）。

---

### T6 · P1 边界闭合与单测审计

| 项 | 内容 |
|---|---|
| 目标 | 对照方案 §7 的 44 条边界，逐条确认 P1 可测项已有测试或明确归属；补齐遗漏测试；确认 P1 无生产接线副作用。 |
| 前置 | T5 |
| 改动面 | 仅 `src/search_index.rs` 的测试与必要的小修正 |
| 交付 | P1 测试覆盖矩阵 + 全绿结果 |

**实施步骤**

1. 建一张「方案 §7 边界 # → 测试名 / 归属任务」对照表（可写在任务报告，不必入文档）。
2. 至少逐条确认以下 P1 可测项都有断言：空查询、仅引号、多词 AND、大小写、Unicode 小写扩展、中文、换行/控制字符、非 UTF-8、同名多次、全命中截断、条目上限、隐藏/系统、reparse、不可读、根嵌套、UNC/远程盘、缓存损坏/版本/未来时间/时钟回拨、长路径。
3. 补测（若前序任务缺失）：`#5` 查询 256 截断、`#10` `İ`、`#14` 名称区段 `\n` 校验、`#15/#16` 去重、`#17` 3 万全命中预排、`#29/#30` 未来时间与 `saturating`、`#42` 超长路径跳过；`#41`（`%`/`^` reveal 既有边界）、`#43`（NFC/NFD 不做归一化）、`#44`（截断提示项）按既有行为 / 文档说明 / T8–T9 归属，不重复造轮子。
4. 扫描 `src/search_index.rs`：无 `todo!` / `unimplemented!` / `dbg!`；所有 `unsafe` 有 `SAFETY` 注释；无真实路径常量。
5. 跑 G-UNIT-INDEX、G-CLIPPY，记录 P1 新增测试数。

**验收标准**

- [ ] 方案 §7 中所有「P1 可测」条目都有明确测试名或归属（P2/真机）说明。
- [ ] G-UNIT-INDEX 全绿；P1 新增测试数 ≥ 35。
- [ ] `rg "todo!|unimplemented!|dbg!" src/search_index.rs` 为空。
- [ ] `Cargo.toml` / `Cargo.lock` 零 diff；宿主 / 协议 / 清单零 diff。

**完成定义**：P1 内核可独立验收，测试可作为后续改动的回归基线。

**回滚**：仅回退新增测试；不影响 T1–T5 生产代码。

---

## 3. P2：搜索接线与回落语义

### T7 · `search.rs` 接线、文案与计时

| 项 | 内容 |
|---|---|
| 目标 | 在不改变 Everything 可用路径的前提下，把 `!available` 分支改为本地索引；增加模式注入、预热、空查询副标题、引导文案、`channel=local` 计时；适配 3 个既有测试。 |
| 前置 | T6 |
| 改动面 | `src/bin/search.rs`（模块声明、`LocalIndexMode`、`get_file_items_with_sources`、`hint_item_with_subtitle`、`guide_item` 文案、`handle_invoke` 引导 Toast、`main`、3 个既有测试）；`src/search_index.rs` 删除临时 `allow(dead_code)` |
| 交付 | `available=false` 走本地索引；既有 Everything 路径逐位不变；全量 bin 测试绿 |

**必须实现的接口与分支**

```rust
#[path = "../search_index.rs"]
mod search_index;

enum LocalIndexMode { Global, Disabled, #[cfg(test)] Prebuilt(Arc<search_index::Index>) }
// 生产 match 只需 Global / Disabled；Prebuilt 分支用 #[cfg(test)] 包裹。

fn get_file_items_with(params: &GetItemsParams, available: bool) -> GetItemsResult {
    get_file_items_with_sources(params, available, LocalIndexMode::Global)
}

fn get_file_items_with_sources(
    params: &GetItemsParams, available: bool, local: LocalIndexMode,
) -> GetItemsResult;

fn hint_item_with_subtitle(subtitle: &str) -> CommandItem; // 保留无参 hint_item()
fn hint_subtitle(status: search_index::LocalStatus) -> &'static str;
fn local_status(mode: &LocalIndexMode) -> search_index::LocalStatus;
```

**实施步骤**

1. 确认 `search.rs` 顶部已有 T1 加入的 `#[path = "../search_index.rs"] mod search_index;`（缺失则补上）；`main()` 改为：`dd_protocol::logging::init(); search_index::warm_start(); run(&spec());`（`init()` 幂等，`run()` 内重复调用安全）。
2. 空查询：`available=true` 原样 `hint_item()`；`available=false` 用 `hint_item_with_subtitle(hint_subtitle(local_status(&local)))`，文案表按方案 §5.7（Ready / ReadyTruncated / Loading / Deferred / Failed / Disabled）。`local_status` 规则：`Global` → `search_index::status()`；`Disabled` → `Disabled`；测试 `Prebuilt(ix)` → `search_index::status_of(ix)`（`Ready` / `ReadyTruncated`）。
3. 目录分支保持在 `!available` 之前，完全不变。
4. `available=true` 的 `match search(query, RESULT_LIMIT)` 整段原样保留（评分、图标、`channel` 由既有逻辑填写）。
5. `available=false`：
   - `LocalIndexMode::Disabled` → 现有 `guide_item()` 结果，计时 `kind=guide, channel=none, query_ms=0`；
   - 其他 → `local_items(query, &local)`（T8 实现）。
6. `guide_item()` 文案按方案 §5.7 更新为「Everything + 本地索引都不可用」；`handle_invoke` 的 `files.guide` Toast 同步更新，避免条目与点击反馈不一致。
7. 删除 `search_index.rs` 模块头的临时 `allow(dead_code)`。
8. 适配 3 个既有测试（只改注入方式，不改断言语义）：
   - `everything_unavailable_returns_guide`：`get_file_items_with_sources(..., false, LocalIndexMode::Disabled)`；
   - `timing_slot_records_kind_channel_and_items` 的 guide 腿：同上；
   - `n12_dir_browse_lists_children_offline_and_falls_back` 的回落腿：同上；目录腿不变。
9. `hint_guide_error_items_shape` 不改（保留无参 `hint_item()`）。

**验收标准**

- [ ] G-UNIT 全绿（含适配后的 3 个用例）。
- [ ] `rg "allow\(dead_code\)" src/search_index.rs` 为空。
- [ ] `available=true` 分支的 `git diff` 只允许出现缩进/包装函数调用，不得改评分/图标/结果构造逻辑。
- [ ] `main()` 中 `logging::init()` 在 `warm_start()` 之前。
- [ ] `Cargo.toml` / `Cargo.lock` / 宿主 / 协议 / 清单零 diff。

**完成定义**：Everything 可用时行为逐位不变；不可用时本地索引分支已接入（结果构造由 T8 补齐）；测试全绿。

**回滚**：回退 `search.rs` 接线与 3 个测试适配，恢复 T0 版本。

---

### T8 · 本地结果渲染与截断提示

| 项 | 内容 |
|---|---|
| 目标 | 本地候选复用现有 `score()` / `to_command_item()` 生成文件项；`truncated` 时追加 `files.index_truncated` 提示项；补齐 `local` 计时。 |
| 前置 | T7 |
| 改动面 | `src/bin/search.rs`（`local_items`、`index_truncated_item`、`handle_invoke` 分支、本任务测试） |
| 交付 | 本地结果可渲染、可点击、截断有提示；本任务测试全绿 |

**实施步骤**

1. 实现 `local_items(query, local)`，取数来源按模式分派：`Global` → `search_index::search(query)`；测试 `Prebuilt(ix)` → `search_index::search_in(ix, query)`（该分支用 `#[cfg(test)]` 包裹）；`Disabled` 已在 T7 走 guide。随后处理：
   - `LocalSearch::Ready { hits, truncated, max_entries }` → `LocalHit` 转 `FileEntry`（`modified > 0` 时把 Unix 秒格式化为 `%Y-%m-%d %H:%M` 填 `modified_raw`，为 0 时留空；`to_command_item` 对空值显示 `-`）→ 复用 `score(&e, query, &matcher, floor)` → 降序 → `take(RESULT_LIMIT)` → `to_command_item`；文件夹不额外加分（与 Everything 路径一致）；`truncated` 时 `items.push(index_truncated_item(max_entries))` 并记 Warn 日志。
   - `Building` → `items=[]`, `is_loading=true`。
   - `Unavailable | Disabled` → `guide_item()`。
2. 计时：`results/loading` 填 `channel="local"`，并填 `query_ms`（候选筛选）、`score_ms`、`icon_ms`、`items`；`guide` 保持 `channel="none"` / `query_ms=0`（与旧引导项逐位一致）。
3. `index_truncated_item(max_entries)`：`id="files.index_truncated"`、双语 title/subtitle（含 `max_entries`）、`icon=search`、`section=文件`、`command=Invoke`；不注册路径。
4. `handle_invoke` 新增分支：`files.index_truncated` → `ShowToast`（含当前上限与调整建议），无副作用；上限从 `search_index::configured_max_entries()` 读取，不得把数值编码进 id。
5. 结果末尾提示项不参与 `RESULT_LIMIT` 计数（文件项最多 30 条 + 1 条提示）。
6. 本地结果同样经 `register_path` 注册路径；右键 reveal/copy 复用既有逻辑。

**必须新增的测试**

- [ ] `prebuilt_empty_index_returns_empty_not_guide`：空索引 + 查询 → `items=[]`、`is_loading=false`，不是 guide。
- [ ] `prebuilt_hits_returns_scored_file_items`：命中 → `files.open.*`，按 `score` 降序，最多 30 条。
- [ ] `building_returns_empty_items_and_loading`：`Building` → `is_loading=true`。
- [ ] `disabled_returns_guide`：`Disabled` → `files.guide`。
- [ ] `truncated_ready_appends_index_truncated`：有命中且 `truncated=true` → 末尾 `files.index_truncated`。
- [ ] `truncated_empty_result_returns_only_truncated_item`：无命中且 `truncated=true` → 恰好 1 条 `files.index_truncated`（不是 `files.hint`）。
- [ ] `index_truncated_item_shape_and_invoke_toast`：id/title/subtitle 非空、`Invoke`、`handle_invoke` 回 Toast、不注册路径。
- [ ] `local_timing_channel_is_local`：`Ready`/`Building` 分支 `channel="local"`；`Disabled` 分支 `none` 且 `query_ms=0`。
- [ ] `local_results_reuse_three_actions`：文件项仍含 open/reveal/copy 三动作且共享 pid。

**验收标准**

- [ ] G-UNIT 全绿。
- [ ] `truncated` 提示在「有命中」和「无命中」两种情况下都出现；不改变 `RESULT_LIMIT=30` 文件项上限。
- [ ] `files.index_truncated` 不进入 `PATH_INDEX`（测试断言长度不变）。
- [ ] 本地结果排序函数与 Everything 路径是同一 `score()`（代码审阅 + 测试断言）。

**完成定义**：本地索引在 UI 上等价于文件结果（真实图标、右键动作、路径注册），截断有可见提示。

**回滚**：回退 `local_items` 与提示项分支，恢复 T7 的 guide 行为。

---

### T9 · 回落决策、提示副标题与宿主内联测试

| 项 | 内容 |
|---|---|
| 目标 | 补齐回落决策矩阵、空查询副标题逐状态断言、根页内联过滤 `files.index_truncated` 的宿主侧测试（仅测试代码）。 |
| 前置 | T8 |
| 改动面 | `src/bin/search.rs`（新增测试，必要时小修正）；`crates/dd-gui/src/app/inline_files.rs` 的 `#[cfg(test)]` 模块（仅新增测试） |
| 交付 | 回落语义全矩阵可回归；宿主零生产改动 |

**实施步骤**

1. 在 `search.rs` 测试中用 T2 提供的 `search_index::index_from_hits(...)` 构造 `LocalIndexMode::Prebuilt(Arc<Index>)`；生产接口不暴露该构造器。
2. 覆盖方案 §5.7 表全部分支：空查询、目录、`available=true`、`Ready` 有/无结果、`truncated`、`Building`（无旧索引；有旧索引时状态机直接返回旧 `Ready`，由 T5 覆盖）、`Failed`、`Disabled`。
3. 空查询副标题逐状态断言（Everything 可用保持旧文案；Ready / ReadyTruncated / Loading / Deferred / Failed / Disabled）。
4. 在 `inline_items_from_result` 的测试模块新增：输入包含 `files.index_truncated` + 文件项，断言只保留 `files.open.*`，提示项不进入内联文件分组；全被过滤时无「查看更多」。
5. 确认宿主生产代码零 diff（只有测试模块新增）。

**必须新增的测试**

- [ ] `fallback_decision_matrix_covers_all_states`：逐行断言 §5.7。
- [ ] `hint_subtitle_matrix_by_status`：6 种状态文案；`ReadyTruncated` 必须含「已达条目上限」。
- [ ] `everything_available_empty_query_keeps_old_subtitle`：`Everything 已就绪` 逐位不变。
- [ ] `inline_items_skips_index_truncated`（dd-gui 测试）：提示项被过滤。
- [ ] `inline_items_only_hint_returns_empty`（dd-gui 测试）：仅提示项 → 空分组；若既有 `inline_items_no_files_returns_empty` 已覆盖，则把 `files.index_truncated` 加入该用例而非新建。

**验收标准**

- [ ] G-UNIT 与 `cargo test -p dd-gui inline_items` 全绿。
- [ ] `git diff --stat crates/dd-gui/src` 只显示测试模块行（生产逻辑零改动）。
- [ ] 方案 §5.7 表每一行都有对应断言或说明。

**完成定义**：回落语义与方案逐行一致；根页内联过滤行为有测试锁定。

**回滚**：仅删除新增测试，恢复 T8。

---

### T10 · CI / 验收工具的环境豁免口径

| 项 | 内容 |
|---|---|
| 目标 | 在 conformance 与 fault 验收中显式设置 `DDRUN_DISABLE_LOCAL_INDEX=1`，保持「无 Everything → 页面为空 / guide」的既有观察口径；不改任何断言。 |
| 前置 | T7 |
| 改动面 | `tools/cli-integration.mjs`；`tools/search_acceptance.py` |
| 交付 | 两个工具在本地索引存在时仍按旧口径验收 |

**实施步骤**

1. `tools/cli-integration.mjs`：给 `runCargo` 的 `options` 增加 `env`；`runStep` 透传第三个参数；仅 `search-conformance` 步骤传 `{ ...process.env, DDRUN_DISABLE_LOCAL_INDEX: "1" }`；其他步骤行为不变。
2. `tools/search_acceptance.py`：`Ext.__init__` 增加可选 `env_extra: dict | None`，在构造 `env` 后 `env.update(env_extra or {})`；`cmd_fault` 调 `Ext(exe, env_extra={"DDRUN_DISABLE_LOCAL_INDEX": "1"})`。
3. `bench` / `breakdown` 不设该变量（方案 §8.3：bench 在前置 Everything 已运行时通常不触发本地索引，设为可选）。
4. 不改 `classify()` 的判定逻辑，不改任何 verdict 键。

**验收标准**

- [ ] `node tools/test-suite.mjs run cli-integration --platform windows` 通过（需本机无 Everything 运行；若环境不满足，记录为「环境不可用」并上报）。
- [ ] `rg "DDRUN_DISABLE_LOCAL_INDEX" tools/cli-integration.mjs tools/search_acceptance.py` 各至少 1 处。
- [ ] `git diff tools/` 只包含 env 透传与参数，不改断言/verdict。
- [ ] Python 语法检查：`python -m py_compile tools/search_acceptance.py` 通过。

**完成定义**：本地索引启用后，conformance 与 A-33-06 的观察口径与改动前一致。

**回滚**：回退两个工具的 env 改动。

---

### T11 · P2 全量门禁与体积实测

| 项 | 内容 |
|---|---|
| 目标 | 在 P2 完成后跑全量门禁，实测 sidecar 体积增量与测试总数，确认零依赖/零契约改动。 |
| 前置 | T8、T9、T10 |
| 改动面 | 无（只跑命令；若发现小问题，只允许修复本方案范围内的文件） |
| 交付 | 门禁报告 + 体积对比数字 |

**实施步骤**

1. 跑 G-FMT、G-CLIPPY、G-UNIT、G-WS，记录三数。
2. 跑 `cargo build -p dd-ext --release --bin dd-ext-search`，记录新体积，与 T0 基线比较。体积口径：方案 §6 目标 ≤20 KB，方案 §9.2 估算 +20–40 KB；本任务以 **64 KB（A-IC-06）为硬门、40 KB 为警示线**，超出 20 KB 时在台账说明原因，不得只写结论。
3. 检查 `git diff --stat`：确认只含方案允许文件；`Cargo.toml` / `Cargo.lock` / `crates/dd-gui` 生产代码 / `crates/dd-host` / `docs/protocol.md` / `docs/manifest-schema.md` 零 diff（`crates/dd-gui` 仅允许 `inline_files.rs` 测试模块新增）。
4. 检查非 Windows 编译隔离：`rg "cfg\\(windows\\)" src/search_index.rs` 覆盖所有 Win32 调用；CI 由 linux/macOS job 验证（本机不可跑则记录）。
5. 若体积增量 >64 KB（A-IC-06 预算）→ 停止并上报，附 `cargo bloat` 或符号对比建议；不得擅自拆分功能。

**验收标准**

- [ ] G-FMT / G-CLIPPY / G-UNIT / G-WS 全绿。
- [ ] sidecar 体积增量 ≤64 KB 硬门（≤40 KB 警示、≤20 KB 为目标），数字与原因已记录。
- [ ] 测试总数 ≥ T0 基线且新增测试 ≥ 45（P1 ≥35 + P2 ≥10）。
- [ ] 冻结契约与依赖零 diff。
- [ ] 若有非 Windows 专属编译问题，已上报而非掩盖。

**完成定义**：P2 代码可交付人工审核，门禁有完整证据。

**回滚**：若门禁失败，按失败项回退到最近绿色任务。

---

## 4. P3：文档、真机与性能

### T12 · 文档回写批

| 项 | 内容 |
|---|---|
| 目标 | 按方案 §9.4 完成全部文档回写与版本演进；docscan 四联检全绿。 |
| 前置 | T11 |
| 改动面 | 下列文档（逐项勾选）；`CHANGELOG.md` |
| 交付 | 文档与代码口径一致；docscan 0 broken / 0 drift / 0 missing / 0 anchor |

**回写清单**

- [ ] [search-file.md](./search-file.md)：升 v3.18，新增本地索引章节（状态机、扫描范围、缓存格式、`files.index_truncated`、限制、测试矩阵）；O7 计时 `channel` 增 `local`；§1 根页内联段改为「Everything 不可用时本地索引可用则显示，扩展禁用/未信任仍静默省略」。
- [ ] [search.md](./search.md)：升 v1.5；§1 准备事项改为「Everything 推荐；无 Everything 时本地索引覆盖桌面/文档/下载」；FAQ「未装 Everything」「还需要 es.exe 吗」两处同步；说明 3 万条截断提示、`DDRUN_INDEX_MAX_ENTRIES`、缓存路径与手动删除方法（禁用不自动删除）。
- [ ] [README.zh-CN.md](../README.zh-CN.md)：功能列表「基于 Everything」→「Everything 优先，本地索引回落」；文档表 `search-file.md` v3.14 → v3.18、`search.md` v1.4 → v1.5。
- [ ] [README.md](../README.md)：同步「Everything-first + local index fallback」与文档表版本。
- [ ] [altrun-对照优化方案-2026-11-21.md](./altrun-对照优化方案-2026-11-21.md) §3.1「不做」表：该行改为「已立项（本方案）」并记版本演进。
- [ ] [user-feature-importance-overview.md](./user-feature-importance-overview.md) §2.4：改为「Everything 不可用时本地索引回落；Everything 语法仅 Everything 可用时保证」。
- [ ] [未完善事项清单-2026-10-25.md](./未完善事项清单-2026-10-25.md) §3.5：conformance / fault 调用显式带 `DDRUN_DISABLE_LOCAL_INDEX=1`，观察口径不变。
- [ ] [implementation.md](./implementation.md) §3.1：新增测试数与本批次台账；§实施沿革记一条。
- [ ] [后续开发路线图-2026-10-27.md](./后续开发路线图-2026-10-27.md) S6：登记本方案为需求驱动候选（不排期）。
- [ ] [INDEX.md](./INDEX.md)：更新本文状态为「已完成」并回填行数；D 节 `search-file.md` 版本改为 **v3.18**（按其实际版本校正）、C 节 `search.md` v1.5。
- [ ] `CHANGELOG.md`：`[Unreleased]` 新增行为变更（Everything 不可用时的本地索引回落）。
- [ ] 本文：头部状态改为「已完成（日期）」，§1.3 任务状态总表全部改为已完成，§9 版本演进追加一条。
- [ ] 本方案文档：头部状态从「方案待审（未实施，不改代码）」改为「已实施」并链接本文；附录 F 修订记录追加一条实施完成记录。

**验收标准**

- [ ] `node tools/docscan.mjs --write-index` 运行一次，再跑 `node tools/docscan.mjs`：四联检全 0。
- [ ] 所有版本号变更均有版本演进行（不得只改元信息）。
- [ ] 文档中无 `x.rs:行号` 锚。
- [ ] 用户文档不承诺首版不支持的能力（拼音/全盘索引/Everything 语法）。

**完成定义**：代码、用户文档、权威口径、文档索引四处一致。

**回滚**：按文件回退文档批（代码不回退）。

---

### T13 · 真机验收矩阵（15 腿）

| 项 | 内容 |
|---|---|
| 目标 | 在 Windows 11 真机逐腿验证方案 §8.4 的 15 条场景；记录证据（截图 / 日志行 / 产物）。 |
| 前置 | T11（代码可用）；建议 T12 后执行以便口径一致 |
| 改动面 | 无代码改动；仅记录证据 |
| 交付 | 15/15 通过或明确例外 |

**执行注意**

- **P3 独立批次**：T12 文档批不随 P2 代码同次提交（方案 §10 / 附录 E #4）。
- **不重跑 A-33-05/06**：Everything 分支零变化；本地索引由本矩阵独立验收（方案 §9.3）。
- 从 AI 会话启动的 GUI 子进程会随会话结束被回收；**必须在独立 PowerShell 窗口**启动隔离实例再走查（项目既有教训）。
- 第 13 腿的已知限制：首次建索引期间根页内联暂无文件分组，下一次输入恢复；这是方案已接受的行为，不判失败（方案 §1.3 / 附录 E #3）。
- 每腿记录：前置状态、操作、期望、实际、证据（日志关键行或截图路径）。
- 不影响用户现有配置：必要时用隔离 APPDATA / 指定 PID，结束后清理。

**验收腿（逐项勾选）**

- [ ] 1. Everything 正常运行：Ctrl+F 搜任意词 → 与改动前逐位一致；无索引缓存写入。
- [ ] 2. Everything 退出、缓存不存在：搜索 → 首屏骨架；完成后自动出现结果。
- [ ] 3. 重启 dd-run 后搜索 → 300 ms 内出结果；日志 `cache=hit`。
- [ ] 4. 缓存存在且未过期：中文 / 英文 / 多词 → 命中正确；最多 30 条（截断另有提示）。
- [ ] 5. 缓存文件改坏：搜索 → 自动重建；不崩溃、不报错项。
- [ ] 6. Everything 重新启动：搜索 → 走 Everything；索引不再更新。
- [ ] 7. `DDRUN_INDEX_ROOTS=D:\Work`：只搜该根；默认目录不出现。
- [ ] 8. `DDRUN_DISABLE_LOCAL_INDEX=1`：回到现有引导项。
- [ ] 9. 3 万条以上目录：条目截断；结果末尾 `files.index_truncated`；Enter 提示 Toast；日志 `truncated=true`。
- [ ] 10. 目录行 Enter / Ctrl+Backspace / Right：N12 行为不变。
- [ ] 11. 文件行右键 reveal / copy：动作不变。
- [ ] 12. 文件图标：真实图标优先、glyph 回落不变。
- [ ] 13. 根页内联文件：有索引时出现文件分组；「查看更多」正常。
- [ ] 14. sidecar 被回收后再次搜索：缓存加载成功；无全量重建日志。
- [ ] 15. 中文 / emoji / 长路径文件名：不 panic；能搜到；打开正常。

**验收标准**

- [ ] 15 腿全部通过，或每条失败都有「现象 + 日志 + 初步归因」并上报。
- [ ] 第 1、6、10、11、12 腿证明 Everything 路径与既有功能零回归。
- [ ] 第 8 腿证明禁用开关回到旧行为。
- [ ] 证据文件已归档（不要求提交仓库）。

**完成定义**：真机矩阵有完整证据链，可支撑人工验收。

**回滚**：真机失败时按失败腿回退对应代码任务（T8/T9/T7），不回退文档。

---

### T14 · 性能实测与台账收口

| 项 | 内容 |
|---|---|
| 目标 | 实测方案 §6 的性能预算，写回测试台账；确认无回归后收口。 |
| 前置 | T13 |
| 改动面 | `src/search_index.rs`（新增 `#[ignore]` 性能测试，必要时）；[implementation.md](./implementation.md)（数字）；[search-file.md](./search-file.md)（实测段，若 T12 预留待填） |
| 交付 | 性能表 + 台账更新 |

**实施步骤**

1. 在 `src/search_index.rs` 增加 `#[ignore]` 性能测试（不参与 CI 默认跑）：
   - `perf_cache_roundtrip_30k`：合成 3 万条 `Index`，保存/加载各计时；
   - `perf_search_30k_three_char_p50_p95`：合成 3 万条，3 字符查询跑 100 次，输出 p50/p95；
   - `perf_cheap_rank_all_hit_truncation`：3 万全命中，断言候选截断到 3000。
2. 扫描性能用真机日志 `elapsed_ms`（T13 第 2 腿）；内存用任务管理器读 sidecar 峰值 RSS。
3. 记录以下数字并与方案 §6 目标比较：

| 指标 | 目标 | 实测 | 结论 |
|---|---:|---:|---|
| 3 万条扫描（SSD，深度 4） | ≤5 s | 待填 | 待填 |
| 索引内存（3 万条） | ≤8 MB | 待填 | 待填 |
| 缓存加载（3 万条） | ≤100 ms | 待填 | 待填 |
| 缓存写入（3 万条） | ≤100 ms | 待填 | 待填 |
| 本地搜索 p50（3 字符） | ≤50 ms | 待填 | 待填 |
| 本地搜索 p95 | ≤150 ms | 待填 | 待填 |
| 首次查询（无缓存） | ≤300 ms 返回 Building | 待填 | 待填 |
| 首次查询（有缓存） | ≤300 ms 返回结果 | 待填 | 待填 |
| sidecar 体积增量 | ≤64 KB 硬门（目标 ≤20，警示 ≤40） | 待填 | 待填 |

4. 把实测数字写入 [implementation.md](./implementation.md) §3.1 与 [search-file.md](./search-file.md) 本地索引实测段；不合格项写明归因与后续动作（不得只写结论）。
5. 若某项严重超标（如扫描 >10 s、搜索 p95 >300 ms），停止收口并上报优化方案，不得擅自扩大范围改架构。

**验收标准**

- [ ] `cargo test -p dd-ext --bin dd-ext-search perf_ -- --ignored --nocapture` 可运行并输出数字。
- [ ] 性能表全部填写，达标/超标有结论。
- [ ] 超标项已上报且有明确下一步；未超标项已写入台账。
- [ ] G-DOC 复跑全绿。

**完成定义**：性能有实测证据，台账与权威文档同步，批次可关闭。

**回滚**：性能测试可保留为 `#[ignore]` 基线；台账数字按实测回写，不回退。

---

## 5. 测试覆盖映射（方案 §8.1 → 任务）

| 方案 §8.1 条目 | 覆盖任务 | 备注 |
|---|---|---|
| 1–6 扫描 | T2 / T6 | 隐藏/系统、排除、上限、不可读、根去重、UNC/远程、reparse |
| 7–9 缓存 | T3 / T6 | 往返、八类坏样本、scope/未来时间 |
| 10–16 搜索 | T4 / T6 | 四档、大小写、中文、`İ`、多词、去重、空查询、上限、limit 边界 |
| 17 配置 | T1 | 纯函数注入，不写进程环境 |
| 18–19 状态机/并发 | T5 | 失败、缓存、过期、旧索引保留、禁用、单构建 |
| 20 通知 | T5 | 完成/失败/取消各一次，断言 `page_id` |
| 21–22 回落决策/截断提示 | T8 / T9 | 含宿主内联过滤 |

## 6. 验收矩阵汇总

| 层级 | 触发 | 覆盖内容 | 通过判据 |
|---|---|---|---|
| L1 单测 | 每任务 | 配置、扫描、缓存、搜索、状态机、回落、提示 | G-UNIT / G-UNIT-INDEX 全绿 |
| L1 宿主测试 | T9 | 内联过滤 `files.index_truncated` | `cargo test -p dd-gui inline_items` 全绿 |
| L2 CI | T11 | workspace 测试、三平台编译、conformance | G-WS / G-CLI 全绿 |
| L3 真机 | T13 | 15 腿 | 15/15 或已上报例外 |
| 性能 | T14 | 扫描/缓存/搜索/体积 | 方案 §6 目标 |

## 7. 风险、阻塞升级与回滚

| 风险 | 触发信号 | 处置 |
|---|---|---|
| Windows 特性位不足 | T0 核对失败 / 链接报 unresolved import | 停止，上报；方案明确不改 Cargo，不得自行加特性位 |
| 非 Windows 编译失败 | CI linux/macOS job 红 | 把 Win32 调用全部收进 `cfg(windows)`；非 Windows 用 `$HOME` 测试根 |
| 测试读真实目录 | 测试出现 `USERPROFILE` / 桌面路径 | 立即改为注入临时根；CI 不稳定视为阻塞 |
| 全局状态 flaky | `state_` 用例并行偶发失败 | 统一 `INDEX_TEST_LOCK` + `reset_for_test()` + 等待线程退出 |
| 缓存坏样本 panic | fuzz/坏样本测试 panic | 逐字段解析 + 边界校验；不得用 `transmute`/切片 cast |
| 体积超预算 | T11 增量 >64 KB | 停止并上报；优先精简日志/错误文案，不拆功能 |
| 探活最坏 1200 ms | `everything_available` 的 `es.exe` 探活拖慢第一次查询 | 本地等待上限 250 ms；实测逼近宿主 2 s 超时再单独立项优化探活缓存（不在本方案改） |
| 真机首屏骨架过长 | T13 第 2 腿超时 | 记录 `elapsed_ms`；检查扫描线程优先级与上限；必要时上报调整默认根 |
| 首次无缓存构建期间已输入 | 根页内联暂无文件分组 | 方案已接受（附录 E #3）；下一次输入恢复；可选附录 D 宿主刷新不在本方案 |
| 扫描占用 CPU / 磁盘 | 系统卡顿 | 仅 Everything 不可用时构建；低于普通线程优先级；条目上限；排除大目录 |
| 索引过期（默认 60 分钟） | 新文件搜不到 | 按需过期重建；可用 `DDRUN_INDEX_REFRESH_MINUTES` 缩短；文档说明 |
| 结果与 Everything 排序不完全一致 | 用户观感差异 | 只在无 Everything 时出现；复用同一 `score()`；候选筛选用子串近似 |
| 隐私疑虑 | 文件名落盘 | 仅本地、仅无 Everything 时生成、不含内容、不联网；文档说明缓存路径与手动删除方法 |
| 工具环境不具备 | T10 无 Everything / 无 Python | 记录「环境不可用」，不要伪造通过 |
| 方案未覆盖的歧义 | 接口/行为二选一 | 停止并输出选项与影响，交维护者决策 |

**统一回滚原则**：按任务粒度回退；代码任务回退到上一绿色任务，文档任务按文件回退；禁止用 `git reset --hard` 清掉他人改动。

## 8. 回写与收口清单

- [x] 代码：T1–T11 全绿，白名单内改动。
- [x] 测试：P1 ≥35、P2 ≥10，全部通过；台账数字已更新。
- [x] 文档：T12 清单全勾，docscan 四联检 0。
- [x] 真机：T13 15 腿有证据（14 通过 + 1 待人工复测；腿 14 复核未证实产品缺陷）。
- [x] 性能：T14 表格填写，超标项已上报（体积例外已接受；有缓存首查竞态记录）。
- [x] 方案文档：状态从「方案待审」改为「已实施」，并链接本文。
- [x] INDEX：本文状态与行数已更新。

## 9. 版本演进

| 版本 | 日期 | 变更 |
|---|---|---|
| v1.0 | 2026-12-04 | 首次拆分：T0–T14 共 15 个任务，含验收标准、测试清单、门禁命令、回滚与回写清单 |
| v1.1 | 2026-12-04 | 核对轮修订：补 `index_from_hits` / `warm_start_with` / `configured_max_entries` 测试与 Toast 接口；修正 T1/T7 模块声明重复、T8 测试命名、T3 超限测试口径、T12 方案文档状态落点与体积目标口径；补 T5 状态映射与 MAX_ENTRIES 来源 |
| v1.2 | 2026-12-04 | 二次核对（对照方案 v0.4 全文）：补便宜预排分值表、单引号字面规则、`Loading` 有旧索引服务旧结果、主线程零锁零 IO/零环境读取、`%USERPROFILE%` 与 AppData 建议、企业 UNC 重定向、进程被杀原子写、`SetFileAttributesW` 隐藏/系统测试、构建期根页内联已知限制、A-33 不重跑与 P3 独立批次、禁用不删缓存、缺失的 §11 风险行；明确不做边界与 P4 不在范围内 |
| v1.3 | 2026-12-04 | T1/T2 执行回写：T1 配置与根目录解析（13 测试）、T2 索引模型与扫描（13 测试）完成；`EntryInfo` 按 8 字节对齐重排为 32 字节（`size/modified` 前置），缓存仍按字段逐项读写 |
| v1.4 | 2026-12-04 | T3 执行回写：缓存 96 B 头 + 四段载荷、原子写与 1 小时临时文件清理、逐字段严格校验完成（12 测试）；`load_cache` 增加 `max_entries` 参数；补齐坏样本、非法 UTF-8、`char_len`、偏移越界与写入失败用例 |
| v1.5 | 2026-12-04 | T4 执行回写：候选筛选（长串 `match_indices` + `partition_point`）、多词 AND、候选 3000 上限、便宜预排四档与确定性排序完成（12 测试）；`search_in`/`status_of` 可见性收口，`search`/`status` 保留 T5 占位 |
| v1.6 | 2026-12-04 | T5 执行回写：`Cell`/`State`/`warm_start`/`ensure_started`/构建线程/通知/60 s 重试/取消/panic 兜底完成（18 测试）；过期重建与失败保留旧 `Ready`，通知先于清 `building` 保证观察顺序；`Cell` 增加 `cache_path`，测试钩子 `warm_start_with` 支持注入构建闭包 |
| v1.7 | 2026-12-04 | T6 执行回写：边界闭合补测（双引号/单引号、3 万全命中截断、缓存名称缺换行、保留区非零、`dir_id` 越界、时钟回拨过期判断）；审计确认零 `todo!/unimplemented!/dbg!`、unsafe 均有 SAFETY、生产路径零 `unwrap`、Cargo/宿主零 diff（P1 73 测试） |
| v1.8 | 2026-12-04 | T7 执行回写：`search.rs` 接入 `LocalIndexMode` 与 `get_file_items_with_sources`，空查询按本地状态选副标题、guide 文案更新、`main` 先 `logging::init()` 再 `warm_start()`；3 个既有用例改为 `Disabled` 注入（`Disabled`/`Prebuilt`/`ForcedBuilding` 均为 `cfg(test)`，生产禁用由状态机处理）；删除 `search_index.rs` 临时 `allow(dead_code)`（测试专用 `config_from_pairs` 改为 `cfg(test)`） |
| v1.9 | 2026-12-04 | T8 执行回写：本地命中复用 `score()` 排序与 `to_command_item()` 构造，`truncated` 追加 `files.index_truncated` 提示并接 `handle_invoke` Toast；`channel=local` 计时；新增 9 条 T8 测试（空索引/排序/Building/截断/计时/三动作），bin 141/0/0 |
| v2.0 | 2026-12-04 | T9 执行回写：补 §5.7 回落决策矩阵、六状态空查询副标题与 Everything 旧文案不变断言；`dd-gui` 内联测试锁定 `files.index_truncated` 被静默过滤（宿主生产代码零改动）；bin 144/0/0，`cargo test -p dd-gui inline_items` 5/0/0 |
| v2.1 | 2026-12-04 | T10 执行回写：`tools/cli-integration.mjs` 的 search-conformance 步骤与 `tools/search_acceptance.py fault` 注入 `DDRUN_DISABLE_LOCAL_INDEX=1`，不改断言/verdict；本机 GNU 1.98.0 的 mingw 路径含空格导致 test-suite 链接失败（环境不可用），改用 MSVC 工具链手工执行同一 conformance 命令通过（exit=0，81 ms） |
| v2.2 | 2026-12-04 | T11 门禁实测：FMT/CLIPPY 通过，UNIT 144/0/0（T0 55，+89），WS 917/0/13（T0 827，+90）；冻结契约与依赖零 diff、非 Windows 调用均 cfg 门控（本机无法运行 linux/macOS 编译腿，仅完成静态审计）。另修复 `register_path` 在并发注册、id 分配顺序倒置时容量可短暂超过上限的问题（测试连续 40 轮通过）。体积门未通过：以 `git archive HEAD` 重建同工具链基线恰为 T0 的 868,352 B，当前 release 1,039,360 B，增量 +171,008 B（.text +145,355、.rdata +20,542、.pdata +4,308），远超 64 KB 硬门；GNU 打包口径因本机 mingw 空格路径不可测。已停止收口并上报，未擅自拆分功能 |
| v2.3 | 2026-12-04 | T11 体积归因（GNU 目标仅编译对象、关闭 LTO、CGU=16）：bin 对象 .text 由 204,206 → 339,950（+135,744 B）；`search_index` 自身 61,488 B，热点为 run_build 17,872 / run_loader 8,512 / search 6,512 / load_or_start 4,752 / load_cache_bytes_impl 4,224 / ensure_started 2,864 / 根与配置约 5,632；其余约 72 KB 来自泛型实例化（HashMap/BTreeMap/Vec/格式化）与新增文案（.rdata +20,542）。仅模块自身已接近 64 KB 预算，删减能力前无法达标；等待维护者决定预算口径或降scope |
| v2.4 | 2026-12-04 | 维护者决策：**接受 T11 体积超标**（+171,008 B ≈ 167 KB），T11 以「门禁全绿 + 体积例外」收口，体积优化另立项；继续 T12–T14。例外依据：同工具链基线可复现、归因显示模块自身 61.5 KB 已接近整个 64 KB 预算，且不删减能力无法达标 |
| v2.5 | 2026-12-04 | T12 执行回写：文档批完成——`search-file.md` 升 v3.18 并新增 §11（定位/状态机/扫描规则/缓存格式/搜索与截断/环境变量/日志/不做项/测试矩阵）、§1 根页内联口径与 §10.2 计时 `channel=local` 同步；`search.md` 升 v1.5（三级回落、语法仅 Everything 可用、截断与缓存说明、FAQ）；双语 README、ALTRun 对照 §3.1/§8、功能总览 §2.4、清单 §3.5、implementation §3.1/§7、路线图 S6、INDEX、CHANGELOG 同步；本文档状态改为 T0–T12 已完成；docscan 四联检 0。T13 真机 15 腿与 T14 性能实测待执行 |
| v2.6 | 2026-12-04 | T13 执行回写：隔离 APPDATA + 当前 release 产物真机 15 腿完成（14 通过 + 1 部分）。Everything 运行态验证零回归、无索引缓存、目录导航、右键菜单、真实图标与根页内联；Everything 退出态验证骨架/自动出结果、缓存命中与重建、中文/多词/30 条上限、secured 根/禁用/3 万截断/特殊文件名；腿 14 发现「强杀 sidecar 后当前页停留骨架、需重进页面刷新」候选缺陷（另立项复核，不在 T13 改码）。证据 `target/acceptance/t13-20261204/`。T14 性能实测待执行 |
| v2.7 | 2026-12-04 | T14 执行回写：新增 3 条 `#[ignore]` 性能测试（`perf_cache_roundtrip_30k` / `perf_search_30k_three_char_p50_p95` / `perf_cheap_rank_all_hit_truncation`）。release 实测：缓存写 22.03 ms、读 6.78 ms（2,040,112 B）；搜索 p50 6.34 ms / p95 8.01 ms；全命中截断 3000（7.89 ms）。真机 30,010 文件扫描 55 ms、稳态内存增量 6.22 MB（≤8 MB）、峰值 31.36 MB（含扫描瞬时）；首次查询无缓存 130 ms 返回 Building；有缓存 GUI 首查正常，边车直驱首查可能先 Building（加载竞态，下一次输入刷新）。fmt/clippy/单测 144 通过（+3 ignored）、WS **917/0/16** 全绿；体积例外（+171,008 B）延续，T0–T14 全部收口。腿 14 复核：debug 日志显示回收前边车已缓存命中，复现会话面板 `visible=false` 且无新请求派发，改判「待人工复测」而非产品缺陷 |
| v2.8 | 2026-12-04 | 腿 14 修复与复测：可见面板下稳定复现「边车重生首请求先于缓存加载完成返回 `Building` → 页面永久骨架」；根因 = 缓存命中路径未发 `items_changed`。修复 `load_or_start` 非过期命中分支 `notify_page()`，新增回归 `state_cache_hit_notifies_page_once`；真机复测页面自动重拉、缓存无重建（mtime 不变），**15/15 通过**。WS **918/0/16**、sidecar 1,039,872 B（+512 B，体积仍例外） |
