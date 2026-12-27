# 搜索排序优化方案（2026-12-26）

> **状态**：已落地 ｜ **版本**：v1.1 ｜ **最后更新**：2026-12-26
> **关联**：[`ALTRun文件搜索技术报告.md`](./ALTRun文件搜索技术报告.md)（§2.3 / §4.2 / §4.4 / §4.5）、[`search-file.md`](../search-file.md)、[`search.md`](../search.md)、[`ui-ux-polish-plan-2026-12-20.md`](./ui-ux-polish-plan-2026-12-20.md)
> **落地状态（2026-12-26）**：已按本方案实施（`dd-gui` 使用身份键/快照加成/精确标题/受保护区间/canonical 来源序、`dd-ext` 文件搜索 `score_needle` 与不截顶评分共用比较器、单测与 bench 补齐、`search-file.md` §2.4/§11、`search.md` §3/§6、`CHANGELOG.md` 同步），方案归档留痕；后续行为以代码与 `CHANGELOG.md` 为准。
> **维护者决策（2026-12-26）**：接受近因 `+5 / 7 天` 重新启用（见 §5.2）；v1.1 已按首轮核对结论修订置顶/最近文件保护、空查询不封顶、同层翻转口径、精确标题语义变化、盘符路径豁免、Everything 原始序表述与热路径零分配查表。

## 1. 结论与目标

当前排序链路的**匹配质量打分本身可用，但排序决策不完整**：使用频次实际只在「模糊分完全相等」时生效、使用记录的身份键对应用/文件会漂移、同分顺序依赖扩展线程的完成先后、文件扩展评分对 Everything 语法查询失效且会被 `clamp(0, 1)` 吞掉近因/路径差异。结果是：常用项搜不出来、同名近似项每次打开顺序可能不同、带 `ext:`/`dm:` 的文件搜索基本按原始返回序展示。

本方案只做四件事，均在宿主 `dd-gui` 与内置文件搜索内部完成，**零协议/清单/设置/依赖改动**：

1. **稳定身份键**：使用记录按条目的稳定业务身份记账，修掉应用/文件频次错位与合成行污染。
2. **有界使用加成（搜索态 + 空查询）**：参考 ALTRun 的 `Knowledge.Boost` 与 Wox / uTools 的「常用项上浮」，把频次与近因从「完全同分才看」改为同层内的有界加性加成。**跨层硬边界**：精确标题（level 2）＞ 标题/拼音层（level 1）＞ 附属层（level 0）＞ 无本地命中文件行（level 0 且不加成），任意 boost 不得越层；**同层内**允许有界加成翻转相近匹配质量（`BOOST_CAP = 24`，明示取舍，见 §5.2 / §8）。空查询不设封顶（无匹配质量可保护，按不封顶的频次 + 近因排序）。
3. **确定性平局**：排序输入与同分平局统一按「内置注册序 → 第三方 id 序 → 宿主虚拟条目序 → 扩展返回序」确定，聚合线程谁先完成不再影响顺序与分组次序。
4. **文件搜索内部评分修正**：Everything 通道先剥离语法前缀再评分；取消会吞掉加分的上限截断；同分时目录优先；所有文件通道仍共用同一个 `score()`。

**非目标（本次不做）**：不引入机器学习/在线排序、不做每用户画像、不新增排序设置开关、不改协议与扩展接口、不改 `FuzzyMatcher` 字段分层与高亮二遍机制、不改窗口切换器的 z-order 语义、不改本地索引的候选预筛算法、不恢复 P2-11 frecency 观测文件。

**明示的行为变化**（不是回退，验收按此写）：
- 精确标题（level 2）上浮**不依赖使用数据**，`usage = None` 时也生效（原「usage=None 与引入前逐字节一致」承诺只对未出现精确标题同分竞争的输入成立，`state.rs` 注释需同步改写）；
- 空查询置顶组不再被常用项压到后面（现状 `count` 排序会把整体 `0..command_end` 重排，置顶组只在 `items` 头部而非排序豁免区）；
- 文件评分不再把总分截到 `1.0`（文件扩展内排序变化，见 §5.4）。

---

## 2. 参考项目与可复用结论

