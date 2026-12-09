# 搜索设置「Everything 搜索」开关实施方案

> **状态**：已实施（2026-12-09；§10 清单除金图重生成与真机走查外全部完成，偏差见下方「落地记录」）｜ **版本**：v1.2 ｜ **最后更新**：2026-12-09
> **关联**：[search-file.md](./search-file.md) · [search.md](./search.md) · [file-search-local-index-plan-2026-12-03.md](./file-search-local-index-plan-2026-12-03.md) · [file-search-index-scope-plan-2026-12-08.md](./file-search-index-scope-plan-2026-12-08.md)（配套：索引范围）

**落地记录（2026-12-09，实施batch 1–3 + 文档；batch 4 的金图见 §10 末项）**：

- 批次 1–3 按 §5 逐条落地，测试与文案分支齐全。三处与方案原文的偏差：
  1. **池快照注入没有新建方法**：§5.5 建议的 `inject_filesearch_runtime_env_on_pool` 与既有的
     `inject_filesearch_index_on_pool`（2026-12-08 索引范围引入，Meta / Full / 运行期三处已在调）
     职责相同，直接扩写后者（注解与 doc 同步说明它现在还带语言与 `DDRUN_DISABLE_EVERYTHING`），
     方法名保留「index」的历史来源以免改 6 处调用点与方案文档引用。
  2. **`dd-gui/src/lib.rs` 加 `#![recursion_limit = "256"]`**：`Settings::to_json_string` 的
     `json!` 键数已顶到默认 128 上限，加 `file_search_use_everything` 后触发 E0275
     （`recursion limit reached while expanding json_internal!`）。放宽一次并在注释里写明
     「再逼近应改分段构造」。
  3. `restart_aggregation` / `main.rs` 的 `spawn_aggregation` 参数顺序按实际签名（`lang` 之后、
     `ext_settings` 之前）落地，与 §5.7 一致。
- 单测：`settings::tests::file_search_use_everything_roundtrip`、
  `aggregator::tests::filesearch_env_carries_language_and_backend_switch`、
  `inject_index_scope_updates_pool_snapshot_only` 增开关断言、
  sidecar 三条（`disable_everything_env_flag_parsing` /
  `everything_off_copy_does_not_ask_to_install_everything` /
  `fallback_subtitle_reflects_backend_switch`）——全部通过。
- 尚未做：`settings_search.png` 金图重生成（新增一行必然失配；按既定流程走 CI
  正典，见 §7.2）、真机四步走查（§7.4）。

**结论**：新增一个**持久化布尔设置**（默认开），关闭后宿主向文件搜索 sidecar 注入
`DDRUN_DISABLE_EVERYTHING=1`，sidecar 在唯一探活入口 `everything_available()` 直接返回
`false`，全链路（Ctrl+F 文件页 / 根页内联文件分组 / 兜底入口）自动改走**既有本地索引**
（根页内联的首次构建期边界见 §6）；开启时注入 `0`，行为与当前版本逐位一致。
**影响面**：`dd-gui` 宿主 + `dd-ext-search` sidecar；**零协议改动、零清单改动、零新依赖、配置 schema 不升级。**

---

## 1. 需求与验收口径

| # | 需求 | 落点 | 验收判据 |
|---|---|---|---|
| R1 | 搜索设置里新增「是否启用 Everything」开关 | `ui/settings_view/search.rs`「搜索行为」卡 | 搜索页第 4 行出现开关；中英文案；开关可键盘/鼠标操作且对读屏暴露 CheckBox |
| R2 | 关闭 = 使用自带搜索 | sidecar `everything_available()` 单点闸门 | 关闭后即使 Everything 正在运行，文件搜索也走本地索引（日志 `channel=local`，无 IPC/es 调用） |
| R3 | 开启 = 使用 Everything | 保持既有链路 | 开启后行为与当前版本一致：IPC 主通道 → `es.exe` 回落 → 两者都不可用才回落本地索引 |
| R4 | 设置持久化、重启仍生效 | `Settings` + `config.json` | 写盘字段 `file_search_use_everything`；重启后开关状态与后端一致 |
| R5 | 旧配置零迁移、零行为变化 | 字段缺失 = 默认 `true` | 升级后不配置任何东西，行为与升级前完全一致 |
| R6 | Ctrl+F 页与根页内联同时生效 | 二者共用同一 sidecar | 两种入口在同一开关下的后端一致 |
| R7 | 最小修改、必要且正确 | 复用 `entry.env` 通道与既有本地索引 | 无协议字段、无清单字段、无新 crate；仅 12 个代码/测试文件 + 文档 |

---

## 2. 现状取证（为什么是这几处）

### 2.1 现有调用链

```text
宿主设置页（Search）
  └─ draw_search_behavior_card        crates/dd-gui/src/ui/settings_view/search.rs
       └─ apply_*（即时生效 + 落盘）   crates/dd-gui/src/app/keys/settings_actions.rs

宿主聚合（后台线程）
  └─ spawn_aggregation                crates/dd-gui/src/app/aggregate_job.rs
       ├─ 读 scan 结果 → active（已按停用/信任过滤）
       ├─ inject_websearch_env / inject_ext_settings
       ├─ 逐扩展注入 DDRUN_LANG        ← 现有运行期环境通道
       └─ collect_top_level_streaming（spawn 子进程）

sidecar（dd-ext-search）
  └─ get_file_items                   crates/dd-ext/src/bin/search.rs
       └─ everything_available()      ← 唯一的 Everything 总闸门（3s TTL）
            ├─ true  → search()（IPC 主 / es.exe 回落）
            └─ false → search_index::search()（本地索引）
```

