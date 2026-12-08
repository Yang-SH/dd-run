# 方案三：常驻窗口 + DWM Cloak 开关（cloak-launcher）实施方案

> 版本：2026-12-07 **v1.1（已按代码逐条核对，修订记录见 §14）**
> 目标版本：dd-run 0.4.x（不改变扩展协议与设置结构）
> 关联：白帧根因见本文 §1（`ShowWindow(SW_HIDE)` 销毁 / 重建 DWM 重定向表面）、`docs/memory-optimization-plan.md §3`（隐藏期内存口径）

---

## 0. 摘要

把"原生 `ShowWindow` 显隐"整套机制换成"**窗口常驻存在、唯一开关是 `DWMWA_CLOAK`**"。

一句话原理：`ShowWindow(SW_HIDE)` 会**销毁/重建 DWM 重定向表面**，重建的那一刻表面是空的——这是本仓库半年内所有"白帧 / 闪黑 / 拖拽后空白"缺陷的共同物理根源；而 `DWMWA_CLOAK` 只是让 DWM *不合成*这个窗口，**交换链与表面始终存活**，缓冲里永远留着最后一帧完整内容。于是：

- 揭开（唤起）不依赖"再画一帧"，只依赖"下一次合成"——**≈1 个合成帧（≤16ms）**，不需要唤醒 egui 事件循环；
- 缓冲永远非空 → **白帧类缺陷在结构上消失**，不再需要 600ms 兜底闸门；
- 顺带解决"按下热键 → `show()`"那恒定 100ms 的唤醒延迟（该延迟的成因是事件循环停在长等待里、`request_repaint()` 切不进去；新方案下唤起根本不等事件循环）。

代价：窗口常驻（一个 swapchain 的显存 + 隐藏期每秒一帧 early-return），并需要重做焦点、定位、初始可见性、自愈逻辑四处。

---

## 1. 目标与验收（可量化）

| 编号 | 验收项 | 现状实测 | 目标 | 取证手段 |
|---|---|---|---|---|
| V1 | 按下热键 → 面板可见（首次唤起，冷进程） | 323–455ms | **中位 ≤ 20ms，P90 ≤ 40ms** | `WakeProbe.Run` 逐帧探针（keydown→窗口矩形内容变化） |
| V2 | 连续唤起（热态） | 268–310ms | **≤ 16ms（1 个合成帧）** | 同上，5 连测取中位 |
| V3 | 唤起瞬间白/灰空帧 | 已修（靠 cloak 闸门） | **0 帧**（10 次唤起逐帧采样无 ≥240 均匀纯白） | `darkbg.ps1` + `ComboProbe` |
| V4 | 隐藏期 CPU（60s 静置） | ≈0 | **< 0.05s 进程 CPU 时间增量** | `(Get-Process).TotalProcessorTime` 前后差 |
| V5 | 常驻内存增量 | — | **≤ 8MB** 私有提交 | 任务管理器/PowerShell 采样 |
| V6 | 功能回归 | — | 12 项全通过（见 §10.3） | 手工 + 脚本 |
| V7 | 单元测试 | 482 passed | **≥ 482 passed，新增用例全绿** | `cargo test -p dd-gui --lib` |

非目标（明确不做）：不改扩展协议、不改 `trust.json`/签名逻辑、不改设置项语义、不动 egui 主题层。

> **V1/V2 的度量口径（P2 修订，见 §17.2）**：屏幕采样单次 `CopyFromScreen` 本身就要 25–30ms（强制同步合成），「屏幕首次上屏」这个指标已到量程下限、无法作为 20ms 判据。最终口径拆成两层——**应用侧 handoff（热键线程 cloak off + 抢前台）≤ 3ms**（实测 2.0–2.8ms，可优化量），**屏幕侧 ≤ 1 个抓屏周期**（实测 27–31ms 且首帧即完整内容，仅作无白帧/单帧上屏的旁证）。

---

## 2. 现状瓶颈（事实，避免误判）

| 事实 | 数据 | 结论 |
|---|---|---|
| Windows 投递全局热键 | 独立探针 `HotkeyLat2`：SEND 与 WM_HOTKEY 同一毫秒（Δ=0ms，4/4） | 系统侧零延迟，问题在应用侧 |
| 热键线程 → `show()` | 100 / 101 / 101 / 100ms（量化感明显） | 事件循环长等待，`ctx.request_repaint()` 切不进去 |
| `show()` → 首帧 `ui()` | 157–270ms | 同上 |
| `ui()` 实际绘制 | **0–1ms** | 绘制不是瓶颈，等的是"帧什么时候来" |
| 隐藏态帧节奏 | 实测 4 帧 × 13–16ms + 一段 ~115ms 空档，往复 | 节奏不受我们控制（显式请求 16ms 仍是 109ms 空档） |
| 已试无效 | 启动预热帧、跳过 `trim_working_set`、线程消息唤醒、16ms 常驻 | 均已撤销 |

**方案三绕开这条链路**：唤起的可见性由 DWM 合成决定，不经过 egui 帧调度。

---

## 3. 设计总览

### 3.1 一个不变量（全方案的地基）

> **窗口从"首帧就绪"起，直到进程退出，永远保持 `WS_VISIBLE`；全程只调用一次 `ShowWindow`（首帧的 `SW_SHOWNOACTIVATE`），此后任何"隐藏/显示"都只改 `DWMWA_CLOAK`。**

（v1.1 更正：v1.0 写的是"从创建起"，与 §4.3 的启动方式不符——创建时必须保持隐藏，否则开机自启会抢焦点。准确的表述是"创建时隐藏 → 首帧一次性变可见 → 之后再不 ShowWindow"。）

推论（后续所有设计都由此推出）：

1. DWM 重定向表面只创建一次，**永不重建** → 不存在"空表面"这一物理状态 → 白帧不可能发生；
2. 隐藏期交换链照常持有最后 present 的完整帧 → 揭开即成像，无需等新帧；
3. eframe 的 `viewport.info.visible()` 恒为 true → 框架不会替我们省电，**隐藏期 CPU 必须由应用自己压住**（§5.4）；
4. `is_window_visible(hwnd)` 恒为 true → 现有的"可见性自愈"判据失效，必须删除（§9 冲突 C3）。

### 3.2 三个执行体的职责（避免双写状态）

| 执行体 | 负责 | 绝不负责 |
|---|---|---|
| 热键线程（`hotkey.rs`） | **只做"隐藏 → 显示"的即时呈现**：定位、cloak off、抢前台 | 不复位业务状态、不改页面栈、不碰 `Visible` |
| UI 线程（egui `logic()`） | 状态机权威：复位、取数、焦点基准、**隐藏方向的 cloak on**、就绪帧绘制 | 不在唤起关键路径上做任何阻塞动作 |
| 托盘线程（`tray.rs`） | 产生 `Toggle/OpenSettings/Exit` 事件（不变） | 不直接操作窗口可见性（不变） |

> 关键约束：**跨线程共享的 `panel_open` 只允许"隐藏→显示"方向用 CAS 抢跑，隐藏方向用普通写**（v1.1 更正：原写"两侧都 CAS"会把合法的隐藏取消掉，见 §6.4 竞态判断）；且"显示"方向只允许热键线程抢跑，"隐藏"方向只允许 UI 线程执行。这样任意时刻只有一个执行体能改变可见性方向，不会出现"窗口已隐形但状态还是 visible"的中间态。

### 3.3 状态机

| 状态 | `visible` | `cloak` | `panel_open` | `ready_tick` | 说明 |
|---|---|---|---|---|---|
| `Boot` | false | **on** | false | 0 | 进程启动、屏幕外、已 cloak（防任何一像素外泄） |
| `Hidden` | false | on | false | **≠0** | 常驻态；缓冲=就绪帧；每秒 1 帧 early-return |
| `Revealing` | true | **off** | true | ≠0 | 快速路径已揭开，UI 线程即将/正在跑 `show()` 状态复位 |
| `Shown` | true | off | true | ≠0 | 常规可见；有交互；1s 看门狗重绘 |
| `Hiding` | false | on | false | ≠0 | `hide()` 执行中：先 cloak on，再画就绪帧 |
| `RevealingFallback` | true | on（暂） | true | 0 | 罕见：就绪帧无效/尺寸不符 → 走旧闸门，画满一帧再解 cloak（≤600ms） |

非法组合一律视为缺陷：`visible=true && cloak=on && !fallback`、`visible=false && cloak=off`。

---

## 4. 关键时序

### 4.1 唤起（快速路径，常态）

```
用户按 Ctrl+Space
  └─ 热键线程 GetMessageW(WM_HOTKEY)            [0ms]
       ├─ 读 panel_open
       │    ├─ false → CAS false→true 成功：
       │    │    ├─ GetCursorPos → MonitorFromPoint → GetMonitorInfo（工作区）
       │    │    ├─ 目标物理尺寸 = f(逻辑尺寸快照, 目标屏 DPI)
       │    │    ├─ 若 目标尺寸 == ready_frame.size 且 READY_TICK≠0：
       │    │    │    ├─ SetWindowPos(hwnd, 居中目标)              [0–2ms]
       │    │    │    ├─ set_window_cloaked(hwnd, false)          [0ms，合成下一拍]
       │    │    │    └─ activate_window(hwnd)  ← 抢前台（三级降级）
       │    │    └─ 否则（尺寸不符/无就绪帧）：
       │    │         ├─ SetWindowPos + set_window_cloaked(hwnd, true)  ← 保持隐形
       │    │         └─ 置 ready 作废，走 fallback
       │    └─ true → 只发 Toggle（隐藏方向交给 UI 线程）
       └─ 投 FastPresent 事件 → UI 线程
  └─ DWM 下一拍合成                      [≤16ms]  ★ 用户看到完整面板

UI 线程（下一次 logic，最迟 ~115ms，不影响可见性）
  ├─ visible=true, panel_open=true
  ├─ 复位：restart_aggregation / history_nav 清空 / want_focus
  ├─ ensure_cloak_off（幂等）
  ├─ 指针/hover 基准重置（防"输入时鼠标所在行被选中"回归）
  └─ request_repaint
```

### 4.2 关闭（任意路径：Esc / 热键 / 失焦 / 扩展 Hide / Dismiss）

```
hide()
  ├─ native_resize 在途 → hide_pending=true 并 return（保留现有语义）
  ├─ set_window_cloaked(hwnd, true)      ← 第一步就隐形，用户立即看到消失
  ├─ panel_open=false、落盘尺寸、查历史、清菜单、结束捕获
  ├─ visible=false、reset_on_show=true、want_focus=false
  ├─ apply_ready_appearance()            ← 新增：把"下次唤起的样子"提前做
  └─ paint_hide_frame=true、request_repaint
        └─ 本帧 ui()：绘制就绪帧 → present → mark_ready_frame()
             └─ 之后 trim_working_set + 释放图标纹理（原口径不变）
```

> **顺序要点**：先 cloak on 再画就绪帧。若反过来，用户会看到"面板内容瞬间被清空"再消失。

### 4.3 首次启动（v1.1 修订：**不能**改 `with_visible(true)`）

