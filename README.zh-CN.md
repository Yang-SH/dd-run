# dd-run

[English](./README.md) | [简体中文](./README.zh-CN.md)

> **状态**：生效中 ｜ **版本**：v0.4.6 ｜ **最后更新**：2026-12-27

**用 Rust 从零构建的命令面板 / 启动器，核心与平台无关。** **Windows** 为主力支持平台；macOS / Linux 提供免安装绿色包（三平台阻塞 CI 门禁同源构建、构建与测试全绿的预览版；未做真机验收）。设计参考自 [PowerToys Command Palette（CmdPal）](https://github.com/microsoft/PowerToys/tree/main/src/modules/cmdpal) 模块。

> **当前状态**：MVP 里程碑 **M0–M9 已全部关闭**并通过真机验收（M0–M6 核心面板与设置；M7 发布工程；M8 扩展生态验证；M9 内置扩展进程内化）；**v0.3.0** 已于 **2026-11-23** 发布（上一版 v0.2.1，2026-10-11）——自 0.2.1 起的累计变更（质量门禁 / 结构重构 / 功能增量）见 `[0.3.0]` 段。**v0.4.0** 已于 **2026-12-01** 发布（上一版 v0.3.0，2026-11-23），自 0.3.0 起的变更见 `[0.4.0]` 段；**v0.4.1** 已于 **2026-12-10** 发布（上一版 v0.4.0，2026-12-01），变更见 `[0.4.1]` 段（面板唤起选中/刷新修复 + Toast 几何修复）；**v0.4.2** 已于 **2026-12-11** 发布（上一版 v0.4.1，2026-12-10），变更见 `[0.4.2]` 段（面板尺寸记忆修复）；**v0.4.3** 已于 **2026-12-11** 发布（上一版 v0.4.2，2026-12-11），变更见 `[0.4.3]` 段（默认图标 Fluent 2 化 + 键盘导航与鼠标悬停解耦 + 窗口行显示所属进程图标）。**v0.4.4** 已于 **2026-12-12** 发布（上一版 v0.4.3，2026-12-11），变更见 `[0.4.4]` 段（设置页滚动时开关开合闪动修复——动画键由屏幕坐标改为控件身份；UWP 窗口行借用影子窗口的真实图标与本地化显示名）。**v0.4.5** 已于 **2026-12-16** 发布（上一版 v0.4.4，2026-12-12），变更见 `[0.4.5]` 段（exe 嵌入图标资源 + 兜底项按输入形态过滤、内联文件不再顶掉兜底入口 + 搜索框接受 UIA SetValue + 单实例重复启动改为委托唤出面板）；**v0.4.6** 已于 **2026-12-27** 发布（上一版 v0.4.5，2026-12-16），变更见 `[0.4.6]` 段（文件搜索并入内置 in-process 扩展、搜索排序 v1.1、搜索框聚焦底边中心展开与呼吸动效）。里程碑进度见 [`docs/implementation.md`](./docs/implementation.md) §5，遗留项台账见其 §6.1。

---

## 这是什么

`dd-run` 是一个**用 Rust 从零构建的命令面板 / 启动器**，核心与平台无关：全局热键唤起，输入即搜，键盘直达，靠扩展生态扩展能力。**Windows 为主力平台**；macOS / Linux 为 CI 门禁预览版——全局热键（`global-hotkey` crate）、单实例互斥、信任哈希与扩展签名已跨平台可用，托盘、DWM 窗口材质、IME 捕获钩子与 Everything 文件搜索（内置扩展）仍为 Windows 专属（其余平台优雅降级）。界面文字使用系统字体（无内嵌字体）：中文显示需系统装有 CJK 字体（建议 Noto Sans CJK / `fonts-noto-cjk`），缺失时拉丁文字可读、中文显示为方块。

它的架构与扩展契约**提炼自微软 PowerToys 的 CmdPal 模块**，但不是 CmdPal 的移植——CmdPal 深度绑定 Windows（WinRT / COM / XAML），`dd-run` 把其中的平台无关部分（UI 模型、扩展契约、宿主生命周期）抽象出来，换成 Rust 生态的等价实现：

| CmdPal（Windows） | dd-run（平台无关设计） |
|---|---|
| 进程外 COM / WinRT | **子进程 + NDJSON 上的 JSON-RPC**（见 [`docs/protocol.md`](./docs/protocol.md)） |
| AppExtensionCatalog / 注册表发现 | **清单文件扫描**（`extensions.d/*.json`，见 [`docs/manifest-schema.md`](./docs/manifest-schema.md)） |
| WinUI 3 / XAML | egui（见 [`docs/implementation.md`](./docs/implementation.md) ADR-2） |
| C# 扩展 | 任意能读写 stdin/stdout 的语言 |

## 特性一览

- **键盘优先**：核心路径（唤起 → 搜索 → 选择 → 执行 → 返回 → 关闭）100% 可纯键盘完成。
- **6 个已启用内置扩展（Windows 含文件搜索）**：应用、计算器、网页搜索、Shell、窗口切换、文件搜索（Everything 优先、无 Everything 时本地索引回落，仅 Windows；面板内 `Ctrl+F` 直达）全部进程内化运行（文件搜索 2026-12-25 由随包 sidecar 并入）。根页输入非空查询时，还会在命令结果之后追加最多 10 条「文件」预览（可在设置页关闭）。
- **保留但停用**：书签（`com.ddrun.bookmarks`）与系统（`com.ddrun.system`）的实现和测试仍在仓库中，但不注册，也不能通过旧清单重新加载；见[功能总览](./docs/user-feature-importance-overview.md#8-不纳入功能排序但保留代码的能力)。
- **拼音匹配**：中文名按全拼与首字母模糊命中（如 `jsq` → 计算器）。
- **设置页**（`Ctrl+,` 打开）：外观（亮暗主题、Mica/Acrylic 材质）、常规（开机自启、自定义全局热键——默认 `Alt+Space`）、搜索引擎管理（预设 + 自定义 `{q}` 模板引擎）、扩展管理（按扩展启停）。
- **多语言**：面板 UI 跟随系统显示语言。
- **快且隔离**：内置扩展常驻就绪（进程内化，无启动开销）；第三方扩展经 frozen / stub / LRU 懒加载，以独立进程运行、崩溃不影响宿主。
- **便携分发**：`dist/dd-run-<ver>.exe` 是单文件，宿主与 6 个已启用内置扩展（Windows 含文件搜索）进程内化打包（M9 起不再内嵌 exe，也不再随包携带 sidecar），`strip = "symbols"`。无安装器：解压发版 zip 即用。macOS / Linux 另有免安装 `tar.gz`（单二进制 + 运行时依赖 README；文件搜索为 Windows 专属内置扩展，非 Windows 不注册）。体积与哈希以 GitHub Releases 为准，不写在本文件里。
- **用户数据集中一处**：数据目录内存放 `config.json`（设置）、`usage.json`（使用频次，可在设置页重置）、`extensions.d/`、`cache/`、`logs/`（运行日志 + panic 取证）——Windows 为 `%APPDATA%\dd-run`，macOS 为 `~/Library/Application Support/dd-run`，Linux 为 `$XDG_CONFIG_HOME/dd-run`（缺省 `~/.config/dd-run`）。设置页可打开日志目录、导出诊断报告（单 JSON）。

## 目标与非目标

### 目标

1. **跨平台**（进行中；**Windows 为主力，macOS/Linux 为 CI 门禁预览**）：三平台同一套契约与代码，平台差异收敛在适配层。
2. **键盘优先**：核心路径 100% 可纯键盘完成（验收 A11）。
3. **快**：冷启动走磁盘缓存的"命令桩"，扩展进程懒加载（frozen / stub 机制，见设计文档 §6.3）。
4. **可扩展**：第三方扩展是独立进程，崩溃不影响宿主，用文本协议即可接入。
5. **简单可实现**：MVP 只做最小可用集，不预先为假想需求付复杂度。

### 非目标（MVP 阶段明确不做）

- **不做 Windows 专属扩展的跨平台移植**：§7 清单里 9 个 Windows 专属项（注册表、Windows 设置、WinGet 等）无跨平台等价物，不在范围内。
- **不做扩展商店（Gallery）**：可选模块，非 MVP（设计文档 §6.6）。
- **不做 WASM 沙箱 / 进程注册发现**：进阶可选，MVP 用最简路径（ADR-1 / ADR-3）。
- **不做移动端 / Web 端**。
- **不做云端同步、遥测、账号体系**。

## 构建与打包

> **硬原则：宿主是单文件——6 个已启用内置扩展进程内化运行（不再内嵌 exe，也不随包携带 sidecar）。**
> 发版布局 = 单个 `dist/dd-run-<version>.exe`，整体 zip 附着 GitHub Release。解压即用，无安装器。

| 项 | 说明 |
|---|---|
| 入口产物 | `dist/dd-run-<ver>.exe`（Windows，CI 构建；版本随 workspace `Cargo.toml`）+ Releases 上的便携 zip |
| 非 Windows 包（O6） | `dist/dd-run-<ver>-linux-<arch>.tar.gz` / `dist/dd-run-<ver>-macos-<arch>.tar.gz`：单二进制 `dd-run` + `README-dist.txt`（运行时系统库清单 / 数据目录 / 使用说明）。文件搜索为 Windows 专属内置扩展，非 Windows 平台不注册；这些包无签名面。运行需系统字体（中文需 CJK 字体，如 `fonts-noto-cjk`） |
| 打包方式（M9） | 已启用内置扩展进程内化编译：宿主直接驱动 `dd_ext::serve_line`，不再内嵌任何扩展 exe，也不随包携带 sidecar；`dd-gui/build.rs` 内嵌空表，`assets/embed/` 为遗留临时目录，已 gitignore |
| 扩展发现 | 宿主扫描数据目录的 `extensions.d/` 与可执行文件同目录的 `extensions.d/`（第三方扩展按子进程运行）；同 id 时查找优先级为 **内置 > 用户数据目录 > sidecar**（内置扩展不可被磁盘清单覆盖）。历史随包文件搜索 id（`com.ddrun.filesearch`）的残留清单会被静默忽略 |
| 宿主签名 | **未做 Authenticode 签名**（2026-12-13 核对 SignPath Foundation 的 OSS 资助计划：其申请必填「使用度/受信任」证据，本仓尚无，故不申请；见 [code-signing-evaluation §5.7](./docs/archive/code-signing-evaluation-2026-11-22.md)）。首次运行 Windows 会显示 UAC「未知发布者」，被 SmartScreen 拦截时点「更多信息 → 仍要运行」即可；产物哈希 + `SHA256SUMS` + build provenance + 扩展 `.sig` 均不受影响 |
| 入口命名 | `dd-run-<ver>.exe` = 分发宿主（构建产物为 `dd-run.exe`，归集时复制为版本化文件名；crate 名仍 `dd-gui`）；M0 CLI 改名 `dd-run-cli.exe`（保留自检能力、让出产物名） |
| 一键出包 | `bash tools/package.sh`——按平台分支：Windows 使用 `+stable-x86_64-pc-windows-gnu` 工具链（先 build `dd-ext` → build `dd-gui --bin dd-run` → 单文件产物归集到 `dist/`；裸 `cargo` 在 MSVC 下会找不到 `std`）；Linux/macOS 以显式 `--target` 宿主三元组构建（§5.7 去 pin 后与宿主默认一致，保留为显式声明）并打 `tar.gz` |
| 发版自动化 | tag 推送 → `.github/workflows/release.yml`：三平台 job 构建、attest 并上传候选；publish job 校验产物、生成 SHA256SUMS，先以 draft 上传全部资产，待所有平台成功后统一发布 |
| 仓库纯净度 | 源码树不含任何二进制（`/dist/`、`/crates/dd-gui/assets/embed/*.exe` 均 gitignore） |
| 验证口径 | `node tools/test-suite.mjs run quality --platform <platform>` / `run core` / `run cli-integration` **全绿**；注册套件、视图、退出码与产物见 [`docs/testing.md`](./docs/testing.md) |

**为什么不做安装器 / 文件搜索为何已并入内置**：项目 MVP 阶段显式选择"简单可实现"——免安装绿色 zip 满足"零安装仪式"，且不必为注册表 / 安装卸载 / 升级脚本付复杂度（M7 批次 7.3 曾探索 Inno Setup 安装器，后按决策放弃，不留安装器代码）。文件搜索早期按 sidecar 分发（M7 批次 7.4 取舍记档，见 [`docs/implementation.md`](./docs/implementation.md) §5）；M9 的 in-process 内置框架成熟后，2026-12-25 将其并入内置扩展，随宿主单文件分发，Everything 仍为可选后端（缺失时回落本地索引）。

## 文档导航

| 文档 | 内容 | 读者 |
|---|---|---|
| [`cmdpal-platform-agnostic-design.md`](./cmdpal-platform-agnostic-design.md) | **设计参考（上游来源）**：CmdPal 的 UI 模型、扩展契约、宿主模型、内置扩展清单、Rust 参照实现、验收标准 A1–A12 | 想理解"为什么这样设计" |
| [`cmdpal-ui-mockups.html`](./docs/archive/cmdpal-ui-mockups.html) | **交互设计稿**（v4.18）：亮暗双主题组件库——根视图 / 搜索 / 列表与详情页 / 设置卡片 / 上下文菜单 / Dialog / Toast / Loading 骨架，可键盘走查；v4.18 回同步**文件搜索 `Ctrl+F` 直达 / 面板键位总表（§6.5）/ Shell 真实图标 / placeholder 文案**（决策 D39–D41、验收 I 组）。行为型批次 v4.14–v4.17a **未入稿**（无视觉规格变更，见 `docs/archive/implementation-history-2026-12-14.md` §沿革） | 想看界面长什么样 |
| [`docs/implementation.md`](./docs/implementation.md) | **实施方案**：里程碑 M0–M9、ADR 决策记录、A1–A12 验收映射、当前进度与遗留项台账 | 要动手写代码 |
| [`docs/protocol.md`](./docs/protocol.md) | **dd-run Extension Protocol v1.0**：NDJSON 成帧、JSON-RPC 信封、方法、错误码、生命周期状态机、超时与崩溃恢复 | 写宿主或写扩展 |
| [`docs/manifest-schema.md`](./docs/manifest-schema.md) | **扩展清单 schema**：字段表、三平台配置目录、最小可拷贝示例 | 写扩展 |
| [`docs/extensions.md`](./docs/extensions.md) | **写一个扩展**：10 分钟上手、三条铁律、三个 Windows 陷阱、`host/*` 反向请求、自检（`dd-run-cli --conformance`）、调试手册 | 写扩展 —— **从这里开始** |
| [`docs/search-file.md`](./docs/search-file.md) | **文件搜索扩展方案**（v3.24）：双通道传输（IPC 主 + `es.exe` 回落）、无 Everything 时的本地索引回落、`Ctrl+F` 直达、目录导航、Shell 真实图标；E1/E2 已闭环，A-33-08 矩阵已结项为单点实测（Win11 × Everything 1.4 × 非提升），其余环境改由 `es.exe` 回落承接 | 写扩展 |
| [`docs/search.md`](./docs/search.md) | **文件搜索用户指南**（v1.6）：Everything 配置（`es.exe` 为可选回落）、本地索引回落的范围与截断提示、语法速查、故障排查 | 最终用户 |

**阅读顺序建议**：设计文档 §1–§7（理解模型）→ [`docs/implementation.md`](./docs/implementation.md)（知道先做什么）→ [`docs/protocol.md`](./docs/protocol.md) + [`docs/manifest-schema.md`](./docs/manifest-schema.md)（照着实现）。

## 已定设计决策（摘要）

完整记录与理由见 [`docs/implementation.md`](./docs/implementation.md) 的 ADR 部分。

| # | 决策 | 结论 |
|---|---|---|
| ADR-1 | 扩展隔离方式 | **子进程 + NDJSON JSON-RPC**（WASM 沙箱降为进阶可选） |
| ADR-2 | GUI 框架 | **egui**（Slint / iced 为备选） |
| ADR-3 | 扩展发现方式 | **清单文件扫描**（进程注册 / WASM 内嵌降为可选） |
| ADR-4 | 协议成帧 | **NDJSON**（一行一条 JSON、`\n` 结尾；握手预留 `transport` 字段） |

> **注（2026-12-25）**：内置扩展（含 Windows 文件搜索）改为进程内化运行（宿主直接调 `dd_ext::serve_line`），但仍走 NDJSON JSON-RPC 协议；仅第三方扩展保留子进程隔离（ADR-1）。

## 上游引用与许可

- 本项目的设计文档大量**提炼、改写自** [`microsoft/PowerToys`](https://github.com/microsoft/PowerToys) 仓库中 CmdPal 模块的官方文档（README / SDK Spec / UI 解剖 / 设计原则 / Gallery 说明），出处逐条列于设计文档 §11。
- **核验基准**：设计文档与规范中对上游事实的引用，均以 `microsoft/PowerToys` tag **v0.101.2362.0**（2026-09-01 核验）为准；上游仍处 preview，可能演进（见设计文档 §11 与 implementation.md R6）。
- PowerToys 采用 **MIT License**；`dd-run` 自身同样采用 **MIT License**（根 `LICENSE` + 各 crate `license = "MIT"`）。引用边界复核为遗留项 L6（见 [`implementation.md`](./docs/implementation.md) §5 风险表）。
- `dd-run` 不含任何 PowerToys 源码；所有 Rust 代码为独立实现。

## 下一步

- **M0–M4 已全部关闭**：协议冻结 → 最小面板 → 命令执行与状态机 → 缓存懒加载 → 5 内置扩展与健壮性（commit `757f3b4`）。
- **M5 已完成**：ueli 风格 UI 重构，批次 1–4.2 + 六轮真机反馈修复（commit `5cf32b7`）+ 设计稿 C 组占位（Loading 骨架 / Dialog 遮罩 / Toast 意图色）。
- **M6 已完成**（2026-09-08 M6 集中回归 A–F 真机验收全部通过）：设置页（外观 / 常规 / 搜索 / 扩展）、Mica/Acrylic 窗口材质、托盘图标、拖动与缩放、自定义全局热键、开机自启、拼音搜索、多语言、冷启动 CJK 字体后台加载、文件搜索扩展（现为 `Ctrl+F` 直达）（commits `a007656`…`2e5b3da`；设计稿批次 v4.17/v4.17a——设计稿 HTML 文件本身停在 v4.13）。
- **M7 已关闭**（发布工程，2026-09-10）：GitHub Actions CI（windows-gnu 上 build / test / clippy `-D warnings` / fmt 四关绿灯）、`assets/app.ico` 增 256px 档。分发定案：**仅免安装单文件绿色版**（曾探索 Inno Setup 安装器后按决策放弃，不留安装器代码）；文件搜索扩展早期以 sidecar 形态随 `dist/extensions.d/` 携带（2026-12-25 并入内置 in-process，随包 sidecar 退役），宿主会扫描**可执行文件同目录的** `extensions.d/`，绿色 zip **解压即用**。tag → GitHub Release 演练已完成（**v0.1.1** 已于 2026-09-10 发布）。
- **M8 已关闭**（扩展生态验证，2026-09-10）：非 Rust（Python）扩展走通协议全链路（`--conformance` 10 项全 ✓）；扩展开发指南 + 一致性自检随指南发布。
- **M9 已关闭**（内置扩展进程内化，2026-09-11；2026-12-25 文件搜索并入）：内置扩展改为**宿主进程内**调用（不再 spawn / 内嵌扩展 exe）——单文件分发；第三方扩展保留进程隔离。协议 v1.0 零改动。
- **跨平台（O6，CI 门禁已闭环）**：三平台阻塞 CI 门禁（build / test / conformance / roundtrip）全绿运行；全局热键、单实例互斥、信任哈希与签名已跨平台实现；macOS/Linux 发布产物随 Windows zip 同发。托盘、DWM 材质、IME 捕获钩子与 Everything 文件搜索（内置扩展）仍为 Windows 专属（优雅降级）。三平台门禁以 CI 构建与测试通过为准，**未做真机验收**，不承诺非 Windows 桌面交互可用。A2 冷启动 GUI 瓶颈已由异步 CJK 字体修复收口（implementation.md L10，2026-09-05——数据就绪 < 200 ms 达标；仅回归再现时再剖析）。完整进度与遗留项台账见 [`docs/implementation.md`](./docs/implementation.md) §5 / §6.1。
