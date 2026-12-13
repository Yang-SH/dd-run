# dd-run Fluent 2 界面整改实施方案

> **状态**：已落地（A / B / C 三批 + A-06 高对比度主题全部完成；真机 7 腿全部有结论——6 腿通过、窄宽部分通过、DPI 200% 本机 1080p 不可选，见 §7.3） ｜ **版本**：v1.29 ｜ **最后更新**：2026-12-13
> **依据**：[`fluent2-ui-audit-2026-12-05.md`](./fluent2-ui-audit-2026-12-05.md)（审计基线 v1.2 / v0.4.0）
> **关联**：[`settings-keys-typography-plan.md`](./settings-keys-typography-plan.md) · [`icons-typography-plan.md`](./icons-typography-plan.md) · [`implementation.md`](./implementation.md) · [`INDEX.md`](./INDEX.md)

---

## 0. 结论与执行口径

### 0.1 已确认的三项决策（2026-12-05）

| 决策 | 结论 | 影响 |
|---|---|---|
| T-01 字重 | **恢复语义 600**：标题 / 卡头 / 分组标题 / 列表行名 / 标准按钮 / 选中导航使用真实 600；正文与描述保持 400 | 覆盖 2026-09-13「不用加粗字体」旧决策；字体栈新增 `seguisb.ttf` / `msyhbd.ttc` |
| 实施范围 | **P1 → P2 → P3 三批**，90 个审计 ID 全部在 §6 登记处置 | P1 先形成可验收闭环；P2/P3 可按批暂停 |
| 无障碍深水区 | **键盘焦点先行**：本轮做 A-01~A-05；A-06 随后单列完成（2026-12-06），A-08 / A-09 于同日按评审结论落地 | 新增 `eframe` accesskit feature，依赖树 +3 crate（AccessKit 官方，MIT OR Apache-2.0） |

### 0.2 处置统计

| 处置 | 数量 | 说明 |
|---|---:|---|
| 本轮实施 | 75 | 含全部 P1 与多数 P2/P3（A-06 于 2026-12-06 收口；F-04 三层出场于同日收口；S-05 tooltip 箭头于同日补齐） |
| 部分实施（明确边界） | 2 | S-17 关闭/排队/悬停暂停（动作区受协议冻结）、A-12 行 tooltip 键盘触发受限 |
| 登记不做（本轮） | 8 | I-02 / I-04 / I-06 / I-07 / F-03 / F-06 / A-11 / S-19（A-08 / A-09 于 2026-12-06 转实施） |
| 说明项（不改） | 5 | C-01、M-01~M-04 |

> 合计 90 个 ID = 85 项偏差 + 5 项说明，与审计统计口径一致。

### 0.3 批次与门禁

| 批次 | 内容 | 数量 | 出口条件 |
|---|---|---:|---|
| A（P1） | 焦点基础设施、键盘可达、对比度、真实 600、骨架、模态圈闭 | 11 | 键盘-only 走查通过；对比度单测全绿；金图更新；根页 Tab 语义零变化 |
| B（P2） | 排印 ramp、控件 32/14、小控件核心、阴影交换、减少动画 | 36 | 常量断言全绿；650/780 宽与 125%/150% DPI 无截断；金图更新 |
| C（P3） | 细节 token、几何收尾、浮层动效、工具栏语义 | 38 | 逐项处置表关闭；不做项有登记与理由；文档回写完成 |

> **执行进度（2026-12-06）**：A 批（P1，11 项）✅ 已落地；B 批（P2，36 项）✅ 已落地；C 批（P3，38 项）✅ 已落地（`cargo test -p dd-gui --lib` 452 passed / clippy 零告警 / fmt 零差异）；§7.2 六张新金图已补并自比通过，既有 10 张待 CI snapshot job 正典重生成。**A-06 收口（2026-12-06）**：HC 金图两张（`high_contrast_root` / `high_contrast_settings`，本机 GPU 生成并逐张自比通过）+ 真机开关走查（HC 开启后主面板黑底白字、青色高亮可读；同一进程关闭 HC 后 ≤1 s 回到常规主题；系统 flags 已还原）。**A-08/A-09 落地（2026-12-06）**：启用 `eframe/accesskit`；13 类自绘控件补 `WidgetInfo`（结果行 / 导航 / 图标按钮 / 标准按钮 / 单选卡 / pill / 复选框 / 下拉与选项 / 确认框 / 右键菜单 / 开关 / 滑杆），开关与滑杆补行名入参（15 处调用点）；Toast 建 `Role::Alert` + `ARIA live` 固定 id 节点。`cargo test -p dd-gui --lib` 462 passed / 0 failed / 18 ignored（含 v1.7 补的滚动条 overlay 断言），clippy 零告警、fmt 零差异；真机 UIA 走查：结果行=Button（`标题，类别`，选中行 Toggle=On）、导航=Button（选中态 On/Off，TogglePattern 可激活）、开关=CheckBox（`开机自启`/`单击激活` 等 6 项，状态正确）、滑杆=Slider（`不透明度` value=40）、下拉=ComboBox、设置按钮 InvokePattern 可打开。**收口补测**：release 体积 +318 KiB（9,384,960 → 9,710,592 B，仅切 feature 的干净 A/B）；Linux/macOS 分别由 CI `build / test (linux, O6 gate)` / `build / test (macos, O6 gate)` 的 workspace 全目标构建覆盖（`accesskit_unix` / `accesskit_macos`）。

### 0.4 硬约束

1. **零协议 / 零清单 / 零设置 schema 改动**：不新增持久化字段，不改 `Settings` JSON 结构。
2. **根页键盘语义零变化**：`↑↓ / Tab / Shift+Tab / Enter / Home / End / PgUp / PgDn` 在 Root 列表与嵌套页的既有行为不变；焦点导航仅作用于设置页与浮层。
3. **最小改动**：只改 §2 规定的 token / 常量 / 绘制配方；不重构页面结构，不搬文件。
4. **可回滚**：每批一个独立提交；字体、阴影、焦点环均可单独 revert。
5. **单一事实源**：颜色只从 `theme::Palette` 取，几何只从 `theme` / `settings_view` 常量取，不在绘制层写裸值。

---

## 1. 冲突裁决（先于实施）

| # | 旧决策 / 文档 | 冲突点 | 裁决 | 必须回写 |
|---|---|---|---|---|
| X-1 | 2026-09-13「不用加粗字体」（`tokens.rs` 注释、审计 §6.5） | T-01 要求 600 | 按 §0.1 恢复**语义 600**，正文仍 400；`tokens.rs` 注释改为「语义 600，仅用于标题/按钮/分组/行名」 | 审计 §6.5、`tokens.rs`、`settings_view.rs` 页标题注释 |
| X-2 | D42 compact 档 28px / 12px（`settings-keys-typography-plan.md`） | G-01/G-02/T-05 要求 32 / 14 | **D42 控件档被取代**：标准控件 32/14；small 档仍 24/12 | 该文档状态行 + D42 行加「已被 Fluent 2 整改取代」 |
| X-3 | 根页 `Tab` = 列表移动（`page_keys.rs` §4.3） | A-02/A-04 需要 Tab 焦点遍历 | Tab 焦点**仅在设置页生效**；`handle_keys` 按页面条件消费，Root 行为不变 | `page_keys.rs` 注释 + `implementation.md` 决策留痕 |
| X-4 | `ROW_RADIUS = 6`（`tokens.rs`） | G-04 要求 4 | 统一为 4；列表 40px 行高保留 | `tokens.rs`、`theme.rs` 断言 |
| X-5 | 菜单 shadow8 / Toast shadow16（`palette.rs`、D10） | F-01/F-02 要求交换 | 菜单 shadow16、Toast shadow8；函数名保持，语义按调用组件重新落档 | `palette.rs` 注释、`theme.rs` 阴影单测 |
| X-6 | 滚动条 4px 静默 / 8px 悬停（B3） | S-20 要求 2–6px overlay | 改为静默 0 / 悬停 3 / 拖拽 6 的 overlay 语义 | `visuals.rs` 注释 |
| X-7 | 设计稿「tags chip」（`main.rs` / `state.rs` / `ui/states.rs` 旧注释；D13 已于 2026-09-05 废止行内 chip） | S-07 行内不渲染 tags | **确认 tags 为内部匹配字段**，更新注释与文档；不恢复 chip（维护 D13） | `main.rs`、`state.rs`、`ui/states.rs`、`implementation.md` Root View 行；`protocol.md` 仅改展示描述注、不改字段，若冻结约束不允许改则登记 |
| X-8 | O5-a 移除 emoji 字体（体积取舍） | I-06 要求 emoji 兜底 | 维持 O5-a；I-06 登记不做，触发条件 = 产品明确要求用户数据 emoji 时必须可读 | 审计 §8.6 勾选改为「登记」 |
| X-9 | 后台字体加载 ~2.5s（I-07 已知取舍） | T-01 新增 `msyhbd.ttc` 会再增读盘 | 接受；mmap 文件页不计私有提交；门禁为字体热替换 ≤5s 且首帧无 panic | `fonts.rs` 注释、`implementation.md` 性能记录 |
| X-10 | 审计 §8.1 勾选清单 | 整改后需有完成状态 | 每批收口时更新 §8 勾选与审计版本（v1.3+），不在正文叠加追注 | `fluent2-ui-audit-2026-12-05.md` §8 |

---

## 2. 目标基线规格

### 2.1 新增颜色 token（`theme/palette.rs`）

| 字段 | 暗色 | 亮色 | Fluent 语义 | 用途 |
|---|---|---|---|---|
| `stroke_accessible` | `#ADADAD` | `#616161` | `colorNeutralStrokeAccessible` | 开关/复选框/单选的未选描边、滑杆未选轨 |
| `focus1` | `#FFFFFF` | `#000000` | `colorStrokeFocus1` | 焦点环外层 2px |
| `focus2` | `#000000` | `#FFFFFF` | `colorStrokeFocus2` | 焦点环内层 1px |
| `stencil1` | `#575757` | `#E6E6E6` | `colorNeutralStencil1` | 骨架 shimmer 亮端 |
| `stencil2` | `#333333` | `#FAFAFA` | `colorNeutralStencil2` | 骨架 shimmer 暗端 |
| `accent_compound` | `#2899F5` | `#0078D4` | `colorCompoundBrandBackground` | 开关开启、复选框选中、滑杆拇指/已选轨 |
| `danger_text` | `#FF99A4` | `#C50F1F` | `colorStatusDangerForeground3` | 错误/失败文本（保证 ≥4.5:1） |
| `danger_bg` | `#C50F1F` | `#C50F1F` | `colorStatusDangerBackground3` | 危险主按钮填充 |
| `danger_bg_hover` | `#B10E1C` | `#B10E1C` | `colorStatusDangerBackground3Hover` | 危险主按钮 hover |
| `danger_bg_pressed` | `#960B12` | `#960B12` | `colorStatusDangerBackground3Pressed` | 危险主按钮 pressed |

> `accent_hover` 继续承担 compound hover（暗 `#2886DE` / 亮 `#115EA3`）；`accent` 继续只用于大面积品牌底；`accent_stroke` 继续用于线状强调与品牌文字。

### 2.2 排印 ramp 与 helper（`theme/tokens.rs`）

| 样式 | 字号 / 行高 | 字重 | helper |
|---|---|---|---|
| caption2 | 10 / 14 | 400 | `caption2(text)` |
| caption1 | 12 / 16 | 400 | `caption1(text)` |
| caption1Strong | 12 / 16 | 600 | `caption1_strong(text)` |
| body1 | 14 / 20 | 400 | `body1(text)` |
| body1Strong | 14 / 20 | 600 | `body1_strong(text)` |
| body2 | 16 / 22 | 400 | `body2(text)` |
| subtitle2 | 16 / 22 | 600 | `subtitle2(text)` |
| subtitle1 | 20 / 28 | 600 | `subtitle1(text)` |

实现要点：

- `semibold(size)` 在 `SEMIBOLD_READY` 为 true 时**按字号选族**（v1.24）：`semibold_family_for(size)` 是纯函数，`< 16px` 返回 `SEMIBOLD_TEXT_FAMILY`（拉丁 `seguisb` 600 + CJK regular），`>= 16px` 返回 `SEMIBOLD_FAMILY`（再叠 CJK `msyhbd` bold），返回 `FontId::new(size, FontFamily::Name(族))`；字体未就绪/加载失败时返回 `proportional`（`setup_cjk_fonts` 同步段的 `prop` 在 O5-a 后可能为空，直接使用命名族会渲染异常）。两个族在同步占位段、后台字体栈（Windows `sb_text_order` / 非 Windows 回退）、`install_test_fonts` 四处都成对注册，少一处首帧就会引用未知族。
- `semibold_title(text, size)` = `semibold(size)` + 该字号对应的 `RichText::line_height(Some(h))`；**仅当文本含 CJK 时**加 `size * 0.05` 字距（T-10）。CJK 判定用 `U+4E00–U+9FFF` + `U+3000–U+303F` 全角标点范围，拉丁标题不加字距。
- `RichText::line_height` 的签名是 `Option<f32>`，调用写 `.line_height(Some(20.0))`。
- 所有可换行文本（`.wrap()` / 长描述 / 对话框正文 / Toast）必须使用上述 helper 或显式 `line_height`；单行 painter 文本不受 T-08 约束。