```
创建窗口：保持 with_visible(false) + with_position(OFFSCREEN) + taskbar(false) + transparent
  └─ 第 1 帧 ui()：
        ├─ 捕获 HWND → set_window_cloaked(hwnd, true)      ← 先隐形
        ├─ ShowWindow(hwnd, SW_SHOWNOACTIVATE)（全流程唯一一次 ShowWindow）
        └─ 应用材质 / 底色
  └─ "启动就绪"（聚合 kicked off 之后，见下）：
        ├─ SetWindowPos 到预期尺寸（仍 OFFSCREEN）
        ├─ apply_ready_appearance() + paint_hide_frame=true
        └─ 本帧画就绪帧 → READY_TICK≠0
```

**为什么不用 `with_visible(true)`（v1.1 更正）**：开机自启时窗口以 `WS_VISIBLE` 创建，Windows 会把它当普通顶层窗口走激活流程，**抢走用户当前窗口的焦点**（本应用是常驻后台的启动器，这是严重回归）。正确做法是保持"创建即隐藏"，用一次 `SW_SHOWNOACTIVATE` 只把它变成 OS 可见、不激活。

**为什么这样也安全（已核实）**：winit 的 `Window::is_visible()` 在 Windows **实时查询** `IsWindowVisible(hwnd)`（`winit-0.30.13/src/platform_impl/windows/window.rs`），不是缓存状态；所以绕过 winit 直接调 `ShowWindow` 不会被判定为"仍未显示"。同时 eframe 在窗口隐藏时**照常跑 `ui()`**（真机日志有 `visible=false` 帧），首帧块可正常执行。

- 启动期窗口在 `(-20000,-20000)`，即使 cloak 尚未生效也没有像素外泄；
- 首帧 cloak 后仍会 present（cloak 不阻断交换链），启动期即可把字形图集/纹理建好（原"预热帧"想达成的效果，此处免费）。

**必须新增"启动就绪帧"步骤（v1.1 新增缺口 A2）**：现有代码**没有任何启动期 `hide()` 调用**（`main.rs` 只有一条 `Visible(false)`）。若不补这一步，`READY_TICK` 恒为 0 → **第一次唤起必定走 fallback**，方案的核心收益第一次用不上；且启动窗口尺寸是 viewport 默认值、位置在屏幕外，画出来的"就绪帧"尺寸必然与首次目标不符。因此需要一次显式的"启动 prime"：按（记忆/基准）尺寸定位到屏幕外 → 画就绪帧 → 标记 ready。

### 4.4 回退路径（fallback 闸门，仅在异常时）

触发条件（任一）：`READY_TICK == 0`（无有效就绪帧）、`目标物理尺寸 ≠ ready_frame.size`、`ready_frame.epoch` 过期（见 §6 D6）。

```
热键线程：SetWindowPos + 保持 cloak on + 投 Toggle
UI 线程 show()：
  ├─ cloak 保持 on
  ├─ 发 InnerSize（若需要）+ request_repaint
  ├─ ui() 画满一帧 → 计帧（判据改为"画满"而非"在屏上"，见 §9 冲突 C1）
  └─ 下一帧 logic() 解 cloak（或 600ms 兜底）
```

最坏情况退化为今天的行为（~300ms），**不会更差，也不会白屏**（因为表面从未重建）。

---

## 5. 关键设计决策

### D1 复用 `panel_open` 作为跨线程唯一真相（v1.1 更正：不要新增原子量）

**核对发现**：`panel_open` 现在是个**死变量**——全仓只有 `hide()` 置 `false`（`lifecycle::hide`）和 `logic()` 的可见性自愈块置 `true`（`app::logic` 的 C3 块），**正常 `show()` 从不置 true**。后果：`main` 里那个每秒重绘的自愈看门狗线程**从来没工作过**（"拖拽后面板空白"那条自愈实际处于关闭状态）。

因此不新增 `panel_visible`，而是**修复 `panel_open` 的写入点并复用它**：

- `show()` / 快速路径：`store(true)`（快速路径用 CAS）；
- `hide()`：`store(false)`（普通写，理由见 §6.4 竞态判断）；
- 语义定为"面板是否对用户可见"，与看门狗口径一致（看门狗本来就该在可见时跑）。

> 单一真相原则：两个原子量描述同一个事实，迟早漂移。

（D1 原文中"新增独立 `panel_visible`"作废。）

### D2 热键线程只走"显示"方向，隐藏仍由 UI 线程执行

理由：隐藏要做落盘尺寸、记查询历史、结束热键捕获、销毁右键菜单、跑"就绪帧"绘制——这些全部依赖 UI 状态。若热键线程直接 cloak on，会出现"窗口已隐形但捕获钩子还挂着 / 尺寸没落盘"的中间态。而隐藏方向对延迟不敏感（用户不会因为面板晚 100ms 消失而觉得卡；今天也是这个量级）。

### D3 快速路径的准入条件（缺一不可）

| 条件 | 含义 | 不满足时 |
|---|---|---|
| `READY_TICK ≠ 0` | 缓冲里有已验证的就绪帧 | fallback |
| 目标物理尺寸 == `ready_frame.size` | 不会出现 DWM 拉伸旧内容 | fallback |
| `ready_frame.epoch` 未过期 | 主题/密度/DPI/材质未变 | fallback |
| `set_window_cloaked` 返回 true | DWM 调用成功 | fallback |

四条同时成立才抢跑，否则一律 fallback——**宁慢不脏**。

### D4 "就绪帧"的定义与绘制时机

就绪帧 = **"下一次唤起瞬间用户应该看到的那一帧"**，在 `hide()` 末尾绘制：

- 用户主动隐藏（`reset_on_show=true`）：页面栈回 Root、列表清空、选中归零、滚动跟随恢复 → 空白首页（这是 `show()` 现在的复位语义，**前置到 hide**）；
- 扩展 `Hide`（`reset_on_show=false`）：保留当前查询与页面栈 → 原样绘制；
- 扩展 `Dismiss`：`dismiss()` 已清空页面栈后再 hide → 空白首页。

**为什么必须前置**：复位若仍留在 `show()`，快速路径揭开时缓冲里是"上一次的查询结果"，用户会看到内容跳变。前置后，揭开即"干净首页"，数据到达后再填充（与 Flow Launcher 一致的观感）。

拆分原则：

| 复位内容 | 归属 | 理由 |
|---|---|---|
| 页面栈 `go_home`、`list.reset`、选中、`scroll_follow` | **hide 末尾** | 纯外观，必须体现在就绪帧里 |
| `restart_aggregation`、`recent_cache` 失效 | **show 时** | 需要子进程/IO，不能在隐藏期白跑 |
| 指针/hover 基准、`mouse_hide` 守卫 | show 时（保留现值） | 依赖当帧输入状态 |

### D5 定位在热键线程用 Win32 完成，尺寸快照由 UI 线程提供

- 复用现有纯函数：`cursor_target_work_area` / `physical_window_size` / `centered_position`（`platform/window.rs`，已有单测）。
- 热键线程需要的"逻辑尺寸"由 UI 线程写入 `Arc<AtomicU64>`（高 32 位宽、低 32 位高），写点：`show()`、`hide()`、设置页尺寸变更、密度变更、`panel_size` 落盘后。启动前为 0（= 无快照 → 快速路径不启用）。
- 目标屏 DPI 由 `GetDpiForMonitor(MDT_EFFECTIVE_DPI)` 现取，与现有 `cursor_target_work_area` 同口径。
- 热键线程对窗口的所有 Win32 写操作都用**异步/非阻塞变体**（`SWP_ASYNCWINDOWPOS`、`SetForegroundWindow` 天然异步），不等待 UI 线程。

### D6 就绪帧失效（epoch）

`ReadyFrame { size_px: (u32,u32), epoch: u64 }`。仓库里**没有**现成的"主题版本号"（已核对：`theme.rs` 无可读 rev），因此新增一个专用计数器：

```rust
// app/mod.rs 或 platform 层，与 hotkey 线程共享
static READY_EPOCH: AtomicU64 = AtomicU64::new(1);
```

必须在下列**全部**写点递增（遗漏任一 = 就绪帧可能带着旧主题/旧尺寸被揭开）：

| 写点 | 位置 |
|---|---|
| 主题/配色应用（亮暗、高对比度、着色） | `theme::apply` 的调用点 |
| 密度切换 | 设置页应用 `density` 处 |
| 材质/backdrop 切换 | `refresh_backdrop` |
| 面板尺寸变化 | `ui()` 中 `inner_rect` 与 `showns_size` 的 diff 收口处 / 用户拖拽结束 |
| DPI 变化 | `ScaleFactorChanged` / `ppp` 变化检测 |
| GL 上下文重建 | `Resumed` / 首帧重建路径 |

任一写点递增时同时 `READY_TICK.store(0)`（作废就绪帧，强制下次唤起走 fallback）。

### D7 焦点：cloak off 之后抢前台，三级降级

顺序不可颠倒（cloaked 窗口无法被激活）：

```
1. SetForegroundWindow(hwnd)                       // WM_HOTKEY 刚投递，通常被允许
2. 失败 → AttachThreadInput(fg_tid, our_tid, true)
        → SetForegroundWindow  → AttachThreadInput(..., false)
3. 仍失败 → BringWindowToTop + SetActiveWindow（同线程）
4. 全部失败 → WARN 日志 + 仍保留 UI 线程的 ViewportCommand::Focus 作为下一帧补偿
```

判定用 `GetForegroundWindow() == hwnd` 而非返回值（`SetForegroundWindow` 返回值不可靠）。

### D8 移除 `ViewportCommand::Visible`（但**保留** `with_visible(false)`）

`show()`/`hide()` 不再发 `Visible`；`main.rs` 的**首帧 `Visible(false)` 命令**删除（它本身就是一次 `ShowWindow(SW_HIDE)`），改为"首帧 cloak + 一次性 `SW_SHOWNOACTIVATE`"。

**注意（v1.1 更正）**：`ViewportBuilder::with_visible(false)` **保留不动**。它决定的是"窗口创建时是否 `WS_VISIBLE`"，改成 `true` 会让开机自启时抢焦点（见 §4.3）。二者的区别是：

| 位置 | 作用 | 是否保留 |
|---|---|---|
| `ViewportBuilder::with_visible(false)` | 创建属性：窗口出生即隐藏，不激活、不抢焦点 | **保留** |
| `ctx.send_viewport_cmd(Visible(false))`（首帧） | 运行期命令：又一次 `ShowWindow(SW_HIDE)`，与不变量冲突 | **删除** |
| 首帧 `ShowWindow(SW_SHOWNOACTIVATE)` | 全流程唯一一次"变可见"，不激活 | **新增** |

### D9 保留闸门代码，但降级为 fallback

`show_cloak_pending` 系列字段与 600ms 兜底**保留**，但只在 §4.4 的情形启用；其"在屏上"判据必须替换（见 C1）。理由：极端场景（GPU 复位、跨屏 DPI 变更、启动期抢按热键）仍需一条"先画满再揭开"的安全带。

### D10 隐藏期功耗与"就绪帧保鲜"（v1.1 修订：不能靠 1s 轮询）

**核对的现状**：`request_repaint_after(1s)` 写在 `if self.window.visible { ... }` 分支里（`app::ui`，2026-12-07 前实现），**隐藏期根本没有定时唤醒**——所谓"1s 一帧"并不存在。实测隐藏 15s 的 CPU 增量是 **0.016s**（≈0.1%）。

