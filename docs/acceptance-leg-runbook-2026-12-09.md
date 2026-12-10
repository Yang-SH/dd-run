# 机器腿验收剧本：P1-7/P1-14、P1-11、P1-12/P1-17

- 状态：**脚本已自检通过（2026-12-09，本机两轮）；三条腿的真机结论仍待跑**——Leg C 只差「真人按一次热键」这一步，混合 DPI / 副屏 / RDP 必须换机器
- 日期：2026-12-09
- 适用：`docs/未完善事项清单-2026-10-25.md` §1.1 的 P1-7 / P1-11 / P1-12 / P1-14 / P1-17
- 脚本：`tools/acceptance/win-preflight.ps1`、`win-probe.ps1`、`win-teardown.ps1`

## 1. 为什么是「脚本取证 + 人工操作」

这三条腿的判据都落在真实桌面上：前台窗口是谁、目标窗口的完整性级别、显示拓扑与
DPI。CI 与无头会话里这些量不存在（Session 0 连 Explorer 都没有，见
`docs/file-search-icon-crash-2026-12-09.md` §6），本机也没有 GUI 自动化授权（不启
`cu`/`pip` 虚拟桌面）。所以把**能自动的部分（取证、隔离、复核）写成脚本**，把**必须
由人做的部分（按热键、拖到副屏、拔线）留在剧本里**，每一步都留下可核对的 JSON/PNG，
避免又出现「口头说通过了」这类无证据结论。

## 2. 通用前提

1. 二进制：`cargo build --release` 产物在 `target\release`（宿主 `dd-run.exe` + 至少
   `dd-ext-search.exe`；`-BinDir` 可指向别处，脚本要求 `dd-ext-*.exe` 至少 1 个）。
   **也可直接指向安装目录**（`G:\Program Files\dd-run`）：宿主是版本化文件名
   `dd-run-<ver>.exe`、sidecar 在 `extensions.d\` 下，2026-12-10 起两种布局都能识别
   （验收目录里宿主统一复制成 `dd-run.exe`，sidecar 归到 `app\` 根）。
2. **退出日常实例**：单实例互斥体名是 `Local\dd-run-single-instance`，按**会话**生效、
   不随 `APPDATA` 走。日常实例在跑时隔离实例只会弹「已在运行」挂住，面板类判据全废。
   `win-preflight.ps1 -Start` 会先查并在冲突时直接报错退出（不建目录、不拉假窗口）。
3. PowerShell 7（脚本用 `Set-StrictMode -Version Latest`，5.1 未验证）。
4. 三条腿跑的是同一份副本：`session.json` 记录了 `app\*.exe` 的 SHA256，结论可以
   钉到确切二进制。
5. **隔离实例沿用真实 `config.json`**（`-Start` 会复制到 `appdata\dd-run\config.json`）：
   否则隔离实例走默认热键 `Alt+Space`，本机该组合已被别的程序注册（实测
   `RegisterHotKey(MOD_ALT, VK_SPACE)` 返回 `1409` 已被注册），真人按惯用热键唤不出面板。
   镜像后热键/面板设置与日常一致（本机 `Ctrl+Space`），`session.json` 记 `mirrored_config=true`；
   因为配置是预先放进去的，隔离自证改看宿主写的 `usage.json`。
6. **热键这一步必须真人按**：合成输入不可用——按正确 40 字节 `INPUT` 布局调 `SendInput`
   注入 `Ctrl+Space` 返回 4、`err=0`，面板仍在隐藏位 `-20000,-20000`；布局写错时返回 0、
   `err=87`。脚本不尝试注入，也不该把「注入失败」当成产品缺陷。

## 3. 三步流程与产物

| 步 | 命令 | 产物 | 作用 |
|---|---|---|---|
| 1 | `win-preflight.ps1 -Leg <leg> -Start` | `session.json`、`real-data-before\hashes.json`、`app\`、`appdata\`、`localappdata\` | 建目录、快照真实数据哈希、复制二进制、以隔离 `APPDATA` 起实例并自证隔离（看 `appdata\dd-run\config.json` 是否出现） |
| 2 | `win-probe.ps1 -Dir <dir> -Label <步名>` | `probe-<label>.json` / `.png` | 拍一次现场：前台窗口、dd-run 面板、显示器、DPI、完整性级别、截图 |
| 3 | `win-teardown.ps1 -Dir <dir>` | `cleanup.json` | 停实例、重哈希真实 `%APPDATA%\dd-run\{config,usage,history,trust}.json`，`verdict=unchanged` 才算本次验收有效 |

只在准备阶段看效果、不想起实例时用 `-DryRun`（只打印计划，不落盘）。

## 4. 判据字典（`probe-*.json` 字段怎么读）

| 字段 | 含义 | 用法 |
|---|---|---|
| `foreground.hwnd` / `.title` / `.process` | 当前前台窗口 | 「切换成功」= 切换后 `foreground.hwnd` 等于切换前记下的目标 `hwnd` |
| `foreground.integrity_rid` | 完整性级别 RID：`4096` 中、`8192` 高、`8448` 高+、`12288` 系统、`-1` 打不开（通常即更高） | 确认目标窗口确实比 dd-run 高，否则「UAC 腿」根本没测到 |
| `panel.visible` | dd-run 面板是否可见 | P1-7 的「失效不残留」、P1-12 的「不出屏」都看它 |
| `panel.monitor.device` / `.dpi` / `.rect` | 面板落在哪块屏、该屏 DPI、物理矩形 | 与 `session.json` 的 `monitors[]` 比对：`panel.rect` 必须完全落在某块屏的 `rect` 内 |
| `panel_is_dialog` | 只找到对话框（`#32770`），没有真面板 | 为 `true` 说明撞上单实例提示或错误框，这一步的结论**不成立**，先排除环境 |
| `session_match` | 面板 PID 是否就是 `session.json` 记录的本次实例 | 机器上还开着别的 dd-run 时，用它排除「拍到别人窗口」 |
| `is_dialog` | 单个窗口级同类标记 | 同 `panel_is_dialog`，按窗口记录 |

