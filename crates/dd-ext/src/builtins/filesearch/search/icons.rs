use super::*;

// ─── 文件类型图标（**回落档**：Segoe Fluent Icons / MDL2，按扩展名分类）──
//
// 2026-09-19 起，文件结果的**默认档**是 Windows Shell 真实图标（见上方
// `entry_icon` / `lookup_icon_png`，落 `IconKind::Path`）；本节的 12 类类别
// 图标降为**抽取失败时的回落档**（12 类，未收录回落 Page 兜底）。宿主
// `setup_cjk_fonts` 已把图标字体装入字形回退链（Win11 SegoeIcons.ttf →
// Win10 segmdl2.ttf），协议 `Icon::Glyph` 透传零改动。
//
// 码位核验（2026-09-10）：下表全部码位在本机两代字体 cmap(format 4) 中均
// 存在——segmdl2.ttf（Win10，283820B）与 SegoeIcons.ttf（Win11，471716B），
// PowerShell 手写 cmap 解析器逐位核验；自校验锚点：E8B7/E7C3（生产已证明
// 值）= 存在，U+4E2D（CJK）/U+0041（拉丁）= 不存在，解析器行为正确。
pub(crate) const GLYPH_FOLDER: &str = "\u{E8B7}"; // Folder
pub(crate) const GLYPH_PAGE: &str = "\u{E7C3}"; // Page（兜底：未收录扩展名/无扩展名）
pub(crate) const GLYPH_SEARCH: &str = "\u{E721}"; // Search（引导/入口项）
pub(crate) const GLYPH_DOCUMENT: &str = "\u{E8A5}"; // Document
pub(crate) const GLYPH_CODE: &str = "\u{E943}"; // Code
pub(crate) const GLYPH_ZIP: &str = "\u{E8B8}"; // ZipFolder
pub(crate) const GLYPH_IMAGE: &str = "\u{E8B9}"; // Photo
pub(crate) const GLYPH_AUDIO: &str = "\u{EC4F}"; // Audio
pub(crate) const GLYPH_VIDEO: &str = "\u{E714}"; // Video
pub(crate) const GLYPH_EXE: &str = "\u{E71D}"; // AppIconDefault（可执行/安装包）
pub(crate) const GLYPH_CONFIG: &str = "\u{E713}"; // Settings（配置文件）
pub(crate) const GLYPH_FONT: &str = "\u{E8D2}"; // Font
pub(crate) const GLYPH_EBOOK: &str = "\u{E736}"; // ReadingMode（电子书）

/// 文件类别（扩展名 → 图标类别的中间层；独立枚举便于单测穷举映射）。
/// 无 `Folder` 变体：目录在 `entry_glyph` 中先行短路（目录名也可能带扩展名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileCategory {
    Document,
    Code,
    Archive,
    Image,
    Audio,
    Video,
    Executable,
    Config,
    Font,
    Ebook,
    Other,
}

/// 按文件名末段扩展名分类（大小写不敏感；dotfile/无扩展名/尾点 → Other）。
/// 纯函数、零 IO——L1 可离线穷举（§8.4.2 规则 1）。
pub(crate) fn file_category(name: &str) -> FileCategory {
    // 点号仅在首字符时属于 dotfile（如 .gitignore），扩展名取最后一个点之后；
    // 尾点（"abc."）视为无扩展名。
    let ext = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => ext,
        _ => return FileCategory::Other,
    };
    match ext.to_ascii_lowercase().as_str() {
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "md" | "rtf" | "wps"
        | "et" | "dps" | "csv" | "tsv" | "odt" | "ods" | "odp" | "log" => FileCategory::Document,
        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" | "c" | "h" | "cpp" | "cc"
        | "cxx" | "hpp" | "hxx" | "cs" | "java" | "kt" | "swift" | "go" | "rb" | "php" | "sh"
        | "ps1" | "psm1" | "bat" | "cmd" | "lua" | "sql" | "asm" | "vue" | "html" | "htm"
        | "css" | "scss" | "less" | "dart" | "scala" | "pl" => FileCategory::Code,
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" | "cab" | "iso" => {
            FileCategory::Archive
        }
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
        | "psd" | "ai" | "raw" | "heic" => FileCategory::Image,
        "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "wma" | "opus" | "mid" => {
            FileCategory::Audio
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" => {
            FileCategory::Video
        }
        "exe" | "msi" | "dll" | "sys" | "scr" | "com" | "msix" | "appx" => FileCategory::Executable,
        "ini" | "cfg" | "conf" | "config" | "yaml" | "yml" | "toml" | "json" | "xml" | "env"
        | "properties" | "plist" | "reg" => FileCategory::Config,
        "ttf" | "otf" | "ttc" | "woff" | "woff2" | "eot" | "fon" => FileCategory::Font,
        "epub" | "mobi" | "azw" | "azw3" | "djvu" | "fb2" => FileCategory::Ebook,
        _ => FileCategory::Other,
    }
}