**更严重的一点**：`ui()` 的隐藏分支只在 `paint_hide_frame` 为真时才绘制，周期性 `request_repaint()` 只会早返回。所以"每秒检测主题变化 → 重画就绪帧"（v1.0 的 D10 与 §7#15）**根本不会发生**，揭开时可能是旧主题/旧密度的画面。

**修订为**：

1. **隐藏期保持零定时唤醒**（与仓库既有"隐藏期间零唤醒"口径一致，也比 1s 轮询更省电）；
2. 新增 `ready_dirty: bool`：
   - 隐藏态下 `ready_dirty=true` → 本帧照常绘制一次面板（等同 `paint_hide_frame` 的效果），画完 `mark_ready_frame()` 并清位；
   - 置位点 = `hide()`、以及 §D6 表里**所有** epoch 写点（主题/密度/材质/DPI/尺寸/GL 重建）；
3. 置位方同时 `ctx.request_repaint()` —— 只在"真的变了"时醒一次，代价是一次 0–1ms 绘制。

> 这样隐藏期平时完全静默（实测基线 0.1%），变外观时才醒一帧，且保证揭开的内容一定是最新外观。

### D11 与既有内存口径共存

`docs/memory-optimization-plan.md §3` 的"隐藏帧画完 → `trim_working_set` + 释放图标纹理"**保持不变**。新方案只是把这一帧从"隐藏当帧"提前到"cloak on 之后、同一帧内"，顺序为：cloak on → 画就绪帧 → present → trim。文件页被换出不影响 DWM 里已有的位图。

### D12 不引入新设置项（除回滚开关）

面向用户的设置页零改动。仅新增内部回滚开关 `DDRUN_LEGACY_HIDE=1`（环境变量，读取一次，不进设置 UI），保留旧路径一个版本。

---

## 6. 逐文件改动清单

### 6.1 `crates/dd-gui/src/main.rs`

| 位置 | 改动 |
|---|---|
| L78–97 `ViewportBuilder` | **保持 `with_visible(false)` 不变**（v1.1 更正：改 `true` 会让开机自启时抢焦点）；保留 `with_transparent / with_decorations(false) / with_taskbar(false) / with_position(OFFSCREEN)` |
| L132–136 首帧 `Visible(false)` | 删除（这条命令本身就是一次 `ShowWindow(SW_HIDE)`，与不变量冲突）；改为在 `PaletteApp::ui()` 首帧块执行 `cloak(true)` + 一次性 `ShowWindow(SW_SHOWNOACTIVATE)` |
| L150–160 看门狗线程 | 逻辑不变；但**必须修复 `panel_open` 的写入点**（见 D1），否则它永不触发 |
| 新增 | 启动 prime 调用点：聚合 kicked off 之后触发一次"就绪帧"（见 6.4 `prime_ready_frame`），保证首次唤起能走快速路径 |

### 6.2 `crates/dd-gui/src/hotkey.rs`

| 位置 | 改动 |
|---|---|
| L426–445 slot 0 分支 | 改为调用注入的 `FastPathHooks`：<br>`if fast::try_reveal() { tx.send(HotkeyEvent::FastPresent); } else { tx.send(HotkeyEvent::Toggle); }` |
| 新增模块 | `hotkey::fast`（或 `platform/present.rs`）：`try_reveal(&FastCtx) -> bool`，内含 D3 四条准入判定 + SetWindowPos + cloak off + activate |
| 事件枚举 | 新增 `HotkeyEvent::FastPresent`（UI 线程据此走"轻量 show"） |
| 非 Windows | `try_reveal` 恒 `false`（走原 Toggle 路径），保持现有跨平台行为 |

> 依赖注入方式：`HotkeyThread::spawn` 增加一个 `Arc<FastCtx>`（含 `hwnd: AtomicIsize`、`panel_open: Arc<AtomicBool>`（复用现有）、`size_snapshot: AtomicU64`、`ready_tick: AtomicU64`、`ready_size: AtomicU64`）。`hwnd` 在首帧捕获后写入。

### 6.3 `crates/dd-gui/src/app/mod.rs`

| 位置 | 改动 |
|---|---|
| `WindowState`（约 L500–560） | 新增：`ready_frame: Option<(u32,u32,u64)>`、`ready_dirty: bool`、`size_snapshot: Arc<AtomicU64>`、`ready_tick: Arc<AtomicU64>`；**复用** `panel_open`（不新增原子量，见 D1）；`show_cloak_*` 保留并注释"仅 fallback 使用" |
| `PaletteApp::new` | 装配上述 Arc，并把同一批 Arc 交给热键线程（`panel_open` 的 clone 已在，直接复用） |
| `logic()` L979–1004 **可见性自愈块** | **删除**（判据在新模型下恒真，会误判为脱钩并强行 `visible=true`，见 C3）；替代为"`cloaked` 读回校验失败 → 告警 + 重新 cloak" |
| `logic()` L1005–1030 闸门解扣块 | 保留；判据去掉 `is_window_visible`，改为 `painted >= N || forced`；补 `ready_frame` 登记 |
| `logic()` 新增 `poll_fast_present()` | 处理 `HotkeyEvent::FastPresent`：置 `visible=true`/`panel_open=true`，复位取数，`want_focus`，重置指针基准；**不碰 cloak、不发 InnerSize/OuterPosition** |
| `ui()` 首帧块 | 新增：捕获 HWND 后 `cloak(true)` + 一次性 `ShowWindow(SW_SHOWNOACTIVATE)` |
| `ui()` 隐藏分支 | 早返回条件从 `!paint_hide_frame` 改为 `!paint_hide_frame && !ready_dirty`（D10 保鲜） |
| `ui()` 末尾 | 有绘制时登记 `ready_frame/ready_tick`；闸门计帧判据调整（同 C1）；仅在 fallback 时 `request_repaint` |
| 新增 `prime_ready_frame()` | 启动期一次性：定位到屏幕外预期尺寸 → `apply_ready_appearance` → `ready_dirty=true` → `request_repaint`（补 A2 缺口） |

### 6.4 `crates/dd-gui/src/app/lifecycle.rs`

| 位置 | 改动 |
|---|---|
| `show()` L19–131 | 重写呈现部分（**v1.1 补充两条硬规则**）：<br>· 删除 `Visible(true)`、`show_cloak_pending=true`、无条件 `cloak on`；<br>· 改为 `ensure_cloak_off()`；若 `!fast_path_done` → fallback（`center_on_cursor` + `InnerSize` + 闸门）；<br>· **规则一**：快速路径已定位且尺寸匹配时，`OuterPosition` 与 `InnerSize` **都不能再发**——重复 `InnerSize` 会触发一次真实 resize（GL FBO 重建，存在 1 帧黑），这是 v1.0 漏写的；<br>· **规则二**：复位的"外观"部分在此只做**幂等确认**（正常情况下 hide 已做完，见 D4）；<br>· 保留"数据"部分（`restart_aggregation`）、指针基准、`mouse_hide`；<br>· `panel_open.store(true)`（修复 D1 的死写点） |
| `hide()` L133–188 | 重写：`set_window_cloaked(true)`（**无条件执行，不做 CAS**——见下方"竞态判断"）；删除末尾 `Visible(false)`；`panel_open.store(false)`；`apply_ready_appearance()` + `ready_dirty=true` + `request_repaint` |
| `dismiss()` | 不变（内部调 hide） |

> **竞态判断（v1.1 修正，曾想给 `hide()` 加 CAS，结论是不加）**：`hide()` 来自 UI 线程、是用户意图（Esc/失焦/托盘/扩展）的直接结果，无条件执行才符合"最后一次操作生效"。给 `hide()` 加 "CAS 失败就放弃" 反而会在"按热键揭开的同时 UI 线程正在处理一个更早的 Esc"这类交错里把面板留在屏幕上。**CAS 只放在热键线程的"隐藏→显示"方向**（`false→true` 唯一赢家），`hide()` 里用普通 `store(false)`。
| 新增 `apply_ready_appearance()` | 抽出的"外观复位"：`go_home` / `list.reset` / `scroll_follow` / 清 `ctx_menu` / 结束捕获（后者已在 hide 中） |
| 新增 `mark_ready_frame()` | 在 `ui()` 绘制完成后调用：写 `ready_frame`、`ready_tick` |
| `handle_focus_loss()` L489–515 | 语义不变（`!visible` 早返回仍成立）；补一条：cloak 期间 `focused` 恒 false，靠 `visible` 守卫已足够，无需改判据 |
| 测试 `show_cloaks_window_until_sized_frame_painted` | 改名为 fallback 语义测试；新增快速路径测试（见 §10.1） |

### 6.5 `crates/dd-gui/src/platform/dwm.rs`

| 改动 | 说明 |
|---|---|
| `set_window_cloaked` | 保持签名不变 |
| 新增 `get_window_cloaked(hwnd) -> Option<bool>` | 用 `DwmGetWindowAttribute(DWMWA_CLOAK)` 读回。**该读回属于非官方文档化行为**（设置是有文档的，读取未文档化但 Win10/11 实测可用）——实现时先做一次自检：设 on 读回 true、设 off 读回 false；自检失败则返回 `None`，上层把校验降级为"不校验"（仍能用，只是少一层保险） |
| 新增 `set_window_cloaked_verified(hwnd, want) -> bool` | 设置后读回校验；读回不可用（`None`）时按 `SetWindowAttribute` 的返回值判定 |
| 新增 `activate_window(hwnd) -> bool` | D7 的三级降级；含 `GetForegroundWindow` 判定 |
| 非 Windows | 对应 stub 返回 `false` / `None` |

### 6.6 `crates/dd-gui/src/platform/window.rs`

| 改动 | 说明 |
|---|---|
| 抽出 `pub(crate) fn target_rect(cursor: (i32,i32), logical: (f32,f32), fallback_ppp: f32) -> Option<(i32,i32,i32,i32)>` | 纯函数：光标点 → 工作区 → DPI → 物理尺寸 → 居中坐标；**现有 `center_on_cursor` 改为调用它**，保证热键线程与 UI 线程同一口径 |
| 新增 `place_window(hwnd: isize, rect: (i32,i32,i32,i32))` | `SetWindowPos(SWP_NOACTIVATE_SWP_NOZORDER_SWP_ASYNCWINDOWPOS)`。**必须带 `SWP_ASYNCWINDOWPOS`**：调用方是热键线程、窗口归 UI 线程所有，同步 SetWindowPos 在 UI 线程处于原生模态循环（拖拽/缩放）时会跨线程阻塞，异步标志让系统排队而不卡死调用方 |
| 新增 `pub fn cursor_point() -> Option<(i32,i32)>` | 给热键线程用（现有 `cursor_target_work_area` 内部已有同样调用，抽出复用） |
| 单测 | `target_rect` 与现有 `p1_17_*` / `centered_position` 用例对齐，补混合 DPI 用例 |

### 6.7 `crates/dd-gui/src/settings.rs`

无改动（D12）。

### 6.8 文档

