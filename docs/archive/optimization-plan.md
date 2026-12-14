# dd-run 项目可优化方案（总览）

> **状态**：生效中（O6/O7 真机腿已关闭，2026-12-13） ｜ **版本**：v1.18 ｜ **最后更新**：2026-12-13
> **进度**：**Phase 1 四项全部落地**（O2 09-14 / O1 09-15 / O3 09-15 / O8 09-15）；**Phase 2：O4 ✅（09-15）、O7 两轮真机验收完成**（09-15 首轮 + **09-17 补 `es.exe` 基线与回落分支**：A-33-05 / A-33-06 / A-33-07 / A-33-10 **通过**，A-33-08 ⚠️ 部分 —— 见 [验收报告](./search-file-p2-acceptance-2026-09-15.md) v1.7）。其余项状态见 §1 状态列。
> **关联**：[implementation.md](./implementation.md) · [INDEX.md](./INDEX.md) · [optimization-plan-review-2026-09-14.md](./archive/optimization-plan-review-2026-09-14.md) · [doc-audit-2026-09-13.md](./archive/doc-audit-2026-09-13.md) · [doc-code-diff-2026-09-13.md](./archive/doc-code-diff-2026-09-13.md) · [memory-optimization-plan.md](./memory-optimization-plan.md)

---

## 0. 编写依据与范围

本方案基于 **2026-09-14 对 `crates/`（73 个 .rs、约 3.1 万行）与 `docs/` 的新一轮取证** 整理，是对既有优化专题（内存 / 分层 / apps 过滤 / 图标字体 / 文件搜索）的**增量补充**，不重复已落地内容。

取证方法：静态扫描（`unwrap`/`expect`/`panic`/`allow`/`todo!`、协议方法分发、依赖实际引用面、`#[test]` 覆盖、日志框架）、交叉核对 `protocol.md` 现状注记与 `INDEX.md §5` 已知开放项，并对每条「可优化点」做**可行性证伪**（例如体积优化需先排除误判项）。

> 结论先行：Phase 1 四项与 Phase 2 主体均已落地；O5-a 已移除 `default_fonts` 并通过双语 tofu 走查，O5-b 明确不做、O5-c 暂缓；O6 三平台 CI 与发布产物已完成，非 Windows 真机腿于 2026-12-13 关闭（只声明 CI 通过）；O7 的 A-33-08 余格同日关闭，仅保留 Win11 × Everything 1.4 × 非提升单点实测，P2-6 特殊失败分支已于 2026-11-27 闭环。当前发布宿主为 9,244,672 B（CI 口径，约 8.82 MiB）。

---

## 1. 结论总表（按优先级）

| 编号 | 维度 | 机会 | 预期收益 | 改动量 | 风险 | 优先级 | 状态 |
|---|---|---|---|---|---|---|---|
| O1 | 协议错误码/校验接线 | 消息超上限、批处理、`jsonrpc≠2.0`、`result/error` 互斥等 `-32600` 处置未实现；`-32002` 保留码无产出 | 协议与文档一致、流错位防护 | 中（~150 行 + 单测） | 低（加法为主，协议冻结需走版本协商） | 高 | ✅ **已落地**（2026-09-15，§2.2） |
| O2 | 方法名常量层 | 协议方法全用字符串字面量分发，无单一来源 | 消除拼写漂移、协议演进单一来源 | 小（~60 行 + 全仓替换） | 极低 | 高 | ✅ **已落地**（2026-09-14，§2.3） |
| O3 | 依赖治理/安全 | 未接入 `cargo audit`/`udeps`/`outdated` | 漏洞与死依赖可观测 | 小（CI + 本地） | 低 | 中 | ✅ **已落地**（2026-09-15，§2.5） |
| O4 | 可观测性/日志 | 无 `log`/`tracing` 框架，散落 `eprintln!` | 真机排障与复现效率 | 中（多模块） | 低（stdout 协议纯净已天然满足） | 中 | ✅ **已落地**（2026-09-15，§2.4） |
| O5 | 体积再压缩 | 评估移除 `eframe default_fonts`；`panic=abort` 证伪 | 边际体积下降 | 小→中 | 中（tofu 风险） | 低 | ✅ **O5-a 已落地**（2026-10-07）；O5-b 明确不做，O5-c 暂缓（§2.1） |
| O6 | 跨平台（macOS/Linux） | **Phase 3 首批+批次二+批次三+批次四已落地（2026-10-11）**：首批（CI 三平台**阻塞门禁** + D2 哈希收口，CI #96 四作业全绿）；批次二（spawn roundtrip 门禁 + 运行时收敛清单，§2.6.1）；批次三（全局热键 `global-hotkey` 接入 + 单实例 Unix socket 互斥，§2.6.2）；批次四（打包链平台化——三平台发布产物 + dlopen 运行时依赖清单，§2.6.3）；**余仅真机腿（④）** | 平台覆盖 | 大（独立里程碑 M10） | 高 | 战略 | 🟨 代码与三平台发布完成，余非 Windows 真机腿 |
| O7 | 文件搜索 P2 真机验收 | 两轮完成（2026-09-15 首轮；**09-17 补 `es.exe`**）：A-33-05/06/07/10 **✅ 通过**（基线降幅 91.27%、回落分支 3/3）、A-33-08 ⚠️ 部分（跨环境矩阵）；**同批修掉 `es.exe` 失败静默为空结果的产品缺陷** | 兑现用户承诺 | 中（真机） | 中 | 高 | ✅ 已结项（2026-12-13）：A-33-08 余格关闭不测，仅保留 Win11 × 1.4 × 非提升单点结论；P2-6 特殊失败分支已于 2026-11-27 闭环（[验收报告](./search-file-p2-acceptance-2026-09-15.md) v1.11） |
| O8 | 文档卫生 | CHANGELOG 缺日期、`examples/python-minimal/README.md` 行尾 LF、I3 32px 回退未做、LRU 容量不可配 | 一致性 | 小 | 极低 | 低 | ✅ **已落地**（2026-09-15，§2.7.1：CHANGELOG 已补日期、行尾已合规；I3 按设计文档保留「视真机」、LRU 判定属功能项，均不在本项范围） |

> 优先级图例：高 / 中 / 低 / 战略。优先级结合「收益 × 风险 × 已取证确定性」评定。

---

## 2. 各维度详述与取证

### 2.1 二进制体积与分发（已高度优化，余量小）

**现状**：`dist/dd-run-0.1.1.exe` = 8,623,616 B（2026-09-14 实测；release `lto=fat` + `strip=symbols` + `codegen-units=1`，较 M9 前内嵌态工件 10,857,984 B 约 ↓21%）。字节数随重编漂移，引用前须重新实测。`Cargo.toml [profile.release]` 已是最优编译器层参数。

**已证伪的误判**（避免无效改动）：
- `everything-ipc` / `fuzzy-matcher` / `chrono` **仅被 `crates/dd-ext/src/bin/search.rs` 使用**（全仓 grep 仅 1 个文件命中）。它们是 `dd-ext` crate 的依赖（`fuzzy-matcher`/`chrono` 在 `[dependencies]`，`everything-ipc` 在 `[target.'cfg(windows)'.dependencies]`），但 `dd-gui` 仅链接 `dd-ext` **库**（in-process 5 内置），不链接 search sidecar bin；经 `lto=fat` 跨 crate 死代码消除，这些依赖不会进入主 exe。**结论：主 exe 体积不受其拖累，无需拆分 crate。**