**现状与已知偏离（2026-12-06 字体复核）**：

- **helper 在生产代码里无调用者**：绘制层逐点手写 `.size() + .line_height()`（这些站点要与 painter 直绘、宽度预算同源）。helper 保留为 ramp 参考实现（`type_ramp_line_heights` 钉住输出），防回退靠门禁 `no_off_ramp_font_sizes_in_ui_sources`：`src` 里任何字面量字号不在 10/12/14/16/20/24/28/32/40 上即测试失败。该门禁补上了一个真实漏网——主题单选卡副标题曾写死 11 号（已改 12/16）。
- **CJK 的「600」在本机实际是 700**：Windows 无 YaHei Semibold，`semibold` 族对 CJK 绑 `msyhbd.ttc`（**Microsoft YaHei UI Bold**）；拉丁侧是 `seguisb.ttf`（真 600）。视觉上中文标题比规范略重一档。
- **小字号中文不走 700（v1.24 修正，v1.29 上调阈值）**：`msyhbd` 在 12–14px、1x 灰度抗锯齿、无 hinting 下笔画会粘连——设置页卡头「主题外观」「窗口材质与边框」与字段标签在 4x 放大下内框糊死（用户即以此报「加粗字体会导致字看不清」）。CJK 没有 Semibold，700 是唯一「加粗」选项，故改为**按字号分族**：低于阈值的 CJK 落 regular（拉丁仍 600，保住英文与数字的层级感），达到阈值才保留 bold。代价是小字号中文不再有字重层级，改由**字号差 + 颜色差**承担（卡头 14/`text` vs 副标题 12/`text3`）。
- **阈值 16 → 21（v1.29，2026-12-13）**：设置页标题「设置」（subtitle1 20px）用 700 时「置」的多横并笔（内横间隙被灰度抗锯齿填实），用户复报「还是有点看不清楚」。把 `SEMIBOLD_CJK_MIN_PT` 上调到 **21.0**：subtitle1（20px）及以下 CJK 全部回落 regular，title2（24px）以上仍 bold。实测同位置截图笔画由 2px 降到 1px、字腔打开，几何 / 基线 / 边距未动。回归由 `small_semibold_keeps_cjk_regular` 的 14/16/20/24 四点断言钉住。

  同轮复核更正了两处口径：① **20px 档不止一处**——除设置页标题，`confirm.rs` 的对话框标题同为 20px（v1.28 记「仅一处」有误），一并回落；② **16px 空态标题也随之回落**——阈值是单调的（`< T` 即 regular），救 20px 就不可能把 16px 留在 bold；v1.24 的「16px 以上 700 仍清晰」假设被 20px 的复报推翻，CJK bold 自此只留给 24px 以上。曾试把阈值收到 17.0 以保住 16px，单测立刻证伪（16 < 17 仍落 regular），回到 21.0。

- **CJK 族取 `Microsoft YaHei UI`（v1.23 修正）**：`msyh.ttc` / `msyhbd.ttc` 各含两面——face 0 = `Microsoft YaHei`、face 1 = `Microsoft YaHei UI`，而 epaint 的 `FontData` 默认 `index = 0`。现已由 `cjk_face_index` 改取 face 1（集合只有一面时回落 0），与 Fluent 2 zh-CN 首选族一致；`cjk_text_lays_out_through_the_ui_face` 做端到端排版断言。
- **无 optical size**：Segoe UI Variable 的 Text / Display 两档光学尺寸取不到（epaint 0.36 不暴露 `opsz` 轴），20px 以上标题用的是默认实例；Fluent Windows ramp 对 20px+ 标注「semibold display」。
- **Subtitle 1 行高口径**：实现取 28（Fluent token `lineHeightBase500`）；Fluent 2 设计站 web 表格写 20/26。以 token 为准，差异 2px 已登记。

### 2.3 几何常量（旧 → 新）

| 常量 / 位置 | 旧 | 新 | 依据 |
|---|---:|---:|---|
| `CONTROL_H` | 28 | **32** | G-01/G-02 |
| `CONTROL_FONT_PT` | 12 | **14** | T-05 |
| `POPUP_ITEM_H` | 24 | **32** | S-04 |
| `NAV_ITEM_H` | 36 | **40** | G-07 |
| 导航图标 / 图标-文字距 | 16 / 12 | **20 / 16** | S-08 |
| 导航选中指示条 | 3×16 r2 | **4×20 r2** | S-08 |
| `GEAR_SIZE` / `GEAR_FONT` | 24 / 16 | **32 / 20** | G-11/I-01 |
| 返回键热区 / 图标 | 28 / 16 | **32 / 20** | G-11/I-01 |
| `ROW_RADIUS` | 6 | **4** | G-04 |
| `KEYCAP_RADIUS` / `KEYCAP_PAD_X` | 5 / 8 | **4 / 5** | G-12/S-13 |
| `CTX_MENU_MIN_W` / `MAX_W` | 200 / — | **138 / 300** | G-05 |
| `CTX_ITEM_PAD_X` / `CTX_ITEM_GAP` / `CTX_ICON` | 10 / 10 / 16 | **6 / 4 / 20** | G-05/I-01 |
| Dialog padding | 20/20/16 | **24** | G-06 |
| Dialog 内容宽 | 380 | 380–552（外宽 ≤600） | G-06 |
| Toast 宽 / 圆角 / padding | 250–420 / 8 / 12×8 | **292 / 4 / 12** | G-10 |
| 滑杆行高 / 轨 / 拇指 | 20 / 4 / 16 | **32 / 4 / 20** | G-03/S-14 |
| Spinner | 22 / 2.5 / 0.9s | **24 / 2 / 1.5s** | S-11 |
| 空态图标 / 顶部间距 | 32 / 34 | **48 / 32** | G-08/G-09 |
| 设置内容边距 / 卡间距 | 12 / 8 | **24 / 12** | S-10 |
| 卡片圆角 / 描边 | 8 / stroke2 | **4 / stroke1** | S-09 |

新增可断言常量：`TOAST_W = 292.0`、`DIALOG_MAX_W = 600.0`、`CTX_MENU_MAX_W = 300.0`、`FOCUS_RING_W = 2.0`；供 §7.1 单测直接引用，避免绘制层裸值。

### 2.4 组件配方（实施时的唯一口径）

| 组件 | 配方 |
|---|---|
| 标准按钮 | 高 32 / 字 14/20 600 / 圆角 4 / 左右 padding 12 / **最小宽 96**；hover `accent_hover`（主）/ `control_hover`（次）；pressed = 填充 `gamma_multiply(0.8)` |
| 小按钮 | 高 24 / 字 12/16 400 / padding 8 / 最小宽 32 |
| Pill（分段控件） | 高 32 / 字 12 / radius 6 / 选中 `accent_soft` + 2px `accent_stroke`；保留 dd-run 自定义档（审计 §5.14 允许，不并入 Button medium） |
| 输入 / 下拉 | 高 32 / 字 14/20 / 圆角 4 / 底 `panel` / 描边 `border_strong`；hover 底 `row_hover`；聚焦底边 2px `accent_stroke`（随底部圆角） |
| 下拉选项 | 行高 32 / 字 14/20 / 圆角 4 / padding 8；选中 = `row_hover` 底 + 右侧 `E73E` 勾选图标；popup 底 `panel` + shadow16 |
| Switch | 40×20 / 拇指 18（r9，边距 1）；开 `accent_compound` + hover `accent_hover`；关 `input_fill` + 1px `stroke_accessible`，拇指 `stroke_accessible` |
| Checkbox | 16×16 / r2 / 1px `stroke_accessible`；选中 `accent_compound` + 12px 白勾；标签 14/20；最小命中 24 |
| Radio card | 圆点外径 16（r8）/ 内点 10（r5）；选中 2px `accent_stroke` + `accent_soft` 底；名称 14/20、副标题 12/16 |
| Slider | 行高 32 / 轨 4（端圆 = 2）/ 拇指 20 无描边；拇指与已选轨 `accent_compound`；未选轨 `stroke_accessible`；白字百分比 12/16 |
| Card | 底 `card` / 1px `border_strong` / r4 / padding 12；卡头图标 20 + 标题 14/20 600 + 描述 12/16 |
| Menu | min 138 / max 300 / padding 4 / 项高 32 / 项 padding 6 / gap 4 / 图标 20；标签 `text2`、图标 hover `accent_stroke`、快捷键 `text3`；shadow16 |
| Dialog | 底 `panel` / 1px `border` / r8 / shadow64 / padding 24 / 外宽 ≤600；标题 20/28 600、正文 14/20 `text`；按钮最小宽 96 |
| Toast | 宽 292 / 底 `panel` / 无描边 / r4 / shadow8 / padding 12 / 图标 20 / 文 14/20 600；bottom-end 距边 24；右上关闭按钮 |
| 焦点环 | 外 2px `focus1` + 内 1px `focus2`，沿控件圆角内缩绘制 |

---

## 3. 批次 A（P1，11 项）

### A-1 token 与对比度（C-02 / C-04 / C-05 / C-09 / C-11 的公共前置）

| 步骤 | 文件 | 动作 |
|---|---|---|
| A1.1 | `theme/palette.rs` | 新增 §2.1 的 10 个字段与两种主题取值；`theme.rs` 的 `pub use` 桥不变 |
| A1.2 | `theme.rs` | 在 parity 单测中补新 token；新增 `wcag_contrast` 纯函数单测（见 §7.1）；同步更新 `hyperlink_color`（C-09）与 `weak_text_color`（C-06，B 批）的既有断言 |
| A1.3 | `theme/visuals.rs` | `hyperlink_color` 改 `accent_stroke`；`weak_text_color` 的改动归 C-06（B 批），此处保持 `text2` |

**验收**

- `stroke_accessible` 对 `input_fill` ≥ 3.0:1；对 `card` ≥ 3.0:1。
- `danger_text` 对 `card` ≥ 4.5:1；`accent_stroke` 对 `card` ≥ 4.5:1（实测 4.50，测试容差 ±0.02）。
- 白色文字对 `danger_bg` ≥ 4.5:1。

### A-2 真实 600 字重（T-01）

| 步骤 | 文件 | 动作 |
|---|---|---|
| A2.1 | `platform/fonts.rs` | 新增候选 `C:\Windows\Fonts\seguisb.ttf`（key `segoe-sb`）与 `C:\Windows\Fonts\msyhbd.ttc`（key `cjk-bold`）；`load_font_file` 复用 mmap；TTC 面序若不是 Bold，用 `FontData::index` 指定，并用字形单测确认 |
| A2.2 | `platform/fonts.rs` | `FontFamily::Name("semibold")` 绑定顺序：`[segoe-sb, cjk-bold, segoe, cjk, sym, icons]`；缺文件时 `retain` 掉并回退 regular 链 |
| A2.3 | `theme/tokens.rs` | 新增 `static SEMIBOLD_READY: AtomicBool`：`semibold()` 在 false 时返回 `proportional`（首帧/加载失败安全），true 时返回 `FontId::new(size, FontFamily::Name(SEMIBOLD_FAMILY))`；`semibold_title()` 加行高与 CJK 条件字距 |
| A2.4 | `platform/fonts.rs`、`snapshot_tests.rs`、`test_support.rs` | 后台 `ctx.set_fonts(fonts)` 成功后置 `SEMIBOLD_READY=true`（失败保持 false）；`snapshot` harness 注册 `semibold` 别名到默认 Proportional 并置 true（覆盖命名族布局）；普通 `test_support::ctx` 只注册别名、不置 true，避免跨测试全局状态污染 |
| A2.5 | `platform/fonts.rs` | 新增 Windows-only 单测：`families[semibold][0]` ∈ {`segoe-sb`,`cjk-bold`} |

**风险控制**：O5-a 后 `FontDefinitions::default()` 可能为空，`setup_cjk_fonts` 同步段注册的 `semibold` 别名也可能是空集——因此 `SEMIBOLD_READY=false` 时 `semibold()` 必须回落 `proportional`，首帧不得引用命名族；后台 `set_fonts` 成功后再置 true。`msyhbd.ttc` 约 16.9MB，走 mmap，私有提交不变。非 Windows 无 `seguisb`/`msyhbd` 时保持 regular 并登记为平台差异，不新增内嵌字体。

**验收**

