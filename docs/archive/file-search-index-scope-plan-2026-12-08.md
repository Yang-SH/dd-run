# 搜索设置「索引范围」实施方案

> **状态**：已实施并验证（§8 第 1–6 步完成；真机扫描 + 应用内 UI 四档走查均通过；§9 十项全部勾选——金图 `settings_search.png` 已由 CI 正典重生成回写，2026-12-09 CI run `48218627408` 的 snapshot job 绿）｜ **版本**：v1.10 ｜ **最后更新**：2026-12-09
> **关联**：[search-file.md](./search-file.md) · [search.md](./search.md) · [file-search-everything-switch-plan-2026-12-07.md](./file-search-everything-switch-plan-2026-12-07.md) · [file-search-local-index-plan-2026-12-03.md](./file-search-local-index-plan-2026-12-03.md)

**结论**：在搜索设置中新增「索引范围」卡，提供 **默认（桌面 / 文档 / 下载）/ 用户目录 / 所有本地固定盘 / 自定义目录** 四档；自定义目录用分号分隔的绝对路径文本框录入。设置持久化到 `Settings`，经**既有 `ext_settings` 通道**注入 `DD_EXT_CFG_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_ROOTS`，sidecar 在 `search_index::config_from_pairs_impl` 中解析；范围变化经既有 `scope_sig` 使缓存未命中并重建，**零新增宿主注入环境变量通道、零协议 / 清单 / 依赖改动、配置 schema 不升级**。

**与 Everything 开关方案的关系**：本方案不修改 `inject_filesearch_env` 的签名，也不改 `spawn_aggregation` 的参数；开关走 `DDRUN_DISABLE_EVERYTHING`，范围走 `DD_EXT_CFG_INDEX_*`，两条通道互不覆盖。两方案同批实施时，仅共用「标记文件搜索运行期变更 → 驱逐 sidecar / 清内联 / 置 `engines_dirty`」的收口动作（见 §4.7）。

---

## 1. 需求与验收口径

| # | 需求 | 落点 | 验收判据 |
|---|---|---|---|
| R1 | 搜索设置新增「索引范围」 | `ui/settings_view/search.rs` 新卡 | 搜索页出现独立卡；中英文案；键盘可操作 |
| R2 | 四档范围可选 | `Settings.index_scope` + sidecar 解析 | 四档语义与 §3.1 一致；切换后新范围生效 |
| R3 | 自定义目录可录入、可校验 | `Settings.index_roots` + 文本框 | 分号分隔、绝对路径、去重、上限 16；非法输入有可读错误且不落盘 |
| R4 | 持久化 / 备份迁移 | `config.json` / 备份导入导出 | 重启保持；导出再导入保持；旧配置缺字段回落默认 |
| R5 | 范围变化必须重建索引 | `scope_sig` | 根集合变化 → 缓存未命中；不返回旧范围结果 |
| R6 | 最小修改、必要正确 | 复用 `ext_settings` / `search_index` | 无新增宿主注入环境变量通道、无协议字段、无新 crate、无原生文件夹选择依赖 |
| R7 | 与 Everything 开关共存 | 两条环境通道 | 开关只决定是否走 Everything；范围只决定本地索引扫哪里；互不覆盖 |
| R8 | 不破坏既有默认行为 | 默认 `Default` | 旧配置 / 首次启动仍是桌面 / 文档 / 下载，深度 4、3 万条、60 分钟；**显式设置过 `DDRUN_INDEX_ROOTS` 的高级用户会被设置页 Default 覆盖，需改用 Custom（见 §3.8）** |

---

## 2. 现状取证

### 2.1 sidecar 已有范围配置

`crates/dd-ext/src/search_index.rs`：

- `Config` 已有 `roots: Vec<PathBuf>`、`max_depth`、`max_entries`、`refresh_minutes`、`excludes`、`disabled`（约 `:69`）。
- `config_from_pairs_impl`（约 `:97`）先用 `pick` 读取 `DD_EXT_CFG_INDEX_*`，再回落 `DDRUN_INDEX_*`；`roots` 由 `parse_roots`（约 `:259`）解析：
  - `;` 分隔、`~/` 展开；
  - 空值 → 默认桌面 / 文档 / 下载；
  - `normalize_roots`（约 `:296`）只接受本地绝对路径，拒绝相对路径、UNC、`\\?\UNC\`、`DRIVE_REMOTE`，去重并丢弃被父根覆盖的嵌套根。
- `scope_sig`（约 `:389`）由「实际存在且被接受的根 + depth + max_entries + excludes」组成；缓存加载校验签名，因此**根集合变化必然导致缓存未命中并重建**。
- `crates/dd-ext/Cargo.toml` 的 Windows `windows-sys` 已启用 `Win32_Storage_FileSystem`，已有 `GetDriveTypeW`；可新增 `GetLogicalDrives` 枚举固定盘，无需 Cargo 改动。
- `crates/dd-gui/Cargo.toml` 未启用 `Win32_Storage_FileSystem`，也没有 `rfd` / 原生文件夹选择依赖；本方案**不在宿主做盘类型枚举**，也不引入文件夹选择器。

### 2.2 宿主已有配置通道

- `Settings.ext_settings` 是 `ext_id → (键 → 值)`，经 `aggregator::inject_ext_settings` 转为 `DD_EXT_CFG_<KEY>` 注入扩展 `entry.env`（前缀常量 `aggregator::env::EXT_CFG_ENV_PREFIX`）。
- `spawn_aggregation` 在 `active` 上调用 `inject_ext_settings`（`aggregate_job::spawn_aggregation`），因此**只要调用方把索引配置塞进 `ext_settings`，sidecar 启动时即可读到 `DD_EXT_CFG_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_ROOTS`**，无需新增 `inject_filesearch_env` 参数或 `DDRUN_*` 变量。
- `main` 的冷启动与 `settings_actions::restart_aggregation` 均改为调用 `Settings::ext_settings_with_index_scope()`，覆盖冷启动与重聚合两条路径。

### 2.3 设置页现状

- `SettingsCategory::Search` 依次绘制 `draw_search_behavior_card` → `draw_index_scope_card` → `draw_search_engine_card` → `draw_history_card`（`ui/settings_view.rs` 的 `draw_settings` Search 分支，索引范围卡插在行为卡与搜索引擎卡之间）。
- `draw_search_behavior_card` 当前 3 行（搜索应用 / Steam / 内联），Everything 开关方案会加第 4 行；索引范围作为**独立卡**插在行为卡与搜索卡之间，避免行为卡继续膨胀。
- `SettingsDraft` 已有 `engine_url_buf` / `engine_add_err` 等输入缓冲模式；可复用 `draw_fluent_textbox`、`draw_fluent_dropdown`、`fluent_button`。
- 设置页已有 Fluent 下拉 + 文本框 + 「应用」按钮的先例（`search.rs` 搜索引擎卡约 `:599`、`:612`），无需新控件。

### 2.4 现有默认范围

桌面 / 文档 / 下载；深度 4（1–16）；上限 30,000（1,000–200,000）；缓存 60 分钟（5–10,080）；默认排除 `node_modules` / `.git` 等。本方案**只改根集合**，深度、上限、刷新、排除沿用既有配置，不在 UI 暴露。

---

## 3. 设计

### 3.1 四档语义

| 档位 | `index_scope` | 根集合 | 说明 |
|---|---|---|---|
| 默认 | `default` | 桌面 / 文档 / 下载 | 与当前版本逐位一致；旧配置缺字段的默认值 |
| 用户目录 | `home` | `%USERPROFILE%`（`USERPROFILE`，缺失回落 `HOME`） | 含 AppData 等子目录，仍受深度 4 / 3 万条限制；可能较慢 |
| 所有本地固定盘 | `all_fixed` | `GetLogicalDrives` 枚举，`GetDriveTypeW == DRIVE_FIXED` | 不含网络盘、可移动盘、光驱；**默认跳过系统目录** `Windows` / `Windows.old` / `Program Files` / `Program Files (x86)` / `ProgramData`，避免 3 万条被系统文件占满；仍是**尽力而为**：全局 3 万条上限，可能只覆盖部分盘 / 目录，建议优先用用户目录或自定义 |
| 自定义 | `custom` | `Settings.index_roots` 中的绝对路径 | 分号分隔；最多 16 个；网络 / UNC / 相对路径被拒绝或忽略；不存在 / 非目录 / 不可读由 sidecar 忽略，全部无效时回落默认；sidecar 排序后扫描 |

**全盘不是 MFT / Everything 式全量索引**：仍走既有目录遍历、深度 4、**全局**条目上限 30,000；`AllFixed` 默认跳过 5 个系统目录（见 §3.4），避免预算被系统文件吃掉，但它仍是**尽力而为**——全局上限先到先得，可能只覆盖部分盘 / 目录。达到上限即截断并显示既有 `files.index_truncated` 提示。需要更大上限时仍用既有 `DDRUN_INDEX_MAX_ENTRIES` / `DD_EXT_CFG_INDEX_MAX_ENTRIES`，本方案不新增 UI。

### 3.2 存储

`Settings` 新增：

```rust
pub index_scope: crate::settings::IndexScope, // 默认 IndexScope::Default
pub index_roots: Vec<String>,                 // 仅 Custom 使用；默认空
```

`config.json`：

```json
{
  "index_scope": "default",
  "index_roots": []
}
```

- `index_scope` 取 `default` / `home` / `all_fixed` / `custom`；非法值回落 `Default`。
- 旧配置缺字段 → `Default` + 空数组，行为不变（**例外**：此前用 `DDRUN_INDEX_ROOTS` 手工改范围的用户，宿主注入 `INDEX_SCOPE` 后会以设置页为准；见 §3.8）。
- `index_roots` 保留用户输入（已 trim、去重、最多 16）；切到非 Custom 时**不清空**，便于切回。
- 随既有 `export_backup` / `import_backup` 迁移；`SCHEMA_VERSION` 不变。

### 3.3 配置通道：复用 `ext_settings`，不新增环境变量

宿主新增纯函数：

```rust
impl Settings {
    /// 返回带文件搜索索引范围覆盖的 ext_settings 副本。
    /// 不修改持久化的 ext_settings；只有聚合/复热注入使用。
    pub fn ext_settings_with_index_scope(
        &self,
    ) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> {
        let mut cfg = self.ext_settings.clone();
        let entry = cfg
            .entry("com.ddrun.filesearch".to_string())
            .or_default();
        // 用户手改 ext_settings 可能留下 index_scope / Index_Roots 等大小写变体；
        // 它们与 canonical 键映射到同一个 DD_EXT_CFG_* 变量，后写入者会覆盖。
        // 设置页独占这两个键：先清掉所有大小写变体，再写 canonical。
        entry.retain(|k, _| {
            !k.eq_ignore_ascii_case("INDEX_SCOPE") && !k.eq_ignore_ascii_case("INDEX_ROOTS")
        });
        entry.insert(
            "INDEX_SCOPE".to_string(),
            self.index_scope.as_str().to_string(),
        );
        entry.insert(
            "INDEX_ROOTS".to_string(),
            if self.index_scope == IndexScope::Custom {
                self.index_roots.join(";")
            } else {
                String::new()
            },
        );
        cfg
    }
}
```

调用点：

- `main.rs` 冷启动：`let ext_settings = settings.ext_settings_with_index_scope();`
- `settings_actions.rs::restart_aggregation`：`self.draft.settings.ext_settings_with_index_scope(),`
- `apply_aggregate_meta` / `apply_aggregate_full` 的 `pool.exts` 赋值后：调用 `self.inject_filesearch_index_on_pool();`（见 §4.8）。

`inject_ext_settings` 已经负责：

- 键名白名单（`INDEX_SCOPE` / `INDEX_ROOTS` 均合法）；
- `DD_EXT_CFG_` 前缀 → `DD_EXT_CFG_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_ROOTS`；
- 受保护变量复查与子进程终检。

因此**宿主不新增 `DDRUN_INDEX_SCOPE` 注入**；`DDRUN_INDEX_SCOPE` 只作为 sidecar 的手工/独立运行回落读取，宿主路径只走 `DD_EXT_CFG_*`。`DDRUN_INDEX_ROOTS` 的既有独立语义保持不变（无 `INDEX_SCOPE` 时按旧逻辑解析）。

> 为什么不改 `inject_filesearch_env`：该函数当前只负责 `DDRUN_LANG` / `DDRUN_DISABLE_EVERYTHING`，给 `spawn_aggregation` 加参数会触碰已核对的开关方案签名与 clippy `too_many_arguments` 阈值；`ext_settings` 是现成的「宿主 → 扩展配置」通道，索引范围本质是扩展配置，复用最小且必要。

### 3.4 sidecar 解析

在 `search_index.rs` 增加私有枚举与解析函数：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexScope {
    Legacy,   // 未提供 INDEX_SCOPE：保持旧 DDRUN_INDEX_ROOTS 语义
    Default,
    Home,
    AllFixed,
    Custom,
}

impl IndexScope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Default => "default",
            Self::Home => "home",
            Self::AllFixed => "all_fixed",
            Self::Custom => "custom",
        }
    }
}

fn parse_scope(raw: Option<&str>) -> IndexScope {
    match raw.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("default") => IndexScope::Default,
        Some("home") => IndexScope::Home,
        Some("all_fixed") => IndexScope::AllFixed,
        Some("custom") => IndexScope::Custom,
        _ => IndexScope::Legacy,
    }
}
```

