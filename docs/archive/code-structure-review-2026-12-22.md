# dd-run 代码结构梳理与优化方案（2026-12-22）

> **状态**：历史归档 ｜ **版本**：v1.1 ｜ **最后更新**：2026-12-22

> 时点记录：基于 `main` @ `b646493` 的只读静态扫描，未改任何源码。文中行数/计数均为撰写时点实测值，仅作问题定位证据，不作为验收口径。
>
> **v1.1 核对修订**：逐条回查了 v1.0 的问题与方案，修正了统计口径/数字（crate 行数、字段数、函数长度、impl 块分布、测试行数），修正了两处方案错误（P0-4 `chrono` 不可移出、1-A 容错解析需保留逐字段降级），撤回了一条不成立的方案（P1-1 模糊匹配「统一引擎」不是纯重构），并更正了 P2-2 的脚本引用范围。核对结论见 §4。

---

## 1. 结构地图

### 1.1 工作区总览（`crates/*`，7 个成员）

口径：仅统计 `crates/<crate>/src` 下 `*.rs`（不含各 crate 的 `tests/`、`benches/`、`build.rs`）。

| crate | 源文件数 | 行数 | 职责 | 依赖 |
|---|---:|---:|---|---|
| `dd-gui` | 96 | 50,214 | 宿主面板（egui/eframe）：状态机、业务编排、绘制、Win32 副作用 | dd-host, dd-protocol, dd-ext |
| `dd-ext` | 20 | 19,464 | 共享扩展运行时（`serve_line` 等）+ 5 个内置扩展 + 文件搜索 sidecar（`bin/search.rs` + `search_index.rs`） | dd-protocol |
| `dd-host` | 8 | 5,502 | 宿主逻辑：清单扫描、子进程 JSON-RPC、信任台账、签名、桩缓存、内置注册 | dd-protocol |
| `dd-protocol` | 7 | 1,477 | 协议 v1.0 的类型投影与 NDJSON 成帧（冻结契约） | 无（仅 serde/serde_json/log） |
| `dd-run-cli` | 2 | 2,048 | 开发自检 CLI（清单扫描 / 协议全链路 / scaffold） | dd-ext, dd-host, dd-protocol |
| `dd-dev` | 1 | 192 | 开发辅助：构建并同步 sidecar 进 dev `extensions.d` | — |
| `dd-ext-sample` | 1 | 642 | M0 示例扩展 | dd-protocol |

依赖方向是单向的：`dd-gui → {dd-host, dd-protocol, dd-ext}`、`dd-host → dd-protocol`、`dd-ext → dd-protocol`。`dd-protocol` 零 unsafe、零内部依赖，是最干净的一层。

### 1.2 dd-gui 内部分层（`src` 下 96 个源文件）

| 分层 | 位置与文件数 | 说明 |
|---|---|---|
| 纯状态机 | `state.rs` `navigation.rs` `result.rs` `fallback.rs` `fuzzy.rs` `robustness.rs` `usage.rs` `query_history.rs` `text.rs` | 不依赖 egui 或仅依赖纯类型，可单测 |
| 业务编排 | `app/mod.rs` + `app/*.rs`（25 个，含 `app/keys/` 3 个） | `PaletteApp` 的 6 个子状态与 44 个 inherent `impl PaletteApp` 方法块：聚合、invoke、页面、热键、托盘、健康检查、fallback、上下文菜单、E2E 计时等 |
| 绘制层 | `ui/*.rs`（20 个，含 `ui/settings_view/` 6 个） | `draw_panel` / `draw_list` / `draw_settings` / `draw_toast` / `draw_confirm` / `draw_context_menu`…，同样写成 `impl PaletteApp` 块（13 个） |
| 主题 | `theme.rs` + `theme/{tokens,palette,visuals,backdrop}.rs` | 亮/暗双 `Visuals` 与 token 唯一源 |
| 系统副作用 | `platform.rs` + `platform/*.rs`（共 11 个） | DWM 材质、窗口定位、字体、捕获钩子、剪贴板/打开动作的 Win32 调用；`platform/window.rs` 里有 1 个 `impl PaletteApp` 块 |
| 基础设施 | `hotkey.rs` `tray.rs` `fast_path.rs` `file_log.rs` `crashlog.rs` `settings.rs` + `settings/*.rs` `update_check.rs` `embedded.rs` `ext_client.rs` `ext_inprocess.rs` `aggregator/*`（6 个） | 热键/托盘线程、日志、设置持久化、扩展客户端抽象、首屏聚合 |

