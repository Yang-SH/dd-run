use super::*;

// ─── 进程内路径索引（invoke 时按 id 找回完整路径）─────────────────────
// 进程随 stdin 循环常驻，索引单调递增、无碰撞；会话结束随进程退出释放。
// `HashMap::new()` 非 const，用 `LazyLock` 惰性初始化。
//
// ⚠️ 容量上限：扩展进程长驻，若只增不删，索引会随 `get_items` 调用次数无限
// 增长（每页最多 RESULT_LIMIT=30 条），与「连续 100 次请求无内存泄漏」的验收
// （§三 测试清单 / §8.4.5 第 10 项）直接冲突。故超出上限时淘汰**最旧**的一批：
// id 单调递增 → 最小即最旧；最近注册的 id 恒在保留范围内，因此
// 「注册后立即 lookup」永远命中（这是 invoke 链路的唯一用法）。
pub(crate) const PATH_INDEX_CAP: usize = 1024;
pub(crate) static PATH_INDEX: LazyLock<Mutex<HashMap<u64, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub(crate) static PATH_NEXT: AtomicU64 = AtomicU64::new(1);

pub(crate) fn register_path(path: &str) -> u64 {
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

pub(crate) fn lookup_path(id: u64) -> Option<String> {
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
pub(crate) fn path_to_file_url(path: &str) -> String {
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
pub(crate) fn percent_encode_path(s: &str) -> String {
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
pub(crate) fn path_index_len() -> usize {
    PATH_INDEX.lock().unwrap_or_else(|e| e.into_inner()).len()
}
