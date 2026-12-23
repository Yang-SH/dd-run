use super::*;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "ddrun-index-t1-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("创建临时目录");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn mkdir(&self, rel: &str) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(&path).expect("创建临时子目录");
        path
    }

    fn touch(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("创建临时父目录");
        }
        std::fs::write(&path, bytes).expect("写入临时文件");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn known(home: &Path) -> KnownFolders {
    KnownFolders {
        desktop: home.join("Desktop"),
        documents: home.join("Documents"),
        downloads: home.join("Downloads"),
    }
}

fn pairs(items: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    items.to_vec()
}

fn base_config(roots: Vec<PathBuf>) -> Config {
    Config {
        roots,
        max_depth: DEFAULT_DEPTH,
        max_entries: DEFAULT_MAX_ENTRIES,
        refresh_minutes: DEFAULT_REFRESH_MINUTES,
        excludes: default_excludes(),
        disabled: false,
    }
}

fn scan_config(roots: Vec<PathBuf>) -> Config {
    base_config(roots)
}

fn build(cfg: &Config) -> Index {
    match build_index(cfg, &|| false) {
        BuildOutcome::Completed(index) => index,
        BuildOutcome::Cancelled => panic!("测试构建不应被取消"),
    }
}

fn entry_name(index: &Index, i: usize) -> &str {
    let start = index.info[i].name_start as usize;
    let rest = &index.display_names[start..];
    let end = rest.find('\n').expect("名称以换行结尾");
    &rest[..end]
}

fn entry_names(index: &Index) -> Vec<String> {
    (0..index.info.len())
        .map(|i| entry_name(index, i).to_string())
        .collect()
}

fn entry_dir(index: &Index, i: usize) -> &str {
    &index.dirs[index.info[i].dir_id as usize]
}

fn entry_is_dir(index: &Index, i: usize) -> bool {
    index.info[i].flags & 1 != 0
}

fn sample_index() -> Index {
    let tmp = TempDir::new();
    tmp.touch("a.txt", b"hello");
    tmp.touch("sub/b.txt", b"b");
    build(&scan_config(vec![tmp.path().to_path_buf()]))
}

fn search_index(names: &[&str]) -> Index {
    let hits = names
        .iter()
        .map(|name| LocalHit {
            name: (*name).to_string(),
            dir: r"C:\idx".to_string(),
            size: 0,
            modified: 0,
            is_dir: false,
        })
        .collect();
    index_from_hits(hits, false, 30_000)
}

fn hit_names(result: LocalSearch) -> Vec<String> {
    match result {
        LocalSearch::Ready { hits, .. } => hits.into_iter().map(|hit| hit.name).collect(),
        other => panic!("期望 Ready，实际为 {other:?}"),
    }
}

static STATE_TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

fn state_guard() -> std::sync::MutexGuard<'static, ()> {
    STATE_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn install_cell(cfg: Config, cached: Option<PathBuf>, state: State) {
    let (lock, _) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
    cell.cfg = Some(cfg);
    cell.cache_path = cached;
    cell.state = state;
    cell.building = false;
    cell.last_error = None;
    cell.last_attempt = None;
}

fn install_build<F>(build: F)
where
    F: Fn(&Config) -> BuildOutcome + Send + Sync + 'static,
{
    *TEST_BUILD.lock().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(build));
}

fn index_with(entries: usize, truncated: bool, incomplete: bool, roots_readable: usize) -> Index {
    let hits = (0..entries)
        .map(|i| LocalHit {
            name: format!("a{i}.txt"),
            dir: r"C:\idx".to_string(),
            size: 0,
            modified: 0,
            is_dir: false,
        })
        .collect();
    let mut index = index_from_hits(hits, truncated, 30_000);
    index.incomplete = incomplete;
    index.roots_readable = roots_readable;
    index
}

fn wait_until(predicate: impl Fn(&Cell) -> bool) -> bool {
    let (lock, cvar) = &*CELL;
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
    loop {
        if predicate(&cell) {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        let (next, wait) = cvar
            .wait_timeout(cell, deadline.saturating_duration_since(now))
            .unwrap_or_else(|error| error.into_inner());
        cell = next;
        if wait.timed_out() {
            return predicate(&cell);
        }
    }
}

type NotifierPages = Arc<Mutex<Vec<Option<String>>>>;

fn counting_notifier() -> (Arc<AtomicUsize>, NotifierPages) {
    let count = Arc::new(AtomicUsize::new(0));
    let pages = Arc::new(Mutex::new(Vec::new()));
    let count2 = Arc::clone(&count);
    let pages2 = Arc::clone(&pages);
    dd_ext::install_notifier(move |page| {
        count2.fetch_add(1, Ordering::SeqCst);
        pages2
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(page);
    });
    (count, pages)
}

fn load_bytes(bytes: &[u8], sig: u64) -> Option<Index> {
    load_cache_bytes(bytes, sig, unix_now(), 30_000)
}

fn set_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn set_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn set_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn refresh_checksum(bytes: &mut [u8]) {
    let sum = fnv1a64(&bytes[CACHE_HEADER_LEN..]);
    set_u64(bytes, 72, sum);
}

fn info_start(bytes: &[u8]) -> usize {
    let dirs_len = read_u64(bytes, 56).expect("dirs_len") as usize;
    let lower_len = read_u64(bytes, 40).expect("lower_len") as usize;
    let display_len = read_u64(bytes, 48).expect("display_len") as usize;
    CACHE_HEADER_LEN + dirs_len + lower_len + display_len
}

#[test]
fn config_defaults_when_env_unset() {
    let tmp = TempDir::new();
    let home = tmp.path();
    let known = known(home);
    let cfg = config_from_pairs(std::iter::empty(), home, &known);

    assert_eq!(
        cfg.roots,
        vec![
            known.desktop.clone(),
            known.documents.clone(),
            known.downloads.clone()
        ]
    );
    assert_eq!(cfg.max_depth, 4);
    assert_eq!(cfg.max_entries, 30_000);
    assert_eq!(cfg.refresh_minutes, 60);
    assert!(cfg.excludes.iter().any(|item| item == "node_modules"));
    assert!(!cfg.disabled);
}

#[test]
fn config_env_priority_dd_ext_over_ddrun() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);
    let cfg = config_from_pairs(
        pairs(&[("DD_EXT_CFG_INDEX_DEPTH", "8"), ("DDRUN_INDEX_DEPTH", "3")]),
        home,
        &known,
    );
    assert_eq!(cfg.max_depth, 8);
}

#[test]
fn config_invalid_values_fall_back_to_defaults() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);
    let cfg = config_from_pairs(
        pairs(&[
            ("DDRUN_INDEX_DEPTH", "abc"),
            ("DDRUN_INDEX_MAX_ENTRIES", "-1"),
            ("DDRUN_INDEX_REFRESH_MINUTES", ""),
        ]),
        home,
        &known,
    );
    assert_eq!(cfg.max_depth, 4);
    assert_eq!(cfg.max_entries, 30_000);
    assert_eq!(cfg.refresh_minutes, 60);
}

#[test]
fn config_clamps_depth_entries_refresh() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);

    let low = config_from_pairs(
        pairs(&[
            ("DDRUN_INDEX_DEPTH", "0"),
            ("DDRUN_INDEX_MAX_ENTRIES", "1"),
            ("DDRUN_INDEX_REFRESH_MINUTES", "0"),
        ]),
        home,
        &known,
    );
    assert_eq!(low.max_depth, 1);
    assert_eq!(low.max_entries, 1_000);
    assert_eq!(low.refresh_minutes, 5);

    let high = config_from_pairs(
        pairs(&[
            ("DDRUN_INDEX_DEPTH", "999"),
            ("DDRUN_INDEX_MAX_ENTRIES", "999999"),
            ("DDRUN_INDEX_REFRESH_MINUTES", "999999"),
        ]),
        home,
        &known,
    );
    assert_eq!(high.max_depth, 16);
    assert_eq!(high.max_entries, 200_000);
    assert_eq!(high.refresh_minutes, 10_080);
}

