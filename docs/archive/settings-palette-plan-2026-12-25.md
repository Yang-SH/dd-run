# 设置页与启动面板配色优化方案（2026-12-25）

> **状态**：已落地（2026-12-25 合入 main，PR #74） ｜ **版本**：v3.2 ｜ **最后更新**：2026-12-25

## 1. 目标与原则

- **v1.0**：中性灰微调（降描边、收控件底、禁用/辅助文本），解决对比度硬伤，但整体仍「太素」。
- **v2.0**：引入 **Brand Wash 品牌轻染**语法（固定比例混品牌蓝），设置页与启动面板共用一套选中/悬停/主操作语义。
- **v3.0**：解决「**大标题和小标题不分、有的标题有图标有的没有、排列散**」——建立 L0–L3 四级文字层级、彩色图标体系、100% 统一卡头，并按页面重排设置项。
- **v3.1**：逐条对照代码核对（卡名 / 键名 / 图标有无 / 排列 / 对比度复算），修正导航图标着色与选中底色相冲突、选中行匹配高亮对比度回归、Everything 与索引范围置灰的错误假设等 10 项（详见 §14）。
- **v3.2**：对照 Fluent 2 / Wox 2.1 / rlauncher 再核对：字阶收回 Fluent ramp（16 / 12 / 14，弃 22 / 15 / 13——22 会踩 CJK 700「设置」糊字，三档也都越出 ramp 门禁）；彩色只保留「L1 徽章」一层（导航图标回到中性、L2 去 glyph）；L2 改小号灰字 + 渐隐线的分区标签规格；补齐配方勘误（亮色 hover 描边、顶栏渐变、渐隐线方向、描述行高）与 HC 回退清单（详见 §14）。

**六条原则**：

1. **只用一支品牌蓝做面**：有色表面一律 `mix(基面, 品牌蓝, 比例)`（面用 `accent`，描边 / 光晕 / 顶栏起色等「线」用 `accent_stroke`）；分栏目色相只用于图标徽章与极少量 chip。
2. **一层选中语法**：选中 = 品牌蓝轻染底 + `accent_stroke` 线；设置页、左栏导航、启动面板列表行共用同一 `wash` 配方。
3. **层级靠「字号 + 颜色 + 装饰 + 图标规格」区分**：L0 页标题、L1 卡标题、L2 小标题、L3 设置项名，任何两级之间至少差两项。字重不参与中文层级——`semibold()` 的 `SEMIBOLD_CJK_MIN_PT = 21`：21px 以下 CJK 一律回落 regular（拉丁仍 600），≥21px 才是雅黑 Bold 700（会糊字，只留给 title2 24px 起）；本方案所有标题 ≤ 20px，中文都是 regular。
4. **每一级都有自己统一的规则（零例外）**：L1 卡标题 = 28×28 彩色圆角徽章；L2 小标题**一律不带图标** = 小号灰字 + 渐隐线；L3 行名无图标、沿用 40px 左槽。
5. **不动 Fluent token 真值**：`crates/dd-gui/src/theme/palette.rs` 既有字段与 `theme/tests.rs` parity 守卫保持原样；新值走派生层 `SurfacePalette`。
6. **高对比度优先**：HC 下派生层颜色整体回退现行取值、装饰性新元素不绘制（§7 回退清单），根页 HC 金图与无障碍门槛零变化；设置页仅字阶变化（L1 16/22、L2 12/16），HC 设置金图随之更新并目检（§12）。

## 2. 现状诊断

### 2.1 层级不清的根因（代码实测）

| 层级 | 现状规格 | 问题 |
|---|---|---|
| 页面大标题「设置」 | 20px / 600，`text` | 只比下方大 6px，缺少专属标识 |
| L1 卡片标题 | 14px / 600，`text` + 20px 灰 glyph（`text2`） | 与 L2、L3 同字号同字重同颜色 |
| L2 卡内小标题（材质 / 着色 / 不透明度 / 窗口圆角 / 面板边框） | 14px / 600，`text`，无图标 | 和卡片标题一模一样，只差一个图标，读起来像同级标题 |
| L3 设置项名（搜索应用 / 开机自启 / Esc 键行为…） | 14px / 600，`text` | 同上，三级挤在同一规格 |
| 图标颜色 | 统一 `text2`（暗 #adadad / 亮 #616161） | 全灰、无栏目色相，不承担层级也不给页面节奏 |

### 2.2 图标有无对照（现状）

| 页面 | 有图标（20px 灰 glyph） | 无图标 / 无卡头 |
|---|---|---|
| 外观 | 主题外观、窗口材质与边框、列表密度、恢复默认外观（背景图卡已隐藏） | 材质卡内 5 个分组小标题无图标 |
| 常规 | 打开面板时显示、全局热键、开机自启、语言、预热容量、命令热键、自定义命令、文本片段、导入 / 导出设置、使用数据、关于、诊断、按键与交互（卡头 `draw_keys_card_header` 在 `search.rs`，实际渲染在常规页） | — |
| 搜索 | 搜索引擎 | **搜索行为卡整卡无卡头、无标题、无图标**；**索引范围卡** 16px 空槽无图标；**搜索历史卡** 16px 空槽无图标 |
| 扩展 | 扩展管理 | 屏蔽名单编辑区无小标题图标 |

### 2.3 排列问题

