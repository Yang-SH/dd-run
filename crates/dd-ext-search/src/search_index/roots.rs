use super::*;

/// `AllFixed` 的系统目录默认排除（按**目录名**大小写不敏感匹配）。
///
/// 这些目录不是隐藏项，会先吃掉全局 3 万条预算，使其它固定盘 / 用户目录
/// 轮不到。`DDRUN_INDEX_EXCLUDE=none` 显式关闭排除时不再追加。
pub(crate) const ALL_FIXED_SYSTEM_EXCLUDES: [&str; 5] = [
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "programdata",
];

/// 系统目录是 `AllFixed` 语义的一部分，不能被「用户已填满 32 项」悄悄跳过：
/// 用户项仍受 [`MAX_EXCLUDE_ITEMS`] 限制，系统目录必然追加（最终最多 37 项）。
pub(crate) fn append_all_fixed_system_excludes(excludes: &mut Vec<String>) {
    for name in ALL_FIXED_SYSTEM_EXCLUDES {
        if !excludes.iter().any(|e| e.as_str() == name) {
            excludes.push(name.to_string());
        }
    }
}

pub(crate) fn resolve_scope_roots(
    scope: Option<IndexScope>,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    let fixed = if scope == Some(IndexScope::AllFixed) {
        fixed_drive_roots()
    } else {
        Vec::new()
    };
    resolve_scope_roots_with(scope, raw_roots, home, known, &fixed, drive_type)
}

/// 按范围解析实际根集合（`fixed` 由调用方注入，便于单测不依赖真机盘符）。
///
/// `Home` / `AllFixed` / `Custom` 都做 `read_dir` 过滤与「全空回落默认」：
/// 范围只是**意图**，不可用时必须仍有可用索引，不能静默变成空索引。
pub(crate) fn resolve_scope_roots_with(
    scope: Option<IndexScope>,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    fixed: &[PathBuf],
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    match scope {
        Some(IndexScope::Default) => default_roots(known, drive_type),
        Some(IndexScope::Home) => {
            let root = home.to_path_buf();
            let mut roots = if root.as_os_str().is_empty() {
                Vec::new()
            } else {
                normalize_roots(&[root], drive_type)
            };
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots
            }
        }
        Some(IndexScope::AllFixed) => {
            let mut roots = normalize_roots(fixed, drive_type);
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots
            }
        }
        Some(IndexScope::Custom) => {
            let mut roots = parse_roots(raw_roots, home, known, drive_type);
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                // 与 `scope_sig` 的根排序口径一致：扫描顺序不随输入顺序漂移，
                // 避免「重排后签名相同但截断结果不同」。
                roots.sort_by_key(|p| root_key(p));
                roots
            }
        }
        // 旧行为：无 `INDEX_SCOPE` 时完全沿用既有 `DDRUN_INDEX_ROOTS` 解析。
        None => parse_roots(raw_roots, home, known, drive_type),
    }
}

/// 只保留能 `read_dir` 的根；失败只记数量，不记路径（隐私口径：方案 §5.9）。
pub(crate) fn retain_readable_roots(roots: &mut Vec<PathBuf>) {
    let before = roots.len();
    roots.retain(|p| fs::read_dir(p).is_ok());
    if roots.len() != before {
        log::warn!(
            "[dd-ext-filesearch] 忽略 {} 个不可用索引根（隐私：不记路径）",
            before - roots.len()
        );
    }
}

pub(crate) fn default_roots(
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    normalize_roots(
        &[
            known.desktop.clone(),
            known.documents.clone(),
            known.downloads.clone(),
        ],
        drive_type,
    )
}

/// 枚举有盘符的本地固定盘（`GetLogicalDrives` + `DRIVE_FIXED`）。
///
/// 不含网络盘、可移动盘、光驱，也不覆盖无盘符挂载卷 / 存储池。
#[cfg(windows)]
pub(crate) fn fixed_drive_roots() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

    // SAFETY: 无参数、无副作用，仅返回当前逻辑驱动器位掩码。
    let mask = unsafe { GetLogicalDrives() };
    let mut roots = Vec::new();
    for i in 0..26u32 {
        if mask & (1u32 << i) == 0 {
            continue;
        }
        let letter = char::from(b'A' + i as u8);
        let root = PathBuf::from(format!("{letter}:\\"));
        if real_drive_type(&root) == Some(DRIVE_FIXED) {
            roots.push(root);
        }
    }
    // 诊断用：只记掩码与命中数，不记盘符以外的任何路径（方案 §5.9 隐私口径）。
    log::debug!(
        "[dd-ext-filesearch] 固定盘枚举 mask=0x{mask:x} 命中={} 个",
        roots.len()
    );
    roots
}

