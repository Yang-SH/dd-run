//! dd-ext-search —— 内置「文件搜索」扩展（`com.ddrun.filesearch`，Windows-only）。
//!
//! **传输层（P2，2026-09-10）**：以 `everything-ipc` crate 直连 Everything 的 IPC
//! （WM_COPYDATA，纯 Rust，**无外部进程、无 DLL 随包**）为**主通道**；`es.exe` 仅在
//! 主通道不可用时作为**回落**（§9.2 P2）。主通道不可用 / 查询失败 / 超时 → 自动回落
//! `es.exe`；两者均不可用 → 引导项。P0/P1 已发布的 `es.exe` 单通道保留为回落路径。
//!
//! 功能（便捷 + 速度优化版）：
//! - **顶层**：一条「文件搜索」入口（`CommandRef::Page` → `files.results`）；
//! - **兜底**（§6.2）：每查询一条模板 `files.search.query`（title 含 `{query}`）；
//! - **子页**（§6.3，运行时 `PageHandler` 补齐）：`get_items(files.results, search_text)`
//!   经 everything-ipc（主）/ `es.exe`（回落）返回前 N 条文件项；
//! - **invoke**：回车经 `host/open_url`（`file://`）打开文件；上下文菜单三动作
//!   （v3.3 P1，协议零改动）：打开（默认主命令）/ `files.reveal.{pid}` 显示所在
//!   目录（扩展进程直接 `explorer /select`）/ `files.copy.{pid}` 复制路径
//!   （`ShowToast` + `host/set_clipboard`）。
//!
//! 图标（2026-09-19；2026-12-07 修 COM 口径）：文件结果**优先显示 Windows Shell 真实图标**
//! ——`dd_ext::shell_icon` 抽 32×32 → PNG 落盘缓存（`%APPDATA%\dd-run\cache\file-icons-v2\`），
//! 经协议**零改动**的 `Icon::Path` 回传宿主；抽取失败回落**按扩展名的 12 类 Segoe glyph**
//! （`entry_glyph`，零退化）。缓存键分级见 [`icon_cache_key_for`]；抽图前每线程做一次
//! COM 初始化（缺则真实路径静默降级为「通用空白页」图标）。引导/入口项统一搜索图标。
//!
//! 速度打磨（扩展侧，零宿主改动即可生效）：
//! 1. **探测缓存**：`available()` 探测结果按 TTL 缓存（默认 3s），避免每次按键
//!    都探测 Everything（IPC 轻量探活优先，回落 `es.exe -get-everything-version`）。
//! 2. **超时收紧**：探活与查询统一 `ES_TIMEOUT = 1200ms`（宿主 `get_items` 超时 2000ms，留余量）。
//! 3. **结果数自适应**：默认 30 条，评分排序稳定；海量结果只取前 N。
//! 4. **查询直透**：Everything 全部搜索语法（`ext:`/`dm:`/`path:`/通配符/正则）
//!    原样透传（例外：`-`/`/` 开头的查询前置 `^` 转义），无需扩展侧解析。
//!
//! 依赖：`fuzzy-matcher`（纯 Rust）+ `chrono` + `everything-ipc`（P2，仅 Windows）。
//! **不使用 Everything HTTP / TcpStream**（v3.1 计划期方案，v3.3 起废弃，历史见
//! [`docs/search-file.md`](../../docs/search-file.md)）。协议 v1.0 冻结：
//! **未新增任何协议方法**，完全复用 provider 模型。

// 本地索引回落：Everything 的 IPC 与 es.exe 都不可用时，由该 sidecar 私有模块接管。
#[path = "../search_index.rs"]
mod search_index;

use chrono::{DateTime, Local, Utc};
use dd_ext::{i18n::tr, run, shell_icon, Effect, ExtensionSpec};
use dd_protocol::messages::{GetItemsParams, GetItemsResult, InvokeParams};
use dd_protocol::methods::{
    METHOD_HOST_OPEN_URL, METHOD_HOST_SET_CLIPBOARD, METHOD_HOST_SHOW_STATUS,
};
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Details, Icon, IconKind};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

const EXT_ID: &str = "com.ddrun.filesearch";
const PAGE_ID: &str = "files.results";
const RESULT_LIMIT: usize = 30;
/// availability 探测缓存 TTL：窗口内跳过重复探测。
const AVAIL_TTL: Duration = Duration::from_secs(3);
/// 单次 es.exe 查询超时（宿主 `get_items` 超时仅 2000ms，需留足余量）。
const ES_TIMEOUT: Duration = Duration::from_millis(1200);

// ─── 进程内路径索引（invoke 时按 id 找回完整路径）─────────────────────
// 进程随 stdin 循环常驻，索引单调递增、无碰撞；会话结束随进程退出释放。
// `HashMap::new()` 非 const，用 `LazyLock` 惰性初始化。
//
// ⚠️ 容量上限：扩展进程长驻，若只增不删，索引会随 `get_items` 调用次数无限
// 增长（每页最多 RESULT_LIMIT=30 条），与「连续 100 次请求无内存泄漏」的验收
// （§三 测试清单 / §8.4.5 第 10 项）直接冲突。故超出上限时淘汰**最旧**的一批：
// id 单调递增 → 最小即最旧；最近注册的 id 恒在保留范围内，因此
// 「注册后立即 lookup」永远命中（这是 invoke 链路的唯一用法）。
const PATH_INDEX_CAP: usize = 1024;
static PATH_INDEX: LazyLock<Mutex<HashMap<u64, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PATH_NEXT: AtomicU64 = AtomicU64::new(1);

fn register_path(path: &str) -> u64 {
    let id = PATH_NEXT.fetch_add(1, Ordering::Relaxed);
    let mut idx = PATH_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    if idx.len() >= PATH_INDEX_CAP {
        // 淘汰最旧的若干项，使容量回落到 PATH_INDEX_CAP - 1（为本次 insert 留位）。
        // id 单调递增 → 直接按阈值清除旧 id 即可，无需收集全键排序（O(n log n) → O(n)）；
        // 阈值保证最近注册的 CAP-1 个 id 恒在保留范围内，「注册后立即 lookup」仍恒命中。
        let evict_below = id.saturating_sub(PATH_INDEX_CAP as u64 - 1);
        idx.retain(|&k, _| k >= evict_below);
        // 并发注册时 id 分配先于插入，插入顺序可能与 id 相反：retain 后仍可能满额。
        // 再按最旧 key 淘汰，保证任何时刻插入后的长度严格 ≤ CAP（容量上限为硬约束）。
        while idx.len() >= PATH_INDEX_CAP {
            match idx.keys().min().copied() {
                Some(oldest) => {
                    idx.remove(&oldest);
                }
                None => break,
            }
        }
    }
    idx.insert(id, path.to_string());
    id
}

fn lookup_path(id: u64) -> Option<String> {
    PATH_INDEX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .cloned()
}

/// 本地路径 → `file://` URL（v3.3 P2 §9.6 缺陷 3：支持 UNC）。
///
/// - UNC（`\\server\share\x`）→ `file://server/share/x`——authority 承载主机名，
///   宿主据此还原成 `\\server\share\x`（此前拼成 `file:////server/…`，被解析成
///   根相对路径而必然打不开）；
/// - 常规路径 → `file:///<path>`（`\` → `/`），路径段经 [`percent_encode_path`]
///   编码（F11/P6.2，2026-10-10）：空格/`%`/`#`/中文等非 unreserved 字节一律
///   `%XX`——宿主 `file_url_candidates` 的 literal→decode 双候选链可无损还原
///   （字面候选不存在时落 decode 候选），修复含 `%`/`#`/中文文件名直拼 URL
///   被按 URL 语义误解析的缺陷（§9.6 缺陷 1 关闭）。
/// - host 段保持原样（主机名不含保留字符）。
fn path_to_file_url(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\") {
        if let Some((host, tail)) = rest.split_once('\\') {
            if !host.is_empty() && !tail.is_empty() {
                return format!(
                    "file://{host}/{}",
                    percent_encode_path(&tail.replace('\\', "/"))
                );
            }
        }
    }
    format!("file:///{}", percent_encode_path(&path.replace('\\', "/")))
}

/// F11/P6.2：file URL path 段的极简 RFC 3986 编码（零新依赖）。保留
/// unreserved（`A-Za-z0-9-._~`）+ `/`（路径分隔）+ `:`（盘符冒号），其余字节
/// （空格/`%`/`#`/`?`/控制/非 ASCII UTF-8 序列）一律 `%XX`。
/// 解码侧为 `dd-gui/platform.rs::file_url_candidates` 的 percent-decode 兜底
/// （两侧编码/解码规则须保持一致，改动必须互相同步）。
fn percent_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 当前索引条目数（仅测试用，用于断言容量上限生效）。
#[cfg(test)]
fn path_index_len() -> usize {
    PATH_INDEX.lock().unwrap_or_else(|e| e.into_inner()).len()
}

// ─── availability 探测缓存（TTL）────────────────────────────────────
struct AvailCache {
    ok: bool,
    at: Instant,
}
static AVAIL: Mutex<Option<AvailCache>> = Mutex::new(None);

/// Everything 是否可用（带 TTL 缓存，避免每次按键都探测）。
///
/// **探活顺序（§9.2 P2）**：IPC 轻量探活优先（`FindWindowW` + `is_ipc_available` +
/// `is_db_loaded`，不建 client、不起线程）；IPC 不可用再回落 `es.exe -get-everything-version`
/// （Everything 未运行时 es 以非 0 退出码失败，8 = 无 IPC 窗口）。
fn everything_available() -> bool {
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
fn probe_available() -> bool {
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

/// 定位 es.exe（Everything 官方命令行工具，走 IPC，**无需开启 HTTP 服务器**）。
///
/// 优先级：`DDRUN_ES_PATH`（完整路径）→ PATH 中的 `es.exe`（winget 安装后即在 PATH）
/// → `DDRUN_EVERYTHING_DIR`（用户给出的 Everything 安装目录）。
fn es_exe_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("DDRUN_ES_PATH") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = dir.join("es.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    if let Ok(dir) = std::env::var("DDRUN_EVERYTHING_DIR") {
        let cand = PathBuf::from(dir).join("es.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// `es.exe` 输出 → 结果：**区分「无匹配结果」与「es 自身失败」**。
///
/// ⚠️ 实测（2026-09-17，A-33-06 复测）：
/// - **无匹配结果** = stdout 为空串 **且 `rc=0`**（旧注释「es 无结果输出空字符串」只对 rc=0 成立）；
/// - **本会话无可用 Everything 实例** = `rc=8` 且错误**只写在 stderr**
///   （`Error 8: Everything IPC not found. Please make sure Everything is running.`）。
///
/// 旧实现丢弃 stderr（`Stdio::null()`）又忽略退出码，两者不可分辨 → 「IPC 挂 + es 不可达」
/// 的双故障态被静默降级成**空结果列表**，而 §9.4 A-33-06 要求此时给可读引导；
/// 本函数把失败显式转成 `Err`，由 `get_file_items_with` 落成 `files.error` 项。
fn interpret_es_output(
    status: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> anyhow::Result<Vec<FileEntry>> {
    if status == Some(0) {
        return parse_response(stdout);
    }
    let detail = stderr.trim();
    let code = match status {
        Some(c) => format!("退出码 {c}"),
        None => "异常终止（无退出码）".to_string(),
    };
    Err(anyhow::anyhow!(
        "es.exe {code}{}",
        if detail.is_empty() {
            String::new()
        } else {
            format!("：{detail}")
        }
    ))
}

/// 执行 `es.exe`：stdout 与 stderr **双管道并发消费**（避免输出较多时写满管道阻塞），
/// 主线程 `recv_timeout` 做超时兜底（宿主 `get_items` 超时仅 2000ms），并**带出退出码**。
/// 输出**按代码页解码**（es 经管道输出为系统 OEM 代码页 GBK，必须 `decode_output`
/// 转 UTF-8，否则中文路径损坏，见下方 decode 模块）。
fn run_es(exe: &std::path::Path, args: &[&str]) -> anyhow::Result<Vec<FileEntry>> {
    let mut child = std::process::Command::new(exe)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| anyhow::anyhow!("启动 es.exe 失败：{e}"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("无法获取 es.exe stdout"))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| anyhow::anyhow!("无法获取 es.exe stderr"))?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let r = stdout.read_to_end(&mut buf).map(|_| buf);
        let _ = tx.send(r);
    });
    let (tx_err, rx_err) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let r = stderr.read_to_end(&mut buf).map(|_| buf);
        let _ = tx_err.send(r);
    });
    let out_bytes = match rx.recv_timeout(ES_TIMEOUT) {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!("读取 es.exe 输出失败：{e}"));
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!(
                "es.exe 查询超时（>{}ms）",
                ES_TIMEOUT.as_millis()
            ));
        }
    };
    // stderr 通常极短（错误文案），读失败/超时按空处理，不影响主判定
    let err_bytes = rx_err.recv_timeout(ES_TIMEOUT).ok().and_then(|r| r.ok());
    let status = child.wait().ok().and_then(|s| s.code());
    interpret_es_output(
        status,
        &decode_output(&out_bytes),
        &decode_output(err_bytes.as_deref().unwrap_or_default()),
    )
}

// ─── es.exe 输出解码（GBK 乱码修复）───────────────────────────────
/// es.exe 经管道输出的是系统 OEM 代码页（中文 Windows = 936/GBK），**并非 UTF-8**。
/// 直接 `from_utf8` 会把中文替换成 U+FFFD，导致中文路径损坏、搜索「搜不到」。
/// 解码策略（复用 `shell.rs` 惯例）：
/// ① 合法 UTF-8 直接采用；② 否则按 `GetConsoleOutputCP()` 转码；③ 转码失败回落 lossy。
#[cfg(windows)]
fn decode_output(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let cp = unsafe { windows_sys::Win32::System::Console::GetConsoleOutputCP() };
    decode_with_codepage(bytes, cp).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(not(windows))]
fn decode_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// 按指定代码页把多字节串转 UTF-16 再到 `String`（`MultiByteToWideChar`）。
#[cfg(windows)]
fn decode_with_codepage(bytes: &[u8], codepage: u32) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let len = unsafe {
        windows_sys::Win32::Globalization::MultiByteToWideChar(
            codepage,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        )
    };
    if len <= 0 {
        return None;
    }
    let mut utf16 = vec![0u16; len as usize];
    let written = unsafe {
        windows_sys::Win32::Globalization::MultiByteToWideChar(
            codepage,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            utf16.as_mut_ptr(),
            len,
        )
    };
    if written != len {
        return None;
    }
    Some(String::from_utf16_lossy(&utf16))
}

// ─── es.exe JSON 输出解析 ─────────────────────────────────────────
/// `es.exe -json -size -dm -attributes` 的单条输出（本机实测结构）。
#[derive(serde::Deserialize)]
struct EsEntry {
    /// 完整路径（目录以 `\` 结尾）
    filename: String,
    #[serde(default)]
    size: u64,
    /// Windows FILETIME（100ns 间隔，自 1601-01-01 UTC）
    #[serde(default)]
    date_modified: i64,
    /// Win32 文件属性位；`0x10` = FILE_ATTRIBUTE_DIRECTORY
    #[serde(default)]
    attributes: u32,
}

/// 解析后的单条文件（扩展内部表示）。
struct FileEntry {
    name: String,
    dir: String,
    size: u64,
    /// Unix 秒（解析失败为 0）；用于近因加分。
    modified: i64,
    /// Everything 原始日期串（用于详情展示，避免二次格式化）。
    modified_raw: String,
    is_dir: bool,
}

impl FileEntry {
    fn full_path(&self) -> String {
        if self.dir.is_empty() {
            self.name.clone()
        } else {
            format!("{}\\{}", self.dir.trim_end_matches('\\'), self.name)
        }
    }
}

