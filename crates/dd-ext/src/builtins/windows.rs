//! N16（2026-11-22）：窗口切换器内置扩展（`com.ddrun.windows`；ALTRun 对照
//! 方案 §4.11 / 实施计划批次 D-2）——`EnumWindows` 枚举可见顶层窗口（过滤
//! 工具窗 / 幽灵窗口 / 自身），模糊 / 拼音搜索（宿主管线对 title 自动生成），
//! invoke 经经典 `AttachThreadInput → SetForegroundWindow` 前台锁规避激活
//! （最小化先 `SW_RESTORE`）；UIPI 提权窗口失败 → toast 降级（方案边界：
//! 强制切换不做）。
//!
//! 平台：仅 Windows 实实现；非 Windows 构建 → 空表（窗口切换为 Windows
//! 固有语义，非目标平台记档）。图标 = 该窗口所属进程的**真实图标**（2026-12-11
//! 真机反馈：整列同一个 Windows 徽标太单调）：复用「应用」列表的 Shell 抽取
//! 管线（48px 优先，线程无 STA 时回落 32px），落盘缓存 `window-icons/`；抽不到
//! （无 exe 路径、UWP 壳 `ApplicationFrameHost.exe`、非 UTF-8 路径、Shell 失败）
//! 回落 Fluent 窗口图标 `E7F4`。窗口内容预览不做。

use crate::Effect;
use crate::ExtensionSpec;
use dd_protocol::messages::InvokeParams;
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Icon, IconKind};
use std::path::{Path, PathBuf};

pub fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.windows",
        display_name: tr("窗口", "Windows"),
        description: tr(
            "窗口切换：列出可见顶层窗口（模糊 / 拼音搜索），Enter 一键切换",
            "Window switcher: list visible top-level windows and activate with Enter",
        ),
        // 窗口列表随时变 → fresh（不落磁盘桩，方案 §4.11 口径）
        frozen: false,
        has_fallback: false,
        capabilities: &[],
        log_tag: "dd-ext-windows",
        top_level: top_level_commands,
        fallback: None,
        pages: None,
        invoke: handle_invoke,
    }
}

use crate::i18n::tr;

/// 窗口条目（枚举产出；过滤谓词纯函数可单测——Win32 调用集中在
/// [`enumerate_windows`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowEntry {
    /// 窗口句柄（激活 id 内嵌：`windows.activate.<hwnd>`）。
    pub hwnd: isize,
    /// 窗口标题（条目标题；宿主管线生成拼音索引——中文标题天然可拼音搜）。
    pub title: String,
    /// 副标题：进程名（去扩展名，如 `notepad`）；UWP 框架窗口填影子应用显示名
    /// （如「设置」，见 [`shadow_display_name`]）。自身排除判定用枚举期的原始
    /// 进程名，与本字段无关。
    pub process: String,
    /// 进程可执行文件全路径（图标来源；`None` = 取不到 → 图标回落窗口 glyph）。
    /// UWP 框架窗口填**影子窗口**的真实应用 exe（见 [`resolved_exe`]）。
    pub exe: Option<PathBuf>,
}

/// 过滤谓词（纯函数，HWND/字段注入 fixture 可单测）——`visible` /
/// `toolwindow` / `cloaked` 由 enumerate 的 Win32 调用产出。规则 =
/// 方案 §4.11：可见 + 标题非空 + 非工具窗 + 非 DWM cloak（UWP 幽灵）+ 非
/// 自身（PID 优先；进程名前缀 `dd-run` 继续排除其它实例）。
// 非 Windows 无 `enumerate_windows` 调用方（`imp` 为空表）→ `cfg(any(windows, test))`
// 兼顾单测；不加会在 check-linux/macos 触发 dead_code（CI `-D warnings`）。
#[cfg(any(windows, test))]
fn keep_with_pid(
    title: &str,
    process: &str,
    pid: u32,
    current_pid: u32,
    visible: bool,
    toolwindow: bool,
    cloaked: bool,
) -> bool {
    visible
        && !toolwindow
        && !cloaked
        && !title.trim().is_empty()
        && pid != 0
        && pid != current_pid
        && !process.to_lowercase().starts_with("dd-run")
}