## 5. Leg A：P1-7 + P1-14（UAC 提权腿）

**要证的事**：dd-run 能把前台切到**更高完整性**的目标窗口；拒绝时给 toast 且不留焦点
或最小化副作用；自身永不出现；停用即时生效。P1-7 与 P1-14 共用同一次会话。

前置：一个高完整性目标窗口（管理员权限打开的记事本 / 任务管理器即可）；面板热键能唤起。

1. `win-preflight.ps1 -Leg p1-7-p1-14 -Start`
2. 把目标窗口点到前台，跑 `win-probe.ps1 -Label 01-target`，记下 `foreground.hwnd`、
   `.integrity_rid`（应为 8192 或更高）——**这一步是基线，没有它后面的「切换成功」无从比对**。
3. 唤面板，在列表里选中该目标，回车确认。
4. 立刻 `win-probe.ps1 -Label 02-after-switch`：
   - 通过：`foreground.hwnd` == 步骤 2 的 `hwnd`；`panel.visible=false`。
   - 若前台是 dd-run 自己且弹了 toast：属「拒绝路径」，截图存证，转步骤 6。
   - 失败：前台既不是目标也不是 dd-run，或目标被最小化 → 记失败，末步复核副作用。
5. `win-probe.ps1 -Label 03-dismiss`（若出现 toast）：确认 toast 消失后焦点回到原窗口，
   目标窗口的 `rect` 与步骤 2 一致（没被最小化/挪位）。
6. 停用该条目后重试一次，`win-probe.ps1 -Label 04-disabled`：目标不应再被选中。

