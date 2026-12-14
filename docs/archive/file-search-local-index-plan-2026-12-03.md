# 文件搜索本地索引回落方案（无 Everything 可用时）

> **状态**：已实施（T0–T14 全部完成 + 腿 14 修复复测；体积例外已接受） ｜ **版本**：v0.4（决策定案） ｜ **日期**：2026-12-04
> **决策来源**：2026-12-03 用户问答定案——① 仅作 Everything 不可用时的回落；② 固定默认 + 环境变量覆盖、不做设置 UI；③ 首版不做拼音；④ 先出方案文档、不改代码。
> **关联**：[file-search-local-index-implementation-2026-12-04.md](./file-search-local-index-implementation-2026-12-04.md)（Agent 可执行任务分解）· [search-file.md](./search-file.md)（文件搜索权威口径）· [search.md](./search.md)（用户指南）· [altrun-对照优化方案-2026-11-21.md](./altrun-对照优化方案-2026-11-21.md)（原「不做内置索引」边界）· [protocol.md](./protocol.md)（冻结契约）· [implementation.md](./implementation.md)（测试基线）· [INDEX.md](./INDEX.md)

---

## 1. 结论

### 1.1 一句话

在 `dd-ext-search` sidecar 内新增一个**只读、范围受限、可落盘缓存**的本地文件索引；**只在 Everything 的 IPC 与 `es.exe` 都不可用时**接管文件搜索，Everything 可用时现有代码路径逐位不变。

### 1.2 目标

1. 解决「未安装 / 未运行 Everything」时文件搜索只显示引导项、根页内联文件分组为空的可用性缺口。
2. 保持 Everything 的既有优先地位：Everything 可用时**不读索引、不扫描、不改变排序**。
3. 以最小改动落地：新增 1 个 sidecar 私有模块 + `search.rs` 一处分支 + 测试适配；**不改宿主、不改协议、不改清单、不新增依赖**。
4. 索引范围默认只覆盖桌面 / 文档 / 下载，深度 4，上限 3 万条；可通过环境变量覆盖。
5. 达到 3 万条上限时，在文件页结果末尾显示 `files.index_truncated` 提示，避免用户误以为文件不存在。

### 1.3 明确不做（首版边界）

| 不做项 | 理由 |
|---|---|
| 拼音首字母 / 全拼匹配 | 用户决策；避免拼音表或新依赖；与 Everything 现行行为一致（Everything 本身不做拼音） |
| 全盘索引 / NTFS MFT 解析 | 维护面、权限面与体积代价大；正是原方案判「不做」的原因，本方案只做范围受限索引 |
| 文件内容搜索（ripgrep） | 与本缺口无关；属远期独立能力 |
| Everything 语法（`ext:` / `path:` / 正则 / 通配符） | 回落只做普通关键词；语法查询在无 Everything 时明确不可用 |
| 父目录路径匹配 | 索引只匹配文件 / 文件夹名称；目录本身是索引条目，可先搜到目录再进入（N12 目录导航） |
| `ReadDirectoryChangesW` 实时监视 | sidecar 空闲 120 s 即被回收（`crates/dd-gui/src/app/pool.rs` 的 `WARM_IDLE_TTL`），监视覆盖期短且新增 Win32 特性/复杂度；首版用缓存时间 + 按需重建 |
| 设置页「本地索引」卡 | 用户决策；首版走环境变量，后续可复用 N2 `ext_settings` 通道补 UI |
| 网络 / UNC 根目录 | `read_dir` 对离线共享可能阻塞数十秒且不可取消；首版只接受本地盘路径 |
| 根页内联文件结果在首次建索引完成后的自动刷新 | 需改宿主通知处理；首版接受「下一次输入即恢复」，可选增强见附录 D |

### 1.4 六项要求自检

| 要求 | 本方案如何保证 |
|---|---|
| 无错漏 | §2 逐符号取证；§5 覆盖入口所有分支；§7 边界清单 30+ 条；§8 单测/集成/真机矩阵 |
| 无冲突 | §9 冲突核查矩阵；逐项对照协议 §13、清单 §9、宿主、依赖、既有 N 系列决策、CI |
| 无漏洞 | §5.5 缓存严格校验（长度恒等式 + 边界 + 校验和 + 上限）；§5.3 跳过 reparse/隐藏/系统；§7 异常路径逐条 |
| 符合项目需要 | 默认目录/深度/上限对齐参考实现；无 Everything 用户可直接搜到常用文件；Everything 用户零感知 |
| 不影响已有功能 | Everything 分支、目录浏览、评分、图标、右键动作、宿主内联链路均不改；既有测试仅把「离线 = guide」改为注入式 Disabled |
| 最小改动 | 新增 `search_index.rs`（sidecar 私有）+ `search.rs` 约 120–180 行接线；零宿主、零协议、零清单、零 Cargo/lock 变更 |

---

## 2. 现状取证

### 2.1 当前调用链

```text
宿主 root 输入（内联文件） / Ctrl+F 文件页
   │
   ├─ get_items(page_id="files.results", search_text)
   │     └─ search.rs 的 get_file_items
   │           ├─ everything_available（3 s TTL）
   │           └─ get_file_items_with(params, available)
   │                 ├─ 空查询 → hint_item
   │                 ├─ 目录路径 → list_dir_children（先于可用性判断）
   │                 ├─ available=false → guide_item
   │                 └─ available=true  → search → score → to_command_item
   │
   └─ 结果逐项为 files.open.{pid} / files.reveal.{pid} / files.copy.{pid}
```

### 2.2 关键事实与源码锚

| 事实 | 证据 |
|---|---|
| 结果上限 30 | `crates/dd-ext/src/bin/search.rs` 的 `RESULT_LIMIT` |
| Everything 可用性 = IPC 探活 + `es.exe -get-everything-version`，3 s TTL | `search.rs` 的 `everything_available` / `probe_available` |
| 两者都不可用时只回一条引导项 | `search.rs` 的 `get_file_items_with` `!available` 分支 + `guide_item` |
| 空查询恒回 hint，副标题固定「Everything 已就绪」 | `search.rs` 的 `get_file_items_with` 空查询分支 + `hint_item` |
| 目录浏览先于可用性判断，纯 `read_dir`，零 Everything 依赖 | `search.rs` 的 `get_file_items_with` 目录分支 + `list_dir_children` |
| 文件名 / 路径评分复用 skim + 近 7 天加分 | `search.rs` 的 `score` |
| 文件项构造、真实图标、路径注册 | `search.rs` 的 `to_command_item` / `entry_icon` / `register_path` |
| sidecar 主循环同步处理 stdin；后台线程可发 `items_changed` | `crates/dd-ext/src/lib.rs` 的 `run` / `serve_line` 的 `get_items` 分支 |
| 宿主对 `files.results` 页的 `items_changed` 会 100 ms 合并后重拉 | `crates/dd-gui/src/app/refresh.rs` 的 `poll_notifications` / `tick_refresh` |
| 嵌套页结果 `passthrough`，宿主不再二次模糊过滤 | `crates/dd-gui/src/state.rs` 的 `recompute_visible` passthrough 分支 |
| 页 `is_loading=true` 时宿主画骨架，不画条目 | `crates/dd-gui/src/ui/panel.rs` 的 `draw_panel` `is_loading` 分支 + `crates/dd-gui/src/app/page.rs` 的页结果落地分支 |
| sidecar 空闲 120 s 回收（LRU `close`） | `crates/dd-gui/src/app/pool.rs` 的 `WARM_IDLE_TTL` / `evict_warm` |
| 文件搜索是唯一保留子进程隔离的 sidecar | `README.zh-CN.md` 功能列表 / sidecar 段 |
| 用户指南明示 Everything 是唯一必需依赖 | `docs/search.md` §1 准备事项 |
| 原 ALTRun 对照方案把「内置文件索引回落」列为不做 | `docs/altrun-对照优化方案-2026-11-21.md` §3.1「不做」表 |
| 立项判据要求零冻结契约、零新增依赖、可单测 | `docs/future-features-plan.md` §2 |

### 2.3 参考报告 `FileIndex` 的可借鉴点与不可照搬点

| 参考实现 | 本项目处置 |
|---|---|
| 仅 Everything 不可用时启用；Everything 运行中延迟加载 | **照搬**：`warm_start` 检测可用性，可用则 Deferred |
| 显式栈扫描、深度限制、条目上限、排除目录 | **照搬**，改为 Rust 后台线程 + 低于普通优先级 |
| 二进制缓存 + 原子替换 + 严格校验 | **照搬**，格式按 Rust 重新定义（附录 B） |
| 紧凑长字符串 + 单次子串查找 + 偏移定位条目 | **照搬核心思想**：`lower_names` 长串 + `match_indices` + `info.lower_start` 二分 |
| 15 ms 时间片扫描 | **不照搬**：sidecar 是独立进程，用后台线程 + 低于普通优先级 + `yield_now` 更简单；避免 Windows 1 ms sleep 实际 ~15 ms 的定时器粒度问题 |
| 目录监视 + 定时兜底 | **首版不做监视**：sidecar 生命周期短；用缓存 `built_at` + 按需重建替代（§5.6） |
| 拼音首字母 / 全拼 | **首版不做**（用户决策） |
| 评分 100/90/80/60 四档 | **不另造评分**：候选筛出后复用现有 `score()`，保证与 Everything 路径同一排序函数 |
| AHK 常驻进程内存模型 | **不照搬**：每次 sidecar 重建都从缓存加载，必须落盘 |

---

## 3. 决策与边界

### 3.1 用户决策（2026-12-03）