**机会**：
- **O5-a（✅ 已落地 2026-10-07，维护者拍板「移除」）**：`eframe` 原 `features = ["glow","default_fonts"]`。`platform.rs` 约 :60/约 :146 用 `egui::FontDefinitions::default()` 作基底再叠加自设 CJK 字体；`default_fonts` 嵌入的 egui 内置字体三件套（Ubuntu-Light / NotoEmoji / emoji-icon）占宿主单件约 14%。原判据「需先穷举字形确认无 tofu，否则退回」已闭环，正式移除。
  - **测量（2026-10-05，windows-gnu release）**：移除 `default_fonts` 后宿主单件 10,082,816 → 8,663,552 B，**省 1,419,264 B ≈ 1.35 MiB（约 14%）**——收益证实为正且可观。
  - **字形面核查（2026-10-05）**：全部 UI 字符串字面量中依赖 egui 默认字体三件套的字形仅 `→`（U+2192，按键提示行）与 `↵`（U+21B5，确认对话框键帽）两个，且均在运行时已加载的 `seguisym.ttf` / `msyh.ttc` 覆盖内；`platform.rs` 以 `FontDefinitions::default()` 作**基底**的代码在移除特性后仍安全（`default()` 返回空集叠加自设字体，无 panic 路径——构建可链接、启动可用）。
  - **真机抽查（同日）**：no-default_fonts 构建真机唤起，首屏搜索框 placeholder / 页脚键帽「执行 Enter / 返回·隐藏 Esc」/ 行图标 / 中文均零 tofu（截图留档 `%TEMP%\ddrun-walkthrough\o5a.png`，临时不入仓）。
  - **程序化穷举（2026-10-07，落地前置收口）**：`tools/glyph_coverage_check.mjs`（零依赖 Node 脚本，可复跑）——解析运行时字体栈五文件（`segoeui` / `msyh.ttc` / `seguisym` / `SegoeIcons` / `segmdl2`）的 cmap（TTC 子字体表偏移为**文件绝对偏移**，TTF 同式）取码位并集，对 `dd-gui` / `dd-ext` / `dd-host` 全部 `.rs` 源码**剥注释后**的字符串与 char 字面量（含 `\u{...}` 转义解码）逐码位判覆盖：**942 码位中仅 U+000A（字符串内换行，非渲染字形）无覆盖，判定 PASS**。此前「全页面人工走查」判据由该穷举 + 真机抽查共同覆盖。
  - **落地改动**：`crates/dd-gui/Cargo.toml` eframe features 收窄为 `["glow"]`（唯一改动面）；族序重排 `retain(font_data.contains_key)` 自动剔除不再注册的 `NotoEmoji-Regular` / `emoji-icon-font`，最终族 `[segoe, cjk, sym, icons]`。**接受的副作用**：运行期用户数据（书签 / 扩展结果标题）中的 emoji 不再有 NotoEmoji 兜底、呈 tofu——UI 文案穷举零缺字不受影响；真机走查腿复核。
  - **回归修复**：`dropdown_width_clamps_zh_and_en`（`settings_view.rs`）依赖 headless 默认字体测宽——空字体集下测宽恒 0、上界分支必失败。修复 = 测试装入系统 `segoeui.ttf`（测试仅在 Windows CI / 真机跑，文件必有），测宽前提复原。测试总数不变。
  - **门禁**：fmt 零差异 / clippy 零告警 / `cargo test --workspace` 592/592 全绿；release 重编实测体积分毫吻合（见 implementation.md §7 同日行）。**真机收口（2026-11-24 A8）**：zh/en 首屏、设置各卡、确认框、Toast、右键菜单零 tofu，`→` / `↵` 正常；emoji 用户数据已验为单色字形。Windows 快速命令/系统组按用户要求排除——见 [walkthrough checklist](./user-session-walkthrough-checklist.md) §7.2 续跑记录 5。
- **O5-b（明确不做）**：**`panic = "abort"` 不可行**——`ext_inprocess.rs` 约 :262 与 `dd-run-cli/src/main.rs` 约 :472/约 :501 依赖 `catch_unwind` 实现 M9 内置扩展崩溃隔离；`panic=abort` 下 `catch_unwind` 失效，内置 panic 将拖垮宿主，直接破坏已验收的容错能力。明确记档排除。
- **O5-c（边际）**：对非热路径 crate 单独设 `opt-level="z"/"s"`（egui 保持 3）进一步压体积，收益小、回报低，建议暂缓。

### 2.2 协议健壮性 / 错误处理（O1）— ✅ 已落地

**结论（2026-09-15）**：协议 §2.3 / §3.2 / §3.3 / §3.4 / §9.3 规定的 `-32600`/`-32700` 处置与**致命性区分**已全部接线，校验规则收口为 `dd-protocol::envelope` 单一来源；超限帧由「静默丢弃」改为协议要求的「回 `-32600` + 关闭连接」。详见 §2.2.1。

**改动前现状（2026-09-14 取证，作为决策留痕）**：

| 协议规定 | 改动前实现 | 落点 |
|---|---|---|
| 消息 > 1 MiB → 回 `-32600` + 关闭连接 | 两侧均未实现；宿主 `call` 内部返 `MessageTooLarge`，通知轮询与扩展侧**静默丢弃** | §2.3（P-01） |
| `jsonrpc≠"2.0"` → `-32600` | 宿主侧**静默忽略**（扩展侧已回 `-32600`） | §3.2 |
| `jsonrpc` 缺失 / `id` 类型非法 → `-32600` | 宿主按 `MalformedEnvelope` 处置（`call` 失败，不回 `-32600`） | §3.2/§3.3 |
| 批处理数组 → `-32600` | 宿主按反序列化失败冒泡；扩展侧回 `-32700`，均未回 `-32600` | §3.4 |
| `result`/`error` 互斥、`params` 须为对象 | 未强制校验 | §3.2 |
| `-32600`（超上限支）应为致命 | 超限帧按**非致命**处置（静默丢弃） | §9.3 |

**明确不属本项**：`-32002` 是否启用、`PageInfo` 是否接线——二者须走 §13 `MINOR` 演进，保持 [INDEX](./INDEX.md) §5 的「待人工决策」状态，本项未动。

#### 2.2.1 落地记录（2026-09-15，Phase 1 第二项）

**单一来源**：新增 [`crates/dd-protocol/src/envelope.rs`](../crates/dd-protocol/src/envelope.rs)——把「一行消息 → 合法信封 / `-32700` / `-32600`」的三态判定收口一处，宿主与扩展两侧共用（沿用 O2 `methods`「单一来源」的同一套路）：