### 1.3 dd-ext 内部

- `lib.rs`：`serve_line`（214 行）、`run`、`ExtensionSpec`、通知器，是所有内置扩展与宿主 in-process 调用的公共运行时。
- `builtins/`（行数含内联测试）：`apps`(2,937) `system`(1,182) `shell`(1,148) `windows`(1,063) `calc`(1,033) `bookmarks`(910) `websearch`(634)。`builtin_specs()` 只注册 apps/calc/websearch/shell/windows；system 与 bookmarks 已停用但实现保留。
- 文件搜索：`bin/search.rs`(3,590) 通过 `#[path = "../search_index.rs"] mod search_index;` 私有挂载 `search_index.rs`(4,414) —— 二者都只编译进 `dd-ext-search` bin，不属于 `dd-ext` lib。
- 公共小模块：`i18n.rs` `png.rs` `shell_icon.rs` `win_launch.rs`（宿主也直接引用）。

### 1.4 dd-host / dd-protocol

- `dd-host`：`process.rs`(1,436) 子进程 JSON-RPC 客户端与超时常量；`trust.rs`(1,414) 信任分级/台账/哈希；`manifest.rs`(1,024) 清单扫描；`cache.rs`(611) 冻结桩；`signing.rs`(446) ed25519；`builtin.rs`(407) 内置注册；`lib.rs`(139) 里落了 `atomic_write`。
- `dd-protocol`：`envelope.rs` `framing.rs` `messages.rs` `model.rs` `methods.rs` `logging.rs`，配 `tests/consistency.rs` 与 `tests/doc_contract.rs` 钉住文档一致性。

### 1.5 测试与工具

- 单元测试以「内联 `#[cfg(test)] mod tests`」与「同级 `tests.rs`」两种方式混用；集成测试在 `dd-host/tests` `dd-protocol/tests` `dd-ext/tests`；GUI 快照金图 `snapshot_tests.rs`（1,014 行，egui_kittest）、`a11y_tests.rs`（102 行）；基准 `dd-gui/benches/hot_paths.rs`、`dd-protocol/benches/decoder.rs`。
- `tools/`：Node 自研套件 `test-suite.mjs` 为统一入口，CI 走 `run quality / core / cli-integration / deps`；`docscan.mjs` + `agent-context.mjs` 做文档门禁；打包走 `package.sh`（Windows-gnu 交叉构建）。
- `crates/*/src` 生产区未发现 TODO/FIXME/HACK；全仓 `#[allow(...)]` 共 12 处（含测试文件），生产代码区 `unwrap/expect` 很少（见 P2-1）。

---

## 2. 发现的问题（核对后记录）

严重度：**P0** = 结构性、直接抬高每次改动的成本与回归面；**P1** = 明确的重复/边界问题，中等风险；**P2** = 卫生项。