| 文件 | 改动 |
|---|---|
| `docs/cloak-launcher-2026-12-07.md` | 本文件 |
| 白帧根因文档（未建） | 原计划另行建一份面板闪白根因文档并追加「§终局：cloak 常驻取代 ShowWindow」、说明闸门降级为 fallback；该文档最终未创建，白帧物理根因已由本文 §1 承接 |
| `docs/memory-optimization-plan.md §3` | 追加一行：隐藏帧绘制时机改为"cloak on 之后同帧"，口径不变 |
| `README`/版本表 | 0.4.x 条目补一条行为变更 |

### 6.9 探针脚本（入库）

`tools/probes/`（从 `%TEMP%` 收编）：`WakeProbe.cs`、`ComboProbe.cs`、`KeySend2.cs`、`darkbg.ps1`、`measure-show.ps1`。理由：V1–V3 是长期指标，必须可复现。

---

## 7. 故障与边界矩阵

| # | 场景 | 现象风险 | 处理 |
|---|---|---|---|
| 1 | 启动期用户抢按热键（就绪帧尚未生成） | `READY_TICK=0` → 快速路径拒绝 | 走 fallback，正常显示（~300ms，无白屏） |
| 2 | 跨屏唤起且目标屏工作区更小（尺寸 clamp 变化） | DWM 拉伸旧内容一帧 | 尺寸不符 → fallback（D3 第二条） |
| 3 | 唤起瞬间光标恰好移出面板 | 面板定位到"按下那一刻"的屏 | 以 `WM_HOTKEY` 到达时的光标为准，可接受（与今天一致） |
| 4 | `SetForegroundWindow` 被前台锁拒绝 | 面板可见但无键盘焦点，打字进别的窗口 | D7 三级降级 + WARN；UI 线程下一帧 `Focus` 补偿 |
| 5 | 热键连按（双击） | 两个 WM_HOTKEY 排队 | 第二次读 `panel_open=true` → 走 UI 线程 hide，正常切换 |
| 6 | 热键捕获态按当前组合键 | 期望：不隐藏、落候选 | 捕获期 `panel_open` 必为 true → 隐藏方向 → 现有守卫忽略 → 正确 |
| 7 | 托盘点击夺焦触发失焦隐藏 + Toggle 竞态 | 闪黑又展示 | 现有 `tray_click_flag` + `hidden_by_recent_focus_loss` 逻辑不变 |
| 8 | 原生拖拽/缩放模态循环中 hide | 旧实现在 SW_HIDE 被忽略 | 新实现 cloak 不受模态循环影响；跨线程 `SetWindowPos` 一律带 `SWP_ASYNCWINDOWPOS`，避免卡在模态循环上 |
| 9 | GL 上下文丢失 / 驱动重置 | 缓冲变黑 | `Resumed`/`ContextLost` → `READY_TICK=0` → 下次唤起走 fallback |
| 10 | 显示器热插拔、DPI 变更 | 就绪帧尺寸过期 | `ScaleFactorChanged`/`Resized` → `READY_TICK=0` |
| 11 | 锁屏/解锁、RDP 重连 | DWM 表面可能失效 | 同 #9；解锁后首次唤起走 fallback |
| 12 | DWM 被禁用（极老系统/特殊策略） | cloak 无效，窗口常驻可见 | 启动时校验：`set_window_cloaked(true)` 后读回失败 → 记 WARN 并**回退 `DDRUN_LEGACY_HIDE` 等价路径**（`Visible(false)` 老逻辑） |
| 13 | 独占全屏游戏 | cloak 窗口不参与合成 | 无影响（已验证旧版 `visible=false` 亦无影响） |
| 14 | 截图/录屏工具 | 会不会拍到常驻窗口 | cloak 窗口不参与合成，不会被拍到；启动期在屏幕外，双保险 |
| 15 | 隐藏期系统深浅色切换 / 改密度 / 改主题 | 就绪帧外观过期 | 置 `ready_dirty` + `request_repaint`（D10）；**不能**依赖轮询 |
| 16 | 隐藏期扩展推送 `items_changed` | 就绪帧内容过期 | 不影响可见性；唤起后 `restart_aggregation` 刷新（≤115ms） |
| 17 | 进程被强杀 | 无残留（窗口随进程销毁） | — |
| 18 | 多虚拟桌面 | 窗口属于创建它的桌面，切桌面不跟随 | 与今天一致 |
| 19 | 高对比度模式切换 | 主题 rev 变化 → 就绪帧重建 | 现有 `hc_poll_at` 1s 轮询已覆盖 |
| 20 | 隐藏期 CPU 被看门狗唤醒 | 1s 一次 `request_repaint` | 看门狗只在 `panel_open=true`（真正可见）时触发 |
| **21** | **Win+D / 系统最小化**（`IsIconic(hwnd)=true`） | 最小化会销毁重定向表面 → 缓冲丢失，揭开时空白 | 每秒或在 `logic()` 中检测 `IsIconic`：为真则 `ShowWindow(SW_RESTORE)` + `SetWindowPos`（异步）+ 置 `READY_TICK=0`，本次唤起走 fallback。**这一条是新方案引入的新风险**（旧方案窗口本就隐藏，不受最小化影响） |
| **22** | 进程启动时被系统"启动延迟"挂起后恢复 | 就绪帧可能是挂起前的 | 同 #21 口径：`Resumed` 事件置 `ready_dirty` |

---

## 8. 与既有实现的冲突核对（必须一并处理）

| 编号 | 冲突点 | 现状 | 新模型下 | 处置 |
|---|---|---|---|---|
| **C1** | `ui()` 闸门"在屏上"判据 | `is_window_visible(hwnd)` 用于排除 `ShowWindow` 前的旧表面帧 | 窗口**恒在屏上**，该判据恒真 → 统计失真（但只影响 fallback 路径） | 改为"画满目标尺寸的帧数"；fallback 时额外要求 `cloaked==true` 时才计数 |
| **C2** | `show()` 无条件 `cloak on` + 闸门 | 每次唤起先隐形再等帧 | 与新模型第一原则冲突（会导致每次唤起都白等一帧） | 挪进 fallback 分支，由 D3 准入决定是否执行 |
| **C3** | `logic()` 可见性自愈块（L979–1004） | `!visible && is_window_visible()` 持续 500ms → 判定为"模态循环内 hide 被忽略"并强行恢复 | 新模型下 `visible=false && is_window_visible()==true` **是常态** → 500ms 后必然误触发，把面板强行拉成 visible（`panel_open=true`），导致隐藏失效 | **删除该块**；替代：`cloaked` 读回校验（每秒一次）失败时告警 + 重新 cloak |
| **C4** | `hide()` 中"撤销在途闸门" | 隐藏时 `cloak off` | 新模型隐藏即 `cloak on`，该分支语义反了 | 删除，改为 `cloak on` + 清 `show_cloak_pending` |
| **C5** | `main.rs` 首帧 `Visible(false)` 双保险 | 防 `with_visible` 不生效 | 不再需要（改为 cloak） | 删除，改 cloak |
| **C6** | 看门狗线程注释"隐藏期间零唤醒" | 依赖 `panel_open=false` | 仍成立（看门狗只看 `panel_open`） | 注释更新 |
| **C7** | `docs/memory-optimization-plan.md §3` 隐藏帧语义 | "隐藏当帧画一次再 trim" | 仍画一次，只是发生在 cloak 之后 | 口径不变，补一句时序说明 |
| **C8** | 托盘 `hidden_by_recent_focus_loss` | 依赖失焦路径 | 不失焦也能 cloak on，逻辑仍自洽 | 不改 |
| **C9** | `e2e_report()` 记账 | 以 `visible` 帧为口径 | 语义不变 | 复核后确认无需改 |

---

## 9. 测试计划

### 9.1 单元测试（新增，需在 P0 落地）

| 用例 | 断言 |
|---|---|
| `fast_path_requires_ready_frame` | `READY_TICK=0` → `try_reveal` 返回 false |
| `fast_path_rejects_size_mismatch` | 目标尺寸 ≠ ready 尺寸 → false |
| `fast_path_rejects_stale_epoch` | epoch 变化 → false |
| `hide_cloaks_before_painting_ready_frame` | 指令序列：cloak(on) 先于 paint |
| `show_does_not_recloak_after_fast_present` | 快速路径后 `show_cloak_pending == false` |
| `appearance_reset_is_idempotent` | `apply_ready_appearance` 连续两次调用无状态差异 |
| `target_rect_mixed_dpi` | 与现有 `p1_17` 口径一致（含负坐标屏） |
| `visible_atomic_cas_single_winner` | 两线程并发 CAS，只有一个拿到 false→true |

### 9.2 真机探针（每次发版必跑）

| 脚本 | 指标 | 通过线 |
|---|---|---|
| **`measure-show.ps1`**（屏幕采样，不看日志） | keydown → 面板区域出现真实内容 | 屏幕侧 ≤ 1 个抓屏周期（27–31ms）且首帧即完整内容；应用侧 handoff ≤ 3ms（读日志 `快速路径命中 … 耗时=`） |
| `measure-show.ps1 -Rounds 6` 同脚本的 `Foreground / Rect / Colors` 列 | 每轮是否拿到前台、位置是否一致、有无纯色帧 | 全部 `dd-run`、矩形一致、`Colors ≥ 10` |
| 自定义 CPU 采样 | 隐藏 60s CPU 增量 | < 0.05s（release 稳态实测 0.000s；warm 驱逐期 0.13–0.19s，原因见 §17.3） |
| `p3-curves.ps1` | P3 单次采样：V1（应用侧/屏幕侧）+ V3（白帧）+ V4（CPU·内存）落一行 CSV | 供连续多天累计成曲线；采样对象须是 release 构建 |
| 自定义内存采样 | 工作集/私有提交 | 增量 ≤ 8MB（基线私有 107MB，实测持平） |

> V1 必须用屏幕采样脚本：新模型的呈现在 UI 线程之外完成，任何"以日志时间戳为锚"的度量都会测错对象。

### 9.3 功能回归清单（12 项）

1. 冷启动不闪退、托盘出现；
2. 热键唤起/隐藏 5 连；
3. `Ctrl+,` 设置页进出（含隐藏后重开仍在设置页的旧行为复核——注意 `reset_on_show` 语义）；
4. 失焦自动隐藏、Esc 隐藏；
5. 拖拽缩放后内容不空白（旧缺陷回归）；
6. 托盘左键 toggle、右键菜单三项（设置/显示隐藏/退出）；
7. 扩展 `Hide` 保留态 / `Dismiss` 清空态（用 `dd-ext-sample.exe` 触发）；
8. 多显示器：光标在副屏唤起，面板在副屏居中；
9. 混合 DPI：150% 屏与 100% 屏间来回唤起，尺寸不溢出工作区；
10. 输入法/中文输入正常（cloak 不打断 IME 焦点）；
11. 隐藏期无托盘闪烁、无窗口出现在 Alt-Tab；
12. 退出后进程与 `dd-ext-search` 全部结束。

---

## 10. 分期实施

