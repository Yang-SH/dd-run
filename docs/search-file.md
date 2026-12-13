# dd-run 文件搜索执行方案

> **状态**：生效中 ｜ **版本**：v3.23 ｜ **最后更新**：2026-12-13
> **关联**：[protocol.md](./protocol.md) · [search.md](./search.md) · [search-file-ctrl-f-icons-plan.md](./search-file-ctrl-f-icons-plan.md)

---

## 1. 当前生效结论（权威口径）

- **传输层 = 双通道**：`everything-ipc` crate 为**主通道**（已落地），`es.exe` 为**回落通道**（代码均存在：`search.rs` 中 `everything_available()` 约 :129、`interpret_es_output()` 约 :193、`run_es()` 约 :220、`search_via_es()` 约 :666、`decode_with_codepage()` 约 :294）。**不是 HTTP、不是 TCP 自研**。
- **回落失败不得静默**（2026-09-17 缺陷修复）：`es.exe` **以 `rc≠0`** 退出时（错误只在 stderr，如 `Error 8: Everything IPC not found.`）**不再**被当成「无结果」——`run_es` 带出退出码与 stderr，转 `Err` → 落成可读 `files.error` 项。仅 `rc=0` 且 stdout 为空才视为「无匹配结果」。
- **已落地范围**：P0（占位项专属文案 / guide subtitle 对齐 es.exe 通道）、P1（`more_commands` 三动作 + `host/set_clipboard` + 宿主调用链）、P2（`everything-ipc` 主通道 + `es.exe` 回落）代码均已实施；§6 的页内二次输入 200ms 去抖重拉、`host/open_url` 经 `ShellExecuteW` 打开均已落地（§6.1 的 `f ` 前缀自动进页已于 2026-09-19 移除，见 §6.1 / §8 v3.7）。
- **真机验收**：**A-33-05…A-33-10 两轮验收完成**（首轮 2026-09-15 / 第二轮 2026-09-17 补 `es.exe` 基线与回落分支，结论见 §4）—— **A-33-05 / A-33-06 / A-33-07 / A-33-10 通过**（A-33-05 含 2026-09-16 阈值修订 + 09-17 基线补测；A-33-06 两分支均实测），**A-33-08 已按范围结项（2026-12-13）**：仅 **Win11 × Everything 1.4 默认实例 × 非提升** 一条实测通过；Everything 1.5、1.5 命名实例、Win10、提升(UIPI) 四项**均不作覆盖承诺**，统一以「直连不可用时回落 `es.exe`」承接，环境矩阵不再作为待测任务；其余 A-33-01…A-33-04、A-33-09 已通过或代码已具备。
- **用户承诺口径（2026-09-19 定稿）**：A-33-06 已通过 → A-33 承诺红线**仅剩 A-33-08 的跨环境覆盖**；P2-6“IPC 探活真但查询失败且 es 失败”特殊分支已于 2026-11-27 闭环，不再作为未测项。**`es.exe` 前置表述已解除**（用户决策）：`search.md` 改为「**Everything 在运行即可用，`es.exe` 为可选回落通道**」；A-33-08 未覆盖的环境（提升权限 / 命名实例 / Everything 1.5）以「直连不可用时回落」表述承接，**不作全覆盖承诺**；**2026-12-13 维护者决定不测 Windows 10，承诺覆盖范围为 Win11**（Win10 不否定可用，只是不承诺覆盖）。
- **依赖与超时（唯一正确值，详见 §2）**：`everything-ipc = "=0.1.4"`（`default-features = false`）、`fuzzy-matcher`、`chrono`、`windows-sys 0.61`；**无 `windows 0.62`、无 `reqwest`/`urlencoding`/`tokio`/`async-trait`**；超时统一 `ES_TIMEOUT = 1200ms`（≤ 宿主 `get_items` 2000ms）。
- **进入方式与图标（v3.7，2026-09-19）**：进入文件搜索共**三条**路径——顶层入口项 / 兜底模板 / **面板内 `Ctrl+F` 一键直达**（任意页生效、栈深恒 2、仅 Root 查询带入、扩展不可用给 Toast）；**原「根页 `f ` 前缀自动进页」已移除**（`f ` 回归普通搜索词，见 §6.1 / §8 v3.7）；文件结果图标由「按扩展名的 12 类 glyph」升级为 **Windows Shell 真实图标**（协议零改动走 `IconKind::Path`，落盘缓存 `file-icons/`），抽取失败回落类别 glyph。细则见 **§10**（含 E1/E2 未达标与处置记录）。
- **根页内联文件预览（2026-12-03，2026-12-07 改为混排）**：根页输入任意非空查询，停止输入约 250ms 后复用**同一个**文件搜索客户端查询，结果与命令结果**同榜排序**（最多 5 条，过滤目录行），末尾附「查看更多文件结果」入口（Enter = 带当前查询执行 `Ctrl+F`）。同榜口径：文件行与命令行过同一个 `FuzzyMatcher`（标题 → 拼音 → 副标题路径 → 标签逐层），因此文件名命中可以与命令争排序位；本地模糊未中的文件行（Everything 靠 `ext:`/`dm:` 等语法命中）给地板分保留在列、排在命中之后，不丢行；同分时命令行在前、文件保持扩展返回顺序。有查询时列表**扁平渲染**（不再按 section 分组，行右侧类别徽标标识来源），分组标题只留给空查询的首屏启动器。设置页可关闭；扩展禁用或未信任时静默省略；Everything 不可用时，本地索引可用则照常显示（首次建索引期间暂无文件行，下一次输入恢复）。内联请求在途时 `Ctrl+F` 页面请求延迟补发，不报「扩展忙」。**失败处置（2026-12-07）**：`get_items` 超时（2s）先隔 1.5s 自动补发同一查询**一次**；仍失败则在结果区落一条可点提示行「文件搜索没有响应」（Enter 立即重试，改查询也会重新武装），不再把同一查询静默标记为已查过；进程已挂/崩溃仍走崩溃-桩 + 60s 冷却，不参与重试。该预览不显示目录行、不保证路径型图标（exe/lnk 等）即时为真实图标，完整结果与目录浏览仍以 `Ctrl+F` 文件页为准。
- **本地索引回落（v3.18，2026-12-04）**：`dd-ext-search` sidecar 内新增只读、范围受限、可落盘缓存的本地索引，**仅当 Everything 的 IPC 与 `es.exe` 都不可用时**接管文件搜索。默认根 = 桌面 / 文档 / 下载，深度 4，条目上限 30,000，缓存 60 分钟；可用 `DDRUN_INDEX_*` 环境变量覆盖，`DDRUN_DISABLE_LOCAL_INDEX=1` 关闭。达到条目上限时结果末尾追加 `files.index_truncated` 提示项。Everything 可用时**不读索引、不扫描、排序不变**。细则见 **§11**。
- **目录导航（v3.14，2026-11-22，N12）**：搜索框输入「**存在的目录路径**」（尾部 `\` 可省）→ 返回该目录**直接子项**（纯 `read_dir`，条目上限沿用 `RESULT_LIMIT = 30`；目录子项携带 `dir` 标签[协议零改动，tags 既有字段]）。**目录行 `Enter` 语义由「资源管理器打开」改为「进入该目录浏览」**（宿主把路径写入搜索框补尾 `\` 并按去抖重拉）；「打开目录」语义保留于右键「显示所在目录」（`files.reveal.<pid>`）；文件行 `Enter` 打开行为不变。辅助键位（仅文件搜索页生效）：`Ctrl+Backspace` = 搜索框删除最后一段路径（盘符根 / UNC share 根 / 退无可退 → 清空查询）；`Right` = 选中行名追加进搜索框（目录自动补 `\`；仅在路径浏览形态[查询以分隔符结尾]消费，自由文本态 `Right` 保留输入框光标移动）。`Tab` 保持列表导航、`Backspace` 单键保持输入编辑（批次 4.0 决策不动）；`Ctrl+F` 页与常规 Everything 查询行为零变化。

---

## 2. 传输层与依赖统一口径（取代全部旧追注）

> 本节为全文档**唯一权威口径**，合并原 v3.1「HTTP/TcpStream」、v3.2「es.exe」、v3.3「everything-ipc」三套互相推翻的追注。旧追注正文已删除，仅保留于 §8 版本演进表。

### 2.1 传输层：双通道

表：双通道角色与实现。

| 通道 | 角色 | 实现 | 状态 |
| --- | --- | --- | --- |
| `everything-ipc` | **主通道** | `EverythingClient::shared()`（WM_COPYDATA / `pipe`，纯 Rust，无 DLL 随包） | ✅ 已落地（P2） |
| `es.exe` | **回落通道** | `run_es()` 启动 `es.exe -json -n <limit> -size -dm -attributes <q>`，按系统 OEM 代码页（中文 Windows = 936/GBK）经 `MultiByteToWideChar`/`GetConsoleOutputCP` 解码 | ✅ 已落地（v0.1 起，P2 降级为回落） |

- 探测 `everything_available()`：主通道走 `EverythingClient::is_ipc_available() && is_db_loaded()`；回落走 `es.exe -get-everything-version`。
- 主通道优先，失败时**可观测地回落** `run_es`；连续失败超阈值后释放 `Arc` 触发重建，使通道能从回落态恢复到 IPC（见 §7.4 A-33-10）。
- 好处：用户**无需开启 Everything HTTP 服务器**；回落需 `es.exe` 已安装（`winget install --id=voidtools.Everything.Cli`）。

### 2.2 依赖（唯一正确清单）

表：dd-ext 与文件搜索相关的依赖。

| 依赖 | 版本 / 形态 | 用途 | 注 |
| --- | --- | --- | --- |
| `everything-ipc` | `=0.1.4`，`default-features = false` | P2 主通道（纯 Rust IPC） | 默认 feature 关闭，避免拉入 `tokio`/`folder`/`pe` |
| `fuzzy-matcher` | `0.3` | 文件名/路径模糊评分（skim `SkimMatcherV2`） | 本功能新增 |
| `chrono` | `0.4` | `date_modified` → Unix 秒（近因加分） | 本功能新增 |
| `windows-sys` | `0.61` | FILETIME / COM 接口等 Windows API | **既有基线**；原文档误写的 `windows 0.62` 不存在 |
| `dd-protocol` / `serde` / `serde_json` / `anyhow` | 既有 | 运行时与协议 | 基线复用 |

- **红线**：不得引入 `reqwest` / `urlencoding` / `tokio` / `async-trait`（同步模型 + 最小依赖）。
- `everything-ipc` 传递依赖 `tracing`：无 subscriber 时零开销，须实测**不向 stdout 输出**（stdout 是 NDJSON 协议通道）。

### 2.3 超时与编码（唯一正确值）

- **超时统一 `ES_TIMEOUT = 1200ms`**（`search.rs` 约 :53），探活与搜索共用；单请求总耗时（探活 + 查询 + 回落）≤ 宿主 `get_items` 2000ms。
- **编码**：路径 → `file://` 由 `path_to_file_url()`（`search.rs` 约 :99）完成，**不做 percent-encode**；`file://` 解析由宿主 `resolve_file_url_to_path()`（`platform.rs` 约 :529，旧的 `file_url_to_path` 已删除）以「存在性优先 + decode 兜底」处理。
- ⚠️ 原文档多处提及的 `pct_encode`（RFC 3986 URL 编码）**在全仓不存在**，相关段落已统一改为 `path_to_file_url`；查询参数对 Everything 为**原样直透**，不经任何 URL 编码（例外：以 `-`/`/` 开头的查询前置 `^` 转义（`search.rs` 的查询转义分支））。
- ⚠️ **未定义行为补录（2026-09-13）**：查询中的**双引号不转义**、查询**长度无上限**，均直接透传（`search.rs` 查询透传段）——含双引号的语义与超长查询的取舍由 Everything 自身决定，扩展层不做防护。

---

## 3. 已落地能力范围（P0/P1/P2 摘要）

- **P0（✅ 已实施）**：占位项专属文案（`files.hint`/`files.guide`/`files.error`）；`files.guide` subtitle 与模块注释对齐 es.exe 通道。
- **P1（✅ 已实施）**：每结果注册同一 `PATH_INDEX` pid，生成三动作——默认打开 / 显示所在目录（`explorer /select` + `raw_arg`）/ 复制路径（`host/set_clipboard`）；`spec().capabilities` 与 `examples/extensions.d/com.ddrun.filesearch.json` 同时声明 `host/set_clipboard`；宿主已渲染 `more_commands` 并发送 `sender=context_menu` 的 `invoke`（L2 NDJSON 冒烟通过）。
- **P2（✅ 代码已实施）**：`everything-ipc` 主通道 + `es.exe` 回落；L2 冒烟已验证 IPC 主通道真机返回真实结果。**真机验收 A-33-05…A-33-10 首轮已完成（2026-09-15，见 §4）**。
- **宿主侧（✅ 已落地）**：§6 页内二次输入 200ms 去抖重拉（`PAGE_QUERY_DEBOUNCE`，定义于 `refresh.rs` :13；调用点 = `refresh.rs` 的 `schedule_page_query_debounce`）、`host/open_url` 经 `ShellExecuteW(verb="open")` 打开（P1.5 修复，与 P2 互不依赖）。

---

## 4. 真机验收：A-33-05/06/07/08/10（两轮完成，2026-09-15 / 09-17）

> **状态：两轮真机验收完成，除 A-33-08 的跨环境矩阵外均已通过**。逐项实测、耗时分解、复现命令与未闭环项见 **[文件搜索 P2 真机验收报告](./search-file-p2-acceptance-2026-09-15.md)**（本节只留结论，细节不重复）。A-33-01…A-33-04、A-33-09 已通过或代码已具备。
> ⚠️ **红线（收窄后）**：A-33-06 已于 2026-09-17 两分支实测通过，A-33 承诺红线**仅剩 A-33-08**（环境矩阵未覆盖）；P2-6 特殊失败分支已于 2026-11-27 闭环。`es.exe` 前置表述**已于 2026-09-19 解除**（见 §1 与 §8 v3.8）。

表：两轮真机验收结论（环境：Windows 11 (26200) + Everything 1.4.1.1032；**首轮 `es.exe` 缺失，第二轮已装 ES 1.1.0.37**；第二轮产物 `sha256 ea2faf23…4aab6`）。

| 编号 | 结论 | 关键实测 |
| --- | --- | --- |
| A-33-05 | ✅ **通过**（09-17 两半均达标） | IPC 1000 次 p50 **24.156 ms**／p95 **28.300 ms**（对 < 30／< 50）；**`run_es` 基线 p95 324.213 ms → 降幅 91.27 %**（≥ 50 %）。**扩展自身成本 ≲ 1 ms**，耗时几乎全在 IPC 查询往返（＝ Everything 引擎地板）。首轮数据（p50 26.87／p95 31.49）留报告 §4.1 |
| A-33-06 | ✅ **通过**（09-17 两分支实测） | ① 两者均不可用 → **20/20 引导项**（p50 0.143 ms、max 760 ms ≤ 2000 ms）；② IPC 不可用但 es 可用 → **3/3 回落 `es.exe` 且返回 30 条真实结果**（通道 `ipc->es`，total 225–282 ms） |
| A-33-07 | ✅ **通过** | 1000 次查询无崩溃/无异常；RSS 稳态增长 **+5.86 %**（< 10 %）且序列震荡非单调；线程恒 5、句柄恒 159 |
| A-33-08 | ⛔ **已按范围结项（2026-12-13）** | 实测仅 Win11 × 1.4 × 非提升 × 默认实例；1.5 / 命名实例 / Win10 / 提升(UIPI) 不作覆盖承诺，按回落承接（矩阵不再作为待测任务） |
| A-33-10 | ✅ **通过** | 三轮注入均恢复，**09-17 起恢复判据为「通道回到 `ipc`」**：轮次 3 第 **8** 次查询／**15.16 s**（期间 3 次 `ipc->es` 回落 → 释放 client → 重建）；长驻进程未停留回落态 |

✅ *A-33-03 的 `%` / `#` 实际打开验证——**用户真机批量走查通过（2026-10-07，「真机走查基本无问题」批量确认口径，非逐腿判据记录，发现问题单项重开）**。A-33-09 已并入 CI 门禁；A-33-01…A-33-04 见 §7.4 表。*

**2026-09-16 阈值修订**：A-33-05 的 p50/p95 门禁**经用户决策修订**为 p50 < 30 ms、p95 < 50 ms（原 < 10 ms / < 30 ms 经实测**低于 Everything 引擎地板 11–25 ms**，不可达）；修订依据、复测数据与判定变更见[验收报告](./search-file-p2-acceptance-2026-09-15.md) **§4.1.1**。**这是验收标准的正式修订（记入 §8 版本演进 v3.4），不是静默通过**——原标准下的 ❌ 判定保留在报告 §4.1。

**2026-09-17 第二轮（补 `es.exe`）**：装 ES 1.1.0.37 后补跑 `bench` / `fault` —— A-33-05 基线半（降幅 91.27 %）、A-33-06 回落半（3/3 返回真实结果）均达标，**A-33-05 / A-33-06 由「部分」改判「通过」**；同时修掉一个**产品缺陷**：`es.exe` 失败（`rc≠0`，错误仅在 stderr）此前被静默当成「无结果」，现转为可读 `files.error` 项（报告 §4.2.1）。**A-33-10 的恢复判据改为通道级**（旧「有响应」判据会把 es 回落误判为恢复）。