| 编号 | 级别 | 核对 | 问题 | 证据（已回查） |
|---|---|---|---|---|
| P0-1 | P0 | 确认需要改 | `PaletteApp` 上帝对象 | 6 个子状态共 **149 个 `pub(crate)` 字段**；`PaletteApp` 自身 8 个字段（6 个子状态 + `hc_poll_at`、`ime_composing` 两个散字段）；**45 个 `impl PaletteApp` 块**（44 个 inherent + 1 个 `eframe::App`）分布于 33 个文件：`app` 31、`ui` 13、`platform` 1 |
| P0-2 | P0 | 确认需要改 | 超长函数集中在交互与绘制主路径 | `handle_keys` 403 行（`app/keys/page_keys.rs:13`）、`draw_list` 339（`ui/panel.rs:490`）、`draw_settings` 317（`ui/settings_view.rs:112`）、`ui()` 285（`app/mod.rs:1319`）、`draw_context_menu` 279、`draw_panel` 273、`context_menu_rows_with_pin` 261、`draw_item_row` 250、`draw_searchbar` 232、`load_cjk_font_definitions` 217、`poll_hotkey` 211、`message_loop` 210、`message_loop_unix` 204、`PaletteApp::new` 200；`parse_json` 323 另计 P0-3。dd-gui 生产区 >150 行函数 18 个、>80 行 36 个（截断于内联测试模块的启发式统计） |
| P0-3 | P0 | 确认需要改（方案需补约束） | 设置持久化手写 JSON，多处需同步 | `settings.rs`：`Settings` 41 个字段（39 个配置项 + `unknown` + `read_only`）、`known_keys()` 44 项、`parse_json` 323 行、`to_json_string` 100 行（`json!` 宏）、`Default` 实现；`lib.rs:30-38` 自述 `json!` 深度已顶到默认递归上限、把 `#![recursion_limit]` 提到 256，并写「若再逼近应改成分段构造」。`serde`（derive）与 `serde_json` 已是 dd-gui 依赖 |
| P0-4 | P0 | 确认需要改（方案已修正） | `dd-ext` 一个包混装「运行时」与「搜索 sidecar」，把 sidecar 依赖带给 GUI | `dd-ext/Cargo.toml` 声明 `fuzzy-matcher`、`chrono`、`everything-ipc`；实测 `fuzzy_matcher`/`everything_ipc` 仅被 `bin/search.rs` 使用，**`chrono` 被 `bin/search.rs` 与 `builtins/calc.rs` 共用**。`dd-gui` 依赖 `dd-ext` → 构建 GUI 也编译 `fuzzy-matcher`、`everything-ipc`。`search_index.rs` 用 `#[path]` 私有挂载在 `bin/search.rs:41-42` |
| P1-1 | P1 | 部分确认（拆开定级，撤回一条） | 双份实现 / 隐式契约 | ① `atomic_write`/`atomic_write_with` 在 `dd-host/src/lib.rs:22-73` 与 `dd-gui/src/settings.rs:1261-1375` 逐字两份（注释自认「两 crate 各一」）。② `file://` 编解码不是同一段代码两份：`bin/search.rs:125-158` 只做 encode，`dd-gui/src/platform/paths.rs` 只做 decode，属跨 crate 契约；`platform.rs:60-90` 的测试里复制了扩展侧编码器做对齐。③ `IndexScope`：`dd-gui/src/settings/search.rs:63`（4 变体）与 `dd-ext/src/search_index.rs:99`（多 `Legacy`）两套枚举、各自 parse，字符串值 `default/home/all_fixed/custom` 重复。④ 两套模糊匹配引擎：`dd-gui/src/fuzzy.rs`（nucleo，根页过滤）vs `bin/search.rs`（SkimMatcherV2，Everything 结果），另有 `search_index.rs` 自研本地打分——**三家口径不同，统一属产品行为变更** |
| P1-2 | P1 | 确认需要改 | 搜索扩展两个巨型单文件，职责过载 | `search_index.rs` 4,414 行 = 生产 2,336 + 内联测试 2,078（测试自 2,337 行起）：配置解析、卷/已知文件夹解析、目录遍历、内存索引、打分、磁盘缓存（`load_cache_bytes_impl` 201 行）、状态上报。`bin/search.rs` 3,590 行 = 生产 2,027 + 内联测试 1,563（测试自 2,027 行起）：Everything IPC、`es.exe` 回落、图标预算/工作线程、条目构建、引导项、invoke |
| P1-3 | P1 | 确认现象（降级为可选） | 已停用的内置扩展仍全量编译 | `builtins/mod.rs:29-37` 只注册 5 个；`system.rs` 1,182 行 + `bookmarks.rs` 910 行不在注册表，却随 lib 每次编译并常驻单测。`dd-host/builtin.rs:60,113` 把两者 ID 列为「产品保留停用项」 |
| P1-4 | P1 | 确认需要改 | 测试摆放不统一，生产文件被内联测试撑大 | 同级 `tests.rs` 派：`settings/tests.rs` 1,771 行（`settings.rs` 顶部 `#[cfg(test)] mod tests;`）。内联派：`aggregator/mod.rs` 共 1,356 行，测试自 60 行起 1,297 行（生产仅 59 行）；`app/mod.rs` 共 2,362 行，自 1,607 行起 755 行、含 4 个测试模块；`state.rs` 共 1,953 行，自 856 行起 1,097 行；`dd-ext` 的 `search_index.rs`/`bin/search.rs`/`apps.rs`(2,937，测试自 1,597 起 1,340 行) 同样内联 |
| P1-5 | P1 | 确认需要改 | `main.rs` 名不副实 | 文件头写「本文件仅保留进程入口 main()」，实测 1,016 行：`main()` 占 49-249（177 行）；Windows `enforce_single_instance` 250-309（约 60 行）；Unix socket 单实例及其辅助函数 310-776（约 467 行，`#[cfg(unix)]` / `#[cfg(any(unix, test))]`）；兜底分支 777-779；`mod tests` 自 781 行起 |
| P1-6 | P1 | 确认现象（可选） | 三个工作线程样板同构重复 | `app/clipboard_worker.rs`、`app/open_worker.rs`、`app/recent_icons.rs` 都是「`spawn() -> (Option<Sender>, Receiver)` + `run_worker_loop(可注入闭包)` + 往返单测」，R-05「线程创建失败 → 发送端 None」降级口径各写一遍 |
| P2-1 | P2 | 确认（非缺陷） | 生产路径少量 `expect()` 依赖状态不变量 | dd-gui 非测试区 15 处：`app/keys/page_keys.rs:151/171/177`、`ui/confirm.rs:101/144`、`navigation.rs:190/195/200/206`（栈底恒为 Root）、`ext_inprocess.rs:174/225`（serde 序列化 String 不会失败）、`app/fallback_flow.rs:86`、`settings/search.rs:47`（预设模板常量）、`aggregator/items.rs:327`（固定 4 字节切片 `try_into`）、`test_support.rs:125`（测试辅助）。dd-host 3 处：`process.rs:442-444`（piped 后 `take`）；dd-ext-sample 6 处（示例）；其余 crate 生产区 0 |
| P2-2 | P2 | 确认现象（范围已更正） | 工具脚本 Python 版残留 | `docscan.py` / `gui_e2e_parse.py` 仅出现在对应 `.mjs` 头注释（已被 Node 版取代）；`icon_acceptance.py` / `gen_icon.py` 仅出现在归档文档；**`search_acceptance.py` 仍被现行文档 `docs/search-file.md` §10.2 引用（人工验收 `TIMING_RE` 日志解析），不能当无引用删除** |
| P2-3 | P2 | 确认（仅记录） | 同一设置项在绘制、键位动作、持久化三处分别枚举 | `backdrop`：`ui/settings_view/general.rs` 12 处、`app/keys/settings_actions.rs` 56 处、`settings.rs` 56 处；`warm_capacity` 9 / 5 / 27 处 |
| P2-4 | P2 | 确认（非代码问题） | 根目录工件体积大 | `target/` 约 43 GB、`fuzz/` 389 MB（24 个被跟踪）、`.workbuddy/` 72 MB、`dist/` 17 MB；`git status` 干净（均已忽略） |

