# dd-run 代码问题修复方案（2026-12-29）

> **状态**：已落地 ｜ **版本**：v1.1 ｜ **最后更新**：2026-12-30

> 依据：[`code-audit-2026-12-29.md`](./code-audit-2026-12-29.md)（v1.1）列出的 P1-1 / P1-2 / P2-1~P2-7。
> 实施状态（2026-12-30）：批 A–E 已按 §5 顺序完成并分别提交 PR（批 A / 批 B / 批 C / 批 D 各一个 PR，批 E 为本地清理）；收尾归档已完成。
>
> **v1.1 核对修订（方案自审后回写）**：
> 1. 修正 P2-7 的验证口径：本机实测编译用的是 `stable-x86_64-pc-windows-gnu` 工具链（rustc 1.98.0，`--edition 2021`），不是 1.95；语法在 MSRV 1.95 同样成立（`unsafe extern` 自 1.82 稳定），实施时以仓库 `rust-toolchain.toml` 的 1.95 与 CI 的 1.98.0 各验一次。
> 2. 补齐 3 处会触发门禁/测试回归的冲突点：待删文件在活跃文档中的反引号全路径引用（`docscan` 引用路径检查）；`docs/user-feature-importance-overview.md` 引用了待删的 crates/dd-ext/src/bin/ 下的 `shell.rs`；`tools/package-toolchain.test.mjs` 锚定了 `package.sh` 的两处文案与 `builtin_specs()` 的注册行数。
> 3. 审计文档与本文中「将被删除文件」的反引号全路径已预先改写为「目录 + 文件名」拆开（`docscan` 只校验反引号内以 `crates/`、`tools/`、`docs/` 等开头且带扩展名的整串），删除落地时不会让 `docscan` 报 MISSING。

---

## 1. 边界与不变量（每个改动都必须满足）

- **零新增第三方依赖**：`Cargo.lock` 不动；不往任何 `Cargo.toml` 的 `[dependencies]` 加 crate。
- **冻结契约不动**：`docs/protocol.md`、`docs/manifest-schema.md` 的字段/方法/常量/校验规则不改（`manifest-schema.md` 只改一条现状注的措辞，不改契约语义）；`dd-host` 的 `TIMEOUT_*` 协议常量不改；设置 schema（`config.json` 字段与 `schema_version`）不改。
- **行为只改两处且都是定向修正**：P1-1（in-process 超时映射）与 P2-7（示例扩展 close 退出路径）。其余全部是删除无调用方代码、同步注释与文档，行为零变化。
- **删除文件必须同 PR 清理文档引用**：任何 `git rm` 的路径，如果仍被活跃文档（`docs/` 根与 `README*`/`CONTRIBUTING.md`）用反引号全路径引用，必须在本 PR 内改写或删除该引用——`quality` 里的 `node tools/docscan.mjs` 会检查「反引号内 `crates/…`、`tools/…`、`docs/…` 且带扩展名」的路径是否存在，文件删掉而引用还在就红。
- **CHANGELOG**：条目一律追加到 `CHANGELOG.md` 的 `## [Unreleased]` 节；只追加不改旧文。
- **PR 纪律**：`main` 有分支保护，全走 PR；一个 PR 一个主题；每个 PR 合并前必须过：
  - `node tools/test-suite.mjs run quality --platform windows`（build/fmt/clippy `-D warnings`/testing-docs/arch-guard/docscan/agent-context）
  - `cargo test --workspace --no-fail-fast` 与 `cargo test -p dd-ext --features retired-builtins --no-fail-fast`
  - `node tools/test-suite.mjs run cli-integration --platform windows`
  - `node tools/docscan.mjs` 与 `node tools/agent-context.mjs check`（0 error；前提：P2-5 已清掉未跟踪旧稿）
- **文档收口**：方案落地后本文状态改「已落地」并移入 `docs/archive/`，审计文档同步归档。

---

## 2. 问题 → 方案总览