| 参考项目 | 之前的参考结论 | 本方案采用 | 不照搬 |
| :--- | :--- | :--- | :--- |
| **ALTRun** | `ProviderRegistry` 统一合并：先按 `Knowledge.Boost` 用「选中次数 + 7 天内使用」加权，再 `SortByScore` 稳定降序；文件评分按文件名匹配质量分档，Everything 结果先用 `ScoreNeedle` 剥离 `ext:` 等语法前缀再重打分，文件夹同分优先（`+1`）；平局用注册序 + 极小索引项保持确定性 | 频次 `8·ln(1+count)`、7 天内 `+5`、封顶后作为同层加性加成；文件评分剥离 `[a-z]+:` 语法前缀；同分目录优先；稳定平局 | 不照搬无限加成（ALTRun Boost 可跨大档位，本方案封顶 24 分且只加在同层低 32 位，不越 level）；不照搬文件夹 `+1` 跨分翻转（仅同分优先）；不照搬 100/90/80/60 四档重写文件名评分（保留 skim 语义，只修合成缺陷） |
| **Wox / uTools** | 按使用频次排序常用项；uTools 用「使用次数 + 时间衰减」 | 搜索态也吃频次（不再仅空查询），空查询同源计算（但不封顶）；7 天窗口作为最轻量的时间衰减 | 不做连续指数衰减、不做按应用独立学习曲线 |
| **PowerToys CmdPal** | 应用按显示名排序；结果以匹配度为主 | 应用显示名序作为扩展内原始序保留 | 不改应用枚举与启动链路 |

---

## 3. 现状取证（按问题分组）

### 3.1 频次几乎不参与搜索态排序（P1，体验核心）

- `crates/dd-gui/src/state.rs::recompute_visible`：非空查询先按 `u64` 打包分 `(tier << 32) | nucleo_raw` 降序，**仅当打包分逐位相等时才用 `usage` 的 `count` 做 tiebreak**；nucleo 原始分对几乎任何两个不同标题都不相等，所以搜索态几乎没有频次效应，只有空查询按 count 排序。
- 同文件把 `usage_key(...)` 的 `format!` 放在 `sort_by` 比较器的 `then_with` 闭包里：只有打包分逐位相等（极少发生）时才执行、才分配两个 `String`。本方案把加成挪到比较器外预计算，顺带消除这项潜在开销；但**不得引入每候选按键分配**（查表必须借用，见 §5.1 / §5.2）。

### 3.2 使用记录身份键不稳定，应用/文件频次错位（P0，正确性）

- `crates/dd-gui/src/app/invoke.rs::confirm_selected`：所有条目统一 `record_usage(&item.ext_id, &item.id)`。
- 应用条目 id = `apps.run.{i}`（`crates/dd-ext/src/builtins/apps/windows.rs::top_level_commands`，`i` 是显示名排序后的枚举下标）：安装/卸载应用或显示名变化会让下标漂移，旧计数落到别的应用上；N11 置顶早已在 `aggregator/items.rs::pin_key_for` 对应用特判 `app:{显示名}`，但使用频次没跟上。
- 文件条目 id = `files.open.{pid}`（`crates/dd-ext/src/builtins/filesearch/search/items.rs::to_command_item`，`pid` 是进程内路径注册表序号）：每次重启或查询顺序变化都不同，文件使用记录既无法复用，也会跨文件错位。
- 窗口条目 id = `windows.activate.{hwnd}`（句柄会复用），宿主合成行 `inlinefiles:more` / `inlinefiles:failed` 也会被记入使用数据——它们不应参与频次排序。
- 旧 `usage.json` 中已漂移的 `apps.run.*` / `files.open.*` 键在本方案下自然成为孤儿键（不再命中新键），无需迁移；文件头注释、设置页「重置使用数据」与版本号 `version: 1` 保持不变。

### 3.3 排序与分组依赖扩展完成先后（P0，确定性）

- `crates/dd-gui/src/aggregator/spawn.rs::collect_top_level_streaming` 按线程完成序回传；`app/aggregate_job.rs::apply_aggregate_ext` 按到达序 `push`；`rebuild_root_from_arrived` 再按 `arrived` 序 `flatten`。因此同分条目与空查询分组顺序取决于哪个扩展先干完（warm / in-process / 子进程耗时不同），跨启动不可复现。ALTRun 用注册序 + 索引极小项锁定平局，本仓库尚无等价约束。

### 3.4 文件搜索评分：语法查询失配 + 截断吞掉加分（P0/P1）

