//! 窗口材质与 chrome：DWM 系统背景、明暗染色、圆角、描边、强调色。

use eframe::egui;

/// 窗口系统背景材质（v4.7 D31：Win11 22H2+ `DWMWA_SYSTEMBACKDROP_TYPE`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemBackdrop {
    /// 无材质（`DWMSBT_NONE`，不透明面板）。
    None,
    /// 云母（`DWMSBT_MAINWINDOW`）。
    Mica,
    /// 云母 Alt（`DWMSBT_TABBEDWINDOW`，M2 2026-09-20）：云母变体，色更浓、
    /// 对比更强；Win11 22H2+ 支持，旧系统应用失败走既有回退链。
    MicaAlt,
    /// 亚克力（`DWMSBT_TRANSIENTWINDOW`）。
    Acrylic,
}

/// M1（2026-09-20）：设置枚举 → DWM 类型的**唯一映射点**（参照 CmdPal
/// `BackdropStyles` 注册表思想）。调用方不再各自 `match`——新增材质档
/// 只需在 [`SystemBackdrop`] 与 [`crate::settings::Backdrop`] 各加一行。
impl From<crate::settings::Backdrop> for SystemBackdrop {
    fn from(b: crate::settings::Backdrop) -> Self {
        use crate::settings::Backdrop;
        match b {
            Backdrop::None => SystemBackdrop::None,
            Backdrop::Mica => SystemBackdrop::Mica,
            Backdrop::MicaAlt => SystemBackdrop::MicaAlt,
            Backdrop::Acrylic => SystemBackdrop::Acrylic,
        }
    }
}

/// 应用系统背景材质到主面板窗口（v4.7 D31，设计稿 8.1「材质效果」行）。
///
/// 返回 `false` = API 不支持或调用失败（Win10 / Win11 22621 以下返回错误码），
/// 调用方必须回退不透明面板——降级不阻断（区别热键 fail-fast）。
#[cfg(windows)]
pub fn apply_system_backdrop(hwnd: isize, backdrop: SystemBackdrop) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW,
        DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    };
    let value: i32 = match backdrop {
        SystemBackdrop::None => DWMSBT_NONE,
        SystemBackdrop::Mica => DWMSBT_MAINWINDOW,
        SystemBackdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        SystemBackdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
    };
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            (&value) as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if hr != 0 {
        log::debug!(
            "[dd-gui] DWMWA_SYSTEMBACKDROP_TYPE 应用失败（hr=0x{:x}）→ 回退不透明面板",
            hr
        );
        return false;
    }
    true
}

#[cfg(not(windows))]
pub fn apply_system_backdrop(_hwnd: isize, _backdrop: SystemBackdrop) -> bool {
    false
}

/// 材质/窗口明暗染色跟随主题（`DWMWA_USE_IMMERSIVE_DARK_MODE` = 20，D31）。
/// best-effort：失败仅记日志（材质染色回退系统默认，不影响功能）。
#[cfg(windows)]
pub fn set_immersive_dark(hwnd: isize, dark: bool) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let value: i32 = dark as i32;
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&value) as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if hr != 0 {
        log::debug!(
            "[dd-gui] DWMWA_USE_IMMERSIVE_DARK_MODE 应用失败（hr=0x{:x}）",
            hr
        );
        return false;
    }
    true
}

#[cfg(not(windows))]
pub fn set_immersive_dark(_hwnd: isize, _dark: bool) -> bool {
    false
}