### 2.2 关键事实（代码锚点）

| 事实 | 锚点 |
|---|---|
| 文件搜索扩展 id = `com.ddrun.filesearch`；页 id = `files.results` | `crates/dd-gui/src/app/mod.rs` 顶部常量 |
| 扩展配置通道 = 清单 `entry.env`（进程启动时 `envs()` 注入），协议零字段 | `crates/dd-host/src/process.rs::ExtensionProcess::spawn` |
| 聚合期已有逐扩展注入 `DDRUN_LANG` 的先例 | `aggregate_job.rs::spawn_aggregation` 的 `for ext in &mut active` 循环 |
| 所有**复热**路径都从 `self.pool.exts` clone 清单 | `app/page.rs::dispatch_fetch_page`、`app/invoke.rs`、`app/inline_files.rs`（`find_ext(...).cloned()`） |
| `pool.exts` 仅在两处赋值：流式 Meta、整包 Full | `aggregate_job.rs::apply_aggregate_meta` / `apply_aggregate_full` |
| 本地索引已完整存在，且只在 `everything_available()==false` 时接管 | `crates/dd-ext/src/search_index.rs` + `search.rs::get_file_items_with_sources` |
| 内联文件分组/文件页共用同一扩展进程与同一 `everything_available()` | `app/inline_files.rs`、`app/page.rs` |

### 2.3 由取证得到的两个结论

1. **sidecar 只需要改一个闸门**：`everything_available()` 一旦恒为 `false`，空查询提示、
   页结果、根页内联、构建取消探针都会自动走本地索引分支，无需在多个调用点重复判断。
2. **宿主必须保证“冷启动 + 所有复热路径”都带同一份环境**：sidecar 只在进程启动时读环境，
   因此不能只改聚合期注入——`pool.exts`（复热用清单快照）也要同步注入，否则进程被 LRU
   驱逐/崩溃后复热会悄悄回到 Everything。

---

## 3. 设计

### 3.1 开关语义

| 设置值 | 注入环境 | sidecar 行为 |
|---|---|---|
| `true`（默认） | `DDRUN_DISABLE_EVERYTHING=0` | 完全保持现状：IPC 探活优先 → `es.exe` 探活回落 → 都不可用才用本地索引 |
| `false` | `DDRUN_DISABLE_EVERYTHING=1` | 跳过一切 Everything 探活与查询，**强制**使用本地索引 |

- 这是「后端优先级」开关，不是「功能总开关」：关闭后文件搜索（Ctrl+F / 内联）仍然可用，
  只是数据源换成自带索引。
- 宿主**总是显式注入 `0`/`1`**，因此用户在系统环境里手工设置的 `DDRUN_DISABLE_EVERYTHING`
  不会覆盖 UI 选择（UI 是唯一事实源）；直接在命令行/CI 跑 sidecar 时该变量仍可独立使用。
- 默认 `true`：旧配置缺字段 → `true`，升级零行为变化。

### 3.2 配置与生效时机

- 存储：`Settings.file_search_use_everything: bool` → `config.json`
  `"file_search_use_everything": true|false`。属于业务偏好，随 N5 导出/导入迁移。
- `SCHEMA_VERSION` **保持 1**：字段可缺省且旧版会按「未知字段保真」原样保留，不需要升级。
- 生效：sidecar 进程启动期读取环境 → 设置变更后必须重启 sidecar。沿用既有「聚合类设置」
  口径：置 `draft.engines_dirty`，**离开设置页**时由 `ui()` 的 size-diff 收口点调用
  `restart_aggregation()` 全量重聚合（与搜索引擎、语言一致），新进程带新环境。
- 切换瞬间的旧进程处理：切换时立即把 `pool.exts` 快照改写为新环境并驱逐旧文件搜索进程，
  避免「已离开设置页、重聚合尚未到达首个扩展」的窗口内 Ctrl+F 仍命中旧后端。

### 3.3 为什么不在 sidecar 里读 `config.json`

- sidecar 是独立进程，不应耦合宿主数据目录布局与设置 schema；
- 现有 `DDRUN_*` 环境通道已是该 sidecar 的既定配置面（`DDRUN_ES_PATH`、
  `DDRUN_INDEX_*`、`DDRUN_DISABLE_LOCAL_INDEX`），新增一个变量最小且一致；
- 环境在进程创建时一次注入，天然满足「重启生效」语义，无并发读写配置问题。

### 3.4 明确不做（边界）

- 不改协议方法/字段/错误码；不改清单 schema、能力声明、信任哈希。
- 不做 MFT / Everything 式全盘索引；本方案默认范围仍是**桌面 / 文档 / 下载，深度 4，上限 3 万条**
  （可用既有 `DDRUN_INDEX_*` 覆盖）。根范围的 UI 与四档解析由配套
  [`file-search-index-scope-plan-2026-12-08.md`](./file-search-index-scope-plan-2026-12-08.md)
  承接；本方案不实现，也不改动其 `ext_settings` 通道。
- 不动态改 `dist/extensions.d/com.ddrun.filesearch.json` 的 description（会改变信任哈希且
  该文案不在 UI 展示）。