---

## 5. 历史计划：Provider 路线 / 时间线 / 任务分解（v0.1 基线，已被 §2 取代）

> 🟨 **历史口径**：本节为 v0.1 计划期（v3.1 计划）的记录，反映「单 es.exe 通道 + HTTP 旧设想」等已被 §2 取代的内容。保留作 Release 验收门原始记录与任务分解蓝本，**不得据此新建传输层代码**。与当前实现冲突处已就地标注或指向 §2 / §7。

### 5.1 Provider 优先级与演进路线

```mermaid
flowchart LR
    subgraph v0.1["v0.1（本方案，5~6天，Windows-only）"]
        A1["Everything IPC<br>everything-ipc 主 / es.exe 回落"]
    end
    subgraph v0.2["v0.2（后续，跨平台）"]
        A2["+ fd Provider<br>（自动下载，兜底未装Everything的用户）"]
    end
    subgraph v0.3["v0.3+（远期）"]
        A3["+ ripgrep 内容搜索<br>+ 自研轻量索引"]
    end
    v0.1 --> v0.2 --> v0.3
```

v0.1 的 Provider 选择逻辑（极简）：

```text
扩展启动 → initialize 返回 provider（has_fallback=true）
用户在主面板输入 → 宿主对该 Provider 调 fallback_commands（得"在文件中搜索 {query}"入口）
  ├─ 选中该入口 → 宿主进 page（files.results），调 get_items(search_text=query)
  │     ├─ Everything 在线 → 返回前 N 条文件 CommandItem（可↑↓导航、回车打开）
  │     └─ Everything 不在线 → 返回单条引导项（点击显示开启方法 Toast）
  └─ 不选中 → 无动作
```

> 🟨 取舍（历史）：v0.1 已发布版本要求 Everything 在运行且 `es.exe` 可定位；P2 切主通道后 `es.exe` 降级为回落，普通用户不再需安装。两种情形都不要求开启 HTTP。Everything 仅 Windows，故 v0.1 仅 Windows 构建。

### 5.2 时间线（5~6 天，历史计划）

```mermaid
timeline
    title Everything 接入执行时间线
    section 前置：运行时补齐（第1天上午）
        D0 : 扩展 dd_ext 运行时支持 get_items（子页）
    section 阶段一：扩展骨架（第1~2天）
        D1 : dd-ext-search 内置扩展骨架
        D1 : ExtensionSpec + 清单 + NDJSON 联调
        D2 : EverythingProvider（探测/搜索/映射）
    section 阶段二：Everything Provider（第3~4天）
        D3 : 传输层探测 + search 实现（当前 es.exe / P2 everything-ipc）
        D4 : 字段映射 + date_modified 规范化 + 评分排序
    section 阶段三：联调与UI（第5天）
        D5 : 宿主聚合 + fallback/page 渲染 + 回车打开
    section 阶段四：测试与发布（第6天）
        D6 : 异常场景测试 + 文档 + 发布 v0.1.0
```

### 5.3 详细任务分解（历史计划，冲突处见 §2）

#### 5.3.1 前置：运行时补齐 `get_items`

当前 `crates/dd-ext/src/lib.rs` 的 `get_items` 分支曾硬编码返回 `-32005 Page not found`（5 个内置扩展无子页）。文件搜索需可浏览结果列表，协议 §6.3 已定义 `get_items(page_id, search_text)`，仅需在运行时补一个子页注册点，不改变协议。

```rust
// crates/dd-ext/src/lib.rs（已落地，签名与实现一致）
pub type PageHandler = fn(&GetItemsParams) -> GetItemsResult;

// ExtensionSpec 增加字段：
//   pub pages: Option<PageHandler>,
// serve_line 的 "get_items" 分支：
//   声明了 pages → 调 handler 返回 GetItemsResult（含 has_more_items / is_loading）
//   未声明（pages: None，如 5 个内置扩展）→ -32005 Page not found
```

- 验收：新增 `PageHandler` 后，原 5 个内置扩展 `pages: None` → 行为不变（仍 `-32005`）；文件搜索扩展 `pages: Some(get_file_items)` → 返回 `GetItemsResult`（单测见 `crates/dd-ext/src/lib.rs`）。
- 该变更为协议兼容（方法已存在），不修改 `docs/protocol.md`。

#### 5.3.2 任务 1.1：项目结构与注册位置

```text
dd-run/
├── crates/
│   └── dd-ext/                      # 复用既有内置扩展 crate
│       ├── Cargo.toml               # 依赖见 §2.2；[[bin]] 追加 dd-ext-search
│       └── src/
│           ├── bin/
│           │   ├── apps.rs          # 既有
│           │   ├── calc.rs          # 既有
│           │   ├── shell.rs         # 既有
│           │   ├── system.rs        # 既有
│           │   ├── websearch.rs     # 既有（最接近类比）
│           │   └── search.rs        # 文件搜索内置扩展（bin 名 dd-ext-search）
│           ├── lib.rs               # 运行时（含 get_items 补齐）
│           └── i18n.rs              # 既有
├── examples/extensions.d/
│   └── com.ddrun.filesearch.json    # 清单（源码版，${EXT_DIR} 相对定位 exe）
└── （发布归集，M7 批次 7.4/7.5：免安装 sidecar）
    dist/extensions.d/               # dd-ext-search.exe + 清单（tools/package.sh 产出）
```

> 开发期可用指向本地构建产物的清单（`entry.command` → `target\release\dd-ext-search.exe`）联调；发布由 `tools/package.sh` 归集进 `dist/extensions.d/`（宿主扫描**可执行文件同目录**的 `extensions.d/`，清单 `${EXT_DIR}` 自动定位 exe，解压即用）。清单 schema 见 [`docs/manifest-schema.md`](./manifest-schema.md)。

**`Cargo.toml`（dd-ext）依赖**：见 §2.2（已修正，删除原 `windows 0.62` 与 `pct_encode` 旧注释）。

#### 5.3.3 任务 1.2：协议对齐（不新增协议方法）

复用 v1.0 已定义方法，不向 `docs/protocol.md` 追加方法：

表：文件搜索复用的协议方法。

| 协议方法 | 文件搜索中的用途 |
| --- | --- |
| `initialize` | 返回 `provider.id=com.ddrun.filesearch`、`has_fallback=true`、`capabilities=[host/open_url, host/show_status, host/set_clipboard]` |
| `top_level_commands` | 首屏（query 为空）：可返回一条"文件搜索"说明项；或留空由 fallback 承担 |
| `fallback_commands` | 每个非空 query 返回一条入口项 `"在文件中搜索 {query}"`，`command=Page{files.results}` |
| `get_items` | 进入 `files.results` 页后，宿主带 `search_text` 调用 → 返回前 N 条文件 `CommandItem`（前置任务已补齐） |
| `invoke` | `files.open.<u64>` → 经 `host/open_url`（`file://`）打开文件，`Dismiss` |
| `host/open_url` | 扩展反向请求，打开 `file://` 文件；`host/show_status` 已声明但当前扩展未实际发起 |

> 删除原 v3 的 `search` / `search_status` 两张表（不在 v1.0 协议）。统一结果条目（扩展内部 `FileEntry`，对外映射为 `CommandItem`）：

```json
{
  "id": "files.open.17",
  "title": "main.rs",
  "subtitle": "C:\\proj\\src\\main.rs",
  "icon": { "type": "glyph", "value": "\uE7C3" },
  "section": "文件",
  "command": { "kind": "invoke" },
  "details": { "title": "main.rs", "body": "大小 1.0 KB · 修改 2024-05-30 12:34" }
}
```

> id 为 `files.open.<u64>`：路径经进程内索引（`register_path`/`lookup_path`）取回，不内嵌路径字符。

#### 5.3.4 任务 1.3：ExtensionSpec 与子页处理器（骨架）

```rust
// crates/dd-ext/src/bin/search.rs（骨架，与实际实现同构）
use dd_ext::{i18n::tr, run, Effect, ExtensionSpec};
use dd_protocol::messages::{GetItemsParams, GetItemsResult, InvokeParams};
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Icon, IconKind};

fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.filesearch",
        display_name: tr("文件搜索", "File Search"),
        description: tr(
            "基于 Everything 的本地文件搜索（输入 f 后空格直接进入）",
            "Local file search powered by Everything (type 'f ' to jump in)",
        ),
        frozen: false,
        has_fallback: true,
        capabilities: &["host/open_url", "host/show_status", "host/set_clipboard"],
        log_tag: "dd-ext-filesearch",
        top_level: top_level_commands,
        fallback: Some(fallback_commands),
        invoke: handle_invoke,
        pages: Some(get_file_items),
    }
}

fn fallback_commands() -> Vec<CommandItem> {
    vec![CommandItem {
        id: "files.search.query".into(),
        title: tr("在文件中搜索 {query}", "Search files for {query}").into(),
        subtitle: Some(tr("用 Everything 搜索本地文件", "Search local files with Everything").into()),
        icon: Some(Icon { kind: IconKind::Glyph, value: file_glyph(false).to_string() }),
        section: Some(tr("文件", "Files").into()),
        tags: Some(vec!["files".into()]),
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Page { page_id: "files.results".into() },
    }]
}

fn get_file_items(params: &GetItemsParams) -> GetItemsResult {
    let query = params.search_text.as_deref().unwrap_or("").trim();
    if query.is_empty() {
        return GetItemsResult { items: vec![hint_item()], has_more_items: false, is_loading: false };
    }
    if !everything_available() {
        return GetItemsResult { items: vec![guide_item()], has_more_items: false, is_loading: false };
    }
    match search(query, RESULT_LIMIT) {
        Ok(entries) => {
            // ⚠️ 原写法 score_and_sort(entries, query) 不存在；实际评分排序内联于
            // search.rs 约 :929-933（score/norm + sort_by 降序）。下为等价意图：
            let mut scored: Vec<_> = entries
                .into_iter()
                .map(|e| (score(&e, query), e))
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let items: Vec<CommandItem> = scored
                .into_iter()
                .map(|(_, e)| e)
                .map(to_command_item)
                .collect();
            GetItemsResult { items, has_more_items: false, is_loading: false }
        }
        Err(e) => GetItemsResult { items: vec![error_item(&e.to_string())], has_more_items: false, is_loading: false },
    }
}

fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
    if let Some(n_str) = params.id.strip_prefix("files.open.") {
        if let Ok(n) = n_str.parse::<u64>() {
            if let Some(path) = lookup_path(n) {
                let url = path_to_file_url(&path);   // 见 §2.3：不做 percent-encode
                return (CommandResult::Dismiss, vec![Effect::HostRequest {
                    method: "host/open_url",
                    params: serde_json::json!({ "url": url }),
                }]);
            }
        }
    }
    (CommandResult::ShowToast { message: tr("未知命令", "Unknown command").to_string(), duration_ms: Some(2000) }, Vec::new())
}

fn main() { run(&spec()); }
```

> 架构验证点（历史）：v0.2 接 fd 时，只需在 `get_file_items` 内增加「Everything 不可用 → 调 fd 兜底」分支，运行时/协议/清单结构零改动。

#### 5.3.5 任务 2.1：传输层探测与搜索请求契约（历史计划）

> 🟨 历史说明：原任务定义「拿到 `Vec<FileEntry>`」的结果契约；传输载体现以 §2 双通道为准。下方 `search()` 不绑定具体传输；下游评分/映射对两种传输透明。

```rust
/// Everything 是否在线（availability TTL 3s 缓存）。
/// 主通道：EverythingClient::is_ipc_available() && is_db_loaded()；
/// 回落：es.exe -get-everything-version。
fn everything_available() -> bool { /* 见 §2.1 双实现，主通道优先 IPC */ }

/// 执行搜索，返回归一化的文件条目（不绑定传输层：当前 es.exe JSON，P2 everything-ipc QueryItem）。
fn search(q: &str, limit: usize) -> anyhow::Result<Vec<FileEntry>> {
    // 当前：run_es(&["-json", "-n", &limit.to_string(), "-size", "-dm", "-attributes", q]) → 解析 JSON
    // P2  ：EverythingClient::shared().query_wait(q).max(limit)
    //         .request_flags(NAME|PATH|SIZE|DATE_MODIFIED|ATTRIBUTES).timeout(1200ms).call()
    todo!()
}
```

表：Everything 字段映射（→ FileEntry，传输无关）。

| Everything 字段 | `FileEntry` 字段 | 说明 |
| --- | --- | --- |
| `name` | `name` | 文件名 |
| `path`（es.exe）/ `QueryItem::get_str(Path)`（IPC） | `dir` | 所在目录，需与 `name` 拼接为完整路径 |
| `size` | `size` | 单位字节 |
| `date_modified` | `modified` | 须规范化为 Unix 秒（es.exe 日期串 / FILETIME；IPC `QueryValue::Time(FILETIME)`，复用 `filetime_to_unix`） |
| `type`（`"folder"`）/ `attributes` | `is_dir` | 目录判定首选；缺失时退回启发式 |

> ⚠️ 超时与阻塞：运行时主循环同步，`available()`/`search()` 同步阻塞。Everything 本地响应通常 <50ms，远低于协议 `get_items` 默认 2000ms。

#### 5.3.6 任务 2.2：字段映射 + `date_modified` 规范化（历史计划）

```rust
/// 把 Everything 的 date_modified 规范化为 Unix 秒；任一步失败返回 0（不 panic）。
fn filetime_to_unix(...) -> i64 + fn combine_filetime(...) /* 实现落点：search.rs :322 / :332；早期草稿名 parse_everything_date 未采用 */

/// is_dir 启发式（best-effort，v0.1）：type=="folder" 优先；否则无扩展名且 size==0。
fn guess_is_dir(name: &str, size: u64, type_field: &str) -> bool {
    if type_field.eq_ignore_ascii_case("folder") { return true; }
    !name.contains('.') && size == 0
}
```

> IPC 通道精确目录判定：`get_u32(RequestFlags::Attributes) & 0x10`（§7.2 P2.5），`guess_is_dir` 仅回落通道保留。

#### 5.3.7 任务 2.3：评分排序（历史计划，修复类型与归一化）

原 `score()` 的硬伤：`SkimMatcherV2::fuzzy_match` 返回 `Option<i64>`，与 `f64` 混算编译失败；skim 分数量级大。修正如下：

```rust
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;

/// 把 skim 原始分（i64）归一化到 0~1。
fn norm(skim: i64) -> f64 {
    if skim <= 0 { 0.0 } else { (skim as f64 / 1000.0).min(1.0) }
}

fn score(entry: &FileEntry, query: &str) -> f64 {
    let matcher = SkimMatcherV2::default();
    let name_score = norm(matcher.fuzzy_match(&entry.name, query).unwrap_or(0));
    let path_score = norm(matcher.fuzzy_match(&entry.full_path(), query).unwrap_or(0)) * 0.3;
    let recency = if entry.modified > now_7days_unix() { 0.1 } else { 0.0 };
    (name_score + path_score + recency).clamp(0.0, 1.0)
}

fn now_7days_unix() -> i64 {
    chrono::Utc::now().timestamp() - 7 * 24 * 3600
}
```

> ⚠️ `score_and_sort` 不存在：评分排序逻辑内联于 `search.rs` 约 :929-933（`entries.into_iter().map(|e| (score(&e, query), e))` 后 `sort_by` 降序）。`score`/`norm` 函数名保留。归一化阈值（`/1000.0`）为启发式，应标定。

#### 5.3.8 任务 2.4：Everything 侧适配（用户操作清单，历史）

1. 安装并运行 Everything（1.4+）；不要求开任何服务 / HTTP。
2. 安装 `es.exe`：`winget install --id=voidtools.Everything.Cli`（P2 后普通用户不再需此步，仅回落用）。
3. 验证：`es.exe -get-everything-version` 应返回版本号。
4. 无需网络/端口/防火墙配置——本机 IPC，无局域网暴露风险。

#### 5.3.9 任务 3：宿主联调与 UI（历史计划）

1. **入口**：主面板输入 → `fallback_commands` → "在文件中搜索 {query}"。
2. **进入结果页**：选中 → 进 `files.results`，调 `get_items` → 渲染前 30 条。
3. **结果渲染**（egui）：`title`=文件名，`subtitle`=灰色完整路径，`details`=大小/修改时间；↑↓ 导航，Enter 打开，Esc 返回。
4. **Everything 不可用**：`get_items` 返回引导项；不卡死不 panic。
5. **防抖**：由宿主侧控制（见 §6）。

> 删除原 v3 独立 Ctrl+F 面板（与单一聚合面板宿主模型不符）。

#### 5.3.10 任务 4：测试与发布（历史计划）

测试清单（基于本机 Everything）：

表：v0.1 测试清单（历史，量化值以 §5.6 / §2 为准）。

