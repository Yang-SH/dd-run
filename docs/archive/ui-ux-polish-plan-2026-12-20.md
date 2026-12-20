# UI/UX 打磨方案：对标成熟 Windows 中文启动器

> **状态**：已落地 ｜ **版本**：v1.2 ｜ **最后更新**：2026-12-20
> **关联**：[INDEX.md](../INDEX.md) · [user-feature-importance-overview.md](../user-feature-importance-overview.md) · 既有审计与走查：[fluent2-ui-audit-2026-12-05.md](./fluent2-ui-audit-2026-12-05.md) · [ui-walkthrough-2026-12-06.md](./ui-walkthrough-2026-12-06.md) · [icons-typography-plan.md](./icons-typography-plan.md)

**一句话结论**：dd-run 的视觉底座（Fluent 2 token、字号 ramp、semibold 分族、Fluent 图标、材质、浮层入场、a11y、动效开关）已经完整且经过多轮走查，**本轮不推翻、不换皮**；对标 Wox 2.x、Flow Launcher、uTools、Rubick 后，真正的差距集中在四处可小步落地的「观感与手感」：**首屏信息不重复、列表与按钮的过渡动效、中文文案与段落行高、搜索框的一键清除**。全案零新增依赖、零新增设置项、零协议改动，只改宿主绘制层的少量函数与一处扩展分组名。

**落地记录（2026-12-20，v1.2）**：批次 1–3 已按本方案在宿主与 `dd-ext` 内置 Shell 落地（PR 见仓库），零新增依赖、零协议/设置字段改动。落地时两处口径按实测收紧并记录于此：① T3 守卫规则 1 的「CJK」只判汉字（`U+4E00..U+9FFF`）——全角标点紧贴拉丁是正确中文排版（现表存在「通透、GPU 开销」），不纳入相邻禁则；② M4（设置栏目切换内容入场，P2 可选）按 §4 建议不做。金图已由 CI `workflow_dispatch`（`update_snapshots=true`）重生成并随 PR 入库：16 张失配图逐张核对，差异仅限 T3 占位文案（空查询根页）、U1 分组态类别徽标（`n19` 的「Quick links」右侧徽标消失）、M3 清除按钮（`n6` 仅按钮区域）、T2 设置说明行高（4 张设置页 + 高对比设置）；T1 拉丁行名字重因快照夹具未加载 semibold 字体族（`SEMIBOLD_READY=false` 回落 regular）在金图中不可见，由真机走查覆盖。真机走查（§6.3 清单）仍属人工验收轮，结论不回写本文件。

---

## 1. 目标与硬约束

需求 → 方案落点：

| 需求 | 落点 |
|---|---|
| 排版合理、界面简洁清爽 | U1 分组态去重复徽标；U2 分组标题中文化；T3 占位文案与标点规范化 |
| 有交互效果和动效 | M1 列表行 hover/选中过渡；M2 图标按钮与设置导航过渡；M3 搜索框 hover 反馈 + 清除按钮 |
| 中文排版美化 | T1 行名字重统一；T2 多行中文描述行高；T3 文案规范 + 守卫测试；T4 标题字距常量化 |
| 先不考虑 Windows 以外平台 | 仅假设 Windows 字体栈（Segoe UI / Microsoft YaHei UI / Segoe Fluent Icons）与既有 Win32 材质路径；不新增平台分支，共享代码保持可编译 |
| 可实现、无错漏、无冲突、最小改动 | 每项给出精确改动点、依赖的既有原语、测试与回滚方式；不改 token 值、不改几何契约、不改键盘状态机 |

不变量（方案全程遵守）：

- **唯一色源**：不新增或修改任何色值，全部走 `theme::Palette` / `theme::mix`（预乘插值）。
- **动效统一门控**：所有过渡走 `theme::anim_bool`，受设置「界面动效」与系统「减少动画」双重开关控制；关闭时直出终态。
- **包体与依赖**：不新增任何 crate、纹理或字体资源（清除按钮复用既有字形码位）。
- **交互不回退**：全部既有键盘路径、焦点环、UIA 名称、IME 组词守卫、hover 抑制规则（键盘主导 / 唤起未动鼠标 / 模态）原样保留。
- **基线**：2026-12-20 的 `main` 工作树。

---

## 2. 对标：成熟 Windows / 中文启动器的共性

### 2.1 参照对象

| 工具 | 定位与体量 | 值得抄的 UI / UX 事实 |
|---|---|---|
| **Wox**（`Wox-launcher/Wox`） | 中文开发者起源的 Windows 启动器鼻祖，GitHub 约 3 万 star，2.x 以 Flutter 重写 | 按使用频次自动排序；主题可调颜色/字体/尺寸/模糊与工具栏磨砂；2.4.6 起「**工具栏只保留主要操作**」；`Ctrl+P` 显隐预览面板；`Alt+J` 打开 Actions 操作菜单 |
| **Flow Launcher**（`Flow-Launcher/Flow.Launcher`） | Wox 的社区续作，MIT，GitHub 约 1.6 万 star，200+ 插件 | 搜索框 + 结果列表 + 预览面板（`F1`）；行尾显示 `Alt+1…N` 快捷键提示；主题系统可调颜色/字体/透明度/圆角/阴影与窗口动画；`Ctrl+H` 历史、`Tab` 补全；结果行自带图标 + 主标题 + 副标题 |
| **uTools**（闭源，国内用户量最大） | 新一代效率工具平台，v6.x | 「呼之即来，即用即走」的极简外壳；分组结果（文件搜索 / 剪贴板）每组独立；排序 = 使用次数 + 时间衰减；固定在前的常用项；超级面板 |
| **Rubick**（`rubickCenter/rubick`） | 开源 Electron 工具箱，GitHub 约 4.7k star，「致敬 uTools」 | 极简单输入框、用完即走；插件结果列表不堆叠多余 chrome |
| **CurvaLauncher**（`OrgEleCho/CurvaLauncher`） | WPF 开源轻量启动器，多主题多语言 | 图标 + 标题 + 描述的干净列表；主题跟随 |
| Raycast（闭源 macOS，仅作设计语言参照） | 启动器交互标杆 | 焦点集中在输入框与当前选中项；列表行不堆次要信息；交互过渡约 100–150 ms |