/// 类别 → Segoe 图标码位（与上表常量一一对应，兜底 Page）。
pub(crate) fn category_glyph(c: FileCategory) -> &'static str {
    match c {
        FileCategory::Document => GLYPH_DOCUMENT,
        FileCategory::Code => GLYPH_CODE,
        FileCategory::Archive => GLYPH_ZIP,
        FileCategory::Image => GLYPH_IMAGE,
        FileCategory::Audio => GLYPH_AUDIO,
        FileCategory::Video => GLYPH_VIDEO,
        FileCategory::Executable => GLYPH_EXE,
        FileCategory::Config => GLYPH_CONFIG,
        FileCategory::Font => GLYPH_FONT,
        FileCategory::Ebook => GLYPH_EBOOK,
        FileCategory::Other => GLYPH_PAGE,
    }
}

/// 文件结果项图标（**回落档**）：目录恒为 Folder，文件按扩展名分类。
///
/// 自 2026-09-19 起为「真实 Shell 图标不可得时」的回落路径，见 [`entry_icon`]。
pub(crate) fn entry_glyph(entry: &FileEntry) -> &'static str {
    if entry.is_dir {
        GLYPH_FOLDER
    } else {
        category_glyph(file_category(&entry.name))
    }
}

// ─── 真实文件图标（Shell 图标 → PNG 落盘缓存；2026-09-19）─────────────────

/// 图标缓存键（纯函数，单测锚点）——决定「哪些文件共用一张图」：
/// - 目录 → `dir`（系统文件夹图标，不按路径区分）；
/// - 自带图标的容器类型（`.exe`/`.lnk`/`.msi`/`.url`）→ **真实路径**（每个程序显示
///   自己的图标，与资源管理器一致）；
/// - 其余 → `ext:<小写扩展名>`（同类型共图，一次抽取全程复用）；
/// - 无扩展名 → `noext`。
pub(crate) fn icon_cache_key_for(path: &str, is_dir: bool) -> String {
    if is_dir {
        return shell_icon::FILE_ICON_KEY_DIR.to_string();
    }
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let ext = match name.rsplit_once('.') {
        // 前导点（`.gitignore`）不算扩展名
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => ext.to_ascii_lowercase(),
        _ => return "noext".to_string(),
    };
    const SELF_ICON_EXTS: &[&str] = &["exe", "lnk", "msi", "url"];
    if SELF_ICON_EXTS.contains(&ext.as_str()) {
        format!("path:{}", path.to_ascii_lowercase())
    } else {
        format!("ext:{ext}")
    }
}

/// 进程内图标缓存：键 → 落盘 PNG 路径（`None` = 本会话已判定不可得，负缓存）。
///
/// 必要性：单次查询 30 条里常有十几条同键（同扩展名），无此缓存会逐条查磁盘；
/// 扩展进程常驻，缓存随进程生命周期存活（隐藏/重启宿主不影响其正确性）。
pub(crate) static ICON_CACHE: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 同步图标路径的**时间预算**（E1 修复，2026-09-19）：超过即停手，其余键交后台。
///
/// 依据：`A-IC-02` 的「首次 ≤ 40 ms」预算，而单键 Shell 抽取实测 6–25 ms（冷启峰值
/// 更高）—— 同步路径必须给 IPC 往返与结果构造留余量，故取 15 ms；配合 `path:` 键
/// **全部**下沉后台，同步实际只剩每查询 1–3 个扩展名键（实测 12.4–49.1 ms）。
pub(crate) const ICON_SYNC_BUDGET: Duration = Duration::from_millis(15);

/// 后台抽图并发度：`path:` 键（每程序自身图标）走后台，4 路足以把 30 键收敛到 ~0.3–0.8 s。
pub(crate) const ICON_WORKER_THREADS: usize = 4;

/// 后台补齐后的通知节流窗口：窗口内至多发一次 `items_changed`，避免 30 键逐个触发重拉。
pub(crate) const ICON_NOTIFY_THROTTLE: Duration = Duration::from_millis(200);