/// 条目上限（z-order 前 50，方案 §4.11 口径）。
const WINDOW_CAP: usize = 50;

/// 条目组装（纯函数可单测）：id = `windows.activate.<hwnd>`（句柄内嵌，无
/// 注册表竞态面）；副标题 = 进程名；图标由调用方给出（见 [`window_icon`]）。
fn window_item(w: &WindowEntry, icon: Icon) -> CommandItem {
    CommandItem {
        id: format!("windows.activate.{}", w.hwnd),
        title: w.title.clone(),
        subtitle: Some(w.process.clone()),
        icon: Some(icon),
        section: Some(tr("窗口", "Windows").to_string()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

/// 图标兜底 glyph：Fluent 2 窗口图标（`ui::fluent` 已登记 `E7F4`）。
const WINDOW_GLYPH: char = '\u{E7F4}';

/// PNG 路径 → 图标（纯函数，可单测）。路径不是合法 UTF-8 / 抽取失败 → 兜底
/// glyph：`IconKind::Path` 只接受 UTF-8 串，给不了就只能回落。
fn icon_from_png(png: Option<PathBuf>) -> Icon {
    match png.and_then(|p| p.to_str().map(|s| s.to_string())) {
        Some(value) => Icon {
            kind: IconKind::Path,
            value,
        },
        None => Icon {
            kind: IconKind::Glyph,
            value: WINDOW_GLYPH.to_string(),
        },
    }
}

/// UWP 壳进程：`ApplicationFrameHost.exe` 继承的是 UWP 应用的界面，自身图标是
/// 「通用宿主」图（实测该类窗口连 `WM_GETICON` 都为空）——抽出来是**错的图**。
/// 真图标改由同标题的**影子窗口**借（见 [`resolved_exe`]）；借不到再回落窗口
/// glyph（宁可中性、不给错图）。
#[cfg(any(windows, test))]
fn is_uwp_host(exe: &Path) -> bool {
    exe.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("ApplicationFrameHost.exe"))
}

/// 图标来源 exe：UWP 框架窗口 → 同标题影子窗口的真实应用 exe。
///
/// UWP 应用的顶层窗口由 `ApplicationFrameHost.exe` 承载，应用自身的窗口退化成
/// `DWMWA_CLOAKED` 的影子窗口、与框架窗口**同标题**（2026-12-11 真机实测：
/// 「设置」= 框架窗口 + `SystemSettings.exe` 影子窗口，后者图标才是齿轮）。
/// 因此只在「exe 确为框架宿主」时替换，其余 exe 原样返回；匹配不上返回 `None`，
/// 由 [`window_icon`] 回落窗口 glyph——不会给错图，也不会把同名普通窗口带偏。
#[cfg(any(windows, test))]
fn resolved_exe(
    exe: Option<&Path>,
    title: &str,
    ghosts: &std::collections::HashMap<String, PathBuf>,
) -> Option<PathBuf> {
    match exe {
        Some(path) if is_uwp_host(path) => ghosts.get(title).cloned(),
        other => other.map(Path::to_path_buf),
    }
}

/// UWP 框架窗口的副标题来源：影子应用 exe 的显示名（版本资源 `FileDescription`，
/// 随系统语言本地化；实测 `SystemSettings.exe` → 「设置」）。取不到回落文件主干
/// 名（`SystemSettings`），再取不到由调用方沿用进程名。
#[cfg(windows)]
fn shadow_display_name(exe: &Path) -> Option<String> {
    crate::builtins::apps::exe_display_name(exe)
        .or_else(|| exe.file_stem().map(|s| s.to_string_lossy().into_owned()))
}

/// 窗口行图标：进程 exe 的真实图标，任一环节失败回落窗口 glyph。
///
/// 抽取是阻塞调用（磁盘 / 注册表 / Shell），但发生在**首屏聚合的后台线程**上
/// （每扩展一个线程，C2 流式回传），不占 UI 帧；同一 exe 第二次起命中磁盘缓存。
#[cfg(windows)]
fn window_icon(exe: Option<&Path>) -> Icon {
    let png = exe
        .filter(|path| !is_uwp_host(path) && path.is_file())
        .and_then(crate::builtins::apps::exe_icon_png);
    icon_from_png(png)
}

/// 非 Windows：窗口切换本为空表（见 `imp`），图标恒回落 glyph（行为与旧版一致）。
#[cfg(not(windows))]
fn window_icon(_exe: Option<&Path>) -> Icon {
    icon_from_png(None)
}

/// 顶层命令：枚举 → 过滤 → cap 50 → 条目（z-order 顺序 = EnumWindows 遍历
/// 序，方案口径）。
fn top_level_commands() -> Vec<CommandItem> {
    enumerate_windows()
        .into_iter()
        .take(WINDOW_CAP)
        .map(|w| {
            let icon = window_icon(w.exe.as_deref());
            window_item(&w, icon)
        })
        .collect()
}

/// invoke：`windows.activate.<hwnd>` → 激活（成功 Dismiss 关面板；失败 toast
/// ——UIPI 边界内降级，方案验收腿）；其他 id 忽略（KeepOpen）。
fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
    let Some(hwnd_str) = params.id.strip_prefix("windows.activate.") else {
        return (CommandResult::KeepOpen, vec![]);
    };
    let Ok(hwnd) = hwnd_str.parse::<isize>() else {
        return (CommandResult::KeepOpen, vec![]);
    };
    match activate_window(hwnd) {
        Ok(()) => (CommandResult::Dismiss, vec![]),
        Err(e) => (
            CommandResult::ShowToast {
                message: format!("{}：{e}", tr("窗口切换失败", "Window switch failed")),
                duration_ms: None,
            },
            vec![],
        ),
    }
}

#[cfg(any(windows, test))]
const SW_RESTORE_CMD: i32 = 1;
#[cfg(any(windows, test))]
const SW_SHOWMINNOACTIVE_CMD: i32 = 7;
/// 恢复后的复核预算：部分外壳窗口（如 Delphi/VCL）的恢复会被系统动画或
/// 异步消息延迟，单次同步读取会误判为「仍最小化」。最多等 20×10ms = 200ms。
#[cfg(any(windows, test))]
const RESTORE_POLL_ATTEMPTS: u32 = 20;
#[cfg(any(windows, test))]
const RESTORE_POLL_INTERVAL_MS: u64 = 10;

#[cfg(any(windows, test))]
trait WindowActivationOps {
    fn is_iconic(&mut self, hwnd: isize) -> bool;
    fn is_window_visible(&mut self, hwnd: isize) -> bool;
    fn show_window(&mut self, hwnd: isize, command: i32) -> Result<(), String>;
    fn sleep_ms(&mut self, millis: u64);
    fn foreground_window(&mut self) -> isize;
    fn current_thread_id(&self) -> u32;
    fn window_thread_id(&self, hwnd: isize) -> u32;
    fn attach_thread_input(&mut self, from: u32, to: u32) -> bool;
    fn detach_thread_input(&mut self, from: u32, to: u32) -> bool;
    fn set_foreground_window(&mut self, hwnd: isize) -> Result<(), String>;
}

/// 目标窗口是否已恢复为「非最小化且可见」。
#[cfg(any(windows, test))]
fn target_ready(hwnd: isize, ops: &mut impl WindowActivationOps) -> bool {
    !ops.is_iconic(hwnd) && ops.is_window_visible(hwnd)
}

/// 恢复调用后做有界轮询复核：首轮未就绪时补发一次恢复，覆盖被最小化动画或
/// 异步消息延迟吞掉的情形；预算耗尽仍不可见/最小化才判失败。
#[cfg(any(windows, test))]
fn await_restored(hwnd: isize, ops: &mut impl WindowActivationOps) -> Result<(), String> {
    let mut retried = false;
    for _ in 0..RESTORE_POLL_ATTEMPTS {
        if target_ready(hwnd, ops) {
            return Ok(());
        }
        if !retried {
            retried = true;
            // 首轮未就绪时补发一次恢复，覆盖被最小化动画/挂起请求吞掉的情形。
            let _ = ops.show_window(hwnd, SW_RESTORE_CMD);
        }
        ops.sleep_ms(RESTORE_POLL_INTERVAL_MS);
    }
    if target_ready(hwnd, ops) {
        Ok(())
    } else {
        Err("窗口恢复后不可见或仍处于最小化态".to_string())
    }
}

#[cfg(any(windows, test))]
fn activate_window_with(hwnd: isize, ops: &mut impl WindowActivationOps) -> Result<(), String> {
    let original_foreground = ops.foreground_window();
    let was_iconic = ops.is_iconic(hwnd);
    if was_iconic || !ops.is_window_visible(hwnd) {
        ops.show_window(hwnd, SW_RESTORE_CMD)
            .map_err(|e| format!("窗口恢复失败：{e}"))?;
        if let Err(mut failure) = await_restored(hwnd, ops) {
            if was_iconic {
                if let Err(rollback_error) =
                    rollback_activation(ops, original_foreground, hwnd, true)
                {
                    failure.push_str(&format!("；回滚失败：{rollback_error}"));
                }
            }
            return Err(failure);
        }
    }

    let original_tid = ops.window_thread_id(original_foreground);
    let current_tid = ops.current_thread_id();
    let attached = original_tid != 0
        && current_tid != 0
        && current_tid != original_tid
        && ops.attach_thread_input(current_tid, original_tid);
    let result = ops.set_foreground_window(hwnd);
    let failure = match result {
        Err(e) => Some(e),
        Ok(()) if ops.foreground_window() != hwnd => {
            Some("SetForegroundWindow 返回成功但前台 HWND 未切换".to_string())
        }
        Ok(()) => None,
    };
    if let Some(mut failure) = failure {
        if let Err(rollback_error) = rollback_activation(ops, original_foreground, hwnd, was_iconic)
        {
            failure.push_str(&format!("；回滚失败：{rollback_error}"));
        }
        let detach_failed = attached && !ops.detach_thread_input(current_tid, original_tid);
        if detach_failed {
            failure.push_str("；解附着失败");
            if !ops.detach_thread_input(current_tid, original_tid) {
                failure.push_str("；重试解附着失败");
            }
        }
        return Err(failure);
    }
    if attached && !ops.detach_thread_input(current_tid, original_tid) {
        let mut failure = "解附着失败".to_string();
        if let Err(rollback_error) = rollback_activation(ops, original_foreground, hwnd, was_iconic)
        {
            failure.push_str(&format!("；回滚失败：{rollback_error}"));
        }
        if !ops.detach_thread_input(current_tid, original_tid) {
            failure.push_str("；重试解附着失败");
        }
        return Err(failure);
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn rollback_activation(
    ops: &mut impl WindowActivationOps,
    original_foreground: isize,
    hwnd: isize,
    was_iconic: bool,
) -> Result<(), String> {
    let mut errors = Vec::new();
    if was_iconic {
        if let Err(e) = ops.show_window(hwnd, SW_SHOWMINNOACTIVE_CMD) {
            errors.push(format!("最小化恢复失败：{e}"));
        }
    }
    if original_foreground != 0 {
        if let Err(e) = ops.set_foreground_window(original_foreground) {
            errors.push(format!("焦点恢复失败：{e}"));
        }
    }
    if original_foreground != 0 && ops.foreground_window() != original_foreground {
        errors.push("焦点恢复后 HWND 不一致".to_string());
    }
    if ops.is_iconic(hwnd) != was_iconic {
        errors.push("最小化态恢复后不一致".to_string());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("；"))
    }
}

// ── Windows 实实现 ─────────────────────────────────────────────────────────────

#[cfg(windows)]
mod imp {
    use super::{activate_window_with, WindowActivationOps, WindowEntry};
    use std::path::PathBuf;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows_sys::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
        GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    /// 枚举原始候选（过滤前置字段——`keep_with_pid` 纯谓词消费，可注入单测）。
    pub(crate) struct RawWindow {
        pub hwnd: isize,
        pub title: String,
        pub process: String,
        pub exe: Option<std::path::PathBuf>,
        pub pid: u32,
        pub visible: bool,
        pub toolwindow: bool,
        pub cloaked: bool,
    }

    /// `EnumWindows` 回调：逐窗读取标题 / 样式 / cloak / 进程名与 PID，收集候选
    /// （过滤延后到 `keep_with_pid` 纯谓词——宿主侧单测口径）。
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        let out = unsafe { &mut *(lparam as *mut Vec<RawWindow>) };
        let visible = unsafe { IsWindowVisible(hwnd) != 0 };
        let toolwindow =
            unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } & WS_EX_TOOLWINDOW as i32 != 0;
        let mut cloaked_flag: u32 = 0;
        let cloaked = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                &mut cloaked_flag as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            ) == 0
                && cloaked_flag != 0
        };
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        let title = if len <= 0 {
            String::new()
        } else {
            let mut buf = vec![0u16; len as usize + 1];
            // 用**实际写入长度**切片，而非预查询长度：两次调用之间标题可能变短
            // （或被销毁 → 返回 0），按 len 切片会带出 NUL 填充，`trim()` 又不
            // 视 NUL 为空白 → 该窗口会以「空白行」进入列表（2026-11-22 复核轮）。
            let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1) };
            if n <= 0 {
                String::new()
            } else {
                String::from_utf16_lossy(&buf[..n as usize])
            }
        };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        // 进程名与 exe 全路径同源（一次 QueryFullProcessImageNameW 两用）：
        // 名字供副标题/自身排除，路径供图标抽取——不额外增加系统调用。
        let mut exe: Option<PathBuf> = None;
        let process = if pid == 0 {
            String::new()
        } else {
            unsafe {
                match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) {
                    h if !h.is_null() => {
                        let mut buf = [0u16; 1024];
                        let mut l = buf.len() as u32;
                        let ok = QueryFullProcessImageNameW(
                            h,
                            PROCESS_NAME_WIN32,
                            buf.as_mut_ptr(),
                            &mut l,
                        );
                        CloseHandle(h);
                        if ok != 0 && l > 0 {
                            let path = PathBuf::from(String::from_utf16_lossy(&buf[..l as usize]));
                            let name = path
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            exe = Some(path);
                            name
                        } else {
                            String::new()
                        }
                    }
                    _ => String::new(),
                }
            }
        };
        out.push(RawWindow {
            hwnd: hwnd as isize,
            title,
            process,
            exe,
            pid,
            visible,
            toolwindow,
            cloaked,
        });
        1 // 继续枚举
    }

    /// 枚举可见顶层窗口（z-order 序；cap 由调用方 [`super::top_level_commands`]
    /// 施加）。
    pub(crate) fn enumerate_windows() -> Vec<super::WindowEntry> {
        let mut raw: Vec<RawWindow> = Vec::new();
        unsafe {
            EnumWindows(Some(enum_proc), &mut raw as *mut _ as LPARAM);
        }
        // UWP 影子窗口表（2026-12-11 真机反馈：系统设置的图标没显示）：框架窗口
        // 自身是通用宿主图，真实应用窗口以 cloak 形态挂在同一标题下——只收这类
        // 行（`enum_proc` 已对每个窗口取过 exe，**零新增系统调用**），给框架窗口
        // 行借图标。必须限定 cloak + 非框架宿主：只按标题找任意窗口会把同名可见
        // 假窗口配进来（实测有个 `wetype_update.exe` 的窗口也叫「设置」）。
        let mut ghosts: std::collections::HashMap<String, PathBuf> =
            std::collections::HashMap::new();
        for r in &raw {
            if !r.cloaked || r.title.trim().is_empty() {
                continue;
            }
            if let Some(exe) = r.exe.as_ref().filter(|e| !super::is_uwp_host(e)) {
                ghosts.entry(r.title.clone()).or_insert_with(|| exe.clone());
            }
        }
        let current_pid = std::process::id();
        raw.into_iter()
            .filter(|r| {
                super::keep_with_pid(
                    &r.title,
                    &r.process,
                    r.pid,
                    current_pid,
                    r.visible,
                    r.toolwindow,
                    r.cloaked,
                )
            })
            .map(|r| {
                let exe = super::resolved_exe(r.exe.as_deref(), &r.title, &ghosts);
                // 副标题：UWP 框架窗口显示真实应用名（如「设置」）而不是通用宿主
                // 进程名；取不到名字仍回落进程名，副标题永不为空。
                let process = match (r.exe.as_deref(), exe.as_deref()) {
                    (Some(original), Some(real)) if super::is_uwp_host(original) => {
                        super::shadow_display_name(real).unwrap_or_else(|| r.process.clone())
                    }
                    _ => r.process.clone(),
                };
                WindowEntry {
                    hwnd: r.hwnd,
                    title: r.title,
                    process,
                    exe,
                }
            })
            .collect()
    }

    struct Win32WindowOps;

    impl WindowActivationOps for Win32WindowOps {
        fn is_iconic(&mut self, hwnd: isize) -> bool {
            unsafe { IsIconic(hwnd as HWND) != 0 }
        }

        fn is_window_visible(&mut self, hwnd: isize) -> bool {
            unsafe { IsWindowVisible(hwnd as HWND) != 0 }
        }

        fn show_window(&mut self, hwnd: isize, command: i32) -> Result<(), String> {
            unsafe { ShowWindow(hwnd as HWND, command) };
            Ok(())
        }

        fn sleep_ms(&mut self, millis: u64) {
            std::thread::sleep(std::time::Duration::from_millis(millis));
        }

        fn foreground_window(&mut self) -> isize {
            unsafe { GetForegroundWindow() as isize }
        }

        fn current_thread_id(&self) -> u32 {
            unsafe { GetCurrentThreadId() }
        }

        fn window_thread_id(&self, hwnd: isize) -> u32 {
            unsafe { GetWindowThreadProcessId(hwnd as HWND, std::ptr::null_mut()) }
        }

        fn attach_thread_input(&mut self, from: u32, to: u32) -> bool {
            unsafe { AttachThreadInput(from, to, 1) != 0 }
        }

        fn detach_thread_input(&mut self, from: u32, to: u32) -> bool {
            unsafe { AttachThreadInput(from, to, 0) != 0 }
        }

        fn set_foreground_window(&mut self, hwnd: isize) -> Result<(), String> {
            if unsafe { SetForegroundWindow(hwnd as HWND) } == 0 {
                Err("SetForegroundWindow 失败（可能为提权窗口，UIPI 边界）".to_string())
            } else {
                Ok(())
            }
        }
    }

    /// 激活后复核前台 HWND；失败恢复原焦点与最小化态。
    pub(crate) fn activate_window(hwnd: isize) -> Result<(), String> {
        activate_window_with(hwnd, &mut Win32WindowOps)
    }
}

#[cfg(windows)]
use imp::{activate_window, enumerate_windows};

/// 非 Windows：窗口切换为 Windows 固有语义——空表（非目标平台记档；
/// CI macos check 仅编译路径）。
#[cfg(not(windows))]
mod imp {
    pub(crate) fn enumerate_windows() -> Vec<super::WindowEntry> {
        Vec::new()
    }

    pub(crate) fn activate_window(_hwnd: isize) -> Result<(), String> {
        Err("窗口切换仅支持 Windows".to_string())
    }
}
#[cfg(not(windows))]
use imp::{activate_window, enumerate_windows};

#[cfg(test)]
mod tests;