- **搜索页**：4 张卡顺序为「行为（4 行开关，无卡头）→ 索引范围 → 搜索引擎 → 历史」；「Everything 搜索」开关在行为卡里，它的下游「索引范围」却在下一张卡，依赖关系被拆开；首卡无标题导致它与后三张卡的节奏断裂。
- **常规页**：13 张全宽卡单列平铺、无分组；「命令热键」被 9 张卡隔在「全局热键」之后（排在「关于」之后才出现）；「诊断」穿插在「按键与交互」之后而非置底。
- **外观页**：「窗口材质与边框」一张卡塞了 5 个分组（材质 / 着色 / 不透明度 / 窗口圆角 / 面板边框），高度失衡，且 5 个分组小标题与卡标题同级。
- **通用**：卡片之间只有 12px 间距、无分区行；内容行缩进统一写成 `CARD_ICON + 12`（`CARD_ICON = 20`，即 32px），部分无图标卡用 16px 空槽占位，换 28 徽章后需整体改为 40px 并统一槽位。

### 2.4 对比度实测（沿用 v1）

| 元素 | 暗色现状 | 对比度 | 亮色现状 | 对比度 |
|---|---|---|---|---|
| 卡描边 | #666666 | 对卡面 2.20 | #d1d1d1 | 1.46 |
| 未选控件底 | #141414 | 1.46 | #f5f5f5 | 1.04 |
| 选中控件底 | #293f52 | 1.16 | #e7eff5 | 1.11 |
| 禁用文本 | #5c5c5c | 1.89 | #bdbdbd | 1.80 |

## 3. 配色语法：Brand Wash

| 语义 | 配方 | 暗色结果 | 亮色结果 |
|---|---|---|---|
| `wash(base, strong)` 选中底 | `mix(base, accent, 0.36 / 0.16)` | 画布 #203c55，卡面 #27425b | 画布 #d9e7f4，卡面 #d4e3f0 |
| `wash(base, soft)` 悬停 / 氛围 | `mix(base, accent, 0.10 / 0.06)` | 画布 #272e35 | #f1f6fb |
| 顶栏渐变起色 | `mix(panel, accent_stroke, 0.10 / 0.05)`（终点 = `panel`；**不是** `wash_soft`——后者与面板同色，看不出渐变） | #2c353d → #292929 | #f3f8fc → #ffffff |
| `glow` 聚焦光晕 | `accent_stroke @ α 12–20%` | #479ef5 低透明度 | #0f6cbd 低透明度 |
| 卡片 hover 描边 | `mix(现行卡描边, accent_stroke, 0.45)`（暗 `border` #525252 / 亮 `border_strong` #d1d1d1，与 §8 静态描边同源） | #4d749b（对卡面 2.58） | #7aa4c8（对卡面 2.52） |
| 主操作底 | `accent` + 白字 | #115ea3 + 白（6.66） | #0f6cbd + 白（5.38） |

## 4. 文字层级：L0–L4（v3.2 按 Fluent ramp 重排）

> 字重标注是语义值：`semibold()` / `semibold_title()` 按字号取族，**< 21px 的中文渲染为 regular**、拉丁为 600。下表所有 ≤ 20px 的层级在中文里都不靠字重区分，靠字号 / 颜色 / 装饰 / 徽章。

| 层级 | 用途 | 规格（全部落在 Fluent ramp 10/12/14/16/20/24/28/32/40） | 颜色 | 专属标识 |
|---|---|---|---|---|
| **L0** 页面大标题 | 「设置」 | **20/28**（不变；`semibold(20.0)` + 0.05em 字距） | `text`（对面板 14.55 / 15.52） | 左侧 **4×20 圆角 2 品牌蓝竖条**（`accent_stroke`）+ 顶栏渐变 |
| **L1** 卡片标题 | 每张卡标题 | **16/22 · 600**（14 → 16；`semibold_title(…, 16.0)`：16/22 + CJK 0.05em 字距） | `text`（对卡面 12.63 / 14.87） | 左侧 **28×28 彩色圆角 6 图标徽章**（§5.2） |
| **L2** 卡内小标题 / 分区标题 | 材质 / 着色 / 不透明度 / 圆角 / 边框；常规页分区名；屏蔽名单 | **12/16 · 600**（14 → 12；`semibold_title(…, 12.0)`，caption1Strong 档） | `text2`（对卡面 8.69 / 9.63，对面板 10.01 / 10.05） | **无图标**；右侧 1px 渐隐线（§5.3） |
| **L3** 设置项名 | 行项名称 | **14/20 · 400**（`body1`；语义由 600 改 400，中文观感不变、仅英文界面由 600 变 400） | `text` | 无图标（沿用 40px 左槽对齐） |
| **L3′** 设置项描述 | desc | 12/18（现行 `DESC_LINE_H`，不变） | `text3`（5.63 / 5.93） | — |
| **L4** 辅助 / 元信息 | 计数、版本、提示 | **12/16 · 400**（中文不小于 12；纯数字 / 拉丁角标可用 10/14） | `hint_text`（暗 #a3a3a3 / 亮 #707070，对卡面 5.01 / 4.74） | — |

**效果**：页标题（20 + 蓝条 + 顶栏）、卡标题（16 + 彩徽章）、小标题（12 灰字 + 渐隐线）、项名（14 常规白字）四者互不混淆，任意两级差 ≥ 2 项（字号 + 颜色 / 装饰 / 徽章）；全部字号落在 `no_off_ramp_font_sizes_in_ui_sources` 的 ramp 内。L2 比 L3 小一档不是笔误——它是「分区标签」语义（与 Wox 2.1 设置页的 12px 灰字分区标题 + 14px 白字项名同构）。