#[test]
fn config_exclude_default_none_and_semicolon_cap() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);

    let default = config_from_pairs(std::iter::empty(), home, &known);
    assert!(default.excludes.iter().any(|item| item == "node_modules"));
    assert!(default.excludes.iter().any(|item| item == ".git"));

    let none = config_from_pairs(pairs(&[("DDRUN_INDEX_EXCLUDE", "none")]), home, &known);
    assert!(none.excludes.is_empty());

    let list: String = (0..40)
        .map(|i| format!("dir{i}"))
        .collect::<Vec<_>>()
        .join(";");
    let list: &'static str = Box::leak(list.into_boxed_str());
    let capped = config_from_pairs(pairs(&[("DDRUN_INDEX_EXCLUDE", list)]), home, &known);
    assert_eq!(capped.excludes.len(), MAX_EXCLUDE_ITEMS);

    let long: &'static str = Box::leak("x".repeat(100).into_boxed_str());
    let truncated = config_from_pairs(pairs(&[("DDRUN_INDEX_EXCLUDE", long)]), home, &known);
    assert_eq!(truncated.excludes[0].chars().count(), MAX_EXCLUDE_CHARS);
}

#[test]
fn config_roots_tilde_expansion_and_semicolon() {
    let home = TempDir::new();
    let known = known(home.path());
    let cfg = config_from_pairs(
        pairs(&[("DDRUN_INDEX_ROOTS", "~/Docs;~/Work")]),
        home.path(),
        &known,
    );
    assert_eq!(
        cfg.roots,
        vec![home.path().join("Docs"), home.path().join("Work")]
    );
}

#[test]
fn config_roots_reject_unc_and_relative() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);
    let cfg = config_from_pairs(
        pairs(&[(
            "DDRUN_INDEX_ROOTS",
            r"\\server\share;..\x;\\?\UNC\server\share",
        )]),
        home,
        &known,
    );
    assert!(cfg.roots.is_empty());
}

#[test]
fn config_nested_roots_dedupe_and_skip_deeper() {
    let tmp = TempDir::new();
    let base = tmp.mkdir("base");
    let child = base.join("child");
    std::fs::create_dir_all(&child).expect("创建嵌套子目录");
    let roots = format!("{};{}", base.display(), child.display());
    let cfg = config_from_pairs(
        pairs(&[("DDRUN_INDEX_ROOTS", Box::leak(roots.into_boxed_str()))]),
        tmp.path(),
        &known(tmp.path()),
    );
    assert_eq!(cfg.roots.len(), 1);
    assert_eq!(cfg.roots[0], base);
}

#[test]
fn config_duplicate_roots_collapse() {
    let tmp = TempDir::new();
    let base = tmp.mkdir("base");
    let roots = format!("{};{}", base.display(), base.display());
    let cfg = config_from_pairs(
        pairs(&[("DDRUN_INDEX_ROOTS", Box::leak(roots.into_boxed_str()))]),
        tmp.path(),
        &known(tmp.path()),
    );
    assert_eq!(cfg.roots, vec![base]);
}

#[cfg(windows)]
#[test]
fn config_windows_root_case_insensitive_dedupe() {
    let tmp = TempDir::new();
    let base = tmp.mkdir("base");
    let upper = base.to_string_lossy().to_uppercase();
    let roots = format!("{};{}", base.display(), upper);
    let cfg = config_from_pairs(
        pairs(&[("DDRUN_INDEX_ROOTS", Box::leak(roots.into_boxed_str()))]),
        tmp.path(),
        &known(tmp.path()),
    );
    assert_eq!(cfg.roots.len(), 1);
}

#[test]
fn config_scope_sig_changes_on_roots_depth_max_excludes() {
    let tmp = TempDir::new();
    let a = tmp.mkdir("a");
    let b = tmp.mkdir("b");

    let base = base_config(vec![a.clone()]);
    let sig = scope_sig(&base);

    let mut with_second_root = base.clone();
    with_second_root.roots.push(b);
    assert_ne!(scope_sig(&with_second_root), sig);

    let mut deeper = base.clone();
    deeper.max_depth += 1;
    assert_ne!(scope_sig(&deeper), sig);

    let mut more_entries = base.clone();
    more_entries.max_entries += 1;
    assert_ne!(scope_sig(&more_entries), sig);

    let mut different_excludes = base.clone();
    different_excludes.excludes.push("custom".to_string());
    assert_ne!(scope_sig(&different_excludes), sig);

    let mut refresh_only = base.clone();
    refresh_only.refresh_minutes += 10;
    assert_eq!(scope_sig(&refresh_only), sig, "刷新周期不属于范围签名");
}

// ─── 索引范围（2026-12-08，宿主设置页「索引范围」）──────────────

#[test]
fn parse_scope_values() {
    assert_eq!(parse_scope(None), None, "未下发 = 旧语义");
    assert_eq!(parse_scope(Some("")), None);
    assert_eq!(parse_scope(Some("   ")), None);
    assert_eq!(parse_scope(Some("default")), Some(IndexScope::Default));
    assert_eq!(parse_scope(Some(" HOME ")), Some(IndexScope::Home));
    assert_eq!(parse_scope(Some("All_Fixed")), Some(IndexScope::AllFixed));
    assert_eq!(parse_scope(Some("custom")), Some(IndexScope::Custom));
    assert_eq!(parse_scope(Some("mft")), None, "未知值回落旧语义");
    assert_eq!(parse_scope(Some("legacy")), None, "legacy 不是可下发值");
}

#[test]
fn resolve_scope_default_home_all_fixed_custom_roots() {
    let tmp = TempDir::new();
    let home = tmp.mkdir("home");
    let known = known(&home);
    for path in [&known.desktop, &known.documents, &known.downloads] {
        std::fs::create_dir_all(path).expect("创建已知文件夹");
    }
    let drive = |_: &Path| None;
    let defaults = default_roots(&known, &drive);

    // Default / Legacy（无 ROOTS）= 桌面 / 文档 / 下载
    assert_eq!(
        resolve_scope_roots_with(Some(IndexScope::Default), None, &home, &known, &[], &drive),
        defaults
    );
    assert_eq!(
        resolve_scope_roots_with(None, None, &home, &known, &[], &drive),
        defaults
    );

    // Home = %USERPROFILE%
    assert_eq!(
        resolve_scope_roots_with(Some(IndexScope::Home), None, &home, &known, &[], &drive),
        vec![home.clone()]
    );
    // Home 为空 / 不存在 / 不可读 → 默认三根
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Home),
            None,
            Path::new(""),
            &known,
            &[],
            &drive
        ),
        defaults,
        "USERPROFILE 缺失"
    );
    let missing_home = tmp.path().join("missing-home");
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Home),
            None,
            &missing_home,
            &known,
            &[],
            &drive
        ),
        defaults,
        "用户目录不可读"
    );

    // AllFixed = 注入的固定盘；不可读盘被过滤
    let extra = tmp.mkdir("fixed-extra");
    let locked = tmp.path().join("fixed-locked");
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::AllFixed),
            None,
            &home,
            &known,
            &[locked.clone(), extra.clone()],
            &drive
        ),
        vec![extra.clone()],
        "锁盘不拖垮整份索引"
    );
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::AllFixed),
            None,
            &home,
            &known,
            &[locked],
            &drive
        ),
        defaults,
        "无可用固定盘回落默认"
    );

    // Custom = 注入绝对路径；按 root_key 排序（扫描顺序确定）
    let a = tmp.mkdir("a-dir");
    let z = tmp.mkdir("z-dir");
    let reversed = format!("{};{}", z.display(), a.display());
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some(&reversed),
            &home,
            &known,
            &[],
            &drive
        ),
        vec![a.clone(), z.clone()],
        "排序后与输入顺序无关"
    );
    // Custom 部分无效 → 只留有效根
    let mixed = format!("{};{}", tmp.path().join("typo").display(), a.display());
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some(&mixed),
            &home,
            &known,
            &[],
            &drive
        ),
        vec![a.clone()],
        "不存在路径被忽略"
    );
    // Custom 全是文件 / 全无效 / 空 → 默认
    let file = tmp.touch("plain.txt", b"x");
    let all_bad = format!("{};{}", tmp.path().join("typo").display(), file.display());
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some(&all_bad),
            &home,
            &known,
            &[],
            &drive
        ),
        defaults,
        "全部无效回落默认"
    );
    assert_eq!(
        resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some("  "),
            &home,
            &known,
            &[],
            &drive
        ),
        defaults,
        "空输入回落默认"
    );

    // Legacy 保持旧行为：不过滤存在性（既有 DDRUN_INDEX_ROOTS 语义）
    let ghost = tmp.path().join("ghost");
    assert_eq!(
        resolve_scope_roots_with(
            None,
            Some(&ghost.display().to_string()),
            &home,
            &known,
            &[],
            &drive
        ),
        vec![ghost],
        "旧路径不做 read_dir 过滤"
    );
}

