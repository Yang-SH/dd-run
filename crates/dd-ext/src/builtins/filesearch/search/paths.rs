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

/// 当前索引条目数（仅测试用，用于断言容量上限生效）。
#[cfg(test)]
pub(crate) fn path_index_len() -> usize {
    PATH_INDEX.lock().unwrap_or_else(|e| e.into_inner()).len()
}
