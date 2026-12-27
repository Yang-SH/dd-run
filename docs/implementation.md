# dd-run 实施方案

> **状态**：生效中 ｜ **版本**：v0.2.0 ｜ **最后更新**：2026-12-14
> **关联**：[protocol.md](./protocol.md) · [manifest-schema.md](./manifest-schema.md) · [extensions.md](./extensions.md) · [../cmdpal-platform-agnostic-design.md](../cmdpal-platform-agnostic-design.md)
> **本文件只保留"现在仍要照着做/验收"的内容**：范围、验收映射、ADR、风险。里程碑过程、发版台账、实施沿革与测试计数属时点记录，逐字迁移到 [archive/implementation-history-2026-12-14.md](./archive/implementation-history-2026-12-14.md)；当前版本与发版链见 [CHANGELOG](../CHANGELOG.md) 与 Releases。

---

## 里程碑一览

| 里程碑 | 结论 | 记录 |
|---|---|---|
| M0–M9 | 全部关闭（2026-09-01 ～ 09-11） | [archive/m0-record.md](./archive/m0-record.md) … [archive/m9-inprocess-builtins.md](./archive/m9-inprocess-builtins.md) |
| v5.2 UI 优化 B1–B8 | 关闭（2026-09-13） | [archive/implementation-history-2026-12-14.md](./archive/implementation-history-2026-12-14.md) §M5 |
| 后续批次（O/N/P 系列） | 全部落地或销项，0 条开放任务 | 同上 §沿革；决策留痕见 [docs/agent-context/](./agent-context/) |

## 1. 目标与范围

本方案把设计文档中的抽象模型拆成**可依次交付的里程碑**。每个里程碑都有明确的完成判据，判据直接映射到设计文档 §10 的验收项 A1–A12。

**MVP 范围**（M0–M4 全部完成即 MVP）：

- 全局热键唤起的跨平台面板（Windows / macOS / Linux）
- 4 类页面中的 **ListPage + DetailPage**（设计文档 §4.5）
- MVP 原始 5 个内置扩展：Apps / Calc / System / WebSearch / Shell；**当前启用** Apps / Calc / WebSearch / Shell / Windows / File Search（Windows 专属，2026-12-25 由随包 sidecar 并入内置 in-process），System/Bookmarks 实现保留但产品停用
- 扩展机制：**清单发现 + 子进程 JSON-RPC（第三方 / sidecar）**，**内置扩展走 in-process**（见 ADR-1）；支持第三方扩展
- frozen / stub / LRU 懒加载

**明确不在 MVP**（见 README 非目标）：Windows 专属扩展（§7 中 9 个 Windows 专属项）、Gallery 商店、WASM 沙箱、进程注册发现、FormPage/MarkdownPage（按需追加，非阻塞）。

---

## 2. 验收映射总表

| 验收项 | 内容 | 里程碑 |
|---|---|---|
| A1 | 全局热键可唤起/隐藏 | M1 |
| A2 | 冷启动首屏 < 200ms（**目标值，需实测**） | M3 实测 |
| A3 | 输入过滤 < 16ms/帧（**目标值，需实测**） | M4 实测 ✅（2000 项 3.7ms，debug；真机记录值，见 m4-record §3.7） |
| A4 | 单测覆盖 8 种 `CommandResultKind` | M2 |
| A5 | 页面栈 `GoBack` / `GoHome` | M2 |
| A6 | frozen 冷启动不拉起，点击桩项复热成功 | M3 |
| A7 | LRU 保活 N 个，超出释放并标 stub | M3 |
| A8 | 扩展崩溃后宿主不退出、可恢复 | M4 |
| A9 | 列表更新走"事件 + 全量拉取" | M2 |
| A10 | 内置扩展覆盖 Apps/Calc/System/WebSearch/Shell（原始 M4 口径；当前 System 停用，活动清单 = `dd_ext::builtins::builtin_specs()`） | M4 |
| A11 | 核心路径 100% 键盘可达（口径：真机人工走查，无自动化覆盖率度量） | M1 |
| A12 | 协议双向方法齐全，能力调用不阻塞 UI | M0 + M1 |

> A2 / A3 为**设计预期、非已证事实**（设计文档 §8.3、§11）。实测不达标时，做法是**记录实测值与瓶颈并据此决策**，而不是下调目标值以通过验收。

---

## 3. 架构决策记录（ADR）

### ADR-1：扩展隔离用「子进程 + NDJSON JSON-RPC」，内置扩展例外走 in-process（二分表述）

- **状态**：已接受（M9 起修订为二分表述）
- **背景**：CmdPal 在 Windows 上用进程外 COM 隔离扩展（设计文档 §6.2）。跨平台无 COM，需选择等价物。
- **决策（二分）**：
  1. **第三方扩展 / sidecar：独立子进程 + stdin/stdout NDJSON JSON-RPC**。进程隔离成立——扩展崩溃不影响宿主，且扩展可用任意语言实现（M8 已实证 Python 全表面走通协议全链路）。
  2. **当前启用的内置扩展（apps / calc / websearch / shell / windows / filesearch）：宿主进程内（in-process）**。M9 起由宿主直接驱动 `dd_ext::serve_line`，**不再 spawn 子进程、不再内嵌扩展 exe**（文件搜索 2026-12-25 并入，不再以 sidecar 分发）——`dd-gui/build.rs` 的 `EMBED_EXES` 已清空为 `&[]`，`embedded::materialize()` 恒返回 `None`。`embedded` 模块**保留为将来内嵌 sidecar 的扩展点**。System/Bookmarks 实现保留但产品停用，不进入活动注册表。协议 v1.0 零改动（in-process 与子进程走同一套 NDJSON 路由，字节等价）。
