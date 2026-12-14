---
title: "ALTRun 文件搜索技术报告"
subtitle: "基于源码的文件搜索机制完整剖析（Everything IPC + 内置索引双数据源）"
author: "源码分析报告"
date: "2026-12-03"
lang: zh-CN
---

# 0. 摘要

ALTRun（zhugecaomao/ALTRun，AutoHotkey v2 编写的 Windows 启动器，版本 `2026.12.02.9`）的文件搜索是一个**双数据源、单入口、多触发方式**的子系统：

- **入口统一**：所有文件搜索请求最终汇聚到 `FileSearchProvider.Query(term, limit, preferPrefix, scope)`。
- **数据源自动切换**：Everything 正在运行时，通过其公开 IPC 接口（`WM_COPYDATA` + `EVERYTHING_IPC_COPYDATA_QUERY2W`）直接查询**全盘**，不需要 `Everything64.dll` 或 `es.exe`；否则使用内置索引 `FileIndex`，仅覆盖用户配置的 `ScopeFolders`（默认桌面 / 文档 / 下载，深度 4，最多 30000 项）。
- **索引完全自研**：显式栈扫描、按 15 ms 时间片后台执行、自定义紧凑内存布局（3 万项约 4.7 MB）、二进制缓存、`ReadDirectoryChangesW` 目录监视 + 定时兜底刷新、拼音首字母 / 全拼匹配。
- **评分统一**：无论数据源，结果都按"文件名匹配程度"重新打分（100 / 90 / 80 / 60 四档 + 长度惩罚），文件夹在平局时优先，Everything 的"按修改时间"顺序只作为取数依据，不作为最终排序。

本报告基于仓库 `main` 分支提交 `9797dcb5`（2026-12-03）逐文件阅读得出，所有结论均标注源码位置（`文件:行号`），未做任何推测性描述。

# 1. 项目与代码地图

## 1.1 ALTRun 是什么

ALTRun 是用 AutoHotkey v2 编写的 Windows 快速启动器（Alfred / PowerToys Run / Flow Launcher 同类）。整体采用 **Provider 架构**：每个功能（应用、命令、文件、剪贴板、计算器……）是一个只含静态方法的类，由 `ProviderRegistry` 注册、初始化并统一调度（`Src/Core/ProviderRegistry.ahk:1-30`）。

文件搜索在其中是一个普通 Provider（`Id = "FileSearch"`），但由于它承担了"浏览文件夹""最近文件""转交 Everything"等职责，代码量与复杂度远超其他 Provider。

## 1.2 文件搜索相关文件清单

| 文件 | 行数 | 职责 |
|:---------------------------|-----:|:------------------------------------------|
| `Src/Providers/FileSearchProvider.ahk` | 598 | 文件搜索 Provider：关键字路由、文件类型筛选、路径浏览、最近文件、Everything 取数策略、兜底转交 |
| `Src/Core/FileIndex.ahk` | 619 | 内置索引：后台扫描、紧凑存储、查找算法、拼音、二进制缓存、目录监视与刷新 |
| `Lib/Everything.ahk` | 128 | Everything IPC 客户端：检测、发送 `QUERY2W`、等待回复、解析 `LIST2` |
| `Src/Core/FuzzyMatcher.ahk` | 403 | 通用模糊匹配评分（文本 / 词首字母 / 子序列 / 拼音）、`TopIndexes` 取 Top-N、高亮区间 |
| `Src/Core/SearchQuery.ahk` | 102 | 搜索框文本解析：关键字 / 剩余文本 / 前缀 |
| `Src/Core/ProviderRegistry.ahk` | 276 | 所有 Provider 的注册、并发搜索、合并、去重、排序、限量 |
| `Src/UI/SearchSession.ahk` | 237 | 搜索窗口状态机；`SearchRequest` 带代数（gen）防止过期结果覆盖 |
| `Src/UI/SearchWindow.ahk` | 1453 | 窗口 UI；文件搜索模式（空格前缀）的进入与退出；输入防抖 |
| `Lib/FolderWatcher.ahk` | 160 | `ReadDirectoryChangesW` 异步目录监视 |
| `Lib/WindowsRecent.ahk` | 69 | 读取 Windows "最近使用的项目" |
| `Lib/Util.ahk`（`Pinyin` 类） | 715-886 | 拼音首字母、全拼拼写与正则匹配 |
| `Src/Core/BackgroundWork.ahk` | 19 | "搜索窗口打开时后台任务暂停"的开关 |
| `Src/Core/AppSettings.ahk` | 572-577, 758-787 | `Features.FileSearch` 数值范围校验与默认值 |

## 1.3 两种数据源的关系

```text
输入文本
   │
   ▼
FileSearchProvider.Query
   │  UseEverything && Everything.IsRunning()
   ├─── 是 ──▶ Lib/Everything.ahk (IPC)        全盘 / 实时 / Everything 自身处理 16–22 ms 每次查询
   │                        │
   └─── 否 ──▶ Src/Core/FileIndex.ahk          ScopeFolders / 后台扫描 / 缓存
                            │
                            ▼
              统一按文件名重打分 → Top-N
```

切换是**运行时逐次判定**的（`FileSearchProvider.ahk:426`），不是启动时固定：Everything 中途关闭后下一次搜索自动落到内置索引；`FileIndex.Start()` 在启动时若发现 Everything 在运行，会把内置索引标记为 `Deferred`（不读缓存、不扫描），直到真正需要时再 `EnsureLoaded()`（`FileIndex.ahk:57-67, 147-150`）。

# 2. 端到端调用链

## 2.1 一次按键的完整时序

| 步骤 | 组件 / 方法 | 做了什么 | 位置 |
|----:|:---------------------|:--------------------------------------------|:------------------|
| 1 | `SearchWindow._OnInputChange` | 输入框 `EN_CHANGE` 触发；`SetTimer(_searchTimer, -1)` 一次性定时器合并连续按键，只搜最后一次 | `SearchWindow.ahk:613-630` |
| 2 | `SearchWindow._RunSearch` | `request := Session.StartSearch(text)`，`SearchGen++`（代数） | `:634-643` |
| 3 | `SearchRequest.Run` | `FileMode ? ProviderRegistry.SearchOnly(FileSearchProvider, text) : ProviderRegistry.Search(text)` | `SearchSession.ahk:232-236` |
| 4 | `ProviderRegistry.Search` | 遍历所有启用的 Provider 逐个 `Search(query)` 并计时；`Knowledge.Boost` → `_KeepExclusive` → `SortByScore` → `_Dedupe` → `ResultLimit` | `ProviderRegistry.ahk:147-182` |
| 5 | `FileSearchProvider.Search` | 依次判定：路径浏览？`'` 前缀？文件 / 文件夹 / 最近关键字？类型筛选？前缀提示？默认结果？ | `FileSearchProvider.ahk:43-63` |
| 6 | `FileSearchProvider.Query` | Everything 在运行 → `Everything.Query` → `NameScore` 重打分 → `_Best`；否则 `FileIndex.Search` → 过滤 → `_Best` | `:422-464` |
| 7 | `SearchWindow.SetResults` | `Critical` 段内替换列表、重排窗口高度；**只有 `Session.IsCurrent(request)` 为真才会执行到这里** | `:647-657, 641` |
| 8 | 界面 | `_Repaint`；30 ms 后 `_AfterResults` 复查行数与窗口高度是否一致 | `:653-680` |