| 阶段 | 内容 | 交付判据 | 工作量 |
|---|---|---|---|
| **P0 骨架**（必须一次做完，否则中间态有缺陷） | 常驻化：保持 `with_visible(false)` + 首帧一次性 `SW_SHOWNOACTIVATE`、删运行期 `Visible`、`hide()` 改 cloak、`show()` 改幂等、删除 C3 自愈块、就绪帧绘制、`apply_ready_appearance` 前置、闸门降级 fallback | V3（0 白帧）+ V6（12 项）通过；V1 仍在 ~300ms（此时无快速路径） | 3–4h |
| **P1 快速路径** | `FastCtx` 注入、`try_reveal`、`FastPresent` 事件、尺寸快照、`activate_window` 三级降级、`target_rect` 抽函数 | **V1/V2 达标**；V3 仍 0；fallback 触发率 < 5% | 2–3h |
| **P2 收尾** | 删死代码（`Visible` 相关、`hide_desync_since`、C4 分支）、`DDRUN_LEGACY_HIDE` 回滚开关、探针脚本入库、文档、超时/日志清理 | 482+ 测试全绿、文档齐、出包 —— **已达成，见 §17** | 2h |
| **P3 观察** | 真机连续 3 天日常使用，采 V1/V3/V4 曲线 | 无回归再收尾 | — |

> 重要：**P0 不能拆半交付**。只做"hide 改 cloak"而保留 `show()` 的 `cloak on` 会导致每次唤起多等一帧（比现在略好但没有质变）；只做快速路径而没有就绪帧前置会看到旧内容跳变。

---

## 11. 回滚方案

| 层级 | 手段 | 生效范围 |
|---|---|---|
| 运行时 | `DDRUN_LEGACY_HIDE=1` → 走旧 `Visible(true/false)` 路径（代码保留至下一个大版本） | 单进程，无需重装 |
| 发布级 | 回退到 `1d2b165`（当前已交付版本）的构建产物 | 全体 |
| 数据级 | 无 schema 变更、无 `settings.json` 变更 | — |

回滚开关只在 `main.rs` 读取一次，`PaletteApp::new` 装配时二选一；两条路径共享 `hide()/show()` 的业务部分，仅呈现部分不同。

---

## 12. 风险登记

| 风险 | 概率 | 影响 | 缓解 |
|---|---|---|---|
| 某些 GPU/驱动下 cloaked 窗口 present 被 vsync 阻塞，隐藏期帧率异常 | 低 | 隐藏期耗电/卡顿 | 采 V4；若 present 耗时 > 50ms，改为隐藏期 `request_repaint_after(5s)` 或关闭 vsync |
| `SetForegroundWindow` 在部分环境被拒 | 中 | 唤起后无键盘焦点 | D7 三级降级 + WARN 计数（可在日志统计发生率） |
| 常驻窗口被第三方工具（录屏/无障碍）枚举到 | 低 | 观感/隐私 | cloak + tool window + 屏幕外启动；加说明文档 |
| 就绪帧在极端情况下仍是旧内容（数据在隐藏期变化） | 中 | 唤起瞬间 100ms 内看到旧列表 | 已用"外观复位前置"把可见差异压到"空白→填充"，属预期行为 |
| P0 中途交付导致"多等一帧"的中间态 | 中 | 短暂体验下降 | 严格按阶段出包，P0 内部不拆包 |
| `panel_open` 与 `window.visible` 漂移 | 中 | 热键方向判断错误 | 修复 `panel_open` 写入点（D1）；`logic()` 每帧末尾一致性断言（debug panic / release WARN） |
| 系统最小化（Win+D）销毁表面 | 中 | 揭开空白 | §7 #21：`IsIconic` 检测 + `SW_RESTORE` + `READY_TICK=0` 走 fallback |

---

## 13. 附：为什么这一版能"无漏洞"

1. **物理层**：不存在表面重建 → 白帧无发生条件（不是"检测并修补"，而是"没有这个状态"）；
2. **并发层**：可见性方向单一写者（显示=热键线程 CAS，隐藏=UI 线程无条件执行），交错有确定结果（§6.4 竞态判断）；
3. **状态层**：`cloak` 与 `visible` 的非法组合在 `logic()` 每帧末尾断言（debug 直接暴露）；
4. **降级层**：任一准入条件不满足 → fallback 到经过验证的旧闸门路径，最坏等于今天；
5. **可观测层**：`ready_tick`、fallback 次数、`activate_window` 失败次数、隐藏期 CPU 四项指标都有日志位，问题可定位；
6. **可回滚**：环境变量一条即可退回旧实现，不需要重新打包。

---

## 14. 核对修订记录（v1.1，2026-12-07）

本节记录对 v1.0 的**逐条代码核对结果**：哪些改动确有必要、哪些是错的、哪些是漏的。核对基准 = `main@15367aa`。

### 14.1 核对后判定"确有必要"（原方案结论不变）

| 项 | 核对证据 |
|---|---|
| C1 闸门 `is_window_visible` 判据失效 | `platform::dwm::is_window_visible`（P2 已删除）实现为 `IsWindowVisible`；cloak 不改变该返回值 → 恒真 |
| C3 可见性自愈块必删 | `app::logic` 的 C3 自愈块（P2 已删）：`!visible && IsWindowVisible` 持续 500ms 即强行 `visible=true` → 新模型下必然误触发 |
| C4 `hide()` 撤销闸门方向反了 | `lifecycle::hide`（2026-12-07 前实现）：隐藏时做的是 `cloak(false)` |
| D4 复位前置可行 | `show()` 的复位块整个包在 `if self.window.reset_on_show` 内，可整体搬到 hide；`WindowState::reset_on_show` 初值 `true` |
| 瓶颈在唤醒链路 | 独立探针：系统投递热键 Δ=0ms（4/4）；日志：`ui()` 绘制 0–1ms；隐藏 15s CPU 0.016s |
| cloak 不阻断出帧 | 现有闸门靠"cloak 期间 present 真实内容"工作，是活证据 |

### 14.2 核对后判定"原方案有错"（已在上文更正）

| 编号 | 错误 | 更正 |
|---|---|---|
| A1 | §4.3/§6.1/§D8 主张 `with_visible(true)` | 会抢焦点（自启场景）。改为：保持 `with_visible(false)` + 首帧一次性 `ShowWindow(SW_SHOWNOACTIVATE)`。依据：winit `is_visible()` 是实时 `IsWindowVisible` 查询，绕过 winit 直接 show 不会脱钩 |
| A2 | §4.3 "初始化完成后 hide()（现有行为）" | **不存在这步**（`main.rs` 只有一条 `Visible(false)`，无任何 `hide()` 调用）。必须新增启动 prime，否则首次唤起永远 fallback |
| A3 | §D1 新增 `panel_visible` 原子量 | `panel_open` 本就是死变量（只被自愈块置 true），应修复其写入点并复用，而不是造第二个真相 |
| A4 | §D10/§7#15 "1s 一帧检测主题变化" | ①`request_repaint_after(1s)` 在 `if visible` 分支内，隐藏期根本没有定时帧；②`ui()` 隐藏分支只有 `paint_hide_frame` 为真才绘制。改为 `ready_dirty` + 变更方主动约帧 |
| A5 | §6.4 只写了"位置只在 fallback 发" | 漏了 `InnerSize`：重复下发会触发真实 resize（GL FBO 重建，可能 1 帧黑）。补"快速路径下两者都不发" |
| A6 | §9.2 用 `measure-show.ps1` 验 V1 | 该脚本以日志 `show()` 为锚，新模型下 `show()` 不再是呈现时刻。V1 改用屏幕采样 `WakeProbe`，脚本锚点改 `FastPresent` |

### 14.3 核对后新增的缺口（v1.0 没有）

| 编号 | 缺口 | 处置 |
|---|---|---|
| N1 | `hide()` 加 CAS 反而会取消合法的隐藏 | 不加：`hide()` 无条件执行；CAS 只在热键线程"隐藏→显示"方向（§6.4 竞态判断） |
| N2 | Win+D / 系统最小化会销毁表面 | §7 #21：`IsIconic` 检测 + `SW_RESTORE` + 失效就绪帧 |
| N3 | 启动 prime 需要先把窗口设成"预期尺寸" | §4.3：屏幕外按记忆/基准尺寸定位后再画就绪帧，否则尺寸必然不符 |
| N4 | 隐藏期潜在外观变更（主题/密度）无入口 | §D6 写点表 + `ready_dirty`（A4 的落地形态） |

### 14.4 核对后维持"不做"的项

| 项 | 理由 |
|---|---|
| 把 `hide()` 也做成快速路径（热键线程直接 cloak on） | 隐藏需落盘尺寸、记历史、结束捕获、销毁菜单，跨线程做会留下半完成状态 |
| 读回 `DWMWA_CLOAK` 作为硬依赖 | 非文档化行为；自检失败即降级为不校验 |
| 引入第二个可见性原子量 | 见 A3 |

## 15. P0 实施记录（2026-12-07）

> 状态：**P0 骨架 + P1 快速路径 + P2 收尾均已落地并通过质量门禁**；P2 记录见 §17，遗留观察见 §17.4。

### 15.1 落地内容

| 模块 | 改动 | 对照方案 |
|---|---|---|
| `platform/dwm.rs` | 新增 `get_window_cloaked` / `set_window_cloaked_verified` / `show_without_activate` / `is_window_iconic` / `restore_iconic_window` / `foreground_window` / `restore_foreground_if_ours`；删除 `is_window_visible`（C1 后无调用点） | §6.5、§7 #12/#21 |
| `app/mod.rs` `WindowState` | 新增 `cloak_supported` / `cloaked` / `cloak_readback_ok` / `shown_once` / `ready_frame` / `ready_dirty` / `keep_state_on_next_show` / `foreground_before_show` / `cloak_check_at`；删除 `hide_desync_since` | D3/D4/D9/D10 |
| `app/mod.rs` `ui()` | 首帧：`set_window_cloaked(true)` → 探测 cloak → `SW_SHOWNOACTIVATE`（全流程唯一显形调用）→ `refresh_backdrop`；隐藏分支改为按 `paint_hide_frame || ready_dirty` 绘制并登记就绪帧，收尾帧才做图标释放 + 工作集修剪；闸门计数改为「画满目标尺寸 ∧ 闸门仍持 cloak」 | §4.3、§6.3、C1 |
| `app/mod.rs` `logic()` | 删除 C3 自愈块；1Hz cloak 读回校验（`verify_cloak_state`）；`IsIconic` 检测（可见态走完整 `hide()`）→ 非激活恢复 + 重新 cloak + 就绪帧作废；闸门解开后补发 `Focus`（D7 顺序） | C3、D6、D7、#21 |
| `app/lifecycle.rs` `show()` | 移除运行期 `Visible(true)`；进入即处理「隐藏期被 Win+D 最小化」；fallback 下保持 cloak on + 挂闸门；`panel_open=true`；记录 `foreground_before_show` | C4/D1/§4.2 |
| `app/lifecycle.rs` `hide()` | 先 cloak on → 归还前台 → `panel_open=false` → 外观复位前置（`apply_ready_appearance`，扩展 `Hide` 跳过）→ 预约就绪帧 + `request_repaint`；删除 `Visible(false)`（cloak 不可用时保留） | C4/D1/D4/D10 |
| `app/lifecycle.rs` 新增 | `hide_keep_state` 先置旗标；`apply_ready_appearance` / `mark_ready_frame` / `prime_ready_frame` / `set_cloaked` / `verify_cloak_state` | D4、A2 |
| `main.rs` | 删除创建期 `Visible(false)`；启动聚合后调用 `prime_ready_frame`（按光标屏工作区定尺寸，窗口仍在屏幕外） | A1/A2/N3 |