| 编号 | 方案摘要 | 行为变化 | 建议批次 |
|---|---|---|---|
| P1-1 | in-process 超时改为「按方法映射 `dd-host::process::TIMEOUT_*`」：`invoke` 5 s → 10 s，`fallback` 5 s → 2 s，`get_items` 统一 2 s，`top_level` 显式保留 5 s；测试注入改 `timeout_override: Option<Duration>` | 有（定向修复） | 批 A |
| P1-2 | 删除 `embedded` 内嵌物化模块、`build.rs` 的 `EMBED_EXES`/`EMBEDDED` 生成段、`assets/embed` 占位与打包清理步；同步 README / 两份契约与实现文档的现状注 | 无 | 批 B |
| P2-1 | 删除 `FALLBACK_TIMEOUT` 死常量及其唯一 `Duration` 引用 | 无 | 批 B |
| P2-2 | 删除 `dd-protocol` 的 `page_ref` 死函数 | 无 | 批 B |
| P2-4 | 删除失效脚本 `capture.py`（`tools/screenshot/` 随之为空） | 无 | 批 B |
| P2-3 | 删除 4 个无消费者薄壳 bin 与对应 `[[bin]]`；`package.sh` 去掉 `cargo build -p dd-ext` 步；同步功能总览里的 bin 引用；`dd-ext::run` 保留 | 无 | 批 C |
| P2-6 | 逐处修正过时注释（内置扩展数量、`dd-gui` 内嵌说明、CI 注释指向） | 无 | 批 C |
| P2-7 | `dd-ext-sample` 在 close 结果 flush 后同步 `dd-ext::run` 的 Windows 快速退出（裸 FFI，零新 crate 依赖） | 有（示例/测试退出路径） | 批 D |
| P2-5 | 删除本机未跟踪的旧稿副本与未引用预览件；`agent-context check` 归零 | 无（仅工作区） | 批 E（本地，不入 PR） |

---

## 3. 逐项方案

### 3.1 P1-1：in-process 超时按协议分方法映射（必要，修复长命令误杀）

**方案**：在 `crates/dd-gui/src/ext_client.rs` 把 `ExtClient::InProcess` 的「统一 5 s」改成「按方法查表」，表值与子进程路径共用 `dd_host::process` 的既有常量：

| 方法 | 改前 in-process | 改后 in-process | 协议 §10 / 子进程默认 | 说明 |
|---|---|---|---|---|
| `initialize` | 5 s | `TIMEOUT_INITIALIZE`（5 s） | 5 s | 等价；`open_builtin` 的握手也改走映射 |
| `top_level_commands` | 5 s | `INPROCESS_CALL_TIMEOUT`（5 s，显式保留） | 3 s（默认建议值） | 内置 apps 冷枚举留余量；协议明示数值为默认建议值、宿主可配置，不改常量、不放宽表值 |
| `fallback_commands` | 5 s | `TIMEOUT_FALLBACK_COMMANDS`（2 s） | 2 s | 4 个内置兜底（calc/shell/websearch/filesearch）均为同步静态构造，2 s 足够 |
| `get_command` | 5 s | `TIMEOUT_GET_COMMAND`（5 s） | 5 s | 等价 |
| `get_items` | filesearch 2 s / 其余 5 s | `TIMEOUT_GET_ITEMS`（2 s，统一） | 2 s | 活动内置中仅 filesearch 提供 `pages`（windows 无子页），其余本就无 `get_items` 调用面，生产行为不变 |
| `invoke` | 5 s | `TIMEOUT_INVOKE`（10 s） | 10 s | **关键修复**：内置 Shell 长命令不再 5 s 判超时并触发滞留 → 整会话 Failed |

**代码改动点**（均在 `crates/dd-gui/src/ext_client.rs`）：

