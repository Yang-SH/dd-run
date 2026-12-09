//! 共享图标管线（Windows Shell 图标 → PNG → 落盘缓存）。
//!
//! **为什么独立成模块**（2026-09-19）：同一套 HICON/HBITMAP → PNG 管线原本只存在于
//! [`crate::builtins::apps`]，文件搜索扩展需要「按文件类型显示真实图标」，若复制一份
//! 会产生双份维护——该管线内含 4 处真机坑（掩码型图标 alpha、掩码行 DWORD 对齐、
//! `GetDIBits` 负高 top-down、缓存 PNG 魔数自愈），漂移风险高。故上移为共享模块：
//! - [`crate::builtins::apps`]：应用图标（48px，`IShellItemImageFactory` 优先，
//!   `SHGetFileInfoW` 32px 回落）；
//! - `dd-ext-search`（bin）：文件类型图标（32px，`SHGetFileInfoW`，见
//!   [`file_type_icon_png`]）。
//!
//! 对外可见性为 `pub`：`bin/*.rs` 是**独立 crate**（同一 package 的 bin target），
//! 无法访问 lib 的 `pub(crate)` 项。除 dd-ext 自身的 bin 外不预期有其他使用者。
//!
//! 缓存布局：`<数据目录>/dd-run/cache/<prefix>-icons[-vN]/<prefix>-<hash16>-<size>.png`
//! （与 `dd_host::manifest::cache_dir()` 同源推导，见 [`cache_dir`]；`-vN` 为口径
//! 版本位，见 [`FILE_ICON_CACHE_SUB`]）。
//!
//! PNG 编码交由 [`crate::png`]（零依赖，E2，2026-09-19）——本模块只做 Shell/GDI 抽取、
//! alpha 修正与缓存落盘，不负责字节流格式。

use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::sync::Mutex;

#[cfg(windows)]
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Shell 图标抽取的**进程级串行锁**（仅 Windows）。
///
/// 2026-12-09 定位：`dd-ext-search` 测试进程在 CI 上稳定 `0xc0000005`，探针取证显示
/// 出错指令落在 `MEM_FREE` 的映像区（`state=0x10000`、`protect=0x1`）——典型的
/// 「跳进已卸载 DLL」，调用链根部是图标 worker（4 线程）里的 `SHGetFileInfoW`。
/// Shell 侧在取图标时按引用计数装载/卸载 `imageres.dll` 一类资源模块，多线程同时
/// 进入时存在窄窗口：一边 `FreeLibrary`，另一边还在该模块里执行。
///
/// 这里只把 **Shell 调用本身**串行化：PNG 编码、alpha 修正与落盘仍各线程并行，
/// 图标管线总体吞吐不受影响（每次调用是微秒级的资源查询，且有磁盘缓存）。
#[cfg(windows)]
static SHELL_ICON_LOCK: Mutex<()> = Mutex::new(());

/// 取 Shell 图标串行锁（中毒视为已释放：单次图标失败不该拖垮后续抽取）。
///
/// 除 `SHGetFileInfoW` 外，`search_index::known_folder` 的 `SHGetKnownFolderPath`
/// 也走这把锁——两个 Shell 入口一旦交叉，Shell 侧的模块引用计数就会在多线程间
/// 抖动（见上），这也是 2026-12-09 崩溃的另一半成因。
#[cfg(windows)]
pub fn shell_icon_guard() -> std::sync::MutexGuard<'static, ()> {
    SHELL_ICON_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// PNG 魔数（含前 8 字节）；缓存自愈判据见 [`is_png`]。
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// 图标缓存基目录：`%APPDATA%\dd-run\cache\<sub>\`
/// （`sub` = `apps-icons` / `file-icons-v2` …；与 `dd-host::manifest::cache_dir()` 同源）。
pub fn cache_dir(sub: &str) -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("dd-run").join("cache").join(sub))
}

/// 稳定哈希缓存键（任意标识串）→ 16-hex 文件名片段。
///
/// 用 `DefaultHasher`：跨运行稳定（不随机化种子），足以避免文件名非法字符问题；
/// 碰撞概率对本用途（几十到几千个键）可忽略，且碰撞最坏后果是图标串用（非正确性缺陷）。
pub fn cache_key(key: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// 缓存文件名：`<prefix>-<hash16>-<size>.png`（纯函数，单测锚点）。
pub fn cache_file_name(prefix: &str, key: &str, size: u32) -> String {
    format!("{prefix}-{}-{size}.png", cache_key(key))
}

/// 字节是否为合法 PNG（魔数校验，纯函数，单测锚点）。
///
/// 自愈判据：落盘文件若**不是**合法 PNG（上次写入因 IO/中断失败留下的残片），
/// 视为未命中 → 上层重抽覆盖。
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= PNG_MAGIC.len() && bytes[..PNG_MAGIC.len()] == PNG_MAGIC
}