### 2.2 共性提炼 → 与本项目的差距

| # | 成熟做法 | dd-run 现状 | 结论 |
|---|---|---|---|
| 1 | 外壳极简，注意力只在「输入框 + 当前选中项」 | 已是 40px 搜索栏 + 40px 行 + 两键位页脚（Wox 2.x「工具栏只保留主要操作」同向） | 保持 |
| 2 | 按使用频次排序常用项 | 已有 frecency（`state.rs` 空查询按使用计数稳定排序；同分 tiebreak） | 保持 |
| 3 | 分组只在启动首屏出现，且**组内不再重复来源** | 有空查询分组，但每行右侧仍输出类别徽标，与组头重复 | **U1** |
| 4 | 中文产品的分组标题用中文 | `shell.rs` 的分组名中英都是 `Shell`，中文首屏出现英文组头 | **U2** |
| 5 | 交互反馈平滑（约 0.1 s 过渡，不打断键盘流） | `anim_bool` / `entrance` / `mix` 齐备，设置页开关、单选卡、按钮、搜索框下划线都已接；**列表行、图标按钮、设置导航选中仍是 0 ms 硬切** | **M1 / M2** |
| 6 | 输入一键可撤销（清除按钮），hover 有轻反馈 | 搜索框仅聚焦下划线；有文字时只能逐字删（Esc 语义是返回 / 隐藏） | **M3** |
| 7 | 中文排版：混排、字距、行高、标点 | 字体栈、semibold 分族阈值、标题 0.05em 字距已做；仍有行名字重不一致、多行描述行高偏挤、占位标点偏挤 | **T1 / T2 / T3 / T4** |

### 2.3 对标矩阵（采纳与不采纳）

| 参照能力 | 决定 | 理由 |
|---|---|---|
| 按使用频次排序（Wox / uTools） | 已有，不动 | frecency 与 N11 置顶已覆盖；uTools 的「时间衰减」留作以后评估 |
| 预览面板（Wox `Ctrl+P` / Flow `F1`） | **不做** | 涉及布局分栏、预览渲染与协议扩展，超出本轮 UI 打磨；现有检索直达、`Ctrl+Enter` 定位与右键菜单已覆盖主要场景 |
| 行内 `Alt+1…N` 快捷键徽标（Flow） | **不做** | dd-run 已有 `Ctrl+1..9` 直选，但行尾已有中段路径/进程名等有效信息，加徽标会争抢宽度并降低简洁度；键位可经 `?` 速查页发现 |
| 主题编辑器 / 主题市场（Wox / Flow） | **不做** | 现有 token 主题 + 材质 + 背景图 + 密度 + 透明度已参数化；新增配置面会让设置页膨胀 |
| 超级面板 / 选中文本取词（uTools） | **不做** | 新能力，不属本轮 |
| 「进入应用」组内次级入口（uTools） | 等价已有 | 目录项回车即进入（`Page` 命令） |
| 过渡时长 100–150 ms（Raycast 类） | **采纳** | 复用既有 `FASTER`（0.10 s）档，不新增时长 token |
| 极简分组与信息去重（Wox 2 / Raycast） | **采纳** | U1 |
| 一键清除输入（通用交互） | **采纳** | M3 |

---

## 3. 现状核对（代码级）

### 3.1 已经做对、不要重复造的部分

- **Token 与对比度**：亮/暗两套 `Palette` 有 parity 与对比度单测守卫；行 hover / 选中 / 按下、玻璃填充由 `theme::row_fills` 统一产出。
- **字体**：拉丁（Segoe UI Variable→Segoe UI）+ CJK（Microsoft YaHei UI）分层回退；semibold 分族（`< 21pt` CJK 回落 regular，拉丁 600）由 `theme::semibold` / `semibold_title` 收口；标题 CJK 0.05em 字距（`theme::semibold_title`）。
- **动效基础设施**：`theme::anim_bool` / `theme::entrance` / `theme::entrance_offset`、`FASTER=0.10` / `NORMAL=0.20` / `ULTRA_FAST=0.05`、`theme::mix`；`set_ui_animations` 每帧注入开关；快照测试固定 `ui_animations=false`。
- **已接入的动效**：搜索框聚焦下划线（`panel.rs::draw_searchbar`，`ULTRA_FAST`）；设置左栏 hover、单选卡、密度 pill、开关、按钮、文本框 hover（`settings_view.rs` / `settings_view/widgets.rs`，`FASTER`）；确认框 / 右键菜单 / Toast / 热键捕获浮层入场（`theme::entrance`，`NORMAL` + 8px 滑入）；加载骨架 shimmer 与 spinner。
- **无障碍与键盘**：行级 `a11y_selected`、图标按钮悬停名称（tooltip）、焦点环、`Ctrl+1..9`、`Shift+F10`、IME 组词守卫均已在位。
- **已经规范、但缺守卫**：已抽查 `text.rs` 中文文案——不存在 CJK 与拉丁/数字直接相邻，不存在 ASCII `...`，无连续双空格；「行首标点禁则」由 epaint 内建 `is_cjk_break_allowed` 处理（无需自建）。

### 3.2 差距清单