| 测试项 | 方法 | 预期 |
| --- | --- | --- |
| 基础搜索 | 搜 `readme` | 返回全盘匹配，<100ms |
| 中文搜索 | 搜 `文档`、`项目` | UTF-8 正常，无乱码 |
| 特殊字符 | 搜 `dd-run`、`v0.1` | 查询原样直透（不经 URL 编码；`-`/`/` 开头前置 `^` 转义除外），结果准确 |
| Everything 语法透传 | 搜 `ext:rs dm:today` | query 直接透传（免费获得高级搜索） |
| Everything 未启动 | 退出 Everything | `get_items` 返回引导项；点击弹 Toast；不卡死 |
| es.exe 路径变更 | 非 PATH 位置 | 环境变量 `DDRUN_ES_PATH=...` 指定 |
| 空结果 | 搜不存在关键词 | 返回空数组 |
| limit 截断 | 搜 `e` | 只返回 30 条 |
| `file://` 打开 | 回车打开 | 宿主 `host/open_url` 经 `ShellExecuteW(verb="open")` 用系统默认程序打开（P1.5 已落地，无 `cmd /c start` 兜底） |
| 长时间运行 | 连续 100 次请求 | 无内存/句柄泄漏 |
| `date_modified` 解析 | 本机真实响应 | 单测覆盖；异常置 0 |

单元测试重点（随扩展代码提交）：

- `filetime_to_unix` / `combine_filetime`（多格式 + 异常返回 0；文档旧称 `parse_everything_date` 的函数并不存在）。
- `score`：归一化 0~1；`搜 dd` 时 `dd-run` 排前；近因加分。
- `guess_is_dir`：`type=="folder"` 优先。
- `to_command_item`：`files.open.<u64>` id round-trip（`path_index_roundtrip`）。
- `path_to_file_url`（取代原 `pct_encode`）：UNC / 本地盘 / 含 `%` `#` 原样 / 退化形态（单测见 `search.rs` 约 :1403-1439）。⚠️ 原单测名 `pct_encode_*` 已随函数移除而废弃。
- `get_file_items`：空查询→hint、Everything 不可用→guide。

发布 v0.1.0（Windows-only）：

1. `bash tools/package.sh` 产出 `dist/dd-run-<版本>.exe` + 归集 `dist/extensions.d/`（file-search sidecar）。
2. `docs/search.md`：前置条件 Everything 安装 + `es.exe` 可定位（无需 HTTP）；语法速查表；配置项 `DDRUN_ES_PATH`/`DDRUN_EVERYTHING_DIR`；明确 v0.1 仅 Windows。
3. CHANGELOG："v0.1 文件搜索依赖 Everything（Windows）；fd 兜底 Provider 计划于 v0.2"。
4. 真机走查：解压绿色 zip → `Ctrl+F` 进文件搜索、升级覆盖 → tag → GitHub Release。

### 5.4 每日验收清单 D0–D6（历史）

> 🟨 历史计划期验收门（v3.1）；v3.2 落地后核心行为由 §6.3 承接。保留作原始记录。**销勾注记（2026-10-03）**：各门实际达成后未回勾，现按行内证据统一销勾——D5 的直达入口已于 2026-09-19 移除（现由 `Ctrl+F` 承担，见 §6.1 移除记录）；D6 的 v0.1.0 Release 已发布（见 CHANGELOG）。

- [x] **D0 结束**（前置）：`dd_ext` 运行时 `get_items` 支持 `PageHandler`；既有 5 扩展 `pages: None` 行为不变。
- [x] **D2 结束**：`echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | cargo run -p dd-ext --bin dd-ext-search` 返回正确 `provider`。
- [x] **D3 结束**：扩展 `get_items` 能从本机 Everything 拿到结果并映射 `CommandItem`。
- [x] **D4 结束**：`date_modified` 解析正确（单测）；搜 `dd` 时 `dd-run` 排前；退出 Everything 后返回引导项不挂起。
- [x] **D5 结束**：主面板输入即出"在文件中搜索 {query}" → 回车进结果页 → 打开文件 → Esc 返回。
- [x] **D6 结束**：测试清单全过；用户文档发布；GitHub Release v0.1.0（Windows）。

### 5.5 AI Agent 原子任务分解 T-01…T-25（历史计划）

> 🟨 历史计划，依赖拓扑图与任务表保留。与 §2 冲突的细节（如 T-08 `pct_encode`、T-06/T-07 超时 800ms/3s）已就地修正。

#### 5.5.1 依赖拓扑图

```mermaid
graph TD
    T01[T01 运行时PageHandler] --> T02[T02 运行时单测]
    T01 --> T04[T04 search.rs骨架]
    T03[T03 Cargo bin+依赖] --> T04
    T03 --> T05[T05 清单json]
    T04 --> T06[T06 探测]
    T04 --> T07[T07 传输层调用]
    T04 --> T13[T13 路径索引]
    T04 --> T26[T26 契约冒烟]
    T07 --> T09[T09 FileEntry/search解析]
    T09 --> T10[T10 日期解析]
    T09 --> T11[T11 guess_is_dir]
    T09 --> T12[T12 评分]
    T10 --> T12
    T09 --> T14[T14 get_file_items]
    T06 --> T14
    T09 --> T16[T16 to_command_item]
    T13 --> T14
    T13 --> T15[T15 handle_invoke]
    T14 --> T17[T17 编译+测试]
    T15 --> T17
    T16 --> T17
    T04 --> T18[T18 宿主f前缀进页]
    T01 --> T18
    T18 --> T19[T19 poll_page回填]
    T19 --> T27[T27 防重与Esc语义]
    T15 --> T20[T20 host/open_url file://]
    T17 --> T21[T21 package.sh归集]
    T05 --> T21
    T17 --> T22[T22 docs/search.md]
    T17 --> T23[T23 CHANGELOG]
    T21 --> T24[T24 发布构建+走查]
    T20 --> T24
    T22 --> T24
    T23 --> T24
    T17 --> T28[T28 性能与健壮回归]
    T24 --> T25[T25 GitHub Release]
```

#### 5.5.2 任务清单（P0 → P7）

表：P0 · 前置。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-01** | 运行时支持 `PageHandler` | `crates/dd-ext/src/lib.rs` | 新增 `pub type PageHandler`；`ExtensionSpec` 增 `pages: Option<PageHandler>`；`serve_line` 的 `get_items` 分支按有无 `pages` 返回或维持 `-32005`。不修改 `docs/protocol.md`。 | 5 扩展 `pages: None` 行为不变。 | — |
| **T-02** | 运行时 `PageHandler` 单测 | `crates/dd-ext/src/lib.rs` | `page_handler_none_still_32005` / `page_handler_returns_items`。 | `cargo test -p dd-ext` 通过。 | T-01 |

表：P1 · 扩展骨架。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-03** | 注册 bin 与依赖 | `crates/dd-ext/Cargo.toml` | `[[bin]]` 追加 `dd-ext-search`；`[dependencies]` 含 `fuzzy-matcher`/`chrono`（依赖见 §2.2）。 | `cargo metadata` 无误。 | — |
| **T-04** | `search.rs` 骨架 | `crates/dd-ext/src/bin/search.rs` | 照 §5.3.4 写 `spec()`；所有文案走 `tr(中文, English)`。 | 编译通过；字段与 §5.3.4 一致。 | T-01, T-03 |
| **T-05** | 扩展清单 | `examples/extensions.d/com.ddrun.filesearch.json` | 照 manifest-schema 写 `id`/`display_name`/`entry.command`/`platforms=["windows"]`/`capabilities`。 | `python -m json.tool` 合法。 | T-03 |
| **T-26** | NDJSON 契约冒烟 | `crates/dd-ext/src/bin/search.rs`、`examples/extensions.d/` | 管道驱动校验 `initialize`/`fallback_commands`/`get_items` 契约（不新增字段）。 | 响应与 §5.3.3 一致；对应 §5.4 D2。 | T-04, T-05 |

表：P2 · 传输层（探测 / 解析，everything-ipc 主 / es.exe 回落）。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-06** | Everything 可用探测 | `crates/dd-ext/src/bin/search.rs` | 实现 `everything_available()`：主通道 `is_ipc_available() && is_db_loaded()`；回落 `es.exe -get-everything-version`（3s TTL）。可注入。 | 单测 up/down 用注入式，不依赖真实 Everything。 | T-04 |
| **T-07** | 搜索传输 | `crates/dd-ext/src/bin/search.rs` | `run_es(args)`：启动 `es.exe -json -n <limit> -size -dm -attributes <q>`，超时 `ES_TIMEOUT=1200ms` 后 kill；解析 → `Vec<FileEntry>`。P2 增 `ipc_search(q, limit)`：`.timeout(1200ms).call()` → `QueryItem`；主通道优先 IPC、回落 `run_es`。 | 单测 `run_es_parses_json`（fixture）/ `ipc_search_maps_queryitem`（L3）；超时返回 Err 不 panic。 | T-04 |
| **T-08** | `path_to_file_url`（取代原 `pct_encode`） | `crates/dd-ext/src/bin/search.rs` | 实现 `path_to_file_url(path)`：UNC → `file://host/share/x`；常规 → `file:///<path>`（`\`→`/`），**不做 percent-encode**。 | 单测 `path_to_file_url_local_drive_keeps_third_slash` / `_unc_share_uses_host_authority` / 含 `%` `#` 原样 / 退化形态（见 `search.rs` 约 :1403-1439）。⚠️ 原 `pct_encode` 不存在，已废弃。 | T-04 |
| **T-09** | `FileEntry` + `search` 解析 | `crates/dd-ext/src/bin/search.rs` | 定义 `RawEntry`/`FileEntry`；`search(q, limit)` 经 `run_es`/`ipc_search` 取响应 → 解析 → `Vec<FileEntry>`。解析抽为纯函数 `parse_response(&str)` 以离线单测。 | 单测 `search_parses_everything_response` / `parse_response_malformed_returns_err`（本机真实响应 fixture）。 | T-07, T-08 |

表：P3 · 字段映射 / 评分 / 路径索引。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-10** | `date_modified` 规范化 | `crates/dd-ext/src/bin/search.rs` | `filetime_to_unix` / `combine_filetime` → chrono UTC 秒；失败返回 0（函数名以实现为准）。 | `date_parse_known_formats` / `date_parse_invalid_returns_zero`。 | T-09 |
| **T-11** | `guess_is_dir` | `crates/dd-ext/src/bin/search.rs` | `type=="folder"` 优先；否则无扩展名且 size==0。 | `guess_is_dir_folder_priority` / `_heuristic_boundary`。 | T-09 |
| **T-12** | 评分排序 | `crates/dd-ext/src/bin/search.rs` | `norm`/`score`（name + path*0.3 + 近因 0.1）；⚠️ `score_and_sort` 不存在，逻辑内联 `search.rs` 约 :929-933。 | `score_normalizes_and_ranks_name_over_path` / `score_recency_bonus_for_recent`。 | T-09, T-10 |
| **T-13** | 进程内路径索引 | `crates/dd-ext/src/bin/search.rs` | `register_path`/`lookup_path`（线程安全）；`id` 用 `files.open.<u64>`；带容量上限与淘汰。 | `path_index_roundtrip` / `path_index_evicts_beyond_capacity`。 | T-04 |

表：P4 · 组装 `get_items` / `invoke` / 映射。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-14** | `get_file_items` | `crates/dd-ext/src/bin/search.rs` | 空 query→hint；`!everything_available()`→guide；否则 search→评分→`to_command_item`；错误→error。⚠️ 评分调用内联逻辑而非 `score_and_sort`。 | `get_file_items_empty_query_returns_hint` / `everything_unavailable_returns_guide`。 | T-06, T-09, T-10, T-11, T-12, T-13 |
| **T-15** | `handle_invoke` | `crates/dd-ext/src/bin/search.rs` | `files.open.<u64>` → `lookup_path` → `path_to_file_url` → `Effect::HostRequest{host/open_url}` + `Dismiss`；其余→Toast。 | `handle_invoke_opens_file_via_host_request` / `_unknown_command_toast`。 | T-13 |
| **T-16** | `to_command_item` + 静态项 | `crates/dd-ext/src/bin/search.rs` | `to_command_item(entry)`；`hint_item()`/`guide_item()`/`error_item()`。 | `to_command_item_maps_fields` / `hint_guide_error_items_shape`。 | T-09, T-10, T-11 |

表：P5 · 编译 + 全量测试。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-17** | 编译 + 全量门禁 | 仓库根 | `cargo fmt --all --check` → `cargo clippy --workspace --all-targets` → `cargo test --workspace` → Windows gnu build。 | fmt 0、clippy 零 warning、`cargo test` 0 failed；build exit 0。 | T-14, T-15, T-16 |

表：P6 · 宿主联调。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-18** | 宿主 `f ` 前缀自动进页 | `crates/dd-gui/src/app/mod.rs`、`page.rs` | `FILE_SEARCH_PREFIX="f "` + `file_search_drill_target()` + `maybe_drill_file_search()` / `file_search_present()`；状态 `file_drill`/`file_drill_armed`。 | ~~§6.1 便捷项；以该验收为回归基线。~~ ❌ **已移除（2026-09-19）**：常量 / 纯函数 / 方法 / 状态**全部删除**，`f ` 回归普通搜索词；直达入口由 `Ctrl+F` 承担（§10.1）。 | T-04, T-01 |
| **T-19** | `poll_page` 回填查询 | `crates/dd-gui/src/app/page.rs`、`mod.rs` | `file_drill_armed` 命中则写回查询并消耗；Esc else 分支清 `file_drill_armed`。 | ~~§6.3 边角。~~ ❌ **已随 T-18 移除**：落地回填分支已删；现由 `open_page` 统一回填 + `poll_page` 的 v3.3 query 保留逻辑承担。 | T-18 |
| **T-20** | `host/open_url` 开 `file://` | `crates/dd-gui/src/app/host_actions.rs` | ✅ 已落地：经 `platform::open_path` 的 `ShellExecuteW(verb="open")`（无 `cmd /c start` 兜底；`webbrowser::open` 仅用于 http(s)）。 | §6.3「`file://` 打开实测」。 | T-15 |
| **T-27** | 防重与 Esc 语义 | `crates/dd-gui/src/app/mod.rs`、`page.rs` | 连续多帧仅进页一次；Esc 后不立即重进；清空复位可再进。 | 单测 + 真机勾选。 | T-18, T-19 |
| **T-28** | 性能与健壮回归 | `crates/dd-ext/src/bin/search.rs`、宿主 | 速度 <200ms、TTL 内不重复探测；健壮不挂起；回归 5 扩展仍 `-32005`。 | `cargo test --workspace` 0 failed。 | T-17, T-19, T-06 |

表：P7 · 打包 / 文档 / 发布。

| ID | 任务 | 目标文件 | 具体动作 | 验收 | 依赖 |
| --- | --- | --- | --- | --- | --- |
| **T-21** | `package.sh` 归集 | `tools/package.sh`、`dist/` | 归集 `dd-ext-search.exe` + 清单进 `dist/extensions.d/`。 | `dist/extensions.d/` 含两者。 | T-17, T-05 |
| **T-22** | 用户文档 | `docs/search.md` | Everything 安装 + es.exe + 语法速查 + 配置项 + 仅 Windows。 | 用户可照做搜到结果。 | T-17 |
| **T-23** | CHANGELOG | `CHANGELOG.md` | 追加 v0.1 条目。 | 含条目。 | T-17 |
| **T-24** | 发布构建 + 走查 | `dist/`、仓库 | `package.sh` + 真机走查（`Ctrl+F` 进页 / 打开 / Esc / 升级）。 | §5.6.5 真机清单全过。 | T-21, T-20, T-22, T-23, T-27, T-28 |
| **T-25** | GitHub Release | GitHub | tag + Release v0.1.0（Windows 绿色包）。 | 资产含 dist 产物。 | T-24 |

#### 5.5.3 执行纪律

1. 同层并行、跨层串行；P0→P1→…→P7 严格递进。
2. 三层门禁：单测 + `cargo fmt --all --check` + `cargo clippy --workspace --all-targets`（零 warning）+ `cargo test --workspace`（0 failed）。
3. 零协议改动：T-01 仅补 `get_items`，不向 `docs/protocol.md` 追加。
4. 最小依赖：仅 `fuzzy-matcher`/`chrono`（见 §2.2），不引入 `reqwest`/`urlencoding`/`tokio`/`async-trait`。
5. 回归基线：§6.3 已 `[x]` 的 P6 任务以现有实现为基线核对。
6. 边界不越界：§6.4 遗留项不在本分解范围。

### 5.6 验证标准与测试规则（历史判定基准）

> 🟨 历史计划期判定基准。量化值以本节为准，超时统一 1200ms（取代原 800ms/3s）。

#### 5.6.1 测试分层（L1–L4）

表：测试分层。

| 层 | 类型 | 覆盖范围 | 依赖 Everything | 运行方式 |
| --- | --- | --- | --- | --- |
| **L1** | 纯函数单测 | `path_to_file_url` / `filetime_to_unix`+`combine_filetime` / `guess_is_dir` / `norm` / `score` / `register_path`+`lookup_path` / `parse_response` / `to_command_item` / `handle_invoke` | ❌ 否 | `cargo test --workspace` |
| **L2** | 契约测试（NDJSON） | stdin/stdout 驱动校验 `initialize`/`top_level_commands`/`fallback_commands`/`get_items`/`invoke` | ❌ 否（可注入） | `echo '<json>' \| cargo run -p dd-ext --bin dd-ext-search` |
| **L3** | 集成测试（真实 Everything） | 端到端：探测→搜索→评分→映射 | ✅ 是 | `#[ignore]` + `--ignored` |
| **L4** | 真机验收 | GUI：`Ctrl+F` 进页、↑↓/Enter/Esc、打开、长跑、防重 | ✅ 是 | 真机走查 |