/// 若 cache 已有该 key 的 PNG（且内容合法），返回该路径（不重抽）。
pub fn cached_png(dir: &Path, prefix: &str, key: &str, size: u32) -> Option<PathBuf> {
    let p = dir.join(cache_file_name(prefix, key, size));
    if !p.is_file() {
        return None;
    }
    match std::fs::read(&p) {
        Ok(head) if is_png(&head) => Some(p),
        _ => None,
    }
}

/// 把 PNG 字节写入 cache 目录并返回路径；已存在则不重写（幂等）。
///
/// 目录不存在时创建；任何 IO 失败 → `None`（调用方自行回落，不 panic）。
pub fn store_png(dir: &Path, prefix: &str, key: &str, size: u32, png: &[u8]) -> Option<PathBuf> {
    if !is_png(png) {
        return None;
    }
    std::fs::create_dir_all(dir).ok()?;
    let out = dir.join(cache_file_name(prefix, key, size));
    if !out.exists() {
        std::fs::write(&out, png).ok()?;
    }
    Some(out)
}

/// 文件/目录类型图标入口（文件搜索用）：按缓存键取 32×32 Shell 图标 PNG 路径。
///
/// `key` = 缓存键（`dir` / 扩展名 / 真实路径，见 `dd-ext-search` 的
/// `icon_cache_key_for`）；`sample` = 用于取图的实际路径（同键的任一真实文件即可）。
///
/// 取图模式见 [`icon_lookup`]：`dir` 走属性口径的通用文件夹图标，其余走真实路径。
/// 失败（无 `APPDATA`、`SHGetFileInfoW` 失败、编码失败、写盘失败）→ `None`，
/// 调用方回落既有类别 glyph（零退化）。
pub fn file_type_icon_png(key: &str, sample: &Path, size: u32) -> Option<PathBuf> {
    let dir = cache_dir(FILE_ICON_CACHE_SUB)?;
    if let Some(p) = cached_png(&dir, FILE_ICON_CACHE_PREFIX, key, size) {
        return Some(p);
    }
    let png = extract_png_for(key, sample)?;
    store_png(&dir, FILE_ICON_CACHE_PREFIX, key, size, &png)
}

/// 平台抽取入口（非 Windows 恒 `None`——文件搜索的传输通道本身也仅 Windows 可用）。
#[cfg(windows)]
fn extract_png_for(key: &str, sample: &Path) -> Option<Vec<u8>> {
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

    // SAFETY：两个 `shfileinfo_*` 自带安全契约（不接收裸句柄；HICON 在函数内释放）。
    unsafe {
        match icon_lookup(key) {
            IconLookup::RealPath => shfileinfo_png(sample),
            IconLookup::GenericFolder => shfileinfo_generic_png(FILE_ATTRIBUTE_DIRECTORY),
        }
    }
}

/// 非 Windows 桩：无 Shell 图标概念，恒 `None`（调用方回落类别 glyph）。
#[cfg(not(windows))]
fn extract_png_for(_key: &str, _sample: &Path) -> Option<Vec<u8>> {
    None
}

/// 文件图标缓存子目录名（与 apps 图标缓存并列）。
///
/// **版本位**：`-v2` = 2026-12-07 的 COM 修复。旧目录 `file-icons/` 里的 PNG 含
/// 「通用空白页」坏图（抽图线程未做 COM 初始化时的产物），而缓存键空间未变——不换
/// 目录就会永久命中坏图。换**目录**而不是改 key：`path:` 前缀是
/// `dd-ext-search::key_needs_background` 的判据，改 key 会让 `.exe`/`.lnk` 从
/// 后台抽取退化为同步抽取（实测 30 新键 191–704 ms，首屏直接卡）。
pub const FILE_ICON_CACHE_SUB: &str = "file-icons-v2";
/// 文件图标缓存文件名前缀。
pub const FILE_ICON_CACHE_PREFIX: &str = "file";
/// 「目录」缓存键（`dd-ext-search::icon_cache_key_for` 产出；与 search 侧共用，
/// 防字面量漂移——它同时是 [`icon_lookup`] 选择取图模式的判据）。
pub const FILE_ICON_KEY_DIR: &str = "dir";
/// 文件搜索图标边长（px）：`SHGFI_LARGEICON` 档 = 32×32；宿主图标格 24 逻辑点，
/// 32px 源在 100%–150% 缩放下可接受（更大档位见 `shell_icon` 文档「后续可升级」）。
pub const FILE_ICON_SIZE: u32 = 32;

