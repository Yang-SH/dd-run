# dd-run 界面视觉审计与 Fluent 2 对照报告

> **状态**：生效中（审计基线；A/B/C 三批整改已回勾；A-06 HC、A-08/A-09 无障碍语义已完成） ｜ **版本**：v1.9（v1.9：§8.6 的 S-17 按「关闭 + 排队 + 悬停暂停，动作区受协议冻结阻挡」实况回勾，与整改方案 v1.20 同步） ｜ **日期**：2026-12-05（三轮核对：小控件 / 设置页骨架 / 尺寸档 / 状态与对比度）
> **审计对象**：dd-run v0.4.0（工作副本，`Cargo.toml` 版本 0.4.0）
> **对照基线**：Microsoft Fluent 2（`microsoft/fluentui` master，2026-12-05 拉取）
> **范围**：全部界面截图 + 配色、排印、图标、几何/间距、控件状态、层级/阴影、动效、无障碍与交互语义
> **截图目录**：[`docs/ui-audit-2026-12-05/images/`](./ui-audit-2026-12-05/images/)
> **关联**：[`implementation.md`](./implementation.md)、[`icons-typography-plan.md`](./icons-typography-plan.md)、[`settings-keys-typography-plan.md`](./settings-keys-typography-plan.md)、[`fluent2-ui-remediation-plan.md`](./fluent2-ui-remediation-plan.md)（整改实施方案）、[`INDEX.md`](./INDEX.md)

---

## 0. 摘要

### 0.1 总体结论

当前版本的视觉语言已经**成体系地建立在 Fluent 2 语义 token 之上**，不是零散仿制：

- 中性色（背景 / 描边 / 前景 / 卡片 / 行态 / 遮罩）与 `@fluentui/tokens` 的 alias token **逐值一致**；
- 搜索框（40px / 14px / filled-darker）、对话框（8px 圆角 / shadow64 / 40–50% 遮罩）、菜单（4px 圆角 / 32px 行高 / 4px 内边距）、开关（40×20）等核心组件的**骨架尺寸**与 Fluent 2 同源；
- Mica / Acrylic、系统亮暗、系统强调色着色等 Windows 11 / Fluent 2 材质方向已落地。

主要差距集中在四类**系统性问题**，不是个别页面：

1. **排印层级缺失**：`semibold` 名义族实际映射 regular，所有标题 / 卡片头 / 分组标题 / 按钮强调均为 400；Fluent 2 的强调层级依赖 600。
2. **设置页控件使用自定义 28px / 12px "compact" 档**：Fluent 2 的标准控件尺寸是 24 / 32 / 40，正文与控件文字为 12 / 14 / 16；28px 与 12px 均不在 Fluent 2 尺寸/字号 token 上。
3. **键盘与无障碍缺口**：自绘控件没有 Fluent 焦点环、设置页左栏没有键盘导航、滑杆/单选卡/开关不可键盘操作、模态框没有焦点圈闭；无高对比度主题；品牌蓝文字在暗色卡面仅约 1.78:1（C-09）。
4. **阴影与动效 token 交叉错位**：菜单使用 shadow8（Fluent 菜单为 shadow16），Toast 使用 shadow16（Fluent Toast 为 shadow8）；浮层无进出场动画，动效时长未使用 duration token。
5. **小控件细节未完全落档**：复选框仍是 egui 默认 14px 灰勾、开关暗色开启态偏暗且拇指小 2px、下拉 popup 选项仅 24px、Tooltip 走 egui 默认弹层、列表 Tag 未渲染、设置导航/卡片未使用 Fluent medium 尺寸。

### 0.2 偏差统计

| 级别 | 数量 | 含义 |
|---|---:|---|
| P0（阻断） | 0 | 无不可用 / 崩溃级视觉问题 |
| P1（高） | 8 | 无障碍阻断、关键对比度失败、系统性排印层级失效 |
| P2（中） | 36 | 与 Fluent 2 规格明确不一致，影响一致性/可访问性 |
| P3（低） | 41 | 细节 token、几何、动效与平台差异 |
| 说明项 | 5 | 有意偏离 / 捕获限制 / 平台原生面 |

> 统计口径见 §4 总表（85 项分级偏差 + 5 项说明）；"说明项"不计入偏差。

### 0.3 三轮核对增量（v1.2）

- **新增**：C-09 品牌底 token 误作文字色（1.78:1）、C-10 搜索框恒半透、C-11 小号错误文本 3.6:1、T-12 字段标签 400、T-13 对话框正文 text2、G-13 聚焦线形态、S-14 Slider 颜色角色、S-15 控件默认底、S-16 主按钮无 hover、S-17 Toast 动作/堆叠、S-18 片段表单默认 TextEdit、S-19 egui 默认颜色选择器、I-06 emoji 兜底、I-07 冷启动字体闪烁、A-12 Tooltip 键盘触发、A-13 图标按钮无 tooltip、A-14 只读模式无页内 Banner、F-08 控件状态切换无过渡、S-20 滚动条偏粗常驻。
- **修正**：页脚键帽是 proportional 12（此前误记为 monospace）；F-07 的 Fluent 聚焦过渡是 `durationUltraFast` 50ms（不是 durationNormal 200ms）。

---

## 1. 审计方法与边界

### 1.1 截图生成方式

- 使用项目自带的 `egui_kittest 0.36.2` + wgpu 离屏渲染，逐帧跑真实 `PaletteApp`；
- **真实系统字体栈**：`Segoe UI` + `Microsoft YaHei` + `Segoe UI Symbol` + `Segoe Fluent Icons`（与 `platform::setup_cjk_fonts` 同源），因此中文、图标、字重观感与真机一致；
- 应用**生产主题装配** `theme::apply`（不是 egui 默认视觉），按 1.0 `pixels_per_point` 输出，避免 DPI 缩放干扰；
- 主面板按 650×440（项目默认基准），设置页按 780×700（`SETTINGS_W/H`）；"完整内容"图使用超高画布并自动裁掉底部空白，仅用于一次看完所有卡片；
- 数据为固定夹具：中文标题、三组 section、文件结果行、扩展信任状态、失败状态等。

复现命令（一次性生成器已从源码移除，以下是当时使用的口径）：

```powershell
$env:RUSTUP_TOOLCHAIN='1.98.0-x86_64-pc-windows-gnu'
$env:PATH='G:\mingw64\bin;' + $env:PATH
cargo test -p dd-gui --lib ui_gallery_capture -- --ignored --nocapture
```

### 1.2 未覆盖 / 需真机复核的边界

| 项 | 原因 | 处理 |
|---|---|---|
| DWM Mica / Acrylic 实际材质 | 离屏 wgpu 无 HWND，DWM 材质不参与合成 | 截图只验证**不透明回退路径**；材质观感需真机走查 |
| 托盘右键菜单 | `TrackPopupMenu` 原生 Win32 菜单，不经过 egui 绘制 | 属 Windows 原生面，不纳入 Fluent 2 视觉比对 |
| 键盘焦点态 / 高对比度 | 自绘控件无焦点环可截；无 HC 分支 | 见 §4.5，建议补实现后补图 |
| 真机 DPI（125% / 150% / 200%） | 固定 1.0 ppp | 需真机走查文字截断与命中区 |
| 鼠标按下 / 拖动中态 | 仅截 hover 与焦点行 | 状态色代码可核对，视觉建议补一轮交互录制 |
| Toast 计时 / 动画中间帧 | 静态截图 | 时长与曲线按代码核对 |
| 命令槽热键对话框（`CaptureTarget::CommandSlot`） | 与 15 共用同一 Dialog 组件，仅标题与关键词选择行不同 | 按同一视觉规格评审，不单独出图 |
| 下拉 popup 展开态 | 与右键菜单共用 popup 配方（card 底 / 4px 圆角 / shadow8 / 4px padding） | 规格见 §4.6 F-01 与 §5.8，不单独出图 |
| 自定义着色颜色选择器 | 仅在"着色 = 自定义"时出现，截图为系统强调色档 | 按 S-19 代码证据评审，需补一张自定义档截图 |
| 文本片段添加表单 | 常规页完整图内可见，但默认 TextEdit 样式需放大核对 | 见 S-18 与 §5.7 |
| 窄窗口 460×400 / 长英文文案 | 固定 650/780 宽截图，未覆盖最小宽度与超长 en 标签 | 布局按固定几何预算，建议真机补测截断/换行 |

### 1.3 Fluent 2 基线来源

- 全局 token：`packages/tokens/src/global/{colors,fonts,typographyStyles,spacings,borderRadius,durations}.ts`
- 亮/暗 alias token：`packages/tokens/src/alias/{lightColor,darkColor}.ts`
- 组件实现（用于精确规格）：`react-components/react-{button,input,menu,dialog,toast,switch,slider}`
- 仓库入口：<https://github.com/microsoft/fluentui/tree/master/packages/tokens> 与 <https://github.com/microsoft/fluentui/tree/master/packages/react-components>
- 品牌色说明：`@fluentui/tokens` 默认 brand 为 `#0078D4`（brand80）；本项目采用 **Windows 11 品牌 ramp**（`#0F6CBD` / `#115EA3` / `#479EF5`），这是有意选择，不是错值。

---

## 2. 界面清单（全部截图）

> 除标注外均为暗色主题、100% 缩放。缩略图直接内嵌，原始 PNG 见 `docs/ui-audit-2026-12-05/images/`。

| # | 文件 | 界面 | 尺寸 | 关键状态 |
|---|---|---|---|---|
| 01 | `01-root-results-dark` | 主面板 | 650×440 | 分组结果 + 第三行选中 |
| 02 | `02-root-hover-dark` | 主面板 | 650×440 | 首行 hover（与选中态叠加） |
| 03 | `03-root-empty-state-dark` | 主面板空态 | 650×440 | 查询无匹配 |
| 03b | `03b-root-empty-no-commands-dark` | 主面板空态 | 650×440 | 无任何命令 |
| 04 | `04-root-loading-dark` | 主面板加载态 | 650×440 | Spinner + 3 条骨架 |
| 05 | `05-nested-page-dark` | 嵌套页 | 650×440 | 返回按钮 + 页标题 placeholder + ext_id 徽标 |
| 06 | `06-help-page-dark` | `?` 速查页 | 650×440 | 键位分组 + 选中行 |
| 07 | `07-settings-appearance-dark` | 设置-外观 | 780×700 | 真实窗口首屏 |
| 08 | `08-settings-appearance-full-dark` | 设置-外观 | 780×1326 | 全部卡片 |
| 09 | `09-settings-general-dark` | 设置-常规 | 780×700 | 真实窗口首屏 |
| 10 | `10-settings-general-full-dark` | 设置-常规 | 780×1881 | 全部卡片 |
| 11 | `11-settings-search-dark` | 设置-搜索 | 780×700 | 真实窗口首屏 |
| 12 | `12-settings-search-full-dark` | 设置-搜索 | 780×560 | 全部卡片 |
| 13 | `13-settings-extensions-dark` | 设置-扩展 | 780×700 | 三条扩展 + 信任/失败态 |
| 14 | `14-settings-extensions-full-dark` | 设置-扩展 | 780×372 | 全部卡片 |
| 15 | `15-hotkey-dialog-dark` | 热键捕获对话框 | 780×700 | 模态 + 候选组合 |
| 16 | `16-context-menu-dark` | 右键菜单 | 650×440 | 3 项 + 分隔线 |
| 17 | `17-confirm-dialog-dark` | 二次确认 | 650×440 | 普通确认 |
| 18 | `18-confirm-critical-dark` | 二次确认 | 650×440 | 危险操作 |
| 19 | `19-toast-success-dark` | Toast | 650×440 | success |
| 20 | `20-toast-info-dark` | Toast | 650×440 | info |
| 21 | `21-toast-error-dark` | Toast | 650×440 | error |
| 22 | `22-root-results-light` | 主面板 | 650×440 | 亮色 + 选中 |
| 23 | `23-settings-appearance-light` | 设置-外观 | 780×700 | 亮色首屏 |
| 24 | `24-settings-appearance-full-light` | 设置-外观 | 780×1326 | 亮色全部卡片 |

> 另有 12 张**小控件细节放大图**（checkbox / radio / pill / switch / dropdown / textbox+button / slider / nav / card header / keycap / version chip / toast），见 §5.14 与 `docs/ui-audit-2026-12-05/details/`。