**过期结果保护**：`SearchSession.StartSearch` 每次递增 `SearchGen`，`_RunSearch` 在拿到结果后检查 `Session.IsCurrent(request)`（代数一致）才调用 `SetResults`。慢搜索（如 Everything 忙）完成时若用户已继续输入，结果直接丢弃（`SearchWindow.ahk:641`）。

## 2.2 搜索模式与进入方式

| 方式 | 触发 | 代码路径 | 结果范围 |
|:---------|:--------------------|:--------------------------------------------------|:--------------|
| 文件搜索模式 | 空搜索框（或光标在行首）按 `空格`（`SpacePrefix=1`）；已输入时把光标移到最前再按空格；窗口弹出过程中直接打出以空格开头的文字 | **按键层拦截**：`SearchKeys` 在 `WM_KEYDOWN` 阶段截获 `0x20`，`_CanEnterFileMode()` 通过则 `_SetFileMode(true)` 并吞掉该按键（空格不会进入输入框）（`SearchKeys.ahk:144-163`）；**预输入层**：`_ApplyTypeAhead` 对以空格开头的预输入文本同样处理（`SearchWindow.ahk:237-245`）。`_CanEnterFileMode` 条件：results 模式、未在文件模式、输入为空或光标在行首、设置开启、Provider 启用（`SearchWindow.ahk:945-948`）；`_SetFileMode` 置位、更新灰色提示 "搜索文件..." 并立即 `_RunSearch`（`:950-954`）。**退出**：输入框为空或光标在行首时按 `Backspace` → `_SetFileMode(false)`（`SearchKeys.ahk:249-253`）；恢复的上次搜索被覆盖输入时也退出（`SearchSession.ahk:76-84`） | 仅文件 / 文件夹（`SearchOnly`） |
| 引号前缀 | 输入以 `'` 开头（`QuotePrefix=1`） | `FileSearchProvider.Search` 第一分支 `MatchPrefix("'")`（`:48`） | 仅文件 / 文件夹，Exclusive |
| 文件关键字 | `open ` / `find ` / `file `（`Keywords`） | `MatchKeyword(options["Keywords"])`（`:51`） | 文件 + 文件夹 |
| 文件夹关键字 | `folder `（`FolderKeywords`） | `:53` | 仅文件夹 |
| 最近文件 | `recent `（`RecentKeywords`） | `:55` → `RecentResults` | Windows 最近项目，不依赖索引 |
| 类型筛选 | `doc ` / `pic ` / `video ` / `audio ` / `zip ` / `exe ` / `cad ` | `MatchType` → `_KeywordResults(..., filter, ...)` | 仅指定扩展名 |
| 普通搜索混入 | 设置 `InDefaultResults=1` 且长度 ≥ `MinQueryLength` | `_DefaultResults`（`:60-61, 407`） | 最多 `DefaultResultsLimit` 条，分数压到 ≈40 以下 |
| 路径浏览 | 输入 `C:\`、`D:\Projects\rep`、`\\server\share\`、`~\`、`%OneDrive%\` | `BrowsePath` 优先级最高（`:46`） | 该文件夹内容（文件夹在前）+ 子文件夹匹配 |

**关键字必须跟空格才进入排他模式**：只输入 `folder` 时 `HasRest=false`，返回一行提示（分数 `KeywordHintScore=70`），名字以该词开头的应用/命令仍排在前面；关键字未输完整（≥3 字母，如 `fol`）时提示分数降为 `KeywordPrefixHintScore=20` 排在末尾（`FileSearchProvider.ahk:65-82`；`ResultItem.ahk:43-45`）。在提示上按 Enter/Tab 补全为 `关键字 + 空格`。

## 2.3 结果合并规则（ProviderRegistry）

`ProviderRegistry.Search`（`ProviderRegistry.ahk:147-182`）对所有 Provider 的结果依次执行：

1. **使用频次加权** `Knowledge.Boost(query, uid)`：`8·ln(1+选中次数)`，7 天内选过再 `+5`，另按查询前缀匹配加成（`Knowledge.ahk:264-276`）。
2. **排他过滤** `_KeepExclusive`：只要存在任意 `Exclusive` 结果，就只保留 Exclusive 的（`:256-262`）。文件关键字 / `'` / 空格模式都走这条路。
3. **排序** `SortByScore`：分数格式化为 6 位小数并减去 `index×0.00001`，再用 `Sort(lines, "N R")` 数值降序，实现"高分优先、平局保持注册顺序"（`:233-243`）。
4. **去重** `_Dedupe`：按 `Uid` 去重，文件项的 Uid 为 `"file:" + 小写完整路径`（`FileSearchProvider.ahk:514`）。
5. **限量** `ResultLimit`：普通搜索 50 条；若结果**全部**是 FileSearch 的 Exclusive 项，则 `Max(50, FileSearch.MaxResults + 1)`，`+1` 是给兜底行留位（`:247-254`）。

# 3. 输入解析与关键字路由

## 3.1 SearchQuery 的字段

`SearchQuery.__New(raw)`（`SearchQuery.ahk:17-25`）：

| 字段 | 含义 | 例（`"g hello world"`） |
|---|---|---|
| `Raw` | 原始文本 | `"g hello world"` |
| `Text` | `Trim(raw)` | `"g hello world"` |
| `Keyword` | 第一个空格前的词（小写） | `"g"` |
| `Rest` | 第一个空格后的文本（Trim） | `"hello world"` |
| `HasRest` | 是否存在空格（**即使 Rest 为空**，`"clip "` 也算 true） | `true` |

`MatchKeyword(keywords, &term, &matched)` 精确匹配 `Keyword`；`StartsKeyword` 要求无空格、长度 ≥ `PrefixMin=3` 且是某关键字的前缀（`SearchQuery.ahk:28-53`）。

## 3.2 FileSearchProvider.Search 的路由顺序

顺序即优先级（`FileSearchProvider.ahk:43-63`）：

| # | 条件 | 动作 |
|---|---|---|
| 1 | `BrowsePath(query.Raw)` 是对象 | `BrowseResults`（直接返回） |
| 2 | `QuotePrefix` 且以 `'` 开头 | `_KeywordResults(term, options, false, exclusive=true)` |
| 3 | `MatchKeyword(Keywords)` | `_KeywordResults(term, false, HasRest, typed)` |
| 4 | `MatchKeyword(FolderKeywords)` | `_KeywordResults(term, true, HasRest, typed)` |
| 5 | `MatchKeyword(RecentKeywords)` | `RecentResults(term, options, HasRest, typed)` |
| 6 | `MatchType(query)` 命中类型筛选 | `_KeywordResults(term, filter, HasRest, filter.Keyword)` |
| 7 | 以上都不是 | `_PrefixHints` + 可选 `_DefaultResults` |