/// `SHGetFileInfoW` 取图模式（纯函数判据，单测锚点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IconLookup {
    /// 真实路径：该文件（或 `.exe`/`.lnk` 指向的程序）自身的图标。
    RealPath,
    /// 按文件属性取**通用目录图标**：`dir` 键是「全目录共用一张图」，而 COM 初始化后
    /// `SHGetFileInfoW` 对真实路径会给出专用图标（Downloads / Pictures / 驱动器，
    /// 2026-12-07 实测三者哈希互不相同）——首个命中项会污染所有目录行。
    GenericFolder,
}

#[cfg_attr(not(windows), allow(dead_code))] // 非 Windows 恒 glyph，判据无人调用
fn icon_lookup(key: &str) -> IconLookup {
    if key == FILE_ICON_KEY_DIR {
        IconLookup::GenericFolder
    } else {
        IconLookup::RealPath
    }
}

// ────────────────────────────────────────────────────────────────
// Windows Shell / GDI 抽取（原 `builtins::apps` 实现；2026-12-07 补 COM 初始化
// 与 `dir` 键的属性口径，见 `ensure_com` / `shfileinfo_generic_png`）
// ────────────────────────────────────────────────────────────────

// 每线程一次 COM 初始化：`SHGetFileInfoW` 传**真实路径**时依赖 COM，未初始化会
// **静默**退回「通用空白页」图标（2026-12-07 真机定位：补上这一行后，同一函数
// 立刻抽出带文字行的 `.txt` 图标；目录与走注册表默认图标的类型本就正确，掩盖了问题）。
//
// 套间选 **MTA** 而非 `builtins::apps` 的 STA：抽图发生在 `dd-ext-search` 的
// 4 个 `icon_worker_loop` 线程，它们没有消息泵——STA 无泵时跨套间调用可能永久挂起，
// 一旦挂住该键会留在 `ICON_INFLIGHT` 里不再重试；MTA 无此约束（实测取图一致）。
// 不配对 `CoUninitialize`：线程与进程同寿；`search_index::known_folder` 的
// init/uninit 自成对，不受本函数影响。
#[cfg(windows)]
thread_local! {
    static COM_READY: () = unsafe {
        // SAFETY：无入参指针要求；S_OK / S_FALSE / RPC_E_CHANGED_MODE 都无害
        //（已初始化或已是别的套间 → 继续用当前套间即可，不重试、不回退）。
        CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32);
    };
}

/// 确保当前线程已初始化 COM（幂等；每线程只在首次调用时真正 `CoInitializeEx`）。
///
/// 见上方 `COM_READY` 的注释：真实路径口径的 `SHGetFileInfoW` 缺 COM 会静默降级。
#[cfg(windows)]
fn ensure_com() {
    COM_READY.with(|_| ());
}