**已知边界**：2026-11-30 在本机复测是「Dismiss 允许切换」（高完整性窗口被成功激活），
所以**拒绝/toast 路径在本机无法复现**，需要一台会拒绝的机器（组策略 UIPI 收紧 / 目标为
系统级窗口）。本机这一轮只能验成功腿 + 副作用，结论里必须写清哪一半没验。

## 6. Leg B：P1-11（无拦截机器热键）

**要证的事**：`Ctrl+Esc` / `Ctrl+Shift+Esc` / `Alt+F4` 能被录制并触发 danger 黄线；裸
`Esc` 只取消不保存；`Alt+Space` 仍为中性接管说明；钩子取消/超时后无残留。

前置：**不装任何全局钩子/热键管理器的机器**。本机装着常驻的 dd-run 与输入法/办公套件，
`Ctrl+Shift+Esc` 被系统占用，属「有拦截」环境，因此本机只能当反例，结论要换他机。

1. `win-preflight.ps1 -Leg p1-11 -Start`
2. 打开一个编辑器并让它保持前台，跑 `win-probe.ps1 -Label 01-editor` 记基线。
3. 在快捷键录制页依次按 `Ctrl+Esc`、`Ctrl+Shift+Esc`、`Alt+F4`。每按一次记一行：
   - 通过：录制框显示该组合，并出现 danger 黄线提示。
   - 同时跑 `win-probe.ps1 -Label 02-recording`：`foreground.process` 应仍是编辑器，
     **不能**变成 `dd-run` 或 `explorer`（说明按键被真正吞掉没漏出去）。
4. 按裸 `Esc`：应取消录制、不保存；随后 `win-probe.ps1 -Label 03-cancelled`。
5. 按 `Alt+Space`：仍应只给「中性接管」说明，不录成新热键。
6. 中断一次录制（切走窗口 / 10 秒超时），`win-probe.ps1 -Label 04-timeout`：之后系统
   快捷键应恢复原行为（`Win+E` 之类能正常开），证明钩子已卸载。

## 7. Leg C：P1-12 + P1-17（多屏 / DPI / RDP）

**要证的事**：混合 DPI、负坐标副屏、热拔、RDP 断连重连下不崩、窗口不出屏、超小屏有
确定降级、拓扑与 DPI 测后恢复。

**本机现状**：单屏 `\\.\DISPLAY1` 1920×1080 @ 96 DPI。所以本机能验的只有「默认居中
基线不回归」，混合 DPI / 负坐标 / 热拔必须去多屏机或 RDP。2026-12-09 二次真跑：隔离实例
（release 重建产物）起来了、面板尺寸 650×532 正确，但停在隐藏位 `-20000,-20000`——唤出
要靠真人按热键（见 §2 第 6 条）。**注意**：面板藏在 `-20000,-20000` 是「未唤出」，不是
「出屏失败」；判失败前先确认 `panel.rect` 不是隐藏位。

1. 基线：`win-preflight.ps1 -Leg p1-12-p1-17 -Start`，再 `win-probe.ps1 -Label 01-baseline`：
   `panel.rect` 应居中且完全落在 `session.json` 的 `monitors[0].rect` 内。
2. 改缩放（本机可做）：把主屏缩放从 100% 调到 125%，重启隔离实例，`-Label 02-dpi125`：
   通过 = `panel.dpi` 变 120 且 `panel` 仍在屏内；失败 = 出屏、尺寸塌缩、进程消失。
3. 副屏（需多屏机）：把面板拖到副屏一次，重启实例，`-Label 03-secondary`：应回到副屏
   （物理位置存档生效），`panel.monitor.device` 与 `monitors` 里那块一致。负坐标副屏
   要给 `rect.left` 为负的证据。
4. 热拔：拔掉副屏，`-Label 04-unplugged`：进程仍在、`panel` 回到剩余可见屏、无崩溃。
5. 超小屏（RDP 1024×768 或 `DisplaySwitch`）：`-Label 05-small`：应居中且不超出，
   降级明确（不是被裁到看不见按钮）。
