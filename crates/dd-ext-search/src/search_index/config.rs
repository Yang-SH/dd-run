use super::*;

/// 默认扫描深度（根的直接子项为深度 0；默认根下最多 4 级名称）。
pub(crate) const DEFAULT_DEPTH: usize = 4;
pub(crate) const DEPTH_MIN: usize = 1;
pub(crate) const DEPTH_MAX: usize = 16;

/// 默认条目上限（方案 §5.3 / 附录 E #2）。
pub(crate) const DEFAULT_MAX_ENTRIES: usize = 30_000;
pub(crate) const MAX_ENTRIES_MIN: usize = 1_000;
pub(crate) const MAX_ENTRIES_MAX: usize = 200_000;

/// 默认缓存刷新周期（分钟）。
pub(crate) const DEFAULT_REFRESH_MINUTES: u64 = 60;
pub(crate) const REFRESH_MIN: u64 = 5;
pub(crate) const REFRESH_MAX: u64 = 10_080;

pub(crate) const MAX_EXCLUDE_ITEMS: usize = 32;
pub(crate) const MAX_EXCLUDE_CHARS: usize = 64;

/// 默认排除目录名（大小写不敏感；方案 §5.3）。
pub(crate) const DEFAULT_EXCLUDES: &[&str] = &[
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
pub(crate) const DRIVE_REMOTE: u32 = 4;

/// Windows `GetDriveTypeW` 的 `DRIVE_FIXED`（`AllFixed` 只枚举这一类盘）。
#[cfg(windows)]
pub(crate) const DRIVE_FIXED: u32 = 3;

pub(crate) const NT_PREFIX: &str = r"\\?\";
pub(crate) const UNC_PREFIX: &str = r"\\";

// ─── 配置 ───────────────────────────────────────────────────────────

/// 本地索引配置。字段均为解析/钳制后的最终值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Config {
    pub roots: Vec<PathBuf>,
    pub max_depth: usize,
    pub max_entries: usize,
    pub refresh_minutes: u64,
    pub excludes: Vec<String>,
    pub disabled: bool,
}

/// Windows 已知文件夹（桌面 / 文档 / 下载）；测试可注入任意路径。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KnownFolders {
    pub desktop: PathBuf,
    pub documents: PathBuf,
    pub downloads: PathBuf,
}

/// 本地索引扫描范围（2026-12-22 1-B）：四档取值复用 `dd-ext` 共享枚举；
/// `None` = 未提供 `INDEX_SCOPE`（独立运行 / 旧宿主），完全沿用既有
/// `DDRUN_INDEX_ROOTS` 语义（原 `Legacy` 内部态）。
pub(crate) fn parse_scope(raw: Option<&str>) -> Option<IndexScope> {
    raw.and_then(IndexScope::parse)
}
/// 纯函数：从注入的键值对构造配置（测试不写进程环境）。
#[cfg(test)]
pub(crate) fn config_from_pairs<'a, I>(pairs: I, home: &Path, known: &KnownFolders) -> Config
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    config_from_pairs_impl(pairs, home, known, &|_| None)
}

/// 带盘类型判定的内部实现：生产路径用 `GetDriveTypeW` 拒绝映射网络驱动器。
pub(crate) fn config_from_pairs_impl<'a, I>(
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
    if scope == Some(IndexScope::AllFixed)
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
        scope.map(|s| s.as_str()).unwrap_or("legacy"),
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
pub(crate) fn config_from_env() -> Config {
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
pub(crate) fn pick<'a>(map: &HashMap<&'a str, &'a str>, ext: &str, plain: &str) -> Option<&'a str> {
    map.get(ext).copied().or_else(|| map.get(plain).copied())
}

pub(crate) fn parse_clamped_usize(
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

pub(crate) fn parse_clamped_u64(raw: Option<&str>, default: u64, min: u64, max: u64) -> u64 {
    let Some(raw) = raw else { return default };
    match raw.trim().parse::<u64>() {
        Ok(v) => v.clamp(min, max),
        Err(_) => {
            log::warn!("[dd-ext-filesearch] 本地索引刷新周期非法，回落默认值 {default} 分钟");
            default
        }
    }
}

pub(crate) fn default_excludes() -> Vec<String> {
    DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect()
}

pub(crate) fn parse_excludes(raw: Option<&str>) -> Vec<String> {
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

pub(crate) fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

pub(crate) fn parse_roots(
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

pub(crate) fn expand_tilde(raw: &str, home: &Path) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        home.join(rest)
    } else {
        PathBuf::from(raw)
    }
}
