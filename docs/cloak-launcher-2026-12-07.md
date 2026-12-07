# 方案三：常驻窗口 + DWM Cloak 开关（cloak-launcher）实施方案

> 版本：2026-12-07 v1.0
> 目标版本：dd-run 0.4.x（不改变扩展协议与设置结构）
> 关联：`docs/panel-flash-white-2026-12-07.md`（闪白根因）、`docs/memory-optimization-plan.md §3`（隐藏期内存口径）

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

> **窗口从创建到进程退出，永远保持 `WS_VISIBLE`；任何"隐藏/显示"都不再调用 `ShowWindow`，只改 `DWMWA_CLOAK`。**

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

> 关键约束：**两个执行体对 `PANEL_VISIBLE` 只做 CAS，不做盲写**；且"显示"方向只允许热键线程抢跑，"隐藏"方向只允许 UI 线程执行。这样任意时刻只有一个执行体能改变可见性方向，不会出现"窗口已隐形但状态还是 visible"的中间态。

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
       ├─ 读 PANEL_VISIBLE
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

### 4.3 首次启动

```
创建窗口：with_visible(true) + with_position(OFFSCREEN) + taskbar(false) + transparent
  └─ 第 1 帧 ui()：捕获 HWND → set_window_cloaked(true) → 应用材质
  └─ 初始化完成后 hide()（现有行为）→ 画就绪帧 → READY_TICK≠0
```

- 启动期窗口在 `(-20000,-20000)`，即使 cloak 尚未生效也没有像素外泄；
- `with_visible(true)` 让 eframe 启动即跑真实 `ui()`，**字形图集/纹理在启动期自然构建完成**（原先"预热帧"想达成的效果，此处免费获得，且无需额外代码）。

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

### D1 用 `PANEL_VISIBLE: Arc<AtomicBool>` 作为跨线程唯一真相

现有 `panel_open` 语义是"面板是否打开"（驱动 1s 看门狗与扩展保活），与"是否可见"不完全等价。**新增独立的 `panel_visible` 原子量**，在 `PaletteApp::new` 中与 `panel_open` 一起注入，热键线程持有 clone。

- 写点：热键线程（仅 false→true 的 CAS）、UI 线程 `show()`（true→true 幂等）、`hide()`（true→false）。
- 读点：热键线程 Toggle 分支、托盘分支（保持现有 `self.window.visible` 为主，原子量仅作热键线程镜像）。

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

### D8 移除 `ViewportCommand::Visible`

`show()`/`hide()` 不再发 `Visible`；`main.rs` 的 `with_visible(false)` 与首帧 `Visible(false)` 一并删除（改为 cloak）。这一步是"表面永不重建"的前提，不能保留"偶发再 ShowWindow"的补丁。

### D9 保留闸门代码，但降级为 fallback

`show_cloak_pending` 系列字段与 600ms 兜底**保留**，但只在 §4.4 的情形启用；其"在屏上"判据必须替换（见 C1）。理由：极端场景（GPU 复位、跨屏 DPI 变更、启动期抢按热键）仍需一条"先画满再揭开"的安全带。

### D10 隐藏期功耗口径

- 隐藏期 `logic()` 维持 `request_repaint_after(1s)`，`ui()` 早返回不绘制；
- 1s 一帧的作用：让就绪帧在被外部因素改变时（如系统深浅色切换）能被重建；
- 目标：60s 静置 CPU < 0.05s（V4）。

### D11 与既有内存口径共存

`docs/memory-optimization-plan.md §3` 的"隐藏帧画完 → `trim_working_set` + 释放图标纹理"**保持不变**。新方案只是把这一帧从"隐藏当帧"提前到"cloak on 之后、同一帧内"，顺序为：cloak on → 画就绪帧 → present → trim。文件页被换出不影响 DWM 里已有的位图。

### D12 不引入新设置项（除回滚开关）

面向用户的设置页零改动。仅新增内部回滚开关 `DDRUN_LEGACY_HIDE=1`（环境变量，读取一次，不进设置 UI），保留旧路径一个版本。

---

## 6. 逐文件改动清单

### 6.1 `crates/dd-gui/src/main.rs`

| 位置 | 改动 |
|---|---|
| L78–97 `ViewportBuilder` | `.with_visible(false)` → `.with_visible(true)`；保留 `with_transparent / with_decorations(false) / with_taskbar(false) / with_position(OFFSCREEN)`；新增注释说明"常驻 + cloak"不变量 |
| L132–136 首帧 `Visible(false)` | 删除，改为 `set_window_cloaked`（在 `PaletteApp::ui()` 首帧块执行，见 6.3） |
| L150–160 看门狗线程 | 改读 `panel_open`（语义不变）；**新增**每秒检查 `cloaked && panel_open` 的非法组合并告警（自愈见 C3） |
| 新增 | `let panel_visible = Arc::new(AtomicBool::new(false));` 注入 `PaletteApp::new`（参数从 8 → 9，与 D1 一致） |