- Windows 上 `semibold` 族首成员为 `segoe-sb`；无 `seguisb.ttf` 的机器回退 regular 且不 panic。
- 目视：设置页标题、卡头、分组标题、列表行名、主按钮明显重于正文；正文/描述仍 400。
- 字体热替换耗时记录到日志，≤ 5000ms。

### A-3 焦点原语（A-01 的前置）

新增 `crates/dd-gui/src/ui/focus.rs` 并在 `ui/mod.rs` 注册 `mod focus;`（仅 UI 原语，不改业务逻辑）：

```rust
pub(crate) fn paint_focus_ring(painter: &egui::Painter, rect: egui::Rect, radius: egui::CornerRadius, p: &theme::Palette);
pub(crate) fn keyboard_activated(ui: &mut egui::Ui, resp: &egui::Response) -> bool;
pub(crate) fn hover_ok(ui: &egui::Ui, rect: egui::Rect) -> bool; // is_enabled + rect_contains_pointer
```

- `paint_focus_ring`：`rect.shrink(1.0)` 画 2px `focus1`，`rect.shrink(3.0)` 画 1px `focus2`，`StrokeKind::Inside`。
- `keyboard_activated`：`resp.has_focus()` 且 `Space`/`Enter` 按下时 `consume_key` 并返回 true。
- `hover_ok`：模态开启时 `ui.is_enabled()` 为 false，统一阻断几何 hover。
- egui 0.36 的 `Sense::click()` 已含 `FOCUSABLE`，自定义控件无需额外注册焦点；本轮缺的是**可见焦点环**与 **Space/Enter 激活**，不新增焦点系统。

### A-4 焦点环与键盘激活（A-01 / A-04）

| 控件 | 文件 | 改动 |
|---|---|---|
| 设置导航 | `settings_view.rs` | 每项用 `interact(rect, id.with(cat), Sense::click())`；绘制焦点环；`keyboard_activated` 切换栏目 |
| 标准/小按钮 | `settings_view/widgets.rs` | `fluent_button_sized` 绘制焦点环 + 键盘激活 |
| Switch / Checkbox / Radio card / Pill | `settings_view/widgets.rs`、`general.rs` | 同上；hover 改用 `hover_ok` |
| 滑杆 | `settings_view/widgets.rs` | 焦点环 + 键盘激活（数值键见 A-5） |
| 下拉触发器 | `settings_view/widgets.rs` | 焦点环 + `keyboard_activated` 时调用公开的 `Popup::toggle_id(ctx, popup_id)` 展开（`Memory::toggle_popup` 虽为 `pub(crate)`，`Popup::toggle_id` 可用）；选项选择仍以指针为主（登记） |
| Dialog 按钮 | `ui/confirm.rs` | 确认框：焦点环 + 键盘激活；热键框：仅焦点环 + 鼠标（捕获期按键用于候选，见下方例外）。`draw_dialog_button` 增加稳定 `id: &str`（`confirm/cancel/save/reset`），`label` 只用于绘制——否则语言切换/「应用中」文案会改 id，焦点丢失；`Enter` 仍由 `handle_keys` 的确认框分支处理，避免双触发 |
| 图标按钮 | `ui/widgets.rs` | 焦点环；hover 改 `hover_ok` |
| 列表行 | `ui/row.rs`、`app/keys/page_keys.rs`、`ui/panel.rs` | 新增 `window.keyboard_nav_visible`：键盘移动选中时置真、指针点选/输入时清零；经 `RowFills` 增加 `focus_ring: bool`（或新增参数）传入 `draw_item_row`，行为选中且为真时**绘制**焦点环，**不 request_focus**（否则会抢走搜索框焦点，导致无法继续输入） |

**禁用态守卫**：所有 `keyboard_activated` 必须与控件自身的 `enabled` / `dim` / `save_enabled` 状态与运算；禁用态不响应 Space/Enter、不绘制焦点环。滑杆、下拉、pills、保存按钮逐个核对。

**Tab 冲突处理（X-3）**：在 `app/keys/page_keys.rs` 的按键消费块之前计算：

```rust
let settings_focus = self.view.stack.current().is_settings
    && self.overlay.confirm.is_none()
    && !self.hotkeys.hotkey_capturing
    && self.overlay.ctx_menu.is_none();
```

`settings_focus == true` 时**不消费** `Tab / Shift+Tab / ↑↓ / Home / End / PgUp / PgDn / Enter`，留给 egui 焦点系统与控件；`Esc / Ctrl+, / Ctrl+F` 语义不变。Root 与嵌套页路径完全不动。

实现顺序必须精确：先消费 `Esc / Ctrl+, / Ctrl+F / Shift+F10`（现状），再按 `settings_focus` 条件跳过导航键消费；在确认框、右键菜单、热键捕获分支及 Esc 处理之后，`settings_focus` 为真则直接 `return`，不再落入列表 `move_*` / `confirm_selected`。`Ctrl+Enter`、`Ctrl+1..9` 在设置页同样不消费。

**根页焦点保护**：根页搜索框是持续输入焦点，`↑↓/Tab` 只移动选中、不移动 egui 焦点。行焦点环由 `window.keyboard_nav_visible` 驱动绘制，**不得**对行调用 `request_focus()`；否则按一次 `↓` 后搜索框失焦，后续键入不再过滤。新增回归单测断言：键盘移动后 `memory::focused()` 仍为搜索框 id，且 `keyboard_nav_visible == true`。

**验收**

- 设置页：打开后焦点在首个导航项；`Tab` 依次经过导航 → 卡片控件 → 按钮；`Shift+Tab` 反向；每一步可见 2px+1px 焦点环。
- `Space` / `Enter` 可切换开关、复选框、单选卡、pill、按钮。
- Root 页 `Tab` 仍移动列表选中（既有单测 + 手工）；`↓` 后搜索框仍持有焦点，继续键入仍能过滤。
- 鼠标点击任一控件后同样出现焦点环，且不影响再次点击。
- **热键捕获框的平台例外**：Windows 主路径的全局键盘钩子独占按键（仅 Esc 取消），`Tab/Enter/Space` 会被当作候选热键；回落路径的按键同样用于候选。因此该框按钮在主/回落路径都以 **Esc + 鼠标**为准，不对按钮做 `keyboard_activated`（否则录 Space 会同时触发保存）。确认框不受此限制，Tab/Enter/Space 完整可用。

### A-5 导航与滑杆键盘（A-02 / A-03）

| 步骤 | 文件 | 动作 |
|---|---|---|
| A5.1 | `settings_view.rs` | 进入设置页时 `request_focus` 首个导航项；导航项 `set_focus_lock_filter(vertical_arrows: true)`；`↑/↓` 在导航内循环移动焦点并切换 `settings_category`；`Home/End` 到首/末栏 |
| A5.2 | `settings_view/widgets.rs` | 滑杆 `set_focus_lock_filter(horizontal_arrows: true)`；`←/→` ±1、`PageUp/PageDown` ±10、`Home/End` 0/100；键盘无「松手」事件，**每次按键值变化同时置 `changed=true` 与 `released=true`**（立即落盘）；指针拖拽仍保持「拖动 changed、松手 released」语义 |
| A5.3 | 单测 | 纯函数 `slider_key_step(value, key) -> Option<u8>` 覆盖钳制与步长；`nav_next_index(cur, delta, n)` 覆盖循环 |

**验收**

- 焦点在导航项时按住 `↓` 可遍历四栏并即时切页；`↑` 反向；不进入右侧内容区。
- 焦点在滑杆时 `←/→` 每次 1%、`PageUp/Down` 每次 10%、`Home/End` 到 0/100；拖拽与键盘共用同一条落盘路径。
- 不透明度/着色强度在键盘每次步进后立即落盘，重启应用仍保留；指针拖拽仍只在松手时落盘。

### A-6 模态焦点（A-05）

| 步骤 | 文件 | 动作 |
|---|---|---|
| A6.1 | `ui/confirm.rs`、`hotkey_dialog.rs` | 遮罩层改用 `Sense::CLICK`（非 focusable）；在遮罩 `Area` 内调用 `Memory::set_modal_layer(ui.layer_id())` |
| A6.2 | 同上 | 初始焦点：对话框内无焦点时 `request_focus(confirm/save id)`；Tab 仅在对话框层循环 |
| A6.3 | 同上 + `toast_state.rs` + `app/mod.rs` | `ConfirmDialog` 增加 `focus_return: Option<egui::Id>`，在创建点（缺 ctx 时在 draw 首帧）记录；热键框在 `Hotkeys` 状态中同样记录；关闭后 `request_focus` 归还（目标已消失则回落到搜索框） |
| A6.4 | `ui/settings_view.rs`、`ui/panel.rs`、`ui/toast.rs` | 模态/捕获期间 `content_ui.set_enabled(false)`；列表 `hover_visual=false`；所有自绘 hover 走 `hover_ok`；Toast 关闭按钮在模态期间禁用（Toast 与遮罩同属 Foreground 层，否则会进入模态 Tab 圈） |

**验收**

- 确认框打开时 `Tab` 只在框内按钮间循环，背景控件不可聚焦、不显示 hover；Toast 关闭按钮不可聚焦。
- 热键框以 `Esc` 取消为准；捕获期 Tab/Enter/Space 优先作为候选热键，焦点圈闭为尽力而为（主/回落路径同口径），不承诺按钮键盘激活。
- `Esc` 关闭后焦点回到打开前的控件（或搜索框）。
- 点击遮罩仍可取消；点击框内不误关。

### A-7 对比度与骨架（C-02 / C-04 / C-05 / C-09 / C-11）

| ID | 文件 | 动作 |
|---|---|---|
| C-02 | `ui/states.rs` | `shimmer_color` 改为 `stencil1 ↔ stencil2`；单测断言 t=0/半周期取两端色 |
| C-04 | `settings_view/widgets.rs` | 开关关态描边 `border_strong → stroke_accessible`；拇指 `text2 → stroke_accessible` |
| C-05 | `ui/confirm.rs`、`ui/settings_view/search.rs`、`settings_view/widgets.rs` | 危险主按钮 `danger → danger_bg` + 白字；`draw_dialog_button` 对主/危险按钮补 hover/pressed；搜索历史「清空」新增 `fluent_button_danger`（`fluent_button_sized` 扩展文字/描边参数：`danger_text` + `danger_bg`，不填充） |
| C-09 | `extensions.rs`、`hotkey_dialog.rs`、`visuals.rs` | 品牌底 token 不再作文字色：`p.accent → p.accent_stroke`（待批准提示、热键接管说明、超链接） |
| C-11 | `extensions.rs`、`search.rs`、`general.rs`、`appearance.rs`、`hotkey_dialog.rs`、`row.rs` | 错误/失败/失效/占用/保留提示：`danger → danger_text`，字号 11/13 → 12，`line_height 16` |

**验收**

- 骨架在暗色下比画布亮（`stencil2 #333 > panel #292929`），亮色下比画布灰（`#FAFAFA` 对 `#FFFFFF` 有可见差）。
- 开关关态轮廓在卡片上 ≥3:1；危险按钮白字 ≥4.5:1；待批准/超链接蓝字在卡片上 ≥4.5:1。
- 错误文本不小于 12/16，暗色卡面 ≥4.5:1。

### A 批出口

- `cargo test -p dd-gui --lib` 全绿；新增对比度/字体/键盘单测通过。
- 键盘-only 走查（§7.3）通过。
- 金图 `settings_appearance` / `ctx_menu` / `results_selected` 更新并复核。
- 根页键盘回归测试通过。

---

## 4. 批次 B（P2，36 项）

### B-1 排印 ramp（T-02~T-08、T-10、T-12、T-13）

| ID | 文件 | 动作 |
|---|---|---|
| T-02 | `settings_view.rs` | 页标题 18/400 → 20/28 600；`LayoutJob` 的 `TextFormat.line_height = Some(28.0)`，字距仅对 CJK 生效（与 T-10 同口径） |
| T-03 | 四个设置子模块 | 卡头统一 `body1Strong` 14/20 600；描述 12/16 |
| T-04 | `ui/panel.rs` | 分组标题 `caption1Strong` 12/16 600，保留 text3 |
| T-05 | `settings_view.rs` | `CONTROL_FONT_PT = 14.0`；按钮/输入/下拉统一 14/20；pill 作为分段控件保留 12（登记） |
| T-06 | `confirm.rs`、`hotkey_dialog.rs` | 标题 20/28 600，统一走 `semibold_title`（含 CJK 字距） |
| T-07 | `toast.rs` | 文本 14/20 600 |
| T-08 | `tokens.rs` + 各页面 | 所有 `.wrap()` 文本与多行描述使用 `line_height`；单行 painter 文本不动；11/13px 文本（热键提示等）归一到 12/16，10px 仅保留 caption2（徽标/来源） |
| T-09 | `platform/fonts.rs` | 优先加载 `SegUIVar.ttf`（key `segui-var`）作为 Latin regular 首字，`segoeui.ttf` 紧随兜底；epaint 0.36 不暴露 variable 字重轴，Semibold 仍用静态 `seguisb.ttf`。验收须实测 `A/a/0/U+A78B` 均有字形，否则剔除 `segui-var` 回退现状 |
| T-10 | `tokens.rs` | `semibold_title` 仅对含 CJK 的文本加 0.05em 字距 |
| T-11 | `settings_view.rs`、`widgets.rs`、`extensions.rs` | 版本徽标/keycap 去 monospace；徽标 10/14 600；扩展 `v · id` 行改 12/16 proportional。Bahnschrift 仅用于数字族，本 UI 无纯数字排版，不引入（登记） |
| T-12 | `appearance.rs` | 「材质/着色/不透明度/图片透明度/列表密度」等字段标签改 `body1_strong` 14/20 600 |
| T-13 | `confirm.rs`、`hotkey_dialog.rs` | 正文 `text2 → text`（fg1） |