- sidecar `spec().description`（`EXT_DESC_ZH/EN`，含「基于 Everything」）也保持不变：
  该字段当前不上屏（宿主只读 `provider.has_fallback`），保持元数据稳定、不随用户配置漂移；
  如未来上屏再按开关分支。
- 不改 `es.exe` / IPC 双通道逻辑与排序函数。

---

## 4. 改动清单

| 文件 | 改动 | 类型 |
|---|---|---|
| `crates/dd-gui/src/settings.rs` | 新字段 + 默认值 + 已知键 + 解析 + 序列化 | 必改 |
| `crates/dd-gui/src/settings/tests.rs` | 新字段往返/默认/类型损坏测试 | 测试 |
| `crates/dd-gui/src/text.rs` | 2 条新文案 + 修正内联文件描述 | 必改 |
| `crates/dd-gui/src/ui/settings_view/search.rs` | 「搜索行为」卡新增第 4 行开关 | 必改 |
| `crates/dd-gui/src/app/keys/settings_actions.rs` | `apply_file_search_use_everything` + 重聚合参数 | 必改 |
| `crates/dd-gui/src/app/aggregate_job.rs` | 聚合参数、active 注入、两处 `pool.exts` 快照注入 | 必改 |
| `crates/dd-gui/src/app/mod.rs` | 池快照环境注入方法（复热统一入口） | 必改 |
| `crates/dd-gui/src/aggregator/env.rs` | `inject_filesearch_env` + 常量 | 必改 |
| `crates/dd-gui/src/aggregator/mod.rs` | `pub use` + 注入单测 | 必改 |
| `crates/dd-gui/src/main.rs` | 冷启动聚合调用补参数 | 必改 |
| `crates/dd-ext/src/bin/search.rs` | 环境解析 + 探活闸门 + 三处文案分支 + 启动日志 | 必改 |
| `crates/dd-ext/src/search_index.rs` | 模块文档补一句「用户关闭 Everything 也接管」 | 注释 |
| `docs/search-file.md` | §11 生效条件 / 环境变量 / 版本历史 | 文档 |
| `docs/search.md` | 用户文档补「设置 → 搜索 → Everything 搜索」开关说明；修正根页内联「Everything 不可用即隐藏」的旧口径（本地索引可用时照常显示） | 文档 |
| `docs/user-feature-importance-overview.md` | §2.4 补一行「搜索设置可关闭 Everything，改用内置索引」 | 文档（同步） |
| `CHANGELOG.md` | 新增一条用户可见变更 | 文档 |
| `crates/dd-gui/tests/snapshots/settings_search.png` | 设置页搜索栏金图重生成 | 测试资产 |

预计：生产代码约 +120 行，测试约 +55 行。

---

## 5. 逐文件实施细节（可直接照此落地）

### 5.1 `crates/dd-gui/src/settings.rs`

**① 结构体**：`inline_file_search` 字段之后新增：

```rust
    /// 文件搜索后端（2026-12-07 新增）：`true` = 优先使用 Everything（未安装 /
    /// 未运行 / IPC 不可用时回落内置索引，保持既有行为）；`false` = 跳过
    /// Everything 探测，直接使用内置索引（桌面 / 文档 / 下载）。默认 `true`
    /// （旧配置缺字段 = 既有行为）。经 `DDRUN_DISABLE_EVERYTHING` 传给
    /// dd-ext-filesearch；改动在离开设置页（重聚合）后生效。
    pub file_search_use_everything: bool,
```

> 同时修正上一行 `inline_file_search` 的字段注释：原文「Everything 不可用 / 扩展禁用或未信任时静默省略」已不成立（本地索引可用时仍显示），改为「扩展禁用或未信任时静默省略；Everything 不可用但内置索引可用时仍显示（首次建索引期见 search-file.md §1）」。纯注释，不改行为。

**② `impl Default`**：`inline_file_search: true,` 之后加：

```rust
            file_search_use_everything: true,
```

**③ `known_keys()`**：`"inline_file_search",` 之后加：

```rust
            "file_search_use_everything",
```

**④ `parse_json`**：`inline_file_search` 解析块之后加：

```rust
        // 文件搜索后端（2026-12-07）：字段缺失（旧版本配置）/ 类型损坏 →
        // 默认 true（保持既有「Everything 优先」行为）。
        if let Some(b) = v.get("file_search_use_everything").and_then(|b| b.as_bool()) {
            s.file_search_use_everything = b;
        }
```

**⑤ `to_json_string` 的 `known` 对象**：`"inline_file_search"` 之后加：

```rust
            "file_search_use_everything": self.file_search_use_everything,
```

> `export_backup` / `import_backup` 基于 `to_json_string` + `parse_json`，无需改动；
> 该字段属业务偏好，默认随导出迁移。

### 5.2 `crates/dd-gui/src/settings/tests.rs`

放在 `inline_file_search_roundtrip` 之后：

```rust
/// 2026-12-07：文件搜索后端开关默认开；旧配置缺失字段保持默认开；
/// 显式关闭/开启可往返（含设置备份迁移）。
#[test]
fn file_search_use_everything_roundtrip() {
    assert!(Settings::default().file_search_use_everything);
    assert!(Settings::parse_json("{}").file_search_use_everything);
    assert!(Settings::parse_json(r#"{"theme":"dark"}"#).file_search_use_everything);
    assert!(Settings::parse_json(r#"{"file_search_use_everything":1}"#).file_search_use_everything);
    let off = Settings {
        file_search_use_everything: false,
        ..Settings::default()
    };
    assert!(!Settings::parse_json(&off.to_json_string()).file_search_use_everything);
    assert!(
        !Settings::import_backup(&off.export_backup(), &Settings::default())
            .unwrap()
            .file_search_use_everything
    );
}
```