`config_from_pairs_impl` 的 `roots` 改为：

```rust
let scope = parse_scope(pick(
    &map,
    "DD_EXT_CFG_INDEX_SCOPE",
    "DDRUN_INDEX_SCOPE",
));
let roots = resolve_scope_roots(
    scope,
    pick(&map, "DD_EXT_CFG_INDEX_ROOTS", "DDRUN_INDEX_ROOTS"),
    home,
    known,
    drive_type,
);
log::info!(
    "[dd-ext-filesearch] 本地索引范围 scope={} roots={}",
    scope.as_str(),
    roots.len()
);
```

`AllFixed` 还要在既有 `excludes` 上追加系统目录（否则 `C:\Windows` / `Program Files` 会先吃掉 3 万条预算，其他固定盘和用户目录根本轮不到）。实现时把 `parse_scope(...)` **提前到 `excludes` 解析之前**（`roots` 解析可留在原处或一起提前）：

```rust
// 原 `let excludes = parse_excludes(...)` 改为以下三行。
let raw_excludes = pick(
    &map,
    "DD_EXT_CFG_INDEX_EXCLUDE",
    "DDRUN_INDEX_EXCLUDE",
);
let mut excludes = parse_excludes(raw_excludes);
if scope == IndexScope::AllFixed
    && !raw_excludes.is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
{
    append_all_fixed_system_excludes(&mut excludes);
}
```

```rust
/// AllFixed 的系统目录默认排除；`DDRUN_INDEX_EXCLUDE=none` 显式关闭排除时不再追加。
const ALL_FIXED_SYSTEM_EXCLUDES: [&str; 5] = [
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "programdata",
];

fn append_all_fixed_system_excludes(excludes: &mut Vec<String>) {
    // 系统目录是 AllFixed 语义的一部分，不能被“用户已填满 32 项”悄悄跳过；
    // 用户项仍受 parse_excludes 的 MAX_EXCLUDE_ITEMS=32 限制，最终最多 32+5=37 项。
    for name in ALL_FIXED_SYSTEM_EXCLUDES {
        if !excludes.iter().any(|e| e.as_str() == name) {
            excludes.push(name.to_string());
        }
    }
}
```

> `parse_excludes` 已把用户项转小写；这里的系统目录也用全小写，避免大小写重复。用户自定义排除仍最多 32 项；`AllFixed` 再追加 5 项系统目录，最终最多 37 项。`scope_sig` 包含 `excludes`，所以 AllFixed 首次构建会因签名变化重建；这是预期。

`resolve_scope_roots`：

```rust
fn resolve_scope_roots(
    scope: IndexScope,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    let fixed = if scope == IndexScope::AllFixed {
        fixed_drive_roots()
    } else {
        Vec::new()
    };
    resolve_scope_roots_with(scope, raw_roots, home, known, &fixed, drive_type)
}

fn resolve_scope_roots_with(
    scope: IndexScope,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    fixed: &[PathBuf],
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    match scope {
        IndexScope::Default => default_roots(known, drive_type),
        IndexScope::Home => {
            let root = home.to_path_buf();
            let mut roots = if root.as_os_str().is_empty() {
                Vec::new()
            } else {
                normalize_roots(&[root], drive_type)
            };
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots
            }
        }
        IndexScope::AllFixed => {
            let mut roots = normalize_roots(fixed, drive_type);
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots
            }
        }
        IndexScope::Custom => {
            let mut roots = parse_roots(raw_roots, home, known, drive_type);
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots.sort_by_key(|p| root_key(p));
                roots
            }
        }
        // 旧行为：无 INDEX_SCOPE 时完全沿用既有 DDRUN_INDEX_ROOTS 解析。
        IndexScope::Legacy => parse_roots(raw_roots, home, known, drive_type),
    }
}

/// 只保留能 `read_dir` 的根；失败只记数量，不记路径（隐私口径同 §5.9）。
fn retain_readable_roots(roots: &mut Vec<PathBuf>) {
    let before = roots.len();
    roots.retain(|p| std::fs::read_dir(p).is_ok());
    if roots.len() != before {
        log::warn!(
            "[dd-ext-filesearch] 忽略 {} 个不可用索引根（隐私：不记路径）",
            before - roots.len()
        );
    }
}

fn default_roots(
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    normalize_roots(
        &[
            known.desktop.clone(),
            known.documents.clone(),
            known.downloads.clone(),
        ],
        drive_type,
    )
}
```

固定盘枚举（`dd-ext` 已启用 `Win32_Storage_FileSystem`，零 Cargo 改动）：

```rust
#[cfg(windows)]
const DRIVE_FIXED: u32 = 3;

#[cfg(windows)]
fn fixed_drive_roots() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

    // SAFETY: 无参数、无副作用，仅返回当前逻辑驱动器位掩码。
    let mask = unsafe { GetLogicalDrives() };
    let mut roots = Vec::new();
    for i in 0..26u32 {
        if mask & (1u32 << i) == 0 {
            continue;
        }
        let letter = char::from(b'A' + i as u8);
        let root = PathBuf::from(format!("{letter}:\\"));
        if real_drive_type(&root) == Some(DRIVE_FIXED) {
            roots.push(root);
        }
    }
    roots
}

#[cfg(not(windows))]
fn fixed_drive_roots() -> Vec<PathBuf> {
    Vec::new()
}
```

行为：

- `Custom` 的 `raw_roots` 为空或全部被 `normalize_roots` 拒绝（UNC / 网络盘 / 相对路径）→ 回落默认范围，避免“选了自定义却索引为空”的静默失败；回落记一条**不含路径**的 warn（隐私口径同既有 §5.9）。
- `AllFixed` 枚举失败 / 无固定盘 → 回落默认范围。
- `AllFixed` 固定盘根不可读（`read_dir` 失败）→ 过滤该盘；全部不可读 → 回落默认；`INDEX_SCOPE` 仍为 `all_fixed`，但实际根是默认三根。
- `Home` 的 `USERPROFILE` 与 `HOME` 都缺失 → 回落默认范围（`home_dir()` 已实现）。
- `Legacy` 保持原样，已有单测不动。
- `Config` **不增加 `scope` 字段**：根集合已经承载语义，避免既有测试构造器全量改；`scope_sig` 继续以实际根集合为准。若 `Custom` 根正好等于默认三根，复用默认缓存是正确且期望的。

#### 3.4.1 自定义根的规范化与存在性

**宿主只做语法校验，不做 IO**：设置页在映射盘 / 休眠盘上调用 `exists()` / `is_dir()` 可能卡顿，因此错误仍只覆盖「空 / 相对 / UNC / >16」；是否存在、是否为目录由 sidecar 在扫描前判断。

宿主去重键统一为「小写 + `/`→`\` + 去尾分隔符」：

```rust
let key = part
    .replace('/', "\\")
    .trim_end_matches('\\')
    .to_ascii_lowercase();