### 2.1 对问题之间关系的判断

- P0-1、P0-2、P1-4 同源：`PaletteApp` 一个结构体承载全部可变状态，方法只能按「领域」拆文件却拆不开数据，于是每个方法都写成对 `self` 的长段直写；绘制层又以 `impl PaletteApp` 寄生在同一类型上，单测只能整机跑（或写内联测试），内联测试再把生产文件撑大。
- P0-3、P1-1 是边界问题：设置格式、`atomic_write`、`IndexScope` 等「横切公共品」没有唯一归属。`file://` 是跨 crate 契约而非重复实现；模糊匹配三套打分是产品口径差异而非重复代码。
- P0-4 是包边界问题：`dd-ext` 按「运行主体」拆分后，`fuzzy-matcher`、`everything-ipc` 才真正离开 GUI 的依赖图。

---

## 3. 优化方案（v1.1 修订）

原则：**不新增第三方依赖**（serde 已在用）；**协议契约（`docs/protocol.md`、`docs/manifest-schema.md`）与冻结字段不动**；**先搬移后改行为**，每个 PR 只做一件事并走 PR；对外产物名、打包布局、快捷键与设置文件兼容性零变化。

### 阶段 0 —— 低风险、不改行为（建议先做）

| 步骤 | 对应问题 | 动作 | 验收 |
|---|---|---|---|
| 0-A 测试外迁统一 | P1-4 | 把 `aggregator/mod.rs`（1,297 行）、`app/mod.rs`（755 行、4 个模块）、`state.rs`（1,097 行）的内联测试搬到同级 `tests.rs`（文件内只留 `#[cfg(test)] mod tests;`，与 `settings.rs` 现有范式一致；子模块可访问父模块私有项，搬移零改动）；`dd-ext` 大内联测试同步处理。约定写入 `CONTRIBUTING.md`：单测一律放同级 `tests.rs` | `cargo test` 全绿；三关 `run quality/core/cli-integration` 全绿 |
| 0-B 拆分 `dd-ext-search` | P0-4、P1-2 的 `#[path]` 部分 | 新建 `crates/dd-ext-search`（`version.workspace = true`）：`bin/search.rs` 改为普通入口 + `search_index.rs` 归位为普通模块；只把 **`fuzzy-matcher` 与 `everything-ipc`** 从 `dd-ext` 移到新 crate（**`chrono` 留在 `dd-ext`**，因 `builtins/calc.rs` 在用；新 crate 自己再声明 `chrono`）。连带改动：`tools/cli-integration.mjs:71`（`-p dd-ext --bin dd-ext-search` → `-p dd-ext-search`）、`tools/package.sh:210`（`-p dd-ext` 同时构建 `-p dd-ext-search`，后续 cp/签名行按同名 `dd-ext-search.exe` 不变）、`tools/glyph_coverage_check.mjs:187`（扫描路径补新 crate）、`tools/test-suite-docs.test.mjs:86`（产品包版本清单补 `dd-ext-search`）。新 crate 依赖 `dd-ext`（i18n/shell_icon/png/run）+ `dd-protocol` | `cargo tree -p dd-gui` 不再出现 `everything-ipc` / `fuzzy-matcher`；dist 产物清单不变；三关全绿 |
| 0-C `main.rs` 瘦身 | P1-5 | 把 `enforce_single_instance` 三个分支连同 `#[cfg(any(unix, test))]` 纯函数与 `main.rs:781` 起的 `mod tests` 整体挪到 `platform/single_instance.rs`，`main.rs` 只留 `main()` | `main.rs` 回到「仅入口」；全量测试绿（含 Unix 分支的 `cfg(test)` 用例） |
| 0-D 停用扩展隔离（可选） | P1-3 | `[features] retired-builtins = []`；`pub mod bookmarks; pub mod system;` 加 `#[cfg(feature = "retired-builtins")]`；`[[bin]] dd-ext-system` 加 `required-features = ["retired-builtins"]`；`builtins/mod.rs` 里断言 `bookmarks::spec()`/`system::spec()` 的用例同步 `cfg`。注意：默认 `cargo test` 将不再覆盖停用代码，需 CI 增跑一条 `--features retired-builtins` 或书面接受。收益仅是省 2 个文件的编译，不急 | 默认构建不再编译两者；开 feature 时单测仍可跑 |
| 0-E worker 样板收敛（可选） | P1-6 | 抽 `app/worker.rs`：`spawn_named(name, loop_fn)`，三模块只保留各自请求/结果类型与执行函数 | 三模块往返单测仍绿 |