/// 回退链路：`SHGetFileInfoW` 取 32×32 HICON → PNG bytes（不落盘，调用方负责）。
///
/// 传**真实路径**（调用方保证）：`SHGFI_LARGEICON` 档对 `.exe`/`.lnk` 会给出该程序
/// 自身的图标（与资源管理器一致），对普通文件给出该类型的关联图标。
///
/// 调用前先 [`ensure_com`]：真实路径口径要过 Shell 项解析，缺 COM 会静默降级。
///
/// # Safety
///
/// 仅调用 Shell / GDI 的 Win32 API，**不接收裸句柄**、不做指针解引用；返回的
/// `HICON` 在本函数内 `DestroyIcon` 释放，不泄漏给调用方。故调用方无需额外不变量，
/// 只需注意它是一个会做磁盘/注册表查询的**阻塞**调用（勿在持有锁时调用）。
#[cfg(windows)]
pub unsafe fn shfileinfo_png(path: &Path) -> Option<Vec<u8>> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    ensure_com();
    let path_wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut fi: SHFILEINFOW = std::mem::zeroed();
    let hr = {
        let _shell = shell_icon_guard();
        SHGetFileInfoW(
            path_wide.as_ptr(),
            0,
            &mut fi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if hr == 0 || fi.hIcon.is_null() {
        return None;
    }
    let png = hicon_to_png(fi.hIcon);
    DestroyIcon(fi.hIcon);
    png
}

/// 按**文件属性**取 32×32 通用图标（`SHGFI_USEFILEATTRIBUTES`：不解析真实路径、
/// 不碰磁盘；PNG bytes 不落盘，调用方负责）。
///
/// 只服务 `dir` 键：属性口径对任何目录都返回同一张普通文件夹图标（2026-12-07 实测
/// 与普通目录逐字节一致），避免「全目录共用一张图」被 Downloads / Pictures /
/// 驱动器等专用图标污染。属性口径不走 Shell 项解析，故**不需要** COM。
///
/// # Safety
///
/// 同 [`shfileinfo_png`]：仅调 Shell / GDI，`HICON` 在本函数内 `DestroyIcon` 释放。
#[cfg(windows)]
unsafe fn shfileinfo_generic_png(attributes: u32) -> Option<Vec<u8>> {
    use windows_sys::Win32::UI::Shell::{
        SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    // 属性口径下路径不落地：占位名即可（无扩展名 + 调用方给的 DIRECTORY 属性）。
    let name: Vec<u16> = "folder".encode_utf16().chain(std::iter::once(0)).collect();
    let mut fi: SHFILEINFOW = std::mem::zeroed();
    let hr = {
        let _shell = shell_icon_guard();
        SHGetFileInfoW(
            name.as_ptr(),
            attributes,
            &mut fi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
        )
    };
    if hr == 0 || fi.hIcon.is_null() {
        return None;
    }
    let png = hicon_to_png(fi.hIcon);
    DestroyIcon(fi.hIcon);
    png
}

/// HICON / HBITMAP → PNG bytes。实际尺寸由位图决定（GetImage BIGGERSIZEOK 可能给出
/// 大于请求的图）。失败 None（**不** DestroyIcon：调用方负责）。
///
/// 入参句柄类型实测不统一：`IShellItemImageFactory::GetImage` 在部分系统/项返回
/// HICON、另一部分返回 32bpp HBITMAP——两者都可交给本函数（`GetIconInfo` 成功走
/// HICON 链路含 AND 掩码；失败则由调用方改用 [`bitmap_to_png`]）。
///
/// alpha 生成策略（修复旧实现"强制 alpha=255"导致的黑角/锯齿）：
/// - 色位图含真实 per-pixel alpha → 原样保留；
/// - alpha 全 0（掩码型图标）→ 读 `hbmMask` 上半部 AND 掩码生成 alpha
///   （掩码位 1 = 透明）；掩码读取失败 → 整图 alpha=255 兜底。
///
/// # Safety
///
/// `hicon` 必须是调用方持有的**有效且未释放**的图标/位图句柄（`HICON` 或
/// `IShellItemImageFactory::GetImage` 返回的 32bpp `HBITMAP`——实测两种都可能出现，
/// 两者均可被 `GetIconInfo` 解析，解析失败由调用方改走 [`bitmap_to_png`]）。
/// 本函数**不**释放该句柄，所有权仍归调用方（勿重复释放、勿与本函数并发使用同句柄）。
#[cfg(windows)]
pub unsafe fn hicon_to_png(hicon: *mut core::ffi::c_void) -> Option<Vec<u8>> {
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAPINFO, BITMAPINFOHEADER,
        DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    let mut ii: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut ii) == 0 {
        return None;
    }
    let hbm_color = ii.hbmColor;
    let hbm_mask = ii.hbmMask;
    if hbm_color.is_null() {
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        return None;
    }

    let hdc = CreateCompatibleDC(std::ptr::null_mut());
    if hdc.is_null() {
        DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        return None;
    }

    // ① 查询色位图实际尺寸（lpvBits=NULL 的 GetDIBits 会回填 bmiHeader）
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    let ok = GetDIBits(
        hdc,
        hbm_color,
        0,
        0,
        std::ptr::null_mut(),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let w = bmi.bmiHeader.biWidth;
    let h = bmi.bmiHeader.biHeight.unsigned_abs() as i32;
    if ok == 0 || w <= 0 || h <= 0 || w > 512 || h > 512 {
        DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DeleteDC(hdc);
        return None;
    }

    // ② 32bpp top-down 读色位图
    let stride = w as usize * 4;
    let mut buf: Vec<u8> = vec![0; stride * h as usize];
    bmi.bmiHeader.biHeight = -h; // 负高 = top-down
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = 0; // BI_RGB
    let n = GetDIBits(
        hdc,
        hbm_color,
        0,
        h as u32,
        buf.as_mut_ptr() as *mut _,
        &mut bmi,
        DIB_RGB_COLORS,
    );

    // ③ 掩码型图标：读 AND 掩码上半部（1bpp，行 DWORD 对齐；位 1 = 透明）。
    //    必须在 DeleteObject(hbm_mask) 之前读。
    let mask = if !hbm_mask.is_null() {
        read_mask_bits(hdc, hbm_mask, w as usize, h as usize)
    } else {
        None
    };

    DeleteObject(hbm_color);
    if !hbm_mask.is_null() {
        DeleteObject(hbm_mask);
    }
    DeleteDC(hdc);
    if n == 0 {
        return None;
    }

    // BGRA → RGBA
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2); // B↔R
    }
    // alpha：有真实 per-pixel alpha 就保留；全 0 → 掩码生成 / 兜底不透明
    let has_alpha = buf.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    if !has_alpha {
        match mask {
            Some((mask_bits, mask_stride)) => {
                for (y, row) in buf.chunks_exact_mut(stride).enumerate() {
                    for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let byte = mask_bits[y * mask_stride + x / 8];
                        // AND 掩码位 0 = 不透明
                        let opaque = (byte >> (7 - (x % 8))) & 1 == 0;
                        px[3] = if opaque { 0xff } else { 0 };
                    }
                }
            }
            None => {
                for px in buf.as_chunks_mut::<4>().0 {
                    px[3] = 0xff;
                }
            }
        }
    }

    // E2：编码由 crate 内零依赖实现（原 `image::PngEncoder` 会把整条 PNG 编码链
    // 链入 sidecar，实测 +139.5 KB）。
    crate::png::encode_rgba(w as u32, h as u32, &buf)
}