#[cfg(not(windows))]
pub(crate) fn fixed_drive_roots() -> Vec<PathBuf> {
    Vec::new()
}

/// 只接受本地绝对路径：拒绝相对路径、UNC、`\\?\UNC\` 与 `DRIVE_REMOTE` 盘根。
pub(crate) fn normalize_roots(
    raw: &[PathBuf],
    drive_type: impl Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    let mut unique: Vec<(PathBuf, String)> = Vec::new();
    for path in raw {
        if !is_local_root(path, drive_type(path)) {
            // 隐私：只记事件，不记路径/文件名（方案 §5.9）。
            log::warn!("[dd-ext-filesearch] 跳过非本地索引根（非本地绝对路径、UNC 或远程驱动器）");
            continue;
        }
        let key = root_key(path);
        if unique.iter().any(|(_, existing)| *existing == key) {
            continue;
        }
        unique.push((path.clone(), key));
    }

    let mut keep = Vec::new();
    for (i, (path, key)) in unique.iter().enumerate() {
        let nested = unique
            .iter()
            .enumerate()
            .any(|(j, (_, other))| i != j && is_under(key, other));
        if !nested {
            keep.push(path.clone());
        }
    }
    keep
}

pub(crate) fn is_local_root(path: &Path, drive_type: Option<u32>) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let raw = path.to_string_lossy();
    if raw
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(r"\\?\UNC\"))
    {
        return false;
    }
    let text = strip_nt_prefix(&raw);
    if text.starts_with(UNC_PREFIX) || text.starts_with("//") {
        return false;
    }
    drive_type != Some(DRIVE_REMOTE)
}

pub(crate) fn strip_nt_prefix(path: &str) -> &str {
    if path
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(NT_PREFIX))
    {
        &path[4..]
    } else {
        path
    }
}

/// 路径规范化键：Windows 小写 + `\` 分隔 + 去尾分隔符；非 Windows 去尾 `/`。
pub(crate) fn root_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let text = strip_nt_prefix(&raw);
    #[cfg(windows)]
    {
        let mut s = text.replace('/', "\\").to_ascii_lowercase();
        while s.len() > 1 && s.ends_with('\\') {
            s.pop();
        }
        s
    }
    #[cfg(not(windows))]
    {
        let mut s = text.to_string();
        while s.len() > 1 && s.ends_with('/') {
            s.pop();
        }
        s
    }
}

/// `child` 是否位于 `parent` 之下（按规范化键比较）。
pub(crate) fn is_under(child: &str, parent: &str) -> bool {
    if child == parent || !child.starts_with(parent) {
        return false;
    }
    let rest = &child[parent.len()..];
    // 父根自身已带尾分隔符（如 Unix `/`）时，剩余部分非空即为后代。
    if parent.ends_with(['\\', '/']) {
        return !rest.is_empty();
    }
    rest.starts_with('\\') || rest.starts_with('/')
}

/// 范围签名：实际存在且被接受的根（排序）+ 深度 + 上限 + 排除项（排序）。
///
/// 根集合由 `INDEX_SCOPE` 解析后得到（默认 / 用户目录 / 固定盘 / 自定义），
/// 因此范围变化自然改变签名 → 缓存未命中并重建。
pub(crate) fn scope_sig(cfg: &Config) -> u64 {
    let mut buf = Vec::new();
    let mut roots: Vec<String> = cfg
        .roots
        .iter()
        .filter(|path| path.exists())
        .map(|path| root_key(path))
        .collect();
    roots.sort();
    for root in roots {
        buf.extend_from_slice(root.as_bytes());
        buf.push(b'\n');
    }
    buf.extend_from_slice(format!("depth={};max={};\n", cfg.max_depth, cfg.max_entries).as_bytes());
    let mut excludes = cfg.excludes.clone();
    excludes.sort();
    for exclude in excludes {
        buf.extend_from_slice(exclude.as_bytes());
        buf.push(b'\n');
    }
    fnv1a64(&buf)
}