#[test]
fn config_from_pairs_scope_precedence() {
    let tmp = TempDir::new();
    let known = known(tmp.path());

    // DD_EXT_CFG_INDEX_SCOPE 优先于 DDRUN_INDEX_SCOPE
    let cfg = config_from_pairs(
        pairs(&[
            ("DD_EXT_CFG_INDEX_SCOPE", "home"),
            ("DDRUN_INDEX_SCOPE", "default"),
        ]),
        tmp.path(),
        &known,
    );
    assert_eq!(cfg.roots, vec![tmp.path().to_path_buf()]);

    // 只给 DDRUN_INDEX_SCOPE（独立运行 / 手改环境）同样生效
    let cfg = config_from_pairs(pairs(&[("DDRUN_INDEX_SCOPE", "home")]), tmp.path(), &known);
    assert_eq!(cfg.roots, vec![tmp.path().to_path_buf()]);

    // 无 scope → Legacy：仍按 DDRUN_INDEX_ROOTS 解析
    let work = tmp.mkdir("work");
    let raw: &'static str = Box::leak(work.display().to_string().into_boxed_str());
    let cfg = config_from_pairs(pairs(&[("DDRUN_INDEX_ROOTS", raw)]), tmp.path(), &known);
    assert_eq!(cfg.roots, vec![work]);
}

#[test]
fn config_from_pairs_custom_scope_uses_custom_roots() {
    let tmp = TempDir::new();
    let known = known(tmp.path());
    let work = tmp.mkdir("work");
    let other = tmp.mkdir("other");
    let raw: &'static str = Box::leak(work.display().to_string().into_boxed_str());
    let ignored: &'static str = Box::leak(other.display().to_string().into_boxed_str());

    let cfg = config_from_pairs(
        pairs(&[
            ("DD_EXT_CFG_INDEX_SCOPE", "custom"),
            ("DD_EXT_CFG_INDEX_ROOTS", raw),
            ("DDRUN_INDEX_ROOTS", ignored),
        ]),
        tmp.path(),
        &known,
    );
    assert_eq!(
        cfg.roots,
        vec![work],
        "custom 优先于 DDRUN_INDEX_ROOTS（不比较 canonicalize）"
    );
}

#[test]
fn config_from_pairs_all_fixed_ignores_custom_roots() {
    let tmp = TempDir::new();
    let known = known(tmp.path());
    let custom = tmp.mkdir("work");
    let raw: &'static str = Box::leak(custom.display().to_string().into_boxed_str());

    let cfg = config_from_pairs(
        pairs(&[
            ("DD_EXT_CFG_INDEX_SCOPE", "all_fixed"),
            ("DD_EXT_CFG_INDEX_ROOTS", raw),
        ]),
        tmp.path(),
        &known,
    );
    assert!(
        !cfg.roots.contains(&custom),
        "固定盘档不读 INDEX_ROOTS（无固定盘时回落默认三根）"
    );
    assert!(cfg.excludes.iter().any(|e| e == "windows"));
    assert!(cfg.excludes.iter().any(|e| e == "program files (x86)"));
}

#[test]
fn custom_roots_are_deterministic_and_change_signature() {
    let tmp = TempDir::new();
    let home = tmp.path();
    let known = known(home);
    let drive = |_: &Path| None;
    let a = tmp.mkdir("alpha");
    let b = tmp.mkdir("beta");

    let forward = format!("{};{}", a.display(), b.display());
    let reverse = format!("{};{}", b.display(), a.display());
    let cfg_forward = Config {
        roots: resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some(&forward),
            home,
            &known,
            &[],
            &drive,
        ),
        ..base_config(Vec::new())
    };
    let cfg_reverse = Config {
        roots: resolve_scope_roots_with(
            Some(IndexScope::Custom),
            Some(&reverse),
            home,
            &known,
            &[],
            &drive,
        ),
        ..base_config(Vec::new())
    };
    assert_eq!(cfg_forward.roots, cfg_reverse.roots, "乱序输入归一");
    assert_eq!(
        scope_sig(&cfg_forward),
        scope_sig(&cfg_reverse),
        "同一根集合签名一致，缓存可复用"
    );

    // 根集合变化 → 签名变化（缓存不命中并重建）
    assert_ne!(
        scope_sig(&base_config(vec![a])),
        scope_sig(&base_config(vec![b])),
        "范围变化必须改变签名"
    );
}

#[test]
fn all_fixed_appends_system_excludes() {
    // 默认排除表 + 5 项系统目录
    let mut excludes = default_excludes();
    append_all_fixed_system_excludes(&mut excludes);
    assert_eq!(excludes.len(), DEFAULT_EXCLUDES.len() + 5);
    for name in ALL_FIXED_SYSTEM_EXCLUDES {
        assert!(excludes.contains(&name.to_string()), "缺 {name}");
    }

    // 幂等：已有同名项不重复
    let len = excludes.len();
    append_all_fixed_system_excludes(&mut excludes);
    assert_eq!(excludes.len(), len);

    // 用户项已满 32 项时系统目录仍追加（最终 37，用户项不被挤出）
    let mut full: Vec<String> = (0..MAX_EXCLUDE_ITEMS).map(|i| format!("dir{i}")).collect();
    append_all_fixed_system_excludes(&mut full);
    assert_eq!(full.len(), MAX_EXCLUDE_ITEMS + 5);
    assert!(full.iter().any(|e| e == "windows"));

    let home = TempDir::new();
    let known = known(home.path());
    // 配置层：AllFixed 追加；`none` 显式关闭不追加；其它档不追加
    let cfg = config_from_pairs(
        pairs(&[("DD_EXT_CFG_INDEX_SCOPE", "all_fixed")]),
        home.path(),
        &known,
    );
    assert!(cfg.excludes.iter().any(|e| e == "windows"));

    let cfg = config_from_pairs(
        pairs(&[
            ("DD_EXT_CFG_INDEX_SCOPE", "all_fixed"),
            ("DD_EXT_CFG_INDEX_EXCLUDE", "none"),
        ]),
        home.path(),
        &known,
    );
    assert!(cfg.excludes.is_empty(), "none = 不排除任何目录");

    let cfg = config_from_pairs(
        pairs(&[("DD_EXT_CFG_INDEX_SCOPE", "custom")]),
        home.path(),
        &known,
    );
    assert!(
        !cfg.excludes.iter().any(|e| e == "windows"),
        "系统目录排除只对 all_fixed 生效"
    );
}