**硬规则**：L1/L2 必须在无 Everything、无 GUI 的干净 CI 全绿；L3/L4 可跳过，但被跳过用例须在 §5.6.5 清单人工执行勾选。

#### 5.6.2 测试规则（硬性）

1. **可离线性**：L1 禁止真实传输连接 / Everything 进程 / 真实文件系统结果；用注入 fixture 字符串模拟。
2. **解析与传输解耦**：`search()` 的传输层与 `parse_response(&str)` 解耦；fixture 取自本机真实响应。
3. **命名规范**：`<被测函数>_<场景>_<预期>`；§5.3.10 已列名字保持不变。
4. **L3 标记**：依赖真实 Everything 的测试 `#[ignore]`。
5. **禁 panic**：日期解析（`filetime_to_unix` / `combine_filetime`）异常输入返回 0，覆盖空串/缺字段/FILETIME/超长。
6. **确定性**：评分单测用固定 `modified` 时间戳。
7. **不改协议**：L2 断言 v1.0 已定义字段。
8. **依赖红线**：出现 `reqwest`/`tokio`/`async-trait`/`urlencoding` 即违规。

#### 5.6.3 门禁命令

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets
export APPDATA='C:\Users\y7398\AppData\Roaming'
cargo test --workspace
export PATH="/c/Users/y7398/.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained:$PATH"
cargo +stable-x86_64-pc-windows-gnu build -p dd-ext --bin dd-ext-search
cargo test --workspace -- --ignored   # 可选 L3
```

> ⚠️ incremental 缓存 ICE：若 `rustc_metadata rmeta encoder panic`（`os error 5 ... metadata.rmeta`），属 incremental 缓存目录权限损坏而非代码问题，统一加 **`CARGO_INCREMENTAL=0`** 重跑即可，不要改代码。

#### 5.6.4 量化验收基准（数值红线）

表：量化验收基准（超时统一 1200ms）。

| 指标 | 基准值 | 来源 |
| --- | --- | --- |
| 可用性探测超时 | **1200ms**（`ES_TIMEOUT`） | `search.rs` 约 :53 |
| 可用性 TTL 缓存 | **3s** | §5.3.5 |
| 搜索读超时 | **1200ms**（≤ 宿主 2000ms，不再被截断矛盾） | §2.3 |
| 宿主 `get_items` 超时 | **2000ms**（固定，不改） | 协议 §10 |
| 结果条数上限 | **30 条** | §5.3.10 |
| 评分区间 | **0.0~1.0**（`norm = skim/1000.0`，`clamp`） | §5.3.7 |
| 路径权重 | `path_score × 0.3` | §5.3.7 |
| 近因加分 | `modified > now − 7d` → **+0.1** | §5.3.7 |
| 本地搜索响应 | **<100ms** | §5.3.10 |
| 端到端（输入→填充） | 主观 **<200ms**（本地回环） | §6.3 |
| 长跑 | 连续 **100 次**请求无泄漏 | §5.3.10 |

> ⚠️ 原 §7.2 / §8.4.4 的「探测 800ms / 搜索 3s」已统一为 1200ms；原「搜索 3s 被宿主 2000ms 截断」矛盾因 1200ms ≤ 2000ms 而消解。

#### 5.6.5 真机验收清单（L4，T-24 前逐项勾选）

表：真机验收清单（L4）。

| # | 场景 | 操作 | 判定标准 |
| --- | --- | --- | --- |
| 1 | 基础搜索 | `f readme` | 响应 <100ms |
| 2 | 中文搜索 | `f 文档` | UTF-8 正常 |
| 3 | 特殊字符 | `f dd-run`、`f v0.1` | 查询原样直透，结果准确 |
| 4 | 语法透传 | `f ext:rs dm:today` | Everything 语法生效 |
| 5 | Everything 未启动 | 退出 Everything 后进页 | 返回引导项；不挂起、不 panic |
| 6 | es.exe 路径 | 非默认 + `DDRUN_ES_PATH` | 正常搜索 |
| 7 | 空结果 | 不存在关键词 | 空数组 |
| 8 | limit 截断 | `f e` | 仅 30 条，排序稳定 |
| 9 | `file://` 打开 | 回车打开 | 系统程序打开（或 `cmd /c start`） |
| 10 | 长跑 | 连续 100 次 | 无泄漏 |
| 11 | 防重 | 停留多帧 → Esc → 清空 → 重输 | 仅进页一次；Esc 后不立即重进 |
| 12 | 回归 | 5 个既有扩展 | `pages: None` 仍 `-32005` |

---

## 6. 便捷 + 速度优化（已落地）

> 用户诉求（2026-09-07）：文件搜索高频，要「更便捷、更快速」。决策：直达前缀 + 自动进页（§6.1）+ 扩展侧速度打磨（§6.2）。§6.2 为已落地能力；§6.1 的直达前缀**已于 2026-09-19 移除**（下方保留移除记录）。

### 6.1 便捷：`f ` 前缀自动进页（❌ 已于 2026-09-19 移除）

- **原行为**：根查询以 `f `（`FILE_SEARCH_PREFIX`）开头且 `com.ddrun.filesearch` 已加载未禁用 → 每帧 `ui()` 经 `maybe_drill_file_search()` 自动 `open_page` 到 `files.results` 并回填剩余查询（含防重与 `file_drill` / `file_drill_armed` 落地回填，见 §5.5.2 T-18/T-19）。
- **移除原因**：该前缀会**劫持根视图字面查询**（想搜字面 `f report` 也会被强制进页），而 v3.6 的 `Ctrl+F` 已提供更明确的一键直达 → 前缀的便捷收益被覆盖，代价不再划算。
- **移除范围（全删，无死代码残留）**：`FILE_SEARCH_PREFIX` 常量、纯函数 `file_search_drill_target()`、`PaletteApp::maybe_drill_file_search()` 及其在 `ui()` 的每帧调用、状态 `file_drill` / `file_drill_armed`、`page.rs` 的落地回填分支与「离开来源页清标记」；`Ctrl+F` 的查询带入**不再剥离前缀**。**`f ` 自此是普通搜索词**（`f report` = 搜同时含 `f` 与 `report` 的项）。
- **未改动（零行为变化）**：`open_page` 统一回填 + `poll_page` 的 v3.3 query 保留逻辑（`Ctrl+F` 带词进页仍生效）、顶层入口项、兜底模板、扩展侧与协议（完全不涉及）。路径现状见 §10.1（三条）。

### 6.2 速度：扩展侧打磨（零宿主改动）

表：扩展侧速度打磨点。

| 打磨点 | 做法 | 预期 |
| --- | --- | --- |
| availability 探测缓存 | `AVAIL` TTL 缓存（默认 3s），窗口内跳过重复探测 | 连续按键不每次探测 |
| 超时统一 | `ES_TIMEOUT = 1200ms`（探活与搜索共用，≤ 宿主 2000ms） | 异常快速失败，不挂起 |
| 结果数自适应 | 默认前 30 条，skim 评分排序 | 海量结果只取前 N |
| 查询直透 | Everything 全部语法原样透传 | 扩展侧零解析 |
| 依赖最小 | es.exe 进程 / everything-ipc 纯 Rust；评分 `fuzzy-matcher`；时间 `chrono` | 仅新增 fuzzy-matcher/chrono（见 §2.2） |

### 6.3 验收（acceptance）

- [x] ~~**便捷**：根视图 `f report` → 无需第二次 Enter 即进结果页并展示 Everything 前 30 条；搜索框保留 `report`。~~（历史验收记录；该入口已于 2026-09-19 移除，现由 `Ctrl+F` 承担）
- [x] **防重**：连续多帧不重复进页；Esc 后不立即重进；清空复位可再进。（销勾 2026-10-03：L4 真机验收含防重腿已过，见 §5.6.1 L4 行；T-27 单测锚定）
- [x] **速度**：在线时输入到填充主观 <200ms；`everything_available()` TTL 内不重复探测。（TTL 探测已由单测覆盖；**「输入到首屏 ≤200ms」真机采样收口（2026-10-07，用户真机 11 条原始样本 / 带词进页子集 7 条：min 36 / p50 48 / p95 102 / max 102 ms → PASS**；rtt max 93、渲染 max 8 ms。4 条 `query=0` 清空回 hint 样本 wait 238–440 ms 属设计内去抖、无首屏语义，**埋点已修正为只结算带词落地样本**；判读 `node tools/gui_e2e_parse.mjs`）
- [x] **健壮**：退出 Everything / es.exe 不可用 → 返回引导项，不挂起、不 panic。（销勾 2026-10-03：p2 报告 §4.2 形态① 实测 20/20 引导项、max 760 ms ≤2000 ms、零挂起）
- [x] **回归**：5 扩展 `pages: None` 仍 `-32005`；`cargo test -p dd-ext` 全过。2026-09-08 实证 `cargo test --workspace` **274 passed / 0 failed**。
- [x] **单测新增**：`search.rs` 覆盖日期多格式 / `score` 归一化与近因 / 路径索引 round-trip / `get_file_items` 空查询→hint、不可用→guide；`dd-ext-search` 单测由 9 → **21**。`path_to_file_url` 单测（约 :1403-1439）取代原 `pct_encode`。

### 6.4 已知边界（已解决项记录）

- **初始进页搜索框回填（✅ 已解决，机制后随 §6.1 移除而收敛）**：原 `maybe_drill_file_search` 进页后标记 `file_drill_armed`、`poll_page` 落地时写回查询；现由 `open_page` 统一回填 + `poll_page` 的 v3.3 保留逻辑承担（`page.rs` + `mod.rs`），行为不变。
- **结果页随二次输入实时重拉（✅ 已解决）**：宿主嵌套页 query 变化 → 200ms 去抖（`PAGE_QUERY_DEBOUNCE`，定义于 `refresh.rs` :13）重发 `get_items`；进嵌套页自动聚焦搜索框；不再本地二次模糊过滤。
- **`f ` 前缀劫持根视图字面查询（✅ 已消除）**：2026-09-19 移除前缀直达后，字面 `f report` 恢复为普通搜索（见 §6.1）。
- **搜索超时（✅ 已解决）**：`ES_TIMEOUT = 1200ms` ≤ 宿主 2000ms，不再有「扩展 3s 兜底到不了」矛盾。
- **引导项/占位项点击文案（✅ 已解决）**：`handle_invoke` 对 `files.hint`/`files.guide`/`files.error` 给专属 Toast；`files.guide` subtitle 对齐 es.exe 通道。

---

## 7. v3.3 变更方案：IPC 直连与高频操作（落地详情）

> **实施状态（2026-09-09/10 更新）**：**P0 ✅**、**P1 ✅**、**P2 ✅ 代码已实施**（everything-ipc 主通道 + es.exe 回落；L2 冒烟验证 IPC 主通道真机生效）；**P2 真机验收 A-33-05…A-33-10 首轮已完成（2026-09-15，见 §4）**。`Sender::ContextMenu` / `InvokeContext.selected_item_id` 为协议 v1.0 既有定义，零协议改动兑现。

### 7.0 已核实事实与硬约束

**已核实（此前标注待核实的项，现结案）**：

表：P2 已核实事实。

| 项 | 结论 | 证据 |
| --- | --- | --- |
| `RequestFlags::Attributes` | **存在**（共 16 常量，含 `Attributes`/`DateModified`/`DateCreated`/`Size`/`Path`/`FileName`） | docs.rs |
| 目录判定 | `QueryItem::get_u32(RequestFlags::Attributes) & 0x10` 精确判定，IPC 不再依赖 `guess_is_dir`（回落保留） | `QueryValue::U32` |
| `DateModified` 单位 | **FILETIME**（`QueryValue::Time(FILETIME)`）→ 复用 `filetime_to_unix` | docs.rs |
| `EverythingClient` 线程安全 | **Send + Sync**；`EverythingClient::shared() -> Result<Arc<Self>, IpcError>` | docs.rs |
| 超时能力 | crate **提供** `.timeout(Duration)`（默认 3000ms） | builder |
| crate 现状 | `everything-ipc 0.1.4`（2026-07，MIT，Rust 2024），支持 1.4/1.5 | crates.io |

**硬约束（违反即 P2 阻断）**：

1. **超时预算倒挂**：宿主 `TIMEOUT_GET_ITEMS = 2000ms`（`dd-host/src/process.rs`）> crate 默认 3000ms → 必须显式设 **1000–1200ms**（与 `ES_TIMEOUT=1200ms` 同口径），单请求总耗时 ≤2000ms。
2. **client 必须可失效重建**：宿主 warm 进程池（LRU 8）使 `dd-ext-search` 长驻，Everything 重启后静态持有的 client 会永久失效 → 用 `shared()` 的 `Arc` 语义（全部引用释放后自动重建）+ 探活重建阈值，禁止自建全局 `LazyLock`。
3. **依赖形态**：crate 依赖写在 `[target.'cfg(windows)'.dependencies]`，为读取 FILETIME 复用既有 **`windows-sys 0.61`**；**不引入 `windows 0.62`**（原文档此条为误写，已更正，见 §2.2）。`dd-ext-search` 不在 `EMBED_EXES`，依赖膨胀只影响 sidecar 体积。
4. **默认 feature 须关闭**：`default-features = false`，否则可能拉入 `tokio`/`folder`/`pe`，与「禁止异步运行时」冲突。

### 7.1 评审结论与范围

表：评审结论。

| 结论 | 评审结果 |
| --- | --- |
| 项目需要 | **需要**：每查询启动 `es.exe` 有启动开销，且结果仅默认打开，存在操作缺口。 |
| 技术可实施性 | **有条件可实施**：P0/P1 在现有扩展模型内完成；P2 依赖第三方 crate API / Everything 版本 / Windows 真机验证。 |
| 协议兼容性 | 目标协议 v1.0 零改动；`more_commands`/`CommandResult`/`Effect`/`host/set_clipboard` 用既有定义。 |
| 发布风险 | P2 失败须保留 `es.exe` 回落；P1 失败不得发布声明了却不可执行的命令。 |

纠正项：环境变量统一 `DDRUN_ES_PATH` 和 `DDRUN_EVERYTHING_DIR`；当前用户文档的 `es.exe` 依赖仍有效，直到 P2 通过并发布。

### 7.2 分阶段实施步骤

#### P0：文案和契约基线

1. 在 `search.rs`/`search.md`/manifest/本方案统一状态、环境变量名和错误提示。
2. 以 `cargo metadata`/锁文件/crate 源码确认 `everything-ipc` 版本、许可证、MSRV、Windows-only、同步/线程安全约束；确认失败则停 P2。
3. 先核对宿主已渲染 `CommandItem.more_commands`、生成上下文菜单并发送 `sender=context_menu` 的 `invoke`。
4. 建立回滚点：P0/P1/P2 各自独立提交，P2 只新增 IPC 适配层，不得删除 `run_es`。

#### P1：`more_commands` 与用户动作

1. 每文件结果注册同一 `PATH_INDEX` pid，生成三动作：默认打开 / 显示所在目录 / 复制路径。
2. `spec().capabilities` 与 `examples/extensions.d/com.ddrun.filesearch.json` **同时**加 `host/set_clipboard`；加启动时一致性测试。
3. `handle_invoke` 校验命令前缀、pid 数字格式、pid 是否在索引中、`context`（若存在）选中项；失效项返回 Toast。
4. Windows 显示动作用 `CommandExt::raw_arg` 构造 `explorer.exe /select,"path"`；测试覆盖空格/Unicode/目录/不存在路径（不含双引号）。
5. 复制动作返回 `ShowToast` 并经 `host/set_clipboard` 发路径。

#### P2：`everything-ipc` 主通道与 `es.exe` 回落

1. 仅 P0 第 2 步通过后锁定依赖；写在 `[target.'cfg(windows)'.dependencies]`，禁止异步运行时。形态（§7.0 硬约束 3/4）：

```toml
everything-ipc = { version = "=0.1.4", default-features = false }  # 精确版本：0.1.x API 不稳定
# 读取 FILETIME 复用既有 windows-sys 0.61，不引入 windows 0.62
```

   - `default-features = false` 后逐项核对，确认未拉入 `tokio`/`folder`/`pe`；
   - crate 传递依赖 `tracing`：无 subscriber 零开销，须实测不向 stdout 输出；
   - `dd-ext-search` 为 sidecar（不在 `EMBED_EXES`），依赖膨胀只影响 sidecar 体积，记录 release 前后 `dist/extensions.d/dd-ext-search.exe` 大小差。
2. **client 生命周期**：用 `EverythingClient::shared() -> Result<Arc<Self>, IpcError>` 全局 `Arc`，全部引用释放后下次自动重建；禁止自建全局 `LazyLock`。每次查询前 `is_ipc_available()`/`is_db_loaded()` 探活（`is_db_loaded=false` 返回引导项）；失败/超时/版本不兼容/UIPI 受限均须可观测并回落 `run_es`；**重建阈值**：连续 N 次失败超 TTL 即释放 `Arc` 触发重建（验收 A-33-10）。
3. **超时与阻塞**：crate 提供 `.timeout(Duration)`，默认 3000ms > 宿主 2000ms → **必须显式设 1000–1200ms**，探活+查询+回落总耗时 ≤2000ms；超时/异常路径验证线程/句柄/窗口资源不持续增长；连续 1000 次查询确认线程/句柄数不增长。
4. 保留 `es.exe` 的 GBK/代码页解码，仅 IPC 的 UTF-16 走明确 UTF-16 解码；不静默猜测编码。
5. **字段接入**：
   - 目录：`get_u32(RequestFlags::Attributes) & 0x10` 精确判定；IPC 弃用 `guess_is_dir`（`es.exe` 回落保留）。
   - 修改时间：`get_time(RequestFlags::DateModified)` 返回 FILETIME → 组合 `dwHighDateTime/dwLowDateTime` 复用 `filetime_to_unix` → Unix 秒 → 近因加分；记录 100ns→秒截断精度边界。