/// Windows FILETIME（100ns 间隔，自 1601-01-01）→ Unix 秒；非正值返回 0（不 panic）。
///
/// es.exe 的 `-dm` 直接给出 FILETIME，**比原 HTTP 通道的日期字符串确定得多**——
/// 后者格式随 Everything 版本/设置而变（见 §三 2.2 已知坑），需猜测解析。
const FILETIME_UNIX_DIFF: i64 = 11_644_473_600; // 1601-01-01 → 1970-01-01 的秒数
fn filetime_to_unix(ft: i64) -> i64 {
    if ft <= 0 {
        0
    } else {
        ft / 10_000_000 - FILETIME_UNIX_DIFF
    }
}

/// 合并 FILETIME 的高/低 32 位为一个 i64（IPC 通道用；纯函数便于离线单测）。
/// Windows `FILETIME` = 100ns 间隔、自 1601-01-01 起算的 64 位值，拆为两个 u32。
#[cfg(any(windows, test))]
fn combine_filetime(high: u32, low: u32) -> i64 {
    (((high as u64) << 32) | (low as u64)) as i64
}

/// 由原始字段构造 `FileEntry`——**es.exe 与 IPC 两条通道共用**（纯函数，便于离线单测）。
/// `attributes` 为 0（通道未提供属性）时退回 `guess_is_dir` 启发式；否则用
/// `FILE_ATTRIBUTE_DIRECTORY (0x10)` 精确判定。
fn make_entry(
    name: String,
    dir: String,
    size: u64,
    attributes: u32,
    filetime_raw: i64,
) -> FileEntry {
    let is_dir = if attributes == 0 {
        guess_is_dir(&name, size, "")
    } else {
        attributes & 0x10 != 0
    };
    FileEntry {
        name,
        dir,
        size,
        modified: filetime_to_unix(filetime_raw),
        modified_raw: format_filetime(filetime_raw),
        is_dir,
    }
}

/// FILETIME → 本地时间展示串（详情面板用）；无效返回 `-`。
fn format_filetime(ft: i64) -> String {
    let unix = filetime_to_unix(ft);
    if unix <= 0 {
        return "-".to_string();
    }
    match DateTime::from_timestamp(unix, 0) {
        Some(dt) => dt
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        None => "-".to_string(),
    }
}

/// 拆分 es 给出的完整路径 → `(目录, 文件名)`；目录项以 `\` 结尾，需先裁剪。
fn split_path(full: &str) -> (String, String) {
    let t = full.trim_end_matches(['\\', '/']);
    match t.rsplit_once(['\\', '/']) {
        Some((dir, name)) => (dir.to_string(), name.to_string()),
        None => (String::new(), t.to_string()),
    }
}

fn now_7days_unix() -> i64 {
    Utc::now().timestamp() - 7 * 24 * 3600
}

/// 目录启发式（best-effort）：**仅在 es 未给出 attributes（为 0）时兜底**；
/// 正常情况下由 `FILE_ATTRIBUTE_DIRECTORY` 精确判定。
fn guess_is_dir(name: &str, size: u64, type_field: &str) -> bool {
    if type_field.eq_ignore_ascii_case("folder") {
        return true;
    }
    !name.contains('.') && size == 0
}