### 5.3 `crates/dd-gui/src/text.rs`

**① 新增两条**（放在 `set.search.inline_files.desc` 之后）：

```rust
    // ── 设置页 · 文件搜索后端（2026-12-07）──
    (
        "set.search.everything.name",
        "Everything 搜索",
        "Everything search",
    ),
    (
        "set.search.everything.desc",
        "开启后优先使用 Everything，关闭后使用内置索引",
        "Prefer Everything when on; use the built-in index when off",
    ),
```

**② 修正既有描述**（关闭 Everything 后「需要 Everything」不再成立）：

```rust
    (
        "set.search.inline_files.desc",
        "输入查询时在命令结果之后显示本地文件（最多 5 条）",
        "Show local files after command results while typing (up to 5)",
    ),
```

### 5.4 `crates/dd-gui/src/ui/settings_view/search.rs`

在 `draw_search_behavior_card` 中：

**① 闭包外快照**（与 `apps_on` 等并列）：

```rust
        let everything_on = self.draft.settings.file_search_use_everything;
```

**② 点击收集变量**（与 `apps_toggled` 等并列）：

```rust
        let mut everything_toggled = false;
```

**③ 第 4 行**（放在「内联搜索文件」行之后、`});` 结束卡之前；排版完全复用第 3 行）：

```rust
            // ── 行 4：文件搜索后端（Everything / 内置索引，2026-12-07）──
            card.add_space(12.0);
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                ui.add_space(12.0);
                let left_w = (ui.available_width() - 40.0 - 16.0).max(160.0);
                ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_height(40.0);
                        ui.label(
                            egui::RichText::new(crate::text::t(
                                lang,
                                "set.search.everything.name",
                            ))
                            .size(14.0)
                            .line_height(Some(20.0))
                            .font(crate::theme::semibold(14.0))
                            .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(crate::text::t(
                                    lang,
                                    "set.search.everything.desc",
                                ))
                                .size(12.0)
                                .line_height(Some(16.0))
                                .color(p.text3),
                            )
                            .wrap(),
                        );
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    everything_toggled = draw_switch_fn(
                        ui,
                        everything_on,
                        crate::text::t(lang, "set.search.everything.name"),
                        p,
                    );
                });
            });
```

**④ 闭包外应用**（与 `apps_toggled` 等并列）：

```rust
        if everything_toggled {
            self.apply_file_search_use_everything(ui.ctx(), !everything_on);
        }
```

**⑤ 注释**：卡头文档注释的「两行同卡 ①②」补一条「④ 文件搜索后端」。

### 5.5 `crates/dd-gui/src/app/mod.rs`

在 `FILE_SEARCH_EXT_ID` / `FILE_SEARCH_PAGE_ID` 常量附近新增统一注入方法：

```rust
impl PaletteApp {
    /// 把文件搜索的运行期环境（语言 + Everything 开关）写进池内清单副本。
    ///
    /// 所有复热路径（Ctrl+F 文件页 / 根页内联 / invoke）都从 `pool.exts` clone
    /// 清单，因此这里注入一次即可覆盖；冷启动进程另由 `spawn_aggregation`
    /// 对 `active` 注入（同一函数，规则唯一）。
    pub(crate) fn inject_filesearch_runtime_env_on_pool(&mut self) {
        let lang = self.view.lang_effective.as_str().to_string();
        let use_everything = self.draft.settings.file_search_use_everything;
        for ext in &mut self.pool.exts {
            crate::aggregator::inject_filesearch_env(ext, &lang, use_everything);
        }
    }
}
```

### 5.6 `crates/dd-gui/src/aggregator/env.rs`

新增常量与函数（与 `inject_websearch_env` 同风格）：

```rust
/// 文件搜索 sidecar 的扩展 id（与 `crate::app::FILE_SEARCH_EXT_ID` 同值；
/// 聚合层不反向依赖 app，故此处独立定义，drift 由单测锚定）。
pub const FILESEARCH_EXT_ID: &str = "com.ddrun.filesearch";

/// 文件搜索后端开关：`1` = 禁用 Everything（只用内置索引），`0` = 启用。
///
/// 与 `DDRUN_DISABLE_LOCAL_INDEX` 同一命名口径；sidecar 启动时只读一次。
pub const ENV_DISABLE_EVERYTHING: &str = "DDRUN_DISABLE_EVERYTHING";

/// 文件搜索的运行期环境注入：语言 + Everything 开关。
///
/// 只触碰 filesearch，其余扩展零改动。冷启动聚合与池内清单快照（复热）
/// 共用本函数，保证 sidecar 无论冷启还是复热都拿到同一份运行期配置。
pub fn inject_filesearch_env(ext: &mut LoadedExtension, lang: &str, use_everything: bool) {
    if ext.manifest.id != FILESEARCH_EXT_ID {
        return;
    }
    ext.manifest
        .entry
        .env
        .insert("DDRUN_LANG".to_string(), lang.to_string());
    let disable = if use_everything { "0" } else { "1" };
    ext.manifest
        .entry
        .env
        .insert(ENV_DISABLE_EVERYTHING.to_string(), disable.to_string());
}
```

