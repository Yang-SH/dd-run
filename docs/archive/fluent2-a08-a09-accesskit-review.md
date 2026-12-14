# A-08 / A-09 AccessKit 依赖评审与实施方案

> **状态**：已实施并收口（2026-12-06，用户批准后落地） ｜ **版本**：v1.2 ｜ **日期**：2026-12-06
> **范围**：`fluent2-ui-remediation-plan.md` §5 C-4 的 A-08（AccessKit 角色/名称）与 A-09（Toast live-region）。两者都依赖 `eframe/accesskit` feature，属方案里的「单列」项，前置即本文档。

## 1. 结论

**建议批准**：启用 `eframe` 的 `accesskit` feature，并把 A-08/A-09 分两批落地。

理由：增量只有 **3 个 crate**、全部来自 AccessKit 官方仓库（MIT OR Apache-2.0），Windows 侧复用 `winit` 既有接入；不启用则该 feature 下 `WidgetInfo` 不会进入 UIA 树，Narrator/朗读器读到的只有空白画布——A-08 本质上是「要么加、要么不做」。

## 2. 依赖增量（实测）

测法：`cargo tree -p dd-gui -e normal` 前后对比（同一 `Cargo.lock`，仅切 feature）。

| 项 | 结果 |
|---|---|
| 正常依赖 crate 数 | 181 → **184** |
| 新增 crate | `accesskit_consumer 0.35.0`、`accesskit_windows 0.32.1`、`accesskit_winit 0.32.2` |
| 已在树内（不新增） | `accesskit 0.24.1`、`windows 0.62.2`（wgpu 侧已有，无重复大版本） |
| 许可 | MIT OR Apache-2.0 / Apache-2.0（AccessKit org） |
| 增量编译（debug，`windows-gnu` 1.98） | **2m09s**（`windows`/`accesskit_windows`/`accesskit_winit`/`egui-winit`/`eframe`/`dd-gui` 重编译，无增量缓存） |
| release 体积 | **未实测**（需实跑 `cargo build --release`；经验区间 +0.5–1 MB，落地时回填真实值） |

feature 链路：`eframe/accesskit → egui-winit/accesskit → accesskit_winit → accesskit_windows(UIA) / accesskit_unix(AT-SPI) / accesskit_macos`。Linux/macOS 的 CI job 会各多编译一个平台后端，属预期。

## 3. 能力核查（egui 0.36.2 / accesskit 0.24.1）

| 需要的能力 | API | 备注 |
|---|---|---|
| 角色 + 名称 | `Response::widget_info(…WidgetInfo::labeled(typ, enabled, label))` | `typ` 映射 Role（Button/CheckBox/RadioButton/ComboBox/Slider…） |
| 选中 / 开关态 | `WidgetInfo::selected(typ, enabled, selected, label)` | 落到 `accesskit::Toggled::True/False` |
| 数值（滑杆） | `WidgetInfo { value: Some(f64), .. }` | 字段公开，可叠加 `labeled` |
| 免控件节点（live region） | `Context::accesskit_node_builder(id, \|node\| …)` | `node.set_role(Role::Alert)` + `node.set_live(Live::Assertive/Polite)` |
| 与焦点联动 | `Sense::click()` 已含 `FOCUSABLE`；`fill_accesskit_node_common` 自带 Focus/Click action | 与 A-01~A-05 的自绘焦点环/键盘激活兼容 |

`egui` 直接 `pub use accesskit;`，**不需要**把 `accesskit` 加成直接依赖。

## 4. 自绘控件盘点（本次要补 `WidgetInfo` 的点）

`Sense::click()` 共 14 处，按其承载的控件归类：

| 面 | 位置 | 角色 / 名称来源 |
|---|---|---|
| 结果行 | `ui/row.rs`（hit resp） | Button，`title + result_category`，选中态 |
| 设置导航 | `ui/settings_view.rs::nav` | Button，栏目名，选中态 |
| 图标按钮（齿轮/返回） | `ui/widgets.rs::draw_icon_button` | Button，`label` 参数（已有可见名称） |
| 标准/次级/危险按钮 | `settings_view/widgets.rs::fluent_button_sized` | Button，按钮文字 |
| 主题单选卡 | `draw_radio_card` | RadioButton，`label + sub`，选中态 |
| 密度/圆角 pill | `draw_density_pill` | RadioButton，`label`，选中态 |
| 复选 | `draw_checkbox` | CheckBox，`label`，选中态 |
| 开关 | `draw_switch_fn` | CheckBox，**需新增 `label` 入参**（11 个调用点各传所在行标题） |
| 下拉 | `draw_fluent_dropdown` | ComboBox（当前值）+ 选项 Button（选中态） |
| 不透明度滑杆 | `draw_slider_row_with_pct` | Slider，**需新增 `label` 入参**（4 个调用点） |
| 对话框按钮 | `ui/confirm.rs` | Button，按钮文字 |
| 右键菜单项 | `ui/context_menu.rs` | Button，`e.label` |
| Toast | `ui/toast.rs` | A-09：整条挂 `Role::Alert` + `Live`（Error=Assertive，其余=Polite） |