/// 错误原始输出截断（R-08）：**按字符**取前 `max` 个——字节切片在本地化/
/// 中文路径下 200 字节可落在多字节字符内（`not a char boundary` panic，
/// sidecar 进程直接退出）。
fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// 解析 es.exe 的 JSON 输出 → `FileEntry` 列表。
///
/// **纯函数（与传输解耦）**：可用 fixture 字符串离线单测（§8.4.2 第 2 条）。
/// ⚠️ es **无结果时输出空字符串**（不是 `[]`），必须按空结果处理。
fn parse_response(body: &str) -> anyhow::Result<Vec<FileEntry>> {
    let t = body.trim();
    if t.is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<EsEntry> = serde_json::from_str(t)
        .map_err(|e| anyhow::anyhow!("es 输出解析失败：{e}（原始：{}）", truncate_chars(t, 200)))?;
    Ok(entries
        .into_iter()
        .map(|e| {
            let (dir, name) = split_path(&e.filename);
            make_entry(name, dir, e.size, e.attributes, e.date_modified)
        })
        .collect())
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
struct QueryTiming {
    /// `results` / `hint` / `guide` / `error`
    kind: &'static str,
    /// `ipc` / `ipc->es` / `es` / `none`
    channel: &'static str,
    /// 通道内耗时（IPC 或回落 `es.exe`）；不含探活（探活在 `get_file_items` 内单独计时）。
    query_ms: f64,
    /// 评分与排序耗时（**不含**结果项构造；构造期自 2026-09-19 起记入 `icon_ms`）。
    score_ms: f64,
    /// 结果项构造耗时（2026-09-19 新增）：主要是**真实图标**取用（进程内缓存命中
    /// ~0；未命中 → 落盘缓存查表；再未命中 → Shell 抽取 + PNG 编码 + 写盘）。
    icon_ms: f64,
    items: usize,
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

fn elapsed_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn patch_timing(f: impl FnOnce(&mut QueryTiming)) {
    LAST_TIMING.with(|cell| {
        let mut t = cell.get();
        f(&mut t);
        cell.set(t);
    });
}

fn take_timing() -> QueryTiming {
    LAST_TIMING.with(|cell| cell.get())
}

/// 搜索：**IPC 主通道优先**，失败回落 `es.exe`（§9.2 P2）。
///
/// 顺带把「用了哪条通道 / 通道内耗时」写入 [`QueryTiming`]，供 `get_items` 输出计时日志。
fn search(q: &str, limit: usize) -> anyhow::Result<Vec<FileEntry>> {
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

/// 回落通道：经 Everything 官方命令行工具 `es.exe`（进程调用，走本机 IPC）检索。
fn search_via_es(q: &str, limit: usize) -> anyhow::Result<Vec<FileEntry>> {
    let exe =
        es_exe_path().ok_or_else(|| anyhow::anyhow!("未找到 es.exe（Everything 命令行工具）"))?;
    // `-json` 输出 JSON；`-n` 限条数；`-size`/`-dm`/`-attributes` 取大小、修改时间、属性。
    // query 以 `-` / `/` 开头时用 `^` 转义，避免被 es 误判为开关（官方用法）。
    let query = if q.starts_with('-') || q.starts_with('/') {
        format!("^{q}")
    } else {
        q.to_string()
    };
    let n = limit.to_string();
    // run_es 负责「输出 + 退出码 + stderr」三者的判定（无结果 vs es 失败），此处不再解析。
    run_es(
        &exe,
        &["-json", "-n", &n, "-size", "-dm", "-attributes", &query],
    )
}

// ─── 评分（归一化到 0~1）────────────────────────────────────────────
/// 把 skim 原始分（i64，量级数百~数千）归一化到 0~1。
fn norm(skim: i64) -> f64 {
    if skim <= 0 {
        0.0
    } else {
        (skim as f64 / 1000.0).min(1.0)
    }
}

/// 单条文件评分。`matcher` 与 `recency_floor` 由调用方按**每次查询**构造一次传入
/// ——此前本函数每条结果都 `SkimMatcherV2::default()` + `Utc::now()`（前者带
/// 内部缓存初始化、后者一次系统调用，均为逐条重复开销；一次查询 N 条 = N 次）。
fn score(entry: &FileEntry, query: &str, matcher: &SkimMatcherV2, recency_floor: i64) -> f64 {
    let name_score = matcher
        .fuzzy_match(&entry.name, query)
        .map(norm)
        .unwrap_or(0.0);
    let path_score = matcher
        .fuzzy_match(&entry.full_path(), query)
        .map(|s| norm(s) * 0.3)
        .unwrap_or(0.0);
    let recency = if entry.modified > recency_floor {
        0.1
    } else {
        0.0
    };
    (name_score + path_score + recency).clamp(0.0, 1.0)
}

fn human_size(bytes: u64) -> String {
    const U: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{:.1} {}", v, U[i])
    }
}

// ─── CommandItem 构造 ──────────────────────────────────────────────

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
const GLYPH_FOLDER: &str = "\u{E8B7}"; // Folder
const GLYPH_PAGE: &str = "\u{E7C3}"; // Page（兜底：未收录扩展名/无扩展名）
const GLYPH_SEARCH: &str = "\u{E721}"; // Search（引导/入口项）
const GLYPH_DOCUMENT: &str = "\u{E8A5}"; // Document
const GLYPH_CODE: &str = "\u{E943}"; // Code
const GLYPH_ZIP: &str = "\u{E8B8}"; // ZipFolder
const GLYPH_IMAGE: &str = "\u{E8B9}"; // Photo
const GLYPH_AUDIO: &str = "\u{EC4F}"; // Audio
const GLYPH_VIDEO: &str = "\u{E714}"; // Video
const GLYPH_EXE: &str = "\u{E71D}"; // AppIconDefault（可执行/安装包）
const GLYPH_CONFIG: &str = "\u{E713}"; // Settings（配置文件）
const GLYPH_FONT: &str = "\u{E8D2}"; // Font
const GLYPH_EBOOK: &str = "\u{E736}"; // ReadingMode（电子书）

/// 文件类别（扩展名 → 图标类别的中间层；独立枚举便于单测穷举映射）。
/// 无 `Folder` 变体：目录在 `entry_glyph` 中先行短路（目录名也可能带扩展名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileCategory {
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
fn file_category(name: &str) -> FileCategory {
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
fn category_glyph(c: FileCategory) -> &'static str {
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
fn entry_glyph(entry: &FileEntry) -> &'static str {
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
fn icon_cache_key_for(path: &str, is_dir: bool) -> String {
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
static ICON_CACHE: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 同步图标路径的**时间预算**（E1 修复，2026-09-19）：超过即停手，其余键交后台。
///
/// 依据：`A-IC-02` 的「首次 ≤ 40 ms」预算，而单键 Shell 抽取实测 6–25 ms（冷启峰值
/// 更高）—— 同步路径必须给 IPC 往返与结果构造留余量，故取 15 ms；配合 `path:` 键
/// **全部**下沉后台，同步实际只剩每查询 1–3 个扩展名键（实测 12.4–49.1 ms）。
const ICON_SYNC_BUDGET: Duration = Duration::from_millis(15);

/// 后台抽图并发度：`path:` 键（每程序自身图标）走后台，4 路足以把 30 键收敛到 ~0.3–0.8 s。
const ICON_WORKER_THREADS: usize = 4;

/// 后台补齐后的通知节流窗口：窗口内至多发一次 `items_changed`，避免 30 键逐个触发重拉。
const ICON_NOTIFY_THROTTLE: Duration = Duration::from_millis(200);

/// 该缓存键是否**必须走后台**抽取（纯函数，单测锚点）。
///
/// `path:<真实路径>`（`.exe`/`.lnk`/`.msi`/`.url`）每键一次 Shell 抽取、**键数随结果条数
/// 线性增长**（30 条 → 冷缓存实测 191–704 ms）；而 `ext:` / `dir` / `noext` 键在同一次
/// 查询内大量复用（每查询仅 1–3 个新键）。故前者一律下沉后台：首屏先给类别 glyph，
/// 抽完落盘 + 进程内缓存后通知宿主重拉，替换为真实图标（协议零改动，走 §7.1）。
fn key_needs_background(key: &str) -> bool {
    key.starts_with("path:")
}

/// 同步图标预算：预算内允许一次「可能 6–25 ms」的同步抽取，余量耗尽即改投后台。
struct IconBudget {
    deadline: Instant,
}

impl IconBudget {
    fn new(limit: Duration) -> Self {
        Self {
            deadline: Instant::now() + limit,
        }
    }

    /// 是否还有余量做一次同步抽取。
    fn allows_extraction(&self) -> bool {
        Instant::now() < self.deadline
    }
}

/// 后台图标任务：`(缓存键, 取样路径)`。
type IconJob = (String, PathBuf);
/// 后台任务发送端。
type IconJobSender = mpsc::Sender<IconJob>;

/// 后台图标任务队列（惰性初始化：**首次**需要下沉时才起 worker 线程）。
static ICON_JOBS: LazyLock<Mutex<Option<IconJobSender>>> = LazyLock::new(|| Mutex::new(None));

/// 在飞键集合：同键不重复入队（一次查询 30 条里同键常见，宿主重拉还会再请求）。
static ICON_INFLIGHT: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// 上一次 `items_changed` 通知时刻（节流用；`None` = 尚未通知过）。
static ICON_LAST_NOTIFY: LazyLock<Mutex<Option<Instant>>> = LazyLock::new(|| Mutex::new(None));

/// 投递后台抽图任务（按键去重）；首次调用顺带启动 worker 线程。
fn enqueue_icon_job(key: String, sample: PathBuf) {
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
fn icon_worker_loop(rx: Arc<Mutex<mpsc::Receiver<IconJob>>>) {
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
fn notify_icons_ready() {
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
        dd_ext::notify_items_changed(Some(PAGE_ID.to_string()));
    }
}

/// 取该条目图标的 PNG 路径：进程内缓存 → （`path:` 键下沉后台 / 余量内同步抽取）。
/// 任一步失败或转为后台 → `None`（调用方回落类别 glyph，零退化）。
fn lookup_icon_png(entry: &FileEntry, budget: &IconBudget) -> Option<PathBuf> {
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
fn icon_from_png(png: Option<PathBuf>, entry: &FileEntry) -> Icon {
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
fn entry_icon(entry: &FileEntry, budget: &IconBudget) -> Icon {
    icon_from_png(lookup_icon_png(entry, budget), entry)
}

fn to_command_item(entry: &FileEntry, budget: &IconBudget) -> CommandItem {
    let path = entry.full_path();
    let pid = register_path(&path);
    // v3.3 P1（§9.2）：三个动作共享同一 pid（PATH_INDEX 单次注册），上下文菜单
    // = 打开（默认主命令）/ 显示所在目录 / 复制路径，对齐 ECP 高频三动作。
    let more =
        |id: String, title_zh: &'static str, title_en: &'static str, glyph: &str| CommandItem {
            id,
            title: tr(title_zh, title_en).to_string(),
            subtitle: None,
            icon: Some(Icon {
                kind: IconKind::Glyph,
                value: glyph.to_string(),
            }),
            section: None,
            tags: None,
            details: None,
            text_to_suggest: None,
            more_commands: None,
            command: CommandRef::Invoke,
        };
    CommandItem {
        id: format!("files.open.{pid}"),
        title: entry.name.clone(),
        subtitle: Some(path.clone()),
        // 真实 Shell 图标（`Icon::Path`）优先，失败回落类别 glyph（`entry_icon`）
        icon: Some(entry_icon(entry, budget)),
        section: Some(tr("文件", "Files").to_string()),
        // N12：目录子项携带 `dir` 标签（宿主目录行 Enter 进入浏览的判定面；
        // 协议零改动，tags 既有字段——search-file.md v3.14）。
        tags: Some(if entry.is_dir {
            vec!["files".to_string(), "dir".to_string()]
        } else {
            vec!["files".to_string()]
        }),
        details: Some(Details {
            title: entry.name.clone(),
            body: format!(
                "{} · {}",
                human_size(entry.size),
                if entry.modified_raw.is_empty() {
                    "-".to_string()
                } else {
                    entry.modified_raw.clone()
                }
            ),
            metadata: None,
        }),
        text_to_suggest: None,
        more_commands: Some(vec![
            more(
                format!("files.reveal.{pid}"),
                "显示所在目录",
                "Show in folder",
                "\u{E8DA}", // FolderOpen，与宿主静态菜单「打开所在位置」同字形
            ),
            more(
                format!("files.copy.{pid}"),
                "复制路径",
                "Copy path",
                "\u{E8C8}", // Copy，与宿主静态菜单「复制路径」同字形
            ),
        ]),
        command: CommandRef::Invoke,
    }
}

/// Everything 可用的空查询提示（旧文案逐位不变）。
fn hint_item() -> CommandItem {
    hint_item_with_subtitle(tr("Everything 已就绪", "Everything is ready"))
}

/// 空查询提示：副标题按本地索引状态选择（方案 §5.7）。
fn hint_item_with_subtitle(subtitle: &str) -> CommandItem {
    CommandItem {
        id: "files.hint".into(),
        title: tr("输入关键词搜索文件", "Type to search files").into(),
        subtitle: Some(subtitle.to_string()),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

/// 本地索引状态 → 空查询副标题文案（方案 §5.7）。
fn hint_subtitle(status: search_index::LocalStatus) -> &'static str {
    use search_index::LocalStatus;
    match status {
        LocalStatus::Ready => tr("本地索引已就绪", "Local index is ready"),
        LocalStatus::ReadyTruncated => tr(
            "本地索引已就绪（已达条目上限）",
            "Local index is ready (entry limit reached)",
        ),
        LocalStatus::Loading | LocalStatus::Deferred => {
            tr("本地索引准备中", "Local index is preparing")
        }
        LocalStatus::Failed | LocalStatus::Disabled => {
            tr("输入关键词搜索文件", "Type to search files")
        }
    }
}

/// Everything 与本地索引都不可用时的引导项（方案 §5.7 文案）。
fn guide_item() -> CommandItem {
    CommandItem {
        id: "files.guide".into(),
        title: tr(
            "未检测到 Everything，本地索引也不可用",
            "Everything not detected and local index unavailable",
        )
        .into(),
        subtitle: Some(
            tr(
                "请安装并运行 Everything，或检查桌面 / 文档 / 下载目录是否可读",
                "Install and run Everything, or check that Desktop / Documents / Downloads are readable",
            )
            .into(),
        ),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

fn error_item(msg: &str) -> CommandItem {
    CommandItem {
        id: "files.error".into(),
        title: tr("文件搜索出错", "File search error").into(),
        subtitle: Some(msg.to_string()),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

// ─── ExtensionSpec ─────────────────────────────────────────────────

// R-24（2026-09-30）：`f ` 前缀直达 2026-09-19 已移除（search.md §2 ⚠），
// 自述与 top_level 副标题同步更正为 Ctrl+F 口径——描述一旦上屏即误导。
// 双语文案提为常量：r24 单测对 zh/en 四条同时锚定（进程级语言一次只取其一）。
const EXT_DESC_ZH: &str = "基于 Everything 的本地文件搜索（Ctrl+F 一键直达）";
const EXT_DESC_EN: &str = "Local file search powered by Everything (Ctrl+F to jump in)";
const TOP_LEVEL_SUBTITLE_ZH: &str = "输入关键词搜索本地文件（或按 Ctrl+F 直达）";
const TOP_LEVEL_SUBTITLE_EN: &str =
    "Type a query to search local files (or press Ctrl+F to jump in)";

fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: EXT_ID,
        display_name: tr("文件搜索", "File Search"),
        description: tr(EXT_DESC_ZH, EXT_DESC_EN),
        frozen: false, // 结果随 query 变化，不可冻结缓存
        has_fallback: true,
        // v3.3 P1：复制路径动作需要剪贴板能力——依据能力前置规则（§7.4），
        // 未声明的 host/* 请求将被宿主回 -32601，故 spec 与 manifest 必须同步
        //（一致性断言见 tests::spec_manifest_capabilities_consistent）。
        capabilities: &[
            METHOD_HOST_OPEN_URL,
            METHOD_HOST_SHOW_STATUS,
            METHOD_HOST_SET_CLIPBOARD,
        ],
        log_tag: "dd-ext-filesearch",
        top_level: top_level_commands,
        fallback: Some(fallback_commands),
        invoke: handle_invoke,
        pages: Some(get_file_items),
    }
}

fn top_level_commands() -> Vec<CommandItem> {
    vec![CommandItem {
        id: "files.search".into(),
        title: tr("文件搜索", "File Search").into(),
        subtitle: Some(tr(TOP_LEVEL_SUBTITLE_ZH, TOP_LEVEL_SUBTITLE_EN).into()),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: Some(vec!["files".to_string()]),
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Page {
            page_id: PAGE_ID.into(),
        },
    }]
}

fn fallback_commands() -> Vec<CommandItem> {
    vec![CommandItem {
        id: "files.search.query".into(),
        title: tr("在文件中搜索 {query}", "Search files for {query}").into(),
        subtitle: Some(
            tr(
                "用 Everything 搜索本地文件",
                "Search local files with Everything",
            )
            .into(),
        ),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: Some(vec!["files".to_string()]),
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Page {
            page_id: PAGE_ID.into(),
        },
    }]
}

/// §6.3 子页内容构造器：返回 `files.results` 页的当前查询文件项。
fn get_file_items(params: &GetItemsParams) -> GetItemsResult {
    let t_start = Instant::now();
    let available = everything_available();
    let probe_ms = elapsed_ms(t_start);
    let result = get_file_items_with(params, available);
    let t = take_timing();
    // O7 A-33-05 定因：每次 `get_items` 输出一行分段计时（debug；默认级别即可见）。
    log::debug!(
        "[dd-ext-filesearch] get_items 计时: kind={} total={:.2}ms probe={:.2}ms channel={} query={:.2}ms score={:.2}ms icon={:.2}ms items={}",
        t.kind,
        elapsed_ms(t_start),
        probe_ms,
        if t.channel.is_empty() { "none" } else { t.channel },
        t.query_ms,
        t.score_ms,
        t.icon_ms,
        t.items
    );
    result
}

/// N12（2026-11-22）：目录浏览——`search_text` 形如「存在的目录路径」时返回
/// 该目录直接子项（纯 `read_dir`，条目上限 `limit`）。目录不存在 / 读取失败 →
/// `None`（调用方回落常规搜索）；排序 = 名称（浏览语义，非评分）；条目上限
/// 沿用 `RESULT_LIMIT`（search-file.md v3.14 权威口径）。fixture 可单测。
fn list_dir_children(dir_query: &str, limit: usize) -> Option<Vec<FileEntry>> {
    let trimmed = dir_query.trim_end_matches(['\\', '/']);
    let mut base = trimmed.to_string();
    // 盘符根归一化："C:" → "C:\"（Path 语义下 "C:" 解析为该盘当前目录）；
    // 全分隔符查询（"C:\"）trim 后为 "C:" 同样落入本分支。
    if base.len() == 2 && base.as_bytes()[1] == b':' {
        base.push('\\');
    }
    let p = std::path::Path::new(&base);
    if !p.is_dir() {
        return None;
    }
    let mut out: Vec<FileEntry> = std::fs::read_dir(p)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = md.is_dir();
            Some(FileEntry {
                dir: base.clone(),
                name,
                size: if is_dir { 0 } else { md.len() },
                modified: md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
                modified_raw: chrono::DateTime::<chrono::Local>::from(md.modified().ok()?)
                    .format("%Y-%m-%d %H:%M")
                    .to_string(),
                is_dir,
            })
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out.truncate(limit);
    Some(out)
}

/// 本地索引数据源注入模式（仅内部/测试可见，不涉及协议）。
enum LocalIndexMode {
    /// 生产：使用进程级本地索引状态机。
    Global,
    /// 关闭本地索引：回落引导项（测试/CI 注入用；生产关闭由状态机自行处理）。
    #[cfg(test)]
    Disabled,
    /// 单测：注入预构建索引，不依赖全局状态。
    #[cfg(test)]
    Prebuilt(Arc<search_index::Index>),
    /// 单测：强制「构建中」分支。
    #[cfg(test)]
    ForcedBuilding,
}

fn local_status(mode: &LocalIndexMode) -> search_index::LocalStatus {
    match mode {
        LocalIndexMode::Global => search_index::status(),
        #[cfg(test)]
        LocalIndexMode::Disabled => search_index::LocalStatus::Disabled,
        #[cfg(test)]
        LocalIndexMode::Prebuilt(index) => search_index::status_of(index),
        #[cfg(test)]
        LocalIndexMode::ForcedBuilding => search_index::LocalStatus::Loading,
    }
}

/// 可用性注入版（§9.3 L1：单测不依赖 Everything/es.exe——离线确定性）。
fn get_file_items_with(params: &GetItemsParams, available: bool) -> GetItemsResult {
    get_file_items_with_sources(params, available, LocalIndexMode::Global)
}

fn get_file_items_with_sources(
    params: &GetItemsParams,
    available: bool,
    local: LocalIndexMode,
) -> GetItemsResult {
    let query = params.search_text.as_deref().unwrap_or("").trim();
    if query.is_empty() {
        // available=true 保持旧文案逐位不变；否则按本地索引状态选择副标题。
        let items = if available {
            vec![hint_item()]
        } else {
            vec![hint_item_with_subtitle(hint_subtitle(local_status(&local)))]
        };
        patch_timing(|t| {
            t.kind = "hint";
            t.channel = "none";
            t.query_ms = 0.0;
            t.score_ms = 0.0;
            t.icon_ms = 0.0;
            t.items = items.len();
        });
        return GetItemsResult {
            items,
            has_more_items: false,
            is_loading: false,
        };
    }
    // N12（2026-11-22）：目录浏览分支——search_text = 存在的目录路径（尾部 `\`
    // 可省）→ 直接子项。**置于 !available 之前**：纯 `read_dir` 零 Everything
    // 依赖，Everything 不可用时目录浏览仍可用；目录不存在 → 回落常规链路
    // （容错非契约，search-file.md v3.14 权威口径）。
    if let Some(children) = list_dir_children(query, RESULT_LIMIT) {
        let t_icon = Instant::now();
        let budget = IconBudget::new(ICON_SYNC_BUDGET);
        let items: Vec<CommandItem> = children
            .iter()
            .map(|e| to_command_item(e, &budget))
            .collect();
        let icon_ms = elapsed_ms(t_icon);
        patch_timing(|t| {
            t.kind = "dir";
            t.channel = "none";
            t.score_ms = 0.0;
            t.icon_ms = icon_ms;
            t.items = items.len();
        });
        return GetItemsResult {
            items,
            has_more_items: false,
            is_loading: false,
        };
    }
    if !available {
        return local_items(query, &local);
    }
    match search(query, RESULT_LIMIT) {
        Ok(entries) => {
            let t_score = Instant::now();
            // matcher / 近期阈值每查询构造一次（原逐条构造，见 score 文档注释）
            let matcher = SkimMatcherV2::default();
            let recency_floor = now_7days_unix();
            let mut scored: Vec<(f64, FileEntry)> = entries
                .into_iter()
                .map(|e| (score(&e, query, &matcher, recency_floor), e))
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let score_ms = elapsed_ms(t_score);
            // 结果项构造（含真实图标取用）单独计时：icon_ms 的引入把「评分」与
            // 「构造/取图」拆开，便于判断图标缓存是否真的生效（2026-09-19）。
            let t_icon = Instant::now();
            // E1（2026-09-19）：同步路径受 [`ICON_SYNC_BUDGET`] 约束，且 `path:` 键
            // （exe/lnk/msi/url）一律下沉后台 —— 冷缓存实测该档 191–704 ms，是首屏
            // 唯一的大头；扩展名键同键复用，实测 12.4–49.1 ms，留在同步路径。
            let budget = IconBudget::new(ICON_SYNC_BUDGET);
            let items: Vec<CommandItem> = scored
                .into_iter()
                .take(RESULT_LIMIT)
                .map(|(_, e)| to_command_item(&e, &budget))
                .collect();
            let icon_ms = elapsed_ms(t_icon);
            patch_timing(|t| {
                t.kind = "results";
                t.score_ms = score_ms;
                t.icon_ms = icon_ms;
                t.items = items.len();
            });
            GetItemsResult {
                items,
                has_more_items: false,
                is_loading: false,
            }
        }
        Err(e) => {
            let items = vec![error_item(&e.to_string())];
            patch_timing(|t| {
                t.kind = "error";
                t.score_ms = 0.0;
                t.icon_ms = 0.0;
                t.items = items.len();
            });
            GetItemsResult {
                items,
                has_more_items: false,
                is_loading: false,
            }
        }
    }
}

/// Everything 与本地索引均不可用时的引导结果（guide 计时与旧行为逐位一致）。
fn guide_result() -> GetItemsResult {
    let items = vec![guide_item()];
    patch_timing(|t| {
        t.kind = "guide";
        t.channel = "none";
        t.query_ms = 0.0;
        t.score_ms = 0.0;
        t.icon_ms = 0.0;
        t.items = items.len();
    });
    GetItemsResult {
        items,
        has_more_items: false,
        is_loading: false,
    }
}

/// 本地索引命中 → `FileEntry`（Unix 秒 → `%Y-%m-%d %H:%M`；0 = 未知留空）。
fn file_entry_from_hit(hit: search_index::LocalHit) -> FileEntry {
    // 缓存是本地可写数据：越界时间不得 panic（评审发现）。SystemTime 在
    // Windows 上会因 FILETIME 上限溢出而返回 None，但 Unix 能表示远超
    // chrono 范围的值，`DateTime::from(SystemTime)` 会 panic——因此先按
    // chrono 可本地化的上限（9999-12-31）截断，再用返回 Option 的构造器。
    const MAX_MTIME_SECS: i64 = 253_402_300_799;
    let modified_raw = if hit.modified > 0 && hit.modified <= MAX_MTIME_SECS {
        DateTime::<Utc>::from_timestamp(hit.modified, 0)
            .map(|utc| {
                utc.with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    FileEntry {
        name: hit.name,
        dir: hit.dir,
        size: hit.size,
        modified: hit.modified,
        modified_raw,
        is_dir: hit.is_dir,
    }
}

/// `truncated=true` 时追加到结果末尾的提示项（不注册路径、不执行文件动作）。
fn index_truncated_item(max_entries: usize) -> CommandItem {
    CommandItem {
        id: "files.index_truncated".into(),
        title: tr(
            "本地索引已达条目上限",
            "Local index reached its entry limit",
        )
        .into(),
        subtitle: Some(
            tr(
                "结果可能不完整；当前上限 {max} 条",
                "Results may be incomplete; current limit is {max}",
            )
            .replace("{max}", &max_entries.to_string()),
        ),
        icon: Some(Icon {
            kind: IconKind::Glyph,
            value: GLYPH_SEARCH.to_string(),
        }),
        section: Some(tr("文件", "Files").into()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

/// `available=false` 的本地索引分支（方案 §4.1 / §5.7）。
fn local_items(query: &str, local: &LocalIndexMode) -> GetItemsResult {
    let t_query = Instant::now();
    let result = match local {
        LocalIndexMode::Global => search_index::search(query),
        #[cfg(test)]
        LocalIndexMode::Disabled => search_index::LocalSearch::Disabled,
        #[cfg(test)]
        LocalIndexMode::Prebuilt(index) => search_index::search_in(index, query),
        #[cfg(test)]
        LocalIndexMode::ForcedBuilding => search_index::LocalSearch::Building,
    };
    let query_ms = elapsed_ms(t_query);

    match result {
        search_index::LocalSearch::Ready {
            hits,
            truncated,
            max_entries,
        } => {
            let t_score = Instant::now();
            // 与 Everything 路径复用同一个 `score()`，保证排序语义单一来源。
            let matcher = SkimMatcherV2::default();
            let recency_floor = now_7days_unix();
            let mut scored: Vec<(f64, FileEntry)> = hits
                .into_iter()
                .map(|hit| {
                    let entry = file_entry_from_hit(hit);
                    let value = score(&entry, query, &matcher, recency_floor);
                    (value, entry)
                })
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let score_ms = elapsed_ms(t_score);

            let t_icon = Instant::now();
            let budget = IconBudget::new(ICON_SYNC_BUDGET);
            let mut items: Vec<CommandItem> = scored
                .into_iter()
                .take(RESULT_LIMIT)
                .map(|(_, entry)| to_command_item(&entry, &budget))
                .collect();
            let icon_ms = elapsed_ms(t_icon);
            if truncated {
                log::warn!(
                    "[dd-ext-filesearch] 本地索引已达条目上限 max={max_entries}，结果可能不完整"
                );
                // 提示项不占 RESULT_LIMIT：文件项最多 30 条 + 1 条提示。
                items.push(index_truncated_item(max_entries));
            }
            patch_timing(|t| {
                t.kind = "results";
                t.channel = "local";
                t.query_ms = query_ms;
                t.score_ms = score_ms;
                t.icon_ms = icon_ms;
                t.items = items.len();
            });
            GetItemsResult {
                items,
                has_more_items: false,
                is_loading: false,
            }
        }
        search_index::LocalSearch::Building => {
            patch_timing(|t| {
                t.kind = "loading";
                t.channel = "local";
                t.query_ms = query_ms;
                t.score_ms = 0.0;
                t.icon_ms = 0.0;
                t.items = 0;
            });
            GetItemsResult {
                items: Vec::new(),
                has_more_items: false,
                is_loading: true,
            }
        }
        search_index::LocalSearch::Unavailable | search_index::LocalSearch::Disabled => {
            guide_result()
        }
    }
}

// ─── v3.3 P1：上下文菜单动作（显示所在目录 / 复制路径）────────────────

/// 「显示所在目录」路径合法性（纯函数，单测锚点）。
///
/// S-08（2026-09-24）收紧：路径来自 Everything 索引（文件名可被攻击者构造），
/// 将被拼进 `explorer /select,"<path>"` 的**原始命令行**，故除双引号外一并拒绝：
/// - 双引号 `"`：与手写引号冲突（原始缺陷面）；
/// - 控制字符（含 `\n`/`\r`/`\t` 与 0x7F）：可切断/伪造命令行参数边界；
/// - `%` 与 `^`：cmd 层环境变量展开与转义歧义字符（explorer 命令行经
///   shell 层解析时存在二次解释面）。
///
/// 合法文件名几乎不含 `%`/`^`（误伤面可忽略；确有此类文件时用户仍可
/// 「复制路径」后手工打开）。更彻底的 `SHOpenFolderAndSelectItems` COM
/// 路线（不经命令行）列为后续可选项，未在本轮实施。
fn valid_reveal_path(path: &str) -> bool {
    !path.is_empty()
        && !path
            .chars()
            .any(|c| c == '"' || c == '%' || c == '^' || c.is_control())
}

/// 执行「显示所在目录」。
///
/// Windows 必须 `CommandExt::raw_arg`：Rust 默认给含空格参数自动加引号，与
/// 手写的 `/select,"..."` 引号叠加会导致含空格路径解析异常（§9.2 P1.4 引号坑）。
/// 非 Windows 平台无 explorer 语义，回退打开父目录（xdg-open）。
#[cfg(windows)]
fn spawn_reveal(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !valid_reveal_path(path) {
        return Err(tr("路径不合法", "Invalid path").to_string());
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn spawn_reveal(path: &str) -> Result<(), String> {
    if !valid_reveal_path(path) {
        return Err(tr("路径不合法", "Invalid path").to_string());
    }
    let Some(parent) = std::path::Path::new(path)
        .parent()
        .and_then(|p| p.to_str())
        .map(str::to_string)
    else {
        return Err(tr("路径不合法", "Invalid path").to_string());
    };
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// reveal/copy 的**纯决策**（不执行副作用，单测不拉起 explorer / 不碰剪贴板，
/// §9.3 L1）：前缀 + pid 数字 + pid 在索引中 + `context.selected_item_id`
/// 冗余一致，任一失败即拒绝。成功返回（动作前缀，路径）。
fn resolve_path_action(
    prefix: &'static str,
    pid_str: &str,
    context: Option<&dd_protocol::messages::InvokeContext>,
) -> Result<(&'static str, String), ()> {
    let Ok(pid) = pid_str.parse::<u64>() else {
        return Err(());
    };
    // pid 已嵌入 id；selected_item_id 仅作冗余校验（应指向同 pid 的主命令）
    if let Some(ctx) = context {
        if let Some(sel) = &ctx.selected_item_id {
            if *sel != format!("files.open.{pid}") {
                return Err(());
            }
        }
    }
    let Some(path) = lookup_path(pid) else {
        return Err(());
    };
    if prefix == "files.reveal." && !valid_reveal_path(&path) {
        return Err(());
    }
    Ok((prefix, path))
}

fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
    // v3.3 P1：上下文菜单动作路由（files.reveal.{pid} / files.copy.{pid}）。
    for prefix in ["files.reveal.", "files.copy."] {
        if let Some(pid_str) = params.id.strip_prefix(prefix) {
            return match resolve_path_action(prefix, pid_str, params.context.as_ref()) {
                // 拒绝：明确 Toast，无副作用（§9.2 P1.3）
                Err(()) => (
                    CommandResult::ShowToast {
                        message: tr("路径已失效，请重新搜索", "Path is stale — search again")
                            .to_string(),
                        duration_ms: Some(2000),
                    },
                    Vec::new(),
                ),
                Ok(("files.reveal.", path)) => match spawn_reveal(&path) {
                    Ok(()) => (CommandResult::Dismiss, Vec::new()),
                    Err(e) => (
                        CommandResult::ShowToast {
                            message: tr("打开所在目录失败：", "Failed to reveal: ").to_string()
                                + &e,
                            duration_ms: Some(2500),
                        },
                        Vec::new(),
                    ),
                },
                Ok((_, path)) => (
                    // 复制路径：Toast 先回，剪贴板副作用由运行时在响应后按序发送
                    CommandResult::ShowToast {
                        message: tr("路径已复制", "Path copied").to_string(),
                        duration_ms: Some(2000),
                    },
                    vec![Effect::HostRequest {
                        method: METHOD_HOST_SET_CLIPBOARD,
                        params: serde_json::json!({ "text": path }),
                    }],
                ),
            };
        }
    }
    if let Some(n_str) = params.id.strip_prefix("files.open.") {
        if let Ok(n) = n_str.parse::<u64>() {
            if let Some(path) = lookup_path(n) {
                let url = path_to_file_url(&path);
                return (
                    CommandResult::Dismiss,
                    vec![Effect::HostRequest {
                        method: METHOD_HOST_OPEN_URL,
                        params: serde_json::json!({ "url": url }),
                    }],
                );
            }
        }
    }
    // 静态占位项点击：不落回通用「未知命令」（§7.4 已知边界修复）——给出与该项
    // 含义匹配的提示：hint = 需先输入关键词；guide/error = Everything/错误说明。
    match params.id.as_str() {
        "files.hint" => (
            CommandResult::ShowToast {
                message: tr(
                    "请在搜索框输入关键词后回车",
                    "Type a keyword in the search box and press Enter",
                )
                .to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
        "files.guide" => (
            CommandResult::ShowToast {
                message: tr(
                    "未检测到 Everything，本地索引也不可用：请安装并运行 Everything，或检查桌面 / 文档 / 下载目录",
                    "Everything not detected and local index unavailable — install/run Everything or check Desktop / Documents / Downloads",
                )
                .to_string(),
                duration_ms: Some(3000),
            },
            Vec::new(),
        ),
        "files.index_truncated" => {
            let max = search_index::configured_max_entries();
            (
                CommandResult::ShowToast {
                    message: tr(
                        "本地索引已达 {max} 条上限；可用 DDRUN_INDEX_MAX_ENTRIES 调大后重启",
                        "Local index reached its {max}-entry limit; raise DDRUN_INDEX_MAX_ENTRIES and restart",
                    )
                    .replace("{max}", &max.to_string()),
                    duration_ms: Some(3000),
                },
                Vec::new(),
            )
        }
        "files.error" => (
            CommandResult::ShowToast {
                message: tr(
                    "文件搜索出现错误，请查看详情",
                    "File search hit an error — see the item details",
                )
                .to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
        _ => (
            CommandResult::ShowToast {
                message: tr("未知命令", "Unknown command").to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
    }
}

fn main() {
    // T7：日志后端先初始化（幂等），再启动本地索引预热，避免预热线程早期日志丢失。
    dd_protocol::logging::init();
    search_index::warm_start();
    run(&spec());
}

#[cfg(test)]
mod tests {
    use super::*;
    use dd_protocol::model::Sender;

    /// CI 诊断（临时）：挂 `AddVectoredExceptionHandler`（**首轮**向量化异常处理），
    /// 把致命异常（`0xc0000005` AV / 栈溢出 / 堆损坏 / 快速失败）的**模块 + 地址**
    /// 追加进 `%TEMP%\ddrun-av-probe.txt` 并打到 stderr。
    ///
    /// 背景：windows-gnu job 的 core 步里本二进制稳定 `0xc0000005` 退出（整仓跑必现、
    /// 单跑本二进制不现），但 WER LocalDumps 不产出 `.dmp`、Application 日志也无 1000/1001。
    ///
    /// **为什么不用 `SetUnhandledExceptionFilter`**：本机实测该 filter 在 Rust 进程里
    /// 根本不触发（本地最小复现：`RaiseException(0xc0000005)` 与自定义码都直接退出，
    /// 回调零调用）——Rust std 初始化时 `SetErrorMode(SEM_NOGPFAULTERRORBOX)`，按
    /// Win32 文档这会让末级 filter 与 WER 一并跳过；VEH 是首轮、必然被调用，故改用它。
    /// 定案后应删除本诊断（不留常驻测试）。
    #[cfg(windows)]
    #[test]
    fn aaa_av_probe_installs_vectored_handler() {
        use windows_sys::Win32::System::Diagnostics::Debug::{
            AddVectoredExceptionHandler, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
        };
        use windows_sys::Win32::System::LibraryLoader::{
            GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        };

        // 只记「进程必死」的码：AV / 栈溢出 / 堆损坏 / fail-fast。其余（C++ 异常
        // 0xe06d7363、调试断点等）是正常控制流，记了只会刷屏。
        // `ExceptionCode` 在 windows-sys 里是 `i32`，故按有符号存常量。
        const FATAL: [i32; 4] = [
            0xc000_0005u32 as i32,
            0xc000_00fdu32 as i32,
            0xc000_0374u32 as i32,
            0xc000_0409u32 as i32,
        ];

        unsafe extern "system" fn veh(info: *mut EXCEPTION_POINTERS) -> i32 {
            if info.is_null() {
                return EXCEPTION_CONTINUE_SEARCH;
            }
            let rec = (*info).ExceptionRecord;
            if rec.is_null() {
                return EXCEPTION_CONTINUE_SEARCH;
            }
            let code = (*rec).ExceptionCode;
            if !FATAL.contains(&code) {
                return EXCEPTION_CONTINUE_SEARCH;
            }
            let addr = (*rec).ExceptionAddress;
            let mut text = format!("[av-probe] code=0x{code:08x} address={addr:p}\n");
            let mut hmod = std::ptr::null_mut();
            let ok = GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                addr as *const u16,
                &mut hmod,
            );
            if ok != 0 {
                let mut buf = [0u16; 1024];
                let n = GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize;
                text.push_str(&format!(
                    "module={}\n",
                    String::from_utf16_lossy(&buf[..n.min(buf.len())])
                ));
            }
            // `GetModuleHandleExW` 在 CI 里回 0（拿不到模块名），改用 Toolhelp 模块快照
            // 按 **[base, base+size)** 命中，顺带给出 offset——offset 与 ASLR 无关，
            // 多个 run 之间可直接比对。
            {
                use windows_sys::Win32::Foundation::CloseHandle;
                use windows_sys::Win32::System::Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W,
                    TH32CS_SNAPMODULE,
                };
                use windows_sys::Win32::System::Threading::GetCurrentProcessId;

                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, GetCurrentProcessId());
                if snap != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
                    let mut me: MODULEENTRY32W = std::mem::zeroed();
                    me.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
                    let mut more = Module32FirstW(snap, &mut me) != 0;
                    while more {
                        let base = me.modBaseAddr as usize;
                        let end = base + me.modBaseSize as usize;
                        let at = addr as usize;
                        let name_len = me
                            .szModule
                            .iter()
                            .position(|c| *c == 0)
                            .unwrap_or(me.szModule.len());
                        let name = String::from_utf16_lossy(&me.szModule[..name_len]);
                        if at >= base && at < end {
                            text.push_str(&format!(
                                "hit module={name} base={base:#x} offset={:#x}\n",
                                at - base
                            ));
                        }
                        more = Module32NextW(snap, &mut me) != 0;
                    }
                    CloseHandle(snap);
                }
            }
            // RIP / 栈 / 归属区域：全部走 `VirtualQuery`（只读内存描述符，不碰 loader lock；
            // 上一轮 `GetModuleHandleExW` 与 ToolHelp 都回空，怀疑崩溃时 loader lock 被持有）。
            // `ExceptionAddress` 是**出错指令地址**；DEP（`info[0]=8`）时它等于 `info[1]`。
            {
                use windows_sys::Win32::System::Memory::{
                    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE, MEM_MAPPED,
                    MEM_PRIVATE,
                };
                let fault = (*rec).ExceptionInformation[1];
                let ctx = (*info).ContextRecord;
                let (rip, rsp) = if ctx.is_null() {
                    (addr as usize, 0usize)
                } else {
                    ((*ctx).Rip as usize, (*ctx).Rsp as usize)
                };
                text.push_str(&format!(
                    "rip={rip:#x} fault={fault:#x} tid={}\n",
                    windows_sys::Win32::System::Threading::GetCurrentThreadId()
                ));
                let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                let q = VirtualQuery(
                    rip as *const core::ffi::c_void,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                );
                if q != 0 {
                    let base = mbi.AllocationBase as usize;
                    let kind = match mbi.Type {
                        MEM_IMAGE => "image",
                        MEM_MAPPED => "mapped",
                        MEM_PRIVATE => "private",
                        _ => "other",
                    };
                    text.push_str(&format!(
                        "rip_region alloc={base:#x} off={:#x} type={kind} state={:#x} protect={:#x}\n",
                        rip.wrapping_sub(base),
                        mbi.State,
                        mbi.Protect
                    ));
                    if rsp != 0 {
                        // 栈上的返回地址链：离线用 addr2line 对同一 exe 符号化
                        let mut words = String::from("stack:");
                        for i in 0..24usize {
                            let p = (rsp + i * 8) as *const usize;
                            let v = unsafe { core::ptr::read_unaligned(p) };
                            words.push_str(&format!(" {v:#x}"));
                        }
                        text.push_str(&words);
                        text.push('\n');
                        // 主模块基址取自 PEB.ImageBaseAddress（只读内存，不碰 loader lock），
                        // 再在当前栈区间内扫出落在 exe 映像里的返回地址 → 直接给 exe 内偏移，
                        // 用随产物带走的 _crashed_exe.exe 可离线 addr2line。
                        #[cfg(target_arch = "x86_64")]
                        {
                            let peb: *const u8;
                            unsafe {
                                core::arch::asm!("mov {}, gs:[0x60]", out(reg) peb, options(nostack, readonly));
                            }
                            let exe_base = unsafe { *(peb.add(0x10) as *const usize) };
                            text.push_str(&format!("exe_base={exe_base:#x}\n"));
                            // 只在 rsp 所在的可读区域内扫，避免把探针自己再掀翻
                            let mut smbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                            if VirtualQuery(
                                rsp as *const core::ffi::c_void,
                                &mut smbi,
                                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                            ) != 0
                                && smbi.State == MEM_COMMIT
                            {
                                let low = rsp;
                                let high = (smbi.BaseAddress as usize + smbi.RegionSize)
                                    .min(rsp + 64 * 1024);
                                let mut hits = String::new();
                                let mut off = low;
                                while off + 8 <= high {
                                    let v =
                                        unsafe { core::ptr::read_unaligned(off as *const usize) };
                                    if v >= exe_base && v < exe_base + 0x0800_0000 {
                                        hits.push_str(&format!(" +0x{:x}", v - exe_base));
                                    }
                                    off += 8;
                                }
                                text.push_str(&format!("exe_frames:{hits}\n"));
                            }
                        }
                    }
                }
            }
            for (idx, arg) in (*rec).ExceptionInformation.iter().enumerate() {
                if *arg != 0 {
                    text.push_str(&format!("info[{idx}]=0x{arg:x}\n"));
                }
            }
            let path = std::env::temp_dir().join("ddrun-av-probe.txt");
            let mut all = std::fs::read_to_string(&path).unwrap_or_default();
            all.push_str(&text);
            let _ = std::fs::write(&path, all.as_bytes());
            // 同时写到 CI 会上传的 artifact 目录（`target/test-results/**`）：
            // 崩溃线程的被捕获输出拿不回来，只能靠落盘文件取证。
            let ci = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/test-results/_av-probe.txt");
            if let Some(dir) = ci.parent() {
                let _ = std::fs::create_dir_all(dir);
                // 带上崩溃的那份 exe（含 DWARF），离线用 addr2line 把 rip/栈地址符号化。
                if let Ok(exe) = std::env::current_exe() {
                    let dst = dir.join("_crashed_exe.exe");
                    if !dst.exists() {
                        let _ = std::fs::copy(exe, dst);
                    }
                }
            }
            let mut all = std::fs::read_to_string(&ci).unwrap_or_default();
            all.push_str(&text);
            let _ = std::fs::write(&ci, all.as_bytes());
            eprint!("{text}");
            // 已释放映像的归属：直接走 PEB 的 Ldr 模块链表（纯内存读），把每个模块的
            // [base, base+size) 与名字都记下来——rip 若落在某个模块的地址区间内但页面
            // 已是 MEM_FREE，就说明该模块正在被卸载（分节逐段解映射）。
            // 先落盘再走链表：链表万一被写坏，也只会丢这一段。
            {
                let mods = unsafe { module_map_text(addr as usize) };
                for path in [&path, &ci] {
                    let mut all = std::fs::read_to_string(path).unwrap_or_default();
                    all.push_str(&mods);
                    let _ = std::fs::write(path, all.as_bytes());
                }
            }
            // 关键取证：VEH 跑在**出错线程**上，`force_capture` 拿到的就是崩溃调用栈
            // （std 自带符号化，会打印 `dd_ext_search::…` 这类函数名）。
            // 先把原始码/地址落盘（上一段），符号化万一自身出问题也不至于全丢。
            let bt = std::backtrace::Backtrace::force_capture();
            let bt_text = format!("backtrace:\n{bt}\n");
            for path in [&path, &ci] {
                let mut all = std::fs::read_to_string(path).unwrap_or_default();
                all.push_str(&bt_text);
                let _ = std::fs::write(path, all.as_bytes());
            }
            EXCEPTION_CONTINUE_SEARCH
        }

        // `1` = 首轮（先于调试器/SEH 搜索之外的其它 VEH）；返回非空表示挂上。
        let handle = unsafe { AddVectoredExceptionHandler(1, Some(veh)) };
        assert!(!handle.is_null(), "VEH 注册失败");
    }

    /// 走 PEB 的 Ldr 链表，输出命中/最接近 `target` 的模块（崩溃诊断专用）。
    ///
    /// 只读内存：用于判断某个地址是否落在「已开始解映射、但仍在模块链表里」的区间
    /// —— 即 DLL 正在被别的线程卸载。
    #[cfg(all(windows, target_arch = "x86_64"))]
    unsafe fn module_map_text(target: usize) -> String {
        let peb: *const u8;
        core::arch::asm!("mov {}, gs:[0x60]", out(reg) peb, options(nostack, readonly));
        if peb.is_null() {
            return String::from("modules: <no peb>\n");
        }
        let ldr = *peb.add(0x18).cast::<*const u8>();
        if ldr.is_null() {
            return String::from("modules: <no ldr>\n");
        }
        let head = ldr.add(0x10);
        let mut cur = *head.cast::<*const u8>();
        let mut out = String::new();
        let mut total = 0usize;
        let mut best: Option<(usize, usize, String)> = None;
        while !cur.is_null() && cur != head && total < 512 {
            total += 1;
            let e = cur;
            let base = *e.add(0x30).cast::<usize>();
            let size = *e.add(0x40).cast::<u32>() as usize;
            let us = e.add(0x58);
            let len = *us.cast::<u16>() as usize;
            let buf = *us.add(0x8).cast::<*const u16>();
            let name = if !buf.is_null() && len > 0 && len < 260 {
                String::from_utf16_lossy(std::slice::from_raw_parts(buf, len / 2))
            } else {
                String::from("?")
            };
            let end = base + size.max(1);
            if target >= base && target < end {
                out.push_str(&format!("containing: {base:#x}+{size:#x} {name}\n"));
            }
            if end <= target && best.as_ref().is_none_or(|(b, _, _)| base > *b) {
                best = Some((base, end, name));
            }
            cur = *e.cast::<*const u8>();
        }
        out.push_str(&format!("modules_total={total}\n"));
        if let Some((base, end, name)) = best {
            out.push_str(&format!(
                "below: {base:#x}-{end:#x} {name} gap={:#x}\n",
                target.saturating_sub(end)
            ));
        }
        out
    }

    /// 共享 [`PATH_INDEX`] 的用例串行锁（2026-09-19 修）。
    ///
    /// `path_index_evicts_beyond_capacity` 会注册 `PATH_INDEX_CAP + 20` 条路径，而
    /// 淘汰按 **id 阈值**执行 → 它会把**并行用例刚刚注册的 pid 一并清掉**
    /// （症状：`invoke_copy…` 断言「恰好一条剪贴板副作用」得到 0 条）。
    /// 该竞态此前偶发；本批给 `to_command_item` 接入真实图标取用后，用例窗口被拉长
    /// → 每次并行运行必现（实测 5/5 失败、`--skip` 该用例 3/3 通过、单线程 48/48 通过）。
    /// 修法：凡**读回**索引内容的用例统一持锁（仅测试代码，生产逻辑零改动）。
    static PATH_INDEX_TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    /// 取串行锁（中毒视为已释放：单测失败不应连锁拖垮后续用例）。
    fn path_index_guard() -> std::sync::MutexGuard<'static, ()> {
        PATH_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// R-06：持锁线程 panic 制造中毒后，`PATH_INDEX` 主路径经 `into_inner()`
    /// 取回数据仍可读写（sidecar 不因锁中毒级联 panic 退出）。
    #[test]
    fn r06_sidecar_poisoned_lock() {
        let _g = path_index_guard();
        let pre_id = register_path("pre");
        // 持锁线程内 panic → Mutex 中毒
        let joined = std::thread::spawn(|| {
            let _guard = PATH_INDEX.lock().unwrap_or_else(|e| e.into_inner());
            panic!("poison the path index");
        })
        .join();
        assert!(joined.is_err(), "注入 panic 应失败返回（制造中毒）");

        // 读路径：中毒后 lookup 仍取回既有数据，不 panic
        assert_eq!(lookup_path(pre_id).as_deref(), Some("pre"));
        // 写路径：注册新条目仍成功
        let id = register_path("post");
        assert_eq!(lookup_path(id).as_deref(), Some("post"));
    }

    /// R-08：错误信息截断按字符执行——200 字节边界落在多字节字符内
    /// （CJK / emoji 各一）时返回合法 `String`、字符数 ≤ 200、不 panic。
    #[test]
    fn r08_error_truncate_multibyte_safe() {
        // CJK：300 个「中」（900 字节），旧实现 `&t[..200]` 必 panic
        let cjk = "中".repeat(300);
        assert!(cjk.len() > 200);
        let truncated = truncate_chars(&cjk, 200);
        assert_eq!(truncated.chars().count(), 200);
        assert_eq!(truncated, "中".repeat(200), "按整字符截断");
        // emoji：60 个 4 字节 emoji（240 字节 >200，字节边界 200 落在字符内；
        // 字符数仅 60——断言「全部整字符保留、≤200、不 panic」）
        let emoji = "🙂".repeat(60);
        assert_eq!(emoji.len(), 240);
        let truncated = truncate_chars(&emoji, 200);
        assert_eq!(truncated.chars().count(), 60);
        assert_eq!(truncated, emoji, "字符数未达 200 时全量保留");
        // 端到端：解析失败路径（含截断进错误信息）不 panic
        let Err(e) = parse_response(&cjk) else {
            panic!("非法 JSON 应解析失败")
        };
        assert!(e.to_string().contains("es 输出解析失败"));
        assert!(parse_response(&emoji).is_err());
        // ASCII 错误信息截断展示不变（回归）
        assert_eq!(truncate_chars("abcdef", 3), "abc");
    }

    #[test]
    fn filetime_to_unix_converts_and_guards() {
        // 1970-01-01 的 FILETIME 基准 → 0；每 10^7 为 1 秒
        const BASE: i64 = 116_444_736_000_000_000;
        assert_eq!(filetime_to_unix(BASE), 0);
        assert_eq!(filetime_to_unix(BASE + 10_000_000), 1);
        // 实测样本（2026 年前后的文件）
        assert!(filetime_to_unix(134_195_186_392_659_119) > 1_700_000_000);
        // 非法/缺失值受保护，不 panic
        assert_eq!(filetime_to_unix(0), 0);
        assert_eq!(filetime_to_unix(-1), 0);
    }

    #[test]
    fn combine_filetime_packs_hi_lo() {
        // 高 32 位在左、低 32 位在右（100ns 间隔的 64 位 FILETIME）
        assert_eq!(combine_filetime(1, 0), 0x1_0000_0000);
        assert_eq!(combine_filetime(0, 0xFFFF_FFFF), 0xFFFF_FFFF);
        assert_eq!(combine_filetime(0, 0), 0);
        // 高位置 1（bit 63）→ i64 负数边界，按位拼接不 panic
        assert_eq!(combine_filetime(0x8000_0000, 0), i64::MIN);
    }

    #[test]
    fn make_entry_uses_directory_attribute_when_present() {
        // attributes 非 0 → 用 FILE_ATTRIBUTE_DIRECTORY(0x10) 精确判定（不看扩展名）
        assert!(make_entry("src".into(), "C:\\p".into(), 0, 0x10, 0).is_dir);
        // 目录名带扩展名也仍是目录
        assert!(make_entry("a.b".into(), "C:\\p".into(), 0, 0x10, 0).is_dir);
        // 普通文件（0x20 = FILE_ATTRIBUTE_ARCHIVE）不是目录
        assert!(!make_entry("main.rs".into(), "C:\\p".into(), 10, 0x20, 0).is_dir);
    }

    #[test]
    fn make_entry_without_attributes_falls_back_to_heuristic() {
        // attributes 为 0（通道未提供）→ guess_is_dir 启发式：无扩展名且 size==0 视为目录
        assert!(make_entry("node_modules".into(), "C:\\p".into(), 0, 0, 0).is_dir);
        assert!(!make_entry("main.rs".into(), "C:\\p".into(), 123, 0, 0).is_dir);
        assert!(!make_entry("empty.txt".into(), "C:\\p".into(), 0, 0, 0).is_dir);
    }

    #[test]
    fn make_entry_maps_filetime_to_unix_seconds() {
        // base(1970-01-01) + 1s（每 10^7 为 1 秒）→ modified == 1
        const BASE: i64 = 116_444_736_000_000_000;
        let e = make_entry("a.txt".into(), "C:\\p".into(), 1, 0x20, BASE + 10_000_000);
        assert_eq!(e.modified, 1);
        assert_eq!(e.full_path(), "C:\\p\\a.txt");
        // 无效时间戳 → 0 且展示串为 "-"（不 panic）
        let bad = make_entry("b".into(), "C:\\p".into(), 0, 0x20, 0);
        assert_eq!(bad.modified, 0);
        assert_eq!(bad.modified_raw, "-");
    }

    #[test]
    fn split_path_handles_files_dirs_and_roots() {
        assert_eq!(
            split_path("C:\\d\\f.txt"),
            ("C:\\d".to_string(), "f.txt".to_string())
        );
        // 目录项以反斜杠结尾（es 实测输出）→ 裁剪后末段为名
        assert_eq!(
            split_path("C:\\Program Files\\Everything\\"),
            ("C:\\Program Files".to_string(), "Everything".to_string())
        );
        assert_eq!(split_path("C:\\"), (String::new(), "C:".to_string()));
        assert_eq!(split_path("f.txt"), (String::new(), "f.txt".to_string()));
    }

    #[test]
    fn guess_is_dir_falls_back_when_attributes_missing() {
        // es 给出 attributes 时不走启发式；这里锁定 attributes==0（缺失）时的兜底行为
        assert!(guess_is_dir("README", 0, ""));
        assert!(!guess_is_dir("README.md", 0, ""));
        assert!(!guess_is_dir("README", 1, ""));
    }

    #[test]
    fn score_normalizes_and_ranks_name_over_path() {
        let q = "dd";
        let name_hit = FileEntry {
            name: "dd-run".into(),
            dir: "C:\\x".into(),
            size: 0,
            modified: 0,
            modified_raw: String::new(),
            is_dir: false,
        };
        let path_only = FileEntry {
            name: "readme".into(),
            dir: "C:\\dd-run".into(),
            size: 0,
            modified: 0,
            modified_raw: String::new(),
            is_dir: false,
        };
        let matcher = SkimMatcherV2::default();
        let floor = now_7days_unix();
        let s_name = score(&name_hit, q, &matcher, floor);
        let s_path = score(&path_only, q, &matcher, floor);
        assert!((0.0..=1.0).contains(&s_name));
        assert!((0.0..=1.0).contains(&s_path));
        assert!(s_name > s_path, "文件名命中应高于仅路径命中");
    }

    #[test]
    fn score_recency_bonus_for_recent() {
        let recent = FileEntry {
            name: "x".into(),
            dir: String::new(),
            size: 0,
            modified: now_7days_unix() + 3600,
            modified_raw: String::new(),
            is_dir: false,
        };
        let old = FileEntry {
            name: "x".into(),
            dir: String::new(),
            size: 0,
            modified: now_7days_unix() - 3600,
            modified_raw: String::new(),
            is_dir: false,
        };
        let matcher = SkimMatcherV2::default();
        let floor = now_7days_unix();
        assert!(score(&recent, "x", &matcher, floor) > score(&old, "x", &matcher, floor));
    }

    #[test]
    fn path_index_roundtrip() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
        let p = register_path("C:\\a\\b.txt");
        assert_eq!(lookup_path(p), Some("C:\\a\\b.txt".to_string()));
        assert_eq!(lookup_path(999_999_999), None);
    }

    #[test]
    fn full_path_joins_dir_and_name() {
        assert_eq!(
            FileEntry {
                name: "f.txt".into(),
                dir: "C:\\d".into(),
                size: 0,
                modified: 0,
                modified_raw: String::new(),
                is_dir: false,
            }
            .full_path(),
            "C:\\d\\f.txt"
        );
    }

    #[test]
    fn get_file_items_empty_query_returns_hint() {
        let r = get_file_items(&GetItemsParams {
            page_id: PAGE_ID.into(),
            search_text: None,
        });
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].id, "files.hint");
    }

    #[test]
    fn everything_unavailable_returns_guide() {
        // 连不上时返回引导项；可用性经参数注入（§9.3 L1：单测不依赖
        // Everything/es.exe——本机 Everything 在跑时原环境探测版会真搜出结果）
        let r = get_file_items_with_sources(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: Some("anything".into()),
            },
            false,
            LocalIndexMode::Disabled,
        );
        assert_eq!(r.items.len(), 1);
        assert!(r.items[0].id == "files.guide" || r.items[0].id == "files.error");
    }

    /// O7 定因用：计时槽在各分支都被填充（离线确定性，不依赖 Everything/es.exe）。
    #[test]
    fn timing_slot_records_kind_channel_and_items() {
        let hint = get_file_items_with(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: Some("   ".into()),
            },
            true,
        );
        let t = take_timing();
        assert_eq!(t.kind, "hint");
        assert_eq!(t.channel, "none");
        assert_eq!(t.items, hint.items.len());
        assert_eq!(t.query_ms, 0.0, "提示项不应走任何查询通道");

        let guide = get_file_items_with_sources(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: Some("anything".into()),
            },
            false,
            LocalIndexMode::Disabled,
        );
        let t = take_timing();
        assert_eq!(t.kind, "guide");
        assert_eq!(t.channel, "none");
        assert_eq!(t.items, guide.items.len());
        assert_eq!(t.query_ms, 0.0, "引导项不查通道");
    }

    /// 计时槽按次覆盖（不是累计值），否则日志会把上一次的耗时串到本次。
    #[test]
    fn timing_slot_is_overwritten_per_call() {
        patch_timing(|t| {
            t.kind = "stale";
            t.items = 999;
        });
        let _ = get_file_items_with(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: None,
            },
            true,
        );
        let t = take_timing();
        assert_eq!(t.kind, "hint", "上一次的值必须被本次覆盖");
        assert_ne!(t.items, 999);
    }

    // ─── es 输出解析（纯函数，fixture 离线，不依赖 es / Everything）──
    #[test]
    fn parse_response_maps_es_fields() {
        // 本机 es.exe -json -size -dm -attributes "提示词" 的真实输出样本
        let json = r#"[{"filename":"E:\\AI\\kb\\cc-提示词.md","size":44222,
            "date_modified":134195186392659119,"attributes":32}]"#;
        let entries = parse_response(json).expect("合法 es 输出应解析成功");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "cc-提示词.md");
        assert_eq!(entries[0].dir, "E:\\AI\\kb");
        assert_eq!(entries[0].size, 44222);
        assert_eq!(entries[0].full_path(), "E:\\AI\\kb\\cc-提示词.md");
        assert!(
            entries[0].modified > 1_700_000_000,
            "FILETIME 应换算为 Unix 秒"
        );
        assert!(!entries[0].is_dir, "attributes=32(ARCHIVE) 非目录");
        assert!(
            !entries[0].modified_raw.is_empty() && entries[0].modified_raw != "-",
            "详情应格式化出修改时间"
        );
    }

    #[test]
    fn parse_response_directory_attribute_marks_is_dir() {
        let json = r#"[{"filename":"C:\\Program Files\\Everything\\","size":0,
            "date_modified":0,"attributes":16}]"#;
        let entries = parse_response(json).expect("应解析成功");
        assert!(entries[0].is_dir, "attributes=0x10 应判定为目录");
        assert_eq!(entries[0].name, "Everything", "目录尾部反斜杠应被裁剪");
        assert_eq!(entries[0].modified, 0, "无效 FILETIME 应为 0（不 panic）");
    }

    #[test]
    fn parse_response_empty_output_means_no_results() {
        // ⚠️ 实测：es **无结果**时（rc=0）输出为空字符串，不是 []——必须按空结果处理。
        // （rc≠0 的失败不得走这条路径，见 `interpret_es_output_separates_no_result_from_failure`）
        let entries = parse_response("").expect("空输出应视为无结果而非报错");
        assert!(entries.is_empty());
        let entries = parse_response("  \n ").expect("纯空白亦视为无结果");
        assert!(entries.is_empty());
    }

    /// 2026-09-17 修复锚点：`es.exe` **失败**（rc≠0，错误只在 stderr）必须报错，
    /// 不得与「无匹配结果」混为一谈——否则「IPC 挂 + es 不可达」会静默显示空列表。
    #[test]
    fn interpret_es_output_separates_no_result_from_failure() {
        // ① rc=0 + 空输出 = 真的无匹配结果（既有语义，不得回归）
        assert!(interpret_es_output(Some(0), "", "")
            .expect("rc=0 空输出应视为无结果")
            .is_empty());
        // ② rc=0 + 合法 JSON = 正常结果
        let ok = interpret_es_output(
            Some(0),
            r#"[{"filename":"C:\\a.txt","size":1,"date_modified":0,"attributes":32}]"#,
            "",
        )
        .expect("rc=0 合法输出应解析成功");
        assert_eq!(ok.len(), 1);
        // ③ rc=8 + 空 stdout（本机实测的真实形态）→ 必须 Err，且保留 es 的 stderr 文案
        let err = interpret_es_output(
            Some(8),
            "",
            "Error 8: Everything IPC not found. Please make sure Everything is running.",
        )
        .err()
        .expect("rc≠0 应报错");
        let msg = err.to_string();
        assert!(
            msg.contains("Everything IPC not found"),
            "应带出 stderr：{msg}"
        );
        assert!(msg.contains('8'), "应带出退出码：{msg}");
        // ④ 异常终止（无退出码）同样算失败
        assert!(interpret_es_output(None, "", "boom").is_err());
        // ⑤ rc=0 但输出非法 JSON → 仍按解析错误（不因 rc=0 就放过）
        assert!(interpret_es_output(Some(0), "not json", "").is_err());
    }

    // ─── GBK 解码（es 管道输出为系统 OEM 代码页，非 UTF-8）───
    #[cfg(windows)]
    #[test]
    fn decode_with_codepage_converts_gbk_filename() {
        // "提示词" 的 GBK(CP936) 编码字节（python: '提示词'.encode('gbk')）
        let gbk = [0xCCu8, 0xE1, 0xCA, 0xBE, 0xB4, 0xCA];
        let s = decode_with_codepage(&gbk, 936).expect("GBK 应可解码");
        assert_eq!(s, "提示词", "中文文件名须正确还原，不得为 U+FFFD");
    }

    #[test]
    fn decode_output_keeps_utf8_json() {
        // 纯 ASCII/UTF-8 的 JSON 应原样保留（快路径），不被转码破坏
        let bytes = br#"[{"filename":"C:\a.txt","size":1}]"#;
        assert_eq!(
            decode_output(bytes),
            r#"[{"filename":"C:\a.txt","size":1}]"#
        );
    }

    #[test]
    fn parse_response_malformed_returns_err() {
        assert!(parse_response("not json").is_err(), "非法 JSON 应返回 Err");
        assert!(
            parse_response("[{\"filename\":123}]").is_err(),
            "字段类型不符应返回 Err"
        );
        assert!(parse_response("[]").is_ok(), "空数组是合法输出");
    }

    // ─── T-15 invoke 分发 ────────────────────────────────────────
    #[test]
    fn handle_invoke_opens_file_via_host_request() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
        let pid = register_path("C:\\proj\\src\\main.rs");
        let (result, effects) = handle_invoke(&InvokeParams {
            id: format!("files.open.{pid}"),
            sender: Sender::ListItem,
            context: None,
        });
        assert!(
            matches!(result, CommandResult::Dismiss),
            "打开文件后应关闭面板"
        );
        assert_eq!(effects.len(), 1, "应发出一个 host/open_url 反向请求");
        match &effects[0] {
            Effect::HostRequest { method, params } => {
                assert_eq!(*method, "host/open_url");
                let url = params["url"].as_str().expect("应带 url 参数");
                assert_eq!(url, "file:///C:/proj/src/main.rs", "反斜杠应转为正斜杠");
            }
            other => panic!("期望 HostRequest，实际 {other:?}"),
        }
    }

    #[test]
    fn path_to_file_url_local_drive_keeps_third_slash() {
        assert_eq!(
            path_to_file_url("C:\\proj\\src\\main.rs"),
            "file:///C:/proj/src/main.rs"
        );
        // F11/P6.2：`%`/`#` 一律 percent-encode（宿主 decode 兜底无损还原）——
        // 原「不编码依赖宽容解析」口径废止（§9.6 缺陷 1 关闭）
        assert_eq!(
            path_to_file_url("D:\\a\\report%20final.txt"),
            "file:///D:/a/report%2520final.txt"
        );
        assert_eq!(
            path_to_file_url("D:\\a\\plan#2.txt"),
            "file:///D:/a/plan%232.txt"
        );
    }

    #[test]
    fn path_to_file_url_unc_share_uses_host_authority() {
        // §9.6 缺陷 3：UNC 必须走 authority，不能拼成 file:////server/…
        assert_eq!(
            path_to_file_url("\\\\server\\share\\dir\\x.txt"),
            "file://server/share/dir/x.txt"
        );
        // 退化形态（只有 \\server\share 两段）仍成立
        assert_eq!(
            path_to_file_url("\\\\server\\share\\x.txt"),
            "file://server/share/x.txt"
        );
    }

    #[test]
    fn path_to_file_url_edge_cases_fall_back_to_local_form() {
        // 不以可用 host/share 构成的形态（`\\server` 缺 share 段）退回常规拼法，
        // 仅保证不 panic（Everything 索引结果不会产生该形态）
        assert_eq!(path_to_file_url("\\\\server"), "file://///server");
        assert_eq!(
            path_to_file_url("C:\\a\\b.txt"),
            "file:///C:/a/b.txt",
            "常规路径行为不变"
        );
    }

    #[test]
    fn handle_invoke_open_unc_path_builds_authority_url() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
        let pid = register_path("\\\\nas\\public\\报告.pdf");
        let (_, effects) = handle_invoke(&InvokeParams {
            id: format!("files.open.{pid}"),
            sender: Sender::ListItem,
            context: None,
        });
        match &effects[0] {
            Effect::HostRequest { params, .. } => assert_eq!(
                params["url"].as_str().unwrap(),
                "file://nas/public/%E6%8A%A5%E5%91%8A.pdf",
                "UNC 结果的 URL 必须由 authority 承载主机名；路径段 percent-encode（F11）"
            ),
            other => panic!("期望 HostRequest，实际 {other:?}"),
        }
    }

    #[test]
    fn handle_invoke_unknown_command_toast() {
        // 引导项/占位项（files.hint/guide/error）点击给出**专属文案** Toast（v3.3 修复，
        // 不再落回通用「未知命令」）；未知 id 仍回通用 Toast。锁定「不 panic、有明确
        // 反馈、无副作用」不变量。
        for id in [
            "files.hint",
            "files.guide",
            "files.error",
            "files.open.notanumber",
        ] {
            let (result, effects) = handle_invoke(&InvokeParams {
                id: id.into(),
                sender: Sender::ListItem,
                context: None,
            });
            assert!(
                matches!(result, CommandResult::ShowToast { .. }),
                "{id} 应回 Toast"
            );
            assert!(effects.is_empty(), "{id} 不应发出副作用");
        }
        // 专属文案抽查：hint/guide/error 不再与「未知命令」同文案
        let (hint_toast, _) = handle_invoke(&InvokeParams {
            id: "files.hint".into(),
            sender: Sender::ListItem,
            context: None,
        });
        let (unknown_toast, _) = handle_invoke(&InvokeParams {
            id: "files.open.notanumber".into(),
            sender: Sender::ListItem,
            context: None,
        });
        assert_ne!(
            hint_toast, unknown_toast,
            "hint 点击文案应与通用「未知命令」区分"
        );
    }

    // ─── v3.3 P1：more_commands 三动作（§9.2/§9.3）─────────────────

    fn sample_entry() -> FileEntry {
        FileEntry {
            name: "报告 2026.txt".into(),
            dir: r"G:\AI\dd-run".into(),
            size: 1234,
            modified: 0,
            modified_raw: String::new(),
            is_dir: false,
        }
    }

    #[test]
    fn to_command_item_builds_three_actions_sharing_pid() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
                                         // P1.1：三个动作共享同一路径 pid；「注册后立即 lookup」恒安全
        let item = to_command_item(&sample_entry(), &IconBudget::new(ICON_SYNC_BUDGET));
        let pid = item
            .id
            .strip_prefix("files.open.")
            .and_then(|s| s.parse::<u64>().ok())
            .expect("主命令 id = files.open.{pid}");
        let more = item
            .more_commands
            .as_ref()
            .expect("文件结果带 more_commands");
        assert_eq!(
            more.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec![format!("files.reveal.{pid}"), format!("files.copy.{pid}")],
            "reveal/copy 与主命令共用同一 pid"
        );
        let path = lookup_path(pid).expect("pid 已注册进 PATH_INDEX");
        assert_eq!(path, r"G:\AI\dd-run\报告 2026.txt");
        // 菜单项形态：Invoke 命令、无嵌套、带图标字形
        for m in more {
            assert!(matches!(m.command, CommandRef::Invoke));
            assert!(m.more_commands.is_none(), "不递归嵌套");
            assert!(matches!(
                m.icon,
                Some(Icon {
                    kind: IconKind::Glyph,
                    ..
                })
            ));
        }
    }

    #[test]
    fn resolve_path_action_validates_pid_and_context() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
        let item = to_command_item(&sample_entry(), &IconBudget::new(ICON_SYNC_BUDGET));
        let pid = item.id["files.open.".len()..].to_string();
        use dd_protocol::messages::InvokeContext;
        let ctx = |sel: Option<String>| {
            Some(InvokeContext {
                query: None,
                selected_item_id: sel,
                form_data: None,
                confirmed: None,
            })
        };
        // 有效：reveal / copy 均放行并返回路径
        let (pfx, path) =
            resolve_path_action("files.reveal.", &pid, ctx(None).as_ref()).expect("有效 pid 放行");
        assert_eq!(pfx, "files.reveal.");
        assert_eq!(path, r"G:\AI\dd-run\报告 2026.txt");
        assert!(resolve_path_action("files.copy.", &pid, None).is_ok());
        // 无效 pid 数字 / 未注册 pid → 拒绝
        assert!(resolve_path_action("files.reveal.", "abc", None).is_err());
        assert!(resolve_path_action("files.reveal.", "999999999", None).is_err());
        // context.selected_item_id 冗余校验：指向别的主命令 → 拒绝（无副作用）
        assert!(
            resolve_path_action(
                "files.copy.",
                &pid,
                ctx(Some("files.open.7".into())).as_ref()
            )
            .is_err(),
            "selected_item_id 与 pid 不一致应拒绝"
        );
        assert!(
            resolve_path_action(
                "files.copy.",
                &pid,
                ctx(Some(format!("files.open.{pid}"))).as_ref()
            )
            .is_ok(),
            "一致时放行"
        );
    }

    #[test]
    fn invoke_copy_returns_toast_and_clipboard_effect_in_order() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
        let item = to_command_item(&sample_entry(), &IconBudget::new(ICON_SYNC_BUDGET));
        let pid = item.id["files.open.".len()..].to_string();
        let (result, effects) = handle_invoke(&InvokeParams {
            id: format!("files.copy.{pid}"),
            sender: Sender::ContextMenu,
            context: None,
        });
        assert!(
            matches!(result, CommandResult::ShowToast { .. }),
            "复制回 Toast"
        );
        assert_eq!(effects.len(), 1, "恰好一条剪贴板副作用");
        match &effects[0] {
            Effect::HostRequest { method, params } => {
                assert_eq!(*method, "host/set_clipboard");
                assert_eq!(
                    params["text"],
                    serde_json::json!(r"G:\AI\dd-run\报告 2026.txt"),
                    "剪贴板内容 = 完整路径"
                );
            }
            other => panic!("应为 HostRequest，实际 {other:?}"),
        }
    }

    #[test]
    fn invoke_reveal_rejects_stale_pid_and_invalid_path_without_effects() {
        let _guard = path_index_guard(); // 与驱逐用例串行（见锁文档）
                                         // 失效 pid（未注册）：明确 Toast、零副作用（§9.2 P1.3）
        let (result, effects) = handle_invoke(&InvokeParams {
            id: "files.reveal.424242".into(),
            sender: Sender::ContextMenu,
            context: None,
        });
        assert!(matches!(result, CommandResult::ShowToast { .. }));
        assert!(effects.is_empty());
        // 非法路径（含双引号）：valid_reveal_path 门控拒绝，不 spawn explorer
        let bad_pid = register_path(r#"G:\ba"dd\x.txt"#);
        let (result, effects) = handle_invoke(&InvokeParams {
            id: format!("files.reveal.{bad_pid}"),
            sender: Sender::ContextMenu,
            context: None,
        });
        assert!(matches!(result, CommandResult::ShowToast { .. }));
        assert!(effects.is_empty());
        assert!(!valid_reveal_path(r#"G:\ba"dd\x.txt"#));
        assert!(valid_reveal_path(r"G:\AI\dd-run\ok.txt"));
        assert!(!valid_reveal_path(""));
        // S-08：控制字符 / % / ^ 一并拒绝
        assert!(!valid_reveal_path("G:\\dir\n\\x.txt"), "换行拒绝");
        assert!(!valid_reveal_path("G:\\dir\t\\x.txt"), "制表符拒绝");
        assert!(!valid_reveal_path("G:\\dir\x7F\\x.txt"), "DEL 拒绝");
        assert!(!valid_reveal_path("G:\\dir\\100%_off.txt"), "% 拒绝");
        assert!(!valid_reveal_path("G:\\dir\\a^b.txt"), "^ 拒绝");
        // 日常合法路径不误伤（空格 / 中文 / 盘符 / UNC）
        assert!(valid_reveal_path(r"G:\AI project\新建文件夹\文件 名.txt"));
        assert!(valid_reveal_path(r"\\NAS\share\report.docx"));
    }

    #[test]
    fn spec_manifest_capabilities_consistent() {
        // A-33-04：spec 与 manifest 能力集合完全相等（能力前置 §7.4 的契约锚点）
        let manifest = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/extensions.d/com.ddrun.filesearch.json"
        ));
        let v: serde_json::Value = serde_json::from_str(manifest).expect("manifest JSON 合法");
        let mut declared: Vec<String> = v["capabilities"]
            .as_array()
            .expect("manifest 带 capabilities")
            .iter()
            .map(|c| c.as_str().expect("字符串能力").to_string())
            .collect();
        let mut spec_caps: Vec<String> =
            spec().capabilities.iter().map(|s| s.to_string()).collect();
        declared.sort();
        spec_caps.sort();
        assert_eq!(declared, spec_caps, "manifest 与 spec 能力集合必须一致");
    }

    // ─── T-16 CommandItem 映射 ───────────────────────────────────
    #[test]
    fn to_command_item_maps_fields() {
        let entry = FileEntry {
            name: "main.rs".into(),
            dir: "C:\\proj\\src".into(),
            size: 1024,
            modified: 1717072496,
            modified_raw: "2024-05-30 12:34:56".into(),
            is_dir: false,
        };
        let item = to_command_item(&entry, &IconBudget::new(ICON_SYNC_BUDGET));
        assert!(
            item.id.starts_with("files.open."),
            "id 应为 files.open.<u64>"
        );
        assert_eq!(item.title, "main.rs");
        assert_eq!(item.subtitle.as_deref(), Some("C:\\proj\\src\\main.rs"));
        assert_eq!(item.section.as_deref(), Some("文件"));
        assert!(matches!(item.command, CommandRef::Invoke));
        let details = item.details.as_ref().expect("应有 details");
        assert_eq!(details.title, "main.rs");
        assert!(
            details.body.contains("2024-05-30 12:34:56"),
            "详情应含修改时间"
        );
        assert!(item.icon.is_some(), "应有图标字形");
    }

    #[test]
    fn hint_guide_error_items_shape() {
        for (item, expected_id) in [
            (hint_item(), "files.hint"),
            (guide_item(), "files.guide"),
            (error_item("boom"), "files.error"),
        ] {
            assert_eq!(item.id, expected_id);
            assert!(
                matches!(item.command, CommandRef::Invoke),
                "{expected_id} 应为 Invoke"
            );
            assert!(!item.title.is_empty(), "{expected_id} 应有标题");
        }
    }

    // ─── T-13 索引容量上限（长跑内存泄漏防线）─────────────────────
    #[test]
    fn path_index_evicts_beyond_capacity() {
        // 本用例会**清空其他用例的 pid**（按 id 阈值淘汰）→ 必须与读回索引的
        // 用例串行（见 PATH_INDEX_TEST_LOCK 文档）。
        let _guard = path_index_guard();
        let oldest = register_path("C:\\oldest");
        let mut newest = oldest;
        for i in 0..(PATH_INDEX_CAP + 20) {
            newest = register_path(&format!("C:\\p{i}"));
        }
        assert!(
            path_index_len() <= PATH_INDEX_CAP,
            "索引不得超过容量上限，实际 {}",
            path_index_len()
        );
        assert!(lookup_path(newest).is_some(), "最近注册的路径不得被淘汰");
        assert_eq!(lookup_path(oldest), None, "最旧的路径应已被淘汰");
    }

    // ─── T-26 契约（v1.0 已定义字段，未新增协议方法）──────────────
    #[test]
    fn spec_contract_fields() {
        let s = spec();
        assert_eq!(s.id, EXT_ID);
        assert!(s.has_fallback, "文件搜索必须有 fallback 入口");
        assert!(!s.frozen, "结果随 query 变化，不可冻结缓存");
        assert!(s.pages.is_some(), "必须注册 files.results 子页处理器");
        assert!(
            s.capabilities.contains(&"host/open_url"),
            "capabilities 必须含 host/open_url"
        );
    }

    #[test]
    fn commands_contract_page_and_top_level() {
        let top = top_level_commands();
        assert!(!top.is_empty(), "顶层应有文件搜索入口（发现性）");
        let fb = fallback_commands();
        assert_eq!(fb.len(), 1, "每个非空 query 应返回一条入口项");
        assert!(
            matches!(fb[0].command, CommandRef::Page { .. }),
            "fallback 入口必须指向 files.results 子页"
        );
        assert!(fb[0].title.contains("{query}"), "入口标题应含 query 占位符");
    }

    /// R-24：sidecar 自述不再引用已移除的 `f ` 前缀直达（search.md §2，2026-09-19 移除），
    /// 且含 Ctrl+F 口径关键短语——描述一旦上屏即误导。zh/en 四条常量同时锚定
    /// （进程级 `tr()` 一次只返回一种语言，逐条断言常量才能双语全覆盖），
    /// 并核对 spec.description / top_level 副标题与常量同源（防内联漂移）。
    #[test]
    fn r24_sidecar_description_matches_spec() {
        for (what, text) in [
            ("spec.description zh", EXT_DESC_ZH),
            ("spec.description en", EXT_DESC_EN),
            ("top_level 副标题 zh", TOP_LEVEL_SUBTITLE_ZH),
            ("top_level 副标题 en", TOP_LEVEL_SUBTITLE_EN),
        ] {
            assert!(
                !text.contains("f "),
                "{what} 不得再引用已移除的 `f ` 前缀直达字样：{text}"
            );
            assert!(
                text.contains("Ctrl+F"),
                "{what} 应含 Ctrl+F 直达口径（与 search.md §2 一致）：{text}"
            );
        }

        // 实际上屏字段必须取自上述常量（经 tr 按语言选择）——若有人绕开常量
        // 内联新文案，这里会因指针/值不等而失败。
        let s = spec();
        assert!(
            s.description == tr(EXT_DESC_ZH, EXT_DESC_EN),
            "spec.description 必须取自 EXT_DESC 常量（经 tr 选语言）：{:?}",
            s.description
        );
        let top = top_level_commands();
        let subtitle = top[0].subtitle.as_deref().expect("顶层入口应有副标题");
        assert_eq!(
            subtitle,
            tr(TOP_LEVEL_SUBTITLE_ZH, TOP_LEVEL_SUBTITLE_EN),
            "顶层副标题必须取自 TOP_LEVEL_SUBTITLE 常量（经 tr 选语言）"
        );
    }

    // ─── 文件类型图标（v0.1.1：扩展名 → Segoe glyph 分类映射）──────────

    #[test]
    fn file_category_maps_common_extensions() {
        use FileCategory::*;
        let cases: &[(&str, FileCategory)] = &[
            ("报告.docx", Document),
            ("报价单.pdf", Document),
            ("notes.txt", Document),
            ("README.md", Document),
            ("data.csv", Document),
            ("运行日志.log", Document),
            ("main.rs", Code),
            ("app.py", Code),
            ("index.html", Code),
            ("style.css", Code),
            ("run.ps1", Code),
            ("build.sh", Code),
            ("archive.zip", Archive),
            ("备份.7z", Archive),
            ("pkg.tar", Archive),
            ("release.gz", Archive),
            ("os.iso", Archive),
            ("photo.png", Image),
            ("壁纸.jpg", Image),
            ("logo.svg", Image),
            ("设计.psd", Image),
            ("song.mp3", Audio),
            ("无损.flac", Audio),
            ("录音.wav", Audio),
            ("movie.mp4", Video),
            ("clip.mkv", Video),
            ("动画.avi", Video),
            ("setup.exe", Executable),
            ("install.msi", Executable),
            ("lib.dll", Executable),
            ("config.ini", Config),
            ("Cargo.toml", Config),
            ("pkg.json", Config),
            ("pipeline.yml", Config),
            ("settings.reg", Config),
            ("Inter.ttf", Font),
            ("宋体.ttc", Font),
            ("font.woff2", Font),
            ("icon.otf", Font),
            ("book.epub", Ebook),
            ("小说.mobi", Ebook),
            ("scan.djvu", Ebook),
        ];
        for (name, expected) in cases {
            assert_eq!(
                file_category(name),
                *expected,
                "{name} 应分类为 {expected:?}"
            );
        }
    }

    #[test]
    fn file_category_is_case_insensitive() {
        assert_eq!(file_category("REPORT.PDF"), FileCategory::Document);
        assert_eq!(file_category("Main.RS"), FileCategory::Code);
        assert_eq!(file_category("IMG.JPG"), FileCategory::Image);
        assert_eq!(file_category("SETUP.EXE"), FileCategory::Executable);
        assert_eq!(file_category("DOS.BAT"), FileCategory::Code);
        assert_eq!(file_category("FONT.TTF"), FileCategory::Font);
        assert_eq!(file_category("BOOK.EPUB"), FileCategory::Ebook);
    }

    #[test]
    fn file_category_dotfile_no_ext_and_trailing_dot_fall_back_to_other() {
        // dotfile：首点是名字的一部分（无 stem），不得当扩展名分隔
        assert_eq!(file_category(".gitignore"), FileCategory::Other);
        assert_eq!(file_category(".env"), FileCategory::Other);
        // 无扩展名 / 尾点 / 空名
        assert_eq!(file_category("Makefile"), FileCategory::Other);
        assert_eq!(file_category("README"), FileCategory::Other);
        assert_eq!(
            file_category("abc."),
            FileCategory::Other,
            "尾点视为无扩展名"
        );
        assert_eq!(file_category(""), FileCategory::Other);
        // 未知扩展名 / 多重点取末段
        assert_eq!(file_category("data.xyz123"), FileCategory::Other);
        assert_eq!(
            file_category("archive.tar.gz"),
            FileCategory::Archive,
            "取末段扩展名"
        );
        assert_eq!(file_category("a.b.c.txt"), FileCategory::Document);
    }

    #[test]
    fn category_glyph_maps_all_categories_and_glyphs_pairwise_distinct() {
        let map: [(FileCategory, &str); 11] = [
            (FileCategory::Document, GLYPH_DOCUMENT),
            (FileCategory::Code, GLYPH_CODE),
            (FileCategory::Archive, GLYPH_ZIP),
            (FileCategory::Image, GLYPH_IMAGE),
            (FileCategory::Audio, GLYPH_AUDIO),
            (FileCategory::Video, GLYPH_VIDEO),
            (FileCategory::Executable, GLYPH_EXE),
            (FileCategory::Config, GLYPH_CONFIG),
            (FileCategory::Font, GLYPH_FONT),
            (FileCategory::Ebook, GLYPH_EBOOK),
            (FileCategory::Other, GLYPH_PAGE),
        ];
        for &(c, g) in &map {
            assert_eq!(category_glyph(c), g, "{c:?} 应映射到 {g}");
        }
        // 全部 13 个 glyph 常量（含 Folder/Page/Search）码位两两互异
        // ——防复制粘贴同码位导致类别/入口不可区分
        let glyphs = [
            GLYPH_FOLDER,
            GLYPH_PAGE,
            GLYPH_SEARCH,
            GLYPH_DOCUMENT,
            GLYPH_CODE,
            GLYPH_ZIP,
            GLYPH_IMAGE,
            GLYPH_AUDIO,
            GLYPH_VIDEO,
            GLYPH_EXE,
            GLYPH_CONFIG,
            GLYPH_FONT,
            GLYPH_EBOOK,
        ];
        for i in 0..glyphs.len() {
            for j in (i + 1)..glyphs.len() {
                assert_ne!(glyphs[i], glyphs[j], "第 {i} 与第 {j} 个 glyph 码位相同");
            }
        }
    }

    #[test]
    fn entry_glyph_dir_always_folder_even_with_executable_name() {
        let dir = FileEntry {
            name: "setup.exe".into(), // 目录名恰好带扩展名也必须是文件夹图标
            dir: "C:\\".into(),
            size: 0,
            modified: 0,
            modified_raw: String::new(),
            is_dir: true,
        };
        assert_eq!(entry_glyph(&dir), GLYPH_FOLDER);
    }

    #[test]
    fn entry_glyph_file_follows_extension_category() {
        let entry = |name: &str| FileEntry {
            name: name.into(),
            dir: "C:\\d".into(),
            size: 0,
            modified: 0,
            modified_raw: String::new(),
            is_dir: false,
        };
        assert_eq!(entry_glyph(&entry("a.png")), GLYPH_IMAGE);
        assert_eq!(entry_glyph(&entry("b.zip")), GLYPH_ZIP);
        assert_eq!(entry_glyph(&entry("c.txt")), GLYPH_DOCUMENT);
        assert_eq!(
            entry_glyph(&entry("d.unknownext")),
            GLYPH_PAGE,
            "未知扩展名回落 Page"
        );
    }

    /// 图标统一出口的**回落档**（纯函数，不触发 Shell 抽取）：
    /// 无 PNG 路径 → 类别 glyph；有路径 → `IconKind::Path`。
    #[test]
    fn icon_from_png_falls_back_to_category_glyph() {
        let mut e = sample_entry(); // 报告 2026.txt → 文档
        let glyph_of = |entry: &FileEntry| icon_from_png(None, entry).value;
        let kind_of = |entry: &FileEntry| icon_from_png(None, entry).kind;
        assert_eq!(glyph_of(&e), GLYPH_DOCUMENT);
        assert_eq!(kind_of(&e), IconKind::Glyph, "回落档必须仍是 glyph");
        e.name = "photo.jpg".into();
        assert_eq!(glyph_of(&e), GLYPH_IMAGE);
        e.is_dir = true;
        assert_eq!(glyph_of(&e), GLYPH_FOLDER, "目录恒为文件夹图标");
    }

    /// 有真实图标 PNG 路径 → `IconKind::Path` 且值 = 该路径（宿主据此读盘解码）。
    #[test]
    fn icon_from_png_prefers_real_icon_path() {
        let e = sample_entry();
        let png =
            PathBuf::from(r"C:\Users\x\AppData\Roaming\dd-run\cache\file-icons\file-1-32.png");
        let icon = icon_from_png(Some(png.clone()), &e);
        assert_eq!(icon.kind, IconKind::Path);
        assert_eq!(icon.value, png.to_string_lossy());
    }

    /// E1/C1：`path:` 键（每键一次 Shell 抽取、键数随结果线性）必须下沉后台；
    /// 扩展名/目录/无扩展名键同键复用（每查询 1–3 新键）留在同步路径。
    #[test]
    fn path_keys_are_deferred_to_background() {
        for key in [
            r"path:c:\tool\app.exe",
            r"path:c:\users\x\desktop\steam.lnk",
            r"path:c:\a\b.msi",
            r"path:c:\a\b.url",
        ] {
            assert!(key_needs_background(key), "{key} 应下沉后台");
        }
        for key in ["ext:rs", "ext:exe", "dir", "noext"] {
            assert!(!key_needs_background(key), "{key} 应留在同步路径");
        }
    }

    /// E1：同步预算耗尽后 `allows_extraction()` 必须为 false（键改投后台）。
    #[test]
    fn icon_budget_expires() {
        assert!(
            !IconBudget::new(Duration::ZERO).allows_extraction(),
            "零预算 → 不得再做同步抽取"
        );
        assert!(
            IconBudget::new(Duration::from_millis(50)).allows_extraction(),
            "宽裕预算 → 允许同步抽取"
        );
    }

    /// E1：同键重复入队只保留一个在飞任务（避免宿主重拉时重复抽图）。
    #[test]
    fn icon_job_dedup_keeps_single_inflight() {
        let key = format!(r"path:c:\__ddrun_dedup_test__\{}.exe", std::process::id());
        let inflight = ICON_INFLIGHT.lock().unwrap_or_else(|e| e.into_inner());
        let before = inflight.len();
        drop(inflight);
        ICON_INFLIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.clone());
        ICON_INFLIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.clone());
        assert_eq!(
            ICON_INFLIGHT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .len(),
            before + 1,
            "同键二次插入不得增长（HashSet 去重语义 = 在飞去重）"
        );
        ICON_INFLIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key);
        assert_eq!(
            ICON_INFLIGHT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .len(),
            before
        );
    }

    /// 缓存键分级（纯函数）：目录共图 / 普通类型按扩展名共图 /
    /// 自带图标的容器类型按真实路径分图 / 无扩展名与点文件归 `noext`。
    #[test]
    fn icon_cache_key_groups_by_file_type() {
        assert_eq!(icon_cache_key_for(r"C:\Windows", true), "dir");
        assert_eq!(icon_cache_key_for(r"C:\a\b.txt", false), "ext:txt");
        assert_eq!(
            icon_cache_key_for(r"C:\a\B.TXT", false),
            "ext:txt",
            "扩展名大小写不敏感"
        );
        assert_eq!(
            icon_cache_key_for(r"C:\Tool\app.exe", false),
            r"path:c:\tool\app.exe",
            "可执行文件按真实路径取自身图标"
        );
        assert_eq!(
            icon_cache_key_for(r"C:\Users\x\Desktop\Steam.lnk", false),
            r"path:c:\users\x\desktop\steam.lnk",
            "快捷方式按真实路径（解析到目标应用图标）"
        );
        assert_ne!(
            icon_cache_key_for(r"C:\Tool\a.exe", false),
            icon_cache_key_for(r"C:\Tool\b.exe", false),
            "不同 exe 不共图"
        );
        assert_eq!(icon_cache_key_for(r"C:\a\README", false), "noext");
        assert_eq!(
            icon_cache_key_for(r"C:\a\.gitignore", false),
            "noext",
            "前导点不算扩展名"
        );
    }

    #[test]
    fn guide_entry_items_use_search_glyph() {
        // 独立 fn（非闭包）：单引用签名可省略生命周期，闭包会触发
        // lifetime-must-outlive 编译错误（clippy 实测）
        fn glyph(i: &CommandItem) -> &str {
            i.icon
                .as_ref()
                .map(|ic| ic.value.as_str())
                .expect("入口/引导项必须带图标")
        }
        assert_eq!(glyph(&hint_item()), GLYPH_SEARCH);
        assert_eq!(glyph(&guide_item()), GLYPH_SEARCH);
        assert_eq!(glyph(&error_item("x")), GLYPH_SEARCH);
        let top = top_level_commands();
        assert_eq!(top.len(), 1);
        assert_eq!(glyph(&top[0]), GLYPH_SEARCH, "顶层入口应为搜索图标");
        let fb = fallback_commands();
        assert_eq!(fb.len(), 1);
        assert_eq!(glyph(&fb[0]), GLYPH_SEARCH, "fallback 入口应为搜索图标");
    }

    /// N12（2026-11-22）：目录浏览——search_text = 存在的目录路径 → 直接子项
    /// （目录行带 "dir" 标签；尾 `\` 可省；**available=false 仍可用**——纯 fs
    /// 零 Everything 依赖，§9.3 L1 离线确定性口径）；不存在的路径 → 回落常规
    /// 链路（本例离线 → guide）。
    #[test]
    fn n12_dir_browse_lists_children_offline_and_falls_back() {
        let dir = std::env::temp_dir().join(format!("ddrun-n12-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("f.txt"), b"x").unwrap();
        let q = dir.display().to_string();
        let mk = |st: String| GetItemsParams {
            page_id: PAGE_ID.into(),
            search_text: Some(st),
        };
        let r = get_file_items_with(&mk(q.clone()), false);
        assert_eq!(r.items.len(), 2, "直接子项 = sub + f.txt");
        let sub = r
            .items
            .iter()
            .find(|i| i.title == "sub")
            .expect("目录子项存在");
        assert!(
            sub.tags
                .as_ref()
                .map(|t| t.iter().any(|x| x == "dir"))
                .unwrap_or(false),
            "目录子项带 dir 标签"
        );
        assert!(
            r.items
                .iter()
                .find(|i| i.title == "f.txt")
                .map(|i| !i
                    .tags
                    .as_ref()
                    .map(|t| t.iter().any(|x| x == "dir"))
                    .unwrap_or(true))
                .unwrap_or(false),
            "文件子项无 dir 标签"
        );
        // 尾 `\` 形态同样命中
        let r2 = get_file_items_with(&mk(format!("{q}\\")), false);
        assert_eq!(r2.items.len(), 2, "尾 \\ 可省");
        // 不存在的路径 → 回落常规链路（注入 Disabled，离线 = guide）
        let r3 = get_file_items_with_sources(
            &mk(dir.join("nope").display().to_string()),
            false,
            LocalIndexMode::Disabled,
        );
        assert_eq!(r3.items.len(), 1, "回落链路（离线 guide）");
        assert_eq!(r3.items[0].id, "files.guide");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ─── T8：本地结果渲染与截断提示 ──────────────────────────────

    fn prebuilt(names: &[&str], truncated: bool, max_entries: usize) -> LocalIndexMode {
        let hits = names
            .iter()
            .map(|name| search_index::LocalHit {
                name: (*name).to_string(),
                dir: r"C:\idx".to_string(),
                size: 0,
                modified: 0,
                is_dir: false,
            })
            .collect();
        LocalIndexMode::Prebuilt(Arc::new(search_index::index_from_hits(
            hits,
            truncated,
            max_entries,
        )))
    }

    fn local_query(text: &str, mode: LocalIndexMode) -> GetItemsResult {
        get_file_items_with_sources(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: Some(text.to_string()),
            },
            false,
            mode,
        )
    }

    #[test]
    fn prebuilt_empty_index_returns_empty_not_guide() {
        let r = local_query("anything", prebuilt(&[], false, 30_000));
        assert!(r.items.is_empty(), "空索引应返回空页而非引导项");
        assert!(!r.is_loading);
        let t = take_timing();
        assert_eq!(t.kind, "results");
    }

    #[test]
    fn prebuilt_hits_returns_scored_file_items() {
        let names: Vec<String> = (0..31).map(|i| format!("hit{i:02}.txt")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let r = local_query("hit", prebuilt(&refs, false, 30_000));
        assert_eq!(r.items.len(), RESULT_LIMIT, "文件项最多 30 条");
        assert!(r
            .items
            .iter()
            .all(|item| item.id.starts_with("files.open.")));
        assert!(!r.is_loading);

        let ordered = local_query(
            "report",
            prebuilt(&["zzz-report.txt", "report.txt"], false, 30_000),
        );
        assert_eq!(
            ordered.items[0].title, "report.txt",
            "前缀命中应排在包含命中之前"
        );
    }

    #[test]
    fn file_entry_from_hit_handles_out_of_range_mtime() {
        let entry = file_entry_from_hit(search_index::LocalHit {
            name: "huge.txt".into(),
            dir: r"C:\idx".into(),
            size: 1,
            modified: i64::MAX,
            is_dir: false,
        });
        assert_eq!(entry.modified_raw, "", "越界时间应留空而不是 panic");
        assert_eq!(entry.modified, i64::MAX);

        let negative = file_entry_from_hit(search_index::LocalHit {
            name: "negative.txt".into(),
            dir: r"C:\idx".into(),
            size: 1,
            modified: -1,
            is_dir: false,
        });
        assert_eq!(negative.modified_raw, "", "负数时间按未知留空");
    }

    #[test]
    fn building_returns_empty_items_and_loading() {
        let r = local_query("anything", LocalIndexMode::ForcedBuilding);
        assert!(r.items.is_empty());
        assert!(r.is_loading);
    }

    #[test]
    fn disabled_returns_guide() {
        let r = local_query("anything", LocalIndexMode::Disabled);
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].id, "files.guide");
        assert!(!r.is_loading);
    }

    #[test]
    fn truncated_ready_appends_index_truncated() {
        let r = local_query("hit", prebuilt(&["hit-a.txt", "hit-b.txt"], true, 10));
        assert_eq!(
            r.items.last().map(|item| item.id.as_str()),
            Some("files.index_truncated")
        );
        assert!(r
            .items
            .iter()
            .any(|item| item.id.starts_with("files.open.")));
        assert!(r.items.len() <= RESULT_LIMIT + 1, "提示项不占文件项上限");
    }

    #[test]
    fn truncated_empty_result_returns_only_truncated_item() {
        let r = local_query("hit", prebuilt(&[], true, 10));
        assert_eq!(r.items.len(), 1);
        assert_eq!(
            r.items[0].id, "files.index_truncated",
            "有截断时应显示提示项而非 hint"
        );
        assert!(!r.is_loading);
    }

    #[test]
    fn index_truncated_item_shape_and_invoke_toast() {
        let _guard = path_index_guard();
        let item = index_truncated_item(30_000);
        assert_eq!(item.id, "files.index_truncated");
        assert!(!item.title.is_empty());
        assert!(item.subtitle.as_deref().is_some_and(|s| !s.is_empty()));
        assert!(matches!(item.command, CommandRef::Invoke));
        let before = path_index_len();
        let (result, effects) = handle_invoke(&InvokeParams {
            id: "files.index_truncated".into(),
            sender: Sender::ListItem,
            context: None,
        });
        assert!(matches!(result, CommandResult::ShowToast { .. }));
        assert!(effects.is_empty(), "提示项不应产生副作用");
        assert_eq!(path_index_len(), before, "提示项不注册路径");
    }

    #[test]
    fn local_timing_channel_is_local() {
        let _ = local_query("hit", prebuilt(&["hit.txt"], false, 30_000));
        let t = take_timing();
        assert_eq!(t.kind, "results");
        assert_eq!(t.channel, "local");

        let _ = local_query("anything", LocalIndexMode::ForcedBuilding);
        let t = take_timing();
        assert_eq!(t.kind, "loading");
        assert_eq!(t.channel, "local");

        let _ = local_query("anything", LocalIndexMode::Disabled);
        let t = take_timing();
        assert_eq!(t.kind, "guide");
        assert_eq!(t.channel, "none");
        assert_eq!(t.query_ms, 0.0, "引导项不查通道");
    }

    #[test]
    fn local_results_reuse_three_actions() {
        let _guard = path_index_guard();
        let r = local_query("hit", prebuilt(&["hit.txt"], false, 30_000));
        let item = &r.items[0];
        let pid = item
            .id
            .strip_prefix("files.open.")
            .and_then(|s| s.parse::<u64>().ok())
            .expect("主命令 id = files.open.{pid}");
        let more = item.more_commands.as_ref().expect("带 more_commands");
        assert_eq!(
            more.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            vec![format!("files.reveal.{pid}"), format!("files.copy.{pid}")],
            "reveal/copy 与主命令共用同一 pid"
        );
        assert!(lookup_path(pid).is_some(), "路径已注册");
    }

    // ─── T9：回落决策矩阵与空查询副标题 ──────────────────────────

    fn empty_query(available: bool, mode: LocalIndexMode) -> GetItemsResult {
        get_file_items_with_sources(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: None,
            },
            available,
            mode,
        )
    }

    /// Everything 可用时，空查询提示副标题必须与改动前逐位一致。
    #[test]
    fn everything_available_empty_query_keeps_old_subtitle() {
        let r = empty_query(true, LocalIndexMode::Disabled);
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].id, "files.hint");
        assert_eq!(
            r.items[0].subtitle.as_deref(),
            Some(tr("Everything 已就绪", "Everything is ready")),
            "Everything 可用时空查询文案必须逐位不变"
        );
        let t = take_timing();
        assert_eq!(t.kind, "hint");
        assert_eq!(t.channel, "none");
    }

    /// 六种本地索引状态 → 空查询副标题（方案 §5.7）。
    #[test]
    fn hint_subtitle_matrix_by_status() {
        use search_index::LocalStatus;
        assert_eq!(
            hint_subtitle(LocalStatus::Ready),
            tr("本地索引已就绪", "Local index is ready")
        );
        let truncated = hint_subtitle(LocalStatus::ReadyTruncated);
        assert_eq!(
            truncated,
            tr(
                "本地索引已就绪（已达条目上限）",
                "Local index is ready (entry limit reached)"
            )
        );
        assert!(
            truncated.contains("已达条目上限") || truncated.contains("entry limit"),
            "ReadyTruncated 必须提示已达条目上限"
        );
        let preparing = tr("本地索引准备中", "Local index is preparing");
        assert_eq!(hint_subtitle(LocalStatus::Loading), preparing);
        assert_eq!(hint_subtitle(LocalStatus::Deferred), preparing);
        let generic = tr("输入关键词搜索文件", "Type to search files");
        assert_eq!(hint_subtitle(LocalStatus::Failed), generic);
        assert_eq!(hint_subtitle(LocalStatus::Disabled), generic);
    }

    /// 方案 §5.7 回落决策表逐行断言。
    #[test]
    fn fallback_decision_matrix_covers_all_states() {
        // 空查询 + available=true → 旧提示（由 everything_available_empty_query_keeps_old_subtitle 断言）。
        // 空查询 + available=false → 按本地状态选副标题。
        assert_eq!(
            empty_query(false, prebuilt(&[], false, 30_000)).items[0]
                .subtitle
                .as_deref(),
            Some(hint_subtitle(search_index::LocalStatus::Ready))
        );
        assert_eq!(
            empty_query(false, prebuilt(&[], true, 30_000)).items[0]
                .subtitle
                .as_deref(),
            Some(hint_subtitle(search_index::LocalStatus::ReadyTruncated))
        );
        assert_eq!(
            empty_query(false, LocalIndexMode::ForcedBuilding).items[0]
                .subtitle
                .as_deref(),
            Some(hint_subtitle(search_index::LocalStatus::Loading))
        );
        assert_eq!(
            empty_query(false, LocalIndexMode::Disabled).items[0]
                .subtitle
                .as_deref(),
            Some(hint_subtitle(search_index::LocalStatus::Disabled))
        );

        // 目录路径：目录浏览先于可用性判断（Everything 不可用仍可用）。
        let dir = std::env::temp_dir().join(format!("ddrun-t9-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("f.txt"), b"x").unwrap();
        let dir_result = get_file_items_with_sources(
            &GetItemsParams {
                page_id: PAGE_ID.into(),
                search_text: Some(dir.display().to_string()),
            },
            false,
            LocalIndexMode::Disabled,
        );
        assert_eq!(dir_result.items.len(), 2, "目录分支优先于本地索引");
        let _ = std::fs::remove_dir_all(&dir);

        // available=true 的非空查询走现有 Everything 路径，需真实后端；
        // 该链路由既有 parse_response_* / timing_* 用例覆盖，离线矩阵不重跑。

        // Ready 有结果 → 文件项。
        let hits = local_query("hit", prebuilt(&["hit.txt"], false, 30_000));
        assert!(hits.items.iter().any(|i| i.id.starts_with("files.open.")));
        assert!(!hits.is_loading);

        // Ready 无结果且未截断 → 空页（不是引导项）。
        let empty = local_query("zzz", prebuilt(&["hit.txt"], false, 30_000));
        assert!(empty.items.is_empty());
        assert!(!empty.is_loading);

        // Ready 无结果且 truncated → 仅截断提示。
        let truncated = local_query("zzz", prebuilt(&[], true, 10));
        assert_eq!(truncated.items.len(), 1);
        assert_eq!(truncated.items[0].id, "files.index_truncated");

        // Building 且无旧索引 → 骨架。
        let building = local_query("anything", LocalIndexMode::ForcedBuilding);
        assert!(building.items.is_empty());
        assert!(building.is_loading);

        // Building 且有旧索引 → 继续服务旧结果，由 T5
        // state_loading_with_old_index_serves_old 覆盖。

        // Failed / Disabled → 引导项。Failed 的 search()→Unavailable 由 T5
        // state_no_roots_failed 覆盖；这里锁定 Disabled 的最终表现。
        let guide = local_query("anything", LocalIndexMode::Disabled);
        assert_eq!(guide.items.len(), 1);
        assert_eq!(guide.items[0].id, "files.guide");
        assert!(!guide.is_loading);
    }
}