/// 32bpp GDI HBITMAP → PNG bytes（直接 GetDIBits；alpha 保留，全零回退不透明）。
///
/// # Safety
///
/// `hbm` 必须是调用方持有的**有效未释放** GDI 位图句柄；本函数只读取其像素，
/// **不**释放句柄（所有权归调用方），亦不得与同句柄的其他 GDI 操作并发。
#[cfg(windows)]
pub unsafe fn bitmap_to_png(hbm: windows_sys::Win32::Graphics::Gdi::HBITMAP) -> Option<Vec<u8>> {
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, GetDIBits, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    };

    let hdc = CreateCompatibleDC(std::ptr::null_mut());
    if hdc.is_null() {
        return None;
    }
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    let ok = GetDIBits(
        hdc,
        hbm,
        0,
        0,
        std::ptr::null_mut(),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let w = bmi.bmiHeader.biWidth;
    let h = bmi.bmiHeader.biHeight.unsigned_abs() as i32;
    if ok == 0 || w <= 0 || h <= 0 || w > 512 || h > 512 {
        DeleteDC(hdc);
        return None;
    }
    let stride = w as usize * 4;
    let mut buf: Vec<u8> = vec![0; stride * h as usize];
    bmi.bmiHeader.biHeight = -h; // top-down
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = 0; // BI_RGB
    let n = GetDIBits(
        hdc,
        hbm,
        0,
        h as u32,
        buf.as_mut_ptr() as *mut _,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    DeleteDC(hdc);
    if n == 0 {
        return None;
    }
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2); // B↔R
    }
    let has_alpha = buf.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    if !has_alpha {
        for px in buf.as_chunks_mut::<4>().0 {
            px[3] = 0xff;
        }
    }
    // E2：编码由 crate 内零依赖实现（原 `image::PngEncoder` 会把整条 PNG 编码链
    // 链入 sidecar，实测 +139.5 KB）。
    crate::png::encode_rgba(w as u32, h as u32, &buf)
}