- **理由**（对子进程路径成立）：① 零沙箱运行时；② 跨平台直出；③ 调试简单（`tail -f` 看协议流）；④ 扩展可用任意语言编写。
- **代价与缓解**：进程启动有开销 → 用 frozen/stub 磁盘缓存 + LRU 保活缓解（M3）；内置走 in-process 消除启动开销与单文件分发负担。
- **备选方案**：WASM 沙箱（`wasmtime` / `extism`）——隔离更强、启动更快，但宿主需实现沙箱运行时，且扩展必须能编译到 WASM。

### ADR-2：GUI 框架用 egui

- **状态**：已接受（**M1 需验证键盘焦点，不通过则重新评估**）
- **背景**：需一个纯 Rust、跨平台、无重依赖的 GUI 方案，且不引入 Visual Studio / Windows SDK 依赖（设计文档 §8.3）。
- **决策**：egui（glow / wgpu 后端）。
- **理由**：① 纯 Rust，自带渲染后端绑定；② 即时模式天然适合"列表内容频繁随搜索变化"的面板；③ 生态成熟。
- **代价与风险**：即时模式下键盘焦点需自建（A11 风险，已在 M1 验证通过）；无障碍支持弱于保留模式框架。
- **备选方案**：Slint、iced。

### ADR-3：扩展发现用「清单文件扫描」

- **状态**：已接受
- **背景**：CmdPal 用 `AppExtensionCatalog` / 注册表发现扩展。跨平台需等价物。
- **决策**：扫描扩展目录下的 `*.json` 清单文件（见 [`manifest-schema.md`](./manifest-schema.md)）。
- **理由**：最简单、零运行时、易调试；扩展的安装/卸载就是文件增删。
- **代价**：扩展需自行安装到目录，无自动发现能力。
- **备选方案**：进程注册（socket/命名管道）、WASM 内嵌（MVP 不做）。

### ADR-4：协议成帧用 NDJSON

- **状态**：已接受
- **背景**：JSON-RPC 2.0 不定义成帧，需自选。
- **决策**：一行一条紧凑 JSON，以 `\n` 结尾（见 [`protocol.md`](./protocol.md) §2.2）。
- **理由**：payload 全是几十到几百字节文本，无二进制需求；按行读写 I/O 循环最简；调试肉眼可读。
- **代价**：消息内不得有裸换行（JSON 转义天然保证）；不支持 pretty-print 多行 JSON。
- **备选方案**：LSP 式 `Content-Length` 头、长度前缀二进制。

---

## 4. 现状（不重复叙述）

当前版本、发版链与变更历史以 [`CHANGELOG.md`](../CHANGELOG.md) 与 GitHub Releases 为唯一口径；开放任务数为 0（2026-12-13 清零）。测试与产物体积一律以 CI 产物为准，不在文档里写快照数字（`tools/agent-context.mjs` 会拒绝）。

---

## 5. 风险与未决

| # | 风险 / 未决项 | 处置 |
|---|---|---|
| R1 | **egui 键盘焦点**可能无法满足 A11 的 100% 键盘可达 | ✅ 已关闭（2026-09-02）：R1 尖峰 `ctx.input_mut(consume_key)` 拦截方案经真机人工验收通过，R1 通过、ADR-2 成立 |
| R2 | **冷启动 A2 < 200ms** 数据就绪实测 ~2ms 达标；total 高因 GUI/wgpu+msyh 字体加载 | ✅ 已关闭（2026-09-02）：A2 数据就绪 ~2ms 达标（真机记录值，代码内无基准工具可复跑）；total 高因 GUI/wgpu+msyh 字体（R2 记录瓶颈、不调目标） |
| R3 | **A3 < 16ms/帧** 在大结果集下可能不达标 | ✅ 已关闭（2026-09-03，M4 P5）：nucleo 打分排序，2000 项 ×6 字段实测 3.7ms < 16ms/帧 |
| R4 | 上游 PowerToys 文档引用边界复核 | ✅ 已采用 **MIT**；引用边界已复核销项（批次 8.3，2026-09-10，见 L6） |
| R5 | 设计文档 §7 中 **9 个 Windows 专属扩展**不可移植 | 已在 §7 加平台列标记；MVP 不纳入 |
| R6 | CmdPal 仍处于 **preview**，上游接口可能演进 | 设计文档已标注核验日期；协议 v1.0 冻结后以本协议为准 |
| R7 | 设计稿字体依赖 Google Fonts（国内可能不可达） | 已改为本地优先分层字体栈，CDN 仅作渐进增强 |