`crates/dd-gui/src/aggregator/mod.rs` 的 `pub use env::{...}` 补上
`inject_filesearch_env`（两个常量只在 env / 其测试内部使用，不必再导出）。

单测（放在 `aggregator/mod.rs` 的 `mod tests`，复用既有 `loaded_ext` 夹具）：

```rust
use super::env::{ENV_DISABLE_EVERYTHING, FILESEARCH_EXT_ID};
```

```rust
#[test]
fn filesearch_env_carries_language_and_backend_switch() {
    assert_eq!(FILESEARCH_EXT_ID, crate::app::FILE_SEARCH_EXT_ID, "id 常量须一致");

    let mut files = loaded_ext(FILESEARCH_EXT_ID, "f");
    inject_filesearch_env(&mut files, "en_us", false);
    let env = &files.manifest.entry.env;
    assert_eq!(env.get("DDRUN_LANG").map(String::as_str), Some("en_us"));
    assert_eq!(
        env.get(ENV_DISABLE_EVERYTHING).map(String::as_str),
        Some("1"),
        "关闭 Everything → 1"
    );

    inject_filesearch_env(&mut files, "zh_cn", true);
    assert_eq!(
        files
            .manifest
            .entry
            .env
            .get(ENV_DISABLE_EVERYTHING)
            .map(String::as_str),
        Some("0"),
        "开启 Everything → 0"
    );

    let mut other = loaded_ext("com.ddrun.apps", "a");
    inject_filesearch_env(&mut other, "zh_cn", false);
    assert!(
        !other
            .manifest
            .entry
            .env
            .contains_key(ENV_DISABLE_EVERYTHING),
        "不得误伤其他扩展"
    );
}
```

### 5.7 `crates/dd-gui/src/app/aggregate_job.rs`

**① `spawn_aggregation` 签名**（`lang` 之后插一个参数）：

```rust
pub fn spawn_aggregation(
    tx: mpsc::Sender<AggregateEvent>,
    cache: Option<FrozenCache>,
    engines_json: String,
    disabled: Vec<String>,
    lang: crate::settings::Lang,
    file_search_use_everything: bool,
    ext_settings: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, String>,
    >,
) {
```

**② `active` 注入循环**（现有 `for ext in &mut active { ... DDRUN_LANG ... }` 内追加）：

```rust
        for ext in &mut active {
            ext.manifest
                .entry
                .env
                .insert("DDRUN_LANG".to_string(), lang_str.clone());
            // 文件搜索后端开关（2026-12-07）：与语言同属进程启动期环境。
            aggregator::inject_filesearch_env(ext, &lang_str, file_search_use_everything);
        }
```

**③ `apply_aggregate_meta`**：`self.pool.exts = meta.exts;` 之后追加：

```rust
        // 文件搜索运行期环境写进池内清单快照：后续所有复热 spawn 都从
        // pool.exts clone，避免「冷启动正确、驱逐后复热又回到 Everything」。
        self.inject_filesearch_runtime_env_on_pool();
```

**④ `apply_aggregate_full`**：`self.pool.exts = payload.exts;` 之后追加同一行。

**⑤ 纠正既有注释**：`spawn_aggregation` 的 doc 注释写着「回传的 `exts` 已含注入」——
事实上 Meta 发出时 `active` 尚未注入；本次在 UI 侧对 `pool.exts` 补注入后语义才成立，
注释改为「回传的 `exts` 为扫描原样；运行期环境由 UI 侧池快照注入（Meta/Full 后）」。

### 5.8 `crates/dd-gui/src/main.rs`

`spawn_aggregation(...)` 调用中，`resolved_lang,` 之后补：

```rust
                settings.file_search_use_everything,
```

### 5.9 `crates/dd-gui/src/app/keys/settings_actions.rs`

**① 新 apply 函数**（放在 `apply_inline_file_search` 之后）：

```rust
    /// 设置页改「Everything 搜索」（2026-12-07）：文件搜索后端切换。
    ///
    /// 关闭 = 跳过 Everything、直接使用内置索引。sidecar 只在进程启动时读
    /// 环境，故：① 立即改写池内清单副本并驱逐旧进程，避免重聚合完成前的
    /// 复热仍用旧后端；② 置 `engines_dirty`，离开设置页由既有 size-diff
    /// 收口点重聚合，新进程带 `DDRUN_DISABLE_EVERYTHING` 重启。
    pub(crate) fn apply_file_search_use_everything(&mut self, ctx: &egui::Context, on: bool) {
        if self.draft.settings.file_search_use_everything == on {
            return;
        }
        log::debug!("[dd-gui] 文件搜索后端：Everything={on}");
        self.draft.settings.file_search_use_everything = on;
        self.inject_filesearch_runtime_env_on_pool();
        // 旧后端：池内 warm 进程立刻关闭；内联在途接收端丢弃（代次已失效，
        // 结果不会落地）。页/调用在途结果由既有的页面/调用身份校验丢弃，
        // 重聚合首个结果到达时再统一清空旧轮进程（既有语义，不改）。
        self.evict_warm(crate::app::FILE_SEARCH_EXT_ID);
        self.pool.inline_files.reset_for_aggregation();
        self.view.stack.root_mut().list.clear_inline_items();
        self.save_settings_with_feedback();
        self.draft.engines_dirty = true;
        ctx.request_repaint();
    }
```

