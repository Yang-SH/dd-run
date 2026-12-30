# dd-run 代码核对与问题记录（2026-12-29）

> **状态**：已落地 ｜ **版本**：v1.1 ｜ **最后更新**：2026-12-30

> 范围：`main` @ `8c777a7` 工作区（含 2 个未跟踪项），只读核对，**未改任何源码/配置**。
> 目的：逐项核对现有代码「是否必要、是否有作用、是否无错漏、是否有明确用处」，把发现的问题先记录在此，待确认后再决定是否修。
> 锚点约定：本文按 `docscan` 规则不使用 `file:line` 行号，只用「文件 + 符号名」定位。
> 修复方案（逐项改动点、测试同步、分批 PR）：见 [`code-audit-remediation-plan-2026-12-29.md`](./code-audit-remediation-plan-2026-12-29.md)。
>
> **v1.1 复核注记（同日第二轮）**：工作区与 `main` 无变化，逐条复验 P1-1 / P1-2 / P2-1~P2-6 结论均仍成立；`clippy`、`docscan`、`arch-guard` 复跑仍为原结果。新增结论 1 条：原 P3-1 的 roundtrip 偶发 `ForceKilled` 已定位到根因，升级为 **P2-7**（`dd-ext-sample` 未同步 `dd-ext::run` 的 Windows 快速退出规避）。

---

## 1. 核对基线（工具与门槛实测）

| 检查 | 方式 | 结果 |
|---|---|---|
| 编译 + lint | `cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets` | 0 告警（唯一输出为本机 `PATH` 缺 `windres.exe` 的 `build.rs` 环境提示，非代码问题） |
| 未使用依赖 | `cargo-machete` | 未发现未使用依赖 |
| 工作区单测 | `cargo test --workspace --no-fail-fast` | 仅 1 项失败：`dd-host --test roundtrip::roundtrip_initialize_top_level_commands_close`（优雅关闭判 `ForceKilled`）；隔离单跑该用例 10 次全过，整二进制并发 / 整仓跑时偶发失败，根因见 P2-7 |
| 文档链接扫描 | `node tools/docscan.mjs` | 链接与引用路径均 OK |
| 文档/上下文门禁 | `node tools/agent-context.mjs check` | **1 error**：`R-INDEX-1` 指向未跟踪的 docs 根目录的 `settings-palette-plan-2026-12-25.md`，见 P2-5 |
| 架构守卫 | `node tools/arch-guard.mjs` | 0 error / 0 warn |
| 零引用与仅测试引用扫描 | 全仓词频 + 文件集脚本 | 零引用 `pub` 项 3 处（P1-2 / P2-1 / P2-2），其余 `pub` 项均有生产路径或测试引用 |
| 资源与脚本引用 | 逐文件全仓 grep | tools/screenshot/ 的 `capture.py` 无引用且已失效（P2-4）；其余资产/探针/示例均有用处 |
| 设置项落地 | `Settings` 全部字段逐个统计生产引用 | 全部在运行期被读取/应用，无「只存不用」的设置 |
| 卫生项 | `TODO/FIXME/HACK`、生产 `unwrap/expect`、`#[allow]` | 生产区无待办标记；`unwrap` 仅 1 处固定长度切片（安全）；`#[allow]` 仅 `too_many_arguments` 等少量 |

---

## 2. 发现的问题

级别：**P1** = 行为/生命周期口径有误需处理；**P2** = 死代码、失效工具或门禁卫生项；**P3** = 仅登记（观察项 / 有意保留）。

