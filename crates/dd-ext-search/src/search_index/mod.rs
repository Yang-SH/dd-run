//! 文件搜索本地索引回落（sidecar 私有模块）。
//!
//! **定位**：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），或其 IPC 与
//! `es.exe` 都不可用时接管文件搜索；Everything 可用时不读索引、不扫描、不改变
//! 现有排序（方案 v0.4 §1.1）。
//!
//! **落点**：本文件位于 `crates/dd-ext/src/search_index.rs`，由 `src/bin/search.rs`
//! 以 `#[path = "../search_index.rs"] mod search_index;` 纳入 `dd-ext-search` bin，
//! 不进入 `dd-ext` lib、不增大宿主 exe。
//!
//! **阶段**：配置/根目录解析、索引内核、缓存、搜索与状态机均已就绪，并由
//! `search.rs` 的 `available=false` 分支接入。

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// 默认扫描深度（根的直接子项为深度 0；默认根下最多 4 级名称）。
const DEFAULT_DEPTH: usize = 4;
const DEPTH_MIN: usize = 1;
const DEPTH_MAX: usize = 16;

/// 默认条目上限（方案 §5.3 / 附录 E #2）。
const DEFAULT_MAX_ENTRIES: usize = 30_000;
const MAX_ENTRIES_MIN: usize = 1_000;
const MAX_ENTRIES_MAX: usize = 200_000;

/// 默认缓存刷新周期（分钟）。
const DEFAULT_REFRESH_MINUTES: u64 = 60;
const REFRESH_MIN: u64 = 5;
const REFRESH_MAX: u64 = 10_080;

const MAX_EXCLUDE_ITEMS: usize = 32;
const MAX_EXCLUDE_CHARS: usize = 64;

/// 默认排除目录名（大小写不敏感；方案 §5.3）。
const DEFAULT_EXCLUDES: &[&str] = &[
    "node_modules",
    ".git",
    ".svn",
    ".hg",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".cache",
    ".idea",
    ".vs",
    "$RECYCLE.BIN",
];

/// Windows `GetDriveTypeW` 的 `DRIVE_REMOTE`。
///
/// `windows-sys` 把它放在未启用的 `Win32_System_WindowsProgramming` feature 下；
/// 本方案坚持零 Cargo 变更，故本地声明这个稳定值（4）。
const DRIVE_REMOTE: u32 = 4;

/// Windows `GetDriveTypeW` 的 `DRIVE_FIXED`（`AllFixed` 只枚举这一类盘）。
#[cfg(windows)]
const DRIVE_FIXED: u32 = 3;

const NT_PREFIX: &str = r"\\?\";
const UNC_PREFIX: &str = r"\\";

// ─── 配置 ───────────────────────────────────────────────────────────

/// 本地索引配置。字段均为解析/钳制后的最终值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Config {
    pub roots: Vec<PathBuf>,
    pub max_depth: usize,
    pub max_entries: usize,
    pub refresh_minutes: u64,
    pub excludes: Vec<String>,
    pub disabled: bool,
}

/// Windows 已知文件夹（桌面 / 文档 / 下载）；测试可注入任意路径。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct KnownFolders {
    pub desktop: PathBuf,
    pub documents: PathBuf,
    pub downloads: PathBuf,
}

/// 本地索引扫描范围（2026-12-08，宿主设置页「索引范围」）。
///
/// `Legacy` = 未提供 `INDEX_SCOPE`：完全沿用既有 `DDRUN_INDEX_ROOTS` 语义
/// （独立运行 / 旧宿主）。其余四档由宿主经 `DD_EXT_CFG_INDEX_SCOPE` 下发。
/// `Config` 不增加 scope 字段——根集合已经承载语义，`scope_sig` 继续按实际
/// 根集合 + 排除项计算，范围变化自然导致缓存未命中。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexScope {
    Legacy,
    Default,
    Home,
    AllFixed,
    Custom,
}

impl IndexScope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Default => "default",
            Self::Home => "home",
            Self::AllFixed => "all_fixed",
            Self::Custom => "custom",
        }
    }
}

fn parse_scope(raw: Option<&str>) -> IndexScope {
    match raw.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("default") => IndexScope::Default,
        Some("home") => IndexScope::Home,
        Some("all_fixed") => IndexScope::AllFixed,
        Some("custom") => IndexScope::Custom,
        _ => IndexScope::Legacy,
    }
}

/// 纯函数：从注入的键值对构造配置（测试不写进程环境）。
#[cfg(test)]
fn config_from_pairs<'a, I>(pairs: I, home: &Path, known: &KnownFolders) -> Config
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    config_from_pairs_impl(pairs, home, known, &|_| None)
}

/// 带盘类型判定的内部实现：生产路径用 `GetDriveTypeW` 拒绝映射网络驱动器。
fn config_from_pairs_impl<'a, I>(
    pairs: I,
    home: &Path,
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Config
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let map: HashMap<&'a str, &'a str> = pairs.into_iter().collect();

    let disabled = pick(
        &map,
        "DD_EXT_CFG_INDEX_DISABLE",
        "DDRUN_DISABLE_LOCAL_INDEX",
    )
    .is_some_and(|v| v.trim() == "1");

    let max_depth = parse_clamped_usize(
        pick(&map, "DD_EXT_CFG_INDEX_DEPTH", "DDRUN_INDEX_DEPTH"),
        DEFAULT_DEPTH,
        DEPTH_MIN,
        DEPTH_MAX,
        "DDRUN_INDEX_DEPTH",
    );
    let max_entries = parse_clamped_usize(
        pick(
            &map,
            "DD_EXT_CFG_INDEX_MAX_ENTRIES",
            "DDRUN_INDEX_MAX_ENTRIES",
        ),
        DEFAULT_MAX_ENTRIES,
        MAX_ENTRIES_MIN,
        MAX_ENTRIES_MAX,
        "DDRUN_INDEX_MAX_ENTRIES",
    );
    let refresh_minutes = parse_clamped_u64(
        pick(
            &map,
            "DD_EXT_CFG_INDEX_REFRESH_MINUTES",
            "DDRUN_INDEX_REFRESH_MINUTES",
        ),
        DEFAULT_REFRESH_MINUTES,
        REFRESH_MIN,
        REFRESH_MAX,
    );
    // 范围必须先于排除项解析：`AllFixed` 要给排除表追加系统目录（否则
    // `C:\Windows` / `Program Files` 会先吃掉 3 万条预算，其它盘轮不到）。
    let scope = parse_scope(pick(&map, "DD_EXT_CFG_INDEX_SCOPE", "DDRUN_INDEX_SCOPE"));
    let raw_excludes = pick(&map, "DD_EXT_CFG_INDEX_EXCLUDE", "DDRUN_INDEX_EXCLUDE");
    let mut excludes = parse_excludes(raw_excludes);
    if scope == IndexScope::AllFixed
        && !raw_excludes.is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
    {
        append_all_fixed_system_excludes(&mut excludes);
    }

    let roots = resolve_scope_roots(
        scope,
        pick(&map, "DD_EXT_CFG_INDEX_ROOTS", "DDRUN_INDEX_ROOTS"),
        home,
        known,
        drive_type,
    );
    log::info!(
        "[dd-ext-filesearch] 本地索引范围 scope={} roots={}",
        scope.as_str(),
        roots.len()
    );

    Config {
        roots,
        max_depth,
        max_entries,
        refresh_minutes,
        excludes,
        disabled,
    }
}

