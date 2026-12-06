# Fluent 2 真机走查记录（2026-12-06）

> **状态**：已执行（5 腿取证 / 2 腿未覆盖） ｜ **版本**：v1.0 ｜ **日期**：2026-12-06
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
| 窄宽 340/460/650/780 | 部分通过 | `images/09-width-780.png`、`10-width-650.png`、`11-width-460.png`、`12-width-340.png` | 四档均无文字溢出、无控件压叠、行高与页脚一致；`340` 下仅折行与省略，未出现台阶错位。**但** 340 未被钳制到 460 最小宽（见 §3-②） |
| DPI 100/125/150/200 | 部分通过（100/125/150） | `images/13-dpi125-settings.png`、`14-dpi150-panel.png`、`15-dpi150-settings.png`、`16-dpi-restored-100.png` | 窗口物理尺寸精确随缩放比变化（`650×532 → 813×665 → 975×798`，设置页 `780 → 975 → 1170`），文字无截断、控件无重叠、无 1 px 错位。**200% 本机不可选**（1920×1080 下系统仅提供到 175%），未覆盖；已还原 100% 并复核 |
| HC | 本轮未做 | 2026-12-05 证据 `docs/ui-audit-2026-12-05/images/25-hc-root.png`、`26-hc-root-restored.png` | 复用既有证据，未重复开启系统高对比度 |
| 字体冷启动 | 未覆盖 | — | 需冷启动时序，本轮未执行 |

## 3. 发现与登记

① **无边框窗口无法用鼠标改宽**：`with_resizable(true)` + `with_decorations(false)` 下，右边缘拖拽不触发 resize（无边缘命中区），实测窗口尺寸保持不变。当前用户只能依赖 `panel_size` 记忆值。建议补边缘/角落命中（或在文档明确「不支持拖拽改宽」）。

② **最小宽 460 只对拖拽生效**：外部 `SetWindowPos` 可直接把窗口压到 340（`WM_GETMINMAXINFO` 未参与），因此「340 宽」腿实际测的是越界路径；窄宽布局本身无破损，但最小宽约束不完整。

③ **一次不可复现的 Esc 越层**：13:18 首次在捕获框内按 `Esc` 后，对话框关闭且页面同时退回根页；随后 3 次同路径复测（含「先 Tab 再 Esc」）均只关闭对话框并留在设置页。记为一次性观察，未定性为缺陷。

④ **焦点归位未取得正面证据**：捕获框关闭后再按 `Space` 不能重新唤起「更改」，`Tab` 从「返回」起点开始，说明焦点未回到「更改」。但本轮通过 UIA `Invoke` 打开对话框（打开前焦点为窗口本身），`focus_return` 记录值即非「更改」，不足以判定实现缺陷，建议真实点击复验。

⑤ **二次确认框（C3）无宿主入口**：当前构建仅扩展 `HostAction::Confirm` 会弹出确认框，5 个内置扩展均不触发，真机无法到达；确认框目前只有金图与单测覆盖。

## 4. 改动与还原

| 对象 | 改动 | 还原 |
|---|---|---|
| 系统显示缩放 | 100% → 125% → 150% → 100% | 已还原 100%（`images/16-dpi-restored-100.png`） |
| 应用设置 | 「显示所有应用」off → on → off；材质 云母 → 亚克力 → 无材质 → 云母 | 已还原；`config.json` 与走查前备份逐键 diff = 0 |
| 面板尺寸 | 外部改宽至 780/650/460/340，末次还原 650×532 | 已还原；`panel_size` 恢复为 `null`，diff = 0 |
| 进程/窗口 | 启动 `dd-run.exe`、启动并关闭 Windows「设置」 | `dd-run` 已退出；「设置」窗口已关闭 |

## 5. 证据清单

`docs/ui-walkthrough-2026-12-06/images/`（16 张，1920×1080 整屏裁剪至窗口区域后降采样至 ≤1280 宽）：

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