### 阶段 1 —— 结构主攻（按依赖顺序拆 PR）

**1-A 设置持久化 serde 化（P0-3）**（确认必要，方案补约束）
- 写方向：`Settings` 派生 `Serialize`，用字段级 `serialize_with` 保持现有字符串口径（`theme`/`open_view`/`backdrop` 等走 `as_str()`）、`panel_size` 输出 `null`/`[w,h]`；`unknown` 改为 `#[serde(flatten)] BTreeMap<String, serde_json::Value>` 顶格还原；`unknown` 自身与 `read_only` 加 `#[serde(skip)]`；`schema_version` 由包装层先写入（与现状 `to_json_string` 相同，`schema_version` 不是字段）。由此删除 100 行 `to_json_string` 与 `known_keys()` 44 项手工清单。
- 读方向（关键约束，不可退化成整体失败）：现状是**逐字段容错**——`{"theme":42}` 只回落 `theme`，`{"search_engines":42}` 只回落该字段（`settings/tests.rs:26,131` 有断言），所以不能直接 `#[derive(Deserialize)]`。做法：每个字段 `#[serde(default, deserialize_with = "tolerant")]`，`tolerant` 先读成 `serde_json::Value` 再 `from_value::<T>().ok().unwrap_or_default()`（一个约 8 行的泛型助手，零新依赖）；数值 clamp（`material_opacity` 0–100、各 intensity 等）与 `schema_version` 只读门禁放在反序列化后的 `normalize()` 里；枚举类型按 `as_str`/`parse` 实现 `Deserialize` 或走 `tolerant` 后再 `parse`。
- 删除 `parse_json` 323 行、撤掉 `lib.rs` 的 `#![recursion_limit = "256"]`；`Settings::default()` 保留（缺失字段默认值仍靠它）。
- 验收锚点：`settings/tests.rs` 1,771 行全部用例原样通过（含 `parse_json_defaults_on_garbage`、`parse_json_tolerates_unknown_fields`、导出/导入/备份/只读门禁、往返一致性），并补一条「旧版 config.json 文本 → 加载 → 写回 → 再加载」字段级等价金样；`to_json_string` 的键序因 `serde_json::Map` 为 BTreeMap 本就不保证，测试只比对解析后的值。