/// 生产入口：读取进程环境 + 系统已知文件夹。只允许在 loader/扫描线程调用。
fn config_from_env() -> Config {
    let home = home_dir();
    let known = resolve_known_folders(&home);
    let pairs: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    config_from_pairs_impl(refs, &home, &known, &real_drive_type)
}

/// 前缀优先级：`DD_EXT_CFG_INDEX_*`（宿主预留）> `DDRUN_INDEX_*` > 默认值。
fn pick<'a>(map: &HashMap<&'a str, &'a str>, ext: &str, plain: &str) -> Option<&'a str> {
    map.get(ext).copied().or_else(|| map.get(plain).copied())
}

fn parse_clamped_usize(
    raw: Option<&str>,
    default: usize,
    min: usize,
    max: usize,
    name: &str,
) -> usize {
    let Some(raw) = raw else { return default };
    match raw.trim().parse::<usize>() {
        Ok(v) => v.clamp(min, max),
        Err(_) => {
            log::warn!("[dd-ext-filesearch] 本地索引配置 {name} 非法，回落默认值 {default}");
            default
        }
    }
}

fn parse_clamped_u64(raw: Option<&str>, default: u64, min: u64, max: u64) -> u64 {
    let Some(raw) = raw else { return default };
    match raw.trim().parse::<u64>() {
        Ok(v) => v.clamp(min, max),
        Err(_) => {
            log::warn!("[dd-ext-filesearch] 本地索引刷新周期非法，回落默认值 {default} 分钟");
            default
        }
    }
}

fn default_excludes() -> Vec<String> {
    DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect()
}

fn parse_excludes(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return default_excludes();
    };
    if raw.eq_ignore_ascii_case("none") {
        return Vec::new();
    }

    let mut out = Vec::new();
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if out.len() >= MAX_EXCLUDE_ITEMS {
            log::warn!("[dd-ext-filesearch] 本地索引排除项超过 {MAX_EXCLUDE_ITEMS} 个，已截断");
            break;
        }
        let folded: String = part
            .chars()
            .take(MAX_EXCLUDE_CHARS)
            .collect::<String>()
            .to_lowercase();
        if !folded.is_empty() && !out.contains(&folded) {
            out.push(folded);
        }
    }

    if out.is_empty() {
        default_excludes()
    } else {
        out
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn parse_roots(
    raw: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return normalize_roots(
            &[
                known.desktop.clone(),
                known.documents.clone(),
                known.downloads.clone(),
            ],
            drive_type,
        );
    };

    let mut raw_roots = Vec::new();
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        raw_roots.push(expand_tilde(part, home));
    }
    normalize_roots(&raw_roots, drive_type)
}

fn expand_tilde(raw: &str, home: &Path) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        home.join(rest)
    } else {
        PathBuf::from(raw)
    }
}

/// `AllFixed` 的系统目录默认排除（按**目录名**大小写不敏感匹配）。
///
/// 这些目录不是隐藏项，会先吃掉全局 3 万条预算，使其它固定盘 / 用户目录
/// 轮不到。`DDRUN_INDEX_EXCLUDE=none` 显式关闭排除时不再追加。
const ALL_FIXED_SYSTEM_EXCLUDES: [&str; 5] = [
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "programdata",
];

/// 系统目录是 `AllFixed` 语义的一部分，不能被「用户已填满 32 项」悄悄跳过：
/// 用户项仍受 [`MAX_EXCLUDE_ITEMS`] 限制，系统目录必然追加（最终最多 37 项）。
fn append_all_fixed_system_excludes(excludes: &mut Vec<String>) {
    for name in ALL_FIXED_SYSTEM_EXCLUDES {
        if !excludes.iter().any(|e| e.as_str() == name) {
            excludes.push(name.to_string());
        }
    }
}