6. **支持矩阵（UIPI / 实例）**：`wm` 通道受 UIPI 限制（Everything 提升/服务/完整性级别不同 → 消息静默拒绝）。L3 须覆盖「完整性级别 / 服务实例 / 1.5 实例名（`with_instance`）」；1.5 可评估 `pipe` 通道。1.5a 默认实例名 `1.5a`，禁用 `alpha_instance` 后置空；1.4 传 `None`。⚠️ **实现现状（2026-09-13）**：`search.rs` 探活/查询仅用默认实例（`IpcWindow::new()` / `EverythingClient::shared()`），**无任何实例名处理**——本条为 L3 待验证设想，非已实现能力。
   P3 自动拉起 Everything 不在本次范围。

> **边界注记（P1.5 与 P2 区分）**：`file://` 打开走 `ShellExecuteW(verb="open")` 属 **P1.5 已落地的宿主侧修复**，与 P2 检索通道互不依赖；P2 只改「如何拿结果」，不改「结果如何打开」。

### 7.3 严格测试流程

#### L0：静态与依赖审查

1. `cargo metadata --locked`：依赖可解析、锁文件变化仅含批准 crate。
2. `cargo tree -i everything-ipc` / `-e features`：许可证 MIT、MSRV（Rust 2024 → rustc ≥ 1.85）、默认 feature 不含 `tokio`/`folder`/`pe`、release 包体差异。
3. 协议 v1.0 / manifest / `more_commands` / `Effect` / capability 前置字段级审查。
4. **超时与生命周期静态审查**：不存在未带 `.timeout(...)` 的 `query_wait(...).call()`；不存在自建全局持有 `EverythingClient`；存在探活与重建触发点；`tracing` 无向 stdout 写日志路径。

#### L1：离线单测（全绿）

覆盖命令 id/pid 构造与解析、三分支 invoke、失效 pid、路径含空格/Unicode、目录/文件、`raw_arg` 参数、复制 Toast 与 Effect、`PATH_INDEX` 容量、IPC UTF-16 解码、es.exe 回落、超时/错误映射、`RequestFlags`/日期单位适配、`spec` 与 manifest capability 集合相等。不得启动 Everything/`explorer.exe`/真实剪贴板。

#### L2：协议、宿主调用链与进程契约

NDJSON 驱动 `dd-ext-search`，断言 `initialize`/`get_items`/`invoke` 与协议 v1.0 一致；真实打开每个 `more_commands`，验证上下文菜单到 `sender=context_menu` 调用链；`files.open.<pid>` 行为保持兼容。

#### L3：Windows 集成与回落

Win10/11 × Everything 1.4/1.5 分别执行：运行/退出、IPC 可用/不可用、es.exe 存在/缺失、中文/长路径、冷/热查询、连续 1000 次查询；记录通道/耗时/结果数/错误/进程句柄数。

#### L4：发布回归

`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、Windows release 构建、`tools/package.sh`；检查 sidecar manifest/可执行/DLL/能力声明随包存在。P2 失败验证回滚到 P1/现状仍可搜索。

### 7.4 可量化验收标准

表：A-33 验收标准。

| 编号 | 标准 | 通过证据 |
| --- | --- | --- |
| A-33-01 | 实现/用户文档/manifest 能力声明 100% 一致；当前路径无 HTTP 配置残留（历史设计记录可保留并标注） | `rg` 审查 + manifest/`spec` 测试 |
| A-33-02 | 每结果最多 3 动作；30 条均可生成合法 pid；`PATH_INDEX` 始终 `<=1024` | 离线测试 + 1000 次压力 |
| A-33-03 | open/reveal/copy 三动作成功率 100%（各 100 次，含空格/Unicode）；失败均有 Toast 无错误副作用 | L1/L2/L3 日志；⚠️ `%`/`#` 实际打开随 §4 一并验证 |
| A-33-04 | manifest 与 `spec` 能力集合相等；宿主拒绝未声明能力返回可观测错误 | 契约测试 + 宿主集成 |
| A-33-05 | IPC 查询 p50 <30ms、p95 <50ms（**2026-09-16 修订**；原 <10ms/<30ms 低于 Everything 引擎地板。p99/max 为**观察项**、不作门禁）；相对 `run_es` 基线 p95 降 ≥50%（端到端另设「输入到首屏 ≤200ms」） | ✅ **通过**：门禁内 1000 次 p50 **24.156**／p95 **28.300 ms**（09-17，通道 `ipc` 1000/1000）；**基线 p95 324.213ms → 降幅 91.27% ≥50%**——[报告](./search-file-p2-acceptance-2026-09-15.md) §4.1 / §4.1.1；**端到端「输入到首屏」已收口（v3.13，2026-10-07：带词进页子集 p95 102 ms ≤ 200 PASS，见 §10.7）** |
| A-33-06 | IPC 不可用 100% 回落 es.exe；均不可用 100% 返回引导项；单请求 ≤2000ms | ✅ **通过**：引导项分支 20/20（max 760ms ≤2000ms）；**回落分支 3/3 返回真实结果**（通道 `ipc->es`）——[报告](./search-file-p2-acceptance-2026-09-15.md) §4.2 / §4.2.1 |
| A-33-07 | 连续 1000 次无崩溃/线程句柄增长/PATH_INDEX 超限；RSS 增长 <10% | ✅ **通过**：1000 次无崩溃；RSS 稳态 +5.86%、序列非单调；线程恒 5、句柄恒 159——[报告](./search-file-p2-acceptance-2026-09-15.md) §4.3 |
| A-33-08 | Win11 × Everything 1.4 默认实例 × 非提升 单点有结果；其余环境按「回落承接、不作承诺」 | ⛔ **已结项（2026-12-13）**：本机单点实测通过、回落可观测；1.5／命名实例／Win10／提升格移出覆盖承诺——[报告](./search-file-p2-acceptance-2026-09-15.md) §4.4（P2-6 已于 2026-11-27 闭环） |
| A-33-09 | fmt/clippy/workspace 测试/release 打包均 exit 0；协议测试无新增字段 | CI 日志 |
| A-33-10 | IPC 恢复：Everything 退出→重启后 N 次查询内回 IPC；长驻不永久停留 es.exe 回落态 | ✅ **通过**：三轮注入均恢复（18.06s／10.55s／**15.16s**），09-17 起判据为**通道回到 `ipc`**——[报告](./search-file-p2-acceptance-2026-09-15.md) §4.5 |

### 7.5 不通过处理

- 依赖 API / 协议字段 / Everything 版本 / 性能指标任一未验证：P2 标记 blocked，不合并。
- **未显式设 `.timeout()`（落 3000ms 默认）、默认 feature 含 `tokio`、或采用不可重建全局 client：P2 blocked**（§7.0 硬约束 1/2/4）。
- P1 任一动作失败：撤销对应 `more_commands` 与 capability 声明，保留打开与搜索。

### 7.6 既有缺陷修复：`file://` URL 解析（属 P1 已落地代码）

> **状态：三项已于 2026-09-10 全部修复**（同步 `CHANGELOG.md`「文件搜索 v3.3 P2：file:// URL 解析三缺陷」）。

表：三缺陷与修法。

| # | 缺陷 | 位置 | 后果 | 修法 |
| --- | --- | --- | --- | --- |
| 1 ✅ | `file://` 路径未 percent-encode，宿主对 `%XX` 无条件解码 | 扩展 `search.rs` + 宿主 `platform.rs` | `report%20final.txt` 被解成 `report final.txt` → 打开失败 | 采用宿主侧「存在性优先 + decode 兜底」（见 §7.6.1） |
| 2 ✅ | `#`/`?` 未做 fragment/query 截断 | 同上 | 含 `#` `?` 路径被截断 | 随第 1 项处理（`strip_query_fragment`） |
| 3 ✅ | UNC 路径不支持 | 旧 `file_url_to_path` 对非空 host 返回 `None` | `\\server\share\x` 走不到 ShellExecute | 扩展识别 UNC + 宿主解析 authority 映射 UNC |

#### 7.6.1 修复实施记录

**取舍**：不动扩展侧做 percent-encode——宿主侧「存在性优先 + decode 兜底」已覆盖三种来源（① 文件名真含 `%` → 原样候选命中；② 标准编码 URL → 回退 decode；③ 标准 `file://` 第三方）。改扩展侧会让 sidecar 与宿主隐性耦合。故 `search.rs` 侧**只补 UNC 识别**，不做 encode；实际函数为 `path_to_file_url`（不做 percent-encode，见 §2.3）。

**宿主侧（`crates/dd-gui/src/platform.rs`，`resolve_file_url_to_path` 约 :529）**：

表：宿主侧 `file://` 解析函数。

| 函数 | 职责 |
| --- | --- |
| `split_file_url` | 拆 authority：`file:///<path>` → `(None, path)`；`file://<host>/<path>` → `(Some(host), path)` |
| `to_windows_path` | `/`→`\`；有 host 拼 UNC `\\host\share\…` |
| `strip_query_fragment` | 去 `?query`/`#fragment` |
| `file_url_candidates` | 纯函数，产出排序候选：原样 → 去 query/fragment → 两者 percent-decode |
| `resolve_file_url_to_path` | 按候选取第一个存在者；全不存在回退首选。**UNC 不做 `exists()`**（离线 SMB 会阻塞） |

旧的 `file_url_to_path`（无条件 decode）已删除，调用点改用 `resolve_file_url_to_path`。

**扩展侧（`search.rs`，`path_to_file_url` 约 :99）**：UNC → `file://server/share/x`；常规 → `file:///<path>`（`\`→`/`）。

**验证**：`fmt`/`clippy -- -D warnings`/workspace 测试全绿；宿主 8 条单测（真实文件系统夹具：`report%20final.txt` 与 `report final.txt` 同目录，断言前者优先）+ 扩展 4 条（`path_to_file_url` 本地/CJK/`%`/`#`/UNC）。✅ A-33-03 的 `%`/`#` 实际打开已于 2026-10-07 用户批量走查收口（验收报告 §5 #5）。

### 7.7 对标核实：lin-ycv/EverythingCommandPalette（ECP）

> **结论**：参考面仅两点——① 命令丰富度；② 传输通道（不经 HTTP，直接用 Everything SDK/IPC，与 P2 一致）。

**ECP 传输机制**：不依赖 `es.exe`，通过 **Everything SDK（`Everything64.dll`）C# P/Invoke** 与运行中的 Everything 通信；底层仍走 IPC（WM_COPYDATA / 1.5 命名管道）；要求非 lite 版 Everything。

**与 dd-run P2 等价关系**：两者皆「不 spawn es.exe、直接 IPC 通信」，仅封装不同——ECP 用原生 DLL + P/Invoke（MSIX 随包 `Everything64.dll`），dd-run P2 用纯 Rust `everything-ipc` crate（基于 `windows-sys 0.61` 的 WM_COPYDATA / `pipe` 通道，**无需随包 DLL**），对 M5 单文件分发更友好。但两者走同一套 Everything IPC 协议，故 §7.0 的 UIPI/完整性级别/服务实例/1.5 实例名边界**同样适用**。

**ECP 命令集（12 项）与 dd-run 对照**：

表：ECP 命令与 dd-run 现状对照。

| # | ECP 命令 | dd-run 现状 | 说明 |
| --- | --- | --- | --- |
| 1 | Open file | ✅ `files.open.{pid}` | 经 `host/open_url` + ShellExecuteW |
| 2 | Browse（页内进目录） | ❌ | 可 `get_items`+路径前缀 |
| 3 | Open with | ❌ | 需 `ShellExecuteW(verb="openas")` |
| 4 | Send to specified | ❌ | 需设置项 |
| 5 | Run as admin | ❌（文件类） | 宿主 `run_as_admin` 仅对应用渲染 |
| 6 | Run as user | ❌ | 低优先 |
| 7 | Open folder | ✅ `files.reveal.{pid}` | `explorer /select` + `raw_arg` |
| 8 | Copy（文件本身） | ❌ | ECP 因 CmdPal 限制不可用；dd-run 无此限 |
| 9 | Copy path | ✅ `files.copy.{pid}` | `host/set_clipboard` |
| 10 | Open in console | ❌ | 可复用 `shell` 思路 |
| 11 | Delete（永久删除） | ❌ | 需 `CommandResult::Confirm` |
| 12 | Open properties | ❌ | 需 `ShellExecuteW(verb="properties")` |

**覆盖度口径修正**：原 `search-file-update.md` 写「覆盖度 30%→70%」——按命令条目数实为 **3/12 = 25%**（打开/显示目录/复制路径）；原文 70% 为加权口径，**两口径须同时写明**。

**可低成本借鉴（候选 v0.2，不在 P2）**：Show more / 在 Everything 中查看、Run as admin 对文件类开放、Open in console / Open properties、实例名设置。

**dd-run 结构性优势**：自建宿主不受 CmdPal 两项限制（Copy 文件本身、除 Enter/Ctrl+Enter 外快捷键"已实现但不生效"）。

- P2 任一故障：关闭 IPC 优先，用 `es.exe` 回落。**Everything 运行中即可用**的用户口径已于 v3.8 解除 `es.exe` 前置；A-33-08 仍是跨环境覆盖红线，但不再作为该承诺的前置门。

---

## 8. 版本演进（v3.1 / v3.2 / v3.3 追注合并）

> 原文档开头的 v3.1/v3.2/v3.3 三套互相推翻的追注，合并为下表。正文已只保留「活的那一层」（§2 双通道）。

表：版本演进与关键结论。

| 版本 | 日期 | 关键结论 | 是否被取代 |
| --- | --- | --- | --- |
| v3.20 | 2026-12-09 | **搜索设置「Everything 搜索」开关落地**（`file-search-everything-switch-plan-2026-12-07.md` v1.2）：新增持久化 `Settings.file_search_use_everything`（默认开，旧配置缺字段零迁移），宿主经 `entry.env` 注入 `DDRUN_DISABLE_EVERYTHING=0/1`（冷启动聚合 + `pool.exts` 快照双路径，复热不丢），sidecar 在 `everything_available()` 单点闸门短路；引导项 / Toast / 兜底副标题 / 内联描述四处文案按开关分支；零协议 / 清单 / 依赖改动。细则见 §11 || v3.21 | 2026-12-13 | **A-33-08 承诺范围收窄**：维护者决定不测 Windows 10，矩阵改为 Win11 ×（Everything 1.4/1.5 × 完整性级别 × 1.5 命名实例）；§1 验收结论、§5 逐项表与 §7.4 矩阵行同步，Win10 标为「移出承诺范围、不否定可用」；顺带把头部版本对齐演进表 |