```

这样 `C:\Work`、`C:\Work\`、`C:/Work` 在 UI 层就视为同一项，避免「看起来 2 项、sidecar 实际 1 项」的计数错觉。

sidecar `Custom` 分支在 `parse_roots` 之后追加：

```rust
retain_readable_roots(&mut roots);
if roots.is_empty() {
    default_roots(known, drive_type)
} else {
    roots.sort_by_key(|p| root_key(p));
    roots
}
```

- 不存在路径、文件路径、不可读目录在 sidecar 被忽略（`read_dir` 失败）；部分有效时只搜有效根；**全部无效时回落默认三根**（与「空 / 全非法」一致）。
- `AllFixed` 的固定盘根同样 `read_dir` 过滤：单个 BitLocker / 权限异常的盘不拖垮整份索引；全部不可读时回落默认。
- `Home` 同理：`%USERPROFILE%` 为空、被拒绝或不可读 → 回落默认三根；`Default` 保持既有 known-folder 行为（全部 UNC 时本地索引不可用，需 Custom）。
- `read_dir` 只打开根目录、不遍历内容；本地根最多 16 个，开销可接受；UNC / 远程盘已在 `normalize_roots` 被拒绝。
- `retain_readable_roots` 只记「忽略 N 个」数量，不记路径；`Home` / `AllFixed` / `Custom` 共用。
- 排序使自定义输入顺序与 `scope_sig` 的根排序一致；**不承诺输入顺序就是截断优先级**，避免重排后缓存签名相同但扫描顺序不同的隐性差异。
- UI 文案需注明「不存在 / 非目录 / 不可读会被忽略；全部无效时回落默认」，避免用户以为自定义一定生效。

#### 3.4.2 `AllFixed` 的顺序与预算

`fixed_drive_roots` 按 `GetLogicalDrives` 的盘符升序枚举，`normalize_roots` 保持该顺序；`build_index` 按 `Config.roots` 顺序扫描，达到全局 `max_entries` 立即停止。因此：

- **`C:` 通常先扫描**；即使跳过 `Windows` / `Program Files` / `ProgramData`，`C:\Users` 仍可能先吃掉 3 万条，导致后面的 `D:` / `E:` 没有结果。
- v1 **不做按盘配额 / 轮转**；这会改动扫描器（栈结构或 `Config` 字段）并扩大测试面，超出「最小修改」。
- UI / 文档必须写「全局 3 万条、可能只覆盖部分盘 / 目录」；需要可控覆盖时用「用户目录」或「自定义」。
- 若后续要做公平覆盖，建议单独立项：按根维护 `root_index` 与配额，或把扫描栈改为按根轮转；本方案不预埋字段。

### 3.5 生效路径

切换范围 / 应用自定义目录：

1. 更新 `draft.settings.index_scope` / `index_roots`；
2. `inject_filesearch_index_on_pool()` 把新配置写进 `pool.exts` 快照（复热不再回旧范围）；
3. `evict_warm(FILE_SEARCH_EXT_ID)` 驱逐 warm sidecar；
4. `pool.inline_files.reset_for_aggregation()` + 根页 `clear_inline_items()`；
5. `save_settings_with_feedback()`；
6. `draft.engines_dirty = true`；
7. `ctx.request_repaint()`；离开设置页由既有脏标记收口重聚合。

首次构建期根页内联仍按既有 `search-file.md` §1 / §11.8 口径：**不出现**，改变查询后恢复；本方案不新增宿主内联改动。

范围变化使 `scope_sig` 改变 → `load_or_start` 不命中旧缓存并重建；**不删除旧缓存文件**，新构建原子覆盖。若新范围解析为空并回落默认，签名等于默认签名，可复用默认缓存（正确）。

### 3.6 UI

新增独立卡「索引范围」，插在 `draw_search_behavior_card` 与 `draw_search_engine_card` 之间：

- 行 1：左侧标题 + 描述；右侧 Fluent 下拉（四档）。
- 行 2（仅 UI 选中 `Custom` 时）：左侧缩进；`draw_fluent_textbox` + 「应用」按钮；下方错误 / 提示行。
- 三个预设档**选择即生效**；`Custom` 选择后只展开编辑器，**点击「应用」且校验通过才生效**，避免空/非法根立即落盘。
- `draft.index_scope_ui` 保存下拉的“待应用”选择；`draft.settings.index_scope` 是已生效值。选择 Custom 后离开设置页未点应用 → 不改变已生效范围。
- 不新增「恢复默认」按钮：下拉选「默认」即恢复；减少控件与文案。
- 不引入原生文件夹选择器；首版用路径文本，符合“零新依赖、最小修改”。

### 3.7 与 Everything 开关的交互

| 开关 | 本地索引可用 | 行为 |
|---|---|---|
| 开 | 是 | 走 Everything，索引范围**不影响**结果；范围只影响 Everything 不可用时的回落 |
| 开 | 否 | 走 Everything 不可用分支 → 本地索引；使用当前范围 |
| 关 | 是 | 强制本地索引；使用当前范围 |
| 关 | 否 | 引导项 / 本地索引不可用提示；范围不改变错误路径 |

范围切换不改变 `DDRUN_DISABLE_EVERYTHING`；开关切换不改变 `DD_EXT_CFG_INDEX_*`。两者同批实施时，`apply_index_scope` 与 `apply_file_search_use_everything` 共用 §4.7 的 `mark_filesearch_runtime_changed`。

### 3.8 明确不做

- 不做 MFT / Everything 式全量索引；`AllFixed` 仍是目录遍历 + 深度 4 + 全局 3 万条上限，**可能只覆盖部分盘 / 目录**，不承诺每盘完整；也不做按盘配额 / 轮转。
- 不新增原生文件夹选择器 / `rfd` / `Win32_Storage_FileSystem` 到 `dd-gui`。
- 不在 UI 暴露深度、条目上限、刷新分钟、排除表；继续用既有 `DDRUN_INDEX_*` / `DD_EXT_CFG_INDEX_*`。
- 不新增 `DDRUN_INDEX_SCOPE` 的宿主注入；仅保留 sidecar 手工回落读取。
- **环境变量优先级**：宿主始终注入 `DD_EXT_CFG_INDEX_SCOPE`，它优先于 `DDRUN_INDEX_SCOPE` / `DDRUN_INDEX_ROOTS`；因此旧版用 `DDRUN_INDEX_ROOTS` 手工改范围的用户，升级后设置页 Default 会覆盖旧 env，需改选 Custom 或在独立运行场景继续用 env。
- 不改协议、清单、信任哈希、`es.exe` / IPC 双通道、排序。
- 不修改 `dist/extensions.d/com.ddrun.filesearch.json` 与 sidecar `spec().description`。

---

## 4. 逐文件改动

### 4.1 `crates/dd-gui/src/settings/search.rs`

模块文档补一句：本文件同时承载搜索引擎表与本地索引范围 `IndexScope`（2026-12-08）。

新增 `IndexScope`、自定义根解析、错误枚举：

```rust
/// 本地索引扫描范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndexScope {
    #[default]
    Default,
    Home,
    AllFixed,
    Custom,
}

impl IndexScope {
    pub const ALL: [Self; 4] = [Self::Default, Self::Home, Self::AllFixed, Self::Custom];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Home => "home",
            Self::AllFixed => "all_fixed",
            Self::Custom => "custom",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "home" => Some(Self::Home),
            "all_fixed" => Some(Self::AllFixed),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            Self::Default => "set.search.index.scope.default",
            Self::Home => "set.search.index.scope.home",
            Self::AllFixed => "set.search.index.scope.all_fixed",
            Self::Custom => "set.search.index.scope.custom",
        }
    }
}

pub const MAX_INDEX_ROOTS: usize = 16;

/// 自定义索引根的输入校验错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexRootsError {
    Empty,
    NotAbsolute,
    Unc,
    TooMany,
}

impl IndexRootsError {
    pub fn text_key(self) -> &'static str {
        match self {
            Self::Empty => "set.search.index.roots_err.empty",
            Self::NotAbsolute => "set.search.index.roots_err.not_absolute",
            Self::Unc => "set.search.index.roots_err.unc",
            Self::TooMany => "set.search.index.roots_err.too_many",
        }
    }
}

/// 解析 `;` 分隔的自定义根：trim、去空、拒绝 UNC / 相对路径、大小写不敏感去重、
/// 最多 [`MAX_INDEX_ROOTS`] 项。路径中的 `;` 不支持（与 sidecar 既有分隔口径一致）。
pub fn parse_index_roots(raw: &str) -> Result<Vec<String>, IndexRootsError> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if part.starts_with("\\\\") || part.starts_with("//") {
            return Err(IndexRootsError::Unc);
        }
        if !std::path::Path::new(part).is_absolute() {
            return Err(IndexRootsError::NotAbsolute);
        }
        let key = part
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        if seen.insert(key) {
            out.push(part.to_string());
        }
        if out.len() > MAX_INDEX_ROOTS {
            return Err(IndexRootsError::TooMany);
        }
    }
    if out.is_empty() {
        Err(IndexRootsError::Empty)
    } else {
        Ok(out)
    }
}
```

> 宿主只做“绝对路径 / UNC / 数量”校验；盘类型（`DRIVE_REMOTE`）由 sidecar 的 `normalize_roots` 终检，避免给 `dd-gui` 增加 `Win32_Storage_FileSystem` feature。映射网络盘在 UI 可能通过校验但会被 sidecar 丢弃；若全部丢弃，sidecar 回落默认范围（§3.4）。

### 4.2 `crates/dd-gui/src/settings.rs`

> `settings.rs` 顶部已有 `pub use search::*;`（约 `:30`），`IndexScope` / `MAX_INDEX_ROOTS` 直接可用，无需新增 import。

**① 字段**（`inline_file_search` 附近）：

```rust
    /// 本地索引扫描范围（2026-12-08）。默认桌面 / 文档 / 下载。
    pub index_scope: IndexScope,
    /// 自定义索引根（仅 `IndexScope::Custom` 使用）；JSON 存数组，注入 sidecar 时 `;` 分隔。
    pub index_roots: Vec<String>,
```

**② `Default`**：

```rust
            index_scope: IndexScope::Default,
            index_roots: Vec::new(),
```

**③ `known_keys`** 追加：

```rust
            "index_scope",
            "index_roots",
```

**④ `parse_json`**（`inline_file_search` 之后；若同批实施 Everything 开关方案，则放在 `file_search_use_everything` 解析之后）：

```rust
        if let Some(scope) = v.get("index_scope").and_then(|x| x.as_str()) {
            if let Some(scope) = IndexScope::parse(scope) {
                s.index_scope = scope;
            }
        }
        if let Some(arr) = v.get("index_roots").and_then(|x| x.as_array()) {
            s.index_roots = arr
                .iter()
                .filter_map(|x| x.as_str())
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .take(MAX_INDEX_ROOTS)
                .map(str::to_string)
                .collect();
        }
```

**⑤ `to_json_string`**：

```rust
            "index_scope": self.index_scope.as_str(),
            "index_roots": self.index_roots,
```

**⑥ 新增 `ext_settings_with_index_scope`**（放在 `search_engines_env` 附近；`BTreeMap` 已在文件顶部导入）：

```rust
    /// 返回带文件搜索索引范围覆盖的 ext_settings 副本。
    ///
    /// 只影响聚合/复热注入，不写回用户持久化的 `ext_settings`；`INDEX_SCOPE` /
    /// `INDEX_ROOTS` 由本设置页独占，覆盖同名扩展配置。
    pub fn ext_settings_with_index_scope(
        &self,
    ) -> BTreeMap<String, BTreeMap<String, String>> {
        let mut cfg = self.ext_settings.clone();
        let entry = cfg
            .entry("com.ddrun.filesearch".to_string())
            .or_default();
        // 用户手改 ext_settings 可能留下 index_scope / Index_Roots 等大小写变体；
        // 它们与 canonical 键映射到同一个 DD_EXT_CFG_* 变量，后写入者会覆盖。
        // 设置页独占这两个键：先清掉所有大小写变体，再写 canonical。
        entry.retain(|k, _| {
            !k.eq_ignore_ascii_case("INDEX_SCOPE") && !k.eq_ignore_ascii_case("INDEX_ROOTS")
        });
        entry.insert(
            "INDEX_SCOPE".to_string(),
            self.index_scope.as_str().to_string(),
        );
        entry.insert(
            "INDEX_ROOTS".to_string(),
            if self.index_scope == IndexScope::Custom {
                self.index_roots.join(";")
            } else {
                String::new()
            },
        );
        cfg
    }
```

**⑦ 单测**：`settings/tests.rs` 增加 §6 的用例。

### 4.3 `crates/dd-gui/src/app/mod.rs`

**① `SettingsDraft` 字段**（`engine_add_err` 附近）：

```rust
    /// 索引范围下拉的“待应用”选择（Custom 需点「应用」才写入 settings）。
    pub(crate) index_scope_ui: crate::settings::IndexScope,
    /// 自定义索引根输入缓冲（`; ` 连接，仅 UI 使用）。
    pub(crate) index_roots_buf: String,
    /// 自定义索引根校验错误（None = 无错误）。
    pub(crate) index_roots_err: Option<crate::settings::IndexRootsError>,
```

**② 初始化**（必须在整个 `Self { ... }` 结构体字面量**之前**算好；`draft:` 字段内部不能插入 `let` 语句）：

```rust
        // 在 Self { ... } 之前（warm_capacity 之后）：
        let index_scope_ui = settings.index_scope;
        let index_roots_buf = settings.index_roots.join("; ");
```

然后在 `draft: SettingsDraft { ... }` 字面量中：

```rust
                index_scope_ui,
                index_roots_buf,
                index_roots_err: None,
```

### 4.4 `crates/dd-gui/src/ui/settings_view.rs`

Search 分类（约 `:403`）改为：

```rust
            SettingsCategory::Search => {
                self.draw_search_behavior_card(ui, &p);
                ui.add_space(theme::SETTINGS_CARD_GAP); // S-10：卡片间距 12
                self.draw_index_scope_card(ui, &p);
                ui.add_space(theme::SETTINGS_CARD_GAP);
                self.draw_search_engine_card(ui, &p, &ctx);
                // N20：搜索历史卡（记录开关 + 清空）。
                ui.add_space(8.0);
                self.draw_history_card(ui, &p);
            }