/// 本构建是否真的调 Shell 取图（2026-12-09：**测试构建关掉**）。
///
/// 起因：CI 的 windows-gnu runner 是非交互会话（Session 0，没有 Explorer shell），
/// `dd-ext-search` 的测试进程在那里稳定 `0xc0000005`——VEH 探针抓到 `SHGetFileInfoW`
/// 内部跳到 `MEM_FREE` 映像页（调用链 `icon_worker_loop → file_type_icon_png →
/// shfileinfo_generic_png`），且与镜像、测试线程数、我们自己的并发调用、整仓/单包
/// 调用现场全都无关（八轮 CI + 三次修复排除，见 `docs/file-search-icon-crash-2026-12-09.md`）。
///
/// 取舍：用例只断言**类别 glyph 回落**与纯函数（`icon_from_png` / `icon_cache_key_for` /
/// `IconBudget`），从不校验真实 Shell 图标的字节；真实取图依赖桌面会话，本来就无法在
/// Session 0 里被有意义地验证（真机走查 + `shell_icon` 的纯函数单测已覆盖）。故测试构建
/// 直接从 [`lookup_icon_png`] 入口返回 `None`（= 既有「图标不可得」负缓存语义，零退化），
/// 生产构建行为完全不变。
#[cfg(test)]
pub(crate) const SHELL_ICON_EXTRACTION_ENABLED: bool = false;
/// 见 [`SHELL_ICON_EXTRACTION_ENABLED`]（生产构建照常取图）。
#[cfg(not(test))]
pub(crate) const SHELL_ICON_EXTRACTION_ENABLED: bool = true;

/// 该缓存键是否**必须走后台**抽取（纯函数，单测锚点）。
///
/// `path:<真实路径>`（`.exe`/`.lnk`/`.msi`/`.url`）每键一次 Shell 抽取、**键数随结果条数
/// 线性增长**（30 条 → 冷缓存实测 191–704 ms）；而 `ext:` / `dir` / `noext` 键在同一次
/// 查询内大量复用（每查询仅 1–3 个新键）。故前者一律下沉后台：首屏先给类别 glyph，
/// 抽完落盘 + 进程内缓存后通知宿主重拉，替换为真实图标（协议零改动，走 §7.1）。
pub(crate) fn key_needs_background(key: &str) -> bool {
    key.starts_with("path:")
}

/// 同步图标预算：预算内允许一次「可能 6–25 ms」的同步抽取，余量耗尽即改投后台。
pub(crate) struct IconBudget {
    pub(crate) deadline: Instant,
}

impl IconBudget {
    pub(crate) fn new(limit: Duration) -> Self {
        Self {
            deadline: Instant::now() + limit,
        }
    }

    /// 是否还有余量做一次同步抽取。
    pub(crate) fn allows_extraction(&self) -> bool {
        Instant::now() < self.deadline
    }
}

/// 后台图标任务：`(缓存键, 取样路径)`。
pub(crate) type IconJob = (String, PathBuf);
/// 后台任务发送端。
pub(crate) type IconJobSender = mpsc::Sender<IconJob>;

/// 后台图标任务队列（惰性初始化：**首次**需要下沉时才起 worker 线程）。
pub(crate) static ICON_JOBS: LazyLock<Mutex<Option<IconJobSender>>> =
    LazyLock::new(|| Mutex::new(None));

/// 在飞键集合：同键不重复入队（一次查询 30 条里同键常见，宿主重拉还会再请求）。
pub(crate) static ICON_INFLIGHT: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// 上一次 `items_changed` 通知时刻（节流用；`None` = 尚未通知过）。
pub(crate) static ICON_LAST_NOTIFY: LazyLock<Mutex<Option<Instant>>> =
    LazyLock::new(|| Mutex::new(None));

/// 投递后台抽图任务（按键去重）；首次调用顺带启动 worker 线程。
pub(crate) fn enqueue_icon_job(key: String, sample: PathBuf) {
    {
        let mut inflight = match ICON_INFLIGHT.lock() {
            Ok(g) => g,
            Err(_) => return, // 锁中毒：放弃 = 本次回落 glyph（零退化）
        };
        if !inflight.insert(key.clone()) {
            return; // 已在飞：不重复入队
        }
    }
    // 首次入队时把节流计时起点前移：使「第一个键刚抽完」不会立刻触发一次重拉
    //（那时多数键还没好，重拉价值低）——首次通知自然落在 ~ICON_NOTIFY_THROTTLE 之后。
    if let Ok(mut last) = ICON_LAST_NOTIFY.lock() {
        if last.is_none() {
            *last = Some(Instant::now());
        }
    }
    let tx = {
        let mut guard = match ICON_JOBS.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_none() {
            let (tx, rx) = mpsc::channel::<IconJob>();
            let rx = Arc::new(Mutex::new(rx));
            for i in 0..ICON_WORKER_THREADS {
                let rx = Arc::clone(&rx);
                // 线程名便于真机排查（扩展进程常驻，worker 与主循环并存）
                let _ = std::thread::Builder::new()
                    .name(format!("dd-ext-icon-{i}"))
                    .spawn(move || icon_worker_loop(rx));
            }
            *guard = Some(tx);
        }
        guard.clone()
    };
    if let Some(tx) = tx {
        let _ = tx.send((key, sample)); // 通道关闭（进程退出中）→ 丢弃，无副作用
    }
}