| 决策点 | 结论 |
|---|---|
| 目标形态 | 仅 Everything 不可用时的内置索引回落；Everything 可用时行为逐位不变 |
| 范围与配置 | 固定默认（桌面 / 文档 / 下载，深度 4，3 万条）+ 环境变量覆盖；不新增设置 UI |
| 拼音 | 首版不做，仅子串匹配 |
| 交付 | 先出本方案文档，审核后再实施代码 |

### 3.2 对既有决策的替换

`docs/altrun-对照优化方案-2026-11-21.md` §3.1「不做」表的「内置文件索引回落 → 不做」**由本方案经用户决策替换**。替换理由：

1. 原判断针对「NTFS MFT 级索引」；本方案是**范围受限的目录扫描索引**（3 万条上限），体量与维护面完全不同。
2. 缺口真实存在：无 Everything 用户当前只能看到引导项，根页内联文件分组为空。
3. 参考实现已证明「桌面 / 文档 / 下载 + 深度 4 + 3 万条」在启动器场景可用；本项目只需移植其数据布局与缓存思路，不引入新依赖。

> 实施批次须把该行改为「已立项（本方案）」，并在其版本演进中记一条；未实施前不改动该文档。

### 3.3 与 Everything 的关系

| 场景 | 行为 |
|---|---|
| Everything 在运行且 IPC 可用 | 完全走现有 IPC 路径；不读索引、不扫描、不写缓存 |
| Everything 未运行 / IPC 不可用，`es.exe` 可用 | 现有探活会先尝试 IPC，再让 `es.exe -get-everything-version` 失败；最终 `available=false` → 本地索引 |
| Everything 运行但查询失败 | **保持现有行为**：`search()` 失败 → `es.exe` 回落 → 仍失败则 `files.error`；不切索引（与参考实现「按进程是否运行切换」一致） |
| Everything 运行但索引为空 / 未建完 | 以 Everything 结果为准（可能为空）；不切本地索引，避免「双数据源」语义与排序歧义 |
| Everything 在索引构建中启动 | 扫描线程检测到可用 → 取消构建、丢弃半成品；下次需要时重新加载 |
| Everything 在索引就绪后关闭 | 下一次搜索 `available=false` → 立即使用已有索引；过期则后台重建 |

---

## 4. 总体设计

### 4.1 数据流

```text
get_items(files.results, query)
   │
   ├─ 空查询 ───────────────▶ hint（副标题按后端状态选择，§5.7）
   ├─ 目录路径 ─────────────▶ list_dir_children（不变）
   ├─ available=true ───────▶ 现有 Everything 路径（不变）
   └─ available=false
          │
          ▼
      local_index::search(query)
          ├─ Ready { hits, truncated } ───▶ score() 复用 → to_command_item() → 结果项（truncated 追加提示）
          ├─ Building ──────▶ items=[]，is_loading=true（宿主骨架）
          ├─ Unavailable ───▶ guide_item()（现有引导项，文案更新）
          └─ Disabled ──────▶ guide_item()（环境变量关闭）
```

### 4.2 索引状态机

```text
                 ┌──────────────┐
                 │  Deferred    │  Everything 可用；不加载/不扫描
                 └──────┬───────┘
                        │ available=false
                        ▼
                 ┌──────────────┐
   cache 命中 ──▶│   Loading    │── scan 完成 ──▶ Ready(Arc<Index>)
   （快速）      └──────┬───────┘                     │
                        │ 失败（无旧索引）              │ 过期
                        ▼                              ▼
                 ┌──────────────┐              后台重建（仍服务旧索引；
                 │   Failed     │              失败则保留旧索引）
                 └──────────────┘
```

- `Ready` 持有 `Arc<Index>` 不可变快照；搜索只读，重建完成后原子换新。
- `Loading` 无旧索引时返回 `is_loading=true`；有旧索引时继续服务旧结果（`is_loading=false`）。
- `Failed` 只在「无可用根目录 / 构建异常」时出现，回落现有引导项；`Disabled`（环境变量关闭）是独立终态，同样回落引导项。

### 4.3 模块落点

| 文件 | 变更 |
|---|---|
| `src/search_index.rs`（dd-ext） | **新增** sidecar 私有模块：配置、根目录解析、扫描、数据模型、缓存、搜索、状态机、单测 |
| `crates/dd-ext/src/bin/search.rs` | `#[path = "../search_index.rs"] mod search_index;`；`main()` 加 `logging::init()` + `warm_start()`；`get_file_items_with_sources`（生产 wrapper `get_file_items_with` 透传）的 `!available` 分支改为本地索引；`hint_item/guide_item` 文案按后端状态；计时槽 `channel="local"`（`guide` 保持 `none`）；测试适配 |
| `crates/dd-ext/Cargo.toml` | **不改**（所需 Win32 API 特性已开启，见 §9.2） |
| 宿主 / 协议 / 清单 | **不改** |

> **落点修正（核对轮）**：模块必须放在 `src/search_index.rs`，不能放 `src/bin/search_index.rs`——后者会被 Cargo 自动发现为独立 bin（无 `fn main`，编译失败）。`#[path = "../search_index.rs"]` 只把模块纳入 `dd-ext-search` bin，不进入 `dd-ext` lib，因此不会增大宿主 exe。

---

## 5. 详细设计

### 5.1 模块接口

```rust
// search_index.rs（sidecar 私有）

pub(super) struct LocalHit {
    pub name: String,
    pub dir: String,
    pub size: u64,
    pub modified: i64, // Unix 秒；0 = 未知
    pub is_dir: bool,
}

pub(super) enum LocalSearch {
    /// hits = 候选（≤ CANDIDATE_LIMIT）；truncated/max_entries 供 UI 截断提示。
    Ready {
        hits: Vec<LocalHit>,
        truncated: bool,
        max_entries: usize,
    },
    Building,
    Unavailable,
    Disabled,
}

pub(super) enum LocalStatus {
    Deferred,
    Loading,
    Ready,
    /// Ready 但索引已达到条目上限；空查询提示会附带「已达上限」。
    ReadyTruncated,
    Failed,
    Disabled,
}

/// 进程启动时调用：后台检查 Everything 可用性；不可用则加载缓存/扫描。
pub(super) fn warm_start();

/// 仅在 available=false 时调用。内部会启动/等待索引（最多 250 ms）。
pub(super) fn search(query: &str) -> LocalSearch;

/// 空查询提示文案用；只读状态，不触发构建。
pub(super) fn status() -> LocalStatus;

pub(super) const CANDIDATE_LIMIT: usize = 3_000;
```

- `search` 不做评分；只做候选筛选（子串 + 多词 AND + 便宜预排 + 上限），返回最多 `CANDIDATE_LIMIT` 条。
- 内部拆出纯函数 `search_in(&Index, query) -> LocalSearch`：Global 路径与测试 `Prebuilt` 共用，测试不依赖全局状态。
- `search` / `status` 在扩展主线程只读内存状态；**环境读取、根目录解析（`SHGetKnownFolderPath`）、缓存读写、扫描全部只在 loader/扫描线程执行**，避免主线程做 COM/磁盘阻塞。
- `search.rs` 用现有 `score()` 做最终排序，取 `RESULT_LIMIT` 条，保证排序函数单一来源；`truncated` 为真时在结果末尾追加一条 `files.index_truncated` 提示项（§5.7）。

### 5.2 数据结构与内存布局

```rust
struct Index {
    /// 所有名称小写后以 '\n' 分隔，构成一个长串；用于一次扫描式查找。
    lower_names: String,
    /// 所有显示名称以 '\n' 分隔，与 lower_names 独立偏移（Unicode 小写可能改变字节长度）。
    display_names: String,
    /// 与 lower_names/display_names 等长条目数；按 lower_start 升序。
    info: Vec<EntryInfo>,
    /// 目录完整路径，按 dir_id 共享，避免每项重复存父路径。
    dirs: Vec<Box<str>>,
    /// 构建完成时刻（Unix 秒）。
    built_at: u64,
    /// 根目录/深度/上限/排除项签名；不匹配即重建。
    scope_sig: u64,
    /// 是否因条目上限截断。
    truncated: bool,
    /// 本次构建的条目上限（未截断时为配置值；用于提示文案）。
    max_entries: usize,
    /// 是否因根目录不可读而不完整（为 true 时本次不写缓存）。
    incomplete: bool,
    /// 不可读目录数（仅日志）。
    unreadable: u32,
}

#[repr(C)]
struct EntryInfo {
    lower_start: u32,   // lower_names 中的字节偏移
    name_start: u32,    // display_names 中的字节偏移
    dir_id: u32,        // dirs 下标
    flags: u8,          // bit0 = 目录
    char_len: u16,      // 显示名称字符数（≤255；用于长度惩罚）
    _pad: u8,
    size: u64,          // 文件字节数；目录为 0
    modified: i64,      // Unix 秒；0 = 未知
}
```

设计要点：

1. **长串 + 偏移**：避免每次按键对 3 万个 `String` 逐项 `to_lowercase`；一次 `match_indices` 只触碰命中位置。
2. **lower / display 分开偏移**：Rust 的 `to_lowercase` 对 `İ` 等字符会改变字节长度，不能像 AHK `StrLower` 那样共用偏移；分开存是正确性要求。
3. **目录共享**：`dirs` 去重，3 万条目通常只有几千个父目录。
4. **上限**：`EntryInfo` 32 字节；3 万条 ≈ 0.96 MB；名称区 ≈ 1–2 MB；总内存目标 ≤ 8 MB。
5. **名称合法性**：Windows 文件名不含 `\n` / `\r` / NUL；扫描时跳过非 UTF-8 或含控制字符的名称（非 Windows 测试同样防御）。

### 5.3 扫描算法