#[cfg(windows)]
#[test]
fn fixed_drive_roots_smoke() {
    // Windows 一定有系统盘：枚举结果不能为空（历史缺陷：`X::\` 导致恒为空）。
    assert!(
        !fixed_drive_roots().is_empty(),
        "Windows 至少应枚举到系统盘，实际为空"
    );
    for root in fixed_drive_roots() {
        let text = root.to_string_lossy();
        assert_eq!(text.len(), 3, "盘符根形如 `C:\\`，实际 {text}");
        assert!(text.ends_with(":\\"));
        assert_eq!(
            real_drive_type(&root),
            Some(DRIVE_FIXED),
            "只枚举本地固定盘（不含网络盘 / 可移动盘 / 光驱）"
        );
    }
}

/// 回归：盘符根参数必须是 `X:\`，不能是 `X::\`（否则 GetDriveTypeW 恒返回 1）。
#[test]
fn drive_root_arg_normalizes_letter_roots() {
    assert_eq!(drive_root_arg(Path::new(r"C:\")), Some(r"C:\".to_string()));
    assert_eq!(drive_root_arg(Path::new("c:/")), Some(r"C:\".to_string()));
    assert_eq!(
        drive_root_arg(Path::new(r"C:\Users\tester")),
        Some(r"C:\".to_string())
    );
    assert_eq!(
        drive_root_arg(Path::new(r"\\?\C:\Users\tester")),
        Some(r"C:\".to_string())
    );
    assert_eq!(drive_root_arg(Path::new(r"\\server\share")), None);
    assert_eq!(drive_root_arg(Path::new("relative\\path")), None);
    assert_eq!(drive_root_arg(Path::new("")), None);
    assert_eq!(drive_root_arg(Path::new(r"1:\")), None, "盘符必须是字母");
}

#[test]
fn config_disable_flag_both_forms() {
    let home = Path::new(r"C:\Users\tester");
    let known = known(home);
    let plain = config_from_pairs(pairs(&[("DDRUN_DISABLE_LOCAL_INDEX", "1")]), home, &known);
    assert!(plain.disabled);

    let ext = config_from_pairs(pairs(&[("DD_EXT_CFG_INDEX_DISABLE", "1")]), home, &known);
    assert!(ext.disabled);

    let off = config_from_pairs(pairs(&[("DDRUN_DISABLE_LOCAL_INDEX", "0")]), home, &known);
    assert!(!off.disabled);
}

#[test]
fn config_local_root_rejects_remote_drive_type() {
    let absolute = std::env::temp_dir();
    assert!(is_local_root(&absolute, Some(3)));
    assert!(is_local_root(&absolute, None));
    assert!(!is_local_root(&absolute, Some(DRIVE_REMOTE)));
}

// ─── T2：扫描与数据模型 ──────────────────────────────────────

#[test]
fn scan_depth_semantics_includes_four_levels_only() {
    let tmp = TempDir::new();
    tmp.touch("a.txt", b"a");
    tmp.touch("d1/b.txt", b"b");
    tmp.touch("d1/d2/c.txt", b"c");
    tmp.touch("d1/d2/d3/d.txt", b"d");
    tmp.touch("d1/d2/d3/d4/e.txt", b"e");

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));
    let names = entry_names(&index);

    for expected in ["a.txt", "d1", "b.txt", "d2", "c.txt", "d3", "d.txt", "d4"] {
        assert!(names.iter().any(|name| name == expected), "缺少 {expected}");
    }
    assert!(
        !names.iter().any(|name| name == "e.txt"),
        "第 5 级（d4 的子项）不应收录"
    );
}

#[test]
fn scan_records_files_and_dirs_with_flags() {
    let tmp = TempDir::new();
    tmp.touch("file.txt", b"hello");
    tmp.mkdir("sub");

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));

    let file_index = (0..index.info.len())
        .find(|&i| entry_name(&index, i) == "file.txt")
        .expect("应收录文件");
    assert!(!entry_is_dir(&index, file_index));
    assert_eq!(index.info[file_index].size, 5);
    assert!(index.info[file_index].modified > 0);
    assert_eq!(Path::new(entry_dir(&index, file_index)), tmp.path());

    let dir_index = (0..index.info.len())
        .find(|&i| entry_name(&index, i) == "sub")
        .expect("应收录目录");
    assert!(entry_is_dir(&index, dir_index));
    assert_eq!(index.info[dir_index].size, 0);
}

#[test]
fn scan_skips_hidden_and_system() {
    let tmp = TempDir::new();
    tmp.touch("visible.txt", b"x");

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::SetFileAttributesW;

        for (name, attr) in [
            ("hidden.txt", FILE_ATTRIBUTE_HIDDEN),
            ("system.txt", FILE_ATTRIBUTE_SYSTEM),
        ] {
            let path = tmp.touch(name, b"x");
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: `wide` 以 NUL 结尾且在本调用期间有效。
            let ok = unsafe { SetFileAttributesW(wide.as_ptr(), attr) };
            assert_ne!(ok, 0, "设置 {name} 属性失败");
        }
    }
    #[cfg(not(windows))]
    {
        tmp.touch(".hidden", b"x");
    }

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));
    let names = entry_names(&index);
    assert!(names.iter().any(|name| name == "visible.txt"));
    assert!(!names.iter().any(|name| name == "hidden.txt"));
    assert!(!names.iter().any(|name| name == "system.txt"));
    assert!(!names.iter().any(|name| name == ".hidden"));
}

#[test]
fn scan_skips_excluded_dirs_case_insensitive() {
    let tmp = TempDir::new();
    tmp.mkdir("node_modules");
    tmp.mkdir("NODE_MODULES");
    tmp.mkdir("src");

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));
    let names = entry_names(&index);
    assert!(names.iter().any(|name| name == "src"));
    assert!(
        !names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("node_modules")),
        "排除目录不应收录"
    );
}

#[test]
fn scan_stops_at_max_entries_sets_truncated() {
    let tmp = TempDir::new();
    for i in 0..20 {
        tmp.touch(&format!("f{i:02}.txt"), b"x");
    }
    let mut cfg = scan_config(vec![tmp.path().to_path_buf()]);
    cfg.max_entries = 10;

    let index = build(&cfg);
    assert_eq!(index.info.len(), 10);
    assert!(index.truncated);
    assert_eq!(index.max_entries, 10);
}

#[test]
fn scan_unreadable_root_marks_incomplete_and_continues() {
    let tmp = TempDir::new();
    let bad = tmp.touch("not_a_dir", b"x");
    let good = tmp.mkdir("good");
    tmp.touch("good/inside.txt", b"i");

    let index = build(&scan_config(vec![bad, good]));
    assert!(index.incomplete);
    assert_eq!(index.roots_readable, 1);
    assert!(index.unreadable >= 1);
    assert!(entry_names(&index).iter().any(|name| name == "inside.txt"));
}

#[cfg(unix)]
#[test]
fn scan_unreadable_subdir_counts_and_continues() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::new();
    let locked = tmp.mkdir("locked");
    tmp.touch("locked/x.txt", b"x");
    tmp.touch("visible.txt", b"v");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("设置权限");

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));

    let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755));
    if index.unreadable == 0 {
        // 以 root 运行时权限位不生效，跳过该断言。
        return;
    }
    assert!(entry_names(&index).iter().any(|name| name == "visible.txt"));
}

#[test]
fn scan_skips_dir_reparse_predicate() {
    assert!(skip_dir_reparse(true, true));
    assert!(!skip_dir_reparse(true, false));
    assert!(!skip_dir_reparse(false, true));
}

#[test]
fn scan_cancel_callback_stops_build() {
    let tmp = TempDir::new();
    tmp.touch("a.txt", b"a");
    let outcome = build_index(&scan_config(vec![tmp.path().to_path_buf()]), &|| true);
    assert!(matches!(outcome, BuildOutcome::Cancelled));
}

