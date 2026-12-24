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
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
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
    CreateWindowExW, DefWindowProcW, DestroyIcon, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WM_APP, WNDCLASSW,
};

#[path = "lnk.rs"]
mod lnk;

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
    get_parent:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut core::ffi::c_void) -> HRESULT,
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
const IID_ISHELL_ITEM_IMAGE_FACTORY: GUID = GUID::from_u128(0xbcc18b79_ba16_442f_80c4_8a59c30c463b);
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
            || SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, std::ptr::null_mut(), &mut pidl) != 0
        {
            APPS_FOLDER_WATCH_READY.store(true, Ordering::Release);
            return;
        }
        let entry = SHChangeNotifyEntry {
            pidl,
            fRecursive: 1,
        };
        // Shell 注册项在进程生命周期内持有该 PIDL。
        let events =
            (SHCNE_CREATE | SHCNE_DELETE | SHCNE_UPDATEDIR | SHCNE_UPDATEITEM | SHCNE_ASSOCCHANGED)
                as i32;
        let sources = SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery;
        let registration =
            SHChangeNotifyRegister(hwnd, sources, events, APPS_FOLDER_CHANGE_MESSAGE, 1, &entry);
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

    // ② 开始菜单 .lnk/.url 兜底与 ① AppsFolder 枚举互不依赖（仅最终去重依赖
    // 顺序），放进独立线程并行：AppsFolder 的 Shell EnumObjects 与开始菜单
    // 的逐项 .lnk 解析串行会压穿协议 3 s 请求窗口。候选在工作线程只做无
    // 跨源状态的过滤，最终仍按「先 AppsFolder、后开始菜单」的原顺序合并，
    // 标题 / exe 去重优先级与产物完全一致。
    let lnk_handle = {
        let roots = start_menu_roots();
        std::thread::spawn(move || {
            // 工作线程使用自己的 COM 单元（STA，与主线程一致）；仅少数无法
            // 直接读二进制的 .lnk 会走 COM 回落。
            unsafe {
                CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            }
            let mut candidates = Vec::new();
            for root in roots {
                lnk::collect_lnk_candidates_from_root(root, &mut candidates);
            }
            candidates
        })
    };

    // ① shell:AppsFolder：应用本体（UWP + 桌面应用），对齐 PowerToys CmdPal
    match collect_apps_folder(&mut apps, &mut seen) {
        Ok(n) => log::debug!("[dd-ext-apps] AppsFolder 枚举到 {n} 个应用"),
        Err(e) => {
            log::warn!("[dd-ext-apps] AppsFolder 枚举失败（仅用开始菜单 .lnk 兜底）：{e}")
        }
    }

    let candidates = match lnk_handle.join() {
        Ok(candidates) => candidates,
        Err(payload) => std::panic::resume_unwind(payload),
    };
    lnk::merge_lnk_candidates(candidates, &mut apps, &mut seen, &mut seen_exe);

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

/// 枚举 `shell:AppsFolder`（应用本体），逐项产出 App 并按显示名去重。
///
/// 链路（经典 Shell 枚举路径，规避 `BHID_EnumItems` 在部分系统上的
/// `E_NOINTERFACE` 问题——实测 Win11 上该 handler 不可用）：
/// `SHGetKnownFolderIDList(FOLDERID_AppsFolder)` → `SHCreateItemFromIDList`
/// → `BindToHandler(BHID_SFObject, IID_IShellFolder)` → `EnumObjects`
/// → `IEnumIDList::Next` → `SHCreateItemWithParent` 重建每项的 `IShellItem`。
/// 每项：`GetDisplayName` 取显示名与 parsing name（= AppUserModelID），
/// 图标经 `IShellItemImageFactory`（QI 自活动 item）抽 48px。
fn collect_apps_folder(apps: &mut Vec<App>, seen: &mut HashSet<String>) -> Result<usize, String> {
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, std::ptr::null_mut(), &mut pidl) != 0 {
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
                    if SHCreateItemWithParent(pidl, psf, child, &IID_ISHELL_ITEM, &mut item) == 0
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
    if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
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
unsafe fn shell_item_icon_png(item: *mut core::ffi::c_void, cache_key: &str) -> Option<PathBuf> {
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
fn collect_lnk_fallback_from_root(
    root: PathBuf,
    apps: &mut Vec<App>,
    seen: &mut HashSet<String>,
    seen_exe: &mut HashSet<String>,
) {
    let mut candidates = Vec::new();
    lnk::collect_lnk_candidates_from_root(root, &mut candidates);
    lnk::merge_lnk_candidates(candidates, apps, seen, seen_exe);
}

#[cfg(test)]
#[path = "windows/tests.rs"]
mod tests;