| v3.18 | 2026-12-04 | **本地索引回落落地**（`file-search-local-index-plan-2026-12-03.md` v0.4 / 实施 T12 文档回写）：`dd-ext-search` 内新增 `search_index` 私有模块（配置 / 扫描 / 缓存 / 候选筛选 / 状态机），Everything 双通道均不可用时接管文件搜索；默认三根 / 深度 4 / 3 万条 / 60 分钟，`DDRUN_INDEX_*` 覆盖、`DDRUN_DISABLE_LOCAL_INDEX=1` 关闭；截断追加 `files.index_truncated`；计时 `channel=local`；零协议 / 清单 / 宿主 / 依赖改动。细则见 §11 |
| v3.16 | 2026-11-25 | 当前口径修订：A-33-08 明确为 A-33 唯一红线；P2-6 特殊失败分支另计，避免“唯一红线”被误读为全局唯一未测项 |
| v3.15 | 2026-11-24 | 当前口径修订：A-33-03 已闭环；`es.exe` 前置在 v3.8 已解除，A-33-08 仅作跨环境覆盖红线 |
| v3.14 | 2026-11-22 | **N12 目录导航落地**（ALTRun 对照方案 §4.7 / 实施计划批次 C）：search_text = 存在的目录路径 → `read_dir` 直接子项（cap 30，目录子项带 `dir` 标签）；**目录行 `Enter` 由「打开」改「进入」**（打开保留于右键 reveal 与文件行 Enter）；`Ctrl+Backspace` 删末段路径（根边界清空）、`Right` 追加选中行名（仅路径浏览形态消费）；Tab / Backspace 单键语义不动；常规查询零变化 | 否（现行口径） |
| v3.1 | 2026-09-07 | 计划期：自创 `search`/`search_status` 方法 + 异步 Provider + 独立 Ctrl+F 面板；传输层设想 HTTP/TcpStream、`pct_encode` URL 编码 | ✅ 被 v3.3 推翻（协议已冻结不新增方法；运行时同步；传输非 HTTP） |
| v3.2 | 2026-09-08 | 落地 `es.exe` 单一通道（`run_es`），修正为免安装 sidecar；`f ` 前缀自动进页 | 部分被 v3.3 取代（传输层扩展为双通道，es.exe 降回落）；其中 `f ` 前缀直达**已于 v3.7 移除** |
| v3.3 | 2026-09-08~10 | 传输层切 `everything-ipc` 主通道 + `es.exe` 回落（双通道均落地）；P0/P1/P2 代码实施；`path_to_file_url` 取代 `pct_encode`；超时统一 1200ms | 部分被 v3.4 追注（验收结论与 A-33-05 阈值已修订） |
| v3.4 | 2026-09-16 | 首轮真机验收结论落地（A-33-07/A-33-10 ✅、A-33-06/A-33-08 ⚠️ 部分、A-33-05 见下）；**修订 A-33-05 性能阈值**：p50 <10→**<30 ms**、p95 <30→**<50 ms**（依据实测 Everything 引擎地板 11–25 ms，扩展自身 ≲1 ms）；新增分阶段计时日志用于定因 | 部分被 v3.5 取代（基线/回落分支已补齐） |
| v3.5 | 2026-09-17 | **第二轮真机验收（装 `es.exe` 后补齐）**：A-33-05 基线 p95 324.21ms → 降幅 **91.27%**、A-33-06 回落分支 **3/3 返回真实结果** → 两项由「⚠️ 部分」改判 **✅ 通过**；A-33-10 恢复判据改为**通道级**（`channel=ipc`）；红线收窄为 **A-33-08**；同批修掉 **`es.exe` 失败被静默当成空结果**的产品缺陷（`rc≠0` → 可读 `files.error` 项） | 部分被 v3.6 追加（进入方式 + 图标） |
| v3.6 | 2026-09-19 | **进入方式 +4**：新增面板内 `Ctrl+F` 一键直达（任意页；栈深恒 2；仅 Root 查询带入）；文件结果图标由 12 类 glyph 改 **Windows Shell 真实图标**（`Icon::Path` + `file-icons/` 落盘缓存，失败回落 glyph）；图标管线（HICON→PNG + 缓存）自 `apps` 上移为 `dd_ext::shell_icon` 共享；协议/清单零改动。**两处未达标如实记档**：按真实路径档首抽 703.8 ms、sidecar 体积 +104.5 KB | 部分被 v3.7 取代（`f ` 前缀直达移除） |
| v3.7 | 2026-09-19 | **移除 `f ` 前缀直达文件搜索**：`FILE_SEARCH_PREFIX` / `file_search_drill_target()` / `maybe_drill_file_search()` / `file_drill` + `file_drill_armed` 状态 / `page.rs` 落地回填分支全部删除，`Ctrl+F` 查询带入不再剥离前缀；**`f ` 回归普通搜索词**，进入方式收敛为**三条**（§6.1、§10.1）。测试 448 → **447**（删 1 个前缀专属用例） | ❌ 当前生效 |
| v3.8 | 2026-09-19 | **用户文档口径变更（零代码改动）**：**解除 `es.exe` 前置表述** —— `search.md` 由「仍建议安装 / 已发布版本仍依赖」改为「**Everything 在运行即可用，`es.exe` 为可选回落通道**」（§1 由「前置条件」改「准备事项」、故障排查 / 已知边界 / 升级说明 / FAQ 逐处改写）；README 双语文档表同步 | ❌ 当前生效（与 v3.7 并行：v3.7 = 代码，v3.8 = 用户文档口径） |
| v3.9 | 2026-09-19 | **E1：图标按真实路径档首抽 191–704 ms 修复**——按键分层（`path:` 键一律下沉后台，同步 `icon_ms` 0.32 ms）+ 后台 4 worker 补齐 + `items_changed` 自动刷新（协议/宿主零改动）；`search-file-ctrl-f-icons-plan.md` §6.2 增 A-IC-08/09/10 | 部分被 v3.10 追加（sidecar 体积） |
| v3.11 | 2026-09-19 | **端到端感知指标插桩**：宿主侧 E2E 首屏计时（`dd-gui::app::e2e`，input→paint = 去抖/进页等待 + `get_items` 往返 + 落地→`draw_panel` 完成），debug 日志 `E2E 首屏:`；判读工具 `tools/gui_e2e_parse.py`（p50/p95 + 200ms 门禁）；**真机采样待做**（§10.7） | ❌ 当前生效 |
| v3.10 | 2026-09-19 | **E2：sidecar 体积回到预算内**——零依赖 PNG 编码器 `dd_ext::png`（固定 Huffman deflate + LZ77 + 三档行滤波），`image[png]` 转 dev-dependency；sidecar **912,384 → 831,488 B**、`A-IC-06` 转 **PASS**；宿主 `dd-run.exe` 同步 −12,800 B | ❌ 当前生效 |
| v3.12 | 2026-10-07 | **A-IC-02b 空闲复测销项（零代码改动）**：`--cold` 空闲复测首档 **36.47 ms ≤ 40**，八项 **8/8 PASS**——此前两轮压线（50.29 / 66.84 ms）定性为机器负载（与同轮缓存命中抬升、编码单张 0.6188 ms 探针互证）；判据不变，图标验收全部闭环（§10.6） | ❌ 当前生效 |
| v3.13 | 2026-10-07 | **§速度项真机采样收口 + E2E 埋点两处修正**：① **插桩死代码修复**——v3.11 原埋点 `e2e_dispatch_at` 全仓从未赋 `Some`，落地 `zip` 恒 `None` → 样本 18 天从未创建（首次真机采样暴露；`fetch_page_warm` / `fetch_page_reheat` 补分派起点，回归锚单测 1 条）；② **口径修正**——`query=0` 清空回 hint 落地不结算样本（其去抖等待属设计内防抖，计入会拉成假 FAIL；首轮采样 4 条实证 wait 238–440 ms）。**首屏判据数据**（修复后构建，用户真机 11 条原始 / 带词进页子集 7 条）：min 36 / p50 48 / p95 102 / max 102 ms → **≤200 ms PASS**；rtt max 93、渲染 max 8 ms。判读工具 Node 版 `tools/gui_e2e_parse.mjs`（本机无 Python）。随采样轮顺带验证 Ctrl+F 光标置尾腿（真机反馈当日修复）通过 | ✅ 当前生效 |

---

## 9. 事实修正对照表（pct_encode / score_and_sort / 行号等）

表：原文档错误/过时表述与当前正确事实对照。

| 原表述（已修正） | 当前事实 | 依据 |
| --- | --- | --- |
| 传输层用 HTTP（v3.1） | 双通道：everything-ipc 主 + es.exe 回落，非 HTTP | §2.1、`search.rs` |
| `pct_encode`（RFC 3986 URL 编码） | 全仓不存在；实际为 `path_to_file_url`（不做 percent-encode） | Grep 核实；`search.rs` 约 :99 |
| 超时「探测 800ms / 搜索 3s」（§7.2、§8.4.4） | 统一 `ES_TIMEOUT = 1200ms` | `search.rs` 约 :53 |
| 依赖 `windows = "0.62"`（§9.0 硬约束 3、§9.2） | 无此依赖；为 `windows-sys 0.61` | `Cargo.toml` 约 :33 |
| `score_and_sort` 函数 | 不存在；评分排序内联 `search.rs` 约 :929-933 | Grep 核实 |
| `file_url_to_path`（宿主） | 已删除；改用 `resolve_file_url_to_path` | `platform.rs` 约 :529 |
| `decode_output()` / `decode_with_codepage()` | 两函数**并存**：`decode_output`（约 :230）内部调 `decode_with_codepage`（约 :245）做代码页解码，并非改名关系 | `search.rs` 约 :230/:245 |

> 行号均按「约 :NNN」标注，可能因代码漂移变化，以函数名为准。

---

## 10. v3.6：`Ctrl+F` 一键直达 + Shell 真实文件图标（2026-09-19 落地）

> 决策与验收清单的完整版见专题方案 [`search-file-ctrl-f-icons-plan.md`](./search-file-ctrl-f-icons-plan.md)；本节是**生效口径**。

### 10.1 进入方式（三条并存）

表：进入文件搜索的全部路径。

| # | 路径 | 触发条件 | 落点（约） |
| --- | --- | --- | --- |
| 1 | 顶层入口项「文件搜索」 | 首屏选中回车 | `search.rs::top_level_commands`（约 :1061） |
| 2 | 兜底模板「在文件中搜索 {query}」 | 任意查询下的候选 | `search.rs::fallback_commands`（约 :1087） |
| 3 | **`Ctrl+F` 一键直达**（v3.6 新增） | 面板内**任意页** | `app/keys.rs`（约 :42 消费）→ `app/mod.rs::open_file_search_from_panel`（约 :565） |

- **语义**（方案 §3.2 状态转移表）：已在文件搜索页 → **幂等**（仅聚焦，输入与列表不变）；其他位置 → 先 `go_home()` 回 Root 再进页（**栈深恒为 2**，连按不累积）；**仅 Root 的查询带入**（trim 后非空且**原样**带入，空则空查询），设置页 / 其他嵌套页进**空查询**（那些页的 query 语义属于该页）；扩展未加载或被禁用 → **Error Toast**，不产生空页；连续崩溃熔断仍由 `dispatch_fetch_page` 既有判定承担。
- **键位不冲突**：面板内键位仅 `Esc` / `↑` `↓` / `Tab` / `Shift+Tab` / `Enter` / `Ctrl+,` / `Shift+F10`；`Ctrl+F` 此前**全仓无绑定**（egui 0.36 的单行输入框亦无 Find 绑定）。确认对话框与右键菜单活跃时按键被先行吞掉（**不穿透**）；热键捕获模式下 `Ctrl+F` 仍可作为自定义全局热键候选。
- **可发现性**：根页搜索框 placeholder 追加 `Ctrl+F 搜文件`（`text.rs` 的 `ph.root`）；嵌套页 placeholder 语义不变。
- **设置页离开的脏标记**（搜索引擎 / 扩展启停 / 语言）仍由 `ui()` 既有 size-diff 收口点（`!want_settings` 分支）消费，本路径**无新接线**。

### 10.2 图标：Shell 真实图标 → glyph 回落

- **优先**：`dd_ext::shell_icon::file_type_icon_png` 抽 32×32 Shell 图标（`SHGetFileInfoW(SHGFI_ICON|SHGFI_LARGEICON)`，传**真实路径**；`dir` 键走 `SHGFI_USEFILEATTRIBUTES` 的属性口径，见 §10.8）→ PNG 落盘缓存 `%APPDATA%\dd-run\cache\file-icons-v2\file-<hash16>-32.png` → 经协议**零改动**的 `IconKind::Path` 回传；宿主既有 path 图标链路（读盘 → PNG/ICO 解码 → 纹理缓存 → 暗色本体检测）原样复用。
- **缓存键分级**（`icon_cache_key_for`，纯函数）：目录 → `dir`；`.exe`/`.lnk`/`.msi`/`.url` → **真实路径**（每个程序 / 快捷方式自身图标）；其余 → `ext:<小写扩展名>`；无扩展名（含前导点文件）→ `noext`。进程内另有 `ICON_CACHE`（含**负缓存**），同一进程内同键零磁盘访问。
- **回落**：抽取 / 编码 / 写盘任一失败 → 既有 12 类 Segoe glyph（`entry_glyph`）；非 Windows 目标编译通过且恒走 glyph。
- **共享管线（去重）**：`HICON/HBITMAP → PNG`（掩码 alpha、掩码行 DWORD 对齐、`GetDIBits` 负高 top-down）与缓存三函数（目录 / 键 / PNG 魔数自愈）自 `builtins/apps.rs` **上移**为 `dd-ext/src/shell_icon.rs`——app 图标（48px，`IShellItemImageFactory` 优先）与文件图标（32px）共用一份实现；apps 行为逐字段不变（仅可见性与位置变化）。
- **可观测性**：`get_items` 计时日志新增 `icon={:.2}ms`（结果项构造期，含取图）；`score_ms` 自 v3.6 起**不含**构造期。`tools/search_acceptance.py` 的 `TIMING_RE` 将 `icon=` 设为**可选段**（旧日志仍可解析）。v3.18 起本地索引分支记 `channel=local`（`files.guide` 仍 `channel=none`、`query_ms=0`），日志前缀沿用 `dd-ext-filesearch`。

### 10.3 真机实测（2026-09-19，release sidecar 直驱）

**测量口径（先读）**：「首次」必须在**冷缓存**下测——热缓存会把 `ext:exe` 从 703.8 ms 降到 98.7 ms，从而把未达标误读成达标。复现命令：

```bash
# 需带 psutil 的隔离 venv（Ext 顶层 import psutil）
~/.workbuddy/binaries/python/envs/default/Scripts/python.exe tools/icon_acceptance.py --cold
# 证据 JSON → target/acceptance/icon-acceptance.json；退出码 0=全过 / 1=有 FAIL / 2=环境未就绪
```

表：`icon_ms` 三档实测（30 条结果 / 查询；通道均为 `ipc`；`--cold` 口径）。

| 场景 | 实测 `icon_ms` | 方案判据 | 结论 |
| --- | --- | --- | --- |
| 缓存命中（同查询重复） | **0.09 / 0.10 / 0.39 / 0.44 ms**（多次采样） | ≤ 2 ms | ✅ |
| 首次·按扩展名（每查询 1 个新键） | 冷启首档 **40.29 ms**（`ext:rs`，`SHGetFileInfoW` 冷启）→ 其余档 **9.29 / 10.57 / 10.76 ms** | ≤ 40 ms | ⚠️ **临界**（首档压线超出 0.29 ms，其余档留 ≥ 29 ms 余量） |
| 首次·按真实路径（`.exe` / `.lnk`，每查询 30 个新键） | **191.04 ms**（普通文件批）～ **703.82 ms**（回收站 `$I*` 元数据批） | ≤ 40 ms | ❌ **未达标**（E1） |

- **分级正确性**：`ext:rs` 30 条共用同一 PNG；`ext:pdf` / `ext:png` / `ext:zip` 各 1 张且内容指纹互异；`.lnk` 按路径分图（同一快捷方式的多个副本共享同一指纹 = 同一目标图标）；目录批（WER 报告目录、Steam 游戏目录、cargo 目录）统一落 `dir` 键。
- **回落真机生效**：`ext:lnk` 30 条中 **13 条**（`C:\Users\CodexSandboxOffline\…`、`C:\Windows\ServiceProfiles\…` 等不可访问路径）取图失败 → 回落类别 glyph，无 panic、无空图标列。
- **单键成本随文件构成波动**：普通文件 ≈ **6–11 ms/键**（191 ms ÷ 30），回收站 `$I*.exe` 这类 Shell 需额外解析的元数据文件 ≈ **23.5 ms/键**（703.8 ms ÷ 30）——「按路径档」的成本与结果条数**线性**相关，这是 E1 的根因。
- **缓存体量**：多轮查询后 `file-icons/` 为 **39–88 个 PNG / 34–63 KB**（单图均值 ≈ 670 B；随查询集合增长，键空间见 §10.2）。
- **验收工具（可复现）**：`tools/icon_acceptance.py`（A-IC-01/02a/02b/02c/04/06 六项判定 + JSON 证据）；落地期的一次性探针留档于 `target/acceptance/`（`icon_probe.py`、`icon_probe3.py`）。

### 10.4 未达标项与处置选项（**E1 / E2 均已处置达标**）

| # | 未达标项 | 实测 vs 预算 | 根因 |
| --- | --- | --- | --- |
| E1 | 「按真实路径」档首次抽取延迟 | **191–704 ms** vs ≤ 40 ms（30 新键；随文件构成波动，见 §10.3）→ **✅ 已于 2026-09-19 处置达标：同步档 0.32 ms，见 §10.5** | 该档每键一次 Shell 抽取（≈ 6–25 ms/键），**键数随结果条数线性增长**；扩展名档每查询仅 1–3 个新键。另：扩展名档冷启首档实测 **40.29 ms** 亦压线（余量 0） |
| E2 | sidecar 体积 | **831,488 B（增量 61,952 B ≈ 60.5 KB）** vs ≤ 64 KB → **✅ 已于 2026-09-19 处置达标**（零依赖 PNG 编码器，见 §10.6；余量 3,584 B 压线） | 共享管线把 PNG 编码器（`image[png]`）与 GDI 管线链入 sidecar；宿主 `dd-run.exe` 仅 **+3,072 B** |

E1 处置选项（**✅ 已采纳「O1 限流 + O4 异步补齐」的组合**，2026-09-19 落地为「分层异步 + 自动刷新」，详见 §10.5；下表保留为决策留痕）：

| 选项 | 做法 | 代价 |
| --- | --- | --- |
| **O1（建议）** | 单次查询**限流**：按路径档最多新抽 N 个键（建议 6 ≈ 140 ms 上限），其余先用 glyph（**不写负缓存**，后续查询 / 输入自然补齐） | 首次 exe 密集查询里部分行显示类别图标，视觉暂不统一 |
| O2 | 把 `.exe`/`.lnk` 也降为**按扩展名共图**（撤销方案 D2-2 的按路径档） | 所有 exe 显示同一个图标，与资源管理器不一致 |
| O3 | 接受现状（命中后 0.13 ms） | 「边打边搜」在 exe 密集查询的首次会多 ~0.7 s |
| O4 | 异步补齐（扩展后台抽图 + `items_changed` 通知宿主重拉） | 协议零改动但实现量最大，且会触发整页重拉 |