> v3.0 的 22 / 15 / 13 已废弃：22 越出 ramp 且 ≥ 21 会触发 CJK 700（重踩 2026-12-13 修掉的「设置」糊字），行高 30 在 `line_height_for` 里也不存在（20→28、22→32）；15 / 13 同样不是 ramp 档位（页标题走 `semibold(20.0)`、L2 走 `semibold(14.0)`，改成 22 / 13 都会被 ramp 门禁扫到）。

## 5. 彩色图标体系（v3.0 新增）

### 5.1 栏目色相（每页一个主色相，全页卡片共用）

| 页面 | 色相 | 暗色前景 | 亮色前景 | 徽章底（暗 / 亮） | 徽章字形对比 |
|---|---|---|---|---|---|
| 外观 | 紫 | #b18cf7 | #7a52c4 | #4f475e / #ebe6f4 | 3.32 / 4.48 |
| 常规 | 蓝 | #479ef5 | #0f6cbd | #374b5e / #dee9f3 | 3.21 / 4.37 |
| 搜索 | 青 | #4cc9d6 | #0e7887 | #395457 / #deeaec | 4.12 / 4.21 |
| 扩展 | 橙 | #f5a93f | #a85c00 | #5e4d36 / #f0e7dc | 4.10 / 4.09 |
| 计算 / 成功类点缀 | 绿 | #54b054 | #0e700e | 不做徽章（仅 `cat_chip` 前景，对 chip 底 4.11 / 5.42） | — |

- **页色相只在 L1 卡头徽章出现**（每页一个色相；同一页的卡共用，不做逐卡多色）。绿色沿用现行 `Palette::success`（#54b054 / #0e700e，不新增前景 token），用于「计算」类别 chip 与成功类点缀。
- 左栏导航保持中性（v3.2）：**未选**图标与文字均 `text2`（现行不变）；**选中**图标与文字统一 `text`（对选中底 11.42 / 12.33）+ 左缘 `accent_stroke` 指示条 + 选中底 `wash_strong`；hover 叠 `wash_soft`、文字提亮 `text`（亮色 `wash_soft` 对白底仅 1.06，hover 主线索是文字提亮）。
- L2 小标题不带 glyph（§5.3），色相前景只出现在徽章底上：门槛 = 对徽章底 ≥ 3.0（3.21–4.48，见上表）。
- 类别 chip（启动面板，5 组）底 = `mix(panel, 前景, 0.16 / 0.10)`：前景对 chip 底 4.02–5.42，入 `SurfacePalette`（§7）。

### 5.2 L1 卡头徽章规格

- 尺寸 28×28、圆角 6；底 = `mix(card, hue_fg, 0.22 暗 / 0.12 亮)`；glyph 16px 居中、色 = 色相前景（+1px 光学下移沿用现规则）；
- 徽章右 12px 为标题列：上行 16/22 `text`（`semibold_title(…, 16.0)`，CJK 带 0.05em 字距），下行 12/18 `text3` 描述（沿用现结构，`DESC_LINE_H`）；
- 材质玻璃态：徽章底改为「色相前景以未预乘 α 0.22（暗）/ 0.12（亮）叠在玻璃卡面上」绘制（不把预乘半透明的 `card_fill` 直接喂给 `theme::mix`，避免 α 被插成不透明）；HC 下回退为现行纯 glyph（20px `text2`，无底块）。

### 5.3 L2 小标题规格（v3.2 改为「无图标分区标签」）

- **无图标**：12/16 `semibold_title(…, 12.0)` `text2` 文字（中文回落 regular + 0.05em 字距）+ 8px 间距 + 1px 横向渐隐线；
- 渐隐线方向：`theme::mix(border, Color32::TRANSPARENT, t)`，**t 自文字右 8px 处沿右向 0 → 1**（左端 = 全色 `border`：暗 #525252 / 亮 #e0e0e0；右端 = 透明）。`theme::mix(a, b, t)` 是预乘分量 `a + (b − a)·t` 四舍五入，`t = 0.8` 得到的是 20% 透明度——不要把方向写反；HC 下不绘制渐隐线（装饰性渐变不画，L2 靠 12/16 字号与 0.05em 字距区分，`l2_divider = None`）；
- 槽位高度 20px，上下留白 4 / 6；与 L1 卡标题形成「16px 白字 + 28 徽章 vs 12px 灰字 + 细线」的明确反差。

### 5.4 补齐清单（全站零例外）

| 页面 | 位置 | 现状 | 方案（v3.2） |
|---|---|---|---|
| 搜索 | 搜索行为卡（拆为「搜索内容」卡） | 无卡头 / 无标题 / 无图标 | 青徽章 + 新标题 `set.search.content.name` + 新描述 `set.search.content.desc` |
| 搜索 | 索引范围（并入「文件搜索」卡） | 16px 空槽无图标 | 青徽章 + 图标（`set.search.file.name/.desc` 为新卡标题/描述） |
| 搜索 | 搜索历史卡 | 16px 空槽无图标 | 青徽章 + 图标 |
| 外观 | 材质卡内 5 个分组小标题 | 无图标、与卡标题同款 | 5 个 L2 小标题（无图标：12/16 `text2` + 渐隐线） |
| 外观 | 拆分后新卡「窗口圆角与边框」 | （新卡） | 紫徽章 + 新标题 `set.shape.name` + 描述 `set.shape.desc` |
| 外观 | 拆分后「窗口材质」卡 | 原 `set.backdrop.name` =「窗口材质与边框」 | 改文案为「窗口材质 / Window material」，描述仍走注册表 `Backdrop::desc_key()`；`set.backdrop.desc` 如无引用一并清理 |
| 扩展 | 屏蔽名单编辑区 | 12px 普通字重 `text`、无图标 | L2 小标题（12/16 `text2` + 渐隐线，无图标） |
| 常规 | 按键与交互卡（`search.rs` 源文件） | 灰 glyph 键盘图标 | 徽章色相按**渲染页**取常规蓝（不是搜索青） |
| 全部 | 现有 20px 灰 glyph 卡头 | 灰色无底 | 全部换 28×28 彩色徽章 |
| 常规 | 页内分区行（新增） | 无 | L2 规格分区标题（无图标；色相只在卡徽章上），见 §6.3 |