/// worker 主循环：取任务 → 抽图（落盘 + 进程内缓存）→ 按节流通知宿主重拉。
///
/// 仅**取任务时**持 `rx` 锁（抽图期间不持锁），故多 worker 可真正并行。
pub(crate) fn icon_worker_loop(rx: Arc<Mutex<mpsc::Receiver<IconJob>>>) {
    loop {
        let job = match rx.lock() {
            Ok(g) => g.recv(),
            Err(_) => return, // 锁中毒：该 worker 退出，不影响主流程
        };
        let Ok((key, sample)) = job else {
            return; // 发送端已释放 → 进程退出中
        };
        let png = shell_icon::file_type_icon_png(&key, &sample, shell_icon::FILE_ICON_SIZE);
        if let Ok(mut cache) = ICON_CACHE.lock() {
            cache.insert(key.clone(), png.clone());
        }
        if let Ok(mut inflight) = ICON_INFLIGHT.lock() {
            inflight.remove(&key);
        }
        if png.is_some() {
            notify_icons_ready();
        }
    }
}

/// 按 [`ICON_NOTIFY_THROTTLE`] 节流地发 `items_changed`：宿主侧 `refresh.rs` 命中当前页
/// → 100 ms 合并窗口 → 重拉该页；重拉时图标已进进程内缓存 → 真实图标替换类别 glyph。
pub(crate) fn notify_icons_ready() {
    let now = Instant::now();
    let fire = {
        let mut last = match ICON_LAST_NOTIFY.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        match *last {
            Some(t) if now.duration_since(t) < ICON_NOTIFY_THROTTLE => false,
            _ => {
                *last = Some(now);
                true
            }
        }
    };
    if fire {
        crate::builtins::filesearch::runtime::notify_changed(Some(PAGE_ID.to_string()));
    }
}

/// 取该条目图标的 PNG 路径：进程内缓存 → （`path:` 键下沉后台 / 余量内同步抽取）。
/// 任一步失败或转为后台 → `None`（调用方回落类别 glyph，零退化）。
pub(crate) fn lookup_icon_png(entry: &FileEntry, budget: &IconBudget) -> Option<PathBuf> {
    if !SHELL_ICON_EXTRACTION_ENABLED {
        // 测试构建：不碰 Shell（见 `SHELL_ICON_EXTRACTION_ENABLED` 注释）。
        return None;
    }
    let path = entry.full_path();
    let key = icon_cache_key_for(&path, entry.is_dir);
    if let Some(cached) = ICON_CACHE.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return cached;
    }
    // E1：真实路径键一律下沉后台（首屏绝不为逐个 exe 抽图买单）；同步余量耗尽同理。
    if key_needs_background(&key) || !budget.allows_extraction() {
        enqueue_icon_job(key, PathBuf::from(&path));
        return None;
    }
    let png = shell_icon::file_type_icon_png(&key, Path::new(&path), shell_icon::FILE_ICON_SIZE);
    if let Ok(mut m) = ICON_CACHE.lock() {
        m.insert(key, png.clone());
    }
    png
}

/// 图标统一出口（纯函数，单测锚点）：有 PNG 路径 → `IconKind::Path`；
/// 否则回落类别 glyph `entry_glyph`（零退化）。
pub(crate) fn icon_from_png(png: Option<PathBuf>, entry: &FileEntry) -> Icon {
    match png.and_then(|p| p.to_str().map(|s| s.to_string())) {
        Some(value) => Icon {
            kind: IconKind::Path,
            value,
        },
        None => Icon {
            kind: IconKind::Glyph,
            value: entry_glyph(entry).to_string(),
        },
    }
}

/// 文件结果项图标：**真实 Shell 图标优先**，失败回落类别 glyph。
pub(crate) fn entry_icon(entry: &FileEntry, budget: &IconBudget) -> Icon {
    icon_from_png(lookup_icon_png(entry, budget), entry)
}