**验收**

- `type_ramp` 单测断言 10/14、12/16、14/20、16/22、20/28 的 helper 输出。
- 设置页目视：标题 > 卡头 > 字段标签 > 正文 > 描述，四级可辨；CJK 标题有轻微字距，拉丁标题无额外字距。
- 全仓 `monospace` 只剩扩展 id/代码类文本；版本徽标与键帽为 proportional。

### B-2 控件尺寸与几何（G-01/G-02/G-03/G-11、T-05）

| 步骤 | 文件 | 动作 |
|---|---|---|
| B2.1 | `settings_view.rs` | `CONTROL_H=32`、`CONTROL_FONT_PT=14`、`POPUP_ITEM_H=32`；更新 D42 常量单测 |
| B2.2 | `settings_view/widgets.rs` | 按钮高 32、字 14/20 600、最小宽 96；新增 `fluent_button_width(ui, text, h)` 并替换所有手写 `text_width + 24` 预算（general 热键卡、search 添加引擎、appearance 应用/清除、confirm/hotkey 对话框） |
| B2.3 | `settings_view/widgets.rs` | 滑杆 medium：行 32 / 轨 4 / 拇指 20；拇指与已选轨 `accent_compound`；未选轨 `stroke_accessible`；轨端半径 = 高度/2 |
| B2.4 | `theme/tokens.rs`、`widgets.rs` | `GEAR_SIZE=32`、`GEAR_FONT=20`；返回键 32/20 |

**验收**

- 常量单测：32 / 14 / 32，按钮最小宽 ≥96；设置页任何一行按钮/输入/下拉同高 32。
- 齿轮 32 在 36px 高页脚内垂直居中（上下各余 2px），页脚总高不变。
- 340px 窄宽与 780px 默认宽下无控件溢出、无文字压叠（手工腿）。
- 滑杆视觉为 medium 档：20px 拇指、4px 轨、32px 行高、品牌色拇指。

### B-3 小控件核心（S-01/S-03/S-04/S-05/S-08/S-09/S-14/S-16/S-18）

| ID | 文件 | 动作 |
|---|---|---|
| S-01 | `settings_view/widgets.rs`、`general.rs` | 新增自绘 `draw_checkbox`（16×16、r2、品牌选中、白勾、焦点环、Space 激活）；替换「打开面板时显示」的 egui 默认 checkbox |
| S-03 | `widgets.rs` | Switch 拇指 18、开启 `accent_compound`、关态描边/拇指 `stroke_accessible`、hover `accent_hover` |
| S-04 | `widgets.rs` | 选项行 32/14/r4/padding 8；右侧预留 24px 勾选区（避免长标签压勾）；选中 `row_hover` + `E73E`；popup 底 `panel` + shadow16 |
| S-05 | `ui/widgets.rs`（不改全局 style） | 新增 `show_fluent_tooltip(ui, resp, text)`：`Popup::from_response(resp).kind(Tooltip).frame(...)` 自定义 r4 + 透明描边 + shadow8 + padding 11/11/6/4，内部 `set_max_width(240)`、文本 12/16；不修改 `menu_margin/window_corner_radius/popup_shadow`，避免波及其他 popup（如 S-19 颜色选择器）。v1.27 补箭头：`tooltip_arrow(popup, anchor)` 纯函数算出三角三顶点与贴边方向（上下左右、按锚点中心对齐、在圆角内夹紧），`paint_tooltip_arrow` 画在 `Order::Tooltip` 层 |
| S-08 | `settings_view.rs` | 导航图标 20（中心 left+22）、文字 left+48、gap 16、选中 600、指示条 4×20；不加 Nav surface（登记） |
| S-09 | `widgets.rs` | 卡片 r4 + `border_strong` |
| S-14 | `widgets.rs` | 滑杆颜色角色按 §2.4 |
| S-16 | `confirm.rs`（confirm 与 hotkey 两处调用点同步） | `draw_dialog_button` 增加 `hover_fill` / `pressed_fill` 入参：primary = `accent_hover` / `accent.gamma_multiply(0.8)`；danger = `danger_bg_hover` / `danger_bg_pressed`；secondary 保持 |
| S-18 | `general.rs`、`widgets.rs` | 片段表单改自绘 32px textbox；新增多行 `draw_fluent_textbox_multiline`（3×20 行高 + 12×2 padding ≈ 84px） |

**验收**

- Checkbox 外观为 16px 方框 + 品牌填充 + 白勾，与 Fluent medium 一致；键盘 Space 可切换。
- Switch 暗色开启色为 `#2899F5`；拇指直径 18；关态轮廓可辨。
- 下拉展开后选项高 32、字 14、圆角 4、选中带勾；popup 使用 shadow16。
- Tooltip 最大宽 240、圆角 4、12/16；长路径不再横向拉宽（无箭头，登记）。
- 导航图标 20、文字距 16、选中 600、指示条 4×20。
- 卡片 r4 + stroke1。
- 片段表单与同页 textbox 外观一致。
- 主/危险按钮 hover/pressed 有可见变化。

### B-4 阴影、焦点动画、减少动画（F-01/F-02/F-07、A-07）

| ID | 文件 | 动作 |
|---|---|---|
| F-01 | `theme/palette.rs` | `menu_shadow` = offset (0,8) / blur 16 / 暗 28%·亮 14% |
| F-02 | `theme/palette.rs` | `toast_shadow` = offset (0,4) / blur 8 / 暗 28%·亮 14% |
| F-07 | `ui/panel.rs` | 搜索框聚焦底边动画 0.12s → 0.05s |
| A-07 | `platform.rs`、`ui/panel.rs`、`ui/states.rs` | 新增 `system_animations_enabled()`（`SPI_GETCLIENTAREAANIMATION`）；`ui_animations && system` 作为最终动画开关；关闭时骨架静态、聚焦底边与 F-08 过渡直出 |

**验收**

- 菜单阴影明显强于 Toast；`theme.rs` 阴影单测更新为 shadow16/shadow8。
- 搜索框聚焦反馈 50ms 内完成。
- 系统「动画效果」关闭后，应用内动画立即停止（重启仍生效）。

### B-5 其余 P2 与配套

| ID | 文件 | 动作 |
|---|---|---|
| C-03 | `ui/toast.rs` | 表面 `card → panel`，去掉 1px 可见描边，靠 shadow8 抬升 |
| C-06 | `theme/visuals.rs`、`ui/panel.rs`、`widgets.rs` | 占位符统一 `text4`；搜索框 hint、设置 textbox hint 同源 |
| C-07 | `ui/context_menu.rs` | 标签 `text → text2`；hover/键盘焦点图标 `accent_stroke`；hover 判定改几何 `rect_contains_pointer`（该应用 `Response::hovered()` 链路已知失效，菜单行仍在使用） |
| C-08 | 由 S-09 承接 | 卡片描边改 stroke1；对话框保持 stroke2 + shadow64 |
| C-10 | `ui/panel.rs` | `draw_searchbar` 增加 `glass: bool`；无材质时用不透明 `input_fill`，材质生效才半透 |
| I-01 | 菜单/导航/卡头/齿轮/返回 | 16 → 20 |
| I-03 | `widgets.rs` | 下拉箭头 10 → 20 |

**验收**

- Toast 与面板同底色、仅靠阴影分层；占位符不再比正文抢眼。
- 菜单标签为 fg2、焦点图标为品牌色；菜单图标 20、箭头 20。
- 无材质回退态搜索框颜色等于 `input_fill` 实色。

### B 批出口

- 常量/ramp/阴影单测全绿。
- 650×440 与 780×700 两档截图复核；125%/150%/200% DPI 手工腿通过。
- 金图全量更新。
- 文档回写：D42 状态、审计 §8。

---

## 5. 批次 C（P3，38 项）

### C-1 几何收尾

| ID | 动作 |
|---|---|
| G-04 | `ROW_RADIUS=4`；更新 `theme.rs` 断言 |
| G-05 | 菜单 min 138 / max 300 / padding 6 / gap 4 / 图标 20；超 300 时按可用宽截断标签；更新 `theme.rs` 的 `CTX_MENU_MIN_W == 138` 断言 |
| G-06 | Dialog padding 24；外宽 ≤600（内容 380–552） |
| G-07 | 导航项 40（B 批已含图标/间距） |
| G-08 | 空态顶部 32、加载顶部 24、Toast 边距 24；全部落 4px ramp |
| G-09 | 空态图标 48 |
| G-10 | Toast 宽 292 / r4 / padding 12 / bottom-end |
| G-12 | 键帽 r4 / padding 5；更新 `theme.rs` 的 `KEYCAP_RADIUS == 4` 断言 |
| G-13 | 搜索聚焦线改为输入框底边 2px，随底部 r4；宽度不再做 0→1 的独立胶囊条，仅保留 50ms 透明度过渡（F-07） |

### C-2 图标与细节

| ID | 动作 |
|---|---|
| I-02 | **不做**：Segoe Fluent Icons 无稳定的 filled 映射；登记为后续图标资源专项 |
| I-04 | **登记**：Win10 无 Segoe Fluent Icons 时回落 MDL2，属平台字形差异 |
| I-05 | 无图标占位改为 20px 圆角方框描边（`text4`），不再用 `E7C3` 文档 glyph |
| I-06 | **不做**：维持 O5-a 体积取舍；触发条件见 X-8 |
| I-07 | **不做**：冷启动字体闪烁需同步加载或内嵌字体，与启动性能/体积冲突；登记 |
| S-02 | Radio 圆点外径 16、内点 10 |
| S-06 | 搜索图标 20；busy Spinner 16 |
| S-07 | **仅改文档/注释**：tags 为内部匹配字段，不渲染 |
| S-10 | 内容边距 24、卡片间距 12 |
| S-11 | Spinner 24/2px/1.5s，弧长 30–255° 呼吸；加载文案 14 |
| S-12 | 徽标 16 高、r8、10/14 600、透明描边：`settings_view/widgets.rs::draw_ext_chip` + `settings_view.rs` 的宽度测量同步换 semibold |
| S-13 | 键帽 r4、padding 5、bg1 + stroke1、12/16：`ui/widgets.rs::paint_keycap` 与 `settings_view/widgets.rs::draw_keycap` 两处同步 |
| S-15 | 输入/下拉/按钮默认底 `panel`、hover `row_hover`；`draw_fluent_textbox` 与 `search.rs` 内联 URL 输入框都要补 hover，两处配方必须一致 |
| S-17 | **部分**：`draw_toast` 改 `&mut self` 以处理关闭；关闭按钮用 `Sense::CLICK`（非 focusable，避免插入设置页 Tab 顺序；模态期间禁用）；**排队**（`OverlayState::toast_queue`，后来的不覆盖前一条，出场副本播完再顶下一条）与**悬停暂停**（`ToastState::paused_at` + `set_hovered`，离开时把暂停时长顺延给 deadline，恢复剩余时间而非重新计时）已落地；**动作区不做**——`CommandResult::ShowToast` 只有 `message` / `duration_ms`，加按钮须改协议，与 §0.4「零协议改动」冲突 |
| S-19 | **不做**：egui 默认 ColorPicker 无法只换触发器；完整 Fluent ColorPicker 需独立弹层/键盘模型，单列后续 |
| S-20 | 滚动条静默 0 / 悬停 3 / 拖拽 6 的 overlay 语义 |

### C-3 动效与交互语义