```text
build(roots, cfg):
    entries = [], dirs = [], dir_ids = {}
    stack = [(root, 0) for root in roots]
    while stack not empty:
        if cancel or everything_available(): return Cancelled
        (dir, depth) = stack.pop()
        children = read_dir(dir)                      // 失败：unreadable++，继续
        sort children by lowercase name               // 确定性
        for entry in children:
            if entries.len() >= cfg.max_entries: truncated = true; return stop
            name = valid_utf8(file_name) or continue
            md = entry.metadata() or continue
            attrs = md.file_attributes()              // Windows
            if hidden or system: continue
            is_dir = md.is_dir()
            if is_dir && reparse_point: continue       // 避免 junction / symlink 环
            if is_dir && excluded(name): continue
            dir_id = dir_ids.entry(parent_path)       // 去重
            push EntryInfo + lower/display name
            if is_dir && depth + 1 < cfg.max_depth:
                stack.push((child_path, depth + 1))
    return Index
```

细节与边界：

| 项 | 规则 |
|---|---|
| 深度语义 | 根的直接子项深度 0；仅当 `depth + 1 < max_depth` 才下钻。默认 4 → 根下最多 4 级名称（`a/b/c/d`）；`d` 的子项不收录 |
| 隐藏 / 系统 | Windows `FILE_ATTRIBUTE_HIDDEN(0x2)` / `SYSTEM(0x4)` 跳过；非 Windows 以 `.` 开头视为隐藏 |
| reparse point | Windows 仅跳过**目录** reparse（junction / symlink）；非 Windows 用 `file_type().is_symlink()` 跳过目录符号链接；文件级 OneDrive 占位符仍收录 |
| 排除目录 | 默认 `node_modules` / `.git` / `.svn` / `.hg` / `__pycache__` / `.venv` / `venv` / `.tox` / `.cache` / `.idea` / `.vs` / `$RECYCLE.BIN`；大小写不敏感；可由环境变量覆盖。默认根不含 `%USERPROFILE%` 本身；若用户把根设为 `%USERPROFILE%`，建议把 `AppData` 也加入排除 |
| 排序 | 每个目录的条目按小写名称排序，保证索引顺序与平局行为可复现 |
| 条目上限 | 默认 30,000，范围 1,000–200,000；按根顺序先到先得，达到即停止（后续根不再扫描），`truncated=true`，只记日志 |
| 不可读目录 | 子目录 `unreadable++`，跳过；若**根目录本身**不可读，记 `incomplete=true`：索引仍在内存可用，但**本次不写缓存**（下次重建），避免不完整缓存被长期当作有效 |
| 根目录去重 | 规范化路径后去重；嵌套根（一个根在另一个根下）跳过较深者，避免重复条目 |
| 非本地根 | 仅接受本地盘路径 / 本地绝对路径；UNC（`\\`）拒绝；Windows 盘符根用 `GetDriveTypeW` 判定，`DRIVE_REMOTE(4)` 拒绝（避免映射网络驱动器阻塞扫描）；非 Windows 测试路径不做此判定 |
| 线程优先级 | Windows `SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL)`；失败忽略 |
| 让出 CPU | 每 2048 个条目 `yield_now()`；不刻意 sleep，避免 Windows 定时器粒度 |
| 取消 | 扫描中每 2 s 检查一次 `everything_available()`；可用则取消并丢弃半成品 |

### 5.4 搜索与评分

#### 5.4.1 候选筛选

```text
search_index(needle):
    needle = needle.trim().to_lowercase()
    if needle empty: return []
    tokens = split_whitespace(needle.replace('"', ""))   // 去掉双引号，按空白分词
    tokens = dedup(tokens), cap 8
    if tokens empty: return []

    // 每个 token 在 lower_names 中找命中，映射到条目 id（升序、去重）
    sets = [entry_ids(token) for token in tokens]
    sort sets by length ascending
    candidates = sets[0]
    for set in sets[1..]:
        candidates = intersect(candidates, set)          // 双指针/二分
        if empty: break
    if candidates empty: return []

    // 便宜预排：仅在候选 > CANDIDATE_LIMIT 时启用，避免对海量命中做 skim
    if candidates.len() > CANDIDATE_LIMIT:
        rank each by 便宜档（100/90/80/60 - 长度惩罚）
        sort by rank desc, id asc
        truncate(CANDIDATE_LIMIT)

    return LocalHit for candidates
```

`entry_ids(token)`：

```text
out = []
for (pos, _) in lower_names.match_indices(token):
    id = partition_point(info, |e| e.lower_start <= pos) - 1
    if id != out.last(): out.push(id)
return out
```

- `lower_names` 中名称以 `\n` 分隔；查询 token 不含换行，因此不可能跨名称误命中。
- 多词 = **AND**（每个词都要在名称中），顺序无关；与 Everything 的默认多词行为一致。
- 双引号被移除后按空白分词；单引号保留为普通字符。
- 不支持 `ext:` / `path:` / 通配符 / 正则；此类查询按字面匹配，通常无结果（§1.3）。

#### 5.4.2 便宜预排（仅性能保护）

| 条件 | 分值 |
|---|---|
| 名称与查询完全相同（单词查询） | 100 |
| 命中位置在名称开头 | 90 |
| 前一字符是 `" -_.()[]"` 之一 | 80 |
| 其他位置 | `60 - min(char_pos,20) × 0.25` |
| 长度惩罚 | `min(char_len - query_chars, 40) × 0.1`（`query_chars` = 去掉空白与双引号后的整条查询字符数） |

- 该档只用于「候选 > 3000」时截断；候选 ≤ 3000 时**不做预排**，全部交给现有 `score()`，避免改变排序语义。
- 预排实现：对每个候选在其名称切片上 `find` 取首个命中位置（候选上限 3000，成本可控），不额外维护位置表；多词时用「命中数最少的 token」近似。

#### 5.4.3 最终评分（复用现有函数）

```rust
fn local_file_items(query: &str) -> GetItemsResult {
    match search_index::search(query) {
        LocalSearch::Ready { hits, truncated, max_entries } => {
            let matcher = SkimMatcherV2::default();
            let floor = now_7days_unix();
            let mut scored: Vec<(f64, FileEntry)> = hits
                .into_iter()
                .map(|h| {
                    let e = FileEntry {
                        name: h.name,
                        dir: h.dir,
                        size: h.size,
                        modified: h.modified,
                        modified_raw: format_unix(h.modified),
                        is_dir: h.is_dir,
                    };
                    let s = score(&e, query, &matcher, floor);
                    (s, e)
                })
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));
            let budget = IconBudget::new(ICON_SYNC_BUDGET);
            let mut items: Vec<CommandItem> = scored
                .into_iter()
                .take(RESULT_LIMIT)
                .map(|(_, e)| to_command_item(&e, &budget))
                .collect();
            if truncated {
                items.push(index_truncated_item(max_entries));
            }
            // 计时：kind=results, channel=local, items=items.len()
        }
        LocalSearch::Building => { /* items=[], is_loading=true; kind=loading, channel=local */ }
        LocalSearch::Unavailable | LocalSearch::Disabled => { /* guide_item(); kind=guide, channel=none, query_ms=0 */ }
    }
}
```

- **截断提示**：`truncated=true` 时在结果末尾追加一条静态 `files.index_truncated` 项；即使本次命中为空也返回该提示（页显示提示而非空态）。根页内联只保留 `files.open.*`，该提示会被既有过滤静默省略（用户已接受首次建索引期间内联无分组）。
- **提示项字段**：`id="files.index_truncated"`、`title=tr("本地索引已达条目上限","Local index reached its entry limit")`、`subtitle=tr("结果可能不完整；当前上限 {max_entries} 条","Results may be incomplete; current limit is {max_entries}")`、`icon="search"`、`section="文件"`、`command=Invoke`；`handle_invoke` 对该 id 回一条 Toast（附带当前上限与调整建议），不执行文件动作。

- **排序函数完全复用** `search.rs` 的 `score`：文件名 skim + 路径 skim×0.3 + 近 7 天 +0.1。
- **文件夹不额外加分**：与现有 Everything 路径一致，不引入新的平局规则。
- **结果构造完全复用** `to_command_item()`：真实图标、`dir` 标签、右键动作、路径注册均不变。
- 只对最多 3000 条候选做 `score()`；3 万条全命中（如单字母 `a`）也不会出现百毫秒级抖动。

### 5.5 缓存格式与校验

路径：`%APPDATA%\dd-run\cache\file-index\index.bin`（与图标缓存同源目录约定，`shell_icon::cache_dir` 同级）。
写入：同目录临时文件 `index.bin.tmp.<pid>` → `write_all` → `sync_all`（可选）→ `rename` 原子替换；失败只记日志。加载前尽力清理同目录**超过 1 小时**的 `index.bin.tmp.*`（失败忽略；不删新鲜临时文件，避免干扰另一个正在写的 sidecar 实例）。

#### 头部（小端，96 字节）

| 偏移 | 大小 | 字段 |
|---:|---:|---|
| 0 | 8 | 魔数 `DDRUNIDX` |
| 8 | 4 | 版本 `1` |
| 12 | 4 | 标志（bit0 = truncated） |
| 16 | 8 | `built_at`（Unix 秒） |
| 24 | 8 | `scope_sig`（FNV-1a） |
| 32 | 4 | `entry_count` |
| 36 | 4 | `dir_count` |
| 40 | 8 | `lower_len`（字节） |
| 48 | 8 | `display_len`（字节） |
| 56 | 8 | `dirs_len`（字节） |
| 64 | 8 | `info_len`（= entry_count × 32） |
| 72 | 8 | checksum（FNV-1a，覆盖 96..EOF） |
| 80 | 16 | 保留（全 0） |

#### 载荷（顺序固定）