### 15.2 与方案的偏差（均为实测/安全驱动）

| 项 | 方案原文 | 实施 | 原因 |
|---|---|---|---|
| 恢复最小化 | `ShowWindow(SW_RESTORE)` | `ShowWindow(SW_SHOWNOACTIVATE)` | `SW_RESTORE` **会激活窗口**：隐藏态被 Win+D 最小化后恢复会抢前台。`SW_SHOWNOACTIVATE` 同样还原位置但不激活（cloak 仍 on，用户不可见） |
| 焦点归还 | 未写 | `hide()` 内 `restore_foreground_if_ours` | cloak 取代 `SW_HIDE` 后，`SW_HIDE` 原本「把前台还给上个窗口」的副作用消失；不补这一步，按 Esc 后键盘输入会落进隐形面板。只在「当前前台仍是本窗口」时归还，失焦隐藏路径不抢回 |
| 焦点获取 | D7 明确 cloak off 后 | `show()` 仍发一次（backward compatible），闸门解开后**再补一次** | P0 的 cloak off 在 `logic()` 发生，`show()` 时的 `Focus` 落在 cloaked 窗口上可能无效；补发保证 P0 面板可用 |
| 启动 prime 尺寸 | 记忆/基准尺寸 | 记忆/基准 **按光标屏工作区 clamp**；并加 1 次补画配额 | 就绪帧尺寸必须等于首次唤起目标，否则快速路径（P1）必拒。实测 InnerSize 帧末才生效，首帧登记 650×440；补画后第二帧登记 650×532（1080p） |
| cloak 读回 | 作为保险 | 本机 `DwmGetWindowAttribute(DWMWA_CLOAK)` 返回 `E_INVALIDARG` → 自动降级为不校验，`DwmSetWindowAttribute` 仍成功 | 读回属非文档化行为；不做硬依赖（§14.4） |

### 15.3 验证

- `cargo test -p dd-gui --lib`：**484 passed / 0 failed / 18 ignored**（新增 4 条：闸门挂起与 `panel_open` 写入、隐藏清闸门、复位前置、扩展 `Hide` 保留态）。
- `cargo fmt --all -- --check` 零差异；`cargo clippy -p dd-gui --all-targets -- -D warnings` 零告警。
- 真机启动探测（停掉已安装实例后运行新构建 6s）：
  - 面板窗口 `class='Window Class'`、`IsWindowVisible=1`、矩形 `(-20000,-20000)-(-19350,-19560)`（仍在屏幕外）、`fg=False`（**未抢焦点**）；
  - 日志：`启动 prime：预约就绪帧 650×532` → 首帧登记 650×440（InnerSize 尚未生效）→ 补画帧登记 650×532，与窗口 650×532 / 首次唤起目标一致；
  - `DWMWA_CLOAK` 读回 `hr=0x80070057` → `cloak 读回不可用 → 关闭读回校验（功能不受影响）`，`DwmSetWindowAttribute` 无失败日志；
  - 已安装 `dd-run-0.4.0.exe` 在探测后立即重启，用户实例恢复运行。
- **未做**：V1（唤起时延）/V3（白闪采样）/V6（任务栏预览）真机走查需 P1 完成后按 §9 执行；P0 阶段每次唤起的时延仍是「两帧 + 闸门」，与旧实现同量级。

### 15.4 下一项

P1「热键线程快速路径」：`WakeRequest`/`FastPresent` 协议、`READY_EPOCH`/`READY_SIZE` 原子量、`target_rect`/`place_window`/`activate_window`、`hide` 的 CAS 与 dispose 生命周期、`FastPresent` 消费点。切入前先按 §9 建立 `WakeProbe` 基线。

**P1 必须先解决的就绪帧失效点（本机 P0 实测暴露）**：eframe 每帧先 clear + present 再跑 `ui()`，隐藏期任何被唤醒的帧（聚合 tick / warm 回收 tick）在 `ui()` 早返回时也会 present 一张空表面；若帧缓冲是双缓冲，另一张缓冲上的「就绪帧」随时可能被换出。P1 的快速路径不能只看 `READY_TICK`，需要在「隐藏期出现任何 present」时把就绪帧作废（或在隐藏帧里重画就绪帧），否则会揭开一张空/半空表面。

## 16. P1 实施记录：热键线程快速路径（2026-12-07）

> 目标：唤起从「fallback 闸门两帧」降到 **≤20ms 可见**，且仍无白帧。实现口径：**呈现由热键线程完成，业务状态复位由 UI 线程完成**，两条线程只通过原子量交接。

### 16.1 落地内容

| 模块 | 改动 | 对照方案 |
|---|---|---|
| `fast_path.rs`（新） | `FastCtx`（`hwnd` / `panel_open` / `size_snapshot` / `ready_tick` / `ready_size` / `ready_epoch` / `cloak_ok` / `prev_foreground` / 三个诊断计数）、`READY_EPOCH` + `bump/ready_epoch()`、`try_reveal()`（CAS + 准入 + 定位 + cloak off + 抢前台）、`PLACE_BUDGET_MS = 3`；6 条单测（尺寸打包、无就绪帧、代号过期、CAS 已开、发布/作废、前台值一次性取走） | §4.1、§6.2、D1/D3–D7 |
| `platform/dwm.rs` | 新增 `activate_window`：`SetForegroundWindow` → `AttachThreadInput`（前台线程无响应则跳过，避免挂死热键线程）→ `BringWindowToTop + SetActiveWindow`；判定一律 `GetForegroundWindow() == hwnd` | D7 |
| `platform/window.rs` | 抽 `TargetWorkArea` / `rect_at_area`；新增 `target_rect`（光标屏居中，热键线程与 UI 线程同一纯函数）、`cursor_point`、`place_window`（必带 `SWP_ASYNCWINDOWPOS`）、`place_window_verified`、`window_rect` | §6.6、D5 |
| `hotkey.rs` | `HotkeyEvent::FastPresent`；`spawn/message_loop` 注入 `Arc<FastCtx>`；slot 0 分支 `try_reveal() ? FastPresent : Toggle` | §6.4、D1 |
| `app/mod.rs` | `WindowState.fast` / `appearance_fp`；首帧 `publish_window(hwnd, cloak_ok)`；隐藏分支**每帧重画就绪帧**（取消早返回，见 §16.2）；`sync_appearance_epoch`（外观指纹 → 递增代号 + 作废 + 预约重画） | D3/D4/D6 |
| `app/lifecycle.rs` | `mark_ready_frame` 内 `publish_ready`；`show()` / `hide()` / `prime_ready_frame` 内 `publish_size_snapshot`；`hide()` 开头 `invalidate_ready`；新增 `fast_show()` / `ensure_cloak_off()` / `reset_pointer_baseline()`；`poll_hotkey` 的 `FastPresent` 分支与 `Toggle` 方向判定 | §4.1、D3、§6.4 |
| `main.rs` | `FastCtx::new(panel_open)` 提前到热键线程 spawn 之前，同时注入 `HotkeyThread::spawn` 与 `PaletteApp::new` | §6.3 |

### 16.2 与方案的偏差（均为实测驱动）

| 项 | 方案原文 | 实施 | 原因 |
|---|---|---|---|
| 隐藏期绘制 | 「隐藏期零绘制，早返回」 | **每个被唤醒的隐藏帧都重画就绪帧**，画完立即清 `icon_cache`；`trim_working_set` 仍只在 `hide()` 收尾帧 | eframe 每帧先 clear+present 再跑 `ui()`：早返回会把 DWM 里的就绪帧换成空表面（P0 已实测），且 15s warm tick 会周期性毁掉它 → 快速路径永久失效。不新增唤醒源，只多 1ms 级绘制 |
| 窗口定位 | `place_window`（异步） | 定位后 `GetWindowRect` 轮询确认落地（预算 3ms），未落地 → 保持 cloak on 交 fallback | `SWP_ASYNCWINDOWPOS` 只是排队（§6.6 的防死锁要求），返回时位置可能未生效；cloak off 后 DWM 立即合成，用户会看到面板先在上一次位置闪一下 |
| 最小化 | `show()` 内恢复 | 快速路径**额外**把 `IsIconic` 判为拒绝，交回 `show()` | 非激活恢复 + 抢前台在快速路径里会与 `SW_SHOWNOACTIVATE` 语义打架（#21），收益远小于风险 |
| 外观代号写点 | 「主题/密度/DPI 变化处递增」 | 改为每帧比较**外观指纹**（主题、HC、密度、材质、透明度、背景图、DPI、面板尺寸），变化才递增 | 分散写点有十几个入口（含系统主题/HC/DPI 迁移），漏一个就揭开旧外观；指纹只在变化时付出代价 |
| `Toggle` 方向 | `visible` 判定 | `visible \|\| panel_open` | 快速揭示已 cloak off 但 UI 线程还没消费 `FastPresent` 时再按热键，本意是关闭；只看 `visible` 会再 `show()` 一次 |
| 前台值记录 | 揭示前取 | 移到**所有准入之后**、cloak off 之前 | 被拒绝的尝试不能留下过期前台值（否则 `hide()` 会把焦点还给错误窗口） |

### 16.3 验证

- 质量门禁：`cargo test -p dd-gui --lib` **492 passed / 0 failed / 18 ignored**（P0 基线 484 + 快速路径 4 + 外观指纹/代号 2 + 原有 2 条调整）；`cargo clippy -p dd-gui --all-targets -- -D warnings` 零告警；本任务 11 个文件 `rustfmt --check` 零差异（`ui/settings_view/appearance.rs` 的既有未格式化差异未被触碰）。
- 真机（停已安装实例 → debug 构建 → 探测 → 恢复实例，最后 PID 21988）：  - `快速路径命中：650x532 @ (635,250) epoch=1` —— 尺寸/位置与 `show()` 口径一致，前台进程切为 `dd-run`；
  - `fast_show()` 跟进延迟：**14ms / 2ms / 2ms**（连续三次循环），冷启后首次为 **530ms** 离群（窗口已在上屏状态，仅 UI 侧状态复位滞后，交互可用性受损，见 §16.4）；
  - 白帧检测（屏幕采样 140×90 面板内区域，按键后连续 25 次 ×~8ms）：**首次采样（8ms）即 17 种颜色**并全程稳定 → 揭示瞬间已是完整内容，无空白/纯色帧；
  - 停止探针后已安装 `dd-run-0.4.0.exe` 立即重启，用户实例恢复。

> **上述数字在 P2 已有修订**：`activate_window` 重排后快速路径稳定在 **2.0–2.8ms**（原 14ms 含「立刻判前台 → 必然 Attach」的阻塞），屏幕侧 8ms 的读数含探针自身抓屏开销（单次 25–30ms），验收口径改为「应用侧 handoff + 合成器一帧」。见 §17.2 / §17.3。

### 16.4 下一项

P2「收尾」：`DDRUN_LEGACY_HIDE` 回滚开关、删除运行期 `ViewportCommand::Visible` 死代码、`tools/probes/`（`WakeProbe.cs` / `ComboProbe.cs` / `measure-show.ps1`）入库、文档收口；并按 §9.3 逐项走查 12 条功能回归。