| ID | 动作 |
|---|---|
| F-03 | **不做**：egui `Shadow` 单层，ambient+key 双层需自定义两遍绘制；登记 |
| F-04 | **部分**：菜单/对话框/Toast 入场 200ms 淡入 + 8px 滑入；**Toast / 菜单 / 确认框出场已落地（2026-12-06）**——统一走「关闭瞬间内容快照」（`toast_exit` / `ctx_menu_exit` / `confirm_exit`），按 200ms 反向淡出 + 继续下滑 8px 再丢弃；快照不接交互、不重复无障碍播报，菜单淡出期**不铺点击捕获层**，确认框淡出期**不铺遮罩、不设模态层、不请求/归还焦点**（关闭那一帧已 `restore_focus`），`overlay.*` 的移除语义保持原样。**用户裁决（2026-12-06）：确认动作在淡出开始时立即执行**，淡出只是画，快照因此不含 `pending`。**热键捕获框出场仍不做**（捕获期按键语义优先，淡出窗口内再铺一层会干扰候选录入的判定）。实现注：egui `animate_bool_with_time` 首次调用直接返回目标值——须在浮层**缺席帧**先以 `false` 播种，present 帧再 `true` 才能从 0 动画；系统/应用动画关闭时直出 |
| F-05 | 新增时长常量 `ULTRA_FAST=0.05` / `FASTER=0.10` / `NORMAL=0.20`；交互过渡统一到三档；Spinner 1.5s、骨架 1.4s 为独立节奏常量并登记 |
| F-06 | **登记**：卡片保持 outline 风格（非 elevated），不做默认阴影 |
| F-08 | 按钮/开关/导航/radio/pill 的 hover/选中用 `animate_bool_with_time(0.10/0.20)` 插值颜色与位置 |
| A-10 | 设置页所有可点控件设 `PointingHand`（同步删除 `widgets.rs`「命令语义保持箭头」旧注释）；列表行/右键菜单保持默认箭头（登记取舍） |
| A-12 | **部分**：设置页非交互标签（备份路径/引擎模板/扩展来源）用 `interact(..., Sense::focusable_noninteractive())` 包一层，Tooltip 触发加 `resp.has_focus()`；**列表行不做键盘 tooltip**（行不取 egui 焦点，以免破坏搜索框输入；行焦点由 `keyboard_nav_visible` 焦点环承担） |
| A-13 | 齿轮/返回按钮补 tooltip 与可见名称（新增 i18n key `ui.tooltip.settings` / `ui.tooltip.back`） |
| A-14 | `ui/settings_view.rs`：在 `ScrollArea` **之外**（顶行下方）新增只读 Banner（`Settings::read_only`，i18n key `set.readonly.banner`），四个栏目常显且滚动时不消失；保存失败 toast 保留 |

### C-4 深水区（单列，不在本轮）

| ID | 处理 |
|---|---|
| A-06 | **已完成（2026-12-06）**：检测 + 系统色映射 + 1Hz 运行期热刷新 + WCAG 单测（2026-12-05）；HC 金图两张（线程本地覆盖，避开并行测试的进程级全局）+ 真机开关走查（黑底白字/青高亮可读，关 HC 后同进程回到常规主题） |
| A-08 | **已实施（2026-12-06）**：启用 `eframe` accesskit feature（依赖 +3 crate），13 类自绘控件补 `WidgetInfo`；开关/滑杆补行名（15 处调用点）；kittest 语义树断言 3 条 + 真机 UIA 走查通过（见 `docs/fluent2-a08-a09-accesskit-review.md` §7） |
| A-09 | **已实施（2026-12-06）**：Toast 固定 id 节点 → `Role::Alert` + `Live`（Error=Assertive，其余 Polite）+ 显式 label；kittest 断言角色/live 语义通过 |
| A-11 | **单列**：需 WinRT `UISettings.TextScaleFactor` 与全局字号缩放管线 |

### C 批出口（2026-12-05 完成）

- C-1/C-2/C-3 全部落地点见 §6 处置表；`theme.rs` 新增 `fluent_c_geometry_constants` / `mix_interpolates_and_clamps` 断言（ROW_RADIUS 4、KEYCAP 4/5、菜单 138/300/6/4、Toast 292/24）。
- 动效：`theme::anim_bool` / `theme::entrance` / `theme::entrance_offset` + 全局 `ui_animations` 开关（设置在 `app::ui` 每帧写 `设置 ∧ 系统减少动画`）；菜单/对话框/Toast 入场 200ms 淡入 + 8px 滑入，按钮/开关/导航/radio/pill 100/200ms 状态插值。**Toast / 菜单 / 确认框出场（2026-12-06）**：关闭即写内容快照（`toast_exit` / `ctx_menu_exit` / `confirm_exit`），200ms 反向淡出 + 下滑 8px 后丢弃；确认框按用户裁决「动作立即执行」——关闭帧照旧重发 invoke 并归还焦点，快照不含 `pending`；淡出期无遮罩、无模态层、无 UIA 节点；动画关闭时直出。
- 交互语义：A-10 几何 hover 手型（按钮/开关/复选框/radio/pill/下拉/对话框按钮）、A-12 截断标签可聚焦 tooltip、A-13 齿轮/返回可见名称、A-14 只读 Banner（`ScrollArea` 之外、四栏常显）。
- 门禁：`cargo test -p dd-gui --lib` 452 passed / 0 failed / 10 ignored；`clippy -p dd-gui --all-targets -D warnings` 零告警；`cargo fmt --all` 零差异；`node tools/docscan.mjs` 全绿。
- **已销项（2026-12-06）**：`dd-host --test roundtrip_builtins` 的 `Timeout` / `CloseError::ForceKilled` 抖动**定位为测试自竞争**——该文件 5 条用例各自 spawn 4 个内置扩展（`apps` 每次请求都枚举开始菜单 + PATH），`cargo test` 默认并行本文件的用例，峰值约 20 个并发子进程，把 §10 冻结的 3 s 请求窗口与 §6.6 的 1 s 应答 + 1 s 退出窗口一起压穿（本机并行连跑 8 轮有 6 轮失败，`--test-threads=1` 则 5/5 全绿）。修复：文件内 `SPAWN_GATE` 互斥串行化 + 首次 spawn 预热（`Once`），代价约 3.5 s → 4.9 s；`with_retry_on_timeout` 保留，只兜外部负载。实测：单测二进制并行 8/8、整包 `cargo test -p dd-host` 5/5 全绿。与 dd-gui 无依赖关系这点不变。

---

## 6. 逐项处置总表

> 「批次」= A / B / C；「处置」= 实施 / 部分 / 不做 / 不改。验收列只写可测量判据。

### 6.1 颜色（C）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| C-01 | 说明 | — | 不改 | 品牌 ramp 保持 Win11 值；登记，不按错值修 |
| C-02 | P2 | A | 实施 | 骨架用 `stencil1/2`；暗色比画布亮、亮色比画布灰 |
| C-03 | P2 | B | 实施 | Toast 底 `panel`、无可见描边、shadow8 |
| C-04 | P1 | A | 实施 | 关态描边 `stroke_accessible`；对卡片 ≥3:1 |
| C-05 | P1 | A | 实施 | 危险按钮 `danger_bg #C50F1F` + 白字；≥4.5:1 |
| C-06 | P3 | B | 实施 | 占位符 `text4`；搜索/设置 hint 同源 |
| C-07 | P3 | B | 实施 | 菜单标签 fg2、焦点图标 `accent_stroke` |
| C-08 | P3 | B | 实施 | 卡片描边改 stroke1（随 S-09）；对话框保留阴影 |
| C-09 | P1 | A | 实施 | 品牌文字改 `accent_stroke`；待批准/超链接 ≥4.5:1 |
| C-10 | P3 | B | 实施 | 无材质时搜索框不透明 bg3 |
| C-11 | P2 | A | 实施 | 错误文本 12/16 + `danger_text`；≥4.5:1 |

### 6.2 排印（T）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| T-01 | P1 | A | 实施（小字号有偏离） | 真实 600：`seguisb.ttf` + `msyhbd.ttc`；语义角色可见加粗。2026-12-06 可读性回退：CJK 的 700 在 <16px 糊成一团，改按字号分族，中文小字号落 regular（见 §2.2） |
| T-02 | P2 | B | 实施 | 设置页标题 20/28 600 |
| T-03 | P2 | B | 实施 | 卡头统一 14/20 600（body1Strong） |
| T-04 | P2 | B | 实施 | 分组标题 12/16 600，无额外字距（CJK 除外） |
| T-05 | P2 | B | 实施 | 控件文字 14/20 |
| T-06 | P2 | B | 实施 | Dialog 标题 20/28 600 |
| T-07 | P2 | B | 实施 | Toast 14/20 600 |
| T-08 | P2 | B | 实施 | 可换行文本全部带行高；单行不受影响。2026-12-06 复核补漏：单选卡副标题 11 → 12/16，并加 `no_off_ramp_font_sizes_in_ui_sources` 门禁（见 §2.2「现状与已知偏离」） |
| T-09 | P2 | B | 实施 | 优先 `SegUIVar.ttf`，缺失回退 `segoeui.ttf`；A78B 仍可读 |
| T-10 | P3 | B | 实施 | 0.05em 仅 CJK；拉丁标题无 tracking |
| T-11 | P3 | B | 实施 | 版本徽标/keycap 去 monospace；扩展 id 行 12/16；Bahnschrift 无适用场景，不引入（登记） |
| T-12 | P2 | B | 实施 | 字段/子节标签 14/20 600 |
| T-13 | P3 | B | 实施 | Dialog 正文 `text`（fg1） |

### 6.3 几何（G）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| G-01 | P2 | B | 实施 | 按钮 32/14/600/最小宽 96 |
| G-02 | P2 | B | 实施 | 输入/下拉 32/14 |
| G-03 | P2 | B | 实施 | 滑杆 medium 32/4/20 |
| G-04 | P3 | C | 实施 | `ROW_RADIUS=4` |
| G-05 | P3 | C | 实施 | 菜单 138/300/6/4/20 |
| G-06 | P3 | C | 实施 | Dialog padding 24、外宽 ≤600 |
| G-07 | P3 | C | 实施 | 导航项 40 |
| G-08 | P3 | C | 实施 | 34/26/48 → 32/24/24 |
| G-09 | P3 | C | 实施 | 空态图标 48 |
| G-10 | P3 | C | 实施 | Toast 292/r4/12/bottom-end |
| G-11 | P2 | B | 实施 | 齿轮/返回 32×32、图标 20 |
| G-12 | P3 | C | 实施 | 键帽 r4 |
| G-13 | P3 | C | 实施 | 聚焦线为输入框底边 2px、随底部圆角 |

### 6.4 图标（I）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| I-01 | P2 | B | 实施 | 菜单/导航/卡头/齿轮/返回图标 20 |
| I-02 | P3 | C | 不做 | 无稳定 filled 映射；登记 |
| I-03 | P2 | B | 实施 | 下拉箭头 20 |
| I-04 | P3 | C | 不做 | Win10 MDL2 回退属平台差异；登记 |
| I-05 | P3 | C | 实施 | 缺失图标改中性的圆角方框占位 |
| I-06 | P3 | C | 不做 | 维持 O5-a；登记触发条件 |
| I-07 | P3 | C | 不做 | 冷启动字体闪烁；登记 |

### 6.5 状态 / 交互 / 无障碍（A）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| A-01 | P1 | A | 实施 | 2px+1px 焦点环；设置页所有 Tab 停靠点可见；列表行用 `keyboard_nav_visible` 绘环且不抢搜索框焦点；菜单按 Fluent 菜单惯例用填充焦点 |
| A-02 | P1 | A | 实施 | 设置左栏 Tab/↑↓/Home/End；选中与焦点分离 |
| A-03 | P1 | A | 实施 | 滑杆 ←→/Home/End/PgUp/PgDn |
| A-04 | P1 | A | 实施 | 设置控件可 Tab + Space/Enter；确认框按钮完整键盘；热键框按钮仅鼠标 + Esc（平台例外） |
| A-05 | P2 | A | 实施 | 确认框：初始焦点/Tab 圈闭/归还/遮罩阻断 hover；热键框：Esc 取消 + 圈闭尽力（捕获期按键优先） |
| A-06 | P2 | C | 实施 | 高对比度主题：系统 HC 检测 + 系统色映射 + 1Hz 热刷新 + WCAG 单测 + HC 金图 2 张 + 真机开关走查（2026-12-06 收口） |
| A-07 | P2 | B | 实施 | 读取系统动画开关，与 `ui_animations` 与运算 |
| A-08 | P2 | C | 已实施 | AccessKit 角色/名称：`eframe/accesskit` 已启用（+3 crate），13 类自绘控件 + 15 处行名接线；kittest 3 条 + 真机 UIA 通过（评审与结果见 `docs/fluent2-a08-a09-accesskit-review.md`） |
| A-09 | P2 | C | 已实施 | Toast live-region：`Role::Alert` + `Live`（Error=Assertive，其余 Polite），固定 id + 显式 label；kittest 断言通过 |
| A-10 | P3 | C | 实施 | 设置控件统一手型；列表/菜单保持箭头 |
| A-11 | P3 | C | 单列 | 系统文本缩放；不在本轮 |
| A-12 | P3 | C | 部分 | 设置页标签支持焦点 tooltip；列表行不取焦点，不做键盘 tooltip（保搜索输入） |
| A-13 | P3 | C | 实施 | 齿轮/返回 tooltip 与可见名称 |
| A-14 | P3 | C | 实施 | 只读模式页内 Banner |