| 编号 | 级别 | 类别 | 一句话问题 |
|---|---|---|---|
| P1-1 | P1 | 错漏 | in-process 调用统一用 5 s 超时，`invoke` / `fallback_commands` / `top_level_commands` 未按协议 §10 分方法取值；内置命令耗时超过 5 s 会被判超时并把该内置扩展整会话标 Failed |
| P1-2 | P1 | 无用处（死代码） | `dd-gui/src/embedded.rs` 整个内嵌物化模块 + `build.rs` 的 `EMBEDDED` 生成段已无任何调用方（`pub` 项，编译器不告警） |
| P2-1 | P2 | 死常量/重复定义 | `dd-gui/src/fallback.rs` 的 `FALLBACK_TIMEOUT` 全仓零引用，与 `dd-host` 的 `TIMEOUT_FALLBACK_COMMANDS` 重复 |
| P2-2 | P2 | 死辅助函数 | `dd-protocol` 的 `messages::page_ref` 全仓零引用 |
| P2-3 | P2 | 无消费者的构建产物 | 4 个内置薄壳 bin（`dd-ext-apps` / `-calc` / `-websearch` / `-shell`）宿主已不走进程，测试、工具与发布包均不使用，但 `package.sh` 每次仍构建 |
| P2-4 | P2 | 失效工具脚本 | tools/screenshot/ 的 `capture.py` 写死旧进程名/旧环境变量/旧路径，已不可用且无引用 |
| P2-5 | P2 | 工作区残留致门禁失败 | 未跟踪的 docs 根目录的 `settings-palette-plan-2026-12-25.md`（旧稿副本）使 `agent-context check` 报错；另有未跟踪的 docs/preview/ 的 `settings-palette-v3.2.html` |
| P2-6 | P2 | 注释/文档漂移 | 多处源码注释仍写「当前启用 5 个内置扩展」「把 5 个内置 exe 内嵌进宿主」，与现状（Windows 6 个、不内嵌）不符；CI 注释引用已删除的 `dd-ext --bin dd-ext-search` |
| P2-7 | P2 | 错漏（测试/示例扩展） | `roundtrip` 关闭用例偶发 `ForceKilled`：`dd-ext::run` 已加 Windows `TerminateProcess(0)` 快速退出规避（修 `roundtrip_builtins` 抖动），但 `dd-ext-sample` 的 `main` 未同步，正常返回走 CRT/DLL 卸载在高载下可超宿主 1 s 关闭窗口 |
| P3-2 | P3 | 有意保留（登记） | 背景图功能总开关为 `false`（相关界面卡、解码/渲染路径暂不可达）；`bookmarks` / `system` 停用扩展由 `retired-builtins` feature 门控保留 |

### P1-1 in-process 超时与协议 §10 分方法口径不一致

- **现状**：`crates/dd-gui/src/ext_client.rs` 的 `INPROCESS_CALL_TIMEOUT` 为统一 5 s。`open_builtin` 只给文件搜索的 `get_items` 单独用了 `TIMEOUT_GET_ITEMS`（2 s）；其余方法一律传 `*timeout`：
  - `top_level_commands` 传 `*timeout`（5 s）；子进程侧 `TIMEOUT_TOP_LEVEL_COMMANDS` = 3 s；
  - `fallback_commands` 传 `*timeout`（5 s）；子进程侧 `TIMEOUT_FALLBACK_COMMANDS` = 2 s；
  - `invoke` 传 `*timeout`（5 s）；子进程侧 `TIMEOUT_INVOKE` = 10 s。
  - 协议表：`docs/protocol.md` §10 与 `crates/dd-host/src/process.rs` 的 `TIMEOUT_*` 常量组。
- **影响**：内置 Shell 扩展 `invoke` 会等待子进程（`crates/dd-ext/src/builtins/shell.rs` 多处 `child.wait()`），运行超过 5 s 的命令（如 `ping -n 6`）会被宿主在 5 s 判 `Timeout`，同时 in-process 扩展对象随线程滞留，`store_warm_process`（`crates/dd-gui/src/app/pool.rs`）里的 `is_in_process_hung()` 分支直接把该扩展标 Failed 整个会话。`top_level` / `fallback` 则比协议宽松 2~3 s，属反向偏差。
- **建议**：给 `ExtClient::InProcess` 按方法取 `dd_host::process::TIMEOUT_*`（initialize 5 s / top_level 3 s / fallback 2 s / get_command 5 s / get_items 2 s / invoke 10 s），仅以 `INPROCESS_CALL_TIMEOUT` 作为缺省兜底；同步调整 R-04 相关单测注入与文档记录。

### P1-2 `embedded.rs` 内嵌物化模块已无调用方