`_KeywordResults`（`:344-372`）：`term=""` 时只返回一行提示；有词时调用 `Query(term, MaxResults, false, scope)`，每项分数 `150 - 序号×0.01`，全部 `Exclusive=exclusive`，并追加 `FullSearchAction`（"在 Everything 中搜索"）；末尾固定追加 `FallbackItem`，有结果时分数 0（排最后），无结果时 150（唯一显示）。

## 3.3 SearchOnly（文件搜索模式）

`FileSearchProvider.SearchOnly(term)`（`:85-100`）：空串返回 `[]`；路径 → 浏览；在文件模式里仍识别 `folder xxx` / `recent xxx` / `doc xxx`——`folder` 与类型筛选要求关键字后有空格且剩余文本非空，`recent` 只要求有空格（`recent ` 后面为空时列最新）；否则整段文本作为 `Query(term, MaxResults, false, true)` → 仅文件和文件夹、Exclusive。

## 3.4 文件类型筛选 TypeFilters

设置格式为每行 `关键字 = 扩展名 扩展名 ...`（`AppSettings.ahk:763-771`），默认：

| 关键字 | 扩展名 |
|---|---|
| `doc` | doc docx xls xlsx xlsm csv ppt pptx pdf txt md rtf odt ods |
| `pic` | jpg jpeg png gif bmp tif tiff webp svg ico heic |
| `video` | mp4 mkv avi mov wmv flv webm m4v |
| `audio` | mp3 wav flac aac m4a ogg wma |
| `zip` | zip rar 7z tar gz tgz bz2 xz iso |
| `exe` | exe msi bat cmd ps1 lnk |
| `cad` | dwg dxf dgn dwf rvt ifc skp |

`ParseTypeFilter`（`:327-338`）：正则 `^\s*([^=\s]+)\s*=\s*(.+)$` 拆分；扩展名按 `[\s,;]+` 切分、去掉前导 `*.`、小写、去重；生成 `{Keyword, Extensions: Map, Everything: "ext:a;b;c"}`；无 `=` 或无有效扩展名的行被忽略。`TypeFilters()` 以整段设置文本为键缓存解析结果（`:310-324`）。

## 3.5 路径浏览 BrowsePath

`BrowsePath(text)`（`:105-126`）识别以下形式并返回 `{Dir, Filter}` 或 `{Dir, Filter, Missing: true}`：