### 6.6 阴影 / 动效（F）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| F-01 | P2 | B | 实施 | 菜单 shadow16 |
| F-02 | P2 | B | 实施 | Toast shadow8 |
| F-03 | P3 | C | 不做 | egui 单层 Shadow；登记 |
| F-04 | P2 | C | 部分 | 入场 200ms 淡入 + 8px 滑入；Toast / 菜单 / 确认框出场（快照淡出，2026-12-06）已补，热键捕获框出场仍登记 |
| F-05 | P3 | C | 实施 | 时长常量 50/100/200ms |
| F-06 | P3 | C | 不做 | 卡片 outline 风格；登记 |
| F-07 | P3 | B | 实施 | 聚焦底边 50ms |
| F-08 | P3 | C | 实施 | 控件状态 100/200ms 插值 |

### 6.7 小控件（S）

| ID | 级别 | 批次 | 处置 | 关键改动与验收 |
|---|---|---|---|---|
| S-01 | P2 | B | 实施 | Checkbox 16×16、r2、品牌选中、白勾 |
| S-02 | P3 | C | 实施 | Radio 圆点 16/内点 10 |
| S-03 | P2 | B | 实施 | Switch 18 拇指、`accent_compound #2899F5` |
| S-04 | P2 | B | 实施 | 选项 32/14/r4/勾选 |
| S-05 | P2 | B | 实施 | radius4/240/12-16/透明描边 + **四向指示箭头**（2026-12-06 补齐：底宽 12 / 进深 4，贴弹层边、尖角朝锚点，按锚点中心对齐并在圆角内夹紧；几何抽成纯函数 `tooltip_arrow`，两枚单测钉住四向与夹紧） |
| S-06 | P3 | C | 实施 | 搜索图标 20、busy Spinner 16 |
| S-07 | P3 | C | 实施 | 仅文档/注释：确认 tags 为内部匹配字段，维持 D13 不渲染；更新 code/implementation/protocol 描述 |
| S-08 | P2 | B | 实施 | 图标 20 / 间距 16 / 选中 600 / 指示条 4×20；行高 40 见 G-07；不加 Nav surface（登记） |
| S-09 | P2 | B | 实施 | 卡片 r4 + stroke1 |
| S-10 | P3 | C | 实施 | 内容边距 24、卡间距 12 |
| S-11 | P3 | C | 实施 | Spinner 24/2/1.5s/呼吸弧 |
| S-12 | P3 | C | 实施 | 徽标 10/14 600、透明描边 |
| S-13 | P3 | C | 实施 | 键帽 r4/padding5/bg1/stroke1 |
| S-14 | P2 | B | 实施 | 滑杆拇指/已选轨品牌色、胶囊端 |
| S-15 | P3 | C | 实施 | 默认底 bg1、hover bg1Hover；`draw_fluent_textbox` 与 search URL 框两处同步 |
| S-16 | P2 | B | 实施 | 主/危险按钮 hover/pressed |
| S-17 | P3 | C | 部分 | 关闭按钮 + 排队 + 悬停暂停；动作区受协议冻结阻挡 |
| S-18 | P2 | B | 实施 | 片段表单统一 Fluent textbox |
| S-19 | P2 | C | 不做 | 完整 ColorPicker 需独立弹层与键盘模型；单列后续 |
| S-20 | P3 | C | 实施 | 滚动条 0/3/6 overlay |

### 6.8 平台（M）

| ID | 级别 | 批次 | 处置 | 说明 |
|---|---|---|---|---|
| M-01 | 说明 | — | 不改 | Mica/Acrylic 符合方向 |
| M-02 | 说明 | — | 不改 | 无边框启动器形态 |
| M-03 | 说明 | — | 不改 | 托盘为原生 Win32 |
| M-04 | 说明 | — | 不改 | DWM 材质需真机走查 |

---

## 7. 测试与验收

### 7.1 新增 / 更新的自动化测试

| 测试 | 位置 | 断言 |
|---|---|---|
| `contrast_tokens_match_fluent_and_meet_wcag` | `theme.rs` | 新旧 token 值与 §2.1 一致；C-04 ≥3.0；C-05/C-09/C-11 ≥4.5（容差 ±0.02） |
| `toast_shadow_/menu_shadow_/dialog_shadow_follows_elevation_opacities` | `theme.rs` | 菜单 (0,8)/16、Toast (0,4)/8、Dialog (0,32)/64（三条分立） |
| `type_ramp_line_heights` | `theme/tokens.rs` | 10/14、12/16、14/20、16/22、20/28 |
| `semibold_family_binds_bold_files` | `platform/fonts.rs` | Windows 上首成员为 `segoe-sb`/`cjk-bold` |
| `control_typography_constants` | `settings_view.rs` | 32 / 14 / 32；替换 D42 旧断言 |
| `nav_geometry_constants` | `settings_view.rs` | 40 / 20 / 16 / 4×20 |
| `fluent_button_width_has_fluent_minimum` | `settings_view.rs` | 标准按钮宽 ≥96，小按钮 ≥32 |
| `slider_key_step` | `widgets.rs` | ±1/±10/0/100 与钳制 |
| `fluent_c_geometry_constants` | `theme.rs` | ROW_RADIUS 4 / KEYCAP 4·5 / 菜单 138·300·6·4 / Toast 292·24 |
| `mix_interpolates_and_clamps` | `theme.rs` | 颜色插值端点精确、t 截断 |
| `hc_palette_text_and_borders_meet_wcag` | `theme/palette.rs` | HC 黑/白双方案：正文 ≥7、描边 ≥4.5、图形 ≥3、highlight 对 ≥4.5 |
| `hc_palette_inherits_status_colors_from_matching_base` | `theme/palette.rs` | 语义 danger 色按窗口底亮暗继承正确基准 |
| `high_contrast_query_is_repeatable` | `platform/contrast.rs` | `SPI_GETHIGHCONTRAST` FFI 查询稳定无副作用 |
| `nav_next_index` | `settings_view.rs` | 四栏循环 |
| `settings_tab_not_consumed` | `app/keys` | 设置页 Tab 不被 `handle_keys` 消费 |
| `root_tab_still_moves_selection` | `app/keys` | Root 页 Tab 仍移动选中 |
| `keyboard_activated_requires_focus_and_consumes_once` | `ui/focus.rs` | Space/Enter 仅在 focus 时触发 |
| `root_arrow_keeps_search_focus` | `ui/panel.rs`/`app/keys` | 根页 `↓` 后 `focused()` 仍为搜索框，`keyboard_nav_visible == true` |
| `dialog_button_ids_are_stable_and_distinct` | `ui/confirm.rs` | 语言切换/「应用中」文案变化时按钮 id 不变，焦点不丢 |
| `fluent_c_geometry_constants` | `theme.rs` | ROW_RADIUS 4 / KEYCAP 4·5 / 菜单 138·300·6·4 / Toast 292·24 / Dialog 600 / `FOCUS_RING_W` 2 |
| `scrollbar_overlay_constants` | `theme/visuals.rs` | 静默 0 / 悬停 3 / 拖拽 6 |

### 7.2 金图（egui_kittest）

- 更新既有 10 张；新增 6 张：`settings_general`、`settings_search`、`settings_extensions`、`confirm_critical`、`toast_error`、`loading_dark`。
- **2026-12-05 进展**：6 张新图夹具已补齐（`snapshot_tests.rs`，`#[ignore]` 共 16 条），本机 GPU 生成并**逐张自比通过**（无 `.new/.diff` 残留）；`loading_dark` 用「保留发送端的空聚合通道 + `run_steps(2)`」固定零项骨架帧。既有 10 张受本机 / runner 光栅化漂移影响，仍以 CI 正典重视为准。
- **2026-12-06（A-06 收口）**：补 2 张 HC 图夹具（同文件，`#[ignore]` 共 18 条）——`high_contrast_root`（HC 黑：`window #202020` / `windowText #FFFFFF` / `highlight #8EE3F0`，含选中行与 Toast 描边）与 `high_contrast_settings`（HC 白：白底黑字 / 深蓝高亮 / 灰面）。HC 覆盖走**线程本地**测试钩子（`theme::with_test_high_contrast`），不用进程级 `set_high_contrast`，避免并行金图互相染色。
- 生成命令（本机需 GPU）：

```powershell
$env:RUSTUP_TOOLCHAIN='1.98.0-x86_64-pc-windows-gnu'
$env:PATH='G:\mingw64\bin;' + $env:PATH
$env:UPDATE_SNAPSHOTS='1'
cargo test -p dd-gui --lib snapshot -- --ignored
```

- **正典以 CI snapshot job 为准**：本地与 runner 存在已知光栅化漂移，合并后由 CI 重生成并回传 PNG，再提交。
- **2026-12-06 正典重生成（闭环）**：run `47608735473`（`workflow_dispatch` + `update_snapshots=true`）在 windows-2022 / WARP 上重生成全部 18 张，经新增的 `regenerated-goldens` artifact 回传入库。此前入库的 8 张「本机自比通过」图实为本地口径（缺 CJK 回退字体、界面语言 zh-CN vs runner en-US），在 runner 上同样失配，已一并替换。
- **2026-12-06 本机自跑无判据价值（实测，v1.25）**：v1.22–v1.24 三次字体改动后在本机跑 `snapshot -- --ignored`，18 张全挂；但 `*.new.png` 里**所有中文都是豆腐块**——`install_test_fonts` 只装拉丁夹具，而夹具界面语言是 zh-CN，于是中文整段落空框，正典在 runner 上却是真字形。差异像素数因此完全不可解读：主面板 361–1156 px（英文行名为主，差值≈字宽）、设置页 1.0–9.6 万 px（中文标签成片豆腐块），两者都不代表布局回归。结论：**字体/排版类改动不要在本机下「金图通过」的结论**，判定一律交给 CI `update_snapshots` 轮换正典；本机唯一有效的字体验收是真机截图 + Windows 单测（15 条）。
- **2026-12-06 金图终于覆盖中文界面（v1.26）**：此前金图 = egui 内置字体 + 英文夹具行名，中文根本没进回归网——本机 zh-CN 因缺 CJK 全画方块、runner en-US 压根没有中文。现改为：夹具语言钉 `Lang::ZhCn`、`install_test_fonts` 追加系统 `msyh.ttc`（face 1 = Microsoft YaHei UI，与生产同 face）与 Segoe Fluent Icons，夹具行名一拉丁一中文（压 YaHei 字宽/基线）。缺中文字体时 `install_test_fonts` 直接 panic——宁可红，也不把一整页 tofu 烘成正典。代价：正典钉在 runner 镜像的雅黑版本上，镜像换字体需 `update_snapshots` 重生成（与 WARP 漂移同性质）。18 张正典已按 zh-CN 重生成（run `47653056324`）。
- 金图只验证布局/间距/层级；字体真实字重由 Windows 单测 + 真机截图承接。
- **2026-12-06 单像素抖动与容差**：run `47615150000`（仅文档提交）首跑 `snapshot_toast_error` 以 **1 个失败像素** 判负（`threshold` 抬到 10.0 仍计 1 → 非 AA 噪音，属 WARP 阴影边缘光栅化抖动），同一 run 重跑即全绿。为此新增仓库根 `kittest.toml`，把 `max_failed_pixels` 放到 **2 px**，其余参数与默认一致；真实布局/配色回归远大于此阈值，护栏强度不变。
- **2026-12-06 macOS 信号竞态（定位并修复）**：run `47618510976`（纯文档提交 `9398aba`）macOS 红在 node 侧 `runSuite stops after a command is cancelled by a signal`（`status: null !== 0`）。根因非断言口径：`runSuite` 在 `spawn` 后先同步跑 `spawnSync("ps", …)` 读进程表（macOS 可达数十毫秒），信号监听器此时尚未注册，夹具子进程的 SIGTERM 落在无监听器窗口按默认动作杀掉 runner。修复为 `spawn` 后立即挂记账守卫、正式监听器就位后补投递信号（`tools/test-suite.mjs`），断言与重试策略均未放宽。复验：`7740a42` 的首跑与独立 dispatch run `47620588015` 的 macOS job 均全绿，该用例实际执行并 `✔`（604 ms / 480 ms，失败那次仅 166 ms），node-tools 129/129。

### 7.3 真机手工腿