| 编号 | 现象 | 证据位置 | 归类 | 工作项 |
|---|---|---|---|---|
| G1 | 空查询分组态下，行右侧仍显示「命令 / 网页 / 置顶…」类别徽标，与组标题（「计算」「网络搜索」）语义重复；首屏每行多一处灰色噪声 | `ui/panel.rs::draw_list`（分组渲染）调用 `ui/row.rs::draw_item_row` → `trail_full_for` 末段 `item.result_category` | 排版 / 简洁 | U1 |
| G2 | 中文界面首屏分组标题出现英文 `Shell` | `crates/dd-ext/src/builtins/shell.rs` 三处 `tr("Shell", "Shell")` 的 `section` | 中文排版 | U2 |
| G3 | 行名在空查询（无高亮）走默认 proportional 400，输入后走 `theme::semibold` 族；拉丁标题字重随输入状态跳变，与 B1「行名 semibold 族」及量宽口径不一致 | `ui/row.rs::draw_item_row` 的 `highlight.is_empty()` 分支 vs `title_job` | 排版 / 一致性 | T1 |
| G4 | 列表行 hover / 选中、选中 accent 竖条、图标按钮（齿轮 / 返回）、设置导航选中填充均为 0 ms 硬切 | `ui/row.rs`（`fill` 直取）、`ui/widgets.rs::draw_icon_button`、`ui/settings_view.rs` 左栏 | 动效 | M1 / M2 |
| G5 | 搜索框有文字时没有清除按钮；键盘聚焦前也无 hover 反馈 | `ui/panel.rs::draw_searchbar` | 交互 | M3 |
| G6 | 设置卡多行中文描述行高 12/16（约 1.33），两行说明偏挤 | `ui/settings_view*.rs` 统一的 `.size(12.0).line_height(Some(16.0))` | 中文排版 | T2 |
| G7 | 根页占位「搜索命令…（Ctrl+F 搜文件）」：省略号后紧跟全角左括号，两标点相邻观感偏紧；文案规范无自动守卫 | `text.rs` 的 `ph.root` | 中文排版 | T3 / T4 |
| G8 | 设置左栏切换栏目时右侧内容区硬切（增强项） | `ui/settings_view.rs::draw_settings` 内容区分发 | 动效 | M4（可选） |
| G9 | 标题 CJK 字距 0.05em 在两处分别手写（`size * 0.05` 与 `20.0 * 0.05`），新增标题容易漏写 | `theme/tokens.rs::semibold_title`、`ui/settings_view.rs` 页标题 | 中文排版 / 可维护 | T4 |

---

## 4. 优化方案（逐项）

> 约定：优先级 P0 = 本轮必做（观感收益高、改动小）；P1 = 建议同轮完成；P2 = 可选。每项给出「现状 → 方案 → 验收」，并在 §7 给出风险与回滚。

### U1（P0）分组态隐藏与组标题重复的类别徽标

- **现状**：空查询首屏按 `section` 分组（组标题已有层级），但 `draw_item_row` 仍通过 `trail_full_for` 给每行输出 `item.result_category`（「命令 / 网页…」）；组头「计算」+ 右列「命令」、组头「窗口」+ 右列「窗口」这类重复让首屏显碎。
- **方案**：
  1. `draw_item_row` 增加一个布尔入参 `show_category: bool`（语义：是否允许右列回落到类别徽标）。
  2. `trail_full_for(item, show_category)`：失效直达 / 提示行副标题 / 文件所在目录 / 窗口进程名这四类**有信息量**的右列照旧输出；仅最后的 `item.result_category` 回落在 `show_category == false` 时返回 `None`。
  3. `panel.rs::draw_list` 调用点传 `flat`（非空查询 `true`、空查询分组态 `false`）。嵌套页 / passthrough 仍按 `flat = !query_empty` 走原逻辑。
  4. 测试：更新既有 `trail_full_for` 单测调用签名；新增一条单测锁定「分组态丢弃类别徽标，但保留提示行 / 文件 / 窗口 / 失效直达」。
- **预期效果**：首屏每行只剩「图标 + 名称」，组标题是唯一来源层级；输入查询后扁平列表照旧带类别徽标，信息来源不丢。
- **影响文件**：`crates/dd-gui/src/ui/row.rs`、`crates/dd-gui/src/ui/panel.rs`。
- **验收**：① 空查询首屏任意分组行右侧不出现类别词；② 文件行仍显父目录、窗口行仍显进程名、提示行仍显操作提示、失效直达仍显红字；③ 输入任意查询后类别徽标恢复；④ 开关动效不影响（无动效依赖）。

### U2（P0）「Shell」分组标题中文化

- **现状**：`crates/dd-ext/src/builtins/shell.rs` 的 `section` 在 zh-CN 下也是 `Shell`；而其余内置分组（计算 / 网络搜索 / 窗口 / 应用 / 最近文件）都是中文。
- **方案**：只改三处 **`section`** 为 `tr("终端", "Shell")`；`display_name` 与 `dd-host` 内置注册名（manifest 名 `Shell`）**保持不动**，避免连锁改清单、注册表与契约测试。英文界面仍显示 `Shell`。
- **影响文件**：`crates/dd-ext/src/builtins/shell.rs`（仅字符串参数）。
- **验收**：① zh-CN 首屏分组头为「终端」；② en-US 仍为 `Shell`；③ 设置 → 扩展 中扩展名不变；④ `dd-ext` 现有单测全绿。

### M1（P0）列表行 hover / 选中 100 ms 过渡

- **现状**：`draw_item_row` 单帧读 `selected` / `hovered_now`，`fill` 直接取 `fills.selected` / `fills.hover` / 透明；选中行 accent 竖条同步硬切。鼠标扫动或键盘连按 `↓` 时，高亮整块跳变。
- **方案**（只改 `draw_item_row` 内的填色与竖条绘制，几何/圆角/内距/状态机全不动）：
  1. 稳定动画 id：`ui.id().with(("row-sel", &item.id))`、`ui.id().with(("row-hover", &item.id))`（与既有 `("hit", &item.id)` 同源）。
  2. `let sel_t = theme::anim_bool(ui.ctx(), sel_id, selected, theme::FASTER);`
     `let hover_t = theme::anim_bool(ui.ctx(), hover_id, hovered_now && hover_enabled && !selected, theme::FASTER);`
     —— 选中行不叠 hover 的既有优先级不变；`hover_enabled == false`（键盘主导 / 唤起未动鼠标 / 模态）时目标归零，hover 自然淡出。
  3. 填色：`let base = theme::mix(Color32::TRANSPARENT, fills.hover, hover_t); let fill = theme::mix(base, fills.selected, sel_t);`（`theme::mix` 对预乘分量插值，透明 → 玻璃色即「色 × t 不透明度」，已有单测与注释）。
  4. accent 竖条：几何不变，颜色 alpha × `sel_t`（`< 0.004` 不绘制）。`focus_ring`（键盘焦点环）与 `a11y_selected` 保持即时不插值——焦点指示不延迟。
  5. 不新增 `request_repaint`：`animate_bool_with_time` 在过渡期由 egui 自驱重绘，结束后停止；关闭动效 / 快照测试（`ui_animations=false`）下 `anim_bool` 直出 0/1，结果与现状逐字节一致。egui 源码已核对：新 id 首次调用直接返回目标值（列表重建 / 滚动新露出的行不会从 0 淡入），后续帧按 `elapsed ≤ stable_dt` 线性推进，`0 < v < 1` 时自动 `request_repaint`。
