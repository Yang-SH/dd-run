# dd-run 文件搜索执行方案

> **状态**：生效中 ｜ **版本**：v3.26 ｜ **最后更新**：2026-12-26
> **关联**：[protocol.md](./protocol.md) · [search.md](./search.md) · [search-file-ctrl-f-icons-plan.md](./archive/search-file-ctrl-f-icons-plan.md)

---

## 1. 当前生效结论（权威口径）

- **传输层 = 双通道**：`everything-ipc` crate 为**主通道**（已落地），`es.exe` 为**回落通道**（代码均存在：`search.rs` 中 `everything_available()` 约 :129、`interpret_es_output()` 约 :193、`run_es()` 约 :220、`search_via_es()` 约 :666、`decode_with_codepage()` 约 :294）。**不是 HTTP、不是 TCP 自研**。
- **回落失败不得静默**（2026-09-17 缺陷修复）：`es.exe` **以 `rc≠0`** 退出时（错误只在 stderr，如 `Error 8: Everything IPC not found.`）**不再**被当成「无结果」——`run_es` 带出退出码与 stderr，转 `Err` → 落成可读 `files.error` 项。仅 `rc=0` 且 stdout 为空才视为「无匹配结果」。
- **已落地范围**：P0（占位项专属文案 / guide subtitle 对齐 es.exe 通道）、P1（`more_commands` 三动作 + `host/set_clipboard` + 宿主调用链）、P2（`everything-ipc` 主通道 + `es.exe` 回落）代码均已实施；§6 的页内二次输入 200ms 去抖重拉、`host/open_url` 经 `ShellExecuteW` 打开均已落地（§6.1 的 `f ` 前缀自动进页已于 2026-09-19 移除，见 §6.1 / [§8（归档）](./archive/search-file-history-2026-12-14.md) v3.7）。
- **真机验收**：**A-33-05…A-33-10 两轮验收完成**（首轮 2026-09-15 / 第二轮 2026-09-17 补 `es.exe` 基线与回落分支，结论见 §4）—— **A-33-05 / A-33-06 / A-33-07 / A-33-10 通过**（A-33-05 含 2026-09-16 阈值修订 + 09-17 基线补测；A-33-06 两分支均实测），**A-33-08 已按范围结项（2026-12-13）**：仅 **Win11 × Everything 1.4 默认实例 × 非提升** 一条实测通过；Everything 1.5、1.5 命名实例、Win10、提升(UIPI) 四项**均不作覆盖承诺**，统一以「直连不可用时回落 `es.exe`」承接，环境矩阵不再作为待测任务；其余 A-33-01…A-33-04、A-33-09 已通过或代码已具备。
- **用户承诺口径（2026-09-19 定稿）**：A-33-06 已通过 → A-33 承诺红线**仅剩 A-33-08 的跨环境覆盖**；P2-6“IPC 探活真但查询失败且 es 失败”特殊分支已于 2026-11-27 闭环，不再作为未测项。**`es.exe` 前置表述已解除**（用户决策）：`search.md` 改为「**Everything 在运行即可用，`es.exe` 为可选回落通道**」；A-33-08 未覆盖的环境（提升权限 / 命名实例 / Everything 1.5）以「直连不可用时回落」表述承接，**不作全覆盖承诺**；**2026-12-13 维护者决定不测 Windows 10，承诺覆盖范围为 Win11**（Win10 不否定可用，只是不承诺覆盖）。
- **依赖与超时（唯一正确值，详见 §2）**：`everything-ipc = "=0.1.4"`（`default-features = false`）、`fuzzy-matcher`、`chrono`、`windows-sys 0.61`；**无 `windows 0.62`、无 `reqwest`/`urlencoding`/`tokio`/`async-trait`**；超时统一 `ES_TIMEOUT = 1200ms`（≤ 宿主 `get_items` 2000ms）。
- **进入方式与图标（v3.7，2026-09-19）**：进入文件搜索共**三条**路径——顶层入口项 / 兜底模板 / **面板内 `Ctrl+F` 一键直达**（任意页生效、栈深恒 2、仅 Root 查询带入、扩展不可用给 Toast）；**原「根页 `f ` 前缀自动进页」已移除**（`f ` 回归普通搜索词，见 §6.1 / [§8（归档）](./archive/search-file-history-2026-12-14.md) v3.7）；文件结果图标由「按扩展名的 12 类 glyph」升级为 **Windows Shell 真实图标**（协议零改动走 `IconKind::Path`，落盘缓存 `file-icons/`），抽取失败回落类别 glyph。细则见 **§10**（含 E1/E2 未达标与处置记录）。
- **根页内联文件预览（2026-12-03，2026-12-07 改为混排）**：根页输入任意非空查询，停止输入约 250ms 后复用**同一个**文件搜索客户端查询，结果与命令结果**同榜排序**（最多 10 条，过滤目录行），末尾附「查看更多文件结果」入口（Enter = 带当前查询执行 `Ctrl+F`）。同榜口径：文件行与命令行过同一个 `FuzzyMatcher`（标题 → 拼音 → 副标题路径 → 标签逐层），因此文件名命中可以与命令争排序位；本地模糊未中的文件行（Everything 靠 `ext:`/`dm:` 等语法命中）给地板分保留在列、排在命中之后，不丢行；同分时命令行在前、文件保持扩展返回顺序。有查询时列表**扁平渲染**（不再按 section 分组，行右侧类别徽标标识来源），分组标题只留给空查询的首屏启动器。设置页可关闭；扩展禁用或未信任时静默省略；Everything 不可用时，本地索引可用则照常显示（首次建索引期间暂无文件行，下一次输入恢复）。内联请求在途时 `Ctrl+F` 页面请求延迟补发，不报「扩展忙」。**失败处置（2026-12-07）**：`get_items` 超时（2s）先隔 1.5s 自动补发同一查询**一次**；仍失败则在结果区落一条可点提示行「文件搜索没有响应」（Enter 立即重试，改查询也会重新武装），不再把同一查询静默标记为已查过；进程已挂/崩溃仍走崩溃-桩 + 60s 冷却，不参与重试。该预览不显示目录行、不保证路径型图标（exe/lnk 等）即时为真实图标，完整结果与目录浏览仍以 `Ctrl+F` 文件页为准。**兜底并存（2026-12-14；2026-12-24 文件行改居首）**：当前查询**没有任何命令命中**时，内联文件行排在列首、兜底入口（`fallback_commands` 渲染，按输入形态过滤——`fallback:expr` / `fallback:cmd` 机读标签，口径见 [protocol.md](./protocol.md) §6.2 与 [extensions.md](./extensions.md) §5.3）接在其后——兜底项不参与同榜排序，也不会因为文件结果到达而整段被顶掉；文件行只在**有命令命中**时与命令同榜竞争排序位。文件结果（含文件先到、兜底模板后到）落地后默认选中落在首行文件，`Enter` 直接打开选中的文件，不再被列首的「在文件中搜索 …」截走（2026-12-24 真机反馈「搜索文件时回车应该是打开选中的文件」）；用户挪到兜底行后同查询再刷新文件结果，选中仍按身份留在原行。**兜底去重 + 文件页首屏复用（2026-12-24，同日追加）**：根页已有内联文件行时，兜底集剔除文件搜索兜底入口 `files.search.query`（它与「查看更多文件结果」是同一动作，同屏出现即重复行；无文件行时保留，仍可从兜底入口进文件页）；`set_fallback` 替换兜底集改为按身份保持选中（删行使下标漂移/越界时高亮不跳回首行，身份不在才夹紧）。内联结果落地时同时缓存扩展返回的**完整** `GetItemsResult`（未裁剪、含目录行与 `tags`/`more_commands`）；经「查看更多文件结果」/ 兜底入口 / `Ctrl+F` / 顶层入口进入 `files.results` 且进页查询与缓存查询一致、无在途请求（聚合 / 页请求 / 内联请求 / `inflight`）、未熔断、客户端仍在保活池内时，直接用该副本作为文件页首屏（`PanelState::new + set_passthrough`、`is_loading=false`、保留页内 query），**不发起二次 `get_items`**——避免「带 seed 进页 + 后台重拉」在 `inflight` 占位期间把首屏 `Enter` 判成「扩展忙」而丢弃；pid 仍指向池内同一个 warm 进程，首屏回车/右键立即可用（seeded 进页不产生 E2E「输入→首屏」样本）。缓存随查询变化 / 离开根页 / 失败重试 / 重新显示 / 聚合重启 / 进程驱逐清空；`is_loading` 的占位结果不缓存。其余情况（查询不一致 / 空查询 / 无缓存 / 客户端不在池内）照旧走既有拉取路径。
- **本地索引回落（v3.18，2026-12-04）**：文件搜索扩展内新增只读、范围受限、可落盘缓存的本地索引（2026-12-25 起随扩展并入内置 in-process 模块 `dd_ext::builtins::filesearch`），**仅当 Everything 的 IPC 与 `es.exe` 都不可用时**接管文件搜索。默认根 = 桌面 / 文档 / 下载，深度 4，条目上限 30,000，缓存 60 分钟；可用 `DDRUN_INDEX_*` 环境变量覆盖，`DDRUN_DISABLE_LOCAL_INDEX=1` 关闭。达到条目上限时结果末尾追加 `files.index_truncated` 提示项。Everything 可用时**不读索引、不扫描、排序不变**。细则见 **§11**。
- **目录导航（v3.14，2026-11-22，N12）**：搜索框输入「**存在的目录路径**」（尾部 `\` 可省）→ 返回该目录**直接子项**（纯 `read_dir`，条目上限沿用 `RESULT_LIMIT = 30`；目录子项携带 `dir` 标签[协议零改动，tags 既有字段]）。**目录行 `Enter` 语义由「资源管理器打开」改为「进入该目录浏览」**（宿主把路径写入搜索框补尾 `\` 并按去抖重拉）；「打开目录」语义保留于右键「显示所在目录」（`files.reveal.<pid>`）；文件行 `Enter` 打开行为不变。辅助键位（仅文件搜索页生效）：`Ctrl+Backspace` = 搜索框删除最后一段路径（盘符根 / UNC share 根 / 退无可退 → 清空查询）；`Right` = 选中行名追加进搜索框（目录自动补 `\`；仅在路径浏览形态[查询以分隔符结尾]消费，自由文本态 `Right` 保留输入框光标移动）。`Tab` 保持列表导航、`Backspace` 单键保持输入编辑（批次 4.0 决策不动）；`Ctrl+F` 页与常规 Everything 查询行为零变化。

---

## 2. 传输层与依赖统一口径（取代全部旧追注）

> 本节为全文档**唯一权威口径**，合并原 v3.1「HTTP/TcpStream」、v3.2「es.exe」、v3.3「everything-ipc」三套互相推翻的追注。旧追注正文已删除，仅保留于 [§8（归档）](./archive/search-file-history-2026-12-14.md) 版本演进表。

### 2.1 传输层：双通道

表：双通道角色与实现。

| 通道 | 角色 | 实现 | 状态 |
| --- | --- | --- | --- |
| `everything-ipc` | **主通道** | `EverythingClient::shared()`（WM_COPYDATA / `pipe`，纯 Rust，无 DLL 随包） | ✅ 已落地（P2） |
| `es.exe` | **回落通道** | `run_es()` 启动 `es.exe -json -n <limit> -size -dm -attributes <q>`，按系统 OEM 代码页（中文 Windows = 936/GBK）经 `MultiByteToWideChar`/`GetConsoleOutputCP` 解码 | ✅ 已落地（v0.1 起，P2 降级为回落） |

- 探测 `everything_available()`：主通道走 `EverythingClient::is_ipc_available() && is_db_loaded()`；回落走 `es.exe -get-everything-version`。
- 主通道优先，失败时**可观测地回落** `run_es`；连续失败超阈值后释放 `Arc` 触发重建，使通道能从回落态恢复到 IPC（见 [§7.4（归档）](./archive/search-file-history-2026-12-14.md) A-33-10）。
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

### 2.4 评分与排序口径（2026-12-26，[排序方案（归档）](./archive/search-ranking-plan-2026-12-26.md)）

- **评分 needle（仅 Everything 通道）**：`score_needle(query)` 按空白切 token，丢弃形如 `[a-z]+:`（ASCII 大小写不敏感、紧跟冒号）的 Everything 语法 token（`ext:` / `path:` / `dm:` / `folder:` / `regex:` 等），其余 token 保序以单空格连接后再参与文件名/路径模糊评分。**豁免**：冒号前是单个 ASCII 字母且冒号后紧跟 `\` 或 `/`（盘符路径 `C:\…`、`D:/x`）、或冒号后紧跟 `//`（URL）的 token 原样保留。剥离后为空（纯语法查询如 `ext:pdf`、`dm:today`）→ 全部 0 分，稳定排序保持 **Everything 当前返回序**（取决于 Everything 自身排序设置，不保证 mtime 降序）。本地索引分支**不剥离**，仍按原始查询评分。
- **单条评分**：`norm(文件名) × 1.0 + norm(全路径) × 0.3 + 近因（0.1，修改时间在最近 7 天内）`；`norm(skim) = max(skim, 0) / 1000`，**不再截顶到 1.0**、总分**不再 clamp**（强命中保留区分度，近因加分不会被截顶吞掉）。
- **排序比较器（Everything 与本地索引共用 `sort_scored`）**：`score` 降序 → 同分时目录优先（`is_dir`，仅对正分项、不跨分；全员 0 分如纯语法查询保持输入序）→ 保持输入序（稳定排序：Everything 返回序 / 本地索引候选序）。
- **宿主侧排序**（根页命令/内联文件合榜）：稳定身份键（应用 `app:{标题}` / 文件 `file:{完整路径}` / 其余 `ext_id␟id`）、有界加性使用加成（`8·ln(1+count)` + 近 7 天 `+5`，搜索态封顶 24、空查询不封顶）、精确标题锚定、空查询置顶/最近文件保护区间与确定性来源序，详见 [`search.md`](./search.md) §3 / §6 与 CHANGELOG。