#[test]
fn scan_orders_children_deterministically() {
    let tmp = TempDir::new();
    tmp.touch("B.txt", b"b");
    tmp.touch("a.txt", b"a");
    tmp.mkdir("ZDir");

    let cfg = scan_config(vec![tmp.path().to_path_buf()]);
    let first = entry_names(&build(&cfg));
    let second = entry_names(&build(&cfg));
    assert_eq!(first, second);
}

#[test]
fn entry_info_is_32_bytes() {
    assert_eq!(std::mem::size_of::<EntryInfo>(), 32);
}

#[test]
fn scan_skips_non_utf8_and_control_names() {
    // 非 UTF-8 名称由 build_index 的 `name_os.to_str()` 直接跳过；
    // 这里锁定名称合法性的控制字符/空名规则。
    assert!(valid_name("ok.txt"));
    assert!(!valid_name(""));
    assert!(!valid_name("bad\nname"));
    assert!(!valid_name("bad\u{0}name"));
    assert!(!valid_name("bad\u{1}name"));
}

#[test]
fn index_from_hits_builds_layout() {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    let index = index_from_hits(
        vec![
            LocalHit {
                name: "A.txt".into(),
                dir: dir.clone(),
                size: 1,
                modified: 2,
                is_dir: false,
            },
            LocalHit {
                name: "b.txt".into(),
                dir: dir.clone(),
                size: 0,
                modified: 0,
                is_dir: true,
            },
        ],
        true,
        30_000,
    );

    assert_eq!(entry_names(&index), vec!["A.txt", "b.txt"]);
    assert_eq!(index.dirs.len(), 1, "同目录应共享 dir_id");
    assert!(entry_is_dir(&index, 1));
    assert!(index.truncated);
    assert_eq!(index.max_entries, 30_000);
}

#[test]
fn scan_shares_parent_dir_entries() {
    let tmp = TempDir::new();
    tmp.touch("one.txt", b"1");
    tmp.touch("two.txt", b"2");

    let index = build(&scan_config(vec![tmp.path().to_path_buf()]));
    assert_eq!(index.dirs.len(), 1, "同一父目录只存一次");
}

// ─── T3：缓存格式与校验 ──────────────────────────────────────

#[test]
fn cache_path_layout() {
    let base = std::env::temp_dir();
    assert_eq!(
        cache_path(&base),
        base.join("dd-run")
            .join("cache")
            .join("file-index")
            .join("index.bin")
    );
}

#[test]
fn cache_roundtrip_preserves_all_fields() {
    let tmp = TempDir::new();
    let index = sample_index();
    let path = tmp.path().join("cache").join("index.bin");

    save_cache(&path, &index).expect("保存缓存");
    let loaded =
        load_cache(&path, index.scope_sig, unix_now(), index.max_entries).expect("加载缓存");

    assert_eq!(loaded.lower_names, index.lower_names);
    assert_eq!(loaded.display_names, index.display_names);
    assert_eq!(loaded.dirs, index.dirs);
    assert_eq!(loaded.built_at, index.built_at);
    assert_eq!(loaded.scope_sig, index.scope_sig);
    assert_eq!(loaded.truncated, index.truncated);
    assert_eq!(loaded.max_entries, index.max_entries);
    assert_eq!(loaded.info.len(), index.info.len());

    for (saved, loaded) in index.info.iter().zip(loaded.info.iter()) {
        assert_eq!(saved.size, loaded.size);
        assert_eq!(saved.modified, loaded.modified);
        assert_eq!(saved.lower_start, loaded.lower_start);
        assert_eq!(saved.name_start, loaded.name_start);
        assert_eq!(saved.dir_id, loaded.dir_id);
        assert_eq!(saved.char_len, loaded.char_len);
        assert_eq!(saved.flags, loaded.flags);
    }
}

#[test]
fn cache_loads_empty_index() {
    let tmp = TempDir::new();
    tmp.mkdir("empty");
    let index = build(&scan_config(vec![tmp.path().join("empty")]));
    assert!(index.info.is_empty());

    let path = tmp.path().join("cache").join("index.bin");
    save_cache(&path, &index).expect("保存空索引");
    let loaded =
        load_cache(&path, index.scope_sig, unix_now(), index.max_entries).expect("加载空索引");
    assert!(loaded.info.is_empty());
    assert!(loaded.lower_names.is_empty());
    assert!(loaded.display_names.is_empty());
}

#[test]
fn cache_rejects_bad_magic_and_version() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut bad_magic = encode_cache(&index).expect("编码");
    bad_magic[0] = b'X';
    assert!(load_bytes(&bad_magic, sig).is_none());

    let mut bad_version = encode_cache(&index).expect("编码");
    set_u32(&mut bad_version, 8, CACHE_VERSION + 1);
    assert!(load_bytes(&bad_version, sig).is_none());
}

#[test]
fn cache_rejects_size_identity_mismatch() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut truncated = encode_cache(&index).expect("编码");
    truncated.pop();
    assert!(load_bytes(&truncated, sig).is_none());

    let mut extended = encode_cache(&index).expect("编码");
    extended.push(0);
    assert!(load_bytes(&extended, sig).is_none());
}

#[test]
fn cache_rejects_info_len_and_offset_bounds() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut bad_info_len = encode_cache(&index).expect("编码");
    let info_len = read_u64(&bad_info_len, 64).expect("info_len");
    set_u64(&mut bad_info_len, 64, info_len + ENTRY_INFO_BYTES as u64);
    bad_info_len.extend_from_slice(&[0u8; ENTRY_INFO_BYTES]);
    refresh_checksum(&mut bad_info_len);
    assert!(load_bytes(&bad_info_len, sig).is_none());

    let mut bad_offset = encode_cache(&index).expect("编码");
    let start = info_start(&bad_offset) + 16; // 首条 lower_start
    set_u32(&mut bad_offset, start, 1);
    refresh_checksum(&mut bad_offset);
    assert!(
        load_bytes(&bad_offset, sig).is_none(),
        "首个 lower_start 必须为 0"
    );

    let mut bad_name_start = encode_cache(&index).expect("编码");
    let start = info_start(&bad_name_start) + 20; // 首条 name_start
    set_u32(&mut bad_name_start, start, u32::MAX);
    refresh_checksum(&mut bad_name_start);
    assert!(
        load_bytes(&bad_name_start, sig).is_none(),
        "name_start 越界必须拒绝"
    );
}

#[test]
fn cache_rejects_checksum_and_unknown_flags() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut bad_checksum = encode_cache(&index).expect("编码");
    let last = bad_checksum.len() - 1;
    bad_checksum[last] ^= 0xff;
    assert!(load_bytes(&bad_checksum, sig).is_none());

    let mut bad_flags = encode_cache(&index).expect("编码");
    set_u32(&mut bad_flags, 12, 2);
    assert!(load_bytes(&bad_flags, sig).is_none());
}

#[test]
fn cache_rejects_invalid_utf8_and_char_len() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut bad_utf8 = encode_cache(&index).expect("编码");
    let lower_start = CACHE_HEADER_LEN + read_u64(&bad_utf8, 56).expect("dirs_len") as usize;
    bad_utf8[lower_start] = 0xff;
    refresh_checksum(&mut bad_utf8);
    assert!(load_bytes(&bad_utf8, sig).is_none());

    let mut bad_char_len = encode_cache(&index).expect("编码");
    let start = info_start(&bad_char_len);
    let char_len = read_u16(&bad_char_len, start + 28).expect("char_len");
    set_u16(&mut bad_char_len, start + 28, char_len + 1);
    refresh_checksum(&mut bad_char_len);
    assert!(load_bytes(&bad_char_len, sig).is_none());
}

#[test]
fn cache_rejects_scope_mismatch_and_future_built_at() {
    let index = sample_index();
    let bytes = encode_cache(&index).expect("编码");

    assert!(load_cache_bytes(&bytes, index.scope_sig + 1, unix_now(), 30_000).is_none());

    let mut future = encode_cache(&index).expect("编码");
    set_u64(&mut future, 16, unix_now() + 301);
    assert!(load_bytes(&future, index.scope_sig).is_none());
}