E2 处置（**已采纳选项 ②，2026-09-19 用户决策**，落地记录见 §10.6）：自写零依赖 PNG 编码器 `dd_ext::png`（`image` 转 dev-dependency），**实测 sidecar 912,384 → 831,488 B（−80,896 B）**，相对改造前基线 769,536 B 增量 **61,952 B ≤ 65,536 B** ✅ 回到预算内（余量 3,584 B 压线）。探针预期（≈818 KB / 48 KB）与实测（831 KB / 60.5 KB）的差值 ≈ 15.9 KB = 新编码器自身代码。决策留痕——未采纳的备选：① **修订预算**（宿主**单文件**才是分发约束，sidecar 体积非交付红线；改造前 +104.5 KB，占 sidecar 13.6%；E1 落地后 +139.5 KB）。

### 10.5 E1 处置落地：图标分层（同步 / 后台）+ 自动刷新（2026-09-19）

**决策**：采纳「P1 分层异步 + C1 自动刷新」（用户选定）——**不动** `A-IC-02` 的 40 ms 预算，也不改「每程序自身图标」的键分级决策（Q4-A）。

**做法**（`dd-ext/src/bin/search.rs` + `dd-ext/src/lib.rs`）：

1. **按键分层**：`path:<真实路径>`（`.exe`/`.lnk`/`.msi`/`.url`）**一律不进同步路径** → 立即返回类别 glyph 并把 `(键, 取样路径)` 投递后台；`ext:` / `dir` / `noext` 键同键复用（每查询仅 1–3 个新键）留在同步路径，并受 `ICON_SYNC_BUDGET = 15 ms` 时间预算兜底（余量耗尽同样改投后台）。
2. **后台 worker**：4 线程（首次入队时惰性启动），**取任务时才持队列锁** → 抽图 → 落盘缓存 + 进程内缓存；按键去重（`ICON_INFLIGHT`）。
3. **自动刷新（C1）**：worker 补齐后按 `ICON_NOTIFY_THROTTLE = 200 ms` 节流发 §7.1 `items_changed(files.results)` —— **协议零改动、宿主零改动**（`refresh.rs` 已有「命中当前页 → 100 ms 合并窗口 → 重拉」链路）。
4. **框架支撑**：`dd-ext/src/lib.rs` 新增跨线程通知器（`install_notifier` / `notify_items_changed`）；`run()` 把共享 stdout 以 `Mutex` 包裹注入，`write_all + flush` 在同一临界区完成 → 后台通知与请求响应**不交错**（§2.2）。未安装时为 **no-op**，不影响 5 个内置扩展。

**实测（`tools/icon_acceptance.py --cold`，release sidecar 直驱）**：

| 项 | 修复前 | 修复后 |
| --- | --- | --- |
| A-IC-02c 按真实路径档**同步** `icon_ms` | **191–704 ms** ❌ | **0.32 ms** ✅（本档 `path=0 / glyph=30` = 全部下沉后台，符合设计） |
| A-IC-08 后台补齐后重查（**新增判据**） | — | **`path=30 / glyph=0`，`icon_ms` 0.09 ms** ✅ |
| A-IC-04 `.lnk` 批 | 首查即 `path=17 / glyph=13` | 首查 `glyph=30`（预期）→ 补齐后 **`path=17 / glyph=13`** ✅（不可访问路径回落仍生效） |
| A-IC-02b 按扩展名首抽 | 12.4–49.1 ms | **32.23 ms**（各档 32.23 / 8.33 / 11.11 / 11.00）✅ |
| A-IC-02a 缓存命中 | 0.13–0.44 ms | **0.10 ms** ✅ |
| A-IC-10 稳定性（**新增判据**） | — | 10 次查询 `kind` 全为 `results` ✅ |

**行为变更（须知悉）**：首次查询中 `.exe`/`.lnk`/`.msi`/`.url` 行**先显示类别图标**，约 0.2–0.8 s 后由宿主自动重拉替换为真实图标（用户无需再输入或翻页）。

**新增成本**：`dd-ext-search.exe` 876,544 → **912,384 B（+35,840 B）**；叠加 E2 未处置 → 相对改造前基线 769,536 B 的增量为 **142,848 B（预算 64 KB ❌）**。

**E2 探针结论（2026-09-19 实测）**：临时让 `shell_icon` 不再调用 `image`（短路 `hicon_to_png`）后构建，sidecar **876,544 → 779,776 B（−96,768 B）** —— 证明 `image` 依赖确实是体积主因；若按 §10.4 的 E2 选项 ② 实施（自写零依赖 PNG 编码器，`image` 转 dev-dependency），预期 sidecar ≈ **818 KB**、增量 ≈ **48 KB** → **回到 64 KB 预算内**。→ **已于同日实施（选项 ②），见 §10.6**。

**测试与构建**：`cargo test --workspace` **452 passed / 0 failed**（447 基线 + 5 新增单测：`path_keys_are_deferred_to_background` / `icon_budget_expires` / `icon_job_dedup_keeps_single_inflight` / `notify_without_hook_is_noop` / `installed_notifier_receives_page_id_from_other_thread`）；`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `release` 构建 exit 0。

### 10.6 E2 处置落地：零依赖 PNG 编码器（2026-09-19）

**决策**：采纳 §10.4 选项 ②——自写零依赖 PNG 编码器 `dd_ext::png`，把 `image[png]` 从依赖剥除（转 **dev-dependency**，仅单测用作解码 oracle），sidecar 体积回到 `A-IC-06` 的 64 KB 预算内。

**做法**（新增 `crates/dd-ext/src/png.rs` + `shell_icon.rs` 两处编码点切换 + `Cargo.toml`）：

1. `png::encode_rgba(w, h, rgba)`：PNG 魔数 + IHDR + IDAT + IEND，每块 CRC-32；IDAT = zlib 流（固定 Huffman 单块 deflate + 贪心 LZ77，窗口 32 KiB）+ Adler-32；行滤波在 None / Sub / Up 三档取产物最小者。刻意不做：动态 Huffman、多块流、隔行、调色板（图标小图无可感知收益）。
2. `shell_icon.rs` 的 `hicon_to_png` / `bitmap_to_png` 编码尾部改调 `encode_rgba`（Shell 抽取、alpha 修正、缓存逻辑零改动）；`builtins::apps` 经共享模块自动继承。
3. **正确性验证不是自证**：`image` 保留为 dev-dependency，单测用它**解码自产 PNG 并逐字节比对像素**（平坦 / 渐变 / 圆图标 / 噪声 / 1×1 / 1×300 六组往返）+ 块结构走查（块序列 / CRC 自洽 / IHDR 字段）+ Adler / CRC 已知向量；交付产物不含 `image`。

表：E2 前后实测（2026-09-19，release 直驱）。

| 项 | E2 前 | E2 后 |
| --- | --- | --- |
| `dd-ext-search.exe` | 912,384 B（相对基线增量 142,848 B ❌） | **831,488 B（增量 61,952 B ≈ 60.5 KB ✅，余量 3,584 B 压线）** |
| 宿主 `dd-run.exe` | 8,790,528 B | **8,777,728 B（−12,800 B**；in-process 侧的 `image` 编码链同步被剥除） |
| `A-IC-06`（验收工具，两轮一致） | FAIL | **PASS** |
| 图标缓存体量（file-icons，51 文件） | — | **24,456 B**（≈479 B/个，与 `image` 编码产物同量级） |

**八项判定**：A-IC-01 / 02a / 02b / 02c / 04 / 06 / 08 / 10 **八项全 PASS**（`tools/icon_acceptance.py --cold`；A-IC-02b 于 2026-10-07 空闲复测定标后销项，见下）。

**A-IC-02b 空闲复测定标（2026-10-07，销项）**：`tools/icon_acceptance.py --cold` 空闲时段复测——首档 **36.47 ms ≤ 40 通过线**（各档 36.47 / 12.06 / 13.58 / 8.79），**八项 8/8 PASS、0 失败**（证据 `target/acceptance/icon-acceptance.json`）。判定：此前两轮压线（50.29 / 66.84 ms，观察线 60）确为**机器负载所致**——负载证据（同轮缓存命中同步抬升 + 编码单张 0.6188 ms 探针）与本轮空闲复测互证；该项不再观察，判据维持 ≤40 通过线 / 60 观察线不变。留档的负载期数据：两轮冷缓存首档 50.29 / 66.84 ms、其余三档 13.08–27.12 ms，同轮缓存命中 0.10 → 0.14–0.21 ms 全档抬升（E1 批次即压线 40.29 ms）。

**独立第三方校验（Python zlib / binascii，与 Rust 实现无关）**：file-icons **51/51**、apps-icons **88/88** 全过（块 CRC 自洽 + zlib 解压长度吻合 + 行滤波还原通过）；**apps 真机回归**：release `dd-ext-apps.exe` 冷缓存全量重抽 90 项 → 88 项 `icon.type=path`（2 glyph），PNG 全部落盘且合法。

**验证**：`cargo test --workspace` **462 passed / 0 failed**（452 + 10：png.rs 往返 6 + 结构 1 + 入参拒绝 1 + 长度/距离码表边界 1 + 校验和已知向量 1）；`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `release` 构建 exit 0。

**dist 重打包（已闭环，同日稍后）**：实例关闭后重跑 `bash tools/package.sh` **exit 0**——`dist/dd-run-0.1.1.exe` **8,780,800 B**、`extensions.d/dd-ext-search.exe` **831,488 B**（与源码构建逐字节同源）；分发级冒烟全过：conformance 内置 9 步 exit 0 / 示例扩展 9 步（step 4 = 「has_fallback=false → 宿主不调用该方法，跳过（§6.2）」）/ GUI 5s 事件循环存活 / sidecar breakdown 通道 `ipc` 三档齐全（hint p50 0.137 / empty 13.30 / results 27.8 ms）/ zip 重建后成员与未压缩体积一致。

### 10.7 端到端感知指标插桩：E2E 首屏计时（2026-09-19；采样收口 2026-10-07）

验收报告 §5 #4「输入到首屏 ≤ 200 ms」此前只有扩展侧往返（A-33-05），GUI 段无数据——本批在宿主侧补齐插桩，**真机采样待做**（**2026-10-07 已收口，见本节末**）。

**口径**（上界：不含 egui 呈现 / 垂直同步）：

| 段 | 起点 | 终点 | 含义 |
| --- | --- | --- | --- |
| 等待 | 页内 query 最后一次输入变化（`panel.rs` 变化检测 / 带词进页回填） | `get_items` 实际分派 | 去抖窗口（200 ms）+ 调度间隙 |
| 往返 | 分派 | 结果落地（非过期分支） | 后台线程 + IPC / 协议往返 |
| 渲染 | 落地 | 本帧 `draw_panel` 完成 | egui 即时模式：落地与绘制同帧 |

**落点**：新增 `crates/dd-gui/src/app/e2e.rs`（`E2eSample` 三段分解纯函数 + `e2e_report` 帧尾结算 + 3 单测）；接线：`app/mod.rs`（3 计时字段 + `draw_panel` 后结算，可见/隐藏帧两处）、`app/page.rs`（分派点 / 非过期落地建样本 / 失败与离页清理 / 带词进页起点）、`ui/panel.rs`（页内输入变化 = 起点）。埋点为**常驻 `log::debug!`**（不加 `#[cfg(debug_assertions)]`——感知指标属 release 真机口径；常态成本 3 个 `Option<Instant>` + 每次落地一条日志）。已知边界：结算遇面板隐藏会在隐藏帧结算，总时长含隐藏期，判读时按上下文甄别离群值。

**采样与判读（可复现）**：`dist\dd-run-0.2.0.exe 2> gui.log`（或 debug 构建）跑会话（根页输入关键词 → `Ctrl+F` 带词进页，埋点 = 带词进页瞬间；数轮）→ `node tools/gui_e2e_parse.mjs gui.log`（2026-10-07 移植 Node 版——本机无 Python 解释器，与 `gui_e2e_parse.py` 逐行对齐）→ 输出 total/wait/rtt/paint 的 min/p50/p95/max + 门禁判定（p95 < 200 → PASS，exit 0；有超预算样本列出行号）。

**真机采样收口（2026-10-07，v3.13）**：用户真机（修复后构建）11 条原始样本——带词进页子集 7 条 **min 36 / p50 48 / p95 102 / max 102 ms → ≤ 200 ms PASS**（rtt max 93、渲染 max 8 ms）。随采样轮修正两处：① **v3.11 埋点死代码**——`e2e_dispatch_at` 全仓从未赋 `Some` → 落地 `zip` 恒 `None` → 样本自落地起 18 天从未创建（首跑零输出暴露；`fetch_page_warm` / `fetch_page_reheat` 各补一处赋值 + 回归锚单测 `e2e_dispatch_at_set_on_warm_fetch`）；② **空查询不结算**——`query=0` 清空回 hint 落地的去抖等待（首轮 4 条实测 238–440 ms）属设计内防抖、无「输入 → 首屏」语义，计入会拉成假 FAIL。此后采样免人工剔除；随轮验证 `Ctrl+F` 带词进页光标置尾腿通过。「真机采样待做」开放项（验收报告 §5 #4）至此闭环。

**验证**：`cargo test --workspace` **465 passed / 0 failed**（462 + 3）；`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / release 构建 exit 0。

### 10.8 图标口径修复：COM 初始化 + `dir` 键属性口径 + 缓存版本位（2026-12-07）

**症状**：面板里 `.txt`（及部分类型）显示成**通用空白页**，与资源管理器不一致；`.md`/`.svg`/目录正常。

**根因**（实证）：`SHGetFileInfoW` 传**真实路径**时走 Shell 项解析，**依赖当前线程已初始化 COM**；`dd-ext-search` 的主线程与 4 个 `icon_worker_loop` 线程都没调过 `CoInitializeEx`，于是对普通文件**静默降级**为「通用文件」图标（不报错、无日志）。走注册表默认图标的类型（VS Code 注册的 `.md`、彩色 `.svg`）与目录本来就正确，所以只有部分类型露馅。取证链：同一段 Rust 取图加一行 `CoInitializeEx` 后，DIB 像素立刻从空白页变回「页面 + 7 行文字」；`CoInitializeEx` 由 PowerShell（进程自带 MTA）直调 `SHGetFileInfoW` 亦正常。

**落点**（全部在 `crates/dd-ext/src/shell_icon.rs`，宿主/协议/依赖零改动）：

| 改动 | 内容 | 为什么必须 |
| --- | --- | --- |
| A | thread-local `COM_READY` + `ensure_com()`（**MTA**、每线程一次、不配对 `CoUninitialize`），在 `shfileinfo_png` 取图前调用 | 根因。选 MTA 而非 `builtins::apps` 的 STA：抽图线程**没有消息泵**，STA 无泵时跨套间调用可能永久挂起，键会卡在 `ICON_INFLIGHT` 不再重试 |
| B | `dir` 键改走 `SHGFI_USEFILEATTRIBUTES + FILE_ATTRIBUTE_DIRECTORY`（`IconLookup` 纯函数判据） | **修 A 才会暴露的新坑**：COM 就绪后真实路径对 Downloads / Pictures / 驱动器返回**专用**图标（实测三者哈希互不相同），而 `dir` 是「全目录共用一张图」，首个命中项会污染所有目录行 |
| C | 缓存子目录 `file-icons` → `file-icons-v2` | 旧目录 97 张 PNG 含空白页坏图，键空间不变会永久命中。**换目录不改 key**：`path:` 前缀是 `key_needs_background` 的判据，改 key 会让 `.exe`/`.lnk` 从后台抽退化为同步抽（30 新键 191–704 ms） |

**验收（真机，debug sidecar 直驱 + 像素分析）**：

| 项 | 结果 |
| --- | --- |
| `ext:txt` | 204 B / 9 色 / 空白页（无文字行）→ **827 B / 94 色 / 7 行文字 + 折角** |
| `path:cmd.exe` | 抽出黑色 cmd 终端窗口（每程序自身图标，`path:` 键仍按文件区分） |
| `dir` | 与旧通用文件夹 PNG **逐字节一致**；`Downloads` / `Pictures` 查询下仍是黄文件夹（B 生效） |
| `icon_ms`（30 条/查询，冷缓存） | 冷首抽 106 / 125 ms（旧 release）vs 124 / 104 ms（新 debug）、同查询二次 35 / 25 vs 23 / 18 ms、热缓存 0.1 vs 0.3 ms——**无回退**（对拍吃亏的是新码：debug 对 release） |
| 冷缓存首屏 | 全是 `ext:`/`dir` 键的查询 30/30 条直接给 path 图标（同步预算内抽完）；`path:` 键仍先 glyph、后台落盘后经 `items_changed` 补齐 |

**门禁**：`dd-ext --lib` **168 passed / 0 failed / 3 ignored**（+3：取图模式判据、缓存版本位、`ensure_com` 幂等）；`clippy -p dd-ext --all-targets -- -D warnings` 零告警；`rustfmt --check` 对改动文件零差异。

**已知边界**：① 旧目录 `file-icons/` 不自动删除（不再被读取、也不会增长，可手删）；② 只重打 sidecar 即生效，但 sidecar 二进制哈希变化会让 `%APPDATA%\dd-run\trust.json` 的 `exe_sha256` 失效 → 首启需再点一次 Allow；③ 根页仍不吃 `files.results` 的 `items_changed`（§11 既有口径），升级后**首个**含 `.exe` 的查询在根页可能先 glyph，第二次输入起正常。

---

## 11. 本地索引回落（v3.18，2026-12-04；v3.19，2026-12-08 增索引范围；v3.20，2026-12-09 增 Everything 开关）

> **决策与任务来源**：[file-search-local-index-plan-2026-12-03.md](./file-search-local-index-plan-2026-12-03.md) v0.4 · [file-search-local-index-implementation-2026-12-04.md](./file-search-local-index-implementation-2026-12-04.md) · 后端开关：[file-search-everything-switch-plan-2026-12-07.md](./file-search-everything-switch-plan-2026-12-07.md)。本节为**生效口径**；状态机与边界以本节为准。

### 11.1 定位与生效条件

- 本地索引是 **Everything 的回落**：`everything-available()` 为真（IPC 或 `es.exe` 任一可用）时**完全不读索引、不扫描、不改变既有排序与通道**；仅在不可用时接管 `files.results` 与根页内联文件分组。
- **两种「不可用」**：① 环境里没有可用的 Everything（未安装 / 未运行 / 两通道都探不通）；② 用户在「设置 → 搜索」关掉「Everything 搜索」——宿主注入 `DDRUN_DISABLE_EVERYTHING=1`，`everything_available()` 顶部闸门直接返回 `false`（不探测、不缓存、不调 IPC/es）。两者对下游完全等价，`search` / 根页内联 / 构建取消探针共用这一个闸门。
- 实现为 `dd-ext-search` sidecar 私有模块 `search_index`（经 `#[path]` 编入 bin），**不进 dd-ext lib、不增大宿主 exe**；零协议方法 / 字段 / 错误码改动，零清单与能力声明改动，零 `Cargo.toml` / `Cargo.lock` 改动。
- 运行期：sidecar 启动即 `warm_start()`（先探活 Everything，可用则 `Deferred`；不可用再加载缓存或扫描）。索引构建与缓存读写只发生在 loader / 扫描线程；`search` / `status` 在主线程只读内存。