### 6.2 `crates/dd-gui/src/hotkey.rs`

| 位置 | 改动 |
|---|---|
| L426–445 slot 0 分支 | 改为调用注入的 `FastPathHooks`：<br>`if fast::try_reveal() { tx.send(HotkeyEvent::FastPresent); } else { tx.send(HotkeyEvent::Toggle); }` |
| 新增模块 | `hotkey::fast`（或 `platform/present.rs`）：`try_reveal(&FastCtx) -> bool`，内含 D3 四条准入判定 + SetWindowPos + cloak off + activate |
| 事件枚举 | 新增 `HotkeyEvent::FastPresent`（UI 线程据此走"轻量 show"） |
| 非 Windows | `try_reveal` 恒 `false`（走原 Toggle 路径），保持现有跨平台行为 |

> 依赖注入方式：`HotkeyThread::spawn` 增加一个 `Arc<FastCtx>`（含 `hwnd: AtomicIsize`、`panel_visible`、`size_snapshot: AtomicU64`、`ready_tick: AtomicU64`、`ready_size: AtomicU64`）。`hwnd` 在首帧捕获后写入。

### 6.3 `crates/dd-gui/src/app/mod.rs`

| 位置 | 改动 |
|---|---|
| `WindowState`（约 L500–560） | 新增：`ready_frame: Option<(u32,u32,u64)>`、`panel_visible: Arc<AtomicBool>`、`size_snapshot: Arc<AtomicU64>`、`ready_tick: Arc<AtomicU64>`；`show_cloak_*` 保留并加注释"仅 fallback 使用" |
| `PaletteApp::new` | 接收新参数并装配上面的 Arc（与 hotkey 线程共享同一批 Arc） |
| `logic()` L979–1004 **可见性自愈块** | **删除**（判据在新模型下恒真，会误判为脱钩并强行 `visible=true`，见 C3） |
| `logic()` L1005–1030 闸门解扣块 | 保留；判据去掉 `is_window_visible`，改为 `painted >= N || forced || visible_prev`；补 `ready_frame` 登记 |
| `logic()` 新增 `poll_fast_present()` | 处理 `HotkeyEvent::FastPresent`：置 `visible=true`/`panel_open=true`，复位取数，`want_focus`，重置指针基准；**不碰 cloak** |
| `ui()` L1045 起 | 首帧块新增"捕获 HWND 后立刻 cloak on"；新增 `present 记账`：在 `ui()` 末尾（有绘制时）登记 `ready_frame` 并 `ready_tick.store(now_seq)` |
| `ui()` L1267–1299 | 闸门计帧判据调整（同 C1）；仅在 fallback 时 `request_repaint` |

### 6.4 `crates/dd-gui/src/app/lifecycle.rs`

