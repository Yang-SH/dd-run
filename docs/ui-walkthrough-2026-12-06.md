# Fluent 2 真机走查记录（2026-12-06）

> **状态**：已执行（5 腿取证 / 2 腿未覆盖；v1.2 定因「边缘起手失败 = 合成输入时序」，非热区缺陷；v1.3 补登焦点归位的代码侧机制） ｜ **版本**：v1.3 ｜ **日期**：2026-12-06
> **依据**：[`fluent2-ui-remediation-plan.md`](./fluent2-ui-remediation-plan.md) §7.3 真机手工腿
> **关联**：[`fluent2-ui-audit-2026-12-05.md`](./fluent2-ui-audit-2026-12-05.md) · [`implementation.md`](./implementation.md) · [`INDEX.md`](./INDEX.md)

---

## 1. 环境与工具

| 项 | 值 |
|---|---|
| 系统 | Windows 11 本机，屏幕 1920×1080，初始显示缩放 100% |
| 被测产物 | `target\release\dd-run.exe`，2026-12-06 09:33，9,710,592 B（AccessKit 版体积，UI 代码与 `c947ced` 等价） |
| 应用状态 | 语言「跟随系统」（zh-CN）、主题「跟随系统」（亮）、材质「云母」、热键 `Ctrl + Space`、`panel_size = null` |
| 桌面 | Computer Use `main` 桌面（虚拟桌面 `pip` 需密码授权，不可用） |
| 辅助手段 | Windows UI Automation 读取 AccessKit 语义树（`dd-run` 窗口 76 个节点、含名称与状态），并对按钮执行 `InvokePattern` 代替不稳定的坐标点击 |

## 2. 逐腿结果

| 腿（§7.3） | 结论 | 取证 | 说明 |
|---|---|---|---|
| 键盘-only | 部分通过 | `images/01-keyboard-down.png`、`02-keyboard-tab-focus-ring.png`、`08-keyboard-toggle-space.png` | 根页 `↓`、`Tab` 移动选中且焦点环可见；`Esc` 关闭面板；设置页 `Tab` 焦点环落在「返回（Esc）」→「外观」；导航 `↓` 由「外观」切到「常规」；复选框「显示所有应用」以 `Space` 开→关（即时落盘后已还原）。**未覆盖**：滑杆键盘调节、二次确认框键盘路径、根页「`↓` 后继续键入仍过滤」 |
| 模态 | 通过（捕获框）／未覆盖（确认框） | `images/06-hotkey-modal.png`、`07-hotkey-modal-esc-closed.png` | 捕获框为 Tooltip 层面板 + 全屏遮罩：背景整体压暗且不可交互；捕获期 `Tab` 不移动焦点（钩子独占按键，符合 §7.3「仅要求 Esc 可取消」）；点击遮罩 / 按 `Esc` 均只关闭对话框并**留在设置页** |
| 材质三档 | 通过 | `images/03-settings-appearance-mica.png`、`04-material-acrylic.png`、`05-material-none.png` | 云母 / 亚克力 / 无材质即时生效，说明文案随档位切换；无材质时「着色」「不透明度」两行整体置灰（控件状态与能力一致）；已还原云母 |
| 窄宽 340/460/650/780 | 部分通过 | `images/09-width-780.png`、`10-width-650.png`、`11-width-460.png`、`12-width-340.png`、`17-edge-resize-844.png` | 四档均无文字溢出、无控件压叠、行高与页脚一致；`340` 下仅折行与省略，未出现台阶错位；右边缘拖拽改宽实测生效（650 → 844，内容重排正常）。**但** 340 只由程序化改宽到达（见 §3-②），拖拽路径下 460 钳制本轮未取证 |
| DPI 100/125/150/200 | 部分通过（100/125/150） | `images/13-dpi125-settings.png`、`14-dpi150-panel.png`、`15-dpi150-settings.png`、`16-dpi-restored-100.png` | 窗口物理尺寸精确随缩放比变化（`650×532 → 813×665 → 975×798`，设置页 `780 → 975 → 1170`），文字无截断、控件无重叠、无 1 px 错位。**200% 本机不可选**（1920×1080 下系统仅提供到 175%），未覆盖；已还原 100% 并复核 |
| HC | 本轮未做 | 2026-12-05 证据 `docs/ui-audit-2026-12-05/images/25-hc-root.png`、`26-hc-root-restored.png` | 复用既有证据，未重复开启系统高对比度 |
| 字体冷启动 | 未覆盖 | — | 需冷启动时序，本轮未执行 |

## 3. 发现与登记