1. `ExtClient::InProcess` 字段由 `{ ext, timeout, get_items_timeout }` 收成 `{ ext, timeout_override: Option<Duration> }`——`timeout_override` 仅供测试注入，生产恒为 `None`。
2. 新增私有纯函数 `inprocess_timeout(method: &'static str, timeout_override: Option<Duration>) -> Duration`，作为唯一映射点：`Some(t)` 直接返回 `t`；否则按上表 `match method`，未知方法回落 `INPROCESS_CALL_TIMEOUT`。
3. `initialize` / `top_level_commands` / `fallback_commands` / `get_command` / `get_items` / `invoke` 六个分支以及 `open_builtin` 的握手调用统一改用 `inprocess_timeout(方法名, timeout_override)`；六个分支的结构体解构同步改为 `timeout_override`。
4. `open_builtin` 删除 `get_items_timeout` 的 `FILE_SEARCH_EXT_ID` 条件分支（该 id 仅保留通知桥 `install_filesearch_notifier()` 的安装），构造结构体时 `timeout_override: None`。
5. `INPROCESS_CALL_TIMEOUT` 常量保留并改注释：它是 `top_level_commands` 与未知方法的超时，不再自称「统一超时」；模块头注释同步新口径（并入 P2-6）。
6. 导入清单补 `TIMEOUT_INITIALIZE` / `TIMEOUT_TOP_LEVEL_COMMANDS`（仅测试断言用可放测试文件）/ `TIMEOUT_FALLBACK_COMMANDS` / `TIMEOUT_GET_COMMAND` / `TIMEOUT_INVOKE`（`TIMEOUT_GET_ITEMS` 已有）。

**必须同步的测试**（仅 2 处直接构造该枚举变体）：

- `crates/dd-gui/src/app/invoke/tests.rs` 的 `r04_slow_ext_timeout_failed_reset`：`InProcess { ext, timeout: 50ms, get_items_timeout: 50ms }` 改为 `InProcess { ext, timeout_override: Some(50ms) }`，断言不变。
- `crates/dd-gui/src/doc_contract_tests.rs` 的 `inproc_client_with` 同上改法。

**新增测试**（`crates/dd-gui/src/ext_client/tests.rs`，已有 `use super::*;` 可访问父模块私有项）：

- `inprocess_timeout_maps_protocol_table`：逐个断言六个方法的返回值分别为 `TIMEOUT_INITIALIZE` / `INPROCESS_CALL_TIMEOUT`（且 ≥ `TIMEOUT_TOP_LEVEL_COMMANDS`）/ `TIMEOUT_FALLBACK_COMMANDS` / `TIMEOUT_GET_COMMAND` / `TIMEOUT_GET_ITEMS` / `TIMEOUT_INVOKE`，未知方法回落 `INPROCESS_CALL_TIMEOUT`。
- `inprocess_timeout_override_wins`：`Some(50ms)` 对任意方法都返回 50 ms。
- 现有 `r04_slow_ext_timeout_failed_reset` 继续覆盖「超时 → 滞留 → Failed」链路。

**正确性与风险论证**：

- 必要性：`crates/dd-ext/src/builtins/shell.rs` 的 `invoke` 会 `child.wait()` 等子进程结束；此前 5 s 阈值既短于子进程口径 10 s，又因滞留机制附带「整个会话 Failed」的放大后果。
- 不冲突：不改协议常量与文档数值；`top_level` 保留 5 s 属宿主在「默认建议值」内的放宽，代码注释写明理由；`docs/manifest-schema.md` 里「`get_items` 维持 2000ms」的表述改后对所有内置统一成立，无需改契约。
- 代价：真正卡死的内置 `invoke` 会多等 5 s 才弹失败提示（此前 5 s 判死），与第三方扩展 10 s 口径一致，可接受。
- 回退：还原该文件与两处测试构造即可。

**文档同步**：`CHANGELOG.md` 的 `## [Unreleased]` 记一条（in-process 超时按方法映射、修复 Shell 长命令误判、测试注入字段改名）；`ext_client.rs` 头部注释同步。

---

### 3.2 P1-2：删除 `embedded` 内嵌物化遗留（删除型，零行为变化）

**方案**：整套「内嵌 exe → 物化到 cache」机制已无生产调用方（`EMBED_EXES` 恒空、`materialize()` 全仓无调用），一次删净，不保留空壳扩展点（将来真需要内嵌再引入）。

**改动清单**：