> 图标字形一律从项目现有 Fluent glyph 字体里取，不新增图标资源；缺省 glyph 按语义就近选型，落码后在金图逐一确认。

## 6. 设置项排列优化（v3.0 新增）

### 6.1 通用规则

1. 卡内统一三段栅格：左 40px（= 徽章 28 + gap 12）留白列 → 中列（项名 + 描述）→ 右列控件（开关 / 下拉 / 按钮右对齐）；内容行缩进由 `CARD_ICON + 12` 改为 `BADGE + 12 = 40`。
2. 同页不同分区之间：`24px` 留白 + L2 分区标题行；同分区卡片间距保持 12。
3. 依赖相关项同卡相邻：开关（Everything）与其下游（索引范围）；破坏性/重置类卡片一律置底。
4. 每张卡最多 3 个 L2 分组，超出则拆卡（外观拆「材质」与「形状」）。

### 6.2 外观页（紫）

**现顺序**：主题外观 → 窗口材质与边框（材质 / 着色 / 不透明度 / 窗口圆角 / 面板边框 五段合一）→ 列表密度 → 恢复默认外观 →（背景图卡已隐藏）

**v3.1**：

1. **主题外观**（三选 radio-card，不变；紫徽章）
2. **窗口材质**（紫徽章；沿用 `set.backdrop.name` 并把文案改为「窗口材质 / Window material」，描述仍走 `Backdrop::desc_key()`）：L2「材质」pills → L2「着色」（模式 pills + 自定义色 + 强度）→ L2「不透明度」滑杆
3. **窗口圆角与边框**（新卡、紫徽章；新增 `set.shape.name` / `set.shape.desc`）：L2「窗口圆角」pills → L2「面板边框」pills
4. **列表密度**（紫徽章）
5. **恢复默认外观**（置底，保留危险次级按钮）

### 6.3 常规页（蓝）

**现顺序**：打开面板时显示 → 全局热键 → 开机自启 → 语言 → 预热容量 → 自定义命令 → 文本片段 → 导入 / 导出设置 → 使用数据 → 关于 → 命令热键 → 按键与交互 → 诊断

**v3.1（v3.2 沿用，按分区，L2 分区标题行 + 24px 间距；分区名用新增词条，如 `set.group.boot` / `set.group.keys` / `set.group.ext` / `set.group.tools` / `set.group.data` / `set.group.about`）**：

| 分区（L2，无图标） | 卡片顺序（均为现行卡名） |
|---|---|
| 启动与界面 | 打开面板时显示 → 全局热键 → 开机自启 → 语言 |
| 快捷键 | 命令热键 → 按键与交互（Esc / 退格 / 单击 / 动效） |
| 扩展与性能 | 预热容量 |
| 效率工具 | 自定义命令 → 文本片段 |
| 数据 | 导入 / 导出设置 → 使用数据 |
| 关于与诊断 | 关于 → 诊断（置底） |

要点：「命令热键」回到「全局热键」同一「快捷键」分区；「按键与交互」卡（源文件在 `search.rs`，渲染在常规页）从 `settings_view.rs` 的硬编码插入点移入常规分区序列；「诊断」从中间移到最末。

### 6.4 搜索页（青）

**现顺序**：行为卡（搜索应用 / Steam 游戏 / 内联搜索文件 / Everything 搜索，无卡头）→ 索引范围 → 搜索引擎 → 搜索历史

**v3.1**：

1. **搜索内容**（青徽章，新卡头；新增 `set.search.content.name` / `.desc`）：搜索应用 → Steam 游戏 → 内联搜索文件
2. **文件搜索**（青徽章；新增 `set.search.file.name` / `.desc`）：卡头内嵌「Everything 搜索」开关 + L2「索引范围」（下拉）+ Custom 时展开的自定义目录编辑器。索引范围**保持可用**（Everything 不可用时仍走内置索引，现行语义与文案不变，不新增置灰逻辑）
3. **搜索引擎**（青徽章，不变）
4. **搜索历史**（补青徽章）：记录开关 + 清空按钮

### 6.5 扩展页（橙）

保持单卡；卡头换橙徽章；内部动作顺序：待处理（待批准 / 失败 / 清单异常）在顶部汇总（现状已有）→ 各行条目；「用户屏蔽名单」编辑区（`set.apps.blocklist.name`）改用 L2 小标题（无图标）；可选在条目多时加 L2「已启用」分组线。

## 7. 派生层：`SurfacePalette`

**新增**：`theme` 模块下新增子模块 `surface_palette`（拟新增文件，需在 `crates/dd-gui/src/theme.rs` 注册 `mod surface_palette;`），由 `Palette::of(dark)` 经 `theme::mix` 推导（已核对：`theme::mix` 为预乘分量逐通道 sRGB 线性插值并四舍五入，`accent_soft` 的 `gamma_multiply` 与其等价），两页共用，构造入口 `SurfacePalette::of(dark: bool)`：