- **现状**：crates/dd-gui/src/ 的 `embedded.rs` 整个模块的 `has_embedded()`、`materialize()`、`ensure_materialized()`、`host_marker()` 全仓无调用。`crates/dd-gui/build.rs` 的 `EMBED_EXES` 恒为空 → 生成的 `EMBEDDED` 恒为空切片，`materialize()` 恒返回 `None`；`tools/package.sh` 仍每轮 `mkdir assets/embed && rm -f *.exe`。因 `crates/dd-gui/src/lib.rs` 里是 `pub mod embedded;`，`dead_code` 不告警。
- **连带**：`crates/dd-gui/src/lib.rs` 的模块文档仍写「M6 单文件分发——把 5 个内置扩展 exe 内嵌进宿主（build.rs + assets/embed/），运行时物化到缓存目录供 spawn」。
- **建议**：删除 `embedded.rs` 及 `build.rs` 中 `EMBED_EXES`/`EMBEDDED` 生成段（`embed_exe_icon()` 保留，它负责 exe 图标资源），并清理 `lib.rs` 的 `pub mod embedded;`、模块文档与 `package.sh` 的 embed 清理步；若确要保留为「将来内嵌 sidecar 的扩展点」，则应在注释明确标为 dormant 并修正 `lib.rs` 文档。

### P2-1 `FALLBACK_TIMEOUT` 死常量

- `crates/dd-gui/src/fallback.rs` 的 `pub const FALLBACK_TIMEOUT: Duration = Duration::from_millis(2_000);`，注释自称「协议 §10：2000 ms」，但全仓无引用。
- 真正生效的是 `dd-host` 的 `TIMEOUT_FALLBACK_COMMANDS`（子进程）与 in-process 的 5 s（见 P1-1），同名常量两份且一份不生效。
- **建议**：删除该常量，统一引用 `dd_host::process::TIMEOUT_FALLBACK_COMMANDS`（P1-1 修完后自然对齐）。

### P2-2 `page_ref` 零引用

- `crates/dd-protocol/src/messages.rs` 的 `pub fn page_ref(page_id: impl Into<String>) -> CommandRef`。全仓所有构造点都直接写 `CommandRef::Page { page_id }`（扩展、宿主、测试均如此），该「防误用辅助」无一处调用。
- **建议**：删除，或在协议的构造密集处统一改用，二选一。

### P2-3 四个内置薄壳 bin 无消费者

- `crates/dd-ext/src/bin` 下的 `apps.rs` / `calc.rs` / `websearch.rs` / `shell.rs`（薄壳入口）+ `crates/dd-ext/Cargo.toml` 的 4 个 `[[bin]]` 声明。
- 宿主内置已全部 in-process（`dd_ext::builtins::builtin_specs()` → `builtin_registrations` → `ExtClient::open_builtin`）；`tools/cli-integration.mjs` 用 `dd-run-cli --conformance --ext-id …` 走 `serve_line`；`tools/package.sh` 只把 `dd-run-cli`、`dd-ext-sample` 拷进 `dist/dev/`，4 个 exe 不进发布包，也无任何测试/文档步骤运行它们。
- **成本**：`tools/package.sh` 的 `cargo … -p dd-ext` 每次打包额外链接 4 个 exe，并让「内置扩展是否可独立运行」的预期与现状错位。
- **建议**：若不需要「独立进程调试内置扩展」，删除 4 个 bin 与对应 `[[bin]]`，打包改为 `-p dd-ext --lib`；若保留，在 `CONTRIBUTING.md` 写明用途，并把打包改为仅在需要时构建。

### P2-4 tools/screenshot/ 的 `capture.py` 已失效

- tools/screenshot/ 的 `capture.py` 只匹配进程 `dd-gui.exe`（现产物为 `dd-run.exe`）；依赖环境变量 `DD_RUN_FORCE_VISIBLE`（现为 `DDRUN_STAY_VISIBLE`）；默认输出路径 `D:/AI/project/dd-run/shot.png` 为旧工作副本。仓内无任何引用（仅自身注释）。文件头也自述「开发期临时用」。
- **建议**：删除；如仍需自动截图，改用现进程名/环境变量的新脚本。

### P2-5 未跟踪文档副本导致门禁失败