---

## 3. 已落地能力范围（P0/P1/P2 摘要）

- **P0（✅ 已实施）**：占位项专属文案（`files.hint`/`files.guide`/`files.error`）；`files.guide` subtitle 与模块注释对齐 es.exe 通道。
- **P1（✅ 已实施）**：每结果注册同一 `PATH_INDEX` pid，生成三动作——默认打开 / 显示所在目录（`explorer /select` + `raw_arg`）/ 复制路径（`host/set_clipboard`）；`spec().capabilities` 同时声明 `host/set_clipboard`（原随包 sidecar 清单亦同，清单已随并入内置退役）；宿主已渲染 `more_commands` 并发送 `sender=context_menu` 的 `invoke`（L2 NDJSON 冒烟通过）。
- **P2（✅ 代码已实施）**：`everything-ipc` 主通道 + `es.exe` 回落；L2 冒烟已验证 IPC 主通道真机返回真实结果。**真机验收 A-33-05…A-33-10 首轮已完成（2026-09-15，见 §4）**。
- **宿主侧（✅ 已落地）**：§6 页内二次输入 200ms 去抖重拉（`PAGE_QUERY_DEBOUNCE`，定义于 `refresh.rs` :13；调用点 = `refresh.rs` 的 `schedule_page_query_debounce`）、`host/open_url` 经 `ShellExecuteW(verb="open")` 打开（P1.5 修复，与 P2 互不依赖）。