① **边缘拖拽改宽可用，但起点敏感（v1.1 勘误 / v1.2 定因）**：`chrome.rs` 的 8 分区热区（4 边 6 px + 4 角 12 px）实测有效——从原生右边缘拖拽，窗口 `650 → 844`，内容随宽度重排、无压叠（`images/17-edge-resize-844.png`）。**v1.0 曾判「无边框窗口无法拖拽改宽」，系坐标换算错误**（把降采样截图的像素当成原生像素，落点距真实边缘 260 px），已撤回。
  **v1.2 定因（8 次重复）**：以同样方式重复拖拽，成败与起点内缩量无关（内侧 1 px 失败、3 px 成功、5 px 失败，合计 3/8 成功），说明不是热区几何问题，而是**合成输入把「按下 → 移动 → 释放」压进同一帧**——`BeginResize` 进入原生模态循环时按键已抬起，循环零位移退出。人手拖拽有真实时间间隔，不受影响（本轮首拖均成功）。
  代码侧仍做了一处口径对齐（`chrome_end` 改用 `press_origin` 判定方向，与 `chrome_begin` 的空白拖拽口径一致），覆盖「按边缘快速甩动」这一真实场景，并有单测回归；但**不宣称**已消除合成拖拽的失败，那属测试手段限制。

② **最小宽只约束用户拖拽**：`SetWindowPos` 属程序化改宽，不受 `WM_GETMINMAXINFO` 约束（Windows 预期行为，非缺陷），所以「340 宽」腿测到的是越界路径，窄宽布局本身无破损。拖拽路径下 `460` 钳制本轮未取得证据（左边缘向内拖一次未触发缩放，见 ①）。

③ **一次不可复现的 Esc 越层**：13:18 首次在捕获框内按 `Esc` 后，对话框关闭且页面同时退回根页；随后 3 次同路径复测（含「先 Tab 再 Esc」）均只关闭对话框并留在设置页。记为一次性观察，未定性为缺陷。

④ **焦点归位未取得正面证据**：捕获框关闭后再按 `Space` 不能重新唤起「更改」，`Tab` 从「返回」起点开始，说明焦点未回到「更改」。**代码侧已定位机制（2026-12-06 复核）**：归还目标在捕获框首帧取自 `ctx.memory(|m| m.focused())`（`ui/settings_view/hotkey_dialog.rs` 记录到 `capture_focus_return`），关闭时 `end_hotkey_capture` 把它转存 `focus_restore`，再由 `ui/panel.rs` 的 `draw_panel` 消费归还；本轮用 UIA `Invoke` 打开对话框，`Invoke` 不写 egui 焦点，取到的 opener 为空 → `focus_restore` 为 `None` → `draw_panel` 什么都不做，遂出现「`Tab` 从「返回」起」。转存逻辑已有单测（`app/keys.rs` 的 `…转存待归还`），因此更可能是「UIA 路径无焦点可还」而非归还逻辑失效；**真实点击打开后的归还仍待复验**。

⑤ **二次确认框（C3）无宿主入口**：当前构建仅扩展 `HostAction::Confirm` 会弹出确认框，5 个内置扩展均不触发，真机无法到达；确认框目前只有金图与单测覆盖。

## 4. 改动与还原

| 对象 | 改动 | 还原 |
|---|---|---|
| 系统显示缩放 | 100% → 125% → 150% → 100% | 已还原 100%（`images/16-dpi-restored-100.png`） |
| 应用设置 | 「显示所有应用」off → on → off；材质 云母 → 亚克力 → 无材质 → 云母 | 已还原；`config.json` 与走查前备份逐键 diff = 0 |
| 面板尺寸 | 右边缘拖拽放宽到 844、外部改宽至 780/650/460/340，末次还原 650×532 | 已还原；`panel_size` 恢复为 `null`，diff = 0 |
| 进程/窗口 | 启动 `dd-run.exe`、启动并关闭 Windows「设置」 | `dd-run` 已退出；「设置」窗口已关闭 |

## 5. 证据清单

`docs/ui-walkthrough-2026-12-06/images/`（17 张，1920×1080 整屏裁剪至窗口区域后降采样至 ≤1280 宽）：

| 文件 | 内容 |
|---|---|
| `01-keyboard-down.png` | 根页 `↓` 两次后的选中行与焦点环 |
| `02-keyboard-tab-focus-ring.png` | 根页 `Tab` 后的焦点环（下一行） |
| `03-settings-appearance-mica.png` | 设置-外观，材质「云母」 |
| `04-material-acrylic.png` | 材质「亚克力」（背景透出桌面） |
| `05-material-none.png` | 材质「无材质」（着色/不透明度置灰） |
| `06-hotkey-modal.png` | 热键捕获模态框 + 遮罩压暗背景 |
| `07-hotkey-modal-esc-closed.png` | `Esc` 关闭后仍停留在设置页 |
| `08-keyboard-toggle-space.png` | 复选框 `Space` 切换后的状态与焦点环 |
| `09-width-780.png` ～ `12-width-340.png` | 780 / 650 / 460 / 340 四档宽度 |
| `13-dpi125-settings.png` | 125% 缩放下的设置页 |
| `14-dpi150-panel.png` | 150% 缩放下的主面板 |
| `15-dpi150-settings.png` | 150% 缩放下的设置页 |
| `16-dpi-restored-100.png` | 缩放还原至 100% 后的系统设置页 |
| `17-edge-resize-844.png` | 右边缘拖拽改宽后 844 宽（复验 ①，撤回 v1.0 误判） |
