# Fluent 2 真机走查记录（2026-12-06）

> **状态**：已执行（7 腿全部取证完成；v1.2 定因「边缘起手失败 = 合成输入时序」，非热区缺陷；v1.3 补登焦点归位的代码侧机制；v1.4 补测滑杆键盘与 C3 确认框、修掉确认框 Enter 键盘陷阱；v1.5 补齐「`↓` 后继续键入仍过滤」并澄清 IME 组字干扰；v1.6 修掉「过滤后高亮沿用旧下标」并真机复验；v1.7 补齐字体冷启动腿；v1.8 增补字体可读性证据腿（CJK face / 小字号字重 / 4x 笔画对照，6 张）并登记「悬停态验收禁用截图取证」） ｜ **版本**：v1.8 ｜ **日期**：2026-12-06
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
| 键盘-only | 通过 | `images/01-keyboard-down.png`、`02-keyboard-tab-focus-ring.png`、`08-keyboard-toggle-space.png`、`18-slider-keyboard.png`、`20-down-then-type.png` | 根页 `↓`、`Tab` 移动选中且焦点环可见；`Esc` 关闭面板；设置页 `Tab` 焦点环落在「返回（Esc）」→「外观」，继续 14 站可依次到达四个导航项、三个主题单选、四个材质单选、三个着色单选，第 14 站为「不透明度」滑杆；导航 `↓` 由「外观」切到「常规」；复选框「显示所有应用」以 `Space` 开→关（即时落盘后已还原）。**滑杆键盘（2026-12-06 补测）**：滑杆取焦后 `→`/`←` 逐格调节生效，UIA `RangeValue` 与右侧百分比标签同步（`43 → 44 → 43 → 41 → 40`），末值还原 40。**「`↓` 后继续键入仍过滤」（2026-12-06 补测）**：根页 `↓` 一次把高亮移到「使用 Google 搜索，网页」，随后键入 `vlc`，查询变成 `vlc` 且列表重算为 4 行（`VLC media player` / `… - reset preferences and cache files` / `… skinned` / `Visual Studio Code`），原高亮行消失后高亮落在新列表第 3 行——**过滤确实继续生效**（该落点随后按发现⑧修掉：结果集变化即回首条，修复后真机复验高亮在首行） |
| 模态 | 通过（捕获框 + 确认框） | `images/06-hotkey-modal.png`、`07-hotkey-modal-esc-closed.png`、`19-confirm-critical.png` | 捕获框为 Tooltip 层面板 + 全屏遮罩：背景整体压暗且不可交互；捕获期 `Tab` 不移动焦点（钩子独占按键，符合 §7.3「仅要求 Esc 可取消」）；点击遮罩 / 按 `Esc` 均只关闭对话框并**留在设置页**。**C3 确认框（2026-12-06 补测）**：以 `shell.run` 的危险查询（`takeown`，无参数只会报错、无副作用）触达——对话框显示标题「确认执行危险命令？」、命令原文与免责说明，背景整体压暗；默认焦点在红色主按钮「执行」；`Tab` 在「执行」↔「取消」之间移动焦点；`Esc` 取消后对话框关闭并留在根页（查询保留）；`Enter` 在「执行」上确认（本轮以无副作用的 `takeown` 取证，宿主随后提示命令报错） |
| 材质三档 | 通过 | `images/03-settings-appearance-mica.png`、`04-material-acrylic.png`、`05-material-none.png` | 云母 / 亚克力 / 无材质即时生效，说明文案随档位切换；无材质时「着色」「不透明度」两行整体置灰（控件状态与能力一致）；已还原云母 |
| 窄宽 340/460/650/780 | 部分通过 | `images/09-width-780.png`、`10-width-650.png`、`11-width-460.png`、`12-width-340.png`、`17-edge-resize-844.png` | 四档均无文字溢出、无控件压叠、行高与页脚一致；`340` 下仅折行与省略，未出现台阶错位；右边缘拖拽改宽实测生效（650 → 844，内容重排正常）。**但** 340 只由程序化改宽到达（见 §3-②），拖拽路径下 460 钳制本轮未取证 |
| DPI 100/125/150/200 | 部分通过（100/125/150） | `images/13-dpi125-settings.png`、`14-dpi150-panel.png`、`15-dpi150-settings.png`、`16-dpi-restored-100.png` | 窗口物理尺寸精确随缩放比变化（`650×532 → 813×665 → 975×798`，设置页 `780 → 975 → 1170`），文字无截断、控件无重叠、无 1 px 错位。**200% 本机不可选**（1920×1080 下系统仅提供到 175%），未覆盖；已还原 100% 并复核 |
| HC | 本轮未做 | 2026-12-05 证据 `docs/ui-audit-2026-12-05/images/25-hc-root.png`、`26-hc-root-restored.png` | 复用既有证据，未重复开启系统高对比度 |
| 字体冷启动 | 通过 | `images/22-font-cold-start.png` | 冷启动（进程全新拉起）后**不等稳定**就按 Ctrl+Space：热键第 2 次注射即起效（启动 2.07 s，首个可达帧），首帧即完整渲染——搜索框占位「搜索命令…（Ctrl+F 搜索文件）」、分区标题（Shell/计算/网络搜索/窗口）、中文行名（打开终端、使用 Google 搜索）、图标（终端/计算器/放大镜/窗口缩略）与底部「执行 Enter / 返回 隐藏 Esc」全部正常，无方块、无缺字；分区标题与行名之间字重差异可见。**热替换一项不适用**：应用不提供运行期字体切换入口，无对应路径可测 |