| 腿 | 步骤 | 通过判据 |
|---|---|---|
| 键盘-only | 打开设置，只用 Tab/Shift+Tab/↑↓/Enter/Space/Home/End 完成：切栏、改主题、改开关、调滑杆、确认框确认/取消；根页 `↓` 后继续键入仍能过滤 | 全程可见焦点，无鼠标依赖，无焦点丢失；热键捕获框仅要求 Esc 可取消（捕获钩子独占其余按键） |
| 模态 | 打开确认框/热键框，Tab 循环、Esc 关闭、点击遮罩 | 背景不可聚焦/不 hover；关闭后焦点归位 |
| DPI | 100% / 125% / 150% / 200% 下走查主面板与设置四栏 | 无文字截断、无控件重叠、无 1px 锯齿错位 |
| HC | 系统设置开启「高对比度」→ 唤起主面板 → 关闭后等 ≥1 s | 黑底白字/青高亮可读、描边与焦点可辨；同一进程在 1 Hz 轮询内回到常规主题；关闭后系统设置原样恢复。证据图 `docs/ui-audit-2026-12-05/images/25-hc-root.png` / `26-hc-root-restored.png` |
| 材质 | Mica / Acrylic / 无材质三档，亮暗各一轮 | 输入框半透仅材质生效；卡片/Toast 层级可辨 |
| 字体 | 冷启动立即唤起、正常启动各一次 | 中文/图标无方块；字重可见；热替换无闪烁崩溃 |
| 窄宽 | 340 / 460 / 650 / 780 宽 | 按钮不溢出、长英文标签截断而非压叠 |

**2026-12-06 执行结果**（完整记录与 22 张证据图见 [`ui-walkthrough-2026-12-06.md`](./ui-walkthrough-2026-12-06.md)）：

| 腿 | 结果 | 要点 |
|---|---|---|
| 键盘-only | 通过 | 根页 `↓`/`Tab` 选中与焦点环、`Esc` 关闭、设置页 `Tab` 焦点环、导航 `↓` 切栏、复选框 `Space` 开关均通过；**2026-12-06 补测**：`Tab` 14 站到达「不透明度」滑杆，`→`/`←` 逐格调节生效且 `RangeValue` 与 `40%` 标签同步（`43→44→43→41→40`，末值还原）；`↓` 后键入 `vlc` 查询照常生效、列表重算为 4 行（过滤继续）；**同日修掉两处键盘语义缺陷**：确认框 `Enter` 改为激活当前焦点按钮（焦点在「取消」时取消，不再无脑执行危险命令）、查询变化导致结果集改变时选中回到首条（不再让 `Enter` 落到非最优匹配），两处均有单测锚定并真机复验 |
| 模态 | 通过（捕获框 + 确认框） | 遮罩压暗、背景不可交互、`Tab` 被钩子独占、遮罩点击与 `Esc` 均只关框并留在设置页；**2026-12-06 补测确认框**：以 `shell.run` 危险查询（`takeown`，无参数仅报错）触达，默认焦点在「执行」、`Tab` 在「执行/取消」间移动、`Esc` 取消留根页、`Enter` 在「执行」上确认；同期修掉「Enter 无视焦点一律确认」的键盘陷阱（焦点在「取消」时 Enter 现在取消，单测 `enter_on_cancel_button_cancels_instead_of_confirming`） |
| 材质 | 通过 | 三档即时切换、无材质时着色/不透明度置灰、已还原云母 |
| 窄宽 | 部分通过 | 780/650/460/340 四档无溢出无压叠；右边缘拖拽改宽实测生效（650 → 844，`chrome.rs` 6 px 热区）；8 次重复显示失败与起点内缩量无关（1 px 败 / 3 px 成 / 5 px 败）→ 属合成输入把按下-移动-释放压进同帧、模态循环零位移退出，非热区缺陷（`chrome_end` 已改用 `press_origin` 判定方向对齐口径）；340 只能由程序化改宽到达（`WM_GETMINMAXINFO` 只约束用户拖拽，属 Windows 预期），拖拽路径下 460 钳制未取证 |
| DPI | 部分通过（100/125/150） | 窗口物理尺寸精确随缩放（650×532 → 813×665 → 975×798）、无截断无重叠；200% 本机不可选（1080p 仅到 175%），已还原 100% |
| HC | 沿用 2026-12-05 证据 | 未重复开启 |
| 字体 | 通过（2026-12-06 补测冷启动） | 冷启动后不等稳定即唤起（热键第 2 次注射起效，启动 2.07 s 的首个可达帧）：中文行名、分区标题、图标、底部提示全部正常渲染，无方块无缺字；分区标题与行名字重差异可见。正常启动一轮为本次走查全程所用进程。热替换不适用——应用无运行期字体切换入口 |

### 7.4 命令与 DoD

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p dd-gui --lib
cargo test -p dd-gui --lib snapshot -- --ignored   # 金图环境
```

每批 DoD 回填（2026-12-06 核对；证据见 §0.3 / §7.1 / §7.2）：

| DoD 项 | A 批（P1，11） | B 批（P2，36） | C 批（P3，38） |
|---|:--:|:--:|:--:|
| 本批 ID 全部关闭或登记（§6） | ✅ 11 项实施 | ✅ 36 项实施 | ✅ 38 项 = 实施 30 + 部分 4 + 不做 3 + 单列 1，逐项有理由 |
| 单测通过、无 `#[ignore]` 误用 | ✅ 对比度 / 字体族 / 键盘激活三类新测全绿 | ✅ 常量 / ramp / 阴影断言全绿 | ✅ `452 passed / 0 failed / 10 ignored`；`#[ignore]` 仅用于金图夹具（§7.2 现 18 条） |
| 金图更新并人工复核差异 | ✅ `settings_appearance` / `ctx_menu` / `results_selected` | ✅ 全量 18 张（run `47608735473` 正典重生成） | ✅ 新增 6 张 + HC 2 张，逐张自比无 `.new/.diff` 残留 |
| 文档回写完成（§8） | ✅ 审计 §8.1~8.5 勾选 | ✅ D42 状态行 + 审计 §8.6 | ✅ INDEX / CHANGELOG / implementation §7 均已回写 |
| 独立提交，附测试输出摘要 | ⚠️ | ⚠️ | ⚠️ |

> **偏差登记（提交粒度）**：§0.4-4 要求「每批一个独立提交」，实际 A/B/C 三批 + A-06 + A-08/A-09 合并为单次提交 `82fba16`，金图正典另起 `c947ced`、走查记录另起 `20157a0`。回滚粒度因此从「按批 revert」退化为「按文件 / 特性 revert」，与 §9 回滚表口径不符。已落地且全部通过门禁，不再拆提交返工，仅登记口径差异。

---

## 8. 文档回写清单

| 文件 | 时机 | 内容 |
|---|---|---|
| `docs/INDEX.md` | 方案入库时 / 每批 | D 节登记本文；版本 +1；行数实测回填 |
| `docs/settings-keys-typography-plan.md` | B 批 | 状态行与 D42 行注明「控件 28/12 已被 Fluent 2 整改取代」；V-1 判据失效说明 |
| `docs/icons-typography-plan.md` | C 批 | 核对后无行圆角/tags 表述，无需改动（该文档只涉及图标与字号） |
| `docs/fluent2-ui-audit-2026-12-05.md` | 每批 | §8 勾选、§0.2 统计、§6.5 字重口径改为「语义 600」；版本升 v1.3+；部分项按 §0.2 标注（T-11 Bahnschrift 不适用、A-12 行 tooltip 受限、S-07 仅文档） |
| `docs/implementation.md` | 每批 | §3.1 测试基线、§7 实施沿革、决策留痕（X-1/X-2/X-3） |
| `CHANGELOG.md` | 发版 | `[Unreleased]` 下按批次记一条 |
| `crates/dd-gui/src/theme/tokens.rs` 等 | 随码 | 注释与常量同步，删除 D42/「不用加粗」旧表述 |

---

## 9. 风险与回滚

| 风险 | 触发 | 缓解 | 回滚 |
|---|---|---|---|
| 字体加载变慢 / 内存上升 | T-01 新增两份字体 | mmap 文件页；记录热替换耗时；不复制进私有提交 | 将 `semibold` 族回退 regular 链，删两个候选 |
| 未知字体族 panic | 测试上下文未注册 `semibold` | `test_support` 与 snapshot harness 统一注册别名 | 临时让 `semibold()` 返回 proportional |
| 控件 32px 溢出窄卡 | G-01/G-02 | `fluent_button_width` 统一预算；340 宽手工腿 | 单批 revert B2 |
| Tab 语义回归 | A-02/A-04 | 按页面条件消费；新增 Root 回归单测 | revert A 批按键块 |
| 金图大面积失败 | 任何视觉改动 | 只接受本批预期差异；CI 正典重生成 | 回滚对应批次 |
| 模态遮罩不可点 | `set_modal_layer` 层级错误 | 模态层设到遮罩（Foreground），对话框在其上 | 改为仅 `set_enabled(false)` 降级 |
| 对比度测算误差 | 亮/暗边界 | 测试容差 ±0.02；真机复核 | 调整 `danger_text`/`accent_stroke` 至更高对比 |

---

## 10. 版本演进