- 盘符路径 `C:\...`、UNC `\\server\share\...`（正则 `^([A-Za-z]:\\|\\\\[^\\]+\\[^\\]+\\)`）；
- `~` / `~\` → `%UserProfile%`；
- `%VAR%\` → `ExpandEnvironmentStringsW`；
- 中文输入法打出的全角冒号 `：` 与顿号 `、` 也视为 `D:\`（`:107-108`）；
- 最后一个反斜杠之后的部分作为过滤词。

`FolderThere`（`:132-143`）：本地目录直接 `DirExist`；网络目录在独立线程里最多等 `ExplorerTabs.NetworkTimeout`，结果缓存 `NetworkCacheMs=10 s`，避免离线服务器每次按键卡住数十秒。

# 4. 评分与排序算法

## 4.1 FileIndex.ScoreName —— 文件搜索的核心评分

`FileIndex.ScoreName(needle, name)`（`FileIndex.ahk:378-389`），两边均小写：

| 条件 | 分数 |
|---|---|
| 名称不含 needle | 0 |
| 长度完全相等 | **100** |
| needle 在第 1 位 | **90 − 长度惩罚** |
| needle 前一个字符属于 `" -_.()[]"` （词首） | **80 − 长度惩罚** |
| 其他位置包含 | **60 − min(pos,20)×0.25 − 长度惩罚** |

长度惩罚 `= min(len(name) − len(needle), 40) × 0.1`，最多扣 4 分。

> 注意：`FileIndex.ScoreName` 只做**子串匹配**，不含 `FuzzyMatcher` 的"词首字母缩写（75）""多词 AND（45）""子序列（30）"档位。内置索引的多词查询（如 `atlas p`）是**整串子串匹配**，不是逐词 AND（见 §6.5）。

## 4.2 FuzzyMatcher 的通用分层（用于应用、命令、文件夹浏览、最近文件）

`FuzzyMatcher._ScoreText`（`FuzzyMatcher.ahk:143-181`）：

| 分数 | 条件 | 示例 |
|----:|:-------------------------------------------|:------------------|
| 100 | 完全相同 | `notepad` → Notepad |
| 90 | 名称开头 | `note` → Notepad |
| 80 | 某个词的开头（`Words` 中 `" "+needle`，或 needle 含分隔符时前字符为分隔符） | `code` → Visual Studio Code |
| 75 | 词首字母缩写开头（`Initials` 以 needle 开头，needle ≥ 2 字符） | `vsc` → Visual Studio Code |
| 60 | 包含，越靠前越高 | `pad` → Notepad |
| 45 | 多个词都各自命中（各词分数取平均后 ×0.5，上限 90） | `st co` → Visual Studio Code |
| 30 | 字母按顺序出现（≥3 字母且首字母相同） | `ntpd` → Notepad |

`Key(text)` 预计算 `{Lower, Words, Initials, Length}`，评分时只有少量 `InStr`，无正则（`:55-59`）。

## 4.3 TopIndexes —— 从大量分数中取 Top-N

`FuzzyMatcher.TopIndexes(scores, limit)`（`:370-402`）两条路径：

- `limit ≤ 64 && count > limit×4`：单遍扫描维护一个长度 ≤ limit 的有序短表，带 `cutoff` 剪枝。实测 12,800 个匹配取前若干：37 ms → 4.6 ms。
- 否则：把分数格式化为 `{:09.4f}` + 反序索引拼接成文本，`Sort(..., "R")` 后取前 limit 行；索引用 `9999999 − index` 编码保证平局时小索引在前。

## 4.4 Everything 结果的重打分

Everything 返回的是按**修改时间降序**的结果，ALTRun 不采用其顺序，而是：

- `ScoreNeedle(needle)`：去掉 Everything 语法前缀（`(^|\s)[a-z]+:` → `$1`），例如 `folder:budget` → `budget`，`ext:pdf report` → `pdf report`（`:491-493`）；
- `NameScore(needle, name)`（`:475-483`）：
  - `needle=""`（只输入了 `d:`、`folder:` 等纯语法）→ 固定 50，**保留 Everything 的顺序**；
  - 先用 `FileIndex.ScoreName`；不中且 `UsePinyin(needle)` 且名称含中文 → `PinyinScore`（首字母匹配）；
  - 都不中 → 50（路径匹配、全拼、多词等情况）。

## 4.5 文件夹优先与平局

- `FileSearchProvider._Best`：`score + (IsFolder ? 1 : 0)` 后再 `TopIndexes`（`:500-508`）；
- `_DefaultResults`：`5 + (Score + IsFolder) × 0.35`，上限约 40，确保排在应用 / 命令之后（`:407-415`）；
- 文件夹浏览：`score + IsFolder×0.5 − index×0.00001`，自身条目 150.x，子文件夹匹配 149.x（`:150-165`）。

## 4.6 拼音匹配（中文文件名）

| 层次 | 实现 | 位置 |
|:---------|:------------------------------------------------------|:------------------|
| 首字母表 | `Pinyin.Initials`：`Resources\Pinyin.txt`（U+3400–U+9FFF 每码点一个 ASCII 字母）优先，缺文件时退回 GB2312 区位表；逐字符缓存 | `Util.ahk:727-760` |
| 索引中的首字母 | 扫描时对含中文的名称计算 `InitialsOf(name)`，存 `Map(index → "cs.bat")`，随缓存保存 | `FileIndex.ahk:216-217, 372-373` |
| 首字母查找 | 把所有首字母拼成 `"`n" 分隔` 的大文本，一次 `InStr` 找到位置后**二分**定位所属条目 | `FileIndex.ahk:274-298` |
| 全拼拼写 | `Pinyin.Spell`：每个字输出 `Chr(1)+读音`，多音字读音间用 `Chr(2)`；字母数字原样小写；其他字符（空格、标点）丢弃 | `Util.ahk:818-838` |
| 全拼匹配 | `Pinyin.Pattern(needle)` 生成一个正则：首字母必须出现在读音开头（look-behind `(?<=[\x01\x02])`），后续字母要么延续当前读音，要么开启下一字的某个读音；`MatchSpelled` 返回 `{Start, Count, Whole}` | `Util.ahk:845-885` |
| 索引中的全拼 | `_SpellLater/_SpellSome` 后台分片（每片 ≤ 15 ms）把所有中文项拼成一个大文本，`_FindSpelled` 用 `TextTools.MatchLong` 跑同一个正则并二分定位 | `FileIndex.ahk:304-362` |

评分：`PinyinScore = max(ScoreName − 5, 50)`，即同档比直接匹配低 5 分；全拼 `SpelledScore` 为 100（整名）/ 90（首字起）/ 60（靠后），再 `max(score − 5, 50)`（`FileIndex.ahk:375-376, 355-359`；`FuzzyMatcher.ahk:134-141`）。

触发条件 `UsePinyin(needle)`：输入无空格且全为 ASCII（`FileIndex.ahk:370`）。多词输入（`zj sm`）不按拼音排序。

# 5. 数据源 A：Everything IPC（Lib/Everything.ahk）

## 5.1 检测

`Everything.IsRunning()` = `FindWindowW` 查找以下任一窗口类（`Everything.ahk:26-35`）：

- `EVERYTHING_TASKBAR_NOTIFICATION`（1.4 / 1.5 默认实例）
- `EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)`（1.5 alpha 的命名实例）

## 5.2 查询结构与发送

`Everything.Query(search, maxResults, sort, timeoutMs)`（`:38-79`）构造 `EVERYTHING_IPC_QUERY2`：**7 个 DWORD（28 字节）+ UTF-16 搜索文本（含结尾 0）**：

| 偏移 | 字段 | 取值 |
|---|---|---|
| 0 | `reply_hwnd` | `A_ScriptHwnd` |
| 4 | `reply_id` | 自增 `_replyId`（起始 `0x414C5400`） |
| 8 | `search_flags` | 0 |
| 12 | `offset` | 0 |
| 16 | `max_results` | 参数 |
| 20 | `request_flags` | `0x4` = `EVERYTHING_REQUEST_FULL_PATH_AND_NAME` |
| 24 | `sort_type` | 1 = 名称升序；14 = 修改时间降序 |
| 28 | `search` | UTF-16 文本 |

`COPYDATASTRUCT.dwData = 18`（`EVERYTHING_IPC_COPYDATA_QUERY2W`），`cbData = size`，`lpData = query.Ptr`。因为 Everything 的 IPC 窗口是隐藏的、AHK 的 `SendMessage("ahk_id …")` 默认找不到隐藏窗口，所以直接 `DllCall("SendMessageTimeoutW", …, SMTO_ABORTIFHUNG=2, timeoutMs)`（`:58-70`）。

## 5.3 等待回复

`_WaitForReply(replyId, deadline)`（`:85-90`）循环：

1. `MsgWaitForMultipleObjects(0, …, QS_ALLINPUT=0x4FF, remaining)` —— 有消息立刻返回；
2. `Sleep(-1)` —— 让 AHK 立刻把排队的 `WM_COPYDATA`（跨线程 `SendMessage`，属 `QS_SENDMESSAGE`）派发给 `_OnCopyData`。

作者注明：之前用 `Sleep(5)` 每轮至少等一个 15.6 ms 的定时器片，Windows CI 上每次查询固定 31 ms（中位数）；而 Everything 自身处理一次查询只需 16–22 ms（CI 上 1.4 / 1.5），所以等待方式本身曾是主要开销。

## 5.4 解析与边界校验

`_OnCopyData(wParam, lParam, …)`（`:95-104`）：从 `COPYDATASTRUCT` 取 `dwData` 作为 `replyId`；若没有对应的等待查询（旧查询或别的程序的消息），计入 `_foreign` 并忽略；否则解析 `lpData`/`cbData`。

`ParseList(list, size)`（`:109-127`）解析 `EVERYTHING_IPC_LIST2`：

```
totitems, numitems, offset, request_flags, sort_type   (5 × DWORD = 20 字节)
numitems × { flags: DWORD, data_offset: DWORD }         (每项 8 字节)
data_offset 处: length: DWORD, UTF-16 path
```

每一处都做边界检查：`size ≥ 20`；`count ≤ (size−20)/8`；`offset ≥ 20 && offset+4 ≤ size`；`length ≤ (size−offset−4)/2`。任一失败返回 `[]`，防止畸形回复或其他程序伪造同 id 消息导致越界读取。`flags & 1` 表示文件夹。

## 5.5 FileSearchProvider.Query 的取数策略

`Query(term, limit, preferPrefix, scope)`（`FileSearchProvider.ahk:422-464`），Everything 分支：

```
search   := (preferPrefix ? "startwith:" : "") + _ScopePrefix(scope) + _EverythingTerm(term) + " " + EverythingFilter
fetch    := preferPrefix ? limit×4 : Max(limit, EverythingFetch=300)
```

- `_ScopePrefix`：类型筛选 → `ext:doc;docx `；文件夹 → `folder:`（`:486-488`）；
- `_EverythingTerm`：去掉所有 `"`（Everything 命令行不能带引号；`:496-498`）；
- `EverythingFilter` 默认 `!C:\Windows\ !\AppData\ !\$Recycle.Bin\`（`AppSettings.ahk:780`）；
- 排序 `SORT_DATE_MODIFIED_DESC=14`，超时 `EverythingTimeoutMs=500 ms`。

**为什么要多取**：Everything 按修改时间返回，若只取 `limit` 条，名称最匹配但很久没改的文件夹会被挤出列表。所以取 `fetch` 条后本地按名称重打分再 `_Best`。

**文件夹二次查询**（`:437-452`）：当 Everything 正常应答、结果数 ≥ fetch（说明被截断）、未限定 scope、且输入里没有 `folder:` / `file:` / `files:` / `ext:` 时，再发一次 `folder:` 前缀查询取 50 条，去重后并入，防止"数百个同名文件把同名文件夹挤出前 300"。

## 5.6 超时与错误

- `SendMessageTimeoutW` 失败或 `accepted=0` → `LastProblem = "query not accepted after N ms"`，返回 `[]`；
- 等待超时无回复 → `LastProblem = "no reply in N ms (other WM_COPYDATA while waiting: K)"`；
- 调用方 `Query` 检查 `Everything.LastProblem`，非空时 `Logger.Warn`，并继续用已得结果（可能为空），不会卡住 UI（`:212-213, 438-439`）；
- `_replies` 以 `replyId` 为键、每查询一个槽位，允许一个查询等待期间另一个查询开始（等待循环会处理消息，期间按键可触发新搜索）。

# 6. 数据源 B：内置索引 FileIndex

## 6.1 配置项（`Features.FileSearch`）

| 设置 | 默认 | 取值范围 | 作用 |
|:-----------------|:---------------------------|:--------------|:------------------------|
| `ScopeFolders` | `["A_Desktop","A_MyDocuments","%UserProfile%\\Downloads"]` | — | 扫描根目录（支持 `A_*` 变量与 `%ENV%`，经 `Path.Resolve`） |
| `ScopeDepth` | 4 | 1–32 | 子文件夹深度（根目录的直接子项为第 0 层） |
| `ScopeExclude` | 见下 | — | 对**完整路径**匹配的正则；命中的文件与文件夹都不索引 |
| `MaxEntries` | 30000 | 1000–2,000,000 | 索引上限，达到即停止并告警 |
| `RefreshMinutes` | 60 | 5–10080 | 兜底重建周期（代码内再 `Max(5, …)`） |
| `UseEverything` | 1 | — | Everything 在运行时优先使用 |
| `MaxResults` | 30 | 1–1000 | 文件搜索最多显示条数 |

默认 `ScopeExclude`：`i)\\(node_modules|\.git|\.svn|\.hg|__pycache__|\.venv|venv|\.tox|\.cache|\.idea|\.vs|\$RECYCLE\.BIN)(\\|$)`（`AppSettings.ahk:784`）。`_Exclude()` 先用 `TextTools.RegexError` 校验，非法时**不排除任何东西**并只告警一次（`FileIndex.ahk:187-196`）。

## 6.2 启动与延迟加载

`FileIndex.Start()`（`:57-67`）：

1. 启动 60 s 周期的 `_CheckRefresh` 定时器（`WinTimer`，见 §8）；
2. 若 `UseEverything && Everything.IsRunning()` → `Deferred := true`，**不读缓存、不扫描**，直接返回；
3. 否则 `_Load(5000)`：开始监视目录；读缓存成功且未过期 → 结束；否则 5 s 后后台 `Rebuild`。

`EnsureLoaded()`：`Deferred` 时 `_Load(10)`（Everything 关闭后第一次搜索触发）。

## 6.3 扫描：显式栈 + 时间片

`Rebuild(onDone)`（`:165-183`）：清空栈；对每个 `ScopeFolders` 解析路径，`RTrim` 后用 `FolderWatcher.IsThere` 判断存在（网络目录 0.5 s 内无应答则跳过，等监视报告 `"*"` 后再补），入栈 `[路径, depth=0]`；新建 `Entries` 与 `Initials`；`Scanning := true`；`SetTimer(_ScanSome, 10)`。

`_ScanSome()`（`:198-243`）每片：

- 若已有旧索引且 `!BackgroundWork.CanRun()`（搜索窗口打开/正在打开）→ 直接返回暂停；**没有索引（首次运行）时照常扫描**；
- `while (栈非空 && 本片耗时 < 15 ms)`：弹出一项，`Loop Files, folder "\*", "FD"`；
- 跳过属性含 `H` 或 `S` 的项；`exclude` 匹配完整路径则跳过；
- `found.Add(dir, name, isFolder)`；含中文名则记录首字母；
- `isFolder && depth+1 < ScopeDepth` → 子目录入栈（深度 +1）；
- 达到 `MaxEntries` → 清空栈、`_truncated := true`、告警；
- 单个目录读取异常（扫描中被删）→ `_unreadable++`，仅记日志；
- 栈空 → 停定时器，`Data := found.Seal()`，启动全拼后台任务，`_SaveWhenIdle()`，回调 `onDone(count)`（用 `SetTimer(-1)` 新线程调用，避免对话框计入扫描片时间）。

## 6.4 Entries 的紧凑内存布局

`FileIndex.Entries`（`:480-618`）：

| 成员 | 类型 | 内容 |
|---|---|---|
| `Lower` | String | 所有名称小写、每名前后以 `` `n `` 分隔，**一个长字符串**，供 `InStr` 直接查找 |
| `Shown` | Buffer | 同样布局的原名（UTF-16），按需 `StrGet` 读取单个名称 |
| `Info` | Buffer | 每项两个 `Int32`：① 该名称前那个 `` `n `` 的位置；② 目录编号（负数表示此项是文件夹）。末尾多存一个位置作为结束 |
| `Dirs` | Array | 目录完整路径，按编号引用，**每个目录只存一次** |
| `Count` | int | 条目数 |

构建：`Add()` 把目录编号去重入 `Dirs`，`Info` 按 `(Count+2)×8` 容量倍增；名称以 `PieceNames=64` 个为一组累积到 `_piece`，满组推入 `_pieces`，`Seal()` 时一次性拼接。原因（文件头注释 `:31-33`）：AHK 读取对象属性会复制字符串，`obj.prop .= x` 每次都新建字符串，直接追加 64,000 项的重建耗时 94 s；分片后为毫秒级。

`Seal()`：写入结束位置，`Info.Size := (Count+1)×8`，释放 `_dirIds`，把分片拼成 `Shown` Buffer（`StrLen×2+2`）与 `Lower`（`StrLower`，长度不变，所以两边的位置可以互换使用）。

访问器：`NameAt(i)`、`IsFolderAt(i)`（编号 < 0）、`PathAt(i)` = `Dirs[|编号|] "\" NameAt(i)`。

