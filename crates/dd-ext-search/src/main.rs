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
//!    都探测 Everything（IPC 轻量探活优先，回落 `es.exe -get-everything-version`）；
//!    用户在设置页关掉「Everything 搜索」（`DDRUN_DISABLE_EVERYTHING=1`）时
//!    闸门直接返回 `false`，不探测、不调用 Everything。
//! 2. **超时收紧**：探活与查询统一 `ES_TIMEOUT = 1200ms`（宿主 `get_items` 超时 2000ms，留余量）。
//! 3. **结果数自适应**：默认 30 条，评分排序稳定；海量结果只取前 N。
//! 4. **查询直透**：Everything 全部搜索语法（`ext:`/`dm:`/`path:`/通配符/正则）
//!    原样透传（例外：`-`/`/` 开头的查询前置 `^` 转义），无需扩展侧解析。
//!
//! 依赖：`fuzzy-matcher`（纯 Rust）+ `chrono` + `everything-ipc`（P2，仅 Windows）。
//! **不使用 Everything HTTP / TcpStream**（v3.1 计划期方案，v3.3 起废弃，历史见
//! [`docs/search-file.md`](../../../docs/search-file.md)）。协议 v1.0 冻结：
//! **未新增任何协议方法**，完全复用 provider 模型。

// 本地索引回落：Everything 被用户关闭（`DDRUN_DISABLE_EVERYTHING=1`），或其 IPC
// 与 es.exe 都不可用时，由该 sidecar 私有模块接管。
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

/// 宿主「Everything 搜索」开关关闭时注入 `1`（也接受 true/yes/on）。
/// 关闭 = 不探测、不调用 Everything，文件搜索直接走内置本地索引。
const ENV_DISABLE_EVERYTHING: &str = "DDRUN_DISABLE_EVERYTHING";

/// 环境变量值 → 是否禁用 Everything（纯函数，单测锚点）。
fn parse_disable_everything(raw: Option<&str>) -> bool {
    matches!(
        raw.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

/// 进程级缓存：环境在 sidecar 生命周期内不变，只读一次。
fn everything_disabled() -> bool {
    static DISABLED: LazyLock<bool> = LazyLock::new(|| {
        parse_disable_everything(std::env::var(ENV_DISABLE_EVERYTHING).ok().as_deref())
    });
    *DISABLED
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
fn everything_available() -> bool {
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
const SHELL_ICON_EXTRACTION_ENABLED: bool = false;
/// 见 [`SHELL_ICON_EXTRACTION_ENABLED`]（生产构建照常取图）。
#[cfg(not(test))]
const SHELL_ICON_EXTRACTION_ENABLED: bool = true;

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
    guide_item_with(everything_disabled())
}

/// 引导项文案（按后端开关分支）：关闭 Everything 是用户主动选择，不得再提示
/// 「安装 / 运行 Everything」。
fn guide_item_with(everything_off: bool) -> CommandItem {
    let (title, subtitle): (&'static str, &'static str) = if everything_off {
        (
            tr("内置文件索引不可用", "Built-in file index unavailable"),
            tr(
                "请检查桌面 / 文档 / 下载目录是否可读，或在搜索设置中开启 Everything 搜索",
                "Check that Desktop / Documents / Downloads are readable, or enable Everything search in Settings",
            ),
        )
    } else {
        (
            tr(
                "未检测到 Everything，本地索引也不可用",
                "Everything not detected and local index unavailable",
            ),
            tr(
                "请安装并运行 Everything，或检查桌面 / 文档 / 下载目录是否可读",
                "Install and run Everything, or check that Desktop / Documents / Downloads are readable",
            ),
        )
    };
    CommandItem {
        id: "files.guide".into(),
        title: title.into(),
        subtitle: Some(subtitle.into()),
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

/// 引导项点击后的 Toast（与 [`guide_item_with`] 同口径，避免条目与 Toast
/// 说法不一致）。
fn guide_toast(everything_off: bool) -> &'static str {
    if everything_off {
        tr(
            "内置文件索引不可用：请检查桌面 / 文档 / 下载目录，或在搜索设置中开启 Everything 搜索",
            "Built-in file index unavailable — check Desktop / Documents / Downloads or enable Everything search in Settings",
        )
    } else {
        tr(
            "未检测到 Everything，本地索引也不可用：请安装并运行 Everything，或检查桌面 / 文档 / 下载目录",
            "Everything not detected and local index unavailable — install/run Everything or check Desktop / Documents / Downloads",
        )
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

/// 兜底入口副标题（按后端开关分支）：关闭 Everything 后不得再宣称「用
/// Everything 搜索」。
fn fallback_subtitle(everything_off: bool) -> &'static str {
    if everything_off {
        tr(
            "搜索本地文件（内置索引）",
            "Search local files (built-in index)",
        )
    } else {
        tr(
            "用 Everything 搜索本地文件",
            "Search local files with Everything",
        )
    }
}

fn fallback_commands() -> Vec<CommandItem> {
    vec![CommandItem {
        id: "files.search.query".into(),
        title: tr("在文件中搜索 {query}", "Search files for {query}").into(),
        subtitle: Some(fallback_subtitle(everything_disabled()).into()),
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
                message: guide_toast(everything_disabled()).to_string(),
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
    // 真机核对生效状态用（用户可在设置页切换 Everything 搜索）。
    log::info!(
        "[dd-ext-filesearch] Everything 搜索：{}",
        if everything_disabled() {
            "关闭（使用内置索引）"
        } else {
            "开启"
        }
    );
    search_index::warm_start();
    run(&spec());
}

#[cfg(test)]
mod tests;