/// 读 AND 掩码（1bpp）上半部 `h` 行，返回 (bits, stride)。失败 None。
///
/// ICONINFO 的 hbmMask 高度为色位图高度 ×2（上 AND 下 XOR）；图标 alpha 全 0
/// 时只需 AND 掩码。行按 DWORD 对齐（GetDIBits 规则）。
#[cfg(windows)]
unsafe fn read_mask_bits(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    hbm_mask: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    w: usize,
    h: usize,
) -> Option<(Vec<u8>, usize)> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetDIBits, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    };

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    let ok = GetDIBits(
        hdc,
        hbm_mask,
        0,
        0,
        std::ptr::null_mut(),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let mw = bmi.bmiHeader.biWidth as usize;
    let mh = bmi.bmiHeader.biHeight.unsigned_abs() as usize;
    if ok == 0 || mw < w || mh < h || mw > 512 {
        return None;
    }
    let stride = mw.div_ceil(32) * 4; // 掩码行宽：每 32 像素一 DWORD
    let mut buf: Vec<u8> = vec![0; stride * h]; // 只取上半部（AND 掩码）
    bmi.bmiHeader.biBitCount = 1;
    bmi.bmiHeader.biCompression = 0;
    let n = GetDIBits(
        hdc,
        hbm_mask,
        0,
        h as u32,
        buf.as_mut_ptr() as *mut _,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    if n == 0 {
        None
    } else {
        Some((buf, stride))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1×1 最小合法 PNG（RGBA 黑色不透明），python zlib/struct 生成。
    /// 注意：IDAT 解压后必须含完整扫描线（1 filter 字节 + 4 RGBA 字节 = 5 字节）。
    const PNG_1PX: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60,
        0x60, 0x60, 0xf8, 0x0f, 0x00, 0x01, 0x04, 0x01, 0x00, 0x5f, 0xe5, 0xc3, 0x4b, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn png_magic_check() {
        assert!(is_png(PNG_1PX));
        assert!(!is_png(b"not a png"), "非 PNG 内容 → 视为未命中（自愈）");
        assert!(!is_png(&[]), "空文件 → 未命中");
        assert!(!is_png(&PNG_1PX[..7]), "不足 8 字节 → 未命中");
    }

    #[test]
    fn cache_key_is_stable_and_filename_safe() {
        let a = cache_key("ext:rs");
        assert_eq!(a, cache_key("ext:rs"), "同键同值（跨运行稳定）");
        assert_ne!(a, cache_key("ext:ts"), "不同键不同值");
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn cache_file_name_layout() {
        let n = cache_file_name("file", "ext:rs", 32);
        assert!(n.starts_with("file-"), "{n}");
        assert!(n.ends_with("-32.png"), "{n}");
        assert_eq!(
            n,
            format!("file-{}-32.png", cache_key("ext:rs")),
            "命名 = prefix-hash-size.png"
        );
    }

    #[test]
    fn store_png_rejects_non_png_and_is_idempotent() {
        let dir = std::env::temp_dir().join("dd-run-shellicon-test");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            store_png(&dir, "file", "k", 32, b"garbage").is_none(),
            "非 PNG 不落盘"
        );
        let p = store_png(&dir, "file", "k", 32, PNG_1PX).expect("合法 PNG 落盘");
        assert!(p.is_file());
        assert_eq!(
            cached_png(&dir, "file", "k", 32).as_deref(),
            Some(p.as_path()),
            "命中缓存返回同一路径"
        );
        // 自愈：内容被破坏后视为未命中
        std::fs::write(&p, b"broken").expect("写坏缓存");
        assert!(
            cached_png(&dir, "file", "k", 32).is_none(),
            "非法内容 → 未命中"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn icon_lookup_uses_generic_folder_only_for_dir_key() {
        assert_eq!(
            icon_lookup(FILE_ICON_KEY_DIR),
            IconLookup::GenericFolder,
            "dir 键全目录共用一张图 → 必须走属性口径，否则专用图标串位"
        );
        for key in ["ext:txt", "noext", "path:c:\\a\\b.exe"] {
            assert_eq!(
                icon_lookup(key),
                IconLookup::RealPath,
                "{key} 要按真实路径取自身图标"
            );
        }
    }

    #[test]
    fn cache_sub_carries_format_version() {
        // 口径一变（本次：补 COM 初始化）就必须升版本位——旧目录里的坏图键空间不变，
        // 不换目录会永久命中。改这个常量时请同步 docs/search-file.md §10。
        assert_eq!(FILE_ICON_CACHE_SUB, "file-icons-v2");
        assert!(
            !FILE_ICON_CACHE_SUB.starts_with("apps"),
            "不得与 apps 图标缓存目录混用"
        );
    }

    #[cfg(windows)]
    #[test]
    fn ensure_com_is_idempotent_on_a_thread() {
        // 第二次 CoInitializeEx 返回 S_FALSE，不 panic、不改套间。
        ensure_com();
        ensure_com();
        assert_eq!(icon_lookup(FILE_ICON_KEY_DIR), IconLookup::GenericFolder);
    }
}