- `crates/dd-ext/src/builtins/filesearch/search/everything.rs::score` 直接用**原始 query** 对文件名/完整路径跑 `SkimMatcherV2`，没有 ALTRun §4.4 的语法剥离：`ext:pdf report`、`dm:today`、`path:foo bar` 等查询会带着 `ext:` / `dm:` / `path:` 参与模糊匹配，通常全不中，排序退化为 Everything 的原始返回序；这与 `docs/search.md` 承诺的「文件名 > 路径相关度 + 近因」不一致。该原始序由 Everything 自身排序设置决定（IPC `request_flags()` 不含排序字段、`es.exe` 调用未传 `-sort`），**不保证 mtime 降序**。
- 同一函数 `norm()` 用启发式 `/1000` 后再 `.min(1.0)`，总分再 `.clamp(0.0, 1.0)`：强文件名命中会顶到 1.0，路径权重与近因 `+0.1` 被截掉；历史审计已标注 `/1000` 为「启发式，应标定」。截断后同分项依赖输入顺序，近因加分形同虚设。
- 同分时没有目录优先（ALTRun `_Best` 对 `IsFolder` 加 `1`）；分类排序完全靠偶然输入序。
- 本地索引与 Everything 共用同一个 `score()`（`items.rs::local_items` 注释与测试锁定），本次修正必须保持单一来源；本地索引不解析 `ext:` 语法，因此语法剥离只在 Everything 通道生效，不改本地索引的查询语义（避免与 `search.md`「语法仅 Everything 支持」冲突）。

---

## 4. 方案总览

```
扩展条目（canonical 来源序）
        │
        ├─ 宿主 FuzzyMatcher::score ──► (tier, raw)  ── 不变（字段分层 / 高亮 / bench 路径）
        │
        ├─ 稳定身份键 → UsageRanking 快照（now + 分族预计算 boost，借用查表零分配）
        │        ├─ 搜索态：boost = min(24, round(8·ln(1+count)) + recency_7d)
        │        └─ 空查询：raw_boost = round(8·ln(1+count)) + recency_7d（不封顶）
        │
        └─ 搜索态排序键 = (level << 32) | min(u32::MAX, raw + boost)
             level: 2 = 标题精确相等（不依赖 usage），1 = 标题/拼音层，0 = 附属层；
                    无本地命中文件行 = 0 且不加成
             跨层不越级；同层内有界翻转；同分 → canonical 原序（稳定排序）

空查询：置顶组（固定，添加序） → 中段按 (raw_boost desc, count desc) 稳定排序 → 最近文件尾组（固定，mtime 序）
```

文件搜索侧（`filesearch` 扩展内）：`Everything 原始结果 → 剥离语法的 needle → score(name, path, recency) → 同分目录优先 → 原输入序`；本地索引通道 `needle = 原始 query`，其余同公式。

---

## 5. 详细设计

### 5.1 稳定身份键与分族查表

新增配套纯函数（放 `crates/dd-gui/src/usage.rs`，`aggregator::pin_key_for` 复用 app 分支）：

- `ranking_key(item) -> Option<RankingKey<'_>>`（**借用、不分配**，供每候选查表）：`App(&str)`（title）/ `File(&str)`（subtitle 完整路径）/ `Generic(&str, &str)`（ext_id, id）；
- `ranking_identity(item) -> Option<String>`（**仅激活记录时调用**）：落盘键 `app:{title}` / `file:{path}` / `usage_key(ext_id, id)`。

| 条目类型 | 判定 | 落盘键 | 说明 |
| :--- | :--- | :--- | :--- |
| 应用 | `ext_id == "com.ddrun.apps"` | `app:{title}` | 与 `pin_key_for` 完全同族，直接复用该特判口径；同名应用共享计数可接受 |
| 文件行（根页内联与 Ctrl+F 文件页） | `ext_id == "com.ddrun.filesearch"` 且 `id` 以 `files.open.` 开头，`subtitle` 非空 | `file:{subtitle}` | `subtitle` 即完整路径（`to_command_item` 写入），与 pid 无关；不做额外大小写折叠，跨平台语义一致 |
| 窗口 | `ext_id == "com.ddrun.windows"` | `None` | z-order 本身就是「最近使用」语义，不叠频次 |
| 宿主合成行 | 根页内联 `inlinefiles:more` / `inlinefiles:failed` | `None` | 不记账、不参与加成 |
| 最近文件尾组 | `ext_id == HOST_CUSTOM_EXT_ID` 且 `id` 以 `recent:` 开头 | `None` | 不记账、不参与加成；尾组位置由 §5.2 的区间保护兜底 |
| 其余宿主虚拟条目 | 自定义直达 `custom:`、片段 `snippet:`、直达 `direct:` | `usage_key(ext_id, id)`（沿用） | 现有稳定 id |
| 第三方 / 其他内置 | 其他 | `usage_key(ext_id, id)`（沿用） | 协议不变，扩展返回的 id 由其自行保持稳定 |