1. `dirs` 区：`dir_count` 条 `{u32 len, UTF-8 bytes}`；**整个区（含每条 4 字节长度前缀）**长度必须等于 `dirs_len`。
2. `lower_names` 区：每条名称 + `\n`，累计（含分隔符）等于 `lower_len`。
3. `display_names` 区：同上，累计（含分隔符）等于 `display_len`。
4. `info` 区：`entry_count × 32` 字节，原样 `EntryInfo`。

#### 加载校验（任一失败 → 忽略缓存并重建，绝不 panic）

> 实现约束：按小端**逐字段读取**并做 `checked_add` / `checked_mul`，不得把字节切片直接 cast 成 `&[EntryInfo]`（对齐与越界风险）。
> 读取约束：先用 `metadata().len()` 拒绝 >64 MB 的文件，再用 `Read::take(64 MB + 1)` 读取并核对实际字节数，避免伪造大文件导致 OOM。
> 安全边界：校验和只用于**损坏检测**，不承担对抗性完整性；所有字段仍做边界校验。缓存是当前用户的本地数据，不构成新的权限边界；打开/定位路径仍走既有 `host/open_url` 与 `valid_reveal_path`。

| 校验 | 规则 |
|---|---|
| 文件大小 | `96 + dirs_len + lower_len + display_len + info_len == file_len` |
| 文件上限 | 文件 ≤ 64 MB；`entry_count` ≤ 200,000；各长度 ≤ 64 MB |
| 魔数 / 版本 | 精确匹配；旧版本 → 重建并覆盖 |
| 校验和 | FNV-1a 匹配 |
| `info_len` | 精确等于 `entry_count × 32`（checked 乘法） |
| 偏移单调 | `lower_start` / `name_start` 严格递增且 < 对应长度 |
| 边界字节 | 每个名称区段的最后一个字节必须是 `\n`；UTF-8 解码成功 |
| `dir_id` | `< dir_count` |
| `char_len` | `> 0` 且 ≤ 4096 |
| 标志 | 仅 bit0 有效；未知位视为损坏 |
| `built_at` | `<= now + 300`（容忍 5 分钟时钟回拨）；否则重建 |
| `scope_sig` | 与当前配置签名一致；否则重建 |
| 签名对象 | 实际存在且被接受的根路径（规范化 + Windows 小写，排序）+ 深度 + 上限 + 排除项（小写，排序）；构建时缺失、之后出现的根会改变签名并触发重建 |
| 过期 | `built_at` 距今 ≥ `refresh_minutes` → 先加载旧索引，再后台重建 |
| `max_entries` | 缓存不单独存；加载后用当前 `Config.max_entries` 填充（`scope_sig` 已保证一致） |

### 5.6 生命周期与并发

| 时机 | 行为 |
|---|---|
| sidecar 进程启动 | `main()` 调 `warm_start()`：后台线程检查 Everything；可用 → `Deferred`（发一次通知；无页时忽略），不可用 → 加载缓存/扫描。不阻塞握手 |
| 首次 `get_items` 且 `available=false` | `search()` 启动/复用构建，最多等 250 ms；缓存命中通常此时已就绪 |
| 缓存命中且未过期 | 直接 `Ready`，一次搜索耗时主要是候选筛选 + 评分 |
| 缓存命中但过期 | 先 `Ready` 旧索引并立即返回结果；后台重建，完成后 `items_changed` 通知刷新 |
| 无缓存 / 缓存损坏 | 返回 `Building`（`items=[]`, `is_loading=true`）；构建完成后通知 |
| 构建中 Everything 启动 | 扫描线程取消，状态回 `Deferred`；**发一次 `items_changed`** 让页重拉（此时 `available=true` 会走 Everything）；不写半成品缓存 |
| 构建完成 | 写缓存 → `Ready` → `notify_items_changed(Some("files.results"))` |
| 构建完成但不完整（根不可读） | 无旧索引 → `Ready(incomplete)`（内存可用、**不写缓存**）；有旧索引 → **保留 `Ready(old)`，不替换**，60s 后重试 |
| 构建失败（无根/异常） | **无旧索引** → `Failed` + 通知（页从骨架切到引导项）；**有旧索引**（过期重建失败）→ 保留 `Ready(old)`，只记日志 + 60s 后重试，不把可用旧结果降级为引导项 |
| 构建失败后的重试 | 失败（`Failed` 或过期重建失败）都记录 `last_attempt`；距上次失败 ≥60s 的 `ensure_started` 才允许再次启动（避免每次按键重扫）；sidecar 重建天然重置 |
| sidecar 被空闲回收 | 进程退出；已完成的索引已在磁盘；下次 spawn 重新加载 |
| 两个 sidecar 实例短暂重叠 | 各自原子写缓存；最后完成者胜出；内容等价，无损坏 |
| 搜索与重建并发 | 搜索持 `Arc` 快照；重建完成后原子替换；不阻塞搜索 |
| 扫描线程启动失败 | 无旧索引 → `Failed`（引导项）+ 日志；有旧索引 → 保留 `Ready(old)` + 日志；不 panic；60s 后重试 |
| 构建线程 panic | `catch_unwind` 兜底：无旧索引 → `Failed`；有旧索引 → 保留 `Ready(old)`；清 `building` + 通知，避免 Condvar 永久等待 / 页永久骨架 |

并发原语：

```rust
static CELL: LazyLock<(Mutex<Cell>, Condvar)> = ...;
struct Cell {
    state: State,
    building: bool,
    last_error: Option<String>,
    last_attempt: Option<Instant>,
}
```

- `search()` 只在取 `Arc` 时持锁，筛选/评分期间不持锁。
- 扫描线程写缓存时不持状态锁，完成后一次性 `swap`。
- 通知在锁外发送，避免持锁跨线程写 stdout。
- 所有 `Mutex` 用 `unwrap_or_else(|e| e.into_inner())` 取回中毒数据（与 `PATH_INDEX` 既有惯例一致），不让一次 panic 级联成永久不可用。
- `main()` 先调 `dd_protocol::logging::init()`（幂等，`run()` 内重复调用安全）再 `warm_start()`，避免预热线程的早期日志早于日志后端初始化而丢失。
- 预热线程可能在 `run()` 安装 notifier 前完成并通知；该窗口内宿主尚不能发 `get_items`，通知丢失无影响（页后续查询直接得到 `Ready`）。

### 5.7 回落决策与 UI 状态

| 条件 | 返回 | `is_loading` | 宿主表现 |
|---|---|---|---|
| 空查询 | `hint_item` | false | 提示行；副标题见下 |
| 目录路径存在 | `list_dir_children` | false | 目录子项（不变） |
| `available=true` | 现有 Everything 结果 | 现有值 | 不变 |
| `available=false` + `Ready` 有结果 | 评分后的文件项；`truncated` 时末尾追加 `files.index_truncated` | false | 文件列表 + 截断提示 |
| `available=false` + `Ready` 无结果且未截断 | `items=[]` | false | 页空态（非引导项） |
| `available=false` + `Ready` 无结果且 `truncated` | `items=[files.index_truncated]` | false | 页显示截断提示（结果可能不完整） |
| `available=false` + `Building` 且无旧索引 | `items=[]` | true | 页骨架；根页内联暂无分组 |
| `available=false` + `Building` 且有旧索引 | 旧索引结果 | false | 旧结果；完成后自动刷新 |
| `available=false` + `Failed` / `Disabled` | `guide_item` | false | 现有引导项（文案更新） |

空查询提示副标题：

| 状态 | 文案 |
|---|---|
| Everything 可用 | 保持「Everything 已就绪」 |
| 本地索引 Ready | 「本地索引已就绪」 |
| 本地索引 ReadyTruncated | 「本地索引已就绪（已达条目上限）」 |
| Loading / Deferred | 「本地索引准备中」 |
| Failed / Disabled | 「输入关键词搜索文件」 |

> **签名兼容（核对轮）**：保留现有无参 `hint_item()`（既有 `hint_guide_error_items_shape` 用例继续调用，且 `available=true` 的空查询仍走它）；新增内部 `hint_item_with_subtitle(subtitle)` 供 `available=false` 按状态选择。`guide_item()` 文案变更不影响既有 shape 用例（只断言 id / title 非空）。

引导项文案（仅两者都不可用时出现）：

- 中文：「未检测到 Everything，本地索引也不可用」/「请安装并运行 Everything，或检查桌面 / 文档 / 下载目录是否可读」
- 英文：「Everything not detected and local index unavailable」/「Install and run Everything, or check that Desktop / Documents / Downloads are readable」

> 文案变更只影响「不可用」态；Everything 可用时提示与引导项不出现，既有用户零感知。`handle_invoke` 中 `files.guide` 的 Toast 文案同步更新，避免「条目已说本地索引不可用、点击后仍只说 Everything」的不一致。

### 5.8 配置（环境变量，无设置 UI）

优先级：`DD_EXT_CFG_INDEX_*`（宿主 `ext_settings` 注入，预留） > `DDRUN_INDEX_*`（用户环境） > 默认值。

| 变量 | 默认 | 范围 / 说明 |
|---|---|---|
| `DDRUN_DISABLE_LOCAL_INDEX` | 未设 | `1` = 完全关闭本地索引（行为回到现有引导项）；CI / 排障用；预留 `DD_EXT_CFG_INDEX_DISABLE=1` 等价形式 |
| `DDRUN_INDEX_ROOTS` | 桌面 / 文档 / 下载 | `;` 分隔的本地绝对路径；支持 `~/` 前缀展开；不做 `%VAR%` 展开；UNC / 相对路径拒绝；未设或空 → 默认三项（要关闭用 `DDRUN_DISABLE_LOCAL_INDEX=1`） |
| `DDRUN_INDEX_DEPTH` | `4` | 1–16；钳制 |
| `DDRUN_INDEX_MAX_ENTRIES` | `30000` | 1,000–200,000；钳制 |
| `DDRUN_INDEX_REFRESH_MINUTES` | `60` | 5–10,080；钳制 |
| `DDRUN_INDEX_EXCLUDE` | 见 §5.3 | `;` 分隔的**目录名**（不是正则），大小写不敏感；最多 32 项、每项 ≤64 字符 |