#[test]
fn cache_rejects_oversized_declared_lengths() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut huge_lower = encode_cache(&index).expect("编码");
    set_u64(&mut huge_lower, 40, MAX_CACHE_BYTES + 1);
    assert!(load_bytes(&huge_lower, sig).is_none());

    let mut huge_info = encode_cache(&index).expect("编码");
    set_u64(&mut huge_info, 64, MAX_CACHE_BYTES + 1);
    assert!(load_bytes(&huge_info, sig).is_none());
}

#[test]
fn cache_atomic_write_and_stale_tmp_cleanup() {
    let tmp = TempDir::new();
    let index = sample_index();
    let cache_dir = tmp.mkdir("cache");
    let path = cache_dir.join("index.bin");

    let old = cache_dir.join(format!("{CACHE_TMP_PREFIX}old"));
    std::fs::write(&old, b"old").expect("写旧临时文件");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&old)
        .expect("打开旧临时文件");
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    file.set_times(std::fs::FileTimes::new().set_modified(when))
        .expect("设置旧临时文件时间");
    drop(file);

    let fresh = cache_dir.join(format!("{CACHE_TMP_PREFIX}fresh"));
    std::fs::write(&fresh, b"fresh").expect("写新临时文件");

    save_cache(&path, &index).expect("保存缓存");
    assert!(path.is_file());
    assert!(!old.exists(), "超过 1 小时的临时文件应被清理");
    assert!(fresh.exists(), "新鲜临时文件不应被删除");
}

#[test]
fn cache_write_failure_keeps_target() {
    let tmp = TempDir::new();
    let index = sample_index();
    let blocker = tmp.touch("blocker", b"x");
    let path = blocker.join("index.bin");

    assert!(save_cache(&path, &index).is_err());
    assert!(blocker.is_file(), "失败写入不应破坏原有文件");
}

// ─── T4：搜索候选筛选与便宜预排 ──────────────────────────────

#[test]
fn search_exact_prefix_word_and_contains_inputs() {
    let index = search_index(&["report", "report.txt", "my-report.txt", "xreportx"]);
    let hits = hit_names(search_in(&index, "report"));
    assert_eq!(hits.len(), 4, "精确/前缀/词首/包含四类都应命中");
}

#[test]
fn search_is_case_insensitive() {
    let index = search_index(&["Report.TXT"]);
    assert_eq!(hit_names(search_in(&index, "REPORT")), vec!["Report.TXT"]);
}

#[test]
fn search_chinese_substring_and_mixed() {
    let index = search_index(&["会议纪要.md", "report-报告.txt", "other.txt"]);

    assert_eq!(hit_names(search_in(&index, "纪要")), vec!["会议纪要.md"]);
    assert_eq!(
        hit_names(search_in(&index, "报告")),
        vec!["report-报告.txt"]
    );
    assert_eq!(
        hit_names(search_in(&index, "report 报告")),
        vec!["report-报告.txt"],
        "多词为 AND"
    );
}

#[test]
fn search_unicode_lowercase_expansion() {
    let index = search_index(&["İstanbul.txt"]);
    assert_eq!(
        hit_names(search_in(&index, "İstanbul")),
        vec!["İstanbul.txt"]
    );
}

#[test]
fn search_multi_token_and_dedup_cap8() {
    let index = search_index(&["alpha beta gamma delta epsilon zeta eta theta iota"]);

    assert_eq!(
        hit_names(search_in(&index, "beta alpha gamma")),
        vec!["alpha beta gamma delta epsilon zeta eta theta iota"],
        "多词顺序无关"
    );
    assert_eq!(
        hit_names(search_in(&index, "alpha alpha beta")),
        vec!["alpha beta gamma delta epsilon zeta eta theta iota"],
        "重复词去重"
    );
    assert_eq!(
        hit_names(search_in(
            &index,
            "alpha beta gamma delta epsilon zeta eta theta iota"
        )),
        vec!["alpha beta gamma delta epsilon zeta eta theta iota"],
        "第 9 个 token 被截断，仍应命中"
    );
}

#[test]
fn search_each_entry_once_and_no_cross_name() {
    let index = search_index(&["aa.txt", "b.txt"]);

    assert_eq!(
        hit_names(search_in(&index, "a")).len(),
        1,
        "同一名称多次命中只返回一次"
    );
    assert!(
        hit_names(search_in(&index, "ab")).is_empty(),
        "token 不应跨名称拼接"
    );
}

#[test]
fn search_empty_blank_and_quotes_returns_no_hits() {
    let index = search_index(&["a.txt"]);
    for query in ["", "   ", "\"\""] {
        assert!(
            hit_names(search_in(&index, query)).is_empty(),
            "查询 {query:?}"
        );
    }
}

#[test]
fn search_candidate_limit_truncation_deterministic() {
    let names: Vec<String> = (0..3_100).map(|i| format!("hit{i:04}.txt")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let index = search_index(&refs);

    let first = hit_names(search_candidates(&index, "hit", 3_000));
    let second = hit_names(search_candidates(&index, "hit", 3_000));
    assert_eq!(first.len(), 3_000);
    assert_eq!(first, second, "候选截断必须确定性");
}

#[test]
fn search_candidate_limit_zero_and_one() {
    let index = search_index(&["alpha.txt", "beta.txt"]);

    assert!(hit_names(search_candidates(&index, "a", 0)).is_empty());
    let one = hit_names(search_candidates(&index, "a", 1));
    assert_eq!(one, vec!["alpha.txt"]);
}

#[test]
fn search_query_truncated_to_256_chars() {
    let long_name = format!("{}.txt", "a".repeat(300));
    let index = search_index(&[&long_name]);
    let hits = hit_names(search_in(&index, &"a".repeat(300)));
    assert_eq!(hits.len(), 1, "超长查询截断后仍应命中");
}

#[test]
fn search_cheap_rank_orders_prefix_before_contains() {
    let index = search_index(&["xreport.txt", "report.txt"]);
    let one = hit_names(search_candidates(&index, "report", 1));
    assert_eq!(one, vec!["report.txt"], "前缀命中应排在包含命中之前");
}

#[test]
fn status_of_reports_ready_truncated() {
    let normal = search_index(&["a.txt"]);
    assert_eq!(status_of(&normal), LocalStatus::Ready);

    let truncated = index_from_hits(Vec::new(), true, 30_000);
    assert_eq!(status_of(&truncated), LocalStatus::ReadyTruncated);
}

// ─── T5：状态机、生命周期、并发与通知 ────────────────────────

#[test]
fn state_disabled_never_builds() {
    let _guard = state_guard();
    reset_for_test();
    let mut cfg = scan_config(Vec::new());
    cfg.disabled = true;
    install_cell(cfg, None, State::Deferred);

    let count = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::clone(&count);
    install_build(move |_| {
        count2.fetch_add(1, Ordering::SeqCst);
        BuildOutcome::Completed(index_with(1, false, false, 1))
    });

    assert!(matches!(search("a"), LocalSearch::Disabled));
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(status(), LocalStatus::Disabled);
}

#[test]
fn state_no_roots_failed() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);
    let (count, pages) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(0, false, true, 0)));

    let _ = search("a");
    // 等待通知与 building 清理都完成，避免在线程发出通知前读取计数。
    assert!(wait_until(
        |cell| matches!(&cell.state, State::Failed) && !cell.building
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(
        pages.lock().unwrap_or_else(|error| error.into_inner())[0].as_deref(),
        Some("files.results")
    );
}

#[test]
fn state_cache_hit_ready() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(
        cfg,
        None,
        State::Ready(Arc::new(index_with(1, false, false, 1))),
    );

    let count = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::clone(&count);
    install_build(move |_| {
        count2.fetch_add(1, Ordering::SeqCst);
        BuildOutcome::Completed(index_with(1, false, false, 1))
    });

    assert_eq!(hit_names(search("a0")), vec!["a0.txt"]);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(status(), LocalStatus::Ready);
}