---

## 4. 真机验收：A-33-05/06/07/08/10（两轮完成，2026-09-15 / 09-17）

> **状态：两轮真机验收完成，除 A-33-08 的跨环境矩阵外均已通过**。逐项实测、耗时分解、复现命令与未闭环项见 **[文件搜索 P2 真机验收报告](./archive/search-file-p2-acceptance-2026-09-15.md)**（本节只留结论，细节不重复）。A-33-01…A-33-04、A-33-09 已通过或代码已具备。
> ⚠️ **红线（收窄后）**：A-33-06 已于 2026-09-17 两分支实测通过，A-33 承诺红线**仅剩 A-33-08**（环境矩阵未覆盖）；P2-6 特殊失败分支已于 2026-11-27 闭环。`es.exe` 前置表述**已于 2026-09-19 解除**（见 §1 与 [§8（归档）](./archive/search-file-history-2026-12-14.md) v3.8）。

表：两轮真机验收结论（环境：Windows 11 (26200) + Everything 1.4.1.1032；**首轮 `es.exe` 缺失，第二轮已装 ES 1.1.0.37**；第二轮产物 `sha256 ea2faf23…4aab6`）。

| 编号 | 结论 | 关键实测 |
| --- | --- | --- |
| A-33-05 | ✅ **通过**（09-17 两半均达标） | IPC 1000 次 p50 **24.156 ms**／p95 **28.300 ms**（对 < 30／< 50）；**`run_es` 基线 p95 324.213 ms → 降幅 91.27 %**（≥ 50 %）。**扩展自身成本 ≲ 1 ms**，耗时几乎全在 IPC 查询往返（＝ Everything 引擎地板）。首轮数据（p50 26.87／p95 31.49）留报告 §4.1 |
| A-33-06 | ✅ **通过**（09-17 两分支实测） | ① 两者均不可用 → **20/20 引导项**（p50 0.143 ms、max 760 ms ≤ 2000 ms）；② IPC 不可用但 es 可用 → **3/3 回落 `es.exe` 且返回 30 条真实结果**（通道 `ipc->es`，total 225–282 ms） |
| A-33-07 | ✅ **通过** | 1000 次查询无崩溃/无异常；RSS 稳态增长 **+5.86 %**（< 10 %）且序列震荡非单调；线程恒 5、句柄恒 159 |
| A-33-08 | ⛔ **已按范围结项（2026-12-13）** | 实测仅 Win11 × 1.4 × 非提升 × 默认实例；1.5 / 命名实例 / Win10 / 提升(UIPI) 不作覆盖承诺，按回落承接（矩阵不再作为待测任务） |
| A-33-10 | ✅ **通过** | 三轮注入均恢复，**09-17 起恢复判据为「通道回到 `ipc`」**：轮次 3 第 **8** 次查询／**15.16 s**（期间 3 次 `ipc->es` 回落 → 释放 client → 重建）；长驻进程未停留回落态 |