pub(crate) fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// ─── 已知文件夹 / 盘类型 ────────────────────────────────────────────

pub(crate) fn resolve_known_folders(home: &Path) -> KnownFolders {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
        };
        KnownFolders {
            desktop: known_folder(&FOLDERID_Desktop).unwrap_or_else(|| home.join("Desktop")),
            documents: known_folder(&FOLDERID_Documents).unwrap_or_else(|| home.join("Documents")),
            downloads: known_folder(&FOLDERID_Downloads).unwrap_or_else(|| home.join("Downloads")),
        }
    }
    #[cfg(not(windows))]
    {
        KnownFolders {
            desktop: home.join("Desktop"),
            documents: home.join("Documents"),
            downloads: home.join("Downloads"),
        }
    }
}

/// `SHGetKnownFolderPath` 的 COM 前置：`CoInitializeEx` → 读取 → `CoTaskMemFree` → `CoUninitialize`。
/// `RPC_E_CHANGED_MODE` 视为线程已初始化（不重复 `CoUninitialize`）。
///
/// 2026-12-09：整个 CP 放进 `shell_icon` 的进程级串行锁。`CoUninitialize`（以及线程
/// 退出时运行时对套间的隐式清理）会释放 in-proc COM 服务模块、触发 `FreeLibrary`；
/// 若此时另一个线程正在 shell32 里跑 `SHGetFileInfoW`，就会跳进已解映射的页面
/// （CI 上稳定复现的 `state=MEM_FREE` 0xc0000005）。
/// 显式 `CoUninitialize` **在锁内**做完，线程退出时就没有待清理的套间，
/// 也就不会在锁外再来一次卸载。
#[cfg(windows)]
pub(crate) fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;

    // SAFETY: 所有指针由本函数拥有；`p` 仅在 API 成功后非空，并在返回前成对释放。
    unsafe {
        let _shell = dd_ext::shell_icon::shell_icon_guard();
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        if hr < 0 && hr != RPC_E_CHANGED_MODE {
            return None;
        }
        let initialized = hr >= 0;

        let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p);
        let out = if hr >= 0 && !p.is_null() {
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            Some(PathBuf::from(String::from_utf16_lossy(
                std::slice::from_raw_parts(p, len),
            )))
        } else {
            None
        };

        if !p.is_null() {
            CoTaskMemFree(p as *const core::ffi::c_void);
        }
        if initialized {
            CoUninitialize();
        }
        out
    }
}

/// 盘符根参数：从任意本地/`\\?\` 路径取出 `X:\` 形式（供 `GetDriveTypeW` 使用）。
///
/// 只接受「单个 ASCII 字母 + `:`」开头；其余一律 `None`（UNC、相对路径、畸形串）。
/// 注意返回的是 `X:\`，不是 `X::\`——历史实现在这里重复拼过一次冒号，导致
/// `GetDriveTypeW` 恒返回 `DRIVE_NO_ROOT_DIR`（1），`AllFixed` 因此永远枚举为空。
///
/// 非 Windows 侧 [`real_drive_type`] 是恒 `None` 的桩，本函数随之没有调用点；
/// 但它是纯字符串逻辑、单测跨平台跑，故只压掉 `dead_code` 而不是整段 `cfg` 掉
/// （整段 cfg 会让 Linux/macOS 的 clippy `-D warnings` 与单测都失去这段覆盖）。
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn drive_root_arg(path: &Path) -> Option<String> {
    let raw = path.to_string_lossy();
    let text = strip_nt_prefix(&raw);
    let bytes = text.as_bytes();
    if bytes.len() < 2 || bytes[1] != b':' || !bytes[0].is_ascii_alphabetic() {
        return None;
    }
    Some(format!("{}:\\", (bytes[0] as char).to_ascii_uppercase()))
}

/// 生产路径的盘类型判定：只对盘符根调用 `GetDriveTypeW`。
#[cfg(windows)]
pub(crate) fn real_drive_type(path: &Path) -> Option<u32> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;

    let root = drive_root_arg(path)?;
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` 以 NUL 结尾且在本调用期间有效。
    Some(unsafe { GetDriveTypeW(wide.as_ptr()) })
}

#[cfg(not(windows))]
pub(crate) fn real_drive_type(_path: &Path) -> Option<u32> {
    None
}