| 导出 | 用途 |
|---|---|
| `Envelope`（`Valid` / `ParseError` / `InvalidRequest { id, reason }`） | 三态判定结果；`InvalidRequest.id` 为「能从消息里取到的 id」，取不到则 `None`（序列化为 `null`） |
| `InvalidReason`（9 种） | `batch_array` / `not_an_object` / `missing_jsonrpc` / `unsupported_jsonrpc_version` / `invalid_id` / `invalid_method` / `non_object_params` / `result_and_error` / `invalid_error_object` |
| `validate(&str)` / `validate_value(Value)` | 行入口（子进程路径）与值入口（in-process 路径） |
| `error_response(...)` / `Envelope::to_error_response()` | §9.1 错误对象构造；两侧 `-32700`/`-32600` 形状由同一份代码保证（`dd-ext` 的私有 `make_error` 已删除；`dd-ext-sample` 的 `send_error` 改为委托） |

**接线面**（改动 3 个文件 + 新增 1 个文件；`dd-gui` / `dd-run-cli` 零改动，靠复用路径自动继承）：

| 位置 | 改动 |
|---|---|
| `dd-host/src/process.rs` | `call` / `poll_notifications` / `handle_line` 三处改用 `envelope::validate`；新增 `reply_envelope_error`（非致命回错 + 留痕）与 `abort_oversized`（回 `-32600` + 关连接）；`route_messages` 改用 `validate_value` |
| `dd-ext/src/lib.rs` | `run()` 帧循环显式处理 `TooLarge`（回 `-32600` → 退出）与 `InvalidUtf8`（记日志丢弃，§2.2 规则 6）；`serve_line` 改用 `envelope::validate`（批处理由误回的 `-32700` 纠正为 `-32600`） |
| `dd-ext-sample/src/main.rs` | 与扩展侧同口径（示例扩展代表第三方写法） |
| `dd-gui` / `dd-run-cli` | **无改动**：分别复用 `serve_line` + `route_messages`（in-process）与 `ExtensionProcess`（子进程），自动继承 |

**致命性区分（§9.3 的关键细节）**：`-32600` 有多类触发，§9.3 只把「消息超上限」列为致命：

| 触发 | 处置 | 关连接 |
|---|---|---|
| 消息超上限（§2.3） | `-32600`，`id: null`，`data.reason = message_too_large` | **是**（宿主 `kill` + `wait`；扩展退出进程） |
| 批处理 / 缺 `jsonrpc` / 非 `"2.0"` / `id` 非法 / `params` 非对象 / `result`+`error` 并存 | `-32600`，`data.reason` = 对应 kind | 否（连接保持） |
| 行非合法 JSON | `-32700`，`id: null` | 否 |
| 行非 UTF-8（§2.2 规则 6） | 丢弃（该规则不定义错误码） | 否 |

**⚠️ 一处反直觉但必须的形状**：`"id": null` **判为合法**（视同「无 id」）。理由：本协议自身的 `-32600`/`-32700` 响应在无法确定 id 时即发 `id: null`（§2.3）；若判为非法，对端收到的是**合法**错误响应却被再次判非法并回错，往返互喷形成自激回路。已由 `envelope::tests::accepts_null_id_as_absent` 与 `dd-ext::null_id_response_is_accepted_not_rejected` 双侧锁定。

**行为变更（非纯加法，须知悉）**：超限帧从**静默丢弃**改为**回错 + 关连接**——这是协议 §2.3/§9.3 既有规定的补齐，非新增语义，协议 v1.0 **零改动**。连带一处口径更新：`route_messages` 对非法信封由「完全忽略」改为「留痕进 `unmatched`」（便于诊断、不丢信息），既有断言 `route_messages_splits_by_kind` 随之由 1 条改为 2 条。

**新增验证（可复跑，共 +19 项）**：

| 层 | 测试 | 覆盖 |
|---|---|---|
| `dd-protocol` | `envelope::tests::*`（11 项） | 合法三形态 / 非 JSON / 批处理 / 非对象顶层 / 缺或错 `jsonrpc` / `id` 各非法类型 / `id` 可解析时回带 / `method`、`params`、`error` 形状 / `result`+`error` 互斥 / `id: null` 合法 / 错误响应形状 |
| `dd-ext` | `serve_line` 信封组（6 项） | 批处理纠正为 `-32600`、缺 `jsonrpc`、`id` 类型非法、`params` 非对象、`result`+`error`、`id: null` 回归 |
| `dd-host` | `route_messages_marks_invalid_envelopes_without_fatal`（1 项） | 非法信封留痕，且同批次的合法响应仍匹配成功 |
| `dd-host` 端到端 | `roundtrip::oversized_request_closes_connection_with_32600`（1 项） | **真实子进程**：>1 MiB 请求 → 扩展回 `-32600`（`id: null`、`reason=message_too_large`）→ 关闭连接（宿主收 EOF）→ 进程退出 |