- 非法值：记 `warn` 并用默认值，不影响扩展启动。`DDRUN_INDEX_EXCLUDE` 未设/空 → 默认排除表；显式 `none` → 不排除任何目录。
- 环境变量在 sidecar 进程启动时读取；改变后重启 dd-run 生效（sidecar 被回收后下次 spawn 也会重新读取）。
- 根目录解析：Windows 用 `SHGetKnownFolderPath(FOLDERID_Desktop / Documents / Downloads)`，失败回落 `%USERPROFILE%\Desktop` 等；非 Windows 用 `$HOME` 同名子目录（仅测试路径）。解析前在扫描线程调用 `CoInitializeEx(NULL, COINIT_APARTMENTTHREADED)`（`RPC_E_CHANGED_MODE` 视为已初始化），成功则结束时 `CoUninitialize`；失败直接走回落路径。
- 根目录只接受本地路径：盘符路径或本地绝对路径；`\\server\share` 拒绝并记日志（`\\?\C:\...` 先剥离 `\\?\` 前缀再判断，`\\?\UNC\...` 仍视为 UNC 拒绝）。Windows 对盘符根调用 `GetDriveTypeW`，`DRIVE_REMOTE(4)` 视为网络路径拒绝，避免映射网络驱动器在离线时阻塞 `read_dir`。若企业环境把「桌面 / 文档 / 下载」重定向到 UNC，则视为无可用根 → 引导项；用户可用 `DDRUN_INDEX_ROOTS` 指向本地目录。

### 5.9 日志与可观测性

沿用 `dd-ext-filesearch` 前缀，只记计数/耗时，不记文件名（隐私）。

| 事件 | 级别 | 字段 |
|---|---|---|
| 启动延迟 | debug | `everything_available`、`deferred` |
| 缓存 | debug | `hit` / `miss` / `invalid(reason)`、`entries`、`age_s` |
| 扫描 | info | `roots`、`depth`、`max`、`entries`、`dirs`、`truncated`、`unreadable`、`elapsed_ms` |
| 取消 | info | `reason=everything_available` |
| 就绪 | debug | `entries`、`built_at`、`cache_saved` |
| 搜索 | debug | `tokens`、`candidates`、`returned`、`elapsed_ms` |
| `get_items` 计时 | debug | 现有行新增 `channel=local`（仅 `results/loading`）；`guide` 保持 `channel=none` 且 `query_ms=0`，与旧引导项计时逐位一致 |

现有 O7 计时槽（`search.rs` 的 `QueryTiming` / `patch_timing`）继续使用：本地 `results/loading` 分支填 `channel="local"`、`kind`、`query_ms`、`score_ms`、`icon_ms`、`items`；`guide` 分支保持 `channel="none"` / `query_ms=0`。

### 5.10 关闭与失效

- `DDRUN_DISABLE_LOCAL_INDEX=1`：不加载、不扫描、不写缓存；`Unavailable/Disabled` → 引导项。已有缓存文件保留（不主动删除，避免误删；文档说明可手动删除）。
- 索引版本升级：旧缓存版本不匹配 → 重建覆盖。
- 配置（根/深度/上限/排除）变化：`scope_sig` 不匹配 → 重建。
- 根目录消失：重建时跳过；若全部消失 → `Failed` → 引导项。
- 磁盘写失败：索引仍在内存可用；日志警告；下次重建重试。

---

## 6. 性能预算

| 指标 | 目标 | 测量方式 |
|---|---:|---|
| 3 万条扫描（SSD，深度 4） | ≤ 5 s | `#[ignore]` 性能测试 / 真机日志 `elapsed_ms` |
| 索引内存（3 万条） | ≤ 8 MB | 真机任务管理器 + 结构估算 |
| 缓存加载（3 万条） | ≤ 100 ms | 测试计时 / 日志 |
| 缓存写入（3 万条） | ≤ 100 ms | 测试计时 / 日志 |
| 本地搜索 p50（3 万条，3 字符查询） | ≤ 50 ms | 性能测试 / 日志 |
| 本地搜索 p95 | ≤ 150 ms | 性能测试 / 日志 |
| 首次查询（无缓存） | ≤ 300 ms 返回 `Building`（含本地等待 250 ms；**不含** Everything 探活，探活最坏另计） | 真机 |
| 首次查询（有缓存） | ≤ 300 ms 返回结果（**不含** Everything 探活） | 真机 |
| sidecar 体积增量 | ≤ 20 KB（无新 crate） | `cargo build --release` 前后对比 / A-IC-06 口径 |
| Everything 路径 | 零变化（不读索引、不扫描） | 代码审阅 + 既有基准 |

说明：

- 扫描在 sidecar 后台线程、低于普通优先级；不阻塞 sidecar 主循环与宿主 UI。
- **不采用 ALTRun 的「搜索窗口打开时暂停扫描」**：本项目扫描在独立 sidecar 进程的后台线程，宿主 UI 与扩展主循环均不被扫描阻塞；用低优先级 + `yield_now` 控制 CPU 影响，比跨进程传达「窗口是否打开」更简单可靠。
- 搜索只对最多 3000 条候选做 skim 评分；最坏情况（3 万条全命中）也被上限截断。
- 缓存加载/写入只在 sidecar 生命周期内发生，不影响宿主。

---

## 7. 正确性与边界清单

| # | 场景 | 处理 |
|---:|---|---|
| 1 | 空查询 | 返回 hint，不触发构建 |
| 2 | 查询仅空白 / 仅双引号 | 仅空白 → hint；仅双引号 → 移除引号后无 token → 空 `hits` 的 `Ready`（页空态或截断提示），不返回 hint |
| 3 | 目录路径存在 | 目录浏览优先，索引不参与 |
| 4 | 目录路径不存在且 Everything 不可用 | 索引按字面搜索 → 空结果（页空态）；不再回引导项（有索引时） |
| 5 | 查询超长 | 截断到 256 字符（宿主已限长，双保险） |
| 6 | 多词查询 | 空白分词、AND、顺序无关、最多 8 词 |
| 7 | 双引号 | 移除后按普通词处理 |
| 8 | 单引号 / `ext:` / 通配符 / 正则 | 按字面字符匹配；不保证结果 |
| 9 | 大小写 | 查询与名称都用 `to_lowercase` |
| 10 | Unicode 小写改变字节长度（`İ`） | lower / display 分开偏移；单测锁定 |
| 11 | 中文文件名 | 支持汉字子串；首版不支持拼音（明确边界） |
| 12 | 文件名含换行 / 控制字符 | 扫描时跳过（Windows 本身不允许） |
| 13 | 文件名非 UTF-8 | 扫描时跳过（不生成不可打开的路径） |
| 14 | 名称含 `\n` 导致长串边界混淆 | 不可能出现；加载时校验每段以 `\n` 结尾 |
| 15 | 同一名称多次命中 | 每个条目只记一次 |
| 16 | 多个 token 命中同一名称 | AND 交集，条目只出现一次 |
| 17 | 3 万条全部命中 | 便宜预排截断到 3000，再 skim 评分 |
| 18 | 条目上限达到 | 停止扫描，`truncated=true`，返回已有结果；结果末尾追加 `files.index_truncated` 提示项，日志 Warn |
| 19 | 隐藏 / 系统文件 | 跳过（对齐参考实现） |
| 20 | junction / symlink 目录 | 跳过，避免环与重复 |
| 21 | OneDrive 占位文件 | 文件级 reparse 仍收录；目录级 reparse 跳过 |
| 22 | 不可读目录 | 跳过并计数，不中断 |
| 23 | 根目录不存在 / 根不可读 | 构建时跳过；全部不存在 → Failed → 引导项；任一**根**不可读 → `incomplete`，不写缓存；有旧索引时保留 `Ready(old)`，无旧索引时用 `Ready(incomplete)` |
| 24 | 根目录嵌套 / 重复 | 去重 + 跳过被包含的根 |
| 25 | UNC / 映射网络驱动器根 | 拒绝并记日志（`GetDriveTypeW=DRIVE_REMOTE` 同样拒绝），避免阻塞 |
| 26 | 磁盘满 / APPDATA 缺失或只读 | 索引内存可用；缓存读/写失败只记日志，不 panic |
| 27 | 缓存文件损坏 / 截断 / 伪造 | 大小恒等式 + 边界 + 校验和校验失败 → 重建，不 panic |
| 28 | 缓存版本升级 / 降级 | 版本不匹配 → 重建覆盖 |
| 29 | 缓存 `built_at` 在未来 | 超过 5 分钟 → 视为过期重建 |
| 30 | 系统时钟回拨 | 过期判断用 `saturating`；未来时间按上述规则处理 |
| 31 | 两个 sidecar 同时写缓存 | 原子替换 + 每进程临时名；最后完成者胜出 |
| 32 | 构建中 Everything 启动 | 取消扫描，发一次通知让页重拉，不写半成品 |
| 33 | 构建中进程被杀 | 旧缓存保留；下次重建 |
| 34 | 搜索与重建并发 | `Arc` 快照；旧结果继续可用 |
| 35 | 页 `is_loading=true` | 宿主画骨架；构建完成后 `items_changed` 刷新 |
| 36 | 根页内联构建期无结果 | 已知限制；下一次输入恢复（附录 D 可选增强） |
| 37 | `items_changed` 到达时页已离开 | 宿主忽略；无副作用 |
| 38 | 禁用环境变量 | 行为回到现有引导项；不读不写缓存 |
| 39 | 非 Windows 编译 / 测试 | Windows API 全部 cfg 门控；非 Windows 用 `$HOME` 测试根 |
| 40 | 侧车体积 / 依赖 | 零新 crate、零 Cargo 变更；体积增量实测 |
| 41 | 路径含 `%` / `^` | 索引可收录；`files.reveal` 仍按既有 `valid_reveal_path` 拒绝，`files.open` / `files.copy` 可用（既有边界，非本方案引入） |
| 42 | 超长路径（>260 字符） | std 调用失败 → 跳过 + 日志；不阻断整体构建（与既有目录浏览同一边界） |
| 43 | Unicode NFC/NFD 归一化 | 不做归一化（零新依赖）；Windows 常规 NFC 名称可匹配，NFD 名称需输入同形序列（已知边界） |
| 44 | 截断提示项 `files.index_truncated` | 页显示；根页内联按既有 `files.open.*` 过滤静默省略；Enter 只回 Toast；不注册路径、不执行文件动作 |