```
SurfacePalette {
  wash_strong_on_panel, wash_strong_on_card, wash_soft_on_panel, topbar_wash, glow,
  card_stroke, card_stroke_hover, ctl_fill, ctl_stroke, ctl_hover,
  nav_sel, nav_hover, row_sel, row_sel_glass, row_sel_highlight,
  disabled_text, hint_text, l2_divider,
  hue_{appearance,basic,search,extensions}_fg / _badge_bg, hue_success_fg,
  cat_chip_{app,cmd,web,file,calc}
}
```

- 常规主题按 §3、§5、§8 取值；`topbar_wash` = `mix(panel, accent_stroke, 0.10 / 0.05)`；版本 chip 直接用 `wash_soft_on_panel` 底 + `accent_stroke` 字，不另设字段；`cat_chip_*` = `mix(panel, 对应色相前景, 0.16 / 0.10)`；`hue_success_fg` = 现行 `Palette::success`；`topbar_wash` / `glow` / `l2_divider` 为 `Option<Color32>`（仅 HC 为 `None`）。
- HC 回退：`SurfacePalette::of(dark)` 内**先判 `high_contrast()`**，为 `Some` 时颜色字段逐项取现行 `Palette` 等价物（`nav_sel` / `row_sel` → `row_selected`，`nav_hover` → `control_hover`，`card_stroke` / `card_stroke_hover` / `ctl_stroke` → `border_strong`，`ctl_fill` → `input_fill`，`ctl_hover` → `control_hover`，`disabled_text` → `text_disabled`，`hint_text` → `text4`，`row_sel_glass` → 现行 `row_fills` 玻璃分支值，`row_sel_highlight` → `accent_stroke`；`topbar_wash` / `glow` / `l2_divider` → `None`（HC 不绘制）；`hue_*_fg` → `text2`、无徽章底块；`cat_chip_*` → `chip_bg`）。**不能靠 `Palette::of(dark)` 的返回值反推**——HC 下它返回的是 HC 调色板，派生出的 mix 不是现行色。
- 玻璃 / 云母态 `wash_*` 与徽章底以未预乘 RGB + alpha 输出，保留透光。
- **HC 不绘制 / 回退的装饰性新元素**（保证根页 HC 金图逐像素不变）：搜索框 glow 外环、页脚品牌渐变顶边、分组前缀圆点、Enter 实心主键帽（回退现行中性键帽）、搜索 glyph 着色（回退 `text2`）、类别 chip（`chip_bg` + `text3`）、设置页顶栏渐变与徽章底块（纯 glyph 20px `text2`）。

## 8. 设置页配色（承接 v2.0）

| 元素 | 暗色：现状 → 本方案（v3.2） | 亮色：现状 → 本方案（v3.2） |
|---|---|---|
| 卡片描边 / hover | #666 → **#525252**；hover 填充 #3d3d3d + 描边 **#4d749b** | #d1d1d1；hover 填充 #f5f5f5 + 描边 **#7aa4c8** |
| 未选控件底 / 描边 | #141414 → **#2b2b2b**；#666 → **#5a5a5a** | #f5f5f5 → **#ededed**；#d1d1d1 |
| 选中控件底 / 描边 | #293f52 → **#27425b**（@36%）；#479ef5（对底 3.71） | #e7eff5 → **#d4e3f0**（@16%）；#0f6cbd（4.11） |
| 左栏选中底 / hover | #383838 → **#203c55**；#3d3d3d → **#272e35** | #ebebeb → **#d9e7f4**；#f0f0f0 → **#f1f6fb** |
| 左栏未选图标 / 选中图标与文字 | 未选图标与文字保持 `text2`（现行不变）；选中图标与文字 = `text`（对选中底 11.42）+ 指示条 `accent_stroke` | 同左（未选 `text2`；选中 `text` 12.33；指示条 `accent`，与 `accent_stroke` 同值） |
| 顶栏氛围 / 细线 | 72px 渐变 #2c353d → #292929（`topbar_wash` = `mix(panel, accent_stroke, 0.10)`）；1px 品牌渐变线 | #f3f8fc → #ffffff（`mix(panel, accent_stroke, 0.05)`）；1px 品牌渐变线 |
| 版本徽标 chip | 中性 `chip_bg` → `wash_soft_on_panel` 底 **#272e35** + 文字 `accent_stroke`（4.89）；仅在 `draw_version_chip` 内实现，**不改** `draw_ext_chip`（页脚嵌套页 ext_id 徽标仍用 `chip_bg` + `text3`）；HC 回退 `chip_bg` | **#f1f6fb** + **#0f6cbd**（4.95） |
| 返回按钮 hover | `control_hover` → `wash_soft` | 同左 |
| 禁用文本 / 暗色辅助文本 | #5c5c5c → **#808080**（3.20）；#999 → **#a3a3a3**（5.01） | #bdbdbd → **#8f8f8f**（3.10）；#707070 不变 |

## 9. 启动面板联动（承接 v2.0）