**1-B 公共品收口（P1-1，按子项分别定级）**
- `atomic_write`/`atomic_write_with`（**必要**）：`dd-host` 改为 `pub` 导出并把 `durable` 变体一并上移，删除 `dd-gui/src/settings.rs:1261-1375` 另一份；`usage.rs` 等 `pub(crate)` 调用点改用 `dd_host::atomic_write`。
- `IndexScope`（**建议做**，与文件搜索设置改动同批）：共享枚举放 `dd-ext`（`dd-gui` 已依赖它），`parse` 返回 `Option`；sidecar 侧 `None → Legacy` 内部态保留。
- `file://` URL（**可选**）：不是重复实现，是跨 crate 编解码契约。若收敛，把 `path_to_file_url` 与 `percent_decode` 放同一模块（如 `dd_ext::file_url`）并共享一组双向往返用例；`platform/paths.rs` 的 `split_file_url`/`to_windows_path` 是给第三方扩展的宽容解析，保持独立。不做也成立，但现有两端测试须保持互指。
- 模糊匹配（**撤回「统一引擎」建议**）：nucleo（根页过滤）、SkimMatcherV2（Everything 结果）、本地索引自研打分三者口径不同，统一会改变排序结果，属产品决策而非重构；现阶段只在 `fuzzy.rs` 与 `docs/search-file.md` 写明各自边界，不做代码合并。