## 6.5 Find：在长字符串里定位并评分

`Entries.Find(needle, scores, matches)`（`:526-562`）：

```
at := 1
while (at := InStr(lower, needle, true /*区分大小写，两边已小写*/, at)) {
    ; 1) 定位：匹配位置落在哪个条目的名称里
    ;    先最多前进 4 步（匹配通常密集），不够则步长倍增 8,16,32… 再二分
    ; 2) 评分：不切出名称，直接用位置算（与 ScoreName 完全一致的公式）
    ; 3) scores[entry+1] := score, matches.Push(entry+1)
    ; 4) at := 下一个名称的起点 → 同一名称只记首个匹配
}
```

性能注释：5,000/30,000 名称匹配时 42 ms → 27 ms。与 `ScoreName` 的差别仅在"不切字符串"，分数公式逐项相同（`:546-556`）。

## 6.6 拼音首字母与全拼在索引中的查找

- `_FindInitials`（`:274-298`）：首字母按 `index` 顺序拼成 `"`n" + initials + "`n"` 的文本，并记录每行起点 `Starts` 与对应 `Indexes`；用一次 `InStr` 找 needle，二分找到最后一行起点 < at 的行，得 `index`；评分 `PinyinScore`；`at := 下一行起点+1`。打包结果按 `Initials` 对象身份缓存（`packed.For == initials`）。
- `_SpellLater`（`:305-313`）：把所有含中文的 `index` 放入 `Pending`，启动 10 ms 定时器。
- `_SpellSome`（`:316-341`）：每片 ≤ `SpellSliceMs=15 ms`，对每个名称 `Pinyin.Spell`，累积 `Pieces/Starts/Indexes/Length`；全部完成后拼成 `_spelled := {For, Text, Starts, Indexes}`。**索引变更后 `For` 不再相等，自动失效**。
- `_FindSpelled`（`:343-362`）：`TextTools.MatchLong` 用 `Pinyin.Pattern(needle)` 在整段文本上找，二分定位行，`SpelledScore(Pinyin.MatchSpelled(...))` 后 `max(score−5, 50)`。