**② `restart_aggregation` 的调用**补参数：

```rust
        crate::app::spawn_aggregation(
            tx,
            self.pool.cache.clone(),
            self.draft.settings.search_engines_env(),
            self.draft.settings.disabled_extensions.clone(),
            self.view.lang_effective,
            self.draft.settings.file_search_use_everything,
            self.draft.settings.ext_settings.clone(),
        );
```

**③ 注释**：`app/mod.rs` 里「离开设置页脏标记」处的注释把「搜索引擎与扩展启停」
补成「搜索引擎 / 扩展启停 / 文件搜索后端」。

### 5.10 `crates/dd-ext/src/bin/search.rs`

**⓪ 模块文档**：把约 :37 的注释改为「Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），
或其 IPC 与 `es.exe` 都不可用时，由该 sidecar 私有模块接管」；约 :25–26 的「每次按键都探测」
补一句「用户关闭 Everything 时闸门直接返回，不探测」。

**① 常量与纯函数**（放在 `AVAIL_TTL` / `AvailCache` 附近）：

```rust
/// 宿主「Everything 搜索」开关关闭时注入 `1`（也接受 true/yes/on）。
/// 关闭 = 不探测、不调用 Everything，文件搜索直接走内置本地索引。
const ENV_DISABLE_EVERYTHING: &str = "DDRUN_DISABLE_EVERYTHING";

/// 环境变量值 → 是否禁用 Everything（纯函数，单测锚点）。
fn parse_disable_everything(raw: Option<&str>) -> bool {
    matches!(
        raw.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

/// 进程级缓存：环境在 sidecar 生命周期内不变，只读一次。
fn everything_disabled() -> bool {
    static DISABLED: LazyLock<bool> = LazyLock::new(|| {
        parse_disable_everything(std::env::var(ENV_DISABLE_EVERYTHING).ok().as_deref())
    });
    *DISABLED
}
```

**② `everything_available()` 顶部加闸门**：

```rust
fn everything_available() -> bool {
    // 用户明确选择了内置索引：不探测、不缓存、不调用 Everything。
    if everything_disabled() {
        return false;
    }
    let now = Instant::now();
    // ……既有 TTL 缓存与探活逻辑保持原样……
```

> 该函数同时被 `get_file_items`、`search_index::load_or_start`、构建取消探针
> `make_cancel_probe` 调用，因此这一个闸门即可覆盖全部路径。

**③ 引导项文案分支**：

```rust
fn guide_item() -> CommandItem {
    guide_item_with(everything_disabled())
}

/// Everything 与本地索引都不可用时出现。关闭 Everything 是用户主动选择，
/// 不得再提示「安装 / 运行 Everything」。
fn guide_item_with(everything_off: bool) -> CommandItem {
    let (title, subtitle): (&'static str, &'static str) = if everything_off {
        (
            tr("内置文件索引不可用", "Built-in file index unavailable"),
            tr(
                "请检查桌面 / 文档 / 下载目录是否可读，或在搜索设置中开启 Everything 搜索",
                "Check that Desktop / Documents / Downloads are readable, or enable Everything search in Settings",
            ),
        )
    } else {
        (
            tr(
                "未检测到 Everything，本地索引也不可用",
                "Everything not detected and local index unavailable",
            ),
            tr(
                "请安装并运行 Everything，或检查桌面 / 文档 / 下载目录是否可读",
                "Install and run Everything, or check that Desktop / Documents / Downloads are readable",
            ),
        )
    };
    CommandItem {
        id: "files.guide".into(),
        title: title.into(),
        subtitle: Some(subtitle.into()),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}
```

`handle_invoke` 的 `"files.guide"` 分支改为：

```rust
        "files.guide" => (
            CommandResult::ShowToast {
                message: guide_toast(everything_disabled()).to_string(),
                duration_ms: Some(3000),
            },
            Vec::new(),
        ),
```

并新增：

```rust
/// 引导项点击后的 Toast（与 guide_item 同口径，避免条目与 Toast 说法不一致）。
fn guide_toast(everything_off: bool) -> &'static str {
    if everything_off {
        tr(
            "内置文件索引不可用：请检查桌面 / 文档 / 下载目录，或在搜索设置中开启 Everything 搜索",
            "Built-in file index unavailable — check Desktop / Documents / Downloads or enable Everything search in Settings",
        )
    } else {
        tr(
            "未检测到 Everything，本地索引也不可用：请安装并运行 Everything，或检查桌面 / 文档 / 下载目录",
            "Everything not detected and local index unavailable — install/run Everything or check Desktop / Documents / Downloads",
        )
    }
}
```

**④ 兜底入口副标题分支**（根页输入时可见，不能再说「用 Everything」）：

```rust
fn fallback_subtitle(everything_off: bool) -> &'static str {
    if everything_off {
        tr(
            "搜索本地文件（内置索引）",
            "Search local files (built-in index)",
        )
    } else {
        tr(
            "用 Everything 搜索本地文件",
            "Search local files with Everything",
        )
    }
}

fn fallback_commands() -> Vec<CommandItem> {
    vec![CommandItem {
        // ……
        subtitle: Some(fallback_subtitle(everything_disabled()).into()),
        // ……
    }]
}
```

**⑤ `main()` 启动日志**（便于真机核对生效状态）：