| 版本 | 日期 | 变更 |
|---|---|---|
| v1.0 | 2026-12-05 | 首版：三项决策、90 ID 处置、三批实施与验收、冲突裁决、文档回写与回滚 |
| v1.1 | 2026-12-05 | A 批（P1，11 项）、B 批（P2，36 项）落地：排印 600、控件 32/14、焦点与键盘、搜索聚焦线、Toast/Dialog 几何；§7.1 增列 A/B 测试 |
| v1.2 | 2026-12-05 | C 批（P3，38 项）落地：几何常量收尾、浮层入场/状态插值、A-10/12/13/14；补 §7.2 六张金图夹具（本机自比通过，旧 10 张待 CI 正典）；状态改为三批完成 |
| v1.3 | 2026-12-05 | A-06 启动：系统 HC 检测（`SPI_GETHIGHCONTRAST`）+ `GetSysColor` 映射 + HC 色板 + WCAG 对比度单测；强调底前景改 `on_accent()`、Toast 在 HC 下补描边；运行期 1Hz 热刷新；真机 HC 走查与 HC 金图登记待执行 |
| v1.4 | 2026-12-06 | A-06 收口：`theme::with_test_high_contrast` 线程本地 HC 覆盖 + `high_contrast_root` / `high_contrast_settings` 两张金图（本机自比通过）；真机开关走查通过（HC 开启可读、同进程 ≤1 s 恢复常规主题、系统 flags 还原）；90 个 ID 全部关闭或登记 |
| v1.5 | 2026-12-06 | A-08/A-09 依赖评审完成（`docs/fluent2-a08-a09-accesskit-review.md`）：+3 crate（MIT/Apache-2.0）、增量编译 2m09s、`WidgetInfo`/live-region API 已核查、13 类自绘控件与 15 处待接线调用点盘点完毕；待批准 |
| v1.6 | 2026-12-06 | A-08/A-09 实施完成：启用 `eframe/accesskit`（依赖 181→184）、13 类自绘控件补 `WidgetInfo`、开关/滑杆补行名（15 处）、Toast `Role::Alert` + `ARIA live`；新增 `a11y_tests` 4 条语义树断言；461 passed / clippy 0 / fmt 0；真机 UIA 走查通过（行=Button+Toggle、开关=CheckBox、滑杆=Slider 带值、导航 TogglePattern 可激活） |
| v1.7 | 2026-12-06 | 文档口径校正：§7.1 测试名与实现对齐（合并 WCAG/token 断言、拆阴影三测、更正 3 处函数名）；补 `scrollbar_overlay_constants` 断言；`fluent_c_geometry_constants` 增补 `FOCUS_RING_W`；版本头与版本表顺序修正 |
| v1.8 | 2026-12-06 | 金图正典重生成：run `47608735473` 在 runner 重生成全部 18 张并经 artifact 回传入库；CI 新增 `Upload regenerated goldens` 回传步骤；本地 8 张「自比通过」图因字体/语言口径失效，一并替换 |
| v1.9 | 2026-12-06 | 真机走查记录入库（`20157a0`）：§7.3 改为七腿逐条结论表，完整记录与 22 张证据图移交 `ui-walkthrough-2026-12-06.md`；头部状态改为「5 腿取证、2 腿未覆盖」 |
| v1.10 | 2026-12-06 | 窄宽腿勘误（`97ac684`）：撤销「右边缘拖拽改宽失败」首轮误判——实测 650 → 844 生效，8 次重复失败归因为合成输入把按下-移动-释放压进同帧（模态循环零位移退出），非 6px 热区缺陷 |
| v1.11 | 2026-12-06 | 方向判定改按下点（`1cdbd98`）：`chrome_end` 用 `press_origin` 对齐空白拖拽口径；340 只能程序化改宽到达、460 拖拽钳制未取证两项维持登记 |
| v1.12 | 2026-12-06 | §7.2 补 macOS 信号竞态定位与修复（`5de428b`、修复 `7740a42`）：run `47618510976` 红在 `runSuite` 的 SIGTERM 无监听窗口，改为 `spawn` 后立即挂守卫再补投递；复验 `7740a42` 与 dispatch `47620588015` 的 macOS job 全绿（604 ms / 480 ms），node-tools 129/129 |
| v1.13 | 2026-12-06 | 真机键盘补测暴露的两处语义缺陷修复并锚定单测（`2132070`、`9a8dd84`）：确认框 `Enter` 改为激活当前焦点按钮（`enter_on_cancel_button_cancels_instead_of_confirming`）；查询变化致结果集改变时选中回到首条 |
| v1.14 | 2026-12-06 | 字体冷启动腿补测入库（`b52ee1a`）+ 头部状态对齐（`ffa7ec1`）：七腿全部有结论——6 腿通过、窄宽部分通过、DPI 200% 本机 1080p 不可选 |
| v1.15 | 2026-12-06 | 文档收口：§10 回填 v1.9–v1.14（版本号曾于 `ffa7ec1` 一次性由 v1.11 跳写至 v1.14，v1.12/v1.13 未单独留行，本次按提交归纳补齐）；§7.4 每批 DoD 由 5 个空复选框改为三批回填表，并登记「一批一提交」未遵守（`82fba16` 合并三批）；审计 §8.6 的 S-07 按「仅文档」实况回勾 |
| v1.16 | 2026-12-06 | 环境级 flaky 销项：`dd-host --test roundtrip_builtins` 的 `Timeout` / `CloseError::ForceKilled` 归因为**测试自竞争**（本文件 5 条用例并行 spawn 出约 20 个内置扩展子进程，压穿冻结的 3 s 请求窗口与 1 s+1 s 关闭窗口）；改为文件内 `SPAWN_GATE` 串行化 + 首次 spawn 预热，`with_retry_on_timeout` 降级为兜外部负载；并行 8/8、整包 5/5 全绿，其余 90 个 ID 状态不变 |
| v1.17 | 2026-12-06 | F-04 推进一格：**Toast 出场**落地——关闭瞬间写内容快照 `OverlayState::toast_exit`，200 ms 反向淡出 + 继续下滑 8 px 后丢弃；快照不接交互、不重复 `ARIA live` 播报，`overlay.toast` 的移除语义与到期清理未变（既有断言不受影响），动画关闭时直出；新增 `toast_exit_progress_spans_normal_duration_then_expires` 单测。菜单/对话框出场维持登记（需逐个关闭点接同一套快照）。门禁：`cargo test -p dd-gui --lib` 466 passed / clippy 零告警 / fmt 零差异 |
| v1.18 | 2026-12-06 | F-04 再推进一格：**菜单出场**落地——`ctx_menu_exit` 快照（rows / anchor / focus）承载 200 ms 淡出 + 下滑；四条关闭路径（滚动 / 点外部 / 激活项 / 就地重开）统一经 `close_ctx_menu_with_exit`，激活路径的 `take` 后补快照；淡出期**不铺点击捕获层**、不接 hover/点击、不重复注册 UIA 项；面板整体隐藏时丢弃副本不做淡出；新增 `ctx_menu_exit_progress_spans_normal_duration_then_expires` 单测（467 passed）。对话框出场仍登记（模态 + 确认后动作时序，风险最高，留最后或不做） |
| v1.19 | 2026-12-06 | F-04 收口第三格：**确认框出场**落地，按用户裁决「**确认动作在淡出开始时立即执行**」——关闭帧照旧 `take` + `dispatch_invoke` + `restore_focus`，`confirm_exit` 快照只带 title/description/confirm_label/is_critical（**不含 `pending`**，淡出绝不重放命令）；淡出期不铺遮罩、不设模态层、不请求焦点、按钮只画不注册（无点击、无 UIA、无焦点环）。面板绘制抽成 `ConfirmView` + `draw_confirm_area(interactive)` 单一通道，保证关闭前最后一帧与淡出首帧像素一致。Esc / Enter / 遮罩点击三条关闭路径全部接快照（`page_keys.rs` 两处 + `draw_confirm` 一处）。新增 `confirm_exit_snapshot_expires_and_keeps_copy`（468 passed / clippy 零告警 / fmt 零差异）。热键捕获框出场仍登记（捕获期按键语义优先） |
| v1.20 | 2026-12-06 | S-17 收口（协议冻结项除外）：**排队**——`OverlayState::toast_queue`（`VecDeque`）让后来的提示不覆盖前一条，单槽绘制语义不变，出场副本播完后 `promote_queued_toast` 顶下一条（不在到期分支直接顶，否则淡出会被截断）；**悬停暂停**——`ToastState::paused_at` + `set_hovered`，悬停期 `mod.rs` 的到期判定被短路，离开时把暂停时长顺延给 `expires`，恢复的是剩余时间而非重新计时（重复悬停不重置起点）。「动作区」判定**做不到**：`CommandResult::ShowToast` 无动作字段，加按钮须改协议，撞 §0.4 零协议改动——按做不到登记而非没做。新增 `later_toasts_queue_instead_of_replacing_and_promote_in_order` / `hover_pause_defers_deadline_instead_of_restarting_it`（470 passed / clippy 零告警 / fmt 零差异）。F-04 三层出场至此全部落地，§0.2 由「部分实施 4」回填为 74 + 3 + 8 + 5 = 90（v1.27 起为 75 + 2 + 8 + 5） |
| v1.21 | 2026-12-06 | 同源 flaky 补漏：整包跑时 `dd-host --test roundtrip` 偶发 1 条失败，而该二进制单跑 6/6 全绿——与本方案 v1.16 同一形状（每条用例各 spawn 一个子进程 + cargo 按核数并行本文件用例 + 冷 exe 首扫/页缓存缺失，压到 §6.6 的 1 s+1 s 与 §10 的 3 s 冻结窗口）。按同一处置补 `SPAWN_GATE`（8 个 spawn 点串行）+ `WARM_UP`（首次一次性 spawn+close 预热），冻结常量仍不放宽。实测：单跑 6/6、整包连跑 2/2 通过；残余风险仅剩机器级重载（不属本方案可修范围，登记不追） |
| v1.22 | 2026-12-06 | 字体复核与补漏（结论：整体符合 Fluent 2 token 口径）：拉丁 = `SegUIVar`（400）+ `seguisb`（600），CJK = `msyh`/`msyhbd`，字号只落在 10/12/14/16/20 五档、字号→行高 100+ 处零错配、`.wrap()` 全部带行高。修掉一处真实偏离——主题单选卡副标题写死 11 号（Fluent ramp 无 11，且与 T-08「11/13 归一」自相矛盾），改 12/16；新增 `no_off_ramp_font_sizes_in_ui_sources` 把 ramp 变成测试门禁（471 passed）。同时登记三条不可修限制：CJK「600」本机实为 YaHei Bold（700）、CJK 族是 YaHei 而非 YaHei UI、epaint 取不到 Segoe UI Variable 的 `opsz`；helper 无生产调用者的现状也写进 §2.2。金图 `settings_appearance` 预期 +1px 文本，待 CI snapshot job 重生成 |
| v1.23 | 2026-12-06 | 字体族修正：拉丁本来就对（`SegUIVar.ttf` = Segoe UI Variable），CJK 一直错在 **face 索引**——`msyh.ttc`/`msyhbd.ttc` 是双面集合（face 0 = Microsoft YaHei、face 1 = **Microsoft YaHei UI**），而 epaint `FontData` 默认 `index = 0`，等于从未用上 Fluent 2 的 zh-CN 首选族。改为 `load_font_file_with(path, cjk_face_index)` 取 face 1（单面集合回落 0），mmap/整读两条路径同口径、零拷贝不变。新增 `cjk_face_index_prefers_the_ui_face_in_a_collection`（合成 TTC 头）+ `cjk_text_lays_out_through_the_ui_face`（真实字体端到端排版，索引越界会塌成 0 宽）。473 passed / clippy 零告警 / fmt 零差异。中文文本横向占位会略收窄（YaHei UI 比 YaHei 紧），金图需 CI 重生成 |
| v1.24 | 2026-12-06 | 加粗可读性修复：真机设置页反馈「加粗字体会导致字看不清」，4x 最近邻放大定位为 14px CJK 700（`msyhbd`）在 1x 灰度抗锯齿、无 hinting 下笔画粘连（「质」「框」内框糊死）。CJK 无 Semibold，700 是唯一加粗档，故改**按字号分族**：新增 `SEMIBOLD_TEXT_FAMILY = "semibold-text"`（拉丁 `seguisb` 600 + CJK regular）与 `SEMIBOLD_CJK_MIN_PT = 16.0`，`semibold(size)` 经纯函数 `semibold_family_for(size)` 选族——`< 16px` 走小字号族、`>= 16px` 仍走 `semibold`（CJK bold），保住标题层级而不牺牲正文清晰度。新族在同步占位、Windows 后台栈（`sb_text_order`）、非 Windows 回退、`install_test_fonts` 四处成对注册；新增 `small_semibold_keeps_cjk_regular` 同时钉住族成员（不含 `cjk-bold`、含 `cjk` 与 `segoe-sb`）与 14/20 阈值。474 passed / clippy 零告警 / fmt 零差异。金图 `settings_appearance` 等因字重变化需 CI 重生成 |
| v1.25 | 2026-12-06 | 金图判据边界登记：v1.22–v1.24 后本机跑 `snapshot -- --ignored` 18 张全挂，但 `*.new.png` 里中文全为豆腐块（`install_test_fonts` 无 CJK 夹具 + 夹具语言 zh-CN），与 runner 正典（真字形）逐字失配——差异像素数不可解读（主面板 361–1156 px、设置页 1.0–9.6 万 px，皆非布局回归信号）。故字体/排版类改动的金图判定一律交 CI `update_snapshots`，本机只保留真机截图 + Windows 单测作为字体验收。**正典轮实测（run `47649495916`）**：18 张里只有 `confirm_critical` / `settings_appearance` 逐字节变化，其余 16 张完全相同——证实金图对 CJK 字体改动**零敏感**，只对字号与布局敏感。同轮还打红一处跨平台回归：v1.23 引入的 `ttc_face_count` / `cjk_face_index` 只有 Windows 调用者，非 Windows 构建在 `clippy -D warnings` 下报 dead_code（本机单平台 clippy 看不见），已用 `#[cfg_attr(not(windows), allow(dead_code))]` 放行并附注原因 |
| v1.26 | 2026-12-06 | 金图覆盖中文界面：夹具语言钉 `Lang::ZhCn`，`install_test_fonts` 追加系统 `msyh.ttc` face 1（与生产同 face）与 Segoe Fluent Icons，夹具行名一拉丁一中文；缺中文字体直接 panic，不把整页 tofu 烘成正典。18 张正典按 zh-CN 重生成（run `47653056324`）——中文排版、字宽与图标对齐终于进了回归网。代价：正典钉在镜像的雅黑版本上，镜像换字体需重走 `update_snapshots` |
| v1.27 | 2026-12-06 | S-05 收口：Fluent tooltip 补四向指示箭头（底宽 12 / 进深 4，正好吃掉 `gap(4.0)`）。几何抽成纯函数 `tooltip_arrow(popup, anchor) -> (side, [Pos2; 3])`：主轴判方向、按锚点中心对齐、在圆角内侧夹紧，`paint_tooltip_arrow` 只在 `Order::Tooltip` 层画三角、不碰全局 style。为什么不是截图验收——真机悬停取证会被前台其它窗口抢焦点（本机实测两次抓到桌面/别的应用），改为 `tooltip_arrow_points_at_the_anchor_on_all_four_sides` + `tooltip_arrow_clamps_inside_the_rounded_edge` 两枚单测钉几何。476 passed / clippy 零告警 / fmt 零差异。§0.2 回填为 75 + 2 + 8 + 5 |
| v1.28 | 2026-12-13 | 阈值 16 → 21（真机复报「设置」标题看不清）：页标题 subtitle1 20px 的 CJK 600 落到雅黑 700，「置」多横并笔；`SEMIBOLD_CJK_MIN_PT = 21.0` 只切割 subtitle1 与 title2。同位置截图实测笔画 2px → 1px、字腔打开；`small_semibold_keeps_cjk_regular` 改为 14/20/24 三点断言。顺带修正头部版本号（原停在 v1.23，落后于本表）。**同轮复核记两处不准**：①「20px 语义加粗仅一处」有误，`confirm.rs` 确认框标题也是 20px；② 16px 空态标题会同阈回落。口径由 v1.29 更正 |
| v1.29 | 2026-12-13 | 复核更正（阈值仍 21.0）：① 20px 档实为**两处**——设置页标题与 `confirm.rs` 确认框标题，一并回落 regular；② 16px 空态标题**也随阈值回落**（阈值单调，救 20 就救不了 16；v1.24 的「16 以上清晰」被推翻），CJK bold 只留 24px 以上。曾试收窄到 17.0 保 16px，单测即证伪（16 < 17），故回 21.0。断言补 16 一点并注明缘由 |