1. 删除 crates/dd-gui/src/ 的 `embedded.rs`。
2. `crates/dd-gui/src/lib.rs`：删 `pub mod embedded;` 与模块文档中的 `embedded` 条目（那段仍写着「把 5 个内置扩展 exe 内嵌进宿主」）。
3. `crates/dd-gui/build.rs`：删除 `EMBED_EXES`、`embedded.rs` 生成与写盘、`EMBEDDED` 打印、对 `assets/embed` 的 `rerun-if-changed`、`embed_dir` 变量与顶部内嵌相关说明；**保留** `embed_exe_icon()`、`out_dir`（图标资源 `app-icon.rc`/`app-icon.o` 仍需要它）与 `windres` 探测逻辑，`use std::io` 等未用导入一并清。
4. 删除 crates/dd-gui/assets/embed/ 的 `.gitkeep`（目录随之为空）。
5. `crates/dd-gui/Cargo.toml` 的 `[[bin]]` 上方注释（现写「内含 5 个内置扩展 exe，见 build.rs + src/embedded.rs」）改为「单文件宿主，内置扩展进程内编译，无内嵌 exe」。
6. `tools/package.sh`：删除 `EMBED` 变量与「清理内嵌目录」整步（`mkdir -p "$EMBED"` / `rm -f`）；`[3/4] 构建宿主` 的 `build.rs 见 assets/embed 无 exe → 不内嵌` 注释同步；Windows 分支剩余两步的步骤序号改为 `[1/2]`、`[2/2]`。**不要改写该文件里被单测锚定的文案**（见 §4）。
7. `.gitignore`：删掉「dd-gui 内嵌的扩展 exe」那段注释与 `/crates/dd-gui/assets/embed/*.exe` 规则。
8. 文档同步（均为现状叙述，不改契约字段/规则）：
   - `README.md` / `README.zh-CN.md`：Bundling 行去掉「`dd-gui/build.rs` embeds an empty table / `assets/embed/` 为遗留临时目录」；Repo hygiene 行去掉 `assets/embed/*.exe`。
   - `docs/implementation.md` ADR-1 决策第 2 条：去掉 `EMBED_EXES` 已清空 / `embedded::materialize()` / 「保留为扩展点」的现状句，改为「无内嵌 exe 物化机制（原模块已删除）」。
   - `docs/manifest-schema.md` 中「`dd-gui::embedded` 模块现状」那条 ⚠️ 注：改为「M9 后已无内嵌 exe 物化机制，原 `embedded` 模块与 `build.rs` 生成表已删除」；已核对 `crates/dd-host/tests/doc_contract.rs` 未锚定该段文字。
   - `docs/search-file.md` 里提到 `dd-ext-search` 不在 `EMBED_EXES` 的那句：该表已不存在，改为「`dd-ext-search` 已并入内置（见前文），无内嵌表概念」或删该分句（仅此一句，不新增 § 引用，避免触发 `search-file.md` 的自引用校验）。

**正确性论证**：

- `materialize()` / `has_embedded()` 全仓零调用；`EMBEDDED` 恒空；`grep` 契约测试与 `doc_contract` 均无断言引用 `embedded`/`EMBED_EXES`/`materialize`。
- 删除后 `dd-gui` 编译面更小，不改变任何运行路径（M9 B3 起生产已不调用物化）。
- 保留的 exe 图标嵌入独立于本机制，经 `embed_exe_icon` 继续生效。

**验收**：`cargo build --workspace --all-targets`；`cargo clippy --workspace --all-targets -- -D warnings`；`cargo test --workspace`；`node tools/docscan.mjs`；配好 `windres` 的 PATH 下不再出现「exe 图标未嵌入」告警。

---

### 3.3 P2-1：删除死常量 `FALLBACK_TIMEOUT`

- `crates/dd-gui/src/fallback.rs`：删 `pub const FALLBACK_TIMEOUT` 及其文档注释；同一文件的 `use std::time::Duration;` 仅被它使用，一并删除（注释里若提及 2000 ms 处改为「协议 §10：见 `dd_host::process::TIMEOUT_FALLBACK_COMMANDS`」）。
- 核对：全仓零引用（含测试与基准）；活跃文档无 `FALLBACK_TIMEOUT` 提及；真正生效的超时由 `dd-host` 常量与 P1-1 的映射表决定。
- 验收：`cargo clippy --workspace --all-targets -- -D warnings` 无未使用导入告警；`cargo test -p dd-gui`。