- **预期效果**：鼠标扫过与键盘连按时高亮平滑跟随；键盘一接管，残留 hover 自动淡出而不是瞬间消失。
- **影响文件**：`crates/dd-gui/src/ui/row.rs`。
- **验收**：① 鼠标斜向扫过多行无整块闪烁；② 键盘连按 `↓/↑` 时上一行淡出、下一行淡入，选中始终只有一行；③ 静止指针不抢选中、不残留 hover（为 0 时长即终态）；④ 设置关「界面动效」与系统开「减少动画」时直出终态；⑤ 金图不变。

### M2（P0）图标按钮与设置导航的悬停 / 选中过渡

- **现状**：`ui/widgets.rs::draw_icon_button`（齿轮、返回，以及 M3 新增的清除按钮共用）hover 底与 glyph 提亮 0 ms；`ui/settings_view.rs` 左栏悬停已用 `ht = anim_bool(…, FASTER)`，但**选中填充** `row_selected` 与 accent 指示条仍是直出。
- **方案**：
  - **M2a `draw_icon_button`**：`let ht = theme::anim_bool(ui.ctx(), resp.id.with("hover"), hovered_now && !pressed_now, theme::FASTER);` 底 = `theme::mix(TRANSPARENT, p.control_hover, ht)`（内缩 `shrink` 不变）；glyph = `theme::mix(p.text2, p.text, ht)`；按下态仍直出 `row_pressed` + `p.text`，手型光标与 tooltip 不变。
  - **M2b 设置左栏**：`let st = theme::anim_bool(nav_ui.ctx(), nav_id(cat).with("sel"), selected, theme::FASTER);` 填充 = `theme::mix(现有 hover 混合层, p.row_selected, st)`；accent 指示条 alpha × `st`（`< 0.004` 不绘制）。hover 层仍用现有 `ht`，键盘焦点环不变。
- **影响文件**：`crates/dd-gui/src/ui/widgets.rs`、`crates/dd-gui/src/ui/settings_view.rs`。
- **验收**：① 齿轮 / 返回 / 清除按钮悬停进出平滑；② 设置左栏切换栏目时选中底与指示条平滑接手；③ 关闭动效直出终态；④ 金图不变。

### M3（P1）搜索框：悬停底边 + 一键清除

- **现状**：`draw_searchbar` 只有聚焦底边（2px `accent_stroke`，`ULTRA_FAST` 50 ms 淡入），未聚焦时无 hover 反馈；`query` 非空时只能逐字退格（根页默认 Esc 是「返回上一级 → 隐藏面板」）。
- **方案**（只改 `draw_searchbar` 与其唯一调用点 `panel.rs::draw_panel`）：
  1. **签名**：`draw_searchbar` 现无 `lang` 入参，新增 `clear_label: &str`（唯一调用点传 `self.tr("ui.tooltip.clear")`）。
  2. **hover 底边**：`let hovered = ui.rect_contains_pointer(rect) && ui.is_enabled() && !resp.has_focus();` 过渡复用函数已有的 `animations: bool` 入参口径（与既有下划线同源：`if animations { ctx.animate_bool_with_time(Id::new("dd-searchbar-hover"), hovered, theme::FASTER) } else { f32::from(hovered) }`）。在搜索框底边画 1px `p.border_strong` 底条（圆角同下划线底部两角），alpha × `ht`；聚焦的 2px accent 底边绘制在其上方，hovered 目标在聚焦时已为 0，两者不会叠加出双线。
  3. **清除按钮**：`!query.is_empty() && !busy` 时，在 `content_ui` 右端放 24×24 图标按钮——直接复用 `draw_icon_button(&mut clear_ui, &p, 24.0, '\u{E711}', 2.0, clear_label)`（`\u{E711}` 与 Toast 关闭按钮同码位，字体覆盖已有保障；`shrink = 2.0` 让 24 热区内的 20 视觉底与搜索框右内边距对齐）。`clear_ui` 用 `ui.new_child` 定位在 `rect.right() - 12 - 24 .. rect.right() - 12` 的 24×24 区域（与既有 spinner 的 `ui.new_child` 同惯用法，可与 `content_ui` 并存）。
  4. **宽度预算**：`desired_width` 在有尾部件时取 `(content_ui.available_width() - trailing_w).max(40.0)`，`trailing_w = if busy { 16.0 } else if !query.is_empty() { 28.0 } else { 0.0 }`；`trailing_w == 0` 时保持现有 `f32::INFINITY` 分支不动——busy 时由既有 spinner 占位，二者互斥不并存；有文字时（4px 间隙 + 24px 按钮）末端光标不被按钮盖住，IME 光标上限 `resp.rect.right() - 2.0` 随之自然退到按钮左侧。
  5. **点击行为**：点击 → `query.clear()` → 立即 `resp.request_focus()`（把焦点还给搜索框、光标归零）→ `ui.ctx().request_repaint()`；UIA 名称由 `draw_icon_button` 的 `a11y_label` 承担。
  6. **文案**：`text.rs` 新增 `("ui.tooltip.clear", "清除搜索内容", "Clear query")`；`i18n_table_complete` 单测自动校验两列非空与 key 唯一。
  7. 嵌套页（`is_nested`）同样受益：过滤词可一键清空，语义与根页一致。
