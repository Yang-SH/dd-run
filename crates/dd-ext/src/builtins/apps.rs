//! dd-ext-apps —— 内置「应用启动」扩展（`com.ddrun.apps`，⚙️ 平台相关）。
//!
//! 功能（M4 A10 核对点：Apps 枚举真实应用）：
//! - 顶层命令 = 枚举的本地应用列表（进程内缓存 + **30 s 窗口门控重枚举**，
//!   N15：新装应用免重启；窗口期满唤起即全量重枚举）；
//! - **Windows**（对齐 PowerToys CmdPal「All Apps」的行为）：
//!   - 主源：`shell:AppsFolder`（`FOLDERID_AppsFolder`）Shell 枚举——拿到的是
//!     **应用本体**（UWP/打包应用 + 桌面应用），显示名与应用图标均由 Shell 解析，
//!     无 PATH exe 噪音、无「快捷方式」字样；
//!   - 兜底：`%APPDATA%` / `%ProgramData%` 的「开始菜单」根递归 `*.lnk` / `*.url`
//!     （含 `Programs` 子树与「固定到开始」的根级项）；`.lnk` 经
//!     `IShellLinkW::GetPath` 解析目标，**仅收录目标为 `.exe` 的项**（过滤
//!     帮助文档/安装器等非应用链接），图标与副标题取目标 exe；`.url` 协议
//!     快捷方式（Steam `steam://rungameid/...` 等）仅收录**已安装**游戏
//!     （据 `steamapps/appmanifest_<appid>.acf` 判定，过滤已购未装项），
//!     图标取自 `.url` 的 `IconFile` .ico（未安装项无 ico，过滤即规避无图标）；
//!   - 图标：`IShellItemImageFactory::GetImage(48, SIIGBF_ICONONLY)`（UWP 与
//!     .lnk 目标应用统一走此链路；.lnk 回退 `SHGetFileInfoW` 32px），alpha 按
//!     per-pixel / AND 掩码正确生成（参考 ueli 的高质量图标显示）；
//! - invoke：AppsFolder 项 → `explorer shell:AppsFolder\<parsing>`；`.lnk` / `.url` →
//!   [`crate::win_launch::shell_open`]（`ShellExecuteW(open)`，**不经 cmd.exe**——
//!   S-01 加固，见 `docs/security-audit-2026-09-23.md` §3.1）→ `Dismiss`。
//!   ⚠️ 启动路径**禁止**改回 `cmd /C start`：那是跨层引号错配型命令注入的入口，
//!   回归护栏见 `crate::win_launch::tests::launch_path_does_not_use_cmd`。
//!
//! `frozen=false`：应用列表随安装/卸载变化，属 fresh——宿主不落 frozen 桩、
//! 每次冷启动 warm 拉取（与 [`docs/m4-record.md`](../../docs/m4-record.md) P4 语义一致）。
//!
//! 平台策略（P4 决策：Windows 优先）：macOS（`/Applications`）与 Linux
//! （`.desktop` + PATH）为**编译恒成立占位**，待对应平台轮实现。
//! 参考实现：[`docs/m4-record.md`](../../docs/m4-record.md) P4 决策。

#[cfg(windows)]
use crate::Effect;
use crate::{i18n::tr, ExtensionSpec};
use dd_protocol::messages::InvokeParams;
use dd_protocol::model::{CommandItem, CommandResult};
#[cfg(windows)]
use dd_protocol::model::{CommandRef, Icon, IconKind};

/// 稳定版「UTF-16 LE 字节 → String」解码。
/// `String::from_utf16le_lossy` 在稳定工具链上仍受 `str_from_utf16_endian`
/// feature gate 限制，这里手写等价实现（LE 字节 → u16 → 稳定的
/// `String::from_utf16_lossy`），避免引入 nightly 依赖。
#[cfg(windows)]
fn from_utf16le_lossy(bytes: &[u8]) -> String {
    let mut v = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        v.push(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
        i += 2;
    }
    String::from_utf16_lossy(&v)
}

/// N2（2026-10-04）：宿主注入的**用户屏蔽名单**（内存通道；websearch 引擎表
/// `set_configured_engines_json` 同款先例——in-process 内置对 `entry.env`
/// 不敏感）。值为逗号分隔的显示名片段；`None` = 未配置/已清空。
static CONFIGURED_BLOCKLIST: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// 宿主聚合线程调用：注入/清除用户屏蔽名单（每次重聚合全量覆写）。
pub fn set_configured_blocklist(text: Option<String>) {
    *CONFIGURED_BLOCKLIST
        .write()
        .unwrap_or_else(|e| e.into_inner()) = text;
}

/// 读取当前注入的屏蔽名单原文（`sys::user_blocklist` 解析消费）。
#[cfg(windows)]
fn configured_blocklist_text() -> Option<String> {
    CONFIGURED_BLOCKLIST
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.apps",
        display_name: tr("应用", "Apps"),
        description: tr(
            "枚举并启动本地应用（AppsFolder 应用本体 + 开始菜单 .lnk 兜底）",
            "Enumerate and launch local apps (AppsFolder apps + Start menu .lnk fallback)",
        ),
        // 应用列表随安装/卸载变化 → fresh（不落 frozen 桩，见模块文档）
        frozen: false,
        has_fallback: false,
        capabilities: &[],
        log_tag: "dd-ext-apps",
        pages: None, // 应用枚举为顶层命令，无子页（§6.3）
        top_level: sys::top_level_commands,
        fallback: None,
        invoke: sys::handle_invoke,
    }
}

/// N15 应用缓存重枚举窗口；宿主唤起门控与扩展侧共用。
pub const REENUM_MIN_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