---

## 8. 测试计划

### 8.1 L1 单元测试（离线、无 Everything、无 GUI）

新增 `search_index.rs` 内测试（使用 `tempfile` 风格的临时目录手写辅助，不新增 dev 依赖）：

1. 扫描：嵌套目录深度语义（第 4 层不收录）；目录 / 文件都收录；`is_dir` 正确。
2. 扫描：隐藏 / 系统（Windows 用 `SetFileAttributesW` 测试；非 Windows 用 `.` 前缀）跳过。
3. 扫描：排除目录（`node_modules` / `.git`）不收录；大小写不敏感。
4. 扫描：条目上限截断与 `truncated` 标记。
5. 扫描：不可读目录（用一个文件冒充根 / 权限目录）不 panic、计数；**根不可读时不写缓存**。
6. 扫描：根去重、嵌套根跳过、UNC 拒绝、`DRIVE_REMOTE` 盘符拒绝（Windows；非 Windows 注入判定桩）；reparse/symlink 跳过用**纯谓词注入属性值**测试，不创建真实 junction。
7. 缓存：保存 → 加载往返（名称、目录、大小、mtime、is_dir、truncated、scope_sig、built_at）；`size_of::<EntryInfo>() == 32` 编译期断言。
8. 缓存：魔数 / 版本 / 截断 / 长度恒等式 / info_len / 偏移越界 / 校验和 / 未知标志 逐项拒绝。
9. 缓存：`scope_sig` 不匹配 → 拒绝；`built_at` 未来 >5 分钟 → 拒绝。
10. 搜索：精确 / 前缀 / 词首 / 包含 四档；大小写不敏感。
11. 搜索：中文子串；`İ` 小写扩展；混合中英文。
12. 搜索：多词 AND、顺序无关、重复词去重、超过 8 词截断。
13. 搜索：同一名称多次命中只返回一次；跨名称不误命中。
14. 搜索：无结果 / 空查询 / 仅空白 / 仅双引号。
15. 搜索：候选 > `CANDIDATE_LIMIT` 时截断且排序确定。
16. 搜索：`limit=0` / `limit=1` 边界。
17. 配置：环境变量解析（**纯函数 + 注入键值对**，测试不写进程环境，避免并行竞态）、非法值回落默认、钳制范围、`;` 分隔、`~` 展开。
18. 状态机：无根 → Failed；缓存命中 → Ready；过期 → Ready + 后台重建标记；有旧索引时重建失败 → 仍为 Ready(old)；有旧索引时重建不完整 → 仍为 Ready(old)；禁用 → Disabled。
19. 并发：`ensure_started` 只启动一个构建（注入计数器）；构建期间 `search` 返回 Building。
20. 通知：构建完成/失败/取消各通知一次（安装测试 notifier 断言 page_id；与 `PATH_INDEX_TEST_LOCK` 同惯例的串行锁 + 状态重置）。
21. 回落决策：`Disabled` / `Unavailable` → guide；`Prebuilt(空索引)` → `items=[]`（不回 guide）；`Prebuilt(有命中)` → 文件项；`Building` → `items=[]` + `is_loading=true`；`Ready{truncated:true}` → 结果末尾或空结果时出现 `files.index_truncated`。
22. 截断提示：`files.index_truncated` 形状合规、`invoke` 返回 Toast、不注册路径；根页内联过滤后不出现在文件分组；空查询 `LocalStatus::ReadyTruncated` 副标题带「已达条目上限」。

### 8.2 既有测试适配（只改注入方式，不改断言语义）

| 测试 | 现状 | 适配 |
|---|---|---|
| `everything_unavailable_returns_guide` | `get_file_items_with(..., false)` 断言 guide/error | 改为注入 `LocalIndexMode::Disabled`，仍断言 guide |
| `timing_slot_records_kind_channel_and_items` | 同上，断言 `kind=guide` | 注入 Disabled，断言不变 |
| `n12_dir_browse_lists_children_offline_and_falls_back` | 不存在路径离线断言 guide | 目录浏览腿不变；回落腿注入 Disabled，断言 guide |
| `hint_guide_error_items_shape` | 调用无参 `hint_item()` / `guide_item()` | **不变**（保留无参 `hint_item()`，新增 `hint_item_with_subtitle`；guide 文案不在断言内） |
| 其余 `search.rs` 测试 | 不触 `!available` 分支 | 不变 |

实现方式：新增 `get_file_items_with_sources(params, available, local: LocalIndexMode)`；生产 wrapper `get_file_items_with` 传 `LocalIndexMode::Global`；测试显式传 `Disabled` 或 `#[cfg(test)] Prebuilt(Arc<Index>)`（预构建临时目录索引）。`LocalIndexMode` 仅测试/内部可见，不涉及协议；`Index` 对 crate 可见仅用于测试构造，生产接口仍只暴露 `LocalHit/LocalSearch/LocalStatus`。

### 8.3 L2 集成 / CI

- `cargo test --workspace`：无 Everything、无 GUI 环境全绿；新增测试不读真实桌面目录（全部注入临时根）。
- conformance（`dd-run-cli --conformance --ext-id com.ddrun.filesearch`）：`tools/cli-integration.mjs` 的 Windows `search-conformance` 步骤需带 `DDRUN_DISABLE_LOCAL_INDEX=1`（`runCargo` 已透传 `process.env`，在该步骤设 env 即可），保持「runner 无 Everything 时页面为空」的既有观察口径；不改 conformance 断言。
- `tools/search_acceptance.py fault`（A-33-06 引导项分支）：其 `SidecarClient` 启动扩展时需带 `DDRUN_DISABLE_LOCAL_INDEX=1`，否则 Everything 停止后本地索引可能返回 `results`/`empty`，与「两者都不可用 → guide」的既有验收口径冲突；`bench` 在前置 Everything 已运行时通常不会触发本地索引，设为同一 env 也无副作用（可选）。
- 非 Windows CI：`search_index.rs` 编译通过；Windows 专属分支 cfg 隔离。
- 体积门：release 构建对比 sidecar 体积，记入 A-IC-06 口径。

### 8.4 真机验收矩阵（Windows 11）

| # | 前置 | 操作 | 期望 |
|---:|---|---|---|
| 1 | Everything 正常运行 | Ctrl+F 搜任意词 | 与改动前逐位一致；无索引缓存写入 |
| 2 | Everything 退出，缓存不存在 | Ctrl+F 搜索 | 首屏骨架；索引完成后自动出现结果 |
| 3 | 同上，再次搜索 | 重启 dd-run 后搜索 | 300 ms 内出结果；日志 `cache=hit` |
| 4 | Everything 退出，缓存存在且未过期 | 搜索中文 / 英文 / 多词 | 命中正确；最多 30 条文件（截断时另有提示） |
| 5 | 缓存文件改坏 | 搜索 | 自动重建；不崩溃、不报错项 |
| 6 | Everything 重新启动 | 搜索 | 走 Everything；索引不再更新 |
| 7 | 设 `DDRUN_INDEX_ROOTS=D:\Work` | 搜索 D 盘文件 | 只搜该根；默认目录不出现 |
| 8 | 设 `DDRUN_DISABLE_LOCAL_INDEX=1` | 搜索 | 回到现有引导项 |
| 9 | 3 万条以上目录 | 搜索 | 条目截断；结果末尾出现 `files.index_truncated` 提示；Enter 提示 Toast；日志 `truncated=true` |
| 10 | 目录行 Enter / Ctrl+Backspace / Right | 目录导航 | N12 行为不变 |
| 11 | 文件行右键 reveal / copy | 右键动作 | 不变 |
| 12 | 文件图标 | 首屏 / 后台补齐 | 真实图标优先、glyph 回落不变 |
| 13 | 根页内联文件 | 输入非空查询 | 有索引时出现文件分组；「查看更多」正常 |
| 14 | sidecar 被回收后再次搜索 | 搜索 | 缓存加载成功；无全量重建日志 |
| 15 | 中文 / emoji / 长路径文件名 | 搜索 | 不 panic；能搜到；打开正常 |

---

## 9. 冲突核查

### 9.1 冻结契约

| 面 | 结论 |
|---|---|
| `protocol.md` §13（方法 / 字段 / 错误码） | 零改动；只用既有 `GetItemsResult.is_loading`、`items_changed`、`get_items` |
| `manifest-schema.md` §9 | 零改动；sidecar 清单、能力、入口均不变 |
| 协议版本 | 不升版 |
| `host/*` 能力 | 不新增；`files.open/reveal/copy` 不变 |

### 9.2 依赖与体积