| 位置 | 改动 |
|---|---|
| `show()` L19–131 | 重写呈现部分：<br>· 删除 `Visible(true)`、`show_cloak_pending=true`、`cloak on`、`InnerSize`/`center_on_cursor` 的无条件调用；<br>· 改为：`ensure_cloak_off()`；若 `!fast_path_done` → 走 fallback（cp `center_on_cursor` + `InnerSize` + 闸门）；<br>· 保留复位中属于"数据"的部分（`restart_aggregation`）、指针基准、`mouse_hide`；<br>· 复位中属于"外观"的部分（`go_home`/`list.reset`）改为**幂等确认**（`if !already_reset`） |
| `hide()` L133–188 | 重写：第一步 `set_window_cloaked(true)`；删除末尾 `Visible(false)`；新增 `apply_ready_appearance()` + `paint_hide_frame=true` + `request_repaint`；`panel_visible.store(false)` |
| `dismiss()` | 不变（内部调 hide） |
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
| `docs/panel-flash-white-2026-12-07.md` | 追加"§终局：cloak 常驻取代 ShowWindow"，说明闸门降级为 fallback |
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
| 5 | 热键连按（双击） | 两个 WM_HOTKEY 排队 | 第二次读 `PANEL_VISIBLE=true` → 走 UI 线程 hide，正常切换 |
| 6 | 热键捕获态按当前组合键 | 期望：不隐藏、落候选 | 捕获期 `PANEL_VISIBLE` 必为 true → 隐藏方向 → 现有守卫忽略 → 正确 |
| 7 | 托盘点击夺焦触发失焦隐藏 + Toggle 竞态 | 闪黑又展示 | 现有 `tray_click_flag` + `hidden_by_recent_focus_loss` 逻辑不变 |
| 8 | 原生拖拽/缩放模态循环中 hide | 旧实现在 SW_HIDE 被忽略 | 新实现 cloak 不受模态循环影响；跨线程 `SetWindowPos` 一律带 `SWP_ASYNCWINDOWPOS`，避免卡在模态循环上 |
| 9 | GL 上下文丢失 / 驱动重置 | 缓冲变黑 | `Resumed`/`ContextLost` → `READY_TICK=0` → 下次唤起走 fallback |
| 10 | 显示器热插拔、DPI 变更 | 就绪帧尺寸过期 | `ScaleFactorChanged`/`Resized` → `READY_TICK=0` |
| 11 | 锁屏/解锁、RDP 重连 | DWM 表面可能失效 | 同 #9；解锁后首次唤起走 fallback |
| 12 | DWM 被禁用（极老系统/特殊策略） | cloak 无效，窗口常驻可见 | 启动时校验：`set_window_cloaked(true)` 后读回失败 → 记 WARN 并**回退 `DDRUN_LEGACY_HIDE` 等价路径**（`Visible(false)` 老逻辑） |
| 13 | 独占全屏游戏 | cloak 窗口不参与合成 | 无影响（已验证旧版 `visible=false` 亦无影响） |
| 14 | 截图/录屏工具 | 会不会拍到常驻窗口 | cloak 窗口不参与合成，不会被拍到；启动期在屏幕外，双保险 |
| 15 | 隐藏期系统深浅色切换 | 就绪帧主题过期 | 1s 一帧时检测主题 rev → 重画就绪帧 |
| 16 | 隐藏期扩展推送 `items_changed` | 就绪帧内容过期 | 不影响可见性；唤起后 `restart_aggregation` 刷新（≤115ms） |
| 17 | 进程被强杀 | 无残留（窗口随进程销毁） | — |
| 18 | 多虚拟桌面 | 窗口属于创建它的桌面，切桌面不跟随 | 与今天一致 |
| 19 | 高对比度模式切换 | 主题 rev 变化 → 就绪帧重建 | 现有 `hc_poll_at` 1s 轮询已覆盖 |
| 20 | 隐藏期 CPU 被看门狗唤醒 | 1s 一次 `request_repaint` | `panel_open=false` 时不触发看门狗（现有逻辑） |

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
| `measure-show.ps1 -Runs 5` | key→可见 / 可见→内容 / 合计 | 中位 ≤ 20ms / — / ≤ 40ms |
| `darkbg.ps1` + `ComboProbe` | 唤起过程白帧 | 0 帧（10 次） |
| 自定义 CPU 采样 | 隐藏 60s CPU 增量 | < 0.05s |
| 自定义内存采样 | 工作集/私有提交 | 增量 ≤ 8MB |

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
| **P0 骨架**（必须一次做完，否则中间态有缺陷） | 常驻化：`with_visible(true)`、删 `Visible`、`hide()` 改 cloak、`show()` 改幂等、删除 C3 自愈块、就绪帧绘制、`apply_ready_appearance` 前置、闸门降级 fallback | V3（0 白帧）+ V6（12 项）通过；V1 仍在 ~300ms（此时无快速路径） | 3–4h |
| **P1 快速路径** | `FastCtx` 注入、`try_reveal`、`FastPresent` 事件、尺寸快照、`activate_window` 三级降级、`target_rect` 抽函数 | **V1/V2 达标**；V3 仍 0；fallback 触发率 < 5% | 2–3h |
| **P2 收尾** | 删死代码（`Visible` 相关、`hide_desync_since`、C4 分支）、`DDRUN_LEGACY_HIDE` 回滚开关、探针脚本入库、文档、超时/日志清理 | 482+ 测试全绿、文档齐、出包 | 2h |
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
| `panel_visible` 与 `window.visible` 双真相漂移 | 中 | 热键方向判断错误 | 单测覆盖 CAS；`logic()` 每帧末尾做一次一致性断言（debug 构建 panic，release 记 WARN） |

---

## 13. 附：为什么这一版能"无漏洞"

1. **物理层**：不存在表面重建 → 白帧无发生条件（不是"检测并修补"，而是"没有这个状态"）；
2. **并发层**：可见性方向单一写者（显示=热键线程，隐藏=UI 线程），原子量只 CAS 不盲写，双击/竞态有确定结果；
3. **状态层**：`cloak` 与 `visible` 的非法组合在 `logic()` 每帧末尾断言（debug 直接暴露）；
4. **降级层**：任一准入条件不满足 → fallback 到经过验证的旧闸门路径，最坏等于今天；
5. **可观测层**：`ready_tick`、fallback 次数、`activate_window` 失败次数、隐藏期 CPU 四项指标都有日志位，问题可定位；
6. **可回滚**：环境变量一条即可退回旧实现，不需要重新打包。
