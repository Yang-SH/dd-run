use super::*;

/// 定位 es.exe（Everything 官方命令行工具，走 IPC，**无需开启 HTTP 服务器**）。
///
/// 优先级：`DDRUN_ES_PATH`（完整路径）→ PATH 中的 `es.exe`（winget 安装后即在 PATH）
/// → `DDRUN_EVERYTHING_DIR`（用户给出的 Everything 安装目录）。
pub(crate) fn es_exe_path() -> Option<PathBuf> {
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
pub(crate) fn interpret_es_output(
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
pub(crate) fn run_es(exe: &std::path::Path, args: &[&str]) -> anyhow::Result<Vec<FileEntry>> {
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
pub(crate) fn decode_output(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let cp = unsafe { windows_sys::Win32::System::Console::GetConsoleOutputCP() };
    decode_with_codepage(bytes, cp).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(not(windows))]
pub(crate) fn decode_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// 按指定代码页把多字节串转 UTF-16 再到 `String`（`MultiByteToWideChar`）。
#[cfg(windows)]
pub(crate) fn decode_with_codepage(bytes: &[u8], codepage: u32) -> Option<String> {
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
pub(crate) struct EsEntry {
    /// 完整路径（目录以 `\` 结尾）
    pub(crate) filename: String,
    #[serde(default)]
    pub(crate) size: u64,
    /// Windows FILETIME（100ns 间隔，自 1601-01-01 UTC）
    #[serde(default)]
    pub(crate) date_modified: i64,
    /// Win32 文件属性位；`0x10` = FILE_ATTRIBUTE_DIRECTORY
    #[serde(default)]
    pub(crate) attributes: u32,
}

/// 解析后的单条文件（扩展内部表示）。
pub(crate) struct FileEntry {
    pub(crate) name: String,
    pub(crate) dir: String,
    pub(crate) size: u64,
    /// Unix 秒（解析失败为 0）；用于近因加分。
    pub(crate) modified: i64,
    /// Everything 原始日期串（用于详情展示，避免二次格式化）。
    pub(crate) modified_raw: String,
    pub(crate) is_dir: bool,
}

impl FileEntry {
    pub(crate) fn full_path(&self) -> String {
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
pub(crate) const FILETIME_UNIX_DIFF: i64 = 11_644_473_600; // 1601-01-01 → 1970-01-01 的秒数
pub(crate) fn filetime_to_unix(ft: i64) -> i64 {
    if ft <= 0 {
        0
    } else {
        ft / 10_000_000 - FILETIME_UNIX_DIFF
    }
}

/// 合并 FILETIME 的高/低 32 位为一个 i64（IPC 通道用；纯函数便于离线单测）。
/// Windows `FILETIME` = 100ns 间隔、自 1601-01-01 起算的 64 位值，拆为两个 u32。
#[cfg(any(windows, test))]
pub(crate) fn combine_filetime(high: u32, low: u32) -> i64 {
    (((high as u64) << 32) | (low as u64)) as i64
}

/// 由原始字段构造 `FileEntry`——**es.exe 与 IPC 两条通道共用**（纯函数，便于离线单测）。
/// `attributes` 为 0（通道未提供属性）时退回 `guess_is_dir` 启发式；否则用
/// `FILE_ATTRIBUTE_DIRECTORY (0x10)` 精确判定。
pub(crate) fn make_entry(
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
pub(crate) fn format_filetime(ft: i64) -> String {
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
pub(crate) fn split_path(full: &str) -> (String, String) {
    let t = full.trim_end_matches(['\\', '/']);
    match t.rsplit_once(['\\', '/']) {
        Some((dir, name)) => (dir.to_string(), name.to_string()),
        None => (String::new(), t.to_string()),
    }
}

pub(crate) fn now_7days_unix() -> i64 {
    Utc::now().timestamp() - 7 * 24 * 3600
}

/// 目录启发式（best-effort）：**仅在 es 未给出 attributes（为 0）时兜底**；
/// 正常情况下由 `FILE_ATTRIBUTE_DIRECTORY` 精确判定。
pub(crate) fn guess_is_dir(name: &str, size: u64, type_field: &str) -> bool {
    if type_field.eq_ignore_ascii_case("folder") {
        return true;
    }
    !name.contains('.') && size == 0
}

/// 错误原始输出截断（R-08）：**按字符**取前 `max` 个——字节切片在本地化/
/// 中文路径下 200 字节可落在多字节字符内（`not a char boundary` panic，
/// sidecar 进程直接退出）。
pub(crate) fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// 解析 es.exe 的 JSON 输出 → `FileEntry` 列表。
///
/// **纯函数（与传输解耦）**：可用 fixture 字符串离线单测（§8.4.2 第 2 条）。
/// ⚠️ es **无结果时输出空字符串**（不是 `[]`），必须按空结果处理。
pub(crate) fn parse_response(body: &str) -> anyhow::Result<Vec<FileEntry>> {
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

/// 回落通道：经 Everything 官方命令行工具 `es.exe`（进程调用，走本机 IPC）检索。
pub(crate) fn search_via_es(q: &str, limit: usize) -> anyhow::Result<Vec<FileEntry>> {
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