- 激活记录点改为 `record_usage_for_item(&item)`：先取 `ranking_identity`，`None` 直接跳过，`Some(key)` 写入 `Usage`。`Usage` 新增按键记录的方法（`record_key`），`usage_key` 保持不变供未特判条目与旧测试使用。
- `pin_key_for` 可复用同一 `app` 分支（行为不变：置顶仍支持窗口等未列入频次白名单的条目，**不要**把置顶改成 `ranking_identity`，两者语义不同）。
- **快照分族（内部结构，落盘格式不变）**：`UsageRanking` 构建时把 `usage.json` 键按前缀分到三张表：

  ```text
  UsageRanking { now: u64,
                 apps:  HashMap<String /* title */,     BoostEntry>,
                 files: HashMap<String /* 完整路径 */,  BoostEntry>,
                 items: HashMap<String /* ext_id */, HashMap<String /* id */, BoostEntry>> }
  ```

  落盘键 `app:` / `file:` 前缀不会与 `usage_key`（形如 `ext_id\u{1f}id`，含 `\x1f`）冲突；其余键构建时 `split_once('\u{1f}')` 拆进 `items[ext_id][id]`，无分隔符的异常键忽略。查表直接用 `&str` 借用，**每候选每次按键零 `String` 分配**。`BoostEntry` 存预计算的搜索态 `boost`、空查询 `raw_boost` 与 `count`。

### 5.2 有界使用加成

`Usage` 快照类型从「`Arc<BTreeMap<String, u32>>`」升级为携带 `now` 的只读排行快照 `UsageRanking`（§5.1 分族表）；`PanelState::set_usage` 注入同一 `Arc`，快照在 `sync_usage_index`（重建 / 记录 / 重置后）构建时记录一次 `now`（Unix 秒），面板不逐次读系统时钟，纯函数可测。快照 `PartialEq` 含 `now` 与各表（同一快照重复注入是 no-op；`now` 变化即重算，语义安全）。

常量集中定义，不在多处写魔数：

```text
FREQ_COEF     = 8.0
RECENT_BONUS  = 5
RECENT_WINDOW = 7 * 86400          // 秒
BOOST_CAP     = 24                 // 仅搜索态；空查询不封顶

freq(count)  = FREQ_COEF * ln(1.0 + count)                  // count = 0 → 0
recency      = RECENT_BONUS  if last_ts <= now && now - last_ts <= RECENT_WINDOW
               0             otherwise                       // last_ts > now（时钟回拨）→ recency = 0
raw_boost    = round(freq + recency)                        // 空查询排序值（u32）
boost        = min(BOOST_CAP, raw_boost)                    // 搜索态加性加成（u32）
```

- 数值：`count = 1` → 6，近 7 天用过 → 11；`count = 5` → 14（+近因 19）；搜索态封顶 24 在 `count ≈ 18`（无近因）或近 7 天用过时 `count ≥ 10` 达到；空查询不封顶（`count = 50` → 31，近 7 天用过 → 36）。
- **搜索态（非空查询）**：
  - 仅对 `FuzzyMatcher::score` 返回 `Some` 的候选应用 `boost`；根页内联文件行的地板分 `None → 0` **原样保持，不加成**。`raw_eff = raw.saturating_add(boost)`：饱和加法不向高 32 位进位，`level` 不被触碰。
  - `level`：`query_trim_lower` 每次 `recompute_visible` 只算一次；标题与 `query.trim()` 逐字符 `to_lowercase` 比较相等（ASCII 走 `eq_ignore_ascii_case` 快路径，**不逐候选分配 String**）且 `tier == 1` → `level = 2`；否则沿用 `tier`（1 标题/拼音，0 附属/标签）。精确标题上浮不依赖 usage（明示行为变化，见 §1）。
  - 一次遍历用 `ranking_key` 借用查表先算好 `(idx, packed_score)` 存入 `Vec`，再稳定 `sort_by` 只比 packed；比较器不做查表、不分配字符串。
  - **同层翻转是明示取舍**：`BOOST_CAP = 24` 与 nucleo 单字符边界加成同量级（边界 8~10、首字符 ×2），同层内可把稍弱的相近匹配托到稍强的同层匹配之前（例如 1 字符查询下高频词内命中压过低频 camelCase 命中）；跨层与精确标题绝不被越过。需要收紧时只调 `BOOST_CAP`。