### 11.2 状态机

表：`LocalStatus` 与页面表现。

| 状态 | 触发 | 文件页 / 内联表现 |
| --- | --- | --- |
| `Deferred` | Everything 可用，索引暂不加载 | 走 Everything 原有路径（索引不参与） |
| `Loading` | 无缓存或缓存无效，后台构建中 | `search()` 最多等 250 ms；超时返回 `Building`（`is_loading=true`，骨架）；已有旧 `Ready` 时继续返回旧结果 |
| `Ready` | 缓存命中未过期，或构建完成 | 正常返回本地候选；空查询副标题「本地索引已就绪」 |
| `ReadyTruncated` | `Ready` 且达到条目上限 | 同上，空查询副标题含「已达条目上限」 |
| `Failed` | 无可用根 / 构建失败且无旧索引 | 与 Everything 均不可用 → `files.guide` 引导项 |
| `Disabled` | `DDRUN_DISABLE_LOCAL_INDEX=1` 或 `DD_EXT_CFG_INDEX_DISABLE=1` | 回到旧引导项行为，不读 / 不写 / 不删缓存 |

- 过期重建：先服务旧 `Ready`，后台重建完成原子替换并发一次 `items_changed(files.results)`；重建失败或新索引 `incomplete` 时保留旧 `Ready`，60 s 后重试。
- 取消：构建期间每 2 s 检查一次 `everything_available()`，Everything 恢复可用即取消构建、丢弃半成品、回到 `Deferred`，并通知一次。
- 失败 / spawn 失败 / 线程 panic 均有确定终态并清 `building`，不永久停留骨架。

### 11.3 扫描范围与规则

- 默认根 = 桌面 / 文档 / 下载（不含 `%USERPROFILE%` 本身）；Windows 经 `SHGetKnownFolderPath` 解析，失败回落 `%USERPROFILE%\Desktop` 等。
- **范围档位（v3.19，2026-12-08，设置页「索引范围」）**：根集合由设置决定，共四档——`默认`（即上条桌面 / 文档 / 下载）/ `用户目录`（`%USERPROFILE%` 本身）/ `所有本地固定盘`（`GetLogicalDrives` 掩码 ∩ `DRIVE_FIXED`，按盘符升序；自动追加 `Windows`、`Windows.old`、`Program Files`、`Program Files (x86)`、`ProgramData` 五个目录名排除，**不受用户 32 项排除上限约束**，最终最多 37）/ `自定义`（分号分隔绝对路径，最多 16 项，拒绝 UNC 与相对路径，`read_dir` 过滤不可读项后按 `root_key` 排序扫描）。`用户目录` / `所有固定盘` / `自定义` 三档过滤后为空时**回落默认三根**；未下发档位（旧配置 / 旧注入 / 未知值）保持既有语义——直接用 `INDEX_ROOTS` 或默认三根，不施加上述过滤。
- 深度默认 4（根的直接子项为深度 0，根下最多收录 4 级名称）；条目上限默认 30,000（范围 1,000–200,000）。
- 跳过：隐藏 / 系统属性项、目录 reparse point（junction / symlink 环）、排除表命中的目录名（大小写不敏感）、不可读子目录（计数后继续）、非 UTF-8 或含控制字符名称。文件级 reparse（如 OneDrive 占位符）仍收录。
- 排除默认表：`node_modules`、`.git`、`.svn`、`.hg`、`__pycache__`、`.venv`、`venv`、`.tox`、`.cache`、`.idea`、`.vs`、`$RECYCLE.BIN`；显式 `DDRUN_INDEX_EXCLUDE=none` 表示不排除。
- 拒绝 UNC、相对路径与 `DRIVE_REMOTE` 网络盘根；根不可读时索引仍可用但不写缓存。
- 达上限立即停止全部扫描并标记 `truncated`；子项按小写名称排序，保证顺序与平局可复现。

### 11.4 缓存格式

- 路径：`%APPDATA%\dd-run\cache\file-index\index.bin`（随数据目录迁移；`cache_path` 以 appdata 为基）。
- 结构：96 字节头（`magic="DDRUNIDX"`、版本、`built_at`、`scope_sig`、条目/目录数与四段长度、FNV-1a 校验和、16 字节保留）+ 四段载荷（`dirs` → `lower_names` → `display_names` → `info`，`EntryInfo` 每条 32 字节小端）。
- 写入：同目录临时文件 `index.bin.tmp.<pid>` → 写盘 → `rename` 原子替换；启动加载前清理 **超过 1 小时**的残留临时文件。
- 加载：先按 `metadata().len()` 与 `Read::take` 限制 64 MB，再逐字段小端解析与边界校验（长度恒等式、魔数/版本、校验和、偏移、UTF-8、`dir_id`、`char_len`、未知标志、未来时间偏差、`scope_sig`、条目数上限）。任一失败返回 `None` 并回落重建，绝不 panic、不按声明长度预分配。命中项的 `modified` 在详情格式化时经 `checked_add` 处理，越界值按未知留空（v3.18 评审修复）。
- 过期不由缓存层判定：`built_at + refresh_minutes` 由状态机判断；`max_entries` 不落盘，以当前配置为准。
- **禁用不自动删除缓存**；如需清理请手动删除上述 `file-index` 目录。

### 11.5 搜索与截断提示

- 查询 `trim` 后截断到 256 字符并小写；去双引号后按空白分词，去重、最多 8 个 token，多词为 AND。
- 单次长串扫描命中，候选上限 `CANDIDATE_LIMIT = 3000`；超过上限时按「完全匹配 / 名称开头 / 分隔符后 / 其他位置 + 长度惩罚」四档便宜预排，`rank desc, id asc` 确定性截断；不超过 3000 不预排，交给与 Everything 相同的 `score()`。
- 结果复用既有 `score()` 与 `to_command_item()`，最多 30 条文件项，路径注册与右键 reveal / copy 行为不变。
- 达条目上限时，在文件项之后追加 `files.index_truncated`（不计入 30 条上限）：title「本地索引已达条目上限」、subtitle 含当前上限；`Invoke` 弹 Toast 提示用 `DDRUN_INDEX_MAX_ENTRIES` 调大后重启。宿主根页内联会静默过滤该提示项（只保留 `files.open.*`）。
- 回落只做普通关键词匹配，不识别 `ext:` / `path:` / 通配符 / 正则，不做父目录路径匹配与拼音。

### 11.6 环境变量

表：本地索引环境变量（sidecar 启动时读取，修改后重启 dd-run 生效）。

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `DDRUN_DISABLE_LOCAL_INDEX` / `DD_EXT_CFG_INDEX_DISABLE` | 未设 | 置 `1` 关闭本地索引，回到旧引导项行为 |
| `DDRUN_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_SCOPE` | 未设（旧语义） | `default` / `home` / `all_fixed` / `custom`；大小写与首尾空白不敏感，未识别值按旧语义（只用 `INDEX_ROOTS` 或默认三根，不加系统目录排除） |
| `DDRUN_INDEX_ROOTS` / `DD_EXT_CFG_INDEX_ROOTS` | 桌面 / 文档 / 下载 | `;` 分隔；仅展开 `~/`；拒绝 UNC 与相对路径。`custom` 档才作为根集合，`all_fixed` / `home` 档忽略 |
| `DDRUN_INDEX_DEPTH` / `DD_EXT_CFG_INDEX_DEPTH` | 4 | 钳制 1–16 |
| `DDRUN_INDEX_MAX_ENTRIES` / `DD_EXT_CFG_INDEX_MAX_ENTRIES` | 30000 | 钳制 1,000–200,000 |
| `DDRUN_INDEX_REFRESH_MINUTES` / `DD_EXT_CFG_INDEX_REFRESH_MINUTES` | 60 | 钳制 5–10,080 |
| `DDRUN_INDEX_EXCLUDE` / `DD_EXT_CFG_INDEX_EXCLUDE` | 默认表 | `;` 分隔目录名，最多 32 项、每项 ≤64 字符；`none` 表示不排除 |
| `DDRUN_DISABLE_EVERYTHING` | 未设 | 置 `1`（也接受 `true`/`yes`/`on`）跳过 Everything 全部探活与查询，直接走内置索引。**宿主总是显式注入 `0`/`1`**（设置页「Everything 搜索」为唯一事实源）；仅在命令行/CI 直接跑 sidecar 时由环境独立控制 |

> `DD_EXT_CFG_INDEX_*` 为宿主预留通道，优先级高于 `DDRUN_INDEX_*`。**2026-12-08 起宿主按下发范围写 `INDEX_SCOPE`**（默认 `default`），因此显式设置过 `DDRUN_INDEX_ROOTS` 的高级用户升级后会被默认档覆盖——需在设置页改用「自定义」录入同一批目录（口径见 [file-search-index-scope-plan-2026-12-08.md](./file-search-index-scope-plan-2026-12-08.md) §3.8）。

### 11.7 日志（前缀 `dd-ext-filesearch`）

- 启动 → 缓存 `hit` / `miss` / `invalid(reason)`；扫描 `roots/depth/max/entries/dirs/truncated/unreadable/elapsed_ms`。
- 范围（v3.19）：`[dd-ext-filesearch] 本地索引范围 scope=default|home|all_fixed|custom|legacy roots=N`——未下发 / 未知值记 `legacy`；自定义根不可读只记「忽略 N 个」，**不记路径**。
- 固定盘枚举（v3.19，debug）：`固定盘枚举 mask=0x.. 命中=N 个`——只记掩码与命中数，用于定位「选了固定盘却回落默认」这类问题。
- 取消原因、就绪 `cache_saved`；搜索 `tokens/candidates/returned/limit/elapsed_ms`。
- 后端开关（v3.20）：启动一行 `[dd-ext-filesearch] Everything 搜索：开启` / `关闭（使用内置索引）`；`get_items 计时` 行的 `channel=local|ipc|es` 可直接核对后端。
- **隐私口径**：只记计数、耗时与状态，不记文件名或路径。

### 11.8 限制与明确不做

- 首版不做：拼音匹配、全盘索引 / NTFS MFT、内容搜索、Everything 语法、父目录路径匹配、实时目录监视、网络 / UNC 根、首次建索引期间根页内联自动刷新（下一次输入恢复）。**「设置页无 UI」已解除**（v3.19，2026-12-08）：范围改由设置页「索引范围」卡承担，但仍不做根目录逐项浏览 / 文件夹选择器（自定义目录靠文本框录入）。
- 已知限制：根页内联在首次建索引完成前暂无文件分组；缓存新鲜度受 `refresh_minutes` 约束（默认 60 分钟），过期后按需后台重建。

### 11.9 测试矩阵与门禁

表：本地索引批次验收（2026-12-04）。

| 层级 | 覆盖 | 结果 |
| --- | --- | --- |
| P1 索引内核 | 配置 / 根解析、扫描、缓存往返与坏样本、候选筛选与预排、状态机 / 并发 / 通知、边界闭合 | `search_index::` 73 条全绿 |
| P2 接线 | `search.rs` 模式注入、空查询副标题、本地结果渲染、截断提示、回落矩阵、计时 `channel=local` | `dd-ext-search` bin **144/0/0** |
| 宿主测试 | 根页内联过滤 `files.index_truncated` | `cargo test -p dd-gui inline_items` 5/0/0 |
| 全量 | `cargo test --workspace` | **917/0/13**（T0 基线 827） |
| 工具口径 | conformance / fault 注入 `DDRUN_DISABLE_LOCAL_INDEX=1`，保持「无 Everything → 空页 / guide」观察口径 | 通过（本机 mingw 空格路径阻塞，MSVC 等效验证） |
| 真机矩阵（T13） | 隔离 APPDATA / 当前 release 产物 15 腿：Everything 运行态零回归、无缓存写入、目录导航、右键菜单、真实图标、根页内联；退出态骨架 / 缓存命中与重建 / 中文多词 / 30 条上限 / 受限根 / 禁用引导 / 3 万截断 / 特殊文件名 | **15/15 通过**：腿 14 复测发现边车重生时首请求可能先于缓存加载返回 `Building`，缓存命中路径补 `notify_page()` 后页面自动刷新（新增回归测试） |
| 体积 | sidecar `dd-ext-search.exe` 868,352 → 1,039,872 B（+171,520 B ≈ 167.5 KB） | ⚠️ **例外接受**：超 64 KB 硬门，归因显示模块自身 61.5 KB 已接近整个预算，维护者决定另立项优化 |

> 测试确定性：单测只使用注入临时根与显式路径，不读真实桌面 / 文档 / 下载，不依赖本机 Everything / `es.exe`，不写真实 APPDATA。

### 11.10 性能实测（T14，2026-12-04）

> 口径：`perf_` 系列为 `#[ignore]` 测试，默认不进 CI；release 合成 3 万条 + 真机 30,010 文件扫描。命令：`cargo test --release -p dd-ext --bin dd-ext-search perf_ -- --ignored --nocapture`。

| 指标 | 目标 | 实测 | 结论 |
| --- | ---: | ---: | --- |
| 3 万条扫描（SSD，深度 4） | ≤5 s | **55 ms**（30,010 文件，`truncated=true`） | ✅ |
| 索引内存（3 万条，稳态增量） | ≤8 MB | **6.22 MB**（稳态 16.88 − 基线 10.66；峰值 31.36 MB 含扫描/排序瞬时） | ✅（稳态） |
| 缓存加载（3 万条） | ≤100 ms | **6.78 ms**（release 合成，缓存 2,040,112 B） | ✅ |
| 缓存写入（3 万条） | ≤100 ms | **22.03 ms**（release 合成） | ✅ |
| 本地搜索 p50（3 字符） | ≤50 ms | **6.34 ms** | ✅ |
| 本地搜索 p95 | ≤150 ms | **8.01 ms** | ✅ |
| 首次查询（无缓存） | ≤300 ms 返回 Building | **130 ms** | ✅ |
| 首次查询（有缓存） | ≤300 ms 返回结果 | GUI 重启首查正常；边车直驱首查可因加载竞态先返回 `Building`，随后 `items_changed` 触发重拉，**页面自动刷新** | ✅ |
| 全命中候选截断 | 3000 | **3000**（release 7.89 ms） | ✅ |
| sidecar 体积增量 | ≤64 KB 硬门 | **+171,520 B**（例外接受，另立项优化） | ⚠️ 例外 |

> 门禁：`cargo test --workspace` **919 passed / 0 failed / 16 ignored**（含 3 条性能测试）；fmt / clippy / docscan 全绿。

> **边车回收/重启的刷新保证（v3.18 修复）**：缓存命中时主动发一次 `items_changed(files.results)`；即使首个查询因加载竞态先返回 `Building`，页面也会在缓存就绪后自动重拉，无需用户重新输入。冷启动时通知器尚未安装则为空操作，无副作用。
| v3.22 | 2026-12-13 | **提升(UIPI) 格降级**：该格验收价值是「回落可观测」而非「直连可达」，改按「不承诺直连、以 s.exe 回落承接」，不再列入待测；A-33-08 余 Everything 1.5 与 1.5 命名实例两格，§1/§5/§7.4 同步 |
| v3.23 | 2026-12-13 | **A-33-08 按范围结项（不测其余环境）**：维护者关闭该矩阵余格，仅保留 Win11 × Everything 1.4 默认实例 × 非提升的实测结论；1.5 / 命名实例 / Win10 / 提升(UIPI) 不作覆盖承诺，统一靠回落承接；§1 / §5 / §7.4 口径同步，矩阵退出待测 |