✅ *A-33-03 的 `%` / `#` 实际打开验证——**用户真机批量走查通过（2026-10-07，「真机走查基本无问题」批量确认口径，非逐腿判据记录，发现问题单项重开）**。A-33-09 已并入 CI 门禁；A-33-01…A-33-04 见 [§7.4（归档）](./archive/search-file-history-2026-12-14.md) 表。*

**2026-09-16 阈值修订**：A-33-05 的 p50/p95 门禁**经用户决策修订**为 p50 < 30 ms、p95 < 50 ms（原 < 10 ms / < 30 ms 经实测**低于 Everything 引擎地板 11–25 ms**，不可达）；修订依据、复测数据与判定变更见[验收报告](./archive/search-file-p2-acceptance-2026-09-15.md) **§4.1.1**。**这是验收标准的正式修订（记入 [§8（归档）](./archive/search-file-history-2026-12-14.md) 版本演进 v3.4），不是静默通过**——原标准下的 ❌ 判定保留在报告 §4.1。

**2026-09-17 第二轮（补 `es.exe`）**：装 ES 1.1.0.37 后补跑 `bench` / `fault` —— A-33-05 基线半（降幅 91.27 %）、A-33-06 回落半（3/3 返回真实结果）均达标，**A-33-05 / A-33-06 由「部分」改判「通过」**；同时修掉一个**产品缺陷**：`es.exe` 失败（`rc≠0`，错误仅在 stderr）此前被静默当成「无结果」，现转为可读 `files.error` 项（报告 §4.2.1）。**A-33-10 的恢复判据改为通道级**（旧「有响应」判据会把 es 回落误判为恢复）。