- **预期效果**：空查询时右侧干净；输入后出现 ×，点一下回到空态且焦点不丢；输入过程末尾文字始终可见。
- **影响文件**：`crates/dd-gui/src/ui/panel.rs`、`crates/dd-gui/src/text.rs`。
- **验收**：① 空查询无多余元素；② 输入任意文字出现清除按钮，点击后输入框为空、光标在框内、列表回到首屏；③ busy 期间仅 spinner、清除按钮隐藏；④ 根页与嵌套页行为一致；⑤ 键盘 Tab / UIA 可见清除按钮名称；⑥ 含文字的根页 / 嵌套页金图（如有）按预期更新。

### M4（P2，可选）设置栏目切换的内容入场

- **现状**：左栏切换栏目，右侧内容区当帧替换，无过渡。
- **方案（仅在需要时做）**：`WindowState` 增加 `settings_switch_at: Option<Instant>`，由 `set_settings_category` 在「值确有变化」时写入；`draw_settings` 绘制内容区前以 `t = ((now - at) / theme::FASTER).clamp(0, 1)` 计算 `ui.set_opacity(t)` 与 `content_rect` 向下 4px 的偏移；`t < 1` 时 `request_repaint_after`。仅人工切换触发（首次进入设置页不动画），关闭动效直出终态。
- **为何列为可选**：若只由 `set_settings_category` 写入，既有快照夹具（`settings_page_harness` 直接写 `draft.settings_category`）不会触发动画，常规金图不受影响；但仍需逐条检查「点击左栏切栏目」的交互/快照用例是否在同一帧截图（`t = 0` 会截到透明内容），必要时推进帧/时间。收益是锦上添花，不建议为它扩大测试改动面。

### T1（P0）行名字体族统一（空查询 / 搜索态一致）

- **现状**：`draw_item_row` 里 `highlight.is_empty()` 分支写的是 `RichText::new(&item.title).size(m.title_pt)`（默认 proportional 400）；有命中时走 `title_job` → `theme::semibold(m.title_pt)`。量宽却统一用 `font_title = theme::semibold(m.title_pt)`。结果：拉丁标题在空查询（仅 400、偏细）与输入后（600）之间跳字重；B1「行名 semibold 族」实际只在搜索态成立。
- **方案**：无高亮分支改为 `RichText::new(&item.title).font(font_title.clone()).size(m.title_pt)`；其余不动。小字号语义族对 CJK 仍回落 regular（阈值 21），中文行名观感零变化；仅拉丁回到与搜索态一致的 600，且与量宽口径合一。列表行不加 0.05em 字距（保持列表紧凑；0.05em 只给标题类与组头）。
- **影响文件**：`crates/dd-gui/src/ui/row.rs`。
- **验收**：① `Calculator` 等英文行名在输入 / 清空查询时字重不跳变；② 中文行名不变粗；③ 截断判断仍用 `font_title`，不出现误截断；④ 相关金图按预期更新。

### T2（P1）多行中文描述行高：12/16 → 12/18

- **现状**：设置页卡片说明统一 `.size(12.0).line_height(Some(16.0))`（约 1.33 倍）；两行以上中文说明（语言卡、云母材质说明、使用频次卡等）行距偏紧、段落感弱。
- **方案**（**定向替换，不做整文件正则替换**——已核对同类写法里混有非段落用途）：
  1. `theme/tokens.rs` 新增 `pub const DESC_LINE_H: f32 = 18.0;`（doc 注释：设置卡说明段落的中文行高，1.5×；对 Fluent 行高 ramp `12/16` 的唯一有意偏离，只用于可换行的说明段落）。`theme.rs` 桥出。
  2. 替换范围 = **设置卡里可换行的说明段落**（卡标题下的描述句、卡片内注释句；判据：`ui.label`/`Label::new` 的说明性 `RichText`，多带 `.wrap()` 或位于 `ui.vertical` 文本列中）。已核对的**排除项**（保持 16/16 不动，避免控件行高变化或单行盒增高）：`settings_view/widgets.rs` 的滑块百分比数值标签（`"{}%"`）、`hotkey_dialog.rs` 的 `"+"` 与组合键标签、`general.rs` 的键帽组合键标签、所有 `.truncate()` 单行错误行、所有 `.monospace()` 路径/关键字、`search.rs` 的统计/占位小字。替换时不动字号 12、颜色（`text3/text4/danger_text`）、卡片内距 12 与 `SETTINGS_CARD_GAP`。
  3. **高度预判（更正）**：`line_height` 决定 Label 盒高，替换后每条描述（无论单行还是多行）盒高 +2px，多行段落每增一行再 +2px；卡片高度由 `draw_settings_card_frame` 自适应，内容区在既有 ScrollArea 内滚动，因此结论是「每张含说明的卡片自然增高约 2px/行」，不是「单行高度不变」。
  4. 只影响设置页：Tooltip（12/16 单行）、Toast、键帽、页脚等表外文本不动。
- **影响文件**：`crates/dd-gui/src/theme/tokens.rs`、`crates/dd-gui/src/theme.rs`、`crates/dd-gui/src/ui/settings_view/{appearance,general,search,extensions,hotkey_dialog}.rs`（不含 `widgets.rs` 的百分比标签）。
- **验收**：① 设置页所有说明段落（单行 / 多行）行距更舒展、无行尾挤压；② 滑块 %、键帽组合键、`+`、等宽路径、单行错误行等高不变；③ 窄面板（最小宽）下换行无溢出/截断，四栏底部滚动可达；④ 设置页金图按 CI 重生成（高度变化符合「+2px/行」预期）。

### T3（P1）占位文案与中文标点规范化 + 守卫测试