- **空查询**：
  - 过滤逻辑不动（首屏视图 / 隐藏应用 / Steam 开关仍按原顺序过滤整个 `0..command_end`）。
  - **置顶组与最近文件尾组不参与 boost 排序**：`rebuild_root_from_arrived` 记录置顶数量 `pinned_len` 与最近文件数量 `recent_len` 并注入 `PanelState`（setter 触发重算）；空查询排序只作用于两侧保护区间之间的可见项（置顶可见前缀与最近可见后缀保持原相对序）——置顶组中通过既有首屏过滤的可见项固定留在首屏顶部（组内添加序）、最近文件固定尾追（mtime 序）。这修复现状「任意常用项会把置顶组压到后面」的错位。
  - 中段按 `(raw_boost desc, count desc)` 稳定排序——**不用封顶值**，高频项不会在 24 分处并列后退回注册序（现状 count 降序的单调语义保留为主序）。未使用项 `raw_boost = 0` 保持 canonical 原序；无使用数据时与改动前逐项一致。

**与既有决策的关系（维护者 2026-12-26 确认接受）**：2026-12-13 归档结论「不启用 recency」针对的是 P2-11 观测采样口（只在根页空查询激活写入，样本结构性不足、与 `usage.json` 重复计量），并非「近因无价值」的代码结论；2026-12-20 UI 打磨方案也把 uTools 的时间衰减列为「留作以后评估」。本方案**不恢复观测文件/不新增采样**，仅使用 `usage.json` 已落盘的 `count` 与 `last_ts` 在有界窗口内加 5 分；维护者已确认接受该近因语义。日后如需关闭，置 `RECENT_BONUS = 0` 即可（退化纯频次），不新增设置项。

### 5.3 确定性来源序与平局

- 新增 canonical 来源序：`builtin_specs()` 的注册序 → 非内置扩展按 manifest `id` 字典序 → 宿主虚拟条目按现有追加序（自定义直达 → 片段 → 直达；置顶在排序前单独抽出；最近文件尾追）。
- `rebuild_root_from_arrived` 在 `flatten` 之前把 `arrived` 按 canonical 序排好：内建按固定 id 列表（`dd_ext::builtins::builtin_specs()` 的注册序）取 rank，非内建按 `(1, manifest id)` 字典序，未知/`unknown` 排最后再按 id。**不要用 `pool.exts` 的下标**：其第三方部分是扫描序（目录/文件名）而非 manifest id 字典序，`pool.inproc_specs` 是 HashMap 无顺序。抽成纯函数 `canonical_ext_order` 便于单测。流式到达仍立即重建、首项可交互的体验不变，只是每次插入都落在固定槽位，屏幕上的分组不再随哪个扩展先返回而跳序。
- `PanelState::recompute_visible` 的 `sort_by` 本身是稳定排序；输入序 canonical 后，同分自然保持「来源注册序 → 组内扩展返回序」。保留既有边界：同分时命令行在文件行前（`scored` 先命令后文件），文件行之间保持扩展返回序。
- 扩展内部顺序不变：应用按显示名升序、窗口 z-order、文件按文件扩展评分序、网页按引擎定义序。

### 5.4 文件搜索内部评分修正（`filesearch` 扩展）