---

## 3. Fluent 2 基线速查

### 3.1 颜色 token（本项目实际值 vs Fluent 2）

| 语义 | Fluent 2 token | 暗色值 | 本项目暗色 | 亮色值 | 本项目亮色 | 结论 |
|---|---|---|---|---|---|---|
| 画布 | `colorNeutralBackground1` | `#292929` | `#292929` | `#FFFFFF` | `#FFFFFF` | 一致 |
| 下沉层 | `colorNeutralBackground2` | `#1F1F1F` | `#1F1F1F` | `#FAFAFA` | `#FAFAFA` | 一致 |
| 输入底 | `colorNeutralBackground3` | `#141414` | `#141414` | `#F5F5F5` | `#F5F5F5` | 一致 |
| 强描边 | `colorNeutralStroke1` | `#666666` | `#666666` | `#D1D1D1` | `#D1D1D1` | 一致 |
| 弱描边 | `colorNeutralStroke2` | `#525252` | `#525252` | `#E0E0E0` | `#E0E0E0` | 一致 |
| 主前景 | `colorNeutralForeground1` | `#FFFFFF` | `#FFFFFF` | `#242424` | `#242424` | 一致 |
| 次前景 | `colorNeutralForeground2` | `#D6D6D6` | `#D6D6D6` | `#424242` | `#424242` | 一致 |
| 三级前景 | `colorNeutralForeground3` | `#ADADAD` | `#ADADAD` | `#616161` | `#616161` | 一致 |
| 四级前景 | `colorNeutralForeground4` | `#999999` | `#999999` | `#707070` | `#707070` | 一致 |
| 卡片 | `colorNeutralCardBackground` | `#333333` | `#333333` | `#FAFAFA` | `#FAFAFA` | 一致 |
| 卡片 hover | `colorNeutralCardBackgroundHover` | `#3D3D3D` | `#3D3D3D` | `#FFFFFF` | `#F5F5F5` | 暗一致；亮色偏灰一档（有意，避免白卡白底不可辨） |
| 行 hover | `colorNeutralBackground1Hover` | `#3D3D3D` | `#3D3D3D` | `#F5F5F5` | `#F5F5F5` | 一致 |
| 行按下 | `colorNeutralBackground1Pressed` | `#1F1F1F` | `#1F1F1F` | `#E0E0E0` | `#E0E0E0` | 一致 |
| 行选中 | `colorNeutralBackground1Selected` | `#383838` | `#383838` | `#EBEBEB` | `#EBEBEB` | 一致 |
| 遮罩 | `colorBackgroundOverlay` | 50% 黑 | 50% 黑 | 40% 黑 | 40% 黑 | 一致 |
| 品牌底 | `colorBrandBackground` | `#106EBE`（web ramp） | `#115EA3`（Win11 ramp） | `#0078D4`（web ramp） | `#0F6CBD`（Win11 ramp） | 有意偏离：品牌 ramp |
| 品牌描边 | `colorBrandStroke1` | `#2899F5`（web ramp） | `#479EF5`（Win11 ramp） | `#0078D4` | `#0F6CBD` | 有意偏离：品牌 ramp |
| 成功 | `colorStatusSuccessForeground1` | `#54B054` | `#54B054` | `#0E700E` | `#0E700E` | 一致 |
| 危险 | `colorStatusDangerForeground1` | `#DC626D` | `#DC626D` | `#B10E1C` | `#B10E1C` | 一致 |

**结论**：中性色映射优秀；品牌 ramp 是唯一系统性色差，且属于 Windows 11 品牌选择。真正的颜色问题不在 token 值，而在**token 角色使用**（骨架、开关关闭态、Toast 表面、危险按钮填充）。

### 3.2 类型 ramp（Fluent 2 全局）

| 样式 | 字号/行高 | 字重 |
|---|---|---|
| caption2 | 10 / 14 | 400 |
| caption1 / caption1Strong | 12 / 16 | 400 / 600 |
| body1 / body1Strong | 14 / 20 | 400 / 600 |
| body2 | 16 / 22 | 400 |
| subtitle2 | 16 / 22 | 600 |
| subtitle1 | 20 / 28 | 600 |
| title3 | 24 / 32 | 600 |
| title2 | 28 / 36 | 600 |
| title1 | 32 / 40 | 600 |

字体族：`Segoe UI Variable`（Windows 11）/ `Segoe UI`（回退）；数字族 `Bahnschrift`；等宽族 `Consolas`。

### 3.3 尺寸 / 圆角 / 间距 / 时长

| 维度 | Fluent 2 |
|---|---|
| 控件高度 | small 24 / medium 32 / large 40 |
| 圆角 | small 2 / medium 4 / large 6 / xlarge 8 / circular |
| 间距 ramp | 0 / 2 / 4 / 6 / 8 / 10 / 12 / 16 / 20 / 24 / 32 |
| 动效时长 | 50 / 100 / 150 / 200 / 250 / 300 / 400 / 500 ms |
| 焦点 | 2px 双色焦点环（`colorStrokeFocus1` / `colorStrokeFocus2`） |
| 阴影 | ambient + key 双层（shadow2/4/8/16/28/64） |

### 3.4 组件基线（用于 §4 比对）

| 组件 | Fluent 2 规格 |
|---|---|
| Button medium | 高 32 / 文字 14/20 **600** / 圆角 4 / padding 5×12 / 最小宽 96 / 图标 20 / pointer |
| Button small | 高 24 / 文字 12/16 400 / 圆角 4 |
| Input medium / large | 高 32 / 40；文字 14/20；圆角 4；outline 或 filled-darker（bg3） |
| MenuPopover | 圆角 4 / **shadow16** / 最小宽 138 / 最大宽 300 / padding 4 / body1 |
| MenuItem | 最小高 32 / padding 6 / 图标 **20** / 内容 gap 4 / hover bg1Hover + 图标品牌色 |
| DialogSurface | padding **24** / 圆角 **8** / **shadow64** / maxWidth **600** / bg1 |
| DialogTitle | subtitle1 **20/28 600** |
| Toast | 固定宽 **292** / padding **12** / 圆角 **4** / **shadow8** / 文字 **14/20 600** / bg1 / 默认 3000ms / 位置 bottom-end 等六向 |
| Switch | 40×20 / 拇指 18 / 关态边框 `colorNeutralStrokeAccessible` |
| Slider | small 16 拇指 + 2 轨 + 24 行；medium 20 拇指 + 4 轨 + 32 行 |

---

## 4. 偏差总表

> 证据列使用源码符号 + 行号（2026-12-05 工作副本）。P1 = 高，P2 = 中，P3 = 低。
> "有意偏离"项保留在表中，便于后续版本复盘。