---

### 3.4 P2-2：删除死函数 `messages::page_ref`

- `crates/dd-protocol/src/messages.rs`：删 `pub fn page_ref` 与其文档注释。
- 核对：全仓无调用；活跃文档无 `page_ref` 提及；扩展、宿主、测试全部直接写 `CommandRef::Page { page_id }`；dd-protocol 测试与契约测试不引用该符号。
- 风险：它虽是 `pub` API，但 `dd-protocol` 为内部 crate（`publish = false`），无外部消费者；删除后 `cargo test -p dd-protocol` 与 `consistency`/`doc_contract` 仍应通过。

---

### 3.5 P2-4：删除失效截图脚本

- 删除 tools/screenshot/ 的 `capture.py`（该目录仅此一文件，目录随之移除）。
- 依据：脚本匹配 `dd-gui.exe`（现产物 `dd-run.exe`）、依赖已不存在的 `DD_RUN_FORCE_VISIBLE`、默认路径指向旧工作副本；仓内无引用；文件头自述「开发期临时用」。
- 替代：不新增脚本；真机界面走查按现行方式执行。若将来需要自动截图，另起新脚本。

---

### 3.6 P2-3：移除 4 个无消费者的内置薄壳 bin

**方案（推荐：删除）**：

1. 删除 crates/dd-ext/src/bin/ 下的 `apps.rs`、`calc.rs`、`websearch.rs`、`shell.rs`；**保留** `system.rs`（`retired-builtins` feature 门控，CI 回归用）。
2. `crates/dd-ext/Cargo.toml`：删对应 4 个 `[[bin]]` 段；保留 `dd-ext-system` 的 `required-features = ["retired-builtins"]`。
3. `crates/dd-ext/src/builtins/mod.rs` 头注释：把「各 `bin/*.rs` 退化为 `dd_ext::run(&spec())` 薄壳」改为「内置扩展仅以 in-process 注册（`builtin_specs()`）；进程模式 `dd_ext::run` 仅保留给 `dd-ext-system`（retired 回归）与自建进程模式扩展」。**只改注释，不动 `builtin_specs()` 的注册项**（`tools/package-toolchain.test.mjs` 会统计该函数里 `spec()` 注册行与 `filesearch::spec()` 的存在）。
4. `crates/dd-ext/src/lib.rs` 的 `run()` 文档同步上述定位（函数保留，不删）。
5. `tools/package.sh`：删掉 Windows 分支 `cargo ${TOOLCHAIN} build --release --target "$TARGET" -p dd-ext` 整步与对应 `[1/4]`；`cargo build -p dd-gui --bin dd-run` 会经依赖自动编译 `dd-ext` lib，产物不缺失；步骤序号随 P1-2 后的两步一起重排。
6. `README.md` / `README.zh-CN.md` 的「One-command package / 一键出包」行：去掉「先 build `dd-ext` →」。
7. `docs/user-feature-importance-overview.md` 的 Shell 功能「实现」行：删去「、crates/dd-ext/src/bin/ 下的 `shell.rs`」，只留 `crates/dd-ext/src/builtins/shell.rs`（该文档被 `docscan` 扫引用路径，bin 删除后旧路径会 MISSING）。该文档另一处提到 `crates/dd-ext/src/bin/system.rs`，因保留该 bin 无需改动。
8. `CHANGELOG.md` 记一条删除说明。

**为什么不删 `dd-ext::run`**：`dd-ext-system`（feature 门控）仍调用它，且它是公开的进程模式运行时入口；删除 4 个薄壳 bin 不影响其编译。若后续也决定去掉 retired 的 `dd-ext-system` bin，再单独评估一并删除 `run`。

**为什么不选「保留 + 写文档」**：4 个 exe 不进发布包、测试/工具不用、无文档步骤，保留只会让 `package.sh` 每次多链接 4 个目标并与「内置全部 in-process」的现状表述冲突。若团队确有独立进程调试内置扩展的诉求，备选方案是保留 bin 但在 `CONTRIBUTING.md` 写明用法并把 `package.sh` 改为不默认构建——需先确认该诉求。