| 区域 | 现状 | 本方案（v3.2） |
|---|---|---|
| 搜索框 | 2px 蓝底线 + 灰 glyph | 聚焦叠 `glow` 外环（暗 18% / 亮 14%）；底线两端 20px 渐隐；glyph 聚焦或有输入 → `accent_stroke`（对输入框底 #141414 / #f5f5f5：6.56 / 4.94） |
| 选中行 | `row_selected` 灰 #383838 / #ebebeb | **#203c55 / #d9e7f4**（wash-strong over 画布）；标题 `text` 11.42 / 12.33，三级文本 5.09 / 4.92 |
| 匹配高亮 | `accent_stroke` 叠加：普通行 5.18/5.38（暗/亮面板），**hover 行 3.87（暗，已低于 4.5）**，选中行 4.18/4.52；改用 wash 后跌到 4.07/4.28 | 所有行统一新 token `row_sel_highlight`：**暗 #70b3fa / 亮 #0b5ea8**——对普通底 6.59 / 6.60、hover 底 4.92 / 5.79、选中底 `#203c55` 5.18 / `#d9e7f4` 5.25，全部 ≥4.5（同时修掉现行暗色 hover 行不达标） |
| 选中行材质玻璃档 | 白 26α / 黑 26α | `accent_stroke` 未预乘 α 18% / `accent` α 12%，保留透光 |
| hover 行 | #3d3d3d / #f0f0f0 | 保持中性，与选中蓝以「色相」区分 |
| 页脚 | 纯灰 + 1px border 顶边 | 1px 品牌渐变顶边；**Enter 实心主键帽**（accent 底白字 6.66 / 5.38）；Esc 保持中性；齿轮 hover 叠 `wash_soft` |
| 分组标题 / 类别徽标 | 中性 chip | 分组前缀 6px 品牌蓝圆点；行右列类别轻色 chip（应用蓝 / 命令青 / 网页紫 / 文件橙 / 计算绿，底 = `cat_chip_*` = `mix(panel, 前景, 0.16 / 0.10)`）；HC 不绘制圆点、chip 回退 `chip_bg` + `text3` |

## 10. 代码落点

| 文件 | 改动 |
|---|---|
| `crates/dd-gui/src/theme/` 下新增子模块 `surface_palette`（拟新增文件），并在 `crates/dd-gui/src/theme.rs` 注册 | `SurfacePalette::of(dark)`、HC 回退、对比度单测 |
| `crates/dd-gui/src/ui/settings_view/widgets.rs` | 新增 `draw_card_badge`（28 徽章）、`draw_card_header`（徽章 + L1 16/22 标题 + 12/18 描述）、`draw_section_title`（L2 12/16 `text2` + 渐隐线，**不取 glyph**）；行名改为 14/20 常规（`draw_setting_row_desc` 等去掉 `semibold(14.0)`）；`draw_version_chip` 自带轻染底/字（不动 `draw_ext_chip`）；`draw_settings_card_frame`、`draw_radio_card`、`draw_density_pill`、`accent_soft`、输入框 / 下拉框底与描边、控制主色 |
| `crates/dd-gui/src/ui/settings_view.rs` | 页标题保持 20/28 + 蓝条（字号不变）；顶栏渐变；导航未选保持中性（不改色相）、选中态 / hover 蓝调；`draw_settings_content` 页内卡序列（常规分区、搜索重排、外观拆卡）；行缩进常量统一为徽章槽 40（拟新增 `CARD_BADGE = 28`） |
| `crates/dd-gui/src/ui/settings_view/appearance.rs` | 拆出「窗口圆角与边框」卡、窗口材质卡改标题、材质卡 5 个 L2 小标题（无图标 L2 规格）、紫徽章挂载 |
| `crates/dd-gui/src/ui/settings_view/general.rs` | 卡片重排为 6 分区 + L2 分区标题行、徽章色相（常规蓝） |
| `crates/dd-gui/src/ui/settings_view/search.rs` | 「搜索内容」卡补卡头、Everything 开关并入「文件搜索」卡、索引范围改 L2、搜索历史卡补徽章；`draw_keys_card_header` 同步换 `draw_card_header` 且色相按渲染页取**常规蓝** |
| `crates/dd-gui/src/ui/settings_view/extensions.rs` | 橙徽章、用户屏蔽名单 L2 小标题（无图标） |
| `crates/dd-gui/src/text.rs` | 新增中英双语词条：`set.search.content.name/.desc`、`set.search.file.name/.desc`、`set.shape.name/.desc`、6 个常规分区名；调整 `set.backdrop.name` 文案并清理 `set.backdrop.desc`（如无引用）；通过 `i18n_table_complete_both_langs` 与 `i18n_copy_follows_chinese_typography_rules` |
| `crates/dd-gui/src/ui/panel.rs`、`crates/dd-gui/src/ui/row.rs`、`crates/dd-gui/src/theme/backdrop.rs` | 启动面板搜索框光晕、glyph 着色、选中行 wash（含 `row_fills` 三态玻璃）、匹配高亮改 `row_sel_highlight`、页脚渐变与主键帽、齿轮 hover、类别 chip（取 `cat_chip_*`）；HC 下按 §7 回退清单不绘制 / 取现行色 |

## 11. 分阶段实施

| 阶段 | 内容 | 风险 | 回退 |
|---|---|---|---|
| **P0 层级 + 彩色图标** | `SurfacePalette` + HC 回退（含 §7 回退清单）；L0–L3 字阶（页题 20/28 不变 + 蓝条、卡题 16/22、L2 12/16 `text2` 无图标 + 渐隐线、项名 14/20 常规、描述 12/18）；28 彩色徽章统一所有卡头、补齐搜索内容 / 索引范围 / 搜索历史 / 用户屏蔽名单卡头、材质 5 小标题改 L2 规格；顶栏渐变 + 版本 chip 轻染（不动 `draw_ext_chip`）；wash 选中 / 悬停 / 描边 / 禁用文本 | 低—中：设置页绘制层 + 1 个派生模块 + `text.rs` 词条（含中英与文案测试）；HC 回退保证无障碍不变 | 单提交回滚 |
| **P1 排列重排** | 外观拆卡（窗口材质 / 窗口圆角与边框）；常规 6 分区重排 + 分区标题行（命令热键归位、按键与交互入列、诊断置底）；搜索合并「搜索内容」「文件搜索」（Everything 开关 + 索引范围同卡，索引范围保持可用）并重排；内容行缩进统一 40px | 中：改的是卡片组织与调用序列，需逐页真机走查与新词条校对；Everything 与索引范围的合并涉及行/控件迁移，回归时核对 `search.rs` 现有 Everything / 索引范围测试 | 独立提交回滚（依赖 P0 的 L2 / 徽章组件） |
| **P2 启动面板联动** | 搜索框光晕 + glyph 着色；选中行 wash（含三态玻璃 `row_fills`）；匹配高亮统一 `row_sel_highlight`；页脚渐变 + Enter 主键帽；齿轮 hover；分组圆点 + 类别轻色 chip | 中：`row_fills` 服务扁平 / 分组 / 嵌套页与三态材质，金图全量变化 | 独立分支 / 单提交回滚 |
| **P3 可选（暂不做）** | 主按钮 / 滑杆微渐变；玻璃卡半透明描边；扩展条目多时 L2「已启用」分组线 | 中：材质叠层目检成本高 | 独立分支评估 |