/// 窗口 chrome 应用（M3/M4，2026-09-13，参考 DeskBox 材质能力清单）：
/// - **圆角**：`DWMWA_WINDOW_CORNER_PREFERENCE` 按设置三档（P3，2026-09-13：
///   圆角 `DWMWCP_ROUND` ≈8px 对齐设计 token `window_corner_radius = 8` /
///   小圆角 `DWMWCP_ROUNDSMALL` ≈4px / 方角 `DWMWCP_DONOTROUND`）——无边框
///   工具窗在 Win11 上是否默认圆角取决于系统对窗口样式的判定，行为不定；
///   显式设置后跨机型确定。设置页改选时由 `apply_corner_pref` 重调（DWM
///   属性幂等，与 egui 帧内容无关，无防闪面）；
/// - **禁过渡**：`DWMWA_TRANSITIONS_FORCEDISABLED`——唤起/隐藏瞬时（A1 验收
///   语义），不随系统「窗口动画」设置漂移（DeskBox 有动画开关；启动器场景
///   无「要动画」的需求面，直接禁用并记档，不做设置项）。
///
/// 两属性均为 Win11 文档化 DWM 属性；失败（Win10 / 22621 以下）仅记日志
/// 跳过，行为与既往一致。首次调用由 `refresh_backdrop` 以 `chrome_applied`
/// 旗标执行，与材质选择无关（无材质/不透明路径同样圆角）。
#[cfg(windows)]
pub fn apply_window_chrome(hwnd: isize, corner: crate::settings::CornerPref) {
    use crate::settings::CornerPref;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
    };
    let corner: i32 = match corner {
        CornerPref::Round => DWMWCP_ROUND,
        CornerPref::Small => DWMWCP_ROUNDSMALL,
        CornerPref::Square => DWMWCP_DONOTROUND,
    };
    unsafe {
        let hr = DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner) as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if hr != 0 {
            log::debug!(
                "[dd-gui] DWMWA_WINDOW_CORNER_PREFERENCE 应用失败（hr=0x{:x}），保持系统默认圆角",
                hr
            );
        }
        let disable: i32 = 1;
        let hr = DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&disable) as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if hr != 0 {
            log::debug!(
                "[dd-gui] DWMWA_TRANSITIONS_FORCEDISABLED 应用失败（hr=0x{:x}）",
                hr
            );
        }
    }
}

/// 非 Windows 平台无对应语义，空实现（调用点恒安全）。
#[cfg(not(windows))]
pub fn apply_window_chrome(_hwnd: isize, _corner: crate::settings::CornerPref) {}

/// 唤起亮窗闸门（2026-12-07）：`DWMWA_CLOAK`（= 13，Win8 起文档化）。
///
/// cloak 后窗口仍满足 `IsWindowVisible`（winit/eframe 照常出帧绘制），但 DWM
/// 不参与合成 → 用户看不到。用于「新尺寸首帧还没画完就别亮窗」：eframe 0.36
/// 每帧先 present 再应用 `ViewportCommand`，同帧 `Visible(true)+InnerSize` 会
/// 先亮出未绘制的表面（真机实测 220ms 均匀灰白空白面板）。返回是否设置成功；
/// 失败仅记日志，调用方按「未 cloaked」继续（退化为旧行为，不会不显示）。
#[cfg(windows)]
pub fn set_window_cloaked(hwnd: isize, cloaked: bool) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    let value: i32 = i32::from(cloaked);
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_CLOAK as u32,
            (&value) as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if hr != 0 {
        log::debug!("[dd-gui] DWMWA_CLOAK({cloaked}) 应用失败（hr=0x{hr:x}）→ 按未 cloaked 处理");
        return false;
    }
    true
}

/// 非 Windows 平台无 cloak 语义，返回 false（调用方按未 cloaked 处理）。
#[cfg(not(windows))]
pub fn set_window_cloaked(_hwnd: isize, _cloaked: bool) -> bool {
    false
}

/// 读回 `DWMWA_CLOAK` 当前值（2026-12-07 常驻窗口方案）。
///
/// 读回属**非文档化行为**（设置是文档化的，读取在 Win10/11 实测可用）：
/// 返回 `None` = API 不可用/调用失败 → 调用方把校验降级为「不校验」，
/// 功能不受影响，只少一层保险。
#[cfg(windows)]
pub fn get_window_cloaked(hwnd: isize) -> Option<bool> {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAK};
    let mut value: i32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd as HWND,
            DWMWA_CLOAK as u32,
            (&mut value) as *mut i32 as *mut core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if hr != 0 {
        log::debug!("[dd-gui] DWMWA_CLOAK 读回失败（hr=0x{hr:x}）→ 校验降级为不校验");
        return None;
    }
    Some(value != 0)
}