**1-C 拆 `PaletteApp`（P0-1），分三步且每步可独立合并**
1. **收紧可见性**：6 个子状态字段从 `pub(crate)` 改为 `pub(in crate::app)`。`ui/`（13 个 impl 块）、`platform/window.rs`（1 个）的编译错误即改造清单——绘制函数改为接收显式状态引用（只读的 `&UiViewState`、`&ExtPool`；需要写入的改为返回动作或调用 `app` 层方法）。**补充**：crate 根级测试文件也直读子状态字段（`snapshot_tests.rs` 34 处、`doc_contract_tests.rs` 7 处、`test_support.rs` 1 处），需给子状态加 `#[cfg(test)]` 访问器方法，或把相关构造/断言辅助下沉到 `app` 下的测试模块。
2. **绘制层去 `impl PaletteApp`**：`ui/*.rs` 的 13 个 `impl PaletteApp` 块改成自由函数或 `PanelView<'a>` 视图结构；`platform/window.rs` 的块挪回 `app` 层。
3. **`PaletteApp` 顶层字段收敛**：把 `hc_poll_at`、`ime_composing` 两个散字段按归属并入子状态（如 `WindowState` / `UiViewState`），使 `PaletteApp` 只剩 6 个子状态字段。
- 护栏：每步跑 `snapshot_tests.rs` 金图与 `a11y_tests.rs`；不追求一次完成，允许「app 层先收紧、ui 层逐文件迁移」。

**1-D 超长函数拆分（P0-2）** —— 只拆不改语义：
- `handle_keys` 403 行：按「模态优先」拆 `handle_overlay_keys` / `handle_settings_keys` / `handle_root_keys` / `handle_page_keys` + 顶层路由。
- `draw_list` 339 行：拆「分组标题 / 行循环 / 内联文件区 / 空态与骨架 / 滚动收口」。
- `draw_settings` 317 行：左栏导航、内容区路由、底栏各自成函数。
- `ui()` 285 行：抽 `frame_poll_*`、`frame_interaction`（键位+尺寸）、`frame_paint`（绘制+浮层+chrome），主体回到 <80 行；`logic()` 同理抽最小化恢复与亮窗闸门两个子过程。
- `parse_json` 323 行随 1-A 消失；`PaletteApp::new` 200 行按子状态拆 6 个构造器；`message_loop` / `message_loop_unix`（210 / 204 行）与 `poll_hotkey`（211 行）在后续批次拆。
- 验收：拆分前后 `snapshot_tests`、`a11y_tests`、单测无差异。

**1-E 搜索扩展拆目录（P1-2）**
- 在 0-B 新 crate 内做：`search_index.rs` → `search_index/{config,roots,scan,index,query,cache}.rs`（`mod.rs` 再导出原公开项）；`bin/search.rs` → `main.rs`（薄壳+协议适配）+ `search/{everything,es_fallback,icons,items,invoke}.rs`。纯搬移，不改逻辑。

### 阶段 2 —— 护栏与零散项

- **架构守卫脚本**（并入 `test-suite.mjs run quality`，零依赖 Node）：① `ui/`、`platform/` 禁止 `impl PaletteApp`；② `lib.rs` 禁止新增 `recursion_limit` 提升；③ 单文件生产代码 > 1,500 行或单函数 > 120 行给出告警清单（先告警不拦截，清零后转拦截）。
- **`expect()` 清理（P2-1，非必须）**：只把 `app/keys/page_keys.rs:151/171/177` 三处改 `if let Some(...)`（状态机顺序一旦变化会 panic）；其余均为成立的不变量断言，保留。
- **工具脚本（P2-2）**：可归档/删除的是 `docscan.py`、`gui_e2e_parse.py`、`icon_acceptance.py`、`gen_icon.py`（动之前全仓 grep 本地引用）；`search_acceptance.py` 保留（现行文档 §10.2 引用）。
- **设置项单表（P2-3）**：只记录，暂不实施；等绘制/键位/持久化三处镜像再次造成漏改时再引入描述符表。

### 3.1 建议的 PR 切分与顺序

1. PR-1：0-A 测试外迁（纯搬移，diff 大但零逻辑变化）
2. PR-2：0-B `dd-ext-search` 拆分 + 四件工具/打包连带改动
3. PR-3：0-C（必做）+ 0-E（可选）+ 0-D（可选）
4. PR-4：1-A 设置 serde 化（单测兜底，单独 PR）
5. PR-5：1-B `atomic_write` 收敛（必做）+ `IndexScope` 共享（建议）
6. PR-6：1-C 第 1 步「收紧可见性」（影响面最大，单独 PR，靠编译器列清单）
7. PR-7：1-C 第 2/3 步 + 1-D 超长函数拆分（按文件分多次）
8. PR-8：1-E 搜索扩展拆目录
9. PR-9：阶段 2 架构守卫脚本

