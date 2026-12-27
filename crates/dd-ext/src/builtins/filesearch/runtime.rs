//! 文件搜索运行期注入（in-process 配置/通知通道）。
//!
//! 独立 sidecar 时代，宿主通过 `entry.env` / 管道 NDJSON 把语言、Everything
//! 开关、索引范围与 `items_changed` 交给扩展进程。迁入宿主进程后 env 与
//! stdout 都不存在，本模块承接这两条通道：
//!
//! - **配置**：`apply_host_config` 写入覆盖表（优先级高于进程环境变量，保留
//!   `DDRUN_*` / `DD_EXT_CFG_*` 作为独立运行 / `dd-run-cli --conformance` /
//!   单测的兜底）；配置变化时递增代号、清空索引状态机并重新预热。
//! - **通知**：`install_host_notifier` 注入宿主队列（`dd-gui` 按扩展 id 分键
//!   的有界队列）；未安装时回落 `crate::notify_items_changed`。不使用
//!   `dd-ext` 全局 NOTIFIER，避免与 `dd-ext/src/tests.rs` 的通知器测试并发冲突。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

/// 宿主注入的运行期环境覆盖表（`DD_EXT_CFG_INDEX_*`、`DDRUN_DISABLE_EVERYTHING` 等）。
static HOST_ENV: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 配置变更串行锁：`apply_host_config` 与 `warm_start` 共用，保证「更新覆盖表 →
/// 递增代号 → 重置状态机并预热」原子于任何新预热开始之前，避免并发下发时
/// 两次预热按新代号重复启动。锁顺序固定为 CONFIG_LOCK → CELL，禁止反向获取。
static CONFIG_LOCK: Mutex<()> = Mutex::new(());

/// 在配置串行锁内执行闭包（供 `state::warm_start` 与配置下发共用）。
pub(crate) fn with_config_lock<T>(f: impl FnOnce() -> T) -> T {
    let _guard = CONFIG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

/// 索引配置代号：配置变化即递增；后台构建线程完成时据此丢弃旧代结果。
static CONFIG_GEN: AtomicU64 = AtomicU64::new(0);

pub(crate) fn host_var(key: &str) -> Option<String> {
    if let Some(v) = HOST_ENV
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .cloned()
    {
        return Some(v);
    }
    std::env::var(key).ok()
}

/// 进程环境 + 宿主覆盖表合并后的键值对（覆盖表优先）。
pub(crate) fn merged_env_pairs() -> Vec<(String, String)> {
    let mut map: HashMap<String, String> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    for (k, v) in HOST_ENV.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        map.insert(k.clone(), v.clone());
    }
    map.into_iter().collect()
}

pub(crate) fn config_gen() -> u64 {
    CONFIG_GEN.load(Ordering::SeqCst)
}

fn bump_config_gen() -> u64 {
    CONFIG_GEN.fetch_add(1, Ordering::SeqCst) + 1
}

/// 宿主下发的文件搜索运行期配置（`DDRUN_DISABLE_EVERYTHING` + `DD_EXT_CFG_*`）。
///
/// 返回 `true` 表示覆盖表确有变化（已重置索引状态机并重新预热）；同一份配置
/// 重复下发（如每次重聚合）返回 `false`，不打断已就绪的索引。
pub fn apply_host_config<I>(env: I) -> bool
where
    I: IntoIterator<Item = (String, String)>,
{
    let next: HashMap<String, String> = env.into_iter().collect();
    with_config_lock(|| {
        {
            let mut host = HOST_ENV.lock().unwrap_or_else(|e| e.into_inner());
            if *host == next {
                return false;
            }
            *host = next;
        }
        bump_config_gen();
        // 探活缓存与配置绑定（开关切换后立刻失效）。
        crate::builtins::filesearch::search::clear_avail_cache();
        crate::builtins::filesearch::search_index::reset_and_warm_locked();
        true
    })
}

// ─── 通知出口 ────────────────────────────────────────────────────────

type NotifyFn = dyn Fn(Option<String>) + Send + Sync;

static NOTIFY_SINK: LazyLock<Mutex<Option<Arc<NotifyFn>>>> = LazyLock::new(|| Mutex::new(None));

/// 宿主注入 in-process 通知出口（写入宿主按 ext id 分键的队列）。
pub fn install_host_notifier(f: impl Fn(Option<String>) + Send + Sync + 'static) {
    *NOTIFY_SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(f));
}

#[cfg(test)]
pub(crate) fn clear_host_notifier() {
    *NOTIFY_SINK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 发一条 `items_changed`：优先宿主出口，否则回落扩展运行时通知器。
pub(crate) fn notify_changed(page_id: Option<String>) {
    let sink = NOTIFY_SINK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    match sink {
        Some(f) => f(page_id),
        None => crate::notify_items_changed(page_id),
    }
}