#[test]
fn state_expired_keeps_ready_and_rebuilds() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    let old = Arc::new(index_with(1, false, false, 1));
    install_cell(cfg, None, State::Ready(Arc::clone(&old)));
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_error = Some("expired".into());
    }
    install_build(|_| {
        std::thread::sleep(Duration::from_millis(100));
        BuildOutcome::Completed(index_with(2, false, false, 1))
    });

    assert_eq!(hit_names(search("a0")), vec!["a0.txt"]);
    assert!(wait_until(|cell| {
        matches!(&cell.state, State::Ready(index) if index.info.len() == 2) && !cell.building
    }));
}

#[test]
fn state_rebuild_failure_keeps_old_ready() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    let old = Arc::new(index_with(1, false, false, 1));
    install_cell(cfg, None, State::Ready(Arc::clone(&old)));
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_error = Some("stale".into());
    }
    let (count, _) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(0, false, true, 0)));

    let _ = search("a0");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(index) if Arc::ptr_eq(index, &old))
    }));
    assert_eq!(count.load(Ordering::SeqCst), 0, "保留旧索引时不通知");
}

#[test]
fn state_incomplete_root_no_cache_write() {
    let _guard = state_guard();
    reset_for_test();
    let tmp = TempDir::new();
    let cache = tmp.path().join("cache").join("index.bin");
    let cfg = scan_config(Vec::new());
    install_cell(cfg, Some(cache.clone()), State::Deferred);
    let (count, _) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(0, false, true, 1)));

    let _ = search("a");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert!(!cache.exists(), "不完整索引不写缓存");
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_incomplete_with_old_index_keeps_old() {
    let _guard = state_guard();
    reset_for_test();
    let tmp = TempDir::new();
    let cache = tmp.path().join("cache").join("index.bin");
    let cfg = scan_config(Vec::new());
    let old = Arc::new(index_with(1, false, false, 1));
    install_cell(cfg, Some(cache.clone()), State::Ready(Arc::clone(&old)));
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_error = Some("stale".into());
    }
    let (count, _) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(0, false, true, 1)));

    let _ = search("a0");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(index) if Arc::ptr_eq(index, &old))
    }));
    assert!(!cache.exists(), "保留旧索引时不写新缓存");
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn state_notifies_once_on_build_complete() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);
    let (count, pages) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(1, false, false, 1)));

    let _ = search("a0");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(
        pages.lock().unwrap_or_else(|error| error.into_inner())[0].as_deref(),
        Some("files.results")
    );
}

#[test]
fn state_cache_hit_notifies_page_once() {
    let _guard = state_guard();
    reset_for_test();
    let tmp = TempDir::new();
    let cache = tmp.path().join("cache").join("index.bin");
    let cfg = scan_config(vec![tmp.path().to_path_buf()]);
    let mut cached = index_from_hits(
        vec![LocalHit {
            name: "cached.txt".into(),
            dir: tmp.path().to_string_lossy().into_owned(),
            size: 0,
            modified: 0,
            is_dir: false,
        }],
        false,
        30_000,
    );
    cached.scope_sig = scope_sig(&cfg);
    save_cache(&cache, &cached).expect("预置缓存");
    let (count, pages) = counting_notifier();

    load_or_start(cfg, Some(cache), false);

    {
        let (lock, _) = &*CELL;
        let cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        assert!(
            matches!(&cell.state, State::Ready(index) if index.info.len() == 1),
            "缓存命中应直接进入 Ready"
        );
    }
    assert_eq!(
        count.load(Ordering::SeqCst),
        1,
        "缓存命中应通知一次，避免边车回收后页面停在骨架"
    );
    assert_eq!(
        pages.lock().unwrap_or_else(|error| error.into_inner())[0].as_deref(),
        Some("files.results")
    );
}

#[test]
fn state_notifies_once_on_build_failure() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);
    let (count, _) = counting_notifier();
    install_build(|_| BuildOutcome::Completed(index_with(0, false, true, 0)));

    let _ = search("a");
    // 等待通知与 building 清理都完成，避免在线程发出通知前读取计数。
    assert!(wait_until(
        |cell| matches!(&cell.state, State::Failed) && !cell.building
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_notifies_once_on_cancel() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);
    let (count, _) = counting_notifier();
    install_build(|_| BuildOutcome::Cancelled);

    let _ = search("a");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Deferred)
    }));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_panic_guard_recovers_no_old() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);
    let (count, _) = counting_notifier();
    install_build(|_| -> BuildOutcome { panic!("boom") });

    let _ = search("a");
    // 等待通知与 building 清理都完成，避免在线程发出通知前读取计数。
    assert!(wait_until(
        |cell| matches!(&cell.state, State::Failed) && !cell.building
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_panic_guard_recovers_with_old() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    let old = Arc::new(index_with(1, false, false, 1));
    install_cell(cfg, None, State::Ready(Arc::clone(&old)));
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_error = Some("stale".into());
    }
    let (count, _) = counting_notifier();
    install_build(|_| -> BuildOutcome { panic!("boom") });

    let _ = search("a0");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(index) if Arc::ptr_eq(index, &old))
    }));
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn state_loading_with_old_index_serves_old() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    let old = Arc::new(index_with(1, false, false, 1));
    install_cell(cfg, None, State::Ready(Arc::clone(&old)));
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.building = true;
    }

    assert_eq!(hit_names(search("a0")), vec!["a0.txt"]);
    assert_eq!(status(), LocalStatus::Ready);
}

#[test]
fn state_search_waits_at_most_250ms_then_building() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Loading);
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.building = true;
    }

    let started = Instant::now();
    assert!(matches!(search("a"), LocalSearch::Building));
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn state_ensure_started_single_builder() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Deferred);

    let count = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::clone(&count);
    install_build(move |_| {
        count2.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        BuildOutcome::Completed(index_with(1, false, false, 1))
    });

    let handles: Vec<_> = (0..4)
        .map(|_| {
            std::thread::spawn(|| {
                let (lock, _) = &*CELL;
                let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
                ensure_started(&mut cell);
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("并发 ensure_started 线程");
    }

    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_retry_after_60s() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(cfg, None, State::Failed);
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_attempt = Some(Instant::now());
    }
    let count = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::clone(&count);
    install_build(move |_| {
        count2.fetch_add(1, Ordering::SeqCst);
        BuildOutcome::Completed(index_with(1, false, false, 1))
    });

    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        assert_eq!(ensure_started(&mut cell), StartOutcome::NotStarted);
    }
    assert_eq!(count.load(Ordering::SeqCst), 0);

    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|error| error.into_inner());
        cell.last_attempt = Some(Instant::now() - Duration::from_secs(61));
        assert_eq!(ensure_started(&mut cell), StartOutcome::Started);
    }
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn state_status_ready_truncated() {
    let _guard = state_guard();
    reset_for_test();
    let cfg = scan_config(Vec::new());
    install_cell(
        cfg,
        None,
        State::Ready(Arc::new(index_with(1, true, false, 1))),
    );
    assert_eq!(status(), LocalStatus::ReadyTruncated);
}

#[test]
fn state_warm_start_with_reaches_ready() {
    let _guard = state_guard();
    let cfg = scan_config(Vec::new());
    warm_start_with(
        cfg,
        None,
        Box::new(|_| BuildOutcome::Completed(index_with(1, false, false, 1))),
    );
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert_eq!(status(), LocalStatus::Ready);
}

// ─── T6：边界闭合补测 ──────────────────────────────────────

#[test]
fn cache_expired_handles_clock_rollback() {
    let now = 10_000u64;
    assert!(!cache_expired(now + 100, now, 60), "未来时间视为未过期");
    assert!(!cache_expired(now - 3_599, now, 60));
    assert!(cache_expired(now - 3_600, now, 60));
    assert!(cache_expired(0, now, 60));
}