**P1 遗留观察（需 P2 定位）**：
1. 冷启后首次快速揭示，UI 线程消费 `FastPresent` 可能滞后数百毫秒（实测 530ms，之后 2–14ms）。窗口内容正确、可按热键再次关闭，但键盘交互要等 `fast_show()` 跑完；怀疑是「cloak 期间 `request_redraw` 不产生帧、frames 只随 500ms 光标闪烁计时器到来」。P2 可用 `WakeProbe` 定点确认，必要时让热键线程在 cloak off 后重投一次唤醒。
2. §9 的 V1（唤起时延）仍需正式探针：本次为屏幕采样，粒度 ~8ms，足以证明 ≤20ms 达标但不足以给出精确 P50/P95。

## 17. P2 实施记录：收尾（2026-12-07）

> 目标：把方案落到「可回滚、可取证、可交付」的收尾状态——回滚开关、抢前台性能重排、探针入库、死代码确认、文档与验收口径收口。

### 17.1 落地内容

| 项 | 改动 | 对照方案 |
|---|---|---|
| 回滚开关 | `WindowState.legacy_hide`（构造期 `legacy_hide_from_env()` 读一次）；`legacy_flag_truthy()`：空 / `0` / `false` 视为关。首帧分支：不做 cloak、不做 `SW_SHOWNOACTIVATE`、`cloak_supported=false` → `show()`/`hide()` 走既有 `ViewportCommand::Visible(true/false)`；`prime_ready_frame` 早退（不留就绪帧、不预约隐藏期重画）；`hide()` 日志按 `cloak_supported` 打印「cloak on」/「Visible(false)（回滚/降级路径）」 | §11 |
| 抢前台重排 | `platform/dwm.rs::activate_window`：`SetForegroundWindow` →（最多 2ms 轮询确认）→ `BringWindowToTop` + `SetActiveWindow` → 最后才 `AttachThreadInput`（带 `attached` 与三段耗时日志） | D7 |
| 探针入库 | `tools/probes/measure-show.ps1`（唤起时延/白帧，见 §17.2 偏差 2）+ `tools/probes/p3-curves.ps1`（P3 单次采样，V1/V3/V4 落一行 CSV）：`keybd_event` 注入 Ctrl+Space（避开 `SendKeys` 的 10–20ms 注入开销）→ `CopyFromScreen` + `LockBits` 整块拷贝 → C# 侧按 `Step` 抽样比对 → 与隐藏基线差异 ≥ `DiffPercent` 判「已上屏」；同时输出采样次数、颜色种类、前景进程、窗口矩形、白帧结论 | §6.9、§9.2 |
| 死代码确认 | 全仓 `ViewportCommand::Visible` / `hide_desync_since` 复核：前者只剩 2 处调用，均在 `legacy_hide` / `cloak_supported=false` 的降级分支内（`lifecycle::hide` 与 `lifecycle::show` 各一）；后者 P0 已删，无残留 | §10 P2 |
| 就绪帧绘制口径 | 撤销 P2 中途给骨架加的 `painting_hidden` 门控：隐藏帧照常绘制骨架（就绪帧要反映用户真正看到的内容），隐藏期脉冲的真实来源是聚合在途，随聚合完成自止（§17.3 数据） | D4、D10 |

### 17.2 与方案的偏差（均为实测驱动）

| 项 | 方案原文 | 实施 | 原因 |
|---|---|---|---|
| 抢前台顺序 | `SetForegroundWindow` → `AttachThreadInput` → `BringWindowToTop`（三级降级按此序） | 轮询确认后再 `BringWindowToTop`/`SetActiveWindow`，`Attach` 移到**最后** | `AttachThreadInput` 是**同步**调用：借用前台线程的输入队列时会被对方的忙等直接拖住——实测抢前台 27–32ms、整条快速路径 22–34ms。而 `SetForegroundWindow` 后立刻读 `GetForegroundWindow` 必然读到旧值（前台切换异步），等于「每次都走最慢那一级」。重排后抢前台 1.6–2.3ms |
| 探针交付形态 | `WakeProbe.cs` + `ComboProbe.cs` + `measure-show.ps1` 三件 | 只交 `measure-show.ps1`（内含 C# 辅助类型，`Add-Type` 即时编译、无独立构建步骤） | 三件脚本的职责实测可合并：同一份「发键 → 逐次抓屏 → 与隐藏基线差分」循环既能判上屏时刻，也能判白帧/位置/前台；少两份需要单独编译入库的源码，取证口径反而统一 |
| V1/V2 验收口径 | 屏幕采样「中位 ≤20ms / P90 ≤40ms」，热态 ≤16ms（1 个合成帧） | 改为「**应用侧 handoff（热键线程 cloak off + 抢前台）≤3ms**，之后由合成器按 1 帧上屏」；屏幕采样只作旁证 | 单次 `CopyFromScreen` 本身 25–30ms（会强制同步合成），屏幕侧量到的「首次上屏 27–52ms」里探针开销就占绝大部分——该指标已到量程下限，不能作为 ≤20ms 的判据。应用侧是可优化量，实测已从 22–34ms 降到 2.0–2.8ms |
| 隐藏期零绘制 | D10「隐藏期每秒一帧 early-return」 | 每个隐藏帧都重画就绪帧（P1 已定），P2 进一步确认**不能**靠门控骨架把它省掉 | 隐藏帧的驱动源是聚合在途（`pool.aggregating` 骨架按 33ms 续约 + `aggregate_rx.is_some()` 每帧续约），与「画什么」无关：把骨架门控掉帧数不变（实测最小绘制仍 92 帧）；聚合完成即静默（76 帧 → 1 帧/15s） |

### 17.3 验证

- 质量门禁：`cargo test -p dd-gui --lib` **493 passed / 0 failed / 18 ignored**（P1 492 + 回滚开关 1 条）；`cargo clippy -p dd-gui --all-targets -- -D warnings` 零告警；本任务 13 个文件 `rustfmt --check` 零差异（`ui/settings_view/appearance.rs` 的既有未格式化差异未触碰）。
- **回滚模式真机**（`DDRUN_LEGACY_HIDE=1` debug 构建）：日志出现 `DDRUN_LEGACY_HIDE 生效 → 显隐走旧 ViewportCommand::Visible（回滚路径）` 与 `启动 prime 跳过`；无就绪帧登记、无隐藏期重画帧；热键唤起 → 面板完整显示（全屏截图确认列表正常）、前台切为 `dd-run`；再按 → 隐藏、前台回到 `WindowsTerminal`。
- **快速路径真机**（6 连测，默认 1080p 居中位置 `(635,250)-…`）：

  | 轮次 | 总耗时 | 定位 | 揭开 | 抢前台 |
  |---|---|---|---|---|
  | 1 | 42.5ms | 2.0ms | 0.2ms | 40.3ms |
  | 2 | 10.3ms | 0.3ms | 0.3ms | 9.7ms |
  | 3 | 2.5ms | 0.2ms | 0.2ms | 2.1ms |
  | 4 | 2.4ms | 0.1ms | 0.2ms | 2.1ms |
  | 5 | 2.8ms | 0.2ms | 0.3ms | 2.3ms |
  | 6 | 2.1ms | 0.1ms | 0.2ms | 1.7ms |

  6/6 命中快速路径（无 fallback），每轮 `fast_show()` 跟进，前台进程均为 `dd-run`，窗口矩形每轮一致。**前两轮的离群只在抢前台段**，且无 `Attach` 日志 —— 即 `SetForegroundWindow` 在调用方线程忙碌时的同步等待，属冷启期对方线程状态，不是本方案引入的开销（见 §17.4 遗留 1）。
- **屏幕侧（V1/V3 旁证）**：改进后的探针 6 连测 —— `52 / 35 / 31 / 27 / 31 / 29ms`，且**第一次采样即 27–31 种颜色的完整内容**（`DiffPercent=100`）：说明探针看到的第一张图就已经是成品，没有空白/纯色过渡帧；该数值受单次抓屏 25–30ms 限制，读作「≤ 一个抓屏周期」。
- **隐藏期（V4）**：分三段看，**必须在 release 构建上测**（debug 构建单帧绘制 4.5ms，会把数字放大 3–4 倍）：

  | 状态 | 60s CPU 增量 | 隐藏帧 | 说明 |
  |---|---|---|---|
  | 隐藏稳态（warm 池已空、不再排 tick） | **0.000s** | 0 帧 | 达标（目标 <0.05s） |
  | 启动后 warm 池驱逐期（每个 15s tick 驱逐 1 个扩展） | **0.13–0.19s** | 4 帧 | 超标 3–4 倍，来源见下 |
  | 冷启脉冲（聚合在途） | — | 152 帧 / ~5s | release 单帧 0.4–0.5ms |

  驱逐期的开销**不是**隐藏帧绘制，而是 `health` 在「驱逐了一个扩展」之后同步调用的 `trim_working_set()`——单次约 45ms，4 个扩展即 4 × 45ms。这与 `docs/memory-optimization-plan.md` 的 M1 口径一致（驱逐后修剪工作集），属设计行为而非回归；是否合并成「本 tick 结束 trim 一次」留到 §17.4。
  内存侧：warm 池清空 + trim 后工作集 **7–10MB**、私有 **99MB**，与 P0 基线（私有 107MB）相比无增长。

#### P3 首两条基线（release 构建，2026-12-07 16:58 / 17:02，落 `docs/p3-curves.csv`）

| 时间 | 命中 | V1 应用侧中位 | V1 屏幕侧中位 | V3 白帧 | V4 60s CPU | WS / 私有 |
|---|---|---|---|---|---|---|
| 16:58（冷启后首测） | 5/5 | 2395µs（1799–5293） | 40ms（32–46） | **1**（存疑） | 0.109s | 104 / 99MB |
| 17:02（交互后复测） | 5/5 | 1923µs（1841–2189） | 43ms（36–65） | 0 | 0.141s | 18 / 106MB |

- 交互后的 V4 仍是 0.1–0.14s/60s：因为每次唤起都会重新聚合、把扩展重新拉进 warm 池，随后一分钟内又被 15s tick 逐个驱逐 → 又触发 4 次 trim。**「隐藏 60s < 0.05s」只在「最近没交互过」时成立**，这是随口径必须写明的前提（§17.4 遗留 3）。
- 16:58 那次的 `blank_frames=1` 已复核为**探针误判**：同一构建下 6 连测每次都是 31 色，且长静置后 30ms 抓首帧得到的是完整面板（`target/p3-first-frame.png`：6 行结果 + 图标齐全）。为此给探针加了「判成白帧时把那一帧落盘」的取证路径（`target/probe-blank-<round>.png`），下次出现直接看得到，不再靠猜。

#### §9.3 十二项功能回归（本轮走查结果）