- **现状**：`ph.root` = 「搜索命令…（Ctrl+F 搜文件）」：省略号与全角左括号相邻（`…（`），在 40px 输入框里两个标点把提示切成碎块；中文文案规范目前只靠人工遵守。
- **方案**：
  1. 文案：`ph.root` 中文改为「**搜索命令，或按 Ctrl+F 搜文件**」，英文改为「**Search commands, or press Ctrl+F for files**」（一句可读的完整提示句，消除 `…（` 相邻，保留 `Ctrl+F` 的可发现性；英文竖线/反引号等符号一律不用）。
  2. 守卫测试（`text.rs` 的 `tests` 模块，新增一条表驱动用例；规则顺序已按实测口径写死）：
     - zh-CN 值中 CJK 字符与 ASCII 字母/数字不得直接相邻（**先剔除 `{name}` 这类占位符再判**，否则「扩展 {id} 已…」会误报）；
     - 任一文案不得出现 ASCII `...`（省略号统一 `…`）；
     - 不得出现连续两个半角空格（**对原始串判**，不可在剔除占位符后判——剔除后占位符两侧空格会相邻造成假阳性）；
     - 全角圆括号 `（` `）` 必须成对。
     已按上述口径对现表全量核验：全部条目零违规，新增 key 同样满足，测试只防回归；若将来确有意为之的外文/网址例外，以显式白名单常量注明原因，不做正则豁免。
  3. 核对 `a11y_tests.rs` 中自写的示例字符串不受影响（该用例只在 `a11y_name(&resp, "搜索命令")` 里自传示例串，不读 `ph.root`）。
- **影响文件**：`crates/dd-gui/src/text.rs`。
- **验收**：① 守卫测试通过；② 根页空查询占位显示新文案；③ 搜索框 UIA 名称随占位同步；④ 含占位的金图按预期更新。

### T4（P1）标题字距常量化

- **现状**：CJK 标题 0.05em 字距在 `theme::semibold_title` 写作 `size * 0.05`，在 `settings_view.rs` 的页标题手写 `20.0 * 0.05`。
- **方案**：`theme/tokens.rs` 增 `pub fn title_tracking(size: f32) -> f32 { size * 0.05 }`（doc：0.05em，仅对含 CJK 的标题类文字生效；列表行名不加字距），`theme.rs` 桥出；两处改调该函数。纯收口，无视觉变化。
- **影响文件**：`crates/dd-gui/src/theme/tokens.rs`、`crates/dd-gui/src/theme.rs`、`crates/dd-gui/src/ui/settings_view.rs`。
- **验收**：金图像素零变化；`cargo test` 现有排印单测全绿。

---

## 5. 实施顺序、改动面与工作量

| 批次 | 工作项 | 涉及文件 | 改动量 | 依赖 |
|---|---|---|---|---|
| 1 · 排版与文案 | U1、U2、T1、T3 | `ui/row.rs`、`ui/panel.rs`、`dd-ext/builtins/shell.rs`、`text.rs` | 小（每处十余行） | 无 |
| 2 · 过渡动效 | M1、M2 | `ui/row.rs`、`ui/widgets.rs`、`ui/settings_view.rs` | 小 | 无（复用 `anim_bool` / `mix`） |
| 3 · 交互与中文细节 | M3、T2、T4 | `ui/panel.rs`、`text.rs`、`theme/tokens.rs`、`theme.rs`、`ui/settings_view/{appearance,general,search,extensions,hotkey_dialog}.rs` | 小（T2 为定向替换，非整文件正则） | 无 |
| 4 · 收口 | 金图重生成（CI）、真机走查截图、CHANGELOG、归档 | 见 §6 | — | 批次 1–3 |

总量基线：不新增依赖、不新增设置项、不改协议、不改 token 色值、不改几何常量；批次 1–3 可各自独立成 PR，也可合并为一个 PR（推荐一个 PR，便于一次金图重生成）。

---

## 6. 验证与验收

### 6.1 自动检查（每个 PR 前）

- `node tools/test-suite.mjs run quality --platform windows`（fmt / clippy / docscan / agent-context）
- `node tools/test-suite.mjs run core --platform windows`（含 `dd-gui`、`dd-ext` 单测）
- `node tools/docscan.mjs`、`node tools/agent-context.mjs check`、`node tools/test-suite.mjs docs --check`
- 工具链按 `AGENTS.md`：`cargo +stable-x86_64-pc-windows-gnu …`

### 6.2 金图（快照）处理

- 快照测试固定 `ui_animations = false`、zh-CN、650×440：**M 系动效项不会改变任何金图**（`anim_bool` 在关闭态直出 0/1，`mix` 在端点精确返回原色）。
- 布局类项的金图影响面（按夹具逐条核对后更正）：
  - **U1**：多数现存空查询夹具的 `result_category` 为 `None`（`PanelItem::new` 默认），不会变化；唯一变化是 `n19_invalid_direct_marker` 的「直达」有效行（分组头已是 `Direct`，右列重复的 `Direct` 徽标消失）。新增的分组态单测负责覆盖其余分支。
  - **T1**：所有含拉丁行名的根页 / 嵌套页金图（`empty_query_*`、`results_selected`、`nested_page`、`n16_window_category`、`n19_invalid_direct_marker`、`high_contrast_root` 等）行名字重 400→600。
  - **T2**：设置页金图（`settings_appearance / settings_general / settings_search / settings_extensions`、`high_contrast_settings` 等）描述盒高 +2px/行。
  - **T3**：所有根页搜索框空查询金图（占位文案变化）。
- 按既有流程走 CI 的 `workflow_dispatch`（`update_snapshots=true`）重生成正典图，人工核对重生成差异只包含上述四类（U1 徽标消失、拉丁行名字重、设置描述高度、占位文案）。本机 opt-in 比对失配是已知环境差异（见 `snapshot_tests.rs` 头注），不以本机结果为准。

### 6.3 真机走查清单（`DDRUN_STAY_VISIBLE=1`）