```

> 若现有间距常量不是 `SETTINGS_CARD_GAP`，沿用该分支已有常量；关键是新增卡前后各一个卡间距。

### 4.5 `crates/dd-gui/src/ui/settings_view/search.rs`

新增 `draw_index_scope_card`（放在 `draw_search_behavior_card` 之后）：

```rust
    /// 搜索栏：「索引范围」卡（2026-12-08）。
    /// 三个预设档选择即生效；Custom 只展开编辑器，点「应用」且校验通过才生效。
    pub(super) fn draw_index_scope_card(&mut self, ui: &mut egui::Ui, p: &theme::Palette) {
        use crate::settings::IndexScope;

        let lang = self.view.lang_effective;
        let active = self.draft.settings.index_scope;
        let ui_scope = self.draft.index_scope_ui;
        let labels: Vec<&str> = IndexScope::ALL
            .iter()
            .map(|s| crate::text::t(lang, s.name_key()))
            .collect();
        let selected = IndexScope::ALL
            .iter()
            .position(|s| *s == ui_scope)
            .unwrap_or(0);

        // 闭包内要 &mut draft.index_roots_buf；文本先取出，避免在闭包里再借 &self。
        let apply_label = self.tr("set.search.index.apply");
        let roots_hint = self.tr("set.search.index.roots_hint");
        let roots_note = self.tr("set.search.index.roots_note");
        let pending_text = self.tr("set.search.index.pending");

        let mut picked: Option<IndexScope> = None;
        let mut apply_clicked = false;

        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            // ── 行 1：标题/描述 + 范围下拉 ──
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                ui.add_space(12.0);
                let combo_w = 260.0;
                let left_w = (ui.available_width() - combo_w - 16.0).max(160.0);
                // 本卡描述比行为卡长（含全盘上限提示），行高留 72 避免英文三行被裁。
                let row_h = 72.0;
                ui.allocate_ui(egui::vec2(left_w, row_h), |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_height(row_h);
                        ui.label(
                            egui::RichText::new(crate::text::t(lang, "set.search.index.name"))
                                .size(14.0)
                                .line_height(Some(20.0))
                                .font(crate::theme::semibold(14.0))
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(crate::text::t(lang, "set.search.index.desc"))
                                    .size(12.0)
                                    .line_height(Some(16.0))
                                    .color(p.text3),
                            )
                            .wrap(),
                        );
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_H;
                    if let Some(idx) =
                        draw_fluent_dropdown(ui, selected, &labels, combo_w, p, true)
                    {
                        picked = IndexScope::ALL.get(idx).copied();
                    }
                });
            });

            // ── 行 2：自定义目录（仅 UI 选中 Custom 时展开）──
            if ui_scope == IndexScope::Custom {
                card.add_space(8.0);
                card.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(CARD_ICON + 12.0);
                    let btn_w = fluent_button_width(ui, apply_label, CONTROL_H);
                    let input_w = (ui.available_width() - btn_w - 8.0).max(160.0);
                    draw_fluent_textbox(
                        ui,
                        input_w,
                        "dd-index-roots",
                        &mut self.draft.index_roots_buf,
                        roots_hint,
                        p,
                    );
                    if fluent_button(ui, apply_label, p) {
                        apply_clicked = true;
                    }
                });
                if let Some(err) = self.draft.index_roots_err {
                    card.horizontal(|ui| {
                        ui.add_space(CARD_ICON + 12.0);
                        ui.label(
                            egui::RichText::new(crate::text::t(lang, err.text_key()))
                                .size(12.0)
                                .color(p.danger_text),
                        );
                    });
                } else if active != IndexScope::Custom {
                    card.horizontal(|ui| {
                        ui.add_space(CARD_ICON + 12.0);
                        ui.label(
                            egui::RichText::new(pending_text)
                            .size(12.0)
                            .color(p.text4),
                        );
                    });
                }
                card.add_space(4.0);
                card.horizontal(|ui| {
                    ui.add_space(CARD_ICON + 12.0);
                    ui.label(
                        egui::RichText::new(roots_note)
                            .size(11.0)
                            .color(p.text4),
                    );
                });
            }
        });

        // 下拉：预设立即生效；Custom 只切 UI 待应用状态。
        // 同一帧若既改下拉又点应用（极少数键盘/鼠标组合），以「应用」为准。
        if apply_clicked {
            match crate::settings::parse_index_roots(&self.draft.index_roots_buf) {
                Ok(roots) => {
                    self.draft.index_scope_ui = IndexScope::Custom;
                    self.draft.index_roots_err = None;
                    self.apply_index_scope(ui.ctx(), IndexScope::Custom, roots);
                }
                Err(err) => {
                    self.draft.index_roots_err = Some(err);
                }
            }
        } else if let Some(scope) = picked {
            self.draft.index_scope_ui = scope;
            self.draft.index_roots_err = None;
            if scope != IndexScope::Custom {
                self.apply_index_scope(ui.ctx(), scope, Vec::new());
            }
        }
    }
```

说明：

- `draw_fluent_textbox` 的 id 必须全页唯一：固定 `"dd-index-roots"`。
- `active != Custom` 且 UI 选中 Custom 时显示「点击应用后生效」；已生效 Custom 时不再显示。
- 错误行使用 `p.danger_text`（Fluent 报错口径，同搜索引擎卡）。
- 不用 `ui.ctx()` 在闭包内调 `apply_*`，避免 `&mut self` 冲突；闭包只收集 `picked` / `apply_clicked`。
- 下拉宽度 260 需能容纳最长英文档位；若实际金图仍溢出，可再调至 280，不改变布局结构。

### 4.6 `crates/dd-gui/src/text.rs`

新增键（中文 / 英文各一组；插在 `set.search.inline_files.*` 之后）：

| 键 | 中文 | 英文 |
|---|---|---|
| `set.search.index.name` | 索引范围 | Index scope |
| `set.search.index.desc` | 内置索引在 Everything 不可用时使用；全盘档跳过系统目录，受 3 万条全局上限，可能只覆盖部分目录。 | Used when Everything is unavailable; the all-drives option skips system folders and shares a 30,000-entry global cap, so coverage may be partial. |
| `set.search.index.scope.default` | 默认（桌面 / 文档 / 下载） | Default (Desktop / Documents / Downloads) |
| `set.search.index.scope.home` | 用户目录 | User profile |
| `set.search.index.scope.all_fixed` | 所有本地固定盘 | All local fixed drives |
| `set.search.index.scope.custom` | 自定义目录 | Custom folders |
| `set.search.index.roots_hint` | 例如 C:\Work; D:\Projects | e.g. C:\Work; D:\Projects |
| `set.search.index.roots_note` | 不存在 / 非目录 / 不可读的目录会被忽略；全部无效时回落默认。 | Missing, non-folder or unreadable folders are ignored; if none are usable, the default scope is used. |
| `set.search.index.apply` | 应用 | Apply |
| `set.search.index.pending` | 点击应用后生效 | Apply to take effect |
| `set.search.index.roots_err.empty` | 请输入至少一个目录 | Enter at least one folder |
| `set.search.index.roots_err.not_absolute` | 仅支持绝对路径，例如 C:\Work | Use absolute paths, e.g. C:\Work |
| `set.search.index.roots_err.unc` | 不支持网络路径 | Network paths are not supported |
| `set.search.index.roots_err.too_many` | 最多 16 个目录 | Up to 16 folders |

> `set.search.index.desc` 已包含「全盘仍受 3 万条上限、可能只覆盖部分目录」；不再额外加 tooltip；若卡面高度受限，可把后半句移到 `scope.all_fixed` 的 tooltip，但必须保留至少一处可见说明。

### 4.7 `crates/dd-gui/src/app/keys/settings_actions.rs`

**① 新增 `apply_index_scope`**（放在 `apply_inline_file_search` 之后）：

```rust
    /// 索引范围变更（2026-12-08）：落盘 + 池快照注入 + 驱逐 sidecar + 脏标记。
    /// 预设档传 `Vec::new()`；Custom 传已校验的绝对路径。
    pub(crate) fn apply_index_scope(
        &mut self,
        ctx: &egui::Context,
        scope: crate::settings::IndexScope,
        roots: Vec<String>,
    ) {
        let root_count = roots.len();
        let roots_changed = scope == crate::settings::IndexScope::Custom
            && self.draft.settings.index_roots != roots;
        if self.draft.settings.index_scope == scope && !roots_changed {
            self.draft.index_scope_ui = scope;
            return;
        }
        self.draft.settings.index_scope = scope;
        if scope == crate::settings::IndexScope::Custom {
            self.draft.settings.index_roots = roots;
            self.draft.index_roots_buf = self.draft.settings.index_roots.join("; ");
        }
        self.draft.index_scope_ui = scope;
        self.draft.index_roots_err = None;
        self.mark_filesearch_runtime_changed(ctx);
        log::debug!(
            "[dd-gui] 索引范围变更：scope={} roots={}（离开设置页后重建）",
            scope.as_str(),
            root_count
        );
    }
```

**② 新增公共收口**（供开关方案与本方案共用）：

```rust
    /// 文件搜索运行期配置变更的公共尾部：池快照注入 → 驱逐 warm → 清内联 →
    /// 落盘 → 置脏。`apply_file_search_use_everything` 与 `apply_index_scope` 共用。
    fn mark_filesearch_runtime_changed(&mut self, ctx: &egui::Context) {
        self.inject_filesearch_index_on_pool();
        // 若已实现 Everything 开关方案，这里同时调用其
        // `inject_filesearch_runtime_env_on_pool()`（注入 DDRUN_DISABLE_EVERYTHING）。
        self.evict_warm(FILE_SEARCH_EXT_ID);
        self.pool.inline_files.reset_for_aggregation();
        self.view.stack.root_mut().list.clear_inline_items();
        self.save_settings_with_feedback();
        self.draft.engines_dirty = true;
        ctx.request_repaint();
    }
```

**③ 新增 `inject_filesearch_index_on_pool`**：

```rust
    /// 把当前索引范围写进池内清单快照；Meta/Full 覆盖 pool.exts 后都要补一次，
    /// 否则复热会回到扫描时的旧范围。
    pub(crate) fn inject_filesearch_index_on_pool(&mut self) {
        let cfg = self.draft.settings.ext_settings_with_index_scope();
        crate::aggregator::inject_ext_settings(&mut self.pool.exts, &cfg);
    }
```

**④ `restart_aggregation`**（`:826`）：

```rust
            self.draft.settings.ext_settings_with_index_scope(),
```

替换 `self.draft.settings.ext_settings.clone()`。

**⑤ 导入 / 恢复后同步 UI 缓冲**：`apply_imported_settings` 的 `self.draft.settings = imported;` 之后：

```rust
        self.draft.index_scope_ui = self.draft.settings.index_scope;
        self.draft.index_roots_buf = self.draft.settings.index_roots.join("; ");
        self.draft.index_roots_err = None;
```

**⑥ 开关方案联动**：若 `apply_file_search_use_everything` 已存在，把其“驱逐/清内联/落盘/脏标记”尾部替换为 `self.mark_filesearch_runtime_changed(ctx);`；其函数开头仍写 `DDRUN_DISABLE_EVERYTHING` 相关设置，不经过索引范围通道。

### 4.8 `crates/dd-gui/src/app/aggregate_job.rs`

在 `apply_aggregate_meta` 的 `self.pool.exts = meta.exts;`（约 `:231`）与 `apply_aggregate_full` 的 `self.pool.exts = payload.exts;`（约 `:445`）之后各补：

```rust
        self.inject_filesearch_index_on_pool();