## 6.7 二进制缓存 `Data\FileIndex.bin`

`Entries.Save`（`:567-578`），小端：

| 段 | 内容 |
|---|---|
| 8 B | 魔数 `"ALTRunIX"` |
| 5 × UInt32 | `version(=1)`, `Count`, `shownChars`(名称区 UTF-16 字符数), `dirsChars`, `initialsChars` |
| `(Count+1)×8` B | `Info` 原样 |
| `shownChars×2` B | `Shown` 原样 |
| `dirsChars×2` B | 目录路径，每个后跟 `` `n `` |
| `initialsChars×2` B | 首字母行：`index TAB initials` + `` `n `` |

通过 `SafeFile.Write` 一次性写入、完成后再替换旧文件。`Entries.Load`（`:581-610`）校验：文件 ≥ 28 B；魔数与版本；**文件大小恒等式** `size == 28 + (Count+1)×8 + (shownChars+dirsChars+initialsChars)×2`；`Info[0] == 1` 且 `Info[Count] == shownChars`。任一不符返回 `""` → 重建。旧版文本/JSON 缓存在 `_LoadCache` 中直接删除（`:393-395`）。

实测（CHANGELOG #290）：64,000 项读写"几毫秒"；30,000 项内存 35 MB → 4.7 MB。

## 6.8 刷新：监视 + 定时 + 手动

**(a) 目录监视** `StartWatching`（`:81-91`）：对每个 `ScopeFolders` 建 `FolderWatcher(folders, NameChanges=0x3)`（仅文件名/目录名增删改，**不含内容修改**），2 s 轮询一次（`WinTimer`）。

`_PollWatches`（`:102-125`）：取到变更后用 `IsWatchedChange` 判断是否需要重建 —— 不在 ALTRun 自身目录、不是临时文件（`TempNames = i)(\.(crdownload|part|partial|download|tmp|temp)$|^~\$|^\.~lock\.|~$)`）、不匹配 `ScopeExclude`、在某个根目录下且反斜杠数 < `ScopeDepth`；记录 `_changedAt`。满足"距变更 ≥ `WatchQuietMs=5 s`"、"距上次扫描 ≥ `WatchMinGapMs=5 min`"、未在扫描、非 Deferred、Everything 未接管 → `Rebuild()`。监视返回 `"*"`（缓冲区溢出 / 读失败 / 离线目录恢复）视为"全部变更"。

`FolderWatcher`（`Lib/FolderWatcher.ahk`）：`CreateFileW(FILE_LIST_DIRECTORY, …, BACKUP_SEMANTICS|OVERLAPPED)` + 事件对象；`ReadDirectoryChangesW` 异步读（含子目录，32 KB 缓冲）；`Poll()` 用 `WaitForSingleObject(event, 0)` 非阻塞检查，`GetOverlappedResult` 取字节数，解析 `FILE_NOTIFY_INFORMATION` 链；读完立即重新发起读；失败的监视标记 `Disabled` 并每 `RetryMs=30 s` 重试，恢复时推 `"*"`。嵌套目录（如 Start Menu 与其 Programs）去重，避免重复报告。

**(b) 定时兜底** `_CheckRefresh`（每 60 s，`:154-162`）：不在扫描、非 Deferred、无待写缓存、`CanRun()`、键鼠空闲 ≥ `RefreshIdleMs=30 s`、Everything 未接管、`_CacheExpired()`（缓存 mtime 距今 ≥ `Max(5, RefreshMinutes)` 分钟，无文件视为过期）→ `Rebuild()`。

**(c) 手动**：偏好设置"重建文件索引"按钮 → `FileIndex.Rebuild(Done)`，完成后提示条目数、是否达到上限、Everything 是否接管（`PrefsPages.ahk:1686-1700`）。修改索引范围后点"应用" → `FileIndex.ExpireCache()`（把缓存 mtime 设为 2000-01-01，丢弃待写缓存）→ 重启后先读旧缓存再后台重建（`PreferencesWindow.ahk:530-531`；`FileIndex.ahk:432-435`）。

## 6.9 缓存保存时机

`_SaveWhenIdle`（`:444-449`）：置 `_savePending`，每 1 s 检查；`_SaveIfIdle` 要求键鼠空闲 ≥ `SaveIdleMs=2 s` 且 `CanRun()`，满足才写。退出时 `App` 调 `SavePending()` 立即写（`App.ahk:834`）。

# 7. 辅助数据源与相关路径

## 7.1 Windows "最近使用的项目"（`recent`）

`WindowsRecent.Items(maxLinks)`（`Lib/WindowsRecent.ahk:18-69`）：枚举 `%AppData%\Microsoft\Windows\Recent\*.lnk`，按快捷方式 mtime 降序，取前 `maxLinks`（`FileSearchProvider.RecentScan=300`）；`FileGetShortcut` 解析目标（按路径+mtime 缓存，上限 1200）；跳过非路径目标（控制面板等）、已删除的本地目标；**网络目标不访问网络**（无扩展名视为文件夹）；去重。整表缓存 `CacheMs=2 s`。

`RecentResults`（`:380-404`）：`FuzzyMatcher.Score(needle, item.Name)`，分数 `score − index×0.001`（新者优先），最多 `MaxResults`；结果 `Exclusive`，`recent ` 后无文字时列最新。