fn resolve_scope_roots(
    scope: IndexScope,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    let fixed = if scope == IndexScope::AllFixed {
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
fn resolve_scope_roots_with(
    scope: IndexScope,
    raw_roots: Option<&str>,
    home: &Path,
    known: &KnownFolders,
    fixed: &[PathBuf],
    drive_type: &dyn Fn(&Path) -> Option<u32>,
) -> Vec<PathBuf> {
    match scope {
        IndexScope::Default => default_roots(known, drive_type),
        IndexScope::Home => {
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
        IndexScope::AllFixed => {
            let mut roots = normalize_roots(fixed, drive_type);
            retain_readable_roots(&mut roots);
            if roots.is_empty() {
                default_roots(known, drive_type)
            } else {
                roots
            }
        }
        IndexScope::Custom => {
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
        IndexScope::Legacy => parse_roots(raw_roots, home, known, drive_type),
    }
}

/// 只保留能 `read_dir` 的根；失败只记数量，不记路径（隐私口径：方案 §5.9）。
fn retain_readable_roots(roots: &mut Vec<PathBuf>) {
    let before = roots.len();
    roots.retain(|p| fs::read_dir(p).is_ok());
    if roots.len() != before {
        log::warn!(
            "[dd-ext-filesearch] 忽略 {} 个不可用索引根（隐私：不记路径）",
            before - roots.len()
        );
    }
}

fn default_roots(known: &KnownFolders, drive_type: &dyn Fn(&Path) -> Option<u32>) -> Vec<PathBuf> {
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
fn fixed_drive_roots() -> Vec<PathBuf> {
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
fn fixed_drive_roots() -> Vec<PathBuf> {
    Vec::new()
}

/// 只接受本地绝对路径：拒绝相对路径、UNC、`\\?\UNC\` 与 `DRIVE_REMOTE` 盘根。
fn normalize_roots(raw: &[PathBuf], drive_type: impl Fn(&Path) -> Option<u32>) -> Vec<PathBuf> {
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

fn is_local_root(path: &Path, drive_type: Option<u32>) -> bool {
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

fn strip_nt_prefix(path: &str) -> &str {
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
fn root_key(path: &Path) -> String {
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
fn is_under(child: &str, parent: &str) -> bool {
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
fn scope_sig(cfg: &Config) -> u64 {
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

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// ─── 已知文件夹 / 盘类型 ────────────────────────────────────────────

fn resolve_known_folders(home: &Path) -> KnownFolders {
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
fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;

    // SAFETY: 所有指针由本函数拥有；`p` 仅在 API 成功后非空，并在返回前成对释放。
    unsafe {
        let _shell = crate::shell_icon::shell_icon_guard();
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
fn drive_root_arg(path: &Path) -> Option<String> {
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
fn real_drive_type(path: &Path) -> Option<u32> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;

    let root = drive_root_arg(path)?;
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` 以 NUL 结尾且在本调用期间有效。
    Some(unsafe { GetDriveTypeW(wide.as_ptr()) })
}

#[cfg(not(windows))]
fn real_drive_type(_path: &Path) -> Option<u32> {
    None
}

// ─── 索引数据模型与扫描 ────────────────────────────────────────────

/// Windows 文件属性位（`FILE_ATTRIBUTE_*`）。
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// 一条候选命中（区域受限索引的对外视图）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LocalHit {
    pub name: String,
    pub dir: String,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
}

/// 紧凑索引：名称长串 + 条目元数据 + 目录表。
#[derive(Debug)]
pub(super) struct Index {
    /// 所有名称小写后以 `\n` 分隔。
    lower_names: String,
    /// 所有显示名称以 `\n` 分隔（与 lower 独立偏移）。
    display_names: String,
    /// 与名称区段一一对应，按 `lower_start` 升序。
    info: Vec<EntryInfo>,
    /// 父目录完整路径，按 `dir_id` 共享。
    dirs: Vec<Box<str>>,
    built_at: u64,
    scope_sig: u64,
    truncated: bool,
    max_entries: usize,
    /// 任一根本身不可读（不写缓存）。
    incomplete: bool,
    /// 不可读目录数（仅日志）。
    unreadable: u32,
    /// 成功打开过的根数量（运行期字段，不参与缓存）。
    roots_readable: usize,
}

/// 32 字节条目元数据。
///
/// 字段顺序按 8 字节对齐重排（`size` / `modified` 在前），保证
/// `size_of::<EntryInfo>() == 32`；缓存按字段逐项读写，不依赖结构体裸 cast。
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct EntryInfo {
    size: u64,
    modified: i64,
    lower_start: u32,
    name_start: u32,
    dir_id: u32,
    char_len: u16,
    flags: u8, // bit0 = 目录
    _pad: u8,
}

const _: () = assert!(std::mem::size_of::<EntryInfo>() == 32);

/// 构建结果：完成或取消；取消时半成品直接丢弃。
#[derive(Debug)]
pub(super) enum BuildOutcome {
    Completed(Index),
    Cancelled,
}

impl Index {
    fn new(built_at: u64, scope_sig: u64, max_entries: usize) -> Self {
        Self {
            lower_names: String::new(),
            display_names: String::new(),
            info: Vec::new(),
            dirs: Vec::new(),
            built_at,
            scope_sig,
            truncated: false,
            max_entries,
            incomplete: false,
            unreadable: 0,
            roots_readable: 0,
        }
    }
}

/// 显式栈扫描：深度限制、条目上限、排除目录、隐藏/系统、目录 reparse 跳过。
///
/// `cancel` 必须廉价（是否探测 Everything、如何节流由调用方负责）。
pub(super) fn build_index(cfg: &Config, cancel: &dyn Fn() -> bool) -> BuildOutcome {
    lower_thread_priority();

    let mut index = Index::new(unix_now(), scope_sig(cfg), cfg.max_entries);
    let mut dir_keys: HashMap<String, u32> = HashMap::new();
    // 根按配置顺序处理：反序入栈，`pop()` 后第一个根最先扫描（方案 §5.3「按根顺序先到先得」）。
    let mut stack: Vec<(PathBuf, usize)> = cfg
        .roots
        .iter()
        .rev()
        .cloned()
        .map(|root| (root, 0usize))
        .collect();

    let mut scanned = 0usize;
    let mut root_failed = false;

    'scan: while let Some((dir, depth)) = stack.pop() {
        if cancel() {
            return BuildOutcome::Cancelled;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                index.unreadable += 1;
                if depth == 0 {
                    root_failed = true;
                }
                log::debug!("[dd-ext-filesearch] 本地索引目录不可读（depth={depth}），跳过");
                continue;
            }
        };
        if depth == 0 {
            index.roots_readable += 1;
        }

        let mut children: Vec<(String, fs::DirEntry)> = entries
            .filter_map(Result::ok)
            .map(|entry| (entry.file_name().to_string_lossy().to_lowercase(), entry))
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));

        let parent = dir.to_string_lossy().into_owned();
        let parent_dir_id = intern_dir(&mut index.dirs, &mut dir_keys, &parent);

        // 子目录收集后反序入栈，使排序在前的子目录先被扫描（确定性 + 升序 DFS）。
        let mut descend: Vec<PathBuf> = Vec::new();
        for (_, entry) in children {
            scanned += 1;
            if scanned.is_multiple_of(2048) {
                std::thread::yield_now();
                if cancel() {
                    return BuildOutcome::Cancelled;
                }
            }

            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                continue;
            };
            if !valid_name(name) {
                continue;
            }

            let metadata = match entry.metadata() {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let attrs = file_attributes(&metadata);
            if is_hidden_or_system(attrs, cfg!(windows), name) {
                continue;
            }

            let is_symlink = entry.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            let is_reparse = is_reparse_point(attrs) || is_symlink;
            // reparse 条目（junction / symlink / OneDrive 占位符）需要跟随一次
            // 元数据判断目标是否目录；文件级占位符仍收录，目录级跳过。
            let is_dir = if is_reparse {
                fs::metadata(entry.path())
                    .map(|target| target.is_dir())
                    .unwrap_or_else(|_| metadata.is_dir())
            } else {
                metadata.is_dir()
            };
            if skip_dir_reparse(is_dir, is_reparse) {
                continue;
            }
            if is_dir && is_excluded(name, &cfg.excludes) {
                continue;
            }

            let size = if is_dir { 0 } else { metadata.len() };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0);
            append_entry(&mut index, name, parent_dir_id, size, modified, is_dir);

            // 达到条目上限立即停止全部扫描（方案 §5.3），不再读取后续根/目录。
            if index.info.len() >= cfg.max_entries {
                index.truncated = true;
                break 'scan;
            }

            if is_dir && depth + 1 < cfg.max_depth {
                descend.push(entry.path());
            }
        }
        for path in descend.into_iter().rev() {
            stack.push((path, depth + 1));
        }
    }

    index.incomplete = root_failed || cfg.roots.is_empty();
    BuildOutcome::Completed(index)
}

fn intern_dir(dirs: &mut Vec<Box<str>>, keys: &mut HashMap<String, u32>, path: &str) -> u32 {
    let key = root_key(Path::new(path));
    if let Some(&id) = keys.get(&key) {
        return id;
    }
    let id = dirs.len() as u32;
    dirs.push(path.into());
    keys.insert(key, id);
    id
}

fn append_entry(
    index: &mut Index,
    name: &str,
    dir_id: u32,
    size: u64,
    modified: i64,
    is_dir: bool,
) {
    let lower = name.to_lowercase();
    let lower_start = index.lower_names.len() as u32;
    index.lower_names.push_str(&lower);
    index.lower_names.push('\n');

    let name_start = index.display_names.len() as u32;
    index.display_names.push_str(name);
    index.display_names.push('\n');

    let char_len = name.chars().count().min(u16::MAX as usize) as u16;
    index.info.push(EntryInfo {
        size,
        modified,
        lower_start,
        name_start,
        dir_id,
        char_len,
        flags: u8::from(is_dir),
        _pad: 0,
    });
}

/// 纯谓词：目录 reparse（junction / symlink）跳过；文件级 reparse 保留。
fn skip_dir_reparse(is_dir: bool, is_reparse: bool) -> bool {
    is_dir && is_reparse
}

fn is_reparse_point(attrs: u32) -> bool {
    attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// 纯谓词：Windows 看属性位，非 Windows 以 `.` 开头视为隐藏。
fn is_hidden_or_system(attrs: u32, is_windows: bool, name: &str) -> bool {
    if is_windows {
        attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
    } else {
        name.starts_with('.')
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(|ch| ch.is_control())
}

fn is_excluded(name: &str, excludes: &[String]) -> bool {
    let lower = name.to_lowercase();
    excludes.iter().any(|item| item == &lower)
}

#[cfg(windows)]
fn file_attributes(metadata: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes()
}

#[cfg(not(windows))]
fn file_attributes(_metadata: &std::fs::Metadata) -> u32 {
    0
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// 扫描线程降到低于普通优先级；失败忽略。
#[cfg(windows)]
fn lower_thread_priority() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };

    // SAFETY: `GetCurrentThread` 返回当前线程伪句柄，无需释放；失败不影响正确性。
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
fn lower_thread_priority() {}

/// 仅测试：由现成命中构造 Index，供 T4/T8/T9 的 Prebuilt 用例使用。
#[cfg(test)]
pub(super) fn index_from_hits(hits: Vec<LocalHit>, truncated: bool, max_entries: usize) -> Index {
    let mut index = Index::new(unix_now(), 0, max_entries);
    let mut dir_keys = HashMap::new();
    for hit in hits {
        let dir_id = intern_dir(&mut index.dirs, &mut dir_keys, &hit.dir);
        append_entry(
            &mut index,
            &hit.name,
            dir_id,
            hit.size,
            hit.modified,
            hit.is_dir,
        );
    }
    index.truncated = truncated;
    index.roots_readable = 1;
    index
}

// ─── 搜索候选筛选与便宜预排（方案 §5.4）────────────────────────────

pub(super) const CANDIDATE_LIMIT: usize = 3_000;

#[derive(Debug)]
pub(super) enum LocalSearch {
    Ready {
        hits: Vec<LocalHit>,
        truncated: bool,
        max_entries: usize,
    },
    Building,
    Unavailable,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalStatus {
    Deferred,
    Loading,
    Ready,
    ReadyTruncated,
    Failed,
    Disabled,
}

/// 纯函数：Global 路径与测试 `Prebuilt` 共用。
pub(super) fn search_in(index: &Index, query: &str) -> LocalSearch {
    search_candidates(index, query, CANDIDATE_LIMIT)
}

/// 内部实现：`limit` 便于单测覆盖 0/1 边界。
fn search_candidates(index: &Index, query: &str, limit: usize) -> LocalSearch {
    let started = Instant::now();
    let (result, tokens, candidates) = search_candidates_inner(index, query, limit);
    let returned = match &result {
        LocalSearch::Ready { hits, .. } => hits.len(),
        _ => 0,
    };
    // 只记计数与耗时，不记查询文本或文件名（方案 §5.9 隐私口径）。
    log::debug!(
        "[dd-ext-filesearch] 本地索引搜索 tokens={tokens} candidates={candidates} returned={returned} limit={limit} elapsed_ms={:.2}",
        started.elapsed().as_secs_f64() * 1000.0
    );
    result
}

/// 返回 `(结果, token 数, 交集候选数)`，供调用方记录搜索日志。
fn search_candidates_inner(
    index: &Index,
    query: &str,
    limit: usize,
) -> (LocalSearch, usize, usize) {
    let trimmed: String = query.trim().chars().take(256).collect();
    let cleaned = trimmed.replace('"', "");
    let normalized = cleaned.trim().to_lowercase();
    if normalized.is_empty() {
        return (ready(index, Vec::new()), 0, 0);
    }

    let mut tokens: Vec<String> = Vec::new();
    for token in normalized.split_whitespace() {
        if !tokens.iter().any(|existing| existing == token) {
            tokens.push(token.to_string());
            if tokens.len() == 8 {
                break;
            }
        }
    }
    if tokens.is_empty() {
        return (ready(index, Vec::new()), 0, 0);
    }
    let token_count = tokens.len();

    let query_chars = normalized.chars().filter(|ch| !ch.is_whitespace()).count();
    let mut sets: Vec<(usize, Vec<u32>)> = tokens
        .iter()
        .enumerate()
        .map(|(i, token)| (i, entry_ids(index, token)))
        .collect();
    if sets.iter().any(|(_, ids)| ids.is_empty()) {
        return (ready(index, Vec::new()), token_count, 0);
    }
    sets.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then(a.0.cmp(&b.0)));

    let mut candidates = sets[0].1.clone();
    for (_, other) in &sets[1..] {
        candidates = intersect_sorted(&candidates, other);
        if candidates.is_empty() {
            return (ready(index, Vec::new()), token_count, 0);
        }
    }
    let candidate_count = candidates.len();

    if limit == 0 {
        return (ready(index, Vec::new()), token_count, candidate_count);
    }
    if candidates.len() > limit {
        let primary = &tokens[sets[0].0];
        let single_token = tokens.len() == 1;
        let mut ranked: Vec<(f64, u32)> = candidates
            .iter()
            .map(|id| {
                (
                    cheap_rank(
                        index,
                        *id as usize,
                        &normalized,
                        primary,
                        single_token,
                        query_chars,
                    ),
                    *id,
                )
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        candidates = ranked.into_iter().take(limit).map(|(_, id)| id).collect();
    }

    let hits = candidates
        .into_iter()
        .map(|id| hit_at(index, id as usize))
        .collect();
    (ready(index, hits), token_count, candidate_count)
}

fn ready(index: &Index, hits: Vec<LocalHit>) -> LocalSearch {
    LocalSearch::Ready {
        hits,
        truncated: index.truncated,
        max_entries: index.max_entries,
    }
}

fn entry_ids(index: &Index, token: &str) -> Vec<u32> {
    let mut ids = Vec::new();
    for (pos, _) in index.lower_names.match_indices(token) {
        let partition = index
            .info
            .partition_point(|entry| (entry.lower_start as usize) <= pos);
        if partition == 0 {
            continue;
        }
        let id = (partition - 1) as u32;
        if ids.last() != Some(&id) {
            ids.push(id);
        }
    }
    ids
}

fn intersect_sorted(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                out.push(left[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out
}

fn cheap_rank(
    index: &Index,
    id: usize,
    normalized_query: &str,
    primary_token: &str,
    single_token: bool,
    query_chars: usize,
) -> f64 {
    let Some(entry) = index.info.get(id) else {
        return 0.0;
    };
    let lower = name_slice(&index.lower_names, entry.lower_start);
    let display = name_slice(&index.display_names, entry.name_start);
    let Some(pos) = lower.find(primary_token) else {
        return 0.0;
    };

    let mut score = if single_token && lower == normalized_query {
        100.0
    } else if pos == 0 {
        90.0
    } else {
        let previous = lower
            .get(..pos)
            .and_then(|prefix| prefix.chars().next_back());
        if previous.is_some_and(|ch| "\" -_.()[]".contains(ch)) {
            80.0
        } else {
            60.0 - (lower[..pos].chars().count().min(20) as f64) * 0.25
        }
    };

    let char_len = display.chars().count();
    let penalty = char_len.saturating_sub(query_chars).min(40) as f64 * 0.1;
    score -= penalty;
    score
}

fn name_slice(names: &str, start: u32) -> &str {
    let Some(rest) = names.get(start as usize..) else {
        return "";
    };
    let end = rest.find('\n').unwrap_or(rest.len());
    &rest[..end]
}

fn hit_at(index: &Index, id: usize) -> LocalHit {
    let entry = &index.info[id];
    LocalHit {
        name: name_slice(&index.display_names, entry.name_start).to_string(),
        dir: index
            .dirs
            .get(entry.dir_id as usize)
            .map(|dir| dir.to_string())
            .unwrap_or_default(),
        size: entry.size,
        modified: entry.modified,
        is_dir: entry.flags & 1 != 0,
    }
}

// ─── 状态机、生命周期与通知（方案 §5.6）─────────────────────────────

const RETRY_DELAY: Duration = Duration::from_secs(60);
const SEARCH_WAIT: Duration = Duration::from_millis(250);
const CANCEL_PROBE_INTERVAL_MS: u64 = 2_000;
const PAGE_ID: &str = "files.results";

#[derive(Debug, Default)]
enum State {
    #[default]
    Deferred,
    Loading,
    Ready(Arc<Index>),
    Failed,
    Disabled,
}

struct Cell {
    state: State,
    building: bool,
    last_error: Option<String>,
    last_attempt: Option<Instant>,
    cfg: Option<Config>,
    cache_path: Option<PathBuf>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            state: State::Deferred,
            building: false,
            last_error: None,
            last_attempt: None,
            cfg: None,
            cache_path: None,
        }
    }
}

static CELL: LazyLock<(Mutex<Cell>, Condvar)> =
    LazyLock::new(|| (Mutex::new(Cell::default()), Condvar::new()));

#[cfg(test)]
type TestBuildFn = dyn Fn(&Config) -> BuildOutcome + Send + Sync;
#[cfg(test)]
static TEST_BUILD: Mutex<Option<Arc<TestBuildFn>>> = Mutex::new(None);

/// 进程启动预热：后台读取配置、检查 Everything，必要时加载缓存/扫描。
pub(super) fn warm_start() {
    let (lock, _cvar) = &*CELL;
    {
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if cell.cfg.is_some() || cell.building {
            return;
        }
        cell.building = true;
    }

    let spawned = thread::Builder::new()
        .name("dd-index-loader".into())
        .spawn(run_loader);
    if spawned.is_err() {
        finish_failure(None, "索引加载线程启动失败".into());
    }
}

fn run_loader() {
    load_or_start(config_from_env(), default_cache_path(), true);
}

/// 加载缓存，未命中则后台扫描；`probe_everything=false` 时跳过探活（单测注入用）。
fn load_or_start(cfg: Config, cache: Option<PathBuf>, probe_everything: bool) {
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        cell.cfg = Some(cfg.clone());
        cell.cache_path = cache.clone();
    }

    if cfg.disabled {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        cell.state = State::Disabled;
        cell.building = false;
        cvar.notify_all();
        drop(cell);
        log::debug!("[dd-ext-filesearch] 本地索引已禁用");
        notify_page();
        return;
    }

    if probe_everything && super::everything_available() {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        cell.state = State::Deferred;
        cell.building = false;
        cvar.notify_all();
        drop(cell);
        log::debug!("[dd-ext-filesearch] Everything 可用，本地索引延迟加载");
        notify_page();
        return;
    }

    let now = unix_now();
    let sig = scope_sig(&cfg);
    let loaded = cache
        .as_ref()
        .and_then(|path| load_cache(path, sig, now, cfg.max_entries));
    if let Some(index) = loaded {
        let expired = cache_expired(index.built_at, now, cfg.refresh_minutes);
        let arc = Arc::new(index);
        {
            let (lock, cvar) = &*CELL;
            let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
            cell.state = State::Ready(Arc::clone(&arc));
            cell.building = expired;
            cell.last_error = None;
            cell.last_attempt = None;
            cvar.notify_all();
        }
        log::debug!(
            "[dd-ext-filesearch] 本地索引缓存命中 entries={} age_s={}",
            arc.info.len(),
            now.saturating_sub(arc.built_at)
        );
        if expired {
            log::info!("[dd-ext-filesearch] 本地索引过期，后台重建");
            run_build(cfg, cache, Some(arc));
        } else {
            // 缓存命中也要通知：边车被回收后重新拉起时，首个 get_items 可能在
            // 加载线程完成前就因 250 ms 等待超时返回 Building；若不通知，页会
            // 永久停在骨架（T13 腿 14 真机复现）。冷启动时通知器可能尚未安装，
            // 此时为空操作，无副作用。
            notify_page();
        }
        return;
    }

    log::debug!("[dd-ext-filesearch] 本地索引缓存未命中，开始扫描");
    {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        cell.state = State::Loading;
        cell.building = true;
        cvar.notify_all();
    }
    run_build(cfg, cache, None);
}

fn run_build(cfg: Config, cache_path: Option<PathBuf>, previous: Option<Arc<Index>>) {
    let started = Instant::now();
    let cancel = make_cancel_probe();
    let result = catch_unwind(AssertUnwindSafe(|| invoke_build(&cfg, &cancel)));

    match result {
        Err(_) => finish_failure(previous, "构建线程 panic".into()),
        Ok(BuildOutcome::Cancelled) => {
            let (lock, cvar) = &*CELL;
            let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
            cell.state = State::Deferred;
            cell.last_error = None;
            cell.last_attempt = None;
            cvar.notify_all();
            drop(cell);
            log::info!("[dd-ext-filesearch] 本地索引扫描取消（Everything 恢复可用）");
            notify_page();
            release_building();
        }
        Ok(BuildOutcome::Completed(index)) => {
            let elapsed_ms = started.elapsed().as_millis();
            if index.incomplete {
                if index.roots_readable == 0 {
                    finish_failure(previous, "无可用根目录或根不可读".into());
                    return;
                }
                if let Some(old) = previous {
                    let (lock, cvar) = &*CELL;
                    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
                    cell.state = State::Ready(old);
                    cell.building = false;
                    cell.last_error = Some("索引不完整".into());
                    cell.last_attempt = Some(Instant::now());
                    cvar.notify_all();
                    drop(cell);
                    log::warn!("[dd-ext-filesearch] 本地索引不完整，保留旧索引");
                    return;
                }

                let entries = index.info.len();
                let dirs = index.dirs.len();
                let unreadable = index.unreadable;
                let arc = Arc::new(index);
                {
                    let (lock, cvar) = &*CELL;
                    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
                    cell.state = State::Ready(Arc::clone(&arc));
                    cell.last_error = Some("索引不完整".into());
                    cell.last_attempt = Some(Instant::now());
                    cvar.notify_all();
                }
                log::warn!(
                    "[dd-ext-filesearch] 本地索引不完整（内存可用、不写缓存） entries={entries} dirs={dirs} unreadable={unreadable} elapsed_ms={elapsed_ms}"
                );
                notify_page();
                release_building();
                return;
            }

            if let Some(path) = cache_path.as_ref() {
                if let Err(error) = save_cache(path, &index) {
                    log::warn!("[dd-ext-filesearch] 本地索引缓存写入失败：{error}");
                }
            }

            let entries = index.info.len();
            let dirs = index.dirs.len();
            let truncated = index.truncated;
            let unreadable = index.unreadable;
            let arc = Arc::new(index);
            {
                let (lock, cvar) = &*CELL;
                let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
                cell.state = State::Ready(Arc::clone(&arc));
                cell.last_error = None;
                cell.last_attempt = None;
                cvar.notify_all();
            }
            log::info!(
                "[dd-ext-filesearch] 本地索引就绪 roots={} depth={} max={} entries={entries} dirs={dirs} truncated={truncated} unreadable={unreadable} elapsed_ms={elapsed_ms}",
                cfg.roots.len(),
                cfg.max_depth,
                cfg.max_entries
            );
            notify_page();
            release_building();
        }
    }
}

fn finish_failure(previous: Option<Arc<Index>>, reason: String) {
    let (lock, cvar) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    cell.last_error = Some(reason.clone());
    cell.last_attempt = Some(Instant::now());
    let notify = if let Some(old) = previous {
        cell.state = State::Ready(old);
        false
    } else {
        cell.state = State::Failed;
        true
    };
    cvar.notify_all();
    drop(cell);

    log::warn!("[dd-ext-filesearch] 本地索引构建失败：{reason}");
    if notify {
        notify_page();
    }
    release_building();
}

/// 通知完成后再清 `building`，保证「看到 building=false」的调用方
/// 一定已经观察到本次通知（测试与宿主刷新顺序确定）。
fn release_building() {
    let (lock, cvar) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    cell.building = false;
    cvar.notify_all();
}

/// 启动结果：`SpawnFailed` 时调用方须在释放状态锁后通知页面刷新。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartOutcome {
    Started,
    NotStarted,
    SpawnFailed,
}

fn ensure_started(cell: &mut Cell) -> StartOutcome {
    if cell.building {
        return StartOutcome::NotStarted;
    }
    let Some(cfg) = cell.cfg.clone() else {
        return StartOutcome::NotStarted;
    };
    if cfg.disabled {
        cell.state = State::Disabled;
        return StartOutcome::NotStarted;
    }

    let allowed = matches!(
        &cell.state,
        State::Deferred | State::Failed | State::Loading
    ) || matches!(&cell.state, State::Ready(_)) && cell.last_error.is_some();
    if !allowed {
        return StartOutcome::NotStarted;
    }
    if let Some(last) = cell.last_attempt {
        if last.elapsed() < RETRY_DELAY {
            return StartOutcome::NotStarted;
        }
    }

    // Deferred 表示 Everything 曾可用、尚未读缓存；转本地时必须先走缓存，
    // 而不是直接全量扫描（方案 §3.3「Everything 关闭后立即使用已有索引」）。
    let from_deferred = matches!(&cell.state, State::Deferred);
    let previous = match &cell.state {
        State::Ready(index) if cell.last_error.is_some() => Some(Arc::clone(index)),
        _ => None,
    };
    cell.building = true;
    if previous.is_none() {
        cell.state = State::Loading;
    }
    let cache = cell.cache_path.clone();

    if from_deferred {
        if spawn_loader_thread(cfg, cache).is_err() {
            cell.building = false;
            cell.last_error = Some("索引加载线程启动失败".into());
            cell.last_attempt = Some(Instant::now());
            cell.state = State::Failed;
            log::warn!("[dd-ext-filesearch] 本地索引加载线程启动失败");
            return StartOutcome::SpawnFailed;
        }
        return StartOutcome::Started;
    }

    let previous_for_failure = previous.clone();
    if spawn_build_thread(cfg, cache, previous).is_err() {
        cell.building = false;
        cell.last_error = Some("构建线程启动失败".into());
        cell.last_attempt = Some(Instant::now());
        return match previous_for_failure {
            Some(old) => {
                cell.state = State::Ready(old);
                StartOutcome::NotStarted
            }
            None => {
                cell.state = State::Failed;
                log::warn!("[dd-ext-filesearch] 本地索引构建线程启动失败");
                StartOutcome::SpawnFailed
            }
        };
    }
    StartOutcome::Started
}

fn spawn_build_thread(
    cfg: Config,
    cache: Option<PathBuf>,
    previous: Option<Arc<Index>>,
) -> io::Result<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name("dd-index-build".into())
        .spawn(move || run_build(cfg, cache, previous))
}

/// 从 Deferred 转本地：后台线程先尝试缓存，未命中再扫描。
fn spawn_loader_thread(cfg: Config, cache: Option<PathBuf>) -> io::Result<thread::JoinHandle<()>> {
    // 单测不探测本机 Everything，也不读真实环境（避免测试依赖真机状态）。
    let probe_everything = !cfg!(test);
    thread::Builder::new()
        .name("dd-index-loader".into())
        .spawn(move || load_or_start(cfg, cache, probe_everything))
}

fn invoke_build(cfg: &Config, cancel: &dyn Fn() -> bool) -> BuildOutcome {
    #[cfg(test)]
    {
        let override_fn = TEST_BUILD.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(build) = override_fn {
            return build(cfg);
        }
    }
    build_index(cfg, cancel)
}

fn make_cancel_probe() -> impl Fn() -> bool {
    let start = Instant::now();
    let last_check = AtomicU64::new(0);
    move || {
        let now_ms = start.elapsed().as_millis() as u64;
        if now_ms.saturating_sub(last_check.load(Ordering::Relaxed)) >= CANCEL_PROBE_INTERVAL_MS {
            last_check.store(now_ms, Ordering::Relaxed);
            super::everything_available()
        } else {
            false
        }
    }
}

fn default_cache_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| cache_path(&PathBuf::from(appdata)))
}

/// 过期判断：时钟回拨时 `saturating_sub` 视为未过期，避免误重建。
fn cache_expired(built_at: u64, now: u64, refresh_minutes: u64) -> bool {
    now.saturating_sub(built_at) >= refresh_minutes.saturating_mul(60)
}

fn notify_page() {
    dd_ext::notify_items_changed(Some(PAGE_ID.to_string()));
}

/// 仅在 `available=false` 时调用；内部最多等待 250 ms。
pub(super) fn search(query: &str) -> LocalSearch {
    let (lock, cvar) = &*CELL;
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());

    if guard.cfg.is_none() && !guard.building {
        drop(guard);
        warm_start();
        guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    }

    let deadline = Instant::now() + SEARCH_WAIT;
    // 同一次 search 调用内只允许从 Deferred 启动一次加载；取消后状态会回到 Deferred，
    // 此时应返回 Building，避免在 250 ms 窗口内反复启停构建。
    let mut started_once = false;
    loop {
        if let State::Ready(index) = &guard.state {
            let arc = Arc::clone(index);
            if guard.last_error.is_some() {
                let _ = ensure_started(&mut guard);
            }
            drop(guard);
            return search_in(&arc, query);
        }

        match &guard.state {
            State::Disabled => return LocalSearch::Disabled,
            State::Failed => {
                if ensure_started(&mut guard) == StartOutcome::SpawnFailed {
                    drop(guard);
                    notify_page();
                }
                return LocalSearch::Unavailable;
            }
            State::Deferred => {
                if started_once {
                    return match &guard.state {
                        State::Disabled => LocalSearch::Disabled,
                        State::Failed => LocalSearch::Unavailable,
                        _ => LocalSearch::Building,
                    };
                }
                match ensure_started(&mut guard) {
                    StartOutcome::Started => {
                        started_once = true;
                        // 后台加载线程会先尝试缓存；继续等待最多 250 ms，争取首查直接出结果。
                        continue;
                    }
                    StartOutcome::SpawnFailed => {
                        drop(guard);
                        notify_page();
                        return LocalSearch::Unavailable;
                    }
                    StartOutcome::NotStarted => {
                        return match &guard.state {
                            State::Disabled => LocalSearch::Disabled,
                            State::Failed => LocalSearch::Unavailable,
                            _ => LocalSearch::Building,
                        };
                    }
                }
            }
            State::Loading => {
                let now = Instant::now();
                if now >= deadline {
                    return LocalSearch::Building;
                }
                let remaining = deadline.saturating_duration_since(now);
                let (next, wait) = cvar
                    .wait_timeout(guard, remaining)
                    .unwrap_or_else(|e| e.into_inner());
                guard = next;
                if wait.timed_out() {
                    return LocalSearch::Building;
                }
            }
            State::Ready(_) => unreachable!("Ready 已在循环开头处理"),
        }
    }
}

pub(super) fn status() -> LocalStatus {
    let (lock, _) = &*CELL;
    let cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    match &cell.state {
        State::Deferred => LocalStatus::Deferred,
        State::Loading => LocalStatus::Loading,
        State::Ready(index) => status_of(index),
        State::Failed => LocalStatus::Failed,
        State::Disabled => LocalStatus::Disabled,
    }
}

pub(super) fn configured_max_entries() -> usize {
    let (lock, _) = &*CELL;
    let cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    cell.cfg
        .as_ref()
        .map(|cfg| cfg.max_entries)
        .unwrap_or(DEFAULT_MAX_ENTRIES)
}

pub(super) fn status_of(index: &Index) -> LocalStatus {
    if index.truncated {
        LocalStatus::ReadyTruncated
    } else {
        LocalStatus::Ready
    }
}

#[cfg(test)]
pub(super) fn reset_for_test() {
    let (lock, _) = &*CELL;
    {
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        *cell = Cell::default();
    }
    *TEST_BUILD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    dd_ext::clear_notifier();
}

#[cfg(test)]
pub(super) fn warm_start_with(
    cfg: Config,
    cache_path: Option<PathBuf>,
    build: Box<dyn Fn(&Config) -> BuildOutcome + Send + Sync>,
) {
    reset_for_test();
    *TEST_BUILD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::from(build));
    {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        cell.cfg = Some(cfg.clone());
        cell.cache_path = cache_path.clone();
        cell.state = State::Loading;
        cell.building = true;
        cvar.notify_all();
    }
    if spawn_build_thread(cfg, cache_path, None).is_err() {
        finish_failure(None, "测试构建线程启动失败".into());
    }
}

// ─── 缓存格式与校验（方案 §5.5）──────────────────────────────────────

const CACHE_MAGIC: [u8; 8] = *b"DDRUNIDX";
const CACHE_VERSION: u32 = 1;
const CACHE_HEADER_LEN: usize = 96;
const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CACHE_ENTRIES: usize = 200_000;
const CACHE_TMP_PREFIX: &str = "index.bin.tmp.";
const CACHE_STALE_AGE: Duration = Duration::from_secs(3600);
const ENTRY_INFO_BYTES: usize = 32;

fn cache_path(appdata: &Path) -> PathBuf {
    appdata
        .join("dd-run")
        .join("cache")
        .join("file-index")
        .join("index.bin")
}

/// 原子写入：临时文件 + `sync_all` + `rename`；失败只记日志并由调用方忽略。
pub(super) fn save_cache(path: &Path, index: &Index) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "缓存路径缺少父目录"))?;
    fs::create_dir_all(parent)?;
    clean_stale_tmp(parent);

    let bytes = encode_cache(index)?;
    let tmp = parent.join(format!("{CACHE_TMP_PREFIX}{}", std::process::id()));

    let write_result = (|| -> io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }

    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(())
}

fn encode_cache(index: &Index) -> io::Result<Vec<u8>> {
    let mut dirs = Vec::new();
    for dir in &index.dirs {
        let bytes = dir.as_bytes();
        let len = u32::try_from(bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "目录路径过长"))?;
        dirs.extend_from_slice(&len.to_le_bytes());
        dirs.extend_from_slice(bytes);
    }

    let lower = index.lower_names.as_bytes();
    let display = index.display_names.as_bytes();

    let mut info = Vec::with_capacity(index.info.len() * ENTRY_INFO_BYTES);
    for entry in &index.info {
        info.extend_from_slice(&entry.size.to_le_bytes());
        info.extend_from_slice(&entry.modified.to_le_bytes());
        info.extend_from_slice(&entry.lower_start.to_le_bytes());
        info.extend_from_slice(&entry.name_start.to_le_bytes());
        info.extend_from_slice(&entry.dir_id.to_le_bytes());
        info.extend_from_slice(&entry.char_len.to_le_bytes());
        info.push(entry.flags);
        info.push(entry._pad);
    }

    let entry_count = u32::try_from(index.info.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "条目数超出缓存格式上限"))?;
    let dir_count = u32::try_from(index.dirs.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "目录数超出缓存格式上限"))?;
    if index.info.len() > MAX_CACHE_ENTRIES || index.dirs.len() > MAX_CACHE_ENTRIES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "条目/目录数超过缓存格式上限",
        ));
    }

    let payload_len = dirs
        .len()
        .checked_add(lower.len())
        .and_then(|n| n.checked_add(display.len()))
        .and_then(|n| n.checked_add(info.len()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "缓存载荷长度溢出"))?;
    if payload_len as u64 > MAX_CACHE_BYTES.saturating_sub(CACHE_HEADER_LEN as u64) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "缓存载荷超过 64 MB 上限",
        ));
    }

    let mut payload = Vec::with_capacity(payload_len);
    payload.extend_from_slice(&dirs);
    payload.extend_from_slice(lower);
    payload.extend_from_slice(display);
    payload.extend_from_slice(&info);
    let checksum = fnv1a64(&payload);

    let mut out = Vec::with_capacity(CACHE_HEADER_LEN + payload.len());
    write_cache_header(
        &mut out,
        index.built_at,
        index.scope_sig,
        index.truncated,
        entry_count,
        dir_count,
        lower.len() as u64,
        display.len() as u64,
        dirs.len() as u64,
        info.len() as u64,
        checksum,
    );
    out.extend_from_slice(&payload);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn write_cache_header(
    out: &mut Vec<u8>,
    built_at: u64,
    scope_sig: u64,
    truncated: bool,
    entry_count: u32,
    dir_count: u32,
    lower_len: u64,
    display_len: u64,
    dirs_len: u64,
    info_len: u64,
    checksum: u64,
) {
    out.extend_from_slice(&CACHE_MAGIC);
    out.extend_from_slice(&CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&(if truncated { 1u32 } else { 0 }).to_le_bytes());
    out.extend_from_slice(&built_at.to_le_bytes());
    out.extend_from_slice(&scope_sig.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&dir_count.to_le_bytes());
    out.extend_from_slice(&lower_len.to_le_bytes());
    out.extend_from_slice(&display_len.to_le_bytes());
    out.extend_from_slice(&dirs_len.to_le_bytes());
    out.extend_from_slice(&info_len.to_le_bytes());
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
}

/// 读取缓存；任何校验失败 → `None`（调用方重建），绝不 panic。
pub(super) fn load_cache(
    path: &Path,
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    let parent = path.parent()?;
    clean_stale_tmp(parent);

    let len = fs::metadata(path).ok()?.len();
    if len > MAX_CACHE_BYTES {
        log::debug!("[dd-ext-filesearch] 缓存文件超过 64 MB，忽略");
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_CACHE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != len {
        return None;
    }
    load_cache_bytes_impl(&bytes, expected_sig, now, max_entries)
}

/// 纯字节解析入口（测试可注入任意坏样本）。
#[cfg(test)]
fn load_cache_bytes(
    bytes: &[u8],
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    load_cache_bytes_impl(bytes, expected_sig, now, max_entries)
}

/// 缓存被拒绝：记录不含路径/名称的原因，便于判断重建来源（方案 §5.9）。
fn cache_reject(reason: &'static str) -> Option<Index> {
    log::debug!("[dd-ext-filesearch] 本地索引缓存 invalid reason={reason}");
    None
}

fn load_cache_bytes_impl(
    bytes: &[u8],
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    if bytes.len() < CACHE_HEADER_LEN {
        return cache_reject("header-truncated");
    }
    if bytes.get(0..8)? != CACHE_MAGIC.as_slice() {
        return cache_reject("bad-magic");
    }
    if read_u32(bytes, 8)? != CACHE_VERSION {
        return cache_reject("bad-version");
    }

    let flags = match read_u32(bytes, 12) {
        Some(value) => value,
        None => return cache_reject("header-truncated"),
    };
    if flags & !1 != 0 {
        return cache_reject("unknown-flags");
    }
    let Some(built_at) = read_u64(bytes, 16) else {
        return cache_reject("header-truncated");
    };
    let Some(scope_sig) = read_u64(bytes, 24) else {
        return cache_reject("header-truncated");
    };
    let Some(entry_count) = read_u32(bytes, 32) else {
        return cache_reject("header-truncated");
    };
    let Some(dir_count) = read_u32(bytes, 36) else {
        return cache_reject("header-truncated");
    };
    let Some(lower_len) = read_u64(bytes, 40) else {
        return cache_reject("header-truncated");
    };
    let Some(display_len) = read_u64(bytes, 48) else {
        return cache_reject("header-truncated");
    };
    let Some(dirs_len) = read_u64(bytes, 56) else {
        return cache_reject("header-truncated");
    };
    let Some(info_len) = read_u64(bytes, 64) else {
        return cache_reject("header-truncated");
    };
    let Some(checksum) = read_u64(bytes, 72) else {
        return cache_reject("header-truncated");
    };
    let entry_count = entry_count as usize;
    let dir_count = dir_count as usize;

    if bytes.get(80..96)?.iter().any(|byte| *byte != 0) {
        return cache_reject("reserved-not-zero");
    }
    if built_at > now.saturating_add(300) {
        return cache_reject("future-built-at");
    }
    if scope_sig != expected_sig {
        return cache_reject("scope-mismatch");
    }

    let file_len = bytes.len() as u64;
    if file_len > MAX_CACHE_BYTES {
        return cache_reject("file-too-large");
    }
    if entry_count > MAX_CACHE_ENTRIES || dir_count > MAX_CACHE_ENTRIES {
        return cache_reject("count-overflow");
    }
    for len in [lower_len, display_len, dirs_len, info_len] {
        if len > MAX_CACHE_BYTES {
            return cache_reject("declared-length-overflow");
        }
    }

    let expected_len = CACHE_HEADER_LEN as u64;
    let expected_len = match expected_len
        .checked_add(dirs_len)
        .and_then(|total| total.checked_add(lower_len))
        .and_then(|total| total.checked_add(display_len))
        .and_then(|total| total.checked_add(info_len))
    {
        Some(total) => total,
        None => return cache_reject("length-overflow"),
    };
    if expected_len != file_len {
        return cache_reject("size-identity");
    }
    let expected_info_len = match (entry_count as u64).checked_mul(ENTRY_INFO_BYTES as u64) {
        Some(total) => total,
        None => return cache_reject("length-overflow"),
    };
    if info_len != expected_info_len {
        return cache_reject("info-len");
    }
    if checksum != fnv1a64(&bytes[CACHE_HEADER_LEN..]) {
        return cache_reject("checksum");
    }

    let dirs_start = CACHE_HEADER_LEN;
    let dirs_end = dirs_start.checked_add(dirs_len as usize)?;
    let lower_end = dirs_end.checked_add(lower_len as usize)?;
    let display_end = lower_end.checked_add(display_len as usize)?;
    let info_end = display_end.checked_add(info_len as usize)?;
    if info_end != bytes.len() {
        return cache_reject("payload-boundary");
    }

    let mut dirs = Vec::with_capacity(dir_count);
    let mut pos = dirs_start;
    for _ in 0..dir_count {
        let len = read_u32(bytes, pos)? as usize;
        pos = pos.checked_add(4)?;
        let end = pos.checked_add(len)?;
        if end > dirs_end {
            return cache_reject("dirs-length");
        }
        let Some(raw) = bytes.get(pos..end) else {
            return cache_reject("dirs-length");
        };
        let Ok(dir) = std::str::from_utf8(raw) else {
            return cache_reject("invalid-utf8-dirs");
        };
        dirs.push(dir.into());
        pos = end;
    }
    if pos != dirs_end {
        return cache_reject("dirs-length");
    }

    let Some(lower_raw) = bytes.get(dirs_end..lower_end) else {
        return cache_reject("payload-boundary");
    };
    let Some(display_raw) = bytes.get(lower_end..display_end) else {
        return cache_reject("payload-boundary");
    };
    let Ok(lower) = std::str::from_utf8(lower_raw) else {
        return cache_reject("invalid-utf8-names");
    };
    let Ok(display) = std::str::from_utf8(display_raw) else {
        return cache_reject("invalid-utf8-names");
    };

    let mut info = Vec::with_capacity(entry_count);
    let mut lower_starts = Vec::with_capacity(entry_count);
    let mut name_starts = Vec::with_capacity(entry_count);
    let mut char_lens = Vec::with_capacity(entry_count);
    let mut pos = display_end;
    for _ in 0..entry_count {
        let size = read_u64(bytes, pos)?;
        let modified = read_i64(bytes, pos + 8)?;
        let lower_start = read_u32(bytes, pos + 16)?;
        let name_start = read_u32(bytes, pos + 20)?;
        let dir_id = read_u32(bytes, pos + 24)?;
        let char_len = read_u16(bytes, pos + 28)?;
        let flags = *bytes.get(pos + 30)?;
        pos = pos.checked_add(ENTRY_INFO_BYTES)?;

        if flags & !1 != 0 || char_len == 0 || char_len > 4096 {
            return cache_reject("entry-metadata");
        }
        if dir_id as usize >= dir_count {
            return cache_reject("dir-id-range");
        }
        lower_starts.push(lower_start);
        name_starts.push(name_start);
        char_lens.push(char_len);
        info.push(EntryInfo {
            size,
            modified,
            lower_start,
            name_start,
            dir_id,
            char_len,
            flags,
            _pad: 0,
        });
    }
    if pos != info_end {
        return cache_reject("info-length");
    }

    if !validate_name_offsets(lower, &lower_starts, None) {
        return cache_reject("name-offsets-lower");
    }
    if !validate_name_offsets(display, &name_starts, Some(&char_lens)) {
        return cache_reject("name-offsets-display");
    }

    let mut index = Index::new(built_at, scope_sig, max_entries);
    index.lower_names = lower.to_string();
    index.display_names = display.to_string();
    index.info = info;
    index.dirs = dirs;
    index.truncated = flags & 1 != 0;
    index.incomplete = false;
    index.unreadable = 0;
    index.roots_readable = 1;
    Some(index)
}

fn validate_name_offsets(region: &str, starts: &[u32], char_lens: Option<&[u16]>) -> bool {
    let bytes = region.as_bytes();
    if starts.is_empty() {
        return bytes.is_empty();
    }
    if starts[0] != 0 {
        return false;
    }

    let mut previous = None;
    for (i, &start) in starts.iter().enumerate() {
        let start = start as usize;
        if start >= bytes.len() {
            return false;
        }
        if let Some(prev) = previous {
            if start <= prev {
                return false;
            }
        }
        previous = Some(start);

        let Some(offset) = bytes[start..].iter().position(|byte| *byte == b'\n') else {
            return false;
        };
        let end = start + offset;
        let next = end + 1;
        if i + 1 < starts.len() {
            if starts[i + 1] as usize != next {
                return false;
            }
        } else if next != bytes.len() {
            return false;
        }

        let Some(name) = region.get(start..end) else {
            return false;
        };
        if let Some(lens) = char_lens {
            if name.chars().count() != lens[i] as usize {
                return false;
            }
        }
    }
    true
}

fn clean_stale_tmp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(CACHE_TMP_PREFIX) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if now
            .duration_since(modified)
            .map(|age| age >= CACHE_STALE_AGE)
            .unwrap_or(false)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn read_u16(bytes: &[u8], pos: usize) -> Option<u16> {
    let slice = bytes.get(pos..pos.checked_add(2)?)?;
    Some(u16::from_le_bytes(slice.try_into().ok()?))
}

fn read_u32(bytes: &[u8], pos: usize) -> Option<u32> {
    let slice = bytes.get(pos..pos.checked_add(4)?)?;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn read_u64(bytes: &[u8], pos: usize) -> Option<u64> {
    let slice = bytes.get(pos..pos.checked_add(8)?)?;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}

fn read_i64(bytes: &[u8], pos: usize) -> Option<i64> {
    let slice = bytes.get(pos..pos.checked_add(8)?)?;
    Some(i64::from_le_bytes(slice.try_into().ok()?))
}

#[cfg(test)]
mod tests;