```

> 若开关方案已在这两处调用 `inject_filesearch_runtime_env_on_pool()`，两个调用并存即可；前者注入 `DD_EXT_CFG_INDEX_*`，后者注入 `DDRUN_DISABLE_EVERYTHING`，互不覆盖。也可把两者合并为一个 `inject_filesearch_runtime_env_on_pool()`，但本方案不强制，保持两份方案可独立实施。

`spawn_aggregation` 签名**不变**；冷启动 / 重聚合已经通过传入的 `ext_settings` 注入索引配置。

同时修正 `spawn_aggregation` 的 doc 注释（约 `:103`）：原文「回传的 `exts` 已含注入」对 **Meta** 不成立（Meta 在 `inject_ext_settings` 之前发送）。改为「Meta 为扫描原样；Full / 复热 `exts` 已含注入；宿主在 `apply_aggregate_meta` / `apply_aggregate_full` 赋值 `pool.exts` 后补 `inject_filesearch_index_on_pool()`」。

### 4.9 `crates/dd-gui/src/main.rs`

`:177`：

```rust
            let ext_settings = settings.ext_settings_with_index_scope();
```

其余不变。

### 4.10 `crates/dd-ext/src/search_index.rs`

**① 常量**（`DRIVE_REMOTE` 附近）：

```rust
/// Windows `GetDriveTypeW` 的 `DRIVE_FIXED`。
#[cfg(windows)]
const DRIVE_FIXED: u32 = 3;
```

**② 枚举 / 解析 / 固定盘 / 根解析**：按 §3.4 代码插入 `parse_scope`、`resolve_scope_roots`、`resolve_scope_roots_with`、`default_roots`、`fixed_drive_roots`、`retain_readable_roots`。

**③ `config_from_pairs_impl`**：把原 `let roots = parse_roots(...)` 替换为 §3.4 的 `scope` + `resolve_scope_roots` + 日志；同时把 `let excludes = parse_excludes(...)` 改为 `let raw_excludes = ...; let mut excludes = parse_excludes(raw_excludes);`，并在 `scope == AllFixed` 且未显式 `none` 时调用 `append_all_fixed_system_excludes(&mut excludes)`。`Config` 字段不变。

**④ `scope_sig` 注释**：把「实际存在且被接受的根」补一句「根集合由 `INDEX_SCOPE` 解析后得到；范围变化自然改变签名」。函数体不改。

**⑤ 既有单测**：`Legacy` 分支保持原行为，既有 `config_from_pairs` 测试无需改期望；新增 §6 用例。

### 4.11 文档与索引（实施时）

- `docs/search-file.md`（v3.18 → **v3.19**，2026-12-08）：
  - 头部版本 / 最后更新；§8 版本沿革新增 v3.19 行；
  - 顶部本地索引回落 bullet（约 `:18`）：`DDRUN_INDEX_*` 后补「设置页可选默认 / 用户目录 / 所有固定盘 / 自定义；env 仍作为手工 / 独立运行入口」；
  - §11.3：补四档根表、`AllFixed` 固定盘枚举 / 5 个系统目录默认排除 / 全局 3 万条可能只覆盖部分、`Custom` 过滤不存在 / 非目录并排序、`Default` / `Home` / `Legacy` 语义；
  - §11.6：新增 `DD_EXT_CFG_INDEX_SCOPE` / `DDRUN_INDEX_SCOPE` 行；`ROOTS` 行注明仅 `Custom` 使用；表头「sidecar 启动时读取，修改后重启 dd-run 生效」改为「sidecar 启动时读取；设置页变更离开设置页驱逐重聚合生效；外部 env 修改仍重启 dd-run」；
  - §11.8：从「首版不做」**移除「设置页 UI」**；「全盘索引」改为「MFT / 全量全盘索引（`AllFixed` 仍受深度 4 / 3 万条）」；补「`AllFixed` 默认跳过系统目录、仍可能只覆盖部分盘」；
  - §11.9：测试矩阵补 scope 用例；§11.10 可选补 `AllFixed` 真机耗时。
- `docs/search.md`（v1.5 → **v1.6**，2026-12-08）：
  - 头部版本；
  - `:10` / `:12`：默认三根改为「默认三根，可在设置页改为用户目录 / 所有本地固定盘 / 自定义」；
  - `:40` 根页内联：Everything 不可用但本地索引可用时仍可显示；首次构建期不出现；扩展禁用 / 未信任时隐藏；
  - 环境变量表 `:79–84`：新增 `DDRUN_INDEX_SCOPE`（手工 / 独立运行；设置页优先）；`:86` 注「设置页变更离开设置页生效；外部 env 修改仍重启」；
  - `:108` / `:130` / `:135`：范围改为「默认三根，可配置」，不再写死三根。
- `docs/user-feature-importance-overview.md:74`：把「仅桌面 / 文档 / 下载」改为「默认三根，范围可配置」。
- `README.md:85-86` / `README.zh-CN.md:85-86`：文档版本链接 `search-file.md v3.18 → v3.19`、`search.md v1.5 → v1.6`。
- `docs/file-search-everything-switch-plan-2026-12-07.md` §8 风险 4：把「范围沿用既有 `DDRUN_INDEX_*` 文档」改为「范围由索引范围方案承接，设置页可配；env 仅手工 / 独立运行」。
- `CHANGELOG.md`：新增条目（范围设置、缓存重建、无协议 / 依赖改动）。
- `docs/implementation.md`：实施沿革新增 2026-12-08 行（范围 UI、`DD_EXT_CFG_INDEX_*` 注入、测试 / 金图；无协议 / 依赖）。
- `docs/INDEX.md`：登记本文；更新 `search-file.md`（v3.19 + 行数）、`search.md`（v1.6 + 行数）；`README` 版本不登记。

---

## 5. 行为矩阵

| 场景 | 期望 |
|---|---|
| 旧配置无 `index_scope` | `Default`；桌面 / 文档 / 下载；缓存签名与旧版默认一致（可复用） |
| 选「用户目录」 | 根 = `%USERPROFILE%`；缓存签名变化；首次构建可能较慢；仍受 3 万条 / 深度 4 |
| 选「所有本地固定盘」 | 只枚举 `DRIVE_FIXED`；网络盘 / 可移动盘 / 光驱不进入；固定盘根 `read_dir` 过滤不可读盘；默认跳过 `Windows` / `Windows.old` / `Program Files` / `Program Files (x86)` / `ProgramData`；固定盘按盘符升序、全局 3 万条先到先得，可能只覆盖部分盘 / 目录；缓存签名变化 |
| 选「自定义」输入 `C:\Work; D:\Projects` | 两个根；trim、大小写 / 斜杠 / 尾分隔符归一后去重；sidecar 过滤不存在 / 非目录后排序；应用后重建 |
| 自定义输入相对路径 | 错误 `not_absolute`；不落盘、不驱逐 sidecar |
| 自定义输入 `\\server\share` | 错误 `unc`；不落盘 |
| 自定义输入 17 个 | 错误 `too_many`；不落盘 |
| 自定义全部是映射网络盘 `Z:\` | 宿主通过（绝对路径），sidecar `normalize_roots` 丢弃 → 根空 → 回落默认；日志记录跳过 |
| 自定义包含不存在的 `C:\Typo` + 有效的 `C:\Work` | 仅 `C:\Work` 生效；sidecar 日志记录忽略；不进入 `incomplete` |
| 自定义全部不存在 / 全是文件 / 全部不可读 | sidecar `read_dir` 全部失败 → 回落默认三根；UI 文案已注明 |
| 自定义 `C:\Work` 与 `C:\Work\` 与 `C:/Work` | 宿主按归一键去重为 1 项；不出现「UI 2 项、sidecar 1 项」 |
| 自定义父根与子根并存 | sidecar `normalize_roots` 丢弃嵌套子根；UI 不报错；文档说明 |
| 自定义为空点应用 | 错误 `empty`；不落盘 |
| 切到非 Custom | 保留 `index_roots` 供切回；env 的 `INDEX_ROOTS` 为空；sidecar 按新 scope |
| 范围变化 + Everything 可用 | 新 sidecar 仍优先 Everything，不扫描；范围在回落时生效 |
| 范围变化 + Everything 不可用 | 新 sidecar 按新范围构建；旧缓存签名不命中 |
| Meta/Full 覆盖 `pool.exts` | 赋值后立即 `inject_filesearch_index_on_pool()`，复热不回旧范围 |
| 导入备份带 `index_scope=custom` | 设置、下拉、输入缓冲同步；下次聚合生效 |
| 首次构建期根页内联 | 按既有口径不出现；改变查询后恢复；本方案不额外修 |

---

## 6. 测试与门禁

### 6.1 单测

`crates/dd-gui/src/settings/tests.rs`：

- `index_scope_default_and_parse`：默认 `Default`；`parse_json("{}")` → `Default`；`"home"` / `"HOME"` / `" All_Fixed "` / `"custom"` 往返；非法值 → `Default`。
- `index_roots_roundtrip_and_compat`：数组往返；缺失 → 空；超过 16 项截断（parse 路径）或保持（config 手写路径）。
- `parse_index_roots_validation`：`;` 分隔、trim、去重（大小写 / `/` / 尾分隔符归一）、空 / 相对 / UNC / 17 项错误。**涉及 `C:\` 绝对路径的用例标 `#[cfg(windows)]`**，否则 Linux CI 会把 `C:\Work` 判成相对路径。
- `parse_index_roots_keeps_order`：去重后保持首次出现顺序，供 UI 展示；sidecar 会再排序（同样标 `#[cfg(windows)]`）。
- `ext_settings_with_index_scope_overrides`：默认 scope 时 `INDEX_ROOTS == ""`；Custom 时等于 join；AllFixed 也发送空；不修改原 `ext_settings`；用户 `ext_settings` 里已有 `index_scope` / `Index_Roots` 大小写变体时，输出只保留 canonical `INDEX_SCOPE` / `INDEX_ROOTS`（避免同映射变量被后写入者覆盖）。

`crates/dd-gui/src/aggregator`：

- `inject_ext_settings` 既有测试已覆盖键映射；新增一条断言 `INDEX_SCOPE` → `DD_EXT_CFG_INDEX_SCOPE`、`INDEX_ROOTS` → `DD_EXT_CFG_INDEX_ROOTS`。

`crates/dd-ext/src/search_index.rs` 测试：

- `parse_scope_values`：`default/home/all_fixed/custom/None`；大小写与首尾空白（` HOME `）等价；未知值 → `Legacy`。
- `resolve_scope_roots_with`（**用 `TempDir` + `known(home)` 构造绝对路径，不要用 `/home`、`/tmp` 这类 Unix 字面量**；Windows 上它们不是绝对路径，会被 `normalize_roots` 丢弃）：
  - `Default` = 注入的桌面/文档/下载；
  - `Home` = 注入 home；home 为空 / 非目录 / 不可读 / 被拒绝 → 默认；
  - `AllFixed` = 注入 fixed 列表；fixed 为空 / 全部 `read_dir` 失败 → 默认；部分不可读 → 仅保留可读盘；
  - `Custom` = 注入绝对路径；空/非法 / 全不存在 / 全文件 / 全不可读 → 默认；部分无效 → 仅保留可 `read_dir` 的目录；结果按 `root_key` 排序；
  - `Legacy` 保持旧 `DDRUN_INDEX_ROOTS` 行为。