1. **评分 needle 剥离（仅 Everything 通道）**：新增纯函数 `score_needle(query) -> String`，扫描查询并按空白切分，丢掉形如 `[a-z]+:`（ASCII 字母，大小写不敏感，后紧跟冒号）的语法 token，保留其余词并以单空格连接，如 `ext:pdf report` → `report`、`path:foo bar` → `bar`、`dm:today report` → `report`。**豁免**：前缀前是单个 ASCII 字母且冒号后紧跟 `\` 或 `/`（盘符路径 `C:\Users\a\report*.txt`、`D:/x`），或冒号后紧跟 `//`（URL），不视作语法、整 token 保留——否则裸路径查询会被丢空而丢失路径相关度评分。剥离后为空（如只输入 `ext:pdf`、`dm:today`）→ 跳过名称/路径打分，`score` 返回 0，稳定排序保持 **Everything 当前返回序**（取决于 Everything 自身排序设置，不保证 mtime 降序）。本地索引分支不调用剥离，继续按原查询匹配（`search.md` 口径不变）。否定/通配符/正则等语法剥离后仍不支持的部分按未命中处理（0 分保原序），行为与现状不更差。
2. **取消截断**：`norm(skim)` 去掉 `.min(1.0)`（保留 `skim <= 0 → 0` 的下界）；`score` 返回加权和 `norm(name) * 1.0 + norm(path) * 0.3 + (0.1 if modified > recency_floor)`，**不再 `.clamp(0.0, 1.0)`**，让近因与路径差异在强文件名匹配上仍然有效。去截断后 `path` 项无上界，强路径命中可能反超弱文件名命中——属有意让路径差异可见，验收补一条锚定（弱文件名+强路径 vs 强文件名）；若真机反馈不符口径，只对 `path` 项单独封顶（不新增设置）。
3. **同分目录优先**：排序键改为 `(score desc, is_dir desc, 原始序)`——只有分数相等时目录在前，不允许目录的加分越过匹配质量更高的文件（比 ALTRun 的 `+1` 更保守，避免弱匹配目录压过强匹配文件）。Everything 与本地索引两处排序共用同一比较器（抽小函数，避免两处漂移）。
4. **单一 `score()`**：Everything（IPC / es 共用）与本地索引都走同一个 `score(entry, needle, matcher, recency_floor)`；`score_ms` 计时与结果结构不变。`local_index::cheap_rank` 候选预筛保持不动（只负责候选截断，不参与最终排序）。

---

## 6. 影响面与冲突检查

| 面 | 影响 | 结论 |
| :--- | :--- | :--- |
| 协议 / 清单 / 扩展 SDK | 无字段、无方法、无版本变化 | 零改动 |
| 设置 schema / 导入导出 | 不新增设置项；`usage.json` 仍 `version: 1`，落盘键格式不变（`app:{title}` / `file:{path}` / `usage_key`） | 零改动；旧漂移键成孤儿键，不影响其它命令计数；「重置使用数据」照常清空 |
| 依赖 / `Cargo.lock` | `ln` 用标准库 | 零新增依赖 |
| `FuzzyMatcher::score` / 高亮 / bench 热路径 | 评分函数与字段分层、`title_highlight` 第二遍不改；加成在 `PanelState` 预计算，快照分族表借用查表（无每候选 String 分配），精确标题判定 query 只小写一次 | 预期持平或更快；bench 需补**带 usage 快照**的用例并复核不超红线（现有 `set_query_2000` 未注入 usage，验不到加成路径） |
| 精确标题 level 2 | 不依赖 usage，`usage = None` 时也生效 | 有意的行为变化：`state.rs`「usage=None 逐字节一致」注释改写 + 补无 usage 单测；现有金图夹具查询 `cal` 无精确标题 → 金图不变 |
| 根页内联文件混排边界 | 文件行仍与命令同榜；无本地命中仍地板 0 且排命中之后、不加成；同分命令先于文件；兜底模式下 fallback 在前、文件行接后 | 全部保留 |
| 置顶 / 最近文件 / 首屏视图 / 搜索应用 / Steam 开关 | 置顶组与最近文件尾组不参与 boost 排序（区间保护）；最近文件不入 usage；过滤逻辑不变 | 无回退，且修复置顶组被常用项压后的现状错位 |
| 窗口切换器 | 不参与 usage 加成，保持 z-order | N16 语义不变 |
| 嵌套页（passthrough） | 仍不经过宿主排序；文件页顺序仅受 `score()` 修正影响，属预期改进 | 无冲突 |
| 文档契约 | 落地时需同步：`docs/search-file.md` §2 排序段落与 §11 本地索引共用评分说明、`docs/search.md` §6「按文件名>路径相关度并叠加近因」的描述（如措辞受影响）、`CHANGELOG.md`；本方案落地后移入 `docs/archive/` | 落地批必做 |
| 快照金图 / 既有测试 | 快照夹具走 `AggregateEvent::Full`、usage 为空、查询 `cal` 无精确标题 → 金图不变；需要改的是 `state/tests.rs` 中 `set_usage` 快照构造 helper、`filesearch/tests.rs` 的 `score` 值域断言、`state.rs` 的 `usage=None` 注释承诺，以及新增回归 | 仅在对应批随改 |