/// 宿主每次用户唤起时要求「绕过 30 s 窗口做一次变更检查」的代际计数。
/// 检查仍走 Shell 脏标记 + 开始菜单签名，未变化时复用快照。
#[cfg(windows)]
static APP_REFRESH_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 宿主调用：请求下一次应用枚举绕过 30 s 窗口检查（非 Windows 为 no-op）。
pub fn request_reenumeration() {
    #[cfg(windows)]
    APP_REFRESH_GENERATION.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

/// 平台枚举与启动（按 OS 分实现）。
#[cfg(windows)]
mod sys {
    use super::*;
    use crate::shell_icon;
    use std::collections::HashSet;
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::OnceLock;

    use windows_sys::core::{GUID, HRESULT};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, SIZE, WPARAM};
    // DeleteDC / GDI 位图读取已上移 `crate::shell_icon`（2026-09-19）；此处仅留
    // 工厂链路自用的句柄释放。
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows_sys::Win32::UI::Shell::{
        BHID_SFObject, FOLDERID_AppsFolder, SHCNRF_InterruptLevel, SHCNRF_NewDelivery,
        SHCNRF_ShellLevel, SHChangeNotifyEntry, SHChangeNotifyRegister, SHCreateItemFromIDList,
        SHCreateItemFromParsingName, SHCreateItemWithParent, SHGetKnownFolderIDList,
        SHCNE_ASSOCCHANGED, SHCNE_CREATE, SHCNE_DELETE, SHCNE_UPDATEDIR, SHCNE_UPDATEITEM,
        SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_NONFOLDERS, SIGDN_DESKTOPABSOLUTEPARSING,
        SIGDN_NORMALDISPLAY, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyIcon, DispatchMessageW, GetMessageW,
        RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, WM_APP, WNDCLASSW,
    };

    /// 结果列表上限：避免异常环境产生超大首屏（截断并记日志）。
    const MAX_APPS: usize = 400;
    /// 目标图标边长（px）。48px 来自 `SHIL_EXTRALARGE` 档，20px 展示格下采样后
    /// 边缘平滑（ueli 同档位）；GetImage 允许返回更大图（BIGGERSIZEOK）。
    const ICON_SIZE: u32 = 48;
    /// 图标回落占位 glyph（Segoe MDL2 "Apps" U+E7C4）。
    const FALLBACK_GLYPH: &str = "\u{E7C4}";

    // ────────────────────────────────────────────────────────────────
    // 手绘 COM vtable（windows-sys 不生成接口结构与 IID；IID 为 shobjidl_core /
    // thumbcache 中稳定公开值）。COM 对象以 *mut c_void 携带，lpVtbl 位于偏移 0。
    // ────────────────────────────────────────────────────────────────

    // COM vtable 函数指针必须为 `extern "system"` ABI（Rust 默认 ABI 不保证与 C 兼容）。
    type FnQueryInterface = unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const GUID,
        *mut *mut core::ffi::c_void,
    ) -> HRESULT;
    type FnAddRef = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
    type FnRelease = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;

    /// 所有 COM 接口共享的前三槽（QI/AddRef/Release）——按偏移 0 直接解释。
    #[repr(C)]
    struct ComUnknownVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
    }

    /// `IShellItem`（shobjidl_core）。
    #[repr(C)]
    struct IShellItemVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        bind_to_handler: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut core::ffi::c_void, // IBindCtx*
            *const GUID,            // bhid
            *const GUID,            // riid
            *mut *mut core::ffi::c_void,
        ) -> HRESULT,
        get_parent: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut *mut core::ffi::c_void,
        ) -> HRESULT,
        get_display_name:
            unsafe extern "system" fn(*mut core::ffi::c_void, i32, *mut *mut u16) -> HRESULT,
        get_attributes: unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut u32) -> HRESULT,
        compare: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut core::ffi::c_void,
            u32,
            *mut i32,
        ) -> HRESULT,
    }

    /// `IShellItemImageFactory`（thumbcache）。
    #[repr(C)]
    struct IShellItemImageFactoryVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        get_image:
            unsafe extern "system" fn(*mut core::ffi::c_void, SIZE, i32, *mut HBITMAP) -> HRESULT,
    }

    /// `IShellFolder`（shobjidl_core）。仅使用 EnumObjects（槽 4）；
    /// 未调用的槽按指针占位（布局仅要求槽位大小一致）。
    #[repr(C)]
    struct IShellFolderVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        parse_display_name: *const core::ffi::c_void,
        enum_objects: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            windows_sys::Win32::Foundation::HWND,
            u32, // SHCONTF
            *mut *mut core::ffi::c_void,
        ) -> HRESULT,
        bind_to_object: *const core::ffi::c_void,
        get_display_name_of: *const core::ffi::c_void,
        get_attributes_of: *const core::ffi::c_void,
        get_ui_object_of: *const core::ffi::c_void,
        create_view_object: *const core::ffi::c_void,
        set_name_of: *const core::ffi::c_void,
    }

    /// `IEnumIDList`（shtypes/shobjidl_core）。
    #[repr(C)]
    struct IEnumIDListVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        next: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            u32,
            *mut *mut ITEMIDLIST,
            *mut u32,
        ) -> HRESULT,
        skip: *const core::ffi::c_void,
        reset: *const core::ffi::c_void,
        clone: *const core::ffi::c_void,
    }

    /// `IShellLinkW`（shobjidl_core）。仅使用 GetPath（槽 3），其余槽不访问。
    #[repr(C)]
    struct IShellLinkWVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        get_path: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut u16,               // pszFile
            i32,                    // cch
            *mut core::ffi::c_void, // WIN32_FIND_DATAW*
            u32,                    // fFlags（SLGP_*）
        ) -> HRESULT,
        // 槽 4–9（GetIDList/SetIDList/GetDescription/SetDescription/
        // GetWorkingDirectory/SetWorkingDirectory）不使用，占位保持 vtbl 偏移正确
        // （IShellLinkW IDL 槽序：GetPath=3, GetIDList=4, SetIDList=5,
        //   GetDescription=6, SetDescription=7, GetWorkingDirectory=8,
        //   SetWorkingDirectory=9, GetArguments=10, SetArguments=11, …）
        _slots_4_to_9: [*const core::ffi::c_void; 6],
        // 槽 10：GetArguments(pszArgs, cch)——同 exe 多参数快捷方式（如米哈游
        // 启动器按游戏分发）依赖启动参数区分，同 exe 去重键需含参数。
        get_arguments: unsafe extern "system" fn(*mut core::ffi::c_void, *mut u16, i32) -> HRESULT,
    }

    /// `IPersistFile`（objidl）。仅使用 Load（槽 5），其余槽不访问。
    #[repr(C)]
    struct IPersistFileVtbl {
        query_interface: FnQueryInterface,
        add_ref: FnAddRef,
        release: FnRelease,
        get_class_id: *const core::ffi::c_void,
        is_dirty: *const core::ffi::c_void,
        load: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16, u32) -> HRESULT,
    }

    /// IID_IShellItem {43826D1E-E718-42EE-BC55-A1E261C37BFE}
    const IID_ISHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
    /// IID_IShellFolder {000214E6-0000-0000-C000-000000000046}
    const IID_ISHELL_FOLDER: GUID = GUID::from_u128(0x000214e6_0000_0000_c000_000000000046);
    /// IID_IShellItemImageFactory {BCC18B79-BA16-442F-80C4-8A59C30C463B}
    const IID_ISHELL_ITEM_IMAGE_FACTORY: GUID =
        GUID::from_u128(0xbcc18b79_ba16_442f_80c4_8a59c30c463b);
    /// IID_IShellLinkW {000214F9-0000-0000-C000-000000000046}
    const IID_ISHELL_LINKW: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    /// IID_IPersistFile {0000010B-0000-0000-C000-000000000046}
    const IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    /// CLSID_ShellLink {00021401-0000-0000-C000-000000000046}
    const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);

    /// QI：任意 COM 对象按前三槽调用 QueryInterface。
    unsafe fn com_qi(unk: *mut core::ffi::c_void, iid: &GUID) -> Option<*mut core::ffi::c_void> {
        let vt: *const ComUnknownVtbl = *(unk as *const *const ComUnknownVtbl);
        let mut out: *mut core::ffi::c_void = std::ptr::null_mut();
        if ((*vt).query_interface)(unk, iid, &mut out) == 0 && !out.is_null() {
            Some(out)
        } else {
            None
        }
    }

    /// Release（引用计数减一，返回值无意义）。
    unsafe fn com_release(unk: *mut core::ffi::c_void) {
        let vt: *const ComUnknownVtbl = *(unk as *const *const ComUnknownVtbl);
        ((*vt).release)(unk);
    }

    // ────────────────────────────────────────────────────────────────
    // 应用项模型
    // ────────────────────────────────────────────────────────────────

    /// 启动方式（AppsFolder 项为应用本体；.lnk 为兜底；.url 为协议快捷方式兜底）。
    enum Launch {
        /// `explorer shell:AppsFolder\<parsing>`：UWP/打包应用与 AppsFolder 注册的桌面应用。
        AppsFolder(String),
        /// 经典 .lnk：`cmd /c start`（CreateProcess 不解析 .lnk）。
        Lnk(PathBuf),
        /// 协议快捷方式 `.url`（Steam `steam://rungameid/...` 等）：`cmd /c start`
        /// 走 Windows shell 协议解析。Steam 游戏 / Epic 自定义协议 / 网页快捷方式通用。
        Url(String),
    }

    /// 一条应用项（图标在枚举期即解析完成，落盘 PNG 或回落 glyph）。
    struct App {
        /// 显示名（不含 .lnk/.exe 后缀）
        title: String,
        /// 副标题：AppsFolder 应用留空（PowerToys 同款干净列表）；.lnk 显示其路径
        subtitle: Option<String>,
        /// 已解析图标
        icon: Icon,
        launch: Launch,
        /// Steam 游戏标记（开始菜单 `steam://` 协议快捷方式）：经 `top_level_from`
        /// 转成机器标签 `"steam"`，宿主「搜索 Steam 游戏」开关据此过滤
        ///（协议零改动，同文件搜索 `"files"` 标签先例）。
        steam: bool,
    }

    struct AppCacheInner {
        apps: std::sync::Arc<Vec<App>>,
        enumerated_at: std::time::Instant,
        start_menu_signature: u64,
        enumeration_failed: bool,
        /// 已消费的宿主强制检查代际；变化时绕过 30 s 快路径。
        refresh_generation: u64,
    }

    static APP_CACHE: OnceLock<std::sync::RwLock<Option<AppCacheInner>>> = OnceLock::new();

    const APPS_FOLDER_CHANGE_MESSAGE: u32 = WM_APP + 0x4D1;
    static APPS_FOLDER_DIRTY: AtomicBool = AtomicBool::new(true);
    static APPS_FOLDER_WATCH_READY: AtomicBool = AtomicBool::new(false);
    static APPS_FOLDER_WATCH_ACTIVE: AtomicBool = AtomicBool::new(false);
    static APPS_FOLDER_WATCHER: OnceLock<()> = OnceLock::new();

    unsafe extern "system" fn apps_folder_window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == APPS_FOLDER_CHANGE_MESSAGE {
            APPS_FOLDER_DIRTY.store(true, Ordering::Release);
            return 0;
        }
        DefWindowProcW(hwnd, message, wparam, lparam)
    }

    fn run_apps_folder_watcher() {
        unsafe {
            let class_name: Vec<u16> = std::ffi::OsStr::new("ddrunAppsFolderWatcher\0")
                .encode_wide()
                .collect();
            let instance = GetModuleHandleW(std::ptr::null());
            let window_class = WNDCLASSW {
                lpfnWndProc: Some(apps_folder_window_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&window_class);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if hwnd.is_null()
                || SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, std::ptr::null_mut(), &mut pidl)
                    != 0
            {
                APPS_FOLDER_WATCH_READY.store(true, Ordering::Release);
                return;
            }
            let entry = SHChangeNotifyEntry {
                pidl,
                fRecursive: 1,
            };
            // Shell 注册项在进程生命周期内持有该 PIDL。
            let events = (SHCNE_CREATE
                | SHCNE_DELETE
                | SHCNE_UPDATEDIR
                | SHCNE_UPDATEITEM
                | SHCNE_ASSOCCHANGED) as i32;
            let sources = SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery;
            let registration = SHChangeNotifyRegister(
                hwnd,
                sources,
                events,
                APPS_FOLDER_CHANGE_MESSAGE,
                1,
                &entry,
            );
            APPS_FOLDER_WATCH_ACTIVE.store(registration != 0, Ordering::Release);
            APPS_FOLDER_WATCH_READY.store(true, Ordering::Release);
            if registration == 0 {
                return;
            }
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            APPS_FOLDER_WATCH_ACTIVE.store(false, Ordering::Release);
        }
    }

    fn ensure_apps_folder_watcher() {
        APPS_FOLDER_WATCHER.get_or_init(|| {
            std::thread::spawn(run_apps_folder_watcher);
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !APPS_FOLDER_WATCH_READY.load(Ordering::Acquire) {
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::yield_now();
        }
    }

    fn start_menu_signature() -> u64 {
        start_menu_signature_for_roots(&start_menu_roots())
    }

    fn start_menu_signature_for_roots(roots: &[PathBuf]) -> u64 {
        let mut stack = roots.to_vec();
        let mut entries = Vec::new();
        while let Some(dir) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if file_type.is_dir() {
                    stack.push(path);
                } else if matches!(
                    path.extension().and_then(|value| value.to_str()),
                    Some("lnk" | "url")
                ) {
                    if let Ok(meta) = entry.metadata() {
                        entries.push((path, meta.len(), meta.modified().ok()));
                    }
                }
            }
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let mut hasher = DefaultHasher::new();
        for (path, len, modified) in entries {
            path.hash(&mut hasher);
            len.hash(&mut hasher);
            modified.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// N15 纯门控（可单测）：无缓存 → 必检查；有缓存且距上次检查 < 间隔 →
    /// 复用快照；窗口期满 → 检查 Shell/文件签名并按需重枚举。
    fn should_reenumerate(cached_at: Option<std::time::Instant>, now: std::time::Instant) -> bool {
        match cached_at {
            None => true,
            Some(t) => now.duration_since(t) >= REENUM_MIN_INTERVAL,
        }
    }

    /// 缓存可复用 = 窗口未过期且宿主未请求强制检查。
    fn cache_reusable(
        cached: &AppCacheInner,
        current_generation: u64,
        now: std::time::Instant,
    ) -> bool {
        cached.refresh_generation == current_generation
            && !should_reenumerate(Some(cached.enumerated_at), now)
    }

    /// 应用列表快照（N15：30 s 窗口门控重枚举）。
    ///
    /// AppsFolder 由 Shell 变更通知标记脏态，开始菜单由文件签名标记变化；两者
    /// 都未变化时复用快照，避免每 30 秒支付一次全量 Shell 枚举成本。
    ///
    /// 返回 `Arc` 快照：读路径零拷贝（调用方 `top_level_commands` / invoke
    /// 索引寻址语义不变，`Arc<Vec<App>>` 自动解引用）。
    fn app_list() -> std::sync::Arc<Vec<App>> {
        let generation = APP_REFRESH_GENERATION.load(Ordering::Acquire);
        let cell = APP_CACHE.get_or_init(|| std::sync::RwLock::new(None));
        // 快路径：读锁下窗口未过期且无强制检查请求直接取
        //（PoisonError → 跳过快路径走慢路径恢复）。
        if let Ok(guard) = cell.read() {
            if let Some(inner) = guard.as_ref() {
                if cache_reusable(inner, generation, std::time::Instant::now()) {
                    return inner.apps.clone();
                }
            }
        }
        // 慢路径：写锁 + 双检（并发聚合可能已完成本次窗口的重枚举）
        let mut guard = cell.write().unwrap_or_else(|e| e.into_inner());
        if let Some(inner) = guard.as_ref() {
            if cache_reusable(inner, generation, std::time::Instant::now()) {
                return inner.apps.clone();
            }
        }
        ensure_apps_folder_watcher();
        let shell_changed = !APPS_FOLDER_WATCH_ACTIVE.load(Ordering::Acquire)
            || APPS_FOLDER_DIRTY.swap(false, Ordering::AcqRel);
        let signature = start_menu_signature();
        let dirty_during_check = APPS_FOLDER_DIRTY.load(Ordering::Acquire);
        if let Some(inner) = guard.as_mut() {
            if !shell_changed
                && !dirty_during_check
                && !inner.enumeration_failed
                && inner.start_menu_signature == signature
            {
                inner.enumerated_at = std::time::Instant::now();
                inner.refresh_generation = generation;
                return inner.apps.clone();
            }
        }
        let (apps, enumeration_failed) = negative_cached_with_status(enumerate_apps);
        let apps = std::sync::Arc::new(apps);
        *guard = Some(AppCacheInner {
            enumerated_at: std::time::Instant::now(),
            start_menu_signature: signature,
            enumeration_failed,
            apps: apps.clone(),
            refresh_generation: generation,
        });
        apps
    }

    /// R-04：枚举 + **负缓存**核心（`enumerate` 可注入供单测）。
    ///
    /// 内置扩展 panic 在宿主侧本有 M9 `catch_unwind` 兜底，但那不落缓存——枚举
    /// 体 panic 后下一次聚合会**重新支付**全量枚举（~400 应用 COM + 图标提取，
    /// 死 UNC 场景还可能再挂一次网络超时）。此处就地接住并落**负缓存**（空列表
    /// 随窗口落定）；N15 起恢复口径升级：窗口（30 s）期满的下一次聚合自动重试
    /// ——不再依赖重启宿主（R-04 原口径的放宽，语义更优）。
    #[cfg(test)]
    fn negative_cached(enumerate: impl FnOnce() -> Vec<App>) -> Vec<App> {
        negative_cached_with_status(enumerate).0
    }

    fn negative_cached_with_status(enumerate: impl FnOnce() -> Vec<App>) -> (Vec<App>, bool) {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(enumerate)) {
            Ok(apps) => (apps, false),
            Err(_) => {
                log::warn!("[dd-ext-apps] 应用枚举 panic——落负缓存，下次门控仍重试");
                (Vec::new(), true)
            }
        }
    }

    /// 全量应用枚举（原 `app_list` 的 `get_or_init` 闭包体逐字搬移）。
    fn enumerate_apps() -> Vec<App> {
        // Shell COM（SHCreateItem*/IShellItem）需要 COM 初始化；S_OK/S_FALSE 均可继续。
        unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        }

        let mut seen: HashSet<String> = HashSet::new();
        let mut seen_exe: HashSet<String> = HashSet::new();
        let mut apps: Vec<App> = Vec::new();

        // ① shell:AppsFolder：应用本体（UWP + 桌面应用），对齐 PowerToys CmdPal
        match collect_apps_folder(&mut apps, &mut seen) {
            Ok(n) => log::debug!("[dd-ext-apps] AppsFolder 枚举到 {n} 个应用"),
            Err(e) => {
                log::warn!("[dd-ext-apps] AppsFolder 枚举失败（仅用开始菜单 .lnk 兜底）：{e}")
            }
        }

        // ② 开始菜单 .lnk/.url 兜底（两个根，递归；按显示名去重，仅补 AppsFolder 缺席项）
        for root in start_menu_roots() {
            collect_lnk_fallback_from_root(root, &mut apps, &mut seen, &mut seen_exe);
        }

        // 按显示名排序（列表稳定、可预测）
        apps.sort_by_key(|a| a.title.to_lowercase());
        log::debug!(
            "[dd-ext-apps] 枚举到 {} 个应用{}",
            apps.len(),
            if apps.len() >= MAX_APPS {
                format!("（达到上限 {MAX_APPS}，已截断）")
            } else {
                String::new()
            }
        );
        apps
    }

    /// 递归枚举一个开始菜单根下的 `.lnk` / `.url` 兜底项。
    ///
    /// R-09 参数化：`root` 可注入——单测以临时目录合成 `.lnk` 夹具直接调用
    /// 本函数验证根级收录（Flowframes 回归）/ 子目录递归 / 目标 exe 过滤，
    /// 不再依赖本机安装状态；生产行为不变（`app_list` 仅改为逐根调用）。
    fn collect_lnk_fallback_from_root(
        root: PathBuf,
        apps: &mut Vec<App>,
        seen: &mut HashSet<String>,
        seen_exe: &mut HashSet<String>,
    ) {
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            if apps.len() >= MAX_APPS {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if apps.len() >= MAX_APPS {
                    break;
                }
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|s| s.to_str()) == Some("lnk") {
                    let Some(title) = file_stem(&path) else {
                        continue;
                    };
                    // 仅收录目标为 .exe 的快捷方式（应用本体）：过滤 .chm/.inf/
                    // 卸载器/帮助文档等非应用链接（真机反馈：TAP adapter 等混入）。
                    // 图标与副标题取目标 exe——消除「快捷方式箭头」覆盖图标
                    // （真机反馈：7-Zip 仍显示 lnk 箭头图标）。
                    let Some((target, args)) = lnk_target(&path) else {
                        continue;
                    };
                    if !is_exe(&target) {
                        continue;
                    }
                    // 安装附属工具过滤（设计稿 docs/apps-filtering-plan.md §3）：
                    // ① 目标 exe 黑名单（卸载器/更新器/崩溃报告/维护工具）；
                    // ② 标题关键词黑名单（双语，兜 ① 漏网）；
                    // ③ 同 exe+参数 去重（多个快捷方式指向同一「exe+参数」只留
                    //    首个，对齐 Flow Launcher ProgramsHasher 的
                    //    (ExecutablePath + Args) 分组；目标存在性校验已由
                    //    lnk_target 的 is_file 覆盖）。标题检查先于去重键消耗，
                    //    防止标题已被 AppsFolder 占用的快捷方式吃掉整组去重名额。
                    if is_junk_exe(&target) {
                        continue;
                    }
                    if is_junk_title(&title) {
                        continue;
                    }
                    if !seen.insert(title.to_lowercase()) {
                        continue;
                    }
                    if !seen_exe.insert(exe_dedup_key(&target, &args)) {
                        continue;
                    }
                    apps.push(App {
                        title,
                        subtitle: Some(target.display().to_string()),
                        icon: icon_or_glyph(unsafe { file_icon_png(&target) }),
                        launch: Launch::Lnk(path),
                        steam: false,
                    });
                } else if path.extension().and_then(|s| s.to_str()) == Some("url") {
                    // 协议快捷方式兜底：Steam 游戏 / Epic / 网页 / 自定义协议——开始菜单
                    // 大量以 `.url` 注册（Steam 自动生成的 steam://rungameid/...
                    // 形如 "45号电车"），AppsFolder 路径覆盖不到（被
                    // `Microsoft.AutoGenerated.*` 过滤跳过）。
                    let Some(title) = file_stem(&path) else {
                        continue;
                    };
                    let Some(url) = url_target(&path) else {
                        continue;
                    };
                    // 协议白名单（设计稿 §3.D，对齐 PowerToys Run 正则 /
                    // Flow Launcher builtin 协议表）：Steam 运行协议 +
                    // Epic 应用页 + 网页 http(s)；其余自定义协议多为
                    // 安装器自动生成的 PWA / 推广链接，不收录。
                    if !url_protocol_allowed(&url) {
                        continue;
                    }
                    // 仅收录已安装的 Steam 游戏：Steam 为库内所有游戏（含未安装）
                    // 生成 .url 快捷方式，未安装项既无 `appmanifest_<appid>.acf`、
                    // 其 IconFile 指向的 .ico 也不存在（表现为无图标）。未安装则跳过，
                    // 避免「已购未装」游戏混入列表（真机反馈：Cataclismo 未装却显示）。
                    if let Some(appid) = steam_appid(&url) {
                        if !is_steam_app_installed(&appid) {
                            continue;
                        }
                    }
                    // .url 通常带 IconFile 指向 .ico（Steam 缓存）——能抽图就抽，
                    // 否则回落通用 app glyph，避免图标覆盖率测试阈值失败。
                    let icon_png = url_icon_file(&path).and_then(|p| unsafe { file_icon_png(&p) });
                    if seen.insert(title.to_lowercase()) {
                        // 打标判据按 steam:// 前缀而非 appid：白名单放行 run/open/
                        // rungameid 三种形态，`steam_appid()` 仅解析 rungameid，
                        // 按 appid 会漏标（安装过滤仍走 appid 分支，两者职责分开）。
                        let steam = url.starts_with("steam://");
                        apps.push(App {
                            title,
                            subtitle: Some(url.clone()),
                            icon: icon_or_glyph(icon_png),
                            launch: Launch::Url(url),
                            steam,
                        });
                    }
                }
            }
        }
    }

    /// 枚举 `shell:AppsFolder`（应用本体），逐项产出 App 并按显示名去重。
    ///
    /// 链路（经典 Shell 枚举路径，规避 `BHID_EnumItems` 在部分系统上的
    /// `E_NOINTERFACE` 问题——实测 Win11 上该 handler 不可用）：
    /// `SHGetKnownFolderIDList(FOLDERID_AppsFolder)` → `SHCreateItemFromIDList`
    /// → `BindToHandler(BHID_SFObject, IID_IShellFolder)` → `EnumObjects`
    /// → `IEnumIDList::Next` → `SHCreateItemWithParent` 重建每项的 `IShellItem`。
    /// 每项：`GetDisplayName` 取显示名与 parsing name（= AppUserModelID），
    /// 图标经 `IShellItemImageFactory`（QI 自活动 item）抽 48px。
    fn collect_apps_folder(
        apps: &mut Vec<App>,
        seen: &mut HashSet<String>,
    ) -> Result<usize, String> {
        unsafe {
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, std::ptr::null_mut(), &mut pidl) != 0
            {
                return Err("SHGetKnownFolderIDList(FOLDERID_AppsFolder) 失败".to_string());
            }
            let mut folder: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = SHCreateItemFromIDList(pidl, &IID_ISHELL_ITEM, &mut folder);
            if hr != 0 {
                CoTaskMemFree(pidl as *const core::ffi::c_void);
                return Err(format!("SHCreateItemFromIDList: 0x{hr:08X}"));
            }

            let ivt: *const IShellItemVtbl = *(folder as *const *const IShellItemVtbl);
            let mut psf: *mut core::ffi::c_void = std::ptr::null_mut();
            let hr = ((*ivt).bind_to_handler)(
                folder,
                std::ptr::null_mut(),
                &BHID_SFObject,
                &IID_ISHELL_FOLDER,
                &mut psf,
            );
            if hr != 0 {
                com_release(folder);
                CoTaskMemFree(pidl as *const core::ffi::c_void);
                return Err(format!("BindToHandler(BHID_SFObject): 0x{hr:08X}"));
            }

            let fvt: *const IShellFolderVtbl = *(psf as *const *const IShellFolderVtbl);
            let mut enum_list: *mut core::ffi::c_void = std::ptr::null_mut();
            // SHCONTF：应用均为非文件夹项；带上 FOLDERS/INCLUDEHIDDEN 以防遗漏
            let grf = (SHCONTF_FOLDERS | SHCONTF_NONFOLDERS | SHCONTF_INCLUDEHIDDEN) as u32;
            let hr = ((*fvt).enum_objects)(psf, std::ptr::null_mut(), grf, &mut enum_list);
            if hr != 0 {
                com_release(psf);
                com_release(folder);
                CoTaskMemFree(pidl as *const core::ffi::c_void);
                return Err(format!("IShellFolder::EnumObjects: 0x{hr:08X}"));
            }

            let evt: *const IEnumIDListVtbl = *(enum_list as *const *const IEnumIDListVtbl);
            let mut pushed = 0usize;
            let mut batch: [*mut ITEMIDLIST; 32] = [std::ptr::null_mut(); 32];
            loop {
                let mut fetched: u32 = 0;
                // S_OK=0 继续取；S_FALSE=1 本批已取完（fetched 仍有效）；其余失败。
                let hr = ((*evt).next)(enum_list, 32, batch.as_mut_ptr(), &mut fetched);
                if hr != 0 && hr != 1 {
                    break;
                }
                for &child in &batch[..fetched as usize] {
                    if apps.len() < MAX_APPS {
                        let mut item: *mut core::ffi::c_void = std::ptr::null_mut();
                        if SHCreateItemWithParent(pidl, psf, child, &IID_ISHELL_ITEM, &mut item)
                            == 0
                            && !item.is_null()
                        {
                            if let (Some(title), Some(parsing)) = (
                                shell_item_display_name(item, SIGDN_NORMALDISPLAY),
                                shell_item_display_name(item, SIGDN_DESKTOPABSOLUTEPARSING),
                            ) {
                                // 过滤非应用项（真机反馈）：Applications 文件夹里混有
                                // ① 以文件路径为 parsing name 的快捷方式/文档（.txt/.url）；
                                // ② `Microsoft.AutoGenerated.*`——Shell 从 .lnk 自动注册的
                                //    伪应用 AUMID（非安装应用，目标多为脚本/文档）。
                                //    正式应用的 parsing name 是 AUMID 或短名（无路径分隔符）
                                // ③ 安装器注册的卸载器伪应用（真机探针 2026-09-12：
                                //    「卸载百度网盘」parsing name 即显示名本身）——标题
                                //    黑名单同样适用，但**真 UWP 豁免**：packaged 应用
                                //    parsing name 必含 `!`（PackageFamily!AppId，如
                                //    Microsoft.GetHelp_…!App「获取帮助」），快捷方式注册的
                                //    伪应用不含（设计稿 apps-filtering-plan.md §3.B 补则）
                                if !title.is_empty()
                                    && !parsing.contains('\\')
                                    && !parsing.contains('/')
                                    && !parsing.starts_with("Microsoft.AutoGenerated.")
                                    && appsfolder_title_allowed(&parsing, &title)
                                    && seen.insert(title.to_lowercase())
                                {
                                    apps.push(App {
                                        title,
                                        subtitle: None,
                                        icon: icon_or_glyph(shell_item_icon_png(
                                            item,
                                            &format!("appsfolder:{parsing}"),
                                        )),
                                        launch: Launch::AppsFolder(parsing),
                                        steam: false,
                                    });
                                    pushed += 1;
                                }
                            }
                            com_release(item);
                        }
                    }
                    CoTaskMemFree(child as *const core::ffi::c_void);
                }
                if hr == 1 || fetched == 0 {
                    break;
                }
            }
            com_release(enum_list);
            com_release(psf);
            com_release(folder);
            CoTaskMemFree(pidl as *const core::ffi::c_void);
            Ok(pushed)
        }
    }

    /// `IShellItem::GetDisplayName` → UTF-8 字符串（CoTaskMemFree 释放 PWSTR）。
    unsafe fn shell_item_display_name(item: *mut core::ffi::c_void, sigdn: i32) -> Option<String> {
        let vt: *const IShellItemVtbl = *(item as *const *const IShellItemVtbl);
        let mut pw: *mut u16 = std::ptr::null_mut();
        if ((*vt).get_display_name)(item, sigdn, &mut pw) != 0 || pw.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *pw.add(len) != 0 {
            len += 1;
        }
        let s = std::ffi::OsString::from_wide(std::slice::from_raw_parts(pw, len))
            .to_string_lossy()
            .into_owned();
        CoTaskMemFree(pw as *const core::ffi::c_void);
        Some(s)
    }

    fn file_stem(path: &Path) -> Option<String> {
        path.file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    }

    /// R-11（2026-09-29）：`.url` 读盘限幅（S-04 同类口径）——先 `fs::metadata`，
    /// **非普通文件或超过 64 KiB 直接 `None`**。Start Menu 内容不受信（审计
    /// 信任假设 C），恶意安装包放置的数 GB `.url` 此前会被每次启动首屏聚合
    /// **整读** → OOM/挂死（本扩展 M9 起 in-process、无需扩展批准、持久复现）。
    /// 正常 `.url`（INI 文本）远小于该上限，行为不变。
    const URL_MAX_BYTES: u64 = 64 * 1024;

    fn read_url_limited(path: &Path) -> Option<Vec<u8>> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > URL_MAX_BYTES {
            return None;
        }
        std::fs::read(path).ok()
    }

    /// 解析 Windows 协议快捷方式 `.url` 的 `URL=` 值（Steam `steam://...` /
    /// Epic / 网页 / 自定义协议通用）。`.url` 是 INI 格式（`[InternetShortcut]`
    /// 段 + `URL=<value>` 行），多数工具以 ANSI/UTF-8 写入，少数带 UTF-16
    /// BOM；本函数同时识别（BOM 自动判别）。读盘经 [`read_url_limited`] 限幅。
    fn url_target(path: &Path) -> Option<String> {
        let bytes = read_url_limited(path)?;
        let text: String = if bytes.starts_with(&[0xFF, 0xFE]) {
            // UTF-16 LE + BOM
            from_utf16le_lossy(&bytes[2..])
        } else if bytes.starts_with(&[0xFE, 0xFF]) {
            // UTF-16 BE + BOM：交换字节序后按 LE 解码
            let mut le = Vec::with_capacity(bytes.len() - 2);
            let mut i = 2;
            while i + 1 < bytes.len() {
                le.push(bytes[i + 1]);
                le.push(bytes[i]);
                i += 2;
            }
            from_utf16le_lossy(&le)
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        for line in text.lines() {
            let t = line.trim_start();
            if t.len() >= 4 && t.as_bytes()[..4].eq_ignore_ascii_case(b"URL=") {
                let v = t[4..].trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
        None
    }

    /// 解析 `.url` 的 `IconFile=<path>` 值（Steam/Epic 自动写入，指向 .ico；
    /// `IShellItemImageFactory`/`SHGetFileInfoW` 可从 .ico 抽图，避免大量
    /// 新枚举的协议快捷方式全部回落通用 glyph → 触发图标覆盖率测试失败）。
    /// 读盘经 [`read_url_limited`] 限幅（R-11）。
    fn url_icon_file(path: &Path) -> Option<PathBuf> {
        let bytes = read_url_limited(path)?;
        let text: String = if bytes.starts_with(&[0xFF, 0xFE]) {
            from_utf16le_lossy(&bytes[2..])
        } else if bytes.starts_with(&[0xFE, 0xFF]) {
            let mut le = Vec::with_capacity(bytes.len() - 2);
            let mut i = 2;
            while i + 1 < bytes.len() {
                le.push(bytes[i + 1]);
                le.push(bytes[i]);
                i += 2;
            }
            from_utf16le_lossy(&le)
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        for line in text.lines() {
            let t = line.trim_start();
            if t.len() >= 9 && t.as_bytes()[..9].eq_ignore_ascii_case(b"IconFile=") {
                let v = t[9..].trim();
                if !v.is_empty() {
                    return Some(PathBuf::from(v));
                }
            }
        }
        None
    }

    /// 从 `steam://rungameid/<appid>` 提取 appid；非 Steam 运行协议返回 None。
    ///
    /// 仅 Steam 的运行协议带 appid，可据 `appmanifest_<appid>.acf` 判定安装状态；
    /// 其它协议快捷方式（Epic/网页/自定义）不受影响，照常收录。
    fn steam_appid(url: &str) -> Option<String> {
        let marker = "rungameid/";
        let idx = url.find(marker)?;
        let rest = &url[idx + marker.len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            None
        } else {
            Some(digits)
        }
    }

    /// Steam 安装目录候选（须含 `steamapps` 子目录才有效，过滤掉不存在的盘符路径）。
    fn steam_install_dirs() -> Vec<PathBuf> {
        let env_override = std::env::var("DDRUN_STEAM_ROOT")
            .ok()
            .filter(|s| !s.is_empty());
        steam_install_dirs_with(env_override.as_deref())
    }

    /// [`steam_install_dirs`] 的可注入主体（env 覆盖作参数，纯函数便于无竞态单测）。
    ///
    /// P8（2026-10-10）：删除原开发者盘符硬编码（个人环境泄漏，字面量不入库）；
    /// 同行 `C:\Program Files (x86)\Steam` 与 `PROGRAMFILES(X86)`
    /// 变量路径重复，一并删除。测试与便携安装钩子改走 `DDRUN_STEAM_ROOT`
    /// 显式覆盖（与 search 扩展的 `DDRUN_EVERYTHING_DIR` 命名一致）。
    fn steam_install_dirs_with(env_override: Option<&str>) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        // 显式覆盖优先（用户/测试指定，信任其存在性，仍统一过 steamapps 过滤）
        if let Some(dir) = env_override {
            dirs.push(PathBuf::from(dir));
        }
        if let Some(pf) = std::env::var_os("PROGRAMFILES(X86)") {
            dirs.push(PathBuf::from(&pf).join("Steam"));
        }
        if let Some(pf) = std::env::var_os("PROGRAMFILES") {
            dirs.push(PathBuf::from(&pf).join("Steam"));
        }
        dirs.retain(|d| d.join("steamapps").is_dir());
        dirs
    }

    /// 解析 `libraryfolders.vdf` 的 `"path"` 字段（vdf 用 `\\` 转义反斜杠），
    /// 返回各 Steam 库各自的 `steamapps` 目录（含默认库）。
    fn steam_library_paths(steam: &Path) -> Vec<PathBuf> {
        let mut libs = vec![steam.join("steamapps")];
        if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf"))
        {
            for line in vdf.lines() {
                if let Some(p) = line.find("\"path\"") {
                    let remain = &line[p + 6..];
                    if let Some(start) = remain.find('"') {
                        let after = &remain[start + 1..];
                        if let Some(end) = after.find('"') {
                            let val = after[..end].replace("\\\\", "\\");
                            if !val.is_empty() {
                                libs.push(PathBuf::from(val).join("steamapps"));
                            }
                        }
                    }
                }
            }
        }
        libs
    }

    /// 判定 Steam 游戏是否已安装：任意 Steam 库的 `steamapps/appmanifest_<appid>.acf`
    /// 存在即已安装（acf 是安装状态的权威标志，非 .exe/.ico 存在性代理）。
    fn is_steam_app_installed(appid: &str) -> bool {
        for steam in steam_install_dirs() {
            for lib in steam_library_paths(&steam) {
                if lib.join(format!("appmanifest_{appid}.acf")).is_file() {
                    return true;
                }
            }
        }
        false
    }

    /// 开始菜单两个根（用户 + 公共）。
    fn start_menu_roots() -> Vec<PathBuf> {
        let mut roots = Vec::new();
        for (env, default) in [
            ("APPDATA", r"%USERPROFILE%\AppData\Roaming"),
            ("PROGRAMDATA", r"C:\ProgramData"),
        ] {
            let base = std::env::var_os(env)
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("USERPROFILE").map(|_| PathBuf::from(default)))
                .unwrap_or_default();
            // 枚举开始菜单根（而非仅 Programs 子树）：Windows 把「固定到开始」
            // 的桌面应用 .lnk/.url 放在 `Start Menu\` 根，Programs 是其子目录、
            // 由下方递归自然覆盖（真机反馈：Flowframes.lnk 在根目录，仅扫 Programs 会漏掉）。
            roots.push(base.join("Microsoft").join("Windows").join("Start Menu"));
        }
        roots
    }

    /// 解析 `.lnk` 的目标路径与启动参数（`CoCreateInstance(CLSID_ShellLink)` +
    /// `IPersistFile::Load` + `IShellLinkW::GetPath(SLGP_RAWPATH)` +
    /// `GetArguments`）。目标文件不存在时返回 None。
    fn lnk_target(path: &Path) -> Option<(PathBuf, String)> {
        unsafe {
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut link: *mut core::ffi::c_void = std::ptr::null_mut();
            if CoCreateInstance(
                &CLSID_SHELL_LINK,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_ISHELL_LINKW,
                &mut link,
            ) != 0
                || link.is_null()
            {
                return None;
            }

            // IPersistFile::Load 装载 .lnk（STGM_READ = 0）
            let mut hr = match com_qi(link, &IID_IPERSIST_FILE) {
                Some(persist) => {
                    let pvt: *const IPersistFileVtbl = *(persist as *const *const IPersistFileVtbl);
                    let r = ((*pvt).load)(persist, wide.as_ptr(), 0);
                    com_release(persist);
                    r
                }
                None => -1, // 未实现错误码，仅作失败标记
            };
            let mut buf = [0u16; 1024];
            let mut args_buf = [0u16; 1024];
            if hr == 0 {
                let lvt: *const IShellLinkWVtbl = *(link as *const *const IShellLinkWVtbl);
                hr = ((*lvt).get_path)(link, buf.as_mut_ptr(), 1024, std::ptr::null_mut(), 4);
                // SLGP_RAWPATH
                if hr == 0 {
                    // 参数读取失败不致命（多为空参数快捷方式），置空即可
                    ((*lvt).get_arguments)(link, args_buf.as_mut_ptr(), 1024);
                }
            }
            com_release(link);
            if hr != 0 {
                return None;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len == 0 {
                return None;
            }
            let target = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
            if !target.is_file() {
                return None;
            }
            let args_len = args_buf.iter().position(|&c| c == 0).unwrap_or(0);
            let args = String::from_utf16_lossy(&args_buf[..args_len]);
            Some((target, args))
        }
    }

    /// 是否为 `.exe` 目标（大小写不敏感）。
    fn is_exe(p: &Path) -> bool {
        p.extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
    }

    // ────────────────────────────────────────────────────────────────
    // 垃圾项过滤（设计稿 docs/apps-filtering-plan.md §3）
    // ────────────────────────────────────────────────────────────────

    /// `.lnk` 兜底层目标 exe 文件名黑名单（前缀 / 后缀 / 精确，stem 匹配、
    /// 大小写不敏感）——卸载器（Inno `unins000.exe` / NSIS `un.exe`）、更新器、
    /// 安装器残留、崩溃报告器、Qt 维护工具等「随应用安装、用户不直接运行」的
    /// 附属 exe（对齐设计稿 §3.A）。注意：`_update`/`_updater` 后缀**不设**规则
    /// ——有真实应用主程序即此命名（微信输入法 `wetype_update.exe`，真机探针
    /// 2026-09-12），更新器靠 `update*` 前缀与标题层兜底。
    const JUNK_EXE_PREFIXES: &[&str] = &[
        "unins",
        "uninst",
        "uninstall",
        "update",
        "updater",
        "autoupdate",
        "setup",
        "install",
        "vcredist",
        "dotnetfx",
        "crashpad_handler",
        "crashreporter",
        "crashhandler",
        "maintenance",
    ];
    const JUNK_EXE_SUFFIXES: &[&str] = &["_uninst", "_uninstall"];
    const JUNK_EXE_EXACT: &[&str] = &["un", "helper", "dxsetup"];

    /// 目标 exe 是否为安装附属工具（文件 stem 黑名单命中）。
    fn is_junk_exe(target: &Path) -> bool {
        let Some(stem) = target.file_stem().and_then(|s| s.to_str()) else {
            return false;
        };
        let stem = stem.to_ascii_lowercase();
        JUNK_EXE_PREFIXES.iter().any(|p| stem.starts_with(p))
            || JUNK_EXE_SUFFIXES.iter().any(|s| stem.ends_with(s))
            || JUNK_EXE_EXACT.iter().any(|e| stem == *e)
    }

    /// `.lnk` 兜底层显示名关键词黑名单（英文 + 中文静态双表，包含匹配、
    /// 大小写不敏感）——兜 A 的漏网（快捷方式指向正常命名 exe 但标题是
    /// 「Uninstall xxx」等）（对齐设计稿 §3.B）。仅作用于 `.lnk` 兜底层，
    /// AppsFolder 枚举不套用（UWP 正式应用确有「获取帮助」类真实名称）。
    const JUNK_TITLE_KEYWORDS: &[&str] = &[
        "uninstall",
        "卸载",
        "update",
        "更新",
        "setup",
        "安装程序",
        "help",
        "帮助",
        "readme",
        "license",
        "eula",
        "许可",
        "maintenance",
        "维护",
        "repair",
        "修复",
        "welcome",
        "欢迎",
        "crash",
        "崩溃",
    ];

    /// 开发工具 / SDK / 诊断类排除表（2026-09-19 真机反馈）：Windows SDK、驱动包
    /// 与 VS 安装器会把调试/诊断工具以 `.lnk` 形式塞进开始菜单（Application
    /// Verifier、Windows App Cert Kit、Developer PowerShell…），普通用户不会启动
    /// 它们，出现在「应用」列表里只会稀释检索质量。
    ///
    /// 与 `JUNK_TITLE_KEYWORDS` 走**同一处置路径**（都由 `is_junk_title` 判定），
    /// 单列是为了让「垃圾名」与「开发者工具」两类规则各有出处、便于日后增删。
    /// 全部采用**精确短语**而非 `sdk`/`debug` 这类宽词——真机 122 条样本实测
    /// 命中 8 条、误杀 0 条（`Visual Studio 2022` / `Visual Studio Code` /
    /// `Visual Studio Installer` / `PowerShell 7 (x64)` 均保留）。
    const DEV_TOOL_TITLE_KEYWORDS: &[&str] = &[
        "application verifier",
        "app cert kit",
        "debuggable package manager",
        "developer powershell",
        "bug report",
        "software development kit",
    ];

    /// 快捷方式标题是否命中黑名单关键词（垃圾名 + 开发工具两类）。
    fn is_junk_title(title: &str) -> bool {
        let title = title.to_lowercase();
        JUNK_TITLE_KEYWORDS.iter().any(|k| title.contains(k))
            || DEV_TOOL_TITLE_KEYWORDS.iter().any(|k| title.contains(k))
    }

    /// N2：解析宿主注入的用户屏蔽名单（逗号分隔片段 → 小写非空向量；
    /// 未配置 → 空 = 零过滤）。
    fn user_blocklist() -> Vec<String> {
        let Some(text) = super::configured_blocklist_text() else {
            return Vec::new();
        };
        text.split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// N2：显示名是否命中用户屏蔽名单（片段包含匹配、大小写不敏感；
    /// 空名单恒 false）。与静态 `is_junk_title` 分层——用户名单只作用于
    /// 输出层（`top_level_commands`），不改枚举与静态过滤。
    fn is_user_blocked(title: &str, blocklist: &[String]) -> bool {
        let t = title.to_lowercase();
        blocklist.iter().any(|f| t.contains(f))
    }

    /// AppsFolder 层的标题过滤（设计稿 §3.B 补则）：真 UWP（packaged，parsing
    /// name 含 `!`）豁免——其名称可能合法含「帮助」等词（获取帮助）；快捷方式
    /// 注册的伪应用（parsing name 即显示名，无 `!`）套用标题黑名单。
    fn appsfolder_title_allowed(parsing: &str, title: &str) -> bool {
        parsing.contains('!') || !is_junk_title(title)
    }

    /// 同 exe+参数 去重键（设计稿 §3.C，对齐 Flow Launcher `ProgramsHasher` 的
    /// `(ExecutablePath + Args)` 小写分组）：目标路径小写化 + 启动参数——同 exe
    /// 靠参数区分的快捷方式（如米哈游启动器按游戏分发）不算重复。
    fn exe_dedup_key(target: &Path, args: &str) -> String {
        format!(
            "{}|{}",
            target.to_string_lossy().to_lowercase(),
            args.to_lowercase()
        )
    }

    /// `.url` 协议白名单（设计稿 §3.D）：Steam 运行协议（run/open/rungameid，
    /// 对齐 PowerToys Run 的 `InternetShortcutURLPrefixes` 正则）、Epic 应用页
    /// （两家开源均内置）、网页 http(s)（Flow Launcher builtin 协议表）。
    fn url_protocol_allowed(url: &str) -> bool {
        const PREFIXES: &[&str] = &[
            "steam://run/",
            "steam://rungameid/",
            "steam://open/",
            "com.epicgames.launcher://apps/",
            "http://",
            "https://",
        ];
        let u = url.to_lowercase();
        PREFIXES.iter().any(|p| u.starts_with(p))
    }

    // ────────────────────────────────────────────────────────────────
    // 图标抽取（48px，落盘 PNG 缓存；alpha 正确生成）
    //
    // **2026-09-19**：通用管线（HICON/HBITMAP → PNG、掩码 alpha、缓存三函数）
    // 已上移 `crate::shell_icon`，本模块只保留「应用图标特有」的部分——
    // `IShellItemImageFactory`（.lnk 解析到目标应用 + 48px 档）与 COM vtable。
    // 缓存子目录仍为 `apps-icons`（前缀 `apps`，与文件搜索的 `file-icons` 并列）。
    // ────────────────────────────────────────────────────────────────

    /// 应用图标缓存子目录名与文件名前缀。
    const ICON_CACHE_SUB: &str = "apps-icons";
    const ICON_CACHE_PREFIX: &str = "apps";

    /// 抽 .lnk / .exe 的真实应用图标，写为 PNG 到 cache 目录，返回 PNG 路径。
    ///
    /// 优先 `SHCreateItemFromParsingName` → `IShellItemImageFactory::GetImage`
    /// （.lnk 自动解析到目标应用图标，48px；调用线程没做 STA 初始化时会静默回落
    /// 到下面 32px 老链路）；失败回退 `SHGetFileInfoW` 32px。
    pub(super) unsafe fn file_icon_png(path: &Path) -> Option<PathBuf> {
        file_icon_png_into(path, ICON_CACHE_SUB, ICON_CACHE_PREFIX)
    }

    /// 同上，缓存目录/文件名前缀由调用方指定（窗口行用独立 `window-icons`：
    /// 聚合阶段每扩展一个线程并行跑，两个模块若写同一缓存文件，`store_png` 的
    /// 非原子 `fs::write` 会留下截断 PNG，宿主侧一旦读到就负缓存整个会话）。
    pub(super) unsafe fn file_icon_png_into(
        path: &Path,
        cache_sub: &str,
        cache_prefix: &str,
    ) -> Option<PathBuf> {
        let key = path.to_string_lossy();
        let out_dir = shell_icon::cache_dir(cache_sub)?;
        if let Some(p) = shell_icon::cached_png(&out_dir, cache_prefix, &key, ICON_SIZE) {
            return Some(p);
        }
        std::fs::create_dir_all(&out_dir).ok()?;

        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut factory: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = SHCreateItemFromParsingName(
            wide.as_ptr(),
            std::ptr::null_mut(),
            &IID_ISHELL_ITEM_IMAGE_FACTORY,
            &mut factory,
        );
        let png = if hr == 0 && !factory.is_null() {
            let p = factory_get_image_png(factory);
            com_release(factory);
            p
        } else {
            None
        };
        // 回退：SHGetFileInfoW 32px（系统缓存图标，老链路保底）
        let png = png.or_else(|| shell_icon::shfileinfo_png(path))?;
        shell_icon::store_png(&out_dir, cache_prefix, &key, ICON_SIZE, &png)
    }

    /// 版本资源的 `FileDescription`（本地化显示名）；`None` = 无版本资源 / 该
    /// 项为空 / 调用失败。多语言资源按 `\VarFileInfo\Translation` 逐条试，
    /// 系统 UI 语言优先（见 [`super::pick_translation`]）。
    pub(super) unsafe fn version_file_description(path: &Path) -> Option<String> {
        use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
        };

        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut handle: u32 = 0;
        let size = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
            return None;
        }

        let mut pairs: Vec<(u16, u16)> = Vec::new();
        let sub: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        if VerQueryValueW(block.as_ptr().cast(), sub.as_ptr(), &mut ptr, &mut len) != 0
            && !ptr.is_null()
            && len >= 4
        {
            // 每项 4 字节 = (语言 id, 代码页)
            let words = std::slice::from_raw_parts(ptr as *const u16, (len as usize) / 2);
            let (pairs_slice, _) = words.as_chunks::<2>();
            pairs = pairs_slice.iter().map(|p| (p[0], p[1])).collect();
        }

        let preferred = super::pick_translation(&pairs, unsafe { GetUserDefaultUILanguage() });
        let mut ordered: Vec<(u16, u16)> = preferred.into_iter().collect();
        ordered.extend(pairs.iter().copied().filter(|p| Some(*p) != preferred));
        for (lang, codepage) in ordered {
            let query: Vec<u16> =
                format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\FileDescription\0")
                    .encode_utf16()
                    .collect();
            let mut value: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut value_len: u32 = 0;
            if VerQueryValueW(
                block.as_ptr().cast(),
                query.as_ptr(),
                &mut value,
                &mut value_len,
            ) == 0
                || value.is_null()
                || value_len <= 1
            {
                continue;
            }
            let text = std::slice::from_raw_parts(value as *const u16, value_len as usize);
            // `value_len` 含结尾 NUL；顺带吃掉资源里偶发的首尾空白
            let text = String::from_utf16_lossy(text);
            let text = text
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_string();
            if !text.is_empty() {
                return Some(text);
            }
        }
        None
    }

    /// 从活动 IShellItem（QI `IShellItemImageFactory`）抽 48px 图标 PNG。
    unsafe fn shell_item_icon_png(
        item: *mut core::ffi::c_void,
        cache_key: &str,
    ) -> Option<PathBuf> {
        let out_dir = shell_icon::cache_dir(ICON_CACHE_SUB)?;
        if let Some(p) = shell_icon::cached_png(&out_dir, ICON_CACHE_PREFIX, cache_key, ICON_SIZE) {
            return Some(p);
        }
        std::fs::create_dir_all(&out_dir).ok()?;
        let factory = com_qi(item, &IID_ISHELL_ITEM_IMAGE_FACTORY)?;
        let png = factory_get_image_png(factory);
        com_release(factory);
        let png = png?;
        shell_icon::store_png(&out_dir, ICON_CACHE_PREFIX, cache_key, ICON_SIZE, &png)
    }

    /// `IShellItemImageFactory::GetImage(48, ICONONLY|BIGGERSIZEOK)` → PNG bytes。
    ///
    /// 返回句柄类型实测不统一（部分系统/项返回 HICON，部分返回 32bpp HBITMAP），
    /// 按两种解释依次尝试：`GetIconInfo` 成功走 HICON 链路（含 AND 掩码 alpha）；
    /// 否则 `GetDIBits` 直接读位图（走纯 alpha，全零回退不透明）。两种释方式
    /// （DestroyIcon / DeleteObject）对错误句柄类型均无害失败。
    unsafe fn factory_get_image_png(factory: *mut core::ffi::c_void) -> Option<Vec<u8>> {
        let fvt: *const IShellItemImageFactoryVtbl =
            *(factory as *const *const IShellItemImageFactoryVtbl);
        let mut hb: HBITMAP = std::ptr::null_mut();
        let hr = ((*fvt).get_image)(
            factory,
            SIZE {
                cx: ICON_SIZE as i32,
                cy: ICON_SIZE as i32,
            },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            &mut hb,
        );
        if hr != 0 || hb.is_null() {
            return None;
        }
        if let Some(png) = shell_icon::hicon_to_png(hb) {
            DestroyIcon(hb);
            return Some(png);
        }
        if let Some(png) = shell_icon::bitmap_to_png(hb) {
            DeleteObject(hb);
            return Some(png);
        }
        DeleteObject(hb);
        None
    }

    fn icon_or_glyph(png: Option<PathBuf>) -> Icon {
        match png.and_then(|p| p.to_str().map(|s| s.to_string())) {
            Some(value) => Icon {
                kind: IconKind::Path,
                value,
            },
            None => Icon {
                kind: IconKind::Glyph,
                value: FALLBACK_GLYPH.to_string(),
            },
        }
    }

    pub fn top_level_commands() -> Vec<CommandItem> {
        top_level_from(&app_list(), &user_blocklist())
    }

    /// N2（2026-10-04）：顶层命令构建（`top_level_commands` 的可注入核心，
    /// 供屏蔽名单单测）。
    ///
    /// **用户屏蔽名单在输出层过滤**（而非枚举层）——`APP_CACHE` 是进程级
    /// `OnceLock`（in-process 共享宿主进程），枚举层过滤会让配置变更滞后到
    /// 重启；输出层过滤随每次聚合重算，重聚合即生效。**条目 id 保持全量
    /// 枚举的原始下标**（`apps.run.{i}` 指向 `app_list()` 位次）——过滤只
    /// 跳过条目不重排 id，`handle_invoke` 的索引寻址不变。
    fn top_level_from(apps: &[App], blocklist: &[String]) -> Vec<CommandItem> {
        apps.iter()
            .enumerate()
            .filter(|(_, app)| !is_user_blocked(&app.title, blocklist))
            .map(|(i, app)| CommandItem {
                id: format!("apps.run.{i}"),
                title: app.title.clone(),
                subtitle: app.subtitle.clone(),
                icon: Some(app.icon.clone()),
                section: Some(tr("应用", "Apps").to_string()),
                // Steam 游戏打机器标签 `"steam"`，其余条目不带标签——宿主
                // 「搜索 Steam 游戏」开关的过滤判据（协议零改动）。
                tags: if app.steam {
                    Some(vec!["steam".to_string()])
                } else {
                    None
                },
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            })
            .collect()
    }

    pub fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
        let idx: usize = params
            .id
            .strip_prefix("apps.run.")
            .and_then(|s| s.parse().ok())
            .unwrap_or(usize::MAX);
        let apps = app_list();
        let Some(app) = apps.get(idx) else {
            return (
                CommandResult::ShowToast {
                    message: tr(
                        "应用不存在或列表已变化：{}",
                        "App not found or list changed: {}",
                    )
                    .replace("{}", &params.id),
                    duration_ms: Some(2_500),
                },
                Vec::new(),
            );
        };

        let spawned = match &app.launch {
            Launch::AppsFolder(parsing) => {
                // explorer 负责解析 shell:AppsFolder\<AUMID>（UWP 与桌面应用通用，
                // PowerToys CmdPal 同款启动方式）
                std::process::Command::new("explorer.exe")
                    .arg(format!("shell:AppsFolder\\{parsing}"))
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
            Launch::Lnk(path) => launch_shortcut(path),
            Launch::Url(url) => launch_url(url),
        };
        match spawned {
            Ok(()) => (CommandResult::Dismiss, Vec::new()),
            Err(e) => (
                CommandResult::ShowToast {
                    message: tr("启动 {} 失败：{e}", "Failed to launch {}: {e}")
                        .replace("{e}", &e.to_string())
                        .replace("{}", &app.title),
                    duration_ms: Some(3_000),
                },
                Vec::new(),
            ),
        }
    }

    /// 启动 .lnk：交 [`crate::win_launch::shell_open`]——`ShellExecuteW(open)` 会解析
    /// 快捷方式（`CreateProcess` 不会，故不能直接 `Command::new(path)`）。
    ///
    /// **S-01 加固（2026-09-23）**：原实现 `cmd /C start "" "<lnk>"` 存在跨层引号错配
    /// （Rust 产出的 `\"` 转义对 cmd.exe 无效 → 参数内 `&` 越界为命令分隔符），已改为
    /// 不经任何 shell 的 `ShellExecuteW`。详见 [`crate::win_launch`] 与
    /// `docs/security-audit-2026-09-23.md` §3.1。
    fn launch_shortcut(path: &Path) -> Result<(), String> {
        crate::win_launch::shell_open(&path.to_string_lossy())
    }

    /// 启动协议 URL（`.url` 内容）：同样交 [`crate::win_launch::shell_open`]——
    /// Windows 按协议处理器解析（Steam 客户端注册了 steam:// 等）。
    ///
    /// 入参在其调用点已由 [`url_protocol_allowed`]（约 :917）过滤协议前缀；本函数
    /// 不再叠加字符级白名单（`&`/`%` 在 URL 中合法，收紧会误伤，理由见 `win_launch`
    /// 模块文档「为什么校验只拒不可能合法的输入」）。
    fn launch_url(url: &str) -> Result<(), String> {
        crate::win_launch::shell_open(url)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use dd_protocol::model::Sender;

        /// 显示名的翻译项选择：系统 UI 语言优先（含中文「设置」这类本地化资源）、
        /// 其余按资源顺序、空表回落 None（调用方直接走文件主干名）。
        #[test]
        fn pick_translation_prefers_ui_language_then_first() {
            let pairs = [(0x0409, 1200u16), (0x0804, 1200)];
            assert_eq!(
                crate::builtins::apps::pick_translation(&pairs, 0x0804),
                Some((0x0804, 1200)),
                "中文 UI 应选中文资源"
            );
            assert_eq!(
                crate::builtins::apps::pick_translation(&pairs, 0x040c),
                Some((0x0409, 1200)),
                "无匹配语言回落资源首条"
            );
            assert_eq!(
                crate::builtins::apps::pick_translation(&[], 0x0804),
                None,
                "空表不得瞎猜"
            );
        }

        /// N15：门控纯函数——无缓存必枚举；窗口内复用；窗口期满重枚举。
        #[test]
        fn reenumerate_gate_window() {
            let now = std::time::Instant::now();
            assert!(should_reenumerate(None, now), "无缓存必枚举");
            let fresh = now
                .checked_sub(std::time::Duration::from_secs(10))
                .expect("回退 10 s 可行");
            assert!(!should_reenumerate(Some(fresh), now), "窗口内复用快照");
            let stale = now
                .checked_sub(std::time::Duration::from_secs(31))
                .expect("回退 31 s 可行");
            assert!(should_reenumerate(Some(stale), now), "窗口期满重枚举");
        }

        /// 宿主强制检查：同代际窗口内复用；代际变化即绕过窗口（仍走签名检查）。
        #[test]
        fn force_generation_bypasses_window() {
            let now = std::time::Instant::now();
            let cached = AppCacheInner {
                apps: std::sync::Arc::new(Vec::new()),
                enumerated_at: now,
                start_menu_signature: 0,
                enumeration_failed: false,
                refresh_generation: 7,
            };
            assert!(cache_reusable(&cached, 7, now), "同代际窗口内复用");
            assert!(!cache_reusable(&cached, 8, now), "代际变化必须重新检查");
        }

        #[test]
        fn n15_start_menu_signature_tracks_changes() {
            let root = std::env::temp_dir().join(format!(
                "dd-ext-n15-signature-{}-{}",
                std::process::id(),
                std::time::Instant::now().elapsed().as_nanos()
            ));
            std::fs::create_dir_all(&root).unwrap();
            let shortcut = root.join("app.lnk");
            std::fs::write(&shortcut, b"a").unwrap();
            let first = start_menu_signature_for_roots(std::slice::from_ref(&root));
            std::fs::write(&shortcut, b"longer").unwrap();
            let second = start_menu_signature_for_roots(std::slice::from_ref(&root));
            assert_ne!(first, second);
            std::fs::remove_file(&shortcut).unwrap();
            let third = start_menu_signature_for_roots(std::slice::from_ref(&root));
            assert_ne!(second, third);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        #[ignore = "Windows Shell 集成腿：验证 AppsFolder 变更通知"]
        fn n15_apps_folder_notification_marks_dirty() {
            use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNF_IDLIST};

            ensure_apps_folder_watcher();
            assert!(
                APPS_FOLDER_WATCH_ACTIVE.load(Ordering::Acquire),
                "AppsFolder 监视器应成功注册"
            );
            APPS_FOLDER_DIRTY.store(false, Ordering::Release);
            unsafe {
                let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
                assert_eq!(
                    SHGetKnownFolderIDList(
                        &FOLDERID_AppsFolder,
                        0,
                        std::ptr::null_mut(),
                        &mut pidl,
                    ),
                    0
                );
                SHChangeNotify(
                    SHCNE_UPDATEDIR as i32,
                    SHCNF_IDLIST,
                    pidl.cast_const().cast(),
                    std::ptr::null(),
                );
                CoTaskMemFree(pidl.cast());
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !APPS_FOLDER_DIRTY.load(Ordering::Acquire) && std::time::Instant::now() < deadline
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(APPS_FOLDER_DIRTY.load(Ordering::Acquire));
        }

        #[test]
        #[ignore = "N15 真机性能腿：需 Windows 实机，目标 ≤50 ms"]
        fn n15_enumeration_budget() {
            let cold_started = std::time::Instant::now();
            let cold_apps = app_list();
            let cold_elapsed = cold_started.elapsed();
            let mut samples = Vec::new();
            let mut app_count = cold_apps.len();
            for _ in 0..3 {
                {
                    let cache = APP_CACHE.get().expect("app_list 应初始化缓存");
                    let mut cached = cache.write().unwrap_or_else(|error| error.into_inner());
                    cached.as_mut().expect("app_list 应填充缓存").enumerated_at =
                        std::time::Instant::now()
                            - REENUM_MIN_INTERVAL
                            - std::time::Duration::from_secs(1);
                }
                let started = std::time::Instant::now();
                let apps = app_list();
                samples.push(started.elapsed());
                app_count = apps.len();
            }
            samples.sort();
            let median = samples[1];
            println!(
                "N15 enumeration: cold {} apps in {:.3} ms; gated {} apps in {:.3} ms (target ≤50 ms)",
                cold_apps.len(),
                cold_elapsed.as_secs_f64() * 1000.0,
                app_count,
                median.as_secs_f64() * 1000.0
            );
            assert!(
                median <= std::time::Duration::from_millis(50),
                "N15 重枚举超阈：{} apps / {:.3} ms",
                app_count,
                median.as_secs_f64() * 1000.0
            );
        }

        /// N2 夹具：最小 App（图标回落 glyph、AppsFolder 启动——单测不触 COM）。
        fn fixture_app(title: &str) -> App {
            App {
                title: title.to_string(),
                subtitle: None,
                icon: Icon {
                    kind: IconKind::Glyph,
                    value: FALLBACK_GLYPH.to_string(),
                },
                launch: Launch::AppsFolder(format!("{title}!app")),
                steam: false,
            }
        }

        /// N2：用户屏蔽名单输出层过滤——① 片段包含匹配、大小写不敏感；
        /// ② 空名单零过滤（回归锚）；③ **条目 id 保持全量枚举原始下标**
        /// （过滤跳过条目不重排 id，`handle_invoke` 索引寻址不变）。
        #[test]
        fn n2_user_blocklist_filters_top_level_with_stable_ids() {
            let apps = vec![
                fixture_app("Visual Studio 2022"),
                fixture_app("Foo Uninstall Helper"),
                fixture_app("计算器"),
            ];
            // ① 命中过滤：小写片段命中大写标题
            let blocked = top_level_from(&apps, &["uninstall".to_string()]);
            assert_eq!(blocked.len(), 2);
            assert_eq!(blocked[0].title, "Visual Studio 2022");
            assert_eq!(blocked[1].title, "计算器");
            // ③ id = 全量枚举原始下标（计算器在 app_list 里是第 3 项 → apps.run.2）
            assert_eq!(blocked[1].id, "apps.run.2");
            // 中文片段命中
            let zh = top_level_from(&apps, &["计算".to_string()]);
            assert_eq!(zh.len(), 2);
            assert_eq!(zh[1].id, "apps.run.1");
            // ② 空名单零过滤
            assert_eq!(top_level_from(&apps, &[]).len(), 3);
        }

        /// Steam 游戏机器标签：`steam` 标记的 App 经 `top_level_from` 下发
        /// `"steam"` 标签（「搜索 Steam 游戏」开关的过滤判据），普通应用不带
        /// 任何标签（协议零改动，同 filesearch `"files"` 标签先例）。
        #[test]
        fn steam_game_items_carry_machine_tag() {
            let mut game = fixture_app("45号电车");
            game.steam = true;
            let apps = vec![fixture_app("计算器"), game];
            let items = top_level_from(&apps, &[]);
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].tags, None, "普通应用不打标");
            assert_eq!(
                items[1].tags,
                Some(vec!["steam".to_string()]),
                "Steam 游戏下发 steam 机器标签"
            );
        }

        /// N2：屏蔽名单原文解析——逗号分隔、trim、空片段丢弃、大小写归一。
        #[test]
        fn n2_user_blocklist_parse_fragments() {
            set_configured_blocklist(Some(" 卸载 , Update Helper,,repair ".to_string()));
            assert_eq!(
                user_blocklist(),
                vec![
                    "卸载".to_string(),
                    "update helper".to_string(),
                    "repair".to_string()
                ]
            );
            // 清除 → 零过滤
            set_configured_blocklist(None);
            assert!(user_blocklist().is_empty());
        }

        /// R-04：枚举失败（panic）路径落**负缓存**——失败后空列表随 `OnceLock`
        /// 落定，第二次调用不再执行枚举体（二次聚合不重付全量枚举）。
        #[test]
        fn r04_apps_negative_cache() {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static CALLS: AtomicUsize = AtomicUsize::new(0);
            static CACHE: OnceLock<Vec<App>> = OnceLock::new();

            let first_enum = || {
                CALLS.fetch_add(1, Ordering::SeqCst);
                panic!("注入的枚举失败");
            };
            let first = CACHE.get_or_init(|| negative_cached(first_enum));
            assert!(first.is_empty(), "失败路径应落空列表负缓存");

            let second_enum = || {
                CALLS.fetch_add(1, Ordering::SeqCst);
                panic!("注入的枚举失败");
            };
            let second = CACHE.get_or_init(|| negative_cached(second_enum));
            assert!(second.is_empty());
            assert_eq!(
                CALLS.load(Ordering::SeqCst),
                1,
                "枚举体只应执行一次（负缓存命中，不重付全量枚举）"
            );
        }

        #[test]
        fn n15_negative_cache_status_forces_retry() {
            let (apps, failed) = negative_cached_with_status(|| panic!("注入的枚举失败"));
            assert!(apps.is_empty());
            assert!(failed);

            let (apps, failed) = negative_cached_with_status(Vec::new);
            assert!(apps.is_empty());
            assert!(!failed);
        }

        /// R-09 夹具专用：`IShellLinkW` vtbl 只到 SetPath（槽 20——IDL 序
        /// GetPath=3, GetIDList=4, …, SetHotkey=18, GetHotkey=19, SetPath=20，
        /// 与生产 `IShellLinkWVtbl` 注释的槽序一致）。
        #[repr(C)]
        struct IShellLinkSetPathVtbl {
            _iunknown: [*const core::ffi::c_void; 3],
            _slots_3_to_19: [*const core::ffi::c_void; 17],
            set_path: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
        }

        /// R-09 夹具专用：`IPersistFile` vtbl 只到 Save
        ///（IUnknown 3 + GetClassID=3 + IsDirty=4 + Load=5 + Save=6）。
        #[repr(C)]
        struct IPersistFileSaveVtbl {
            _iunknown: [*const core::ffi::c_void; 3],
            _get_class_id: *const core::ffi::c_void,
            _is_dirty: *const core::ffi::c_void,
            _load: *const core::ffi::c_void,
            save: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                *const u16,
                i32, // BOOL fRemember
            ) -> HRESULT,
        }

        #[test]
        fn windows_app_list_is_non_empty_and_unique() {
            // 真机/CI 的 Windows 环境必有 AppsFolder 应用与开始菜单；列表非空且标题唯一（小写不重复）
            let apps = app_list();
            assert!(!apps.is_empty(), "Windows 上应至少枚举到一个应用");
            let mut lower: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
            lower.sort();
            lower.dedup();
            assert_eq!(lower.len(), apps.len(), "应用标题不应重复");
            assert!(apps.len() <= MAX_APPS);
        }

        #[test]
        fn appsfolder_enumeration_present() {
            // 主源守卫：AppsFolder 枚举链路必须产出应用本体（Launch::AppsFolder）。
            // 全为空说明 SHGetKnownFolderIDList/BindToHandler 链路坏了。
            let apps = app_list();
            assert!(
                apps.iter()
                    .any(|a| matches!(a.launch, Launch::AppsFolder(_))),
                "AppsFolder 应至少枚举到一个应用本体"
            );
        }

        #[test]
        fn top_level_ids_map_back_into_list() {
            let cmds = top_level_commands();
            assert!(!cmds.is_empty());
            // id 为 apps.run.<index>，index 必须能回查 app_list()
            let last = cmds.last().unwrap().id.clone();
            let idx: usize = last.strip_prefix("apps.run.").unwrap().parse().unwrap();
            assert!(app_list().get(idx).is_some());
        }

        #[test]
        fn start_menu_roots_point_under_windows_dirs() {
            // 只验证目录构造（不触碰文件系统副作用）：两个根都应是 …\Start Menu
            // （不再强制 Programs 后缀——现枚举开始菜单根，Programs 是其子目录、
            // 由递归自然覆盖，以纳入「固定到开始」的根级 .lnk/.url，如 Flowframes）。
            let roots = start_menu_roots();
            assert_eq!(roots.len(), 2);
            for r in &roots {
                assert!(
                    r.to_string_lossy().contains("Start Menu")
                        && !r.to_string_lossy().ends_with("Programs"),
                    "got {}",
                    r.display()
                );
            }
        }

        /// 真机覆盖率守卫：绝大多数 app 应拿到 Path 真实图标（而非回落 apps 占位 glyph）。
        ///
        /// 阈值取 90%：个别 app 因目标被卸载/路径失效等拿不到图标属正常；但整体
        /// 大面积回落说明抽取链路（GetImage / SHGetFileInfoW / PNG 落盘）坏了。
        #[test]
        fn real_icon_covers_most_apps() {
            let apps = app_list();
            assert!(!apps.is_empty(), "Windows 上应至少枚举到一个应用");
            let path_n = apps
                .iter()
                .filter(|a| matches!(a.icon.kind, IconKind::Path))
                .count();
            let ratio = path_n as f64 / apps.len() as f64;
            assert!(
                ratio >= 0.9,
                "真实图标覆盖率过低：{path_n}/{} = {:.1}%（阈值 90%）",
                apps.len(),
                ratio * 100.0
            );
        }

        /// Path 图标必须指向**真实存在**的 PNG 文件（host 端 decode 依赖落盘文件，
        /// 悬空路径会在 dd-gui 表现为"解码失败 → 占位 glyph"）。
        #[test]
        fn path_icons_point_to_existing_png_files() {
            for app in app_list().iter().take(20) {
                if app.icon.kind == IconKind::Path {
                    let p = std::path::Path::new(&app.icon.value);
                    assert!(
                        p.is_file(),
                        "Path 图标应已落盘：{}（app={}）",
                        app.icon.value,
                        app.title
                    );
                    let head = std::fs::read(p).unwrap();
                    assert_eq!(
                        &head[..8],
                        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
                        "落盘文件应为 PNG：{}",
                        app.icon.value
                    );
                }
            }
        }

        #[test]
        fn file_icon_png_succeeds_for_real_exe() {
            // 抽取一个真实 .exe（IShellItemImageFactory 全链路，含回退 SHGetFileInfoW）
            // 验证：①返回 Some(path)；②路径在 cache 目录里；③文件存在且为合法 PNG
            let exe = std::env::var("ComSpec")
                .unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
            let path = std::path::PathBuf::from(&exe);
            if !path.is_file() {
                eprintln!("[file_icon_png_succeeds_for_real_exe] skip: {exe:?} 不存在");
                return;
            }
            let out =
                unsafe { file_icon_png(&path) }.unwrap_or_else(|| panic!("抽 {exe:?} 图标应成功"));
            assert!(out.is_file(), "落盘 PNG 应存在：{}", out.display());
            let head = std::fs::read(&out).unwrap();
            assert!(head.len() > 8, "PNG 文件应非空：{}", out.display());
            assert_eq!(
                &head[..8],
                &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
            );
        }

        /// AppsFolder 应用不应携带「快捷方式」类副标题（应用本体，干净列表）。
        #[test]
        fn appsfolder_apps_have_no_shortcut_subtitle() {
            for app in app_list().iter() {
                if matches!(app.launch, Launch::AppsFolder(_)) {
                    assert!(
                        app.subtitle.is_none(),
                        "AppsFolder 应用不应有副标题：{}（{:?}）",
                        app.title,
                        app.subtitle
                    );
                }
            }
        }

        /// `.lnk` 兜底项守卫：副标题必须指向 `.exe` 目标（IShellLinkW 解析 +
        /// 非应用链接过滤生效），图标取自目标 exe（无「快捷方式箭头」覆盖）。
        #[test]
        fn lnk_items_point_to_exe_targets() {
            for app in app_list().iter() {
                if matches!(app.launch, Launch::Lnk(_)) {
                    let sub = app.subtitle.as_deref().unwrap_or("");
                    assert!(
                        sub.to_lowercase().ends_with(".exe"),
                        "Lnk 项副标题应为目标 exe 路径：{}（{sub}）",
                        app.title
                    );
                }
            }
        }

        #[test]
        fn steam_appid_parses_rungameid() {
            assert_eq!(
                steam_appid("steam://rungameid/2459000"),
                Some("2459000".to_string())
            );
            assert_eq!(
                steam_appid("steam://rungameid/588650?foo=1"),
                Some("588650".to_string())
            );
            assert_eq!(steam_appid("https://example.com"), None);
            assert_eq!(steam_appid("steam://store/app/123"), None);
            assert_eq!(steam_appid("steam://rungameid/"), None);
        }

        /// 目标 exe 黑名单：主流安装器附属命名全命中，正常应用名零误杀。
        #[test]
        fn junk_exe_blacklist_hits_and_passes() {
            // 命中：卸载器（Inno/NSIS/自定义）、更新器、安装器残留、崩溃/维护/辅助
            for p in [
                r"C:\app\unins000.exe",
                r"C:\app\uninst.exe",
                r"C:\app\Uninstall MyApp.exe",
                r"C:\app\myapp_uninst.exe",
                r"C:\app\un.exe",
                r"C:\app\update.exe",
                r"C:\app\updater.exe",
                r"C:\app\autoupdate.exe",
                r"C:\app\setup.exe",
                r"C:\app\Setup64.exe",
                r"C:\app\install.exe",
                r"C:\app\vcredist_x64.exe",
                r"C:\app\dotnetfx45.exe",
                r"C:\app\dxsetup.exe",
                r"C:\app\crashpad_handler.exe",
                r"C:\app\crashreporter.exe",
                r"C:\app\MaintenanceTool.exe",
                r"C:\app\helper.exe",
                r"C:\app\installernotes.exe", // install 前缀
            ] {
                assert!(is_junk_exe(Path::new(p)), "应为垃圾项（黑名单命中）：{p}");
            }
            // 反例：正常应用主程序（含近似名边界）不误杀
            for p in [
                r"C:\app\notepad.exe",
                r"C:\app\noteins000.exe", // 非 "unins" 前缀
                r"C:\app\undo.exe",       // "un" 仅精确匹配，不作前缀
                r"C:\app\7zFM.exe",
                r"C:\app\Code.exe",
                r"C:\app\steam.exe",
                r"C:\app\upnote.exe",       // 非 "update" 前缀
                r"C:\app\MyApp_update.exe", // _update 后缀不设规则（微信输入法教训）
            ] {
                assert!(!is_junk_exe(Path::new(p)), "不应误杀正常应用：{p}");
            }
        }

        /// 标题黑名单：英文/中文双语命中，正常应用名不误杀。
        #[test]
        fn junk_title_blacklist_bilingual() {
            for t in [
                "Uninstall 7-Zip",
                "uninstall notepad++",
                "卸载 微信",
                "微信 卸载程序",
                "Calculator Update",
                "更新程序",
                "Setup /x",
                "帮助文档",
                "Readme",
                "License Agreement",
                "Maintenance",
                "Crash Reporter",
            ] {
                assert!(is_junk_title(t), "标题应命中黑名单：{t}");
            }
            for t in ["7-Zip", "微信", "Notepad", "计算器", "Dead Cells", "Steam"] {
                assert!(!is_junk_title(t), "不应误杀正常应用：{t}");
            }
        }

        /// 开发工具 / SDK / 诊断类剔除（2026-09-19 真机反馈：`Application
        /// Verifier` 等由 Windows SDK / 驱动包装进开始菜单，普通用户不会启动）。
        #[test]
        fn dev_tool_titles_are_filtered() {
            // 真机实测命中的 8 条（来源：System32 / SysWOW64 / Windows Kits）
            for t in [
                "Application Verifier (WOW)",
                "Application Verifier (X64)",
                "Windows App Cert Kit",
                "Debuggable Package Manager (1)",
                "Developer PowerShell for VS 2022",
                "Developer PowerShell for VS 2022 (1)",
                "AMD Bug Report Tool",
                "Windows Software Development Kit",
            ] {
                assert!(is_junk_title(t), "应剔除开发者工具：{t}");
            }
            // 零误杀：同期列表里的合法应用必须保留（含名字相近的 VS 全家桶）
            for t in [
                "Visual Studio 2022",
                "Visual Studio Code",
                "Visual Studio Installer",
                "PowerShell 7 (x64)",
                "Windows 工具",
                "Git Bash",
            ] {
                assert!(!is_junk_title(t), "不应误杀正常应用：{t}");
            }
        }

        /// 同 exe+参数 去重键：盘符/目录大小写差异归一；参数参与键
        /// （同 exe 不同参数的快捷方式——如米哈游启动器按游戏分发——不算重复）。
        #[test]
        fn exe_dedup_key_case_insensitive_with_args() {
            assert_eq!(
                exe_dedup_key(Path::new(r"C:\Apps\Notepad++.exe"), ""),
                exe_dedup_key(Path::new(r"c:\apps\NOTEPAD++.exe"), "")
            );
            assert_ne!(
                exe_dedup_key(Path::new(r"C:\Apps\a.exe"), ""),
                exe_dedup_key(Path::new(r"C:\Apps\b.exe"), "")
            );
            // 同 exe、不同参数 → 不同键
            assert_ne!(
                exe_dedup_key(Path::new(r"G:\l\launcher.exe"), "game:a"),
                exe_dedup_key(Path::new(r"G:\l\launcher.exe"), "game:b")
            );
        }

        /// AppsFolder 标题过滤：真 UWP（parsing 含 `!`）豁免，伪应用套黑名单。
        #[test]
        fn appsfolder_title_filter_uwp_exempt() {
            // 真 UWP：parsing name 含 `!`（PackageFamily!AppId），标题含黑名单词也放行
            assert!(appsfolder_title_allowed(
                "Microsoft.GetHelp_8wekyb3d8bbwe!App",
                "获取帮助"
            ));
            assert!(appsfolder_title_allowed("X.Y_z!App", "帮助"));
            // 快捷方式注册伪应用（parsing = 显示名）：标题黑名单生效
            assert!(!appsfolder_title_allowed("卸载百度网盘", "卸载百度网盘"));
            assert!(!appsfolder_title_allowed("Uninstall Foo", "Uninstall Foo"));
            // 伪应用但标题干净：放行
            assert!(appsfolder_title_allowed("记事本", "记事本"));
        }

        /// `.url` 协议白名单：Steam 运行协议 + Epic + http(s) 放行，
        /// 其余自定义协议（安装器推广/PWA 链接）不收录。
        #[test]
        fn url_protocol_whitelist() {
            for u in [
                "steam://rungameid/2459000",
                "steam://run/588650",
                "steam://open/588650",
                "com.epicgames.launcher://apps/Cataclismo?action=launch",
                "http://example.com",
                "https://example.com/path?q=1",
                "STEAM://RUNGAMEID/123", // 大小写不敏感
            ] {
                assert!(url_protocol_allowed(u), "应放行：{u}");
            }
            for u in [
                "steam://store/app/123", // Steam 商店页非运行协议
                "steam://invalid",
                "discord://",
                "skype:",
                "ftp://example.com",
                "com.otherprotocol://x",
            ] {
                assert!(!url_protocol_allowed(u), "应拦截：{u}");
            }
        }

        /// 真机集成守卫：`.lnk` 兜底项全部通过垃圾过滤（黑名单/去重后
        /// 不应有卸载器/更新器类条目漏网）。
        #[test]
        fn lnk_items_pass_junk_filters() {
            for app in app_list().iter() {
                if let Launch::Lnk(_) = app.launch {
                    let target = Path::new(app.subtitle.as_deref().unwrap_or(""));
                    assert!(
                        !is_junk_exe(target),
                        "Lnk 项目标不应为安装附属工具：{}（{}）",
                        app.title,
                        app.subtitle.as_deref().unwrap_or("")
                    );
                    assert!(
                        !is_junk_title(&app.title),
                        "Lnk 项标题不应命中黑名单：{}",
                        app.title
                    );
                }
            }
        }

        #[test]
        fn steam_library_paths_parses_vdf() {
            // 构造临时 Steam 目录 + steamapps/libraryfolders.vdf，验证 vdf 解析。
            // vdf 真实格式用 `\\` 转义反斜杠（源字面量 `\\\\` = 文件内双反斜杠）。
            let tmp = std::env::temp_dir().join(format!("ddrun_steam_t_{}", std::process::id()));
            let steamapps = tmp.join("steamapps");
            std::fs::create_dir_all(&steamapps).ok();
            let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"g:\\\\program files (x86)\\\\steam\"\n\t}\n}\n";
            std::fs::write(steamapps.join("libraryfolders.vdf"), vdf).ok();
            let libs = steam_library_paths(&tmp);
            let _ = std::fs::remove_dir_all(&tmp);
            let has_default = libs.iter().any(|p| p.ends_with("steamapps"));
            let has_vdf_lib = libs.iter().any(|p| {
                let s = p.to_string_lossy().replace('\\', "/");
                s.contains("g:/program files (x86)/steam/steamapps")
            });
            assert!(has_default, "应含默认库 steamapps：{:?}", libs);
            assert!(has_vdf_lib, "应解析出 vdf 中的库路径：{:?}", libs);
        }

        /// P8 回归锚：`DDRUN_STEAM_ROOT` 显式覆盖进入枚举清单（便携/测试钩子，
        /// 与 `DDRUN_EVERYTHING_DIR` 命名一致）；盘符硬编码已删除——全文件
        /// 仅剩 `exe_dedup_key` 任意字符串夹具两行（生产代码零盘符字面量）。
        /// 经可注入主体测试，避免进程级 env 修改与并行测试竞态。
        #[test]
        fn steam_install_dirs_env_override_injected() {
            // 夹具：临时目录 + steamapps 子目录（过 retain 过滤）
            let tmp = std::env::temp_dir().join(format!("ddrun_steam_root_{}", std::process::id()));
            std::fs::create_dir_all(tmp.join("steamapps")).unwrap();
            let dirs = steam_install_dirs_with(Some(tmp.to_str().unwrap()));
            let _ = std::fs::remove_dir_all(&tmp);
            assert!(
                dirs.iter().any(|d| d == &tmp),
                "显式覆盖目录应进入候选清单，实得 {dirs:?}"
            );
        }

        /// 真机集成守卫：三问题修复的端到端验证。
        ///
        /// **机器相关（R-09）：默认 `#[ignore]`**——断言本机安装 Flowframes
        /// / Dead Cells、且未安装 Cataclismo，任何其他机器/CI 必失败。
        /// 如需真机复验：`cargo test -p dd-ext -- --ignored machine_`。
        /// 夹具化的等价验证见 [`r09_apps_enum_from_fixture`]。
        #[test]
        #[ignore = "机器相关：依赖本机安装 Flowframes / Dead Cells、未装 Cataclismo"]
        fn machine_steam_installed_shown_uninstalled_filtered_root_lnk_shown() {
            let apps = app_list();
            let titles: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
            assert!(
                titles.iter().any(|t| t.contains("flowframes")),
                "Flowframes 应被枚举（开始菜单根级 .lnk）：{:?}",
                titles
            );
            assert!(
                titles.iter().any(|t| t.contains("dead cells")),
                "Dead Cells 应保留（已安装 Steam 游戏）：{:?}",
                titles
            );
            assert!(
                !titles.iter().any(|t| t.contains("cataclismo")),
                "Cataclismo 应被过滤（未安装 Steam 游戏）：{:?}",
                titles
            );
        }

        /// R-09：合成夹具枚举——临时目录注入**根级**与**子目录** `.lnk`
        ///（COM IShellLink 现生成，目标 `System32\notepad.exe`）→ 枚举结果
        /// 含两个夹具项（根级收录 = Flowframes 回归；递归覆盖；目标 exe
        /// 过滤与去重链路走真实代码）。不依赖本机安装状态。
        #[test]
        fn r09_apps_enum_from_fixture() {
            // 目标 exe：Win10/11 均存在于 System32（.lnk 过滤要求目标存在）。
            // 两个夹具指向**不同** exe——同 exe+参数去重是生产语义，相同目标
            // 会被第二个去重丢弃（该项行为由既有去重单测覆盖）。
            let system32 = std::env::var_os("SystemRoot")
                .map(|r| std::path::PathBuf::from(r).join("System32"))
                .unwrap_or_default();
            let notepad = system32.join("notepad.exe");
            let cmd = system32.join("cmd.exe");
            assert!(notepad.is_file(), "夹具前提：System32\\notepad.exe 存在");
            assert!(cmd.is_file(), "夹具前提：System32\\cmd.exe 存在");

            let root = std::env::temp_dir().join(format!(
                "dd-ext-apps-r09-{}-{}",
                std::process::id(),
                std::time::Instant::now().elapsed().as_nanos()
            ));
            let sub = root.join("Programs").join("fixture-sub");
            std::fs::create_dir_all(&sub).unwrap();
            let root_lnk = root.join("ddrun-r09-root-fixture.lnk");
            let sub_lnk = sub.join("ddrun-r09-sub-fixture.lnk");
            assert!(
                create_lnk_fixture(&root_lnk, &notepad),
                "生成根级 .lnk 夹具"
            );
            assert!(create_lnk_fixture(&sub_lnk, &cmd), "生成子目录 .lnk 夹具");

            let mut apps = Vec::new();
            let mut seen = HashSet::new();
            let mut seen_exe = HashSet::new();
            collect_lnk_fallback_from_root(root.clone(), &mut apps, &mut seen, &mut seen_exe);
            let _ = std::fs::remove_dir_all(&root);

            let titles: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
            assert!(
                titles.iter().any(|t| t.contains("ddrun-r09-root-fixture")),
                "根级 .lnk 夹具应被枚举（Flowframes 回归）：{:?}",
                titles
            );
            assert!(
                titles.iter().any(|t| t.contains("ddrun-r09-sub-fixture")),
                "子目录 .lnk 夹具应被递归枚举：{:?}",
                titles
            );
        }

        /// R-09 夹具助手：经 COM `IShellLinkW::SetPath` + `IPersistFile::Save`
        /// 生成真实 `.lnk`（与生产 `lnk_target` 同一解析链路可读回）。
        fn create_lnk_fixture(path: &std::path::Path, target: &std::path::Path) -> bool {
            use windows_sys::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            };
            unsafe {
                CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
                let mut link: *mut core::ffi::c_void = std::ptr::null_mut();
                if CoCreateInstance(
                    &CLSID_SHELL_LINK,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ISHELL_LINKW,
                    &mut link,
                ) != 0
                    || link.is_null()
                {
                    return false;
                }
                // IShellLinkW 槽 3 = SetPath(pszFile)
                let vt = *(link as *const *const IShellLinkSetPathVtbl);
                let target_wide: Vec<u16> = target
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                if ((*vt).set_path)(link, target_wide.as_ptr()) != 0 {
                    com_release(link);
                    return false;
                }
                let Some(persist) = com_qi(link, &IID_IPERSIST_FILE) else {
                    com_release(link);
                    return false;
                };
                // IPersistFile 槽 5 = Save(pszFileName, fRemember)
                let pvt = *(persist as *const *const IPersistFileSaveVtbl);
                let path_wide: Vec<u16> = path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let ok = ((*pvt).save)(persist, path_wide.as_ptr(), 1) == 0;
                com_release(persist);
                com_release(link);
                ok
            }
        }

        #[test]
        fn invoke_unknown_index_toasts() {
            let p = InvokeParams {
                id: "apps.run.999999".into(),
                sender: Sender::TopLevel,
                context: None,
            };
            let (result, _) = handle_invoke(&p);
            assert!(matches!(result, CommandResult::ShowToast { .. }));
        }

        #[test]
        fn url_target_parses_ascii_and_utf16() {
            // 真实场景：Steam 自动生成的 .url 是 ANSI/UTF-8；少数工具写为 UTF-16 + BOM。
            let dir = std::env::temp_dir().join(format!("dd-ext-apps-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();

            // ANSI/UTF-8：Steam 风格
            let ascii = dir.join("45号电车.url");
            std::fs::write(
                &ascii,
                "[{000214A0-0000-0000-C000-000000000046}]\n\
                 Prop3=19,0\n\
                 [InternetShortcut]\n\
                 URL=steam://rungameid/3711590\n\
                 IconIndex=0\n",
            )
            .unwrap();
            assert_eq!(
                url_target(&ascii).as_deref(),
                Some("steam://rungameid/3711590")
            );

            // UTF-16 LE + BOM
            let utf16: Vec<u16> = {
                let mut s = vec![0xFEFF]; // BOM
                for cu in "[InternetShortcut]\nURL=https://example.com/\n".encode_utf16() {
                    s.push(cu);
                }
                s
            };
            let bytes: Vec<u8> = utf16.iter().flat_map(|c| c.to_le_bytes()).collect();
            let u16p = dir.join("example.url");
            std::fs::write(&u16p, &bytes).unwrap();
            assert_eq!(url_target(&u16p).as_deref(), Some("https://example.com/"));

            // 不存在的文件 → None
            assert!(url_target(&dir.join("missing.url")).is_none());

            // URL= 缺失 → None
            let nokey = dir.join("nokey.url");
            std::fs::write(&nokey, "[InternetShortcut]\nIconIndex=0\n").unwrap();
            assert!(url_target(&nokey).is_none());

            std::fs::remove_dir_all(&dir).ok();
        }

        /// R-11：超过 64 KiB 的 `.url` 被拒（即便内容含合法 `URL=` 行）——
        /// S-04 同类口径，恶意超大文件不再整读。
        #[test]
        fn r11_url_over_limit_rejected() {
            let dir = std::env::temp_dir().join(format!("dd-ext-r11-big-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let big = dir.join("big.url");
            let mut body = String::from("[InternetShortcut]\nURL=https://example.com/\n");
            body.push_str(&"x".repeat(70 * 1024));
            std::fs::write(&big, &body).unwrap();
            assert!(body.len() as u64 > URL_MAX_BYTES);
            assert!(url_target(&big).is_none(), "超限 .url 应返回 None");
            assert!(url_icon_file(&big).is_none(), "超限 .url 抽图标同样应拒绝");
            std::fs::remove_dir_all(&dir).ok();
        }

        /// R-11：正常小文件解析不受限幅影响（`URL=` 照常取出）。
        #[test]
        fn r11_url_normal_parsed() {
            let dir = std::env::temp_dir().join(format!("dd-ext-r11-ok-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let p = dir.join("normal.url");
            std::fs::write(&p, "[InternetShortcut]\nURL=steam://rungameid/3711590\n").unwrap();
            assert_eq!(url_target(&p).as_deref(), Some("steam://rungameid/3711590"));
            std::fs::remove_dir_all(&dir).ok();
        }

        /// R-11：目录 / 非普通文件 → `None`（metadata 的 `is_file` 判定）。
        #[test]
        fn r11_url_directory_rejected() {
            let dir = std::env::temp_dir().join(format!("dd-ext-r11-dir-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            // 直接把目录当 .url 路径传入
            assert!(url_target(&dir).is_none(), "目录应返回 None");
            std::fs::remove_dir_all(&dir).ok();
        }

        #[test]
        fn file_stem_strips_url_extension() {
            let dir = std::env::temp_dir().join(format!("dd-ext-stem-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let p = dir.join("45号电车.url");
            assert_eq!(file_stem(&p).as_deref(), Some("45号电车"));
            std::fs::remove_dir_all(&dir).ok();
        }
    }
}

/// 抽取任意 exe 的真实图标并落盘为 PNG（窗口切换器用：窗口行显示所属进程图标）。
///
/// 与「应用」列表共用同一条抽取管线（`SHCreateItemFromParsingName` 48px →
/// `SHGetFileInfoW` 32px 回落 → 掩码 alpha → 零依赖 PNG），但**缓存目录独立**
/// （`window-icons` / 前缀 `win`）：聚合阶段是每扩展一个线程并行拉取，两个模块
/// 若写同一缓存文件，`store_png` 的非原子写会留下截断 PNG（宿主读到即负缓存
/// 整个会话）。独立目录的代价只是同一程序在「应用」「窗口」各存一份（各几 KB）。
///
/// # Safety
///
/// 内部只调 Shell / GDI，句柄在 `file_icon_png_into` 内释放；不接收裸句柄，
/// 故对外是安全函数。调用会做磁盘/注册表查询，属**阻塞**调用。
///
/// 注意文件名里的 `-48` 是**目标档位**，实际像素可能只有 32×32：聚合线程没有
/// STA 初始化时 `SHCreateItemFromParsingName` 会失败并回落到 `SHGetFileInfoW`
/// 32px 老链路（实测首次抽取产物即 32×32）。24 逻辑点图标格足够，宿主按格缩放。
#[cfg(windows)]
pub(crate) fn exe_icon_png(path: &std::path::Path) -> Option<std::path::PathBuf> {
    const WINDOW_ICON_CACHE_SUB: &str = "window-icons";
    const WINDOW_ICON_CACHE_PREFIX: &str = "win";
    unsafe { sys::file_icon_png_into(path, WINDOW_ICON_CACHE_SUB, WINDOW_ICON_CACHE_PREFIX) }
}

/// exe 的本地化显示名（版本资源 `FileDescription`；实测 `SystemSettings.exe`
/// → 「设置」，`ApplicationFrameHost.exe` → 「Application Frame Host」）。
///
/// 窗口切换器用它给 UWP 框架窗口行做副标题——这类窗口的进程名是通用宿主，
/// 显示出来没有信息量。`None` = 无版本资源 / 该项为空，调用方回落文件主干名。
/// 阻塞调用（读磁盘 + 解析版本资源），与图标同上在聚合后台线程执行。
#[cfg(windows)]
pub(crate) fn exe_display_name(path: &std::path::Path) -> Option<String> {
    unsafe { sys::version_file_description(path) }
}

/// 版本资源翻译项选择（纯函数，可单测）：**系统 UI 语言优先**，其次资源里
/// 的第一条；空表 → `None`（调用方据此直接回落）。
///
/// 只有 Windows 分支调用（Unix 上无版本资源可读），故仅 `cfg(windows)`——
/// 加 `cfg(test)` 会让 Unix 测试构建出现 dead_code。
#[cfg(windows)]
fn pick_translation(pairs: &[(u16, u16)], ui_lang: u16) -> Option<(u16, u16)> {
    let want = ui_lang & 0x03ff;
    pairs
        .iter()
        .copied()
        .find(|(lang, _)| lang & 0x03ff == want)
        .or_else(|| pairs.first().copied())
}

/// 非 Windows 实现（S3，2026-10-31）：macOS 扫描 `/Applications`（与
/// `~/Applications`，`.app` 包经 `open` 启动）；Linux 解析 `.desktop`
/// （`/usr/share/applications` + `~/.local/share/applications`，`Exec`
/// 去字段码后直连 argv）+ PATH 逐目录扫可执行位。图标统一回落 glyph
/// （跨平台图标抽取不属本腿，记档）；N2 用户屏蔽名单的注入通道
/// （`CONFIGURED_BLOCKLIST`）为 cfg(windows)，unix 暂不接（后续批次）。
/// 枚举结果进程级缓存（OnceLock，同 Windows `APP_CACHE` 口径）。
#[cfg(not(windows))]
mod sys {
    use super::*;
    use crate::Effect;
    use dd_protocol::model::{CommandRef, Icon, IconKind};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    const MAX_APPS: usize = 400;
    const FALLBACK_GLYPH: &str = "\u{E7C4}"; // 与 Windows 分支同回落 glyph

    enum Launch {
        /// macOS：`open <bundle>`（LaunchServices 解析 .app）。
        MacOpen(PathBuf),
        /// Linux：直连 argv（.desktop `Exec` 去字段码 / PATH 可执行）。
        Cmd { program: String, args: Vec<String> },
    }

    struct App {
        title: String,
        subtitle: Option<String>,
        icon: Icon,
        launch: Launch,
    }

    fn icon_fallback() -> Icon {
        Icon {
            kind: IconKind::Glyph,
            value: FALLBACK_GLYPH.to_string(),
        }
    }

    fn push_app(out: &mut Vec<App>, title: String, subtitle: Option<String>, launch: Launch) {
        if out.len() >= MAX_APPS || title.is_empty() {
            return;
        }
        // 同名去重（先到先得）：.desktop 与 PATH 可执行、多 PATH 目录间的
        // 重复条目只留第一处（列表干净优先于来源完备）。
        if out.iter().any(|a| a.title == title) {
            return;
        }
        out.push(App {
            title,
            subtitle,
            icon: icon_fallback(),
            launch,
        });
    }

    // ── macOS ──

    /// 扫描目录下的 `.app` 包（仅顶层一层——/Applications 的嵌套子目录是
    /// 厂商归类，不是应用）；title = 包目录名去 `.app` 后缀。
    fn macos_apps(dir: &Path, out: &mut Vec<App>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for p in entries.flatten() {
            let path = p.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(stem) = name.strip_suffix(".app") else {
                continue;
            };
            if path.is_dir() {
                push_app(out, stem.to_string(), None, Launch::MacOpen(path));
            }
        }
    }

    // ── Linux ──

    /// 解析单个 `.desktop` 文本 → `(Name, Exec)`。仅收 `[Desktop Entry]` 节；
    /// `NoDisplay` / `Hidden` 为真、`Type` 非 Application（含缺省按规范视为
    /// Application）、缺 `Name` / `Exec` → None（调用方跳过）。
    fn parse_desktop(text: &str) -> Option<(String, String)> {
        let mut name = None;
        let mut exec = None;
        let mut hidden = false;
        let mut in_entry = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "Name" => name = Some(v.trim().to_string()),
                "Exec" => exec = Some(v.trim().to_string()),
                "NoDisplay" if v.trim().eq_ignore_ascii_case("true") => hidden = true,
                "Hidden" if v.trim().eq_ignore_ascii_case("true") => hidden = true,
                "Type" if !v.trim().is_empty() && v.trim() != "Application" => return None,
                _ => {}
            }
        }
        match (name, exec, hidden) {
            (Some(name), Some(exec), false) if !name.is_empty() && !exec.is_empty() => {
                Some((name, exec))
            }
            _ => None,
        }
    }

    /// `.desktop` 的 `Exec` 值 → argv（首词 + 参数）。规范：独立字段码
    /// （`%f` `%F` `%u` `%U` `%d` `%D` `%n` `%N` `%i` `%c` `%k`，`%%` 同）
    /// 由启动方展开——本扩展不传参，直接丢弃；引号段合并为单 token
    /// （Desktop Entry Spec 的引号规则最小实现：成对 `"` / `'`）。
    fn exec_to_argv(exec: &str) -> Option<(String, Vec<String>)> {
        let is_field_code = |t: &str| {
            t.len() == 2 && t.starts_with('%') && t.as_bytes()[1].is_ascii_alphabetic() || t == "%%"
        };
        let mut tokens: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut quote: Option<char> = None;
        let mut has_token = false;
        for ch in exec.chars() {
            match quote {
                Some(q) if ch == q => quote = None,
                Some(_) => cur.push(ch),
                None if ch == '"' || ch == '\'' => {
                    quote = Some(ch);
                    has_token = true;
                }
                None if ch.is_whitespace() => {
                    if has_token {
                        tokens.push(std::mem::take(&mut cur));
                        has_token = false;
                    }
                }
                None => {
                    cur.push(ch);
                    has_token = true;
                }
            }
        }
        if has_token {
            tokens.push(cur);
        }
        let mut iter = tokens.into_iter().filter(|t| !is_field_code(t));
        let program = iter.next()?;
        Some((program, iter.collect()))
    }

    /// PATH 逐目录扫可执行位（同名去重，先到先得；仅顶层一层文件）。
    fn path_executables(path_var: &str, out: &mut Vec<App>) {
        for dir in path_var.split(':').filter(|d| !d.is_empty()) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            use std::os::unix::fs::PermissionsExt;
            for p in entries.flatten() {
                let path = p.path();
                let Ok(md) = p.metadata() else {
                    continue;
                };
                if !md.is_file() || md.permissions().mode() & 0o111 == 0 {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                push_app(
                    out,
                    name.to_string(),
                    Some(dir.to_string()),
                    Launch::Cmd {
                        program: path.to_string_lossy().to_string(),
                        args: Vec::new(),
                    },
                );
            }
        }
    }

    fn app_list() -> &'static Vec<App> {
        static APPS: OnceLock<Vec<App>> = OnceLock::new();
        APPS.get_or_init(|| {
            let mut out: Vec<App> = Vec::new();
            if cfg!(target_os = "macos") {
                macos_apps(Path::new("/Applications"), &mut out);
                if let Some(home) = std::env::var_os("HOME") {
                    macos_apps(&PathBuf::from(home).join("Applications"), &mut out);
                }
            } else {
                for dir in [
                    "/usr/share/applications",
                    &format!(
                        "{}/.local/share/applications",
                        std::env::var("HOME").unwrap_or_default()
                    ),
                ] {
                    let Ok(entries) = std::fs::read_dir(dir) else {
                        continue;
                    };
                    for p in entries.flatten() {
                        let path = p.path();
                        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                            continue;
                        }
                        let Ok(text) = std::fs::read_to_string(&path) else {
                            continue;
                        };
                        let Some((name, exec)) = parse_desktop(&text) else {
                            continue;
                        };
                        let Some((program, args)) = exec_to_argv(&exec) else {
                            continue;
                        };
                        push_app(&mut out, name, None, Launch::Cmd { program, args });
                    }
                }
                if let Ok(path_var) = std::env::var("PATH") {
                    path_executables(&path_var, &mut out);
                }
            }
            out
        })
    }

    pub fn top_level_commands() -> Vec<CommandItem> {
        app_list()
            .iter()
            .enumerate()
            .map(|(i, app)| CommandItem {
                id: format!("apps.run.{i}"),
                title: app.title.clone(),
                subtitle: app.subtitle.clone(),
                icon: Some(app.icon.clone()),
                section: Some(tr("应用", "Apps").to_string()),
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            })
            .collect()
    }

    pub fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
        let idx: usize = params
            .id
            .strip_prefix("apps.run.")
            .and_then(|s| s.parse().ok())
            .unwrap_or(usize::MAX);
        let apps = app_list();
        let Some(app) = apps.get(idx) else {
            return (
                CommandResult::ShowToast {
                    message: tr(
                        "应用不存在或列表已变化：{}",
                        "App not found or list changed: {}",
                    )
                    .replace("{}", &params.id),
                    duration_ms: Some(2_500),
                },
                Vec::new(),
            );
        };
        let spawned = match &app.launch {
            Launch::MacOpen(path) => std::process::Command::new("open")
                .arg(path)
                .spawn()
                .map(|_| ()),
            Launch::Cmd { program, args } => std::process::Command::new(program)
                .args(args)
                .spawn()
                .map(|_| ()),
        };
        match spawned {
            Ok(()) => (CommandResult::Dismiss, Vec::new()),
            Err(e) => (
                CommandResult::ShowToast {
                    message: tr("启动 {} 失败：{e}", "Failed to launch {}: {e}")
                        .replace("{e}", &e.to_string())
                        .replace("{}", &app.title),
                    duration_ms: Some(3_000),
                },
                Vec::new(),
            ),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// S3：.desktop 解析——NoDisplay / Hidden / 非 Application / 缺 Exec
        /// 全部跳过；`Type` 缺省（规范默认 Application）放行。
        #[test]
        fn parse_desktop_filters_nondisplay_and_requires_exec() {
            assert!(parse_desktop("not a desktop").is_none());
            assert!(
                parse_desktop("[Desktop Entry]\nName=X\n").is_none(),
                "缺 Exec"
            );
            assert!(
                parse_desktop("[Desktop Entry]\nName=X\nExec=x %U\nNoDisplay=true\n").is_none(),
                "NoDisplay=true 跳过"
            );
            assert!(
                parse_desktop("[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").is_none(),
                "Hidden=true 跳过"
            );
            assert!(
                parse_desktop("[Desktop Entry]\nName=X\nExec=x\nType=Link\n").is_none(),
                "Type=Link 跳过"
            );
            let ok = parse_desktop("[Desktop Entry]\nName=计算器\nExec=calc %U\n").unwrap();
            assert_eq!(ok, ("计算器".to_string(), "calc %U".to_string()));
            let no_type = parse_desktop("[Desktop Entry]\nName=Y\nExec=y\n").unwrap();
            assert_eq!(no_type.0, "Y");
        }

        /// S3：Exec → argv——独立字段码丢弃、引号段合并且内部空格保留。
        #[test]
        fn exec_to_argv_strips_field_codes_and_respects_quotes() {
            let (p, a) = exec_to_argv("google-chrome-stable %U").unwrap();
            assert_eq!(p, "google-chrome-stable");
            assert!(a.is_empty());
            let (p, a) = exec_to_argv("/usr/bin/code -n %F").unwrap();
            assert_eq!(p, "/usr/bin/code");
            assert_eq!(a, vec!["-n"]);
            let (p, a) = exec_to_argv("sh -c \"exec foo --bar=1\" %k").unwrap();
            assert_eq!(p, "sh");
            assert_eq!(a, vec!["-c", "exec foo --bar=1"]);
            assert!(exec_to_argv("%U").is_none(), "纯字段码 → 无程序词");
        }

        /// S3：PATH 扫描——可执行位判据 + 同名先到先得去重。
        #[test]
        fn path_executables_dedupe_and_require_exec_bit() {
            let d1 = std::env::temp_dir().join(format!("ddext-path1-{}", std::process::id()));
            let d2 = std::env::temp_dir().join(format!("ddext-path2-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d1);
            let _ = std::fs::remove_dir_all(&d2);
            std::fs::create_dir_all(&d1).unwrap();
            std::fs::create_dir_all(&d2).unwrap();
            use std::os::unix::fs::PermissionsExt;
            let exe = d1.join("mytool");
            std::fs::write(&exe, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
            let noexec = d1.join("plain");
            std::fs::write(&noexec, "data").unwrap();
            std::fs::set_permissions(&noexec, std::fs::Permissions::from_mode(0o644)).unwrap();
            let dup = d2.join("mytool");
            std::fs::write(&dup, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&dup, std::fs::Permissions::from_mode(0o755)).unwrap();
            let mut out = Vec::new();
            path_executables(&format!("{}:{}", d1.display(), d2.display()), &mut out);
            let _ = (std::fs::remove_dir_all(&d1), std::fs::remove_dir_all(&d2));
            let names: Vec<&str> = out.iter().map(|a| a.title.as_str()).collect();
            assert_eq!(names, vec!["mytool"], "plain 无执行位跳过；d2 同名去重");
            assert_eq!(out[0].subtitle.as_deref(), Some(d1.to_str().unwrap()));
        }

        /// S3（macOS 门内）：/Applications 扫描——仅 .app 目录、去后缀命名。
        #[test]
        #[cfg(target_os = "macos")]
        fn macos_apps_scans_bundles() {
            let d = std::env::temp_dir().join(format!("ddext-apps-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("Foo.app")).unwrap();
            std::fs::create_dir_all(d.join("Bar.app/Contents")).unwrap();
            std::fs::write(d.join("notes.txt"), "x").unwrap();
            let mut out = Vec::new();
            macos_apps(&d, &mut out);
            let _ = std::fs::remove_dir_all(&d);
            let titles: Vec<&str> = out.iter().map(|a| a.title.as_str()).collect();
            assert_eq!(titles, vec!["Foo", "Bar"], "仅 .app 目录、去后缀");
        }
    }
}