- `config_from_pairs_scope_precedence`：`DD_EXT_CFG_INDEX_SCOPE` 优先于 `DDRUN_INDEX_SCOPE`；`custom` 优先于 `DDRUN_INDEX_ROOTS`；无 scope 时 `Legacy` 仍读 `DDRUN_INDEX_ROOTS`。
- `config_from_pairs_custom_scope_uses_custom_roots`：`INDEX_SCOPE=custom` + `INDEX_ROOTS=<TempDir>` 时根等于 `temp.path().to_path_buf()`；**不要用 `canonicalize()` 比较**（Windows 会返回 `\\?\` 扩展前缀，而 sidecar 保留输入路径）。
- `config_from_pairs_all_fixed_ignores_custom_roots`：`INDEX_SCOPE=all_fixed` + `INDEX_ROOTS=D:\Custom` 时根来自固定盘，不来自 `INDEX_ROOTS`；系统目录排除已追加。
- `custom_roots_are_deterministic`：同一组根乱序输入，`scope_sig` 与解析后根顺序一致（排序后），缓存可安全复用。
- `scope_sig_changes_when_roots_change`：根从 A 改 B，签名不同（用临时目录，不读真实桌面）。
- `all_fixed_appends_system_excludes`：默认排除表 + 5 项系统目录；自定义 `none` 时不追加；已有同名项不重复；用户排除已满 32 项时系统目录仍追加（最终最多 37 项，用户项不被挤出）。
- `fixed_drive_roots` 只做 `#[cfg(windows)]` 冒烟（不空即可，允许 CI 无固定盘时跳过）。