---

> 历史计划全文（Provider 路线、时间线、任务分解、D0–D6 清单、T-01…T-25、旧验证基准）已逐字迁入 [`docs/archive/search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)；**现行口径以 §2 为准**。

## 5. 历史计划：Provider 路线 / 时间线 / 任务分解（v0.1 基线，已被 §2 取代）

### 5.1 Provider 优先级与演进路线（已归档）

### 5.2 时间线（5~6 天，历史计划）（已归档）

### 5.3 详细任务分解（历史计划，冲突处见 §2）（已归档）

### 5.4 每日验收清单 D0–D6（历史）（已归档）

### 5.5 AI Agent 原子任务分解 T-01…T-25（历史计划）（已归档）

### 5.6 验证标准与测试规则（历史判定基准）（已归档）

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
- [x] **回归**：5 扩展 `pages: None` 仍 `-32005`；`cargo test -p dd-ext` 全过。2026-09-08 实证 `cargo test --workspace` **全绿**。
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
2. **client 必须可失效重建**：`dd-ext` 内置模块 `builtins::filesearch`（in-process，原 `dd-ext-search` sidecar 已退役）随宿主进程长驻，Everything 重启后静态持有的 client 会永久失效 → 用 `shared()` 的 `Arc` 语义（全部引用释放后自动重建）+ 探活重建阈值，禁止自建全局 `LazyLock`。
3. **依赖形态**：crate 依赖写在 `[target.'cfg(windows)'.dependencies]`，为读取 FILETIME 复用既有 **`windows-sys 0.61`**；**不引入 `windows 0.62`**（原文档此条为误写，已更正，见 §2.2）。
4. **默认 feature 须关闭**：`default-features = false`，否则可能拉入 `tokio`/`folder`/`pe`，与「禁止异步运行时」冲突。

> 评审结论、分阶段步骤、测试流程、量化验收与不通过处理均已落地，过程见 [`docs/archive/search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)；**现行约束看 §7.0，缺陷修复看 §7.6**。

### 7.1 评审结论与范围（已归档）

### 7.2 分阶段实施步骤（已归档）

### 7.3 严格测试流程（已归档）

### 7.4 可量化验收标准（已归档）

### 7.5 不通过处理（已归档）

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

**验证**：`fmt`/`clippy -- -D warnings`/workspace 测试全绿；宿主 8 条单测（真实文件系统夹具：`report%20final.txt` 与 `report final.txt` 同目录，断言前者优先）+ 扩展 4 条（`path_to_file_url` 本地/CJK/`%`/`#`/UNC）。✅ A-33-03 的 `%`/`#` 实际打开已于 2026-10-07 用户批量走查收口（验收报告 [§5（归档）](./archive/search-file-history-2026-12-14.md) #5）。

> ECP 对标核实（`lin-ycv/EverythingCommandPalette`）为调研记录，见 [`docs/archive/search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)。

### 7.7 对标核实：lin-ycv/EverythingCommandPalette（ECP）

> 版本演进追注与事实修正对照表属发版史，见 [`docs/archive/search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)；发版口径以 [`CHANGELOG.md`](../CHANGELOG.md) 为准。

## 8. 版本演进（v3.1 / v3.2 / v3.3 追注合并）

## 9. 事实修正对照表（pct_encode / score_and_sort / 行号等）

## 10. v3.6：`Ctrl+F` 一键直达 + Shell 真实文件图标（2026-09-19 落地）