- `git status` 有两个未跟踪项：
  - docs 根目录的 `settings-palette-plan-2026-12-25.md`：H1 与归档件同名，状态为「规划中」，是已落地归档 `docs/archive/settings-palette-plan-2026-12-25.md`（状态「已落地（2026-12-25 合入 main，PR #74）」）的旧稿副本（两者内容不一致）。它落在 `docs/` 根且未登记在 `docs/INDEX.md` → `node tools/agent-context.mjs check` 报 `R-INDEX-1`。
  - docs/preview/ 的 `settings-palette-v3.2.html`：配色方案预览 HTML，未被跟踪也未被任何文档引用。
- **建议**：确认后删除（或移入 `docs/archive/preview/` 并在 INDEX 归档节登记）；本次未代删。

### P2-6 注释/文档与现状漂移（5 个 → 6 个内置、内嵌改 in-process）

| 位置 | 现文字 | 现状 |
|---|---|---|
| `crates/dd-ext/src/lib.rs` 文件头 | 当前启用 5 个内置扩展（Apps / Calc / WebSearch / Shell / Windows） | Windows 为 6 个（另有 File Search，`builtins::builtin_specs()` 按 `cfg!(windows)` 追加） |
| `crates/dd-gui/src/aggregator/mod.rs` 文件头 | 当前启用 5 个内置扩展 | 同上 |
| `crates/dd-gui/src/ext_client.rs` 文件头 | 当前启用 5 个内置 | 同上 |
| `crates/dd-gui/src/ext_inprocess.rs` 文件头 | 仅内置 5 扩展使用 | 同上 |
| `crates/dd-gui/src/app/pool.rs` 的 `WARM_IDLE_HIDDEN_TICK` 上方注释 | 内置 5 + 历史随包 sidecar 1 = 6 | 历史 sidecar 已晋升内置；Windows 内置即 6 个 |
| `crates/dd-gui/src/lib.rs` 模块文档的 `embedded` 条目 | 把 5 个内置扩展 exe 内嵌进宿主 | 已不内嵌（见 P1-2） |
| `.github/workflows/ci.yml` 的 Core tests 上方注释 | 引用 `dd-ext --bin dd-ext-search` 测试进程与 `docs/archive/file-search-icon-crash-2026-12-09.md` | 该 bin 已删除；注释里的文档路径是归档前的旧位置（现位于 `docs/archive/`） |

- **建议**：随下一次触及这些文件时顺手改注释；不影响行为，但会误导维护者判断「当前有几个内置」「是否还有内嵌路径」。

### P2-7 roundtrip 关闭用例偶发 `ForceKilled`：示例扩展未同步快速退出规避

- **现象**：`cargo test --workspace --no-fail-fast` 全量跑时，`dd-host --test roundtrip::roundtrip_initialize_top_level_commands_close` 在 `crates/dd-host/tests/roundtrip.rs` 的「优雅关闭」断言失败：`ForceKilled`（扩展进程未在 `TIMEOUT_CLOSE_RESPONSE` / `TIMEOUT_CLOSE_EXIT` 各 1 s 内走完优雅关闭）。第二轮复验：单独跑该用例 10 次均通过；整二进制（9 个用例并发）6 次均通过；经 `cargo test` 连续跑 3 次时第 3 次失败、整仓跑失败 1 次——为并发/高载下的间歇性问题，不是稳定复现。
- **根因**：`crates/dd-ext/src/lib.rs` 的 `run()` 已在写出并 flush `close` 结果后，于 Windows 直接 `TerminateProcess(GetCurrentProcess(), 0)`，注释明确写明「高载下偶发超过 1 s 退出窗口（宿主判 ForceKilled）」，对应 `CHANGELOG.md` 2026-12-23 的 `roundtrip_builtins` 抖动修复。但 `crates/dd-ext-sample/src/main.rs` 的 `main` 只是 `log("退出")` 后正常返回，走 CRT/DLL 卸载清理，同样的 1 s 窗口规避**没有同步到示例扩展**；而 `roundtrip.rs` 驱动的正是 `dd-ext-sample.exe`。
- **影响**：`dd-ext-sample` 仅作为测试/开发自检扩展（随 `dist/dev/` 分发，不进发布 zip），对产品运行无影响；但这是 `dd-host` 集成测试 `roundtrip` 的已知抖动源，且该示例是第三方扩展作者的参照实现（`examples`/文档可能被照抄）。
- **建议**：在 `dd-ext-sample` 的 `main` 返回前同步同样的 Windows 快速退出（用 `kernel32` 的 `TerminateProcess` 裸 FFI 即可，**零新增 crate 依赖**；`Cargo.toml` 不动的约束可满足），并在 `run()` 加注释指向本项；或者为 `roundtrip.rs` 的关闭断言增加针对示例扩展的固定退出路径。不建议放宽协议 §10 的 1 s 常量或删断言。

