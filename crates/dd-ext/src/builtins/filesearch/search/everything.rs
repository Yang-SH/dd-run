use super::*;

// ─── availability 探测缓存（TTL）────────────────────────────────────
pub(crate) struct AvailCache {
    pub(crate) ok: bool,
    pub(crate) at: Instant,
}
pub(crate) static AVAIL: Mutex<Option<AvailCache>> = Mutex::new(None);

/// 宿主「Everything 搜索」开关关闭时注入 `1`（也接受 true/yes/on）。
/// 关闭 = 不探测、不调用 Everything，文件搜索直接走内置本地索引。
pub(crate) const ENV_DISABLE_EVERYTHING: &str = "DDRUN_DISABLE_EVERYTHING";

/// 环境变量值 → 是否禁用 Everything（纯函数，单测锚点）。
pub(crate) fn parse_disable_everything(raw: Option<&str>) -> bool {
    matches!(
        raw.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

/// 每次读取宿主覆盖表（in-process 可运行期切换），覆盖表缺失时回落进程环境变量。
pub(crate) fn everything_disabled() -> bool {
    parse_disable_everything(
        crate::builtins::filesearch::runtime::host_var(ENV_DISABLE_EVERYTHING).as_deref(),
    )
}

/// 清空探活缓存（Everything 开关 / 索引配置切换后立即失效）。
pub(crate) fn clear_avail_cache() {
    *AVAIL.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Everything 是否可用（带 TTL 缓存，避免每次按键都探测）。
///
/// **探活顺序（§9.2 P2）**：IPC 轻量探活优先（`FindWindowW` + `is_ipc_available` +
/// `is_db_loaded`，不建 client、不起线程）；IPC 不可用再回落 `es.exe -get-everything-version`
/// （Everything 未运行时 es 以非 0 退出码失败，8 = 无 IPC 窗口）。
///
/// 用户在设置页关掉「Everything 搜索」（`DDRUN_DISABLE_EVERYTHING=1`）时直接返回
/// `false`：不探测、不缓存、不调用 Everything——这是全链路（Ctrl+F 文件页 / 根页
/// 内联 / 构建取消探针）唯一的改变后端的闸门。
pub(crate) fn everything_available() -> bool {
    if everything_disabled() {
        return false;
    }
    let now = Instant::now();
    if let Some(c) = AVAIL.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if now.duration_since(c.at) < AVAIL_TTL {
            return c.ok;
        }
    }
    let ok = probe_available();
    *AVAIL.lock().unwrap_or_else(|e| e.into_inner()) = Some(AvailCache { ok, at: now });
    ok
}

/// IPC 优先、es.exe 回落的两级探活（两者都不可用 = false）。
pub(crate) fn probe_available() -> bool {
    #[cfg(windows)]
    {
        if ipc::probe_available() {
            return true;
        }
    }
    match es_exe_path() {
        Some(exe) => run_es(&exe, &["-get-everything-version"]).is_ok(),
        None => false,
    }
}

// ─── P2：everything-ipc 主通道（Windows-only）────────────────────────
/// `everything-ipc` 适配层（§9.2 P2）：直连 Everything IPC，免 spawn es.exe。
///
/// - client 经 `EverythingClient::shared()` 获取（全局 Weak 缓存：Arc 全释放后自动重建）；
/// - 本模块再缓存一个 `Arc` 以避免每次查询重建回复窗口线程；
/// - **连续失败达阈值即释放缓存 Arc**，使 Everything 重启 / 实例切换后能恢复到 IPC
///   （只降级不恢复视为不合格，见 §9.4 A-33-10）；
/// - 超时显式 1200ms（< 宿主 `get_items` 2000ms）；失败返回 `Err` 由上层回落 es.exe。
#[cfg(windows)]
mod ipc {
    use super::{combine_filetime, make_entry, FileEntry};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use everything_ipc::wm::{EverythingClient, IpcError, QueryItem, RequestFlags};

    /// 单次 IPC 查询超时（宿主 `get_items` 超时 2000ms，须留足余量）。
    const IPC_TIMEOUT: Duration = Duration::from_millis(1200);
    /// 连续失败阈值：达到即释放缓存 client，触发下次经 `shared()` 重建。
    const REBUILD_AFTER_FAILS: u32 = 3;
    /// 日志前缀（stderr，与 `spec().log_tag` 一致）。
    const TAG: &str = "dd-ext-filesearch";

    /// 缓存的共享 client。**不能在查询间隙永久持有**——失败达阈值会释放以触发重建。
    static CLIENT: Mutex<Option<Arc<EverythingClient>>> = Mutex::new(None);
    /// 连续失败计数（成功清零）。
    static FAILS: AtomicU32 = AtomicU32::new(0);

    /// IPC 查询请求字段：文件名 / 所在目录 / 大小 / 修改时间 / 属性。
    fn request_flags() -> RequestFlags {
        RequestFlags::FileName
            | RequestFlags::Path
            | RequestFlags::Size
            | RequestFlags::DateModified
            | RequestFlags::Attributes
    }

    /// 取缓存的共享 client；无则经 `shared()` 创建（Everything 未运行 → `Err`）。
    fn shared_client() -> Result<Arc<EverythingClient>, IpcError> {
        let mut guard = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = guard.as_ref() {
            return Ok(Arc::clone(client));
        }
        let client = EverythingClient::shared()?;
        *guard = Some(Arc::clone(&client));
        Ok(client)
    }

    /// 释放缓存 client 并清零失败计数：下次查询经 `shared()` 重新连接（IPC 恢复）。
    fn reset_client() {
        *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        FAILS.store(0, Ordering::SeqCst);
    }

    /// IPC 轻量探活：`FindWindowW` + `is_ipc_available()`（minor ≥ 4）+ `is_db_loaded()`。
    /// **不创建 client**（无回复窗口线程），适合每次按键前的可用性检查。
    pub fn probe_available() -> bool {
        match everything_ipc::IpcWindow::new() {
            Some(window) => window.is_ipc_available() && window.is_db_loaded(),
            None => false,
        }
    }

    /// 记录一条传输层诊断（stderr，不污染 stdout 的 NDJSON 协议）。
    fn log(msg: &str) {
        log::debug!("[{TAG}] {msg}");
    }

    /// IPC 查询；失败按阈值触发 client 重建。返回 `FileEntry` 列表或错误串（由上层回落）。
    pub fn search(q: &str, limit: usize) -> Result<Vec<FileEntry>, String> {
        let client = shared_client().map_err(|e| {
            log(&format!("IPC 不可用（{e}），回落 es.exe"));
            e.to_string()
        })?;
        match client
            .query_wait(q)
            .request_flags(request_flags())
            .max_results(limit as u32)
            .timeout(IPC_TIMEOUT)
            .call()
        {
            Ok(list) => {
                FAILS.store(0, Ordering::SeqCst);
                Ok(list.iter().map(map_item).collect())
            }
            Err(e) => {
                let n = FAILS.fetch_add(1, Ordering::SeqCst) + 1;
                if n >= REBUILD_AFTER_FAILS {
                    reset_client();
                    log(&format!("IPC 连续 {n} 次失败，已释放 client，下次重建"));
                }
                Err(e.to_string())
            }
        }
    }

    /// `QueryItem` → `FileEntry`（字段映射见 §9.2 P2）。
    /// `date_modified` 为 `FILETIME`（windows crate 类型）→ 先合 64 位再转 Unix 秒。
    fn map_item(item: QueryItem<'_>) -> FileEntry {
        let name = item.get_string(RequestFlags::FileName).unwrap_or_default();
        let dir = item.get_string(RequestFlags::Path).unwrap_or_default();
        let size = item.get_size(RequestFlags::Size).unwrap_or(0);
        let attributes = item.get_u32(RequestFlags::Attributes).unwrap_or(0);
        let filetime_raw = item
            .get_time(RequestFlags::DateModified)
            .map(|ft| combine_filetime(ft.dwHighDateTime, ft.dwLowDateTime))
            .unwrap_or(0);
        make_entry(name, dir, size, attributes, filetime_raw)
    }
}

// ─── O7 定因：`get_items` 分阶段计时（仅诊断，不参与业务判断）──────────
/// 最近一次 `get_items` 的分段耗时（毫秒）与所用通道。
///
/// 用途：A-33-05 的性能定因（`docs/search-file-p2-acceptance-2026-09-15.md` §4.1）。
/// 外部测量只能**跨运行比较**（空查询 / 无命中 / 命中三档）推出「IPC ≈12.5ms、
/// 评分 ≈16ms」；本结构让扩展**自报同一次调用**的分段值，消除跨运行比较的误差。
#[derive(Clone, Copy)]
pub(crate) struct QueryTiming {
    /// `results` / `hint` / `guide` / `error`
    pub(crate) kind: &'static str,
    /// `ipc` / `ipc->es` / `es` / `none`
    pub(crate) channel: &'static str,
    /// 通道内耗时（IPC 或回落 `es.exe`）；不含探活（探活在 `get_file_items` 内单独计时）。
    pub(crate) query_ms: f64,
    /// 评分与排序耗时（**不含**结果项构造；构造期自 2026-09-19 起记入 `icon_ms`）。
    pub(crate) score_ms: f64,
    /// 结果项构造耗时（2026-09-19 新增）：主要是**真实图标**取用（进程内缓存命中
    /// ~0；未命中 → 落盘缓存查表；再未命中 → Shell 抽取 + PNG 编码 + 写盘）。
    pub(crate) icon_ms: f64,
    pub(crate) items: usize,
}

impl QueryTiming {
    const NONE: Self = Self {
        kind: "",
        channel: "",
        query_ms: 0.0,
        score_ms: 0.0,
        icon_ms: 0.0,
        items: 0,
    };
}

thread_local! {
    /// 扩展对 `get_items` 是单线程处理（stdin 循环 + 同步查询 + 同步评分），
    /// 故用线程局部即可；查询应答窗口线程不触碰该槽。
    // clippy 1.96 误报：初始化式已是 `const {}` 块（实测关联常量/结构体字面量/
    // 直接调用三种写法均仍触发该 lint，疑似不识别 thread_local! 宏内的 const 块），
    // 定点豁免并留痕——初始化式保持 const 形式。
    #[allow(clippy::missing_const_for_thread_local)]
    static LAST_TIMING: std::cell::Cell<QueryTiming> = const {
        std::cell::Cell::new(QueryTiming::NONE)
    };
}

pub(crate) fn elapsed_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

pub(crate) fn patch_timing(f: impl FnOnce(&mut QueryTiming)) {
    LAST_TIMING.with(|cell| {
        let mut t = cell.get();
        f(&mut t);
        cell.set(t);
    });
}

pub(crate) fn take_timing() -> QueryTiming {
    LAST_TIMING.with(|cell| cell.get())
}

/// 搜索：**IPC 主通道优先**，失败回落 `es.exe`（§9.2 P2）。
///
/// 顺带把「用了哪条通道 / 通道内耗时」写入 [`QueryTiming`]，供 `get_items` 输出计时日志。
pub(crate) fn search(q: &str, limit: usize) -> anyhow::Result<Vec<FileEntry>> {
    #[cfg(windows)]
    {
        let t_ipc = Instant::now();
        match ipc::search(q, limit) {
            Ok(entries) => {
                patch_timing(|t| {
                    t.channel = "ipc";
                    t.query_ms = elapsed_ms(t_ipc);
                });
                return Ok(entries);
            }
            Err(e) => {
                log::warn!("[dd-ext-filesearch] IPC 查询失败（{e}），回落 es.exe");
                patch_timing(|t| {
                    t.channel = "ipc->es";
                    t.query_ms = elapsed_ms(t_ipc);
                });
            }
        }
    }
    let t_es = Instant::now();
    let out = search_via_es(q, limit);
    patch_timing(|t| {
        if t.channel.is_empty() {
            t.channel = "es";
        }
        t.query_ms += elapsed_ms(t_es);
    });
    out
}

// ─── 评分（2026-12-26 排序方案 §5.4：文件名主序 + 路径辅助 + 近因微调，不截顶）──
/// 把 skim 原始分（i64，量级数百~数千）归一化为 `skim / 1000`（**不截顶到 1.0**：
/// 强命中（长查询）保留区分度，避免截顶后近因 +0.1 被吞掉；负分/零 → 0）。
pub(crate) fn norm(skim: i64) -> f64 {
    if skim <= 0 {
        0.0
    } else {
        skim as f64 / 1000.0
    }
}

/// 剥离 Everything 搜索语法 token 后的评分 needle（仅用于 [`score`]，不改查询本身）。
///
/// 形如 `[a-z]+:`（ASCII 大小写不敏感，紧跟冒号）的空白分隔 token 视为语法
/// （`ext:pdf` / `path:foo` / `dm:today` / `regex:` 等）并丢弃；其余 token 保序以单空格
/// 连接。**豁免**：冒号前为单个 ASCII 字母且冒号后紧跟 `\` 或 `/`（盘符路径
/// `C:\Users\…`、`D:/x`）或冒号后紧跟 `//`（URL `https://…`）的 token 原样保留。
/// 剥离后为空（纯语法查询如 `ext:pdf`）→ 空串（[`score`] 返回 0，保持 Everything 原始序）。
pub(crate) fn score_needle(query: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for token in query.split_whitespace() {
        if is_everything_syntax_token(token) {
            continue;
        }
        kept.push(token);
    }
    kept.join(" ")
}

/// 是否为 Everything 语法形 token（`[a-zA-Z]+:` 开头，盘符路径 / URL 豁免）。
fn is_everything_syntax_token(token: &str) -> bool {
    let Some((name, rest)) = token.split_once(':') else {
        return false;
    };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    // 盘符路径（单字母 + `\` 或 `/`）与 URL（`//`）不是语法。
    if (name.len() == 1 && (rest.starts_with('\\') || rest.starts_with('/')))
        || rest.starts_with("//")
    {
        return false;
    }
    true
}

/// 单条文件评分。`matcher` 与 `recency_floor` 由调用方按**每次查询**构造一次传入
/// ——此前本函数每条结果都 `SkimMatcherV2::default()` + `Utc::now()`（前者带
/// 内部缓存初始化、后者一次系统调用，均为逐条重复开销；一次查询 N 条 = N 次）。
///
/// 公式（2026-12-26 方案 §5.4）：`norm(文件名)*1.0 + norm(全路径)*0.3
/// + (0.1 if 近 7 天修改)`，全程**不 clamp**。`needle` 为空（纯语法查询）→ 0。
pub(crate) fn score(
    entry: &FileEntry,
    needle: &str,
    matcher: &SkimMatcherV2,
    recency_floor: i64,
) -> f64 {
    if needle.trim().is_empty() {
        return 0.0;
    }
    let name_score = matcher
        .fuzzy_match(&entry.name, needle)
        .map(norm)
        .unwrap_or(0.0);
    let path_score = matcher
        .fuzzy_match(&entry.full_path(), needle)
        .map(|s| norm(s) * 0.3)
        .unwrap_or(0.0);
    let recency = if entry.modified > recency_floor {
        0.1
    } else {
        0.0
    };
    name_score + path_score + recency
}

/// 评分结果排序（Everything 与本地索引共用，2026-12-26 方案 §5.4）：
/// **(score 降序, is_dir 优先, 输入序)**——`sort_by` 稳定，同分同类型保输入序；
/// `is_dir` 仅在同分时优先，不跨分；**仅对正分项生效**（全员 0 分，如纯语法查询，
/// 不套用目录优先，严格保输入序）。
pub(crate) fn sort_scored(scored: &mut [(f64, FileEntry)]) {
    let dir_rank = |score: f64, entry: &FileEntry| u8::from(score > 0.0 && entry.is_dir);
    scored.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| dir_rank(b.0, &b.1).cmp(&dir_rank(a.0, &a.1)))
    });
}