6. RDP 断连重连后 `-Label 06-rdp-reconnect`：同上判定。

**恢复**：`win-teardown.ps1` 只核用户数据，**显示缩放与拓扑要人工复原**——脚本不改
显示设置是刻意的（清单 §1.2「系统副作用最小化」）。跑完逐项对照 `session.json` 的
`monitors` 复原，并在结论里写明已复原。

## 8. 失败处置

- `cleanup.json` 的 `verdict=changed`：真实 `%APPDATA%\dd-run` 被写了，本次结论**无效**，
  先查是不是起了非隔离实例（`appdata` 目录与 `%APPDATA%` 的 `config.json` 修改时间对一下）。
- `panel_is_dialog=true`：单实例冲突或错误框，退出所有 dd-run 再来。
- `session_match=false`：拍到的是别的实例，`Stop-Process` 掉它再来（脚本只杀自己 `session.pid`
  和 `app\` 路径下的残留，不碰你的日常实例）。
- 进程中途消失：先看 `appdata\dd-run\logs`（隔离实例的日志就在验收目录里）。

## 9. 跑完回填

1. 结论写回清单 §1.1 对应行的「剩余工作」（写清哪一半验了、哪一半没验、证据文件名）。
2. 实现台账 `docs/implementation.md` 加/改对应行。
3. `target/acceptance/<leg>-<时间戳>/` 是 gitignore 的，**不要**往里提交二进制；要长期
   留证就把 `session.json`、`probe-*.json`、`cleanup.json` 摘要贴进文档。
4. `node tools/docscan.mjs --write-index` + `node --test tools/test-suite-docs.test.mjs`。

## 10. 脚本自检记录（2026-12-09，本机 DESKTOP-LEPGFIB）

三件套都真跑过，并因此改掉四处只有跑起来才会暴露的问题：

| 现象 | 原因 | 处置 |
|---|---|---|
| `Add-Type` 报 `CS1069` 找不到 `System.Drawing.Bitmap` | PS7 下编译型 `Add-Type` 需要 `System.Drawing.Common` 引用 | 截图逻辑挪到脚本侧（`Graphics.GetHdc` + `PrintWindow`，失败回落 `CopyFromScreen`） |
| `QueryFullProcessImageNameW` 「找不到入口点」 | 该导出在 `kernel32`，`psapi` 上取不到 | 改 `DllImport("kernel32.dll", ...)` |
| `-Start` 起了实例却拍到 489×195 的「已在运行」弹窗 | 单实例互斥体按会话生效，隔离 `APPDATA` 挡不住 | preflight 先查外来实例并报错退出；probe 记 `class`/`panel_is_dialog` 防误读；teardown 只杀本次 pid |
| 单屏机器 `显示器 6 块`，`monitors` 也不是数组 | `@($rows)` 把单个有序字典的 6 个键当元素展开 | 改显式 `List[object]` + `return ,$arr` |
| 隔离实例起了、`probe` 也拍到了 650×532 的窗口，但它在 `-20000,-20000` | 面板未唤起：隔离实例走默认 `Alt+Space`，本机该组合已被别的程序占用（`1409`）；改用 `SendInput` 注入惯用热键也不生效（返回 4、`err=0`，1.6 s 内位置不变） | `-Start` 镜像真实 `config.json`（热键与日常一致）；剧本明确「热键唤出是真人步骤」，脚本不做注入 |

自检产物：`target/acceptance/p1-11-20261209-140902/`（preflight→probe→teardown 全链，
`verdict=unchanged`）、`target/acceptance/p1-12-p1-17-20261209-141035/`（隔离启动 + 面板
截图 + `cleanup.json`）、`target/acceptance/p1-12-p1-17-20261209-175351/`（2026-12-09 二次真跑：
release 重建后 preflight 起了实例、probe 拍到面板隐藏位、teardown `verdict=unchanged`；
差「真人按一次热键」才能取到 Leg C 基线）。