## 3. 发现与登记

① **边缘拖拽改宽可用，但起点敏感（v1.1 勘误 / v1.2 定因）**：`chrome.rs` 的 8 分区热区（4 边 6 px + 4 角 12 px）实测有效——从原生右边缘拖拽，窗口 `650 → 844`，内容随宽度重排、无压叠（`images/17-edge-resize-844.png`）。**v1.0 曾判「无边框窗口无法拖拽改宽」，系坐标换算错误**（把降采样截图的像素当成原生像素，落点距真实边缘 260 px），已撤回。
  **v1.2 定因（8 次重复）**：以同样方式重复拖拽，成败与起点内缩量无关（内侧 1 px 失败、3 px 成功、5 px 失败，合计 3/8 成功），说明不是热区几何问题，而是**合成输入把「按下 → 移动 → 释放」压进同一帧**——`BeginResize` 进入原生模态循环时按键已抬起，循环零位移退出。人手拖拽有真实时间间隔，不受影响（本轮首拖均成功）。
  代码侧仍做了一处口径对齐（`chrome_end` 改用 `press_origin` 判定方向，与 `chrome_begin` 的空白拖拽口径一致），覆盖「按边缘快速甩动」这一真实场景，并有单测回归；但**不宣称**已消除合成拖拽的失败，那属测试手段限制。

② **最小宽只约束用户拖拽**：`SetWindowPos` 属程序化改宽，不受 `WM_GETMINMAXINFO` 约束（Windows 预期行为，非缺陷），所以「340 宽」腿测到的是越界路径，窄宽布局本身无破损。拖拽路径下 `460` 钳制本轮未取得证据（左边缘向内拖一次未触发缩放，见 ①）。

③ **一次不可复现的 Esc 越层**：13:18 首次在捕获框内按 `Esc` 后，对话框关闭且页面同时退回根页；随后 3 次同路径复测（含「先 Tab 再 Esc」）均只关闭对话框并留在设置页。记为一次性观察，未定性为缺陷。