开关 11 个调用点：`general.rs`（开机自启 / 启动自检）+ `search.rs`（8 处）+ `extensions.rs`（扩展启用）。滑杆 4 个调用点：`appearance.rs`（浓淡强度 / 材质不透明度 / 图片不透明度 / 着色强度）。

## 5. 实施批次

| 批次 | 内容 | 出口 |
|---|---|---|
| A-08a | 启用 feature；`ui/focus.rs` 增 `a11y_label` / `a11y_selected` 助手；覆盖结果行、设置导航、图标按钮、全部 `fluent_button`、单选卡/pill/复选/下拉、确认框、右键菜单 | `cargo test -p dd-gui --lib` 全绿；kittest 能按角色/名称取到结果行与导航项；金图零像素变化 |
| A-08b | 开关与滑杆补 `label` 入参并接线（15 个调用点）；UI 快照确认无几何变化 | 同上 + 新增开关/滑杆的 toggled/value 断言 |
| A-09 | Toast live region（`Role::Alert` + `Live`，Error 用 Assertive）；新 Toast 复用一个节点 id，靠 label 变化触发播报 | kittest 断言节点 `live` 属性；真机 Narrator 走查 |
| 收口 | 真机 Narrator 走查（面板/设置四栏/确认框/Toast）+ 文档回写 | 走查记录进 `implementation.md` |

## 6. 验证方案

1. **自动化**：`egui_kittest 0.36` 已依赖 `kittest 0.4`，提供 `get_by_role` / `get_by_role_and_label`；在现有快照 harness 上直接断言「行 → Button + 标题」「导航 → Button + 栏目名 + selected」「Toast → Alert + live」。金图用 `UPDATE_SNAPSHOTS=0` 逐张自比，`WidgetInfo` 不入绘制，预期零差异。
2. **真机 UIA**：启动 debug 版后用 UIA 客户端（PowerShell `UIAutomationClient` 或 Python comtypes）dump 控件树，核对 Name/ControlType/IsEnabled/ToggleState。
3. **Narrator 人工腿**（不可自动化）：开启讲述人，走查主面板、设置四栏、确认框、错误 Toast；判据 = 每步能读出「名称 + 角色 + 状态」，Toast 不需聚焦即播报。

## 7. 风险与回滚

| 风险 | 处置 |
|---|---|
| 体积 / 编译时间 | 增量编译 2m09s；**release 体积实测 +325,632 B（318 KiB / 约 0.31 MiB）**：同源码仅切 feature，`dd-run.exe` 9,384,960 B（无 accesskit）→ 9,710,592 B（有 accesskit） |
| Linux/macOS 后端 | `check-linux` / `check-macos` 各多一个平台 crate；先跑双目标 `check` 再收口 |
| Narrator 播报噪音（每帧节点重建） | live region 只在 Toast 消息变化时更新 label；常规控件靠焦点事件，不加 live |
| 回退 | 去掉 `accesskit` feature 即回到现状；`WidgetInfo` 调用在无 feature 时无绘制/布局副作用，可保留 |

## 8. 实施结果（2026-12-06）

用户批准「全部实施」后，按 §5 三批一次落地，全部改动在工作副本（未 commit）。

| 批次 | 落地内容 | 位置 |
|---|---|---|
| A-08a 核心面 | 结果行、设置导航、图标按钮、标准按钮（三档共用）、主题单选卡、密度/圆角 pill、复选框、下拉触发与选项、确认框按钮、右键菜单项 | `ui/row.rs`、`ui/settings_view.rs`、`ui/widgets.rs`、`ui/settings_view/widgets.rs`、`ui/confirm.rs`、`ui/context_menu.rs` |
| A-08b 开关与滑杆 | `draw_switch_fn` 增 `label` 入参（11 个调用点：1 扩展行 + 2 常规 + 7 搜索 + 1 历史）；`draw_slider_row_with_pct` / `draw_opacity_slider` 增 `label`（4 个调用点：强度 / 材质不透明度 / 图片不透明度 / 着色强度），滑杆带 `WidgetInfo.value` | `ui/settings_view/widgets.rs`、`extensions.rs`、`general.rs`、`search.rs`、`appearance.rs` |
| A-09 Toast | 固定 id 1×1 节点，`Role::Alert` + `Live`（Error=Assertive，其余 Polite）+ 显式 `set_label`（`WidgetInfo` 只落 value） | `ui/toast.rs`、`ui/focus.rs::a11y_live_region` |
| 助手 | `focus::a11y_label` / `a11y_selected` / `a11y_live_region`（未启用 feature 时无绘制副作用） | `ui/focus.rs` |