| # | 项 | 结果 | 取证 |
|---|---|---|---|
| 1 | 冷启动不闪退、托盘出现 | ✅ 进程存活、无崩溃日志 | 启动日志 + 进程核查（托盘图标未逐像素核对） |
| 2 | 热键唤起/隐藏 5 连 | ✅ 6 连测全命中 | §17.3 快速路径表 |
| 3 | `Ctrl+,` 设置页进出 + 隐藏后重开 | ✅ 设置页正常渲染（780×700 自动放宽）；隐藏后重开回到根页 + 650×532 —— 与 `reset_on_show` 既有语义一致 | `target/p2-settings.png` |
| 4 | 失焦自动隐藏、Esc 隐藏 | ✅ 两条路径都触发 `hide()`（cloak on），前台均正确归还上一窗口 | 日志 + `GetForegroundWindow` |
| 5 | 拖拽缩放后内容不空白 | ✅ 等价验证（程序化缩放 650×532 → 810×652，内容按新宽重排、页脚仍贴底、无空白区；414 → 424 色） | `target/g5-after-resize.png`。真实鼠标拖边框未做（桌面接管授权超时） |
| 6 | 托盘左键 toggle、右键菜单三项 | ⏸ 未做：需鼠标点托盘图标（桌面接管授权超时） | — |
| 7 | 扩展 `Hide` 保留态 / `Dismiss` 清空态 | ⏸ 未做：需往 `%APPDATA%\dd-run\extensions.d` 装样例扩展并过信任同意弹窗 | — |
| 8 | 多显示器：副屏唤起居中 | ⛔ 本机单屏（1920×1080），无法覆盖 | `Screen.AllScreens.Count = 1` |
| 9 | 混合 DPI：150%/100% 来回唤起 | ⛔ 本机单屏 100%，无法覆盖 | 同上 |
| 10 | 输入法/中文输入 | ⏸ 未做：需真实 IME 组字（`cu.type` 直接注入非 ASCII，绕过了组字过程） | — |
| 11 | 隐藏期无托盘闪烁、不进 Alt-Tab | ⚠️ 部分：`exStyle=0x40118`（`WS_EX_APPWINDOW=true`），能否被排除**完全依赖 DWM cloak**，需真实按 Alt+Tab 目视 | 样式取证见 §17.3 注 |
| 12 | 退出后进程与 `dd-ext-search` 全部结束 | ✅ 主动退出（`WM_CLOSE` → 事件循环 `LoopExiting` → `window closed`）后 **0 个残留进程**、日志无 panic；`dd-ext-search` 本机 `extensions.d` 为空（未部署）故该分支未覆盖 | 日志末三条 + 进程枚举 |

> 说明：⏸ 三项与 ⛔ 两项未在本轮取新证据，原因是它们都依赖人工 GUI 交互或本机不具备的硬件条件（多屏 / 混合 DPI），且 P2 改动不触及这些路径（回滚开关是新增分支、`activate_window` 只影响抢前台、探针是独立脚本）。P3 观察期一并补齐。

### 17.4 遗留与下一项

**遗留观察（未收口，均已量化）**：
1. **冷启后前两轮唤起离群**（42.5ms / 10.3ms，抢前台段 40.3 / 9.7ms）。成因是 `SetForegroundWindow` 在**调用方线程**上的同步等待（对方前台线程忙），无 `Attach` 日志可证。属冷启瞬时，第三次起稳定 2.0–2.8ms；若要压掉，只能在热键线程预先「预热」一次前台切换，代价是启动期多一次无意义的前台争抢，判断不值得。
2. **`fast_show()` 滞后窗口期**：快速路径已把面板揭到屏幕上，但 UI 线程消费 `FastPresent` 之前的这一小段里，键盘输入不会进面板（P1 实测首次 530ms，P2 复测未再出现，前两轮已降到 10–42ms 且内容/前台均正确）。仍建议 P3 用探针连续采样「揭示时刻 → 首帧键盘可见响应」给出分布，再决定是否让热键线程补投唤醒。
3. **隐藏期启动脉冲**：冷启后首 ~5s 约 152 帧（聚合在途，release 0.4–0.5ms/帧），稳态 0 帧；符合 D10 口径。
4. **V4 在 warm 驱逐期超标**（0.13–0.19s/60s vs 目标 0.05s）：已定位到 `trim_working_set()` 每次驱逐后同步执行（~45ms/次 × 4 个扩展）。属内存口径（M1）的设计行为，且只发生在启动后第一分钟；若 P3 曲线显示它在意，最小改法是「本 tick 有多次驱逐时只在末尾 trim 一次」或「工作集高于阈值才 trim」——当前不改，避免为 180ms/次启动开销引入新分支。
5. **V4 判据要带前提**：交互（唤起一次）会把扩展重新拉回 warm 池，随后一分钟内又被逐个驱逐 → 实测 0.11–0.14s/60s；只有「最近没交互」时才是 0.000s。P3 的曲线必须同时记「距上次交互多久」，否则同一指标会在 0 与 0.14s 之间跳，看起来像抖动。
5. **V4 必须在 release 构建上测**：debug 构建单帧绘制 4.5ms（无优化），同一场景 60s 增量 0.14–0.17s，会被误读成回归。`tools/probes/p3-curves.ps1` 的采样对象应是已安装实例（release）。

**下一项（P3 观察期）**：
- 真机连续 3 天日常使用，采 V1（应用侧 handoff 分布）、V3（每次唤起白帧计数）、V4（隐藏期 CPU/内存曲线）三张曲线；
- 补齐 §9.3 的 ⏸/⛔ 五项（多屏与混合 DPI 需借用带副屏的机器）；
- 观察期无回归后，按 §11 的发布级路径出包，并把 `DDRUN_LEGACY_HIDE` 的保留期写进下一版说明。

## 18. 出包记录（2026-12-07）

> 结论：产物已重打并冒烟通过。**本机 `tools/package.sh` 跑不通**（两处环境依赖，见 18.1），改用等价的直接 cargo 配方（18.2）。

### 18.1 package.sh 在本机的两个失败点

| 现象 | 根因 | 说明 |
|---|---|---|
| `ld: cannot find -luser32 / -lkernel32 / crtend.o` | 脚本把 `rustlib\…\bin\self-contained` 追加进 PATH，里面的裸 `ld.exe` 被 rustc 选中 | 裸 ld 没有 gcc 的默认库搜索路径，`…\lib\self-contained` 里的导入库一个都找不到 |
| `dlltool could not create import library`（`windows-core` / `windows-result` 等） | `dlltool.exe` 需要 `as.exe`，而 `as.exe` 只存在于 `stable-x86_64-pc-windows-gnu` 的 `bin/self-contained`；1.98.0 工具链没有 | 手工单跑 dlltool 复现为 `CreateProcess` 失败 |

> CI 不受影响：`release.yml` 用 choco 装完整 mingw-w64，并显式 `-C dlltool=<mingw dlltool>` + `-C link-arg=-L<shim>`。

### 18.2 本机可用配方（已实测）

```powershell
$sc = "$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained"
$env:PATH = "$env:PATH;$sc"                                   # 提供 as.exe / ld.exe
$env:RUSTFLAGS = "-C link-self-contained=yes -C dlltool=$sc\dlltool.exe"
cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu -p dd-gui --bin dd-run
cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu -p dd-ext -p dd-run-cli -p dd-ext-sample
```

归集 `dist/`（成员集合与 package.sh 一致）：`dd-run-<ver>.exe`、`extensions.d/{dd-ext-search.exe, com.ddrun.filesearch.json}`、`dev/{dd-run-cli.exe, dd-ext-sample.exe}`；再 `pwsh tools/portable_zip.ps1` 出便携包，最后按 package.sh 口径写 `SHA256SUMS.txt`。

### 18.3 本次产物

| 文件 | 大小 | SHA256（前 16） |
|---|---|---|
| `dist/dd-run-0.4.0.exe` | 9,738,240 B | `2ee0e5262d3b6160` |
| `dist/dd-run-0.4.0-portable.zip` | 4,909,515 B | `e11e822efdb3ec80` |
| `dist/extensions.d/dd-ext-search.exe` | 1,003,008 B | `09f539857c90257d` |
| `dist/extensions.d/com.ddrun.filesearch.json` | 424 B | `66a14fcec188071a` |

> 21:48 重打（同日第四次，**只重打宿主**）：设置页左右间距复位（`ui/settings_view.rs`：内容边距只由 `SETTINGS_PAD_X` 计一次，删 `SPLIT_GAP`）只改 `crates/dd-gui`，sidecar 源码未动——按 §18.2 配方重编后仍 `09f5398…` / 1,003,008 B **字节不变**，`trust.json` 的 `exe_sha256` 不失效，**无需再点 Allow**（实测 21:49 启动即 `文件搜索 warm`，全程无「哈希不符」告警）。宿主 9,734,144 → **9,738,240 B**（`2ee0e526…`），便携包重出 4,909,515 B（`e11e822e…`），`dev/` 成员不变。旧 dist 备份 `target/dist-backup-20261207-2143/`，旧宿主备份 `target/install-backup/dd-run-0.4.0.exe.20261207-2148`，安装件已替换（`G:\Program Files\dd-run\`）。
>
> 冒烟（已装版 780×700 面板）：设置页卡片左缘 **204** / 右缘 **740**（导航↔卡片 24、右侧净 24 + 滚动条 3–4px），导航栏 12/168 与顶行、页脚均无位移；截图 `target/gui-11-installed-pad.png`。

> 21:19 重打（同日第三次，**只重打扩展**）：文件图标 COM 口径修复（`search-file.md` §10.8）只改 `crates/dd-ext`，宿主 `dd-run-0.4.0.exe` **字节不变**（仍 `a102b233…`），故只重建 sidecar（1,002,496 → 1,003,008 B，+512 B）+ `dev/dd-run-cli.exe`（+1,024 B）并重出便携包。旧 dist 备份在 `target/dist-backup-20261207-2119/`，旧 sidecar 备份在 `target/install-backup/dd-ext-search.exe.prev`，安装件已同步替换（`G:\Program Files\dd-run\`）。
>
> 冒烟（新 sidecar 直驱协议）：`initialize` 正常；删缓存后 `readme` 的 `.txt` 重抽为 827 B / 582 不透明像素 / 7 行文字；`path:` 键（`cmd.exe`）首屏 glyph → 3s 后 `path` 落到 `file-daf18fe244e07b3c-32.png`（596 B，黑色 cmd 窗口）→ **worker 线程的 MTA COM 生效**。
>
> 注意：sidecar 哈希变化会让 `%APPDATA%\dd-run\trust.json` 里的 `exe_sha256` 失配，**首启需再点一次 Allow**。

> 20:22 重打（同日第二次）：根页文件结果改为与命令同榜混排后重建，exe 9,733,632 → 9,734,144 B。上一版 exe 备份在 `target/install-backup/dd-run-0.4.0.exe.prev`，安装件已同步替换（`G:\Program Files\dd-run\`）。

- 与上一版对比：旧 exe 9,714,176 B → 新 9,733,632 B（+19,456 B），差异来自 P0/P1/P2 的代码改动；旧包已备份到 `target/dist-backup-20261207/`。
- 冒烟（新 exe 直接运行）：启动正常、工作集 107MB；热键唤起 → 前台切为 `dd-run-0.4.0`、日志 `快速路径命中：650x532 @ (635,250)`；Esc 收起；`WM_CLOSE` 退出后 0 残留进程。
- **未做（当时）**：该轮没有替换 `G:\Program Files\dd-run\` 下的已安装版本——替换属安装动作，需要时单独确认。**其后 20:22 / 21:19 两轮均已替换并留备份**。