---

## 7. 分阶段实施与验收

### 阶段 A（P0 正确性，建议先落）

1. `ranking_key` / `ranking_identity` 纯函数 + `record_usage_for_item` + `Usage::record_key`；窗口/合成行/最近文件排除。
2. canonical 来源序：`rebuild_root_from_arrived` 排序 `arrived`（抽纯函数 `canonical_ext_order(ext_ids, builtin_order)` 便于单测；rank 不取自 `pool.exts` 下标）。

验收（单测）：

- 应用条目 id 下标变化（`apps.run.1` → `apps.run.9`）但标题相同 → `ranking_identity` 相同、记录复用；同名/改名前后不串账。
- 文件条目 pid 改变（`files.open.3` / `files.open.99`）但路径相同 → 键相同；窗口、`inlinefiles:*`、`recent:*` → `None`。
- 把同批扩展结果以不同到达序喂给 `rebuild_root_from_arrived`（或抽出的排序纯函数）→ 最终 items 顺序、空查询分组顺序逐项一致。
- 既有 `usage` 空表/`None` 路径行为不变（金图/旧状态测试全绿）。

### 阶段 B（P1 使用加成，排序主体）

1. `UsageRanking` 快照（`now` + 分族预计算 `BoostEntry`：`boost` / `raw_boost` / `count`）与纯函数 `boost_for_item`（借用查表）；`PanelState::set_usage` 适配；常量集中定义（同 §5.2）。
2. `PanelState::recompute_visible` 非空查询：用 `ranking_key` 预计算 `(idx, packed)`（零 String 分配）；精确标题 level 2（query 小写化一次、标题比较不分配）；地板文件行不加成。空查询：置顶/最近区间外按 `(raw_boost, count)` 稳定排序，过滤逻辑不动。
3. `rebuild_root_from_arrived` 记录 `pinned_len` / `recent_len` 并注入 `PanelState`（置顶、最近文件的可见区间保护）。
4. `benches/hot_paths.rs` 增补带 usage 快照的 `set_query` 用例（现有 `set_query_2000` 保持不回归）。

验收（单测 + 不变量）：

- 同一查询下两个同层近似匹配：count 高的项排前（明示同层允许有界翻转）；搜索态 boost 封顶 24；`count=0` 且未使用项保持原序。
- **精确标题不被越过**：高频前缀/子序列项 boost 拉满仍排在完全相等标题之后；且**无 usage 时**精确标题同样先于较长前缀项。
- **层级不被越过**：标题/拼音层任意 boost 仍高于附属层（subtitle/tag）最高分项；饱和加法无进位。
- **地板行不被托起**：无本地命中的内联文件行分数恒 0、始终排在所有命中命令/命中文件之后，文件行之间保持扩展返回序。
- **近因边界**：`now-last_ts` 为 0、7 天整、7 天 + 1 秒、`last_ts > now`（recency = 0）四个分支；时钟来自快照 `now`，测试不读真实时钟。
- **空查询**：有高频非置顶项时 pinned 仍在最前、最近文件仍在尾、apps/Steam 开关过滤不变；中段高频不封顶（如 `count=18` 与 `count=50` 不并列，且高者在前）；无使用数据时与改动前逐项一致；置顶/取消置顶后重建仍保持。
- **热路径**：带 usage 快照的 bench 与 `set_query_2000` 较基线均不回归（比较器无查表与字符串分配）；`cargo test -p dd-gui` + `cargo clippy --all-targets -D warnings` + fmt。

真机验收（Windows 实桌面）：