#[cfg(not(windows))]
pub fn get_window_cloaked(_hwnd: isize) -> Option<bool> {
    None
}

/// 设置 cloak 并读回校验（2026-12-07 常驻窗口方案）：读回不可用时按
/// `DwmSetWindowAttribute` 的返回值判定。返回实际是否处于期望状态。
#[cfg(windows)]
pub fn set_window_cloaked_verified(hwnd: isize, cloaked: bool) -> bool {
    if !set_window_cloaked(hwnd, cloaked) {
        return false;
    }
    match get_window_cloaked(hwnd) {
        Some(actual) => actual == cloaked,
        None => true, // 读回不可用：按设置成功处理（少一层保险，不阻断）
    }
}

#[cfg(not(windows))]
pub fn set_window_cloaked_verified(_hwnd: isize, _cloaked: bool) -> bool {
    false
}

/// 首次显形：`ShowWindow(SW_SHOWNOACTIVATE)`——常驻窗口方案里**唯一**一次
/// 「把窗口变成可见」的调用（不激活、不抢焦点，开机自启场景必需）。
///
/// 调用方（首帧 ui）必须先 cloak 再调用本函数：窗口出生在屏幕外且已 cloak，
/// 这一步只是让 OS 侧 `WS_VISIBLE` 就位，用户看不到任何像素。
#[cfg(windows)]
pub fn show_without_activate(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    unsafe { ShowWindow(hwnd as HWND, SW_SHOWNOACTIVATE) != 0 }
}

#[cfg(not(windows))]
pub fn show_without_activate(_hwnd: isize) -> bool {
    false
}

/// 系统最小化检测（`IsIconic`）：Win+D / 最小化会销毁 DWM 重定向表面，
/// 常驻窗口方案下必须检测并恢复（见方案 §7 #21）。
#[cfg(windows)]
pub fn is_window_iconic(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    unsafe { IsIconic(hwnd as HWND) != 0 }
}

#[cfg(not(windows))]
pub fn is_window_iconic(_hwnd: isize) -> bool {
    false
}

/// 撤销系统最小化（`ShowWindow(SW_SHOWNOACTIVATE)`）。
///
/// 刻意不用方案原文的 `SW_RESTORE`：后者**会激活窗口**——常驻窗口在隐藏态
/// 被 Win+D 最小化后，恢复动作若抢前台会把用户当前窗口踢掉。`SW_SHOWNOACTIVATE`
/// 同样把最小化窗口还原到最近位置，但不激活（cloak 仍为 on，用户看不到）。
/// 恢复后表面已重建，调用方必须作废就绪帧（下次唤起走 fallback 闸门）。
#[cfg(windows)]
pub fn restore_iconic_window(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    unsafe { ShowWindow(hwnd as HWND, SW_SHOWNOACTIVATE) != 0 }
}

#[cfg(not(windows))]
pub fn restore_iconic_window(_hwnd: isize) -> bool {
    false
}

/// 当前系统前台窗口（HWND），用于 `show()` 记录、「hide()` 归还焦点。
#[cfg(windows)]
pub fn foreground_window() -> Option<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_null()).then_some(hwnd as isize)
}

#[cfg(not(windows))]
pub fn foreground_window() -> Option<isize> {
    None
}

