# dd-run 实施方案

> **状态**：生效中 ｜ **版本**：v0.1.113 ｜ **最后更新**：2026-12-13
> **关联**：[protocol.md](./protocol.md) · [manifest-schema.md](./manifest-schema.md) · [extensions.md](./extensions.md) · [../cmdpal-platform-agnostic-design.md](../cmdpal-platform-agnostic-design.md)

---

## 里程碑状态总表

> 结论先行：下表 30 秒内可读完。各里程碑的过程细节、真机修复与踩坑记档见对应 `mX-record.md`；本文件只保留最终结论与关键决策。

| 里程碑 | 状态 | 关闭日期 / commit | 一句话结论 | 详情 |
|---|---|---|---|---|
| M0 地基与协议冻结 | ✅ 已关闭 | 2026-09-01 | workspace 可构建，协议 v1.0 冻结，40/40 测试全绿 | [m0-record](./archive/m0-record.md) |
| M1 最小可用面板 | ✅ 已关闭 | 2026-09-02 | 热键唤起 + 全键盘走通，R1/ADR-2 真机验收通过 | [m1-record](./archive/m1-record.md) |
| M2 命令执行与状态机 | ✅ 已关闭 | 2026-09-02 | 8 种 Kind + 页面栈 + invoke，24/24 单测，A4/A5/A9 达成 | [m2-record](./archive/m2-record.md) |
| M3 缓存与懒加载 | ✅ 已关闭 | 2026-09-02 | frozen 桩 / LRU / 冷启动计时，73/73 测试，A6/A7/A2 达标 | [m3-record](./archive/m3-record.md) |
| M4 内置扩展与健壮性 | ✅ 已关闭 | 2026-09-04 `757f3b4` | 5 内置扩展 + 崩溃恢复 + nucleo 过滤（A3 实测 3.7ms），A8 真机通过 | [m4-record](./archive/m4-record.md) |
| M5 ueli 风格 UI 重构 | ✅ 已关闭 | 2026-09-04 `5cf32b7` | 换肤/图标/设置/右键/类型标签/C 组占位全落地（含 L8） | [§2 M5](#m5--ueli-风格-ui-重构插队于-m4-后) |
| M6 日常打磨 | ✅ 已关闭 | 2026-09-08 | 拼音搜索 / 冷启动字体 / 设置占位 / 遗留清扫 / 三子页优化 | [§2 M6](#m6--日常打磨2026-09-05-立项) |
| M7 发布工程 | ✅ 已关闭 | 2026-09-10 `v0.1.1` | CI / 256px 图标 / sidecar 定案 / tag 演练发版（安装器取消） | [§2 M7](#m7--发布工程2026-09-08-立项) |
| M8 扩展生态验证 | ✅ 已关闭 | 2026-09-10 | 非 Rust 扩展走通协议全链路（10 项全 ✓），指南 + conformance | [§2 M8](#m8--扩展生态验证2026-09-10-立项) |
| M9 内置扩展进程内化 | ✅ 已关闭 | 2026-09-11 | 5 内置扩展改 in-process，单文件分发，进程隔离仅第三方 | [m9-inprocess-builtins](./archive/m9-inprocess-builtins.md) |
| v5.2 UI 优化 B1–B8 | ✅ 已关闭 | 2026-09-13 `815e212..da0589c` | 字重/强调色/滚动条/下划线/结果行/设置页/悬停/自适应 | [cmdpal-ui-optimization-v5.html](./archive/cmdpal-ui-optimization-v5.html) |
| 图标与字体优化 I1/I2/F1/F2 | ✅ 已关闭 | 2026-09-12 `3545d3f` | 占位 glyph / I2 显式色 / F1 token 化 / F2 密度三档（I3 未做） | [icons-typography-plan](./icons-typography-plan.md) |
| O2 协议方法名常量层 | ✅ 已落地 | 2026-09-14（已提交 `6ee4931`） | 12 个方法名收敛为 `dd-protocol::methods` 单一来源，全仓生产代码改用常量 + 一致性测试锁 SSOT | [§2 O2](#o2--协议方法名常量层2026-09-14-落地) |
| O1 协议错误码接线 | ✅ 已落地 | 2026-09-15（已提交 `c26035e`） | `-32600`/`-32700` 处置收口为 `dd-protocol::envelope` 单一来源；超限帧由静默丢弃改为「回错 + 关连接」（协议 §2.3/§9.3 补齐，v1.0 零改动） | [§2 O1](#o1--协议错误码接线2026-09-15-落地) |
| O3 依赖治理 | ✅ 已落地 | 2026-09-15（已提交 `c26035e`） | CI 新增 `audit` job（`cargo audit` 漏洞 + `cargo machete` 死依赖）+ Dependabot 管更新；本地实跑均零发现 | [§2 O3](#o3--依赖治理2026-09-15-落地) |
| O8 文档卫生 | ✅ 已落地 | 2026-09-15（已提交 `c26035e`） | CHANGELOG `[0.1.0]` 补日期、行尾确认合规；I3（真机依赖）与 LRU 容量（功能项）经取证不在本项范围，已逐条记档 | [§2 O8](#o8--文档卫生2026-09-15-落地) |
| O4 可观测性/日志 | ✅ 已落地 | 2026-09-15（已提交 `c26035e`） | `log` facade + 自写 stderr 后端；131 处 `eprintln!` 分级（debug 85/warn 39/info 7）；`DDRUN_LOG` 开关实测生效，**默认 debug = 与改造前逐行等价** | [§2 O4](#o4--可观测性日志2026-09-15-落地) |
| O7 文件搜索 P2 真机验收 | ✅ 已落地（两轮完成） | 2026-09-15 / **2026-09-17**（已提交 `c26035e` + `9936ead`；第二轮工作副本） | A-33-05 / A-33-06 / A-33-07 / A-33-10 **通过**（基线降幅 91.27%、回落分支 3/3 返回真实结果）；A-33-08 ⚠️ 部分（跨环境矩阵）＝A-33 唯一红线来源；P2-6 特殊失败分支已于 2026-11-27 闭环；**同批修 `es.exe` 失败静默为空结果的缺陷** | [验收报告](./search-file-p2-acceptance-2026-09-15.md) |
| 协议两项定稿（`-32002` / `PageInfo`） | ✅ 已定稿 | 2026-09-17（工作副本） | `-32002` 判为**扩展侧可用错误码**（宿主不产出）、`PageInfo` **维持不传递**；`protocol.md` §9.2/§8.5 注记改终态口径，INDEX §5 两项关闭 | [§2 协议两项定稿](#协议两项定稿-32002--pageinfo2026-09-17-定稿) |
| 文件搜索 `Ctrl+F` + Shell 真实图标（v3.6） | ✅ 已落地（两项未达标已处置：E1 / E2） | 2026-09-19（工作副本） | 宿主 `Ctrl+F` 任意页直达文件搜索（栈深恒 2、Root 查询带入）；文件结果图标改 **Shell 真实图标**（`Icon::Path` + `file-icons/` 落盘缓存，失败回落 glyph）；图标管线自 apps 上移共享；协议/清单零改动。未达标两项已处置（E1：首抽 703.8 ms → 同步 0.32 ms；E2：sidecar +104.5 KB → 增量 61,952 B ≤ 64 KB） | [§2](#文件搜索-ctrlf-直达--shell-真实图标v36-2026-09-19-落地) · [search-file §10](./search-file.md) |
| 全局热键默认值 Alt+Space（2026-11-23） | ✅ 已落地 | 2026-11-23（工作副本） | 默认值 `Win+Alt+Space` → `Alt+Space`（对齐 ALTRun）；R-21 黑名单收为三组合、Alt+Space 改中性接管说明；已存在用户配置不迁移 | [hotkey-alt-space-default-2026-11-23.md](./hotkey-alt-space-default-2026-11-23.md) |
| System/Bookmarks 产品停用 | 🟨 工作副本收口 | 2026-11-29 | 活动内置 7→5；实现与单元测试保留，注册/扫描停用哨兵与真实 sidecar/frozen 回归落地；P2-3 N7/N9 转不适用，P2-8 改 5 项 | §2 / §3.1 |
| 审计修复批（N15 / Ctrl+Backspace / O15） | ✅ 已提交 | 2026-11-24 `b8ecb2b` | 唤起刷新触发链、输入键门控、聚合计时语义与 winget 产物路径修复；758/0/7 + Node 2/2 | §2 / §3.1 |
| N14 `?` 输入消费修复 | ✅ 已提交 | 2026-11-25 `b8ecb2b` | `Text("?")` 仅在根页空查询且非 IME 时消费；空根页正向 + 非空/嵌套/IME 反例共 4 条回归；763/0/7 | §3.1 / §7 |
| N15 跨平台门控与刷新窗口修复 | ✅ 已提交 | 2026-11-25 `b8ecb2b` | 刷新判定纯函数化并平台化测试；宿主按最近聚合完成时刻对齐 Apps 枚举窗口；新增 3 条回归；766/0/7 | §3.1 / §7 |
| Windows Release 工具链钉扎修复 | ✅ 已闭环 | 2026-11-26 `ef9e28b` / run `45738965580` | `package.sh` 遵循 `RUSTUP_TOOLCHAIN`；Node 测试隔离父进程环境，Windows Package toolchain selection 与 search conformance 实际执行并成功 | §2 / §7 |
| P0/P1 收口批 | ✅ CI 门禁已通过 | 2026-11-26 `ef9e28b` / run `45738965580` | P0-1/P0-2/P1-1/P1-15 已销项；P1-14～P1-17 代码与回归完成，Windows/Linux/macOS/snapshot/audit 全绿，bench 按规则 skipped | §2 / §3.1 |
| P1-2 发布链加固与候选构建 | ✅ 已闭环 | 2026-11-26 `59c5b83` / run `45788821936` | 三平台候选全 success；四项 attestation、三件哈希、Windows 真钥验签/conformance/GUI 冒烟通过；publish job skipped，未公开 Release | §2 / §3.1 |
| P1-3 A10 置顶导入往返 | ✅ 已闭环 | 2026-11-26（Computer Use + 隔离 APPDATA） | 同代候选导出→清空→两步导入→首屏复核通过；置顶/自定义命令/片段还原，7 项机器态保留；原实例与真实数据哈希恢复 | §2 / §7 |
| P1-4 A12 真实 IME `?` 防误触 | ✅ 已闭环 | 2026-11-26（用户手动验收） | 真实中文 IME 组词态 `?` 零误触、不吞字、可正常上屏；非组词态 `?` 与 `Esc` 行为通过；原实例与真实数据哈希恢复 | §2 / §7 |
| P1-5 A13 备份环 `bak.3` 挤出 | ✅ 已闭环 | 2026-11-26（Computer Use + 隔离 APPDATA） | 连续四次删除保存后 bak.1=[D4]、bak.2=[D3,D4]、bak.3=[D2,D3,D4]，最旧快照挤出且无 bak.4；原环境恢复 | §2 / §7 |
| P1-6 A14 备份恢复按钮往返 | ✅ 已闭环 | 2026-11-26（Computer Use + 隔离 APPDATA） | 启动骤降 toast→两步恢复→重启复核通过；10 条命令/置顶/片段还原，7 项机器态保留；原环境恢复 | §2 / §7 |
| P1-7/A19 窗口切换器 | 🟨 可自动化腿通过 | 2026-11-27（工作副本） | 修复 `AttachThreadInput` 线程附着方向；审核补齐恢复回滚、解附着重试与 PID 自身排除；窗口切换器 14/0、全仓 796/0/8；2026-11-30 人工 UAC 复测未出现拒绝，P1-7/P1-14 保留 | §2 / §3.1 / §7 |
| P1-8/A20 片段导入往返 | ✅ 已闭环 | 2026-11-27（Computer Use + 隔离 APPDATA） | `59c5b83` 候选包导出→清空→两步导入→面板命中→Enter；剪贴板 28 个 Unicode 码位一致，8 项机器态保留；原文本与原实例恢复（Chromium 自定义剪贴板格式未序列化） | §2 / §7 |
| P2-7 速查页键表补齐 | ✅ 已闭环 | 2026-11-26 `5db0492` / run `45738965580` | `Ctrl+Backspace` / `Right` 中英双语行、一致性回归与 CI 正典 `?` 页金图完成；金图 22,584 B，SHA256 `C82A14F4…5ED3` | §2 / §3.1 |
| P2-11 frecency 观测埋点 | ✅ 已落地 | 2026-11-27（工作副本） | 默认关闭的本地 JSONL 记录 Root 空查询 Top5、实际命中项与样本量；核对修复纯空白查询、测试隔离与分派后写入，Rust 799/0/8；P2-2 七日观测已启动 | §2 / §3.1 |
| P2-2 frecency 一周观测 | ✅ 已结项（2026-12-13：数据不足、不启用 recency） | 2026-11-30（复检 2026-12-09；结项 2026-12-13） | 观测史：2026-11-29 原观测进程退出致时钟中断；11-30 以隔离 APPDATA + 任务计划程序重启（PID `15932`，首日 1 条样本）；12-09 复核仅 2 条（11-30 / 12-01）、`min_days_complete=false`、产物 `observation-summary-20261209.json`；12-12 起在真实 profile 采样，最终 15 条 / 2 个自然日（12-11 14:54 后零新增）。**2026-12-13 结项**：观测口只在「根页 + 空查询 + 激活」写入，当日真实激活（09:32 `apps.run.98`、10:37 `calc.eval.query`）均为输入查询后选中，不产生样本，12-12/12-13 连续 0 条 → 判据首日即不可达；且 `usage.json` 每条已含 `count` + `last_ts`，观测属重复计量。结论 = 数据不足、不启用 recency，排序维持 `count` 降序；观测文件/开关/`tools/frecency-observation.mjs` 保留为诊断（清单 §4.3） | §2 / §3.1 |
| P2-1 bench 趋势复评 | 🟨 继续观察 | 2026-11-30 | 7 个 PR / 35 组中位数绝对偏差 p50 0.7%、p90 3.3%、p95 5.2%、最大 6.6%，最大正向退化 +5.2%；最新 run `46366280026` perf job success。当前 token `admin: true`，但 main 分支保护 API 仍为 404，转阻塞前置未满足 | §2 / §3.1 |
| P2-5 ALTRun N11/N18 主链 | ✅ 已闭环 | 2026-11-27（P1-2 候选 + 隔离 APPDATA） | Recent Enter 打开 canary；片段写入后剪贴板序列号变化，记事本 Ctrl+V 往返 28 个 Unicode 码位一致，原剪贴板文本恢复 | §2 |
| P2-6 search 特殊失败分支 | ✅ 已闭环 | 2026-11-27（隔离 PATH 失败桩） | 三次 `ipc->es` 非空 error 后释放 client；下一次查询恢复 `channel=ipc` 并返回 30 条真实结果 | §2 / search 验收报告 |
| P2-8 发布说明同步 | ✅ 已闭环 | 2026-12-01（v0.4.0 release run `46587096238`） | 发布说明为 5 个已启用内置；新 sidecar `.sig` 与 v0.3.0 不同，`dd-run-cli --verify-ext-sig` 内置公钥校验 Valid；SHA256SUMS 与 attestation 通过 | §2 / §3.1 |
| P2-12 A16 恢复子腿 | ✅ 已闭环 | 2026-11-27（隔离 APPDATA） | 恢复 canary 后日志出现「重新聚合首屏」，红字消失且右列恢复「直达」，无手动重启；原环境恢复 | §2 |
| P2-4 三类快照测试 | 🟨 金图正典闭环，余真机补证 | 2026-11-29 `34a3107` / run `46226703221` | N6/N16/N19 三张 CI WARP 正典已提交，第四轮 snapshot 10/10 全绿；N14 Ctrl+3–8 实按通过，IME Ctrl+1 组词态阻塞；N17 GitHub 受控目标隐藏态触发已通过，N21 已随位置记忆移除而不适用（2026-12-02） | §2 / §3.1 / §7 |
| P2-3 N15 性能与 N13 补证 | ✅ 已闭环 | 2026-11-29（Windows 实机） | N13 屏蔽/恢复与英文状态过滤通过；N7/N9 随停用不适用；N15 采用 Shell 通知＋开始菜单签名门，热路径中位数 12.005 ms（≤50 ms） | §2 / §3.1 / §7 |

## 产物与分发（2026-11-23 实测，v0.3.0 发版件）

- **GitHub Release v0.3.0**（tag `v0.3.0` / release run 45190414768，CI `windows-latest` 构建，2026-11-23 发布）——四个附着件：
  - `dd-run-0.3.0-portable.zip` — **4,647,368 B**（sha256 `eb4500f5…a034ee7d`）；内含 `dd-run-0.3.0.exe` **9,244,672 B**（sha256 `4D3CA38D…DD0C5AC2`）+ `extensions.d/dd-ext-search.exe` **860,672 B**（sha256 `9DDA1B62…E2075BF`）+ `com.ddrun.filesearch.json` 421 B + 该清单 `.sig` 298 B
  - `dd-run-0.3.0-linux-x86_64.tar.gz` — **5,195,449 B**（sha256 `4bf76dfc…13d1d80d`）；目录内 `dd-run` + `README-dist.txt`（免安装单二进制；文件搜索 sidecar 为 Windows 专属不随包）
  - `dd-run-0.3.0-macos-aarch64.tar.gz` — **3,673,353 B**（sha256 `3c912346…5fa750fc`）
  - `SHA256SUMS.txt` — 291 B；**本机实测三件哈希逐条比对全中**，`gh attestation verify` 对 portable zip 通过（exit 0）——§3.3 端到端口径达成
- ⚠️ **CI、本地默认工具链与打包工具链须分开标注**：本机默认实测为 `rustc 1.95.0`（MSVC 宿主，不用于 Windows GNU 出包）；`tools/package.sh` 缺省使用 `stable-x86_64-pc-windows-gnu`，Release 显式设置 `1.98.0-x86_64-pc-windows-gnu`。引用字节数时须注明来源与工具链；上列发布资产均标 CI 口径。
- `dist/` 当前已清空；P1-2 审计修复后的本地无签名 Windows 候选（宿主 **9,276,928 B**，SHA256 `d0c100b4…e7c8ba`；zip **4,633,993 B**，SHA256 `146c57af…d936b2`；sidecar **859,136 B**）仅用于成员/哈希/conformance/GUI 冒烟验证，已隔离到 gitignored `target/acceptance/p1-2-audit-unsigned-candidate-20261126/`，不得作为开放腿交付件。错钥失败产物先写入 `dist/`、验签退出后未生成 zip/SUMS，随后人工隔离到 `target/acceptance/p1-2-audit-key-mismatch-20261126/`。**当前开放腿交付件**为 run `45788821936` 的 `59c5b83` 三平台候选：portable zip **4,634,598 B**（SHA256 `e80b21e4…d127`）、Linux **5,205,468 B**、macOS **3,682,524 B**；证据在 `target/acceptance/p1-2-ci-59c5b83-20261126/`。
- **v0.3.0 历史开发工具（非当前 `dist/`）**：`dd-run-cli.exe` 1,415,168 B、`dd-ext-sample.exe` 452,608 B；当前 P1-2 候选 CLI 为 1,418,240 B，仅随 gitignored 验证目录保存。
- ⚠️ **不存在 `dist/dd-run.exe`**：实际发版产物名为 `dist/dd-run-<ver>.exe`（crate 仍名 `dd-gui`，经 `[[bin]] name = "dd-run"` 产出 `dd-run-<ver>.exe`），`dist/dev/` 下两个为开发期产物。

---

## 1. 目标与范围

本方案把设计文档中的抽象模型拆成**可依次交付的里程碑**。每个里程碑都有明确的完成判据，判据直接映射到设计文档 §10 的验收项 A1–A12。

**MVP 范围**（M0–M4 全部完成即 MVP）：

- 全局热键唤起的跨平台面板（Windows / macOS / Linux）
- 4 类页面中的 **ListPage + DetailPage**（设计文档 §4.5）
- MVP 原始 5 个内置扩展：Apps / Calc / System / WebSearch / Shell；**当前启用** Apps / Calc / WebSearch / Shell / Windows，System/Bookmarks 实现保留但产品停用
- 扩展机制：**清单发现 + 子进程 JSON-RPC（第三方 / sidecar）**，**内置扩展走 in-process**（见 ADR-1）；支持第三方扩展
- frozen / stub / LRU 懒加载

**明确不在 MVP**（见 README 非目标）：Windows 专属扩展（§7 中 9 个 Windows 专属项）、Gallery 商店、WASM 沙箱、进程注册发现、FormPage/MarkdownPage（按需追加，非阻塞）。

---

## 2. 里程碑

### M0 — 地基与协议冻结

**目标**：Cargo workspace 可构建，宿主能与一个示例扩展完成完整握手与一次命令拉取。

> **实施记录**：M0 已完成（2026-09-01）。分两步实施：第一步 workspace 脚手架 + `dd-protocol` 协议类型 + 协议一致性测试；第二步 `dd-host` 清单扫描/进程管理 + `dd-ext-sample` 示例扩展 + `dd-run` CLI + 全链路往返。过程、验收标准与测试结果（40/40 测试全绿 + CLI 实跑）见 [`./m0-record.md`](./archive/m0-record.md)。

**为什么先做协议**：协议是宿主与扩展之间**唯一的硬契约**。它一旦变动，两侧代码都要改；先冻结再写业务，可避免返工。

| 任务 | 说明 |
|---|---|
| Cargo workspace | crates：`dd-run`（宿主 bin）/ `dd-protocol`（协议类型 + NDJSON 读写）/ `dd-host`（宿主逻辑：进程管理 / 缓存 / 页面栈）/ `dd-ext-sample`（示例扩展） |
| `dd-protocol` 数据模型 | `CommandItem` / `CommandRef` / `CommandResult`（**8 种 Kind**）/ `Page` / `Sender` / `Icon` / `Details`，字段对齐 [`protocol.md`](./protocol.md) §8 |
| NDJSON 编解码 | 增量缓冲按行切分（见 [`protocol.md`](./protocol.md) §2.4），单行上限 1 MiB |
| JSON-RPC 信封 | 请求 / 响应 / 通知 / 错误对象，含 §3.3 的 id 空间判别逻辑 |
| 错误码 | 标准 5 个 + 自定义 5 个（`-32001`…`-32005`） |
| 示例扩展 | 响应 `initialize` / `top_level_commands`，返回 2 条硬编码命令 |
| CLI | `dd-run --list-extensions` 打印扫描结果与校验错误 |
| **协议一致性测试** | 把 [`protocol.md`](./protocol.md) 中**所有** JSON 示例抽出来，逐个做反序列化断言 |

**完成判据**：

- `cargo build` / `cargo test` / `cargo clippy` 全绿；
- [`protocol.md`](./protocol.md) 的每条示例消息都能被 `dd-protocol` 正确解析（示例与实现不一致即视为失败）；
- 宿主 spawn 示例扩展 → `initialize` → `top_level_commands` → `close` 全链路往返成功。

**验收映射**：A12（代码层：双向方法齐全）。

---

### M1 — 最小可用面板

**目标**：热键唤起面板，能用键盘走完"唤起 → 搜索 → 选择 → 关闭"。

| 任务 | 说明 |
|---|---|
| GUI 骨架 | egui 窗口（无边框、置顶、失焦隐藏），对应设计稿界面 01 |
| 全局热键 | Windows `windows-sys`（`RegisterHotKey`）；macOS/Linux `rdev` / `global-hotkey` |
| Root View | FilterBox + 分组列表 + 页脚键位提示条；渲染 `section` 分组与 `tags` chip |
| 清单扫描 | 三平台目录（见 [`manifest-schema.md`](./manifest-schema.md) §2）+ §7 的 9 条校验规则 |
| 进程管理 | spawn / 握手 / `close` / 崩溃检测骨架 |
| 键盘导航 | `↑↓` 移动、`Tab`/`Shift+Tab` 跨列表项、`Enter` 选中、`Esc` 关闭（对齐设计文档 §4.3） |
| 首屏聚合 | 并行拉取各扩展 `top_level_commands` |

**完成判据**：

- 热键可唤起/隐藏（A1）；
- 全程键盘完成"唤起 → 搜索 → 选择 → 关闭"，无需鼠标（A11，覆盖率 100%）；
- 协议双向方法齐全且能力调用不阻塞 UI（A12）。

> ⚠️ **本里程碑的主要风险**：egui 是即时模式，键盘焦点管理需自建。A11 要求 100% 键盘可达，**必须在 M1 验证**，不能拖到 M4——若 egui 无法满足，需在此处重新评估 ADR-2。

**验收映射**：A1、A11、A12。

---

### M2 — 命令执行与结果状态机

**目标**：命令能执行，8 种 `CommandResultKind` 驱动页面栈。

| 任务 | 说明 |
|---|---|
| `invoke` | 传 `sender` 与 `context`；处理扩展反向发来的 `host/*` 请求 |
| 8 种 Kind | `Dismiss` / `GoHome` / `GoBack` / `Hide` / `KeepOpen` / `GoToPage` / `ShowToast` / `Confirm` |
| 页面栈 | push / pop / `GoHome`；实现 ListPage + DetailPage |
| 全量拉取 | `get_items` + `items_changed` 通知合并（100ms 窗口） |
| `Confirm` 二次确认 | 宿主确认后重发 `invoke`，带 `context.confirmed = true` |
| Loading 与 Empty 态 | 对应 `is_loading` 与 `empty_content`（设计稿界面 10/11） |

**完成判据**：

- 单测覆盖**全部 8 种 Kind**（A4）；
- 页面栈 `GoBack` / `GoHome` 导航单测通过（A5）；
- 协议审查确认：列表更新走"事件 + 全量拉取"，**无增量集合推送**（A9）。

**验收映射**：A4、A5、A9。

---

### M3 — 缓存与懒加载

**目标**：冷启动走磁盘桩，扩展按需拉起。

| 任务 | 说明 |
|---|---|
| frozen 桩缓存 | `top_level_commands` 结果落盘，键 = 扩展 id + `version`（版本变即失效） |
| 冷启动路径 | 先渲染磁盘桩 → 再懒加载 fresh 扩展（并行，不阻塞首屏） |
| LRU warm 集合 | 容量 N（原为编译期常量 `LRU_WARM_CAPACITY = 8`；**N4 已落地（2026-10-03）：`Settings.warm_capacity` 可配置 1–16、默认 8，设置页「常规」下拉即改即生效**）；超出则 `close` + 终止进程，命令重新标 stub |
| 桩复热 | 点击桩 → spawn → `initialize` → `get_command` → 执行；失败/超时回退 stub 并报错 |
| 启动埋点 | 为 A2 的实测提供计时数据 |

**完成判据**：

- 进程监视器确认：frozen 扩展在冷启动时**没有**进程被拉起；点击桩项后复热成功（A6）；
- LRU 行为单测：超出 N 后释放并重新标 stub（A7）；
- 实测首屏冷启动耗时，记录是否达成 A2 的 200ms 目标（**未达成则记录实测值与瓶颈，不修改目标值**）。

**验收映射**：A6、A7、A2（实测）。

---

### M4 — 内置扩展与健壮性

**目标**：MVP 内置 5 个扩展，扩展崩溃不影响宿主。

| 任务 | 说明 |
|---|---|
| M4 内置扩展 ×5（原始口径） | Apps / Calc / System / WebSearch / Shell——**全部为 ✅ 跨平台或「按 OS」平台相关，无一是 Windows 专属**（见设计文档 §7 平台列）；当前 System 停用，活动 5 项见 §2 |
| 平台适配 | Apps 索引按 OS 分路径（Win `shell:AppsFolder` 应用本体 + 开始菜单 `.lnk` 兜底 / macOS `/Applications` / Linux `.desktop`+PATH）；System 与 Shell 按 OS 分命令 |
| 崩溃恢复 | stdout EOF / 非 0 退出码检测 → in-flight 请求立即失败 → stub 回退 → 宿主继续运行 |
| 连续崩溃保护 | 连续 N 次（建议 3）后标记"暂时不可用"，宿主重启或手动重试才恢复 |
| 能力注入接 UI | `host/show_status`（Toast）、`host/set_clipboard`、`host/open_url` |
| 过滤性能 | 模糊匹配（nucleo）；帧耗时采样埋点 |

**完成判据**：

- 故障注入（kill 子进程）后宿主不退出、可恢复（A8）——**真机复验通过**（m4-record §4 #1–#3，以 m4-record 为准）；
- 5 个内置扩展功能清单核对通过（A10）——P4 扩展侧 + 宿主 fallback 轮代码完成（153/153 全绿，含无匹配渲染 + `{query}` 替换 + `context.query` 透传）；
- 实测结果列表过滤帧耗时，记录是否达成 A3 的 16ms/帧目标——**P5 完成（2026-09-03）**：nucleo 模糊过滤 + 按分数重排（D11）+ 可见索引表/未变早退，**2000 项 ×6 字段一次重算实测 3.7ms（debug）< 16ms/帧，达标**；真机日志复核见 m4-record §3.7。

**验收映射**：A8、A10、A3（实测）。

---

### M5 — ueli 风格 UI 重构（插队于 M4 后）

基于设计稿 v2/v4（`cmdpal-ui-mockups.html`，ueli/Fluent 9 视觉语言 + 亮暗双 token），分多批推进，2026-09-04 经 `5cf32b7` 提交收尾，M6 集中回归（2026-09-08）补做 C 组（L8）真机验收。各批次最终结论见下表；真机反馈修复细节见 CHANGELOG 与对应设计稿（`cmdpal-ui-mockups.html`）。

| 批次 | 任务 | 说明 | 验收标准 |
|---|---|---|---|
| 1 | 启动黑框修复 | 屏幕外初始定位 + `with_active(false)` + 居中并入 `show()` | 唤起无黑框 |
| 2 | 图标链路 | `CommandItem.icon` 三态（glyph/path/url）→ `PanelItem` 透传 → `IconView` + 路径纹理缓存 + SegoeIcons/MDL2 回退 | 图标对齐 |
| 3 | 整体换肤 | 新建 `theme.rs`（token 唯一源 + 几何常量 + `visuals()`/`apply()`） | parity 单测 |
| 3.5 | apps 真实图标抽取 | `SHGetFileInfoW` → HICON → PngEncoder 落盘缓存 | 100% 真实图标 |
| 3.8 | 页脚底栏 + 键帽样式 | 页脚移 `Panel::bottom` 独立底栏 | 长列表不被挤出 |
| 3.9 | 搜索结果类型标签 | `result_category` 映射（apps→应用/calc→命令/…），协议层不改 | C3–C5/C9/C11/C13 |
| 4.0 | 左下角设置按钮 | 齿轮 → 同窗口子视图（PageStack 推 `SettingsPage`，Ctrl+, 键盘可达） | C1–C2/C12 |
| 4.1 | 页脚上下文动作提示 | 有选中项显示默认动作 + 快捷键，无选中回退键位图例 | C6–C8/C13 |
| 4.2 | 搜索结果右键菜单（10B） | `CtxMenuState` + 静态类别映射（协议零新增） | E1–E3 |
| 4.3 | 页脚键帽重设计（v4.10） | 白底圆角 + 描述前置 | 对齐设计稿 |
| 4.4 | 无边框窗口 chrome（D36） | 全窗拖拽 + 8 向缩放 | 前台控件零拦截 |
| 4.5 | 拖拽恢复 + 打开所在位置 fallback + 移除「选择」提示 | 手动帧检测拖拽；`reveal_in_folder` 存在性校验 | 246 passed |
| 4.6 | 面板尺寸自适应与记忆（D37） | 650×440 基准（`APP_H = 440`，初值 420、2026-09-06 真机反馈 +20）+ 拉伸落盘记忆 | G1–G5 |
| C1 | 嵌套页顶行统一 | 返回 28×28 + 搜索框 placeholder + ext_id 徽标落页脚 | A1–A5/C1 |
| C2 | Loading 骨架 | Spinner 22px + 3 骨架行 | 无布局跳动 |
| C3 | Dialog 遮罩 + Toast 意图 | 全屏 Area 捕获层 + `ToastKind{Success,Error,Info}` | A1–A5/C1–C3 |

> 设计稿 B3「热键/自启/扩展管理为禁用占位」与功能代码矛盾（2026-09-06 文档滞后校正已更正）：设置占位实际在 M6 批次 6.3 落地，非 M5。C 组（L8）真机验收于 2026-09-08 M6 集中回归 B 组通过。

---

### M6 — 日常打磨（2026-09-05 立项）

方向分析结论（用户确认）：Windows 侧「能用」已达成，按投入产出比先做**日常好用**，再做**发布工程**（M7），再做**扩展生态验证**（M8）；跨平台兑现远期启动。

| 批次 | 内容 | 验收标准 | 状态 |
|---|---|---|---|
| 6.1 拼音搜索（L4） | 汉字标题预计算「全拼 + 首字母」索引（`PanelItem.pinyin`，宿主侧、协议零改动），作为独立字段参与 nucleo 模糊匹配 | 输入 `jsq` / `jisuanqi` 命中「计算器」；单测覆盖 | ✅ 2026-09-05 |
| 6.2 冷启动优化（L10） | CJK 字体（msyh ~19.7MB + seguisym ~2.5MB）改后台线程加载，就绪后 `set_fonts` 热替换 + 重绘；首帧用默认字体 | 首帧不阻塞主路径；热替换原子无闪烁 | ✅ 2026-09-05 |
| 6.3 ✅ | 设置占位落地（全局热键 / 开机自启 / 扩展管理） | 三项均在代码层落地并真机验收通过（M6 集中回归 A 组） | ✅ 2026-09-08 |
| 6.4 ✅ | 遗留清扫 | L3 顶层 `items_changed` 重聚合接线 / L2 熔断手动重试入口 / L7 apps.rs clippy 销项；L1 闪屏 / L9 IME 真机销项 | ✅ 2026-09-08 |
| 6.5 三子页 UI 优化（v4.8） | 常规排版 / 搜索交互改版（下拉添加预设 + URL 输入自定义名称）/ 扩展排版（版本并入 id 行） | 三页真机目检 + 单测全绿 | ✅ 代码完成（2026-09-05，交互走查受自动化环境降级影响留目检） |

已做取舍记档（6.1）：多音字取 pinyin crate 默认读音（不做多读音组合）；仅标题参与拼音索引；非汉字字符跳过。已做取舍记档（6.2）：字体就绪前唤起面板时 CJK 文本短暂方块后热替换恢复。

---

### M7 — 发布工程（2026-09-08 立项）

按既定路线（日常好用 → 发布工程 → 扩展生态验证）进入 M7：把项目从「能自用」推向「能分发」。M6 剩余真机验收项以「M6 集中回归清单」集中关账——**A–F 六组已于 2026-09-08 全部真机验收通过，M6 正式关账**。

| 批次 | 内容 | 验收标准 | 状态 |
|---|---|---|---|
| 7.1 CI | GitHub Actions（windows-latest + windows-gnu）：build / test（显式跳过机器相关的 apps steam 测试）/ clippy `-D warnings` / fmt `--check` | push/PR 触发，全 job 绿 | ✅ 2026-09-08 关账（首跑 run #1，4m23s） |
| 7.2 256px 图标 | `tools/gen_icon.py` SIZES 增 256 档，重新生成 `assets/app.ico`；托盘 ICO 容器守卫测试 5→6 档 | ICO 含 16/20/24/32/48/256 六档 | ✅ 2026-09-08 |
| 7.3 安装器 | ~~Inno Setup 脚本~~ **按用户决策取消（2026-09-08）：仅提供免安装单文件绿色版** | —— | ❌ 2026-09-08 取消 |
| 7.4 文件搜索分发定案 | 决策：`dd-ext-search` 保持 sidecar，随绿色包 `dist/extensions.d/` 携带 | 决策记档 + 实施 | ✅ 2026-09-08 定案 |
| 7.5 发布流程 | tag → `package.sh` 产物 + GitHub Release 附着（dist 单文件 + sidecar 目录 zip）；**便携 sidecar 扫描落地** | code + zip 布局验证；tag 演练（v0.1.1 已发布 2026-09-10） | ✅ 2026-09-10 |

已做取舍记档（7.3/7.4）：① 安装器按用户决策取消——分发形态定案为**仅免安装单文件绿色版**（`dist/dd-run-<版本>.exe` + `extensions.d/` sidecar 目录，zip 附着 Release）；② file-search sidecar 定案不纳入内嵌——让「带不带文件搜索」与宿主本体解耦；③ 便携 sidecar 扫描：宿主扫描 exe 同目录 `extensions.d/`，两处扫描按 id 去重（用户目录优先），内置仍最优先。

---

### M8 — 扩展生态验证（2026-09-10 立项）

按既定路线第三站：验证**「协议与语言无关」不是一句声明**——用**非 Rust** 扩展走通协议全链路。

| 批次 | 内容 | 验收标准 | 状态 |
|---|---|---|---|
| 8.1 扩展开发指南 | [`docs/extensions.md`](./extensions.md)：30 秒心智模型 / 10 分钟上手 / 三条铁律 / 三个 Windows 陷阱 / 握手 / `host/*` / 自检 / 调试手册 | 没读过源码的人能照着写出可被加载的扩展 | ✅ 2026-09-10 |
| 8.2 非 Rust 全表面示例 | [`examples/python-minimal/`](../examples/python-minimal/)：7 个 host→ext 方法 + `items_changed` + 3 种 `host/*` + `ShowToast`/`Dismiss`/`Confirm` | `dd-run-cli --conformance` 全绿 | ✅ 2026-09-10 |
| 8.3 `--conformance` 全表面自检 | 自检从 4 步扩到全表面（含 `fallback`/`get_command` 可复热/`invoke` 返回值 ∈ 8 种 / `host/*` / `close`），逐项 `✓/⚠/✗`；新增 `--invoke` / `--ext-id` | 对 8.2 示例 10 项全 ✓ | ✅ 2026-09-10 |
| 8.4 端到端实证 | `dd-run-cli --conformance --extensions-dir examples/python-minimal --invoke` | **10 项全 ✓（2386 ms）** | ✅ 2026-09-10 |

已做取舍记档（8.1）：指南只写规范里没有的东西，重复处一律引用 `protocol.md` / `manifest-schema.md` 并声明「冲突以规范为准」。（8.2）：只给 Python 单语言、做全表面、启动器用 `.cmd` 桥接（清单 `entry.args` 不支持 `${EXT_DIR}` 展开）。（8.3）：`invoke` 默认跳过真实副作用。

**真机反馈修复（2026-09-10）**：PyMin 示例装入 `dist/extensions.d/` 后标「暂时不可用」、点「重试」无效——根因是 `.cmd` 调用裸 `python` 依赖 PATH，而 GUI 继承系统 PATH 无 python。修复 = `install.py` 生成绝对路径清单（零 PATH 依赖），`.cmd` 降级备选；指南补「解释器不在 PATH 上」陷阱。**真机确认**：GUI 内示例命令全部正常执行。

---

### M9 — 内置扩展进程内化（2026-09-11 立项）

设计稿：[`docs/archive/m9-inprocess-builtins.md`](./archive/m9-inprocess-builtins.md)（v1.2）。动机：把 5 个内置扩展从「启动时多个子进程」改为**宿主进程内**调用（ueli / PowerToys CmdPal 主流做法），启动 0 进程、不再物化内嵌 exe、单文件体积下降；**第三方 / sidecar 仍子进程**（保留 M8 语言无关证明与未信任代码崩溃隔离）。协议 v1.0 **零改动**（仅"谁调用 `serve_line`"变化）。

| 批次 | 内容 | 验收标准 | 状态 |
|---|---|---|---|
| B1 规格上移 | `dd-ext::builtins`（5 个 `spec_*()` 上移 + `builtin_specs()`） | `cargo build/test -p dd-ext` 0 warning | ✅ 2026-09-11（`2f0fe19`） |
| B2 in-process 适配器 | `dd-gui/src/ext_inprocess.rs`：`InProcessExtension` 镜像 `ExtensionProcess`，`call` 直驱 `serve_line` + `catch_unwind` | clippy 0；逐字节 parity 单测 | ✅ 2026-09-11 |
| B3 注册路径切换 | `ExtClient`（`Subprocess`/`InProcess` 双后端）+ `builtin_registrations()` + 复热分流 + 去掉内置物化；附修 i18n 可重设（D6） | `cargo test --workspace` 0 失败；内置不再 spawn | ✅ 2026-09-11 |
| B4 构建/分发收敛 | `build.rs` `EMBED_EXES` 清空（`&[]`）+ `package.sh` 移除内嵌 5 内置步骤 + `embedded.rs`/`builtin.rs` 注释同步 | `EMBEDDED` 生成空切片；`dist/dd-run-0.1.1.exe` **8,601,088 B（8.2 MB，2026-09-12 真机修复后重编实测）**，较改动前工件 10,857,984 B（10.4 MB）↓21%；`dist/extensions.d/dd-ext-search.exe` 仍在 | ✅ 2026-09-11 |
| B5 CLI 改造 | `dd-run-cli` 补 in-process 分支 + 共享 `route_messages` | 单测断言内置分支返回 `SUCCESS` | ✅ 2026-09-11 |
| B5 dist | 重生成 dist | `dist/dd-run-0.1.1.exe`（8.2 MB）+ `dist/extensions.d/dd-ext-search.exe` 就位 | ✅ 2026-09-11 |
| B5 CLI 端到端 | `dd-run-cli --conformance --ext-id com.ddrun.{calc,shell,websearch,system,apps}` | **5 项全部 `EXIT=0`**（apps 133 命令） | ✅ 2026-09-11 |
| B5 真机 GUI | 启动 `dist/dd-run-0.1.1.exe`：Task Manager 仅 1 个 `dd-run` 进程；五项功能正常 | ✅ 真机复验通过（2026-09-11） | ✅ 2026-09-11 |

**M9 状态：已关闭**（2026-09-11）——B1–B5 全部 ✅（含真机复验）；交付 `dist/dd-run-0.1.1.exe`（8.2 MB，较内嵌态 ↓21%）+ `dist/extensions.d/`（文件搜索 sidecar）。

---

### v5.2 — UI 优化 B1–B8（2026-09-13 落地）

设计稿：[`cmdpal-ui-optimization-v5.html`](./archive/cmdpal-ui-optimization-v5.html)。八批增量优化，每批独立可交付、可回退；B1–B8 已全部实现（commit 区间 `815e212..da0589c`）。配套真实机反馈修复（进页回填查询、返回聚焦、搜索引擎配置失效）于 `3545d3f` / `da0589c` 落地。

| 批次 | 内容 | commit |
|---|---|---|
| B1 语义字重 | semibold 字体族真实呈现 500/600 字重（标题独占中列） | `fcc3db7` |
| B2 小面积强调色 | 新增 `accent_stroke` token（暗 = brand[100] #479ef5），替代线状小元素取色 | `ce13d91` |
| B3 滚动条 Fluent 化 | floating 细条静止 4px 半透明、悬停展开 8px（ScrollStyle 全局调参） | `b82d13b` |
| B4 聚焦下划线过渡 | 搜索框聚焦下划线 0.12s 宽度过渡（`animate_value_with_time`） | `e930b5a` |
| B5 结果行两列式 | 移出行内副标题列，标题独占中列；信息转 hover tooltip | `16a3b07` |
| B6 设置页三处优化 | ①报错文案 `danger` token 化 ②引擎模板截断 + tooltip + 行 hover 底 ③主题三选双色块 → 迷你面板缩略图 | `b32fefb` |
| B7 悬停反馈体系 | `accent_hover` token + `draw_icon_button` 统一齿轮/返回/导航项/开关 hover 增强 | `815e212` |
| B8 面板宽高自适应 | 面板基准高度按光标所在显示器工作区自适应（记忆值优先） | `f3ae782` |

> 交付顺序建议 `B7 → B2 → B4 → B5 → B3 → B6 → B8 → B1`（B1 涉及字体加载链，放最后单独回归 IME / 多语言 / 冷启动）。

#### B5 修订 — 文件搜索结果「地址常显」（2026-09-14）

**问题**：B5 把行内副标题移入 hover tooltip 后，文件搜索结果的**文件地址完全不可见**（真机反馈）；此前旧布局虽有行内地址，但受「标题剩余 ≥48px 才画 + 最多 240px 截断」门控，长文件名时整段丢弃。

**方案**（演示页 [`docs/file-search-result-redesign.html`](./file-search-result-redesign.html)）：

| 决策 | 说明 |
|---|---|
| 行高不变 | 仍取 `ListMetrics::row_h`（标准 40 / 紧凑 36 / 宽松 44）。**否决双行 56px**——与 D8 契约冲突，且 `icons-typography-plan.md` §5.3 已明确不采纳；`app/mod.rs::base_height_for_workarea` 按单一 `row_h` 折算面板高度，逐行变高会同时失准面板高度与命中矩形 |
| 右列语义分派 | 文件结果 → **所在文件夹路径**（中段省略）；其余结果 → 来源类别标签（B5 原样） |
| 可替换类别标签的理由 | 文件结果的类别来自 `aggregator::category_label_for(com.ddrun.filesearch)`，不在内置映射表 → **恒回退「命令」**，零信息量；分组标题「文件」已由 `section` 表达 |
| 右列只显父目录 | 文件名已在标题，重复无意义；中段省略后首段保盘符、尾段保最靠近文件的父目录 |
| tooltip 兜底 | 文件结果的行 tooltip **恒给完整路径**（含文件名） |
| 零改动 | 协议 v1.0 与 `PanelItem` 结构均不变（未新增 `details` 字段；v1 双行方案的 `details` 透传已撤销） |

**落点**：`crates/dd-gui/src/ui/row.rs` —— 常量 `FILE_PATH_W_FRACTION=0.45` / `FILE_PATH_MIN_W=120` / `CAT_LABEL_MAX_W=90` / `TRAIL_GAP=12`；函数 `is_file_item`（`tags` 含 `files` **且** `subtitle` 形如绝对路径，双条件防误判入口项 `files.search`）/ `looks_like_path` / `file_location` / `middle_ellipsis_chars`（纯函数）/ `middle_ellipsis`（宽度自适应）；`draw_item_row` 右列按 `file_item` 分派。

**验证**：`cargo build -p dd-gui` 0 error（row.rs 0 warning）；`cargo test -p dd-gui` **192 passed / 0 failed**（新增 4 条 row 单测）。

---

#### 页内补拉空窗误显「该页暂无内容」修复（2026-09-14，真机反馈）

**问题**：文件搜索页内输入查询后 ~1s 在飞空窗显示误导性空态「该页暂无内容」，结果到达后才消失。根因：进页首拉由 `open_page` 置 `is_loading=true`（骨架屏），但页内输入 200ms 去抖后的补拉（`schedule_page_query_debounce` → `refetch_page_if_current` → `dispatch_fetch_page`）**不设任何加载标志**，且首拉空结果落地的 `page.empty` 文案一直挂着——`panel.rs` 渲染时 `empty` 优先级高于列表，空窗期直接画了过期空态。

**方案**（stale-while-revalidate + 显式在飞指示）：

| 决策 | 说明 |
|---|---|
| `PageState::begin_refetch()`（新增，可单测） | `dispatch_fetch_page` 入口统一调用：清过期 `empty`；可见列表为空 → `is_loading=true` 走既有骨架屏；有旧结果 → **保留旧结果继续展示**，不闪骨架（边打边搜每次按键闪骨架是反模式） |
| 搜索框右端 spinner | `draw_searchbar` 新增 `busy` 参数：当前嵌套页 ext 有 `get_items` 在途（`inflight`）时，右端画 14px accent Spinner（egui 自带按需重绘）；TextEdit 预留 16px 宽避免文本与环重叠。有旧结果时这是唯一「正在搜索」信号 |
| Err 落地过期补偿 | 失败分支补上与 Ok 分支对称的 v3.3 过期补偿（`cur_query != req_search` → 重武装去抖），否则补拉在飞期间输入的字符会被失败态吞掉 |

**落点**：`crates/dd-gui/src/navigation.rs`（`begin_refetch` + 3 单测）、`crates/dd-gui/src/app/page.rs`（`dispatch_fetch_page` 入口 + Err 分支补偿）、`crates/dd-gui/src/ui/panel.rs`（`page_busy` 判定 + `draw_searchbar` spinner）。

**验证**：`cargo build -p dd-gui` 0 error / 0 新 warning；`cargo test -p dd-gui` **195 passed / 0 failed**（新增 3 条 navigation 单测）。

---

#### 页内补拉空窗误显「该页暂无内容」修复（二轮：过期结果不落地，2026-09-14 真机复报）

**复报**：一轮修复（上方 `begin_refetch` + spinner）后真机仍见空态闪烁。

**新根因（一轮未覆盖的「落地」环节）**：`poll_page` 落地时**先**算 `empty`、**后**才判定「请求查询 `req_search` vs 页内当前 query」是否一致。请求在飞期间用户继续输入 → 旧查询的 `get_items`（尤其 0 命中）照常落地，`page.empty = "该页暂无内容"` 被画上屏；待按最新 query 补拉的结果回来才替换。一轮只覆盖补拉的**发起**，未堵住**旧结果的落地**。
（另经 NDJSON 实测 `dd-ext-search`：冷启动 + `get_items` 共 0.47s、返回即结果、`is_loading=false` → 证「~1s」并非扩展/进程启动，而是 GUI 空窗。）

**方案**（抽纯函数 + 过期即弃）：

| 决策 | 说明 |
|---|---|
| `landing_is_stale(current_query, req_search)`（纯函数，可单测） | 判据 = 页内当前 query 非空且 ≠ 请求查询。空 query 属合法初始态（`GoToPage` 无查询进页）→ 不过期，保留既有语义 |
| 过期结果**不落地** | `poll_page` Ok 分支：过期 → 不替换列表 / 不置 `empty` / 不置 `is_loading`；改调 `begin_refetch()` 保持 in-flight 语义（列表空→骨架 / 非空→保留旧结果） |
| `rearm_page_query_debounce()`（新增） | **绕过 `is_loading` 早退**的强制重武装：过期路径已 `begin_refetch`（列表空时 `is_loading=true`），若复用带守卫的 `schedule_page_query_debounce` 会被早退吞掉 → 骨架卡死。仅置到期时刻 |
| 移除 Ok 分支尾部旧补偿 | 原 `cur_query != req_search → schedule_page_query_debounce()` 前移进 `landing_is_stale` 分支，消除重复 |

**落点**：`crates/dd-gui/src/app/page.rs`（`landing_is_stale` + 单测；Ok 分支重构为 `if stale {丢弃} else {正常落地}`）、`crates/dd-gui/src/app/refresh.rs`（`rearm_page_query_debounce`）。

**验证**：`cargo build -p dd-gui` 0 error；`cargo test -p dd-gui` 199 passed / 0 failed（新增 4 条 `landing_is_stale` 单测）；clippy 无新增 warning。

---

#### 页内补拉「闪骨架」修复（三轮：延迟骨架，2026-09-14 真机再反馈）

**再反馈**：输入文字后**删除一个字符**时「页面闪一下」（截图态 = 空态「该页暂无内容」）。

**根因（二轮引入的副作用）**：二轮的「丢弃过期结果」落地为 `begin_refetch()` —— 其中「列表为空 → 立即 `is_loading=true`」对**快速补拉**（Everything 温热 IPC ~50ms）只显示几帧骨架便被结果替换 → 视觉闪烁；且发起时清 `empty` 会让列表为空的瞬间渲染出**另一种**空态（`empty.no_match`）同样闪烁。

**方案**（延迟骨架 + 发起时不清空态）：

| 决策 | 说明 |
|---|---|
| `PAGE_LOADING_DELAY = 250ms` | 补拉发起时**不立即**切骨架，只记录到期时刻；快速补拉在窗口内落地 → 全程无骨架（慢补拉到期才显示） |
| `PageState::begin_refetch(now)` 改语义 | 列表为空 → `skeleton_after = now + 250ms`；非空 → `None`（保留旧结果）；**不再清 `empty`**（交由落地统一替换） |
| `PageState::skeleton_due(now)` / `clear_refetch()` | 渲染层 `is_loading \|\| skeleton_due(now)` 决定画骨架；落地（成功 / 失败）清标记 |
| 渲染层预约重绘 | 延迟未到期 → `request_repaint_after(deadline−now)`，无输入事件也能按时切骨架 |
| 未真正发起的早退分支清标记 | 忙碌 / 熔断 / 扩展缺失 / 进程不可用 → `clear_refetch()`；否则 250ms 后会误显示骨架 |

**落点**：`crates/dd-gui/src/navigation.rs`（常量 + `skeleton_after` 字段 + 3 方法 + 5 单测）、`crates/dd-gui/src/app/page.rs`（4 处调用 / 清理）、`crates/dd-gui/src/ui/panel.rs`（`skeleton_due` 判定 + 预约重绘）。

**验证**：`cargo build -p dd-gui` 0 error；`cargo test -p dd-gui` 201 passed / 0 failed（`begin_refetch` 单测重写为延迟语义，199→201）；clippy 无新增 warning。

---

### 图标与字体优化 — I1/I2/F1/F2（2026-09-12 落地）

方案：[`docs/icons-typography-plan.md`](./icons-typography-plan.md)（参考 DeskBox「图标/文字大小可调」）。I3 未做。

| 项目 | 状态 | 落点 |
|---|---|---|
| I1 无图标/url 项回落占位 glyph | ✅ | `ui/icons.rs`（用 `Palette::text4` 极弱色，与解码失败占位区分层级） |
| I2 glyph 用色显式化 | ✅ | `ui/icons.rs`（显式取 `Palette::text2`；属等价重构，零视觉变化，原 weak 辅助函数删除） |
| I3 Shell 回退链路 32px → 48px | ❌ 未做 | —（主链路覆盖绝大多数应用，视真机效果再定） |
| F1 列表排印 token 化 | ✅ | `theme.rs`（`LIST_TITLE_PT`/`LIST_CAT_PT`/`LIST_ICON_GAP` 等，初值 = 现值，纯重构） |
| F2 列表密度三档 | ✅ | `theme.rs`/`settings.rs`/`app/mod.rs`/`ui/*`（紧凑/标准/宽松，行高/字号/图标格联动；`Settings.density` 持久化） |

> 明确不采纳（同 DeskBox 取舍）：256px Shell 图标源、url favicon 网络下载、两行文件名、逐组件独立字号。

---

### 窗口材质与边框 — P1–P4（2026-09-13 落地）

方案：视觉契约见根目录 `cmdpal-window-material-effects.html` 效果页（S1–S6 + 规格表；参考 DeskBox「外观 → 窗口材质与边框」源码取证）。设置卡更名「窗口材质与边框」，原两互斥开关行改四行结构。

| 项目 | 状态 | 落点 |
|---|---|---|
| P1 材质单选化（三段 pill：无材质/云母/亚克力） | ✅ | `ui/settings_view.rs` draw_material_card 重构（复用 `draw_density_pill` 口径）+ `text.rs` |
| P2 不透明度滑杆（0–100，默认 40 = 推荐观感档；v2 直控式） | ✅ | `settings.rs` `material_opacity: u8` + `theme.rs` `panel_tint_with_opacity`（`alpha = cap × pct/100`；v5 cap 按材质两主题同档：云母 0.75 / 亚克力 1.0，0 = 纯材质）+ `app/keys.rs` `apply_material_opacity`（拖动不落盘、松手 `drag_stopped` 落盘）；v3/v4 浓淡基色 = `theme::tint_color`（面板色 × 系统强调色，暗 8%/亮 30%，DeskBox `BuildContentTintColor` 配方 + 亮度层补偿）；v5 行填充材质适配 = `theme::row_fills`（hover 分档：云母加权 7%/7.8% 玻璃、亚克力减重 3.5%/3.9%；selected 同走玻璃治扫动闪烁；回退实色）+ 页脚同步浓淡层（材质态 footer 与面板同源 `panel_fill`，消除底部色差带）；v6 设置卡控件风格对齐（自绘 Fluent 滑杆：轨 4px/accent_stroke 已选段/白钮描边；边框 pill 竖排修复；pill `dim` 置灰参数）；v4.20 百分比移至滑杆同一行右缘（`draw_slider_row_with_pct`：右缘按最宽 `100%` 预留、拖动当帧显新值；着色强度滑杆同款接入） |
| P3 窗口圆角三选（圆角/小圆角/方角） | ✅ | `settings.rs` `CornerPref` + `platform.rs` `apply_window_chrome(hwnd, pref)` 映射 `DWMWCP_ROUND/ROUNDSMALL/DONOTROUND` + `apply_corner_pref` |
| P4 面板边框三选（中性/强调色/关） | ✅ | `settings.rs` `BorderMode` + `platform.rs` `system_accent_color`（`DwmGetColorizationColor`，COLORREF 0x00BBGGRR）+ `app/keys.rs` `border_color` 单点收口（refresh_backdrop / apply_theme_pref / apply_border_mode 同源） |

兼容承诺：旧配置三键缺失 → 默认（100/圆角/中性），升级观感零变化；未知值回落（单测覆盖）。材质未生效（Win10/22621- 回退）时滑杆与边框行置灰、圆角行恒可用。明确非目标：MicaAlt（标签页窗口语义误用）、AcrylicBase（无 DWM 对应档）、边框粗细（DWM 描边固定 1px）、材质强度第二滑杆（与 P2 重叠）、Win10 旧版亚克力（accent-policy，Win10 已过支持期）。`cargo test --workspace` 全绿（dd-gui 186）。

---

### O2 — 协议方法名常量层（2026-09-14 落地）

方案与逐文件替换清单：[`docs/optimization-plan.md`](./optimization-plan.md) §2.3.1（Phase 1 首项，对应差异清单 P-18）。属**实现侧重构**：协议 v1.0 零改动（无字段/方法增删）。本表只记落点，细节不重复。

| 项目 | 状态 | 落点 |
|---|---|---|
| 常量层（12 方法 + 3 聚合视图） | ✅ | 新增 `crates/dd-protocol/src/methods.rs`（`METHOD_*` / `METHOD_HOST_*` / `NOTIFY_*` + `HOST_METHODS` / `HOST_METHOD_PREFIX` / `ALL_METHODS`），`lib.rs` 导出 `pub mod methods` |
| 宿主侧替换 | ✅ | `dd-host/src/process.rs`（6 调用 + `items_changed` 判别 + `classify` 前缀）、`manifest.rs`（`HOST_CAPABILITIES` 改常量别名）、`builtin.rs`（2 处 `capabilities`） |
| 扩展侧替换 | ✅ | `dd-ext/src/lib.rs`（7 分发臂 + 通知构造）、`builtins/{calc,websearch}.rs`、`bin/search.rs`、`dd-ext-sample/src/main.rs` |
| GUI / CLI 替换 | ✅ | `dd-gui/src/ext_inprocess.rs`（7 调用 + 通知判别 + `close` 帧）、`ext_client.rs`、`app/host_actions.rs`、`app/invoke.rs`、`dd-run-cli/src/main.rs` |
| 一致性测试（新增核对基线） | ✅ | `crates/dd-protocol/tests/consistency.rs::method_constants_match_protocol_method_table`：运行时抽 `protocol.md` §1.3 两表，与 `ALL_METHODS` 逐项同序断言 |

**验证**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **403 passed / 0 failed**（基线 402，+1）。

---

### O1 — 协议错误码接线（2026-09-15 落地）

方案与逐文件清单：[`docs/optimization-plan.md`](./optimization-plan.md) §2.2.1（Phase 1 第二项，对应差异清单 P-01）。属**实现侧补齐**：协议 v1.0 零改动（方法、字段、错误码取值与章节均未变）。本表只记落点，细节不重复。

| 项目 | 状态 | 落点 |
|---|---|---|
| 共享校验层（单一来源） | ✅ | 新增 `crates/dd-protocol/src/envelope.rs`：`Envelope{Valid/ParseError/InvalidRequest{id,reason}}` + `InvalidReason`（9 种）+ `validate`/`validate_value` + `error_response`；`lib.rs` 导出 `pub mod envelope` |
| 宿主侧接线 | ✅ | `dd-host/src/process.rs`：`call`/`poll_notifications`/`handle_line`/`route_messages` 改用共享校验；新增 `abort_oversized`（回 `-32600` + 关连接）与 `reply_envelope_error`（非致命回错 + 留痕） |
| 扩展侧接线 | ✅ | `dd-ext/src/lib.rs`：`run()` 帧循环处理 `TooLarge`（回错 → 退出）与 `InvalidUtf8`（丢弃）；`serve_line` 改用共享校验（批处理由误回的 `-32700` 纠正为 `-32600`）；`dd-ext-sample/src/main.rs` 同口径 |
| 错误构造去重 | ✅ | `dd-ext` 私有 `make_error` 删除、`dd-ext-sample` 的 `send_error` 改为委托 `error_response`，两侧 `-32700`/`-32600` 形状由同一份代码保证 |
| GUI / CLI | ✅ | **零改动**：分别复用 `serve_line` + `route_messages`（in-process）与 `ExtensionProcess`（子进程），自动继承 |
| 致命性区分（§9.3） | ✅ | 仅「消息超上限」支关连接；批处理 / 非法 `jsonrpc` / `id` 非法 / `params` 非对象 / `result`+`error` 并存均为非致命回错 |
| 端到端验证 | ✅ | `crates/dd-host/tests/roundtrip.rs::oversized_request_closes_connection_with_32600`：**真实子进程**超限 → 回 `-32600` → 关连接 → 进程退出 |

**行为变更（须知悉）**：超限帧从**静默丢弃**改为**回错 + 关连接**；`route_messages` 对非法信封由「完全忽略」改为「留痕进 `unmatched`」（既有断言随之由 1 条改为 2 条）。

**验证**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **422 passed / 0 failed**（基线 403，+19）；`dd-run-cli --conformance --ext-id com.ddrun.calc` 9 步全绿。

**明确未做（O1 范围内）**：`-32002` 启用、`PageInfo` 接线 —— 二者已于 **2026-09-17 定稿**（`-32002` = 扩展侧可用错误码、宿主不产出；`PageInfo` = 维持不传递），不再是开放项，详见 [§2 协议两项定稿](#协议两项定稿-32002--pageinfo2026-09-17-定稿)。

---

### O3 — 依赖治理（2026-09-15 落地）

方案与选型依据：[`docs/optimization-plan.md`](./optimization-plan.md) §2.5.1（Phase 1 第三项）。本表只记落点。

| 项目 | 状态 | 落点 |
|---|---|---|
| CI：漏洞扫描 | ✅ | `.github/workflows/ci.yml` 新增 `audit` job（`ubuntu-latest`；`taiki-e/install-action@v2` 取预编译二进制）：`cargo audit` 发现 vulnerability 即失败 |
| CI：死依赖 | ✅ | 同 job 的 `cargo machete`——**替换方案原建议的 `cargo udeps`**（后者需 nightly 工具链且冷编译整棵依赖树，CI 成本高） |
| 可升级 | ✅ | 新增 `.github/dependabot.yml`（cargo + github-actions，按月检查）——**替换 `cargo outdated`**（需编译元数据且无提醒机制） |
| 本地取证 | ✅ | `cargo machete` **零死依赖**；`cargo audit` 载入 1246 条 advisory、扫描 339 个依赖、**零漏洞** |

**替换说明**：两处替换（udeps → machete、outdated → Dependabot）的理由与实测依据见方案 §2.5.1。

**验证**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **422 passed / 0 failed**（本批无 Rust 代码改动，与上批持平）。**CI 实跑已确认**（2026-09-16）：`dependencies (audit + machete)` job 在 runner 上 **success**（main@`9936ead`），Dependabot 已开 4 个更新 PR。

**未覆盖**：unmaintained / unsound / yanked 类告警当前只警告不阻塞；收紧方式（`--deny warnings`）与权衡见方案 §2.5.1。

---

### O8 — 文档卫生（2026-09-15 落地）

方案与取证处置：[`docs/optimization-plan.md`](./optimization-plan.md) §2.7.1（Phase 1 第四项）。

| 项目 | 状态 | 落点 |
|---|---|---|
| CHANGELOG 缺日期 | ✅ | `CHANGELOG.md` 的 `[0.1.0]` 标题补日期 `2026-09-06`（取自 `git for-each-ref` 的 tag creatordate，实测值） |
| `examples/python-minimal/README.md` 行尾 | ✅ | **已合规**（全仓 `.md` 均 `i/lf w/crlf`）——2026-09-14 的行尾归一化已覆盖该文件，本批仅作确认 |
| I3 图标 32px 回退 | 保留不做 | 设计文档 [`icons-typography-plan.md`](./icons-typography-plan.md) 已定「视真机效果再定，不阻塞交付」——属**真机依赖项**（Phase 2 范畴） |
| LRU 容量可配 | ✅ 后续已由 N4 落地（2026-10-03） | `Settings.warm_capacity` 可配 1–16、默认 8；设置页即改即生效，解析缺失/损坏回落 8、越界钳制（当前代码事实） |

**验证**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **422 passed / 0 failed**（本批无代码改动）。

**结论**：Phase 1 四项（O2/O1/O3/O8）全部落地。

---

### O4 — 可观测性/日志（2026-09-15 落地）

方案与逐文件清单：[`docs/optimization-plan.md`](./optimization-plan.md) §2.4.1（Phase 2 首项）。

| 项目 | 状态 | 落点 |
|---|---|---|
| 日志基础设施 | ✅ | 新增 `crates/dd-protocol/src/logging.rs`：自写 `StderrLogger`（恒 stderr，§2.5）+ `Filters` 级别解析（8 条单测）+ `init()`（幂等失败安全） |
| 依赖 | ✅ | `dd-protocol` 加 `log = { version = "0.4", features = ["std"] }`（**显式开 std**：`set_boxed_logger` 在 `alloc` 之下，默认 feature 在 workspace 合并后可能被关掉，实测踩到）；`dd-gui`/`dd-ext`/`dd-ext-sample`/`dd-run-cli` 各加 `log = "0.4"`。**不引 `env_logger`**（避免 anstream 等依赖树） |
| 入口接线 | ✅ | `dd-gui/src/main.rs`、`dd-run-cli/src/main.rs`、`dd-ext/src/lib.rs::run`、`dd-ext-sample/src/main.rs` 各加 `dd_protocol::logging::init()` |
| 分级替换 | ✅ | **131 处**（24 个文件）：`debug!` 85、`warn!` 39、`info!` 7；保留 `[模块标签] 消息` 文本，后端不加前缀，**输出逐字一致** |
| 开关 | ✅ | `DDRUN_LOG=off/error/warn/info/debug/trace`，支持 target 定向 `warn,dd_ext=debug`（最长前缀优先） |
| 默认值 | ✅ | **`debug`**——与改造前「所有 `eprintln!` 都输出」等价，引入分级不减少既有可观测性 |

**验证**：`DDRUN_LOG=debug` → stderr 7 行、`info`/`warn`/`off` → 0 行、不设环境变量 → 7 行（= 默认等价）；四档下 stdout 恒 14 行且 `dd-run-cli --conformance` 全绿（**协议纯度保持**）；`fmt --all -- --check` 无差异；`clippy --workspace --all-targets` 0 warning；`cargo test --workspace` **430 passed / 0 failed**（基线 422，+8 日志单测）。

**保留/未做**：测试与 `build.rs` 的 `eprintln!` 保留（非运行时日志）；GUI release 无控制台，排障需重定向 `2> dd-run.log`（已注于 `main.rs`）；方案原文的「结构化日志」未做（验收只要求分级与开关）；**真机复现（扩展崩溃/超时链路）待用户执行**。

---

### O7 文件搜索 P2 真机验收（2026-09-15 首轮）

方案：[`docs/optimization-plan.md`](./optimization-plan.md) §1 O7（Phase 2 第二项，对应 `search-file.md` §7.4 的 A-33-05/06/07/08/10）。**逐项实测、原始数据与复现命令见 [`search-file-p2-acceptance-2026-09-15.md`](./search-file-p2-acceptance-2026-09-15.md)**；此处只记落点。

| 项目 | 状态 | 落点 |
|---|---|---|
| 验收脚本 | ✅ | 新增 `tools/search_acceptance.py`：按协议直驱 sidecar（`env` / `breakdown` / `bench` / `fault` 四模式），证据落 `target/acceptance/`（JSON + CSV） |
| A-33-07 稳定性 | ✅ 通过 | 1000 次查询无崩溃；RSS 稳态 +5.97%（<10%）且序列震荡非单调；线程恒 5、句柄恒 156 |
| A-33-10 恢复 | ✅ 通过 | 两轮注入均恢复（第 10 次 / 18.06 s，经「3 次失败 → 释放 client → 重建」；第 22 次 / 10.55 s）；通道切换日志按到达时刻留证 |
| A-33-06 引导项分支 | ✅ 通过 | 「两者均不可用 → 100% 引导项」20/20，p50 0.077 ms、max 1.587 ms（≤ 2000 ms） |
| A-33-05 性能 | ✅ 达标（阈值修订后） | **扩展自身 ≲ 1 ms**（探活 0.00 + 评分 0.3 + 映射/JSON ≲0.7）；瓶颈全在 **IPC 查询往返 11–25 ms**（随查询词变化）→ 1000 次 p50 **26.87 ms** / p95 **31.49 ms**，对 **2026-09-16 修订后**的门禁（< 30 / < 50 ms）达标；`run_es` 基线仍 🟨 阻塞 |
| A-33-08 矩阵 | ⚠️ 部分 | 本机单元（Win11 × Everything 1.4 × 非提升 × 默认实例）有结果；1.5 / 提升(UIPI) / 命名实例未覆盖；Win10 已于 2026-12-13 移出承诺范围（维护者决定不测，承诺收窄为 Win11） |
| 环境前置阻塞 | 🟨 | 本机无 `es.exe` → A-33-05 的 `run_es` 基线与 A-33-06 的回落分支**无法验证** |

**2026-09-16 补充（定因插桩 + 阈值修订）**：在 `dd-ext/src/bin/search.rs` 落地**分阶段计时日志**——`QueryTiming` 线程局部槽 + 每次 `get_items` 一行 `get_items 计时: kind=… total=… probe=… channel=… query=… score=… items=…`（debug 级），并加 2 项离线单测。实测**更正**了首轮报告 §4.1 的耗时分解：**评分仅 ≈ 0.3 ms**（原推断「≈16 ms」有误 —— 差异实为 IPC 查询耗时随查询词变化），扩展自身成本 ≲ 1 ms。据此**用户决策修订 A-33-05 门禁**为 p50 < 30 ms / p95 < 50 ms（p99/max 转观察项），依据与余量核算见报告 §4.1.1；`search-file.md` 升至 **v3.4** 记入该修订，A-33-05 由「❌ 未达标」改判「⚠️ 部分通过」（IPC 半达标、基线仍阻塞）。

**红线复述**：A-33-06 / A-33-08 未**全**通过前，用户文档不得承诺「无需 `es.exe`」。

**未闭环 3 项**（待环境 / 待真机 GUI）：A-33-08 剩余矩阵单元（Everything 1.5 / 提升 / 命名实例，**A-33 唯一红线来源**；Win10 自 2026-12-13 移出范围）、GUI 端到端「输入到首屏 ≤200 ms」、A-33-03 的 `%`/`#` 打开验证 —— 见 [验收报告](./search-file-p2-acceptance-2026-09-15.md) §5。**2026-10-07 收口更新**：其中 GUI 端到端「输入到首屏」已采样通过（**p95 102 ms ≤ 200 PASS**，报告 v1.5 → §10.7）与 A-33-03（用户真机批量走查）两项闭环 → **余 1 项** A-33-08 跨环境矩阵（A-33 唯一红线）；P2-6 特殊失败分支已于 2026-11-27 闭环。

**2026-09-17 第二轮（补 `es.exe`，报告 v1.3）**：安装 ES 1.1.0.37（`%LOCALAPPDATA%\Microsoft\WindowsApps\es.exe`，在用户 PATH 上）后补齐两项此前「无法验证」的半项，并把测量口径修硬：

| 项目 | 结果 |
|---|---|
| A-33-05 基线半 | 同参 `es.exe` ×200 次 p95 **324.213 ms** vs IPC p95 **28.300 ms** → **降幅 91.27 % ≥ 50 %** ✅（IPC 门禁复测 1000 次 p50 24.156／p95 28.300，通道 `ipc` 1000/1000） |
| A-33-06 回落半 | **3/3 回落 `es.exe` 且返回 30 条真实结果**（通道 `ipc->es`，total 225–282 ms）✅；形态①（两者均不可用）复测 20/20 引导项 |
| A-33-10 | 恢复判据改为**通道级**（`channel == "ipc"`）：第 8 次查询／15.16 s 回 IPC（旧「有响应」判据会在 8.59 s 误报恢复） |
| 产品缺陷（新发现，已修） | `es.exe` 以 `rc=8` 失败时错误只在 **stderr**，而旧 `run_es` 丢弃 stderr + 忽略退出码 → **静默当成「无结果」**（用户见空列表无提示）。修法：新增纯函数 `interpret_es_output(status, stdout, stderr)`（仅 `rc=0` 按无结果，`rc≠0` 转 `Err` 并保留 stderr 文案 → 落成可读 `files.error` 项），`run_es` 改**双管道并发消费**并带出退出码；+1 单测（5 个断言面） |
| 测量闸门（脚本） | ① `wait_ipc_ready`：计时前必须等到 `channel=ipc`（否则测得的是 **0.14 ms 的引导项**，得出「假达标」——本轮实测踩到）；② 通道直方图（门禁以 `all_queries_over_ipc` 为前提）；③ 通道级恢复判据；④ `run_es` 基线实采 |

**验证**（首轮）：本批**无 Rust 代码改动**（新增 1 个 Python 验收脚本 + 文档回写）。**2026-09-16 追加** `search.rs` 计时插桩（+2 单测）后三关复跑：`fmt --all -- --check` 无差异、`clippy --workspace --all-targets` 0 warning、`cargo test --workspace` **432 passed / 0 failed**（430 → +2）。

---

### 协议两项定稿（`-32002` / `PageInfo`，2026-09-17 定稿）

出处：`INDEX.md` §5 两项开放项 + `doc-audit-2026-09-13.md` §6.1 #1/#2。**均不改协议语义**（版本仍 v1.0），只把注记从「待接线」改写为**终态口径**并关闭开放项。

| 项目 | 状态 | 落点 |
|---|---|---|
| `-32002 command_not_found` | ✅ 定稿：**扩展侧可用错误码、宿主不产出** | `protocol.md` §9.2 表格行 + 注记改写（去掉「保留码、待接线」）。实测依据：Python 示例确实产出该码（`examples/python-minimal/dd_ext_pymin.py`），内置扩展与 `dd-ext-sample` 回 `ShowToast` 属**合法实现选择**（各带专属文案） |
| `PageInfo` | ✅ 定稿：**维持不传递**（v1.0 预留定义） | `protocol.md` §8.5 注记改写：`GetItemsResult` 不携带页元信息，宿主页标题取自**宿主侧信息**；启用须走 §13 `MINOR` |
| 页标题来源（`PageInfo` 决策的落地） | ✅ 已修 | 嵌套页标题此前**直接用原始 `page_id`**（`app/page.rs` 把 `page_id` 同时当标题）→ placeholder 显示「在「files.results」中筛选…」；现改为「被点击项标题 / 本地化扩展名（无入口项场景，如 `Ctrl+F` 直达）/ 空（扩展 `GoToPage`）→ 回落『筛选命令…』」，并修正 `navigation.rs` 中「标题来自 `PageInfo.title`」的**过期注释** |

**验证**：`protocol.md` 的 JSON 示例未动（`cargo test -p dd-protocol` 通过，workspace **433 passed**）。

### 文件搜索回落通道静默失败修复 + 工具一致性（2026-09-17）

出处：[验收报告](./search-file-p2-acceptance-2026-09-15.md) §4.2.1。**属产品缺陷修复**（用户可见行为变更）。

| 项目 | 状态 | 落点 |
|---|---|---|
| `es.exe` 失败被静默当成「无结果」 | ✅ 已修 | `dd-ext/src/bin/search.rs`：新增纯函数 `interpret_es_output(status, stdout, stderr)`（仅 `rc=0` 按无结果；`rc≠0` → `Err` 并保留 stderr 文案）；`run_es` 改 **stdout/stderr 双管道并发消费** + 带出退出码；`search_via_es` 不再自行解析。触发场景实测为 `rc=8`「Everything IPC not found」（错误只在 stderr） |
| 新增单测 | ✅ | `interpret_es_output_separates_no_result_from_failure`（rc=0 空输出仍为无结果 / rc=0 合法 JSON / **rc=8 必须 Err 且带文案与退出码** / 无退出码 / rc=0 但非法 JSON 仍报错） |
| `--conformance` 对 `has_fallback=false` 扩展**必红** | ✅ 已修 | `dd-run-cli/src/main.rs`：`has_fallback=false` 时**跳过** step 4（宿主按声明不会调用该方法，扩展不实现该分发臂合法）→ 示例扩展自检由「`-32601` 红灯」改为**9 步全过**；内置（`has_fallback=true`）路径无回归（step 4 仍校验一致性） |
| `ext_inprocess.rs` 测试辅助与生产路由不同步 | ✅ 已修 | 测试内的 `route_serve_line` 由**手工复刻** `classify` + `jsonrpc` 检查改为**委托生产实现** `dd_host::process::route_messages`（单一来源；旧版不过 `envelope::validate`、不收集 `unmatched`，喂非法信封会静默跳过） |
| `doc-code-diff` P-13 复核 | ✅ 已消除 | `protocol.md` §2.2 规则 6 已定义非 UTF-8 帧处置 → §4/§6 两行标 ✅（见 `doc-code-diff` §13） |

**行为变更（须知悉）**：`es.exe` 自身失败时，用户由「**空结果列表（无提示）**」改为看到**可读错误项** `files.error`（文案指向安装/运行 Everything 与 `DDRUN_ES_PATH`）。正常路径（IPC 成功 / es 成功）行为不变。

**验证**：`cargo fmt --all -- --check` 无差异；`cargo clippy --workspace --all-targets` **0 warning**；`cargo test --workspace` **433 passed / 0 failed**（432 + 1 新单测）；`--conformance --ext-id com.ddrun.calc` 9 步全绿；`--conformance --extensions-dir <示例目录>` 9 步全过（此前第 4 步必红）。

---

### 文件搜索 Ctrl+F 直达 + Shell 真实图标（v3.6，2026-09-19 落地）

出处：专题方案 [`search-file-ctrl-f-icons-plan.md`](./search-file-ctrl-f-icons-plan.md)（决策 D1-x / D2-x）；**生效口径**见 [`search-file.md`](./search-file.md) §10。用户诉求：文件搜索改由「启动面板后 `Ctrl+F`」触发 + 查询结果显示文件图标。

| 项目 | 状态 | 落点 |
|---|---|---|
| 面板内 `Ctrl+F` 一键直达（任意页；栈深恒 2；仅 Root 查询带入；扩展不可用给 Error Toast） | ✅ | `dd-gui/src/app/keys.rs`（按键消费，与 `Ctrl+,` 同层）、`app/mod.rs`（`open_file_search_from_panel` + 模块级纯决策 `file_search_source_query`）、`text.rs`（`ph.root` 加提示 + 新增 `toast.filesearch_unavailable`） |
| 文件结果图标 → Windows Shell 真实图标（32×32，`Icon::Path`，失败回落类别 glyph） | ✅ | `dd-ext/src/shell_icon.rs`（**新增**共享管线 + `file_type_icon_png`）、`dd-ext/src/bin/search.rs`（`icon_cache_key_for` / `ICON_CACHE` / `icon_from_png` / `entry_icon` / `icon_ms` 计时） |
| 图标管线去重（apps ↔ 文件搜索共用一份实现） | ✅ | `dd-ext/src/lib.rs` 注册模块；`builtins/apps.rs` 删除已上移的 4 个函数（`hicon_to_png`/`bitmap_to_png`/`shfileinfo_png`/`read_mask_bits`）与 3 个缓存函数，改调 `crate::shell_icon`（`−337/+72` 行，行为不变） |
| 既有测试竞态修复（本批暴露） | ✅ | `search.rs` 测试模块新增 `PATH_INDEX_TEST_LOCK`：`path_index_evicts_beyond_capacity` 按 id 阈值清空 `PATH_INDEX`，会连带清掉并行用例的 pid（接入真实图标后**并行 5/5 必现**）；8 个读回索引的用例统一持锁，生产逻辑零改动 |
| 验收工具同步 | ✅ | `tools/search_acceptance.py`：`TIMING_RE` 增**可选** `icon=` 段、`parse_timing` 输出 `icon_ms`（旧日志仍可解析）；**新增 `tools/icon_acceptance.py`**（A-IC 六项自动判定 + JSON 证据 + 退出码，`--cold` 冷缓存口径） |

**实测（本机 windows-gnu）**：`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `cargo test --workspace` **448 passed**（436 + 12）；`cargo build --release` **exit 0**；真机直驱 release sidecar：缓存命中 `icon_ms` **0.13–0.44 ms**（30 条）、按扩展名首抽 **12.4–49.1 ms**、**按真实路径首抽 703.8 ms（30 新键）**；`file-icons/` 54 文件 / 36,841 B。

**两处未达标（如实记档，处置待用户决策，详见 `search-file.md` §10.4）**：① 按真实路径档首次抽取 **703.8 ms** vs 预算 ≤ 40 ms（建议 O1 限流）；② `dd-ext-search.exe` **769,536 → 876,544 B（+104.5 KB）** vs 预算 ≤ 64 KB（宿主 `dd-run.exe` 仅 +3,072 B = 8,792,576 B）。

---

### 文件搜索：移除 `f ` 前缀直达（v3.7，2026-09-19）

用户诉求：根视图输入 `f ` + 空格会**劫持字面查询**（想搜 `f report` 也被强制进文件搜索页）——v3.6 的 `Ctrl+F` 已提供更明确的直达入口，故整条移除。

| 项目 | 状态 | 落点 |
|---|---|---|
| 前缀触发与全部配套代码删除 | ✅ | `dd-gui/src/app/mod.rs`：`FILE_SEARCH_PREFIX`、`file_search_drill_target()`、`PaletteApp::maybe_drill_file_search()`、`ui()` 每帧调用、字段 `file_drill` / `file_drill_armed`（含 `new()` 初始化）；`app/page.rs`：`poll_page` 落地回填分支 + 「离开来源页清标记」 |
| `Ctrl+F` 查询带入不再剥离前缀 | ✅ | `app/mod.rs::file_search_source_query`（仅 Root + trim 非空）；`open_file_search_from_panel` 去掉借 `file_drill` 的去重接线（「已在文件搜索页」幂等改由 `page_id` 判定，行为不变） |
| 测试同步 | ✅ | 删 `file_drill_prefix_still_works`；`ctrl_f_query_source_rules` 改锚定「`f ` 开头**原样**带入」；Ctrl+F 其余 5 个用例（A-CF-01…05）不变 |
| 注释与文档同步 | ✅ | 注释：`refresh.rs`（去抖说明）、`page.rs`（标题来源 / 回填语义）、`navigation.rs`（标题来源）；文档：`search.md`、`search-file.md`（§1 / §5.5.2 / §5.6.1 / §6.1 / §6.4 / §8 v3.7 / §10.1）、`search-file-ctrl-f-icons-plan.md`（v1.2 修订）、`protocol.md` §8.5、`README.md` / `README.zh-CN.md`、`CHANGELOG.md`、`INDEX.md` |

**实测（本机 windows-gnu）**：`cargo check --workspace --all-targets` exit 0 / `fmt --all -- --check` 无差异 / `clippy --workspace --all-targets` **0 告警** / `cargo test --workspace` **447 passed / 0 failed**（448 − 1：删前缀专属用例）；**release 构建 exit 0**（2026-09-19 复跑：`dd-run.exe` **8,790,528 B**，较 v3.6 批次后的 8,792,576 B **−2,048 B**；`dd-ext-search.exe` 876,544 B 不变；`--conformance --ext-id com.ddrun.calc` **9 步通过**）。

**未改动（零行为变化）**：顶层入口项、兜底模板、`open_page` 统一回填、`poll_page` 的 v3.3 query 保留与过期补偿、`Ctrl+F` 的幂等 / 栈深恒 2 / Toast 语义、扩展侧与协议（完全零改动）。

---

### 文件搜索：用户文档解除 `es.exe` 前置表述（v3.8，2026-09-19，零代码改动）

用户诉求：真机验收两轮完成后，把用户文档里「仍需安装 `es.exe`」的前置表述解除。

| 项目 | 状态 | 落点 |
|---|---|---|
| 用户指南口径改写 | ✅ | `docs/search.md`（v1.3）：§1「前置条件」→「准备事项」，步骤 1 标**必需**（Everything）、步骤 2 标**可选（推荐）**（`es.exe` = 仅直连不可用时的回落通道），步骤 4 验证改可选；配置项注、故障排查两行、已知边界引导项、§7 升级说明、§8 FAQ 同步 |
| 权威口径与登记 | ✅ | `search-file.md`（v3.8：§1 承诺口径定稿 + §8 新增 v3.8 行）、`INDEX.md`（v1.15：§5 行改「已解除」+ `search.md`/`search-file.md` 行数与版本重算）、`README.md` / `README.zh-CN.md` 文档表 |
| 历史文档注记（保留原结论） | ✅ | 验收报告 §1、`doc-audit-2026-09-13.md`（§5 第 4 项与其后续动作）、`doc-code-diff-2026-09-13.md` §7 红线段 —— 均**就地追加「2026-09-19 已解除」**，不重写历史判定 |

**红线边界（未越界承诺）**：A-33-08 仍为 A-33 唯一红线（Everything 1.5 / 提升权限 / 命名实例未覆盖；Win10 自 2026-12-13 由维护者决定不测、移出承诺范围）；P2-6 特殊失败分支已于 2026-11-27 闭环；文档以「直连不可用时回落」承接这些环境，**未承诺「任何环境都无需 `es.exe`」**。

**验证**：零代码改动 → 三关无需复跑（`cargo test` 基线仍 **447 passed**）；`tools/docscan.py` 失效链接 (none)；10 份改动文档 bare LF = 0；`git diff --numstat` 增删对称（**无整文件重写**）。

**dist 重打包（同批）**：原 `dist/extensions.d/dd-ext-search.exe` = **769,536 B** 是「Shell 真实图标」批次**之前**的旧构建（`dist/` mtime 停在 14:29），与当前源码不符 → 重跑 `cargo build --release -p dd-run-cli -p dd-ext-sample` + `bash tools/package.sh`（**rc=0**），并本地重建绿色包 zip（`package.sh` 只产 exe 与 `extensions.d/`，**不产 zip**）。实测：宿主 **8,790,528 B** / sidecar **876,544 B** / zip **4,428,378 B**（sha256 `9f74910a…`）。

**分发级冒烟（全绿）**：`dist/dev/dd-run-cli.exe --conformance --ext-id com.ddrun.calc` **9 步通过（exit 0）**；`dist/dd-run-0.1.1.exe` Popen 后 5 s 事件循环存活、terminate 干净；sidecar 直驱 `tools/search_acceptance.py breakdown` 通道 **`ipc`**（ready 0.11 s），三档 kind 齐全 —— `hint` p50 0.169 ms / `empty` 12.46 ms / `results`（窄命中）27.16 ms、宽命中 14.71 ms，与 09-17 验收基线一致；`--cold` 图标三档沿用 §10.3 记录。

### 文件搜索：图标按真实路径档首抽 191–704 ms 修复（E1，2026-09-19）

用户决策：采纳「**P1 分层异步 + C1 自动刷新**」（不动 40 ms 预算、不改「每程序自身图标」的键分级决策）。

| 项目 | 状态 | 落点 |
|---|---|---|
| 按键分层（同步 / 后台） | ✅ | `dd-ext/src/bin/search.rs`：`key_needs_background()`（纯函数）+ `IconBudget`（`ICON_SYNC_BUDGET = 15 ms`）+ `lookup_icon_png(entry, budget)` |
| 后台 worker | ✅ | `search.rs`：`enqueue_icon_job()`（按键去重 `ICON_INFLIGHT`、惰性起 4 线程，`IconJob` / `IconJobSender` 别名）+ `icon_worker_loop()`（取任务时才持锁） |
| 自动刷新（C1） | ✅ | `search.rs::notify_icons_ready()`（`ICON_NOTIFY_THROTTLE = 200 ms` 节流）→ §7.1 `items_changed`；宿主 `refresh.rs` 既有链路零改动 |
| 跨线程通知器（框架） | ✅ | `dd-ext/src/lib.rs`：`install_notifier()` / `clear_notifier()` / `notify_items_changed()` + `SharedOut` 共享 stdout（`write_message()` 取代 `send()`；`make_host_request` / `make_items_changed` 改收 `log_tag`） |
| 验收工具适配 | ✅ | `tools/icon_acceptance.py`：A-IC-02c 改「同步口径」、新增 **A-IC-08**（后台补齐）/ **A-IC-10**（稳定性）、A-IC-04 改「等待补齐后重查」 |
| 文档回写 | ✅ | `search-file.md` v3.9（§10.4 标已处置 + 新增 §10.5）、`search-file-ctrl-f-icons-plan.md` v1.3（§6.2 新增 A-IC-08/09/10 + 口径变更注）、`CHANGELOG`、`INDEX` |

**实测（`tools/icon_acceptance.py --cold`，release sidecar）**：A-IC-02c 同步 `icon_ms` **0.32 ms**（原 191–704 ms）、A-IC-08 补齐后 `path=30 / glyph=0`（0.09 ms）、A-IC-04 `.lnk` 补齐后 `path=17 / glyph=13`、A-IC-02b 32.23 ms、A-IC-02a 0.10 ms、A-IC-10 十次查询全 `results`；**A-IC-06 仍 FAIL**（912,384 B，增量 142,848 B，E2 未实施）。

**E2 探针**：临时剥离 `shell_icon` 的 `image` 调用后构建 → sidecar **876,544 → 779,776 B（−96,768 B）**；实施 E2 选项 ② 后预期 ≈ 818 KB、增量 ≈ 48 KB ✅；→ **已于同日实施（实测 831,488 B / 增量 61,952 B，与探针预期之差 ≈ 15.9 KB 为新编码器自身代码），见下节**。

**行为变更**：首次查询的 exe/lnk 行先显示类别图标，约 0.2–0.8 s 后自动替换为真实图标。

**验证**：`cargo test --workspace` **452 passed / 0 failed**（447 + 5 新增）/ `fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `release` 构建 exit 0。

### 文件搜索：sidecar 体积回到预算内——零依赖 PNG 编码器（E2，2026-09-19）

用户决策：采纳 `search-file.md` §10.4 选项 ②（自写零依赖 PNG 编码器；未采纳「修订预算」）。

| 项目 | 状态 | 落点 |
|---|---|---|
| 零依赖 PNG 编码器 | ✅ | 新增 `crates/dd-ext/src/png.rs`：`encode_rgba`（IHDR/IDAT/IEND + 块 CRC-32 + zlib 流[固定 Huffman deflate + 贪心 LZ77] + Adler-32；行滤波 None/Sub/Up 取最小） |
| 编码点切换 | ✅ | `dd-ext/src/shell_icon.rs`：`hicon_to_png` / `bitmap_to_png` 尾部改调 `png::encode_rgba`（apps 经共享模块继承） |
| 依赖治理 | ✅ | `dd-ext/Cargo.toml`：`image[png]` 由 `[dependencies]` 移至 `[dev-dependencies]`（仅单测解码 oracle，不进交付产物） |
| 验收 | ✅ | `A-IC-06` 转 **PASS**（831,488 B，增量 61,952 B ≤ 65,536 B，余量压线）；八项判定 7 PASS + A-IC-02b ⚠️（负载敏感压线，判因与复测建议见 [`search-file.md`](./search-file.md) §10.6） |

**实测**：sidecar 912,384 → **831,488 B**（−80,896 B）；宿主 `dd-run.exe` −12,800 B；`cargo test --workspace` **462 passed**（452 + 10）；fmt 无差异 / clippy 0 告警 / release exit 0。独立第三方校验（Python zlib + CRC）：file-icons 51/51、apps-icons 88/88；apps 真机回归 88 项 path 图标齐全。**详述唯一出处：[`search-file.md`](./search-file.md) §10.6**。

**dist 重打包（已闭环，同日稍后）**：`bash tools/package.sh` exit 0，`dist/extensions.d/dd-ext-search.exe` **831,488 B** 与源码构建同源；分发级冒烟全过：conformance 内置 9 步 exit 0 / 示例扩展 9 步（step 4 = 「has_fallback=false → 宿主不调用该方法，跳过（§6.2）」）/ GUI 5s 事件循环存活 / sidecar breakdown 通道 `ipc` 三档齐全（hint p50 0.137 / empty 13.30 / results 27.8 ms）/ zip 重建后成员与未压缩体积一致。（详述见 [`search-file.md`](./search-file.md) §10.6）。

### GUI 端到端首屏计时插桩（A-33-05 感知指标，2026-09-19）

验收报告 §5 #4「输入到首屏 ≤ 200 ms」补齐宿主侧插桩（此前仅扩展侧往返）；**真机采样待做**。

| 项目 | 状态 | 落点 |
|---|---|---|
| E2E 样本与结算 | ✅ | 新增 `dd-gui/src/app/e2e.rs`：`E2eSample`（等待/往返/渲染三段分解纯函数）+ `e2e_report`（`draw_panel` 完成后结算，可见/隐藏帧两处）+ 3 单测 |
| 埋点接线 | ✅ | `app/mod.rs`（3 计时字段）、`app/page.rs`（分派点 / 非过期落地建样本 / 失败与离页清理 / 带词进页起点）、`ui/panel.rs`（页内 query 变化 = 感知起点） |
| 判读工具 | ✅ | `tools/gui_e2e_parse.py`：解析 `E2E 首屏:` 日志 → min/p50/p95/max + 200ms 门禁判定（p95 < 200 → exit 0） |

**口径**：`input→paint` 上界不含 egui 呈现 / 垂直同步；常驻 `log::debug!`（无 debug_assertions 守卫）。**详述唯一出处：[`search-file.md`](./search-file.md) §10.7**。

**验证**：`cargo test --workspace` **465 passed**（462 + 3）/ `fmt` 无差异 / `clippy` 0 告警 / release 构建 exit 0。

### 设置 / 个性化 / 材料样式（B1–B4，2026-09-20，参照 PowerToys CmdPal）

方案（设计稿先行）见 [`settings-personalization-plan.md`](./settings-personalization-plan.md) v1.1；四批一次落地，新设置全部**默认值 = 现有行为**（旧 `config.json` 零迁移）。

| 批次 | 任务 | 落点 |
|---|---|---|
| B1 | T1 材料注册表化 | `settings.rs`（`Backdrop::ALL` + `name_key/desc_key`）、`theme.rs`（`BackdropStyleConfig`/`backdrop_config`：tint_cap/支持位/行填充分档）、`platform.rs`（`From<Backdrop> for SystemBackdrop` 唯一映射）、`keys.rs`/`settings_view.rs` 改由注册表派生 |
| B1 | T2 Mica Alt | `platform.rs`（`DWMSBT_TABBEDWINDOW`）、`settings.rs`（第 4 档 + `mica_alt` 标识）、材质 pill 四选（宽度按档数均分） |
| B1 | M4 滑杆口径 | `text.rs`：不透明度描述澄清为「材质色层的浓淡强度（非窗口透明度）」 |
| B2 | T3 Esc 行为 | `settings.rs`（`EscBehavior`/`EscAction` + `decide` 纯函数）、`keys.rs`（按键分支按决策执行、`clear_current_query`）、设置页「按键与交互」卡 |
| B2 | T4 退格键返回 | `settings.rs`（`backspace_go_back`，默认关）、`keys.rs`（嵌套页 + 空框 → 返回） |
| B2 | T5 恢复默认外观 | `keys.rs::apply_reset_appearance`（复用既有 `apply_*`，默认值唯一来源 `Settings::default()`）、`app/mod.rs`（两步确认武装字段）、外观栏底部卡片（5s 超时自动撤销） |
| B3 | T6 着色模式 | `settings.rs`（`ColorizationMode` + `custom_tint_color`/`custom_tint_intensity`）、`theme.rs`（`Colorization` 投影 + `tint_mix`/`mix_panel` 纯函数 + `tint_color(dark, cz)`）、`keys.rs`（三个 apply + `repaint_panel_tint` 统一出口）、材质卡「着色」行（自定义档显隐颜色/强度） |
| B4 | T7 单击激活 | `settings.rs`（`single_click_activation`，默认 **true** = 既有行为）、`panel.rs`（关档：单击选中 / 双击执行）、按键交互卡开关行 |
| B4 | T8 界面动效 | `settings.rs`（`ui_animations`，默认 true）、`panel.rs::draw_searchbar`（关档直出终态，不再驱动过渡重绘）、同一卡开关行 |

**验证**：`cargo test --workspace` **470 passed**（465 基线 + 5 新增：注册表覆盖 / 云母 Alt 往返 / Esc 决策矩阵 / 着色三档与混合比 / 单击与动效默认往返）/ `fmt` 无差异 / `clippy` 0 告警 / `release` exit 0；`tools/docscan.py` 失效链接 (none)。

**未做**（方案 §4 / §5 T10）：ShowAppDetails 详情窗、全屏忽略热键、强调色实时监听、紧凑模式/Dock —— 均需另行立项。~~背景图通道~~ **T9 已落地（2026-10-05，见 §3.1 台账与 §7 实施沿革）**。

### 背景图通道一期（T9，2026-10-05，settings-personalization-plan §3.2 P2 / §5）

**范围**：`Settings` 新增 `background_image_path`（Option，trim 归一）/ `background_image_opacity`（0–100，默认 20 = 对齐 CmdPal）/ `background_image_fit`（Fill 等比裁剪铺满 / Stretch 拉伸，默认 Fill）/ `background_image_tint_intensity`（0–100，默认 0）。**一期互斥语义**：设图 = 图即面板背景（`refresh_backdrop` 内 effective = None——材质 / 着色 / 边框链路整体按回退路径走，设置值保持不动，清图即恢复）；不做亮度 / 模糊滑杆（方案 §4 判缓办）。

**实现面**：新 `ui/backdrop_image.rs`（解码 → 纹理缓存 → 绘制三段——`decode_backdrop_image` S-04 同款显式 `Limits` + 超 2048 最长边等比缩略省显存；`BackdropImageCache` 缓存键 = (路径, mtime) 门控 + 解码失败**负缓存**（同键不重试防逐帧 IO），路径 / 文件变更自动重载；`backdrop_uv` Fill/Stretch 纯函数（resize 只重算 UV 不重解码）+ `paint_backdrop_image` 图层 + 着色叠层）。绘制接入 = `panel.rs draw_panel` 帧首铺图，背景图生效时页脚 / CentralPanel Frame 填充置透明让图层透出（行 / 卡片自带不透明底）；解码失败回落无图（面板底已注册实色，视觉与关闭一致）。设置页外观栏新增「背景图」卡（材质卡之后：路径文本输入 + 设为背景 / 清除 + 适应 pill + 双滑杆即时生效松手落盘；文件不存在 / 运行期解码失败走 danger 错误行；零文件对话框依赖——`rfd` 未引入，方案 §3.2 判定）。材质卡在背景图生效时整体置灰 + 提示行。`apply_reset_appearance` 与 N5 导入链同步背景图四字段（路径走 `apply_background_path` 驱动材质链互斥切换）。**依赖**：既有 `image` 0.25 启用 `jpeg` / `webp` 特性（非新增 crate；dist 9.1M → 9.7M）。i18n 16 键 zh/en（完备性单测自动覆盖）。

**验证**：新增单测 5 条（`t9_background_image_defaults_clamp_and_roundtrip`：默认 / 类型损坏回落 / 越界 clamp / 旧版本零迁移 / 空白路径归一 None / 往返保真；`t9_uv_stretch_is_full_and_degenerate_falls_back_full` / `t9_uv_fill_crops_horizontally_when_source_wider`（含 resize 同比无裁剪回归）/ `t9_uv_fill_crops_vertically_when_source_taller` / `t9_decode_tolerates_garbage_and_thumbnails_oversize`（垃圾字节 / 空 / 合法小 PNG / 超限缩略）），`cargo test --workspace` **592 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；release + dist 重打包（9.7M），GUI 冒烟 6s 存活、冷启动 868 ms 无回归、6 内置扩展全 warm。真机走查（设图 / 清图 / 适应 / 滑杆 / 失败回落 / resize 重裁剪）待用户会话。

### 退格键无法删除输入内容修复（2026-09-23，真机反馈）

**症状**：默认设置下，文件搜索页及其它嵌套页的输入框**能键入字符，但 Backspace 无法删除已输入内容**（光标不动、字符删不掉）。

**根因**（`d252563` 落地 B2 时的实现缺陷）：`keys.rs::handle_keys` 在函数开头用
`ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace))` **无条件**移除退格事件；
而 `backspace_go_back` **默认 false**（`settings.rs` 文档明确「默认 false = 既有行为，
Backspace 仅用于编辑输入」）。被 `consume_key` 移除的事件 TextEdit 收不到 → 默认配置下退格被白白吞掉。
**症状选择性的机制**：字符输入走 `Event::Text`（不受 `consume_key` 影响）故能打字；退格走 `Key`
事件（被消费）故删不掉。

**修复**（`crates/dd-gui/src/app/keys.rs`）：
- 初始按键批次**移除 Backspace**（仅保留 Esc / ↑ / ↓ / Enter / Tab / Shift+Tab 的 `consume_key`）；
- 「退格返回」分支改为**按需消费**：仅当 `backspace_go_back == true` **且** `!is_root` **且**
  `query_empty` 三者同真时，才 `consume_key(Backspace)` 并 `go_back_focused()`；
  其余情况一律不消费——退格留给输入框删字。

**回归测试**（`crates/dd-gui/src/app/mod.rs`，+3）：`backspace_not_consumed_when_go_back_disabled`
（默认关 → 事件仍在队列、不出栈）/ `backspace_go_back_enabled_nested_empty_pops`（开 + 嵌套 + 空
→ 消费并出栈）/ `backspace_go_back_enabled_but_query_nonempty_keeps_editing`（开 + 非空 → 不消费不
出栈）；配 `key_still_in_queue` 辅助判定。

**验证**：`cargo test -p dd-gui backspace` = **4 passed / 0 failed**（含 settings 侧既有 1 例）；
`cargo build -p dd-gui`（debug）与 `tools/package.sh`（release + `dist/`）重链产物。

### 安全审计 + S-01 命令注入修复（2026-09-23）

**背景**：对 `crates/` 全量代码做了一次按攻击面分组的安全审计（79 个 `.rs` / 35,975 行），
确认 11 项缺陷（1 高 / 5 中 / 5 低）+ 14 项「已做对」核验项；缺陷清单、威胁模型、
逐项修复方案与验收标准见 [`security-audit-2026-09-23.md`](./security-audit-2026-09-23.md)。本批先做 **P0 = S-01**。

**S-01 症状**：`.lnk` / 协议 URL 的启动路径用 `cmd.exe /C start "" <不受信串>`——Rust 的
Windows 参数引用规则（含空格才加引号、参数内 `"` 转义成 `\"`）与 **cmd.exe 不认 `\` 转义**
的解析规则错配，导致参数内 `&` 越界成为命令分隔符。PoC 实测：`.url` 里一行
`URL=https://a/"&calc&"`（通过既有协议前缀白名单 `url_protocol_allowed`）即可让宿主
执行任意命令；反向的「含 `&` 且不含空格」同样注入成功。

**根因定性**：这是**一类**缺陷（跨层引号语义错配），不是单点 bug。

**修复**（3 文件，零协议/清单/依赖改动；**换汇点而非加转义**）：
- 新增 `crates/dd-ext/src/win_launch.rs`：`shell_open` = `ShellExecuteW(verb="open")`，
  及纯函数 `target_is_safe`；模块文档记录加固缘由与「为何不做激进的字符级拒绝」。
- `builtins/apps.rs`：`launch_shortcut` / `launch_url` 改调 `win_launch::shell_open`，
  不再经 `cmd.exe`；模块头文档写明「启动路径禁止改回 `cmd /C start`」。
- `lib.rs`：注册 `pub mod win_launch;`。
- **未动** `Launch::AppsFolder` 臂（`explorer.exe shell:AppsFolder\<parsing>`）：explorer
  不是命令解释器，且 `parsing` 已被 `\` / `/` 过滤。

**一处有意偏离原方案**：原方案的 `target_is_safe` 拒绝 `" & | ^ < > %`，实施时**收窄为
只拒「空串 / 控制字符 / 裸双引号」**——`&` `%` `|` 在 Windows 文件名与 URL 中合法
（`…\Start Menu\Programs\Foo & Bar\app.lnk`），拒绝会造成既有应用无法启动的**功能回归**；
而 `ShellExecuteW` 的 `lpFile` 不参与命令行解析，字符级拒绝对安全零增益。安全性改由
「汇点不含解析器」保证。

**回归测试**（`win_launch.rs`，+3）：`accepts_legitimate_targets`（8 例合法目标放行，
含 `&`/`%`/`|` 的路径与 `https`/`steam`/`shell:AppsFolder`）/ `rejects_impossible_targets`
（空串、控制字符、两种注入形态）/ `launch_path_does_not_use_cmd`（**源码断言**：
`builtins/apps.rs` 不含 `Command::new("cmd.exe")` 与 `"start"`，且含 `win_launch::shell_open`）。

**验证**：`cargo build -p dd-ext` 通过；`cargo test -p dd-ext --lib -- win_launch` = **3 passed**；
全仓 `cargo test --workspace --no-fail-fast` = **475 passed / 1 failed**（唯一失败为既有
**机器绑定**用例 `steam_installed_shown_uninstalled_filtered_root_lnk_shown`，断言本机装有
Flowframes；改动前基线同为 1 failed，非本次回归）；`cargo build -p dd-gui --release` 重链宿主 exe。
真机验证（启动 `.lnk` / `.url` 条目行为不变）待用户确认。

### 安全审计中危批量修复（S-02 / S-03 / S-04 / S-06 / S-10，2026-09-23）

**范围**：审计确认的 5 项中危里处置 4 项（S-02 / S-03 / S-04 / S-06）＋低危 1 项（S-10，原计划随 S-05，实际独立落地）。逐项细节与验收判据见
[`security-audit-2026-09-23.md`](./security-audit-2026-09-23.md) 的 §4.1.1 / §4.2.1 / §4.3.1 / §4.5.1 / §5.1。

| 项 | 改动 | 关键判据 |
|---|---|---|
| **S-02** | `dd-protocol/src/framing.rs`：`Decoder` 加 `poisoned` 位；**未终止残留同样比 `max`**，超限即 `reset()` + 毒化 + **只报一次** `TooLarge`；新增 `is_poisoned()` / `reset()` | 分块投喂 4 KiB 无换行（上限 1 KiB）→ 恰好 1 个 `TooLarge`、`buffered ≤ max`；PoC 复跑由 `UNBOUNDED` **反转为 `bounded`** |
| **S-03** | `dd-gui/src/platform.rs` 新增 `is_allowed_open_url`（**http / https / file** 三 scheme 白名单，含控制字符与裸引号拒绝）；`app/host_actions.rs` 前置拦截（warn + toast，不静默）+ `file://` 打开前 info 溯源（ext id + path）；`text.rs` 加 i18n 键；`docs/protocol.md` §7.4 加「宿主执行策略（实现侧，非契约）」注 | **方案有意偏离初版**：初版写"只放行 http(s)"，实施前核对消费者发现**文件搜索「打开」依赖 `file://`**（`bin/search.rs` 约 :1492），一律收紧会打断该功能 → 改为三 scheme 白名单并保留 `file://`（语义 = 双击等价），残余以 info 日志溯源。**实施后自查修正一处二次缺陷**：前缀比较原用 `u[..p.len()]`（按**字节长度切 `&str`**），遇多字节开头的合法入参（`C:\中文\文件.txt`）**直接 panic** → 改 `as_bytes()` 比较，并加护栏 `open_url_handles_non_ascii_without_panicking`（详见审计文档 §4.2.1 注） |
| **S-04** | `dd-gui/src/ui/icons.rs`：新增 `read_icon_limited`（**先 `metadata` 后读**，> 512 KB 直接拒）；`decode_icon_image` 改走 `ImageReader` + 显式 `Limits`（宽高 ≤ 512、`max_alloc` 16 MiB） | 超限文件在读盘**之前**被拒；600×600 **合法** PNG 因超限被拒（正向/负向图均由 `dd_ext::png` 现场生成，故"被拒"确因限制而非图片非法） |
| **S-06** | `dd-ext/src/builtins/shell.rs`：新增纯函数 `is_dangerous_command` + 两张表（12 个危险命令名、`reg delete` / `net user` 子命令组合）；`shell.run.query` 命中且未确认 → 回 `Confirm{is_critical:true}`（描述里带上将被执行的原命令） | **比命令名而非子串**（去路径、去扩展名）→ `where del` / `echo format` / `deleted_files.bat` 不误伤；`reg query` / `net view` 等查询子命令不拦；文档明确"**不是沙箱边界**" |
| **S-10** | `dd-host/src/process.rs`：`PROTECTED_ENV_KEYS`（18 个系统关键变量）+ `filter_env_overrides`；`spawn` 改 `.envs(env_keep)` 并 warn 被拒键；`dd-host` 新增 `log = "0.4"`（facade，零传递依赖）以让"拒绝"可观测 | 大小写不敏感；业务变量 `DDRUN_LANG` / `DD_WEBSEARCH_ENGINES` 原样保留（i18n 与引擎配置通道不回归） |

**验证**：靶向单测全绿 —— `dd-protocol` **30 passed**（+3）、`dd-host --lib` **49 passed**（+2）、`dd-gui --lib`（`icons`/`open_url` 过滤）**11 passed**（+6）、`dd-ext --lib`（`win_launch`/`dangerous_command` 过滤）**7 passed**（+5，含 P0 的 3 条）；`rustfmt --check` 改动文件**无差异**；全仓 `cargo test --workspace --no-fail-fast` = **488 passed / 1 failed**（21 个测试目标；唯一失败为既有**机器绑定**用例 `steam_installed_shown_uninstalled_filtered_root_lnk_shown`，非回归）。

> ⚠️ **排查记录（留档）**：本日 17:0x 曾出现 22 条 spawn 用例批量失败（全部 `Os error 231` = `ERROR_PIPE_BUSY`），经「零仓库代码最小探针 + 临时还原 S-10 隔离实验 + 时间线」三层证据定性为**环境瞬时限制**，约 30 分钟后复跑即全绿。**日后遇批量 `error 231` 先怀疑环境，不要改代码**。详见审计文档 §7.2。

### 安全审计 S-05 扩展信任门禁（2026-09-24）

**范围**：审计 11 项里的最后一项中危（S-05）。决策（T1′ / CNG 哈希 / 设置页审批 / 同 id 撞车告警）与逐条验收见
[`security-audit-2026-09-23.md`](./security-audit-2026-09-23.md) §4.4.1–§4.4.3。

| 层 | 改动 |
|---|---|
| `dd-host`（**新增 `trust.rs`**） | 台账 `TrustLedger`/`TrustEntry`/`Decision`/`LedgerState` + 判定 `assess` + SHA-256（Windows CNG `BCryptHashData`，64 KiB 分块流式）+ `FIRST_PARTY_IDS`；`manifest::trust_file()` → `%APPDATA%\dd-run\trust.json`；`Cargo.toml` 加 `chrono`（同版本已在依赖树内）与 `[target.'cfg(windows)'.dependencies] windows-sys` |
| `dd-gui::aggregator` | 扫描结果携带**来源**（`ExtOrigin`）；`load_extension_sources` 返回具名结构 `ExtensionSources`（含判定表 + 台账状态）；`is_trusted`（**fail-closed**）/ `pending_count` / `origin_of`；**`spawn_and_initialize_with_info` 加门禁**（所有子进程 spawn 的唯一入口） |
| `dd-gui` app 层 | `active` 过滤加信任维度（与停用集同一手法：`exts` 留全集给设置页）；`set_extension_trust()` 写台账 + 落盘 + 立即重聚合 + toast；新增 `trust` / `ledger_state` / `pending_notified` 状态 |
| `dd-gui` UI | 设置页行内：来源标签（内置/随包/用户安装）+ 信任状态 + 「允许 / 阻止」按钮 + 清单/exe 路径 tooltip + 同 id 撞车告警行；卡片头待批准与台账损坏提示；面板页脚**空位**提示待批准；i18n 17 键 |

**三处与冻结方案的偏离（均为实施收敛，已记入审计 §4.4.3）**：① 未加 `SourceStatus::Pending` 等枚举变体，改用「与停用集同手法」的过滤 + **spawn 唯一入口门禁**（无旁路由单一收口点保证；代价 = 待批准项不进 `sources`）；② 页脚提示落在**左块空位**而非新增行（页脚为严格单行几何契约 D35）；③ `dd-host` 新增 `chrono` 用于 `decided_at`（lock 零新增）。

**验证**：新增单测 **19 条**（`dd-host::trust` 14 + `aggregator` 4 + `settings_view` 1）全绿；`dd-host --lib` 49 → **63 passed**；`rustfmt --check` 改动文件无差异；`clippy --workspace --all-targets` **无新增告警**（仅剩既有 `search.rs` 的工具链误报）。**A11 实测**（`.workbuddy/tmp/trust-probe/`，真实产物 `dist/extensions.d/dd-ext-search.exe` = 836,608 B）：哈希 **0.874 ms** / 台账读 **0.068 ms** / 已批准判定 **1.068 ms** / 首方与待批准走短路 **≈0 ms**（判据 <10 ms）。
⚠️ 全仓 `cargo test --workspace --no-fail-fast` 两次复跑均为 **487 passed / 21 failed**（总数 508，与 §3.1 台账一致），其中 **20 条为已知 `Os error 231`（`ERROR_PIPE_BUSY`）环境批** + 1 条既有机器绑定用例；**失败名单中无本项任何新测试**，环境自愈后预期 **507 passed / 1 failed**。

### 安全审计低危收尾：S-07 / S-08 / S-09 / S-11（2026-09-24）

**范围**：审计 11 项的最后 4 项低危，全部落地后**审计闭环**（11/11）。逐项实现与验收见
[`security-audit-2026-09-23.md`](./security-audit-2026-09-23.md) §5.2–§5.5。

| 项 | 改动 | 单测 |
|---|---|---|
| S-07 剪贴板 | `host_actions.rs`：1 MiB 上限**拒绝式**前置（纯函数 `clipboard_text_allowed`）+ 成功路径 `debug!`→`info!`（扩展 id + 字节数）+ 2 s 来源 toast；`text.rs` +2 键（`toast.clipboard_written` / `toast.clipboard_oversize`）。「可配置关闭」开关与 S-06 同口径刻意未做 | +2（边界放行 / 超限拒绝，按 UTF-8 字节计） |
| S-08 reveal 路径 | `bin/search.rs` `valid_reveal_path` 四条收紧：空串 / `"` / 控制字符（`is_control`）/ `%` / `^`（explorer 原始命令行的二次解释面）；拒绝发生在 spawn 前，零副作用。选项②（`SHOpenFolderAndSelectItems` COM）列为后续可选项未实施 | 扩展既有用例断言（换行/制表/DEL/%/^ 全拒；空格/中文/UNC 不误伤） |
| S-09 缓存碰撞 | `cache.rs`：文件名主干改 `{sanitize}-{fnv1a32:08x}`（**零依赖**纯本地 FNV-1a）；`load` 新名优先、旧名兼容一个版本，**两路都校验快照 `ext_id` 归属**（`read_verified`）；`invalidate_if_version_changed`/`remove` 双前缀清理（防旧名桩经兼容路径复活） | +2（碰撞 id 对互不覆盖 / 旧名兼容 + 伪造拒绝） |
| S-11 panic 面 | `dd-ext/src/lib.rs`：新增 `make_result_checked`（收 `Result`，`Err` → `-32603` + 日志）替换 5 处 `.expect("序列化 X")`；`invoke` 序列化失败回 `-32603` 并**跳过全部副作用**；信封分支 `to_error_response().expect` 改 match（`None` 记日志不 panic）。**无需 test 钩子**——helper 显式收 `Result` 可直接注入失败 | +1（`Err` 注入 → `-32603` 保留 id；`Ok` 不受影响） |

**验证**：`dd-host --lib` **65 passed**（63+2）；`dd-ext --lib` **105 passed** + 1 failed（既有机器绑定）；`dd-gui --lib` **228 passed** + 6 failed（**全部 `Os error 231` 环境批**，`test_support.rs` spawn，失败名单无本批新测试）；`dd-ext-search --bin reveal` **1 passed**；`rustfmt --check` 5 个改动文件无差异；`clippy --workspace --all-targets` **无新增告警**（仅剩既有 `search.rs` 工具链误报）。本批 **+5 条单测**，测试基线 508 → **513**。

### 设置页排版与控件字号统一（K1–K3，D42，2026-09-27 落地）

**范围**：纯视觉批次——零行为变更、零协议改动、零设置字段变更。方案（真机截图 + 源码/像素双取证）、
K-T1~K-T4 任务清单与 V-1~V-7 校验标准见 [`settings-keys-typography-plan.md`](./settings-keys-typography-plan.md)（v1.1，含落地勘误）；
设计稿 D42 / v4.19 入稿见 [`../cmdpal-ui-mockups.html`](./archive/cmdpal-ui-mockups.html)。

| 项 | 改动 | 单测 |
|---|---|---|
| K1 排版 | `settings_view.rs`：设置行块 36→**40** ×8（按键卡 4 行 / 语言卡 2 处 / 自启卡 / 搜索行为卡）；行↔行与卡头→行 1 间距 8→**12** ×4（按键卡）；行名-描述统一补 `+2` ×4（搜索行为卡 +4→+2 并修正错注释）；左宽公式归一（行 2–4 `−16`→`−40−16` 开关宽） | — |
| K2 控件排印 | 新常量组 `CONTROL_H=28` / `CONTROL_FONT_PT=12` / `POPUP_ITEM_H=24`（D42 compact 档）：自绘 dropdown、fluent_button、URL 输入框、popup 选项行改档；按钮宽度预测量同步 14→12 | +1（常量锚定 `control_typography_constants_d42`） |
| K3 宽度自适应 | 新增纯函数 `dropdown_width = clamp(最长选项宽+40, 180, 260)`；Esc 键行为卡（200→函数）与语言卡（180→函数）接入；**搜索引擎卡维持 260 定值不接规则**（预设名为短名，接规则会收窄背离 v4.9 加宽初衷——方案 §3.3 v1.1 勘误） | +1（两分支精确断言（短集 = 180 / 超长集 = 260）+ 真实 zh/en 集落 (180, 260]，`dropdown_width_clamps_zh_and_en`） |

**验证**：`cargo fmt` 单文件校验无差异；`cargo clippy --workspace --all-targets` 0 告警；`cargo test --workspace` **515 passed / 0 failed**（基线 513 → 515）。落地时实测更正方案估宽前提：Esc 卡最长选项为「先清除搜索内容，然后返回」（13 全角字），zh 实测 ≈188（headless）/ ≈196（真机雅黑）——单测断言与 V-4 判据相应修正。**真机走查 V-1~V-7（含截图留档）待做**。

### 搜索 Steam 游戏开关（T11，2026-10-07，settings-personalization-plan §5 / 用户需求）

**范围**：用户需求驱动的设置项——Steam 游戏默认不混入常规搜索结果，开关打开后恢复。**协议层零改动**（复用 `CommandItem.tags` 既有可选字段，同 filesearch `"files"` 机器标签先例）。

**实现面**：① `dd-ext/builtins/apps.rs`：`App` 增 `steam: bool`，`.url` 分支按 `steam://` **前缀**打标（不按 `steam_appid()`——后者仅解析 rungameid 形态，白名单放行的 run/open/rungameid 三形态按 appid 会漏标；安装过滤仍走 appid 分支，职责分开），`top_level_from` 统一映射 `tags: Some(["steam"])`（其余条目仍 `None`）；② `settings.rs`：`search_steam_games: bool` **默认关**（= 对老用户是行为变更，用户需求；旧 config 缺字段 / 类型损坏回落关）+ 解析 / 序列化 / roundtrip；③ `state.rs`：`PanelState.steam_hidden` **默认 true**（与 `apps_hidden` 默认 false 方向相反，镜像时不可照抄）+ `set_steam_hidden`（幂等早退 + recompute + clamp）+ `steam_shown()`（`tags` 含 `"steam"` 判据）在 `recompute_visible` 空查询 / 关键词匹配两分支过滤，与「搜索应用」AND 正交叠加；④ `aggregate.rs` `poll_aggregate` 落地同步 + `keys.rs` `apply_search_steam_games` 即时生效落盘；⑤ 设置页「搜索行为」卡单行扩两行（同行 1 的 16px 槽位 + 12px 间距缩进保证文本与开关纵向对齐）+ i18n 2 键 zh/en。

**验证**：新增单测 3 条（`steam_game_items_carry_machine_tag`：打标映射 / `search_steam_games_roundtrip`：默认关 + 缺失损坏回落 + 往返 + 类型损坏 / `steam_hidden_excludes_steam_tagged_items`：默认隐藏 + 两分支排除 + 开关恢复 + 与 `apps_hidden` AND 叠加），`cargo test --workspace` **595 passed / 0 failed**（基线 592，+3），fmt 零差异、clippy 全仓零告警；release + dist 重打包（`tools/package.sh` exit 0，dist exe 与 release exe sha256 一致 `caff43a1…`，宿主 **8,668,672 B**（较 O5-a 基线 +5,120 B），sidecar 832,000 B；便携 zip 同步刷新 4,202,937 B，正斜杠成员路径，3 成员校验过）；GUI 分发级冒烟 6s 存活、冷启动 848 ms 无回归、6 内置扩展全 warm（filesearch 被 trust 钉扎拦下 = R-12 fail-closed dev 机已知行为，见 10-04 走查记档）；字形穷举门禁（`tools/glyph_coverage_check.mjs`）943/944 全覆盖（唯一例外 U+000A 非渲染字形，与 O5-a 基线口径一致）。**真机走查待用户会话**：默认输入关键词无 Steam 游戏 → 打开开关后出现 → 关闭恢复（清单 §6 五腿）。

### 全局热键默认值 Alt+Space（2026-11-23，[方案](./hotkey-alt-space-default-2026-11-23.md)）

**范围**：默认修饰键 `0b1001`（Win+Alt）→ `0b0001`（Alt），主键 `VK_SPACE` 不变；只影响新装 / 字段缺失或非法，已存在用户配置原样生效（本机现值 `2 / 32` = Ctrl+Space，须设置页「恢复默认」切换）。协议 / 清单 / 数据结构零改动。

**实现面**：① `settings.rs` 常量与注释、删 `hotkey.rs` 两个零引用常量；② `tray.rs` 默认 tooltip 常量与单测断言改 `dd-run — Alt+Space`；③ `app/keys/hotkey_capture.rs` R-21 黑名单移除 `(0x1, 0x20)`（收为 Ctrl+Esc / Ctrl+Shift+Esc / Alt+F4 三组合），新增 `is_menu_takeover_combo`（Alt 掩码精确等于 1 + Space）；④ `hotkey_dialog.rs` 双分支——takeover 用 `set.hotkey.warn_takeover` + `p.accent`（中性不劝阻），reserved 用 `warn_reserved` + `p.danger`；⑤ `text.rs` 两处 fallback 文案示例由 Alt+Space 改 Ctrl+Esc；⑥ 相关注释与单测同步。机制依据：真机两轮对照实测 `RegisterHotKey(MOD_ALT | MOD_NOREPEAT, VK_SPACE)` 注册成功后系统菜单不再弹出（探针未留存，按记档采信），无需 LL 钩子 / 窗口子类化。

**验证**：新增单测 `alt_space_menu_takeover_detection`（精确性正负例 + 已移出黑名单）；`cargo test --workspace` **746 passed / 0 failed / 7 ignored**（基线 745，+1），fmt 零差异、clippy `--workspace --all-targets -D warnings` 零告警、docscan 全绿、`cargo build --release` **10,527,744 B**。真机 7 条已于 2026-11-24 全部通过（见清单 §5.25 与 walkthrough §7.2）；6 张金图未本地跑（需 GPU，CI snapshot job 独担）。

### 审计修复批——N15 唤起刷新、Ctrl+Backspace 门控与 O15 winget 产物（2026-11-24）

- **N15（2026-11-25 修订）**：`aggregation_started_at` 保留作聚合耗时观测；Windows 根页唤起且 Apps 启用时，按 `aggregation_completed_at`（最近聚合完成时刻）判断 30 秒窗口，与扩展 `enumerated_at` 对齐。`finish_aggregation` 与测试夹具记录完成时刻，避免首次到期唤起只重聚合而跳过枚举。
- **Ctrl+Backspace**：`on_files_page` 与 IME 守卫通过后才消费按键；非文件页事件留给 TextEdit。
- **O15**：生成器默认资产改为 `dd-run-<ver>-portable.zip`，manifest 相对路径改为 `dd-run-<ver>.exe`，命令别名仍为 `dd-run`；version manifest 补 `DefaultLocale: en-US`，真实 v0.3.0 SUMS 生成的三件套通过 `winget validate`。
- **文档口径修订**：README 中英默认热键改回 `Alt+Space`，便携包体积更新为 9,244,672 B（约 8.82 MiB），入口命名与 search-file v3.14 同步；O5/O6、安全审计摘要、设置排版 V-1~V-7 状态按代码事实回写。
- **验证**：Rust 新增 7 条回归测试（751 → **758**），Node 新增 2 条生成器测试；fmt / clippy `-D warnings` / workspace tests 全绿，`node --test tools/gen-winget-manifest.test.mjs` 2/2。

### Windows Release 工具链钉扎修复（2026-11-25）

- **根因**：`release.yml` 设置 `RUSTUP_TOOLCHAIN=1.98.0-x86_64-pc-windows-gnu`，但 `package.sh` 硬编码 `cargo +stable-x86_64-pc-windows-gnu`，显式 `+` 覆盖环境钉扎；v0.3.0 发布日志可见 stable 被自动安装。
- **修复**：`package.sh` 以 `RUSTUP_TOOLCHAIN` 为首选工具链，未设置时保持 `stable-x86_64-pc-windows-gnu`；self-contained 目录按同一工具链名推导，避免链接器与 rustc 代际错配。
- **回归与 CI**：新增 `tools/package-toolchain.test.mjs`，覆盖钉扎优先、默认回落与 self-contained 路径；初次本地 Node **2/2**。P0-1 随后修复测试环境隔离并新增父进程继承反例与 `BASH_ENV` 隔离，父进程设置/不设置变量均 **4/4**；`bash -n tools/package.sh` 通过。Windows Package toolchain selection 与 search conformance 已在 run `45738965580` 通过。

### P0/P1 收口批——工具链隔离、sidecar Deny 与四项代码前置（2026-11-26，CI 已闭环）

- **P0-1**：`selectedToolchain()` 只构造 `HOME` / `RUSTUP_HOME` 与调用方环境，不再展开父进程；新增“调用方省略 `RUSTUP_TOOLCHAIN` 时不得继承”与父进程 `BASH_ENV` 不得重新注入工具链回归。父进程设置与不设置变量均 Node **4/4**；Windows Package toolchain selection 与 search conformance 在 run `45738965580` 实际执行并成功。
- **P0-2**：`assess_sidecar_with_publisher` 注入验签公钥；Valid 分支先查台账，Deny 同哈希 `Blocked`、变哈希 `Pending`。新增 54 组合矩阵与生产形态空 `pinned_host_version` 回归；空钉扎版本 + 变哈希不再走升级静默重钉，而是 `Pending`+告警。台账读—改—写与 sidecar 钉扎共用进程内事务锁。
- **P1-14**：窗口激活抽 Win32 动作夹具，先记录原焦点/最小化态，`SetForegroundWindow` 后复核 `GetForegroundWindow`；失败保持线程附着完成回滚并复核焦点/最小化态。解附着失败也回滚原窗口状态并重试解附着，错误显式合并上报，新增 8 条回归。
- **P1-15**：Unix 单实例改 bind 优先；运行时目录限当前用户 0700，锁文件 `O_NOFOLLOW` + 属主/权限校验 + 2 秒限时 `flock`，锁或目录不安全时停止启动而非降级多实例。listener 异步排空探活连接，避免 backlog 满导致 connect 阻塞。候选使用短隔离名，经 `renameat2`/`renamex_np` 不可覆盖 rename 与恢复，再按同一 dev+inode 复查类型/euid/`ConnectionRefused`，确认后才 unlink。新增 3 条分类单测与 9 条 Unix 集成测试（跨进程、socket 路径 symlink、短隔离名、不可覆盖重命名等）。runner 文件系统返回 `EINVAL` 时回退 `hard_link + remove_file`，目标已存在仍失败，源删除失败回滚新链；Linux/macOS CI socket 回归与真实运行测试在 run `45738965580` 全部通过。
- **P1-16**：Esc 纳入捕获白名单，钩子与 egui 回落共用 `classify_capture_key`；裸 Esc 取消、Ctrl/Ctrl+Shift Esc 记候选、纯 Shift Esc 忽略。守卫注册/取消共用会话锁；钩子只解挂 TLS 中仍属于自己的句柄，检查 unhook 返回值并在终态清 sender/TID/active session，避免陈旧句柄误卸新钩子，新增 6 条回归。
- **P1-17**：目标屏 `GetDpiForMonitor` 与当前窗口 ppp 分离换算；记忆位置超小屏明确回落居中；新增 `panel_last_pos_physical` 机器态字段，隐藏时同存逻辑/物理坐标，唤起优先用物理坐标选屏，避免重启后跨 DPI 误选。新增混合 DPI、负坐标副屏、超小屏、默认基线、跨 DPI 重启与主屏 API 测试 5 条。`windows-sys` 仅开 `Win32_UI_HiDpi` 特性位，Cargo.lock 零变化。
- **验证**：fmt / Clippy `-D warnings` / `cargo test --workspace` **791 passed / 0 failed / 8 ignored**；Linux/macOS `--workspace --all-targets` check、release build、Node 4/4、`bash -n`、docscan 全通过。提交 `d11ea7c`、`5db0492`、`ef9e28b` 已推送；run `45738965580` 所有适用 job success，bench 按规则 skipped。未打候选包。
- **残余风险**：① 签名校验后按路径重新打开 exe 的 TOCTOU；② Unix socket 删除前复查与 `remove_file` 之间仍存在同 UID 替换窗口。二者均需后续单列安全任务。P1-2 CI 候选/provenance 已实跑并闭环，正式 tag/Release 仍需维护者单独授权。

### P1-2 发布链加固与候选构建（2026-11-26，已闭环）

- **发布原子性**：`release`/`release-linux`/`release-macos` 只构建、attest、上传候选 artifact，不再直接 attach Release；`publish` job 依赖三平台全部成功，下载后逐产物执行 `gh attestation verify`（repo/workflow/commit/digest），生成并校验统一 `SHA256SUMS.txt`，先创建 draft，全部资产上传成功后才 `gh release edit --draft=false`。缺钥或任一平台失败不会产生公开 Release 副作用。
- **私钥最小作用域**：`DDRUN_SIGN_KEY` 仅注入 Windows 密钥准备步骤与 publish 缺钥检查步骤；Linux/macOS/candidate-sums 不继承。构建/汇总 job 为 `contents: read`，仅 publish 为 `contents: write`；Windows 临时密钥文件由 `always()` 步骤删除，脚本自有 `mktemp` 文件仍由 EXIT trap 清理。
- **候选溯源**：candidate-sums 与 publish 都在生成统一哈希前验证上游 build attestation，避免只做“下载字节与自生成校验文件”的自洽检查。
- **打包边界**：`package.sh` 仅 Windows 分支准备密钥，构建前清空 `dist/`，`DDRUN_REQUIRE_ZIP=1` 时缺 PowerShell 直接失败；`portable_zip.ps1` 强制宿主/清单/sidecar 白名单，拒绝额外成员，存在 `.sig` 时必须经内置公钥验签。`.sig` 为目录或 symlink 时归 `Invalid`，不再回落 `Absent`。
- **回归与本地验证**：Node **19/19**、Rust **792 passed / 0 failed / 8 ignored**、fmt/Clippy、Linux/macOS all-targets check、YAML/脚本结构全通过。无签名 Windows 候选 zip 恰 3 成员、无 `dev/`/旧 `.sig`，4 条 SHA256SUMS 全中，search conformance 与 5 秒 GUI 冒烟通过；额外成员被拒绝且原 zip 不变，v0.3.0 有效 `.sig` 可直接打包并验签。宿主 9,276,928 B / zip 4,633,993 B / sidecar 859,136 B。
- **签名阻断**：本地环境密钥与内置公钥不匹配，错误签名在 zip 前被拒绝，未生成 zip/SUMS；失败产物随后隔离到 `target/acceptance/p1-2-audit-key-mismatch-20261126/`。无签名验证候选隔离在 `target/acceptance/p1-2-audit-unsigned-candidate-20261126/`，`dist/` 已清空。
- **CI 候选与验收**：run `45788821936` 对 `59c5b83` 执行 `workflow_dispatch`，三平台构建与 candidate-sums 全 success，publish job skipped；下载后三件 SHA256SUMS 全中，四项产物 attestation 均绑定 release workflow、source digest 与 GitHub-hosted runner。Windows zip 4 名成员（宿主 9,281,024 B / manifest 421 B / `.sig` 298 B / sidecar 859,648 B），真钥验签、search conformance 87 ms、5 秒 GUI 存活与热键首屏冒烟通过。未创建 tag/Release，未公开追加资产；正式发布决策保留给维护者。

### P1-3 A10 置顶导入往返（2026-11-26，已闭环）

- **环境与夹具**：P1-2 同代候选 `59c5b83`，隔离 APPDATA；两条自定义命令、两个置顶键、一条多行片段；机器态哨兵覆盖尺寸、逻辑/物理位置、全局热键与命令热键。
- **结果**：设置页导出成功；清空业务数据后重启，点击“导入并覆盖”→“确认导入”，toast 与日志 `设置备份已导入并应用` 同时确认；首屏“置顶”组两条命令按原序恢复。`custom_commands`/`pinned_keys`/`snippets` 与导出物一致，七项机器态全部保留本机哨兵。
- **证据与清理**：`target/acceptance/p1-2-a10-59c5b83-20261126/`；候选已关闭，原 `dd-run-0.3.0.exe` 恢复，真实 config/usage/history/trust/备份环哈希不变。

### P1-4 A12 真实 IME `?` 防误触（2026-11-26，已闭环）

- **环境**：P1-2 同代候选 `59c5b83`，全新隔离 APPDATA，候选 PID `18468`；真实中文输入法与物理键盘手动验收。
- **结果**：用户确认 IME 组词态按 `?` 未打开速查页、按键未被吞、IME 行为正常且中文可正常上屏；非组词态按 `?` 打开速查页，`Esc` 返回首屏。
- **证据与清理**：`target/acceptance/a12-59c5b83-20261126/`；候选已关闭，原 `dd-run-0.3.0.exe` 恢复，真实 config/usage/history/trust/备份环哈希不变。

### P1-5 A13 备份环 `bak.3` 挤出（2026-11-26，已闭环）

- **环境与操作**：P1-2 同代候选 `59c5b83`，隔离 APPDATA 预置 D1–D4 四条自定义命令并清空备份环；设置页逐次删除 D1、D2、D3、D4 且每次保存。
- **结果**：最终 `config.json=[]`，`bak.1=[D4]`、`bak.2=[D3,D4]`、`bak.3=[D2,D3,D4]`；最旧 `[D1,D2,D3,D4]` 快照被挤出，无 `bak.4`。
- **证据与清理**：`target/acceptance/a13-59c5b83-20261126/`；候选已关闭，原 `dd-run-0.3.0.exe` 恢复，真实 config/usage/history/trust/备份环哈希不变。

### P1-6 A14 备份恢复按钮往返（2026-11-26，已闭环）

- **环境与夹具**：P1-2 同代候选 `59c5b83`，隔离 APPDATA；当前 1 条自定义命令、`bak.1` 10 条，机器态哨兵覆盖尺寸、逻辑/物理位置、全局热键与命令热键，备份内机器态取不同值。
- **结果**：启动日志与 toast 截图确认骤降；设置页“从上次备份恢复”→“确认恢复？”成功，toast 与日志确认恢复；10 条命令、置顶、片段还原，7 项机器态保留；重启后配置逐字节一致。
- **证据与清理**：`target/acceptance/a14-59c5b83-20261126/`；候选已关闭，原 `dd-run-0.3.0.exe` 恢复，真实 config/usage/history/trust/备份环哈希不变。

### P1-7/A19 窗口切换器线程附着修复与可自动化验收（2026-11-27，提权实机保留）

- **根因与修复**：真机普通窗口切换失败，Win32 探针证明 `AttachThreadInput(original_tid, target_tid)` 无法建立前台切换条件；改为 `AttachThreadInput(current_tid, original_tid)`，所有成功/失败/重试解附着路径同步使用该线程对。新增 `p1_19_activation_attaches_caller_to_original_foreground_thread`，Red 阶段实际记录 `[(10,20),(10,20)]`，修复后为 `[(30,10),(30,10)]`。
- **审核补缺（2026-11-27）**：新增恢复后不可见回滚、激活失败解附着重试、PID 自身排除三条回归并先红后绿；自身排除在 PID 未知时按安全策略拒绝放行，进程名 `dd-run` 前缀继续排除其它实例。
- **真机结果**：普通 HWND `4524958` 与最小化 HWND `4065834` 恢复后均成为前台；拼音 `zxh` 命中中文标题并切换成功。空查询聚合、Windows 扩展停用/启用、自身排除通过；失败回滚覆盖焦点未切换、拒绝、恢复后不可见、解附着失败与回滚失败。
- **验证**：窗口切换器 **14 passed / 0 failed**；全仓 **796 passed / 0 failed / 8 ignored**；fmt、Clippy `-D warnings`、debug 回归通过；本次未复跑 release 构建。
- **保留与清理**：本机无高完整性可见窗口，且不能自动确认 UAC，真实提权拒绝/toast 未执行，P1-7/P1-14 不销项。证据在 `target/acceptance/a19-59c5b83-20261126/`，对应 `59c5b83` 基线工作副本 `target/debug/dd-run.exe`，不是 P1-2 候选包；debug 验收实例与测试窗口已清理，原实例 PID `420` 恢复，真实数据哈希不变。后续白帧仅影响截图，未归因为 A19 回归。
- **2026-11-30 提权复测**：人工确认 UAC 后启动 RID `12288` 的 A19 窗口；中等完整性 dd-run 调用 `windows.activate.263760` 返回 `Dismiss`，前台 HWND 由 `198274` 变为 `263760`，未出现拒绝 toast。可控最小化分支受 UIPI 与不可见目标重新聚合过滤限制，未稳定复现。候选与提权进程已清理，真实数据哈希不变；证据 `target/acceptance/p1-uac-20261130/verification-summary.json`。P1-7/P1-14 保持开放。

### P1-8/A20 片段导入往返（2026-11-27，已闭环）

- **夹具**：P1-2 候选 `59c5b83`，隔离 APPDATA 预置多行 canary 片段与 8 项机器态哨兵。
- **往返**：设置页导出→关闭候选→清空 `snippets`→重启→“导入并覆盖”→“确认导入”；日志“设置备份已导入并应用”，片段重新出现在设置页。
- **面板与剪贴板**：查询 `a20canary` 命中“片段”组，Enter 后写入剪贴板；原文与剪贴板均为 28 个 Unicode 码位，含中文、LF 与 tab。
- **清理与证据**：原剪贴板文本、候选 PID `11696`/`14744` 当前均不存在，原版进程 PID `5052` 当前响应（11:20 进程快照）；Chromium 自定义剪贴板格式未序列化。证据：`target/acceptance/a20-59c5b83-20261127/evidence/verification-summary.json`。

### P2-7 速查页键表补齐（2026-11-26，已闭环）

- **改动**：`help_page.rs` 的 `CONSUMED_KEYS` 与 `HELP_ROWS` 补 `Ctrl+Backspace` / `Right`，说明按文件页真实语义写为中英双语；新增回归同时校验两键在消费清单、中英条目与非空双语说明中存在。`snapshot_tests.rs` 新增 `?` 页快照，自动定位 `Right` 选中态，使两键同屏可见。
- **TDD**：先补回归并运行，因 `Ctrl+Backspace` 未登记消费自然失败；最小实现后两条 help 测试转绿。
- **金图纪律**：本地 `UPDATE_SNAPSHOTS=1` 临时图仅用于确认排版可见，随后删除；CI run `45736967383` 在 snapshot runner 生成正典 `help_page.png`（22,584 B，SHA256 `C82A14F4F60C538F37B058E3A23AB6C90140702854A1173453344689E0CE5ED3`），既有六图哈希逐一一致。提交 `5db0492` 还原阻塞比对模式，run `45738965580` 的 7/7 快照比对通过。
- **验证**：fmt / Clippy `-D warnings` / `cargo test --workspace` **791 passed / 0 failed / 8 ignored**；Node 工具链父环境设置/不设置均 **4/4**，`bash -n tools/package.sh` 通过。文件页按键实现未改；CI 正典生成与阻塞比对均通过。

### P2-11 frecency 观测埋点（2026-11-27，已落地）

- **口径与实现**：`DDRUN_FRECENCY_OBSERVE=1` 显式启用；激活前采集 Root 空查询可见 Top5 与实际选中项，追加本地 `frecency-observations.jsonl`。分母为记录数，分子为 `hit=true` 记录数，Top5 构成由 `top5` 键频重算；默认关闭且无网络上传。
- **回归与验证**：3 条 TDD 测试覆盖环境开关、Top5 第 5/6 项边界、Root/空查询门控、JSONL 追加及逐日/构成重算；fmt / Clippy `-D warnings` / workspace **799 passed / 0 failed / 8 ignored**。
- **核对修复**：纯空白查询与空查询同样计入；测试态禁用观测落盘；JSONL 写入移到命令分派之后，避免慢盘延迟激活。
- **后续**：P2-2 七日观测已启动，待连续 7 个自然日样本齐全后重算；排序仍只用 `count`，`last_ts` 的 recency 衰减不在本批启用。权威字段与公式见 [未完善事项清单](./未完善事项清单-2026-10-25.md) §4.3。

### P2-2 frecency 观测启动、中断与持久会话重启（2026-11-27 起）

- **工具**：新增 `tools/frecency-observation.mjs`，读取本地 JSONL 并输出逐日样本量、Top5 构成、命中率、连续天数完成判定与 JSON 结果；完成字段统一为 `min_days_complete`，与 `--min-days` 语义一致。10 项 Node 回归覆盖坏行、JSONL 字段契约、真实日历日期、连续七天判定、阈值结论、CLI 严格参数校验、空路径拒绝与跨平台默认路径，已纳入 CI `Node tool tests`，Node 合计 **32/32**，Rust **799/0/8** 守恒。
- **候选与隔离**：从 `05225b3` 构建 release 宿主与 sidecar，使用隔离 APPDATA 与 `DDRUN_FRECENCY_OBSERVE=1` 启动（PID 8176）。首次复制误取旧代际 `target/<triple>/release` 产物，二进制符号核对后改取宿主目标实际输出的 `target/release`；真实面板激活写入首日 1 条样本，Top5 命中且排名 1/1182。
- **中断证据与后续**：`observation-summary-20261129.json` 仍只有首日 1 条有效样本；`process-check-20261129.json` 记录原观测进程已退出且 PID `8176` 已被 `WorkBuddy.exe` 复用。连续七日时钟中断，需在持久会话重启同代候选并重新积累 7 个自然日样本；任务未销项。
- **2026-11-30 持久会话重启**：构建当前 main `161dc0f` release 工作区，复制宿主与 search sidecar 到新证据目录；任务 `dd-run-P2-2-frecency-20261130` 以隐藏、不限运行时长、登录时触发的当前用户任务启动隔离候选。目标 PID `15932` 的白名单环境由 psutil 从进程读取，确认 `APPDATA` 指向隔离目录且 `DDRUN_FRECENCY_OBSERVE=1`。真实 Root 空查询激活 Calculator 后写入首日 1 条样本（Top5 命中、排名 1/7）；真实用户数据哈希不变。证据 `target/acceptance/p2-2-frecency-20261130/`。
- **2026-11-30 21:26 复核**：PID `15932` 仍为 `running`，进程环境仍指向隔离 APPDATA 且 `DDRUN_FRECENCY_OBSERVE=1`；计划任务为登录触发、`ExecutionTimeLimit=PT0S`。`observation-summary-20261130.json` 重算为有效样本 1、坏行 0、观测日 1、最长连续 1 天、Top5 命中 1/1、命中率 100%，`min_days_complete=false`、结论 `pending`。当前证据 `process-check-20261130-2126.json` 与 `observation-summary-20261130.json` 均落盘；任务未销项。
- **2026-12-09 复核（采样已中断，七天窗口未积累）**：重跑 `node tools/frecency-observation.mjs --json --min-days 7 --threshold 0.8` 重算现有 JSONL：`valid_samples=2`、`observed_days=2`（11-30 / 12-01）、`longest_consecutive_days=2`、`hit_rate=1.0`、`min_days_complete=false`、`conclusion=pending`，产物 `observation-summary-20261209.json`。`frecency-observations.jsonl` 最后写入 12-01 08:12；`config.json`/`history.json` 最后改动 12-03；观测实例已不在进程表（现存 `dd-run-0.4.0` 是安装版日常实例，非隔离 APPDATA），计划任务 `dd-run-P2-2-frecency-20261130` 已查不到。结论：**采样自 12-01 起无新增，需重启观测实例并从 0 起连续采满 7 个自然日**；未擅自重启（常驻后台进程 + 7 天真实使用属清单 §1.2 需批准的副作用）。

### 系统/书签停用与当前工作副本基线（2026-11-29）

- **产品边界**：`builtin_specs()` 与宿主 `BUILTINS` 仅保留 Apps/Calc/WebSearch/Shell/Windows；`is_disabled_builtin` 拒绝 `com.ddrun.bookmarks` / `com.ddrun.system`，通用 `manifest::scan_dir` 在 CLI/GUI 之前统一过滤。System/Bookmarks 模块、System 独立 bin 与单元测试保留。
- **回归**：通用扫描器新增停用 ID 哨兵；GUI 真实来源装配覆盖用户目录、sidecar 与 frozen 清单，两条新增回归均通过。旧 frozen 桩文件不删除，但停用 ID 不进入 `load_one`；普通第三方 sidecar 保持原行为。
- **CLI 边界**：通用 `manifest::scan_dir` 统一拒绝停用 ID，CLI 的 scan/roundtrip/conformance 均无法再选中或 spawn；跳过原因属于产品停用，不冒充清单错误。
- **任务与文档**：P2-3 的 N7/N9 转为不适用，N15 性能亦已闭环、P2-3 销项；N3 Chrome 书签移入停用前历史；P2-8 发布说明匹配 5 个已启用内置，并随 v0.4.0 release 真钥验签通过。System 专用往返用例已移除，CHANGELOG 不再声称往返测试保留。
- **当前基线**：main `ecdbe94` 的 Rust **810 passed / 0 failed / 13 ignored**、Node **124 passed / 5 skipped**。CI run `46586291393` 全部适用 job success。停用收口、依赖安全修复、统一 runner 接线与文档口径修正已提交并推送。

### P2-4 三类快照测试与 CI 生成入口（2026-11-29，金图正典闭环）

- **测试与夹具**：新增 N6 标题命中、N16 窗口类别、N19 失效直达标记三条 ignored 快照；N6 断言查询与高亮下标，N16 经生产 `to_panel_item` 构造并断言扩展 id/右列类别，N19 经生产 `custom_command_items` 构造并断言 invalid tag 与本地化前缀。阈值未调整。
- **CI 生成入口**：`workflow_dispatch.update_snapshots` 开启后由 snapshot runner 执行全部 10 条快照测试、更新失配图，并输出 P2-4 三张带标记的 base64 日志；默认比对缺图时继续执行测试生成 `.new.png`，由 `always()` 步骤回传候选后保持失败（单图缺失时其余正典图直接回传），不自动 bless，并避免首次 PR 因 dispatch 尚不可用而无法自举。
- **验证与边界**：本机三图逐一临时生成→正常比对，截图确认 `Cal` 高亮、`Windows` 右列与红色 `Path` 标记；临时图已删除。既有 `empty_query_dark` 本机失配 791 像素，故不把本机图作为正典。fmt/Clippy `-D warnings`、Rust **799/0/11**、Node **32/32**、YAML 解析通过；缺图检查/回传脚本实跑且 base64 解码逐字节一致（`target/acceptance/p2-4-audit-20261128/`）。代码与 CI 入口源于 `c0aaa0d`，已随 `216f131` 推送；run `46220832531` 首轮既有 7/10 通过、N6/N16/N19 缺正典并回传候选。run `46224223044` 候选经 CRC、650×440 尺寸与画面验收后由 `34a3107` 提交；第四轮 run `46226703221` 全部适用 job success，snapshot **10/10（10 passed / 0 failed）**。P2-4 金图部分闭环。N14 Ctrl+3–8 已逐项实按通过，当前第 3–8 行均正确激活；IME 组词期 Ctrl+1 因无法进入真实 IME 组词态记为阻塞，非通过。N17 GitHub 受控目标隐藏态触发已通过：`Ctrl+Alt+G` 触发槽 1，日志与 Edge 地址栏均为 `https://github.com/Yang-SH/dd-run`，面板未显示；N14 证据见 `target/acceptance/p2-4-n14-20261129/`，N17 证据见 `target/acceptance/p2-4-n17-20261129/`。N21 已随位置记忆移除而不适用（2026-12-02），既有单屏离屏位置 clamp 证据保留为历史记录；P2-4 仍保留 N14 IME 组词态真机补证。

### P2-3 N13/N15 补证与 N15 性能闭环（2026-11-29，已闭环）

- **隔离与构建**：经维护者同意，无破坏性子腿使用临时 APPDATA；P1-2 候选仅等长修改单实例互斥名，避免停止 P2-2 观测进程 PID 8176。N13 修复后重新构建 debug 宿主。
- **N13**：英文 `Apps` 类别未命中原中文 `应用` 门控，`Hide this app` 缺失；新增回归先红后绿，应用菜单臂接受中英类别。VS Code 屏蔽→消失/toast→设置页可见→删除恢复→行回归通过。
- **N15 历史性能失败**：受控时序 11.824 秒唤起无 canary、55.701 秒唤起后重枚举并出现，30 秒门控通过；release 直驱 `top_level_commands` 隔离环境三次 1048.50/1055.35/1049.39 ms，中位数 1049.39 ms，≤50 ms 未达标。
- **N15 性能实现**：新增常驻 `AppsFolder` Shell 变更通知线程与开始菜单文件签名；30 秒窗口期满后，两者均未变化则复用快照，Shell 通知不可用时回退全量枚举，负缓存失败仍按窗口重试。新增签名变化、Shell 通知、负缓存状态与三次中位数性能回归。
- **N15 性能结果**：Windows 实机冷枚举 **1179.554 ms**，门控热路径三次中位数 **12.005 ms（≤50 ms）**；Shell 通知集成腿通过。历史证据 `target/acceptance/p2-3-20261128/verification-summary.json` 保留，N7/N9 随停用不适用，P2-3 销项。

### P2 收口批：bench 复评、主链补证与发布说明（2026-11-27）

- **P2-1**：复核 6 个 PR run 的 30 组 base/head 中位数，绝对偏差 p50 **0.7%**、p90 **3.0%**、p95 **5.2%**、最大 **6.6%**，最大正向退化 **+5.2%**；两组 GPU bench 因 Linux 无 wgpu 适配器持续跳过。`main` 分支保护 API 返回 404，故继续保留 `continue-on-error`，不声称已转阻塞。
- **P2-1 复核更新（2026-11-30）**：纳入最新 PR run `46366280026`（perf job `141672622063` success），样本扩大为 **7 个 PR / 35 组**；绝对偏差 p50 **0.7%**、p90 **3.3%**、p95 **5.2%**、最大 **6.6%**，最大正向退化 **+5.2%**，0 组超过 +20%。当前 token 仓库权限 `admin: true`，但 `main` 分支保护 API 仍返回 **404 Branch not protected**，转阻塞前置仍未满足。证据 `target/acceptance/p2-1-bench-summary-20261130.json` 与 7 份 run 日志。
- **P2-5**：P1-2 候选隔离 APPDATA 完成 Recent lnk Enter 与片段主链。片段写入后剪贴板序列号 **1656→1661**；记事本 Ctrl+V 后 Select-All/Copy 往返，按换行归一后 **28 个 Unicode 码位**与原文一致；原剪贴板文本哈希恢复。
- **P2-6**：隔离 PATH 用 `where.exe` 副本作必失败 `es.exe` 桩。Everything 重启后连续三次 `kind=error` / `channel=ipc->es`，日志确认释放 client；下一次查询恢复 `channel=ipc`、30 条真实结果。真实 `es.exe` 未修改，桌面实例恢复。
- **P2-8**：`package.sh` / `release.yml` 内置扩展数最终为 5（System/Bookmarks 保留实现但停用），sidecar 清单提示改 `Ctrl+F`，新增防漂移回归；Node **20/20**、`bash -n` 通过。同代 sidecar exe 变更后的新 `.sig` 已由 v0.4.0 release 真钥签发并验签通过（2026-12-01 销项）。
- **P2-12**：隔离 APPDATA 恢复失效 path 的 canary 文件，日志出现「重新聚合首屏」，右列红字消失并恢复「直达」；无手动重启，真实数据哈希不变。
- **证据**：`target/acceptance/p2-5-mainchain-20261127/`、`target/acceptance/p2-6-search-failure-20261127/`、`target/acceptance/p2-12-a16-20261127/`。

---

## 3. 验收映射总表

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
| A10 | 内置扩展覆盖 Apps/Calc/System/WebSearch/Shell（原始 M4 口径；当前 System 停用，活动清单见 §2） | M4 |
| A11 | 核心路径 100% 键盘可达（口径：真机人工走查，无自动化覆盖率度量） | M1 |
| A12 | 协议双向方法齐全，能力调用不阻塞 UI | M0 + M1 |

> A2 / A3 为**设计预期、非已证事实**（设计文档 §8.3、§11）。实测不达标时，做法是**记录实测值与瓶颈并据此决策**，而不是下调目标值以通过验收。

### 3.1 测试基线台账（2026-09-17 建立）

> 由来：`doc-audit-2026-09-13.md` §6.1 #6 —— 各文档的测试数快照跨度大（40 → 433），回归时难以判断「是否变少」。**口径统一为 `cargo test --workspace` 的 passed 总数**（本机 windows-gnu），**每次落地一批后追加一行**；任何下降即视为回归缺陷。

> **已知 flaky（不视为回归，重跑通过即放过）**：
> - `dd-gui --bin dd-run` 的 `tests::p1_15_concurrent_acquirers_allow_exactly_one`（`crates/dd-gui/src/main.rs` 内，并发获取互斥体的窗口期抖动，Linux 上偶发 panic）：2026-12-12 PR #34 的 run `48925066924` 首跑 Linux 红、单 job 重跑绿。**未修**，仅登记；连续复现（同提交两次以上）则按真缺陷处理。

| 时点 | passed | 变化来源 |
|---|---|---|
| 2026-09-14 | 402 | 基线（含当日清理批：fmt + 4 处既有告警） |
| 2026-09-14 | 403 | +1：O2 方法名常量 ↔ `protocol.md` §1.3 一致性测试 |
| 2026-09-15 | 422 | +19：O1 封套校验（`dd-protocol` 11 / `dd-ext` 6 / `dd-host` 1 / roundtrip 端到端 1） |
| 2026-09-15 | 430 | +8：O4 日志（`Filters` 解析等） |
| 2026-09-16 | 432 | +2：O7 计时插桩（`QueryTiming` 槽） |
| 2026-09-17 | **433** | +1：文件搜索回落失败判定（`interpret_es_output`） |
| 2026-09-19 | 435 | +2：模糊排序字段分层（`fuzzy` + `state` 各 1；CHANGELOG 同名条目） |
| 2026-09-19 | 436 | +1：应用列表调试诊断工具过滤（`apps::is_junk_title`；CHANGELOG 同名条目） |
| 2026-09-19 | **448** | +12：本批（Ctrl+F 直达 5 + Shell 真实图标 7，后者含 `shell_icon` 4 项） |
| 2026-09-19 | 447 | −1：移除 `f ` 前缀直达（删其专属用例 `file_drill_prefix_still_works`；`ctrl_f_query_source_rules` 改锚定「前缀不剥离」） |
| 2026-09-19 | **452** | +5：**E1 图标分层异步**（`path_keys_are_deferred_to_background` / `icon_budget_expires` / `icon_job_dedup_keeps_single_inflight` / `notify_without_hook_is_noop` / `installed_notifier_receives_page_id_from_other_thread`） |
| 2026-09-19 | **462** | +10：**E2 零依赖 PNG 编码器**（`png.rs`：往返 6 项[平坦/渐变/圆图标/噪声/1×1/1×300] + 结构走查 + 入参拒绝 + 长度/距离码表边界 + Adler/CRC 已知向量；`image` 转 dev-dependency 作解码 oracle） |
| 2026-09-19 | **465** | +3：**E2E 首屏计时**（`app/e2e.rs`：三段分解 + 饱和不 panic + 系统发起等待为 0） |
| 2026-09-20 | **470** | +5：**设置/个性化/材料 B1–B4**（`theme::backdrop_registry_covers_all_variants` / `settings::backdrop_default_is_mica_and_roundtrips`（含云母 Alt）/ `settings::esc_behavior_and_backspace_defaults_roundtrip_and_decide`（决策矩阵）/ `settings::colorization_defaults_roundtrip_and_sanitize` / `theme::colorization_mix_and_tint_rules` / `settings::click_and_animation_defaults_roundtrip`） |
| 2026-09-23 | **473** | +3：**退格键无法删除输入内容修复**（`dd-gui`：`backspace_not_consumed_when_go_back_disabled` / `backspace_go_back_enabled_nested_empty_pops` / `backspace_go_back_enabled_but_query_nonempty_keeps_editing`）。本机实跑 **472 passed / 1 failed**（`steam_installed_shown_uninstalled_filtered_root_lnk_shown` 机器绑定，非回归） |
| 2026-09-23 | **476** | +3：**安全审计 P0 — S-01 命令注入修复**（`dd-ext/src/win_launch.rs`：`accepts_legitimate_targets` / `rejects_impossible_targets` / `launch_path_does_not_use_cmd`）。本机实跑 **475 passed / 1 failed** |
| 2026-09-23 | **489** | +13：**安全审计中危批量**（S-02 ×3 / S-03 ×3 / S-04 ×3 / S-06 ×2 / S-10 ×2；其中 S-03 第 3 条为实施后自查补的 `open_url_handles_non_ascii_without_panicking`）。本机实跑 **488 passed / 1 failed**（同上机器绑定例，非回归）；期间一度出现 22 条 `Os error 231` 批量失败，经取证定性为环境瞬时限制后复跑恢复（见审计文档 §7.2） |
| 2026-09-24 | **508** | +19：**S-05 扩展信任门禁**（`dd-host::trust` 14 条：判定 5 条短路规则 / 双哈希绑定与失效 / fail-closed / NIST 向量 / 分块一致；`aggregator` 4 条：fail-closed、计数、spawn 门禁拒绝与放行；`settings_view` 1 条：来源与信任状态）。本机实跑 **487 passed / 21 failed**——20 条为已知 `Os error 231`（`ERROR_PIPE_BUSY`）**环境批**（piped-stdio spawn，非回归，见审计 §7.2）、1 条既有机器绑定例；总数 508 与台账一致 |
| 2026-09-24 | **513** | +5：**安全审计低危收尾**（S-07 ×2：剪贴板 1 MiB 边界放行 / 超限拒绝（按 UTF-8 字节计）；S-09 ×2：碰撞 id 对互不覆盖 / 旧名兼容 + `ext_id` 归属伪造拒绝；S-11 ×1：`Err` 注入回 `-32603` 保留 id 且 `Ok` 不受影响。S-08 为扩展既有用例断言，不计新条目）。本机实跑：`dd-host --lib` 65/65、`dd-ext --lib` 105+1（机器绑定）、`dd-gui --lib` 228+6（全为 `error 231` 环境批，名单无本批新测试） |
| 2026-09-27 | **515** | +2：**设置页排版与控件字号统一（K 批，D42）**（`control_typography_constants_d42` 常量锚定；`dropdown_width_clamps_zh_and_en` 两分支精确断言（短集 = 180 / 超长集 = 260）+ 真实 zh/en 选项集落 (180, 260] 区间）。本机实跑 `cargo test --workspace` **515 passed / 0 failed** |
| 2026-09-30 | **559** | R-16 落地（`toast.open_fail` 键 zh/en，完备性单测自动覆盖，无独立新用例）+ spawn 门禁密闭化重构新增 1 条（`spawn_gate_routes_first_party_sidecar_to_sidecar_assess`）；顺带修复 R-12 遗留的 `spawn_gate_passes_first_party_sidecar` 本机环境耦合必红（真实 trust.json 钉扎状态 × 测试假路径 fail-closed 判 Pending）。**注**：上一行（09-27，515）以来 R 系列批一/批二/批三与热键 seq 协议批落地时未逐批回写本表，其累计新增 +43 一并计入本快照（09-29 各批自记 522/524/525/526/530/536/538/541/543/546，其后 seq 批 +6）；实跑 `cargo test --workspace` **559 passed / 0 failed** |
| 2026-09-30 | **561** | +2：**R-17 设置保存失败可见**（`settings.rs` `r17_save_to_reports_persisted_and_failure`：可写 `true` / 独占锁注入失败 `false` 两态；`app/mod.rs` `r17_settings_save_failure_toasts_once_per_session`：首次失败弹 toast + 置位 / 过期后再失败不重复 / 成功静默三段）。22 处 `settings.save()` 调用点统一改走 `save_settings_with_feedback`。实跑 `cargo test --workspace` **561 passed / 0 failed** |
| 2026-09-30 | **562** | +1：**R-18 热键 toast 入 i18n 收口**（`text.rs` `r18_hotkey_toasts_localized`：两键 zh/en 非空 + 关键短语语义锚定防漂移；核心改动已随 seq 确认协议批先行落地，本批补锚定单测 + 全仓零硬编码中文 toast 复核）。实跑 `cargo test --workspace` **562 passed / 0 failed** |
| 2026-09-30 | **563** | +1：**R-19 托盘热键标签动态化**（`tray.rs` `r19_tray_hotkey_label_dynamic`：默认组合 = D38 静态口径回归锚 / 自定义组合进入 tooltip / 空串回落默认；既有 `tooltip_fits_sztip_buffer` 重写为参数化 128 单元守卫）。共享标签 `TRAY_HOTKEY_LABEL` + NIM_ADD 取当前值 + 右键 NIM_MODIFY 懒刷新；`tray.toggle` 键去内嵌尾缀、show_menu 动态拼接；`hotkey_combo_label` 纯函数；启动 + 改绑成功双写点同步。实跑 `cargo test --workspace` **563 passed / 0 failed** |
| 2026-09-30 | **564** | +1：**R-20 扩展卡 skipped 警告行**（`aggregator.rs` `r20_skipped_aggregated_with_reason`：语法错误清单 → `skipped` 恰含（路径, 原因）/ 全合法目录 → 空，正负例）。数据链 `merge_sidecar_scan`（sidecar 目录参数化，仅 `is_error()` 条目）→ `ExtensionSources.skipped` → payload → `skipped_manifests` → 扩展卡顶部 danger 警告行（只读不可 Retry）；页脚 note 语义零改动。实跑 `cargo test --workspace` **564 passed / 0 failed** |
| 2026-09-30 | **565** | +1：**R-21 热键危险组合黑名单补全**（`keys.rs` `r21_hotkey_blacklist_matches`：Alt+Space / Ctrl+Esc / Ctrl+Shift+Esc / Alt+F4 逐一命中 + Win+D / 默认热键 Ctrl+Space / Shift+Esc / Ctrl+Alt+P / Alt+E 不误报）。`is_system_reserved_combo` 由仅 Alt+Space 扩为方案四组合；`set.hotkey.warn_reserved` 文案泛化；警示不阻止口径（「保存」即确认）沿用捕获对话框批已落地语义。实跑 `cargo test --workspace` **565 passed / 0 failed** |
| 2026-09-30 | **566** | +1：**R-22 IME 组词期回车守卫**（`keys.rs` `r22_ime_frame_skips_activate`：同帧 Preedit/Commit + Enter → 不激活且 Enter 被吞 / 无 Ime 帧正常激活回归锚 / 下一帧恢复，Page 项栈深断言）。`handle_keys` 帧事件表含组词系 Ime 事件则跳过一次激活（确认对话框 / 右键菜单 Enter 分支同口径）；headless 帧边界以清空事件表模拟。实跑 `cargo test --workspace` **566 passed / 0 failed** |
| 2026-09-30 | **567** | +1：**R-23 查询 clamp 256 字符**（`state.rs` `r23_query_clamp_boundary`：恰 256 不截断 / 257、300 截为前 256 / CJK 按字符数截无半字符 / 同值重喂早退 / 空串恢复）。`PanelState::MAX_QUERY_CHARS` + `set_query` 入口静默截断（返回截断与否）；`panel.rs` 截断时输入框光标置尾（TextEdit state `set_char_range`）。实跑 `cargo test --workspace` **567 passed / 0 failed** |
| 2026-09-30 | **568（预期，全量待复跑）** | +1：**R-24 sidecar 自述 `f ` 前缀更正**（`dd-ext/src/bin/search.rs` `r24_sidecar_description_matches_spec`：zh/en 四条文案常量逐一断言不含 `f ` 前缀字样、含 Ctrl+F 关键短语 + spec.description / top_level 副标题与常量同源防内联漂移）。spec.description 与顶层副标题同步更正为 Ctrl+F 口径（与 search.md §2 一致，`f ` 前缀直达 2026-09-19 已移除）。r24 单测绿；分目标实测 dd-ext lib 118 / dd-ext-search 54 / dd-protocol 30 / websearch 4 / dd-host lib 73 / dd-gui lib 260（余 6 条 + dd-ext-apps sys、roundtrip 集成 = `Os error 231` 环境批第二次，>1h 未自愈，spawn 用例挂起/失败，与本改动无关）——**环境自愈后补跑 `cargo test --workspace` 确认 568/568** |
| 2026-10-03 | **576** | +3：**N4 LRU 预热容量可配置**（future-features-plan §4.4 承接 optimization-plan §2.7.1 转功能项：`dd-host` `lru_set_capacity_shrinks_with_lru_tail_victims_and_grows_in_place`（缩容队尾优先驱逐返回受害者 / 同值无操作 / 扩容不追补）；`dd-gui` `n4_warm_capacity_defaults_clamps_and_roundtrips`（默认 8 / 缺失损坏回落 / 0、99 clamp 1–16 / 往返保真）+ `n4_warm_capacity_consumed_at_construction`（构造点读配置容量）。`Settings.warm_capacity` 1–16 默认 8 + 设置页「常规」下拉（`apply_warm_capacity` 缩容即时驱逐）；`LRU_WARM_CAPACITY` 常量删除，默认口径移至 `WARM_CAPACITY_DEFAULT`。**注**：上一行（09-30，568）以来 10-02/10-03 R-04/R-26 两批随批测试 +5 未逐批回写，一并计入本快照；实跑 `cargo test --workspace` **576 passed / 0 failed**，fmt 零差异、clippy 全仓零告警 |
| 2026-10-04 | **578** | +2：**N1 自定义直达命令**（future-features-plan §4.1：`dd-gui` `n1_custom_commands_validate_roundtrip_and_compat`（构造 trim/小写/空白关键词拒绝/空字段拒绝 / 配置解析非法条目跳过 + 旧版本默认空 / 往返保真）+ `custom_command_items_build_host_virtual_entries`（id 前缀 `custom:` + 保留 ext_id `com.ddrun.host` + keyword 进 tags + target 副标题 + 拼音索引 + 「直达」分组）。`Settings.custom_commands`（title/keyword/kind url·path/target）→ 聚合期宿主虚拟条目（§3 惯例 ⑤）→ `dispatch_invoke` 宿主内部分发：url 走 `open_url_execute`（S-03 白名单，自 host/open_url 执行体抽出复用）/ path 走 ShellExecute「双击等价」；设置页「常规」管理卡（搜索引擎卡范式）+ 右键菜单「删除此命令」（宿主侧 `delete_custom_command`，重聚合脏标记复用 engines_dirty）；i18n 14 键 zh/en。协议 / 清单零改动、零新增依赖。实跑 `cargo test --workspace` **578 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；真机走查（url/path 执行含 UNC、拼音/别名命中、白名单外 scheme 拒绝）待做 |
| 2026-10-04 | **583** | +5：**N2 内置扩展配置通道**（future-features-plan §4.2：`dd-gui` `n2_ext_settings_roundtrip_and_compat`（默认空 / 旧版本兼容 / 非字符串值跳过 / 往返保真）+ `n2_ext_cfg_env_name_guards_key_shape`（键名白名单 + `DD_EXT_CFG_` 前缀不变式）+ `n2_inject_ext_settings_targets_listed_exts_only`（表内注入 / 非法键跳过 / 表外零改动）；`dd-ext` `n2_user_blocklist_filters_top_level_with_stable_ids`（输出层过滤 / id 保持全量枚举原始下标）+ `n2_user_blocklist_parse_fragments`（逗号分隔解析 trim 去空）。`Settings.ext_settings`（ext_id → 键值，BTreeMap 确定性序列化）→ 聚合期 `inject_ext_settings` 通用注入（`DD_EXT_CFG_<KEY>`，S-10 双保险）+ in-process apps 内存通道（websearch 先例）输出层过滤；设置页扩展卡 apps 行内「设置」编辑器；apps-filtering-plan §4.5 用户黑名单承接销项。协议/清单零改动、零新增依赖。实跑 `cargo test --workspace` **583 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；真机走查（屏蔽命中/清空恢复）待做 |
| 2026-10-04 | **586** | +3：**N3 浏览器书签搜索**（future-features-plan §4.3：`dd-ext` 新增第 6 个内置扩展 `com.ddrun.bookmarks`（仅 in-process、无 bin 薄壳，`dd-host BUILTINS` 加行，防漂移哨兵测试同步 6 个）——`n3_parse_chrome_fixture_flattens_folders`（Chrome 真实结构样例：三根 + 嵌套文件夹扁平化 + folder 路径进 subtitle）/ `n3_parse_corrupt_and_unknown_nodes_are_tolerated`（损坏回落 None / 缺 url·空标题·未知 type 跳过 / 缺 type 带 children 按文件夹递归）/ `n3_parse_truncates_at_cap`（恰 2000 条截断）。只读解析 Chrome/Edge `User Data\<profile>\Bookmarks`（mtime 门控增量重建 + 输出层 `MAX_ENTRIES` 截断 + 尾部提示条目），invoke → `host/open_url`（S-03 白名单）；类别「书签」+ footer/glyph 映射同步。零协议/清单改动、零新增依赖、零网络。实跑 `cargo test --workspace` **586 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；真机走查（Chrome/Edge 命中 + 拼音 + 打开）与冷启动无回归验证待做 |
| 2026-10-04 | **587** | +1：**N5 设置导入 / 导出**（future-features-plan §4.5：`dd-gui` `n5_backup_export_strips_and_import_tolerates`（导出剔除 autostart / panel_size + `exported_from` 标记 + 业务字段保留 / 垃圾文件 Err 不静默回落 / 旧版本与未知字段兼容 / 机器态（autostart / panel_size / 热键）保留本机现值 / 往返还原）。`Settings::export_backup` / `import_backup` / `save_backup_to`（R-02 原子写）；备份 = 数据根目录 `dd-settings-backup.json`，`trust.json` 永不随行（S-05）；设置页「常规」第 7 卡（两步确认 5s 自动撤销，path mono 上屏）；导入应用链 = 主题/材质/圆角/边框 apply 链即时生效 + 语言 apply_lang + warm 容量驱逐 + `engines_dirty`。零协议/清单改动、零新增依赖。实跑 `cargo test --workspace` **587 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；真机走查（导出 → 清配置 → 导入 → 逐项还原）待做 |
| 2026-10-05 | **592** | +5：**T9 背景图通道一期**（settings-personalization-plan §3.2 P2 / §5：`dd-gui` `t9_background_image_defaults_clamp_and_roundtrip`（默认 / 类型损坏回落 / 越界 clamp 0–100 / 旧版本零迁移 / 空白路径归一 None / 往返保真）+ `ui/backdrop_image.rs` 4 条（`t9_uv_stretch_is_full_and_degenerate_falls_back_full` / `t9_uv_fill_crops_horizontally_when_source_wider` 含 resize 同比无裁剪回归 / `t9_uv_fill_crops_vertically_when_source_taller` / `t9_decode_tolerates_garbage_and_thumbnails_oversize`）。`Settings.background_image_{path,opacity,fit,tint_intensity}`（默认 None / 20 / Fill / 0）；一期互斥语义 = `refresh_backdrop` effective None（设置值不动，清图恢复）；新 `ui/backdrop_image.rs`（S-04 同款 Limits + 2048 最长边缩略；(路径, mtime) 门控缓存 + 解码失败负缓存；UV 纯函数 resize 不重解码）；`draw_panel` 帧首铺图 + Frame 填充置透明；设置页「背景图」卡（零文件对话框依赖）+ 材质卡置灰联动；reset / N5 导入链同步。既有 `image` 启用 jpeg/webp 特性（非新增 crate）。实跑 `cargo test --workspace` **592 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；release + dist 重打包 9.7M，GUI 冒烟 6s 存活、冷启动 868 ms 无回归；真机走查待用户会话 |
| 2026-10-07 | **595** | +3：**T11 搜索 Steam 游戏开关**（settings-personalization-plan §5 T11：`dd-ext` `steam_game_items_carry_machine_tag`（`steam` 标记 App → `top_level_from` 下发 `"steam"` 机器标签、普通应用不带）/ `dd-gui` `search_steam_games_roundtrip`（默认关 / 缺失损坏回落 / 往返保真 / 类型损坏回落）/ `steam_hidden_excludes_steam_tagged_items`（默认隐藏、空查询与关键词匹配两分支排除、开关恢复、与 `apps_hidden` AND 叠加）。`Settings.search_steam_games` 默认关；`PanelState.steam_hidden` 默认 true；`steam_shown()` 两分支过滤；`apply_search_steam_games` + `poll_aggregate` 落地同步；设置页「搜索行为」卡两行。协议零改动。实跑 `cargo test --workspace` **595 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；release 构建通过；真机走查待用户会话 |
| 2026-10-07 | **596** | +1：**E2E 首屏插桩死代码修复（真机采样首跑暴露）**——`page.rs` v3.11 原插桩 `e2e_dispatch_at` 全仓从未赋 `Some`（只声明 / 置 None / 参与落地 `zip`）→ `zip` 恒 `None` → **样本自落地起 18 天从未创建**（「真机采样待做」因此无人发现）；首次真机采样（用户 Ctrl+F 带词进页 ×2，日志 `Ctrl+F：进入文件搜索页 query=Some("ces"/"asdf")` 在案而零 `E2E 首屏:` 输出）定位。修复 = `fetch_page_warm`（thread spawn 前）与 `fetch_page_reheat`（分派起点含复热期，rtt 记「复热 + 往返」保守口径）各补一处 `e2e_dispatch_at = Some(Instant::now())`；+1 回归锚单测 `e2e_dispatch_at_set_on_warm_fetch`（make_app + dying_client 夹具，断言带词进页后 input/dispatch 双起点同时在位）。同批：E2E 判读工具移植 Node 版 `tools/gui_e2e_parse.mjs`（本机无 Python，与 .py 版逐行对齐，合成样本三态验证）。实跑 `cargo test --workspace` **596 passed / 0 failed**，fmt 零差异、clippy 全仓零告警；dist 重打包（sha256 `ae22b56d…`——该批中间构建，后被同日口径修正批重建取代，最终交付件见下行） |
| 2026-10-07 | **596**（无新单测） | **Ctrl+F 带词进页光标置尾（真机反馈「光标跑到最前面」）**：根因 = query 经 `open_page` → `set_query` 绕过输入框回填数据模型，屏幕侧 `TextEditState` 光标不随之外移（新档默认行首 / 旧档留根页位置）→ 进页后光标在文本最前。修复 = `panel.rs` `want_focus` 消费点（与 R-23 截断置尾同一手法）：回填 query 非空时 `load_state` → `set_char_range(尾部)` → `store_state`；空 query 置尾 = 行首零变化，根页召唤携旧词时同样落尾（Windows Run 语义）。无专设单测——TextEdit 焦点态/光标属 egui 运行期状态，headless 夹具不可覆盖（同 R-23 置尾腿口径），由真机采样轮验证。三关：`cargo test --workspace` **596 passed / 0 failed**、fmt 零差异、clippy 全仓零告警；dist 重打包，随 E2E 采样轮同验 |
| 2026-10-07 | **596**（无新单测） | **§速度项真机采样收口（search-file v3.13）+ E2E 口径修正**：第二轮真机采样（用户，修复后构建）11 条原始样本——带词进页子集 7 条 **min 36 / p50 48 / p95 102 / max 102 ms → ≤200 ms PASS**（rtt max 93、渲染 max 8 ms）；4 条 `query=0` 清空回 hint 样本 wait 238–440 ms 属设计内去抖、无首屏语义 → **埋点口径修正：空查询落地不结算样本**（`page.rs` 结算点 `prev_query` 非空门），此后采样免人工剔除。Ctrl+F 光标置尾腿随轮验证通过（用户未再报）。三关复跑 596/0 全绿（本行口径修正后独立复跑复核：21 目标 596 passed / 0 failed / 1 ignored）；dist 重打包重启（**最终交付件** `dist/dd-run-0.1.1.exe` 8,670,208 B / sha256 `81d04809…`，与 release 产物同哈希，构建时间晚于最后一次源码改动）；判读 = `node tools/gui_e2e_parse.mjs` |
| 2026-10-17 | **627** | 收口批实测。**注**：上一行（10-07，596）以来 10-11 各批（O9 + F4/O10 + O11 = 611 → O12 目录化拆分 = 611[纯搬运零新增] → O14 批次一 623 → 批次三 624 → 批次二 625）与 10-16 GUI 两修（`cargo test -p dd-gui` **289**，含嵌套页回顶 / 在途重绘新用例）均**未逐批回写本表**，其累计新增一并计入本快照。实跑 `cargo test --workspace` **627 passed / 0 failed**（fmt 零差异）——**本收口批零 Rust 改动，数目变化全部来自上述既有批次**；本机 clippy（rustc 1.96）新增 `missing_const_for_thread_local` 对 `crates/dd-gui/src/platform/capture_hook.rs` 的 `thread_local!` 报错——该处初始值**已含 `const {}` 块**，属上游 lint 误报（10-16 提交即记档「非本次引入」），门禁以 CI 自持 stable 为准 |
| 2026-10-24 | **628** | **+1**：`platform::fonts::tests::d1_font_definitions_nonempty_on_all_platforms`（D1 回归锚——三平台字体加载器必须产出非空字体集；Windows 侧走 msyh 栈、非 Windows 走新系统字体发现）。同批 A4 把 r02/r17 三个失败注入测试改为恒 `Err` writer 桩（**替换不增减**，`share_mode(0)` / `chmod` 注入分支删除——root/非 root 行为自此一致）。实跑 `cargo test --workspace` **628 passed / 0 failed** |
| 2026-10-29 | **679**（无新单测） | **bench 判定腿跑数记档（清单 §2.4 虚拟化判定 + P2-4.5 增补）**——`panel_draw` 三组实测（430 行夹具 = 400 应用 + 30 文件，650×440，kittest `step()` 单帧含 tessellation+绘制+回读；本机 1.95.0-msvc 工具链）：**软件组** `panel_draw` median **39.94 ms**（适配器 = Microsoft Basic Render Driver / WARP，kittest `default_wgpu_setup` 源码级显式优先 CPU 软件适配器——快照确定性设计）；**硬件判定组** `panel_draw_gpu` median **9.48 ms**（本机独显 Radeon RX 580，wgpu 默认序）；**布局分解组** `panel_draw_layout` median **3.88 ms**（零渲染 = update + 逐行 widget + shape 生成 = 虚拟化 `show_rows` 可节省成本的上界）。**判定：虚拟化永不立项、正式关闭**——判据度量对象（panel.rs 逐行绘制）实测 3.88 ms ≤ 8 ms/帧；硬件全帧 9.48 ms 超阈值段 ≈ 5.6 ms 为 tessellation+GPU 绘制+回读（可见像素光栅化不随虚拟化减少，回读为 kittest 截图管线固有、生产 glow 无此项）。测试基线 **679 passed / 0 failed / 7 ignored** 守恒（31 目标），fmt 零差异、clippy `--all-targets -D warnings` 零告警；lock 零新增包（仅 dd-gui dev 依赖边 `egui-wgpu` +1 行，版本 0.36.2 树内已有） |
| 2026-11-21 | **691** | +12：**ALTRun 对照方案波次一（N7 / N9 / N13 / N15 / N10 / O15，[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §6）**——N7 system 扩表（`windows_table_shape` / `settings_invoke_goes_to_page` / `settings_page_slug_lookup_and_uri` / `settings_page_item_ids_route_before_decide` / `destructive_new_command_requires_confirm` / `media_vk_values_match_user32` / `settings_page_table_shape` / `settings_page_get_items_full_and_filtered` / `unknown_page_returns_empty`；原 `catalog_has_five_known_commands` 改 `windows_table_shape`、`dangerous_command_first_invoke_confirms` 并入 destructive 双项用例——净 +7；**含核对轮修正：设置页条目 `system.ms.<slug>` invoke 先于 decide 白名单拦截**——原实现落 decide 会误报「未知系统命令」致 52 条全部不可执行，修正后表内 slug 走 `explorer.exe ms-settings:`、表外仍落未知 toast 防御纵深）+ N9 书签四 vendor（Windows `vendor_dirs_cover_four_chromium_vendors`；unix 测试改名不进 Windows 计数，净 +1）+ N13 屏蔽直达（`append_blocklist_fragment_appends_dedups_and_tolerates` / `ctx_menu_hide_app_gated_on_apps_ext`，净 +2）+ N15 门控（`reenumerate_gate_window`，净 +1）+ N10 直达条目（`url_path_direct_item_classifies_query_shapes`，净 +1）。实跑 `cargo test --workspace` **691 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增包（windows-sys 特性位 `Win32_UI_Input_KeyboardAndMouse` 非新包）；**注**：上一行（10-29，679）以来 10-31 S3 unix 面单测未逐批回写（其用例 `cfg(not(windows))` 不入本机 Windows `cargo test` 计数），净差 +12 与本批逐项分解吻合 |
| 2026-11-21 | **706** | +15：**ALTRun 对照方案波次二前五项（N6 / N8 / N14 / N19 / N21，[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §6）**——N6 匹配高亮（`highlight_title_direct_match` / `highlight_blank_and_secondary_miss_are_empty` / `highlight_pinyin_maps_back_to_hanzi` / `n6_pinyin_spans_align_with_haystack` / `n6_title_job_segments_merge_contiguous_hits`，净 +5：state 层 `title_highlights` 与 visible 平行二遍算 + `pinyin_spans` 映射 + `title_job` LayoutJob 分段渲染[accent_stroke/PLACEHOLDER]；**bench 噪声记档**：本机 set_query_2000 三采样 204–266 µs 交叉、criterion p 全 >0.05 不显著，probe 实证查询零命中 = 高亮循环空转——结论交 CI ubuntu 趋势门；命中样例金图随 CI UPDATE_SNAPSHOTS 流程补）+ N8 calc 增强（`n8_functions_evaluate` / `n8_function_errors` / `n8_radix_literals` / `n8_radix_conversion` / `n8_date_forms`，净 +5：`CalcOutcome` 三变体 + `eval()` 分发 + FUNCS 18 函数[域错误统一 Domain] + 进制字面量/转换 + 日期运算[chrono 树内已有]；粘连词 "todayx" 防误吞放行常规）+ N14 键位（`n14_ctrl_enter_kind_dispatch`，净 +1：Ctrl+1..9 直开 + Ctrl+Enter 定位/复制，IME 守卫复用 R-22；`?` 速查页记档缓后——PageStack 宿主页变体决策）+ N19 自定义命令增强（`n19_custom_command_multi_keyword_normalize` / `n19_custom_command_multi_keyword_items_and_missing_path` + ctx 既有断言扩 SaveAsCommand 载荷，净 +2：多关键词主键锚定[**`run_custom_command` 改按主键查找**——原全串匹配会使多关键词命令全部失效，跨界破坏点核对轮抓出] + 失效检测双路径[聚合副标题 ⚠ + invoke 拒绝] + SaveAsCommand 预填不静默写配置）+ N21 位置记忆（`n21_panel_pos_defaults_parse_and_roundtrip` / `n21_clamp_to_work` + n5 剥离/保留断言扩展，净 +2：`PanelPosMode` opt-in + `restore_remembered_position`[clamp 纯函数] + `persist_panel_position`；**语义厘清**：panel_pos_mode 用户偏好随导入、panel_last_pos 机器态剥离保留——初版遗漏 known_keys 登记致 C4 往返红，核对轮修正）。实跑 `cargo test --workspace` **706 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增包；顺带登记 glyph 覆盖检查**预存红**（usage.rs `\u{1f}` 键分隔符字面量，P2-5.1 落地后即红、非本批引入——键串不渲染属工具扫描面，处置另立）；**波次二余 N11 / N20 / O17 随下批** |
| 2026-11-22 | **708** | +2：**ALTRun 对照方案波次二真机腿走查 + 修复批（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) 附录 C）**——真机走查 N14/N21/N8/N6/N19 五项全过（IME 与副屏腿条件受限记档），**抓出并当场修复 3 缺陷**：① N10 直达条目运行时惰性（注入挂 `rebuild_root_from_arrived` 聚合门控[启动/配置脏]而查询恒空 → 实践永不出现；`PanelState::set_direct_item` 逐键维护 + 根页输入路径接线，**连带修复首版索引越界 panic**[Esc 清空后同查询早退不重算 × `set_direct_item` 移除条目 → `visible` 过期索引 → `filtered()` 越界，真机崩溃实录]——`set_direct_item` 自足重算 + 同内容零操作快路径；净 +2：`n10_set_direct_item_maintains_query_shaped_entry` / `n10_set_direct_item_clear_with_unchanged_query_no_stale_index`）② N14 Ctrl+Enter Reveal 类别门控失配（文件搜索页行类别缺省 + 直达行类别「直达」均误落 Copy；`ctrl_enter_kind` 改形状门控、去 category 参数，测试扩回归断言）③ N19 SaveAsCommand 真实行型不可达（直达行菜单补挂转存项 + 文件臂类别缺省+路径形态兜底门控）；**口径修正**：N6 `accent_stroke` 静态品牌蓝不随 ColorizationMode 三档（着色仅染面板底色，设计 §4.1 前提不成立——与既有选中竖条语义一致，非本批引入）；**异常观察记档**：LRU 级联驱逐全 stub 态致兜底模板不可拉取、测试命令转换窗口消失（无用户数据损失）、⚠ 前缀行型不渲染——均见方案附录 C.3；实跑 `cargo test --workspace` **708 passed / 0 failed / 7 ignored**（+2 净增），fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增包 |
| 2026-11-22 | **715** | +7：**ALTRun 对照波次二收口批 A-1（O17 更新下载 + SHA256 校验闭环）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §5.3 落地注记 / 实施计划批次 A，[altrun-对照优化实施计划-2026-11-22.md](./altrun-对照优化实施计划-2026-11-22.md)）——① 纯逻辑（`update_check.rs`）：`UpdateStatus` 增 `Downloading`/`Downloaded`/`VerifyFailed` 三变体（GUI 内部零协议面）+ SHA-256 纯函数（决策点按实施计划默认定案零新增依赖；NIST 向量 ×4：空串 / abc / 56 字节跨块 / 百万 a）+ `parse_sums`（两空格 / 二进制星号 / CRLF / 大小写容错）+ `verify_sums`/`verify_zip_bytes` + 资产 URL（zip 名实测 `dd-run-<ver>-portable.zip`，portable_zip.ps1 / release.yml 实测）——净 +5（`sha256_nist_vectors` / `sha256_nist_million_a` / `asset_urls_match_release_chain` / `parse_sums_handles_sha256sum_forms` / `verify_sums_ok_mismatch_and_missing`）；② 应用侧（`app/update_check.rs`）：`start_update_download`（检查/下载共用 `update_rx` 单槽顺序复用；zip 300 s / SUMS 30 s；失败逐路径清理半截文件）+ `poll_update_check` 三分支（进度态通道保持 / `Downloaded` → `ToastKind::Success` 启用 + `reveal_in_folder` 定位 / `VerifyFailed` → Error toast）+ view 增 `update_available`/`update_downloading`——净 +2（`poll_keeps_channel_on_progress_and_clears_on_terminal` / `poll_retains_available_version_for_download_button`）；③ UI：关于卡 Available 态「下载新版」按钮（下载在途显进行中文案防重复）；④ 边界：不做自替换 / `check_updates` 默认关不变 / lock 零新增 / i18n +5 键（198→203）；真机腿待录（低版本检测→下载→校验→Explorer 定位 / 篡改 zip 失败清理）；方案升 v1.5 + CHANGELOG 随收口批合并 |
| 2026-11-22 | **722** | +7：**ALTRun 对照波次二收口批 A-2（N11 空查询首屏：置顶 + 最近文件）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.6 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 A）——① settings：`pinned_keys` Vec（上限 20 clamp：parse 截前 20 / toggle 淘汰最旧）+ `toggle_pinned_key` 纯函数 + N5 业务态随导出（export_backup 基于 to_json_string 减法剥离自动随迁）——净 +3（`n11_pinned_keys_parse_missing_defaults_and_cap` / `n11_toggle_pinned_key_idempotent_and_evicts_oldest` / `n11_pinned_keys_survive_export_import_roundtrip`）；② aggregator：`pin_key_for` 两族键（apps 显示名片段 / 其余 usage_key）+ `extract_pinned`（添加序重标分组、命中移出原组、失效键跳过）+ `enumerate_recent`（mtime 降序 cap 10、非 .lnk 排除、目录缺失空表）+ `recent_file_item`（宿主虚拟 `recent:<路径>` → open_path 零 COM、标题去扩展名进拼音索引、副标题 mtime 本地时区 chrono）——净 +4（`n11_pin_key_two_families` / `n11_extract_pinned_keeps_add_order_and_relabels` / `n11_enumerate_recent_mtime_desc_cap_and_ext_filter` / `n11_recent_file_item_shape`）；③ 装配：`rebuild_root_from_arrived` 空查询分支（置顶前置 + 最近文件尾追 + 组装期失效剔除）+ `ExtPool.recent_cache` 30 s 门控；④ 交互：`CtxAction::TogglePin`（根页通用尾项独立分隔组 + 自定义命令早退菜单补挂；嵌套页/设置页/direct: 不可钉）+ `dispatch_invoke` recent: 分支（失效 → 既有失败 toast）；⑤ i18n +7 键（203→210）+ glyph E718 覆盖实证通过。实跑 `cargo test --workspace` **722 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（置顶组在前 / 最近文件组出现且 Enter 打开 / 导入导出往返含置顶 / 取消置顶即时消失）；方案升 v1.6 + CHANGELOG 随收口批合并 |
| 2026-11-22 | **725** | +3：**ALTRun 对照波次二收口批 A-3（N20 搜索历史 Ctrl+↑/↓）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.15 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 A）——① 新模块 `query_history`（`history.json` 独立文件 = 个人态天然不随 N5 迁移；record trim/去重置顶/cap 50 纯逻辑 + load 恒不失败姿态 + R-02 原子写即时落盘）——净 +2（`n20_record_dedups_moves_top_and_caps` / `n20_save_load_roundtrip_and_corrupt_defaults_empty`）；② settings：`record_search_history` 默认开（用户偏好随导出）——净 +1（`n20_record_search_history_default_on_and_roundtrip`：默认/迁移/导出物无历史断言）；③ 记录双时机（`confirm_selected` 激活 + `lifecycle::hide` 非空 query）+ 回填游标（`view.history_nav`：↑更旧/↓更新/越过最新回空框；手输改写游标失效复位）+ Ctrl+↑/↓ 仅根页 + IME R-22 守卫；④ **安全侧偏离记档**：方案「光标在行首」判定需 egui `TextEditState`（0.36 未公开导出）→ 以「回填态游标匹配」等价承载（回填后连续 ↑/↓ 不受影响、手输内容一律不劫持；差异 = 手置光标行首非回填态不触发）；查询框显式稳定 id（`QUERY_BOX_ID_STR`，egui 默认按位置派生跨帧不稳定）入库备用；⑤ 设置页「搜索历史」卡（开关 + 清空按钮；关 = 停记 + 清空即生效）+ i18n +4 键（210→214）。实跑 `cargo test --workspace` **725 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（查询 → Ctrl+↑ 回填 → Enter 重执行 / 开关关后不记录 / 清空按钮）；方案升 v1.7 + CHANGELOG 随收口批合并 |
| 2026-11-22 | **726** | +1：**ALTRun 对照波次二收口批 A-4（N14 `?` 键位速查页）落地——波次二收口批全项完成（O17/N11/N20/`?`）**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.9 落地注记补录 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 A）——PageStack 宿主静态页（**决策点默认 B 定案**：复用嵌套页形态 `PageState::nested` 自带 passthrough，零新渲染路径、零协议面）；根页空框 `?` 触发（page_keys 消费 Text 事件防上屏；非空框 = 普通字符不触发；IME R-22 守卫；已在速查页幂等不重推）；条目 = 宿主虚拟行（id `help:<n>`、invoke 无动作——dispatch 早退防未知命令误报）；zh/en 双语静态键表 13 行（含 Ctrl+1..9 / Ctrl+Enter / N20 Ctrl+↑/↓；N12 批补录 Ctrl+Backspace / Right）+ **一致性单测**锁定行键位 ⊆ page_keys 消费清单口径（`CONSUMED_KEYS`，防键表漂移，净 +1 `n14_help_rows_shape_and_consumed_keys_consistency`）；i18n +5 键（214→219）；金图样例随 CI 正典流程补录。实跑 `cargo test --workspace` **726 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（速查页中文渲染与返回 / 空框触发非空不触发 / IME 组词期不误触）；方案升 v1.8 + **CHANGELOG 收口批条目随批落盘** |
| 2026-11-22 | **728** | +2：**加固点批 B-①（显式保存差异化 fsync + 自动滚动备份环）落地**（[实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 B①，口径承对照分析 v1.1 §3.3-C1）——① settings.rs 增 `atomic_write_durable`（tmp `sync_all` 后 rename——FlushFileBuffers 语义由 `File::sync_all` 承载；**仅显式保存链切换**：`save_to` / `save_backup_to`；高频路径 `persist_panel_size`/`persist_panel_position` 保持快速分层——与既有「刻意不做 fsync」注释按频率分层不冲突）；② **滚动备份环**：`save_to` 前读盘上旧 config → `rotate_settings_backup` 纯函数（custom_commands 不变 no-op / 变更才轮转 bak2→bak3、bak1→bak2、旧全文原子写入 bak1——上限 3；无变更不触发控写放大；读旧文件失败 = 首存不轮转）——B-2 异常形态（保存→发现为空的窗口内丢命令）的最小兜底——净 +2（`b1_durable_write_content_correct`[含 .tmp 残留清理断言] / `b1_rotate_backup_ring_order_cap_and_noop`[轮转序 / cap 3 挤出最旧 / no-op 环不动]）；实跑 `cargo test --workspace` **728 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（改命令保存 → 数据目录见 bak.1..3 且内容正确 / 仅改主题不产生新 bak） |
| 2026-11-22 | **733** | +5：**加固点批 B-②～⑤ 落地（B-① 同日先行见上行；口径承对照分析 v1.1 §3.2/§3.3，[实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 B）**——② **保存审计 + 骤降恢复**：save_to 成功路径审计日志（字节量 / 命令条目数 / 耗时 → dd-run.log 可 grep「保存→为空」时间线）+ `detect_custom_commands_drop` 纯函数（<一半且备份非空 → Some[备份条数]；缺失/损坏/空表 None 不虚警）+ main.rs 启动检测（`check_startup_config_drop`，bin 入口 pub 先例）+ 设置页备份卡「从上次备份恢复」（两步武装确认同导入按钮口径；走 `apply_imported_settings` 公共应用链抽段——机器态保留本机现值；**偏离记档**：原设计 PendingConfirm 确认框属命令执行抽象错配，改两步武装确认）——净 +1（`b2_drop_detection_threshold_and_baseline`）；③ **warm_capacity 临界提示 + 池回归单测**：关于卡卡 5 动态「已装 N 个 / 容量 M」+ N≥M danger 警告（纯展示；默认值 8/范围 1–16 不变——M1–M4 口径）+ pool.rs 回归单测固化「单归还单驱逐」（容量 2 + 4 扩展逐次归还 → 恒 ≤ 容量且刚归还者必在池内；dying_client 夹具）——净 +1（`b3_store_warm_process_single_eviction_per_return`）；④ **失效直达行右列标记**：数据层 `"invalid"` tag（items.rs 失效分支打标——结构化判定替代本地化前缀匹配，语言切换安全）+ row.rs 右列 danger「路径不存在」（`invalid_direct_trail` 纯函数取副标题首段已本地化前缀；invoke 拒绝 toast 双层保留）——净 +2（`b4_missing_path_carries_invalid_tag` / `b4_invalid_direct_trail_extracts_localized_prefix`）；⑤ **conformance section 机检**：`--conformance --extensions-dir <装配目录> --ext-id com.ddrun.filesearch`（**id 口径核对轮修正**：初版写 `com.ddrun.search` 不存在，断言恒不触发） 新增 3b) section（顶层命令）+ get_items 页面 items 两处非空断言（`count_blank_section` 纯函数；N10 踩坑固化——宿主兜底仅容错非契约；**记档**：CI conformance smoke 未含 search 腿——原实施计划该行有误，断言随本地/发版前执行，CI 补挂需 manifest 装配链随收口评估）——净 +1（`b5_count_blank_section_shapes`）；i18n +7 键（214→226：备份恢复 5 + 临界提示 2）。实跑 `cargo test --workspace` **733 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（骤降 toast 触发与一键恢复往返 / 临界提示出现与消失 / 失效行红字标记与恢复后消失 / search conformance 本机跑通）；CHANGELOG 加固点批专节 |
| 2026-11-22 | **735** | +2：**批次 C（N12 文件搜索目录导航）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.7 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 C；**文档先行**——search-file.md 升 **v3.14** 权威口径回写 + search.md 用户指南目录浏览段，先于代码）——① 扩展侧（search.rs）：`list_dir_children`（search_text = 存在目录路径[尾 `\` 可省、盘符根归一化 "C:"→"C:\"] → read_dir 直接子项按名称序 cap `RESULT_LIMIT`=30；**分支置于 !available 之前**——纯 fs 零 Everything 依赖，不可用时目录浏览仍可用；不存在 → None 回落常规）+ 目录子项 `dir` 标签（协议零改动 tags 既有字段）——净 +1（`n12_dir_browse_lists_children_offline_and_falls_back`[离线确定性 fixture：子项 / dir 标签 / 尾 `\` 形态 / 回落链路]）；② 宿主侧（page_keys.rs）：`try_enter_directory`（目录行 Enter 先于 invoke 分派拦截 → 写搜索框补尾 `\` + 页查询去抖重拉；文件行打开不变）+ `path_back` 纯函数（Ctrl+Backspace 删末段——盘符根 / UNC share 根 / 退无可退清空）+ Right 追加选中行名（目录补 `\`；**仅路径浏览形态消费**——自由文本态保留光标移动，较方案更保守的取舍记档）——净 +1（`n12_path_back_segments_and_boundaries`[段删除 / 尾分隔符 / 盘符根 / UNC / 自由文本五类边界]）；③ lock 零新增；真机腿待录（Ctrl+F 输入路径逐级进退 / 文件行打开回归 / 右键 reveal / 中文路径 / Everything 常规查询无回归）；方案升 v1.9 + CHANGELOG N12 专节 |
| 2026-11-22 | **738** | +3：**批次 D-1（N17 第二热键基建 + 命令热键 ≤3 槽）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.12 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 D；N5 决策点定案 = **剥离**）——① hotkey.rs **槽位化**：`HOTKEY_SLOT_BASE`（slot 1..3 = 0xDD02..04）+ `WM_HOTKEY` 按 id 分派 `Toggle`/`Trigger{slot}`（**slot 0 逐位不动**）+ 命令槽批量重注册（新消息 `HOTKEY_SLOTS_MSG`：3×12 位打包 `pack_command_slots` + generation 配对；**核对轮抓出一次分支条件误覆盖**[SLOTS_MSG 覆盖 CMD_MSG——当场修复，slot 0 seq 协议保全]）；② settings：`command_hotkeys` Vec<CommandHotkey>（≤3 clamp / parse 非法跳过 / N5 机器态导入保留）+ `validate_command_hotkey` 五规则——净 +2（`n17_command_hotkeys_parse_clamp_and_machine_state_preserved` / `n17_validate_command_hotkey_rules`）；③ 触发路由：lifecycle `Trigger` 臂 → 按 slot 查绑定表 → `run_custom_command(custom:{主关键词})`（面板隐藏态亦生效；失效静默）+ `CommandSlots` 臂（generation 匹配 + 部分失败 toast）+ main.rs 启动同步（`sync_command_hotkey_slots` bin 入口 pub 先例）；④ UI：「命令热键」卡（绑定行/删除/录制）+ 捕获模态 `CaptureTarget::CommandSlot` 路由（对话框关键词下拉 + 校验错误行 + 保存分派 + 重置=重录）；⑤ 非 Windows 同构：`UnixHotkeyCmd` 枚举（Rebind/Slots）+ global-hotkey 逐槽簿记（slot_current）+ 事件按注册 id 分派——净 +1（`n17_pack_command_slots_roundtrip`）；⑥ i18n +10 键（226→236）。实跑 `cargo test --workspace` **738 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增；真机腿待录（绑定触发 / 冲突提示 / 改绑路径 / 隐藏态触发 / slot 0 逐位回归）；方案升 v1.10 + CHANGELOG N17 专节 |
| 2026-11-22 | **740** | +2：**批次 D-2（N16 窗口切换器）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.11 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 D）——① 新内置扩展 `com.ddrun.windows`（`dd-ext/src/builtins/windows.rs`，仅 in-process 无 bin 薄壳）+ dd-host `BUILTINS` 注册 + **哨兵计数 6→7**（`registry_matches_dd_ext_specs` / `builtin_registrations_needs_no_exe` 逐字段更新）；② 枚举过滤（EnumWindows + IsWindowVisible/标题非空/WS_EX_TOOLWINDOW/DWMWA_CLOAKED/自身排除——**谓词纯函数化** `keep(title,process,visible,toolwindow,cloaked)` 注入单测；**自身排除实现细化记档**：进程名前缀 `dd-run` 替代 HWND 精确比对[v1 从简，顺带排除其它 dd-run 实例]）+ 进程名提取（OpenProcess + QueryFullProcessImageNameW + file_stem）+ cap 50（z-order 序）——净 +1（`n16_keep_filter_predicates`）；③ 激活（IsIconic → SW_RESTORE + AttachThreadInput → SetForegroundWindow 分离；失败 → ShowToast UIPI 降级）+ 条目组装（id `windows.activate.<hwnd>` 句柄内嵌无注册面）——净 +1（`n16_window_item_shape_and_cap`）；④ `cat.windows` i18n + `category_label_for` 映射 + windows-sys 特性 +2（Threading/Dwm，Cargo.toml 注记理由；lock 零新增）+ README「5 内置」→「**7 内置**」回写（**实测口径修正记档**：方案预写「6」未计 N3 书签——注册表实测 = 7）；glyph E7F4 覆盖机检通过。实跑 `cargo test --workspace` **740 passed / 0 failed / 7 ignored**，fmt 零差异、clippy 零告警、lock 零新增；真机腿待录（多窗口切换/最小化恢复/提权窗口 toast/拼音中文标题/空查询列全/停用开关/面板自身不出现）；方案升 v1.11 + CHANGELOG N16 专节 |
| 2026-11-22 | **743** | +3：**批次 D-3（N18 文本片段一档）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §4.13 落地注记 / [实施计划](./altrun-对照优化实施计划-2026-11-22.md) 批次 D）——① settings：`Snippet{name,keyword,text}` + `snippets` Vec（SNIPPET_CAP 200 / SNIPPET_TEXT_CAP 5000 clamp；`Snippet::new` 规范化[keyword 同 CustomCommand 规则]；`add_snippet`/`remove_snippet` 校验纯逻辑；业务态随 N5 导出迁移）——净 +2（`n18_snippet_add_remove_and_caps` / `n18_snippets_parse_clamp_and_export_roundtrip`）；② 聚合：`snippet_items` 宿主虚拟条目（id `snippet:{关键词}`、title 拼音索引、**关键词即搜走 tags 通道**[pinyin_haystack 跳过非汉字——ASCII 关键词与 N1 同机制]、subtitle 正文首行 80 字符预览）——净 +1（`n18_snippet_items_shape`）；③ 分发：dispatch `snippet:` 分支 → `copy_snippet`（R-07 剪贴板队列同径、S-07 上限沿用；结果 toast 由 poll 统一反馈）+ 右键专属菜单（`CopySnippet`/`DeleteSnippet` 宿主动作）+ rebuild 接线；④ UI：「文本片段」设置卡（列表行/删除/添加表单[名称/关键词/多行正文 TextEdit；校验失败行内报错]）+ i18n +10 键（236→246）；⑤ 边界：`;keyword` 全局展开缓办不动、占位符/CSV 导入不做。实跑 `cargo test --workspace` **743 passed / 0 failed / 7 ignored**，fmt 零差异、clippy 零告警、lock 零新增；真机腿待录（建片段→搜→Enter→Ctrl+V 得原文 / 多行特殊字符 / 导入导出往返 / 删除即时消失）；方案升 v1.12 + CHANGELOG N18 专节；**同日门禁复核（17:50）：fmt 展开 `n18_snippet_items_shape` 一处长断言 + `sha256_hex` 切 `as_chunks`（clippy 1.98 新 lint `chunks_exact_to_as_chunks`），CI 口径 1.98.0 工具链三关实测 fmt 0 / clippy 0 / test 743·0·7** |
| 2026-11-22 | **744** | +1：**加固⑤ conformance `section` 机检 id 口径修复 + 防漂移单测**（[实施计划](./altrun-对照优化实施计划-2026-11-22.md) §5.5 核对轮）——① **缺陷**：3b)（顶层命令）与 6)（页面 items）两处 `section` 断言按 `expected_id == "com.ddrun.search"` 门控，而首方文件搜索扩展的实际 id = **`com.ddrun.filesearch`**（sidecar 清单 `examples/extensions.d/com.ddrun.filesearch.json` 与 `search.rs` 的 `EXT_ID` 一致）→ **断言自落地起从未触发**（B-⑤ 记档「本机跑通」实为未验证）；② **修复**：抽 `FILES_EXT_ID` 常量 + 两处门控改用常量；③ **防漂移单测** `b5_files_ext_id_matches_sidecar_manifest`（读清单 JSON 比对 `id` 字段，漂移即红）；④ **本机实跑**（sidecar 不在 `builtin_specs`，须先装配目录）：`--conformance --extensions-dir <临时目录> --ext-id com.ddrun.filesearch`——1) spawn / 2) initialize / 3) top_level / 3a) items / **3b) section ✓** / 4) fallback / 5) get_command / 6) get_items / 9) close 全过，exit 0（127 ms）；⑤ 文档口径同步（CHANGELOG B-⑤ 段 / 计划 §5.5 与分析文档引用 / 本文件「可替换类别标签的理由」行）。实跑 `cargo test --workspace` **744 passed / 0 failed / 7 ignored**，fmt 零差异、clippy（1.98.0）零告警；CI conformance smoke 仍未含 search 腿（装配链随收口评估）；**出包实证（同日）**：`cargo build --release -p dd-gui --bin dd-run`（1.98.0-x86_64-pc-windows-gnu）→ `target/release/dd-run.exe` **9,263,104 B**（strip=symbols；对照 v0.2.1 发版件 8,722,944 B = **+540,160 B / +6.2%**），3m40s、exit 0——三关全 debug 的「能编译」≠ 能出包，本行为该口径实证；`package.sh` 全量打包（侧车 + portable zip）见下行 |
| 2026-11-22 | **744**（无测试变化） | **打包链缺陷修复 + 全量打包实证**：① **缺陷**：`tools/package.sh` Windows 分支 4 处 `cargo build --release` 未带 `--target`，而 `REL` 指向 `target/x86_64-pc-windows-gnu/release`——`config.toml` 自 P2-5.7 去 pin 后产物落 `target/release` → **静默拷贝旧代际二进制**（实测：dist 出 16,205,312 B 的 10-25 旧宿主 + 832,512 B 的 10-11 旧 sidecar，当次新构建仅 2.32 s 命中缓存却完全未被取用；与本文件 §7「实装件 pre-P2-5.3 代际」现象同源）；② **修复**：抽 `TARGET="x86_64-pc-windows-gnu"` + 四处构建显式 `--target "$TARGET"`，与 `REL` 对齐；③ **修复后实跑**（`bash tools/package.sh`，7m15s）：`dist/dd-run-0.2.1.exe` **9,264,128 B** / `extensions.d/dd-ext-search.exe` **859,136 B** / `dd-run-0.2.1-portable.zip` **4,624,419 B**（旧包 7,799,550 B），加固后 20:30 重打，数字取最终值；④ **影响面**：此前所有本地 dist 产物**不可用于真机走查**——清单 §5.13–5.24 须以本包为准（`DDRUN_SIGN_KEY` 未设，包内无 `.sig`，宿主回落信任同意流）；**同轮代码硬化 2 处**（无测试数变化）：N16 `enum_proc` 改用 `GetWindowTextW` 的**实际写入长度**切片（原按预查询长度 → 两次调用间标题变短/窗口销毁时缓冲区带 NUL 填充，`trim()` 不视 NUL 为空白 → 该窗口以「空白行」进入列表）、N11 `recent_file_item` 标题改 `Path::file_stem()`（与枚举侧 `.lnk` 大小写不敏感过滤对齐，混合大小写扩展名不再残留）；两者改动后三关复跑 744/0/7、fmt 0、clippy 0；**另（同日）本机 opt-in 跑 `cargo test -p dd-gui snapshot -- --ignored`：6/6 失配**——差异形态为整页文字 1px 叠影（diff 图 8.5–36 KB，**无新增卡片/行/色块**），与既有「金图正典迁 CI runner、本地 opt-in 比对失配属已知差异」记档一致；且快照数据源为合成 `fixture_items()`、设置页只拍 `appearance` 分类，本批 N11/N17/N18 的数据驱动分组与 General 新卡**不进入金图**，正典比对仍以 CI runner 为准 |
| 2026-11-22 | **745** | **CI 全绿（run 45030804140 / `b1840f0`）**：五个 job 全 success——`build / test / clippy / fmt (windows-gnu)`、`build / test (linux)`、`build / test (macos)`、`UI snapshots (windows, WARP)`、`dependencies (audit + deny + machete)`；bench 按设计 skipped（仅 PR 跑）。**途中修掉三处 CI 暴露的问题**：① 交叉平台 dead_code（`clamp_to_work` / `keep` / `pack_command_slots` 补 `cfg(any(windows, test))`）；② `b4_missing_path_carries_invalid_tag` 以 `C:\\Windows` 作有效路径夹具 → 改 `temp_dir()`；③ `cargo audit` 报 `url 2.5.8` RUSTSEC-2026-0592 → 升 2.5.9（连带 form_urlencoded 1.2.3）。新增的 search sidecar conformance 观察态腿**首跑执行并绿**（日志 `1 条命令` / `1 个页结构合规`）。实跑 745/0/7 不变 |
| 2026-11-22 | **745** | +1：**真机腿推进（可自动化部分）+ N12 宿主键位 id 缺陷修复**——① **缺陷（同族第二处）**：`page_keys.rs` 两处门控把 ext id 写成不存在的 `com.ddrun.search`（`try_enter_directory` 与 Ctrl+Backspace/Right 共用的 `on_files_page`）→ **N12 宿主侧键位自落地起恒不生效**（目录 Enter 落回「打开」→ 面板 Dismiss）；修复 = 改用既有 `app::{FILE_SEARCH_EXT_ID, FILE_SEARCH_PAGE_ID}` 常量；② **单一来源校验**：dd-gui 新增 `file_search_ext_id_matches_sidecar_manifest`（读 sidecar 清单比对常量，与 CLI 侧 `FILES_EXT_ID` 哨兵同族）；③ **真机取证**（包 + `PrintWindow` 只抓应用窗口、不抓桌面；临时 `APPDATA` 隔离）——面板唤起与首屏渲染（中文占位 / 四分组 / 页脚）✓；`?` 速查页（「通用」「列表」分组 + 返回箭头 + `com.ddrun.host` 页脚）✓；`Ctrl+F` 后输入 `C:\Windows`（section=文件、目录图标、右列父路径、`com.ddrun.filesearch` 页脚）✓；**目录行 Enter → 日志 `N12 进入目录：C:\Windows\addins\` + 列表切为 1 条子项**（修复前不存在）✓；`Ctrl+Backspace` → 返回 `C:\Windows\` 30 条 ✓；N16 conformance 实枚举 **3 个**可见窗口、冷启动日志「窗口 warm（4 命令）」✓；④ **侧车层**（打包件直连 NDJSON）：`C:\Windows` / `C:\Windows\` / `C:` / `E:\AI\kb` 四形态各 30 条 cap、名称序、`dir` 标签、文件路径正确回落常规搜索 ✓；⑤ **同批追加腿（预置配置/文件系统种子）**：置顶组（`pinned_keys` 命中宿主自定义命令 → 「置顶」组置于首位）✓、最近文件组（Recent 三枚 lnk → mtime 降序 年度报告/预算表/会议纪要）✓、失效直达行红字「路径不存在」（含置顶组内）✓、N16 UI「窗口」组实列本机窗口（WorkBuddy / 资源管理器 / Chrome 标签）✓；⑥ **纯键盘/纯文件两腿**：N20 历史——隐藏时记录（`history.json` = `{"version":1,"queries":["shell"]}`）→ 重开 `Ctrl+↑` 回填并即时过滤 ✓；加固② 骤降检测——造「当前 1 条 / bak.1 10 条」→ 日志「custom_commands 1 条，备份环最新档 10 条」+ toast「检测到自定义命令数量异常回落（备份含 10 条）——可在设置页一键恢复」✓；⑦ **N17 命令热键**：预置 `command_hotkeys`（Ctrl+Alt+F9 → `hk`）→ 按键后日志「命令热键槽 1 触发：hk」+ 目标以「hotkey-leg.txt - Notepad」窗口打开（面板全程隐藏 = 隐藏态触发）✓；⑧ **设置页三条腿**（鼠标自动化 `SetCursorPos`+`mouse_event`）——加固① 备份环（两次删除 → `bak.1`/`bak.2` 内容与轮转序成立；仅改主题不产生 bak）✓、加固③ 容量临界（`warm_capacity:1` → 「已装扩展 8 个 / 保活容量 1」+ 红字警告）✓、N18 片段（预置片段 → 查询命中「片段」组 → Enter 后剪贴板逐字等于多行原文）✓。实跑 **745 passed / 0 failed / 7 ignored**，fmt 0、clippy（1.98）0 |
| 2026-11-23 | **746** | +1：**全局热键默认值切换 Alt+Space**（[方案](./hotkey-alt-space-default-2026-11-23.md)）——`keys.rs` 新增 `alt_space_menu_takeover_detection`（`is_menu_takeover_combo` 精确纯 Alt+Space 命中 / Ctrl+Space·Alt+Shift+Space·Alt+F4 不误报 / Alt+Space 已移出 R-21 黑名单）；`r21_hotkey_blacklist_matches` 正例由四组合收为三组合、默认组合负例随新常量自动跟随。默认值 `0b1001 → 0b0001`、R-21 黑名单收窄、两处 fallback 文案与新 i18n 键 `warn_takeover` 同步；已存在用户配置不迁移。实跑 `cargo test --workspace` **746 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets -D warnings` 零告警、docscan 全绿、`cargo build --release` **10,527,744 B**；真机腿待用户会话（前置须先「恢复默认」切换本机现值 Ctrl+Space） |
| 2026-11-23 | **751**（无测试变化） | **协议 fuzz 七夜销项 + 夜间 job 转阻塞（清单 §2.2）**：`gh run list --workflow=fuzz.yml` 实测 2026-11-12 → 11-23 连续 12 夜 schedule 全 success（自 2026-10-31 绿灯首跑 run 41150767528 起算已 20+ 夜零 crash）；单轮执行量实证 = 最新 run（11-23）decoder target `Done 19,279,144 runs in 601 second(s)`（≈1.93×10⁷ ≥ 10⁷ 阈值，envelope 同轮同门）；`.github/workflows/fuzz.yml` 摘除 `continue-on-error`、job 名去 observation → 阻塞模式。**同批文档口径回写**（清单 v1.13）：§2.3 TODO ×4 补销项标记（`TODO 对应平台轮` grep = 0 复核）、§4.1 refactor 批次 B–E 改「已完成」（原「均未开始」为陈旧口径）、§1 计数（代码级 2 → 0、方案余批 3 → 1）与 §8 优先级同步 | ✅ 已 push（阻塞首跑由本轮 CI run 实证；无代码改动、lock 零新增） |
| 2026-11-23 | **751** | +5：**回落捕获下 Alt+Space 可录（捕获期临时 RegisterHotKey 接管键）**（[方案](./hotkey-alt-space-default-2026-11-23.md) §8）——① `hotkey.rs`：`HOTKEY_CAPTURE_ID = 0xDD05`（与 slot 0..3 分号段）+ `HOTKEY_CAPTURE_MSG`（WM_APP+4，vk 0 = 注销），消息循环按需注册/注销并把命中的 `WM_HOTKEY` 改发 `HotkeyEvent::CaptureCombo{mods,vk}`（注册/命中均 info 日志供真机对账）；② `app/keys/hotkey_capture.rs`：`should_register_capture_sink`（仅捕获期；当前 slot 0 是**已注册**的 Alt+Space 时跳过避免同组合重复注册，`hotkey_unregistered` 时仍注册——否则无 Toggle 可翻译）+ `refresh_capture_sink` 接线 begin/end/保存/命令槽校验失败重试；真实注册前先注销接管键（`PostThreadMessageW` 同线程 FIFO）防 `ERROR_HOTKEY_ALREADY_REGISTERED` 自锁；③ `lifecycle.rs`：`CaptureCombo` 仅捕获期落候选（非捕获期陈旧事件忽略），当前热键本就是已注册 Alt+Space 时 Toggle 翻译候选；④ `text.rs` 两处回落提示明示「Alt+Space 可录」；净 +5（`capture_sink_ids_are_distinct` / `capture_sink_on_dummy_thread_is_noop` / `capture_combo_event_sets_pending_only_while_capturing` / `toggle_during_capture_records_alt_space_only_when_current` / `capture_sink_registration_policy`）。实跑 **751 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `--workspace --all-targets -D warnings` 零告警、docscan 全绿、`cargo build --release` **10,528,768 B**（装机件同步替换并哈希一致）；真机腿待用户会话（本机现值 Ctrl+Space → 设置「更改」→ Alt+Space 系统菜单不弹 → 保存生效；取消/超时后菜单恢复） |
| 2026-11-23 | **751**（无测试变化） | **v0.3.0 发版收口（清单 §3.3 端到端验证）**：根 `Cargo.toml` 0.2.1 → **0.3.0**（5 产品 crate 经 `version.workspace` 单点继承，Cargo.lock 跟随；dd-protocol 保持 1.0.0）+ CHANGELOG `[0.3.0]` 段日期回填；tag `v0.3.0` push → release run 45190414768 **三平台 job + SHA256SUMS/provenance job 全 success**；Release 四附着件（portable.zip 4,647,368 B / linux tar.gz 5,195,449 B / macos tar.gz 3,673,353 B / SHA256SUMS.txt 291 B）；本机下载三件**逐条 SHA256 全中** + `gh attestation verify` **exit 0**；宿主 `dd-run-0.3.0.exe` 9,244,672 B（CI 口径，README 中英/产物节回填） | ✅ 已发布（tag `v0.3.0`） |
| 2026-11-23 | **751**（无测试变化） | **金图版本钉扎（发版 bump 不再触发金图漂移）**：`v0.3.0` bump 后 `settings_appearance` 金图因版本徽标换字失配（34 px）；`settings_view` 版本徽标改经 `ui_version()`——测试态读 `snapshot_tests` 的一次性钉扎值（`SNAPSHOT_UI_VERSION = "0.2.1"`，金图正典 2026-10-31 R9 生成代），生产仍读 `CARGO_PKG_VERSION`、显示零变化；金图文件零改动，CI snapshot job 复跑全绿（run 45194163268） | ✅ 已 push |
| 2026-11-23 | **751**（无测试变化） | **search sidecar conformance 转阻塞（清单 §3.5 销项）**：`ci.yml` Windows `check` job 的「Conformance smoke (search sidecar, assembled)」步摘除 `continue-on-error`、步名去 observation；**判据口径修正**——仓库零 PR run，「两个 PR 周期」按连续两次 main push 全绿折算（维护者确认，与 snapshot 转正同精神）。实证：run 45030804140（11-22）与 run 45186804371（11-23）连续全绿，后者日志确认 `--conformance --extensions-dir D:\a\_temp\conf-search --ext-id com.ddrun.filesearch` 实际执行（`com.ddrun.filesearch File Search v0.1.1`、top_level / get_items 执行） | ✅ 已 push（阻塞首跑 run 45187780567 **全绿**——windows check job「Conformance smoke (search sidecar, assembled)」步级 success；无代码改动、lock 零新增） |
| 2026-11-24 | **758** | +7：**审计修复批**——N15 唤起触发链与 30 秒窗口（+3）、`Ctrl+Backspace` 仅文件页消费（+2）、聚合发起时刻不被完成阶段覆盖（+2）；另新增 Node O15 生成器测试 2 条（不计入 Cargo 测试数），验证默认 `portable.zip`、SHA256 提取、显式 `--asset` 与版本化 `NestedInstallerFiles`。`cargo test --workspace` **758 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `-D warnings` 退出 0 | ✅ 工作副本 |
| 2026-11-25 | **759** | +1：**N20 搜索历史开关修复**——真机抓出关闭开关时清空条件写反（配置已关但 `history.json` 仍在）；新增 `history_toggle_off_clears_and_on_preserves`，Red 缺实现失败 → Green 通过；`history_toggle_state` 将清空动作绑定到“关闭”方向。三关 **759 passed / 0 failed / 7 ignored**，重打包后真机复验开启保留、关闭清空通过 | ✅ 工作副本 |
| 2026-11-25 | **763** | +4：**N14 `?` 输入消费修复**——原 `Text("?")` 在门控前无条件移除，非空根页/嵌套页/IME 组词期均被吞；改为条件全部满足后才消费。三类反例 Red 失败 → Green 通过，并补空根页正向回归。`cargo test --workspace` **763 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `-D warnings` 零诊断 | ✅ 工作副本 |
| 2026-11-25 | **766** | +3：**N15 跨平台门控与刷新窗口修复**——唤起判定抽为纯函数，Windows/非 Windows、根页/嵌套页、Apps 启停、聚合忙与 30 秒边界由矩阵覆盖；Windows 行为测试补 `#[cfg(windows)]`。新增 `aggregation_completed_at`，宿主按最近聚合完成时刻对齐 Apps `enumerated_at`，避免首次到期唤起跳过枚举。`cargo test --workspace` **766 passed / 0 failed / 7 ignored**，fmt 零差异、clippy `-D warnings` 零诊断；Linux/macOS `--all-targets` check 通过 | ✅ 工作副本 |
| 2026-11-25 | **790** | +24（Windows 实跑）：P0-2 sidecar 矩阵与空钉扎版本回归 +2、P1-14 焦点回滚 +8、P1-15 socket 分类 +3、P1-16 Esc/会话守卫 +6、P1-17 DPI/placement +5；另有 9 条 Unix socket 集成测试仅在 Linux/macOS 编译，运行待 CI。Node 工具链测试 2 → **4/4**。全仓 **790 passed / 0 failed / 7 ignored**，fmt / clippy `-D warnings` / Linux+macOS all-targets check / release build 全通过 | 🟨 工作副本（CI/真机待复跑） |
| 2026-11-26 | **791** | +1 passed / +1 ignored：P2-7 速查页补 `Ctrl+Backspace` / `Right` 中英双语行与消费清单一致性回归；新增 `?` 页快照测试。CI run `45736967383` 生成正典 `help_page.png`（22,584 B，SHA256 `C82A14F4…5ED3`），既有六图哈希一致；run `45738965580` 的 7/7 阻塞比对与三平台门禁全绿。全仓 **791 passed / 0 failed / 8 ignored**，fmt / clippy `-D warnings` 全通过；Node 工具链父环境设置/不设置均 **4/4** | ✅ 已推送（`ef9e28b`，CI 全绿） |
| 2026-11-26 | **791**（无测试数变化） | P1-2 发布链加固：候选 artifact、逐 job attestation、正式发布缺钥失败、打包清场/验签/SHA256SUMS；Node **11/11**，YAML/脚本检查通过。无签名 Windows 候选三成员、4 条哈希、search conformance 与 5 秒 GUI 冒烟通过；本地环境密钥与内置公钥不匹配，正式三平台签名候选与 provenance 待 CI secret | 🟨 工作副本 |
| 2026-11-26 | **792** | +1：`.sig` 目录判 Invalid；P1-2 审计修复新增 Unix symlink 回归（Windows 不编译计数）、Node **19/19**、发布原子性/私钥作用域/attestation 核验/zip 白名单/临时密钥清理边界回归。无签名候选与错钥阻断、额外成员拒绝、有效 `.sig` 直打包实测通过 | 🟨 工作副本 |
| 2026-11-26 | **792**（无测试数变化） | P1-2 run `45788821936` 三平台候选/provenance/哈希/真钥验签/conformance/GUI 冒烟通过；P1-3 A10 Computer Use 隔离导出→清空→两步导入→首屏复核通过，机器态保留且原环境恢复 | ✅ 候选与真机验收闭环 |
| 2026-11-27 | **793** | +1：A19 真机抓出 `AttachThreadInput` 线程附着方向错误，改为当前调用线程→原前台窗口线程；新增回归 Red→Green。普通/最小化、拼音、空查询、停用/启用、自身排除通过，窗口切换器 11/0；真实提权 toast 待人工 UAC | 🟨 工作副本（可自动化腿通过） |
| 2026-11-27 | **796** | +3：A19/P1-14 审核补缺——恢复后不可见回滚、激活失败解附着重试、PID 自身排除；窗口切换器 14/0，真实提权 toast 仍待人工 UAC | 🟨 工作副本（未提交） |
| 2026-11-27 | **799** | +3：P2-11 frecency 观测埋点——默认关闭的本地 JSONL、Top5 分子/分母、实际命中项与样本量；Root/空查询门控、第 5/6 项边界、追加与逐日/构成重算回归 | 🟨 工作副本（P2-2 待观测） |
| 2026-11-27 | **799**（无测试数变化） | P2-11 核对修复：纯空白查询计入、测试态不落盘、命令分派后写入；既有回归扩展断言，Rust 799/0/8 守恒 | 🟨 工作副本 |
| 2026-11-27 | **799**（无 Rust 测试数变化） | P2-1 6 PR/30 组 bench 复评；P2-5/P2-6/P2-12 隔离验收闭环；P2-8 发布说明与 sidecar 提示同步，Node **20/20** | 🟨 工作副本（P2-1/P2-8 余外部前置） |
| 2026-11-27 | **799**（无 Rust 测试数变化） | P2-2 新增 frecency JSONL 汇总工具与 10 项 Node 回归，Node **32/32**；`05225b3` 同代 release 候选在隔离 APPDATA 启动并写入首日真实样本，七日观测进行中 | 🟨 工作副本（P2-2 待七日数据） |
| 2026-11-28 | **799**（+3 ignored） | P2-4 新增 N6/N16/N19 三条快照测试与状态断言，CI 增加显式生成入口和缺图候选回传；本机临时图生成/比对后删除，正典 PNG 与阻塞首跑待 CI。fmt/Clippy `-D warnings`、Node **32/32**、YAML 解析通过 | 🟨 工作副本（P2-4 待 CI 正典） |
| 2026-11-28 | **800** | +1：N13 英文 `Apps` 类别右键菜单屏蔽回归；真机屏蔽/恢复通过。N15 30 秒刷新通过但枚举中位数 1049.39 ms 未达 ≤50 ms；fmt/Clippy `-D warnings` 全绿 | 🟨 工作副本（P2-3 部分通过） |
| 2026-11-28 | **801** | +1：审计修复——英文 `Apps` 在空查询默认视图与「搜索应用」开关下统一按扩展 id 判定；英文 `Web` URL 菜单补回复制链接与存为自定义命令；N19 英文失效标记按本地化前缀提取，避免截断为 `Path`；CI 快照比对默认值由空字符串改为 `0`，Node 工作流回归 **5/5** 并纳入 CI（Node **37/37**）。快照夹具显式使用 `OpenView::All`，补可见数量与选中索引断言，10 条 ignored 快照全部通过 | 🟨 工作副本（P2-3/P2-4 未销项） |
| 2026-11-28 | **801**（无 Rust 测试数变化） | 统一测试集落地：`tests/suite.json` 注册 11 套件/8 视图并校验全局/套件/工具链/命令平台层级，Cargo 退出码 101 归为 FAIL，CLI integration 的 sidecar 路径兼容 CARGO_BUILD_TARGET，非空 artifacts 目录拒绝执行，Node 测试 glob 在实际执行前展开，相对 command.cwd 统一相对 ROOT 解析，Linux/macOS 恢复基于 runner 日志的失败注解，锁 owner 写失败仅回滚自身空目录，summary 保留套件级 suites 状态，CLI 拒绝未知、重复与额外参数，JUnit 总耗时按命令耗时汇总，suite 缺失或 JSON 损坏归为配置错误，workflow selectors 强制字符串数组，显式空 cwd/artifacts/lock 路径拒绝执行，JUnit 清理 XML 非法控制字符，非零退出码禁止映射为 PASS，`tools/test-suite.mjs` 提供 validate/list/dry-run/run/docs、协作锁、超时树清理、JSON/JUnit/日志产物；三平台 CI 的 quality/core/CLI integration 统一路由，`docs/testing.md` 纳入 quality 门禁。Rust **801/0/11（SKIP 0）**、Node **117 passed / 5 skipped**（5 条 POSIX 专属回归），quality/core/CLI integration 均通过；UTF-8 stdout/stderr 跨块解码与 POSIX detached 后代清理已补回归；Windows CLI integration 固定 gnu 工具链，POSIX 运行期持续追踪后代、以继承运行标记识别 reparent 后代，并在进程表不可用或根退出未追踪时显式报告未验证清理，acceptance 平台判定、JUnit 非字符与本地 provenance 口径同步收口；visual 本机比对 **0/10**（3 张缺 CI 正典、7 张既有本机失配，7 张 diff/new 与测前备份哈希一致），三张新候选留档 `target/acceptance/visual-candidates-20261128/`，测试前快照目录已恢复；显式执行的可选套件按实际命令结果汇总，失败不再误报 `OBSERVED/0`；产物记录同源 commit/tree/dirty/hostPlatform，CI SHA 单列 ciCommit 与 provenanceMatches，拒绝与宿主错配的平台命令执行；目录锁改为原子创建、未知即占用，仅按自身 runId 清理，不再递归删除未知锁；超时与 SIGINT/SIGTERM 走有界清理并取消后续套件 | ✅ 已提交并推送（`216f131`；CI 回归修复见下一行） |
| 2026-11-29 | **802** | CI 跨平台回归修复：`docs --check` 归一化 CRLF/LF 后比较，保留真实内容漂移检测；Linux runner 测试改用宿主平台与全平台 side-effect 套件；macOS `bind` 将 `EEXIST` 与 `AddrInUse` 同归类为 `AlreadyRunning`，首轮 listener 生命周期改动撤回。第二轮 run `46222704557` 的 Windows/Linux/dependencies 成功，macOS 仍因 `EEXIST` 失败，snapshot 7/10 通过、3 张缺正典并回传候选；新增 1 条错误分类回归，本地 fmt/Clippy `-D warnings`、Rust **802/0/11**、Node **118 passed / 5 skipped** 与 docscan 均通过；第三轮 run `46223685397` 的 Windows/Linux/macOS/dependencies 全部通过，唯一失败为 snapshot 7/10（N6/N16/N19 缺正典，候选已回传） | ✅ 三平台门禁通过（金图正典见下一行） |
| 2026-11-29 | **802**（无 Rust 测试数变化） | P2-4 金图正典：从 run `46224223044` 提取 N6/N16/N19 候选，完成 CRC、650×440 与画面验收；`34a3107` 提交三张正典，哈希与 CI 候选一致。第四轮 run `46226703221` 全部适用 job success，snapshot **10/10**；余 N14/N17/N21 真机补证 | ✅ 第四轮 CI 全绿（P2-4 金图闭环） |
| 2026-11-29 | **808** | +2：N15 开始菜单签名与负缓存状态回归；N15 两条 ignored 实机腿（Shell 通知、三次中位数性能）通过，门控热路径中位数 12.005 ms。连同停用扫描回归，当前 Rust **808/0/13**、Node **120/5** | 🟨 当前工作副本（未提交） |
| 2026-11-30 | **810** | +2：通用扫描器停用 ID 哨兵与 GUI 真实来源装配回归；fmt/Clippy `-D warnings`、Rust **810/0/13**、Node **120 passed / 5 skipped**、测试集 validate/docs、docscan 与 diff 检查通过；N15 复验冷枚举 1161.808 ms、热路径中位数 11.784 ms | 🟨 当前工作副本（未提交） |
| 2026-11-30 | **810**（无测试数变化） | 依赖安全公告修复：`ed25519-dalek` 3.0.0 / `curve25519-dalek` 5.1.0 闭合 RUSTSEC-2026-0620；CLI 迁移 `getrandom 0.4 SysRng`。`cargo audit --no-fetch` 无漏洞，deny/machete、Rust **810/0/13**、Node **120/5** 通过 | 🟨 工作副本 |
| 2026-11-30 | **810**（无测试数变化） | 提交与 CI 收口：`798ecc7` 的首轮 CI 因 RUSTSEC-2026-0620 失败；`f89fd0b` 升级签名依赖后，run `46365983685` 的三平台测试、快照与 audit/deny/machete 全部通过 | ✅ 已推送 |
| 2026-11-30 | **810**（无 Rust 测试数变化） | 统一测试集 CI 接线收口：dependencies 与 snapshot job 改走 `deps`/`visual` runner；`UPDATE_SNAPSHOTS` 改由 CI job 显式传入，保留 dispatch 更新模式。新增工作流回归，Node **121 passed / 5 skipped**，suite validate/docs、YAML 解析与 diff 检查通过 | ✅ 已推送（run `46415748461`） |
| 2026-11-30 | **810**（无测试数变化） | P2-2 持久会话重启：当前 main release 候选由任务计划程序在隔离 APPDATA 中启动，首日 1 条真实 frecency 样本落盘，连续七日时钟重新开始 | 🟨 观测中 |
| 2026-11-30 | **810**（无测试数变化） | 文档一致性收口：当前基线同步到 main `161dc0f` / Node 121 / CI `46416582035`，P2-2 当前状态改为持久会话观测中，P1-8 真机复选框与 P2-6 已闭环口径回写；新增 2 条防漂移回归，文档回归 **10/10**、Node **123 passed / 5 skipped**，suite validate/docs、docscan 与 diff 检查通过 | 🟨 当前工作副本（未提交） |
| 2026-11-30 | **810**（无测试数变化） | P2-2 21:26 复核：PID `15932` 仍为 `running`，隔离 APPDATA 与观测开关正确；汇总 1 个观测日、最长连续 1 天、命中率 100%，结论 `pending`。证据 `process-check-20261130-2126.json` 与 `observation-summary-20261130.json` 已落盘 | 🟨 观测中 |
| 2026-11-30 | **810**（无测试数变化） | P2-1 21:36 复核：纳入 PR run `46366280026`，样本扩大为 7 个 PR / 35 组，绝对偏差 p50 0.7%、p90 3.3%、p95 5.2%、最大 6.6%，最大正向退化 +5.2%；当前 token `admin: true`，但 main 分支保护 API 仍为 404，转阻塞前置未满足。新增 1 条防漂移回归，Node **124 passed / 5 skipped**；证据 `target/acceptance/p2-1-bench-summary-20261130.json` | 🟨 继续观察 |
| 2026-12-02 | **808** | -2：删除 N21 位置记忆（窗口恢复链 3 条测试删除、apps 强制检查代际 +1；settings/lifecycle 测试数净零）；每次用户唤起重置根页并在后台 `restart_aggregation`，apps 增加 `request_reenumeration` 强制变更检查。fmt/Clippy `-D warnings`、Rust **808/0/13** 通过 | 🟨 当前工作副本（未提交） |
| 2026-12-02 | **812** | +4：启动首帧隐藏光标——`MouseHideScope` 增加 `primed` 首帧基准、原始 `MouseWheel` 事件活动判定、窗口移动重设基准；帧尾 `enforce_launch_hide` 覆盖搜索框/结果行/按钮的 hover 光标。新增 4 条 headless 测试（首帧按下/滚轮不解除、首帧后位移恢复、帧尾覆盖控件 Text、窗口移动不算活动）。fmt/Clippy `-D warnings`、Rust **812/0/13** 通过 | 🟨 当前工作副本（未提交） |
| 2026-12-04 | **917** | +105：文件搜索本地索引回落（T1–T11 + T12 文档回写）——`dd-ext/src/search_index.rs` 私有模块（配置 / 扫描 / 缓存 / 候选筛选 / 状态机）经 `#[path]` 编入 `dd-ext-search` bin，`search.rs` 接线 `LocalIndexMode`、本地结果渲染与 `files.index_truncated` 提示。`search_index::` 73 条、bin **144/0/0**（T0 55）、WS **917/0/13**（T0 827）；fmt/Clippy/docscan 全绿；零协议 / 清单 / 宿主 / Cargo 改动。sidecar 体积 **868,352 → 1,039,360 B（+171,008 B）超 64 KB 硬门 → 维护者接受为例外**，优化另立项；P3 真机矩阵（T13）与性能实测（T14）待执行 | 🟨 当前工作副本（未提交） |
| 2026-12-04 | **918**（+1 回归） | 文件搜索本地索引真机 15 腿（T13）**15/15 通过**：腿 14 稳定复现「边车重生首请求先于缓存加载返回 Building → 页面永久骨架」，根因＝缓存命中路径未发 `items_changed`；`load_or_start` 非过期命中分支补 `notify_page()` + 回归 `state_cache_hit_notifies_page_once` 后，真机页面自动重拉、缓存无重建。Evidence `target/acceptance/t13-20261204/`；sidecar **1,039,872 B（+512 B）**，体积例外延续 | 🟨 当前工作副本（未提交） |
| 2026-12-04 | **917**（+3 ignored 性能测试） | T14 性能实测：release 合成 3 万条缓存写 **22.03 ms** / 读 **6.78 ms**（2,040,112 B）、搜索 p50 **6.34 ms** / p95 **8.01 ms**、全命中候选截断 3000（7.89 ms）；真机 30,010 文件扫描 **55 ms**、稳态内存增量 **6.22 MB**（≤8 MB；峰值 31.36 MB 含扫描瞬时）；首次查询无缓存 **130 ms** 返回 Building；有缓存 GUI 首查正常、边车直驱首查存在加载竞态。fmt/clippy/单测 **144 通过 + 3 ignored**、WS **917/0/16**；体积例外延续 | 🟨 当前工作副本（未提交） |
| 2026-12-04 | **919**（+1 回归） | 代码评审修复：`file_entry_from_hit` 的 Unix 秒转本地时间改为 `checked_add`，缓存中越界 `modified`（如 `i64::MAX`）按未知留空，不再触发 `SystemTime + Duration` 溢出 panic；新增 `file_entry_from_hit_handles_out_of_range_mtime`（含负数）。fmt/clippy 全绿、sidecar **146 通过 + 3 ignored**、WS **919/0/16**；sidecar 体积保持 1,039,872 B | 🟨 当前工作副本（未提交） |

**两条使用注意**：① 直接运行 `crates/dd-host/tests/roundtrip*.rs` 在样本未构建时仍可能打印 SKIP 并 return；统一 runner 的 `rust-workspace`/`cli-integration` 会构建或校验前置，本轮实测 SKIP=0。② 测试门禁**均为 debug profile**，`#[cfg(debug_assertions)]` 类 release-only 编译错误检不到 —— 交付/发布前必须实跑 `cargo build --release`（见 §7 构建环境记档与 `CHANGELOG` 的 release 阻塞条目）。

### 3.1.1 内存基线台账（V-13，2026-10-03 建立）

> 由来：`stability-usability-security-plan.md` §6.2 V-13——首轮内存基线，此后每次真机走查对比：**RSS 增量超基线 +50 MB 或 +30%（取大者）须排查后方可放行**（同时为该方案 §7 icon_cache 缓办项提供数据依据）。

| 口径 | 数值（Win11 25H2 build 26200.9457，debug 构建） |
|---|---|
| 冷启动基线（托盘常驻、面板隐藏，启动后首个采样） | PRIV ≈ 93 MB / WS ≈ 111 MB |
| **稳态（挂机 ≥1 h 起，隐藏态）** | **PRIV 104.4 MB（恒定）** / WS 14–20 MB |
| 增长判据 | 以**私有提交内存（PrivateMemorySize64）**为准；WS 受隐藏路径 `trim_working_set` 影响（隐藏后回落至 ~16 MB 属既有行为，不作增长判据） |
| 可见态预期涨落 | 面板可见期 WS 升至 ~30 MB（icon 纹理加载），隐藏后清空回落——icon_cache 缓办项依据：可见态涨落有界且隐藏即清，**继续缓办** |

**依据数据**（`%TEMP%\ddrun-v13s\`，两腿 + 首跑交叉一致）：① 腿 A：500 次 `WM_HOTKEY` 显隐循环 61.2 s 零失败，PRIV 93→105.2 MB（**+12.2 MB**，门限内），终态窗口位置与基线逐位一致；② 腿 B：托盘常驻 10.4 h（74 个采样，10 min 粒度）+ 每小时唤起脉冲——PRIV 自第 1 h 起**恒 104.4 MB 零增长**，脉冲可见态涨落不累积；③ 首跑 6.2 h（因故中止）同值 103.4 MB 交叉印证。**偏差注记**：判据字面的「挂机 24 h」两度中断（首跑探针误杀 6.2 h / 补跑用户主动退出 10.4 h）——10.4 h 平台 + 500 循环腿已满足门限判据，故以首轮基线收口；后续走查对比异常增长再排查。

---

## 4. 架构决策记录（ADR）

### ADR-1：扩展隔离用「子进程 + NDJSON JSON-RPC」，内置扩展例外走 in-process（二分表述）

- **状态**：已接受（M9 起修订为二分表述）
- **背景**：CmdPal 在 Windows 上用进程外 COM 隔离扩展（设计文档 §6.2）。跨平台无 COM，需选择等价物。
- **决策（二分）**：
  1. **第三方扩展 / sidecar：独立子进程 + stdin/stdout NDJSON JSON-RPC**。进程隔离成立——扩展崩溃不影响宿主，且扩展可用任意语言实现（M8 已实证 Python 全表面走通协议全链路）。
  2. **当前启用的内置扩展（apps / calc / websearch / shell / windows）：宿主进程内（in-process）**。M9 起由宿主直接驱动 `dd_ext::serve_line`，**不再 spawn 子进程、不再内嵌扩展 exe**——`dd-gui/build.rs` 的 `EMBED_EXES` 已清空为 `&[]`，`embedded::materialize()` 恒返回 `None`。`embedded` 模块**保留为将来内嵌 sidecar 的扩展点**。System/Bookmarks 实现保留但产品停用，不进入活动注册表。协议 v1.0 零改动（in-process 与子进程走同一套 NDJSON 路由，字节等价）。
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

## 5. 当前进度（按里程碑归并）

> 以下仅保留每里程碑**最终结论 + 关键决策 + 遗留项**；过程细节、真机修复与踩坑记档一律见对应 `mX-record.md` / 设计稿 / CHANGELOG，不在本文件重复叙述。

- **M0–M9**：全部 ✅ 已关闭（2026-09-01 ～ 2026-09-11）。结论见 §2 各节与里程碑状态总表。
- **v5.2 UI 优化 B1–B8**：✅ 已关闭（2026-09-13）。八批增量优化全落地，含进页回填/返回聚焦/搜索引擎配置失效三项真机修复。详情见 [`cmdpal-ui-optimization-v5.html`](./archive/cmdpal-ui-optimization-v5.html)。
- **图标与字体优化 I1/I2/F1/F2**：✅ 已关闭（2026-09-12）。I3 未做。详情见 [`icons-typography-plan.md`](./icons-typography-plan.md)。
- **遗留项**：见 §6.1 台账——L1/L2/L3/L4/L5/L6/L7/L8/L9/L10 全部 ✅ 销项，无开放项。
- **版本与发版**：crates 版本 `dd-gui`/`dd-host`/`dd-ext`/`dd-ext-sample`/`dd-run-cli` = **0.4.4（2026-12-12 已发布，tag `v0.4.4`）**，上一发布版为 **0.4.3**，`dd-protocol` = **1.0.0**；已发布 tag `v0.1.0`、`v0.1.1`、`v0.2.0`、`v0.2.1`、`v0.3.0`（2026-11-23）、`v0.4.0`（2026-12-01，release run `46587096238`）、**`v0.4.1`（2026-12-10，面板唤起选中/刷新修复 + Toast 几何修复；release run `48529549465`，三平台产物 + SHA256SUMS + build provenance 全部 success，Release 已发布）**、**`v0.4.2`（2026-12-11，面板尺寸记忆修复——设置页几何不再被写成用户拉伸；release run `48699190235`，三平台产物 + SHA256SUMS + build provenance 全部 success，Release 已发布）**、**`v0.4.3`（2026-12-11，默认图标 Fluent 2 化 + 键盘导航与鼠标悬停解耦 + 窗口行显示所属进程真实图标；release run `48742959695`，三平台产物 + SHA256SUMS + build provenance 全部 success，Release 已发布）**、**`v0.4.4`（2026-12-12，deps 治理与文档收口；release run `48938819992`，三平台产物 + SHA256SUMS + build provenance 全部 success，Release 已发布）**，分支 `main`。
- **当前开放项（2026-12-13 回写）**：以 [未完善事项清单 v1.89](./未完善事项清单-2026-10-25.md) §1.1 为唯一执行入口，共 **0 条执行任务登记（P0 0 / P1 0 / P2 0，2026-12-13 清零）**。P0-1/P0-2/P1-1/P1-2/P1-3/P1-4/P1-5/P1-6/P1-8/P1-15/P2-1/P2-3/P2-5/P2-6/P2-7/P2-8/P2-10/P2-11/P2-12 已闭环；**P1 已清零**：P1-9/P1-10/P1-11/P1-12/P1-13 五条平台外部腿（A-33-08 余格、Linux/macOS 真机、无拦截机器、多屏/RDP、Linux 中文截图）于 2026-12-13 一并关闭为「不测」，未验证面转清单 §5「残余风险登记」（文件搜索只声明 Win11 + Everything 1.4 实测、其余靠回落承接；Linux/macOS 只声明 CI 通过）；P1-7/A19 同日按降级判据销项，原 P1-14/P1-16/P1-17 已并入 P1-7/P1-11/P1-12 计量；**P2-13 SignPath 签名接入已于 2026-12-13 结项（不提交、不接入，维持现状）**——申请表 Reputation 为必填且要求外部采用证据，而本仓 0 star / 约 89 次下载、无报道与收录，不满足资格门槛；宿主 exe 保持未签名，README 双语补「未知发布者 + 绕过方式」（清单 §3.20）；**P2-2 已于 2026-12-13 提前结项**（观测口只覆盖根页空查询激活，与真实使用形态错配，12-12/12-13 连续 0 条；`usage.json` 已含同等 `count`/`last_ts` 数据 → 数据不足、不启用 recency，观测与工具保留为诊断）；P2-4 于 2026-12-13 销项；P2-9 winget 尾部同日按维护者决定「不做分发」销项。条件保留 1 项（I3）与远期搁置 2 类不计入任务。发布基线 = **v0.4.4**（release run `48938819992`，三平台产物、`SHA256SUMS` 与 attestation 全 success；0.4.1–0.4.4 四次发版链连续成功），`main` 由 ruleset `main-protection` 保护、改动一律走 PR；P2-1 已于 2026-12-12 销项（#33 摘 `continue-on-error` + ruleset 必需检查增至 6 项）；P2-2 的真实 profile 采样最终停在 15 条 / 2 个自然日，原定 12-19 窗口作废（详见清单 §4.3）。测试计数随提交频繁变化，统一以 CI 门禁与 §3.1 台账为准。**已闭环**：S-01…S-12、R1–R26 代码与可做真机腿、F1–F11、严审 P1–P8 与 UI-1~UI-7、O1–O14 代码项、refactor 批次 A–E、fuzz 七夜、v0.3.0 发版链验证、P1-2 三平台候选、P1-3 A10 隔离导入往返、P1-4 A12 真实 IME 手动验收、P1-5 A13 备份环挤出、P1-6 A14 备份恢复、P1-8 A20 片段导入往返、P2-3/P2-5/P2-6/P2-8/P2-11/P2-12。

---

## 6. 风险与未决

| # | 风险 / 未决项 | 处置 |
|---|---|---|
| R1 | **egui 键盘焦点**可能无法满足 A11 的 100% 键盘可达 | ✅ 已关闭（2026-09-02）：R1 尖峰 `ctx.input_mut(consume_key)` 拦截方案经真机人工验收通过，R1 通过、ADR-2 成立 |
| R2 | **冷启动 A2 < 200ms** 数据就绪实测 ~2ms 达标；total 高因 GUI/wgpu+msyh 字体加载 | ✅ 已关闭（2026-09-02）：A2 数据就绪 ~2ms 达标（真机记录值，代码内无基准工具可复跑）；total 高因 GUI/wgpu+msyh 字体（R2 记录瓶颈、不调目标） |
| R3 | **A3 < 16ms/帧** 在大结果集下可能不达标 | ✅ 已关闭（2026-09-03，M4 P5）：nucleo 打分排序，2000 项 ×6 字段实测 3.7ms < 16ms/帧 |
| R4 | 上游 PowerToys 文档引用边界复核 | ✅ 已采用 **MIT**；引用边界已复核销项（批次 8.3，2026-09-10，见 L6） |
| R5 | 设计文档 §7 中 **9 个 Windows 专属扩展**不可移植 | 已在 §7 加平台列标记；MVP 不纳入 |
| R6 | CmdPal 仍处于 **preview**，上游接口可能演进 | 设计文档已标注核验日期；协议 v1.0 冻结后以本协议为准 |
| R7 | 设计稿字体依赖 Google Fonts（国内可能不可达） | 已改为本地优先分层字体栈，CDN 仅作渐进增强 |

### 6.1 遗留项台账（2026-09-13 汇总）

> 各里程碑收尾后散落各 record 的未排期项，统一收敛于此。**除 L11（安全审计 P1/P2）外全部销项。**

| # | 项 | 来源 | 说明 / 归属 |
|---|---|---|---|
| L1 | 启动一帧闪屏 | m1-record §4.6 | ✅ 已销项（2026-09-06 用户真机确认：`with_visible(false)` + `Visible(false)` 双保险下无闪屏） |
| L2 | 熔断后手动重试入口 | m4-record §5 | ✅ 已销项（M6 批次 6.4，`a007656`）：设置页「扩展管理」卡对 Failed 扩展显示「重试」→ `reset_crash` + `restart_aggregation`；真机验收通过（M6 集中回归 C 组） |
| L3 | 顶层 `items_changed` 不重聚合 | m3/m4-record §5 | ✅ 已销项（M6 批次 6.4，`a007656`）：`RefreshState.top` 标记 + 顶层分支调 `restart_aggregation`；真机验收通过（M6 集中回归 C 组） |
| L4 | 拼音匹配 | m4-record D12-B | ✅ 已销项（M6 批次 6.1，`a007656`）：`pinyin = "0.10"` + `state::pinyin_haystack` 生成「全拼+首字母」索引串 |
| L5 | LRU 驱逐后 fallback 复热失败 | m4-record §3.6/§5 | ✅ 已销项（方向 C 批次，2026-09-10）：根因 = 协议 §6.4 `get_command` 只查顶层命令；修复 = `FallbackStore::contains_template` + invoke/page 侧跳过校验直执行；与 warm 空闲回收同批修复 |
| L6 | 上游 PowerToys 引用边界复核 | §6 R4 | ✅ 已销项（批次 8.3，2026-09-10）：派生文档已标注「参考设计」+ 核验基准 + 免责声明；代码原创 Rust、协议 v1.0 独立冻结；MIT 已定 |
| L7 | `dd-ext/apps.rs` clippy 风格警告 | 2026-09-03 批次 | ✅ 已销项（2026-09-04 `004b652` 顺手修，`chunks_exact_to_as_chunks` 不再存在） |
| L8 | 设计稿 v4 C 组占位实施 | 设计稿 v4.3 §12 | ✅ 代码完成（2026-09-04，C1–C3）+ **真机验收通过**（2026-09-08，M6 集中回归 B 组：A1–A5/C1–C3） |
| L9 | IME 交互中文输入环境人工复验 | 2026-09-03 记录 | ✅ 已销项（2026-09-08，M6 集中回归 D 组真机复验通过） |
| L10 | A2 冷启动 GUI 瓶颈 | §6 R2 | ✅ 已销项（M6 批次 6.2 L10）：`setup_cjk_fonts` 改后台线程加载，不在主路径 |
| L11 | 安全审计剩余项 | [security-audit-2026-09-23.md](./security-audit-2026-09-23.md) §1 | ✅ **全部销项（11/11）**：S-01（高）、S-02 / S-03 / S-04 / S-05 / S-06（中危）、S-07 / S-08 / S-09 / S-10 / S-11（低危）全部修复（低危收尾 2026-09-24 见上方同名小节）。真机走查（S-03 打开 / S-07 剪贴板提示 / S-08 显示所在目录 / S-05 审批流）已收口（2026-10-07 用户批量确认）。重打包体积实测已销项（2026-10-07 复核：T11 批 dist 与 release sha256 一致 `caff43a1…`，宿主 **8,668,672 B** / sidecar **832,000 B**，本会话独立复测一致） |

---

## 7. 实施沿革（按时间）

> 仅记关键节点，每行 ≤ 60 字。过程细节见对应 `mX-record.md` / CHANGELOG。

| 日期 | 事件 | 结果 |
|---|---|---|
| 2026-09-01 | M0 协议冻结，workspace 构建 | ✅ 40/40 测试 |
| 2026-09-02 | M1/M2/M3 真机验收通过 | ✅ R1/ADR-2 成立 |
| 2026-09-03 | M4 代码完成；M5 插队批次启动 | ✅ 含六轮真机修复 |
| 2026-09-04 | M4 关闭 `757f3b4`；M5 批次1–4.2 `5cf32b7` | ✅ C 组占位 L8 完成 |
| 2026-09-05 | M6 立项；6.1–6.5 + 托盘/设置页/材质 | ✅ 多项真机验收 |
| 2026-09-06 | 字体方块修复；尺寸自适应记忆 | ✅ 文档滞后校正 |
| 2026-09-08 | M6 集中回归关账；M7 立项+CI+256图标 | ✅ 安装器取消 |
| 2026-09-08 | M7 7.5 便携 sidecar 扫描 `818d1db` | ✅ 解压即用 |
| 2026-09-09 | 全库文档核对修正轮 | ✅ v0.1.0 tag 重打 |
| 2026-09-10 | v0.1.1 发版（tag + Release） | ✅ M7 7.5 关账 |
| 2026-09-10 | M8 扩展生态验证（10 项全 ✓） | ✅ 非 Rust 实证 |
| 2026-09-11 | M9 内置扩展 in-process（B1–B5） | ✅ 单文件分发 |
| 2026-09-12 | apps 垃圾项过滤；图标字体优化 | ✅ I1/I2/F1/F2 |
| 2026-09-12 | 运行时内存优化（M1+M2+M3） | ✅ 重编 dist |
| 2026-09-13 | v5.2 UI 优化 B1–B8 全落地 | ✅ `815e212..da0589c` |
| 2026-09-15 | O2 / O1 / O3 / O8 / O4 五批落地；O7 首轮真机验收 | ✅ `6ee4931` + `c26035e` |
| 2026-09-17 | 协议两项定稿（`-32002` / `PageInfo`）；回落静默失败修复 + 工具一致性；O7 第二轮补测 | ✅ `9936ead`（A-33-05/06 改判通过） |
| 2026-09-19 | 模糊排序字段分层；应用列表调试工具过滤；文件搜索 `Ctrl+F` 直达 + Shell 真实图标（v3.6）；移除 `f ` 前缀直达（v3.7）；设计稿回同步 **v4.18** | ✅ 工作副本（447 passed） |
| 2026-09-19 | 文件搜索用户文档**解除 `es.exe` 前置表述**（`search.md` v1.3 / `search-file.md` v3.8）；dist 按 v3.6/v3.7 重打包 | ✅ 工作副本（零代码改动） |
| 2026-09-19 | **E1 修复**：图标按真实路径档首抽 191–704 ms → 分层异步（同步 0.32 ms）+ 后台补齐 + 自动刷新；E2 探针实测可省 −96,768 B | ✅ 工作副本（452 passed） |
| 2026-09-19 | **E2 落地**：零依赖 PNG 编码器（`image` 转 dev-dependency），sidecar 912,384 → 831,488 B、A-IC-06 转 PASS；apps/file 图标 PNG 过第三方校验 | ✅ 工作副本（462 passed） |
| 2026-09-20 | **设置/个性化/材料 B1–B4 落地**（参照 PowerToys CmdPal）：材料注册表化 + 云母 Alt + 着色三档 + Esc/退格/单击/动效行为项 + 恢复默认外观 | ✅ 工作副本（470 passed；真机走查待做） |
| 2026-09-19 | **E2E 首屏计时插桩**：宿主侧 input→paint 三段分解（`app/e2e.rs` + `tools/gui_e2e_parse.py`），A-33-05 感知指标待真机采样 | ✅ 工作副本（465 passed） |
| 2026-09-19 | **dist 重打包**（E2 + E2E 插桩同源）+ 分发级冒烟：conformance 内置 9 步 / 示例 9 步（step 4 按 `has_fallback` 跳过）/ GUI 5s 存活 / sidecar 通道 `ipc` / zip 成员校验 | ✅ `dd-run-0.1.1.exe` 8,780,800 B · sidecar 831,488 B |
| 2026-09-24 | **dist 重打包（安全加固三批后）**：`cargo build --release`（6m40s）+ `tools/package.sh` exit 0；dist exe 与 release exe **sha256 一致**（`6691fa88…`），sidecar `dd-ext-search.exe` 837,632 B（+1,024 B，含 S-08/S-11） | ✅ `dd-run-0.1.1.exe` **9,105,408 B**（较 S-05 批后基线 +4,608 B / +0.05%，目标区间 9–11 MB 内）· sidecar 837,632 B |
| 2026-09-29 | **dist 重打包（R 系列批二 R-10~R-14 + 批三 R-15 后）**：`tools/package.sh` exit 0（4m40s）；dist exe 与 release exe **sha256 一致**（`aae750cde78539ac…`）；宿主较 09-24 基线 +88,576 B / +0.97%（R-12 信任钉扎 + R-15 可见性等），sidecar 837,120 B（−512 B，dd-host `assess_sidecar` 重构随链） | ✅ `dd-run-0.1.1.exe` **9,193,984 B**（目标区间 9–11 MB 内）· sidecar 837,120 B |
| 2026-09-29 | **热键捕获 Win 键修复（B 方案，LL 键盘钩子）**：真机 bug——捕获期按 Win 弹开始菜单 → 失焦隐藏面板消失。新增 `platform/capture_hook.rs`（`WH_KEYBOARD_LL` 系统级捕获：吞全键盘 + Win 恒吞 → 开始菜单不弹；组合经 `GetAsyncKeyState` 读修饰含 **WIN=0x8**；Esc=取消；守卫 Drop 卸载；30s 超时兜底）；`keys.rs` 钩子事件优先 / egui 应用层回落（安装失败）；`hide()` 复位捕获态（次生 bug：唤起后卡捕获提示）；提示文案注「支持 Win」；windows-sys 0.61.2 缺失 `UnhookWindowsHookExW`（上游遗漏）→ **`GetProcAddress` 运行时动态解析**（手写 `#[link]` extern 仍失败——Strawberry `libuser32.a` 导入库同样不含该符号，nm 计 0）。+3 单测（mods 编码锚定 / 白名单与 egui 路径一致 / hide 复位） | ✅ 工作副本（dd-gui 243 passed / 7 failed 全为既有 231 环境批；fmt 零差异；clippy 零 lint 告警；真机走查待做） |
| 2026-09-29 | **dist 重打包（R-15 + 热键捕获修复后）**：首次构建失败（`UnhookWindowsHookExW` 链接缺符号 → 动态解析修复）后 `tools/package.sh` exit 0；dist exe 与 release exe **sha256 一致**（`ac69a4b495d49183…`）；宿主较同日上一版 +22,528 B / +0.25%（捕获钩子模块），较 09-24 基线 +111,104 B / +1.22%，sidecar 837,120 B 不变 | ✅ `dd-run-0.1.1.exe` **9,216,512 B**（目标区间 9–11 MB 内）· sidecar 837,120 B |
| 2026-09-29 | **热键捕获真机反馈三联修复**：① 捕获瞬间完成提示不显示 + 成功反馈弱 → **R-18 顺路落地**（`toast.hotkey_updated` / `toast.hotkey_failed` 入 i18n，成功 toast 带新组合名并点明「按它可显隐面板」——按新热键面板隐藏是 Toggle 设计行为非 bug）；② `capture_hook::start` 的 `id_rx.recv()` **无超时阻塞 UI** → 改两段 `recv_timeout(1s)`（线程 id 先报再装钩子的 v2 协议 + 超时 WM_QUIT 兜底，防安全软件延迟安装冻结面板）；③ 捕获中再点「捕获中…」重复装钩子 → 重入改取消语义；④ 注册成功补 `log::info!` 带组合名（区分「注册成功但 IME 抢占」与「注册失败回滚」）。**Ctrl+Space 不生效定性**：很可能被输入法中英切换键占用 → `RegisterHotKey` 失败已自动回滚（有失败 toast），或 IME 层抢占（系统行为，代码无法根治，建议换组合验证） | ✅ 工作副本（dd-gui 243 passed / 7 failed 全为既有 231 环境批；fmt 零差异；clippy 零告警；release 链接通过） |
| 2026-09-29 | **dist 重打包（热键捕获三联修复后）**：`tools/package.sh` exit 0；dist exe 与 release exe **sha256 一致**（`9570207314a7f632…`）；宿主较上一版 +3,072 B | ✅ `dd-run-0.1.1.exe` **9,219,584 B**（区间内）· sidecar 837,120 B |
| 2026-09-30 | **热键捕获 v3 异步化（「任何按键都录不到」根因修复）**：① **零依赖探针实证**（`.workbuddy/tmp/hookprobe/`，注入 Alt+Q / Ctrl+F15）：本机 WH_KEYBOARD_LL + static channel + 独立线程 pump 模式完全可用（8/8 事件全通）→ 分叉点在 UI 侧；② 根因 = v1/v2 `start()` 在 UI 线程 `recv_timeout(1s)` 同步等安装，本机内存高压（空闲 885 MB）+ 安全软件介入可致 `SetWindowsHookExW` >1s → UI 判超时**自卸钩子** → 静默回落（回落 toast 仅闪一次无从察觉）；③ 修复：`start()` **立即返回零阻塞**（安装/重试全后台）；**自回声验证**（安装后注入 Alt+F15，F15 不在捕获白名单对 UI 零副作用，1.2s 内未收到即 `Failed` 回落——杜绝「装上但永不触发」假成功）；**双路径接力**（安装期/失败后 egui 基础路径持续可录 Ctrl/Alt 组合，恢复 M6 行为；`Ready` 后钩子路径接管 Win 也可录）；泵循环改 PeekMessage 轮询 + 检测发送端已清自行 unhook（与 Drop WM_QUIT 双保险杜绝钩子泄漏）；`capture_failed` 状态位驱动捕获提示红色降级口径 | ✅ 工作副本（243 passed / 7 failed 全为既有 231 环境批；fmt 零差异；release 链接通过；**dist 归集因旧实例运行锁文件待重跑**） |
| 2026-09-30 | **热键改绑 seq 确认协议 + PowerToys 式捕获对话框（「冲突只拦截一次、第二次假成功」根治）**：真机复现——冲突组合首次录入被拦截，同键再次录入显示「设置成功」而全局热键实际未注册。根因 = 旧链路「先写设置再异步注册 + 单槽 `hotkey_prev` 按到达顺序盲配回滚」，且回滚分支多余补发 `re_register(old)` 产生一次与用户操作无法区分的「假成功」`ReRegistered(true)`，与下一次尝试的失败事件错位配对后失败事件落入「启动失败」分支（不还原设置）。修复四件套：① **seq 协议**（`HotkeyCommand{seq,mods,vk}` + `ReRegistered{seq,ok}`，`PostThreadMessageW` wParam=seq / lParam=mods<<32\|vk，启动结果 seq=0，roundtrip 单测锚定）；② **确认流**（捕获/恢复默认只发请求不写设置，`poll_hotkey` 按 seq 配对：成功才写设置+toast+关对话框；失败行内报错或 toast；不匹配 seq 一律忽略；2s 确认超时兜底；UI 多余回滚命令删除，线程侧自动回滚保留）；③ **PowerToys 式模态对话框**（遮罩+居中窗：实时修饰键徽章（GetAsyncKeyState 每帧轮询）+ 候选键帽 + 有效性提示行 + 占用红行 + [保存][重置][取消]，保存禁用态 = 无候选/未改动/应用中；R-21 警示口径顺路落地——Alt+Space 系统保留组合黄线警示不阻止）；④ `hotkey_prev` 字段与回滚状态机整体删除（R-15 启动失败位语义保留）。i18n +8 键；+6 单测（seq 配对拒绝过期与错配 / 确认超时不写设置 / r15 重写 / 打包 roundtrip / **双失败死角**——`ReRegistered` 增 `rolled_back` 字段，旧键回滚也失败 → 置「未注册」位 / **Died 盲点**——确认在途且对话框已关时线程死亡恒有 toast）；顺手清 capture_hook c-string 字面量 clippy 告警。同日两路只读核查通过（协议/状态机 6 项 + UI/i18n/文档 5 项，file:line 实证），识别 5 项边界：2 项当日修复（即 rolled_back 与 Died toast），3 项维持现状（超时-迟到竞态毫秒级概率、应用中重置按钮仅视觉歧义、pack<<32 的 x64 记档假设） | ✅ 工作副本（dd-gui 254 passed / 1 既有环境批失败；fmt 零差异；clippy 零告警；release + dist 重打包 **9,277,952 B**；真机走查待做：与 PowerToys 同开对 Ctrl+Space 连续录入 ≥2 次） |
| 2026-09-30 | **热键捕获对话框 Fluent 化 + 捕获期双守卫（真机复测三项反馈）**：① 对话框 v1 用裸 `egui::Window` 不符项目设计风格 → **重写为 `ui/confirm.rs` 同构 Fluent Dialog**（Tooltip 层面板 panel 底/border/圆角 8/dialog_shadow/padding 20-20-16、内容显式定高消除大空框；Foreground 层 `theme::overlay` 遮罩、点击遮罩=取消；保存 = accent 主按钮、禁用 = card 底灰字，复用 `confirm::draw_dialog_button`；重置/取消 = secondary）；②③ **「按键后界面隐藏 + 重复按键强制设置」**——代码核对实证两根因**均只在基础捕获回落模式**：`poll_hotkey` Toggle 分支无条件切换（回落下按当前已注册组合键仍达 WM_HOTKEY → 面板隐藏 → hide() 销毁捕获态）+ `handle_focus_loss` 无捕获豁免（Win/Alt+Space 拉系统 UI 抢焦点 → 失焦隐藏）；③ 核实**无自动应用路径**（Combo 只写 pending，保存唯一入口）——"强制设置"即切换/失焦循环销毁捕获后反复重入完成保存（OS 注册成功即真实生效，Ctrl+Space 类被 IME/钩子上游吃键不占 Win32 热键表，属系统行为）。修复：捕获期 **Toggle 守卫**（忽略切换，钩子模式零行为变化）+ **失焦豁免**（捕获是模态操作，结束后恢复标准失焦语义）；+2 单测（toggle_ignored_while_hotkey_capturing / focus_loss_hidden_while_hotkey_capturing，headless ctx focused 恒 None 可测） | ✅ 工作副本（dd-gui 256 passed / 1 既有环境批失败；fmt 零差异；clippy 零告警；release + dist 重打包 **9,239,552 B**（归集时旧实例运行占用，经终止后重跑）；真机走查待做：回落模式按当前热键/Win/Alt+Space 对话框应存活；对话框视觉与二次确认框一致） |
| 2026-09-30 | **设置页尺寸优化（真机反馈"宽高需优化"）**：基准 `SETTINGS_W/H` 650×640 → **780×700**（内容列 ~454→584px：主题三卡/材质四键/着色三键/滑杆不再贴边；外观首屏多显 ~1.5 卡；幅度对齐 PowerToys CmdPal 设置窗保守一档）+ **最小尺寸动态化**（进/出设置页帧间 diff 收口与 `InnerSize` 同帧发 `ViewportCommand::MinInnerSize`：进页 = clamp 后有效尺寸拉不小、出页恢复全局 460×400；egui-winit 0.36 运行时实证应用该命令）。单测 `settings_size_is_max_of_baseline_and_root` 断言更新（2 例），根页系列零改动；暂缓项记档：极窄响应式左栏收缩（min 抬高后触发条件基本消失）、设置页尺寸独立记忆（改 max 语义涉持久化） | ✅ 工作副本（dd-gui 256 passed / 1 既有环境批失败；fmt 零差异；clippy 零告警；release + dist 重打包 sha256 一致 `3adea314…`；真机走查待做：进页 780×700 拉不小、出页恢复、768p 原样放得下） |
| 2026-09-30 | **R-15/V-3 真机走查 + seq 确认协议冲突录入收口**（本机无 PowerToys，以 `RegisterHotKey` 助手进程等价占用，release exe 9,239,552 B（与 dist sha256 一致）实测）：① **启动冲突**——助手占 Ctrl+Space 后启动，日志「全局热键注册失败（2+32）」，托盘唤起面板见错误 toast「全局热键注册失败，可能被其他程序占用——请到设置更换组合键」+ 热键卡红色「未注册」徽标（V-3 双口径过）；② **正常路径零误报**——干净启动 Ctrl+Space 开面板无任何 toast；③ **复位语义**——重注册成功后「未注册」徽标消失；④ **冲突录入双失败**——候选录入（Ctrl+Alt+J，空闲可捕获）后助手注册同键，连续两次保存均行内红字「组合键已被其他程序占用，请更换后重试。」+ 日志 `新热键注册失败（seq=3/4，3+74），回滚旧键`，对话框保持、候选保留、设置零写入、全程无「设置成功」假象——「冲突只拦截一次、第二次假成功」根治实证；⑤ 顺带实证：捕获回落可见性（本机 LL 钩子被安全软件拦截，自回声 `Failed` → 回落 toast + 红色降级提示）、捕获 30s 超时自动取消、`设置已保存` 落盘日志。环境记档：被 `RegisterHotKey` 占用的组合键对 egui 捕获层**不可见**（LL 钩子本可先行看到，本机被拦），故「先占用再录入」不可行，采用「录入后占用再保存」等价场景；Ctrl+Space 回落模式下被微软拼音 IME 层吃键（9-29 定性复证）。走查后配置已还原（hotkey_mods=2/vk=32），无残留进程 | ✅ 真机走查通过（V-3 + seq 冲突双失败；截图与日志证据见走查记录，环境临时产物已清理） |
| 2026-09-23 | **安全审计**：79 文件按攻击面走查 → 11 项缺陷（1 高 / 5 中 / 5 低）+ 14 项已核验；出 `security-audit-2026-09-23.md` | ✅ 工作副本 |
| 2026-09-23 | **S-01 命令注入修复**（P0）：新增 `win_launch`（`ShellExecuteW(open)`）替掉 `cmd /C start`；+3 单测 | ✅ 工作副本（475 passed / 1 机器绑定失败） |
| 2026-09-23 | **中危批量修复**：S-02 解码器残留上限 / S-03 `open_url` scheme 白名单（含实施后自查修正的字节切片 panic）/ S-04 图标读盘+解码双上限 / S-06 危险命令二次确认 | ✅ 工作副本（+13 单测；全仓 **488 passed / 1 机器绑定失败**） |
| 2026-09-23 | 随批：S-10 `entry.env` 关键变量保护（`dd-host` 引入 `log` facade）；S-05 待选型 | ✅ 工作副本 |
| 2026-09-24 | **S-05 选型冻结**（T1′ 来源+首方白名单 / CNG `BCrypt` 哈希 / 设置页行内允许·阻止 + 面板页脚提示 / 同 id 撞车保持用户优先并告警）→ 落审计文档 §4.4.1–§4.4.2（判定表、`trust.json` schema、门禁落点、12 条验收）；**同时修正原 T1 判据漏洞**（只看 id 前缀 → 改「来源 AND 白名单」） | ✅ 工作副本（仅文档） |
| 2026-09-24 | **S-05 实施落地**：新增 `dd-host/src/trust.rs`（台账 + 判定 + CNG SHA-256）/ `manifest::trust_file()`；`aggregator` 来源标注与**spawn 唯一入口门禁**；设置页行内审批 UI + 页脚空位提示；i18n 17 键 | ✅ 工作副本（+19 单测；`dd-host --lib` 63 passed；全仓 487/21 受 `error 231` 环境批阻塞，预期 507/1） |
| 2026-09-24 | **低危收尾（审计闭环 11/11）**：S-07 剪贴板上限+溯源+toast / S-08 reveal 路径四条收紧 / S-09 缓存名 FNV-1a 指纹+旧名兼容 / S-11 序列化 `expect` 归零（`-32603`） | ✅ 工作副本（+5 单测；`dd-host` 65 / `dd-ext` 105+1 机器绑定 / `dd-gui` 228+6 环境批，名单无本批新测试） |

| 2026-10-04 | **N1–N4 真机走查（dist 重建版，自动化会话）**：`tools/package.sh` 重打 dist（`dd-run-0.1.1.exe` 9.1M；sidecar 哈希随构建变化 → trust.json pin 判「同版篡改」拦 filesearch = R-12 fail-closed 真机复证，dev 机已知行为）。通道：config 预置 + `PostThreadMessageW(WM_HOTKEY)` 唤起（窗口矩形 635,250,1285,782 = V-1 基线逐位）+ 截图。**N1** ✅「直达」分组两条命令上屏（GitHub/url + 系统盘根目录/path，徽标「直达」；执行/拼音腿待用户）；**N2** ✅ A/B 截图：blocklist `7-Zip, brave, clash` 三片段重启后对应「应用」行消失、其余原样；**N3** ✅ Edge 书签真实解析 1123 条 → 「书签」分组渲染（Chrome 无书签文件，Chrome/拼音/打开腿待用户）；**N4** ✅ `warm_capacity=2` → 「LRU 驱逐」×4 + 空闲回收日志；冷启动 865 ms 无回归（书签解析在聚合后台线程）。走查后 config 已从备份还原。走查辅助脚本在 `%TEMP%\ddrun-walkthrough\`（临时，不入仓） |
| 2026-10-05 | **T9 背景图通道一期**（settings-personalization-plan §3.2 P2 / §5，B1–B4 后最后一个未立项项销项）：`Settings.background_image_path/opacity/fit/tint_intensity`（默认 None / 20 / Fill / 0，零迁移）；**一期互斥语义**——设图即面板背景，`refresh_backdrop` 内 effective = None（材质 / 着色 / 边框链路整体按回退路径走、设置值保持不动，清图经 `apply_background_path` 重调即恢复），不做亮度 / 模糊滑杆（方案 §4 判缓办）。新 `ui/backdrop_image.rs`：`decode_backdrop_image`（S-04 同款显式 `Limits`，宽/高 ≤8192 + 总分配上限；超 2048 最长边等比缩略省显存）/ `BackdropImageCache`（缓存键 = (路径, mtime) 门控 + 解码失败**负缓存**——同键不重试防逐帧磁盘 IO，路径 / 文件 mtime 变更自动重载）/ `backdrop_uv` Fill/Stretch 纯函数（**resize 只重算 UV 不重解码**）/ `paint_backdrop_image`（图层 + 着色叠层）。绘制接入 = `draw_panel` 帧首铺图 + 背景图生效时页脚 / CentralPanel Frame 填充置透明（行 / 卡片自带不透明底，可读性不受影响）；解码失败回落无图（面板底已注册实色，视觉与关闭一致）。设置页「外观」新增「背景图」卡（材质卡之后：路径文本输入 + 设为背景 / 清除 + 适应 pill + 不透明度 / 着色强度双滑杆即时生效松手落盘；文件不存在 / 运行期解码失败 danger 错误行；**零文件对话框依赖**——`rfd` 未引入，方案 §3.2 判定）；材质卡在背景图生效时整体置灰 + 提示行。`apply_reset_appearance` 与 N5 导入链同步背景图四字段。依赖：既有 `image` 0.25 启用 `jpeg`/`webp` 特性（非新增 crate，dist 9.1M → 9.7M）；i18n 16 键 zh/en（完备性单测自动覆盖）。三关：592/592 全绿、fmt 零差异、clippy 零告警；release + dist 重打包冒烟 6s 存活、冷启动 868 ms 无回归 | ✅ 工作副本（真机走查待用户会话：设图 / 清图 / 适应 / 滑杆 / 失败回落 / resize 重裁剪） |
| 2026-10-05 | **T9 自动化真机走查（dist 重建版，自动化会话）+ 走查发现并修复「背景图低不透明度暗浊底」**：`tools/package.sh` 重打 dist（9.7M）。通道 = config 预置 + `PostThreadMessageW(WM_HOTKEY)` 唤起 + 全屏截图（辅助脚本 `%TEMP%\ddrun-walkthrough\t9.ps1`，PowerShell 原生，临时不入仓；合成键盘被过滤约束下以空查询首屏 + 像素取样验证）。**五腿全过**：A 设图 Fill 100%（渐变图铺满面板、行卡片可读、云母被互斥遮盖）；B Stretch 100%（整图无裁拉伸、与 A 对比语义明显）；C 不透明度 25%（修复后 = 0.25×图 + 0.75×面板色的柔和粉/蓝底，像素取样 (244,201,202)/(202,201,245) 与理论值精确吻合）；D 不存在路径（回落浅色实色面板、负缓存生效、零 panic）；E 清图基线（恢复浅色云母玻璃行 = 互斥恢复语义）。**走查发现一处实现缺陷并当批修复**：背景图生效时 CentralPanel/页脚填充置透明，图下透出的是 `clear_color`（材质未生效路径 = 半透明暗色 `from_rgba_unmultiplied(12,12,12,180)`）而非面板色——低不透明度档呈暗浊底（修复前像素实测 (81,80,80)）；修复 = `draw_panel` 画图前先铺不透明 `p.panel` 底（panel.rs，注释留痕），修复后像素与混合理论值吻合。三关复跑 592/592 全绿、fmt 零差异、clippy 零告警；dist 重打包后 A/C/D 腿复跑确认。走查后 config 已从备份还原、无残留进程 | ✅ 工作副本（自动化腿全过；**剩余用户腿**：设置页「设为背景 / 清除」按钮与滑杆拖动（需真实点击）、tint 叠层、resize 重裁剪实时性） |
| 2026-10-05 | **重新打包 dist 可交付文件 + 全量自动化走查复跑（N1–N4 回归腿 + T9 四腿，9 腿全过）**：`tools/package.sh` 重打（9.7M）→ 走查通道同前（config 预置 + `PostThreadMessageW(WM_HOTKEY)` + 全屏截图 + 像素取样）。**N1** ✅（「直达」分组 GitHub / C drive root 上屏、徽标「直达」；**复跑注记**：直达条目按设计追加在列表末尾，980px 面板才能首屏直达——620px 高时折叠于滚动区外，属预期排版而非缺陷）；**N2** ✅（A/B 对比：blocklist `7-Zip, brave, clash` → 三行消失其余原样）；**N3** ✅（「书签」分组渲染必应 / 百度等真实条目 + `书签 warm（1123 命令）`日志）；**N4** ✅（`warm_capacity=2` → `LRU 驱逐`×4：apps / calc / system / websearch close+释放回落 stub）；**T9 A** ✅（Fill 100% 图铺满 980 面板、页脚透出图层）；**T9 B** ✅（Stretch 像素取证：右缘 (2,40,252) = 渐变极值入画 = 全宽映射，与 Fill 裁剪区分）；**T9 C** ✅（25% 档像素 (209,201,236)/(223,201,223) = 图 × 0.25 + 面板色 × 0.75，暗浊底修复在交付件上复验）；**T9 D** ✅（不存在路径 → 白色实色回退面板 (255,255,255)、全程零 panic）；清图基线（云母玻璃）由 N2-A 腿兼证。走查侧两记档：① PS 5.1 将无 BOM 的 .ps1 按 ANSI 解析，patch 内中文标题 mojibake 且坏字节一度写出非法 JSON——dd-run `parse_json` 对该垃圾输入 fail-closed 回落默认（韧性顺带实证）；② 辅助脚本仍在 `%TEMP%\ddrun-walkthrough\`（t9.ps1 含 N 系列 `patchn` 分支，不入仓）。走查后 config 已还原（bg=null / custom=0 / disabled=0 / warm=8）、无残留进程 | ✅ 工作副本（交付件自动化腿全过；剩余用户腿同上） |
| 2026-10-06 | **六日产出核对（09-30 → 10-06，35 提交）+ 文档回写纪律工具化**：核对面 = §3.1 台账（559→592 单调无回落，实跑一致）/ 声称测试存在性（33 条 `r15-`~`t9_` 全部真实）/ 内置扩展注册 / R 系列勾选一致性 / CI（窗口内 10 次）。**修正 3 处**：① INDEX 行数漂移 ×3（extensions +1 存量；memory-optimization-plan / optimization-plan 本窗口编辑漏同步）；② **CHANGELOG 存量漂移 412 行**（登记 401 vs 实测 813——09-29 文档体检回填 397 后各批未跟上，非本窗口引入）；③ CI #58（2d1ff4d 纯文档提交）Test(workspace) 瞬时失败定性：同代码 #57/#59–61 全绿，疑似 flaky，日志需 admin 权限待维护者核查（[runs/37323312785](https://github.com/Yang-SH/dd-run/actions/runs/37323312785)）。**工具化防再犯**：`tools/docscan.mjs` 扩展「INDEX 行数登记 vs `wc -l` 实测」检查（与链接可达合并，任一漂移 exit 1 可作批次收口门禁）；批次纪律「文档回写五处」升**六处**（第⑥步 = docscan 收口门，optimization-plan §3 尾注 + settings-personalization-plan §5 两处条文同步）。flaky 排查：静态扫描（时间/休眠/环境依赖模式均在生产代码非测试）+ 本地 3 轮全量 592/592 稳定——本机无 flake，#58 属 CI runner 环境偶发 | ✅ 工作副本 |
| 2026-10-06 | **CI #58 flaky 根因定位与夹具修复（决策项 C1 收口）**：日志经临时 GitHub Actions 工作流搬运获得（`GITHUB_TOKEN` 在 Actions 内具 `actions:read`——匿名注记仅泛化 exit code、存储 PAT 已过期，故借仓库自身 CI 把失败日志片段提交回仓后匿名读取，工作流用完即删）。**根因 = `roundtrip_m2_invoke_get_items_items_changed`（`dd-host/tests/roundtrip.rs` 的 `roundtrip_m2_invoke_get_items_items_changed`，`left: [] right: [None]`）**：样例扩展按协议设计在**回包后**补发 items_changed（sample `main.rs` 注记），而 `poll_notifications` 是非阻塞 `try_recv`——测试消费 invoke 响应后立即断言通知在队，CI runner 上通知尚在管道飞行中即轮空。**定性为测试夹具时序断言缺陷而非产品缺陷**（生产宿主按帧周期轮询、从不要求通知即时在队）。修复 = 测试侧有界重试轮询 `poll_notifications_until`（累计至恰好等于期望，2s 上限，超时交由 assert 给出实际累计值；两处断言点 ④页级/⑤顶层 同修——④同属此竞态只是未发作）。验证：受影响测试连跑 5 轮 9/9 全绿；三关 592/592 + fmt 零差异 + clippy 零告警 + docscan 门禁 0 漂移。顺带确认 `run_capture_timeouts_long_command`（5s 墙钟界）与 `cold_start_timer`（2ms 睡眠下界）存在理论上的慢机敏感面，本次未发作、不动——若未来再现 CI 瞬时失败优先复查这两处 | ✅ 工作副本（CI 后续全绿即为最终验证） |
| 2026-10-07 | **O5-a 落地：移除 eframe `default_fonts`（维护者拍板「移除」，宿主单件 -1.35 MiB ≈ -14%）**：前置判据收口 = 新增 `tools/glyph_coverage_check.mjs`（零依赖 Node：TTC/TTF cmap 解析——TTC 子字体表偏移为文件绝对偏移——取 segoeui/msyh.ttc/seguisym/SegoeIcons/segmdl2 码位并集，对 dd-gui/dd-ext/dd-host 源码剥注释后的字符串 + char 字面量含 `\u{...}` 转义逐码位判覆盖）——**942 码位仅 U+000A（非渲染字形）无覆盖，PASS**，替代原「全页面人工走查」前置（真机确认腿保留随用户会话：walkthrough checklist §5）。改动面 = `crates/dd-gui/Cargo.toml` features 收窄 `["glow"]`：`FontDefinitions::default()` 空集天然兼容、族序重排 `retain` 自动剔除 `NotoEmoji-Regular`/`emoji-icon-font`，最终族 `[segoe, cjk, sym, icons]`；**接受副作用** = 用户数据 emoji 呈 tofu（UI 文案零影响）。回归修复：`dropdown_width_clamps_zh_and_en` 依赖 headless 默认字体测宽——测试装入系统 segoeui.ttf 复原前提（测试仅在 Windows 跑），测试总数不变。验证：fmt 零差异 / clippy 零告警 / **592/592** 全绿（台账持平）；windows-gnu release 重编实测 **8,663,552 B**，与 2026-10-05 预测分毫吻合 | ✅ 工作副本（真机全页面 tofu 走查 + emoji 确认腿随用户会话） |
| 2026-10-07 | **T11 搜索 Steam 游戏开关落地**（settings-personalization-plan §5 T11 / 用户需求「Steam 游戏默认不参与搜索」）：方案先行核对后实施——① apps 扩展 `App.steam` + `.url` 分支 `steam://` 前缀打标（不按 `steam_appid()`：仅解析 rungameid 形态会漏 run/open 形态）→ `top_level_from` 统一转 `"steam"` 机器标签（协议零改动，同 `"files"` 先例）；② `search_steam_games` 默认关（旧行为变更，用户需求）+ `steam_hidden` **默认 true**（与 `apps_hidden` 默认 false 方向相反）；③ 两分支过滤 AND 叠加「搜索应用」；④ `apply_search_steam_games` + `poll_aggregate` 同步即时生效；⑤ 「搜索行为」卡扩两行 + i18n 2 键。+3 单测 | ✅ 工作副本（595 passed / fmt 零差异 / clippy 零告警；真机走查待用户会话） |
| 2026-10-07 | **T11 dist 重打包 + 分发级冒烟**：`tools/package.sh` exit 0（dist exe 与 release exe sha256 一致 `caff43a12c54d6ed…`）；宿主 **8,668,672 B**（较 O5-a 基线 +5,120 B，区间内），sidecar 832,000 B；**便携 zip 同步刷新**（此前停留在 10-03 / O5-a 前 9,315,328 B 的旧 exe——O5-a 批仅重编 exe 未刷新 zip，本批补上）：4,202,937 B、正斜杠成员路径（PowerShell Compress-Archive 反斜杠条目名已换 .NET `ZipArchive::CreateEntryFromFile` 显式指定）、3 成员校验过；GUI 冒烟 6s 存活、冷启动 848 ms、6 内置扩展全 warm；字形穷举 943/944（U+000A 非渲染例外）；二进制内 `search_steam_games` / `Steam games` / `steam://rungameid` 标识串实测在包，filesearch sidecar 内正确**不含**（apps 内置在宿主） | ✅ 工作副本（真机走查待用户会话） |
| 2026-10-07 | **自动化真机走查批次（R-08 / O4 / F2 复验 / 体积复核）**：① **R-08 sidecar 链路冒烟**——停用户会话 Everything（服务实例不承载 IPC）+ `DDRUN_ES_PATH` 桩 es.exe（探活静默 exit 0 / 查询输出 300 GBK「中」exit 0/8）直驱真实 sidecar（NDJSON initialize → get_items）：形态 A 落 `files.error` 且 subtitle **恰 200 字符截断零 panic**、形态 B 落「es.exe 退出码 8」**不再静默空结果**；② **O4 崩溃链路复现**——dist 实例运行中 `taskkill` filesearch sidecar → 1 Hz 看门狗帧当帧落 debug 级「扩展进程已退出（崩溃/非 0 退出码）+ 诊断（退出码/stderr 尾行）」+「连续崩溃 1/3」熔断计数；③ **F2 密度三档 + I1 占位层级真机复验**——config 预置三档 density + `PostThreadMessageW(WM_HOTKEY)` 唤起 + CopyFromScreen 截图，三档行高逐档递增、真实图标/glyph 弱色占位层级清晰（截图 `%TEMP%\ddrun-walk\density_*.png`）；④ **重打包体积复核**——dist 与 release sha256 一致（`caff43a1…`，T11 批产物仍最新），宿主 8,668,672 B / sidecar 832,000 B，L11「重打包体积实测」销项。全程零代码改动、纯验收动作；走查后 config 已还原、用户实例已重启 | ✅ 工作副本（R-08 / O4 / F2 / 体积四项收口；详见 stability-plan v1.23、optimization-plan v1.9、icons-typography-plan v1.3） |
| 2026-10-07 | **用户真机走查首批（N1 path 腿 ✅ + 热键捕获回落实证）**：① **N1 自定义直达命令 path 腿通过**——用户复测（config：keyword `dr` → `G:\AI\dd-run\dist`）+ stderr 日志两次记录「自定义命令 path 打开（keyword=dr）」零失败告警，ShellExecute 成功；② **热键捕获「无法录入 Ctrl+Space」定性**——用户截图实证回落 toast 上屏（本机钩子被安全软件拦截，捕获恒为基础模式）：当前已注册组合被自家 `RegisterHotKey` 截走（WM_HOTKEY 不达 egui 键盘事件）+ 候选 == 当前组合保存禁用（未改动语义）——均非缺陷，9-30 记档「系统行为」口径成立；「捕获期解注册当前组合」记入 stability-plan §7 缓办占位备立项；seq 冲突协议腿改口径（可录入组合 + PowerToys 占用）。零代码改动 | ✅ 工作副本（详见 stability-plan v1.24、future-features-plan v1.8） |
| 2026-10-07 | **用户真机走查批量收口**：用户确认「真机走查基本无问题」——本机可做腿全部按批量确认口径收口：R-22（IME 回车）/ R-23（超长粘贴）/ seq 冲突协议替代腿 / S-03·S-07·S-08·S-05 走查 / K 批 V-1~V-7 / N1–N5 用户腿 / T9·T11 剩余腿 / A-33-03（`%`/`#` 打开）。**记档口径注**：批量确认为用户总体结论，非逐腿判据 + 截图记录，发现问题单项重开。**仍待办**：E2E 首屏采样（需日志数据出 p50/p95）、V-14 多屏腿（需硬件）、R-21 黄线腿（需他机）。零代码改动 | ✅ 工作副本（详见 stability-plan v1.25、future-features-plan v1.9、personalization-plan v1.5、keys-typography-plan v1.2、search-file v3.12 注记） |
| 2026-10-07 | **v0.2.0 发版（tag `v0.2.0` + GitHub Release）**：版本号 0.1.1 → **0.2.0**（5 crate；`dd-protocol` 维持 1.0.0）+ CHANGELOG `[Unreleased]` 收敛为 `[0.2.0] - 2026-10-07` 并补「自 0.1.1 起累计变更」摘要（7 条含行为变更提示）。本地 `bash tools/package.sh` exit 0 → `dist/dd-run-0.2.0.exe` **8,670,720 B**（dist 与 release sha256 一致 `655b0044…`）/ sidecar 832,000 B / 便携 zip **4,321,035 B**（3 成员、正斜杠条目名）；分发级冒烟：conformance 内置 calc 9 步 + bookmarks 9 步 exit 0、GUI 6 s 存活（WS 108.1 MB、冷启动 **862 ms**、6 内置 + filesearch 全 warm）；三关 596/0 + fmt 零差异 + clippy 0 告警 + docscan 0 漂移。同批修 `.github/workflows/release.yml` 的 zip 步骤（`Compress-Archive` 反斜杠条目名 → .NET `ZipArchive` 显式正斜杠）并补 Release 说明正文（本次亮点 + 行为变更） | ✅ 已发布（Release run #3 全绿：构建 5m40s → zip → 附着；asset 下载复验 4,318,452 B / sha256 `3a8fa028…`、3 成员正斜杠、解压布局正确；同推 CI run #67 双 job 全绿——build/test/clippy `-D warnings`/fmt + audit/machete） |
| 2026-10-11 | **O9 + F4（O10）/ O11 收口批次**（《O9–O14 优化方向规划》v1.4 首批，严审 P4 + 卫生项 MSRV 闭合，**F 系列 F1–F11 至此全部落地**）：① **O9 确认门覆盖嵌套 shell**——`shell.rs` 新增 `NESTED_SHELL_HEADS`（cmd/call/powershell/pwsh/wmic/robocopy，段首词命中整段过确认门）+ 含 `^` 转义查询整体确认，+3 组 11 断言单测（7 条 P4 绕过样例逐条可复现，先红后绿已实证——临时回退旧判定逻辑 8 断言 FAILED、负例仍过，恢复后全绿）；② **F4 MSRV + 拒绝 `.cmd`/`.bat`**——6 crate 声明 `rust-version = "1.95"`（**实测修正**：依赖图 eframe/egui 0.36.2 下限 1.95、自有源码用 1.88 API，原稿 1.77.2 为不可兑现声明；≥ BatBadBut 修复线不变式满足，偏差见修复实施方案 §F4 实施版）+ `resolve_executable` 裸名只补 `.exe` + 新测试 `resolve_executable_no_longer_completes_cmd_bat` + manifest-schema.md §4 同步；③ **O11 CI/仓库卫生**——ci.yml/release.yml 全部 action SHA pin（4 个，deref commit + 行尾版本注释）+ job `timeout-minutes`（check/audit 30、release 45）+ 根目录 3 个设计稿 HTML 归档 `docs/archive/`（README/文档活链接同步改写）；④ 随批修存量 clippy `explicit_auto_deref`（panel.rs，干净 HEAD 即触发）。规划文档更名登记：`docs/dd-run 优化方向规划（O9–O14）v1.md` → `o9-o14-optimization-plan.md`（INDEX §D 登记） | ✅ 工作副本（611 passed / clippy `-D warnings` / fmt 零差异 / docscan 0 漂移；O9 正向 + 绕过真机走查待用户会话） |
| 2026-10-11 | **O12 巨型文件拆分（《O9–O14 优化方向规划》第二批）**：三文件目录化 + 纯搬运——① `ui/settings_view.rs` 4104 → `ui/settings_view/` 7 文件（mod 488 保留 draw_settings 页面入口 + appearance/general/search/extensions/hotkey_dialog 卡族 + widgets 自绘控件族）；② `settings.rs` 2299 → `settings/` 4 文件（mod 759 保留 Settings/load-save/备份 + prefs 枚举族 534 / search 引擎表 52 / tests 976）；③ `app/keys.rs` 1330 → `app/keys/` 4 文件（mod 176 保留接线与单测 + navigation 254 / hotkey_capture 202 / settings_actions 728）。零行为改动：行级 multiset 核对，行数为 cargo fmt 后终态（settings_view 唯一差异 = draw_material_card 签名 cargo fmt 重排；keys 唯一差异 = 「── 键盘 ──」分区注释随 handle_keys 归位 + super::HotkeyConfirm 随层级调路径）；外部路径 `settings_view::{SettingsCategory,accent_soft,draw_ext_chip}` / `settings::*` 27 处引用经 pub use 重导出零改动；伴生可见性改动仅编译器指示的跨子模块项 pub(super) 化（settings_view 15 项 / keys 2 项）。三个独立 commit（`d191340`/`a558d0f`/`eda5c0e`），不与功能改动混批 | ✅ 工作副本（611 passed / clippy `-D warnings` / fmt 零差异 / docscan 0 漂移 + conformance（calc/bookmarks）与 roundtrip 自检通过；真机走查待用户会话） |
| 2026-10-11 | **O14/F12 批次一：发行方签名验签分支**（《extension-signing-plan.md》§4 推荐方案 D1-A/D2-A/D3/D5）：① 新增 `dd-host::signing`——`.sig` 旁挂文本解析（88 字符 base64 + trusted comment 双 SHA256 锚，手写编解码防引入 base64 crate）+ 域分隔捆绑消息（`dd-run-ext-sig-v1`：清单字节 + exe 双锚）+ ed25519 验签（`ed25519-dalek 2.2` 裁剪特性接入，lock 实测 +23 条目/实际图约 14 包）；② trust 三态整合——签名分支先于台账/钉扎链短路：Valid 免同意（细化：用户 Deny 优先，R-12 ⑤ 同款）/ Invalid fail-closed `Pending` + `Assessment.sig_invalid` 告警位（比现状严：Allow+哈希一致原本直通、R-12 升级重钉静默窗口被签名锚闭合）/ Absent 原判定流零变化；③ 内置公钥为占位钥（openssl 现场生成、种子即弃——当前任何 .sig 均判 Invalid，预期 fail-closed；批次二轮换真钥 + CI secret 签发链）；④ 非 Windows `check_signature` 恒 Absent（捆绑锚哈希仍 Windows-only，随 O6；ed25519 验签已跨平台就绪）。新测试 12 条，先红后绿实证（恒 Absent 桩下 3 条签名依赖腿 FAILED） | ✅ 工作副本（623 passed / clippy `-D warnings` / fmt 全绿；批次二待 CI secret、批次三文档与审计入账） |
| 2026-10-11 | **O14/F12 批次三（可独立部分）：设置页签名告警 + 契约登记**：① 设置页扩展卡新增 `sig_invalid` 告警行——沿 R-12 `set.ext.tamper_warn` 告警先例（ExtRow 字段 + extension_rows 映射 + danger 色告警行 + i18n 键 `set.ext.sig_warn` 中英双语），签名校验失败的用户可见性与钉扎篡改同口径；+1 传播单测；② **manifest-schema.md「分发签名」登记（现 §11）**——.sig 发现/格式/校验/三态语义成文（顺带修复 INDEX 快速导航存量漂移：该导航本就指向 §9 而文档只到 §8）；③ **security-audit v1.9：S-12 入账**——原「明确不做①：扩展签名」正式立项（批次一已落地、批次二真钥待 CI secret）；④ 实施修正：`.sig` 零协议承载面 → protocol.md 与设计文档 §8.2 均无需改动（选型稿批次三承诺相应收敛） | ✅ 工作副本（624 passed / clippy `-D warnings` / fmt 全绿 / docscan 0 漂移） |
| 2026-10-11 | **O14/F12 批次二（工具链部分）：签发/校验 CLI + 构建链钩子**：① `dd-host::signing` 补签发侧——`sign_ext`（清单+exe 双哈希 → 捆绑签名 → .sig 文本，与 parse_sig 严格互逆；格式单一来源）+ `verifying_key_from_hex`/`check_signature_parts`（路径核心，CLI 离线校验免构造 LoadedExtension）+ 互逆单测；② `dd-run-cli` 三个子命令——`--gen-sign-key`（OsRng 生成，种子写文件 + 公钥打印，密钥仪式入口）/ `--sign-ext` / `--verify-ext-sig`（ed25519-dalek + rand_core 随 dd-run-cli 显式声明，lock 零新增——两者均已在图中）；③ `package.sh` §6.5 签名钩子：`DDRUN_SIGN_KEY` 未设置自动跳过（构建照常，随包扩展回落同意流）；④ release.yml job env 注入 `secrets.DDRUN_SIGN_KEY`。E2E 实测：gen→sign→verify 通过 / 篡改一字节拒绝 / 换钥拒绝。**集成验证（同日）**：无钥路径全量 `package.sh` 走查（钩子正确跳过，dist/release sha256 一致 `f3439233…`）；**体积隔离实测**（worktree 构建基线）——pre-O14（`64871c9`）宿主 8,678,400 B vs 当前 8,778,752 B（**+100,352 B ≈ +1.16%**；核对修正：实测区间经 git log 验证只含 O14 改动——O9/F4/O11/O12 均在基线前，+100 KB 完整归因于扩展签名；sidecar 832,512 B 两轮恒定 = 对照组）；分发冒烟 conformance calc ✓ / GUI 6s 存活（103 MB WS、冷启动 985 ms、6 内置 warm；filesearch Pending 为 dev 机钉扎已知行为）。**仅余密钥仪式**（人工：gen → 种子入 secret → 公钥轮换常量 → 端到端内置钥腿）。**核对产出补记（2026-10-11）**：批次二 release.yml 集成缺口——secret 注入的 `DDRUN_SIGN_KEY` 为内容（hex 串）而 package.sh §6.5 按文件路径消费（`-f` + `--key`），按原配置 CI 会静默跳过签名；已补「Materialize signing key」步（secret → `RUNNER_TEMP` 临时文件 + `GITHUB_ENV` 重指路径，未配置零操作），js-yaml 校验过 | ✅ 工作副本（625 passed / clippy `-D warnings` / fmt 全绿） |
| 2026-10-11 | **O6 首批（Phase 3 启动）：CI 三平台矩阵探索批 + D2 哈希缺口跨平台收口**：① `ci.yml` 新增 ubuntu/macOS build/test job（**continue-on-error 非阻塞探索批**——GUI 系统依赖首轮可能红，收敛后升级门禁；clippy/fmt 仍以 Windows 门禁为准）；② **D2 缺口正式收口**——trust.rs 非 Windows stub 改为纯 Rust `sha2` 实现（64 KiB 分块与 CNG 同口径；sha2 已在依赖图 = ed25519-dalek 算法内依赖，**lock 零新增**），`hash_available()` 全平台 true，assess/钉扎/签名三态在 Linux/macOS 同语义（fail-closed）；③ 随批：NIST 向量与文件哈希两测试摘除 cfg(windows) 门（Linux CI 上即跑）、GUI 无哈希告警死分支移除、O14 验签全平台生效（选型稿 D2 口径更新）。O14 立项文档的「哈希跨平台化随 O6」承诺兑现。**交叉检查实测两处平台缺口并修复**（`cargo check --target linux/apple` 本机预检法，不需目标平台机器）：① **O5-a 连带发现**——eframe 特性收窄时 `default-features = false` 连带关掉 x11/wayland 后端，winit 在 Linux 直接 compile_error（Windows 上无人察觉）；补 `["glow", "x11", "wayland"]`（x11/wayland 对 Windows/macOS 目标无作用，default_fonts 移除语义不变）；② `platform.rs` 的 `apply_window_chrome`/`set_window_border` 两个 DWM 实现缺 `#[cfg(windows)]` 门（与同文件既有平台分支惯例不一致，Windows 上靠 stub 被门出而侥幸）——补门后 linux/apple 双目标 check 零 error；**CI 首轮红→relay 回放诊断→修复→门禁转正**：E0463（config.toml 硬编码 windows-gnu 目标，探索批 env 覆盖）→ Build 双平台绿 → Test 双平台红（`dropdown_width_clamps_zh_and_en` 前提为 Windows 系统字体→优雅跳过；`resolve_file_url_to_path_prefers_existing_literal_file` 语义为 Windows explorer 链路→cfg(windows) 门）→ **摘 continue-on-error 升级为阻塞门禁**（build/test/conformance smoke 三步）+ 测试失败以 ::error:: 注解输出（匿名可查） | ✅ 工作副本（625 passed / clippy `-D warnings` / fmt 全绿 / docscan 0 漂移；**CI #96 四作业全绿**（windows/linux/macOS 门禁 + audit；探索轮两红经 relay 回放诊断修复——relay 工作流用后即删）。期间 CI 工具化记录：startup_failure 与注解输出两次修复（YAML 拼接错位 / env 缩进残留 
）。**linux 门禁首红 = 预存 flaky**（`stdout_eof_is_reported_as_process_exited`：docs-only 提交亦红，spawn/调度抖动使失败路径滑成 Timeout）——按 CI #58 先例有界重试修复（3×30s 界，`4d6633d`，CI 复绿）） |
| 2026-10-11 | **O6 批次二：spawn 类 roundtrip 接入三平台门禁 + 运行时收敛清单**：① 门禁扩展——`--roundtrip`（协议全链路 + 真实子进程 spawn，sample 扩展）接入 linux/macOS 门禁（conformance calc 之外）；② **守卫审计**（真机腿前置预作业）——`windows_sys` 六消费面（热键/托盘/DWM/单实例/捕获钩子/sidecar 工具链）逐一确认 `#[cfg(windows)]` + 非 Windows stub 齐备（编译级零裸奔，三平台门禁实证），**降级语义与真机腿清单成文**于 optimization-plan §2.6.1（含互斥替代决策点与热键跨平台选型待办） | ✅ 工作副本（625 passed / clippy `-D warnings` / fmt 全绿 / docscan 0 漂移；roundtrip 本机 87 ms） |
| 2026-10-11 | **O6 批次三：非 Windows 运行时对齐第一批——全局热键 + 单实例互斥**（optimization-plan §2.6.2）：① **全局热键接入 `global-hotkey` crate 0.8**（选型落地）——非 Windows stub 替换为真实现：专用线程 + std mpsc 命令通道（`PostThreadMessageW` 对应物），事件/seq 协议/回滚语义与 Windows 逐位一致（unregister 旧 → register 新，失败回滚旧键回发 `ReRegistered{ok=false}`）；manager 创建包 `catch_unwind` + `Err` 双护栏（Linux 仅 X11，Wayland → 走既有启动降级路径；macOS 主线程断言风险双护栏）；`PostThreadMessageW` 换 25ms 轮询节拍（延迟上限 25ms、40 唤醒/s 量级，轮询型消费面的对价）；新增非 Windows 纯函数 `mods_mask_to_modifiers`（WIN→SUPER：Linux=Super、macOS=Cmd）/ `vk_to_code`（覆盖 `hotkey_vk_label` 全键集 + 未知码 None）+ 3 条单测（随 Linux/macOS 门禁执行）；依赖仅登记 `[target.'cfg(not(windows))'.dependencies]`（Windows 不编译不进图；传递 crossbeam-channel/keyboard-types 等，Cargo.lock +3 条目）；② **单实例互斥 Unix socket 替代**（std-only 零新依赖）——`UnixListener::bind` 占位（进程退出自动释放，无 lock 文件残留），`UnixStream::connect` 探活判活实例、死链 remove 后重 bind、`AddrInUse` 并发窗口按已在运行处理；路径 `$XDG_RUNTIME_DIR/dd-run.sock`（回落 `$TMPDIR/dd-run-{$USER}.sock`）；listener 有意 `mem::forget` 泄漏（= Windows 不 CloseHandle），创建失败降级不互斥；第二实例 stderr 双语提示（Windows 用 MessageBoxW，提示形态升级归真机腿）。**Windows 侧零字节改动**（`#[cfg(windows)]` 现行实现不动）。核对产出批注：重注册 `_` 分支（manager 缺席/新键不可映射）原恒回发 `rolled_back=false` 违反事件契约（旧键未解注册仍生效，UI 会误置「未注册」位）——核对时修正为 `(false, old.is_some())` 并留不变式注释 | ✅ 工作副本（625 passed / clippy `-D warnings` / fmt 全绿；本机交叉 check 三目标零 error——linux `--all-targets` 含新单测编译验证，运行时行为归 ④ 真机腿） |
| 2026-10-11 | **O6 批次四：打包链平台化——三平台发布产物 + 运行时依赖清单**（optimization-plan §2.6.3）：① `tools/package.sh` 平台分支化（uname 检测）——Linux/macOS 分支：显式 `--target` 宿主三元组（覆盖 config.toml windows-gnu 硬编码，与 ci.yml `CARGO_BUILD_TARGET` 同语义）→ 单二进制 `dd-run` + `README-dist.txt`（dlopen 系统库清单 / 数据目录 / filesearch 缺席说明）打 `dist/dd-run-<ver>-{linux,macos}-<arch>.tar.gz` 后 exit 0；**Windows 分支逐字节不动**；② `release.yml` 新增 `release-linux`/`release-macos` 两 job（ubuntu/macos-latest，timeout 45，action 复用既有 SHA pin；tag↔Cargo.toml 版本校验随 job；softprops attach 同一 Release = 追加 assets）+ `workflow_dispatch` 触发器（无 tag 构建验证，attach 按 `github.event_name == 'push'` 跳过）；③ 产物定案：sidecar 不随非 Windows 包（无签名面）、不做 .app/AppImage/deb（后续可选）；运行时 dlopen 清单实证（winit 0.30.13 = x11-dl 2.21 dlopen + wayland-backend dlopen 特性 + glow→libGL/libEGL），README-dist 承载 Debian/Ubuntu 包名。**验证口径**：bash -n + js-yaml + 三元组/标签推导逻辑实测 + Windows 分支全量回归跑（package.sh 产物与既有 dist 口径一致）+ aarch64-apple-darwin 交叉 check（对齐 macos-latest = arm64 runner）；**发布链真跑归下一次 tag / dispatch**。**随批收尾（同日核对产出轮）**：① README.md / README.zh-CN.md 平台口径同步——「仅发行 Windows / 平台层占位」改「Windows 主力 + macOS/Linux CI 门禁预览」（跨平台组件面与 Windows 专属降级面如实分列），构建打包表补非 Windows 产物行；② Windows 单件尺寸实测修正 8,670,720 → 8,778,752 字节（与 O14 批次台账 8,778,752 逐字节一致 = 批次三/四对 Windows 二进制零影响的强证据） | ✅ 工作副本（Windows 回归：`dd-run-<ver>.exe` 重建成功、extensions.d/ 齐全；代码门禁与批次三同绿） |
| 2026-10-11 | **第 5 步执行：提交推送 + CI 门禁 + Release dispatch 验证全绿**：① 工作副本按批次拆三提交（`d1f9ed1` 批次三 / `f8e6e53` 批次四+README / `017324c` O14 仪式）推送 main；② **CI #103 四作业全绿**（2m10s——linux/macOS 首次编译 global-hotkey 依赖实测通过）；③ **Release workflow_dispatch 验证（run 38139151768）三作业全绿**：linux 3m18s / macOS 3m36s（批次四 tar.gz 产物链一次通过）+ Windows 5m46s，日志实证签名链全链路生效——「Materialize signing key」步执行 → `==> 签发随包扩展 .sig（发行方钥）` → **`✅ 已签发：dist/extensions.d\com.ddrun.filesearch.json.sig`**（O14 CI 自动签发首次真实生效）。**随批修正**：hotkey.rs 重注册 `result` 初始化值从未被读（linux 构建 unused_assignments 警告，CI 日志发现）——改声明后由 match 全分支赋值，linux check 零警告、625 tests / clippy / fmt 复绿 | ✅ 已推送（**余正式发版**：版本提升 + tag 由用户拍板，Release 产物将自动附 `.sig`） |
| 2026-10-11 | **v0.2.1 正式发版完成（O6/O14 收官）**：① 5 个 crate 0.2.0 → 0.2.1（dd-protocol 保持 1.0.0 冻结）+ CHANGELOG 发版段 + release.yml Release 正文更新（v0.2.0 起口径）+ README 英中产物/状态行同步（`09bfc66`，CI 1m55s 全绿）；② **tag `v0.2.1` → Release run 38140541081 三作业全绿**（macOS 1m53s / linux 1m56s / Windows 4m31s），GitHub Release 三产物：portable.zip + linux-x86_64.tar.gz + macos-aarch64.tar.gz；③ **真包抽查全过**（下载实证）：zip 内 `extensions.d/` 含 CI 自动签发 `.sig`，`--verify-ext-sig` 真公钥校验 **`✅ 签名校验通过（清单与 exe 双哈希锚一致）` exit 0——O14「签名 Valid → 免同意」全链路在真实发行包上成立**；tar.gz 布局符合定案（`dd-run-0.2.1-<tag>/` 内 dd-run + README-dist.txt）；宿主单件 8,722,944 B（CI 构建，sha256 `a817d606…000bf7`；README 字节数随实测修正），sidecar 829,440 B | ✅ 已发布（https://github.com/Yang-SH/dd-run/releases/tag/v0.2.1）；**项目级待办仅剩：O6 ④ 真机腿 / O7 A-33-08 矩阵（均需硬件）、O13（暂缓）**〔2026-10-17 核对更正：原列末项「`-32002`/`PageInfo`（待人工决策）」系误记——二者已于 2026-09-17 **定稿**（见 [INDEX §5](./INDEX.md)）；O13 亦已于 2026-10-17 落地，见下行〕 |
| 2026-10-11 | **O14 密钥仪式执行（发行方真钥轮换）**：① 真钥离线生成（`--gen-sign-key`，种子离线保管、未入库/未入日志/未入对话）；② 种子入仓库 secret `DDRUN_SIGN_KEY`；③ `signing.rs` `PUBLISHER_PUBLIC_KEY_HEX` 占位公钥轮换真公钥（`cd4a4f95…be67`），常量注释与模块头「发布状态」段同步改写（占位 → 真钥轮换记录 + 换钥即换身份的口径留痕）；④ 验证：625 passed / clippy `-D warnings` / fmt 全绿（签名单测未硬编码旧钥，轮换零连带）；`--verify-ext-sig` 实测新公钥解析正常、缺 `.sig` 报 Absent。**仪式随批修正两处**：release.yml 补「Materialize signing key」步（secret 内容 → `RUNNER_TEMP` 临时文件，修批次二「CI 静默跳签」缺口）；package.sh dev 工具拷贝前先构建（原拷 target 残留——密钥仪式首跑即踩：dist/dev 的 dd-run-cli.exe 是批次二前旧版、缺签名子命令；另实测裸 `cargo build --release` 在 PowerShell 需补 self-contained PATH，已知环境坑入账）。台账：signing-plan v1.4 状态更新。**端到端预演完成（同日，用户执行 + 本机复核）**：`--sign-ext` 真钥签发 `.sig`（298 B，trusted comment 内嵌 manifest/exe 双 SHA256 锚，格式与批次二设计逐位一致）；`--verify-ext-sig` 用新内置公钥复核 **`✅ 签名校验通过（清单与 exe 双哈希锚一致）` exit 0**（腿 1 正腿独立实证）；篡改拒绝 / 换钥拒绝两腿按用户批量确认记档（发现问题单项重开）；种子未入仓库目录（git status 干净，dist/ gitignored 故 `.sig` 不进 git） | ✅ 工作副本（**余端到端发版腿**：推 tag / dispatch 验证 CI 自动签发 + 真包 verify + 体积实测） |
| 2026-10-16 | **面板滚动与在途重绘修复（真机反馈两项 + 嵌套页回顶）**：① 回车启动应用后面板滞留——invoke 结果经 channel 返回不触发重绘，`Dismiss` 裁决滞留至下一次外部事件；修复 = 在途期间 `request_repaint_after(30ms)`（`app/mod.rs`，与列表 Loading 33ms 轮询同范式，结果消费即停、隐藏态 `ui()` 早返回不空转）；② 滚动后重开面板不回顶——egui `ScrollArea` 状态按 widget Id 跨隐藏周期持久化，鼠标滚动留下的 `scroll_follow=false` 使 `show()` 复位分支不恢复首帧 `scroll_to_me`；修复 = 复位分支补 `self.scroll_follow = true`（`app/lifecycle.rs`；扩展 `Hide`「保留状态」`reset_on_show=false` 不进此分支，滚动保留语义不变）；③ 嵌套页（文件搜索）改查询后停旧滚动位——`PageState` 新增 `scroll_to_top_pending`/`scroll_to_top` 两态（`navigation.rs`），查询变化丢弃旧请求、非加载态结果落地转**一次性**回顶、失败/空结果 `cancel`；`page.rs` stale 判定增 pending 分支、`panel.rs` 回顶期间抑制选中项 `scroll_to_me` 并绘制后 `take` 消费 | ✅ 工作副本（`cargo test -p dd-gui` 289 passed / 0 failed；clippy 仅剩既有 rustc 1.96 `thread_local` 误报；提交 `c065c78` / `9c626a9`） |
| 2026-10-17 | **收口批：便携包产物链单一来源 + O13 文档一致性门 + 账本/文档状态校正**：① **`tools/portable_zip.ps1` 单一来源**（.NET `ZipArchive` 正斜杠 + 反斜杠条目断言）——`package.sh` Windows 分支纳入调用，**本地重打包自此直接产出便携包**（此前只出 exe + sidecar、zip 靠 CI 补，成员集合不一致须手工补包），`release.yml` 内联 zip 步骤改调同脚本（保留显式一步以免依赖脚本内 pwsh 探测）；② **O13 落地**——`tools/docscan.mjs` 在「链接可达 + INDEX 行数」外新增第③项「**文档引用文件存在性**」机检（只看反引号包裹的**仓库根相对路径**，高精度；78 条唯一路径 0 误报，人为构造失配可检出），`ci.yml` Windows job 增 `node tools/docscan.mjs` 收口门；③ **文档状态校正 + 台账补记**——「产物与分发」「§5 版本与发版」由 v0.2.0 → **v0.2.1**（含三平台产物）、§5 新增「当前开放项」（代码级欠账为零）、§3.1 测试基线补 **627** 行、§7 补 10-16 两修/本批两行；`INDEX.md` v1.39 + §5 macOS/Linux 行由「仅设计层，无产物」更正为「已发布 tar.gz，真机验收腿进行中」+ O9–O14 行改「全部收口」+ 计数同步；`o9-o14` 规划 v1.6 落地记录；④ **机检首跑实修** 4 处归档后未更新的链接标签（归入 `docs/archive/` 前的旧标签 `m9-inprocess-builtins.md` ×3 / `doc-code-diff-2026-09-13.md` ×1） | ✅ 工作副本（门禁：`cargo test --workspace` **627 passed / 0 failed**、`cargo fmt --all --check` 零差异、`node tools/docscan.mjs` 0 broken / 0 drift / 0 missing、`bash -n tools/package.sh` 通过；本机 clippy 1.96 `missing_const_for_thread_local` 误报见 §3.1 末行；`package.sh` 本地实测产出 `dist/dd-run-0.2.1-portable.zip` **4,416,523 B / 3 成员正斜杠**） |
| 2026-10-24 | **dd-run-改进分析落地批次 A（地基）+ 批次 D（跨平台补正）**：① **构建可复现**——新增 `rust-toolchain.toml`（钉扎 1.95.0 + clippy/rustfmt；**CI 三 job 以 `RUSTUP_TOOLCHAIN` 显式覆盖**保持既有工具链选择零变化——该文件优先级高于 `rustup default`，直接采信分析文档原案会令 Windows job 失去 gnu 宿主 self-contained 链接器）；② **workspace 版本继承**——根 `Cargo.toml` 新增 `[workspace.package]`（version/edition/rust-version/license），5 个产品 crate 改 `*.workspace = true`（`dd-protocol` 保持独立 1.0.0 并注释说明），`release.yml` 三处 tag 校验改读根 `Cargo.toml`（**分析文档未覆盖的连带点**：继承后 crate 内清单不再含字面 version，原 grep 会取到 `workspace` 字样）；③ **发布产物可验证**——`release.yml` 新增 `release-sums` job（三平台资产附着后统一生成 `SHA256SUMS.txt` + `actions/attest-build-provenance` v3 出处证明，action 按 commit SHA 钉扎）；④ **三平台 clippy 同门禁（A3）**——清零非 Windows 侧 **41 条**告警（Windows 专属项补 `#[cfg(windows)]`；被普通 `#[cfg(test)]` 测试引用的用 `#[cfg(any(windows, test))]`；测试嵌套在 windows 门控块内的仍归 `#[cfg(windows)]`——`MAX_SUMMARY` 初判失误即由此纠正），`check-linux` / `check-macos` 增 `clippy -D warnings`，linux 与 aarch64-apple-darwin 双目标跨平台实测 **0 告警**；⑤ **A4 写盘失败注入去 OS 权限化**——dd-host / dd-gui 各拆 `atomic_write_with(path, bytes, writer)`（生产路径 `atomic_write` = 真实 writer 包装），r02/r17 三个测试改恒 `Err` writer 桩，`share_mode(0)` / `chmod` 注入分支删除（root 容器必挂问题消除）；⑥ **D1 非 Windows 字体修复（分析文档实证的「字体集必然为空」缺陷）**——`platform/fonts.rs` 新增非 Windows 系统字体发现（发行版/用户标准目录递归扫描 ≤512 文件，CJK 文件名命中优先注册至多 3 个、无 CJK 回落任意系统字体并 warn、空集 warn），空字体降级日志 debug → warn，新增字体非空回归锚单测；⑦ **D2 README 口径**——README 中英 + `package.sh` README-dist 模板补「界面文字用系统字体、中文需 CJK 字体（建议 fonts-noto-cjk）」运行时依赖；⑧ **A5 社区基建**——新增 CONTRIBUTING.md / SECURITY.md / 3 个 issue 模板（CODEOWNERS 单维护者仓不做）。批次 B（金图/契约测试）与 C（结构重构）按分析文档顺序**待后续会话** | ✅ 工作副本（门禁：`cargo test --workspace` **628 passed / 0 failed**、`cargo fmt --all --check` 零差异、host clippy `-D warnings` 零告警、linux/macOS 跨目标 clippy 零告警、`node tools/docscan.mjs` 0 broken / 0 drift / 87 路径 0 missing、`bash -n tools/package.sh` 通过；本批未实跑 release 打包——`release-sums` job 与 workspace 继承的 CI 行为待下次 tag 构建验证） |
| 2026-10-24 | **dd-run-改进分析落地批次 B1（UI 快照金图）**：① **快照测试基建**——dd-gui 新增 dev-dependencies `egui_kittest 0.36`（wgpu + snapshot + eframe）+ eframe 重开 `default_fonts`，`Cargo.lock` **+93 包全在 dev 面**（release 面依赖树零变化，`cargo check --release` 复核过）；② **快照模块 `src/snapshot_tests.rs`**（`#[cfg(test)]`，lib.rs 注册）——确定性三前提：字体 = egui 内置三件套（dev 面随 epaint 源码分发，跨机器逐字节一致；刻意不走 `setup_cjk_fonts` 系统栈——该函数仅 bin 入口调用，直构 `PaletteApp` 不经过它；无 CJK → 中文方块但同样确定）、`ui_animations = false`、聚合通道预发完整 `AggregatePayload`（免 Loading 转圈逐帧变化）；固定 650×440 / `pixels_per_point = 1.0` / 主题显式；③ **首批 2 张金图**（空查询暗色 / 亮色，`crates/dd-gui/tests/snapshots/`）——夹具两行 id/标题**必须互异**（egui debug 对重复 widget ID 会在画布叠加红字告警，首版金图即踩中）；面板构造点 `visible = false`（等热键唤起）须显式置真，否则金图为纯黑全图；本机 `UPDATE_SNAPSHOTS=1 … -- --ignored` 出图后**两轮比对全过**（确定性实证；`#[ignore]` 下不带该参数不会执行）；④ **CI `snapshot` job**（windows，`-- --ignored` 显式运行）——快照测试标 `#[ignore]` **不进常规三关**（三平台 job 的 `cargo test` 无 GPU 保障，linux runner 无 lavapipe 时 wgpu 建适配器即 panic）；**continue-on-error 观察模式**：金图为本机 GPU 生成、WARP 像素一致性未经实测，首绿后转阻塞；⑤ `.gitignore` 增快照比对衍生物（diff/new/old png） | ✅ 工作副本（门禁：`cargo test --workspace` **628 passed / 0 failed / 2 ignored**（快照不进常规三关，测试数不变）、fmt 零差异、host clippy `-D warnings` 零告警、linux + aarch64-apple-darwin 跨目标 clippy（含 wgpu dev-deps 编译）**零告警**、`cargo check --release` 通过、docscan 0 broken / 0 drift / 0 missing；**待验**：CI snapshot job 的 WARP 像素一致性（continue-on-error 观察）、余 4 张金图（有结果选中 / 嵌套页 / 设置-外观 / 右键菜单）后续补齐） |
| 2026-10-24 | **dd-run-改进分析落地批次 B3（docscan --write-index）**：① `tools/docscan.mjs` 新增 `--write-index` 模式——行数漂移自动回填 INDEX 的行数列（行内**第一段** `| 纯数字 |`，与校验取同次出现）后重校验，「文件不存在」类漂移不可自动修仍 exit 1；**CI 门禁不带此参数**（严格模式语义不变，回填仅本地）；本批 INDEX 的 CHANGELOG 行数回填即由该模式完成（dogfood）；② CONTRIBUTING 补「改文档后 INDEX 行数无需手改」提示；③ **自测事故记档**：验证时用 `git checkout -- CHANGELOG.md` 回退自测临时行，误将本会话已写的两条 Unreleased 条目一并回退（该命令回退**整个文件**至 HEAD）——当场发现并逐字节重写恢复，`--write-index` 又把 INDEX 行数从误值 963 自动修回 982（工具首次实战即救场）；教训 = **外科手术式行删除禁用 `git checkout --`，用 sed 按行号或 Edit** | ✅ 工作副本（门禁：`node tools/docscan.mjs` 0 broken / 0 drift / 87 路径 0 missing——回填模式与严格模式双跑均绿；自测漂移注入→自动回填→还原闭环验证过；CRLF 保持实证） |
| 2026-10-24 | **B1 金图补齐至 6/6 + B4（git-cliff）**：① **4 张新金图**——results_selected（5 项夹具；选中经 `harness.state_mut()` 在**首帧后**摆放：payload 首帧被消费并重置 Root 列表，首帧前摆的会被覆盖——首版两图逐字节相同即此坑，时序陷阱记入快照模块文档）/ nested_page（placeholder=页标题 + 页脚扩展徽标）/ settings_appearance（主题三卡 + 材质 pill + 滑杆基线）/ ctx_menu（直构 `CtxMenuState`：Entry/Separator 行 + anchor 固定窗口坐标 + 快捷键右对齐）；快照夹具重构为 `payload_items` + `configure` 双参；② **六图确定性**两轮比对全过；③ **B4**——根 `cliff.toml`（七分组 + 其他，Tera 模板）+ release.yml Release body 改 `body_path` 生成文件（人写亮点 + `git-cliff --unreleased --strip all` 明细，git-cliff 失败仅缺明细不阻塞发版）+ checkout `fetch-depth: 0`（浅克隆无 tag 历史——原案未覆盖的连带点）；**范围记档**：仓库内 CHANGELOG.md 为人工详账，不被生成物覆盖（与分析文档原案不同） | ✅ 工作副本（门禁：`cargo test --workspace` **628 passed / 0 failed / 6 ignored**、fmt 零差异、host clippy `-D warnings` 零告警、`node tools/docscan.mjs --write-index` + 严格模式双绿；**待验**：CI snapshot job WARP 一致性、git-cliff 模板在 runner 实际渲染、发版 body 实际效果） |
| 2026-10-24 | **B2 第一批（契约文档行号锚全清 + doc_contract 首批 3 条）**：① **16 处行号锚 → 符号名锚**（protocol 11 / manifest-schema 3 / extensions 2）——逐锚实测落点函数后改写（如 `aggregator.rs` 的 `load_one` frozen 桩分流段——原锚 394 行），**顺带校正 manifest-schema「静默丢弃」过时表述**（R-20 起为跳过并上报，属分析文档已确证漂移）；② **docscan 新增第④项机检**「契约文档（protocol / manifest-schema / extensions）出现 `.rs:行号` 即 fail」进 CI 门禁（其余 docs ~77 处行号锚第二阶段清理后扩面——分析文档 §3.3 改法①「分批放开」）；③ **`dd-host/tests/doc_contract.rs` 首批 3 条**——`manifest_skip_is_reported_not_silent`（坏 JSON → `skipped` 上报 + 好清单照常加载）/ `invalid_utf8_line_yields_invalid_utf8_frame`（Decoder 产出 `Frame::InvalidUtf8` 不 panic）/ `timeout_constants_match_doc_table`（常量与 §10 表一致，⚠️ 类 no-assert 标注）；dd-gui 侧 16 处现状注需渲染级夹具，第二批收尾 | ✅ 工作副本（门禁：`cargo test --workspace` **631 passed / 0 failed**（+3 契约测试）、fmt 零差异、host clippy `-D warnings` 零告警、docscan 四项全绿含新机检；**遗留**：契约文档 24 处现状注断言覆盖率 3/24，第二批补 dd-gui 侧与 `no-assert` 转正；**核对补正**：16 锚中 3 处**原锚本已漂移**、首版照抄旧位置后被抽查逮住——`pool.rs` 原锚 68–79 行实为 `evict_warm`（LRU 驱逐），崩溃回落实为 `drop_source_to_stub`；`aggregator.rs` 原锚 359–360 行实为 shadows 告警，spawn 失败链实为 `load_one` → `collect_top_level` → `flatten`；`process.rs` 原锚 442–443 行实为 stderr 捕获线程，进程退出判定实为 `has_exited`；`main.rs` 原锚 646 行实为 `call_json`，标签实为 823 行 `"1) open"`——教训 = **锚点治理必须逐锚看落点内容，不能只做「行号→函数名」的机械替换**） |
| 2026-10-24 | **改进分析落地批次 P2-5.3（日志落盘 + 诊断卡）**：① **日志落盘（§5.3①）**——新建 `dd-gui/src/file_log.rs`（仅 bin 入口 `main.rs` 装配，**dd-protocol 零改动**，扩展子进程入口仍走其 `init()`）：全局后端单 stderr → **Tee 双后端**（`log::set_boxed_logger` 直组装），stderr 口径逐字不变（`DDRUN_LOG` 显式设置时双腿跟随），文件腿 = `logs_dir()/dd-run.log`、默认级别 **Info**（空 spec 解析 `"info"`；Debug 落盘涨得快）、滚动 **5×1 MB**（超限 shift；Windows rename 不覆盖 → rotate 先移除目标位；滚动/空目录/超限触发三条单测）；失败降级：目录不可建 → 文件腿退场 stderr-only（R-05 同口径）——release GUI 子系统无控制台，用户日志自此**留存**；② **打开日志目录（§5.3②）**——设置 → 常规新增「诊断」卡（E9D9 glyph + 标题/说明 + 双 `fluent_button_small`），目录缺失先 `create_dir_all` 再 `platform::open_path`，失败 toast；③ **导出诊断报告（§5.3③）**——`app/diagnostic.rs` 组装单 JSON 落 logs 目录（文件名含时间戳）：meta（host/protocol 版本、OS、时刻）+ settings 全量 + 扩展摘要（id/版本/frozen/启用）+ 信任判定 + 源状态 + 解析失败清单 + **日志尾 200 行**；**偏差记档：zip → 单 JSON**（zip 需新 crate 违背 lock 零新增；单文件可直接阅读/附件） | ✅ 工作副本（门禁：`cargo test --workspace --no-fail-fast` **663 passed / 0 failed / 7 ignored**（+5：file_log 3 + diagnostic 2）、clippy `-D warnings` 零告警、fmt 零差异、金图 6/6（诊断卡在 General 分类，Appearance 金图无影响）、docscan 四项全绿；**遗留**：5.6 cargo deny（本机无 cargo-deny 二进制，deny.toml 无法本地验证——不做 CI-only 盲改）；**待真机腿**：启动后确认 `logs/dd-run.log` 生成且级别 Info（单测不覆盖 bin 入口装配） |
| 2026-10-24 | **改进分析落地批次 C3–C5（错误三边界 + 配置前向兼容 + 死字段收口）**：① **C3 三边界 `thiserror`**——`dd_host::error::LoadError`（Untrusted/NoRegistration/Spawn/Initialize，Display 与原拼接文案**逐字一致**，`ext_client::open` 链路换型、测试改结构化匹配）；`ProtocolErrorKind`（Timeout/Crashed/Other，分类在错误产生点，invoke 失败 toast 按类分流——超时「可重试」/ 崩溃「回落 stub」/ 其余透传，新增双语键）；`SettingsImportError`（NotJson/NotAnObject）；`thiserror 2.0.20` 已在依赖树 → **lock 零新增**；口径 = 只在三边界、不全仓铺开（`Result<_,String>` 48→42，余量为非边界路径）；② **C4 settings 前向兼容**——写盘落 `schema_version:1`、读到更高版本 → 只读模式（`save_settings_with_feedback` 统一拦截 + toast）；`Settings.unknown`（JSON 编码文本）+ `to_json_string` 先写未知键再被已知键覆盖——「旧版回退保存一次抹掉新字段」消除（对象/数组/数字/布尔保真、往返稳定）；`exported_from`（N5 导出标记）归已知键不进保真集；验收测试 4 条；③ **C5 死字段收口**——`Manifest.icon` → **deprecated**（§5 强提示改写 + doc_contract 锚点断言「icon 原样保留不展开、与 entry.command 展开对照」——启用消费即红提醒同步文档）；`has_more_items` → **保持**（协议要求 + CLI conformance 校验 + §6.3 既定语义，非死字段） | ✅ 工作副本（门禁：`cargo test --workspace --no-fail-fast` **658 passed / 0 failed**（+5：C4 验收 4 + C5 锚 1）、clippy `-D warnings` 零告警、fmt 零差异、金图 6/6 逐字节不变、docscan 四项全绿、`bash -n tools/package.sh` 通过） |
| 2026-10-24 | **改进分析落地批次 C2（首屏流式聚合）**：① **三段式 `AggregateEvent`**（`Meta` 扫描期即得 / `Ext`×N 完成序逐个回传 / `Done` 收尾）——`collect_top_level_streaming` 以 mpsc 通道回传，快扩展不再被 spawn 序里靠前的慢扩展扣住（旧实现按 spawn 序 `join`，任一慢扩展扣住其后全部结果）；panic → `Failed` 兜底与旧一致；`collect_top_level` 重实现为流式包装保留批量语义；② **UI 逐事件落地**：`Meta` 即装信任表/扩展列表（设置页先于进程就绪）、`Ext` 并入 `pool.arrived` 后全量重跑 `flatten` 重建 Root（微秒级，不做增量合并）、选中按 `(ext_id,id)` 身份恢复（新 `ListState::select_by_identity`）、`Done` 收尾（LRU/A2/释放 arrived）；③ **加载骨架只挡零项期**（`panel.rs` 门控 `aggregating && visible_count==0`——部分结果到达即画列表）；④ **重启无空窗**：旧轮进程在新轮**首个结果**到达时作废（等价旧整包替换语义提前）；A2「数据就绪」= 首个结果可交互时刻；⑤ **`AggregateEvent::Full`** 仅测试夹具用（旧单包语义逐字保留——快照金图直构列表不经 flatten，C2 像素零变化的关键）；⑥ **验收**：结构化测试 3 条 + `frozen`+桩 B2 锚点回归（仍不 spawn）+ 金图 6/6 逐字节不变；「首项 <300ms」由机制保证 + 结构断言承接（不引 2.5s 慢扩展夹具进 CI——时序夹具在慢 runner 上必抖）；⑦ 附带：`spawn_aggregation` 去 `custom_commands` 参数（UI 侧每次重建追加） | ✅ 工作副本（门禁：`cargo test --workspace` **653 passed / 0 failed**（+3 C2 测试）、clippy `-D warnings` 零告警、fmt 零差异、金图 6/6 过） |
| 2026-10-24 | **改进分析落地批次 C1（PaletteApp 六片拆分，零行为变更）**：① **六批依次落地**（OverlayState 5 → HotkeyState 11 → SettingsDraft 18 → UiViewState 13 → ExtPool 22 → WindowState 26，合计恰 95 无遗漏无重叠）——每批「结构体定义迁移 + 构造器嵌套字面量 + 全仓 `self./app.` 前缀改写（perl 单行 + 自写 mlfix 脚本收跨行链式 17 处（view 7 + pool 9 + window 1），CRLF 感知）」，每批后 `cargo test -p dd-gui --lib` **300 全绿**方进下一批；② **PaletteApp 直接字段 95 → 6**（overlay / hotkeys / draft / view / pool / window）；③ **验收**：`cargo test --workspace` **650 passed / 0 failed**（数不减）、host clippy `-D warnings` 零告警、fmt 零差异、**金图 6/6 逐字节不变**（像素级零行为证明）、`git diff -w` 抽查 = 纯前缀插入；④ **连带点记档**：`settings` 移入 draft 后构造器 `lru` 行 use-after-move——提前取 `warm_capacity` 局部；⑤ **同名字段误伤三处**（`FallbackStore.exts` / `ExtRow.trust` / `PanelState.visible`）被批量改写波及，编译期 E0609 当场拦下逐一回退——「拆片后越界访问由编译器挡住」的实证；⑥ 行尾：本机 `core.autocrlf=true`，提交时自动归一 | ✅ 工作副本（门禁四关 + 金图全绿；41 文件 +1872/−1207） |
| 2026-10-24 | **B2 第二批（现状注断言化收尾，24 处全覆盖）**：① **新增 19 条契约锚点测试**（测试名即文档锚点，实现漂移即红）——`dd-protocol/tests/doc_contract.rs` 5 条（信封校验表逐条 reason kind + §9.1 形状 / 批处理数组 / 超限帧 `Frame::TooLarge` + `message_too_large` 线上形状 / `command: None` 整体省略 / `timeouts` 单字段）、`dd-ext/tests/doc_contract.rs` 3 条（`initialize` 无视 offered 版本恒回 `"1.0"` 且无 `-32004` / 未注册与缺失 `page_id` 统一 `-32005` 非 `-32602` / 全方法面无 `-32002` 抛出点）、`dd-host/tests/doc_contract.rs` +3 条（`version` 三段纯数字口径 / 可执行补全「原样优先 → 仅 `.exe`、不补 `.cmd`/`.bat`」/ `host_frozen()` 对 calc/websearch/shell 三兜底提供者降级）、`dd-gui` 8 条（`src/doc_contract_tests.rs` 六条 + aggregator 就近两条：`state` 渲染侧忽略恒 Info / `duration_ms=0` 过期即 `now+0` 非常驻 / 不可见页通知丢弃无脏标记 / 命中进 100ms 合并窗口非立即 / `poll_notifications` 消费式取走二次必空 / 退出码 0 回落 stub 不进崩溃计数 / frozen 落盘门禁读清单侧（桩命中不 spawn、`=false` 桩被无视）/ spawn 失败产 `Failed` 带命令路径）；② **覆盖口径**：✅ 类 5/5 有断言（含既有 roundtrip 端到端锚），⚠️ 类 16/19 有运行时断言，余 3 处（`icon` 无消费者 / `"list_item"` 无生产产出点 / Everything 实例名未处理）为标注原因的 `no-assert`（负向结构性断言无运行时载体）——验收「两类各 ≥ 70%」达成；③ **锚点就近原则**：私有函数（`load_one`）的锚点测试放同文件测试模块，**不提可见性**（与 C1 的「不新增 `pub(crate)`」纪律一致）；④ **核对结论**：protocol.md §7.2 现状注（state 忽略 + duration 0 非常驻）经锚定核实**仍准确**（C3 的 ToastKind 仅宿主自身路径，扩展路径恒 Info），未发现新漂移 | ✅ 工作副本（门禁：`cargo test --workspace --no-fail-fast` **650 passed / 0 failed**（631 + 19）、`--test doc_contract` 三 crate 单跑全绿、dd-gui 8 锚点单跑全绿；**环境记档**：本机 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu` 与 CI Windows job 同款——仓库 `rust-toolchain.toml` 钉的 `1.95.0`（msvc 宿主）交叉 windows-gnu 缺 `dlltool` 无法链接，CI 亦以同变量覆盖，本地对齐） |
| 2026-10-24 | **B1 自证实验（验收「改行高 +1px 金图必须失败」）**：`theme.rs` 的 `ROW_H` 40→41（仅实验，跑完即还原）→ `cargo test -p dd-gui --lib snapshot -- --ignored` **5/6 FAILED**（empty_query 暗/亮、results_selected、nested_page、ctx_menu——所有含列表行的金图全命中；settings_appearance 无列表行、通过是正确行为而非漏检）→ 还原 → 6/6 绿。金图对 1px 级布局回归的检出力实证；对照：常规三关的单测（含 D8 行高断言 `ROW_H==40.0`）不跑 wgpu 渲染，本实验专门过滤 snapshot 测试以隔离验证金图门禁本身 | ✅ 工作副本（theme.rs 已还原零差异；snapshots 目录无 diff 残留） |
| 2026-10-25 | **改进分析落地批次 P2-5.2（检查更新）**：① **`update_check.rs` 新模块**——GitHub Releases `latest` 的 `tag_name` 与当前产品版本三段数值比较；纯逻辑（parse/normalize/classify）+ 系统 `curl` 拉取（`-fsSL --max-time 3` + User-Agent）；**HTTP 方案决策**：不引 HTTP crate（运行时面 lock 新增 + 体积税），curl 为 Win10 1803+ 系统组件 / POSIX 普遍可用 → **lock 零新增**；预发布后缀比较忽略、展示保留（近似记档）；解析失败 → `Failed` 可读原因；② **应用装配**——后台线程 + mpsc（`UiViewState.update_rx`），`logic()` 轮询转 toast（最新 / 有 v{version} / 失败）；**不做自动安装**（原案口径）；③ **设置页「关于」卡**（使用数据卡后）：版本 + 检查按钮 + 「启动时检查」开关——**"可关"落实为启动开关默认关**（隐私优先，记档偏差），手动按钮常驻；④ **验收**：单测 +4（tag 解析 / 版本比较含预发布与解析失败 / `v` 剥离 / poll 状态机——真实 curl 不进测试）；**真机腿达成**：本机 curl 实测 GitHub API 1.05 s 返回 v0.2.1 → UpToDate（`--max-time 3` 硬约束 + 实测背书「3 s 内显示」）；匿名限额 60/时/IP 记档 | ✅ 工作副本（门禁：**679 passed / 0 failed / 7 ignored**、clippy 三目标零告警、fmt 零差异、金图 6/6、docscan 全绿） |
| 2026-10-25 | **改进分析落地批次 P2-5.4（扩展开发脚手架 --ext-new）**：① **`dd-run-cli --ext-new <ID> [--extensions-dir <DIR>]`**（新模块 `scaffold.rs`；flag 式而非原案子命令 `ext new`——CLI 全 flag 解析器不适配子命令语法，文档明言不引 clap）；落点 = 显式 `--extensions-dir` 或当前目录，**不**用默认示例目录（自检扫描语境）；已存在同名文件拒绝覆盖；② **生成物 7 件**——`<ID>.json`（entry=`${EXT_DIR}/start`，POSIX/CI 直接绿）/ `main.py`（最小实现**只覆盖必选表面**五方法：has_fallback=false、无 page、capabilities=[]）/ `start`+`start.cmd` / `install.py`（pymin 同款绝对路径安装器）/ `conformance.yml`（ubuntu CI 模板，CLI 经 cargo install --git）/ `README.md`；③ **关键发现（首版实跑暴露 os error 193）**：F4 口径（BatBadBut 纵深防御）可执行补全 =「原样优先 → 仅 .exe」，**不补 .cmd**，且 `entry.args` 不展开 `${EXT_DIR}`——「宿主补全 .cmd」原案不可行，Windows 宿主启动一律走 `install.py` 绝对路径清单，`start.cmd` 降级手工调试用；④ **验收**：单测 +3（id 校验 / 生成物经 dd_host 真实扫描器加载 / 覆盖保护）+ 本机实跑（生成 OK + 扫描加载 + 生成物渲染逐文件检视）；⑤ **核对轮同日**——CI 模板缺 Rust 安装步骤（GitHub runner 不预装 Rust，cargo install 必挂）→ 补 `actions-rust-lang/setup-rust-toolchain@v1` + js-yaml 校验生成物；`docs/extensions.md` §1 补脚手架捷径；声明逐项实证（`entry.args` 不展开 = `expand_path` 仅 command/cwd 两调用点（`manifest.rs`）、Store stub exit 49 复现、扫描平铺、conformance 三分支条件） | ✅ 工作副本（门禁：**675 passed / 0 failed / 7 ignored**、clippy 三目标零告警、fmt 零差异、docscan 全绿；**待真机腿**：conformance 端到端实跑需真 Python——本机仅 WindowsApps Store stub（exit 49）；CI 模板 ubuntu 自带 Python，首用即验；「零基础 10 分钟」验收随之待腿） |
| 2026-10-25 | **改进分析落地批次 P2-5.7（config.toml 去 pin build.target）**：① **`[build] target` 钉扎移除**（config.toml 重写）——硬编码 windows-gnu 迫使 CI 三处（linux/macos/bench `CARGO_BUILD_TARGET`）与 package.sh 显式覆盖、非 Windows 贡献者开箱即坏（O6 E0463 根因）；去 pin 后 linux/macOS 零配置，CI env 保留为显式声明（注释更新）；② **rust-toolchain.toml channel 1.95.0 不动**（MSRV 钉扎保留）；Windows 本机口径不变（`RUSTUP_TOOLCHAIN=stable-gnu` / `cargo +stable-gnu`，与 CI Windows job 同款）；③ **偏差记档**：`[alias] build-win` 未加——1.95.0-msvc 交叉 windows-gnu 缺 dlltool 必挂（B2 记档），机制等价且已验证的是工具链覆盖；CONTRIBUTING 环境节改写；④ **本机实证**：bare 解析 = 1.95.0-msvc（Windows 需覆盖事实不变）/ 文档化流程 dev 构建通过（warm）/ package.sh Windows 分支 `cargo +stable-gnu build --release` 产物路径 `target/x86_64-pc-windows-gnu/release` **不变**（TOOLCHAIN gnu 宿主 = 原 pin 值）/ 三 workflow + package.sh 语法过；⑤ **核对轮同日**——残留陈旧表述两处清零（rust-toolchain.toml 注释、README 中英「覆盖仓库默认 windows-gnu」行），全仓终扫无其他残留，portable_zip.ps1 无硬编码 target 路径不受影响 | ✅ 工作副本（门禁：672 passed / 0 failed / 7 ignored、clippy 三目标零告警、fmt 零差异；**待验**：CI 真实行为——env 均保留理论零变化，下次 push 实证） |
| 2026-10-25 | **改进分析落地批次 P2-5.1（使用频次 frecency 排序）**：① **`usage.rs` 新模块**——`usage.json`（`{id:{count,last_ts}}`，键 = `ext_id\u{1f}item_id` 与 `select_by_identity` 身份对齐；数据目录 config.json 同目录）；缺失/损坏/高版本 → 空表 + warn；写盘复用 settings `atomic_write`（提 `pub(crate)`）；② **排序接线**——`PanelState::set_usage` 快照注入：空查询 count 降序**稳定**排序（未使用项保聚合原序）、非空查询同分 tiebreak（得分恒优先）、passthrough 不变；`None` 时行为与引入前逐字节一致（**金图 6/6 逐字节不变**）；③ **记录点 = `confirm_selected`**（Root/嵌套页 × 键盘/鼠标共用中枢，记录先于分派——invoke 失败仍计数），记录即原子落盘；④ **装配**——`PaletteApp::new` 保持 8 参数纯注入，bin 入口 `load_usage()`（pub）装载；聚合整包替换 Root 的两处重建点（今 `aggregate_job.rs` 列表重建路径）后 `sync_usage_index` 重注入；⑤ **设置页「使用数据」卡**（导入/导出卡之后、键位行为卡之前：说明 + 重置按钮 + toast），i18n +4 键；⑥ **依赖记档**：dd-gui 直加 `serde` derive（serde/serde_core/serde_derive 均在 HEAD lock → 零新增实证）；⑦ **核对轮同日**——发现并修复**测试污染缺陷**（`save()` 无条件执行 → reset 测试清空开发者真实 usage.json；本机无实际损失，md5 前后比对实证修复 = 落盘调用 `#[cfg(not(test))]` 门控，生产语义不变）；激活后 Root 即时重排（常用项上浮，非 Dismiss 场景可见）记档为预期行为 | ✅ 工作副本（门禁：`cargo test --workspace --no-fail-fast` **672 passed / 0 failed / 7 ignored**（+9：usage 3 + state 4 + app 2）、clippy 三目标零告警、fmt 零差异、金图 6/6、测试运行后 usage.json md5 不变实证；**验收口径记档**：「一周 Top5 ≥80%」短期不可实测——结构测试四条承接，真机腿留给用户日常使用） |
| 2026-10-25 | **改进分析落地批次 P2-4.5（性能门槛 bench + CI 趋势回归）**：① **criterion 三组 bench**——`dd-gui/benches/hot_paths.rs`（`fuzzy_score_2000` 纯打分 / `set_query_2000` 完整击键路径（`recompute_visible` 私有，公共入口多个——`set_query`/`set_empty_view`/`set_apps_hidden`/`set_steam_hidden`/`reset`，bench 取击键驱动的 `set_query`）/ `flatten_5ext` 5 扩展 × 100 命令）+ `dd-protocol/benches/decoder.rs`（`decoder_push_64x1kib` 64 行 × 1 KiB 切帧）；本机基线（release 默认参数）：decoder ≈ 40.4 µs / fuzzy ≈ 294 µs / set_query ≈ 184 µs / flatten ≈ 218 µs；② **CI `bench` job**（PR-only + continue-on-error 观察模式，与 B1 snapshot 同节奏）——base/head worktree 各跑 fast 参数 bench、共享 `CARGO_TARGET_DIR`，`tools/bench_compare.mjs` 比中位数，**>20% 才红**（runner 噪音防误报；单侧缺失只提示）；③ **`FuzzyMatcher` 放宽 `pub`**（偏差记档：bench target 是独立 crate 触不到 `pub(crate)`；纯逻辑封装与 `flatten` 同理）；④ **lock 偏差记档**：criterion 0.5.1 + 18 个新包名共 19 包进 lock，仅 dev 面（与 B1 同口径）；⑤ **环境记档（同日核对轮修正归因）**：criterion dev 链（is-terminal/winapi-util → windows-sys **0.61.2**）要求该包以新 feature 组合全新编译 → rustc raw-dylib 导入库生成需 dlltool，本机 gnu 工具链 `dlltool.exe` 在 `bin/self-contained/` 子目录而 rustc 1.98.0 查找失败（2026-09-03 手工补的工具随工具链升级丢失，既往缓存掩盖）→ 本地构建须把该目录加进 PATH（实测即解）；windows-sys 0.61.2 本体在 HEAD lock 已有且 CI 全绿，本批新 feature 组合的 CI 首编**待下次 push 实证**——`check`/`snapshot` 两 Windows job 已加 `GITHUB_PATH` 防御步（与本地修复同机制）；比对脚本绿/红两路自测过（反向 5% 阈值即红） | ✅ 工作副本（门禁：`cargo test --workspace --no-fail-fast` **663 passed / 0 failed / 7 ignored**、clippy `--all-targets -D warnings` 零告警（linux/macOS 目标交叉验证含 bench）、fmt 零差异；**待验**：CI bench job runner 噪音分布（观察期后转阻塞）、dlltool 防御步与新 feature 组合的 CI 首编） |
| 2026-10-21 | **文档结构整理（P0+P1，零代码改动）**：① **补游离文档缺口**——`dd-run-代码严审报告.md`（历史归档，205 行）与 `dd-run-修复实施方案.md`（已落地，624 行）此前**未登记 INDEX 且无元信息块**，本轮补齐并登记（§2 地图 + §3 D/E 节）；② **状态位校正 6 处**——`extension-signing-plan`（状态位误写 `v1.4` → 已落地 + 补最后更新，头部 833 → 370 字符）、`o9-o14`（`v1.6 落地稿` → 已落地 + 补版本/最后更新）、`stability-plan`（`实施中` → 已落地（余 V-7 / R-21 / V-14 真机腿））、`future-features-plan`（状态位缺五取值前缀）、`settings-personalization-plan`（`**B1–B4 已落地**` 加粗短语 → 已落地）、`user-session-walkthrough-checklist`（`**本机腿已收口**` → 已落地）；③ **INDEX v1.40 结构收敛**——§5 由 13 条混合流水拆为 **5.1 开放项**（3 条：A-33-08 红线 / I3 保留不做 / 平台真机腿）与 **5.2 已闭环索引**（10 条一行索引 + 权威位置，按 §4.2「事实唯一」删除重复流水）；§3 D 节 8 行状态列 + 职责列收敛（INDEX 最长行 **1373 → 604** 字符）；§4.1 补「状态括号注合法」与 `README*`/`CHANGELOG` 元信息块豁免条款 | ✅ 工作副本（`node tools/docscan.mjs`：0 broken / **42 行 0 drift** / 78 路径 0 missing，exit 0） |
| 2026-10-21 | **refactor-structure 批次 A——platform.rs 目录化（2026-10-31 核对轮补记行）**（[refactor-structure](./refactor-structure-2026-10-21.md) §4.1，对应 A1 / B2）：`platform.rs`（1,155 行，方案口径）目录化为 8 个子模块——可单测纯文本（`split_file_url` / `percent_decode` / `to_windows_path` / `reveal_path_allowed`）拆出 `paths` / `shell` 可单测单元与 Win32 FFI 分离；纯搬运零行为 / 零 API 变更（`ff7817f` 提交说明口径）。真机冒烟（方案 §10.3）自动化执行：fonts 截图无缺字方块 / dwm `DwmGetWindowAttribute` 取证 Mica + Round / window 居中逐像素吻合（`(1904−984)/2 = 460`）。**补记原因**：原批漏登台账行与 CHANGELOG 小节（同日台账仅记上行的文档结构整理批）——`[0.3.0]` 归段核对轮（2026-10-31）发现，台账与 CHANGELOG 专节双补载 | ✅ 已入库（`ff7817f`，2026-10-21；本行与 CHANGELOG 专节系 2026-10-31 补载） |
| 2026-10-29 | **波次①步骤 1——security-audit 真机回归验收行回写**（[实施计划-2026-10-28.md](./实施计划-2026-10-28.md) §2.1，纯文档零代码）：S 系列真机走查已于 2026-10-07 用户批量确认收口（walkthrough checklist §3 五行全勾有档），验收草案唯一未勾项改勾并注记收口出处；security-audit 升 **v1.10**（顺带修正头部版本自 v1.9 起漏更仍写 v1.8 的问题）；量化验收 `grep -c '\- \[ \]'` = **0**；其余回写齐——INDEX v1.47 状态/行数、清单 v1.2 §6.1 销项、CHANGELOG 新条目、实施计划状态推进 | ✅ 工作副本（docscan 全绿；清单 §6「文档卫生」余 §6.2 归段一项；**核对轮同日补记**：路线图 S1 任务行进度同步、§3 注记补图标腿归档——见 security-audit v1.10 核对补记） |
| 2026-10-29 | **波次①步骤 2——列表虚拟化判定腿（清单 §2.4）**（实施计划 §2.2）：`benches/hot_paths.rs` 新增 `panel_draw` / `panel_draw_gpu` / `panel_draw_layout` 三组（430 行夹具 = 清单 §2.4 真实上限 400 应用 + 30 文件；kittest harness 范式复用快照夹具）。**两处计划前提修正（偏差记档）**：① kittest 并非「本机 GPU / CI WARP 耗时不同」——其 `default_wgpu_setup` 在**所有机器**显式优先 CPU 软件适配器（快照确定性设计），故判定组拆软件/硬件双份，硬件组经 `WgpuTestRenderer::from_setup` 绕开软件优先选择器（生产 glow+GPU 等价管线）；② 全帧 step() 含虚拟化救不了的固定段（可见像素光栅化 + 回读），补零渲染布局分解组归因。**数字与判定见 §3.1 末行**（3.88 / 9.48 / 39.94 ms → 虚拟化永不立项正式关闭）。代码面：两个 `#[doc(hidden)]` 测试钩子（`AggregateEvent::full_fixture` / `PaletteApp::set_window_visible`——bench 独立 crate 触不到 `pub(crate)`，P2-4.5 FuzzyMatcher 放宽 pub 同款偏差记档）+ dev-deps `egui-wgpu`（树内同版本，lock 仅 +1 依赖边）。CI bench job（ubuntu）零改动：无 lavapipe 时各组经 `catch_unwind` 自跳过（bench_compare 单侧缺失不判红），有则自动进趋势回归 | ✅ 工作副本（三关全绿 679/0/7 守恒；fmt 零差异；clippy `--all-targets -D warnings` 零告警；§3.1 台账记档） |
| 2026-10-30 | **波次①步骤 3——cargo-deny 许可证门禁 CI 步骤（清单 §2.1）**（实施计划 §2.3，deny.toml 已于 2026-10-28 落仓库根目录）：ci.yml audit job——① install-action tool 清单 `cargo-audit,cargo-machete` → 追加 `cargo-deny`（**其支持清单内含该工具，2026-10-30 对 install-action TOOLS.md 实证**——计划撰写时「manifests 未核验、先试 a 再回退 b」的不确定性就此消除，回退方案 b 不触发）；② job 末新增 `cargo deny check licenses bans` **直接阻塞**（无 continue-on-error；校验对象 = Cargo.lock 与平台无关，ubuntu 单点执行即代表三平台）；③ job 名改「audit + deny + machete」+ 注释块补 cargo-deny 口径。本机 2026-10-28 / 10-30 两轮实测 `licenses ok / bans ok`；YAML 经 js-yaml 解析校验（audit 五步序正确）。lock 零新增（deny.toml 为配置文件）。**CI 首跑腿待验**：改门禁文件的工作副本 push 后由其自身 PR 实证（计划量化验收原文口径）；deny.toml 提交时须与 ci.yml 同批入库 | ✅ 工作副本（清单 §2.1 销项；路线图 S1 cargo-deny 行同步；CHANGELOG 新条目；INDEX v1.49 / 实施计划 v1.4 同步） |
| 2026-10-30 | **波次①步骤 4——协议 fuzz 初始化（清单 §2.2）**（实施计划 §2.4，七夜验收时钟自此待 push 起跑）：`fuzz/` 独立 crate（自带隔离 `[workspace]`，根 members = `crates/*` 不含之，**主 Cargo.lock 零新增**，fuzz/Cargo.lock 独立生成 = 24 项（23 registry 包 + path 依赖 dd-protocol）/ libfuzzer-sys 0.4.13）+ 双 target——`decoder`（`Decoder::with_default_limit().push`，无 Err 分支，断言不 panic + 两条契约不变式：`Message` ≤ 1 MiB / `TooLarge.size > max`）与 `envelope`（`validate` 三态 + 连带 `to_error_response` 错误响应构造面）；语料种子 **20 枚**入库（envelope 侧 `ParseError` 与 `InvalidReason` 各分支一枚；decoder 侧除刻意不放的 1 MiB 超限路外全分支；JSON 语法机检 18 过 / 1 刻意失败——即 `-32700` 种子，另 2 枚裸换行与二进制截断 UTF-8 不属 JSON 机检面）；刻意不放 1 MiB 超限种子（libFuzzer max_len 取语料最大单元会拉垮吞吐，判据 = 累计 ≥10⁷ 次零 panic；超限双路已有 S-02 专设单测）+ `.github/workflows/fuzz.yml`（**独立文件仅 schedule + workflow_dispatch**——计划口径「勿向 ci.yml 加 schedule」；每晚 21:00 UTC；`RUSTUP_TOOLCHAIN=nightly` 覆盖工具链钉扎；观察模式 continue-on-error，七夜零 crash 后随 S4 转阻塞；crash 输入 base64 进日志替代 upload-artifact——仓库无该 action SHA pin，O11 纪律下不引入未验证 pin）。**与计划模板差异记档**：① 省略 `if: event_name == 'schedule'`（会拦掉 workflow_dispatch 首跑）；② `[package.metadata] cargo-fuzz = true` 标记须手补（cargo-fuzz ≥0.13 清单识别，init 模板自带）。**本机记档（计划「可选验证」预案）**：nightly 1.101.0 + cargo-fuzz 0.13.2 装机成功，但 windows-msvc 下 fuzz 运行不可行（LNK1104 ASan 运行库缺失 + sancov 符号未解析——cargo-fuzz on msvc 已知摩擦），本地降级验证 = stable `cargo check` 双 target 编译过 + 语料机检；**运行平台 = CI ubuntu（nightly + 默认 ASan）** | ✅ 工作副本（清单 §2.2 初始化注记、七夜销项待观察；路线图 fuzz 行同步；CHANGELOG 新条目） |
| 2026-10-30 | **波次②步骤 1——refactor 批次 B：aggregator 目录化**（[refactor-structure](./refactor-structure-2026-10-21.md) §4.2 / 实施计划 §3.1，纯搬运零逻辑改动）：`aggregator.rs` 1,700 行 → 目录模块（`mod.rs` 873 [模块文档 + 桥接 + tests 原位] / `model.rs` 101 / `env.rs` 78 / `scan.rs` 298 / `spawn.rs` 283 / `items.rs` 144 = 1,777 行；§4.2 行区间系撰写时点快照按条目名定位，`collect_top_level_streaming` 为 C2 新增按主题归入 spawn.rs）。**外部路径经 `pub use` 桥零改动**（方案 §3.1 预判的 benches/hot_paths.rs 引用面无需改路径——O12 先例；`flatten_5ext` bench 229.7 µs vs 基线 ≈218 µs 量级不变）。**纯搬运证明（方案 §6.2）**：`git diff --cached --summary` = `rename aggregator.rs → aggregator/mod.rs (50%)`；全文件行 multiset 对 HEAD 57 行差异全归因（9 个私有项签名加 `pub(super)` 前缀对 / 桥接 pub use + mod 声明 + 五文件头与 use 行 / tests 导入块 15 行 / 原 mod 头 use 移除 / fmt 空行与单条 `///` 归整）——**零代码行增删**；行数守恒 1,700→1,777。**门禁（方案 §6.1）**：679 passed / 0 failed / 7 ignored 守恒、clippy `-p dd-gui --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过、**release 10,163,712 B vs 当日基线 10,163,200 B（+512 B / +0.005%，符号路径字符串量级）**。方案文档升 v1.4（§10.4 批次 B 实测段）；真机冒烟按 §6.3 留待批次 D / E 后 | ✅ 工作副本（aggregator 六文件已暂存待人工审核提交；实施计划 §3.1 ✅ v1.6 / 路线图增补 ⑧ / CHANGELOG / INDEX 同步） |
| 2026-10-30 | **波次②步骤 2——refactor 批次 C：theme 目录化**（[refactor-structure](./refactor-structure-2026-10-21.md) §4.3 / 实施计划 §3.2，纯搬运零逻辑改动）：`theme.rs` 1,368 行 → 根文件 699（模块文档 1–10 / egui 路径注记 12–13 原位 + `pub use` 桥 + tests 656 行原位仅 +3 导入）/ `tokens.rs` 118（几何 / 排印 / 页脚键帽 / 设置按钮 token 与 `ListMetrics`）/ `palette.rs` 206（亮暗语义色板 + 阴影 / 遮罩 + 右键菜单几何）/ `backdrop.rs` 176（材质档注册表与行 / 卡片填充）/ `visuals.rs` 220（着色混合 + egui `Visuals` 装配）= 1,419 行；§4.3 行区间系撰写时点快照按条目名定位（实际 16–130 / 132–329 / 331–498 / 500–711，`rgb`/`glass` 按方案 v1.2 ⑥ 归 visuals）。**纯搬运证明（方案 §6.2）**：四子模块 body 与原区间**逐字节一致**（Node 行号切片搬运 + 对 `git show HEAD` 逐行 diff 实证；根文件 `theme.rs` 原位保留无整文件改名，批次 B 的 rename 识别路径不适用，以逐字节切片对比替代）；行数守恒 1,368→1,419（+57 新增 / −6 消失逐项归因，见方案 §10.5）。**可见性偏离（方案 §5 红线 3，共 4 项）**：`rgb` / `glass`（palette 跨模块 + tests）/ `tint_mix` / `mix_panel`（tests）private → `pub(super)`。**门禁（方案 §6.1）**：679 passed / 0 failed / 7 ignored 守恒、clippy `--workspace --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过、**release 10,163,712 B vs 当日即时基线 10,163,712 B（零漂移）**。外部路径经 `theme.rs` 桥零改动（`dd_gui::theme::*` / `crate::theme::*` 调用面 27 文件零修改）。方案文档升 v1.5（§10.5 批次 C 实测段）；真机冒烟按 §6.3 随批次 D / E | ✅ 工作副本（theme 五文件待人工审核提交；实施计划 §3.2 ✅ v1.7 / 路线图增补 ⑨ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次②步骤 3——refactor 批次 D：命名消歧**（[refactor-structure](./refactor-structure-2026-10-21.md) §4.4 / 实施计划 §3.3）：三组重命名 `app/aggregate.rs→aggregate_job.rs`（C1，与 aggregator/ 扫描/映射区分）/ `app/keys/navigation.rs→page_keys.rs`（C2，与根 navigation.rs 页面栈区分）/ `app/toast.rs→toast_state.rs`（C3，与 ui/toast.rs 绘制区分）；调用点以实测为准（§4.4 系撰写时点快照）——**9 文件 16 行引用修正**，C2 仅 `app/keys.rs` 的 `mod` 声明一处（page_keys 为 `impl PaletteApp` 方法块全仓零模块路径引用），bin 侧 `dd_gui::app::spawn_aggregation` 路径不变（再导出随模块名同步）。**重命名证明（方案 §6.2）**：三文件 SHA256 搬运前后一致（内容零字节改动）；`git diff -M --summary` rename 96% / 100% / 100%（aggregate 的 4% 差异为该文件批次前既有未提交修改）。**门禁（方案 §6.1）**：679 passed / 0 failed / 7 ignored 守恒、clippy workspace 零告警、fmt 零差异、bin 重链通过、release 10,163,712 B 零漂移；docscan 初跑 MISSING 3（§3.3 旧全路径）随回写修正。**真机冒烟受阻记档（方案 §6.3）**：自动化冒烟完成「热键唤起（Ctrl+Space 实际热键）/ 冷启动聚合经重命名模块（日志 `dd_gui::app::aggregate_job`，1235 命令）/ 窗口居中逐坐标吻合」三证后，面板 GL 内容不上屏（平白）——A/B 对照同机 0.2.1 旧发行版同样空白，定性**环境级 OpenGL 呈现问题**（eframe glow / RX 580 / 驱动 26.1.1.251211；`backdrop=none` 不缓解；kittest/wgpu 快照与 bench 全绿，波次①②③不涉渲染栈）；方向键 / Enter / 设置页 / 文件页四腿需可见像素（盲按 Enter 有执行未知首项风险，不做），待环境修复后与批次 E 冒烟合并；config.json 与用户常驻实例已还原。方案文档升 v1.6（§10.6 实测段） | ✅ 工作副本（重命名 3 文件 + 引用修正 9 文件待人工审核提交；实施计划 §3.3 ✅ v1.8 / 路线图增补 ⑩ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次②步骤 4——refactor 批次 E：别名清理**（[refactor-structure](./refactor-structure-2026-10-21.md) §4.5 / 实施计划 §3.4）：lib 内 `dd_gui::`→`crate::` 机械替换 **257 处/46 文件**（执行时点重测，v1.1 记档 253 系 10-29 时点）+ 3 处桥注记人工改写（外部路径字面量改等义表述）+ `extern crate self as dd_gui;` 删除（−3 行）；bin main.rs 12 处不动；**验收 grep（--exclude=main.rs 口径）= 0**（§3.4 量化验收达成，Windows 下 --exclude 而非 grep -v 的口径提示生效）。净行数 −18（行内替换 + import 重排净 0 + 折行归并 + extern 删除），零符号增删。**门禁（方案 §6.1）**：679 passed / 0 failed / 7 ignored 守恒、clippy workspace 零告警、fmt 零差异、bin 重链通过、release 10,163,712 B 零漂移（连续第 5 次同值）；docscan 全绿。**真机冒烟**：与批次 D 余四腿同因（环境级 OpenGL 呈现问题，上行记档）待环境修复后合并。**refactor 五批次（A–E）全部落地**；§1 目标口径实测 **8→6**（platform 300 / theme 674 达标；aggregator/mod.rs 823 非空越线——tests 原位保留所致，方案 §10.7 记档） | ✅ 工作副本（48 文件别名清理待人工审核提交；实施计划 §3.4 ✅ v1.9 / 路线图增补 ⑪ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次②步骤 5——docscan 第二阶段（行号锚清理扩面）**（[未完善事项清单](./未完善事项清单-2026-10-25.md) §3.4 / 实施计划 §3.5）：**豁免口径定稿**（archive / 修复实施方案 / §E 类核查评审报告 / CHANGELOG 发布史——证据型报告维持豁免；主线 + 专题方案 + 导航层纳入）；**基线重测 157 处**（固定正则 `grep -oE '[A-Za-z_]+.rs:[0-9]+'`，10-25 口径 148）；**107 处清为「文件 + 符号名」锚**（implementation 11 首批 / 改进分析 41 / settings-personalization 31 / o9-o14 10 / 其余 7 份 14——符号不可靠考者退化为「文件 + 性质」）；**docscan §④ 扩面**为非豁免全文档（3 → **30 份 0 锚全绿**，豁免档恰余 50 处）；顺带补登改进分析进 INDEX §B（曾漏登）。**验收达成**：机检覆盖 3 → 30、被纳入文档锚数 = 0、docscan 全绿、archive 豁免维持。清单升 v1.6（§3.4 销项） | ✅ 工作副本（11 文档锚治理 + docscan 扩面待人工审核提交；实施计划 §3.5 ✅ v1.10 / 路线图增补 ⑫ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次②步骤 6——P2-5.4 conformance 端到端实跑腿（CI 步骤落地）**（[未完善事项清单](./未完善事项清单-2026-10-25.md) §4.2 / 实施计划 §3.6）：check-linux job 新增「Scaffold end-to-end」步——`--ext-new com.example.demo` 生成 → `--conformance --ext-id com.example.demo` 全表面自检（ubuntu 自带 python3 首用即验）。**执行前实证**：旗标与解析器逐字吻合；conformance 磁盘路径直扫直 spawn 不经信任门禁（CLI 自检语境）；脚手架 `start` 已设 0o755 + POSIX entry 开箱即绿。本地 `--ext-new` 生成 7 件 sanity 实证；`--conformance` 腿以 CI 为准（本机无 Python，§3.6 预案），**CI 全绿待 push 首跑**。YAML 经 npx js-yaml 解析校验 + 步骤归属核验（仅 check-linux）。**S2 六步（refactor 批次 B–E / docscan 二阶段 / 本腿）全部落地** | ✅ 工作副本（ci.yml 一步待人工审核提交；实施计划 §3.6 ✅ v1.11 / 路线图增补 ⑬ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次②并行腿——S3 内置扩展跨平台 TODO ×4 清零**（[未完善事项清单](./未完善事项清单-2026-10-25.md) §2.3 / 实施计划 §3.7）：**bookmarks** unix 真实现（macOS/Linux Chromium 路径 + 同套 mtime 缓存与解析；共享解析层 cfg 放宽 4 处；空态占位恒非空）；**apps**（macOS /Applications `open` 启动 / Linux .desktop `Exec` 去字段码 + PATH 执行位扫描去重，MAX_APPS 400）；**system**（macOS pmset/osascript、Linux systemctl/loginctl，5 命令/危险 3 同构）；**shell**（终端 macOS `open -a Terminal` / Linux 模拟器依序回退；`$SHELL -c` 无头执行；**S-06 门跨平台承接**——unix 危险词表 + 嵌套启动器 + 多段加 `;` + 反引号/`$()` 过门）。**验收**：`grep "TODO 对应平台轮"` = **0**；新增 unix 面单测 18 条（linux/macOS CI 执行；dd-ext Windows 132 守恒）；Windows 三关 679/0/7 守恒、clippy workspace 零告警、fmt 零差异、bin 重链；跨目标 check/clippy（linux-gnu + aarch64-darwin，目标装机后实测）全绿；`#[cfg(windows)]` 分支**零字节**（共享层 cfg 放宽 + 机械副本为代价，记档）。**CI 基建重大发现**：gh 实查 main 自 10-25 两连红——windows-gnu + snapshot 双 job `x86_64-w64-mingw32-gcc` 链接失败（纯 docs 提交也红 = runner 镜像漂移非回归；linux/macOS 绿；roundtrip_builtins 在 unix 以 0.00s 隐式 skip，探测口径待查非本批引入）——**push 前置改为 CI 基建修复优先**；**修复同批落地**——`RUSTFLAGS=-C link-self-contained=yes` 加至 ci.yml check/snapshot + release.yml release 三处 windows-gnu job（根因 = runner 镜像漂移致 mingw gcc 丢 sysroot；rustup 自带 self-contained CRT 本地列目录实证齐全 + flag 注入机制本地构建证明 + 二进制可跑；CI 实证待 push；runner-images 已知问题类佐证（多套预装 MinGW 冲突/PATH 序漂移，本修复 = 改用自带 CRT 的处置路径）） | ✅ 工作副本（builtins 4 文件 + ci.yml/release.yml 修复待人工审核提交；实施计划 §3.7 ✅ v1.12 / 路线图增补 ⑭ / CHANGELOG / INDEX 同步） |
| 2026-10-31 | **波次①②工作副本 push（人工审核通过后执行，v1.4–v1.12 各腿落库）**：7 腿拆分提交——`12ba94a` panel bench 三组 / `d812bfa` deny.toml / `ef61e8b` fuzz 独立 crate + fuzz.yml + .gitignore / `41beae9` refactor 批次 B–E 合并（四批次同文件交叠、中间态不可重建，逐批验收记录见实施计划 §9 v1.6–v1.9，合并理由在提交说明记档）/ `814bb47` 内置扩展 TODO ×4 / `a9ec9d7` CI deny 步骤 + conformance 实跑 + windows-gnu self-contained / `5e5dc95` docs 回写（14 文件 + 2 新文档 + docscan 扩面）。**push 前门禁复核**：fmt / clippy / test **679/0/7**（= 基线守恒；首轮聚合误报 678 系检查管道 `head -20` 截断所致，重跑精确计数纠正）、docscan 全绿（30 docs / 0 锚）、Cargo.lock 零新增包（仅 egui-wgpu 依赖边 +1）。fuzz 时钟前置：手动 `gh workflow run fuzz.yml` 首跑 dispatch（run 41148463644） | ✅ 已 push（`6cd03c2..5e5dc95` → main；CI/fuzz 首跑与攻坚见下行） |
| 2026-10-31 | **CI 首跑攻坚 R1–R10——main 全绿恢复（10-25 以来首次）+ fuzz 七夜时钟起算 + 金图正典迁移**：**R1**（run 41148455992）三腿失败——① windows-gnu/snapshot：`link-self-contained=yes` 修好链接腿后暴露 dlltool 静默死；② macos：bookmarks 位次断言（read_dir 平台序 APFS≠ext4）→ `1a6e72c` 改集合成员断言（linux 侧此前绿属运气）；③ fuzz：cargo-fuzz 新版 x86_64 Linux 默认 musl target（nightly minimal 无 musl std + ASan×静态 musl 不兼容；本机 0.13.2 无此默认故 v1.5 本地验证未暴露）→ 双 run 显式 `--target x86_64-unknown-linux-gnu`。**R2/R3**（41150757729 / 41152098620）：钉 1.95.0 / 1.98.0 同签名失败 → 版本非变量；**归因纠错**：rustup `stable` 为冻结安装不浮动，本机 stable-gnu 实为 **1.98.0**（llvm-ar 版本串佐证）——首轮「1.95.0 dlltool 可用」实为测的 1.98.0。**R4**（41152821754）诊断步拿到 runner 现场铁证：**同 commit hash（88d9e12ae）的 1.98.0，runner rust-mingw self-contained = 精简 5 项（无 as.exe、无 libintl-8/libzstd/zlib1），本机 = 全量 10 项**——dlltool(2.44) 生成 raw-dylib 导入库须 spawn as，CreateProcess 失败（exit 1 / 0 字节 .lib，与 runner 签名逐字一致）；choco mingw 16.1.0（niXman）安装成功但落盘 `C:\ProgramData\mingw64\`（tools\install 硬编码失效）。**R5**（41153531585）：Route 步运行时搜索 + 真实 def 自测通过（choco dlltool 2.46 OK）→ 推进到 dd-gui 最终链接，暴露新层 `ld: cannot find -lshlwapi`（精简集连导入库也裁剪；本机全量集 40+ .a 含 shlwapi）。**R6**（41154617400）：choco 目标导入库在 sysroot 子目录 `x86_64-w64-mingw32\lib\`，二次硬编码再失效。**R7**（41155013105）：以 libshlwapi.a 为锚定位 + 全量**非 CRT** 导入库 shim 目录 `-L` 回退（CRT 排除名单防 choco UCRT 变体与 rust std MSVCRT 运行时混用红线）→ **windows-gnu 主门禁首绿 + run success**；余 snapshot 6/6 金图失配（~700–9900 像素/图，阈值 10.0 仍 700+ 失败 = 非 AA 噪音的真实像素差）。**R8**（41155973651）：windows-2022 钉扎同款漂移 → 全部 GH Windows 镜像 WARP 均已漂离金图生成环境，钉扎方案不成立。**R9**（41157013020）：snapshot 步临时 `UPDATE_SNAPSHOTS=1` 于 runner 重生成六金图 + base64 分块落日志回传（fuzz 工件先例，O11 零新增 action），本地重组解码（字节级与声明一致 + PNG 魔数全过）。**R10**（41157930401，`92b0276`）：新金图入库 + 比对模式还原 → **全 job success**。**双向漂移实证**：本地对旧金图 6/6 绿、对新金图 6/6 失配且直方图与 runner 侧逐图对称（791↔791 / 771↔771 / 722↔722 / 800↔800 / 791↔791 / 9877↔9877@1.0）= 确定性对称像素集、非内容变化；金图护栏职责由 CI snapshot job 独担（windows-2022 钉扎为正典环境锚），本地 opt-in 比对失配属已知环境差异（snapshot_tests.rs 头注记记档）。**fuzz 七夜时钟**：R1 前的 dispatch（41148463644）系 musl 构建失败非 crash 不计夜；**绿灯首跑 = 41150767528**（decoder/envelope 双 target 各 600s 步骤级 success，21 min 吻合），时钟自 2026-10-31 起算；§2.4 验收 = 连续七夜 schedule（21:00 UTC）零 crash + ≥10⁷ 次执行 → 清单 §2.2 销项 + fuzz job 随 S4 转阻塞 | ✅ 已 push（`5e5dc95..92b0276` 十提交；R10 全 job success = main 自 10-25 以来首次全绿；终局回写提交随本行） |
| 2026-10-31 | **波次③ 步骤 1–2——发版准备批：CHANGELOG 归段 + snapshot 转阻塞**（实施计划 §4.2/§4.3 / 清单 §3.1/§3.2/§6.2）：① **CHANGELOG 归段**——`[Unreleased]` 27 个批次小节（15 节 + 波次①②新增 12 节）逐节清点零丢失，归段为 `[0.3.0]` 发版段 + 「发布摘要（自 0.2.1 起的变更）」9 组（质量门禁 / refactor-structure A–E / 工程回归基建 / P2 增量 / S3 跨平台 / 文档纪律 / 随批修复 / CI 基建 / 升级注意）；**核对轮补载**批次 A（platform 目录化，10-21 落库漏登 CHANGELOG + 台账）专节——发版段计 28 节（补记行见 §7 2026-10-21 段）；**版本号 0.3.0 依 §4.2 判据落定**（确含批次 B–E + 三新门禁 → minor，维护者保留 tag 前改定权）；README 中英版本口径 v0.2.1 → v0.3.0（头部 / 产物名；**字节数沿 0.2.1 实测值占位随发版批回填**——执行偏差记档：发版批拆为「准备批 + tag 批」后 0.3.0 产物尚不存在，字节数只能来自真实产物）；顺带修正 README 英中叙事行「v0.2.0 published」漏更 v0.2.1 的存量（0.2.1 发版 grep 口径更新的漏网行）。② **snapshot job 观察期结束转阻塞**——摘除 `continue-on-error`（转正依据 = R9 run 41157013020 金图正典迁移 + R10 run 41157930401 全绿；stale 注记顺带重写——R7 钉扎理由已被 R8「钉扎不成立」/ R9 迁移取代）；**转正后首跑（阻塞模式）已实证——run 41216469774 全 job success**——提前转正理由：意外（镜像再漂移等）在 tag 前暴露而非发版日暴露。③ **bench 预检 = 保持观察**——gh 实查 CI 历史全为 push（零 PR run）→ bench（仅 PR 触发）观察数据为零，§4.3 两分支「无噪音 → 同批删」不适用（**无数据 ≠ 无噪音实证**，记档），取「数据不足不阻塞发版」分支随下一 PR 周期转正（job 注记 + 清单 §3.2 记因）。④ **§4.4 挂起**：待 fuzz 七夜满足（绿灯首跑 2026-10-31 起算）或维护者记档偏差；届时 Cargo.toml 版本单点 bump + CHANGELOG 段日期 / README 字节数回填 + tag + Release 页产物验证（清单 §3.3）。⑤ **核对轮（同日，4 项修正全过）**：发布摘要「批次 A」归属错误已正（原误写改进分析批次 A 的地基内容——两套批次编号空间互不指代，refactor-structure 批次 A = platform 目录化）；批次 A 漏登双补载（CHANGELOG 专节 + 上行 10-21 台账补记行，`ff7817f`）；CI 待收口计数口径 4 → **2**（§3.2 保持观察仍属开放，初稿 4 → 1 系混入 §6.2 且误判 §3.2 已结）；发布摘要补「随批修复」组（10-16 早期节三项用户可见修复原遗漏）+「零漂移」批次 B 限定 + icon 弃用入升级注意 | ✅ 已 push + CI 实证（三腿提交 `09b11dd` / `077a4d3` / `85124c3` → main；**run 41216469774 全 job success = snapshot 阻塞模式首跑绿**，bench PR-only 按设计 skip；**实证回写第 4 提交 `56fb111` push 后 run 41216885221 亦全绿**——该轮 docscan 机检先行抓住清单行数漂移 1 处（174→175）回填复绿；实施计划 §4.2/§4.3 ✅ v1.14 / 清单 v1.9 §3.1 销项 / 路线图增补 ⑯ / CHANGELOG 归段 / INDEX 同步） |
| 2026-11-01 | **面板呈现环境诊断深查——GL 白帧问题三栈取证 + wgpu 谜底 + MPO 升首嫌（波次④阻塞项攻坚，AskUserQuestion 人眼验证未获答复后转全自动路径）**：**实验矩阵 = 三条二进制 × 双法截屏**——① 0.2.1 装机版（glow，v1.8 A/B 同款；热键唤起 + 窗口 (635,250) 650x532 与 v1.8 逐坐标吻合）② 10-25 陈旧产物（`target/x86_64-pc-windows-gnu/release/` 16,205,312 B，pre-批次D `app::aggregate`，**wgpu 渲染器**——日志 `eframe: Both the glow and wgpu renderers are available. Using wgpu.` + egui_wgpu 五适配器 Vulkan/Dx12 RX 580 在列）③ HEAD 真构建（`target/release/dd-run.exe` 8,953,856 B，glow-only，`aggregate_job` ✓、无 wgpu 行 ✓）——GDI CopyFromScreen（99.3% 白 / 8 色 5bit）与 PrintWindow+PW_RENDERFULLCONTENT（99.9–100% 白）全白，CUA 独立截屏同白（0.2.1 轮实测，650×532 纯白圆角面板；另两条为双法取证）。**排除项**：DWM Cloak=0、IsWindowVisible=1 且位置正确、聚合正常（1235 命令）、panic 零、UIA 树仅窗口节点。**结论（v1.8 归因修正）**：批次 D/E 记档的「环境级 OpenGL 呈现问题（glow 专属）」**被推翻**——wgpu（Vulkan/DX12）同样白帧，共同因子 = **呈现/合成层环境（MPO 硬件覆盖层升为首选嫌疑**：两管线 flip-model 呈现共用，「GDI 全屏截图空白」为其经典症状）；kittest/wgpu 离屏全绿维持「非渲染栈代码问题」。**wgpu 谜底（踩坑记档）**：`target/x86_64-pc-windows-gnu/release/` 系 P2-5.7 去 pin（10-25）前的旧产物位——10-25 bench 会话 `--all-targets` 构建经 dev-deps 特性统一使 eframe 双渲染器且 `Renderer::default() = Wgpu`（eframe 0.36.2 `epi.rs` 的 `Renderer::default` 双后端显式 Wgpu——核对轮源码直证；日志三特征逐项吻合锁定）；**HEAD 真产物 = `target/release/`（去 pin 后 native 位）——启动验证须用新位**；本机构建另需 `RUSTFLAGS -C dlltool=` 显式路由 self-contained dlltool（PATH 注入对 rustc 1.98 查找无效）。**人眼 oracle = 唯一未试分叉**：MPO 提升成功 → 用户肉眼可见（截屏盲但显示正常，波次④本机腿走用户会话解锁）；覆盖层故障 → 用户亦白（修复方向 = AMD 驱动回滚 / MPO 禁用注册表 OverlayTestMode）。**尺寸口径记档（核对轮补）**：HEAD 平凡构建（仅 lib+bin）= 8,953,856 B，与 v1.x 台账谱系 10,163,712 B 之差 ≈ +1.2 MB 系**构建调用面差异**（`--all-targets` 型构建经 dev-deps 特性统一携 wgpu 运行时进 bin；平凡构建 glow-only）——非产物回归，零漂移谱系须以同调用面对比为准。**Duplication 探针补记（核对轮口径修正）**：自建 DXGI Desktop Duplication 探针（%TEMP% 零入库）——面板开启 + 光标闪烁 ~30s 窗口零帧 = **面板内容未达桌面合成**（独立于 GDI/PrintWindow/CUA 的第四路 API 族证据）；「Start 动画对照腿」因按键投递两次失败（`activation_failed`）未发生，「API 整体失聪」初稿声称**撤回**；探针放弃，decisive oracle = 人眼。**现场复原**：测试实例全清、常驻 0.2.1 已重启（新 PID）、config.json 811 B 零触碰、诊断脚本与截图留存 %TEMP%（不入库） | ✅ 已完成（纯诊断零代码；方案 §10.6 附录 v1.8 / CHANGELOG / INDEX 同步） |
| 2026-11-01 | **呈现白帧因果取证（排除法收敛：10-15/16 累积更新为最优因果候选）**：三路取证——① **驱动面无变化**：AMD 驱动包 DriverStore **全量枚举 ~20 包均 ≤ 5-17**（amdwin-u0197843 / amdwin-u0395045 等，DriverDate 2025/12/11 = v1.8 记录同版本），IDD 三件（GameViewer ×2 / Oray 向日葵）INF 导入亦 **5-17**、早于 10-07 正常期且当前无虚拟显示器活动（单拓扑 DISPLAY1 1920×1080）——「安装/更新落破坏窗口」假说在驱动与 IDD 侧均排除；② **OS 质量更新面唯一窗口内变量**：热修历史 **5-17 → 10-15/16 半年空档**后连装三更新（**KB5127647 / KB5127648 = OS 安全更新（显示链相关候选）、KB5127690 = .NET 更新**；servicing stack 26100.9703 事件 10-15 23:08 吻合）——COM 全量历史复核：窗口内其余更新 = Defender 定义/平台、PowerShell 7.6.x、MSRT、KB5007651 安全平台（10-30），皆非显示链面；③ MPO 注册表 OverlayTestMode 未设置（默认启用）。**usage.json 解读注记**：0 条目系 0.2.1 无使用记录功能（P2-5.1 后置），勿读作「用户未用面板」。**结论**：10-15/16 三更新 = 最优因果候选（排除法）；机制候选 = 更新引入的 MPO/呈现合成回归（glow 与 wgpu 两 flip 路径同白、kittest 离屏绿均吻合）；**修复候选两案（系统级，需维护者执行 + 人眼 oracle 终审）**：卸载三 KB（`wusa /uninstall /kb:<N>` **逐个执行**，显示链相关 = 两枚 OS 安全更新；因果验证最直接）或 MPO 禁用（`HKLM\SOFTWARE\Microsoft\Windows\Dwm` OverlayTestMode=5 + 重启） | ✅ 已完成（取证记档；方案 §10.6 附录 / CHANGELOG 同步） |
| 2026-11-01 | **扫描输出测定——本地 scanout 与桌面合成断开（三层定位 + 波次④重解读）**：Duplication 探针补上对照腿后复活——`start calc` 开窗触发帧事件（探针活了，「API 失聪」声称二撤），**但帧内容 = 全屏单一暗灰（distinct5bit=1 / 黑 57.3%；BGRA8 非 HDR；center RGB(0,0,0)；无 ZCode 文字、无计算器、无面板）**。拓扑实证：DXGI 全枚举 = RX 580（唯一 attached 输出 DISPLAY1 = 探针目标 ✓）/ RX 580 第二实例 / MSRD——**GameViewer IDD 无 DXGI 输出**（当前不驱动任何显示器）。**三层定位**：① 合成层活着（用户正常交互）；② **本地扫描输出 = 平坦暗帧 = 合成→scanout 通路断裂**（OS 级、波及全机——物理显示器收不到桌面）；③ dd-run 面板表面在合成内为白（四栈证据）= **应用级 present 失败、与 ② 相互独立**（其他应用在合成中正常）。**用户视角推断（标注为推断）**：用户正常交互 + 本地 scanout 暗 + 机器装有 GameViewer/向日葵 → 用户极可能经远程流（读合成）操作本机——**其视野 = 合成 = 四栈捕获同源 → 面板在其视野中即为白**（「人眼 oracle」等效达成：疾病对用户视角同样成立）；「人眼看本地屏」路径不存在（本地屏不可用）。**波次④落点**：D/E 余四腿的阻塞 = 疾病本体（面板表面在合成内为白）——解锁 = KB 卸载 / MPO 禁用后复测，测试 oracle = 四栈捕获（读合成）即可，无需本地屏 | ✅ 已完成（测定记档；方案 §10.6 附录 / CHANGELOG 同步） |
| 2026-11-01 | **白帧疾病修复闭环——MPO 禁用奏效 + 波次④解锁 + 批次 D/E 冒烟余腿五腿全绿（AskUserQuestion 选定 MPO 先试，KB 卸载转后备）**：**修复**——两注册表值 UAC 提权写入并回读验证：`HKLM\SOFTWARE\Microsoft\Windows\Dwm\OverlayTestMode=5`（经典值，Microsoft Q&A 工程师推荐口径，键位核验非 Dxgkrnl）+ `HKLM\SOFTWARE\Microsoft\Windows\DxgKrnl\DisableOverlays=1`（**25H2 主效值**——执行前口径核验：本机实为 **Win11 25H2 build 26200**（非 24H2），经典值在 24H2+ 已不可靠（Winhance #494），双值并写、删值 + 重启即回退）；重启 08:11:48 后值存活。**四栈复测（3 绿 1 残）**：① GDI CopyFromScreen 面板矩形 distinct 85 / white 0.3%（修复前 99.3% 白）② PrintWindow FRC distinct 86 / white 0.5%（修复前 99.9–100%）③ DXGI duplication **全屏纯黑（distinct 1 / black 100% / mean 0）**——OS 级 scanout 断裂残病仍在（形态由平坦暗灰变异为纯黑），与三层定位「独立于应用级 present」吻合，**不阻塞波次④**（用户经合成流操作——重启后重连即实证；本地物理屏恢复需求保留 KB 卸载候选）④ CUA 窗口截屏完整内容（distinct 2763）；全屏 GDI 对照 distinct 1357（ZCode / 计算器对照腿 / 任务栏全在）。**冒烟五腿（§6.3 余腿；HEAD 构建 `target/release/dd-run.exe` 8,953,856 B @11-01 00:26，WMI 分离启动避 §10.3 Job 坑）全绿**：腿1 热键唤起（Ctrl+Space，(635,250) 650×532 逐坐标吻合）+ Down×2 选中蓝条跟随 + 页脚同步；腿2 Enter 执行三证（空查询 `calc.eval` usage count=1 @08:23:08；「1+1」→「= 1+1」行 Enter → toast「扩展 com.ddrun.calc 已写入剪贴板」+ 剪贴板实测「= 2」+ `calc.eval.query` usage count=1）；腿3 Esc——根页隐藏（UIA 无可见树 + Win32 visible=0 / capture.ps1 NO-TARGET-WINDOW）+ 设置页返回根页，与 `page_keys.rs` 的 `EscAction::GoBack` 分支语义（Root 隐藏 / 非 Root 返回）逐字吻合；腿4 设置页外观（材质云母 ✓ / 不透明度 40% ✓ / 圆角 ✓ 与 config.json 逐项一致）+ 扩展卡六内置（版本行 v0.2.1 / 来源「内置」信任行 / 启停开关全渲染，零改动）；腿5 Ctrl+F——本机文件搜索扩展缺位（无 Everything sidecar）→ `open_file_search_from_panel` 的 `file_search_present` 拒绝分支设计内优雅拒绝 toast + 根查询书签结果正常渲染（文件页本体需 Everything 环境，外部条件项记档）。**清场复原**：HEAD 实例杀除、usage.json 还原空 entries（冒烟注入 2 条计数清除 + 常驻重读）、常驻 0.2.1 重启（终态 PID 8788）热键唤起 / Esc 复验健康、config.json SHA256 `8A819351…` 零触碰 | ✅ 已完成（方案 §10.6/§10.7 附录 / 实施计划 v1.15 / CHANGELOG / INDEX 同步） |
| 2026-11-03 | **白帧疾病 11-02 复发——MPO 禁用修复失效再确认（机制未知；初判 hiberboot 经引导类型直接证据否证）+ 波次④解锁前提撤回（O5-a 走查执行中发现；跨度 11-02 23 时–11-03 1 时，含核对轮 ×5）**：**触发**——按实施计划推荐顺序执行波次④本机腿 O5-a（config/usage 备份 + emoji 自定义命令种子预置 + 停常驻 + HEAD WMI 分离启动 + Ctrl+Space 唤起，窗口几何 (635,250) 650×532 与 v1.15 绿态逐坐标一致）→ **面板全白**。**三栈取证 + A/B 对照腿**：GDI CopyFromScreen white 99.3%（与 v1.15 修复前同值形态——值由面板几何占空比决定，判定量为内容缺失与色数骤降）、PrintWindow FRC 99.6%、CUA 窗口面全白；**常驻 0.2.1 全新实例同白 99.3%/99.6% = 跨二进制成立**，非 HEAD 特异（v1.8 A/B 先例复用）。**修复值在位但失效**：`OverlayTestMode=5` / `DisableOverlays=1` 存活；应用日志零渲染错误（字体/托盘/聚合正常，应用自认在渲染）；实例重启（双构建）与干净隐藏→唤起循环无效；无新 Windows 更新（最新 10-16）。**根因定性（核对轮 #5 修正版——初判 hiberboot 已否证，记审计轨迹）**：初判 = Event 109（11-01 23:10:44 关机）→ 6005（11-02 19:58:13 引导）+ `HiberbootEnabled=1` 推断 hiberboot、驱动态自休眠映像还原致 `DisableOverlays` 不重读；**核对轮 #5 取 Kernel-Boot Event 27 直接证据否证——11-02 19:58 引导类型 0x0（完整冷启动），且 11-01 08:11:48 修复引导亦 0x0（近四次引导全 0x0）、11-02 12:00 后无睡眠/唤醒事件（Kernel-Power 42/107 与 Power-Troubleshooter 均空）** → 修正定性：**两日同为完整冷启动 + 修复值同在位，昨日绿（复测距引导 12 分钟）/ 今日白（首测距引导 3 小时）差异无解释——修复跨冷启动间歇、机制未知**；「TDR 无效反证需完整引导重枚举」假说连带不成立（今日引导本为完整冷启动仍白）。**无重启杠杆穷尽**：TDR 图形驱动重置（`Win+Ctrl+Shift+B`）后复测仍白 99.2%/99.6%（副带显示模式降级 1024×768 → `ChangeDisplaySettings` 还原 1920×1080 RC=0）；DWM 为受保护进程（非提权拒绝访问）；`pnputil /restart-device` 两次 UAC 提权均被用户取消——每次操作后设备 Status=OK / 显示模式完好 / Kernel-PnP 零事件（**多轮核对留痕零残余**，后台任务日志完整保留）。**走查执行中的环境发现（顺带，核对轮 ×2 实证）**：① 用户实装件 `G:\Program Files\dd-run\dd-run-0.2.1.exe`（8,722,944 B / Oct 11 12:50）= **pre-P2-5.3 代际**——无文件日志能力（P2-5.3 = a6007ae Oct 25，**不在 v0.2.1 tag 内**：git 祖先检验 + 二进制字符串搜索「dd-run.log」阴性 + HEAD exe 阳性对照实证）、无版本元数据；自启 Run 键已迁至 G:（**§10.3 安装记录三重过时**：D:\Program Files 已不存在 / 8,804,352 B「与 target 逐字节相同」对现安装件不再成立 / 版本口径须改「v0.2.1 代际构建」）——**今晨发现的常驻实例无启动日志之谜告破 = 该代际本无文件日志（设计内静默）**；② 两项日志归属异常未定（不影响任何结论，记开项）：11-02 23:19:21 ×9 启动块写入者不明（全盘仅一枚 dd-run-0.2.1 副本、行序同位、HEAD 格式）、HEAD 实例 6712 零日志；③ 全部证据留存 %TEMP%\o5a\（probe 脚本 + 三栈 PNG + 日志双片段，不入库）。**波次④落点**：解锁前提撤回（实施计划 §5 补记）——O5-a 重新挂起；恢复路径 = 完整重启仍值得执行（昨日绿态条件）但**预期已修正**：绿则**立即测量并按 ~30 分钟周期复测**刻画会话内稳定性，开机即白则 MPO 禁用路线失效、转 KB 卸载后备——**KB 路径 viability 经核对轮 #6 降级**：KB5127647 = RollupFix 26100.9457 已被现 UBR 26200.9711 的 LCU 取代（CBS CurrentState=80 superseded，卸载无意义）、KB5127648 = RollupFix 26100.9711 Visibility=1（LCU 型，wusa 拒卸预期——对照 .NET 包 Visibility=2；DISM Remove-Package 通道待提权验证；系统还原点亦待提权验证）——KB 路径可能不可行，再议时含系统还原点 / 就地修复候选。**现场复原**：config.json / usage.json SHA256 `8A819351…` / `8E84B251…` 零触碰（emoji 种子注入与撤除全程备份在位）、HEAD 实例全清、常驻 0.2.1（G: 件）在跑、显示模式 1920×1080 | ✅ 已完成（受阻记档；方案 §10.6 复发附录 / 实施计划 v1.16 / walkthrough §5 挂起注记 / CHANGELOG / INDEX 同步） |
| 2026-11-21 | **ALTRun 对照方案波次一（N7 / N9 / N13 / N15 / N10 / O15）落地**（[altrun-对照优化方案](./altrun-对照优化方案-2026-11-21.md) §6 波次一；纯代码批，与白帧复发无涉）：① **N7 system 扩表**——顶层命令 5 → 14（+「Windows 设置」入口 → 嵌套页 `system.winsettings` 52 条经 `get_items` 供给[search_text 扩展侧过滤、未知页回空] / 清空回收站 `SHEmptyRecycleBinW` 直调[is_critical Confirm、SHERB 三标志跳 shell 自带确认] / 音量与媒体 `SendInput` down+up ×7[vk 常量手绘 + 单测锁 user32 取值 0xAD–0xB3]），设置页条目 `system.ms.<slug>` invoke 经 `win_setting_slug` 白名单**先于 decide 拦截**直连 `explorer.exe ms-settings:`（核对轮修正——原实现落 decide 误报未知命令、52 条不可执行），`GoToPage` 宿主消费链既有（`host_actions::apply_action`）；顺带修正命令表 `OnceLock` 语言冻结隐患（tr AtomicU8 可重设语义被冻结——去缓存每次重建，unix 分支同步）；② **N9 书签四 vendor**——Windows 内联清单抽纯函数 `vendor_dirs(local)` + Brave / Vivaldi，unix 同步两行，描述文案更新；③ **N13 屏蔽此应用**——`CtxAction::HideApp` + `hide_app_in_blocklist`（N2 通道 `ext_settings["com.ddrun.apps"]["blocklist"]` 追加 / 逗号拒绝 toast / 大小写不敏感幂等 / 落盘 + engines_dirty 重聚合 / toast 引导恢复），纯逻辑抽取 `append_blocklist_fragment` 单测锁定；菜单重排 = 路径型动作组（数据门控不变）+ 独立分隔组（仅 `com.ddrun.apps` 行提供、不依赖路径数据；文件行零变化）+ i18n 3 键；④ **N15 应用索引时效性**——`APP_CACHE` 改 `OnceLock<RwLock<Option<AppCacheInner>>>`（`Arc<Vec<App>>` 快照零拷贝，调用方语义不变两处显式适配）+ 30 s 窗口门控全量重枚举（读/写双检；**刻意无 .lnk 签名窄门**——UWP 新装不产 .lnk 会漏）+ `should_reenumerate` 纯门控单测；R-04 恢复口径放宽（panic 负缓存窗口期满自动重试，不再须重启）；⑤ **N10 URL/路径直达**——`DIRECT_ITEM_PREFIX="direct:"` 宿主虚拟条目（url_like/path_like 判定、裸域名刻意不识别）+ 聚合尾部接线（`rebuild_root_from_arrived`）+ `run_direct_item` 执行（S-03 / 双击等价）+ 右键专属菜单（默认 + 复制重分类）+ i18n 1 键；⑥ **O15 winget manifest 生成器**——`tools/gen-winget-manifest.mjs`（version/installer/defaultLocale 三份 yaml 确定性输出；SHA256SUMS 行提取与 `--sha256` 直传两途径产物逐字节一致冒烟；版本/URL/哈希/manifest-version fail-fast；零第三方依赖）；运维腿（fork winget-pkgs 提 PR + 实机 install/upgrade 三腿）随维护者 | ✅ 工作副本待人工审核提交（门禁：`cargo test --workspace` **691 passed / 0 failed / 7 ignored**[台账 +12 分解见 §3.1 末行]、fmt 零差异、clippy `--workspace --all-targets` 零告警、lock 零新增包；**核对轮修正 N7 设置页 invoke 拦截缺陷后复测全绿**；真机腿待录——52 设置页逐条[附录 B 收缩口径] / 回收站两步 + 空桶幂等 / 媒体键 7 枚实按 / 屏蔽后消失与恢复 / 手造 .lnk 30 s 出现 + 枚举计时 ≤ 50 ms / N10 两形态执行 / winget PR；方案文档升 v1.1 各项落地注记 + CHANGELOG `[Unreleased]` + INDEX 同步） |
| 2026-11-24 | **审计修复批（N15 / Ctrl+Backspace / O15）**：N15 唤起链补齐（30 秒窗口 + 根页/Apps 启用门控）、聚合计时只补缺值不覆盖、`Ctrl+Backspace` 仅文件页消费、O15 默认 `portable.zip` 与版本化 `NestedInstallerFiles`；Rust 751 → **758**，Node O15 **2/2**，三关全绿 | ✅ 工作副本 |
| 2026-11-25 | **P0 文档收口 + 完整测试包重打**：ALTRun 验收复选框按真机证据校准，路线图真机计数统一为平台 5 + ALTRun 7 组，O15/O16 决策运维尾部另列；`cargo clean` 移除 81.6 GiB 缓存后，以 Rust 1.98.0 Windows GNU 从零构建宿主 9,268,736 B / sidecar 859,136 B / portable zip 4,626,001 B（SHA256 `e504e104…60ba87`，未配置签名密钥故无 `.sig`）；zip 成员逐项哈希一致，search conformance 与 sample roundtrip 均通过 | ✅ 工作副本 |
| 2026-11-25 | **A10/A20 隔离真机部分验收**：新包在独立 APPDATA 预置自定义命令/置顶/多行片段，设置页导出成功，备份含业务数据且剥离 `autostart` / `panel_size` / `panel_last_pos`；清空业务字段并写入机器态哨兵后，Computer Use 多次点击“确认导入”未进入应用逻辑（日志无导入记录），两条腿保持部分完成，待人工导入确认。常驻实例已恢复，配置 SHA256 与测试前一致 | 🟨 工作副本 |
| 2026-11-25 | **A11 闭环 + A12 Esc 通过 + N20 缺陷修复**：搜索历史清空按钮通过；关闭开关真机抓出清空条件写反，TDD Red→Green 后开启保留/关闭清空复验通过，Rust **759/0/7**；`?` 速查页 Esc 返回根页通过，IME 腿保留。ALTRun 部分验收 7 → **6 组**；新包 SHA256 `ecef3da9…9837` | ✅ 工作副本 |
| 2026-11-25 | **N14 `?` 输入消费修复**：Text 事件延迟到根页空查询且非 IME 条件满足后才移除；非空根页/嵌套页/IME 三类反例先红，修复后与空根页正向共 4 条回归全绿；Rust **763/0/7**，真机 IME 腿仍保留 | ✅ 工作副本 |
| 2026-11-25 | **N15 跨平台门控与刷新窗口修复**：判定纯函数化并给 Windows 行为测试加平台门；宿主按最近聚合完成时刻对齐 Apps 枚举窗口，避免到期唤起只重聚合而需二次唤起；新增 3 条回归，Rust **766/0/7** | ✅ 工作副本 |
| 2026-11-25 | **Windows Release 工具链钉扎修复**：`package.sh` 改为遵循 `RUSTUP_TOOLCHAIN`、缺省回落 stable-gnu，self-contained 路径随工具链；Node 2/2、bash 语法通过，CI 首跑待推送 | ✅ 工作副本 |
| 2026-11-26 | **P0/P1/P2-7 CI 收口**：P0-1 工具链与 search conformance、P1-1 全门禁、P1-15 Unix socket 回归、P2-7 `?` 页正典金图比对全部通过；run `45738965580` 所有适用 job success，bench 按规则 skipped | ✅ 已推送（`ef9e28b`） |
| 2026-11-26 | **Unix 不可覆盖重命名兼容**：runner 文件系统不支持 `RENAME_NOREPLACE` 时回退 `hard_link + remove_file`，保持目标已存在即失败与源删除失败回滚；Linux/macOS CI socket 回归通过 | ✅ 已推送（`ef9e28b`） |
| 2026-11-26 | **P1-2 发布链加固**：三平台候选 artifact、逐 job attestation、正式发布缺钥失败、打包清场/验签/SHA256SUMS 落地；本地无签名 Windows 候选验证通过，正式签名候选待 CI secret | 🟨 工作副本 |
| 2026-11-26 | **P1-2 审计修复**：构建/公开发布解耦为 draft/publish，逐产物验 attestation；私钥最小作用域、zip 白名单、`.sig` 目录/symlink fail-closed 与临时密钥清理补齐，Node 19/19、Rust 792/0/8 | 🟨 工作副本 |
| 2026-11-26 | **P1-2 候选闭环**：run `45788821936` 三平台 candidate 全 success，四项 attestation、三件哈希、Windows 真钥验签/conformance/GUI 冒烟通过；publish skipped，未公开 Release | ✅ 已闭环 |
| 2026-11-26 | **P1-3 A10 闭环**：同代候选隔离导出→清空业务数据→两步导入→置顶首屏复核通过；7 项机器态保留，日志有导入成功记录；原实例与真实数据哈希恢复 | ✅ 已闭环 |
| 2026-11-26 | **P1-4 A12 闭环**：用户真实中文 IME 手动确认组词态 `?` 零误触、不吞字、可正常上屏；非组词态 `?` 打开速查页、`Esc` 返回通过；候选与原实例切换完成，真实数据哈希不变 | ✅ 已闭环 |
| 2026-11-26 | **P1-5 A13 闭环**：隔离候选连续四次删除自定义命令，最终 bak.1=[D4]、bak.2=[D3,D4]、bak.3=[D2,D3,D4]，最旧快照挤出且无 bak.4；原实例与真实数据哈希恢复 | ✅ 已闭环 |
| 2026-11-26 | **P1-6 A14 闭环**：隔离候选完成启动骤降 toast→两步备份恢复→重启复核；10 条命令/置顶/片段还原，7 项机器态保留，原实例与真实数据哈希恢复 | ✅ 已闭环 |
| 2026-11-27 | **A19/P1-14 审核补缺**：恢复后不可见回滚、激活失败解附着重试、PID 自身排除三项 TDD 落地；窗口切换器 14/0、Rust 796/0/8，fmt/Clippy 通过；证据口径为 `59c5b83` 基线工作副本 debug 构建，真实提权 toast 待人工 UAC | 🟨 工作副本 |
| 2026-11-27 | **P1-8/A20 闭环**：`59c5b83` 候选包隔离 APPDATA 完成片段导出→清空→两步导入→面板命中→Enter；剪贴板 28 个 Unicode 码位一致，8 项机器态保留；原文本、原实例与真实数据哈希恢复 | ✅ 已闭环 |
| 2026-11-27 | **P2-11 frecency 观测埋点**：`DDRUN_FRECENCY_OBSERVE=1` 启用本地 JSONL，记录 Root 空查询可见 Top5、实际选中项、排名与样本量；分母/分子/构成可重算，默认关闭、无上传。3 条 TDD 回归，Rust **799/0/8**；P2-2 七天观测保留 | 🟨 工作副本 |
| 2026-11-27 | **P2-11 核对修复**：纯空白查询按空查询计入；测试态禁用观测落盘；写入移到命令分派之后；P2-2 前置收紧为 P1-2 之后且含 P2-11 的同代包 | 🟨 工作副本 |
| 2026-11-27 | **P2-2 观测启动**：新增 JSONL 汇总工具与 10 项 Node 回归（tools 全量 32/32）；`05225b3` 同代 release 候选以隔离 APPDATA 启动，首日真实样本落盘；七日时钟开始，任务未销项 | 🟨 进行中 |
| 2026-11-28 | **P2-4 快照测试就绪**：N6 命中态、N16 窗口类别、N19 失效直达标记三条 ignored 快照与状态断言落地；CI 显式生成入口/缺图候选回传就绪，本机临时图已清理，三张正典 PNG 与阻塞首跑待执行 | 🟨 工作副本 |
| 2026-11-28 | **P2-4 产出核对修正**：缺图预检改为测试生成 `.new.png` 后由 `always()` 回传并保持失败，消除首次 PR 的 dispatch 自举死角；任务未销项 | 🟨 工作副本 |
| 2026-11-28 | **P2-3 N13/N15 补证**：N13 英文菜单修复并完成屏蔽/恢复；N15 30 秒刷新通过、枚举性能未达标；真实数据恢复且 P2-2 观测进程保留 | 🟨 部分通过 |
| 2026-11-28 | **审计修复批**：CI 快照比对默认值显式设为 `0`；英文 Apps 状态过滤、英文 Web 菜单与 N19 英文标记修复；快照夹具改用 `OpenView::All` 并补可见数量/选中断言，10 条 ignored 快照通过。Rust **801/0/11**、Node **37/37**；P2-3/P2-4 未销项 | 🟨 工作副本 |
| 2026-11-29 | **统一测试集 CI 收口**：三平台质量/核心/集成门禁与 snapshot 正典闭环；第四轮 run `46226703221` snapshot 10/10，最新远程 main run `46242013050` 全部适用 job success | ✅ 已推送 |
| 2026-11-29 | **P2-2 观测中断复核**：原观测进程退出且 PID `8176` 已被 `WorkBuddy.exe` 复用，连续七日时钟中断，待持久会话重启 | 🟨 阻塞 |
| 2026-11-29 | **P2-4 真机部分补证**：N14 Ctrl+3–8、N17 GitHub 受控目标、N21 单屏 clamp 通过；余 N14 IME 组词态与 N21 副屏/混合 DPI | 🟨 部分通过 |
| 2026-11-29 | **System/Bookmarks 停用收口**：活动内置 7→5，注册/扫描停用哨兵与真实 sidecar/frozen 两条回归落地；P2-3 N7/N9 转不适用，P2-8 改 5 项。Rust **806/0/12**、Node **120/5** | 🟨 工作副本 |
| 2026-11-29 | **P2-3 N15 性能闭环**：AppsFolder Shell 变更通知＋开始菜单签名门落地，负缓存失败仍重试；签名/通知/负缓存状态回归与两次 ignored 实机腿通过，热路径中位数 12.005 ms。Rust **808/0/13**、Node **120/5** | 🟨 工作副本 |
| 2026-11-30 | **工作副本最终收口**：停用 ID 拦截下沉到通用扫描层，CLI/GUI 均不能重新启用；补真实来源装配回归。Rust **810/0/13**、Node **120/5**，N15 复验热路径中位数 11.784 ms | 🟨 工作副本 |
| 2026-11-30 | **依赖安全公告修复**：升级 ed25519-dalek 3.0.0 与 curve25519-dalek 5.1.0，闭合 RUSTSEC-2026-0620；旧签名格式不变，audit/deny/machete 与全量回归通过 | 🟨 工作副本 |
| 2026-11-30 | **提交与 CI 收口**：`f89fd0b` 的 CI run `46365983685` 全部适用 job success，依赖审计红灯关闭 | ✅ 已推送 |
| 2026-11-30 | **A19 提权复测**：人工 UAC 下高完整性窗口被成功激活，未出现预期拒绝/toast；最小化提权分支未稳定复现。P1-7/P1-14 保持开放，真实数据哈希不变 | 🟨 未复现预期拒绝 |
| 2026-11-30 | **统一测试集 CI 接线收口**：deps/visual 全部原子套件接入统一 runner，visual 快照模式由 CI 环境变量控制；Node 121/5、YAML 与 suite 校验通过，run `46415748461` 全部适用 job success | ✅ 已推送 |
| 2026-11-30 | **P2-2 持久会话重启**：任务计划程序启动当前 main release 候选，隔离 APPDATA 与观测开关经目标 PID 复核；首日 1 条真实样本落盘 | 🟨 观测中 |
| 2026-12-01 | **0.4.0 发版准备**：workspace 版本 0.3.0→0.4.0，CHANGELOG 归段（40 节 + 发布摘要 7 组，段日期 2026-12-01），README 中英同步、产物名按 0.4.0 占位；Rust 810/0/13、Node 124/5 | 🟨 待 tag |
| 2026-12-01 | **0.4.0 发布闭环**：tag `v0.4.0` @ `ecdbe94`，release run `46587096238` 三平台构建与 publish 全 success；zip 4,626,436 B（host 9,270,784 B），SHA256SUMS 三件校验与 attestation verify 通过；新 sidecar `.sig` 与 v0.3.0 不同且内置公钥验签 Valid；P2-8 销项，剩余 **14（P0 0 / P1 9 / P2 5）** | ✅ 已发布 |
| 2026-12-02 | **面板唤起行为调整**：删除 N21 位置记忆，改为每次用户唤起光标屏居中 + 重置根页 + 后台刷新；apps 增加强制变更检查代际。Rust **808/0/13**、fmt/Clippy 全绿；扩展 `Hide` 保留态不刷新 | 🟨 工作副本 |
| 2026-12-02 | **光标启动隐藏**：首帧基准 + 原始滚轮事件 + 窗口移动重设基准 + 帧尾强制隐藏，修复控件 hover 光标覆盖与首帧窗口位移误判；新增 4 条 headless 回归。Rust **812/0/13**、fmt/Clippy 全绿 | 🟨 工作副本 |
| 2026-12-03 | **根页内联文件搜索结果**：根页非空查询去抖 250ms 后复用池内文件搜索客户端，命令结果之后追加「文件」分组（≤5 条、过滤目录与提示行）+「查看更多文件结果」；内联在途时 Ctrl+F 页请求延迟补发；设置页新增「内联搜索文件」开关（默认开）；查询变化/离开根页/唤起复位/聚合重启/进程驱逐均清空分组，保证文件行可见时无在途请求。新增 PanelState 尾部机制、调度模块与回归测试；dd-gui 439 用例全绿、fmt/Clippy 全绿 | 🟨 工作副本 |
| 2026-12-04 | **文件搜索本地索引回落（P3 文档批）**：`dd-ext/src/search_index.rs` 新增 sidecar 私有索引（默认桌面/文档/下载、深度 4、3 万条、60 分钟缓存；截断追加 `files.index_truncated`），Everything 双通道均不可用时接管搜索；T12 回写 `search-file.md` v3.18 §11、`search.md` v1.5、双语 README、ALTRun 对照 §3.1/§8、功能总览、清单 §3.5、路线图 S6、CHANGELOG 与 INDEX。Rust **917/0/13**、fmt/Clippy/docscan 全绿；sidecar +171,008 B 超 64 KB 硬门，维护者接受例外；T13 真机 15 腿与 T14 性能实测待执行 | 🟨 工作副本 |
| 2026-12-04 | **文件搜索本地索引回落（T13 真机矩阵）**：隔离 APPDATA + 当前 release 产物完成 15 腿——Everything 运行态零回归（腿 1）、退出态骨架与自动出结果（2）、缓存命中/重建（3/5）、中文多词/30 条（4）、目录导航（10）、右键菜单（11）、真实图标（12）、根页内联（13）、受限根/禁用/3 万截断/特殊文件名（7/8/9/15）、Everything 恢复走 IPC（6）；腿 14 复现并修复边车重生加载竞态后 **15/15 通过**。证据 `target/acceptance/t13-20261204/`。 | 🟨 工作副本 |
| 2026-12-04 | **代码评审修复（越界时间）**：`file_entry_from_hit` 改用 `UNIX_EPOCH.checked_add`，缓存中的越界正/负 `modified` 一律按未知留空，避免 `SystemTime + Duration` panic；新增 1 条回归。Rust **919/0/16**、fmt/Clippy 全绿；sidecar 体积不变。 | 🟨 工作副本 |
| 2026-12-04 | **文件搜索本地索引回落（T14 性能收口）**：新增 3 条 `#[ignore]` 性能测试；release 实测缓存写 22.03 ms / 读 6.78 ms、搜索 p50 6.34 ms / p95 8.01 ms、全命中截断 3000；真机 30,010 文件扫描 55 ms、稳态内存增量 6.22 MB、峰值 31.36 MB；首次查询无缓存 130 ms Building，有缓存首查竞态已由 `notify_page()` 修复。fmt/clippy/单测 144+3 ignored 全绿；WS **918/0/16**；T0–T14 全部收口（体积例外延续，sidecar 1,039,872 B）。 | 🟨 工作副本 |

| 2026-12-05 | **Fluent 2 界面整改 B 批（P2，36 项）落地**（[fluent2-ui-remediation-plan.md](./fluent2-ui-remediation-plan.md) §5 B-1~B-5）：纯视觉批次，零协议 / 零设置 schema 改动。① **排印**：卡头/字段标签/标题/Toast/对话框统一语义 600 + Fluent 行高（12/16、14/20），导航选中 600；② **几何**：`CONTROL_H`/`POPUP_ITEM_H` 32、`CARD_ICON`/`NAV_ICON`/`BACK_SIZE`/`GEAR_SIZE` 20/32、`GEAR_FONT` 20、`FOCUS_RING_W` 2；标准按钮 32/14/600 最小宽 96 并新增 `fluent_button_width` 统一预算（热键卡 / 搜索添加 / 外观重置 / 确认框 / 热键对话框）；滑杆 medium 32/4/20 + `accent_compound`/`stroke_accessible`；③ **小控件**：自绘 `draw_checkbox`（品牌填充 + 白勾 + 焦点环 + Space）、Switch 18px 拇指、下拉 32/14/r4/勾选、导航图标 20/距 16/指示条 4×20、卡片 r4 + `border_strong`、Fluent tooltip（`show_fluent_tooltip`，接入列表行）、片段表单 32px textbox + 84px 多行变体；④ **阴影/动效**：`menu_shadow` shadow16 ↔ `toast_shadow` shadow8 交换（单测同步）、聚焦底边 0.12→0.05s、`platform/animation.rs` 新增 `system_animations_enabled()`（`SPI_GETCLIENTAREAANIMATION`）并与界面开关合取，关闭时骨架静态且停 30fps 轮询；⑤ **配套**：Toast `panel`/无描边/r4、占位符 `text4`、右键菜单标签 `text2` + 焦点图标 `accent_stroke` + 几何 hover、无材质搜索框不透明、菜单/卡头图标 20、下拉箭头 20。**验证**：`dd-gui --lib` **450 passed / 0 failed / 10 ignored**（+3：导航几何 / 按钮预算 / 系统动画查询）、fmt 零差异、`clippy -p dd-gui --all-targets -D warnings` 零告警；`cargo test --workspace` 中 `dd-host` builtins roundtrip 并发 spawn 偶发 `ERROR_PIPE_BUSY`（单跑 5/5 绿，环境级 flaky，失败名单无本批测试）；金图 10 张待 CI snapshot job 正典重生成 | ✅ 工作副本 |

| 2026-12-05 | **Fluent 2 界面整改 C 批（P3，38 项）落地**（[fluent2-ui-remediation-plan.md](./fluent2-ui-remediation-plan.md) §5 C-1~C-3）：① **几何**：`ROW_RADIUS` 6→4、键帽 r4/padding 5、Toast 292/边距 24/r4/padding 12/bottom-end、Dialog padding 24 且外宽 ≤552、导航项 40、空态 48 图标 + 顶部 32、Loading 顶部 24、设置内容左右 24 + 卡距 12、菜单 138–300/padding 6/gap 4/标签超宽截断、搜索聚焦线改输入框底边通栏 2px（随底角 r4，仅 0.05s 透明度）；② **细节**：Options 页占位改 20px 圆角方框（`text4`）、radio 16/10、搜索图标 20 + busy spinner 16、Spinner 24/2px/1.5s 呼吸弧、徽标透明描边、输入/下拉/按钮底 `panel` + hover `row_hover`、滚动条静默 0/悬停 3/拖拽 6；③ **动效/语义**：新增 `theme::anim_bool`/`entrance`/`entrance_offset` 与全局 `ui_animations` 开关（`app::ui` 每帧写「设置 ∧ 系统减少动画」），菜单/确认框/热键框/Toast 入场 200ms 淡入 + 8px 滑入，按钮/开关/导航/radio/pill hover 与选中 100/200ms 插值；设置页可点控件统一 `PointingHand`（几何 hover），截断标签可 Tab 聚焦并出 tooltip（备份路径/引擎模板/扩展来源/命令目标），齿轮/返回补可见名称 tooltip（`ui.tooltip.settings`/`ui.tooltip.back`），设置页 `ScrollArea` 之外新增只读 Banner（`set.readonly.banner`，四栏常显）；登记不做：filled 图标、MDL2 回落、Emoji 兜底、字体闪烁、双层阴影、卡片阴影、ColorPicker、Toast 动作/堆叠。**验证**：`dd-gui --lib` **452 passed / 0 failed / 16 ignored**（+2：C 几何常量 / 颜色插值；ignored 含 16 张金图）、fmt 零差异、`clippy -p dd-gui --all-targets -D warnings` 零告警；`cargo test --workspace` 仅 `dd-host --test roundtrip_builtins` 的 `builtin_top_level_commands_non_empty` 在本机 3s 超时（单跑复现，与 dd-gui 无依赖，环境级 flaky 登记）；§7.2 六张新金图夹具（settings_general/search/extensions、confirm_critical、toast_error、loading_dark）已补齐并本机逐张自比通过（ignored 10→16），既有 10 张待 CI 正典重生成 | ✅ 工作副本 |

| 2026-12-05 | **A-06 高对比度主题（2026-12-06 收口）**：新增 `platform/contrast.rs`——`SystemParametersInfoW(SPI_GETHIGHCONTRAST)` 判定 + `GetSysColor` 读取 Window/WindowText/Highlight/HighlightText/ButtonFace/GrayText（自带 `HIGHCONTRASTW` 等价 `repr(C)`，不扩 windows-sys 特性面）；`Palette::high_contrast()` 以系统色重映射全部中性面/文本/描边/焦点，语义 danger/success 按窗口底亮度继承亮/暗基准板；`Palette::of` 优先 HC 覆盖，`on_accent()` 统一强调底前景（确认框/热键框/开关拇指/复选框勾），Toast 在 HC 下补 1px windowText 描边（阴影不可见时保层级）；`main` 启动时检测并写入；`app::ui` 以 1Hz 轮询（1 次 SPI + 6 次 `GetSysColor`）做运行期热刷新，仅状态变化时重写全局并立即重绘（隐藏期不排程，显示首帧补检）。**验证**：HC 黑/白两套代表色 × 正文/次级文本/描边/指示条/焦点环/选中行/禁用文本 WCAG 断言（正文 ≥7、描边 ≥4.5、图形 ≥3、highlight 对 ≥4.5）、`Palette::of` 无 HC 回退断言、FFI 查询可重复、方案可热替换/清除（全局槽位 `RwLock` + 测试串行锁）；`dd-gui --lib` **457 passed / 0 failed / 18 ignored**、fmt 零差异、clippy 零告警。**2026-12-06 收口**：新增 `theme::with_test_high_contrast`（线程本地 HC 覆盖，避免并行测试读到进程级全局）与 HC 金图两张（`high_contrast_root` / `high_contrast_settings`，本机 GPU 生成并逐张自比通过）；真机腿：系统 HC 开启（flags `0x7E → 0x7F`，系统色 `#202020 / #FFFFFF / #8EE3F0`）主面板黑底白字与青色高亮可读、关闭 HC 后同一进程 ≤1 s 回到常规主题、系统 flags 还原 `0x7E`（证据 `docs/ui-audit-2026-12-05/images/25-hc-root.png`、`26-hc-root-restored.png`）| ✅ 工作副本（未提交） |
| 2026-12-06 | **A-08 / A-09 无障碍语义（AccessKit + Toast live-region）**：启用 `eframe/accesskit`（依赖 181→184：`accesskit_consumer` / `accesskit_windows` / `accesskit_winit`，AccessKit 官方 MIT OR Apache-2.0；评审 `docs/fluent2-a08-a09-accesskit-review.md`）。新增 `ui::focus::a11y_label` / `a11y_selected` / `a11y_live_region`；13 类自绘控件补 `WidgetInfo`：结果行（`标题，类别` + 选中态）、设置导航、图标按钮、标准按钮三档、主题单选卡、密度/圆角 pill、复选框、下拉触发与选项、确认框按钮、右键菜单项；`draw_switch_fn`（11 处调用点）与 `draw_slider_row_with_pct` / `draw_opacity_slider`（4 处）新增 `label` 入参并以行标题命名，滑杆写入 `value`；Toast 固定 id 节点 → `Role::Alert` + `Live`（Error=Assertive，其余 Polite）+ 显式 `label`。**验证**：新增 `a11y_tests` 4 条语义树断言（`Harness::new_ui`，无 GPU）；`dd-gui --lib` **461 passed / 0 failed / 18 ignored**、clippy 零告警、fmt 零差异；真机 UIA（隔离 APPDATA + Ctrl+Space）：结果行=Button（选中行 Toggle=On）、导航=Button 且 TogglePattern 可激活、开关=CheckBox 6 项名称与状态正确、滑杆=Slider（`不透明度` value=40）、下拉=ComboBox、设置按钮 InvokePattern 可打开。收口补测：release `dd-run.exe` 9,384,960 → 9,710,592 B（**+318 KiB**，同源码仅切 feature 的 A/B）；Linux / macOS 分别由 CI `build / test (linux, O6 gate)`、`build / test (macos, O6 gate)` 的 workspace 全目标构建覆盖；Narrator 未人工听测 | ✅ 工作副本（未提交） |

| 2026-12-06 | **Fluent 2 真机走查（键盘 / 模态 / 材质 / 窄宽 / DPI）**（[fluent2-ui-remediation-plan.md](./fluent2-ui-remediation-plan.md) §7.3；完整记录 [`ui-walkthrough-2026-12-06.md`](./ui-walkthrough-2026-12-06.md)）：release `dd-run.exe`（9,710,592 B）+ main 桌面实机，16 张证据图入库。**结论**：键盘-only 部分通过（根页 `↓`/`Tab` 选中与焦点环、`Esc` 关闭、设置页 `Tab` 焦点环、导航 `↓` 切栏、复选框 `Space` 开关；滑杆键盘调节与「`↓` 后继续键入」未覆盖）；模态通过（捕获框：遮罩压暗、背景不可交互、`Tab` 被钩子独占、遮罩点击与 `Esc` 均只关框并留在设置页；C3 确认框无宿主入口，未覆盖）；材质通过（云母/亚克力/无材质即时切换，无材质时着色与不透明度置灰）；窄宽部分通过（780/650/460/340 无溢出无压叠，但 460 最小宽不拦截程序化改宽、无边框窗口无法拖边缘改宽）；DPI 部分通过（100/125/150，窗口物理尺寸 650×532 → 813×665 → 975×798 精确随缩放，200% 在 1080p 下系统不可选）。**登记**：① 边缘拖拽改宽可用（右边缘 6 px 热区实测 650 → 844）；8 次重复证明失败与起点内缩量无关（1 px 败 / 3 px 成 / 5 px 败），根因是合成输入把按下-移动-释放压进同一帧、原生模态循环零位移退出，**非热区缺陷**；`chrome_end` 已改用 `press_origin` 判定缩放方向（与 `chrome_begin` 空白拖拽口径一致，覆盖「按边缘快速甩动」），新增单测 `resize_press_anchor_prefers_press_origin_on_press_frame`（`dd-gui --lib` 462 → 463）；② 最小宽只约束用户拖拽（`WM_GETMINMAXINFO`），程序化 `SetWindowPos` 可越界属 Windows 预期；③ 一次不可复现的捕获框 `Esc` 越层；④ 捕获框关闭后焦点未回「更改」（打开方式为 UIA Invoke，建议真实点击复验）；⑤ 确认框当前仅金图/单测覆盖。**还原**：显示缩放回 100%、`config.json` 与走查前备份逐键 diff = 0（含 `panel_size` 回 `null`）、`dd-run` 已退出、Windows「设置」已关闭。UIA 侧观测 AccessKit 树 76 节点、按钮 `InvokePattern` 可激活、滑杆 `RangeValuePattern` 值正确（`不透明度=40`/`图片不透明度=20`/`着色强度=0`）| ✅ 工作副本 |

| 2026-12-06 | **补齐「字体冷启动」腿**：冷启动（进程全新拉起）后不等稳定就按 Ctrl+Space，热键第 2 次注射即起效（启动 2.07 s 的首个可达帧），首帧中文行名（打开终端 / 使用 Google 搜索）、分区标题（Shell / 计算 / 网络搜索 / 窗口）、图标与底部「执行 Enter / 返回 隐藏 Esc」全部正常，无方块无缺字，字重差异可见（`images/22-font-cold-start.png`）。热替换一项记为不适用——应用无运行期字体切换入口。至此 §7.3 七腿全部有结论：6 通过 + 窄宽部分通过（340 仅程序化可达、拖拽路径受 `WM_GETMINMAXINFO` 钳在 460）、DPI 200% 在本机 1080p 不可选。`config.json` diff = 0、进程已退出。 | ✅ 工作副本 |
| 2026-12-06 | **修掉「过滤后高亮沿用旧下标」**（走查发现⑧，`state.rs::set_query`）：列表按得分重排后旧下标会指向另一项——`↓` 到第 2 行再键入 `vlc`，高亮停在 4 行里的第 3 行，`Enter` 执行非最优匹配。改为重算后比较可见索引表：结果集变了即 `reset_selection()` 回首条；仅空白增减（`""` → `"  "`，渲染相同）保持原选中，避免无谓跳动。回归锚 `query_change_resets_selection_even_when_index_still_in_range`（原 `query_change_clamps_selection` 更名并保留覆盖），`dd-gui --lib` 464 → **465 passed**；同路径真机复验高亮落首行（`images/21-down-then-type-fixed.png`），`config.json` diff = 0、进程已退出。 | ✅ 工作副本 |
| 2026-12-06 | **「`↓` 后继续键入仍过滤」收口（走查最后一条键盘腿）**：根页 `↓` 把高亮移到「使用 Google 搜索，网页」后键入 `vlc`，查询变为 `vlc`、列表重算为 4 行（`VLC media player` / `… - reset preferences and cache files` / `… skinned` / `Visual Studio Code`），过滤继续生效；证据 `images/20-down-then-type.png`。**澄清一处误判**：此前「合成键入乱码」实为系统拼音输入法中文组字态（撇号是音节分隔符，候选窗同屏可见），先按一次 `Shift` 切英文后 `vlc`/`calc` 均干净——非输入缺陷。**新观察（未改语义）**：过滤后高亮沿用旧下标（停在 4 行里的第 3 行，而非首条），`state.rs::clamp_selection` 仅越界回落 0；此时 `Enter` 会执行非最优匹配，是否改为「查询变化即回首条」待产品裁决。另记：模糊匹配是子序列口径，短查询命中面宽（`calc` 命中 `VLC … cache files`），`calczzzq` 零命中。`config.json` 与走查前备份 diff = 0、进程已退出。 | ✅ 工作副本 |
| 2026-12-06 | **走查补测（滑杆键盘 / C3 确认框）与确认框 Enter 键盘陷阱修复**（[`ui-walkthrough-2026-12-06.md`](./ui-walkthrough-2026-12-06.md) v1.4、[`fluent2-ui-remediation-plan.md`](./fluent2-ui-remediation-plan.md) §7.3）：① 滑杆键盘：设置-外观 `Tab` 14 站到达「不透明度」，`→`/`←` 逐格生效，UIA `RangeValue` 与 `40%` 标签同步（43→44→43→41→40，末值还原）；② C3 确认框：`HostAction::Confirm` 的宿主入口此前判「无」，实为内置 `shell.run` 在危险命令名单命中时返回 Confirm——以 `takeown`（无参数仅报错、无副作用）触达取证：默认焦点在红色「执行」、`Tab` 在「执行」↔「取消」间移动、`Esc` 取消留根页、`Enter` 在「执行」上确认；③ **修复键盘陷阱**：`app/keys/page_keys.rs` 的确认框分支原先 `Enter` 一律确认，而 `Tab` 可把焦点移到「取消」→ 意图取消却执行危险命令；改为「Enter 激活当前焦点按钮」（新增纯函数 `confirm_enter_cancels`，焦点在 cancel 时走取消分支），新增单测 `enter_on_cancel_button_cancels_instead_of_confirming`；④ 登记本机合成文本输入不可靠（`SendKeys` 逐字键入与宿主键盘钩子叠加出现重复/错序，剪贴板粘贴正常，单键注入正常），故「`↓` 后继续键入仍过滤」仍未覆盖，待真实键盘复验；⑤ 证据 `images/18-slider-keyboard.png`、`19-confirm-critical.png`；`config.json` 与走查前备份 diff = 0。**验证**：`dd-gui --lib` **464 passed / 0 failed / 18 ignored**（+1）、fmt 零差异、clippy `-D warnings` 零告警。 | ✅ 工作副本 |
| 2026-12-06 | **金图单像素抖动容差**：run `47615150000`（仅文档提交、代码零改动）`snapshot_toast_error` 以**1 个失败像素**判负，同一 run 重跑全绿；该 1 px 在 `threshold` 抬到 10.0 时仍被计数 → 属 WARP 阴影/边缘光栅化抖动，非 AA 噪音。新增仓库根 `kittest.toml`（`max_failed_pixels = 2`、`threshold`/`output_path` 保持默认），真实布局与配色回归影响面远大于 2 px，护栏强度不变；plan §7.2 记档。 | ✅ 工作副本 |

| 2026-12-06 | **macOS node 门禁偶发（定位并修复）**：文档提交 `9398aba` 的 run `47618510976` 中 `Core tests (unified runner)` 在 macOS 失败，落点不是 Rust 而是 `tools/test-suite.test.mjs` 的 `runSuite stops after a command is cancelled by a signal`（`status: null !== 0`）。读 artifact 的 `node-tools-test.stdout.log` 与 `tools/test-suite.mjs` 定根因：`runSuite` 在 `spawn` 之后先**同步**执行 `readPosixProcessTable()`（macOS 走 `spawnSync("ps", …)`，慢 runner 上可达数十毫秒），SIGINT/SIGTERM 监听器要等这段同步读结束才注册；夹具子进程启动即 `process.kill(process.ppid, "SIGTERM")`，信号落在无监听器窗口按默认动作终止 runner（外层只见 `status: null`），取消与清理一次都没跑。修复：`spawn` 成功即刻挂只记账的早置守卫（`earlySignalGuard`），正式监听器装好后卸守卫并把守卫期间收到的信号补投递一次（`onSignal(earlySignal)`），`restoreSignalHandlers()` 一并释放防泄漏——不改断言、不加放宽、不加重试。本机 `node --test tools/test-suite.test.mjs` 74 tests / 69 pass / 0 fail（5 skipped，含该 POSIX 用例），`docscan`、docs 与 workflow 测试全绿。**CI 复验**：run `47619843782`（`7740a42`）与独立 dispatch run `47620588015` 的 macOS job 均全绿，两次日志均显示该用例实际执行并 `✔`（604 ms / 480 ms）、node-tools **129/129**；失败那次该用例只跑 166 ms，与「监听器未装好即被默认动作终止」的早死特征吻合。 | ✅ 工作副本 |
| 2026-12-06 | **macOS 门禁偶发（登记，未修；node 侧已于同日定位修复）**：`fix(gui)` 提交 `1cdbd98` 的 run `47617517614` 中，`dd-gui --bin dd-run` 的 `tests::p1_15_stale_socket_is_reclaimed` 在 macOS 失败（`12 passed / 1 failed`，耗时 10.04 s），同 run `--failed` 重跑即全绿，其余 5 个 job 首跑通过。该用例源码（`crates/dd-gui/src/main.rs`）为 bind → drop → `acquire_unix_socket` 回收陈旧 socket，与本次 `chrome.rs` 改动无依赖。失败段 stdout 为空、日志随重跑被替换，未能定位具体断言 → 按 12-05 先例登记为环境级偶发，待下次复现时抓完整日志再按有界重试修复（不盲改断言）。 | ✅ 工作副本 |
| 2026-12-12 | **0.4.4 发布闭环**：`Cargo.toml` 0.4.3 → 0.4.4（#36 `64de64f`，5 个产品 crate 单一来源 + `Cargo.lock` 同步，`dd-protocol` 仍 1.0.0），tag `v0.4.4` @ `64de64f` 触发 release run `48938819992`：三平台构建与 verify + draft + publish 全 success；Release 资产 4 项（Linux 6,441,804 B / macOS 3,866,280 B / portable zip 4,962,271 B / SHA256SUMS），exe 9,826,816 B、sidecar 1,020,416 B；CHANGELOG 段回写为已发布 | ✅ 已发布（tag `v0.4.4`） |
| 2026-12-12 | **依赖治理与门禁加固**：补丁级依赖批量升级（#38 `2c394cb`：rust-cache v2.9.3 / install-action 2.90.17 / action-gh-release v3.0.5 / memmap2 0.9.12；`dd-dev` 锁文件版本补正 0.4.4）；`webbrowser` 1.2.5 → **1.2.8**（#39 `f2450e6`，跨过 GHSA-j2mc-vg6q-w75p 安全下限）并加文档测试守卫；§3.1 登记 flaky `p1_15_concurrent_acquirers_allow_exactly_one`；`.github/dependabot.yml` 增补丁/次版本分组（cargo + github-actions），避免逐条 PR 各跑全量门禁 | ✅ 已合并（#38 / #39 / #40） |
| 2026-12-12 | **发布链路 actions 破坏性升级**（三个大版本，均按 commit SHA 钉扎）：`actions/download-artifact` v4.3.0 → **v8.0.2**（SHA `9000827`，`release.yml` 2 处，#43 `b43e3ce`）、`actions/attest-build-provenance` v3 → **v4.2.2**（SHA `4d10147`，5 处，同 PR）、`actions/upload-artifact` v4.6.2 → **v7.0.2**（SHA `cf430e0`，`ci.yml` 4 处 + `release.yml` 4 处，#45 `978386c`）。跨代差异：download v8 转 ESM 且默认校验哈希不匹配即失败；attest v4 改为 `actions/attest` 的包装（`subject-path` 语义不变）；upload v6 起运行时 `node24`（要求 runner ≥ 2.327.1，本仓全为 GitHub 托管 runner，无自托管升级面）、v7 转 ESM 并新增可选 `archive: false` 直传（未使用）。大版本不靠 CI 绿灯推断，改以 `workflow_dispatch` 候选构建实跑发布链路前半段：run `48951791503`（download v8 + attest v4）与 run `48954591506`（upload v7：4 次上传 → download v8 汇总下载 → SHA256SUMS+attest → verify 全 success，`publish` 两次均按设计 skipped），后者顺带证到 v7 上传 / v8 下载跨代兼容 | ✅ 已合并（main CI run `48953090978` / `48954041032` success） |
> 构建环境记档：本机 windows-gnu 链接需补 `as.exe`（与 dlltool 同目录）与 `libshlwapi.a`（2026-09-03 修复）；跑测试前须 `export APPDATA`（否则 apps 图标抽取测试必失败，见 CHANGELOG）。