④ **焦点归位未取得正面证据**：捕获框关闭后再按 `Space` 不能重新唤起「更改」，`Tab` 从「返回」起点开始，说明焦点未回到「更改」。**代码侧已定位机制（2026-12-06 复核）**：归还目标在捕获框首帧取自 `ctx.memory(|m| m.focused())`（`ui/settings_view/hotkey_dialog.rs` 记录到 `capture_focus_return`），关闭时 `end_hotkey_capture` 把它转存 `focus_restore`，再由 `ui/panel.rs` 的 `draw_panel` 消费归还；本轮用 UIA `Invoke` 打开对话框，`Invoke` 不写 egui 焦点，取到的 opener 为空 → `focus_restore` 为 `None` → `draw_panel` 什么都不做，遂出现「`Tab` 从「返回」起」。转存逻辑已有单测（`app/keys.rs` 的 `…转存待归还`），因此更可能是「UIA 路径无焦点可还」而非归还逻辑失效；**真实点击打开后的归还仍待复验**。

⑤ **二次确认框（C3）曾判「无宿主入口」（2026-12-06 已解）**：确认框确由扩展 `HostAction::Confirm` 驱动，5 个内置扩展不直接提供演示入口，但内置 `shell.run` 在查询命中危险命令名单（`format` / `del` / `rd` / `takeown` / `shutdown` …）时同样会返回 Confirm——本轮即以 `takeown`（无参数只会报错）触达并完成键盘取证，不再需要夹具扩展。

⑥ **确认框的 Enter 曾无视焦点（已修）**：`app/keys/page_keys.rs` 的确认框分支原先把 `Enter` 一律当作「确认」，而 `Tab` 又能把焦点移到「取消」——用户 Tab 到「取消」再按 Enter 会**直接执行危险命令**，属键盘陷阱。2026-12-06 修正为「Enter 激活当前焦点按钮」：焦点在「取消」时 Enter 即取消，其余情况仍是确认（默认焦点仍在「执行」，与既有 `Enter=确认` 口径一致）；新增纯函数 `confirm_enter_cancels` 与单测 `enter_on_cancel_button_cancels_instead_of_confirming`（`dd-gui --lib` 463 → 464）。取证口径说明：本机为 `SendKeys` 合成输入，能否在「取消」上按 Enter 直接取证取决于焦点是否被窗口夺回，本轮以单测固定语义、真机只取到「Tab 移动焦点」与「Enter 在『执行』上确认」两点。

⑦ **合成文本输入的可复现性（测试手段限制，已解）**：`SendKeys` 逐字键入起初得到 `ca'l'c` / `ta'ke'own` 一类带撇号的串，一度疑为宿主输入缺陷。查屏幕取证发现当时**系统拼音输入法处于中文组字态**（候选窗同屏：`1 calc 2 擦了擦 3 操场…`），撇号是拼音音节分隔符，与应用无关；先按一次 `Shift` 切到英文输入后，同一路径键入 `vlc` / `calc` 均得到干净文本。另一处观察：模糊匹配是子序列匹配，短查询命中面很宽（`calc` 会命中 `VLC … cache files` 这类子序列命中），`calczzzq` 则零命中——属既有匹配口径，非本轮改动。

⑧ **过滤后高亮沿用旧下标（已修）**：`↓` 到第 2 行再键入 `vlc`，列表重算为 4 行后高亮停在第 3 行（`VLC media player skinned`）而非首条——`state.rs::clamp_selection` 只在越界时回落 0，查询变化不重置下标，此时直接 `Enter` 会执行第 3 行而非最优匹配。**修复**：`set_query` 在重算后比较可见索引表，结果集真的变了就 `reset_selection()` 回首条；只是空白增减（`""` → `"  "`，渲染完全相同）则保持原选中，避免无谓跳动。回归锚 `query_change_resets_selection_even_when_index_still_in_range`。修复后同路径真机复验：`↓` 后键入 `vlc`，高亮落在首行 `VLC media player`（`images/21-down-then-type-fixed.png`）。

## 4. 改动与还原