## 12. 验收

**单测（`theme/surface_palette` 同级）**：

- 对比度门槛（亮暗双套）：`text` / `text2` / `text3` 对 `wash_strong_*` ≥ 4.5；`accent_stroke` 对 `wash_strong_*` ≥ 3.0（选中控件描边，3.71 / 4.11）；`text2` 对卡面 ≥ 4.5（L2）；`disabled_text` ≥ 3.0；`hint_text` ≥ 4.5；`wash_strong_on_card` 对 `ctl_fill` ≥ 1.10 仅作防回归下限（亮色 1.12——**不得靠加浓亮色 wash 提升**：0.20 时 text3 掉到 4.49）；卡片 hover 描边对卡面 ≥ 2.0（2.58 / 2.52）；主键帽白字 ≥ 4.5；每个页色相前景对徽章底 ≥ 3.0（3.21–4.48）；每个 `cat_chip_*` 前景对其 chip 底 ≥ 3.0（4.02–5.42）；版本 chip 文字对底 ≥ 4.5；**`row_sel_highlight` 对 `row_sel` / `row_hover` / 面板均 ≥ 4.5**。
- 派生确定性：所有 `wash_*` / `topbar_wash` / `card_stroke_hover`（`mix(现行卡描边, accent_stroke, 0.45)`）/ 徽章底 / `cat_chip_*` / `row_sel_highlight` / `l2_divider` 等于 `mix` 公式结果（按 §3、§5、§8 口径）。
- 顺序守卫：暗色 `wash_strong_on_panel` 与 `accent_compound`、`row_hover` 互不相等且色相不同；`text2` 与 `text` 不同（L2 ≠ L1）。
- 卡头守卫：设置页所有 `draw_settings_card_frame` 调用点（含隐藏的背景图卡与新拆卡）都经 `draw_card_header` 绘制卡头；每个 L2 小标题 / 分区标题都经 `draw_section_title`（不绘制 glyph）。
- HC 回退：HC 激活时 `SurfacePalette` 颜色字段与现行 `Palette` 等价字段逐项相等（映射见 §7）；`high_contrast_root` 金图预期**逐像素不变**（若 CI 显示变化，说明 §7 回退清单有漏——glow / 顶栏渐变 / 页脚渐变 / 分组圆点 / Enter 实心键帽 / 类别 chip 着色 / 徽章底块任一漏回退都会变）；`high_contrast_settings` 会因 L1 16/22、L2 12/16 的字阶变化与卡头增高而更新，需人工目检「无彩色徽章、无徽章底块、无 wash 底色」。
- 词条：`i18n_table_complete_both_langs`（新 key 中英齐全）、`i18n_copy_follows_chinese_typography_rules`（中文文案标点 / 空格规则）保持通过。

**金图（CI `update_snapshots`）**：设置页四张（`settings_appearance` / `settings_general` / `settings_search` / `settings_extensions`）与根页全部金图（`empty_query_dark` / `empty_query_light` / `results_selected` / `loading_dark` / `nested_page` / `n6_title_highlight` / `n16_window_category` / `n19_invalid_direct_marker` / `help_page` / `confirm_critical` / `ctx_menu` / `toast_error`——均含搜索框 / 页脚 / 行，P2 会整体变化）；高对比度：根页金图预期不变，设置页金图因 L1 16/22、L2 12/16 字阶与卡头增高而更新（按上条目检）；另新增两张亮色设置页金图（如 `settings_appearance_light`、`settings_general_light`，需在 `snapshot_tests.rs` 增加亮色设置场景）作为亮色回归基线。

**真机走查**：暗 / 亮 × 材质四档（无材质 / 云母 / 云母 Alt / 亚克力）；逐页核对：① 四层级一眼可分（20 + 蓝条 / 16 + 徽章 / 12 灰字 + 线 / 14 常规）；② 每张卡都有彩色徽章、每个小标题都是「小号灰字 + 渐隐线」且无图标，无缺漏；③ 同页卡徽章色相统一、切换栏目后徽章色相随之变化、左栏未选图标保持中性、选中项保持 text + 蓝条；④ 排列顺序符合 §6；⑤ 选中与 hover 不混（亮色导航 hover 靠文字提亮）；⑥ 禁用行可读；⑦ 匹配高亮在普通 / hover / 选中行都清晰；⑧ HC 下无彩色徽章 / 无蓝染 / 无 glow / 无渐变线；⑨ 英文界面下 L3 行名由 600 变 400 后的层次观感。

## 13. 非目标与风险