### P3-2 有意保留的能力（不算缺陷，登记以免被误删）

- **背景图功能休眠**：`crates/dd-gui/src/settings.rs` 的 `BACKGROUND_IMAGE_ENABLED = false`，`crates/dd-gui/src/ui/settings_view.rs` 据此隐藏「背景图」卡，`Settings::active_background_image_path()` 恒返回 `None`（运行期忽略历史保存的路径）。`crates/dd-gui/src/ui/backdrop_image.rs`、`theme/background_image_*` 设置项、相关 `settings_actions` 在此开关关闭期间不可达，但为产品决定保留（改回 `true` 即恢复，历史字段仍原样读写）。
- **停用内置扩展**：`bookmarks` / `system` 由 `dd-ext` 的 `retired-builtins` feature 门控，默认构建不编译，CI 增跑 `--features retired-builtins` 保住回归覆盖；`dd-host` 侧 `is_disabled_builtin` 拦截其磁盘清单。恢复条件已写入 `docs/manifest-schema.md` 与功能总览。
- **in-process 超时台账（R-04）**：统一 5 s 是 2026-10-01 的初值决定，已在 `CHANGELOG.md` 记档；P1-1 是对该初值与协议 §10 分方法值之间偏差的补正建议，不否定 R-04「超时滞留 + 不 kill」的机制。

---

## 3. 已核对为必要且有作用的项（抽样结论）

- **crate 分层**：`dd-protocol` 零 unsafe、只依赖 serde/serde_json/log；依赖方向 `dd-gui → {dd-host, dd-protocol, dd-ext}`、`dd-host → dd-protocol`、`dd-ext → dd-protocol` 未被打破（`cargo-machete` 与 `arch-guard` 均通过）。
- **设置持久化**：`Settings` 全部字段均有生产读取点（渲染、键位动作、聚合注入或持久化），无「只写不读」字段；`unknown`/`read_only` 为兼容与只读保护所必需。
- **停用/休眠代码的边界**：除 P1-2 的 `embedded` 外，未发现「公开但零引用」的函数/常量；仅测试引用的项均已确认是同一文件内生产调用的辅助函数或测试接缝（如 `parse_json`、`lookup_icon_png`）。
- **资源与工具**：`assets/app.ico`、`assets/icons/fluent/*`、`examples/`、`fuzz/` 语料、`tools/acceptance` / `probes` / `fluent_icons` 均有明确引用方；`tools/*.test.mjs` 由 `test-suite.mjs` 通配执行。
- **无意外风险点**：生产区无 `TODO/FIXME`；生产 `unwrap/expect` 仅固定长度切片与「恒成立的不变量」；未发现被 `#[allow(dead_code)]` 掩盖的项目内死代码（`build.rs` 生成表那处 `allow` 属 P1-2）。

---

## 4. 建议处理顺序（未执行，待确认）

1. **P1-1**（行为）：按协议 §10 给 in-process 分方法超时——改动小、收益明确（避免内置 Shell 长命令被误杀 + 整会话 Failed）。
2. **P1-2 + P2-1 + P2-2 + P2-4**（清理）：删死模块/死常量/死函数/失效脚本，均为删除型改动，零行为变化。
3. **P2-5**（门禁）：处理未跟踪副本，让 `agent-context check` 回到 0 error。
4. **P2-3、P2-6**（卫生）：确认 4 个薄壳 bin 去留；同步过时注释。
5. **P2-7**（测试稳定性）：`dd-ext-sample` 同步快速退出，消除 roundtrip 抖动（改动小，可并入任一批）。
6. **P3-2**：仅登记，不排期。