| 场景 | 核对点 |
|---|---|
| 首屏（空查询，新配置） | 分组头「终端 / 计算 / 网络搜索 / 窗口」；组内行无重复类别词；行名无斜体/粗细跳变 |
| 鼠标扫动 | 行 hover 平滑淡入淡出；静止指针不抢选中；键盘接管时 hover 淡出无残影 |
| 键盘连按 `↑/↓` | 选中块 100 ms 平滑跟随；焦点环只在键盘导航可见时出现 |
| 输入查询 | 出现清除按钮；点清除后输入框为空、光标在框内、列表回首屏；busy 时仅 spinner |
| 设置 → 四栏 | 卡片描述多行行距舒展；左栏选中填充过渡平滑；齿轮 / 返回 hover 平滑 |
| 主题与材质 | 亮 / 暗 × 无材质 / 云母 / 亚克力 × 高对比主题，各过渡颜色正常（`mix` 预乘） |
| 动效开关 | 设置关「界面动效」与系统开「减少动画」：全部过渡直出终态，无卡顿 |
| 输入法 | 微软拼音组词、回车上屏、清除按钮点击不打断组词 |
| 密度档 | 紧凑 / 标准 / 宽松三档行高下过渡与截断正常 |

走查截图落地时存 `docs/archive/`（与既有走查同规约）。

### 6.4 性能

- M1 每行每帧最多 2 次 `animate_bool_with_time` 查询（egui 内部哈希表，量级同既有 `hit` id）；过渡结束即停止重绘，不引入常驻帧。
- 输入过滤与排序路径（`state.rs::recompute_visible`、`fuzzy`）零改动；不新增字体/纹理/分配热点。

---

## 7. 风险与回滚

| # | 风险 | 可能性 | 影响 | 缓解 / 回滚 |
|---|---|---|---|---|
| R1 | 行过渡导致高亮「追不上」快速键盘导航 | 低 | 手感 | 用既有 `FASTER=0.10`；`anim_bool` 每帧向目标收敛，不排队；不满意可单点回退 M1（独立函数内几行） |
| R2 | hover 动画与 `keyboard_leading` / 用户设置关闭动效冲突 | 低 | 视觉 | 目标值仍由既有状态机决定，动画只负责插值；关闭动效直出终态（已有测试与金图覆盖） |
| R3 | 清除按钮抢焦点 / 与 spinner 重叠 | 低 | 交互 | busy 时隐藏；宽度预算显式扣除；点击后显式 `request_focus`；UIA 名称齐备 |
| R4 | U1 隐藏徽标后用户不知结果来源 | 低 | 信息 | 空查询分组标题即来源；非空查询照旧显示徽标；文件 / 窗口 / 提示 / 失效四类右列保留 |
| R5 | T2 行高改动引起卡片高度变化、窄面板溢出 | 低 | 布局 | Frame 自适应高度；走查覆盖最小面板宽；金图由 CI 重生成核对 |
| R6 | U2 改名影响测试或文档引用 | 低 | 构建 | 只改 `section` 字面量；`dd-ext` 单测与契约测试核对；英文列不动 |
| R7 | 金图重生成混入非预期差异 | 中 | 回归网 | 批次 1–3 合并一个 PR，仅触发一次重生成；逐张核对差异清单 |

回滚粒度：每项改动相互独立（不同函数 / 不同字面量），任一不满意可按项 `git revert` 补丁；M 系不改变关闭动效路径，回退零副作用。

---

## 8. 明确不做（及原因）

- 预览面板（Wox `Ctrl+P` / Flow `F1`）：布局与协议扩展，超出 UI 打磨范围。
- 行内快捷键徽标（Flow `Alt+1…N`）：与右列路径 / 进程名争抢宽度，且 `?` 速查页已可发现 `Ctrl+1..9`。
- 主题编辑器 / 主题市场 / 新设置项：设置页膨胀，现有参数化主题与材质已够用。
- 超级面板 / 选中文本取词：新能力。
- 面板窗口的 OS 级出入场动画：受 cloak / 材质 / DWM 限制，收益低、风险高。
- 中文小字号加粗：维持 21pt 阈值现状（小字号雅黑 700 会糊字，已有真机结论）。
- 图标底板容器（Raycast / Wox 2 风格）：观感收益不确定、会牵动全部图标路径与金图，留待出样张后单独立项。
- 自建避头尾：epaint 已内置行首禁则（`is_cjk_break_allowed`）；行尾开引号属上游限制，记录不改。

---

## 9. 对标来源