/// 归还前台：仅当**当前前台仍是本窗口**时，把前台交还给 `previous`。
///
/// 常驻 + cloak 后 `SW_HIDE` 的副作用（把前台还给上一个窗口）消失了：
/// 用户按 Esc 隐藏后，键盘焦点仍留在已经隐形的面板上，输入会「掉进空处」。
/// 这里补回该语义。反向约束同样重要：失焦自动隐藏路径下前台已切走，
/// 此时**不能**抢回 `previous`，否则会把用户刚切到的窗口踢掉——故先校验
/// `GetForegroundWindow() == hwnd`。
#[cfg(windows)]
pub fn restore_foreground_if_ours(hwnd: isize, previous: Option<isize>) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
    let Some(previous) = previous else {
        return;
    };
    if previous == hwnd {
        return; // 记录点自身已是本窗口：无可归还
    }
    unsafe {
        if GetForegroundWindow() == hwnd as HWND {
            let _ = SetForegroundWindow(previous as HWND);
        }
    }
}

#[cfg(not(windows))]
pub fn restore_foreground_if_ours(_hwnd: isize, _previous: Option<isize>) {}

/// 抢前台（方案 D7，三级降级）——**必须在 cloak off 之后调用**：
/// cloaked 窗口无法被激活。
///
/// 顺序（2026-12-07 真机实测后调整，见方案 §17）：先 `SetForegroundWindow`
/// （WM_HOTKEY 刚投递，系统给前台权限，通常直接成功）再加最多 2ms 的短轮询
/// 确认——前台切换是**异步**的，立刻读 `GetForegroundWindow` 往往还是旧窗口；
/// 然后 `BringWindowToTop` + `SetActiveWindow`（同线程，无阻塞）；最后才
/// `AttachThreadInput` 借用前台线程——**它是同步的**，前台线程忙碌时一次可拖住
/// 20–30ms（实测：探针进程在前台忙采样时，抢前台耗时 27–32ms），所以只作为
/// 最后兜底，且前台线程无响应（`IsHungAppWindow`）时跳过。
///
/// 判定一律看 `GetForegroundWindow() == hwnd`，不信 `SetForegroundWindow` 的
/// 返回值（文档明确不可靠）。全失败返回 false，调用方计数 + WARN，UI 线程
/// 下一帧的 `ViewportCommand::Focus` 作为补偿。
#[cfg(windows)]
pub fn activate_window(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsHungAppWindow,
        SetForegroundWindow,
    };

    let is_foreground = || unsafe { GetForegroundWindow() == hwnd as HWND };
    // 前台切换是异步的：最多等 `budget_ms` 让 `GetForegroundWindow` 追上。
    let wait_foreground = |budget_ms: u64| -> bool {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(budget_ms);
        loop {
            if is_foreground() {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };

    if is_foreground() {
        return true;
    }
    unsafe {
        let _ = SetForegroundWindow(hwnd as HWND);
    }
    if wait_foreground(4) {
        return true;
    }
    // 二级：同线程激活（无跨线程同步，毫秒级）
    unsafe {
        let _ = BringWindowToTop(hwnd as HWND);
        let _ = SetActiveWindow(hwnd as HWND);
    }
    if wait_foreground(4) {
        return true;
    }
    // 三级：借用前台线程输入状态（最后的兜底；前台线程无响应则跳过）。
    // 这是同步调用，前台线程忙时可能拖住数十毫秒 → 记日志便于排障。
    let t_attach = std::time::Instant::now();
    let mut attached = false;
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_null() && IsHungAppWindow(fg) == 0 {
            let mut fg_pid = 0u32;
            let fg_tid = GetWindowThreadProcessId(fg, &mut fg_pid);
            let our_tid = GetCurrentThreadId();
            if fg_tid != 0 && fg_tid != our_tid && AttachThreadInput(fg_tid, our_tid, 1) != 0 {
                attached = true;
                let _ = SetForegroundWindow(hwnd as HWND);
                let _ = AttachThreadInput(fg_tid, our_tid, 0);
            }
        }
    }
    log::debug!(
        "[dd-gui] 抢前台降级到 AttachThreadInput：attached={attached} 耗时 {}µs",
        t_attach.elapsed().as_micros()
    );
    wait_foreground(4)
}