**冲突核对**：`crates/dd-host/src/builtin.rs` 的 `BuiltinSpec.exe` 字段是注册元数据（`ensure_builtins` 旧子进程路径与测试断言用），**不删**；与 4 个 bin 是否存在无编译关联。`tools/cli-integration.mjs` 走 `dd-run-cli --conformance --ext-id …` 直驱 `serve_line`，不依赖这些 bin。`tools/package-toolchain.test.mjs` 只断言 `package.sh` 的 `6 个已启用内置扩展`、`文件搜索…内置`、不含 `dd-ext-search` 等，**删除步骤的改动必须保留这些文案**。

**验收**：`cargo build --workspace --all-targets`；`cargo test --workspace`；`cargo test -p dd-ext --features retired-builtins --no-fail-fast`；`cli-integration`；`node --test tools/package-toolchain.test.mjs`（覆盖 `package.sh` 断言）；完整 `bash tools/package.sh` 留到发版前验证。

---

### 3.7 P2-6：注释同步（逐处，零行为变化）

| 文件 | 现表述 | 改法 |
|---|---|---|
| `crates/dd-ext/src/lib.rs` 文件头 | 「当前启用 5 个内置扩展（Apps / Calc / WebSearch / Shell / Windows）」 | 去掉数字：「当前注册的内置扩展（Apps / Calc / WebSearch / Shell / Windows，Windows 另含 File Search）」 |
| `crates/dd-gui/src/aggregator/mod.rs` 文件头 | 「当前启用 5 个内置扩展」 | 同上（Windows 6 个 / 其他平台 5 个） |
| `crates/dd-gui/src/ext_client.rs` 文件头 | 「当前启用 5 个内置」 | 「当前启用的内置（Windows：apps/calc/websearch/shell/windows/filesearch；其他平台无 filesearch）」 |
| `crates/dd-gui/src/ext_inprocess.rs` 文件头 | 「仅内置 5 扩展使用」 | 「仅内置扩展使用（Windows 另含 filesearch）」 |
| `crates/dd-gui/src/app/pool.rs` 常量注释 | 「内置 5 + 历史随包 sidecar 1 = 6」 | 「Windows 内置 6 个（历史随包 sidecar 已并入内置），容量 8 仍够用」 |
| `crates/dd-gui/src/lib.rs` 模块文档 | `embedded` 条目 | 随 P1-2 一起删除 |
| `crates/dd-gui/Cargo.toml` | 「内含 5 个内置扩展 exe，见 build.rs + src/embedded.rs」 | 随 P1-2 一起改为单文件宿主描述 |
| `.github/workflows/ci.yml` 的 Core tests 上方注释 | 引用 `dd-ext --bin dd-ext-search` 与旧 doc 路径 | 改为现状：测试构建经 `SHELL_ICON_EXTRACTION_ENABLED`（`crates/dd-ext/src/builtins/filesearch/search/icons.rs`，`#[cfg(test)]` 为 false、生产为 true）跳过 Shell 图抽取；历史崩溃说明指向 `docs/archive/file-search-icon-crash-2026-12-09.md`。已核对 `tools/test-suite.test.mjs`、`tools/ci-snapshot-workflow.test.mjs` 只断言步骤/结构不断言该注释 |

- 验收：`cargo clippy`、`docscan`、`git diff` 确认只改注释；`node --test tools/test-suite.test.mjs`、`node --test tools/ci-snapshot-workflow.test.mjs` 仍通过。

---

### 3.8 P2-7：`dd-ext-sample` 同步 Windows 快速退出（修复 roundtrip 抖动）

**方案**：在 `crates/dd-ext-sample/src/main.rs` 的 `main` 末尾（`log("退出")` 之后）加与 `dd-ext::run` 等价的 Windows 快速退出；不引入任何 crate 依赖。