- **不做**：自定义配色 / 主题编辑器 / 用户可选强调色；不改控件尺寸与正文行高（仅标题层级调整：L1 卡片标题 14/20→16/22、L2 小标题 14/20→12/16、L3 行名 600→400 而 14/20 不变；页标题保持 20/28 不变；描述 `DESC_LINE_H`=18 不变）；不改设置项语义与存储；不动 Toast、对话框、托盘、右键菜单配色（`accent_soft` 原函数保留给 `ui/states.rs` 等既有调用方）。
- **风险**：① 新词条需同步中英两套，并过 `i18n_table_complete_both_langs` 与 `i18n_copy_follows_chinese_typography_rules`；② 拆卡 / 合并卡会改变 `settings_*` 金图整体布局，需 CI 统一重新生成并人工目检；③ 彩色徽章在材质玻璃态下需真机确认透光不发灰；④ 亮色 `wash_strong_on_card`（#d4e3f0）与未选底（#ededed）亮度接近（1.12），真机确认蓝灰可辨（同色系上限，勿再加浓：0.20 时 text3 降到 4.49）；⑤ 匹配高亮改走 `row_sel_highlight` 已避开「选中蓝底上蓝字对比跌破 4.5」的回归（旧 #479ef5/@选中底 4.07、#0f6cbd/亮选中底 4.28 均不达标）；⑥ 搜索页合并 Everything 开关与索引范围时，必须保持「Everything 不可用回退内置索引」的现行语义，不得给索引范围加置灰；⑦ 字阶只动 L1 16/22、L2 12/16、L3 14/20 400——中文在 <21px 本就回落 regular，L3 字重变化只影响英文界面，需英文走查；L2 为中文最小档 12/16，1x 缩放真机确认可读；⑧ 亮色左栏 hover `wash_soft` 对白底仅 1.06，hover 主线索是文字 text2→text 提亮，不以此判「hover 不明显」为缺陷。

## 14. 版本记录

| 版本 | 日期 | 说明 |
|---|---|---|
| v1.0 | 2026-12-25 | 初稿：中性灰微调（降描边、收控件底、禁用/辅助文本） |
| v2.0 | 2026-12-25 | 重做：Brand Wash 语法与 `SurfacePalette`；设置页选中 / 导航 / 顶栏 / 徽章着色；启动面板联动（搜索框光晕、选中行 wash、主操作键帽、类别 chip） |
| v3.0 | 2026-12-25 | 新增 L0–L3 文字层级（22 / 15 / 13 / 14 四重区分）、栏目色相彩色图标体系（28 徽章 + L2 彩色 glyph）、卡头补齐清单（搜索内容 / 索引范围 / 历史 / 屏蔽名单 / 材质 5 小标题）、四页排列优化（外观拆卡、常规 6 分区、搜索合并文件搜索、扩展分组）（字阶与 L2 glyph 已被 v3.2 取代） |
| v3.1 | 2026-12-25 | 核对修订：① 左栏导航改为「未选图标着页面色相、选中白字 + 蓝条」（原「选中图标着色相」与蓝色选中底冲突）；② 匹配高亮新增 `row_sel_highlight`（原 accent_stroke 在选中底上 4.07 / 4.28 < 4.5，且现行暗色 hover 行 3.87 本就不达标）；③ 卡名 / 键名对齐代码实际值（列表密度、按键与交互、文本片段、自定义命令、导入 / 导出设置、扩展管理；新增 `set.search.file.*`、`set.shape.*` 并明确 `set.backdrop.name` 改文案）；④ 按键与交互卡徽章按渲染页取常规蓝；⑤ 版本 chip 只在 `draw_version_chip` 内轻染，不改 `draw_ext_chip`；⑥ 删除索引范围「置灰」错误说法（现行无此联动且与回退语义冲突）；⑦ 规则修正「每卡 ≤3 个 L2 分组」；⑧ 玻璃徽章底改未预乘叠色；⑨ 补全金图清单（help_page / n19_invalid_direct_marker）、HC 金图预期不变、文案测试与 `theme.rs` 注册；⑩ 搜索 glyph 对比更正为 6.56 / 4.94 |
| v3.2 | 2026-12-25 | 二次核对（对照 Fluent 2 / Wox 2.1 / rlauncher）修订：① 字阶收回 Fluent ramp：L0 保持 20/28（22 越界且 ≥21 触发 CJK 700 重踩「设置」糊字，行高 30 也不存在）、L1 16/22、L2 12/16 `text2`、L3 14/20 400、L3′ 12/18（现行 `DESC_LINE_H`）、L4 12/16；② 彩度收成一层：页色相只在 L1 徽章（导航未选回中性 `text2`、L2 去 glyph）；③ L2 改「无图标小号灰字 + 渐隐线」，方向写明 `mix(border, TRANSPARENT, t)` 自左 0 → 右 1；④ 配方勘误：亮色 hover 描边按「现行卡描边」（#d1d1d1）得 #7aa4c8、暗色 #4d749b；顶栏渐变单独 `topbar_wash = mix(panel, accent_stroke, .10/.05)`，非 `wash_soft`；⑤ `SurfacePalette` 补齐 `topbar_wash` / `cat_chip_*` / `hue_*` 字段与 HC 映射（`SurfacePalette::of` 内先判 `high_contrast()`），新增「HC 不绘制 / 回退清单」；⑥ 对比度门槛去掉「色相对面板 / 对卡面」，加 `cat_chip_*` 前景对 chip 底 ≥ 3.0，`wash_strong_on_card vs ctl_fill` 改注为「仅下限、不得加浓亮色 wash」；⑦ 金图 / 走查 / 非目标 / 风险同步（HC 设置金图因字阶更新，根页 HC 不变） |