## 7.2 文件夹浏览与子文件夹搜索

- `ListFolder(dir)`（`:276-298`）：`Loop Files "FD"`，跳过 H/S，文件夹在前；单目录上限 5000 项；缓存 3 s、最多 20 个目录。
- `DeepMatches(dir, filter, limit)`（`:200-233`）：Everything 在运行 → `"dir" term EverythingFilter`，用 `SORT_DATE_MODIFIED_DESC` 取 `EverythingFetch` 条，过滤掉 `dir` 自身的直接子项；否则读 `DeepList(dir)`，名称（小写）必须包含**每个**词（逐词 AND），或拼音 `PinyinScore`。
- `DeepList(dir)`（`:238-273`）：广度优先遍历子目录（`DeepMaxEntries=20000` 或 `DeepBudgetMs=300 ms` 截断，记日志），跳过 H/S；缓存 60 s、最多 3 个目录；**网络目录直接返回 `[]`**。
- `BrowseResults`（`:146-169`）：过滤 ≥ `DeepMinChars=2` 字符且自身结果 < `ProviderRegistry.MaxResults(50)` 时追加子文件夹匹配（149.x 分）。

## 7.3 转交 Everything / Windows Search

- `Ctrl+F` → `FullSearchFor(text)`（`:546-555`）：`TypedScope` 把关键字换成 Everything 语法（`folder 预算` → `folder:预算`，`doc 报告` → `ext:… 报告`），空输入直接打开 Everything 窗口。
- `FallbackItem`（`:519-531`）：找到 `Everything.exe`（配置路径 → 脚本目录 → `Program Files` → `Program Files (x86)` → `%LocalAppData%`，结果缓存）则 `Everything.exe -s "search"`；否则 `search-ms:query=<Url.Encode(search)>`，文件夹模式加 `kind:folder`。
- 文件结果操作面板的"在 Everything 中搜索"= `FullSearchAction`，快捷键提示 `Ctrl+F`。

# 8. 性能设计要点

| 设计 | 位置 | 效果（源码注释 / CHANGELOG 实测） |
|:--------------------------------|:--------------------------|:----------------------------|
| 长字符串 + 单次 `InStr` 代替逐项循环 | `Entries.Find` | 只触碰含 needle 的名称；5,000/30,000 匹配 42 → 27 ms |
| 游标推进 + 倍增步长 + 二分定位条目 | `Find` | 避免每次全量二分 |
| 名称分 64 个一组拼接、`Seal` 一次合并 | `Entries.Add/Seal` | 64,000 项重建 94 s → 毫秒级 |
| `Buffer` + `StrGet` 按需读名称 | `NameAt` | 避免 AHK 属性字符串复制 |
| 紧凑布局（名称区 + Info + 目录表） | `Entries` | 30,000 项 35 MB → 4.7 MB（约 1.2 KB → 160 B/项） |
| 二进制缓存 + 大小恒等式校验 | `Save/Load` | 64,000 项读写数毫秒 |
| 扫描 15 ms 时间片、栈式非递归 | `_ScanSome` | UI 不卡；可随时暂停 |
| 首字母打包 + 一次 `InStr` + 二分 | `_FindInitials` | 6,400 中文名逐项检查 2 ms → 一次查找 |
| 全拼后台分片 15 ms | `_SpellSome` | 首次搜索不被阻塞；就绪前仅首字母可用 |
| `TopIndexes` 短表剪枝 | `FuzzyMatcher` | 12,800 匹配 37 → 4.6 ms |
| Everything 回复即处理（`MsgWaitForMultipleObjects` + `Sleep(-1)`） | `Everything._WaitForReply` | CI 上每次查询 31 ms（含 ≥16 ms 定时器片等待）→ 仅剩 Everything 自身的 16–22 ms |
| 截断时只多发一次文件夹查询 | `Query` | 少一次往返；忙时不再等 |
| `WinTimer`（Windows 定时器）替代长周期 `SetTimer` | `WinTimer.ahk` | 空闲 CPU 周期 301M → 18M / 分钟 |
| 后台任务在窗口打开时暂停 | `BackgroundWork` | 打字永不被索引 / 缓存写入拖慢 |
| 输入 `SetTimer(-1)` 合并 | `SearchWindow._OnInputChange` | 连续输入只搜最后一次 |
| 搜索代数 `SearchGen` | `SearchSession` | 丢弃过期结果，避免覆盖新结果 |

# 9. 正确性与边界处理清单