```rust
fn main() {
    dd_protocol::logging::init();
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
```

**⑥ 新增单测**（放在 `mod tests`）：

```rust
#[test]
fn disable_everything_env_flag_parsing() {
    for raw in [Some("1"), Some("true"), Some("YES"), Some(" on ")] {
        assert!(parse_disable_everything(raw), "{raw:?} 应判为关闭");
    }
    for raw in [None, Some("0"), Some("false"), Some("off"), Some("")] {
        assert!(!parse_disable_everything(raw), "{raw:?} 不应判为关闭");
    }
}

#[test]
fn everything_off_copy_does_not_ask_to_install_everything() {
    let off = guide_item_with(true);
    let on = guide_item_with(false);
    assert_eq!(off.id, "files.guide");
    assert_ne!(off.title, on.title, "关闭态的引导标题必须区分");
    assert!(
        off.title.contains("内置") || off.title.contains("Built-in"),
        "关闭态应指向内置索引：{}",
        off.title
    );
    assert_ne!(
        guide_toast(true),
        guide_toast(false),
        "条目与 Toast 必须同口径"
    );
}

#[test]
fn fallback_subtitle_reflects_backend_switch() {
    assert!(fallback_subtitle(false).contains("Everything"));
    assert!(
        !fallback_subtitle(true).contains("Everything"),
        "关闭态不得再宣称用 Everything 搜索"
    );
}
```

### 5.11 `crates/dd-ext/src/search_index.rs`

只改模块文档约第 3 行，明确新增的接管条件：

```rust
//! **定位**：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`）或 Everything
//! 的 IPC 与 `es.exe` 都不可用时接管文件搜索；可用时不读索引、不扫描、不改变
//! 现有排序（口径见 `docs/search-file.md` §11.1）。
```

无代码逻辑改动（`everything_available()` 已由 sidecar 闸门统一改写）。

---

## 6. 行为矩阵

| 开关 | Everything 状态 | 期望后端 | 空查询提示副标题 | 结果来源 |
|---|---|---|---|---|
| 开 | 运行且 IPC 可用 | IPC | 「Everything 已就绪」 | Everything |
| 开 | IPC 不可用、`es.exe` 可用 | `es.exe` | 「Everything 已就绪」 | `es.exe` |
| 开 | 未安装 / 未运行 / 两通道都不可用 | 本地索引 | 「本地索引已就绪 / 准备中」 | 内置索引 |
| 关 | 无论是否运行 | **本地索引** | 「本地索引已就绪 / 准备中」 | 内置索引 |
| 关 | 且本地索引不可读 / 被 `DDRUN_DISABLE_LOCAL_INDEX=1` 关闭 | 引导项 | 「输入关键词搜索文件」 | `files.guide`（文案不再劝装 Everything） |

首次切到「关」时本地索引可能尚未构建：文件页返回 `is_loading=true` 骨架；构建完成会
`notify_items_changed(files.results)` 刷新文件页。根页内联没有 `page_id` 可命中该通知，
首次构建期间暂不出现文件分组，改变查询后恢复——这是既有本地索引的明确不做项
（`search-file.md` §1 / §11.8），本方案不扩围。

---

## 7. 测试计划

### 7.1 单元测试（离线、无 Everything / 无 GUI）

| 测试 | 断言 |
|---|---|
| `settings::tests::file_search_use_everything_roundtrip` | 默认 true；缺失/类型损坏 → true；false 可往返；随备份迁移 |
| `aggregator::tests::filesearch_env_carries_language_and_backend_switch` | 只注入 filesearch；开 = `0`、关 = `1`；语言同注入；id 常量与 app 一致 |
| `dd-ext-search` `disable_everything_env_flag_parsing` | `1/true/yes/on` 为真；缺失/`0/false/off/空` 为假 |
| `everything_off_copy_does_not_ask_to_install_everything` | 关闭态引导标题区分且指向内置索引；Toast 与条目同口径 |
| `fallback_subtitle_reflects_backend_switch` | 关闭态副标题不含 Everything |

### 7.2 既有测试回归

- `get_file_items_with(params, available)` 注入式用例全部不变（不读环境）。
- `guide_item()` 在环境未设置时文案逐位不变（既有 shape / 图标用例继续通过）。
- 设置页金图：`snapshot_settings_search` 会因新增一行而变化，须重生成：

```powershell
$env:UPDATE_SNAPSHOTS=1
cargo test -p dd-gui --lib snapshot_settings_search -- --ignored
Remove-Item Env:UPDATE_SNAPSHOTS
git diff --stat crates/dd-gui/tests/snapshots/settings_search.png
```

### 7.3 三关与全量

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p dd-gui --lib settings::tests
cargo test -p dd-gui --lib aggregator::tests
cargo test -p dd-ext --bin dd-ext-search
cargo test --workspace
```

> 已知环境噪音：`Os error 231 (ERROR_PIPE_BUSY)` 批与本改动无关，按既有口径排除。

### 7.4 真机验收（Windows 11，Everything 运行中）

1. 默认（开）：Ctrl+F 输入查询 → 日志 `channel=ipc`，结果来自 Everything。
2. 设置 → 搜索 → 关闭「Everything 搜索」→ 返回首屏（触发重聚合）。
   - sidecar 日志出现「Everything 搜索：关闭（使用内置索引）」；
   - Ctrl+F 查询日志 `channel=local`，且无 IPC 探活耗时；
   - 根页输入同样出现「文件」分组（最多 5 条 + 查看更多）；
   - 首次关闭时若索引仍在构建，根页内联暂不出现；改变查询后恢复（既有不做项）。