| 项 | 结论 |
|---|---|
| 新 crate | **零**（缓存校验和、已知文件夹、文件属性均用 std / 已启用 windows-sys） |
| `Cargo.lock` | 不变 |
| `Cargo.toml` | 不变；所需特性已在 `crates/dd-ext/Cargo.toml` 的 windows-sys features 段：`Win32_UI_Shell`（`SHGetKnownFolderPath` / `FOLDERID_*`）、`Win32_System_Com`（`CoTaskMemFree` / `CoInitializeEx`）、`Win32_System_Threading`（`GetCurrentThread` / `SetThreadPriority`）、`Win32_Storage_FileSystem`（`GetDriveTypeW`）、`Win32_Foundation` |
| sidecar 体积 | 预计 +20–40 KB；验收实测；不触及 A-IC-06 64 KB 增量预算（若实测逼近上限，再评估精简） |
| unsafe 纪律 | 所有 Win32 调用集中在小的 `cfg(windows)` 辅助函数，附 `// SAFETY:` 注释；指针 / 长度 / 空值先校验，`CoTaskMemFree` 配对 |

### 9.3 宿主与既有功能

| 面 | 结论 |
|---|---|
| 宿主代码 | 零改动（首版）；页 `items_changed` 刷新链路既有 |
| 根页内联 | 既有链路不变；构建期暂无分组（已知限制） |
| 目录浏览 | 分支位置不变，仍先于可用性判断 |
| Everything 结果 | 代码路径、评分、图标、右键、限流均不变；**A-33-05/06 不因本方案重跑**（Everything 分支零变化），本地索引由 §8.4 独立矩阵验收 |
| `PATH_INDEX` | 容量与淘汰不变；索引结果同样注册路径 |
| 缓存 `WARM_IDLE_TTL` | 不变；索引落盘解决回收问题 |
| 隐私 / N5 | 索引缓存在 `cache/`，不随设置导出；不含文件内容；零网络 |
| S-03 / S-05 / S-06 / S-07 / S-10 | 零改动；不新增执行面、不放宽白名单、不新增环境变量覆盖宿主关键变量 |

### 9.4 文档与决策

| 文档 | 冲突 | 处置（实施批次） |
|---|---|---|
| `docs/altrun-对照优化方案-2026-11-21.md` §3.1「不做」表 | 原「内置索引不做」 | 改为「已立项（本方案）」并记版本演进 |
| `docs/search.md` §1 准备事项 / FAQ / 已知边界 | 明示 Everything 唯一必需 | 升 **v1.5**：改为「Everything 推荐；无 Everything 时本地索引覆盖桌面/文档/下载」，并同步 FAQ「未装 Everything」「还需要 es.exe 吗」两处口径；说明 3 万条截断提示与 `DDRUN_INDEX_MAX_ENTRIES` |
| `docs/user-feature-importance-overview.md` §2.4 文件搜索与目录浏览 | 「两者都不可用时提供引导信息」「支持 Everything 查询语法」 | 改为「Everything 不可用时本地索引回落；Everything 语法仅 Everything 可用时保证」 |
| `docs/未完善事项清单-2026-10-25.md` §3.5 search sidecar conformance 腿 | conformance runner「无 Everything 时页面为空」观察口径 | conformance 调用显式设 `DDRUN_DISABLE_LOCAL_INDEX=1`，观察口径不变；若启用本地索引则同步改写该节 |
| `README.zh-CN.md` 功能列表 / 文档表 | 「基于 Everything」 | 改为「Everything 优先，本地索引回落」；文档表 `search-file.md` v3.14 → v3.18、`search.md` v1.4 → v1.5 |
| `README.md` 功能列表 / 文档表 | 「Everything-backed」与文档表版本 | 同步改为「Everything-first + local index fallback」；文档表 `search-file.md` v3.14 → v3.18、`search.md` v1.4 → v1.5 |
| `docs/search-file.md` | 权威口径未含本地索引（当前 v3.17） | 升 **v3.18**，新增本地索引章节、缓存格式、`files.index_truncated` 提示、限制、测试矩阵；O7 计时 `channel` 增 `local`；§1 根页内联段改为「Everything 不可用时本地索引可用则显示，扩展禁用/未信任仍静默省略」 |
| `CHANGELOG.md` | 无条目 | `[Unreleased]` 新增行为变更 |
| `implementation.md` | 测试基线 / 批次沿革 | 实施后回写测试数与本批次 |
| `docs/INDEX.md` | 文档清单 | 实施后登记本方案；C 节 `search.md` v1.4 → v1.5、D 节 `search-file.md` v3.16 → v3.18 |
| `docs/后续开发路线图-2026-10-27.md` | S6 功能候选池 | 登记本方案为需求驱动候选（不排期；开工前过 future-features-plan §2 判据） |
| `tools/cli-integration.mjs` | search-conformance 会拉起本地索引，改变 runner「页面为空」观察口径 | 该步骤 env 加 `DDRUN_DISABLE_LOCAL_INDEX=1`（`runCargo` 已透传 `process.env`；不改断言） |
| `tools/search_acceptance.py` | `fault` 的 A-33-06 依赖「Everything 停止 → guide」，本地索引会改变分支 | `SidecarClient` 启动 env 在 fault 模式加 `DDRUN_DISABLE_LOCAL_INDEX=1`；`bench` 不设 |

---

## 10. 实施批次与改动清单

| 批次 | 内容 | 改动 | 验收 |
|---|---|---|---|
| P0 | 方案评审 | 本文档 | 用户确认 |
| P1 | 索引内核 | 新增 `search_index.rs`：配置、根解析、扫描、数据模型、缓存、状态机 + 单测 | L1 全绿；无宿主接线 |
| P2 | 搜索与接线 | `search_index.rs` 搜索/候选筛选；`search.rs` 的 `!available` 分支、`warm_start`、计时、文案、`files.index_truncated` 提示项；既有测试适配；`tools/cli-integration.mjs` search-conformance env；`tools/search_acceptance.py` fault env | L1 全绿；本地分支单测；conformance / A-33-06 观察口径不变 |
| P3 | 文档与真机（独立文档批次，不随 P2 代码提交） | `search-file.md` / `search.md` / README / altrun 方案 / CHANGELOG / implementation / INDEX 回写；`node tools/docscan.mjs --write-index` 回填行数并复跑；§8.4 真机矩阵；性能实测 | §9.4 文档回写完成；docscan 全绿；真机通过 |
| P4（可选，另立项） | 根页内联刷新钩子 / 目录监视 / 拼音 / 设置 UI | 见附录 D | 不在本方案范围 |

改动量估算：

| 文件 | 估算 |
|---|---:|
| `src/search_index.rs`（dd-ext） | 生产 ~550 行 + 测试 ~400 行 |
| `crates/dd-ext/src/bin/search.rs` | +120 / -20 行（不含测试适配） |
| 文档 | 新增本文 + 既有文档回写 |
| 宿主 / 协议 / 清单 / Cargo | 0 |

---

## 11. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| sidecar 空闲回收导致索引丢失 | 重新加载慢 | 每次构建完成立即落盘；加载走缓存；实测 ≤100 ms |
| 首次无缓存构建期间用户已输入 | 根页内联暂无文件分组 | sidecar 启动即预热；页骨架提示；下一次输入恢复；可选附录 D 宿主刷新 |
| `everything_available` 的 `es.exe` 探活最坏 1200 ms | 本地分支总耗时接近宿主 2 s 超时 | 既有行为；本地等待上限 250 ms；实测若逼近上限，再单独优化探活缓存（不在本方案改） |
| 扫描占用 CPU / 磁盘 | 系统卡顿 | 仅 Everything 不可用时构建；低于普通线程优先级；条目上限；排除大目录 |
| 3 万条截断导致结果不全 | 用户搜不到超出上限的文件 | 结果末尾 `files.index_truncated` 提示 + Enter Toast；文档说明可通过 `DDRUN_INDEX_MAX_ENTRIES` 提高上限或缩小根范围 |
| 缓存损坏 / 恶意构造 | 越界 / OOM / panic | 严格长度与偏移校验 + 校验和 + 硬上限；失败一律重建 |
| 文件名 Unicode 小写扩展 | 偏移错位 | lower / display 分开偏移；单测 `İ` |
| 网络 / UNC / 映射驱动器根阻塞 | sidecar 卡住 | 首版拒绝 UNC 与 `DRIVE_REMOTE` 盘符；只接受本地盘 |
| junction / symlink 环 | 无限扫描 | 跳过目录 reparse point |
| OneDrive 占位文件 | 漏收 | 只跳过目录 reparse，文件仍收录 |
| 结果与 Everything 排序不完全一致 | 用户观感差异 | 只在无 Everything 时出现；复用同一 `score()`；候选筛选用子串（与 Everything 名称匹配近似） |
| 索引过期（默认 60 分钟） | 新文件搜不到 | 按需过期重建；可用环境变量缩短；文档说明 |
| 体积增量超预算 | 发版门禁 | 零新 crate；估算 +20–40 KB；实测；逼近 64 KB 时精简日志/错误文案或拆分常量表 |
| 隐私疑虑 | 文件名落盘 | 仅本地、仅无 Everything 时生成、不含内容、不联网；文档说明路径与删除方法 |
| 既有测试误触真实桌面 | CI 不稳定 | 测试全部注入临时根；生产 wrapper 不在单测中调用 |

---

## 12. 明确不做（再次固化）

- 拼音首字母 / 全拼（用户决策）。
- 全盘 / NTFS MFT 索引。
- 文件内容搜索。
- Everything 语法兼容。
- 父目录路径匹配。
- 实时目录监视 / 增量更新。
- 设置页 UI。
- 网络 / UNC 根目录。
- 索引结果自动刷新根页内联（首版）。
- 自动删除用户缓存（禁用时保留，文档说明手动删除）。