| 场景 | 处理 | 位置 |
|:-------------------------|:------------------------------------|:----------------------------|
| 慢搜索完成时用户已继续输入 | `IsCurrent(request)` 不通过则不显示 | `SearchWindow.ahk:641` |
| Everything 回复串扰（旧 id / 其他程序） | 无对应等待查询 → 忽略并计 `_foreign` | `Everything.ahk:97-100` |
| Everything 畸形回复 | 所有 count/offset/length 对照 `size` 校验 | `Everything.ahk:109-127` |
| Everything 忙 / 无响应 | 500 ms 超时，`LastProblem` 记录，返回已得结果 | `Everything.ahk:64-78` |
| 只输入 Everything 语法（`d:`、`folder:`） | `NameScore` 返回 50，保留 Everything 顺序 | `FileSearchProvider.ahk:475-477` |
| 缓存被截断 / 版本不符 / 损坏 | 大小恒等式与首尾位置校验失败 → 重建 | `FileIndex.ahk:581-610` |
| `ScopeExclude` 正则非法 | 不排除任何路径，告警一次 | `FileIndex.ahk:187-196` |
| 达到 `MaxEntries` | 停止扫描，`Warn` 提示缩小范围或提高上限 | `FileIndex.ahk:220-223, 237-238` |
| 扫描中目录被删 | `catch` → `_unreadable++`，只记日志 | `FileIndex.ahk:225-226` |
| 网络目录离线 | `FolderWatcher.IsThere` 0.5 s 超时跳过；每 30 s 重试；恢复后报 `"*"` 触发重建 | `FileIndex.ahk:175`；`FolderWatcher.ahk:22-44, 68-82` |
| 浏览网络文件夹 | `FolderThere` 独立线程 + 10 s 缓存；`DeepMatches` 对网络目录返回 `[]` | `FileSearchProvider.ahk:131-143, 216-217` |
| 全角冒号 / 顿号路径 | 归一化为 `D:\` | `FileSearchProvider.ahk:107-108` |
| `Everything.exe` 不在默认位置 | `EverythingPath` 配置；多候选目录查找并缓存 | `FileSearchProvider.ahk:579-597` |
| 测试中 `SetEntries` 后台拼写定时器竞态 | 立即同步拼写（避免 Wine 下越界） | `FileIndex.ahk:421-426` |
| 搜索窗口打开期间扫描 / 写缓存 | `BackgroundWork.CanRun()` 为 false 则等待（无索引时除外） | `FileIndex.ahk:199, 452` |
| 拼音索引与数据不同步 | `_initialsFor` / `For` 身份比对，不同则禁用拼音 | `FileIndex.ahk:256-260, 276, 318` |
| AHK v2.0.32 对全角标点开头文本的 PCRE 崩溃 | `TextTools` 统一处理并有回归测试 | `CHANGELOG.md:298` |

# 10. 测试体系

| 层级 | 文件 | 内容 |
|:-----|:------------------------------------|:--------------------------------------|
| 单元 | `Tests/Suites/ProviderTests.ahk`（4143 行） | `FileIndex.SetEntries` 驱动：评分、多词、扩展名过滤、仅文件夹、打包条目往返、缓存往返 / 截断 / 异格式 / 空索引、目录监视变更判定、拼音首字母与全拼（含相距很远的条目）、默认结果 Start/Contains、关键字 Exclusive 语义、`recent` |
| 单元 | `Tests/Suites/EverythingTests.ahk` | 用 `FakeEverything`（伪造 `EVERYTHING_TASKBAR_NOTIFICATION` 窗口）验证查询结构、回复解析、畸形回复、超时、旧 id 回复、命名实例 `1.5a` |
| 单元 | `Tests/Suites/SearchWindowTests.ahk` | `BrowsePath` 各种形式、文件模式 `SearchOnly`、子文件夹搜索 |
| 基准 | `Tests/Bench/FileIndexBench.ahk` | 64,000 个合成文件（1/10 中文名）：后台重建、缓存读写、全拼拼写、10 组查询耗时 |
| 集成 | `Tests/Integration/EverythingCheck.ahk` + ALTRun 仓库的 `everything.yml` | 真实 Everything 1.4 / 1.5 |
| CI | ALTRun 仓库的 `file-index-bench.yml`、`tests.yml` | 索引基准与全量测试 |

# 11. 关键常量速查

| 常量 | 值 | 位置 |
|:--------------------------------------|:-------------------------|:--------------------------|
| `FileIndex.CacheMagic` / `CacheVersion` | `"ALTRunIX"` / 1 | `FileIndex.ahk:40` |
| `Entries.PieceNames` | 64 | `:483` |
| 扫描片时长 | 15 ms（定时器 10 ms） | `:205, 182` |
| `WatchQuietMs` / `WatchMinGapMs` | 5 000 / 300 000 | `:52` |
| `SaveIdleMs` / `RefreshIdleMs` | 2 000 / 30 000 | `:51-52` |
| `SpellSliceMs` | 15 | `:304` |
| `FolderWatcher.RetryMs` | 30 000 | `FolderWatcher.ahk:22` |
| `Everything.SORT_DATE_MODIFIED_DESC` | 14 | `Everything.ahk:18` |
| `EVERYTHING_IPC_COPYDATA_QUERY2W` | 18 | `Everything.ahk:59` |
| `EVERYTHING_REQUEST_FULL_PATH_AND_NAME` | 0x4 | `:55` |
| `FileSearchProvider.EverythingFetch` | 300 | `FileSearchProvider.ahk:466` |
| `EverythingTimeoutMs` | 500 | `:470` |
| `DeepMinChars` / `DeepMaxEntries` / `DeepBudgetMs` / `DeepCacheMs` | 2 / 20 000 / 300 / 60 000 | `:197-198` |
| `ListFolder` 缓存 / 上限 | 3 000 ms / 5 000 项 | `:279, 288` |
| `RecentScan` | 300 | `:379` |
| `WindowsRecent.CacheMs` / `MaxLinks` | 2 000 / 1 200 | `WindowsRecent.ahk:22` |
| `ResultItem.KeywordHintScore` / `KeywordPrefixHintScore` | 70 / 20 | `ResultItem.ahk:43-45` |
| `ProviderRegistry.MaxResults` | 50 | `ProviderRegistry.ahk:34` |
| `SearchQuery.PrefixMin` | 3 | `SearchQuery.ahk:40` |
| `Pinyin.MinLetters` / `MaxLetters` | 2 / 40 | `Util.ahk:780` |

# 附录 A：FileSearchProvider.Query 伪代码

```text
Query(term, limit, preferPrefix, scope):
    needle := lower(trim(term))
    filter := scope is TypeFilter ? scope : ""
    foldersOnly := scope === true

    if UseEverything and Everything.IsRunning():
        search := (preferPrefix ? "startwith:" : "")
                + ScopePrefix(scope)             # "folder:" | "ext:a;b " | ""
                + stripQuotes(term) + " " + EverythingFilter
        fetch  := preferPrefix ? limit*4 : max(limit, 300)
        found  := []
        for item in Everything.Query(search, fetch, SORT_DATE_MODIFIED_DESC, 500ms):
            found.push({Path, IsFolder, Score: NameScore(ScoreNeedle(needle), name(item.Path))})
        answered := LastProblem == ""
        complete := answered && found.length < fetch
        if answered && !complete && scope is neither filter nor foldersOnly
           and term has no (folder|file|files|ext): prefix:
            for item in Everything.Query((preferPrefix ? "startwith:" : "") + "folder:" + stripQuotes(term) + " " + EverythingFilter, 50, ...):
                if not seen: found.push(... IsFolder: true ...)
        return _Best(found, limit)              # score + IsFolder, TopIndexes

    found := FileIndex.Search(needle,
                              preferPrefix ? limit*4 : limit,
                              foldersOnly,
                              filter ? filter.Extensions : "")
    if preferPrefix:
        found := [item for item in found if item.Score >= 70]   # 名称开头(90)/词首(80)
    return _Best(found, limit)
```

# 附录 B：FileIndex 查找伪代码

```text
Search(needle, limit, foldersOnly, extensions):
    EnsureLoaded()
    needle := lower(trim(needle)); if needle == "": return []
    scores := Map(), matches := []
    Data.Find(needle, scores, matches)                   # 子串匹配，每名首个命中
    if Initials 属于当前 Data and UsePinyin(needle):     _FindInitials(...)   # 拼音首字母
    if _spelled 属于当前 Initials and Pattern(needle)!="": _FindSpelled(...)  # 全拼
    if foldersOnly or extensions:
        for i in matches:
            if foldersOnly ? !IsFolder(i) : (IsFolder(i) or !extensions.has(ext(Name(i)))):
                scores.delete(i)
    return [{Path, IsFolder, Score} for i in TopIndexes(scores, limit)]
```

# 附录 C：报告结论边界

- 本报告只覆盖"文件 / 文件夹搜索"子系统；`FileManagers.ahk`（文件对话框跳转）、`QuickSwitchPanel.ahk`（调用 `FileSearchProvider.Query` 的另一调用方，`:361, 365`）、`FileDialogs.ahk` 等使用方不在展开范围内，仅列出调用关系。
- 所有性能数字均引用源码注释或 `CHANGELOG.md` 中作者标注的实测值（环境：Windows Server 2025 / GitHub Actions），未在本环境复测。
- 行号对应提交 `9797dcb53ba75742d7d30d9df50892679724db2d`，后续提交可能漂移。