#[cfg(not(windows))]
pub fn activate_window(_hwnd: isize) -> bool {
    false
}

/// 面板外描边（M2，2026-09-13）：`DWMWA_BORDER_COLOR`（= 34，Win11 文档化）。
/// 材质生效时 1px 实色描边压在窗口边缘——Mica 染色极淡，面板边界与桌面易融，
/// 描边给出可辨轮廓，且跟随 [`apply_window_chrome`] 的圆角形状（DWM 自绘、
/// 贴窗口形状，无 egui 自绘描边的圆角缺口问题）。取色复用 `Palette::
/// border_strong` token（暗 0x666666 / 亮 0xd1d1d1），不造新色。`None` →
/// `DWMWA_BORDER_COLOR_NONE`（0xFFFFFFFE）停画。注意 COLORREF 无 alpha
/// （0x00BBGGRR，传入色的 alpha 被忽略）；Win10 无此属性失败跳过。
/// 幂等：材质/主题切换时由 `refresh_backdrop`/`apply_theme_pref` 重设。
#[cfg(windows)]
pub fn set_window_border(hwnd: isize, color: Option<egui::Color32>) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR};
    const BORDER_COLOR_NONE: u32 = 0xFFFF_FFFE;
    let value: u32 = match color {
        Some(c) => (c.b() as u32) << 16 | (c.g() as u32) << 8 | c.r() as u32,
        None => BORDER_COLOR_NONE,
    };
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_BORDER_COLOR as u32,
            (&value) as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    if hr != 0 {
        log::warn!("[dd-gui] DWMWA_BORDER_COLOR 应用失败（hr=0x{:x}）", hr);
    }
}

/// 非 Windows 平台无对应语义，空实现（调用点恒安全）。
#[cfg(not(windows))]
pub fn set_window_border(_hwnd: isize, _color: Option<egui::Color32>) {}

/// 系统强调色（P4，2026-09-13）：`DwmGetColorizationColor`（dwmapi，
/// `Win32_Graphics_Dwm` 特性已启用）——DWM 色彩化色 ≈ 用户在系统设置里选的
/// 强调色（DeskBox 用 WinRT `UISettings`；此处取等价近似，不引入 WinRT 依赖）。
/// 返回 `None` = 调用失败，调用方回落 `Palette::accent`。
///
/// COLORREF 为 `0x00BBGGRR`（无 alpha，与 [`set_window_border`] 同约定）；
/// `pfOpaqueBlend = FALSE` 表示 DWM 对该色做透明混合——色相不变，1px 描边
/// 小面积上混合差量不可辨，忽略该标志直接取色。
#[cfg(windows)]
pub fn system_accent_color() -> Option<egui::Color32> {
    use windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor;
    let mut colorref: u32 = 0;
    let mut opaque: i32 = 0;
    // SAFETY：两个出参指针均为本地变量，HRESULT 判定后使用。
    let hr = unsafe { DwmGetColorizationColor(&mut colorref, &mut opaque) };
    if hr != 0 {
        log::debug!(
            "[dd-gui] DwmGetColorizationColor 失败（hr=0x{hr:x}），强调色描边回落 Palette::accent"
        );
        return None;
    }
    Some(egui::Color32::from_rgb(
        (colorref & 0xFF) as u8,
        ((colorref >> 8) & 0xFF) as u8,
        ((colorref >> 16) & 0xFF) as u8,
    ))
}

/// 非 Windows 平台无对应语义：恒 `None`（调用方恒走 `Palette::accent` 回落）。
#[cfg(not(windows))]
pub fn system_accent_color() -> Option<egui::Color32> {
    None
}

/// UTF-16 NUL 结尾宽字符串（windows-sys 0.61 无 wide_string! 宏，本地辅助）。
#[cfg(windows)]
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