| 对象 | 改动 | 还原 |
|---|---|---|
| 系统显示缩放 | 100% → 125% → 150% → 100% | 已还原 100%（`images/16-dpi-restored-100.png`） |
| 应用设置 | 「显示所有应用」off → on → off；材质 云母 → 亚克力 → 无材质 → 云母 | 已还原；`config.json` 与走查前备份逐键 diff = 0 |
| 面板尺寸 | 右边缘拖拽放宽到 844、外部改宽至 780/650/460/340，末次还原 650×532 | 已还原；`panel_size` 恢复为 `null`，diff = 0 |
| 进程/窗口 | 启动 `dd-run.exe`、启动并关闭 Windows「设置」 | `dd-run` 已退出；「设置」窗口已关闭 |
| 查询框 / 确认框 | 查询 `takeown` 触发 C3 确认框（`Esc` 取消一次、`Enter` 在「执行」上确认一次；宿主报命令参数错误，无副作用） | 无落盘改动；`config.json` 与备份 diff = 0 |

## 5. 证据清单

`docs/ui-walkthrough-2026-12-06/images/`（22 张，1920×1080 整屏裁剪至窗口区域后降采样至 ≤1280 宽）：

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
| `18-slider-keyboard.png` | 设置-外观：「不透明度」滑杆持焦点（焦点环）与 `40%` 标签，键盘左/右键调节后的稳态 |
| `19-confirm-critical.png` | C3 确认框：「确认执行危险命令？」+ 命令原文 + 免责说明 + 「取消 / 执行」双按钮，背景遮罩压暗 |
| `20-down-then-type.png` | 根页 `↓` 后键入 `vlc`：查询为 `vlc`、列表重算为 4 行，高亮停在第 3 行（修复前，观察 ⑧） |
| `21-down-then-type-fixed.png` | 同路径复验（修复后）：查询 `vlc`、4 行结果、高亮回到首行 `VLC media player` |
| `22-font-cold-start.png` | 冷启动后首个可达帧：中文行名/分区标题/图标/底部提示全部正常，无方块 |
| `23-font-before-main.png` | 字体族修正前的主面板（CJK 取 face 0 = Microsoft YaHei） |
| `24-font-after-main.png` | 改成 face 1（Microsoft YaHei UI）后的同尺寸主面板 |
| `25-font-before-settings.png` | 修正前设置页：14px 中文 700 笔画粘连（「质」「框」内框糊死） |
| `26-font-after-settings.png` | 分族修正后设置页：14px 中文走 regular，笔画分离 |
| `27-font-zoom-before-cardhead.png` | 「主题外观」4x 最近邻放大（修正前） |
| `28-font-zoom-after-cardhead.png` | 「主题外观」4x 最近邻放大（修正后） |

## 4. 字体可读性证据（2026-12-06 晚，v1.22–v1.24）

三处修正的证据链，均在真机 100% 缩放、云母材质下抓取：

| 修正 | 改前 | 改后 | 判据 |
|---|---|---|---|
| CJK face（v1.23） | `images/23-font-before-main.png` | `images/24-font-after-main.png` | `msyh.ttc` 是双面集合，epaint 默认取 face 0 = Microsoft YaHei；改取 face 1 = Microsoft YaHei UI（Fluent 2 的 zh-CN 首选族） |
| 小字号字重（v1.24） | `images/25-font-before-settings.png` | `images/26-font-after-settings.png` | 14px 下 CJK 只能落 700，1x 灰度抗锯齿把笔画糊在一起；`< 16px` 改走 regular 后同字号即可读清 |
| 笔画级对照 | `images/27-font-zoom-before-cardhead.png` | `images/28-font-zoom-after-cardhead.png` | 4x 最近邻放大（无插值），肉眼可比字形本身 |

> **一条取证教训**：悬停 tooltip 截图在本机不可靠——前台其它应用会抢焦点，两次抓取分别落到了桌面壁纸和一个聊天窗口。凡「需要鼠标悬停态」的验收，一律改用纯函数 + 单测（见方案 S-05 收口），不做截图取证。