### 8.1 验证

- 语义树单测（无 GPU，`egui_kittest::Harness::new_ui`）：`a11y_tests` 4 条 —— CheckBox + `Toggled::True`、Button + label、Alert + `Live::Assertive`。
- 门禁：`cargo test -p dd-gui --lib` **461 passed / 0 failed / 18 ignored**；`cargo clippy -p dd-gui --all-targets` 零告警；`cargo fmt --check` 零差异。
- 真机 UIA（隔离 APPDATA + Ctrl+Space 呼出，`UIAutomationClient` 读树）：

| 面 | 观察 |
|---|---|
| 根页结果行 | `Button`，名称 `打开终端，命令` / `使用 Google 搜索，网页`（标题，类别）；选中行 `ToggleState=On` |
| 根页搜索框 | `Edit`，名称 `搜索命令…（Ctrl+F 搜文件）`（补 `a11y_name`：TextEdit 默认只带 hint text，UIA 无名称） |
| 设置按钮 | InvokePattern 可直接打开设置（a11y 动作闭环） |
| 导航 | `Button` + 选中态；`TogglePattern.Toggle` 可切到「常规」（动画后 On/Off 正确翻转） |
| 开关 | `CheckBox`：显示所有应用 / 开机自启 / 启动时检查更新 / 退格键返回 / 单击激活 / 界面动效，状态与界面一致 |
| 滑杆 | `Slider`：不透明度 value=40、图片不透明度 value=20、着色强度 value=0 |
| 下拉 | `ComboBox`：跟随系统 / 8 / URL / 返回上一级（默认） |

### 8.2 收口结果（2026-12-06 补测）

- **release 体积**：同源码仅切 feature 各构建一次，`dd-run.exe` **9,384,960 B → 9,710,592 B = +325,632 B（318 KiB / 约 0.31 MiB，+3.5%）**，显著低于评审时的 0.5–1 MB 预估；构建耗时 release 全量 6m24s / 增量 3m51s。
- **Linux**：本地无 linux target（只有 `x86_64-pc-windows-gnu`），未本地跑；CI 的 `build / test (linux, O6 gate)`（`ubuntu-latest` + `x86_64-unknown-linux-gnu`）跑 `quality` 套件，其中 `cargo build --workspace --all-targets` 会编译 `accesskit_unix`——即该平台的编译门禁。
- **macOS**：CI 已有 `build / test (macos, O6 gate)`（`macos-latest` + `aarch64-apple-darwin`，同跑 workspace 全目标构建），`accesskit_macos` 由该 job 覆盖；本轮未本地跑（Windows 主机无法交叉链接），以流水线为准。
- **Narrator**：未人工听测（需真人开朗读器逐条听）；UIA 树、角色、名称、Toggle/Value 与 Alert live 语义已由 kittest 断言 + 真机 UIA 走查覆盖。

### 8.3 Narrator 人工验收清单（待执行）

前置：`Win + Ctrl + Enter` 开 Narrator；面板热键 `Ctrl+Space`（默认 `Alt+Space` 常被系统占用，隔离 APPDATA 下可预写 `{"hotkey_mods":2,"hotkey_vk":32}`）。

| # | 操作 | 预期播报 | 判定 |
|---|---|---|---|
| 1 | 热键呼出面板，按 ↓ 逐行移动 | 「打开终端，命令，按钮，已选中」这类「标题 + 类别 + 角色 + 选中态」；换行后选中态随焦点迁移 | ☐ |
| 2 | 在结果行上按 Enter | 执行该行且焦点回到输入框，播报不重复堆积 | ☐ |
| 3 | `Ctrl+,` 进设置，↑↓ 切左栏 | 「外观，按钮，已选中」；切到「常规」后应为「常规，按钮，已选中」 | ☐ |
| 4 | 外观页 `Tab` 到「不透明度」滑杆，←/→ 调整 | 报出名称与变化后的百分比（值来自 `WidgetInfo.value`） | ☐ |
| 5 | 常规页 `Tab` 到「开机自启」，空格 | 报出「开 / 关」，与界面一致 | ☐ |
| 6 | 触发一次 Toast（如「恢复默认」后的提示） | 不移动焦点即播报提示正文；错误类（Assertive）打断当前播报 | ☐ |
| 7 | 打开右键菜单，↑↓ 移动 | 逐项报出菜单文字，Enter 可执行 | ☐ |

失败判据：读到空白名称、只有「按钮」、状态与界面不符，或 Toast 完全不播报。任一失败记录行号/控件名，回到 `ui/row.rs` / `ui/settings_view/widgets.rs` 对应 `a11y_*` 调用点排查。
