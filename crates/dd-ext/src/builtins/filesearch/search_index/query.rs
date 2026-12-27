use super::*;

// ─── 搜索候选筛选与便宜预排（方案 §5.4）────────────────────────────

pub(crate) const CANDIDATE_LIMIT: usize = 3_000;

#[derive(Debug)]
pub(crate) enum LocalSearch {
    Ready {
        hits: Vec<LocalHit>,
        truncated: bool,
        max_entries: usize,
    },
    Building,
    Unavailable,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalStatus {
    Deferred,
    Loading,
    Ready,
    ReadyTruncated,
    Failed,
    Disabled,
}

/// 纯函数：Global 路径与测试 `Prebuilt` 共用。
pub(crate) fn search_in(index: &Index, query: &str) -> LocalSearch {
    search_candidates(index, query, CANDIDATE_LIMIT)
}

/// 内部实现：`limit` 便于单测覆盖 0/1 边界。
pub(crate) fn search_candidates(index: &Index, query: &str, limit: usize) -> LocalSearch {
    let started = Instant::now();
    let (result, tokens, candidates) = search_candidates_inner(index, query, limit);
    let returned = match &result {
        LocalSearch::Ready { hits, .. } => hits.len(),
        _ => 0,
    };
    // 只记计数与耗时，不记查询文本或文件名（方案 §5.9 隐私口径）。
    log::debug!(
        "[dd-ext-filesearch] 本地索引搜索 tokens={tokens} candidates={candidates} returned={returned} limit={limit} elapsed_ms={:.2}",
        started.elapsed().as_secs_f64() * 1000.0
    );
    result
}

/// 返回 `(结果, token 数, 交集候选数)`，供调用方记录搜索日志。
pub(crate) fn search_candidates_inner(
    index: &Index,
    query: &str,
    limit: usize,
) -> (LocalSearch, usize, usize) {
    let trimmed: String = query.trim().chars().take(256).collect();
    let cleaned = trimmed.replace('"', "");
    let normalized = cleaned.trim().to_lowercase();
    if normalized.is_empty() {
        return (ready(index, Vec::new()), 0, 0);
    }

    let mut tokens: Vec<String> = Vec::new();
    for token in normalized.split_whitespace() {
        if !tokens.iter().any(|existing| existing == token) {
            tokens.push(token.to_string());
            if tokens.len() == 8 {
                break;
            }
        }
    }
    if tokens.is_empty() {
        return (ready(index, Vec::new()), 0, 0);
    }
    let token_count = tokens.len();

    let query_chars = normalized.chars().filter(|ch| !ch.is_whitespace()).count();
    let mut sets: Vec<(usize, Vec<u32>)> = tokens
        .iter()
        .enumerate()
        .map(|(i, token)| (i, entry_ids(index, token)))
        .collect();
    if sets.iter().any(|(_, ids)| ids.is_empty()) {
        return (ready(index, Vec::new()), token_count, 0);
    }
    sets.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then(a.0.cmp(&b.0)));

    let mut candidates = sets[0].1.clone();
    for (_, other) in &sets[1..] {
        candidates = intersect_sorted(&candidates, other);
        if candidates.is_empty() {
            return (ready(index, Vec::new()), token_count, 0);
        }
    }
    let candidate_count = candidates.len();

    if limit == 0 {
        return (ready(index, Vec::new()), token_count, candidate_count);
    }
    if candidates.len() > limit {
        let primary = &tokens[sets[0].0];
        let single_token = tokens.len() == 1;
        let mut ranked: Vec<(f64, u32)> = candidates
            .iter()
            .map(|id| {
                (
                    cheap_rank(
                        index,
                        *id as usize,
                        &normalized,
                        primary,
                        single_token,
                        query_chars,
                    ),
                    *id,
                )
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        candidates = ranked.into_iter().take(limit).map(|(_, id)| id).collect();
    }

    let hits = candidates
        .into_iter()
        .map(|id| hit_at(index, id as usize))
        .collect();
    (ready(index, hits), token_count, candidate_count)
}

pub(crate) fn ready(index: &Index, hits: Vec<LocalHit>) -> LocalSearch {
    LocalSearch::Ready {
        hits,
        truncated: index.truncated,
        max_entries: index.max_entries,
    }
}

pub(crate) fn entry_ids(index: &Index, token: &str) -> Vec<u32> {
    let mut ids = Vec::new();
    for (pos, _) in index.lower_names.match_indices(token) {
        let partition = index
            .info
            .partition_point(|entry| (entry.lower_start as usize) <= pos);
        if partition == 0 {
            continue;
        }
        let id = (partition - 1) as u32;
        if ids.last() != Some(&id) {
            ids.push(id);
        }
    }
    ids
}

pub(crate) fn intersect_sorted(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                out.push(left[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out
}

pub(crate) fn cheap_rank(
    index: &Index,
    id: usize,
    normalized_query: &str,
    primary_token: &str,
    single_token: bool,
    query_chars: usize,
) -> f64 {
    let Some(entry) = index.info.get(id) else {
        return 0.0;
    };
    let lower = name_slice(&index.lower_names, entry.lower_start);
    let display = name_slice(&index.display_names, entry.name_start);
    let Some(pos) = lower.find(primary_token) else {
        return 0.0;
    };

    let mut score = if single_token && lower == normalized_query {
        100.0
    } else if pos == 0 {
        90.0
    } else {
        let previous = lower
            .get(..pos)
            .and_then(|prefix| prefix.chars().next_back());
        if previous.is_some_and(|ch| "\" -_.()[]".contains(ch)) {
            80.0
        } else {
            60.0 - (lower[..pos].chars().count().min(20) as f64) * 0.25
        }
    };

    let char_len = display.chars().count();
    let penalty = char_len.saturating_sub(query_chars).min(40) as f64 * 0.1;
    score -= penalty;
    score
}

pub(crate) fn name_slice(names: &str, start: u32) -> &str {
    let Some(rest) = names.get(start as usize..) else {
        return "";
    };
    let end = rest.find('\n').unwrap_or(rest.len());
    &rest[..end]
}

pub(crate) fn hit_at(index: &Index, id: usize) -> LocalHit {
    let entry = &index.info[id];
    LocalHit {
        name: name_slice(&index.display_names, entry.name_start).to_string(),
        dir: index
            .dirs
            .get(entry.dir_id as usize)
            .map(|dir| dir.to_string())
            .unwrap_or_default(),
        size: entry.size,
        modified: entry.modified,
        is_dir: entry.flags & 1 != 0,
    }
}