3. 重新打开开关 → 返回首屏 → 日志恢复「开启」、`channel=ipc`。
4. 退出并重启 dd-run：`config.json` 中 `file_search_use_everything` 保持；后端与开关一致。
5. 英文界面检查四条文案：开关名/描述、内联描述、兜底副标题、引导项（如需构造不可用态）。
6. 回归：关闭 Everything 软件本身（开关保持开）→ 仍回落本地索引，行为与旧版一致。

日志判据：`[dd-ext-filesearch] get_items 计时: ... channel=local|ipc|es` 与
`[dd-ext-filesearch] Everything 搜索：开启/关闭…`。

---

## 8. 风险与规避

| # | 风险 | 规避 |
|---|---|---|
| 1 | sidecar 只读一次环境，切换后不生效 | 复用「聚合类设置离开设置页重聚合」机制；切换时同时驱逐旧进程 |
| 2 | LRU 驱逐/崩溃后复热丢失开关，悄悄回到 Everything | `pool.exts` 快照统一注入（Meta / Full 两处赋值后），所有复热 clone 自带 |
| 3 | 首次关闭时索引未构建，用户以为「没结果」 | 既有 `is_loading` 骨架 + 空查询「本地索引准备中」+ 文件页构建完成通知；根页内联首次构建期间暂不出现、改查询恢复（既有不做项） |
| 4 | 自带索引范围有限（桌面/文档/下载）被误解为全盘 | 文案只说「内置索引」；范围沿用既有 `DDRUN_INDEX_*` 文档 |
| 5 | 文案仍宣称 Everything，与开关矛盾 | 引导项 / Toast / 兜底副标题 / 内联描述四处同步分支，并有单测 |
| 6 | 设置页金图失配 | 重生成 `settings_search.png` 并随改动提交 |
| 7 | 系统环境已设 `DDRUN_DISABLE_EVERYTHING=1` | 宿主始终显式注入 `0/1`，UI 为唯一事实源 |
| 8 | 旧版读取新配置字段 | 旧版按未知字段保真（C4），不丢字段；`schema_version` 不升 |

---

## 9. 实施顺序（建议 4 个批次）

1. **批次 1（宿主配置）**：`settings.rs` + 测试 + `text.rs` + UI 行 + `apply_*`（此时开关可点、
   可落盘，但 sidecar 尚未消费，行为不变——可独立编译与验收 UI）。
2. **批次 2（宿主注入）**：`aggregator/env.rs` + `mod.rs` 导出/测试 + `aggregate_job.rs`
   参数与两处快照注入 + `app/mod.rs` 方法 + `main.rs` / `settings_actions.rs` 调用。
3. **批次 3（sidecar）**：`search.rs` 闸门、文案、日志、单测；`search_index.rs` 注释。
4. **批次 4（资产与文档）**：重生成 `settings_search.png`；更新 `docs/search-file.md`
   §11.1/§11.2/§11.6 与版本历史；`docs/search.md` 补开关说明、修正根页内联旧口径
   （Everything 不可用但本地索引可用时仍显示；首次构建期改查询恢复）、
   `docs/user-feature-importance-overview.md` §2.4 同步一行；`CHANGELOG.md` 记一条；
   按需 `bash tools/package.sh` 重打 `dd-ext-search.exe`（sidecar 体积增量预计 < 2 KB，
   不影响既有预算结论）。

---

## 10. 完成判定清单

- [ ] 搜索设置出现「Everything 搜索」开关，中英文/读屏名称正确，默认开。
- [ ] 关闭后 Everything 运行中仍走本地索引（`channel=local`，无 IPC/es 探活）。
- [ ] 开启后行为与改动前逐位一致（IPC → es → 本地索引的既有回落不变）。
- [ ] Ctrl+F 文件页、根页内联文件分组、兜底入口三者后端一致。
- [ ] 首次关闭时若索引仍在构建，根页内联暂不出现；改变查询后恢复（与既有不做项一致）。
- [ ] 重启后开关与后端保持；旧配置升级后默认仍为 Everything 优先。
- [ ] 引导项 / Toast / 兜底副标题 / 内联描述不再在关闭态宣称 Everything。
- [ ] `cargo fmt --check`、`clippy -D warnings`、相关单测与全量测试通过。
- [ ] `settings_search.png` 已重生成并提交。
- [ ] `docs/search-file.md` 与 `CHANGELOG.md` 已同步。

---

## 11. 附录 A：改动前后对照（最小性说明）

| 方案 | 结论 |
|---|---|
| 新增协议方法/字段传递开关 | ❌ 协议 v1.0 冻结，且无必要 |
| sidecar 读 `config.json` | ❌ 耦合宿主数据布局，跨进程文件一致性差 |
| 复用 `ext_settings`（`DD_EXT_CFG_*`） | ❌ 会在配置/导出中暴露隐藏键，语义也不属「用户可调扩展配置」 |
| 在每个搜索调用点判断开关 | ❌ 重复且易漏；`everything_available()` 是唯一总闸门 |
| **本方案：设置字段 + `entry.env` + 单点闸门 + 池快照注入** | ✅ 复用既有机制、可复热、可测试、零协议/零依赖 |