**验收结果**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` **0 warning**；`cargo test --workspace` **422 passed / 0 failed**（基线 403，+19）；`dd-run-cli --conformance --ext-id com.ddrun.calc` **9 步全绿**。

**已知残留（如实记录）**：

1. **宿主侧「扩展发来超限帧」无独立端到端测试**——现有示例扩展不会主动发超限消息。该分支（`call` / `poll_notifications` 的 `TooLarge`）由 `framing` 单测（保证产出 `TooLarge`）与下述扩展侧端到端共同覆盖，代码为「写 `-32600` → `kill` → `wait`」三步无分支逻辑。
2. **`--conformance` 对 `dd-ext-sample` 在第 `4) fallback` 步报 `-32601`**——经核对 HEAD 版本，该示例**从未实现** `fallback_commands` 分发臂（清单 `has_fallback: false`），而 conformance 第 4 步无条件调用该方法。属**既存**的「工具 ↔ 示例」判据不一致，**与本批无关**（内置扩展走 `dd-ext` 库、具备该臂，自检 9 步全绿）。→ **✅ 已修（2026-09-17 批次「工具一致性」随附）**：`has_fallback=false` 时跳过 step 4 并明示原因（`main.rs::fallback_is_consistent` 纯函数 + 四象限单测，见 `implementation.md` §2 对应行）；2026-09-19 打包冒烟复核：示例扩展 conformance **9 步全过**、内置 9 步无回归。

**纪律备注**：本批仅改工作副本，**未 commit**（按项目约定由人工审核提交）。

### 2.3 代码可维护性：方法名常量层（O2，P-18）— ✅ 已落地

**结论（2026-09-14）**：协议 §1.3 的 12 个方法名已收敛为 `dd-protocol::methods` 单一来源，宿主/扩展/CLI 的**生产代码零裸方法字面量**，并由一致性测试锁定常量 ↔ 文档。详见 §2.3.1。

**改动前现状（2026-09-14 取证，作为决策留痕）**：协议方法名以裸字符串字面量出现在分发与调用各处——
- 扩展侧分发（7 臂）：`dd-ext/src/lib.rs` 约 :177（`initialize`）/约 :182（`top_level_commands`）/约 :189（`fallback_commands`）/约 :200（`get_command`）/约 :230（`invoke`）/约 :272（`get_items`）/约 :312（`close`）；
- in-process 调用（7 处）：`dd-gui/src/ext_inprocess.rs` 约 :99/:118/:125/:133/:150/:157/:167；
- 子进程客户端（6 处）：`dd-host/src/process.rs` 约 :358/:382/:397/:411/:426/:433；
- CLI：`dd-run-cli/src/main.rs` 多处；示例：`dd-ext-sample/src/main.rs` 约 :108 起。

**改动前风险**：拼写漂移只在运行时暴露；协议方法演进需全仓手工搜改，易漏。

#### 2.3.1 落地记录（2026-09-14，首项落地）

**常量层**：新增 [`crates/dd-protocol/src/methods.rs`](../crates/dd-protocol/src/methods.rs)，覆盖协议 §1.3 全部 **12 个方法**（10 请求 + 2 通知），并把两类聚合视图一并收口：

| 常量 | 用途 | 消费方 |
|---|---|---|
| `METHOD_*`（7 个 host→ext 请求） | 分发 `match` 臂 + RPC 调用首参 | `dd-ext` `serve_line`、`dd-host` `ExtensionProcess`、`dd-gui` `InProcessExtension`/`ExtClient`、`dd-run-cli`、`dd-ext-sample` |
| `METHOD_HOST_*`（3 个 ext→host 请求） | 反向请求 `method` 字段 + `capabilities` 声明 | `dd-ext` 各扩展 `spec()`/`Effect::HostRequest`、`dd-host` `builtin.rs`、`dd-gui` `execute_host_request` 分发 |
| `NOTIFY_*`（2 个通知） | 通知构造 + 通知判别 | `dd-ext` `make_items_changed`、`dd-host`/`dd-gui` 的 `items_changed` 比较 |
| `HOST_METHODS` | `host/*` 白名单（清单校验规则 9） | `dd-host::manifest::HOST_CAPABILITIES` 改为**别名**（不再重复声明字符串） |
| `HOST_METHOD_PREFIX` | §3.3「带 id 且 method 以 `host/` 开头 → 对端请求」判别 | `dd-host::process::classify` |
| `ALL_METHODS` | 全 12 项（**顺序即 §1.3 表格顺序**） | 一致性测试比对基线 |

**替换面（13 个文件的生产代码）**：`dd-ext/src/lib.rs`（7 个分发臂 + 通知）、`dd-ext/src/builtins/calc.rs`、`dd-ext/src/builtins/websearch.rs`、`dd-ext/src/bin/search.rs`、`dd-ext-sample/src/main.rs`、`dd-gui/src/ext_inprocess.rs`（7 处调用 + 通知判别 + `close` 帧）、`dd-gui/src/ext_client.rs`、`dd-gui/src/app/host_actions.rs`（3 个臂）、`dd-gui/src/app/invoke.rs`、`dd-host/src/process.rs`、`dd-host/src/manifest.rs`、`dd-host/src/builtin.rs`、`dd-run-cli/src/main.rs`。另 `dd-protocol/src/lib.rs` 为模块导出、`tests/consistency.rs` 为新增一致性测试，**不计入**生产替换面。

**新增验证（可复跑）**：`crates/dd-protocol/tests/consistency.rs::method_constants_match_protocol_method_table` —— 运行时从 `docs/protocol.md` §1.3 两张表抽取方法名，断言与 `ALL_METHODS` **逐项同序**相等（文档增删方法或常量拼错即红），并校验常量无重复、`host/*` 子集与前缀判别自洽。

**残留字面量的三类豁免（已逐条分类核验）**：

1. `#[cfg(test)]` / `tests/` 内的字面量——**刻意保留**，充当「独立交叉校验」（常量若被改错，引用常量的生产代码会与写死字面量的断言冲突而失败）；
2. `docs/protocol.md` 的 ```json 样例（SSOT 本体）；
3. 日志文案里**内嵌**的方法名（如 `eprintln!("[dd-gui] host/open_url 浏览器打开失败…")`）——非协议身份位，改常量会牺牲可读性。

> ⚠️ **同形不同义陷阱（已加注释防误改）**：`dd-run-cli` 的 `command.kind` 判别值 `"invoke"` / `"page"`（§8.2 `CommandRef`）与协议方法名 `invoke` 同形但**不同命名空间**，不得替换为 `METHOD_INVOKE`。

**验收结果**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **403 passed / 0 failed**（基线 402，+1 为本次新增一致性测试）。协议 v1.0 零改动（无字段/方法增删，纯实现侧重构）。

**纪律备注**：本批仅改工作副本，**未 commit**（按项目约定由人工审核提交）；改动文件的**行尾保持原状**（仓库 `.rs` 工作区本就 CRLF/LF 混存，rustfmt 默认 `newline_style=Auto` 会保留各自原行尾——已实测确认，勿被 `git` 的 LF→CRLF 提示误导而做整体转换）。

### 2.4 可观测性 / 日志（O4）— ✅ 已落地

**结论（2026-09-15）**：接入 `log` facade + 自写极简 stderr 后端，生产代码 **131 处** `eprintln!` 全部改为分级日志；开关 `DDRUN_LOG` 实测生效，**默认级别刻意保持 `debug`（与改造前逐行等价）**。详见 §2.4.1。

**改动前现状（2026-09-14 取证）**：全仓 grep `use log` / `tracing::` / `env_logger` 均**无命中**；日志以散落 `eprintln!` 为主（**147 处**，其中 `dd-gui/src/platform.rs` 24、`app/page.rs` 11、`app/invoke.rs` 11、`app/host_actions.rs` 11…）。格式统一为 `[模块标签] 消息`。协议约束「stdout 仅协议消息，日志走 stderr」**天然满足**（`eprintln!`→stderr），故当时**无正确性缺陷**，缺的是**分级/开关**。

#### 2.4.1 落地记录（2026-09-15，Phase 2 首项）

**基础设施**：新增 [`crates/dd-protocol/src/logging.rs`](../crates/dd-protocol/src/logging.rs)——三条设计约束来自协议与分发形态：

| 约束 | 实现方式 |
|---|---|
| **恒写 stderr**（§2.5） | 后端固定 `stderr`，从机制上排除「日志污染扩展 stdout 被宿主当协议帧」的风险 |
| **零重依赖** | 只加 `log` facade（零传递依赖）；**不引 `env_logger`**（它会拖入 anstream / termcolor / anstyle 一串），延续 O3 建立的依赖克制基调 |
| **默认与历史等价** | 未设环境变量时级别为 `Debug`——O4 之前所有日志都无条件输出，若默认提到 `Info` 会让原本可见的排障信息静默消失；**分级应是「可降噪」而非「默认更少」** |

| 导出 | 用途 |
|---|---|
| `logging::init()` | 各进程入口调用；幂等且失败安全（重复调用返回 `false` 不 panic） |
| `DDRUN_LOG` | 级别开关，取值 `off/error/warn/info/debug/trace`（大小写不敏感），支持按 target 定向：`warn,dd_gui::app=debug`（最长前缀优先） |
| `Filters` / `parse_level` / `StderrLogger` | 可测的纯逻辑（8 条单测覆盖默认值、裸级别覆盖、大小写、定向最长前缀、`off` 全静默、`max_level` 上界） |

**接线面（入口 4 处 + 分级替换 24 个文件）**：

| 位置 | 改动 |
|---|---|
| 入口 | `dd-gui/src/main.rs`、`dd-run-cli/src/main.rs`、`dd-ext/src/lib.rs::run`、`dd-ext-sample/src/main.rs` 各加一行 `dd_protocol::logging::init()` |
| 依赖 | `dd-protocol`（`log = { version = "0.4", features = ["std"] }`——`set_boxed_logger` 在 `alloc` 之下，默认 feature 在 workspace 合并后可能被关掉，**实测踩到**故显式声明）、`dd-gui`、`dd-ext`、`dd-ext-sample`、`dd-run-cli` 各加 `log = "0.4"` |
| 分级替换 | **131 处**（24 个文件）：`log::debug!` **85**、`log::warn!` **39**、`log::info!` **7**（`error!` 0 处——现有日志点均属「失败但可继续」，无进程级致命路径） |

**分级口径（保守、可回溯）**：异常路径（失败/错误/拒绝/超时/不可用/回落/熔断）→ `warn!`；生命周期与关键状态 → `info!`；协议流、计数与内部步骤 → `debug!`。因**默认即 `debug`**，分级判断偏差不会造成信息丢失（默认可观测性与改造前一致）——这正是选此默认值的原因。

**消息格式零变化**：保留既有 `[模块标签] 消息` 文本，后端**不加任何前缀/颜色**，接入前后输出逐字一致。

**实测验证（可复跑）**：

| 检查 | 结果 |
|---|---|
| 分级开关 | `dd-run-cli --conformance --ext-id com.ddrun.calc`：`DDRUN_LOG=debug` → stderr 7 行；`info` / `warn` / `off` → stderr **0 行** |
| **默认档等价** | 未设 `DDRUN_LOG` → stderr 7 行（与 `debug` 档一致 = 与改造前逐行等价） |
| 定向过滤 | `DDRUN_LOG=warn,dd_ext=debug` → 7 行（仅放行 `dd_ext` 的 debug 协议流） |
| **协议纯度** | 四档下 stdout **恒 14 行**且「一致性自检通过」——日志从未进入协议通道 |
| 三关 | `fmt --all -- --check` 无差异；`clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **430 passed / 0 failed**（基线 422，+8 为日志单测） |

**豁免与保留（如实记录）**：

1. **测试与构建脚本的 `eprintln!` 保留**（`dd-host/tests/roundtrip*.rs` 14 处、`dd-gui/build.rs` 1 处、`apps.rs` 测试内 1 处）——它们是测试输出/构建期提示，不属运行时日志。
2. **GUI 子系统的可见性限制**：`dd-gui` 为 `windows_subsystem="windows"`，**release 下无控制台**，stderr 默认不可见。真机排障需从终端启动或重定向 `dd-run.exe 2> dd-run.log`（已在 `main.rs` 注释与 §2.4.1 写明）。
3. **方案原文的「结构化」未做**：验收只要求「分级与开关」；结构化字段（`log` 的 kv 语法）需启用 `log/kv` feature 并逐点改造调用，收益未证实，**明确不做**。
4. **真机验收完成（2026-10-07，自动化会话）**：方案验收「真机开启 debug 日志可复现一次扩展崩溃/超时链路」——以 dist 实例运行中外部终止 filesearch sidecar（`taskkill`，退出码 1）复现**崩溃链路**：1 Hz 看门狗帧当帧检出并落分级日志「扩展进程已退出：com.ddrun.filesearch（崩溃/非 0 退出码，移除保活…）；诊断：退出码 1；stderr: …」（debug 级）+「连续崩溃 1/3 次」熔断计数（debug 级）；stderr 重定向（`2> log`）口径 §2.4.1 实证可用。超时链路不另复现（判据「崩溃/超时」二选一已满足；超时分支由 R-04 注入式单测锚定）。

**纪律备注**：本批仅改工作副本，**未 commit**（按项目约定由人工审核提交）。

> ⚠️ **过程记录**：批量替换脚本用 `Path.read_text()` 读取（默认做换行规范化）后以 `newline=""` 写回，**曾担心把 CRLF 文件翻成 LF**；随后按 `git show HEAD:<file>` 的行尾风格逐文件核验，确认 24 个受影响文件中仅 3 个原本是 CRLF 且已恢复，`git diff --numstat` 增删对称（无整文件重写）。教训：**批量改 Rust 源码务必用字节模式或显式 `newline=""` 读**，并在改后用 `numstat` 验证。

### 2.5 依赖治理 / 安全（O3）— ✅ 已落地

**结论（2026-09-15）**：CI 新增独立 `audit` job（RustSec 漏洞扫描 + 死依赖检测），并以 Dependabot 承担「可升级」维度；本地实跑两项检查均为**零发现**。详见 §2.5.1。

**改动前现状（2026-09-14 取证）**：依赖整体克制（`everything-ipc` 锁 `=0.1.4`、`image` 仅开 `png`/`ico`、`eframe` `default-features=false`），但**无任何自动化治理**——CI 只有 build / test / clippy / fmt 四关，依赖漏洞与死依赖没有可观测入口。

#### 2.5.1 落地记录（2026-09-15，Phase 1 第三项）

**选型（对方案原建议做了两处务实替换，均附依据）**：

| 维度 | 方案原建议 | 实际落地 | 理由 |
|---|---|---|---|
| 漏洞 | `cargo audit` | ✅ `cargo audit`（照办） | CI 用 `taiki-e/install-action@v2` 取**预编译**二进制，不占 runner 编译时间 |
| 死依赖 | `cargo udeps` | ⚠️ 改用 `cargo machete` | udeps 需 **nightly 工具链**且每次冷编译整棵依赖树（CI 从分钟级变十分钟级）；machete 基于 identifier 匹配、stable 秒级，对 339 包规模足够；误报可用 `[package.metadata.ignore]` 豁免 |
| 可升级 | `cargo outdated` | ⚠️ 改用 **Dependabot** | outdated 需编译元数据且无提醒机制；Dependabot 零维护、发现新版本自动开 PR（按月，低打扰） |
| lock 提交 | 保持提交 | ✅ 保持（`Cargo.lock` 已在版本控制内） | — |

**改动面（2 个文件）**：

| 文件 | 内容 |
|---|---|
| `.github/workflows/ci.yml` | 新增 `audit` job（`ubuntu-latest`——审计与平台无关，linux runner 最省时）：`cargo audit`（发现 vulnerability 即失败；unmaintained / informational 只警告不阻塞，避免第三方软性告警卡死 CI）+ `cargo machete` |
| `.github/dependabot.yml` | **新增**：cargo 与 github-actions 两个生态按月检查更新 |

**本地实测取证（2026-09-15）**：

| 工具 | 结果 |
|---|---|
| `cargo machete` v0.9.2 | **零死依赖**（"didn't find any unused dependencies"） |
| `cargo audit` v0.22.2 | 载入 **1246** 条 RustSec advisory，扫描 **339** 个依赖 → **无任何漏洞**（exit 0） |

> 两个环境注记：①本机 `cargo install cargo-audit`（windows-gnu）**编译失败**（长依赖链，重试无益），改用官方 release 的 `x86_64-pc-windows-msvc` **预编译二进制**——msvc 产物在 Windows 上直接可跑、不依赖工具链，这也正是 CI 里用 `install-action` 的同一理由；②本机代理对 `github.com/.../releases/download` 有 CONNECT 限制（curl 报 `CONNECT tunnel failed, 502`），走 PowerShell 通道可绕过。

**验收结果**：

- **本地**：`cargo audit` 与 `cargo machete` 均**零发现**；`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **422 passed / 0 failed**（本批无 Rust 代码改动，与上批持平）。
- **CI**：新增 job 的语法与缩进已静态核对 → **2026-09-16 已在 runner 上实跑确认**：`dependencies (audit + machete)` job **success**（main@`9936ead`）；Dependabot 亦已生效，开出 4 个更新 PR（eframe 0.36.2 / pinyin 0.11.0 / actions/checkout 7 / action-gh-release 3），其分支 CI 亦全绿。

**未覆盖（如实记录）**：unmaintained / unsound / yanked 类告警当前**只警告不阻塞**。若后续要收紧，可把 `audit` 步骤改为 `cargo audit --deny warnings`，但那会把第三方仓库的软性告警一并变成红灯，建议先评估噪音量再定。

**纪律备注**：本批仅改工作副本，**未 commit**（按项目约定由人工审核提交）。

### 2.6 跨平台（O6，战略级）

**现状（2026-11-24）**：三平台阻塞 CI 门禁、运行时适配与 Windows/Linux/macOS 发布产物均已落地；v0.3.0 三平台包已发布。剩余为非 Windows 真机腿（热键实按、Wayland 降级、双开提示、Linux 中文截图）。Windows 专属点仍为 `DWM` 材质/圆角/边框、`windows-sys` 调用与托盘。

**剩余工作**：M10 代码与发布链已兑现，当前只补非 Windows 真机验收；不再重复立项平台守卫、全局热键或打包链。

#### 2.6.1 批次二：运行时收敛清单（2026-10-11，守卫审计结论）

三平台编译门禁（首批）已实证平台守卫**编译级完备**；本批逐面审计 `windows_sys` 消费点的**运行时降级语义**与非 Windows 缺席行为——全部有 `#[cfg(not(windows))]` stub（`hotkey.rs` / `tray.rs` / `platform/` 子模块各自的非 Windows 桩段），编译期零裸奔：

| 运行时面 | 实现 | 非 Windows 语义（当前） | 真机腿（M10 验收时逐项） |
|---|---|---|---|
| 全局热键（`RegisterHotKey` 线程） | `hotkey.rs` gated | **批次三起为真实现**：`global-hotkey` crate（Linux 仅 X11，Wayland → manager 创建 Err 走启动降级路径）；见 §2.6.2 | 热键实按 toggle（X11/Wayland/macOS 三腿）、Wayland 降级提示可见性、捕获对话框行为 |
| 托盘（`Shell_NotifyIcon`） | `tray.rs` gated | 无托盘图标 | 启动/退出无托盘不报错；设置页「托盘」项语义 |
| DWM 材质/圆角/边框/强调色 | `platform.rs` gated | 材质恒关、system accent 回落 `Palette::accent` | 外观三档不崩、不闪 |
| 单实例互斥（`CreateMutexW` + MessageBox） | `main.rs` gated | **批次三起为 Unix socket bind 互斥**（探活 + 死链清理 + 并发窗口处置）；见 §2.6.2 | 双开第二实例提示形态（stderr vs 图形）、`$XDG_RUNTIME_DIR` / `$TMPDIR` 路径腿、崩溃残留死链自愈 |
| 捕获钩子（WH_KEYBOARD_LL + IME 守卫） | `capture_hook.rs` gated | 无钩子（IME/吞键守卫随之缺席） | 面板内输入/IME 正常 |
| 文件搜索 sidecar（Everything/es.exe + IPC） | Windows 专属工具链 | sidecar 产物不随 Linux/macOS 分发 → 文件搜索类别整体缺席（聚合层优雅降级） | 无 sidecar 时启动零报错 |
| reveal / file:// 打开（explorer 链路） | `platform.rs` gated | reveal 缺席；`open_url` 的 file:// 语义为 Windows 形态 | `open_url` 三 scheme 在非 Windows 的回落 |

**批次二随批门禁扩展**：spawn 类 `--roundtrip`（协议全链路 + 真实子进程）接入三平台门禁（conformance calc 之外），证明协议栈与子进程管理在非 Windows 可用。

**后续批次（需决策/真机）**：~~① 全局热键跨平台选型~~ ✅ **批次三落地**（`global-hotkey` crate，§2.6.2）；~~② 打包链平台化~~ ✅ **批次四落地**（三平台发布产物 + dlopen 清单，§2.6.3）；~~③ 互斥替代方案~~ ✅ **批次三落地**（Unix socket bind，§2.6.2）；④ 真机腿（上表逐项，含批次三新增腿）。**O6 剩余 = 仅 ④ 真机腿。**

#### 2.6.2 批次三：非 Windows 运行时对齐第一批——全局热键 + 单实例互斥（2026-10-11 落地）

承接 §2.6.1 后续批次 ①③（②打包链与④真机腿不动）。两项均为**纯 non-Windows 分支改造**——`#[cfg(windows)]` 现行实现零字节改动，Windows 构建无新依赖、无行为变化。

**① 全局热键接入 `global-hotkey` crate（选型决策落地）**：

- **选型**：`global-hotkey` 0.8（Tauri 系维护，Apache-2.0 OR MIT）。平台注记：Linux 仅 X11（x11rb 后端），**Wayland 不支持**——manager 创建即 Err，走既有「启动注册失败降级」路径（无热键运行 + 设置页可换键重试）；macOS 官方注记 manager 宜在主线程创建，本实现仍在专用线程创建，包 `catch_unwind` + `Err` 双护栏降级（macOS 腿归 ④ 真机验证）。
- **依赖面**：仅登记 `[target.'cfg(not(windows))'.dependencies]`——Windows 构建不编译、不进依赖树；传递依赖 crossbeam-channel / keyboard-types / once_cell / thiserror + 平台后端（Linux x11rb、macOS objc2 系），由 cargo audit / machete 既有门禁覆盖。
- **位掩码口径不变**：`settings.hotkey_mods` 仍为 Windows 惯例（ALT=1/CONTROL=2/SHIFT=4/WIN=8），新增非 Windows 纯函数 `mods_mask_to_modifiers`（WIN 位 → SUPER：Linux=Super 键、macOS=Cmd）与 `vk_to_code`（VK 码 → `keyboard_types::Code`，覆盖 `hotkey_vk_label` 全键集 + 未知码 → None），单测锚定（随 Linux/macOS 门禁执行）。
- **线程模型**：沿用「专用线程 + 事件回发」骨架，`PostThreadMessageW` 换 std mpsc 命令通道；循环 = 非阻塞清空命令（重注册：unregister 旧 → register 新，失败回滚旧键并回发 `ReRegistered{ok=false, rolled_back}`，seq 协议与 Windows 逐位一致）→ 非阻塞轮询 `GlobalHotKeyEvent::receiver().try_recv()`（过滤 `Pressed` 发 `Toggle` + `request_repaint`）→ `cmd_rx.recv_timeout(25ms)` 节拍兜底（命令/热键延迟上限 25ms，唤醒频率 40/s 量级）。通道断开（`HotkeyThread` drop，进程退出）即退出循环。
- **启动降级语义**：manager 创建失败（Wayland / 无显示）或初始注册失败 → `ReRegistered{seq=0, ok=false}`，与 Windows 启动失败逐位一致（lifecycle 既有 R-15/未注册位处理，零 UI 改动）。

**③ 单实例互斥：Unix socket bind 替代（std-only，零新依赖）**：

- **机制**：`UnixListener::bind` 占位——进程存活期间独占路径，进程退出内核关 fd 即释放，**无 lock 文件崩溃残留问题**（Windows `CreateMutexW` 的同语义 std 替代）。路径 `$XDG_RUNTIME_DIR/dd-run.sock`（Linux 桌面会话 per-user 运行时目录）；回落 `$TMPDIR/dd-run-{$USER}.sock`（macOS 无 XDG_RUNTIME_DIR，其 $TMPDIR 本身 per-user）。
- **死链处理**：bind 不清理残留 socket 文件，故先 `UnixStream::connect` 探活——能连 = 有活实例（提示后 exit）；连不上 = 死链/无实例，`remove_file` 后 bind；bind 报 `AddrInUse` = 并发窗口第二实例，按已在运行处理。
- **对齐口径**：listener 有意 `mem::forget` 泄漏至进程退出（= Windows 不 CloseHandle）；创建失败降级不互斥照常启动；第二实例提示暂为 stderr 双语文本（此阶段无 GUI——Windows 用 `MessageBoxW`，非 Windows 提示形态待 ④ 真机腿评估）。

**验收**：Windows 侧 fmt/clippy/test 全绿零差异；Linux/macOS 门禁 build --all-targets + test（映射单测）+ conformance/roundtrip 照跑；运行时行为腿（热键实按、双开提示、Wayland 降级）归 ④ 真机。

#### 2.6.3 批次四：打包链平台化——三平台发布产物 + 运行时依赖清单（2026-10-11 落地）

承接 §2.6.1 后续批次 ②（④真机腿仍不动）。原则：**release.yml 三平台矩阵 + 单一脚本单一来源**——`tools/package.sh` 平台分支化（uname 检测），非 Windows 分支产出免安装单二进制包；Windows 分支逻辑逐字节不动。

**产物形态（定案）**：

| 平台 | 产物 | 内容 |
|---|---|---|
| Windows | `dd-run-<ver>-portable.zip`（既有） | `dd-run-<ver>.exe` + `extensions.d/`（filesearch sidecar + `.sig` 可选） |
| Linux | `dd-run-<ver>-linux-x86_64.tar.gz` | `dd-run-<ver>/dd-run`（单二进制）+ `README-dist.txt` |
| macOS | `dd-run-<ver>-macos-aarch64.tar.gz` | 同上（runner = macos-latest = arm64，与 CI 门禁同三元组） |

- **sidecar 不随非 Windows 包**（§2.6.1 已定：Everything/es.exe 为 Windows 专属工具链，filesearch 类别在非 Windows 整体缺席、聚合层优雅降级）→ 非 Windows 包**无签名面**（O14 签名钩子仅 Windows 分支）。
- **不做 .app bundle / AppImage / deb**（后续可选）：.app 需图标与 Info.plist 资产且未签名公证分发意义有限；先以 tar.gz 单二进制对齐「免安装绿色包」定位。
- **数据目录**（README-dist.txt 记载，`manifest::dd_run_dir` 三平台对称）：Linux `$XDG_CONFIG_HOME/dd-run`（缺省 `~/.config/dd-run`）、macOS `~/Library/Application Support/dd-run`。

**运行时 dlopen 依赖清单（README-dist.txt 承载）**：依赖树实证（winit 0.30.13 = `x11-dl` 2.21 dlopen 仅 xlib/xlib_xcb/xcursor/xinput2 五模块 + `x11rb` libloading 特性 dlopen libxcb + `xkbcommon-dl` 0.4.2 dlopen libxkbcommon(-x11)；glutin = `glutin_egl_sys`(libEGL) / `glutin_glx_sys`(libGL)；`wayland-backend` dlopen 特性 → libwayland-client）——Linux 需系统装有（Debian/Ubuntu 包名，**按会话类型二选一**）：X11 会话 `libx11-6 libx11-xcb1 libxcb1 libxcursor1 libxi6 libxkbcommon0 libxkbcommon-x11-0 libegl1 libgl1`；Wayland 会话 `libwayland-client0 libxkbcommon0 libegl1 libgl1`。macOS 无外部 dlopen（系统框架自足）。缺库表现为启动报错（winit dlopen 失败），非静默。**核对产出修正**：初版清单含 libxrandr2/libxinerama1/libxrender1/libxtst6 为旧版 winit 的面——winit 0.30 的 randr 走 x11rb 纯 Rust 协议、不加载额外库，已按源码实证收窄。

**工具链口径**：仓库 `.cargo/config.toml` 硬编码 `build.target = windows-gnu`（单机开发口径）——非 Windows 分支显式 `--target <rustc host 三元组>` 覆盖（与 CI 门禁 `CARGO_BUILD_TARGET` env 同语义，O6 首批 E0463 的既有修复口径）。

**release.yml 扩展**：新增 `release-linux` / `release-macos` 两 job（ubuntu-latest / macos-latest，timeout 45，action 复用既有 SHA pin），各自「tag↔Cargo.toml 版本校验 → package.sh → tar.gz attach 同一 Release」（softprops 多次调用 = 追加 assets）；加 `workflow_dispatch` 触发器供无 tag 验证三平台构建（产物不 attach）。**发布链真跑验证归下一次 tag**（或 dispatch 手动验证），本批验证口径 = 脚本语法 + Windows 分支回归跑 + linux/apple 双目标 release 编译可链接性（CI 门禁 debug 构建已证编译面，release 链接面随首次发布验证）。

### 2.7 已知未闭环项收敛（重排优先级）

| 项 | 优先级 | 备注 |
|---|---|---|
| 文件搜索 P2 真机验收 A-33-05…A-33-10 | ✅ 已落地 | **两轮完成**（09-15 首轮 / **09-17 补 `es.exe`**）：A-33-05 基线 p95 324.21ms → 降幅 **91.27%**、A-33-06 回落分支 **3/3 返回真实结果** → 与 A-33-07/A-33-10 一并 **通过**；**A-33-08** 于 2026-12-13 关闭余格：仅 Win11 × 1.4 × 非提升单点实测，Win10 / 1.5 / 命名实例 / 提升格不作覆盖承诺；P2-6 特殊失败分支已于 2026-11-27 闭环——详见 [验收报告](./search-file-p2-acceptance-2026-09-15.md) v1.7 |
| 协议错误码接线（见 2.2 / O1） | ✅ 已落地 | 2026-09-15 落地：`dd-protocol::envelope` 共享校验层 + 超限致命化（原「高」） |
| 方法名常量层（见 2.3 / O2） | ✅ 已落地 | 2026-09-14 落地，12 个方法名常量 + 一致性测试（原「高」） |
| macOS/Linux 构建验收 | 战略 | 见 2.6 |
| I3 图标 32px 回退 | 保留 | 设计文档已定「视真机效果再定，不阻塞交付」——属**真机依赖项**（Phase 2 范畴），非文档卫生问题（§2.7.1） |
| CHANGELOG 缺日期 / example README CRLF | ✅ 已落地 | 2026-09-15：`[0.1.0]` 补日期；行尾全仓 `.md` 均 `i/lf w/crlf` 合规（§2.7.1） |
| LRU 容量可配置（Settings 无字段） | ✅ 已落地（N4 承接） | **不属文档卫生（O8）**：需 Settings 字段 + 设置页行 + 持久化 + 消费点改造，待单独立项（§2.7.1）——**已于 2026-10-03 由 future-features-plan N4 落地**（`Settings.warm_capacity` 1–16 默认 8，设置页「常规」下拉，缩容即时驱逐） |

#### 2.7.1 落地记录（2026-09-15，Phase 1 第四项 O8）

§1 表格把 O8 列为四项，**取证后发现四者性质不同**，故按「能确定性收尾的做完、不宜在本批做的明确记档」处置：

| 原列项 | 实测状态 | 处置 |
|---|---|---|
| CHANGELOG 缺日期 | `[0.1.0]` 条目确实缺日期（`[0.1.1]` 条目已有） | ✅ **已修**：补为 `## [0.1.0] - 2026-09-06`——日期取自 `git for-each-ref` 的 tag creatordate（实测值，非推测） |
| `examples/python-minimal/README.md` 行尾 LF | **已合规**：`git ls-files --eol` 显示全仓 `.md` 均为 `i/lf w/crlf` | ✅ **无需改动**——2026-09-14 的「全仓 30 份 md 行尾归一化」已覆盖该文件，此项仅作确认 |
| I3 图标 32px 回退 | [`icons-typography-plan.md`](./icons-typography-plan.md) §3/§6 明载「未做；主链路覆盖绝大多数应用，**视真机效果再定，不阻塞交付**」 | **保持不做**：属**真机依赖项**（Phase 2 范畴），不是文档卫生缺陷 |
| LRU 容量可配 | 当时为编译期常量；**后续状态：N4 已于 2026-10-03 落地**——`Settings.warm_capacity` 可配 1–16、默认 8，设置页即改即生效 |

> **本项实际范围（结论）**：O8 名义四项，实质只有 **1 项是真正的文档卫生缺陷**（CHANGELOG 日期），另 1 项已于前批解决（行尾），剩余 2 项经取证确认**分属真机依赖项与功能项**——本批未越界处理，已逐条记档以便后续排期。这是把不确定性从交付里剔除，而非遗漏。

**验证**：本批仅改 1 处 `CHANGELOG.md`（版本标题补日期）+ 文档口径；`cargo fmt --all -- --check` 无差异、`cargo clippy --workspace --all-targets` 0 warning、`cargo test --workspace` **422 passed / 0 failed**（无代码改动）；`python tools/docscan.py` 失效链接 (none)。

**纪律备注**：本批仅改工作副本，**未 commit**（按项目约定由人工审核提交）。

---

## 3. 推荐实施顺序（分阶段，先确定性的）

- **Phase 1（低风险·确定性，建议首批）**：~~O2 方法名常量~~ ✅（2026-09-14）→ ~~O1 协议错误码接线~~ ✅（2026-09-15）→ ~~O3 依赖治理~~ ✅（2026-09-15）→ ~~O8 文档卫生~~ ✅（2026-09-15）——**四项全部落地，Phase 1 关闭**。
- **Phase 2（中风险·需真机）**：~~O4 可观测性~~ ✅（2026-09-15）→ ~~O7 文件搜索 P2 真机验收~~ ✅ **两轮完成**（2026-09-15 / **2026-09-17 补 `es.exe`**）——**Phase 2 主体落地**。O7 的 A-33-08 剩余矩阵已于 2026-12-13 关闭（不测，未验证面按回落承接）；P2-6“IPC 探活真但查询失败且 es 失败”特殊分支已于 2026-11-27 闭环，两者均见 [验收报告](./search-file-p2-acceptance-2026-09-15.md) §5。
- **Phase 3（战略）**：O6 跨平台 M10。
- **O5 体积**：~~O5-a default_fonts 移除~~ ✅（2026-10-07，宿主单件 -1.35 MiB）；O5-b/O5-c 明确不做/暂缓（见 2.1）。

> 每批遵循项目既有纪律：**设计稿/方案先行 → 仅改工作副本、不自动 commit → fmt/clippy/test 全绿 + 对应单测/一致性测试 + 体积/内存类重编 dist 实测**。
>
> **文档回写六处（2026-10-06 增补第⑥步收口门）**：① 本文档状态推进 → ② `implementation.md` 批次段 → ③ `CHANGELOG.md` 新条目 → ④ `INDEX.md` 状态/版本/行数 → ⑤ 关联文档 → ⑥ **收口门 `node tools/docscan.mjs`**——失效链接与 INDEX 行数登记 vs `wc -l` 实测双检查，任一漂移 exit 1（六日审计发现批量回写时行数同步屡次遗漏、CHANGELOG 累积漂移 412 行，故工具化把关；doc-audit-2026-09-29 的 17 行回填同样属此漏项）。

---

## 4. 与既有文档关系

- 不重复 `memory-optimization-plan.md`（内存 M1–M3 已落地）、`refactor-layering-plan.md`、`apps-filtering-plan.md`、`icons-typography-plan.md`、`search-file.md`。
- 本方案为**增量总览**，承接 `doc-code-diff-2026-09-13.md` 已修 71 条之后的「下一轮优化」入口；该文 §5 的原 P-01（超限处置）已由本项落地，[`INDEX.md`](./INDEX.md) §5 的 `-32002`/`PageInfo` 已于 2026-09-17 定稿关闭（`-32002` 为扩展侧可用错误码、宿主不产出；`PageInfo` 维持不传递）。
- 落地任一项后，回写 `implementation.md` §2 对应里程碑与 `INDEX.md §5`。

---

## 5. 版本演进

| 版本 | 日期 | 变更 |
|---|---|---|
| v1.12 | 2026-11-24 | 当前状态校正：O5-a 已落地、O5-b 不做、O5-c 暂缓；O6 代码与三平台发布完成、余真机腿；O7 余 A-33-08；LRU 容量可配已由 N4 落地 |
| v1.13 | 2026-11-24 | 关系说明修订：`-32002` / `PageInfo` 已定稿关闭，不再列为待决策 |
| v1.14 | 2026-11-25 | 状态口径修正：顶部由“规划中”改为“生效中（O6/O7 余真机验收）”；O7 区分 A-33-08 承诺红线与 P2-6 特殊失败分支补证 |
| v1.15 | 2026-11-25 | 产出核对修正：A-33-08 明确为 A-33 唯一红线，P2-6 特殊分支另计 |
| v1.16 | 2026-11-25 | 安全与可实现性复核：P2-6 改用 VM/隔离 PATH 失败桩，禁止改名真实 `es.exe`；引用验收报告升 v1.7 |
| v1.17 | 2026-11-25 | 最终引用同步：验收报告统一引用 v1.7 |
| v1.18 | 2026-12-13 | **真机腿关闭**：O6 ④ 非 Windows 与 O7 的 A-33-08 余格一并关闭（不测），状态行改「O6/O7 真机腿已关闭」，§1 结论 / O7 行 / §4 验收表同步；非 Windows 只声明 CI 通过，文件搜索只声明 Win11 单点实测 + 回落承接 |