1. 同一前缀命中两个常用/不常用项（如两个相似应用或命令）：多次选中靠下项后，重新输入前缀时它上浮；输入完整精确标题时仍排第一；清空使用数据后恢复原序。
2. 打开一个应用/文件若干次、重启应用并改动应用枚举（安装/卸载任意应用使 `apps.run.*` 下标漂移）后，该应用仍保持高频上浮，不串到别的应用。
3. 根页输入 `ext:pdf`（或 `dm:today`）→ 文件组保持 Everything 当前返回序（不按 mtime 硬排）；输入 `ext:pdf report` → 文件名含 report 的排在前面（对照文件页同样生效）；输入裸路径 `C:\Users\...\report*.txt` → 路径相关度评分仍生效。
4. 目录与文件同分场景：两者匹配质量相同时目录在前；弱匹配目录不越过强匹配文件。
5. 反复重启面板（第 1 次 / 第 N 次）空查询分组次序与搜索同分次序稳定一致；置顶项用过/未用过都保持首屏顶部（常用非置顶项不得压过置顶组），最近文件组始终在尾。

### 阶段 C（P1 文件内部评分）

1. `score_needle` 纯函数（含盘符路径 / URL 豁免）+ Everything 调用点传入剥离后的 needle（`local_items` 仍传原文）。
2. `score()` 去截断；Everything 与本地索引共用 `(score desc, is_dir desc, 输入序)` 比较器。

验收（单测）：

- `ext:pdf report` 与 `report` 评分/排序一致；`ext:pdf` 单独输入所有分数为 0 且保持输入顺序；`path:foo bar` 剥离后为 `bar`；`C:\Users\a\report*.txt` 不被剥离（整 token 保留）；`https://example.com/a` 不被剥离。
- 强文件名匹配且近期修改 vs 同名旧文件：近因仍能拉开（不再被 clamp 吞掉）；同名同时间目录排在文件前；不同分时目录不越级。
- 弱文件名 + 强路径 vs 强文件名：按新权重口径锁定排序（记录去截断后的路径权重效果）。
- 本地索引通道 `local_items` 对 `ext:pdf` 不因剥离产生新命中（维持既有语义）。
- `search-file.md` §2/§11、`search.md`、`CHANGELOG.md` 同步；`node tools/docscan.mjs`、`node tools/agent-context.mjs check`、`node tools/test-suite.mjs docs --check` 通过；方案文档落地后移入 `docs/archive/` 并更新 `docs/INDEX.md`。

---

## 8. 风险与回滚

- 加成过强导致「常用项压过更相关项」：跨层与精确标题已被 level 高位硬隔离；同层内 24 分可翻转相近匹配质量属明示取舍（1 字符查询时可能压过 camelCase/词边界优势）。真机反馈不符时只调 `BOOST_CAP`（如降到 12）或 `RECENT_BONUS`（置 0 即纯频次），不新增设置、不改结构。
- 空查询不封顶后高频项（如 `count` 数十次）单调整序：空查询无匹配质量约束，按设计即使用频次主序；如需收缩只调 `FREQ_COEF`。
- 旧使用数据键失配：应用/文件的旧键失效属预期（原本已错位）；命令类稳定键不受影响；设置页「重置使用数据」可随时清空重建。
- 精确标题 level 2 无条件生效：`usage = None` 下顺序可能与旧版不同（有意的行为变化）；旧测试/金图已核对不依赖该同分竞争，落地时同步 `state.rs` 注释承诺。
- 置顶区间保护：`pinned_len` / `recent_len` 与 `items` 布局强耦合（`extract_pinned` 在前、recent 尾追），布局变更（如未来新增宿主分组的插入位置）须同步更新；空查询验收含置顶/最近文件的区间不变量。
- 文件评分改动影响发布前对齐：Everything / es / 本地共用 `score()`，单测锁定单源；去截断后路径项无上界属有意，必要时只对 `path` 项封顶；回滚按阶段独立回退，不牵动协议、设置与存储格式。

---

## 9. 修订记录

| 版本 | 日期 | 变更 |
| :--- | :--- | :--- |
| v1.0 | 2026-12-26 | 首版：稳定使用身份键、有界频次/近因加成、确定性平局与来源序、文件评分语法剥离与去截断 |
| v1.1 | 2026-12-26 | 核对轮修订：① 空查询置顶/最近文件区间保护（修复置顶被常用项压后）；② 空查询不封顶、按 `(raw_boost, count)` 排序；③ 明确同层允许有界翻转、跨层/精确标题硬隔离；④ 精确标题 level 2 不依赖 usage 列为行为变化并同步注释承诺；⑤ `score_needle` 盘符路径/URL 豁免；⑥ Everything 原始序不称 mtime 降序；⑦ 快照分族借用查表零分配 + 带 usage 的 bench；⑧ 维护者确认接受近因 `+5/7 天` |