每一步的收口门禁：`node tools/test-suite.mjs run quality --platform windows`、`run core`、`run cli-integration`、`node tools/docscan.mjs`、`node tools/agent-context.mjs check`；发版相关结论仍以 `bash tools/package.sh` 产物为准。

---

## 4. 核对结论（2026-12-22 v1.1）

| 编号 | 核对结果 | 说明 / 修正点 |
|---|---|---|
| P0-1 | **确认需要修改** | 块数分布改为 app 31 / ui 13 / platform 1；顶层「5 个散字段」更正为 2 个（`hc_poll_at`、`ime_composing`）；方案补充 crate 根级测试文件直读字段的访问器需求 |
| P0-2 | **确认需要修改** | 函数长度按实测更正：`draw_list` 339、`draw_settings` 317、`parse_json` 323（原写 345/326/330）；>150 />80 改为 dd-gui 生产区 18 / 36（原写约 20 / 41） |
| P0-3 | **确认需要修改** | `Settings` 字段 41 个（39 配置 + `unknown` + `read_only`，原写 39）、`known_keys` 44 项（原写 47）、`parse_json` 323 行（原写 330）、`to_json_string` 100 行（原写 105）；方案补充「逐字段容错不可退化为整体失败」的 `deserialize_with` 约束与序列化字段口径 |
| P0-4 | **确认需要修改，方案已修正** | `chrono` 被 `builtins/calc.rs` 共用，**不能**随搜索移出 `dd-ext`；只移 `fuzzy-matcher` 与 `everything-ipc`。补充 4 个连带改动文件（`cli-integration.mjs`、`package.sh`、`glyph_coverage_check.mjs`、`test-suite-docs.test.mjs`） |
| P1-1 | **部分确认，拆开定级** | `atomic_write` 收敛=必要；`IndexScope` 共享=建议；`file://` 是跨 crate 契约、收敛可选；**模糊匹配「统一引擎」建议撤回**（三种打分口径不同，统一改变产品排序） |
| P1-2 | **确认需要修改** | 生产/测试拆分行数核实：`search_index.rs` 2,336 + 2,078；`bin/search.rs` 2,027 + 1,563 |
| P1-3 | **确认现象，降级为可选** | feature 门控需同时处理 `[[bin]] dd-ext-system` 的 `required-features` 与 `builtins/mod.rs` 断言测试；默认 `cargo test` 将不再覆盖停用代码，收益有限，不急 |
| P1-4 | **确认需要修改** | 行数核实：`aggregator/mod.rs` 1,356 行 / 测试 1,297 行；`app/mod.rs` 测试 755 行、4 个模块；`state.rs` 测试 1,097 行；方案可行（子模块可访问父私有项，`settings.rs` 已有 `mod tests;` 范式） |
| P1-5 | **确认需要修改** | Unix 分支范围更正为 310–776 约 467 行（原写 311–744 约 430 行）；Windows 分支仅约 60 行 |
| P1-6 | **确认现象，可选** | 收敛收益约 60 行重复样板，不影响正确性 |
| P2-1 | **确认，非缺陷** | 补全清单：dd-gui 生产区实为 15 处（`page_keys` 3、`confirm.rs` 2、`navigation.rs` 4、`ext_inprocess.rs` 2、`fallback_flow.rs` 1、`settings/search.rs` 1、`aggregator/items.rs` 1、`test_support.rs` 1），均为不变量断言；仅 `page_keys.rs` 3 处值得改 |
| P2-2 | **确认现象，范围更正** | `search_acceptance.py` 被现行文档 `docs/search-file.md` §10.2 引用，保留；仅 `docscan.py`、`gui_e2e_parse.py`、`icon_acceptance.py`、`gen_icon.py` 属可归档残留 |
| P2-3 | **确认，仅记录** | 计数复核：`backdrop` 12/56/56、`warm_capacity` 9/5/27；维持「暂不上描述符表」 |
| P2-4 | **确认，非代码问题** | 仅磁盘/备份提醒 |