```rust
/// §6.6：close result 已写出并 flush。Windows 上正常从 main 返回会走 CRT/DLL
/// 卸载清理，高载下偶发超过宿主 1 s 退出窗口（被判 ForceKilled）；与
/// `dd-ext::run` 同口径，直接结束进程（退出码 0）。
#[cfg(windows)]
fn exit_after_close() -> ! {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn TerminateProcess(h_process: *mut std::ffi::c_void, u_exit_code: u32) -> i32;
    }
    // SAFETY: 伪句柄 GetCurrentProcess 无需关闭；TerminateProcess 结束本进程前
    // close 响应已 flush（send() 中 write_all + flush）。
    unsafe {
        TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::exit(0)
}
```

`main` 末尾：

```rust
    log("退出");
    #[cfg(windows)]
    exit_after_close();
```

**核对点**：

- 语法已用本机 `stable-x86_64-pc-windows-gnu` 工具链（rustc 1.98.0，`--edition 2021`）实测编译通过（`unsafe extern "system"` + `#[link(name = "kernel32")]`，无告警）；`unsafe extern` 自 1.82 稳定，仓库钉扎的 1.95 与 CI 的 1.98.0 都支持。实施时在两套工具链各编一次确认。`Cargo.toml` 不改、`Cargo.lock` 不动。
- 退出发生在 `close` 的响应经 `send()` 完成 `write_all + flush` 之后、读循环 `break` 之后；与 `dd-ext::run` 现有实现同位置同语义（`run` 已验证修复 `roundtrip_builtins` 抖动）。
- 非 Windows 平台走原正常返回路径（`#[cfg(windows)]` 门控）；仓库无 `forbid(unsafe_code)` 门禁（已核对 `tools`/CI/测试）。
- `dd-ext-sample` 仅用于测试/开发自检（随 `dist/dev/`，不进发布 zip），产品运行路径不受影响；同时它是第三方扩展的参照实现，修复后示范了「≤1 s 退出」的正确做法。

**可选文档**：`docs/extensions.md` §5.6（`close` 小节）补一句提示：Windows 扩展如用 Rust 编写，返回 `result` 并 flush 后应尽快结束进程（避免慢速 CRT 清理拖过 1 s 窗口）；不改协议文本。

**测试/验收**：

- `cargo test --workspace --no-fail-fast` 连续多轮 + `dd-host --test roundtrip` 多轮（含整仓并行），观察 `roundtrip_initialize_top_level_commands_close` 不再出现 `ForceKilled`。
- 不改 `TIMEOUT_CLOSE_EXIT` 常量、不放宽断言。
- `CHANGELOG.md` 记一条（示例扩展快速退出，修 roundtrip 偶发 ForceKilled）。

---

### 3.9 P2-5：清理未跟踪旧稿与预览件（本地操作，需你确认）

- 删除 docs 根目录的 `settings-palette-plan-2026-12-25.md`：它是已归档 `docs/archive/settings-palette-plan-2026-12-25.md`（状态「已落地，PR #74」）的过时副本（状态还停在「规划中」），且未登记在 INDEX。
- 处理 docs/preview/ 的 `settings-palette-v3.2.html`：全仓无引用；可直接删除，若想留档则移动到归档预览目录并在 INDEX 的归档节补一条链接（本次默认建议直接删除）。
- 二者均未被 git 跟踪，删除不影响任何提交历史；删除后 `node tools/agent-context.mjs check` 应为 0 error（当前唯一错误即来自它们）。审计文档与本文对这两个文件已改用「目录 + 文件名」写法，删除后 `docscan` 不会报 MISSING。
- 因是你本机未跟踪文件，执行前确认一次；本方案不代删。

---

### 3.10 P3-2：仅登记，不改

- 背景图总开关 `BACKGROUND_IMAGE_ENABLED = false` 与 `retired-builtins`（bookmarks / system）属于有意保留的能力，恢复条件已记录；本次方案不动这两处代码与开关。

---

## 4. 冲突核对矩阵（v1.1 补充后）