- Wox 官网与更新日志：[wox.one](http://www.wox.one/) · [Wox 2.4.6 changelog（工具栏只保留主要操作 / 内置主题微调 / 预览面板开关 / 磨砂）](https://www.woxlauncher.com/zh/changelog/2.4.6.html) · [Wox GitHub README（Actions `Alt+J`、插件与 AI 主题）](https://patch-diff.githubusercontent.com/Wox-launcher/Wox)
- Flow Launcher：[官网（约 1.6 万 star、主题可调颜色/字体/透明度/圆角/阴影、预览与 Alt+1 行内提示）](https://flow-launcher.com/) · [中文功能与快捷键表（`F1` 预览、`Tab` 补全等）](https://cloud.tencent.cn/developer/article/2399602?policyId=1003) · [主题与窗口动画设置截图](https://gitee.com/mirrors/flow-launcher)
- uTools：[官网（呼之即来即用即走、万能输入框、超级面板）](https://u.tools/?c=kel1dhqdmn) · [帮助中心（匹配推荐 / 分组结果示例）](https://u-tools.cc/docs/guide/about-uTools.html) · [更新日志（排序 = 使用次数 + 时间衰减、固定常用）](https://www.u-tools.cn/changelog/)
- Rubick：[文档（开源极简插件化工具箱）](https://rubickcenter.github.io/docs/) · [作者介绍（对标 uTools 的极简操作体验）](https://juejin.cn/post/6992368964047208479)
- CurvaLauncher：[腾讯云介绍（WPF 轻量、多主题多语言启动器）](https://developer.cloud.tencent.com/article/2436857?policyId=1004)

---

## 10. 落地约定

1. 批次 1–3 合入后，本文件状态改「已落地」并按 `docs/INDEX.md` 规约移入 `docs/archive/`；同步 `CHANGELOG.md`（文案与观感项记 `Changed`，清除按钮记 `Added`；不涉及协议与设置字段）。
2. `docs/INDEX.md` 登记行随归档同步更新。
3. 真机走查结论（含「不做」项的再次确认）写进归档走查记录，不在本文件追加过程流水。

---

## 11. 可行性核验记录（v1.1，2026-12-20）

按「代码逐条对账」核验全部工作项，结论：**P0/P1 各项均可行，无需新增依赖或架构改动**；核验中发现 4 处需按上文更正/收紧的实现口径，已回写进对应小节。

| 核验点 | 核对方式 | 结论 |
|---|---|---|
| `draw_item_row` 唯一调用点与参数可扩展性 | 全仓 grep 仅 `panel.rs::draw_list` 一处调用，函数已带 `#[allow(clippy::too_many_arguments)]` | U1 可行；`trail_full_for` 仅 `row.rs` 内使用，8 处单测调用需随签名更新 |
| 真实条目是否都带分组标题（U1 不丢来源） | `aggregator::to_panel_item`：`section = cmd.section.unwrap_or(扩展名)`，`result_category` 非空 | 可行；仅测试夹具（`PanelItem::new`）section/category 为空，不影响产品 |
| `shell.rs` 分组名位置 | 三处 `section: Some(tr("Shell","Shell"))`，`display_name` 另有其值 | U2 仅改三处字面量，可行 |
| 行名两分支字体族不一致（T1 的前提） | `row.rs`：非高亮分支 `RichText::size`（proportional 400），高亮分支 `title_job → theme::semibold`；量宽两处均用 `font_title` | 成立；`theme::semibold` 导出、`SEMIBOLD_CJK_MIN_PT` 分族已就绪 |
| 动效原语语义 | 读 `theme.rs::anim_bool` / `palette.rs::mix` / egui `context.rs::animate_bool_with_time` + `animation_manager.rs` | `anim_bool` 关闭动效直出 0/1；`mix` 预乘 lerp 在 0/1 精确等于端点；egui 新 id 首次直返目标、过渡期自动 `request_repaint`。M1/M2 关闭动效与现状逐字节一致 |
| 行动画 id 稳定性 | 既有 `ui.id().with(("hit", &item.id))` 依赖同一 `ui.id()` 跨帧稳定（点击状态机） | 同基座派生 `("row-sel"/"row-hover", id)` 不冲突、稳定 |
| `hover_enabled` / 键盘主导 / 模态链路 | `panel.rs` 把 `hover_visual` 作 `hover_enabled` 传入 `draw_item_row`；行内 `hovered_now = hover_enabled && rect_contains_pointer` | M1 目标值沿用既有状态机，不新增分支 |
| 图标按钮与设置导航现状（M2） | `draw_icon_button` 有 `resp`（可派生 `.with("hover")`）、`hover_ok`（模态阻断）、a11y/tooltip/焦点环；设置导航已有 `ht`（hover）但 `selected` 填充与指示条直出 | 可行；保留 `pressed_now` 与文字颜色直出 |
| 清除按钮（M3） | `draw_searchbar` 唯一调用点在 `panel.rs::draw_panel`，当前无 `lang` 入参，用 `animations: bool` 参数与 `resp.request_focus()`；`\u{E711}` 已被 `toast.rs` 使用（字形覆盖有先例）；`ui.new_child` 与 `content_ui` 可并存（spinner 即同法）；IME 光标上限随 `resp.rect` 收缩 | 可行，但须加 `clear_label: &str` 入参、复用 `animations` 口径；`trailing_w==0` 保持 `INFINITY` 原分支（已回写） |
| T2 的 `line_height(Some(16.0))` 用法审计 | 逐处看上下文：混有滑块百分比（`widgets.rs`）、`"+"`/组合键标签（`hotkey_dialog.rs`）、键帽（`general.rs`）、`.truncate()` 错误行、`.monospace()` 路径 | **原「全量替换」不可行**，已收紧为「仅设置卡说明段落」并列明排除项；且每条描述盒高都会 +2px/行（已更正） |
| T3 守卫规则在现表的可满足性 | 临时脚本按 4 条规则全量扫 `I18N` 表 | 现表零违规；规则须「占位符剔除后判相邻、原始串判双空格」，否则误报（已回写） |
| T4 字距两处手写 | `tokens.rs::semibold_title`（`size * 0.05`）与 `settings_view.rs` 页标题（`20.0 * 0.05`） | 可行，零视觉变化 |
| M4 可选项的测试影响 | `settings_page_harness` 直接写 `draft.settings_category`，不经 `set_settings_category`；egui 0.36 `Ui::set_opacity` 存在 | 可选方案可行；仅需留意「点击切栏目」的交互/快照用例 |
| 避头尾是否需自建 | epaint 0.36 `is_cjk_break_allowed` 已实现行首禁则（标点类字符前不可断行） | 维持「不做」，原结论成立 |
| 金图影响面 | 读 `snapshot_app_with`（`ui_animations=false`）与各夹具字段 | M 系零影响；U1 仅影响 `n19`；T1/T2/T3 影响范围已按夹具更正（见 §6.2） |

**预期效果判断**：U1/U2/T3、M1/M2、M3 为「肉眼可见」的观感与手感收益（首屏更干净、过渡更顺、输入可一键撤销）；T1 是可见的一致性修复（拉丁行名统一 600，中文不变）；T2 为舒适度微调（说明文字行距 +2px）；T4 纯收口。全部项均不触碰键盘状态机、协议、配置与色值，收益与风险匹配，**建议按 §5 批次 1–3 一次 PR 落地并同批重生成金图**。