#[test]
fn cache_rejects_reserved_and_dir_id() {
    let index = sample_index();
    let sig = index.scope_sig;

    let mut reserved = encode_cache(&index).expect("编码");
    reserved[80] = 1;
    assert!(load_bytes(&reserved, sig).is_none(), "保留区必须全 0");

    let mut bad_dir = encode_cache(&index).expect("编码");
    let start = info_start(&bad_dir) + 24; // 首条 dir_id
    set_u32(&mut bad_dir, start, u32::MAX);
    refresh_checksum(&mut bad_dir);
    assert!(load_bytes(&bad_dir, sig).is_none(), "dir_id 越界必须拒绝");
}

#[test]
fn cache_rejects_name_without_newline() {
    let index = sample_index();
    let sig = index.scope_sig;
    let mut bytes = encode_cache(&index).expect("编码");

    let dirs_len = read_u64(&bytes, 56).expect("dirs_len") as usize;
    let lower_len = read_u64(&bytes, 40).expect("lower_len") as usize;
    let display_len = read_u64(&bytes, 48).expect("display_len") as usize;
    let display_end = CACHE_HEADER_LEN + dirs_len + lower_len + display_len;
    assert_eq!(bytes[display_end - 1], b'\n');
    bytes[display_end - 1] = b'x';
    refresh_checksum(&mut bytes);

    assert!(load_bytes(&bytes, sig).is_none(), "名称区段必须以换行结尾");
}

#[test]
fn search_double_quotes_and_single_quotes() {
    let index = search_index(&["report file.txt", "it's.txt"]);

    assert_eq!(
        hit_names(search_in(&index, "\"report\" file")),
        vec!["report file.txt"],
        "双引号移除后按普通多词处理"
    );
    assert_eq!(
        hit_names(search_in(&index, "it's")),
        vec!["it's.txt"],
        "单引号保留为普通字符"
    );
}

#[test]
fn search_thirty_thousand_all_hit_truncates() {
    let names: Vec<String> = (0..30_000).map(|i| format!("hit{i:05}.txt")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let index = search_index(&refs);

    let hits = hit_names(search_candidates(&index, "hit", CANDIDATE_LIMIT));
    assert_eq!(hits.len(), CANDIDATE_LIMIT);
}

// ─── 回归：扫描顺序、上限边界、根嵌套与缓存复用 ──────────────

#[test]
fn nested_root_slash_and_drive_key_detection() {
    assert!(is_under("/tmp", "/"), "Unix 根 '/' 的后代应识别为嵌套");
    assert!(is_under("c:\\a\\b", "c:"));
    assert!(is_under("c:\\a\\b", "c:\\a"));
    assert!(!is_under("c:\\ab", "c:\\a"), "同前缀不同目录不应视为嵌套");
    assert!(!is_under("/tmp", "/tmp"));
}

#[test]
fn scan_roots_follow_config_order() {
    let tmp = TempDir::new();
    let first = tmp.mkdir("first");
    let second = tmp.mkdir("second");
    tmp.touch("first/a.txt", b"a");
    tmp.touch("second/b.txt", b"b");
    let mut cfg = scan_config(vec![first, second]);
    cfg.max_entries = 1;

    let index = build(&cfg);
    assert_eq!(
        entry_names(&index),
        vec!["a.txt"],
        "达到上限时应保留配置中靠前的根"
    );
    assert!(index.truncated);
}

#[test]
fn scan_last_child_reaching_limit_marks_truncated() {
    let tmp = TempDir::new();
    tmp.touch("a.txt", b"a");
    tmp.mkdir("zempty");
    let mut cfg = scan_config(vec![tmp.path().to_path_buf()]);
    cfg.max_entries = 2;

    let index = build(&cfg);
    assert_eq!(index.info.len(), 2);
    assert_eq!(entry_names(&index), vec!["a.txt", "zempty"]);
    assert!(index.truncated, "最后一个子项恰好到顶也应标记截断");
}

#[test]
fn state_deferred_loads_cache_without_scanning() {
    let _guard = state_guard();
    reset_for_test();
    let tmp = TempDir::new();
    let cache = tmp.path().join("cache").join("index.bin");
    let cfg = scan_config(Vec::new());
    let mut cached = index_from_hits(
        vec![LocalHit {
            name: "cached.txt".into(),
            dir: tmp.path().to_string_lossy().into_owned(),
            size: 0,
            modified: 0,
            is_dir: false,
        }],
        false,
        30_000,
    );
    cached.scope_sig = scope_sig(&cfg);
    save_cache(&cache, &cached).expect("预置缓存");
    install_cell(cfg, Some(cache), State::Deferred);
    let build_count = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::clone(&build_count);
    install_build(move |_| {
        count2.fetch_add(1, Ordering::SeqCst);
        BuildOutcome::Completed(index_with(1, false, false, 1))
    });

    // Deferred → 首次搜索应先在后台加载缓存，而不是直接扫描。
    let _ = search("cached");
    assert!(wait_until(|cell| {
        !cell.building && matches!(&cell.state, State::Ready(_))
    }));
    assert_eq!(hit_names(search("cached")), vec!["cached.txt"]);
    assert_eq!(
        build_count.load(Ordering::SeqCst),
        0,
        "缓存命中不应触发扫描"
    );
    assert_eq!(status(), LocalStatus::Ready);
}

// ─── T14 性能基线（#[ignore]，默认不参与 CI）──────────────────

fn perf_index_30k() -> Index {
    let hits: Vec<LocalHit> = (0..30_000)
        .map(|i| LocalHit {
            name: format!("abc-hit-{i:05}.txt"),
            dir: r"C:\perf\data".to_string(),
            size: 1024,
            modified: 1_700_000_000,
            is_dir: false,
        })
        .collect();
    index_from_hits(hits, false, 30_000)
}

#[test]
#[ignore = "perf: cargo test -p dd-ext --bin dd-ext-search perf_ -- --ignored --nocapture"]
fn perf_cache_roundtrip_30k() {
    let index = perf_index_30k();
    let tmp = TempDir::new();
    let path = tmp.path().join("index.bin");

    let t = Instant::now();
    save_cache(&path, &index).expect("性能测试写缓存");
    let save_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let loaded = load_cache(&path, index.scope_sig, unix_now(), 30_000).expect("性能测试读回缓存");
    let load_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(loaded.info.len(), 30_000);

    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    eprintln!("perf_cache_roundtrip_30k save_ms={save_ms:.2} load_ms={load_ms:.2} bytes={bytes}");
}

#[test]
#[ignore = "perf: cargo test -p dd-ext --bin dd-ext-search perf_ -- --ignored --nocapture"]
fn perf_search_30k_three_char_p50_p95() {
    let index = perf_index_30k();
    let mut samples = Vec::with_capacity(100);
    for _ in 0..100 {
        let t = Instant::now();
        let result = search_in(&index, "abc");
        samples.push(t.elapsed().as_secs_f64() * 1000.0);
        assert!(matches!(result, LocalSearch::Ready { .. }));
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p50 = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95) / 100];
    eprintln!(
        "perf_search_30k_three_char p50_ms={p50:.2} p95_ms={p95:.2} min_ms={:.2} max_ms={:.2}",
        samples[0],
        samples[samples.len() - 1]
    );
}

#[test]
#[ignore = "perf: cargo test -p dd-ext --bin dd-ext-search perf_ -- --ignored --nocapture"]
fn perf_cheap_rank_all_hit_truncation() {
    let index = perf_index_30k();
    let t = Instant::now();
    let hits = hit_names(search_in(&index, "abc"));
    let elapsed = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(hits.len(), CANDIDATE_LIMIT, "全命中候选应截断到 3000");
    eprintln!(
        "perf_cheap_rank_all_hit_truncation hits={} elapsed_ms={elapsed:.2}",
        hits.len()
    );
}