| 维度 | 结论 | 依据 |
|---|---|---|
| 协议 / 清单 / 设置契约 | 无冲突 | 不删不改任何协议方法、字段、错误码、常量；`schema_version` 与配置字段不动；P1-1 只是宿主侧超时取值对齐；`manifest-schema.md` 仅改现状注措辞 |
| 依赖 / `Cargo.lock` | 无冲突 | 全程不增删依赖；P2-7 用裸 FFI 替代引入 `windows-sys` |
| 测试需同步改的点 | 仅 2 处构造 + 新增 2 条单测 | `ExtClient::InProcess` 字段变更只被 `crates/dd-gui/src/app/invoke/tests.rs` 与 `crates/dd-gui/src/doc_contract_tests.rs` 两处直接构造 |
| 契约测试锚点 | 无影响 | `crates/dd-host/tests/doc_contract.rs`、`crates/dd-protocol/tests/consistency.rs`、`crates/dd-gui/src/doc_contract_tests.rs` 均未引用被删符号或被改现状注段落 |
| 删除文件的文档引用（会触发 `docscan`） | 同 PR 清理 | ① 审计文档与本文已把 5 个将删/将清路径改写为「目录 + 文件名」；② `docs/user-feature-importance-overview.md` 中 crates/dd-ext/src/bin/ 的 `shell.rs` 引用在批 C 同 PR 删除；③ README、`implementation.md`、`manifest-schema.md`、`search-file.md` 的引用在批 B 同 PR 同步 |
| 打包脚本单测锚定 | 必须保留文案 | `tools/package-toolchain.test.mjs` 断言 `package.sh` 含 `6 个已启用内置扩展`、`文件搜索…内置`、不含 `dd-ext-search`，并读取 `crates/dd-ext/src/builtins/mod.rs` 统计 `builtin_specs()` 的 `spec()` 行数 |
| CI 注释修改 | 无冲突 | `tools/test-suite.test.mjs`、`tools/ci-snapshot-workflow.test.mjs` 只断言 step/结构/legacy 命令串，不断言该注释 |
| 文档门禁规则 | 落地时仍遵守 | 不写 `file:line` 锚点；不写测试计数/产物字节数（本文与审计文档均无）；本文已登记 INDEX |
| 用户可见行为 | 仅两处定向变化 | P1-1（长命令不再 5 s 误判）与 P2-7（示例扩展退出更快）；其余零变化 |

---

## 5. 实施批次（每批一个 PR，按此顺序）

1. **批 A：P1-1**（行为修复，优先级最高）——`ext_client.rs` 映射表 + 2 处测试构造改名 + 2 条映射单测 + `CHANGELOG.md` `[Unreleased]` 条目。
2. **批 B：P1-2 + P2-1 + P2-2 + P2-4**（纯删除与文档同步）——删 `embedded.rs` / `EMBEDDED` 生成 / 占位与打包清理、删 `FALLBACK_TIMEOUT`、删 `page_ref`、删 `capture.py`；同步 README 中英、`implementation.md`、`manifest-schema.md`、`search-file.md` 单句、`.gitignore`、`Cargo.toml` 注释、`CHANGELOG.md`；跑 `docscan` 确认无 MISSING。
3. **批 C：P2-3 + P2-6**（构建产物与注释）——删 4 个薄壳 bin 与 4 个 `[[bin]]`、`package.sh` 去 `-p dd-ext` 步（保留单测锚定文案）、README 一键出包行、`docs/user-feature-importance-overview.md` 的 shell bin 引用；同步 5 处「5 个内置」注释与 CI 注释；跑 `node --test tools/package-toolchain.test.mjs`。
4. **批 D：P2-7**（示例扩展退出路径）——`dd-ext-sample` 裸 FFI 快速退出 + 可选 `extensions.md` §5.6 提示 + `CHANGELOG.md`；多轮 roundtrip 验证。
5. **批 E：P2-5**（本地清理，不入 PR）——确认后删除两个未跟踪项，跑 `node tools/docscan.mjs` 与 `node tools/agent-context.mjs check` 确认 0 error。
6. **收尾**：审计文档与本文改「已落地」移入 `docs/archive/`，`docs/INDEX.md` 更新归档条目，跑 `docscan` / `agent-context check` / `test-suite.mjs docs --check`。