> 决策与验收清单的完整版见专题方案 [`search-file-ctrl-f-icons-plan.md`](./archive/search-file-ctrl-f-icons-plan.md)；本节是**生效口径**。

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
- **可观测性**：`get_items` 计时日志新增 `icon={:.2}ms`（结果项构造期，含取图）；`score_ms` 自 v3.6 起**不含**构造期。`TIMING_RE` 将 `icon=` 设为**可选段**（旧日志仍可解析；原 Python 验收脚本已于 2026-12-25 退役）。v3.18 起本地索引分支记 `channel=local`（`files.guide` 仍 `channel=none`、`query_ms=0`），日志前缀沿用 `dd-ext-filesearch`。

> 真机实测、E1/E2 处置过程、零依赖 PNG 编码器与 E2E 首屏插桩细节见 [`docs/archive/search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)；**现行口径看 §10.1 / §10.2 / §10.8**。

### 10.3 真机实测（2026-09-19，release sidecar 直驱）（已归档）

### 10.4 未达标项与处置选项（**E1 / E2 均已处置达标**）（已归档）

### 10.5 E1 处置落地：图标分层（同步 / 后台）+ 自动刷新（2026-09-19）（已归档）

### 10.6 E2 处置落地：零依赖 PNG 编码器（2026-09-19）（已归档）

### 10.7 端到端感知指标插桩：E2E 首屏计时（2026-09-19；采样收口 2026-10-07）（已归档）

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

**门禁**：`dd-ext --lib` **全绿（3 ignored）**（+3：取图模式判据、缓存版本位、`ensure_com` 幂等）；`clippy -p dd-ext --all-targets -- -D warnings` 零告警；`rustfmt --check` 对改动文件零差异。

**已知边界**：① 旧目录 `file-icons/` 不自动删除（不再被读取、也不会增长，可手删）；② 只重打 sidecar 即生效，但 sidecar 二进制哈希变化会让 `%APPDATA%\dd-run\trust.json` 的 `exe_sha256` 失效 → 首启需再点一次 Allow；③ 根页仍不吃 `files.results` 的 `items_changed`（§11 既有口径），升级后**首个**含 `.exe` 的查询在根页可能先 glyph，第二次输入起正常。

---

## 11. 本地索引回落（v3.18，2026-12-04；v3.19，2026-12-08 增索引范围；v3.20，2026-12-09 增 Everything 开关）

> **决策与任务来源**：[file-search-local-index-plan-2026-12-03.md](./archive/file-search-local-index-plan-2026-12-03.md) v0.4 · [file-search-local-index-implementation-2026-12-04.md](./archive/file-search-local-index-implementation-2026-12-04.md) · 后端开关：[file-search-everything-switch-plan-2026-12-07.md](./archive/file-search-everything-switch-plan-2026-12-07.md)。本节为**生效口径**；状态机与边界以本节为准。

### 11.1 定位与生效条件

- 本地索引是 **Everything 的回落**：`everything-available()` 为真（IPC 或 `es.exe` 任一可用）时**完全不读索引、不扫描、不改变既有排序与通道**；仅在不可用时接管 `files.results` 与根页内联文件分组。
- **两种「不可用」**：① 环境里没有可用的 Everything（未安装 / 未运行 / 两通道都探不通）；② 用户在「设置 → 搜索」关掉「Everything 搜索」——宿主注入 `DDRUN_DISABLE_EVERYTHING=1`，`everything_available()` 顶部闸门直接返回 `false`（不探测、不缓存、不调 IPC/es）。两者对下游完全等价，`search` / 根页内联 / 构建取消探针共用这一个闸门。
- 实现为 `dd-ext` 内置模块 `builtins::filesearch::search_index`（2026-12-25 由原 `dd-ext-search` sidecar 迁入，原「不进 dd-ext lib、不增大宿主 exe」取舍随之失效）；零协议方法 / 字段 / 错误码改动，零清单与能力声明改动，零新增第三方依赖。
- 运行期：扩展启动（宿主聚合线程在启动/配置变化时调用 `warm_start()`，幂等）即预热（先探活 Everything，可用则 `Deferred`；不可用再加载缓存或扫描）。索引构建与缓存读写只发生在 loader / 扫描线程；`search` / `status` 在主线程只读内存。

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
- 结果复用与 Everything 通道**同一个 `score()` 与 `sort_scored()`**（2026-12-26 起本地索引分支传**原始查询**，不剥离 `ext:`/`path:` 等语法 token；评分不截顶、排序口径见 §2.4）与 `to_command_item()`，最多 30 条文件项，路径注册与右键 reveal / copy 行为不变。
- 达条目上限时，在文件项之后追加 `files.index_truncated`（不计入 30 条上限）：title「本地索引已达条目上限」、subtitle 含当前上限；`Invoke` 弹 Toast 提示用 `DDRUN_INDEX_MAX_ENTRIES` 调大后重启。宿主根页内联会静默过滤该提示项（只保留 `files.open.*`）。
- 回落只做普通关键词匹配，不识别 `ext:` / `path:` / 通配符 / 正则，不做父目录路径匹配与拼音。

### 11.6 环境变量

表：本地索引环境变量（2026-12-25 起文件搜索为内置 in-process 扩展：宿主经内存覆盖表下发配置，覆盖表优先于进程环境变量；进程环境变量仍作独立运行 / `dd-run-cli --conformance` 兜底。设置页保存后经重聚合即时生效，无需重启）。

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `DDRUN_DISABLE_LOCAL_INDEX` / `DD_EXT_CFG_INDEX_DISABLE` | 未设 | 置 `1` 关闭本地索引，回到旧引导项行为 |
| `DDRUN_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_SCOPE` | 未设（旧语义） | `default` / `home` / `all_fixed` / `custom`；大小写与首尾空白不敏感，未识别值按旧语义（只用 `INDEX_ROOTS` 或默认三根，不加系统目录排除） |
| `DDRUN_INDEX_ROOTS` / `DD_EXT_CFG_INDEX_ROOTS` | 桌面 / 文档 / 下载 | `;` 分隔；仅展开 `~/`；拒绝 UNC 与相对路径。`custom` 档才作为根集合，`all_fixed` / `home` 档忽略 |
| `DDRUN_INDEX_DEPTH` / `DD_EXT_CFG_INDEX_DEPTH` | 4 | 钳制 1–16 |
| `DDRUN_INDEX_MAX_ENTRIES` / `DD_EXT_CFG_INDEX_MAX_ENTRIES` | 30000 | 钳制 1,000–200,000 |
| `DDRUN_INDEX_REFRESH_MINUTES` / `DD_EXT_CFG_INDEX_REFRESH_MINUTES` | 60 | 钳制 5–10,080 |
| `DDRUN_INDEX_EXCLUDE` / `DD_EXT_CFG_INDEX_EXCLUDE` | 默认表 | `;` 分隔目录名，最多 32 项、每项 ≤64 字符；`none` 表示不排除 |
| `DDRUN_DISABLE_EVERYTHING` | 未设 | 置 `1`（也接受 `true`/`yes`/`on`）跳过 Everything 全部探活与查询，直接走内置索引。**宿主总是显式下发 `0`/`1`**（in-process 经内存覆盖表；设置页「Everything 搜索」为唯一事实源）；仅在命令行/CI 直接跑 `dd-run-cli --conformance` 或单测时由进程环境独立控制 |

> `DD_EXT_CFG_INDEX_*` 为宿主预留通道，优先级高于 `DDRUN_INDEX_*`。**2026-12-08 起宿主按下发范围写 `INDEX_SCOPE`**（默认 `default`），因此显式设置过 `DDRUN_INDEX_ROOTS` 的高级用户升级后会被默认档覆盖——需在设置页改用「自定义」录入同一批目录（口径见 [file-search-index-scope-plan-2026-12-08.md](./archive/file-search-index-scope-plan-2026-12-08.md) §3.8）。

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
| P2 接线 | `search.rs` 模式注入、空查询副标题、本地结果渲染、截断提示、回落矩阵、计时 `channel=local` | `dd-ext`（`builtins::filesearch`）lib 单测全绿 |
| 宿主测试 | 根页内联过滤 `files.index_truncated` | `cargo test -p dd-gui inline_items` 5/0/0 |
| 全量 | `cargo test --workspace` | **917/0/13**（T0 基线 827） |
| 工具口径 | conformance / fault 注入 `DDRUN_DISABLE_LOCAL_INDEX=1`，保持「无 Everything → 空页 / guide」观察口径 | 通过（本机 mingw 空格路径阻塞，MSVC 等效验证） |
| 真机矩阵（T13） | 隔离 APPDATA / 当前 release 产物 15 腿：Everything 运行态零回归、无缓存写入、目录导航、右键菜单、真实图标、根页内联；退出态骨架 / 缓存命中与重建 / 中文多词 / 30 条上限 / 受限根 / 禁用引导 / 3 万截断 / 特殊文件名 | **15/15 通过**：腿 14 复测发现边车重生时首请求可能先于缓存加载返回 `Building`，缓存命中路径补 `notify_page()` 后页面自动刷新（新增回归测试） |
| 体积 | 历史记录：sidecar `dd-ext-search.exe` ≈848 KB → ≈1,016 KB | ⚠️ 例外接受（已随 sidecar 退役失效；2026-12-25 并入内置 in-process，不再单独计量） |

> 测试确定性：单测只使用注入临时根与显式路径，不读真实桌面 / 文档 / 下载，不依赖本机 Everything / `es.exe`，不写真实 APPDATA。

### 11.10 性能实测（T14，2026-12-04）

> 口径：`perf_` 系列为 `#[ignore]` 测试，默认不进 CI；release 合成 3 万条 + 真机 30,010 文件扫描。命令：`cargo test --release -p dd-ext --lib perf_ -- --ignored --nocapture`（2026-12-25 文件搜索并入 `dd-ext` 内置模块后的命令；原 `-p dd-ext-search` 已失效）。

| 指标 | 目标 | 实测 | 结论 |
| --- | ---: | ---: | --- |
| 3 万条扫描（SSD，深度 4） | ≤5 s | **55 ms**（30,010 文件，`truncated=true`） | ✅ |
| 索引内存（3 万条，稳态增量） | ≤8 MB | **6.22 MB**（稳态 16.88 − 基线 10.66；峰值 31.36 MB 含扫描/排序瞬时） | ✅（稳态） |
| 缓存加载（3 万条） | ≤100 ms | **6.78 ms**（release 合成，缓存约 2 MB） | ✅ |
| 缓存写入（3 万条） | ≤100 ms | **22.03 ms**（release 合成） | ✅ |
| 本地搜索 p50（3 字符） | ≤50 ms | **6.34 ms** | ✅ |
| 本地搜索 p95 | ≤150 ms | **8.01 ms** | ✅ |
| 首次查询（无缓存） | ≤300 ms 返回 Building | **130 ms** | ✅ |
| 首次查询（有缓存） | ≤300 ms 返回结果 | GUI 重启首查正常；边车直驱首查可因加载竞态先返回 `Building`，随后 `items_changed` 触发重拉，**页面自动刷新** | ✅ |
| 全命中候选截断 | 3000 | **3000**（release 7.89 ms） | ✅ |
| sidecar 体积增量 | ≤64 KB 硬门 | 已随 sidecar 退役（2026-12-25 并入内置 in-process） | 关闭 |

> 门禁：`cargo test --workspace` **全绿（16 ignored）**（含 3 条性能测试）；fmt / clippy / docscan 全绿。

> **边车回收/重启的刷新保证（v3.18 修复）**：缓存命中时主动发一次 `items_changed(files.results)`；即使首个查询因加载竞态先返回 `Building`，页面也会在缓存就绪后自动重拉，无需用户重新输入。冷启动时通知器尚未安装则为空操作，无副作用。
| v3.22 | 2026-12-13 | **提升(UIPI) 格降级**：该格验收价值是「回落可观测」而非「直连可达」，改按「不承诺直连、以 `es.exe` 回落承接」，不再列入待测；A-33-08 余 Everything 1.5 与 1.5 命名实例两格，§1/[§5（归档）](./archive/search-file-history-2026-12-14.md)/[§7.4（归档）](./archive/search-file-history-2026-12-14.md) 同步 |
| v3.23 | 2026-12-13 | **A-33-08 按范围结项（不测其余环境）**：维护者关闭该矩阵余格，仅保留 Win11 × Everything 1.4 默认实例 × 非提升的实测结论；1.5 / 命名实例 / Win10 / 提升(UIPI) 不作覆盖承诺，统一靠回落承接；§1 / [§5（归档）](./archive/search-file-history-2026-12-14.md) / [§7.4（归档）](./archive/search-file-history-2026-12-14.md) 口径同步，矩阵退出待测 |
| v3.24 | 2026-12-14 | **根页兜底入口与内联文件行并存**：无命令命中时兜底项不再被内联文件结果顶掉——兜底模式判据不计内联行（`has_regular_match` / `is_fallback_mode`），可见序 = 兜底项 + 文件行（§1 内联预览、[search.md](./search.md) §2 同步） |
| v3.25 | 2026-12-24 | **兜底模式下内联文件行居首**：无命令命中时可见序改为「文件行 + 兜底项」——文件结果首次到达（或兜底模板后到）时默认选中落在首行文件，`Enter` 直接打开选中的文件；用户挪到兜底行后再刷新文件结果仍按身份保选中（§1 内联预览、[search.md](./search.md) §2 同步） |
| v3.26 | 2026-12-24 | **兜底入口去重 + 文件页首屏复用内联结果**：有内联文件行时兜底集剔除 `files.search.query`（与「查看更多文件结果」重复，无文件行时保留），`set_fallback` 改为按身份保持选中；内联结果落地即缓存完整 `GetItemsResult`（含目录行），同查询进文件页直接用缓存落地首屏、不再发二次 `get_items`（不占 `inflight`，回车立即可用；查询不一致/无缓存/客户端不在池内回退既有拉取）（§1 内联预览、[search.md](./search.md) §2 同步） |
