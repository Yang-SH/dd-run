use super::*;
use crate::builtins::filesearch::runtime;

// ─── 状态机、生命周期与通知（方案 §5.6）─────────────────────────────

pub(crate) const RETRY_DELAY: Duration = Duration::from_secs(60);
pub(crate) const SEARCH_WAIT: Duration = Duration::from_millis(250);
pub(crate) const CANCEL_PROBE_INTERVAL_MS: u64 = 2_000;
pub(crate) const PAGE_ID: &str = "files.results";

#[derive(Debug, Default)]
pub(crate) enum State {
    #[default]
    Deferred,
    Loading,
    Ready(Arc<Index>),
    Failed,
    Disabled,
}

pub(crate) struct Cell {
    pub(crate) state: State,
    pub(crate) building: bool,
    pub(crate) last_error: Option<String>,
    pub(crate) last_attempt: Option<Instant>,
    pub(crate) cfg: Option<Config>,
    pub(crate) cache_path: Option<PathBuf>,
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

pub(crate) static CELL: LazyLock<(Mutex<Cell>, Condvar)> =
    LazyLock::new(|| (Mutex::new(Cell::default()), Condvar::new()));

#[cfg(test)]
pub(crate) type TestBuildFn = dyn Fn(&Config) -> BuildOutcome + Send + Sync;
#[cfg(test)]
pub(crate) static TEST_BUILD: Mutex<Option<Arc<TestBuildFn>>> = Mutex::new(None);

/// 进程启动预热：后台读取配置、检查 Everything，必要时加载缓存/扫描。
/// 与配置下发共用 `runtime` 配置串行锁，避免「已建好状态机」的判定与版本
/// 代号读取之间被一次配置变化插入。
pub(crate) fn warm_start() {
    runtime::with_config_lock(warm_start_inner);
}

fn warm_start_inner() {
    let (lock, _cvar) = &*CELL;
    let gen;
    {
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if cell.cfg.is_some() || cell.building {
            return;
        }
        cell.building = true;
        // 代号必须在持有 CELL 锁时读取：配置下发先递增代号再重置 CELL，故此
        // 处读到的代号若为旧代，随后必有一次 `reset_and_warm_locked` 兜底；
        // 若读到新代，本线程即按新配置预热。
        gen = runtime::config_gen();
    }

    let spawned = thread::Builder::new()
        .name("dd-index-loader".into())
        .spawn(move || {
            if runtime::config_gen() == gen {
                load_or_start_gen(config_from_env(), default_cache_path(), true, gen);
            }
        });
    if spawned.is_err() {
        finish_failure_inner(Some(gen), None, "索引加载线程启动失败".into());
    }
}

/// 宿主运行期配置变化（代号已递增、配置串行锁已持有）：清空状态机并按新配置
/// 重新预热。旧代号的后台线程在每次写 CELL 前都会复核代号并自行丢弃结果，
/// 不会再写回或清掉新代的状态。
pub(crate) fn reset_and_warm_locked() {
    let (lock, cvar) = &*CELL;
    {
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = Cell::default();
    }
    cvar.notify_all();
    warm_start_inner();
}

/// 配置代号已落后 → 本线程结果作废（不复写 CELL、不发通知）。
fn is_stale(gen: u64) -> bool {
    runtime::config_gen() != gen
}

/// 加载缓存，未命中则后台扫描；`probe_everything=false` 时跳过探活（单测注入用）。
#[cfg(test)]
pub(crate) fn load_or_start(cfg: Config, cache: Option<PathBuf>, probe_everything: bool) {
    let gen = runtime::config_gen();
    load_or_start_gen(cfg, cache, probe_everything, gen);
}

fn load_or_start_gen(cfg: Config, cache: Option<PathBuf>, probe_everything: bool, gen: u64) {
    if is_stale(gen) {
        return;
    }
    {
        let (lock, _) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if is_stale(gen) {
            return;
        }
        cell.cfg = Some(cfg.clone());
        cell.cache_path = cache.clone();
    }

    if cfg.disabled {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if is_stale(gen) {
            return;
        }
        cell.state = State::Disabled;
        cell.building = false;
        cvar.notify_all();
        drop(cell);
        log::debug!("[dd-ext-filesearch] 本地索引已禁用");
        notify_page();
        return;
    }

    if probe_everything && crate::builtins::filesearch::search::everything_available() {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if is_stale(gen) {
            return;
        }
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
        if is_stale(gen) {
            return;
        }
        let expired = cache_expired(index.built_at, now, cfg.refresh_minutes);
        let arc = Arc::new(index);
        {
            let (lock, cvar) = &*CELL;
            let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
            if is_stale(gen) {
                return;
            }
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
            run_build_gen(cfg, cache, Some(arc), gen);
        } else {
            // 缓存命中也要通知：边车被回收后重新拉起时，首个 get_items 可能在
            // 加载线程完成前就因 250 ms 等待超时返回 Building；若不通知，页会
            // 永久停在骨架（T13 腿 14 真机复现）。冷启动时通知器可能尚未安装，
            // 此时为空操作，无副作用。
            notify_page();
        }
        return;
    }

    if is_stale(gen) {
        return;
    }
    log::debug!("[dd-ext-filesearch] 本地索引缓存未命中，开始扫描");
    {
        let (lock, cvar) = &*CELL;
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        if is_stale(gen) {
            return;
        }
        cell.state = State::Loading;
        cell.building = true;
        cvar.notify_all();
    }
    run_build_gen(cfg, cache, None, gen);
}

fn run_build_gen(cfg: Config, cache_path: Option<PathBuf>, previous: Option<Arc<Index>>, gen: u64) {
    let started = Instant::now();
    let cancel = make_cancel_probe();
    let result = catch_unwind(AssertUnwindSafe(|| invoke_build(&cfg, &cancel)));
    // 构建期间宿主改过配置 → 结果属于旧范围/旧开关，直接丢弃（新代号已自行预热）。
    if is_stale(gen) {
        return;
    }

    match result {
        Err(_) => finish_failure_inner(Some(gen), previous, "构建线程 panic".into()),
        Ok(BuildOutcome::Cancelled) => {
            let (lock, cvar) = &*CELL;
            let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
            if is_stale(gen) {
                return;
            }
            cell.state = State::Deferred;
            cell.last_error = None;
            cell.last_attempt = None;
            cvar.notify_all();
            drop(cell);
            log::info!("[dd-ext-filesearch] 本地索引扫描取消（Everything 恢复可用）");
            notify_page();
            release_building_for(gen);
        }
        Ok(BuildOutcome::Completed(index)) => {
            let elapsed_ms = started.elapsed().as_millis();
            if index.incomplete {
                if index.roots_readable == 0 {
                    finish_failure_inner(Some(gen), previous, "无可用根目录或根不可读".into());
                    return;
                }
                if let Some(old) = previous {
                    let (lock, cvar) = &*CELL;
                    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if is_stale(gen) {
                        return;
                    }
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
                    if is_stale(gen) {
                        return;
                    }
                    cell.state = State::Ready(Arc::clone(&arc));
                    cell.last_error = Some("索引不完整".into());
                    cell.last_attempt = Some(Instant::now());
                    cvar.notify_all();
                }
                log::warn!(
                    "[dd-ext-filesearch] 本地索引不完整（内存可用、不写缓存） entries={entries} dirs={dirs} unreadable={unreadable} elapsed_ms={elapsed_ms}"
                );
                notify_page();
                release_building_for(gen);
                return;
            }

            if let Some(path) = cache_path.as_ref() {
                if let Err(error) = save_cache(path, &index) {
                    log::warn!("[dd-ext-filesearch] 本地索引缓存写入失败：{error}");
                }
            }
            if is_stale(gen) {
                return;
            }

            let entries = index.info.len();
            let dirs = index.dirs.len();
            let truncated = index.truncated;
            let unreadable = index.unreadable;
            let arc = Arc::new(index);
            {
                let (lock, cvar) = &*CELL;
                let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
                if is_stale(gen) {
                    return;
                }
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
            release_building_for(gen);
        }
    }
}

#[cfg(test)]
pub(crate) fn finish_failure(previous: Option<Arc<Index>>, reason: String) {
    finish_failure_inner(None, previous, reason);
}

fn finish_failure_inner(gen: Option<u64>, previous: Option<Arc<Index>>, reason: String) {
    let (lock, cvar) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    if gen.is_some_and(is_stale) {
        return;
    }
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
    match gen {
        Some(g) => release_building_for(g),
        None => release_building(),
    }
}

/// 通知完成后再清 `building`，保证「看到 building=false」的调用方
/// 一定已经观察到本次通知（测试与宿主刷新顺序确定）。
pub(crate) fn release_building() {
    let (lock, cvar) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    cell.building = false;
    cvar.notify_all();
}

/// 代号校验版：旧代后台线程不得清掉新代预热刚设的 `building` 标志。
fn release_building_for(gen: u64) {
    let (lock, cvar) = &*CELL;
    let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    if is_stale(gen) {
        return;
    }
    cell.building = false;
    cvar.notify_all();
}

/// 启动结果：`SpawnFailed` 时调用方须在释放状态锁后通知页面刷新。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartOutcome {
    Started,
    NotStarted,
    SpawnFailed,
}

pub(crate) fn ensure_started(cell: &mut Cell) -> StartOutcome {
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

pub(crate) fn spawn_build_thread(
    cfg: Config,
    cache: Option<PathBuf>,
    previous: Option<Arc<Index>>,
) -> io::Result<thread::JoinHandle<()>> {
    let gen = runtime::config_gen();
    thread::Builder::new()
        .name("dd-index-build".into())
        .spawn(move || run_build_gen(cfg, cache, previous, gen))
}

/// 从 Deferred 转本地：后台线程先尝试缓存，未命中再扫描。
pub(crate) fn spawn_loader_thread(
    cfg: Config,
    cache: Option<PathBuf>,
) -> io::Result<thread::JoinHandle<()>> {
    // 单测不探测本机 Everything，也不读真实环境（避免测试依赖真机状态）。
    let probe_everything = !cfg!(test);
    let gen = runtime::config_gen();
    thread::Builder::new()
        .name("dd-index-loader".into())
        .spawn(move || load_or_start_gen(cfg, cache, probe_everything, gen))
}

pub(crate) fn invoke_build(cfg: &Config, cancel: &dyn Fn() -> bool) -> BuildOutcome {
    #[cfg(test)]
    {
        let override_fn = TEST_BUILD.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(build) = override_fn {
            return build(cfg);
        }
    }
    build_index(cfg, cancel)
}

pub(crate) fn make_cancel_probe() -> impl Fn() -> bool {
    let start = Instant::now();
    let last_check = AtomicU64::new(0);
    move || {
        let now_ms = start.elapsed().as_millis() as u64;
        if now_ms.saturating_sub(last_check.load(Ordering::Relaxed)) >= CANCEL_PROBE_INTERVAL_MS {
            last_check.store(now_ms, Ordering::Relaxed);
            crate::builtins::filesearch::search::everything_available()
        } else {
            false
        }
    }
}

pub(crate) fn default_cache_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| cache_path(&PathBuf::from(appdata)))
}