---

## 附录 A：入口分支伪代码

```text
fn get_file_items_with(params, available):                 # 生产 wrapper（保持签名）
    return get_file_items_with_sources(params, available, LocalIndexMode::Global)

fn get_file_items_with_sources(params, available, local_mode):
    query = trim(params.search_text)
    if query == "":
        if available:
            return hint_item()                          # 旧文案逐位不变
        return hint_item_with_subtitle(hint_subtitle(false, status_for(local_mode)))

    if let Some(children) = list_dir_children(query, RESULT_LIMIT):
        return children_items(children)                 # 不变

    if available:
        return everything_items(query)                  # 现有 match search(...) 原样

    if local_mode == Disabled:
        return guide_result()                           # 等价现有引导项

    return local_items(query)                           # 新增

fn local_items(query):
    match local_index::search(query):
        Ready { hits, truncated, max_entries }:
            scored = hits.map(hit_to_entry).map(score).sort_desc()
            items = scored.take(RESULT_LIMIT).map(to_command_item)
            if truncated:
                items.push(index_truncated_item(max_entries))
            timing(kind="results", channel="local", items=items.len())
            return GetItemsResult { items, is_loading: false }
        Building:
            timing(kind="loading", channel="local", ...)
            return GetItemsResult { items: [], is_loading: true }
        Unavailable | Disabled:
            timing(kind="guide", channel="none", query_ms=0, ...)   # 与旧引导项计时逐位一致
            return GetItemsResult { items: [guide_item()], is_loading: false }
```

## 附录 B：缓存格式速查

```text
96 B header:
  magic[8]="DDRUNIDX" | version u32=1 | flags u32 | built_at u64
  scope_sig u64 | entry_count u32 | dir_count u32
  lower_len u64 | display_len u64 | dirs_len u64 | info_len u64
  checksum u64 | reserved[16]=0

payload:
  dirs:  [u32 len + UTF-8 bytes] * dir_count
  lower: name + '\n' repeated
  shown: name + '\n' repeated
  info:  [EntryInfo; entry_count]（32 B each, little-endian）
```

## 附录 C：环境变量速查

```text
DDRUN_DISABLE_LOCAL_INDEX=1
DDRUN_INDEX_ROOTS=D:\Work;E:\Docs
DDRUN_INDEX_DEPTH=4
DDRUN_INDEX_MAX_ENTRIES=30000
DDRUN_INDEX_REFRESH_MINUTES=60
DDRUN_INDEX_EXCLUDE=node_modules;.git;.venv   # 示例：覆盖默认排除表
```

对应的 `DD_EXT_CFG_INDEX_*` 形式为宿主预留通道（无 UI，不改变优先级）。

## 附录 D：可选增强（不在首版）

### D.1 根页内联刷新钩子（宿主约 15 行）

在 `crates/dd-gui/src/app/refresh.rs` 的 `items_changed` 处理里，当 `pid == "files.results"` 且当前在根页、内联文件搜索可用、`inline_files` 无在途请求时，重置内联调度（`last_query=None`、`applied_query=None`、`due=now+INLINE_DEBOUNCE`），使 `sync_inline_files` 按当前查询重新派发一次。只在「上次内联结果为空」时触发，避免图标后台补齐造成重复查询。该改动不影响协议。

### D.2 目录监视

若后续需要秒级新鲜度，再引入 `ReadDirectoryChangesW`（需新增 `Win32_System_IO` 特性）；因 sidecar 生命周期短，收益有限，不纳入首版。

### D.3 拼音

可用约 28 KB 的汉字首字母表实现首字母匹配（零 crate），但需新增资源生成/校验流程；用户已决定首版不做。

## 附录 E：决策定案（2026-12-04）

| # | 决策点 | 定案 |
|---:|---|---|
| 1 | 默认根目录 | 桌面 / 文档 / 下载三项；不加入 `%USERPROFILE%` 本身 |
| 2 | 条目上限与提示 | 暂定 30,000；截断时在结果末尾追加 `files.index_truncated` 提示项（§5.7） |
| 3 | 根页内联首次建索引期间无分组 | 接受；下一次输入恢复；附录 D 宿主刷新钩子仍为可选 |
| 4 | 文档回写批次 | 单独 P3 文档批次，不随 P2 代码提交 |
| 5 | 预热时机 | sidecar 启动即加载缓存/扫描（eager warm start） |

> 本方案已无待定产品决策；实施中若出现新的取舍，按项目「方案先行」另开评审记录。

## 附录 F：核对轮修订记录（v0.1 → v0.2 → v0.3 → v0.4）

| # | 修订 | 原因 |
|---:|---|---|
| 1 | 模块落点改为 `src/search_index.rs` + `#[path = "../search_index.rs"]` | `src/bin/search_index.rs` 会被 Cargo 自动发现为独立 bin（无 `fn main`）→ 编译失败 |
| 2 | 保留无参 `hint_item()`，新增 `hint_item_with_subtitle` | 避免破坏既有 `hint_guide_error_items_shape` 用例；`available=true` 空查询文案逐位不变 |
| 3 | `guide` 计时保持 `channel="none"` / `query_ms=0` | 既有 `timing_slot_records_kind_channel_and_items` 断言不变 |
| 4 | 取消 / 失败 / panic 均发一次 `items_changed` | 避免页停在骨架；取消后及时改走 Everything |
| 5 | 过期重建失败保留 `Ready(old)` | 不把可用旧结果降级为引导项 |
| 6 | 映射网络驱动器（`DRIVE_REMOTE`）拒绝 | 避免离线 SMB 让 `read_dir` 长时间阻塞 |
| 7 | 解析根目录前 `CoInitializeEx` + 结束时 `CoUninitialize` | `SHGetKnownFolderPath` 的 COM 前置；失败回落 `%USERPROFILE%` |
| 8 | `main()` 先 `logging::init()` 再 `warm_start()` | 避免预热线程早期日志被丢弃；`init()` 幂等 |
| 9 | 失败（含过期重建失败）记 `last_attempt`，60s 内不重试 | 避免每次按键重扫 |
| 10 | 缓存读取先限长 + 逐字段解析 + 校验和非对抗性说明 | 防伪造大文件 OOM / 越界；不把校验和当信任边界 |
| 11 | 根不可读时不写缓存 | 避免不完整缓存被长期当作有效 |
| 12 | 文档版本校正：`search-file.md` v3.17 → v3.18（非 v3.15） | 实际当前版本为 v3.17；`README` 文档表仍写 v3.14 |
| 13 | 补 `README.md`（英文）、`user-feature-importance-overview`、`未完善事项清单`、路线图回写 | 原写回清单遗漏英文 README 与两处用户/CI 口径 |
| 14 | 内部拆出 `search_in(&Index, query)` 纯函数 | 测试 `Prebuilt` 不依赖全局状态；Global 路径复用 |
| 15 | 增加 `#[repr(C)]`、`GetDriveTypeW`、长路径、`%`/`^` reveal 等边界 | 边界闭合与缓存格式确定性 |
| 16 | 全部 `x.rs:行号` 锚改为「文件 + 符号名」；不存在的 `src/bin/search_index.rs` 改为 `src/search_index.rs`（dd-ext） | `tools/docscan.mjs` 规则：非豁免文档禁止 `.rs:行号`，且反引号仓库路径必须存在；实测 docscan 0 broken / 0 missing / 0 anchors |
| 17 | 补 `tools/cli-integration.mjs` search-conformance 与 `tools/search_acceptance.py fault` 的 `DDRUN_DISABLE_LOCAL_INDEX=1` | 保持「无 Everything → 页面为空 / guide」的既有 CI 与 A-33-06 观察口径 |
| 18 | 补 NFC/NFD 边界、cheap-rank 实现方式、`search_in` 纯函数、模块落点与测试串行锁 | 边界闭合与可测性 |
| 19 | 决策定案：默认三根、30k、截断 UI 提示、接受内联限制、文档单独批次、启动扫描 | 用户 2026-12-04 答复；`LocalSearch::Ready` 携带 `truncated/max_entries`，结果末尾追加 `files.index_truncated` |
| 20 | **实施完成（T0–T12）**：`search_index` 模块、`search.rs` 接线、工具口径与文档回写全部落地；T11 以「门禁全绿 + 体积例外（+171,008 B）」收口；余 T13 真机 15 腿 / T14 性能实测 | 实施记录见 [实施文档](./file-search-local-index-implementation-2026-12-04.md) v2.5；权威口径见 `search-file.md` v3.18 §11 |
| 21 | **T13 真机矩阵完成**：隔离 APPDATA 下 15 腿 **14 通过 + 1 待人工复测**；腿 14 自动化复现不稳定（debug 日志显示边车已缓存命中、面板 `visible=false` 且无新请求派发），未证实产品缺陷；余 T14 性能实测 | 证据 `target/acceptance/t13-20261204/T13-evidence.md`；实施文档 v2.6 |
| 22 | **T14 性能收口**：release 合成 3 万条缓存写 22.03 ms / 读 6.78 ms、搜索 p50 6.34 ms / p95 8.01 ms、全命中截断 3000；真机 30,010 文件扫描 55 ms、稳态内存增量 6.22 MB；首次查询无缓存 130 ms Building；体积例外延续。T0–T14 全部完成 | 数据见 `search-file.md` §11.10；实施文档 v2.7 |
| 23 | **腿 14 修复复测**：边车重生首请求可能先于缓存加载返回 Building；缓存命中分支补 `notify_page()` + 回归测试，真机页面自动重拉、缓存无重建，**15/15 通过**；WS 918/0/16，sidecar 1,039,872 B（+512 B） | `search-file.md` §11.9/§11.10；实施文档 v2.8 |