### 4.1 颜色

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| C-01 | 说明 | 品牌 ramp 与 `@fluentui/tokens` 默认值不同 | 亮 `#0F6CBD`、暗 `#115EA3`、描边暗 `#479EF5` | Fluent 默认 web ramp 为 `#0078D4` / `#106EBE` / `#2899F5`；本项目采用 Windows 11 ramp，属有意选择 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L89-L122) |
| C-02 | P2 | 骨架屏使用背景层 token | `input_fill`（bg3）↔ `panel_2`（bg2）插值：暗 `#141414`↔`#1F1F1F` | Fluent 骨架用 `colorNeutralStencil1/2`：暗 `#575757`/`#333333`，亮 `#E6E6E6`/`#FAFAFA`。现状骨架比画布更暗，像"挖空"而非占位 | [states.rs](../crates/dd-gui/src/ui/states.rs#L70-L76) |
| C-03 | P2 | Toast 表面/描边 | `p.card`：暗 `#333333` / 亮 `#FAFAFA`，另加 1px `border` 可见描边 | Fluent Toast 使用 `colorNeutralBackground1`（`#292929`/`#FFFFFF`）+ 透明描边，靠 shadow8 抬升；现状 Toast 比面板更亮且多一圈描边，层级语义与 Fluent 相反 | [toast.rs](../crates/dd-gui/src/ui/toast.rs#L36-L42) |
| C-04 | P1 | 开关关闭态边框对比不足 | 1px `border_strong`：暗 `#666666` 对卡片 `#333333`，约 **2.2:1**（对画布 `#292929` 约 2.5:1） | Fluent 关态使用 `colorNeutralStrokeAccessible`（暗 `#ADADAD`，约 6.5:1）。WCAG 1.4.11 非文本对比要求 3:1，现状不达标且开关轮廓难辨 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L448-L471) |
| C-05 | P1 | 危险主按钮把"前景色"当填充色 | `p.danger`（`#DC626D` 暗 / `#B10E1C` 亮）填充 + 白字 | 暗色白字对 `#DC626D` 对比约 **3.49:1**，14px 正常文字低于 WCAG AA 4.5:1；且 `dangerForeground1` 不是背景 token。应使用危险背景 token（如 `#C50F1F`）+ 白字 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L140-L147) |
| C-06 | P3 | 输入占位文字使用过亮前景 | 搜索框显式 `text3`（暗 `#ADADAD` / 亮 `#616161`）；设置页 `hint_text` 走 `weak_text_color = text2`（暗 `#D6D6D6`） | Fluent 占位符使用 `colorNeutralForeground4`：暗 `#999999` / 亮 `#707070`；现状占位比 Fluent 更抢眼，尤其设置输入框 hint 达到 fg2 | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L827-L833); [visuals.rs](../crates/dd-gui/src/theme/visuals.rs#L149-L150); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L527-L535) |
| C-07 | P3 | 菜单 token 角色偏差 | 图标恒为 `text2`；菜单项文字默认 `text`（fg1） | Fluent MenuItem 根色为 `colorNeutralForeground2`，hover 图标转 `colorNeutralForeground2BrandSelected`；现状"标签比图标亮一档"，hover 也不提亮图标 | [context_menu.rs](../crates/dd-gui/src/ui/context_menu.rs#L145-L181) |
| C-08 | P3 | 暗色卡片/对话框描边对比偏弱 | `border` `#525252` 对卡片 `#333333` 约 1.6:1、对面板 `#292929` 约 1.8:1 | Fluent Card/Dialog 默认描边为透明，主要靠表面差和阴影；本项目用 1px 弱描边时，阴影又偏轻（见 F-01/F-02），边界识别度不足 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L81-L83); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L50-L56) |
| C-09 | P1 | 把大面积品牌底 token 当文字色 | 扩展待批准提示、热键警示行、超链接使用 `p.accent`：暗 `#115EA3` 对卡片 `#333333` 对比约 **1.78:1** | Fluent 文字/链接应用 `colorBrandForeground1` / `colorBrandStroke1`（暗 `#479EF5`）；现状蓝字在暗色卡面上几乎不可读，属 WCAG AA 失败 | [extensions.rs](../crates/dd-gui/src/ui/settings_view/extensions.rs#L78-L87); [hotkey_dialog.rs](../crates/dd-gui/src/ui/settings_view/hotkey_dialog.rs#L160-L172); [visuals.rs](../crates/dd-gui/src/theme/visuals.rs#L147) |
| C-10 | P3 | 搜索框底色恒为 25% 透明 | `input_fill` alpha=64，无材质回退时与面板合成约 `#242424`（非 bg3 `#141414`） | Fluent filled-darker 在实色面板上应使用不透明 `colorNeutralBackground3`；只有 Mica/Acrylic 生效时才应半透。现状回退态输入框比 Fluent 浅一档 | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L785-L797) |
| C-11 | P2 | 小号错误文本对比不足 | 扩展失败原因/表单错误 **11px**、失效直达行右列 **12px**，均为 `danger`（`#DC626D`）叠在 `card` `#333333` 上，按 sRGB 计算约 **3.6:1** | Fluent 错误文本用 caption1 **12/16** 或 body1，并保证 ≥4.5:1；现状 11px + 低对比红字在暗色卡面上偏难读 | [extensions.rs](../crates/dd-gui/src/ui/settings_view/extensions.rs#L89-L105); [search.rs](../crates/dd-gui/src/ui/settings_view/search.rs#L609-L615); [general.rs](../crates/dd-gui/src/ui/settings_view/general.rs#L668-L672); [row.rs](../crates/dd-gui/src/ui/row.rs#L159-L175) |

### 4.2 排印

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| T-01 | P1 | `semibold` 实际是 regular | `semibold()` 返回 `FontId::proportional`；`seguisb/msyhbd` 不再加载；族名仅指向 regular 链 | Fluent 2 的标题、卡片头、按钮、菜单强调均使用 600。现状所有强调退化为 400，层级主要靠字号/颜色，信息层级明显变平 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L90-L110); [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L275-L287) |
| T-02 | P2 | 设置页标题字号/字重 | 18px regular（+5% 字距） | `subtitle1`：20/28 600。现状小 2px、轻 2 档，且未定义行高 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L113-L128) |
| T-03 | P2 | 设置卡片标题 | 14px regular | `body1Strong` 14/20 600（或 `subtitle2` 16/22 600）。现状卡片标题与正文同重，卡头识别弱 | [appearance.rs](../crates/dd-gui/src/ui/settings_view/appearance.rs#L37-L44) 等四栏卡片 |
| T-04 | P2 | 列表分组标题 | 12px regular + 0.05em 字距 | `caption1Strong` 12/16 600，无额外字距。现状分组标题与行内类型标签同重，"分组"语义弱 | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L609-L617); [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L106-L110) |
| T-05 | P2 | 设置控件文字 | 12px（`CONTROL_FONT_PT`） | Fluent 控件文字为 `body1` 14/20；12px 仅用于 small 档（24px 高）。现状 28px 高配 12px 文字，比例与 Fluent 不符 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L41-L47); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L476-L488) |
| T-06 | P2 | 对话框标题 | 16px，`strong()` | `subtitle1` 20/28 600；标题应明显高于正文 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L60-L69); [hotkey_dialog.rs](../crates/dd-gui/src/ui/settings_view/hotkey_dialog.rs#L50-L68) |
| T-07 | P2 | Toast 文字 | 12px regular | Fluent Toast 为 14/20 **600**。现状 12px + 400，在深色浮层上可读性偏弱、强调不足 | [toast.rs](../crates/dd-gui/src/ui/toast.rs#L29-L50) |
| T-08 | P2 | 全站未使用行高 token | 仅设置字号，行高由字体度量决定（约 1.2×） | Fluent ramp 明确 12/16、14/20、16/22、20/28；现状多行卡片描述、菜单、对话框正文的行距偏紧，纵向节奏与 Fluent 不一致 | 全站 `FontId`/`RichText` 调用；[states.rs](../crates/dd-gui/src/ui/states.rs#L45-L48) |
| T-09 | P2 | 字体族使用旧版 Segoe UI | 加载 `segoeui.ttf` | Windows 11 / Fluent 2 的设计字体是 **Segoe UI Variable**（Text/Display/Small 光学尺寸），`@fluentui` 的 web token 才以 `Segoe UI` 起头作回退；旧字形在小字号与大标题上观感不同 | [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L200-L217); [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L248-L257) |
| T-10 | P3 | 标题额外字距 +0.05em | `semibold_title` 统一加 5% 字距 | Fluent 2 类型 ramp 不含 title tracking；对拉丁文尤其明显。作为 CJK 呼吸感的补偿属有意偏离，但需在规范中登记 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L96-L110) |
| T-11 | P3 | 版本徽标/设置页键帽使用 monospace | 版本徽标 10px monospace；设置页热键键帽 12px monospace；页脚键帽为 proportional 12 | Fluent 2 数字族为 Bahnschrift；等宽仅用于代码。现状版本徽标/设置键帽更像"代码片段" | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L130-L145); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L604-L622); [widgets.rs](../crates/dd-gui/src/ui/widgets.rs#L173-L196) |
| T-12 | P2 | 卡片内字段/子节标题 | "材质 / 着色 / 不透明度 / 图片透明度 / 列表密度"等为 14px **400** | Fluent Field 标签 / 子节标题应为 `body1Strong` 14/20 **600**；现状与正文同重，字段分组层级弱 | [appearance.rs](../crates/dd-gui/src/ui/settings_view/appearance.rs#L177-L188); [appearance.rs](../crates/dd-gui/src/ui/settings_view/appearance.rs#L217-L228) |
| T-13 | P3 | 对话框正文颜色 | 14px `text2`（暗 `#D6D6D6`） | Fluent DialogBody 继承 DialogSurface 的 `colorNeutralForeground1`（暗 `#FFFFFF`）；现状正文比标题/正文标准低一档 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L67-L70); [hotkey_dialog.rs](../crates/dd-gui/src/ui/settings_view/hotkey_dialog.rs#L69-L75) |

### 4.3 几何 / 间距 / 命中区

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| G-01 | P2 | 设置页标准按钮 | 高 **28** / 文字 **12** / 400 / padding 12；对话框按钮实测约 50px 宽 | Button medium：高 **32** / 14/20 **600** / padding 5×12 / 最小宽 **96**。现状不是 Fluent 任一尺寸档，对话框按钮也远窄于 96 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L476-L488); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L45-L46); [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L72-L87) |
| G-02 | P2 | 设置页输入框/下拉框 | 高 **28** / 文字 **12** / 圆角 4 | Input/Combobox medium：高 **32** / 文字 14/20。28px 不在 24/32/40 档 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L494-L536); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L667-L715) |
| G-03 | P2 | 滑杆几何是 small/medium 混合 | 16px 拇指 + **4px** 轨 + **20px** 行高 | Fluent small = 16/2/24；medium = 20/4/32。现状 16px 拇指配 4px 轨、20px 命中高，既非 small 也非 medium | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L344-L409) |
| G-04 | P3 | 列表行圆角/行高 | 圆角 **6** / 行高 40 | Fluent ListItem 常用圆角 4、行高 44。40px 是启动器密度取舍，可保留；圆角 6 属 large 档，与菜单/按钮的 4 不统一 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L6-L10); [row.rs](../crates/dd-gui/src/ui/row.rs#L56-L66) |
| G-05 | P3 | 菜单宽度/内边距/图标列 | 最小宽 **200** / 项 padding 10 / gap 10 / 图标 16 | Fluent：最小宽 138、最大宽 300、项 padding 6、gap 4、图标 20。现状更"松"，与 Fluent 菜单密度不同 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L168-L185); [context_menu.rs](../crates/dd-gui/src/ui/context_menu.rs#L38-L64) |
| G-06 | P3 | 对话框尺寸/内边距 | 固定 420（内容 380）/ padding 20/20/16 | Fluent DialogSurface：maxWidth **600** / padding **24**。现状更窄、底部更紧；长文案换行更多 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L41-L59) |
| G-07 | P3 | 设置页左栏项高 | 36px（宽 168） | Fluent NavigationView 常用 40/44 行高；36 不在尺寸 ramp，鼠标命中偏紧 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L74-L78); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L174-L244) |
| G-08 | P3 | 离格间距值 | 34（空态顶部）、26（加载顶部）、48（Toast 偏移）等 | Fluent 间距 ramp 为 0/2/4/6/8/10/12/16/20/24/32；34/26/48 不在 ramp（48 虽是 4 的倍数但非 token） | [states.rs](../crates/dd-gui/src/ui/states.rs#L34-L48); [states.rs](../crates/dd-gui/src/ui/states.rs#L94-L128); [toast.rs](../crates/dd-gui/src/ui/toast.rs#L20-L23) |
| G-09 | P3 | 空态图标 32px / 顶部 34px | 搜索 glyph 32，标题 16 | Fluent 空态常用 48–96px 插画或 32px 图标 + 更规范的 12/16 间距；现状图标偏小、垂直偏移随意 | [states.rs](../crates/dd-gui/src/ui/states.rs#L28-L49) |
| G-10 | P3 | Toast 宽度/圆角/内边距/位置 | 宽 250–420 / **radius 8** / padding 12×8 / **底部居中 -48** | Fluent Toast 宽 **292** 固定 / **radius 4** / padding 12 / 位置为 top/bottom × start/end（无居中档）。现状位置、宽度、圆角都不是 Fluent 档位 | [toast.rs](../crates/dd-gui/src/ui/toast.rs#L20-L42) |
| G-11 | P2 | 图标按钮/返回键命中区 | 齿轮 **24×24**、返回 **28×28** | Fluent icon-only button medium **32×32**。24 仅满足 WCAG 2.2 最低 24，低于 Fluent 桌面基线，触屏/高 DPI 下偏小 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L112-L118); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L101-L111) |
| G-12 | P3 | 键帽圆角/高度 | 圆角 **5** / 高 20 / 页脚 proportional 12、设置对话框 monospace 12 | Fluent 无 5px 圆角档（2/4/6/8）；键帽应为 4 或 6，并统一到 caption1 12/16 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L73-L88) |
| G-13 | P3 | 搜索框聚焦下划线形态 | 独立 2px 矩形、四角 radius 2；长度按 0→1 动画 | Fluent Input 聚焦为输入框**底边** 2px，随输入框底部圆角，不是独立胶囊条 | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L874-L896) |