### 6.2 门禁

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p dd-gui --lib settings::tests
cargo test -p dd-gui --lib aggregator::tests
cargo test -p dd-ext --bin dd-ext-search
cargo test --workspace
```

金图：

```powershell
$env:UPDATE_SNAPSHOTS=1; cargo test -p dd-gui --lib snapshot_settings_search -- --ignored
```

受影响金图仅 `settings_search.png`（Search 分类新增卡，纵向位移）；`high_contrast_settings` 属 General 分类，不受影响。

### 6.3 真机

1. 默认启动：搜索设置出现「索引范围」，默认档；`config.json` 无字段时行为与旧版一致。
2. 关闭 Everything（或退出 Everything）→ 切「用户目录」→ 离开设置页 → 文件页出现构建骨架 → 结果覆盖用户目录；日志 `scope=home`。
3. 切「所有本地固定盘」→ 只出现固定盘结果；网络盘 / U 盘不出现；达到 3 万条出现既有截断提示。
4. 自定义 `C:\Work; D:\Projects` → 应用 → 两目录可搜；输入相对路径 / UNC / 17 项 → 错误且不生效。
5. 自定义 `C:\Typo; C:\Work` → 只 `C:\Work` 可搜；`C:\Typo` 不导致整页失败；全部改成不存在路径 → 回落默认三根。
6. 切回默认 → 默认三根结果恢复；缓存签名变化，重建一次。
7. Everything 可用时切范围 → 结果仍走 Everything；退出 Everything 后新范围生效。
8. 重启 dd-run → 范围与自定义路径保持；导入备份 / 备份环恢复 → 范围与路径恢复。
9. `AllFixed` 真机：确认 `C:\Windows` / `Program Files` 被跳过；若 `C:` 先耗尽 3 万条，记录截断提示并确认 UI 已提示「可能只覆盖部分盘」。

---

## 7. 风险与边界

| 风险 | 处置 |
|---|---|
| 全盘索引仍只有 3 万条全局上限，可能只覆盖部分盘 / 目录 | 卡片描述明确「全盘跳过系统目录、受 3 万条全局上限、可能只覆盖部分目录」；截断提示沿用既有项；建议优先用户目录 / 自定义 |
| 用户目录含 AppData，构建慢 | 描述提示“可能较慢”；不自动排除 AppData（保持可预期）；可改用自定义目录 |
| 映射网络盘通过宿主校验 | sidecar `normalize_roots` 终检；全部丢弃时回落默认；日志只记事件不记路径 |
| 路径含 `;` | 明确不支持（与 sidecar 分隔口径一致）；文档提示 |
| 切范围导致重建 | 预期行为；`scope_sig` 保证不读旧缓存；首次构建期内联按既有边界 |
| 与 Everything 开关同时改 | 两条 env 通道独立；公共收口只做一次驱逐/清内联/置脏 |
| 用户在设置页选 Custom 但未应用 | 不改变已生效范围；下拉/编辑器状态仅 UI 待应用 |
| `ext_settings` 同名键被用户手改 | 设置页独占覆盖；文档注明 `INDEX_SCOPE` / `INDEX_ROOTS` 由 UI 管理 |
| `GetLogicalDrives` 失败 / 无固定盘 | 回落默认三根 |
| `AllFixed` 按盘符升序，`C:` 可能先耗尽 3 万条 | 明确「全局先到先得、可能只覆盖部分盘」；不做按盘配额；需要可控覆盖时用用户目录 / 自定义 |
| `AllFixed` 某个固定盘根不可读 | `read_dir` 过滤该盘；其余盘继续；全部不可读回落默认；不再因一个锁盘让整份索引 `incomplete` / 不写缓存 |
| `AllFixed` 无盘符挂载卷 / 存储池 | 只枚举 `GetLogicalDrives` 的盘符根；无盘符卷不覆盖；文档注明「所有本地固定盘 = 有盘符的固定盘」 |
| `AllFixed` 会进入 `C:\Users\...\AppData` | 受深度 4 / 3 万条限制，可能挤占预算；不自动排除 AppData；建议用户目录 / 自定义 |
| 系统目录按名字排除，误伤同名业务目录 | 只对 `AllFixed` 生效；Custom 不受影响；文档注明按目录名匹配 |
| 用户自定义排除已满 32 项 | 系统目录仍追加，最终最多 37 项；用户项不被挤出；`parse_excludes` 仍限制用户输入 32 项 |
| 自定义目录拼错 / 指向文件 / 不可读 | sidecar `read_dir` 过滤；部分有效只搜有效；全部无效回落默认；UI 文案提示 |
| 默认 / 用户目录被重定向到 UNC | `normalize_roots` 全部拒绝 → `Config.roots` 为空 → 本地索引不可用；用 Custom 指向本地目录 |
| 自定义写 `%USERPROFILE%` | 不做环境变量展开；只接受绝对路径（sidecar 另支持 `~`，宿主 UI 不接受）；错误提示用 `not_absolute` |
| UI 卡描述 + 自定义提示可能增高 | `row_h=72` 只约束首行；自定义行按内容增高；金图复核；必要时拆 `roots_note` |
| 文档仍写「仅三根 / 设置页 UI 不做」 | §4.11 已列出 `search-file.md` / `search.md` / README / INDEX / implementation 的精确回写点 |
| `dd-gui` 不判断盘类型 | 宿主只做语法校验；盘类型由 sidecar 判断；不为一个设置给 GUI 加 Windows feature |

---

## 8. 实施顺序

1. **纯逻辑**：`settings/search.rs` 的 `IndexScope` / `parse_index_roots` / `ext_settings_with_index_scope` + 单测。
2. **持久化**：`settings.rs` 字段、Default、known_keys、parse_json、to_json_string + 单测。
3. **sidecar**：`search_index.rs` 的 `IndexScope` / `parse_scope` / `resolve_scope_roots*` / `fixed_drive_roots` + 单测；`Legacy` 回归。
4. **宿主接线**：`main.rs`、`settings_actions.rs::restart_aggregation` 改用 `ext_settings_with_index_scope()`。
5. **运行期**：`settings_actions.rs` 的 `apply_index_scope` / `inject_filesearch_index_on_pool` / `mark_filesearch_runtime_changed`；`aggregate_job.rs` 两处补注入。
6. **UI**：`SettingsDraft` 字段/初始化、`draw_index_scope_card`、Search 分类插入、文案、导入同步。
7. **金图 / 真机**：`settings_search.png` 回写；§6.3 走查。
8. **文档**：`search-file.md` / `search.md` / 功能总览 / README 版本 / 开关方案风险行 / CHANGELOG / implementation / INDEX；最后跑 `docscan`。

若与 Everything 开关方案同批实施，顺序建议：开关方案 1–4 → 本方案 1–3 → 合并运行期收口（§4.7）→ UI 两张卡 → 一次金图/真机，避免两次驱逐与两次金图。

---

## 9. 完成判定

- [x] 设置页出现「索引范围」卡，四档可选；中英文案完整。（UIA 树实测：卡内标题/说明/下拉/四选项俱全；文案键各有中英两份）
- [x] 默认档与旧版行为逐位一致（未显式设置 `DDRUN_INDEX_ROOTS` 时）；旧 `config.json` 缺字段零迁移。（第 3 轮默认档 469 / 95，与修复前基线一致；缺字段由 `index_scope_parse_and_default` 覆盖）
- [x] 用户目录 / 所有固定盘 / 自定义均能生效；自定义格式校验、存在性过滤、全部无效回落默认均符合 §3.4.1。（三档 entries 各异且签名互不相同；校验 / 过滤 / 回落由 `parse_index_roots`、`retain_readable_roots`、`config_from_pairs_*` 单测覆盖；UI 报错行只验了文案键，未目视）
- [x] `AllFixed` 固定盘按盘符升序；系统目录被跳过；全局 3 万条下的「可能只覆盖部分盘」有可见文案，不承诺每盘完整。（`mask=0x54 命中=3`；排 `none` 对照 30 000 截断 vs 带排除 29 022 未截断，证明跳过生效；文案在卡描述内）
- [x] 范围变化后缓存不命中并重建；不返回旧范围结果。（四档实测各得独立 `scope_sig`；日志 `索引范围变更：scope=…（离开设置页后重建）`）
- [x] Meta/Full 后池快照仍是新范围；复热不回旧范围。（`apply_aggregate_meta` / `apply_aggregate_full` 赋值后补 `inject_filesearch_index_on_pool`，单测覆盖；走查期间多次重聚合未回旧范围）
- [x] Everything 开关与索引范围互不覆盖；两种组合行为符合 §3.7。（Everything 运行态下 `all_fixed` 仍 29 022，两侧环境变量各走各的前缀）
- [x] 导入/恢复/重启保持范围与自定义路径。（`index_scope_roundtrip_custom` / 备份保留用例；宿主重启后下拉仍显示 `所有本地固定盘`、`config.json` 保留）
- [x] `cargo fmt` / `clippy -D warnings` / 全量测试 / 金图通过。（前三项绿：`dd-ext` 155 / `dd-gui` **513**（2026-12-08 两笔修复 + 复核补丁后计数；原 509）/ clippy 零告警 / fmt 干净；**金图已回写**——`settings_search.png` 由 `1cceea0` 的 CI 正典重生成（R10，99,347 → 117,391 B，同批另有 general / appearance / extensions / high_contrast 四张光栅漂移图），2026-12-09 CI run `48218627408` 的 `UI snapshots (windows, WARP)` 绿）
- [x] 文档与 INDEX 回写完成，`docscan` 无新增失效链接与行数漂移。（`links OK / counts OK / paths OK / anchors OK`）

---

## 10. 与 Everything 开关方案的实施关系

- **不修改** 开关方案的 `Settings.file_search_use_everything`、`DDRUN_DISABLE_EVERYTHING`、`inject_filesearch_env`、`spawn_aggregation` 签名。
- **共用** `SettingsDraft` / 设置页 Search 分类 / `apply_aggregate_meta` / `apply_aggregate_full` / `evict_warm` / 内联重置这些落点；两份方案各自新增独立函数，互不替代。
- 开关方案的 §3.4 边界已改为「默认三根仍不变；索引范围由本文承接；不引入 MFT 全量索引」，避免“不做根目录 UI”与本文冲突。
- 两方案同批实施时，建议把 `mark_filesearch_runtime_changed` 作为唯一公共尾部；单独实施本方案时，该函数只做索引范围注入与驱逐，不依赖开关方案代码。

---

## 11. 核对记录（2026-12-08）

### 11.1 核对结论

| 核对项 | 结论 | 处置 |
|---|---|---|
| `AllFixed` 直接枚举固定盘 | `C:\Windows` / `Program Files` 不是隐藏项，会先吃掉全局 3 万条预算，其他盘 / 用户目录轮不到 | 增加 5 个系统目录默认排除；同时把「全局上限、可能只覆盖部分目录」写进 §3.1 / UI 文案 / 风险表 |
| `DDRUN_INDEX_ROOTS` 旧用法 | 宿主始终注入 `INDEX_SCOPE`，会覆盖旧 env | 在 R8 / §3.2 / §3.8 明确迁移口径，不再宣称无条件零行为变化 |
| `inject_filesearch_index_on_pool` 可见性 | 被 `aggregate_job.rs`（兄弟模块）调用，私有方法不可见 | 改为 `pub(crate)` |
| UI 行高 / 下拉宽度 | 长描述 + 英文三行可能裁切；最长档位可能溢出 | `row_h=72`、`combo_w=260`，并保留金图复核 |
| `Config` 是否加 `scope` 字段 | 根集合已承载语义，加字段会破坏既有测试构造器 | 不加；`scope_sig` 继续按实际 roots / excludes 计算 |
| `ext_settings` 注入时序 | Meta 在注入前发送，`pool.exts` 是扫描原样 | `apply_aggregate_meta` / `apply_aggregate_full` 赋值后补注入；冷启动 / 重聚合仍走 `spawn_aggregation` 的 `inject_ext_settings` |
| `docscan` | 新方案 4 个相对链接全部可达；无 broken links | 已通过；INDEX 行数同步 |

### 11.2 仍保留的风险

- `AllFixed` 是**全局 3 万条先到先得**，不保证每个固定盘都有结果；这是既有索引上限，不在本方案内改扫描器。
- 系统目录排除按**目录名**匹配，用户自定义的同名目录也会被排除；自定义范围不受影响。
- 宿主不判断 `DRIVE_REMOTE`；映射网络盘由 sidecar 终检并回落默认，UI 可能显示“已应用”但实际回落——文案已注明“网络路径会被忽略”。（补：这道终检在 2026-12-08 修复前**恒真**，`Z:\` 一直被当本地盘接受；修复后判据才真正生效，见 §11.7 第 2 轮）
- `DDRUN_INDEX_ROOTS` 高级用户升级后需改用 Custom；这是设置页权威化的代价。

### 11.3 核对后仍需实施验证

- `AllFixed` 真机：确认 `C:\Windows` / `Program Files` 被跳过，`C:\Users` 与其它固定盘有结果。
- `Custom` 映射网络盘：确认 sidecar 回落默认且日志只记事件。
- 金图 `settings_search.png`：确认新增卡不裁切、英文档位不溢出。

### 11.4 第二轮完善（v1.2）

- **自定义根存在性**：sidecar `Custom` 在 `parse_roots` 后 `retain_readable_roots`（内部 `read_dir`）；部分无效只搜有效，全部无效回落默认；避免拼错 / 不可读目录导致整页 Failed。
- **自定义根排序**：保留输入用于 UI，sidecar 按 `root_key` 排序后扫描，使扫描顺序与 `scope_sig` 的排序一致，避免「重排后缓存签名相同但截断结果不同」。
- **宿主去重归一**：`C:\Work` / `C:\Work\` / `C:/Work` 视为同一项，避免 UI 计数与 sidecar 不一致。
- **`Home` 存在性**：`%USERPROFILE%` 为空 / 非目录 / 不可读 / 被拒绝 → 回落默认；`Default` 保持既有 known-folder 行为。
- **`AllFixed` 顺序**：明确按盘符升序、全局 3 万条先到先得；不做按盘配额，UI / 文档 / 风险表都写「可能只覆盖部分盘」。
- **文档回写补全**：新增 `search-file.md` §11.8 移除「设置页 UI 不做」、`search.md` 环境变量「重启」口径、README 版本、`implementation.md`、开关方案风险行。
- **测试补全**：scope 优先级、`AllFixed` 忽略 `INDEX_ROOTS`、Custom 缺失/文件/排序、Host 归一去重、Home 回落。

### 11.5 第三轮完善（v1.3）

- **`read_dir` 语义统一**：`Home` / `AllFixed` / `Custom` 共用 `retain_readable_roots`，不只判断 `is_dir`；不可读目录也过滤，`read_dir` 只打开根、不遍历内容。
- **`AllFixed` 锁盘降级**：固定盘根也做 `read_dir` 过滤；单个 BitLocker / 权限异常盘不再让整份索引 `incomplete`、不写缓存；全部不可读才回落默认。
- **`spawn_aggregation` doc 修正**：原文「回传的 `exts` 已含注入」对 Meta 不成立（Meta 在 `inject_ext_settings` 之前发送）；改为 Meta 为扫描原样、Meta/Full 赋值 `pool.exts` 后补注入。
- **UI 借用收口**：`draw_index_scope_card` 在闭包外预取 `apply_label` / `roots_hint` / `roots_note` / `pending_text`，避免闭包内 `&mut draft.index_roots_buf` 与 `self.tr(...)` 的借用冲突。
- **日志口径**：`apply_index_scope` 记录本次实际传入的 `roots.len()`（预设档为 0），不再误记旧的 `settings.index_roots` 长度。
- **风险表补全**：固定盘不可读、`AppData` 挤占预算、系统目录名误伤、`%VAR%` 不展开、UI 卡增高等均已列；`AllFixed` 无盘符卷明确不覆盖。

### 11.6 第四轮全面核对（v1.4）

- **`SettingsDraft` 初始化落点**：`app/mod.rs` 中 `draft` 是 `Self { ... }` 字面量字段，字段之间不能插 `let`；`index_scope_ui` / `index_roots_buf` 必须在整个 `Self {` 之前、`warm_capacity` 之后计算，再在 `draft:` 字面量中使用。
- **`apply_index_scope` 移动后取值**：`roots` 在 `if scope == Custom` 中移入 `settings.index_roots`，日志不能再用 `roots.len()`；改为函数开头 `let root_count = roots.len();`，日志用 `root_count`。
- **`AllFixed` 系统排除上限**：去掉 `append_all_fixed_system_excludes` 的 `MAX_EXCLUDE_ITEMS` 截断；用户项仍最多 32，系统目录必须追加，最终最多 37，避免用户填满 32 项时 `AllFixed` 语义失效。
- **`ext_settings` 大小写变体**：用户手改 `ext_settings` 可能留下 `index_scope` / `Index_Roots`；它们与 canonical 键映射到同一个 `DD_EXT_CFG_*` 变量。`ext_settings_with_index_scope` 先 `retain` 掉所有大小写变体，再写 `INDEX_SCOPE` / `INDEX_ROOTS`。
- **测试路径可移植性**：`resolve_scope_roots_with` 测试统一用 `TempDir` + `known(home)` 构造绝对路径，不用 `/home`、`/tmp` 字面量（Windows 上不是绝对路径）；`config_from_pairs_custom_scope_uses_custom_roots` 用 `temp.path().to_path_buf()` 比较，不用 `canonicalize()`（Windows 会带 `\\?\` 前缀）；宿主 `C:\` 路径用例标 `#[cfg(windows)]`。
- **`draw_index_scope_card` 签名**：不需要额外 `ctx` 参数，闭包内只收集 `picked` / `apply_clicked`，闭包外统一用 `ui.ctx()` 调 `apply_index_scope`；Search 分类调用保持 `self.draw_index_scope_card(ui, &p);`。
- **`append` 与 `MAX_EXCLUDE_ITEMS` 文档**：风险表补「用户排除已满 32 项」行，测试补「仍追加 5 项，最终 37」断言；`search-file.md` §11.6 回写时同步「用户项 32 + AllFixed 5」口径。

### 11.7 实施记录（v1.5，2026-12-08）

#### 落地清单（§8 第 1–6 步）

| 步 | 落点 | 内容 |
|---|---|---|
| 1 | `settings/search.rs` | `IndexScope`（`Default`/`Home`/`AllFixed`/`Custom`，`ALL`/`as_str`/`parse`/`name_key`）、`MAX_INDEX_ROOTS = 16`、`IndexRootsError`（Empty / NotAbsolute / Unc / TooMany + `text_key`）、`parse_index_roots`（`;` 分隔、trim、UNC 先行拒绝、绝对路径校验、`/`→`\`、去尾 `\`、小写去重保序、超 16 报错） |
| 2 | `settings.rs` | 两字段 + `Default` + `known_keys` + `parse_json`（缺失 / 类型坏 / 未知 → `Default`；roots 取字符串 + trim + 去空 + `take(16)`）+ `to_json_string`（档位存字符串、roots 存数组，`SCHEMA_VERSION` 不变）；`ext_settings_with_index_scope()`：`retain` 掉所有大小写变体后写 canonical，非 `Custom` 档 `INDEX_ROOTS` 发空串 |
| 3 | `dd-ext/src/search_index.rs` | 私有 `IndexScope{Legacy,Default,Home,AllFixed,Custom}` + `parse_scope`；scope 解析**提前到 excludes 之前**（`AllFixed` 需追加系统目录排除）；`ALL_FIXED_SYSTEM_EXCLUDES` + `append_all_fixed_system_excludes`（幂等、不受 32 项上限）；`resolve_scope_roots(_with)` / `retain_readable_roots` / `default_roots` / `fixed_drive_roots()`（`GetLogicalDrives` ∩ `real_drive_type == Some(DRIVE_FIXED)`，盘符升序）；`Config` **不加** scope 字段；`scope_sig` 仅补注释 |
| 4 | `main.rs`、`settings_actions.rs::restart_aggregation` | 冷启动与重聚合均改用 `settings.ext_settings_with_index_scope()`（疑 `inject_ext_settings` 只对已加载扩展生效，未知 id 跳过） |
| 5 | `settings_actions.rs`、`aggregate_job.rs` | `apply_index_scope` / `mark_filesearch_runtime_changed` / `inject_filesearch_index_on_pool`（`pub(crate)`，Meta/Full 共用）；`apply_aggregate_meta` / `apply_aggregate_full` 赋值 `pool.exts` 后各补一次注入 |
| 6 | `ui/settings_view/search.rs`、`ui/settings_view.rs`、`app/mod.rs`、`text.rs` | `draw_index_scope_card`（插在行为卡与搜索引擎卡之间，Custom 展开输入框 + 应用 + 错误行）、`SettingsDraft` 三字段、导入同步、14 个 `set.search.index.*` 文案键 |

#### 与 §8 的偏差

| 项 | 原计划 | 实施 | 原因 |
|---|---|---|---|
| `ext_settings_with_index_scope` 归属 | 第 1 步（纯逻辑） | 顺延到第 2 步 | 函数依赖 `Settings.ext_settings` 字段，第 1 步时尚不存在；当时已单独说明 |
| 第 5 / 6 步 | 分两次提交 | 合并一次 | `SettingsDraft` 三字段若无 UI 读取会触发 `dead_code`，`clippy -D warnings` 必红 |
| 自定义目录输入 | 未定控件 | `draw_fluent_textbox` 文本框 | 不引入原生文件夹选择依赖（R6）；计划已定文本框口径 |
| 说明文字字号 | — | 12（初版误用 11） | Fluent ramp 仅 10/12/14/16/20/24/28/32/40，`theme::tokens` 金规则 `no_off_ramp_font_sizes_in_ui_sources` 拦下 |

#### 门禁

- `cargo +stable-x86_64-pc-windows-gnu test -p dd-gui --lib`：**509 passed / 0 failed / 18 ignored**。
- `cargo +stable-x86_64-pc-windows-gnu test -p dd-ext --bin dd-ext-search`：**154 passed / 0 failed / 3 ignored**。
- `clippy -p dd-gui --all-targets -- -D warnings` 与 `-p dd-ext --bin dd-ext-search --all-targets`：**零告警**；`fmt --all --check` 通过。

#### 真实冒烟（第 1 轮，sidecar 直驱，`DDRUN_DISABLE_LOCAL_INDEX=1`）

只验**解析**（关闭索引，不扫描）：`custom` → `roots=1`；`all_fixed` → `roots=3`；`default` → 3；旧注入（无 `INDEX_SCOPE`）→ 3 且不加系统排除；`custom` 指向不存在路径 → 「忽略 1 个不可用索引根（隐私：不记路径）」后回落 3。

> ⚠️ 这一轮的 `all_fixed → roots=3` **不是**固定盘枚举成功的证据：默认三根同样是 3。第二轮真机扫描推翻了它，见下。

#### 真实冒烟（第 2 轮，2026-12-08，真机扫描 + 缓存头）

条件：Everything 退出（否则本地索引挂起）；`dd-run-cli --conformance` 与 sidecar 直驱各跑一遍；每档读 `%APPDATA%\dd-run\cache\file-index\index.bin` 头部（magic / `scope_sig` / 条目数 / 目录数 / 截断位）。

| 档位 | roots | entries | dirs | 耗时 | truncated | scope_sig |
|---|---|---|---|---|---|---|
| `custom`（单文件探测目录） | 1 | 1 | 1 | 0 ms | 否 | — |
| `home` | 1 | 16 140 | 1 334 | 1 784 ms | 否 | `0xfb32cbf9d26344f6` |
| `all_fixed`（修复前） | 3 | **469** | 95 | 77 ms | 否 | `0x1241511272c62cc1` |
| `default` | 3 | **469** | 95 | 62 ms | 否 | — |
| `all_fixed`（修复后） | 3 | **29 022** | 1 406 | 2 901 ms | 否 | — |
| `all_fixed` + `INDEX_EXCLUDE=none`（修复后） | 3 | 30 000 | 681 | 1 033 ms | **是** | — |
| `custom` = `C:\` | 1 | 30 000 | 711 | 1 223 ms | **是**（23 个不可读） | — |
| `custom` = `E:\` | 1 | 18 927 | 973 | 9 202 ms | 否 | — |
| `custom` = `G:\` | 1 | 13 894 | 496 | 504 ms | 否 | — |

**发现的缺陷（已修）**：`real_drive_type` 拼盘符根时把冒号重复了一次——`format!("{}:\\", &text[..2])` 中 `text[..2]` 已是 `C:`，结果传给 `GetDriveTypeW` 的是 `C::\`，恒返回 `DRIVE_NO_ROOT_DIR`（1）。后果两条：

1. `fixed_drive_roots()` 永远返回空 → `all_fixed` 静默回落默认三根，用户选了「所有本地固定盘」实际仍是桌面 / 文档 / 下载（与本机 `default` 的 469 / 95 完全一致）。
2. 更早就存在的连带问题：`is_local_root` 的远程盘判据 `drive_type != Some(DRIVE_REMOTE)` 也因此恒真——**映射网络驱动器（`Z:\`）一直被当作本地盘接受**，只有 UNC 路径被显式拒绝。

修复：抽出 `drive_root_arg(path) -> Option<String>`，只取首字母重建 `X:\`，`real_drive_type` 改为调用它；新增 `drive_root_arg_normalizes_letter_roots` 与「Windows 枚举结果非空」断言（原 `fixed_drive_roots_smoke` 在空集时不校验任何东西，所以 CI 一直绿灯）。修复后 `dd-ext` 单测 **155 passed**、clippy `-D warnings` 零告警、fmt 干净。

对照实验说明系统目录排除确实在起作用：`all_fixed` 带排除时 29 022 条（未截断，2.9 s），`INDEX_EXCLUDE=none` 时 30 000 条且 `truncated=true`（1.0 s，预算被 `C:\Windows` 吃掉）——这正是 §3.2 设计要避免的情形。

补充两条（Everything **保持运行**时复测，验证「Everything 可用」这一腿与重启持久化）：

- 首次：`固定盘枚举 mask=0x54 命中=3 个` → `scope=all_fixed roots=3` → `缓存 invalid reason=scope-mismatch` → 重建 `entries=29022 dirs=1406 elapsed_ms=757`（OS 缓存已热，故远快于 2.9 s）。**本地索引在 Everything 运行时仍会建**（它只在查询侧让位），不报错、不抢通道。
- 紧接着再起一个进程：`缓存命中 entries=29022 age_s=14`——`scope_sig` 跨进程稳定，范围设置不会被自己的缓存判失效（重启持久化在 sidecar 侧成立）。

#### 第 3 轮：应用内 UI 走查（2026-12-08，真实桌面）

入口：桌面截图抓不到这个宿主（渲染走合成层，GDI 截图全空），改用 **UI Automation** 读面板的可访问性树并直接触发控件；面板本身用「给 `dd-run-tray` 窗口投 `WM_APP+1` / `WM_LBUTTONUP`」唤起——这与托盘左键是同一段 `tray_wndproc` 逻辑，不是另开门路。

| 档位（在设置页里点） | entries | dirs | truncated | 证据 |
|---|---|---|---|---|
| 默认（桌面 / 文档 / 下载） | 469 | 95 | 否 | `index.bin` 头 `sig=0x106d3450c3363a27` |
| 用户目录 | 16 139 | 1 334 | 否 | `sig=0xfb32cbf9d26344f6`（与 sidecar 直驱同签名） |
| 所有本地固定盘 | **29 022** | 1 406 | 否 | `sig=0x4a137d948a11af84` |
| 自定义 `G:\AI\dd-run\docs` | 139 | 7 | 否 | `sig=0xb564dac7cbbf9d5d` |

链路是完整的：设置页点选 → `apply_index_scope`（日志 `索引范围变更：scope=… roots=…（离开设置页后重建）`）→ 落盘 → 池快照注入 → 驱逐 warm → 返回首屏后重聚合 → sidecar 按新环境变量重建 → `index.bin` 新签名。`home` 比 sidecar 直驱少 1 条（16 139 vs 16 140），属走查期间 `docs` 下文件变动，非口径差异。

另两条本轮才暴露的事实：

1. **`extensions.d` 里的 sidecar 副本不会随 `cargo build` 自动更新**（**已收口，2026-12-08**）。第一次应用内走查拿到 `469 / sig=0x1241511272c62cc1`，正是修复前二进制的产物；`target\debug\dd-ext-search.exe`（`B39CF6…`）与 `extensions.d\dd-ext-search.exe`（`306B5D…`）哈希不同，前者才是修复后的。**重建后必须手工覆盖副本**，否则真机数字会骗人。现由 `cargo dev`（`crates/dd-dev`）统一承担「构建宿主 + sidecar → 同步进 `target\<profile>\extensions.d\`」；Cargo 无构建后钩子、`build.rs` 只能看见上一轮产物，故不再走 `build.rs`。
2. **设置页「扩展」的信任状态曾是进入页面时的快照**（**已修，2026-12-08**）：替换 sidecar 后日志已报 `trust=Pending`、面板也已挂告警，但页面仍显示「随包 / 已批准」，不出现「允许 / 阻止」，只有重启宿主才刷新。现改为切换栏目时调 `set_settings_category()` → `aggregator::reassess_trust()` 就地重算判定表（不重扫目录、不重聚合），真机不重启即出现「待批准 / 允许 / 阻止」。判定口径本身未变，故不影响本方案的走查数据。
3. 自定义档的**文本框吃不到合成键盘输入**：`ValuePattern.SetValue` 是只读、`WM_CHAR` 投递无效、真实鼠标点击 + `cu.type` 也落不进去（宿主窗口抢不到前台）。该档因此用等价路径验证：按设置页会写的格式写 `config.json`（`index_scope:"custom"` + `index_roots:["G:\AI\dd-run\docs"]`）后重启宿主，验的是同一段注入与重建逻辑，仅缺「文本框 → 应用」这一步人工输入。走查结束后 `config.json` 已还原为 `default` / 空根。

#### 原遗留项（均已收口）

1. ~~**金图 `settings_search.png` 未回写**~~（**已收口，2026-12-09**）：`1cceea0` 的 CI 正典重生成（R10，`update_snapshots=true`，run `48062274658`）已回写 5 张有差异的正典（`settings_search` 99,347 → 117,391 B，另有 general / appearance / extensions / high_contrast 的纯光栅漂移）；2026-12-09 CI run `48218627408` 的 `UI snapshots (windows, WARP)` 绿，比对通过。历史取证：`snapshot_settings.rs` 模块文档明写「现行金图 = CI runner 重生成正典，本地 opt-in 比对自此失配」；实测未改动的 `settings_general` 本地对比也失配 27,092 px（`settings_search` 95,801 px），证实是环境漂移。**不得本地 `UPDATE_SNAPSHOTS=1`**（会把正典换成非正典渲染），必须由 CI 正典流程重生成。本地渲染 `.new.png` 已人工核对布局（下拉与标题基线对齐、三行中文说明未裁切），产物已删。
2. **应用内四档走查**（§6.3 / §9）：**已按真实 UI 点击完成**（2026-12-08，见 §11.7 第 3 轮表；自定义档的输入框一步改用等价配置注入）。

3. **§9 完成判定**：十项**全部已勾**（依据逐条附在各条后；第十项「金图通过」由 2026-12-09 的 CI 结果补齐）。

#### 本轮文档回写

- 本文：状态 → 已实施、版本 → v1.6（第 2 轮真机冒烟 + 缺陷修复入档），新增本节。
- [`search-file.md`](./search-file.md)：§11 标题升 v3.19；§11.3 增「范围档位」；§11.6 增 `INDEX_SCOPE` 行并改写 `INDEX_ROOTS` 与通道优先级说明（含 `DDRUN_INDEX_*` 高级用户迁移口径）；§11.7 增范围日志行与固定盘枚举日志行；§11.8 解除「设置页无 UI」。
- [`INDEX.md`](./INDEX.md)：本行状态与行数、`search-file.md` 行数与版本、`CHANGELOG.md` 行数。
- `CHANGELOG.md`：新增 2026-12-08 条目。
- `docscan`（`node tools/docscan.mjs`）**全绿**：`links OK / index counts OK (61 rows) / referenced paths OK (150) / line anchors OK (47 docs)`。修前有 5 处本方案的行号锚（B2① 禁令：非豁免文档不得出现 `x.rs:NN`）已改为符号名锚；同轮一并清掉 `cloak-launcher-2026-12-07.md` 的 10 处行号锚与 1 处指向**从未创建**的「面板闪白根因」文档的悬空引用（改为指向该文 §1 的物理根因），并把两处 INDEX 行数漂移（`memory-optimization-plan` 129→130、`extension-signing-plan` 161→164）回填。