/// 过期判断：时钟回拨时 `saturating_sub` 视为未过期，避免误重建。
pub(crate) fn cache_expired(built_at: u64, now: u64, refresh_minutes: u64) -> bool {
    now.saturating_sub(built_at) >= refresh_minutes.saturating_mul(60)
}

pub(crate) fn notify_page() {
    runtime::notify_changed(Some(PAGE_ID.to_string()));
}

/// 仅在 `available=false` 时调用；内部最多等待 250 ms。
pub(crate) fn search(query: &str) -> LocalSearch {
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

pub(crate) fn status() -> LocalStatus {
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

pub(crate) fn configured_max_entries() -> usize {
    let (lock, _) = &*CELL;
    let cell = lock.lock().unwrap_or_else(|e| e.into_inner());
    cell.cfg
        .as_ref()
        .map(|cfg| cfg.max_entries)
        .unwrap_or(DEFAULT_MAX_ENTRIES)
}

pub(crate) fn status_of(index: &Index) -> LocalStatus {
    if index.truncated {
        LocalStatus::ReadyTruncated
    } else {
        LocalStatus::Ready
    }
}

#[cfg(test)]
pub(crate) fn reset_for_test() {
    let (lock, _) = &*CELL;
    {
        let mut cell = lock.lock().unwrap_or_else(|e| e.into_inner());
        *cell = Cell::default();
    }
    *TEST_BUILD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    runtime::clear_host_notifier();
}

#[cfg(test)]
pub(crate) fn warm_start_with(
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