### 4.4 图标

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| I-01 | P2 | 菜单/导航/卡头/齿轮/返回图标偏小 | 菜单 16 / 左栏 16 / 卡头 16 / 齿轮 16 / 返回 16 | Fluent MenuItem、Nav、Button、CardHeader 的 leading icon 为 **20px**；16px 在 32–40px 行高里显轻，图标语义弱 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L179); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L227-L233); [extensions.rs](../crates/dd-gui/src/ui/settings_view/extensions.rs#L41-L49); [widgets.rs](../crates/dd-gui/src/ui/widgets.rs#L103-L108) |
| I-02 | P3 | 无 filled/regular 状态切换 | 全部 glyph 静态 | Fluent 2 在 hover/选中时用 filled 图标变体强化状态；现状只改颜色/底色 | 全仓 glyph 绘制点（`painter.text`） |
| I-03 | P2 | 下拉箭头尺寸 | 10px 的 `E70D` | Fluent ChevronDown 为 20px（菜单 20）；10px 箭头在大控件内过小，可点区域也不含箭头 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L708-L715) |
| I-04 | P3 | Win10 回退字形不一致 | `SegoeIcons.ttf` 缺失时回落 `segmdl2.ttf` | Fluent 2 图标族为 Fluent System Icons；MDL2 是旧代字形，同一码位形状不同，跨 OS 观感不保证 | [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L144-L147); [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L219-L246) |
| I-05 | P3 | 缺图标占位符 | `E7C3` 弱色 glyph | Fluent 对缺失资源通常使用专门的占位插画/骨架，而不是页面图标码位；现状易被误读为"文档类命令" | [icons.rs](../crates/dd-gui/src/ui/icons.rs#L13-L15); [icons.rs](../crates/dd-gui/src/ui/icons.rs#L21-L29) |
| I-06 | P3 | Emoji 无字形兜底 | 字体栈只装 Segoe UI / 雅黑 / Segoe UI Symbol / 图标字体，未装 emoji 字体 | 扩展名/应用名/文件标题含 emoji 时渲染为方块（O5-a 已记档为接受取舍）；Fluent 不做此假设，用户数据应可读 | [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L26-L51); [Cargo.toml](../crates/dd-gui/Cargo.toml#L33-L39) |
| I-07 | P3 | 冷启动字体闪烁 | `setup_cjk_fonts` 后台线程加载约 2.5s；期间中文以默认字体/方块显示，完成后原子热替换 | Fluent 应用启动即使用最终字体；现状冷启动极早期唤起面板会看到短暂方块/字体跳变 | [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L46-L92) |

### 4.5 状态 / 交互 / 无障碍

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| A-01 | P1 | 无可见键盘焦点环 | 自绘按钮/导航/卡片/开关/滑杆/列表行均不绘制焦点环；仅文本框有 2px 下划线 | Fluent 2 要求 2px 双色焦点环（`colorStrokeFocus1/2`）。现状键盘用户无法知道焦点在哪，尤其设置页 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L174-L244); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L539-L575) |
| A-02 | P1 | 设置页左栏不支持键盘导航 | 注释明示"↑↓ 焦点切换为可选增强，本期占位"；只能鼠标点击 | Fluent NavigationView 支持 Tab/方向键；左栏是设置页唯一导航，键盘用户被困 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L169-L172) |
| A-03 | P1 | 滑杆仅指针可操作 | `Sense::click_and_drag`，无 Arrow/Home/End/PageUp/PageDown | Fluent Slider 支持方向键步进、Home/End 到端点；现状键盘无法调不透明度/着色强度 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L344-L409) |
| A-04 | P1 | 复选框/单选卡/密度 pill/开关/按钮不可键盘聚焦与激活 | 全部用 `Sense::click()` 自绘或 egui 默认控件，无 `focusable` / `request_focus` / Space/Enter 处理 | Fluent 2 所有交互控件可 Tab 聚焦、Space/Enter 激活；现状设置页大量开关/复选框只能鼠标操作 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L174-L244); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L170-L252); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L257-L309); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L426-L474) |
| A-05 | P2 | 模态框无焦点圈闭/初始焦点/焦点归还 | 遮罩只拦截指针；确认框/热键框无 FocusTrap，Tab 可落到背景控件 | Fluent Dialog 模态：初始焦点落在首个可聚焦元素、Tab 圈闭、关闭后焦点归还触发元素 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L41-L59); [hotkey_dialog.rs](../crates/dd-gui/src/ui/settings_view/hotkey_dialog.rs#L32-L47) |
| A-06 | P2 | 无高对比度（HC）主题 | 全仓无 `SPI_GETHIGHCONTRAST` / forced-colors 分支，颜色为固定 token | Fluent 2 要求 Windows HC 下可读（系统色 / 双色焦点）；现状 HC 用户无法获得足够对比 | 全仓检索无匹配；[visuals.rs](../crates/dd-gui/src/theme/visuals.rs#L109-L155) |
| A-07 | P2 | 不读取系统"减少动画"设置 | 仅应用内 `ui_animations` 开关；OS 辅助功能设置不生效 | Fluent 2 遵循 `prefers-reduced-motion` / 系统动画设置；现状 OS 关闭动画后应用仍会闪动 | [settings.rs](../crates/dd-gui/src/settings.rs)（`ui_animations`）；[panel.rs](../crates/dd-gui/src/ui/panel.rs#L874-L896) |
| A-08 | P2 | 自绘控件未暴露 AccessKit 交互角色/名称 | `painter.text` + `ui.interact`，无 `WidgetInfo`，屏幕阅读器只能看到零散静态文本，无法以列表项/按钮角色枚举导航、行与开关 | Fluent 2 控件具备 role/name/state；现状辅助技术无法操作设置页主体 | [row.rs](../crates/dd-gui/src/ui/row.rs#L204-L212); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L181-L244) |
| A-09 | P2 | Toast 无 live-region 语义 | Toast 为普通绘制文本，无 `aria-live` 等价语义 | Fluent Toast 通过 AriaLive 播报；现状屏幕阅读器不会主动读出操作结果 | [toast.rs](../crates/dd-gui/src/ui/toast.rs#L16-L53) |
| A-10 | P3 | 指针光标不一致 | 仅导航项/齿轮/返回设置手型；按钮/开关/radio-card/pill/滑杆/菜单项保持箭头（注释明确"命令语义控件保持默认箭头"） | Fluent 2 所有可点击控件为 pointer；现状同一页面内光标语义不统一 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L183-L188); [widgets.rs](../crates/dd-gui/src/ui/widgets.rs#L80-L82); [settings_view/widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L426-L429) |
| A-11 | P3 | 系统文字缩放未适配 | 字号为固定逻辑点，未读取 Windows "文本大小"无障碍设置 | Fluent 2 支持文本缩放；现状 125%/150% 文本放大依赖 DPI 整体缩放，不跟随系统文本大小 | [fonts.rs](../crates/dd-gui/src/platform/fonts.rs#L52-L92)；全站固定字号 |
| A-12 | P3 | Tooltip 仅指针触发 | `show_tooltip_text` 只在 `rect_contains_pointer` 时调用 | Fluent Tooltip 支持键盘聚焦触发器（focus 也显示）；现状键盘用户看不到行副标题/路径提示 | [row.rs](../crates/dd-gui/src/ui/row.rs#L228-L233); [general.rs](../crates/dd-gui/src/ui/settings_view/general.rs#L936-L940) |
| A-13 | P3 | 图标按钮缺少 tooltip/可访问名称 | 齿轮/返回是 16px glyph + 24/28 热区，无 tooltip、无 AccessKit label | Fluent icon-only Button 应提供 tooltip/aria-label；现状新用户只能从位置猜"齿轮=设置" | [widgets.rs](../crates/dd-gui/src/ui/widgets.rs#L119-L129) |
| A-14 | P3 | 设置只读模式缺少页内持续提示 | `settings.rs` 注释承诺"顶部黄条"，实际仅在保存时弹一次 error toast | 只读是持续状态，Fluent 应使用页内 MessageBar/Banner 持续说明；一次性 toast 容易错过 | [settings.rs](../crates/dd-gui/src/settings.rs#L153-L157); [app/mod.rs](../crates/dd-gui/src/app/mod.rs#L800-L805) |

### 4.6 阴影 / 层级 / 动效

| ID | 级别 | 偏差 | 现状 | Fluent 2 / 影响 | 证据 |
|---|---|---|---|---|---|
| F-01 | P2 | 菜单/下拉使用 shadow8 | offset 4 / blur 8 / 28%（暗）或 14%（亮） | Fluent MenuPopover 使用 **shadow16**；现状浮层抬升不足，暗色下菜单与背景分离主要靠 1px 描边 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L189-L200); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L731-L739) |
| F-02 | P2 | Toast 使用 shadow16 | offset 8 / blur 16 | Fluent Toast 使用 **shadow8**；现状 Toast 阴影偏重，与"轻量提示"层级不符 | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L142-L152); [toast.rs](../crates/dd-gui/src/ui/toast.rs#L36-L41) |
| F-03 | P3 | 单层 key 阴影 | 只有 key 层，无 ambient 层；用 1px 描边替代 ambient | Fluent 2 阴影为 ambient+key 双层（如 shadow64 = 0 0 8px .14 + 0 32px 64px .28）；现状大阴影边缘更"硬" | [palette.rs](../crates/dd-gui/src/theme/palette.rs#L142-L165); [palette.rs](../crates/dd-gui/src/theme/palette.rs#L189-L200) |
| F-04 | P2 | 浮层无进出场动画 | 菜单/对话框/Toast 直接出现与消失 | Fluent 2 使用 durationNormal/curveEasyEase 的淡入/缩放/滑入；现状切换生硬，缺少"从哪里来"的空间线索 | [context_menu.rs](../crates/dd-gui/src/ui/context_menu.rs#L110-L119); [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L41-L56); [toast.rs](../crates/dd-gui/src/ui/toast.rs#L20-L23) |
| F-05 | P3 | 动效时长未 token 化 | 0.12s 下划线、1.4s 骨架、0.9s spinner、1s 看门狗 | Fluent duration ramp 为 50–500ms；1.4s/0.9s 属自定义节奏，且无 curve token | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L880-L885); [states.rs](../crates/dd-gui/src/ui/states.rs#L70-L76); [states.rs](../crates/dd-gui/src/ui/states.rs#L104) |
| F-06 | P3 | 卡片无默认阴影 | 卡片仅 card 底 + 1px 描边 | Fluent Card 支持 filled/outline/elevated；若目标是默认 Card，应带 shadow2/4。现状为 outline 风格，需在规范中明确 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L44-L67) |
| F-07 | P3 | 搜索框聚焦下划线动画 0.12s | 120ms | Fluent Input/Combobox 聚焦底边使用 `durationUltraFast` **50ms**（accelerateMid）；现状慢约 2.4 倍，聚焦反馈不够"跟手" | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L874-L896) |
| F-08 | P3 | 控件状态切换无过渡 | 按钮 hover、开关切换、导航选中、radio/pill 选中均为瞬时跳变 | Fluent 控件使用 durationFaster **100ms** / durationNormal **200ms** + curveEasyEase 过渡背景/边框/滑块位置 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L426-L474); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L539-L575); [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L193-L218) |

### 4.7 平台 / 材质 / 窗口

| ID | 级别 | 偏差 | 现状 | 说明 | 证据 |
|---|---|---|---|---|---|
| M-01 | 说明 | Mica / Acrylic 材质 | DWM `SYSTEMBACKDROP_TYPE` + 半透明浓淡层，支持系统强调色/自定义着色 | 与 Fluent 2 / Windows 11 材质方向一致，属符合项 | [backdrop.rs](../crates/dd-gui/src/theme/backdrop.rs); [visuals.rs](../crates/dd-gui/src/theme/visuals.rs#L104-L130) |
| M-02 | 说明 | 无边框命令面板 | 无标题栏/系统按钮，Esc/托盘退出 | 启动器形态的合理选择，不是缺陷；但需在无障碍文档中说明关闭路径 | [main.rs](../crates/dd-gui/src/main.rs#L69-L92) |
| M-03 | 说明 | 托盘菜单为原生 Win32 | `TrackPopupMenu` 系统绘制 | 平台原生面，不按 Fluent 2 比对；截图不包含 | [tray.rs](../crates/dd-gui/src/tray.rs) |
| M-04 | 说明 | 截图不含 DWM 材质 | 离屏渲染无 HWND | 材质效果需真机走查（本报告只覆盖回退实色路径） | §1.2 |

### 4.8 小控件与设置页骨架专项复核

> 本节针对"再次核对"补充：把设置页里每一个**小控件**单独拆开，按 Fluent 2 组件实现逐项比对。
> 细节放大图见 §5.14。

**设置页尺寸矩阵（先看结论）**

| 区域 / 控件 | 本项目 | Fluent 2 对应档 | 判定 |
|---|---|---|---|
| 左栏宽 | 168 | NavDrawer 默认 260（可自定义） | 紧凑自定义，可接受但需确认文本截断 |
| 导航项高 / 图标 / 图标-文字距 | 36 / 16 / 12 | 40 / 20 / 16 | **偏小**（G-07 / S-08） |
| 页标题 | 18 / 400 | subtitle1 20 / 28 / 600 | **不符**（T-02） |
| 卡片 padding / radius / 间距 | 12 / 8 / 8 | Card medium 12 / 4 / 12 | padding 对，radius/间距偏大/偏紧（S-09 / S-10） |
| 内容区边距（右/下） | 12 | 常用 24 | 偏紧（S-10） |
| 标准按钮 / 输入 / 下拉 | 28 / 12 | 32 / 14 / 600 | **不符**（G-01 / G-02） |
| 小按钮 | 24 / 12 / 400 | 24 / 12 / 400 | 一致 |
| Switch | 40×20，thumb 16 | 40×20，thumb 18 | 体积对，thumb/开启色不符（S-03） |
| Checkbox | 14×14，灰勾 | 16×16，品牌选中 | **不符**（S-01） |
| Slider | 20 行 / 4 轨 / 16 thumb | small 24/2/16 或 medium 32/4/20 | 混档（G-03） |
| 下拉选项行 | 24 / 12 / radius 2 | 32 / 14 / radius 4 | **偏小**（S-04） |
| 徽标 / 键帽 | 16/10/400；20/12 mono | Badge 16/10/600；Tag xs 20/12/radius4 | 字重/几何偏差（S-12 / S-13） |

| ID | 级别 | 控件 | 现状（实测 / 代码常量） | Fluent 2 基线 | 结论 | 证据 |
|---|---|---|---|---|---|---|
| S-01 | P2 | Checkbox 复选框 | egui 默认：指示器 **14×14**、8px 勾、暗色 widget 底、描边与底色近同色（不可辨识）、勾选不变品牌色 | Checkbox medium：**16×16**、radius 2、1px `colorNeutralStrokeAccessible`；选中 `colorCompoundBrandBackground` + 白色 12px 勾；标签 body1 14/20 | 尺寸/边框/选中色三项不符；"显示所有应用"看起来像一枚灰色勾，而不是 Fluent 复选框 | [general.rs](../crates/dd-gui/src/ui/settings_view/general.rs#L50-L59)；egui `widget_style.rs` checkbox_size=icon_width 14 |
| S-02 | P3 | Radio 圆点 / 主题卡副标题 | 圆点 **12×12**、1.5px 描边、选中内点 7px；副标题 **11px** | Radio indicator **16×16**、1px 描边、选中内点 10px（scale 0.625）；副标题应取 caption2 10/14 或 caption1 12/16 | 圆点小一号，选中"实心"感弱；11px 不在 Fluent 字号 ramp | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L207-L244) |
| S-03 | P2 | Switch 开关 | 40×20，拇指 **16**；选中填充 `accent` = 暗 `#115EA3` / 亮 `#0F6CBD`，hover `accent_hover`；关态拇指 `text2` | 40×20，拇指 **18**；选中 `colorCompoundBrandBackground`（暗 **#2899F5** / 亮 #0078D4），hover `colorCompoundBrandBackgroundHover`；关态滑块 `colorNeutralStrokeAccessible` | 暗色开启态明显偏暗（brand70 vs brand100）；拇指小 2px；关态拇指偏亮；hover 也不在 Fluent 档 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L426-L474)；palette.rs accent |
| S-04 | P2 | 下拉 popup 选项 | 选项行 **24px**、radius **2**、字 12、左内边距 10；选中 = 整行 `row_selected`、无勾选图标；popup 底 `card` + shadow8 | Option：**32px**（20 行高 + 6×2 padding）、radius **4**、字 14/20、padding 8；单选用勾选图标 + hover 底；listbox 底 bg1 + shadow16 | 行高/圆角/字/选中语义/表面色/阴影六项不同；展开后密度与 Fluent 差异明显 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L47)；[widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L740-L769) |
| S-05 | P2 | Tooltip 提示 | egui 默认 `Frame::popup`：radius **6**、padding **6**、1px `border_strong` 描边、max width **500**、默认约 12.5px、**无箭头** | Tooltip：radius **4**、padding 4/11/6/11、max width **240**、12/16、透明描边 + shadow8 + 小箭头（可选 inverted） | 形态、留白、最大宽度、描边、箭头均不同；长路径提示会横向过宽 | [row.rs](../crates/dd-gui/src/ui/row.rs#L228-L233)；[general.rs](../crates/dd-gui/src/ui/settings_view/general.rs#L936-L940)；egui `style.rs` menu_margin 6 / tooltip_width 500 |
| S-06 | P3 | 搜索前缀图标 / 补拉 Spinner | 搜索图标 16；busy Spinner 14 | Input large contentBefore 图标 **20**；Spinner 最小档 **16** | 图标小 4px，Spinner 比 Fluent 最小档还小 2px | [panel.rs](../crates/dd-gui/src/ui/panel.rs#L811-L848) |
| S-07 | P3 | 列表 Tag / Chip | `PanelItem.tags` 只参与匹配、文件判定与右键菜单，**行内不渲染** | Fluent Tag extra-small/small/medium = 20/24/32，caption1 12/16，radius 4；但项目文档仍声明 "tags chip" | 若 tags 定位为内部匹配字段，应更新 `main.rs` / `states.rs` 的旧注释；若仍需用户可见标签，则视觉层缺失 | [row.rs](../crates/dd-gui/src/ui/row.rs#L23-L236)（无 tag 绘制）；[state.rs](../crates/dd-gui/src/state.rs#L31)；[main.rs](../crates/dd-gui/src/main.rs#L7) |
| S-08 | P2 | 设置页左栏 NavItem | icon **16**、gap 12、选中文字 14/400、指示条 **3×16 radius 2**、未选中透明底、选中额外整行 `row_selected` 填充 | NavItem：icon **20**、gap **16**、选中 body1Strong **600**、指示条 **4×20 circular**、底为 `colorNeutralBackground4`；选中主要靠指示条 + 字重 + filled 图标，不额外铺 selected 底 | 图标小、间距紧、选中文字不加重、指示条窄且方角、底缺少 Nav 的 surface；额外 selected 填充属 WinUI 风格，与 Fluent 2 web NavItem 不完全一致 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L174-L244)；Fluent NavItem shared styles |
| S-09 | P2 | 设置卡片 | radius **8**、padding 12、1px `colorNeutralStroke2` | Card medium：radius **4**、padding 12；outline 用 `colorNeutralStroke1`，filled 用 bg1 + shadow4 | padding 对齐，但圆角大 4px、描边弱一档；更接近"大圆角自定义卡"而非 Fluent Card medium | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L44-L67) |
| S-10 | P3 | 设置页内容留白 | 内容区右/下 12；卡片间距 8 | Fluent 设置页常用内容边距 24、卡片间距 12/16；Card 内部 gap 12 | 整体更紧，信息密度高但呼吸感弱 | [settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L158-L167)；[settings_view.rs](../crates/dd-gui/src/ui/settings_view.rs#L271-L289) |
| S-11 | P3 | 加载 Spinner | 22px / 2.5px 环宽 / 固定 90° 弧 / 0.9s 一圈；busy 14px；文案 12 | Spinner 档位 16/20/24/28/32…；环宽 2px（≤28）/4px（≥32）；30–255° 呼吸弧；1.5s 一圈；文案 body1 14 | 尺寸不在档位、弧段固定不呼吸、转速快 40%、环宽 2.5 非 token；整体比 Fluent 更"急促" | [states.rs](../crates/dd-gui/src/ui/states.rs#L94-L128)；[panel.rs](../crates/dd-gui/src/ui/panel.rs#L848) |
| S-12 | P3 | 版本/扩展徽标 | 16 高 / radius 8 / 10px monospace **400** / 1px 描边 | Badge small：16 高 / circular / caption2Strong **10/14 600** / 透明描边 | 高度与胶囊形状对，字重与字体族不对；描边让徽标更像 Tag | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L8-L38) |
| S-13 | P3 | 键帽 Keycap | 页脚：20 高 / radius **5** / padding 8 / **proportional 12** / `card` 底 + 1px 描边；设置对话框：20 高 / monospace 12 | 最近似 Tag extra-small：20 高 / radius **4** / padding 5 / caption1 12/16 / bg1 + stroke1 | Fluent 无 Keycap 组件；若按 Tag 映射，圆角、内边距、字体族与底/描边需收敛 | [tokens.rs](../crates/dd-gui/src/theme/tokens.rs#L76-L88)；[widgets.rs](../crates/dd-gui/src/ui/widgets.rs#L173-L196)；[settings_view/widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L604-L623) |
| S-14 | P2 | Slider 颜色角色 | 拇指 **白色** + 1px 边框；已选轨 `accent_stroke`；未选轨 `border`；轨 radius 2 | 拇指与已选轨 = `colorCompoundBrandBackground`（暗 `#2899F5`）；未选轨 = `colorNeutralStrokeAccessible`；轨 radius **xlarge**（胶囊端） | 拇指应为品牌色而非白色；颜色/圆角角色都不对，暗色下白拇指像"开关"而非滑杆 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L369-L407) |
| S-15 | P3 | 输入框/下拉/按钮默认底与 hover | 默认底 `card`（暗 `#333333` / 亮 `#FAFAFA`）；hover `control_hover`；textbox 无 hover 边框（`draw_fluent_textbox` 与搜索引擎 URL 框均如此） | 默认底 `bg1`（`#292929`/`#FFFFFF`）；hover `bg1Hover`；Input 有 hover 边框/底边变化 | 默认底比 Fluent 亮/灰一档；textbox 缺少 hover 反馈 | [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L497-L513); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L684-L698); [widgets.rs](../crates/dd-gui/src/ui/settings_view/widgets.rs#L552-L566); [search.rs](../crates/dd-gui/src/ui/settings_view/search.rs#L568-L591) |
| S-16 | P2 | 主按钮 hover/pressed 状态 | `draw_dialog_button` 只对 secondary 应用 hover；primary / danger 填充恒不变 | Fluent Button primary：hover `colorBrandBackgroundHover`、pressed `colorBrandBackgroundPressed` | 确认/保存/删除主按钮没有任何悬停/按下反馈，点击感弱 | [confirm.rs](../crates/dd-gui/src/ui/confirm.rs#L200-L213) |
| S-17 | P3 | Toast 动作/关闭/堆叠 | 单行文本，无关闭按钮、无 action、单槽覆盖式 | Fluent Toast 有 ToastFooter/ToastTrigger（dismiss/action）、Toaster 支持队列与 limit、pauseOnHover/blur | 错误提示无法手动关闭/重试；连续提示会互相覆盖 | [toast.rs](../crates/dd-gui/src/ui/toast.rs#L16-L53); [toast_state.rs](../crates/dd-gui/src/app/toast_state.rs#L62-L67) |
| S-18 | P2 | 文本片段添加表单 | 直接使用 `egui::TextEdit::singleline/multiline` 默认样式：默认 Frame/高度/圆角/描边，多行框 3 行默认外观；字段标签 12px text2 | 同一设置页其余输入框是自绘 28px Fluent textbox；Fluent Input medium 32px、radius 4、stroke1；Field 标签 body1Strong 14/20 600 | 同一卡片族内出现两套输入框外观；默认 egui 边框/高度与控件档不对齐，标签层级也偏弱 | [general.rs](../crates/dd-gui/src/ui/settings_view/general.rs#L631-L667) |
| S-19 | P2 | 自定义着色颜色选择器 | `ui.color_edit_button_srgb` + egui 默认颜色弹层（HSV 滑杆/数值框） | Fluent 2 的 ColorPicker 有独立 token、尺寸、弹层与键盘交互；egui 默认控件完全不在 Fluent 体系 | 仅"自定义"着色档可见；色块按钮/弹层与设置页其他控件风格割裂 | [appearance.rs](../crates/dd-gui/src/ui/settings_view/appearance.rs#L255-L270) |
| S-20 | P3 | 滚动条形态 | 静默 4px / 35% 不透明；悬停 8px / 60%，常驻可见 | Windows 11 Fluent 常用 2–6px overlay 滚动条，默认淡出/悬停展开；现状更粗且静默态仍明显 | [visuals.rs](../crates/dd-gui/src/theme/visuals.rs#L166-L182) |

**专项结论（设置页风格）**

- 骨架方向正确：左栏 + 内容区、卡片分组、行内"说明 + 右侧控件"是 Fluent 设置页的合理结构；
- 但**整体密度比 Fluent 2 紧一档**：导航 36/图标 16/间距 12、控件 28/字 12、内容边距 12、卡片间距 8；Fluent 对应为 40/20/16、32/14、24、12；
- 小控件的"形"多数对（圆角、描边、开关比例），但**选中色、焦点态、尺寸档与文字 ramp** 未完全落在 Fluent token 上；
- 最影响观感的三项：`S-01 Checkbox`、`S-03 Switch 暗色开启色`、`S-08 左栏导航`。

---

## 5. 逐屏评审

### 5.1 主面板：结果列表（01 / 02 / 22）

![主面板暗色结果](ui-audit-2026-12-05/images/01-root-results-dark.png)

![主面板 hover](ui-audit-2026-12-05/images/02-root-hover-dark.png)

![主面板亮色结果](ui-audit-2026-12-05/images/22-root-results-light.png)

**符合项**

- 搜索框 40px 高、14px 文字、圆角 4、filled-darker（bg3）与 Fluent Input large 一致；
- 行内布局（图标 24 格 + 12 gap + 标题 + 右侧类别/路径）对齐良好，标题截断与右列让位逻辑清晰；
- 选中态 = `#383838` 底 + 3×16 品牌左条，与 Fluent "选中 + 指示条"语言一致；亮色 `#EBEBEB` 同样正确；
- 页脚 12px caption1 + 键帽 20px，信息密度符合启动器场景；
- 亮/暗两套对比度整体达标（正文/次级/三级文字均可读）。

**偏差**

- **T-01 / T-04**：行标题、分组标题都没有 600 字重，分组标题与类型标签同重，层级偏平；
- **G-04**：行圆角 6（large 档）与菜单/按钮 4 不统一；
- **C-06**：占位文字用三级前景，比 Fluent 的 foreground4 更亮；
- **A-01 / A-08**：键盘选中就是"选中"，没有独立焦点环；自绘行没有 AccessKit 角色；
- **A-10**：行 hover 不改变光标（设计如此），与 Fluent ListItem 的 pointer 语义不同；
- 亮色下 `card_hover` 与 `row_hover` 被有意调灰，避免白卡白底不可辨（`C-01` 说明项）。

**建议**：先补 T-01（真实 semibold）与 T-04（caption1Strong），再统一 G-04 圆角；焦点环可在不改变配色的前提下加到行/导航/按钮（A-01）。

### 5.2 主面板：空态（03 / 03b）

![空态-无匹配](ui-audit-2026-12-05/images/03-root-empty-state-dark.png)

![空态-无命令](ui-audit-2026-12-05/images/03b-root-empty-no-commands-dark.png)

**观察**

- 结构完整：32px 搜索 glyph + 16px 标题 + 12px 描述，居中、间距 34/10/2；
- 文案区分"无匹配 / 无命令"两种语义，符合 Fluent 空态"说明原因 + 下一步"的原则；
- 图标偏小、顶部偏移不在 4px 栅格（G-08/G-09）；标题没有 600 字重（T-01）；
- 建议空态图标提升到 48px 或改用 Fluent 插画，并统一间距 token。

### 5.3 主面板：加载态（04）

![加载态](ui-audit-2026-12-05/images/04-root-loading-dark.png)

**观察**

- Spinner 22px / 2.5px 环宽 / 品牌弧 + accent-soft 底环，方向正确；但 **固定 90° 弧、0.9s/圈**，Fluent 为 30–255° 呼吸弧、1.5s/圈（S-11）；
- **C-02 是本屏最明显问题**：骨架色在 `#141414`↔`#1F1F1F` 摆动，比 `#292929` 画布更暗，像"黑洞"；Fluent 骨架应比画布更亮（`#575757`/`#333333` 暗，`#E6E6E6`/`#FAFAFA` 亮）；
- Spinner 22px 不在 Fluent 16/20/24/28/32 档（I 类细节）；加载文案 12px 可读但偏小；
- 骨架行高与结果行同源（40px），无布局跳动，这一点符合 Fluent 的"placeholder 尺寸 = 内容尺寸"原则。

**建议**：用 `colorNeutralStencil1/2` 重做 skeleton；Spinner 改 24px（或 20px）并保持 2px 环宽。

### 5.4 嵌套页（05）

![嵌套页](ui-audit-2026-12-05/images/05-nested-page-dark.png)

**观察**

- 返回按钮 28×28 + 搜索框 flex，顶行 40px 与 Root 同构，切换零位移；
- 页标题进入 placeholder，`com.ddrun.calc` ext_id 徽标在页脚右端，信息层次清楚；
- 返回按钮命中区 28（G-11）、图标 16（I-01）偏小；ext 徽标 10px monospace（T-11）；
- 无焦点环（A-01），返回按钮只能鼠标点或 Esc，且没有可见焦点提示。

### 5.5 `?` 速查页（06）

![速查页](ui-audit-2026-12-05/images/06-help-page-dark.png)

**观察**

- 分组标题（"结果行"）+ 键位行 + 说明，结构符合 Fluent 的 "section + list"；
- 每行使用页面图标作为前缀，但速查页的行是"键位说明"而非文档，图标语义偏弱（I-05 类）；
- 选中行有品牌左条，但无焦点环（A-01）；
- 行高 40 与主面板一致，密度合理。

### 5.6 设置页：外观（07 / 08 / 23 / 24）

![设置-外观首屏](ui-audit-2026-12-05/images/07-settings-appearance-dark.png)

![设置-外观完整](ui-audit-2026-12-05/images/08-settings-appearance-full-dark.png)

![设置-外观亮色](ui-audit-2026-12-05/images/23-settings-appearance-light.png)

![设置-外观完整亮色](ui-audit-2026-12-05/images/24-settings-appearance-full-light.png)

**观察**：设置页固定 780×700（`SETTINGS_W/H`），主面板 650×440；进入/退出设置时窗口尺寸跳变、无过渡，属启动器形态的产品取舍，需真机确认是否可接受。

**符合项**

- 左右布局（168px 导航 + 8 gap + 内容）清晰，内容区独立滚动；
- 卡片 = card 底 + 1px 弱描边 + 12px padding；padding 对齐 Fluent Card medium，但 **8px 圆角 + stroke2 描边** 不等于 Fluent Card medium（radius 4 + stroke1/填充卡）；
- 主题 radio-card 的"缩略图 + 名称 + 副标题"结构直观，选中态 2px 品牌边框 + 品牌软底（亮 8% / 暗 28%），选中语言正确；但内部 radio 圆点 12px，小于 Fluent Radio 的 16px（S-02）；
- 材质三选、着色三选、圆角三选、边框三选均使用统一 pill 语言；开关使用品牌色，但暗色开启态取 brand70 `#115EA3`，不是 Fluent `colorCompoundBrandBackground` 的 brand100 `#2899F5`，明显偏暗（S-03）；
- 亮色下卡片/画布/输入底层次清楚，品牌蓝与白卡对比达标。

**偏差**

- **T-02**：页标题 18/400，应为 subtitle1 20/28/600；
- **T-03/T-05/T-12**：卡头 14/400、控件 12/400、卡片内"材质/着色/不透明度"字段标签 14/400，层级与 Fluent 不符（字段标签应为 body1Strong 14/20 600）；
- **G-01/G-02**：按钮/输入/下拉 28px，Fluent medium 32px；控件的 12px 文字只应出现在 small 档；
- **G-03/S-14**：滑杆 16 拇指 + 4 轨 + 20 行高，混档；且拇指为白色、轨端 radius 2，Fluent 拇指与已选轨均为品牌色、轨端为胶囊（xlarge 8）；
- **G-12**：键帽/版本徽标圆角 5、等宽 10/12，不在 token 上；
- **C-04**：关闭态开关边框 2.2:1，不满足 3:1；
- **A-01~A-04**：radio-card、pill、开关、按钮、滑杆均无键盘焦点/激活；左栏无键盘导航；
- **A-05**：热键对话框（15）无焦点圈闭；
- **F-01/F-04**：下拉 popup shadow8 + 无动效；
- **I-01/I-03**：导航/卡头图标 16、下拉箭头 10；
- **S-19**：自定义着色档的颜色选择器是 egui 默认 `color_edit_button_srgb` + 默认颜色弹层，截图未包含该档；切到"自定义"后与设置页其余控件风格割裂；
- **C-08**：暗色卡片描边 1.6:1，边界主要靠表面差，若后续去掉描边会失去轮廓。

**建议优先级**：T-01 → G-01/G-02 → A-01~A-04 → C-04 → T-02/T-03。

### 5.7 设置页：常规（09 / 10）

![设置-常规首屏](ui-audit-2026-12-05/images/09-settings-general-dark.png)

![设置-常规完整](ui-audit-2026-12-05/images/10-settings-general-full-dark.png)

**观察**

- 卡片覆盖"打开面板时显示 / 全局热键 / 开机自启 / 预热容量 / 自定义命令 / 文本片段 / 关于 / 备份与恢复 / 使用数据 / 诊断 / 键位行为"等，信息架构完整；
- 开关、输入框、下拉、按钮混排时，28px 控件与 14px 标题的行基线稳定，没有明显错位；
- "全局热键"行同时出现热键徽标、更改/恢复默认按钮、未注册徽标，视觉密度高，但控件尺寸偏小（G-01/G-02）；
- **"打开面板时显示"的复选框是 egui 默认 14px 暗底勾**，不是 Fluent 16px 描边方框 + 品牌选中填充（S-01）；这是本页最显眼的小控件不一致；
- 备份路径、自定义命令 target 的 tooltip 走 egui 默认弹层（S-05）：radius 6 / padding 6 / max width 500，长路径提示会横向拉得很宽；
- 文本片段添加表单直接使用默认 `egui::TextEdit`（S-18）：高度/圆角/描边与同页自绘 28px 输入框不一致；
- 错误提示使用 11px `danger` 红字，暗色卡面约 3.6:1（C-11）；Fluent 应用 12/16 并保证 ≥4.5:1；
- 失败/危险提示（红色文字）与普通描述同字号 11/12，层级靠颜色；Fluent 建议错误文本使用 danger + caption1，并在控件下方留 4px；
- 卡头图标 16（I-01）、按钮 28（G-01）、textbox 28（G-02）、滑杆/开关（G-03/C-04）问题同 §5.6；
- 多行卡片描述没有 12/16 行高（T-08），长段落在窄卡片中偏紧。

### 5.8 设置页：搜索（11 / 12）

![设置-搜索首屏](ui-audit-2026-12-05/images/11-settings-search-dark.png)

![设置-搜索完整](ui-audit-2026-12-05/images/12-settings-search-full-dark.png)

**观察**

- 三张卡（搜索行为 / 搜索引擎 / 搜索历史）层次清楚；
- 开关右对齐、描述左对齐，符合 Fluent 设置行"左说明 + 右控件"；
- 搜索引擎行 = 名称 + URL + 删除按钮，URL 以 12px 灰字呈现，可读性尚可但字号偏小（T-05）；
- 添加引擎行：下拉 28 + URL 输入 28 + 添加按钮 28，三者高度一致，但都低于 Fluent 32（G-01/G-02）；
- 下拉 **popup 选项行高 24px、radius 2、字 12**；Fluent Option 为 32px、radius 4、字 14/20（S-04），展开后密度差异明显；
- 引擎模板 tooltip（`search.rs`）同样走 egui 默认弹层（S-05）；
- 下拉箭头 10px（I-03）；popup shadow8（F-01）；
- 输入框聚焦时只有底边 2px 品牌线，没有 Fluent 的完整焦点环（A-01）；
- 历史卡的"清空历史"按钮 28px，危险操作未使用 danger 形态（与 C-05 同类 token 角色问题；当前为普通 secondary）。

### 5.9 设置页：扩展（13 / 14）

![设置-扩展](ui-audit-2026-12-05/images/13-settings-extensions-dark.png)

![设置-扩展完整](ui-audit-2026-12-05/images/14-settings-extensions-full-dark.png)

**观察**

- 扩展行 = 名称（14）+ 版本·id（10 mono）+ 来源（10）+ 右侧开关/设置/重试/允许/阻止，信息完备；
- 内置/用户安装、待批准/已阻止、失败原因均有显式文字，符合"不静默失败"原则；
- 开关关闭态对比不足（C-04），待批准行同时出现蓝色标签 + 三个按钮，视觉竞争明显；
- 版本·id 使用 10px monospace（T-11），在 14px 名称下方略显拥挤；
- 失败原因 11/12px 红字与来源标签同区，建议用 caption1 12/16 + 4px 间距（T-08）；
- 小按钮 24px 符合 Fluent small，但文字 12px regular 而非 Fluent small 的 12/16 regular，基本一致；主按钮 28 仍不符（G-01）。

### 5.10 热键捕获对话框（15）

![热键捕获对话框](ui-audit-2026-12-05/images/15-hotkey-dialog-dark.png)

**观察**

- 与二次确认同构：420 宽、8px 圆角、shadow64、20/20/16 padding、遮罩 50%；
- 标题 16 + 副题 12 + 键帽预览 48 高 + 提示行 + 三按钮，信息完整；
- 键帽 Ctrl / Alt / Space 使用 24px 高、圆角 4、chip 底 + 强描边，接近 Fluent "keyboard key"；
- **T-06**：标题 16（应为 20/28/600）；**G-06**：padding 20/16（Fluent 24）；
- **A-05**：无焦点圈闭/初始焦点；背景控件仍可被 Tab 到达；
- **A-01**：保存/重置/取消按钮无焦点环；
- **F-04**：对话框无淡入/缩放动画；
- 遮罩层未显式冻结背景 hover（自定义控件按几何判定指针，可能仍响应 hover）；建议用遮罩层统一阻断并补一轮视觉验证。

### 5.11 右键菜单（16）

![右键菜单](ui-audit-2026-12-05/images/16-context-menu-dark.png)

**观察**

- 结构 = 4px 容器 padding + 32px 行 + 16px 图标 + 14px 名称 + 12px 快捷键 + 分隔线，符合 Fluent 菜单骨架；
- 首行焦点用 bg1Hover 实色，键盘/鼠标共用焦点，符合菜单惯例；
- **F-01**：shadow8 应为 shadow16；
- **G-05**：最小宽 200（Fluent 138）、padding 10（Fluent 6）、gap 10（Fluent 4）、图标 16（Fluent 20）；
- **C-07**：焦点行图标不变品牌色；
- **A-01**：菜单焦点用填充而非焦点环，键盘用户仍能定位（本屏可接受，但与 Fluent 焦点规范不同）；
- 暗色下菜单与背景的分离主要靠 1px `#525252` 描边，约 1.8:1；在材质/壁纸背景下可能不够。

### 5.12 二次确认（17 / 18）

![二次确认](ui-audit-2026-12-05/images/17-confirm-dialog-dark.png)

![危险确认](ui-audit-2026-12-05/images/18-confirm-critical-dark.png)

**符合项**

- 遮罩 50% 黑 + 420 面板 + 8px 圆角 + shadow64 + 20/20/16 padding，整体是 Fluent Dialog 的正确配方；
- 标题/正文/按钮区层次清楚，取消 = secondary、确认 = accent；
- 键位提示（Enter 确认 / Esc 取消）放在左下，不干扰主操作；
- 点击遮罩取消、Esc 取消，交互语义正确。

**偏差**

- **C-05（P1）**：暗色危险按钮 `#DC626D` + 白字，对比 3.49:1，低于 14px 文字 AA 4.5:1；应换危险背景 token 或改黑字（黑字对 `#DC626D` 约 6.0:1）；
- **T-06**：标题 16/strong，Fluent DialogTitle 为 20/28/600；
- **T-13**：正文使用 text2，Fluent DialogBody 继承 foreground1；
- **S-16 / G-01**：主按钮无 hover/pressed 反馈，且按钮宽约 50px，低于 Fluent medium 最小宽 96；
- **G-06**：宽度 420（Fluent max 600）、padding 20/16（Fluent 24）；
- **A-05**：无焦点圈闭/初始焦点/关闭后焦点归还；
- **F-04**：无进出场动画。

### 5.13 Toast（19 / 20 / 21）

![Toast success](ui-audit-2026-12-05/images/19-toast-success-dark.png)

![Toast info](ui-audit-2026-12-05/images/20-toast-info-dark.png)

![Toast error](ui-audit-2026-12-05/images/21-toast-error-dark.png)

**观察**

- 单行 = 16px 意图图标 + 6px gap + 12px 文本；success/error/info 语义色正确；
- 位置 = 底部居中、距底 48px；Fluent Toaster 提供 top/bottom × start/end 六向，没有"居中"档（G-10）；
- **C-03**：surface 用 card `#333`，Fluent Toast 用 bg1 `#292929` + shadow8；现状 Toast 比面板更亮；
- **F-02**：shadow16 vs Fluent shadow8；
- **T-07**：12px regular vs Fluent 14/20 600；
- **G-10**：宽 250–420（Fluent 292 固定）、padding 12×8（Fluent 12）；
- **A-09**：无 live-region 语义；
- **S-17**：无关闭按钮/操作区、单槽覆盖、无 hover/失焦暂停；Fluent Toast 提供 Footer/Trigger、Toaster 队列与 `pauseOnHover`/`pauseOnWindowBlur`；
- 时长：Info 2000ms / Error 3000ms；Fluent Toast 默认 timeout 3000ms 且可配置。Error 与 Fluent 一致，Info 偏短，长文案可能来不及读。

### 5.14 小控件细节放大图

> 以下为从真实渲染图裁切的 2–4 倍放大图，只用于核对小控件形态；原始整屏图见 §2。
> Tooltip 与下拉 popup 展开态未单独出图：前者需鼠标驻留 500ms，后者需交互展开；两者的视觉规格分别由 egui `Frame::popup` 与 `POPUP_ITEM_H` 直接决定，证据见 S-04/S-05。

**Checkbox（S-01）**：14px 暗底 + 灰色勾，无 Fluent 的 16px 描边方框与品牌填充。

![Checkbox 细节](ui-audit-2026-12-05/details/checkbox.png)

**Radio card（S-02）**：圆点 12px，Fluent Radio 为 16px；卡片本身的 2px 品牌边框/软底方向正确。

![Radio 细节](ui-audit-2026-12-05/details/radio-card.png)

**材质 pill（自定义分段控件）**：32px 高、radius 6、文字 12；若映射 Fluent Button medium，应为 32/14/600/radius 4；作为自定义分段控件可保留，但需在规范中登记。

![材质 pill 细节](ui-audit-2026-12-05/details/material-pills.png)

**Switch（S-03 / C-04）**：40×20、拇指 16；暗色开启态 `#115EA3` 比 Fluent 的 `#2899F5` 更暗；关态边框对比不足。

![Switch 细节](ui-audit-2026-12-05/details/switch.png)

**下拉框（G-02 / I-03 / S-04）**：控件 28px、箭头 10px；popup 选项 24px/radius 2/字 12。

![下拉框细节](ui-audit-2026-12-05/details/dropdown.png)

**输入框 + 按钮（G-01 / G-02）**：输入框与按钮均 28px/12px，Fluent medium 为 32px/14px。

![输入框与按钮细节](ui-audit-2026-12-05/details/textbox-button.png)

**滑杆（G-03）**：4px 轨 + 16px 拇指 + 20px 行高；图为禁用态（材质未生效），启用态拇指为白色。Fluent small 为 16/2/24，medium 为 20/4/32。

![滑杆细节](ui-audit-2026-12-05/details/slider.png)

**设置页左栏（G-07 / S-08）**：36px 行高、16px 图标、3×16 方角指示条；Fluent NavItem 为 40px/20px/4×20 圆形指示条 + 600 选中字重。

![左栏导航细节](ui-audit-2026-12-05/details/nav.png)

**卡片头（T-03 / I-01）**：16px 图标 + 12px 间距 + 14px/400 标题 + 12px 描述；Fluent CardHeader 的图标/标题字重更重（图标 20、标题 600）。

![卡片头细节](ui-audit-2026-12-05/details/card-header.png)

**页脚键帽（G-12 / S-13）**：20px 高、radius 5、proportional 12、padding 8（设置对话框内的键帽为 monospace 12）；映射 Fluent Tag extra-small 时应为 radius 4、padding 5、caption1 12/16。

![键帽细节](ui-audit-2026-12-05/details/keycap-footer.png)

**版本徽标（S-12）**：16px 胶囊、10px monospace 400、1px 描边；Fluent Badge small 为 10/14 600、透明描边。

![版本徽标细节](ui-audit-2026-12-05/details/version-chip.png)

**Toast（C-03 / T-07 / F-02）**：16px 图标 + 12px 文字、padding 12×8、radius 8、card 底；Fluent Toast 为 14/20 600、padding 12、radius 4、bg1 + shadow8。

![Toast 细节](ui-audit-2026-12-05/details/toast.png)

---

## 6. 符合项与保留决策（不要"修掉"的部分）

以下不是偏差，或属有意决策，评审时不应按缺陷处理：

1. **中性色 token 全量对齐**：bg1/2/3、stroke1/2、fg1–4、card/cardHover、row hover/pressed/selected、overlay、success/danger 与 `@fluentui/tokens` 逐值一致（§3.1）。
2. **品牌 ramp 采用 Windows 11 值**：`#0F6CBD` / `#115EA3` / `#479EF5` 是 Windows 11 品牌体系，不是 `@fluentui` 默认 web ramp；应在设计规范中显式登记，避免后续被误改为 `#0078D4`。
3. **无边框命令面板**：启动器形态，Fluent 2 的 Window/TitleBar 规范不适用；关闭路径（Esc / 托盘）需在帮助页与无障碍说明中保持可见。
4. **列表行 40px 密度**：启动器一屏 9–12 行是产品决策；Fluent ListItem 的 44px 不是硬约束。可保留 40，但圆角建议统一到 4（G-04）。
5. **"不用加粗字体"的用户决策**：2026-09-13 真机反馈导致撤销 600 字重。本报告将其登记为**有意偏离**（T-01），但需承认它同时削弱了 Fluent 的层级与可访问性；建议至少恢复"标题/按钮/分组标题"三类语义字重，而不是全站 400。
6. **Mica/Acrylic 材质**：与 Fluent 2 / Windows 11 方向一致，保留。
7. **亮色 card_hover 偏灰一档**：为避免"白卡 hover 变纯白不可辨"，属合理工程修正；建议在设计规范中说明与 Fluent token 的差异。
8. **CJK 字距 +0.05em**：缓解雅黑小字号压缩的排印补偿，可保留，但应只作用于 CJK 标题，不应污染拉丁标题（T-10）。
9. **材质态半透行态**：Mica/Acrylic 生效时，行 hover/selected/卡片使用 alpha 玻璃（如 `rgba(255,255,255,20/26)`），回退态与 Fluent token 实色一致；这是材质适配，不是色值错误。

---

## 7. 修复优先级与建议

### 7.1 第一批（高影响：全部 P1 + 2 项关联 P2）

| 顺序 | 项 | 建议动作 | 预估改动面 |
|---|---|---|---|
| 1 | A-01/A-04 | 为自绘可交互项补 `focusable` + 键盘激活（Tab/Space/Enter）+ 2px 双色焦点环；优先做设置页导航、按钮、开关、radio-card、pill、滑杆 | `ui/settings_view/*`、`ui/row.rs`、`ui/widgets.rs` |
| 2 | A-02 | 设置页左栏接入 egui 焦点链，支持 Tab/↑↓ 切换栏目；选中项与焦点项分离 | `ui/settings_view.rs` |
| 3 | A-03 | 滑杆补 Arrow/Home/End/PageUp/PageDown，步长 1/10 | `ui/settings_view/widgets.rs` |
| 4 | C-04 | 关闭态开关边框改 `colorNeutralStrokeAccessible`（`#ADADAD`/`#616161`），核对暗色 ≥3:1 | `widgets.rs` |
| 5 | C-05 | 危险主按钮改 `#C50F1F`（或等价 danger background token）+ 白字，核对 ≥4.5:1 | `ui/confirm.rs` |
| 6 | T-01 | 恢复真实 600 字重：加载 `Segoe UI Semibold` / `Microsoft YaHei Bold` 或 Segoe UI Variable 字重轴；至少用于标题/按钮/分组标题/卡头 | `platform/fonts.rs`、`theme/tokens.rs` |
| 7 | A-05 | 模态框补初始焦点、Tab 圈闭、关闭后焦点归还；遮罩阻断 hover | `ui/confirm.rs`、`hotkey_dialog.rs` |
| 8 | C-02 | 骨架改用 `colorNeutralStencil1/2`，暗色比画布更亮 | `ui/states.rs` |
| 9 | C-09 | 品牌底 token 不再当文字色：待批准提示/热键警示/超链接改 `accent_stroke`（暗 `#479EF5`），核对 ≥4.5:1 | `extensions.rs`、`hotkey_dialog.rs`、`visuals.rs` |

### 7.2 P2（一致性与可访问性）

- **控件尺寸**：G-01/G-02 将设置页标准控件统一到 32px / 14px 600；若坚持 compact，需在规范中定义"dd-run compact"并说明不属 Fluent 2 标准档。
- **排印 ramp**：T-02/T-03/T-04/T-06/T-07 按 Fluent ramp 重排（20/28 600、16/22 600、14/20 600、12/16 600），并补行高（T-08）。
- **字体族**：T-09 优先 Segoe UI Variable（Win11），回退 Segoe UI；数字用 Bahnschrift（T-11）。
- **图标**：I-01/I-03 把菜单/导航/卡头图标提到 20px，下拉箭头 20px；补 filled 状态（I-02）。
- **阴影**：F-01/F-02 交换 Menu 与 Toast 的 shadow 档位；F-04 补浮层进出场（200ms，curveEasyEase）。
- **HC / 动效偏好**：A-06 读 `SPI_GETHIGHCONTRAST`，A-07 读系统动画开关；HC 下改用系统色 + 双色焦点环。
- **AccessKit**：A-08/A-09 为行/导航/卡片/开关/Toast 注册角色、名称、状态。
- **小控件**：S-01 复选框改 16px/1px 描边/品牌选中；S-03 开关暗色开启态改 `#2899F5` + 18px 拇指；S-04 下拉选项 32px/14/radius 4；S-05 Tooltip 4/12/240；S-07 补列表 Tag 渲染；S-08 导航图标 20/选中 600/指示条 4×20；S-09 卡片 radius 4 + stroke1；S-14 滑杆拇指/已选轨改 `#2899F5`、轨端胶囊；S-16 主按钮补 hover/pressed；S-18 片段表单改用自绘 textbox；S-19 颜色选择器换 Fluent 风格或自定义封装。
- **错误文本**：C-11 错误/失败原因至少 12/16，并在暗色卡面上保证 ≥4.5:1（可用 fg1 正文 + danger 图标）。
- **字段层级**：T-12 把卡片内"材质/着色/不透明度"等 14/400 标签改为 body1Strong 14/20 600。

### 7.3 P3（细节与规范登记）

- G-04 行圆角统一 4；G-05 菜单密度对齐 Fluent（138/6/4/20）；G-06 Dialog 600/24；G-07 导航 40；G-09 空态图标 48；G-10 Toast 292/12；G-11 命中区 32；G-12 键帽圆角 4/6。
- C-06 占位符改 foreground4；C-07 菜单 hover 图标品牌色；C-08 暗色描边/阴影二选一加强。
- T-10 字距只在 CJK 生效；F-03 阴影补 ambient 层；F-05 动效 token 化；F-06 明确卡片 outline 定位；A-10 光标语义统一；A-11 支持系统文本缩放。
- S-02 Radio 圆点 16；S-06 搜索图标 20 / Spinner ≥16；S-10 内容留白 24、卡片间距 12；S-11 Spinner 档位与 1.5s；S-12 徽标 600；S-13 键帽按 Tag extra-small 收敛；S-20 滚动条收敛到 2–6px overlay。
- C-10 搜索框在无材质时改不透明 bg3；T-13 对话框正文改 foreground1；G-13 聚焦线改为输入框底边；S-15 输入/下拉/按钮默认底改 bg1，补 textbox hover；S-17 Toast 补关闭/动作与堆叠；I-06 补 emoji 兜底字体、I-07 冷启动字体预加载；A-12 Tooltip 支持键盘聚焦触发；A-13 齿轮/返回补 tooltip 与 aria-label；A-14 只读模式补页内 Banner；F-08 控件状态切换补 100/200ms 过渡。

---

## 8. 验收清单（修复后逐项打勾）

### 8.1 颜色与对比

- [x] 骨架屏在亮/暗下都比画布更亮（C-02）
- [x] 开关关闭态边框对比 ≥3:1（C-04）
- [x] 危险按钮文字对比 ≥4.5:1（C-05）
- [x] Toast 使用 bg1 + shadow8（C-03/F-02）
- [x] 占位符使用 foreground4（C-06）
- [x] 菜单 hover 图标品牌色（C-07）
- [x] 品牌底 token 不再作文字色，待批准/超链接 ≥4.5:1（C-09）
- [x] 小号错误文本 ≥4.5:1 且不小于 12/16（C-11）
- [x] 无材质回退时搜索框为不透明 bg3（C-10）

### 8.2 排印

- [x] 标题/按钮/分组标题/卡头为 600 字重（T-01/T-02/T-03/T-04）
- [x] 控件文字 14/20（T-05）
- [x] Dialog 标题 20/28 600（T-06）
- [x] Toast 14/20 600（T-07）
- [x] 全部文本使用 Fluent 行高（T-08）
- [x] Segoe UI Variable / Bahnschrift 落地（T-09/T-11；Bahnschrift 按 §0.2 登记不适用）
- [x] 字段/子节标签 14/20 600（T-12）
- [x] Dialog 正文使用 foreground1（T-13）

### 8.3 几何

- [x] 标准控件 32px，small 24px，large 40px（G-01/G-02）
- [x] 滑杆整档 small 16/2/24 或 medium 20/4/32（G-03）
- [x] 菜单 138/300/6/4/20（G-05）
- [x] Dialog 600/24（G-06）
- [x] 图标按钮 32（G-11）
- [x] 搜索聚焦线为输入框底边 2px（G-13）

### 8.4 交互与无障碍

- [x] 所有可交互项有焦点环（A-01）
- [x] 设置左栏可 Tab/↑↓（A-02）
- [x] 滑杆键盘可调（A-03）
- [x] 开关/radio/pill/按钮可 Tab + Space/Enter（A-04）
- [x] 模态焦点圈闭/归还（A-05）
- [x] HC 主题可读（A-06｜2026-12-06 收口：系统 HC 检测 + 系统色映射 + 1Hz 热刷新 + WCAG 单测 + HC 金图两张 + 真机开关走查）
- [x] 遵循系统减少动画（A-07）
- [x] AccessKit 角色/名称/状态（A-08｜2026-12-06 收口：启用 `eframe/accesskit`（依赖 +3 crate），13 类自绘控件补 `WidgetInfo`，开关/滑杆补行名 15 处；kittest 3 条 + 真机 UIA 走查：行=Button+Toggle、开关=CheckBox、滑杆=Slider 带值、导航 TogglePattern 可激活）
- [x] Toast live-region（A-09｜2026-12-06 收口：`Role::Alert` + `Live`（Error=Assertive，其余 Polite）+ 显式 label；kittest 断言通过）
- [x] Tooltip 可键盘触发（A-12｜设置页标签已支持；列表行登记不做）
- [x] 齿轮/返回有 tooltip 与可访问名称（A-13）
- [x] 只读模式页内 Banner（A-14）

### 8.5 阴影与动效

- [x] Menu shadow16（F-01）
- [x] Toast shadow8（F-02）
- [x] 浮层 200ms 进出场（F-04｜入场已完成；**Toast / 菜单 / 确认框出场 2026-12-06 已补**：关闭后 200ms 淡出 + 下滑 8px 的内容快照，不接交互、不重复播报，菜单不铺捕获层、确认框不铺遮罩且动作在淡出开始时即执行；热键捕获框出场仍登记）
- [x] 动效时长/曲线 token 化（F-05）
- [x] 控件状态切换 100/200ms 过渡（F-08）

### 8.6 小控件

- [x] Checkbox 16px + 1px 描边 + 品牌选中（S-01）
- [x] Radio 圆点 16px（S-02）
- [x] Switch 暗色开启 `#2899F5` + 18px 拇指（S-03）
- [x] 下拉选项 32px/14/radius 4（S-04）
- [x] Tooltip radius 4 / max 240 / 12/16（S-05）
- [x] 搜索图标 20 / Spinner ≥16（S-06）
- [x] 列表 Tag 恢复渲染（S-07｜**处置=不改代码**：tags 为内部匹配字段，维持 D13 不渲染；`main.rs` / `state.rs` / `ui/states.rs` 注释与 implementation / protocol 展示注已同步）
- [x] 导航图标 20 / 选中 600 / 指示条 4×20（S-08）
- [x] 设置卡片 radius 4 + stroke1（S-09）
- [x] 内容边距 24 / 卡片间距 12（S-10）
- [x] Spinner 使用 16/20/24/28 档与 1.5s（S-11）
- [x] 徽标 10/14 600（S-12）
- [x] 键帽按 Tag extra-small 收敛（S-13）
- [x] Slider 拇指/已选轨品牌色 + 胶囊端（S-14）
- [x] 输入/下拉/按钮默认底 bg1 + textbox hover（S-15）
- [x] 主按钮 hover/pressed（S-16）
- [x] Toast 关闭/动作/堆叠（S-17｜关闭 + 排队 + 悬停暂停已落地；动作区受协议冻结阻挡——`ShowToast` 无动作字段，按做不到登记）
- [x] 片段表单输入框统一 Fluent textbox（S-18）
- [ ] 自定义颜色选择器 Fluent 化（S-19｜登记，单列后续）
- [x] 滚动条 2–6px overlay（S-20）
- [ ] Emoji 有兜底字形（I-06｜登记不做）
- [ ] 冷启动无字体闪烁（I-07｜登记不做）
- [x] Tooltip 键盘聚焦可触发（A-12）

---

## 9. 附录

### 9.1 token 对照总表（核心）

| 类别 | 本项目 | Fluent 2 | 状态 |
|---|---|---|---|
| 画布 / 下沉 / 输入 | `#292929` / `#1F1F1F` / `#141414` | `#292929` / `#1F1F1F` / `#141414` | 一致 |
| 描边 | `#666666` / `#525252` | `#666666` / `#525252` | 一致 |
| 前景 | `#FFFFFF` / `#D6D6D6` / `#ADADAD` / `#999999` | 同左 | 一致 |
| 卡片 | `#333333` / hover `#3D3D3D` | `#333333` / `#3D3D3D` | 一致 |
| 行态 | hover `#3D3D3D` / pressed `#1F1F1F` / selected `#383838` | 同左 | 一致 |
| 品牌 | `#0F6CBD` / `#115EA3` / `#479EF5` | `#0078D4` / `#106EBE` / `#2899F5` | 有意偏离（Win11 ramp） |
| 状态 | success `#54B054` / danger `#DC626D`（暗） | 同左 | 一致 |
| 圆角 | 2 / 4 / 6 / 8 / 5 | 2 / 4 / 6 / 8 / circular | 5 非 token |
| 控件高 | 24 / 28 / 36 / 40 | 24 / 32 / 40 | 28/36 非标准 |
| 关键时长 | 0.12 / 0.9 / 1.4 s | 50–500 ms | 非 token |

### 9.2 证据索引（按文件）

| 文件 | 相关偏差 |
|---|---|
| [`theme/palette.rs`](../crates/dd-gui/src/theme/palette.rs) | C-01/C-08、F-01/F-02/F-03、菜单几何 |
| [`theme/tokens.rs`](../crates/dd-gui/src/theme/tokens.rs) | T-01/T-04/T-10、G-04/G-11/G-12 |
| [`platform/fonts.rs`](../crates/dd-gui/src/platform/fonts.rs) | T-01/T-09、I-04 |
| [`ui/panel.rs`](../crates/dd-gui/src/ui/panel.rs) | C-06、T-04、A-07、F-07 |
| [`ui/states.rs`](../crates/dd-gui/src/ui/states.rs) | C-02、G-08/G-09、F-05 |
| [`ui/row.rs`](../crates/dd-gui/src/ui/row.rs) | G-04、A-08、S-05、S-07 |
| [`ui/settings_view.rs`](../crates/dd-gui/src/ui/settings_view.rs) | T-02、G-07、G-11、A-01/A-02、S-08 |
| [`ui/settings_view/widgets.rs`](../crates/dd-gui/src/ui/settings_view/widgets.rs) | C-04、G-01~G-03、G-12、I-03、A-01/A-03/A-04、F-01、S-02/S-03/S-04/S-12/S-13 |
| [`ui/settings_view/appearance.rs`](../crates/dd-gui/src/ui/settings_view/appearance.rs) | T-03、G-01/G-02、S-03 |
| [`ui/settings_view/general.rs`](../crates/dd-gui/src/ui/settings_view/general.rs) | T-03、G-01/G-02、S-01/S-05 |
| [`ui/settings_view/search.rs`](../crates/dd-gui/src/ui/settings_view/search.rs) | T-05、G-02、S-05 |
| [`ui/settings_view/extensions.rs`](../crates/dd-gui/src/ui/settings_view/extensions.rs) | I-01、T-11、C-09 |
| [`ui/settings_view/hotkey_dialog.rs`](../crates/dd-gui/src/ui/settings_view/hotkey_dialog.rs) | T-06、G-06、A-05、C-09 |
| [`ui/confirm.rs`](../crates/dd-gui/src/ui/confirm.rs) | C-05、T-06、G-06、A-05 |
| [`ui/context_menu.rs`](../crates/dd-gui/src/ui/context_menu.rs) | G-05、C-07、F-01 |
| [`ui/toast.rs`](../crates/dd-gui/src/ui/toast.rs) | C-03、T-07、G-10、F-02、A-09 |
| [`ui/icons.rs`](../crates/dd-gui/src/ui/icons.rs) | I-05 |
| [`state.rs`](../crates/dd-gui/src/state.rs) / [`main.rs`](../crates/dd-gui/src/main.rs) | S-07（tags 字段与设计声明） |

### 9.3 复现与更新说明

- 本报告截图由一次性 `egui_kittest` 生成器产出；生成器已从 `snapshot_tests.rs` 移除，避免把非 CI 门禁的捕获逻辑留在测试面。
- 如需在后续版本重跑：按 §1.1 的命令恢复同一夹具（中文标题、三条 section、文件行、扩展信任/失败态）即可。
- 金图（`crates/dd-gui/tests/snapshots/`）与本报告的"完整内容图"职责不同：前者是逐字节回归，后者是人的 Fluent 2 对照材料，不参与 CI 像素断言。

---

> **审计结论**：dd-run v0.4.0 的 Fluent 2 基础扎实，颜色与材质已高度对齐；真正的"偏差"主要不是色值，而是**字号字重体系、控件尺寸档、焦点/键盘无障碍、阴影与动效层级**。建议按 §7.1 的 P1 顺序先做 8 项，可一次性消除绝大部分"看起来不像 Fluent"的根因，并显著提升键盘可用性。
