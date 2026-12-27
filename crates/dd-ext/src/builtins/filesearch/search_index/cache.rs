use super::*;

// ─── 缓存格式与校验（方案 §5.5）──────────────────────────────────────

pub(crate) const CACHE_MAGIC: [u8; 8] = *b"DDRUNIDX";
pub(crate) const CACHE_VERSION: u32 = 1;
pub(crate) const CACHE_HEADER_LEN: usize = 96;
pub(crate) const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_CACHE_ENTRIES: usize = 200_000;
pub(crate) const CACHE_TMP_PREFIX: &str = "index.bin.tmp.";
pub(crate) const CACHE_STALE_AGE: Duration = Duration::from_secs(3600);
pub(crate) const ENTRY_INFO_BYTES: usize = 32;

pub(crate) fn cache_path(appdata: &Path) -> PathBuf {
    appdata
        .join("dd-run")
        .join("cache")
        .join("file-index")
        .join("index.bin")
}

/// 原子写入：临时文件 + `sync_all` + `rename`；失败只记日志并由调用方忽略。
pub(crate) fn save_cache(path: &Path, index: &Index) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "缓存路径缺少父目录"))?;
    fs::create_dir_all(parent)?;
    clean_stale_tmp(parent);

    let bytes = encode_cache(index)?;
    let tmp = parent.join(format!("{CACHE_TMP_PREFIX}{}", std::process::id()));

    let write_result = (|| -> io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }

    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(())
}

pub(crate) fn encode_cache(index: &Index) -> io::Result<Vec<u8>> {
    let mut dirs = Vec::new();
    for dir in &index.dirs {
        let bytes = dir.as_bytes();
        let len = u32::try_from(bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "目录路径过长"))?;
        dirs.extend_from_slice(&len.to_le_bytes());
        dirs.extend_from_slice(bytes);
    }

    let lower = index.lower_names.as_bytes();
    let display = index.display_names.as_bytes();

    let mut info = Vec::with_capacity(index.info.len() * ENTRY_INFO_BYTES);
    for entry in &index.info {
        info.extend_from_slice(&entry.size.to_le_bytes());
        info.extend_from_slice(&entry.modified.to_le_bytes());
        info.extend_from_slice(&entry.lower_start.to_le_bytes());
        info.extend_from_slice(&entry.name_start.to_le_bytes());
        info.extend_from_slice(&entry.dir_id.to_le_bytes());
        info.extend_from_slice(&entry.char_len.to_le_bytes());
        info.push(entry.flags);
        info.push(entry._pad);
    }

    let entry_count = u32::try_from(index.info.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "条目数超出缓存格式上限"))?;
    let dir_count = u32::try_from(index.dirs.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "目录数超出缓存格式上限"))?;
    if index.info.len() > MAX_CACHE_ENTRIES || index.dirs.len() > MAX_CACHE_ENTRIES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "条目/目录数超过缓存格式上限",
        ));
    }

    let payload_len = dirs
        .len()
        .checked_add(lower.len())
        .and_then(|n| n.checked_add(display.len()))
        .and_then(|n| n.checked_add(info.len()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "缓存载荷长度溢出"))?;
    if payload_len as u64 > MAX_CACHE_BYTES.saturating_sub(CACHE_HEADER_LEN as u64) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "缓存载荷超过 64 MB 上限",
        ));
    }

    let mut payload = Vec::with_capacity(payload_len);
    payload.extend_from_slice(&dirs);
    payload.extend_from_slice(lower);
    payload.extend_from_slice(display);
    payload.extend_from_slice(&info);
    let checksum = fnv1a64(&payload);

    let mut out = Vec::with_capacity(CACHE_HEADER_LEN + payload.len());
    write_cache_header(
        &mut out,
        index.built_at,
        index.scope_sig,
        index.truncated,
        entry_count,
        dir_count,
        lower.len() as u64,
        display.len() as u64,
        dirs.len() as u64,
        info.len() as u64,
        checksum,
    );
    out.extend_from_slice(&payload);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn write_cache_header(
    out: &mut Vec<u8>,
    built_at: u64,
    scope_sig: u64,
    truncated: bool,
    entry_count: u32,
    dir_count: u32,
    lower_len: u64,
    display_len: u64,
    dirs_len: u64,
    info_len: u64,
    checksum: u64,
) {
    out.extend_from_slice(&CACHE_MAGIC);
    out.extend_from_slice(&CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&(if truncated { 1u32 } else { 0 }).to_le_bytes());
    out.extend_from_slice(&built_at.to_le_bytes());
    out.extend_from_slice(&scope_sig.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&dir_count.to_le_bytes());
    out.extend_from_slice(&lower_len.to_le_bytes());
    out.extend_from_slice(&display_len.to_le_bytes());
    out.extend_from_slice(&dirs_len.to_le_bytes());
    out.extend_from_slice(&info_len.to_le_bytes());
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
}

/// 读取缓存；任何校验失败 → `None`（调用方重建），绝不 panic。
pub(crate) fn load_cache(
    path: &Path,
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    let parent = path.parent()?;
    clean_stale_tmp(parent);

    let len = fs::metadata(path).ok()?.len();
    if len > MAX_CACHE_BYTES {
        log::debug!("[dd-ext-filesearch] 缓存文件超过 64 MB，忽略");
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_CACHE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != len {
        return None;
    }
    load_cache_bytes_impl(&bytes, expected_sig, now, max_entries)
}

/// 纯字节解析入口（测试可注入任意坏样本）。
#[cfg(test)]
pub(crate) fn load_cache_bytes(
    bytes: &[u8],
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    load_cache_bytes_impl(bytes, expected_sig, now, max_entries)
}

/// 缓存被拒绝：记录不含路径/名称的原因，便于判断重建来源（方案 §5.9）。
pub(crate) fn cache_reject<T>(reason: &'static str) -> Option<T> {
    log::debug!("[dd-ext-filesearch] 本地索引缓存 invalid reason={reason}");
    None
}

/// 已校验的缓存头（定长 96 字节区）。
struct CacheHeader {
    flags: u32,
    built_at: u64,
    scope_sig: u64,
    entry_count: usize,
    dir_count: usize,
    lower_len: u64,
    display_len: u64,
    dirs_len: u64,
    info_len: u64,
    checksum: u64,
}

pub(crate) fn load_cache_bytes_impl(
    bytes: &[u8],
    expected_sig: u64,
    now: u64,
    max_entries: usize,
) -> Option<Index> {
    let header = parse_cache_header(bytes)?;
    validate_cache_header(bytes, &header, expected_sig, now)?;

    let dirs_start = CACHE_HEADER_LEN;
    let dirs_end = dirs_start.checked_add(header.dirs_len as usize)?;
    let lower_end = dirs_end.checked_add(header.lower_len as usize)?;
    let display_end = lower_end.checked_add(header.display_len as usize)?;
    let info_end = display_end.checked_add(header.info_len as usize)?;
    if info_end != bytes.len() {
        return cache_reject("payload-boundary");
    }

    let dirs = parse_cache_dirs(bytes, dirs_start, dirs_end, header.dir_count)?;

    let Some(lower_raw) = bytes.get(dirs_end..lower_end) else {
        return cache_reject("payload-boundary");
    };
    let Some(display_raw) = bytes.get(lower_end..display_end) else {
        return cache_reject("payload-boundary");
    };
    let Ok(lower) = std::str::from_utf8(lower_raw) else {
        return cache_reject("invalid-utf8-names");
    };
    let Ok(display) = std::str::from_utf8(display_raw) else {
        return cache_reject("invalid-utf8-names");
    };

    let entries = parse_cache_entries(bytes, display_end, info_end, &header)?;

    if !validate_name_offsets(lower, &entries.lower_starts, None) {
        return cache_reject("name-offsets-lower");
    }
    if !validate_name_offsets(display, &entries.name_starts, Some(&entries.char_lens)) {
        return cache_reject("name-offsets-display");
    }

    let mut index = Index::new(header.built_at, header.scope_sig, max_entries);
    index.lower_names = lower.to_string();
    index.display_names = display.to_string();
    index.info = entries.info;
    index.dirs = dirs;
    index.truncated = header.flags & 1 != 0;
    index.incomplete = false;
    index.unreadable = 0;
    index.roots_readable = 1;
    Some(index)
}

/// 解析定长头：魔数 / 版本 / 标志位 / 各段长度与校验和（截断即拒绝）。
fn parse_cache_header(bytes: &[u8]) -> Option<CacheHeader> {
    if bytes.len() < CACHE_HEADER_LEN {
        return cache_reject("header-truncated");
    }
    if bytes.get(0..8)? != CACHE_MAGIC.as_slice() {
        return cache_reject("bad-magic");
    }
    if read_u32(bytes, 8)? != CACHE_VERSION {
        return cache_reject("bad-version");
    }

    let flags = match read_u32(bytes, 12) {
        Some(value) => value,
        None => return cache_reject("header-truncated"),
    };
    if flags & !1 != 0 {
        return cache_reject("unknown-flags");
    }
    let Some(built_at) = read_u64(bytes, 16) else {
        return cache_reject("header-truncated");
    };
    let Some(scope_sig) = read_u64(bytes, 24) else {
        return cache_reject("header-truncated");
    };
    let Some(entry_count) = read_u32(bytes, 32) else {
        return cache_reject("header-truncated");
    };
    let Some(dir_count) = read_u32(bytes, 36) else {
        return cache_reject("header-truncated");
    };
    let Some(lower_len) = read_u64(bytes, 40) else {
        return cache_reject("header-truncated");
    };
    let Some(display_len) = read_u64(bytes, 48) else {
        return cache_reject("header-truncated");
    };
    let Some(dirs_len) = read_u64(bytes, 56) else {
        return cache_reject("header-truncated");
    };
    let Some(info_len) = read_u64(bytes, 64) else {
        return cache_reject("header-truncated");
    };
    let Some(checksum) = read_u64(bytes, 72) else {
        return cache_reject("header-truncated");
    };
    Some(CacheHeader {
        flags,
        built_at,
        scope_sig,
        entry_count: entry_count as usize,
        dir_count: dir_count as usize,
        lower_len,
        display_len,
        dirs_len,
        info_len,
        checksum,
    })
}

/// 校验头与文件级约束：保留位 / 时间 / 作用域签名 / 大小与条数上限 /
/// 各段长度恒等式 / info 段长度 / 校验和。
fn validate_cache_header(
    bytes: &[u8],
    header: &CacheHeader,
    expected_sig: u64,
    now: u64,
) -> Option<()> {
    if bytes.get(80..96)?.iter().any(|byte| *byte != 0) {
        return cache_reject("reserved-not-zero");
    }
    if header.built_at > now.saturating_add(300) {
        return cache_reject("future-built-at");
    }
    if header.scope_sig != expected_sig {
        return cache_reject("scope-mismatch");
    }

    let file_len = bytes.len() as u64;
    if file_len > MAX_CACHE_BYTES {
        return cache_reject("file-too-large");
    }
    if header.entry_count > MAX_CACHE_ENTRIES || header.dir_count > MAX_CACHE_ENTRIES {
        return cache_reject("count-overflow");
    }
    for len in [
        header.lower_len,
        header.display_len,
        header.dirs_len,
        header.info_len,
    ] {
        if len > MAX_CACHE_BYTES {
            return cache_reject("declared-length-overflow");
        }
    }

    let expected_len = CACHE_HEADER_LEN as u64;
    let expected_len = match expected_len
        .checked_add(header.dirs_len)
        .and_then(|total| total.checked_add(header.lower_len))
        .and_then(|total| total.checked_add(header.display_len))
        .and_then(|total| total.checked_add(header.info_len))
    {
        Some(total) => total,
        None => return cache_reject("length-overflow"),
    };
    if expected_len != file_len {
        return cache_reject("size-identity");
    }
    let expected_info_len = match (header.entry_count as u64).checked_mul(ENTRY_INFO_BYTES as u64) {
        Some(total) => total,
        None => return cache_reject("length-overflow"),
    };
    if header.info_len != expected_info_len {
        return cache_reject("info-len");
    }
    if header.checksum != fnv1a64(&bytes[CACHE_HEADER_LEN..]) {
        return cache_reject("checksum");
    }
    Some(())
}

/// 解析目录段：`u32` 长度前缀 + UTF-8 路径，必须恰好占满 `[dirs_start, dirs_end)`。
fn parse_cache_dirs(
    bytes: &[u8],
    dirs_start: usize,
    dirs_end: usize,
    dir_count: usize,
) -> Option<Vec<Box<str>>> {
    let mut dirs = Vec::with_capacity(dir_count);
    let mut pos = dirs_start;
    for _ in 0..dir_count {
        let len = read_u32(bytes, pos)? as usize;
        pos = pos.checked_add(4)?;
        let end = pos.checked_add(len)?;
        if end > dirs_end {
            return cache_reject("dirs-length");
        }
        let Some(raw) = bytes.get(pos..end) else {
            return cache_reject("dirs-length");
        };
        let Ok(dir) = std::str::from_utf8(raw) else {
            return cache_reject("invalid-utf8-dirs");
        };
        dirs.push(dir.into());
        pos = end;
    }
    if pos != dirs_end {
        return cache_reject("dirs-length");
    }
    Some(dirs)
}

/// 解析出的条目索引区（定长条目 + 名称偏移辅助列）。
struct CacheEntries {
    info: Vec<EntryInfo>,
    lower_starts: Vec<u32>,
    name_starts: Vec<u32>,
    char_lens: Vec<u16>,
}

/// 解析 info 段：每条 32 字节定长条目，校验标志位 / 名称长度 / 目录 id 范围，
/// 且必须恰好占满 `[start, info_end)`。
fn parse_cache_entries(
    bytes: &[u8],
    start: usize,
    info_end: usize,
    header: &CacheHeader,
) -> Option<CacheEntries> {
    let entry_count = header.entry_count;
    let dir_count = header.dir_count;
    let mut info = Vec::with_capacity(entry_count);
    let mut lower_starts = Vec::with_capacity(entry_count);
    let mut name_starts = Vec::with_capacity(entry_count);
    let mut char_lens = Vec::with_capacity(entry_count);
    let mut pos = start;
    for _ in 0..entry_count {
        let size = read_u64(bytes, pos)?;
        let modified = read_i64(bytes, pos + 8)?;
        let lower_start = read_u32(bytes, pos + 16)?;
        let name_start = read_u32(bytes, pos + 20)?;
        let dir_id = read_u32(bytes, pos + 24)?;
        let char_len = read_u16(bytes, pos + 28)?;
        let flags = *bytes.get(pos + 30)?;
        pos = pos.checked_add(ENTRY_INFO_BYTES)?;

        if flags & !1 != 0 || char_len == 0 || char_len > 4096 {
            return cache_reject("entry-metadata");
        }
        if dir_id as usize >= dir_count {
            return cache_reject("dir-id-range");
        }
        lower_starts.push(lower_start);
        name_starts.push(name_start);
        char_lens.push(char_len);
        info.push(EntryInfo {
            size,
            modified,
            lower_start,
            name_start,
            dir_id,
            char_len,
            flags,
            _pad: 0,
        });
    }
    if pos != info_end {
        return cache_reject("info-length");
    }
    Some(CacheEntries {
        info,
        lower_starts,
        name_starts,
        char_lens,
    })
}

pub(crate) fn validate_name_offsets(
    region: &str,
    starts: &[u32],
    char_lens: Option<&[u16]>,
) -> bool {
    let bytes = region.as_bytes();
    if starts.is_empty() {
        return bytes.is_empty();
    }
    if starts[0] != 0 {
        return false;
    }

    let mut previous = None;
    for (i, &start) in starts.iter().enumerate() {
        let start = start as usize;
        if start >= bytes.len() {
            return false;
        }
        if let Some(prev) = previous {
            if start <= prev {
                return false;
            }
        }
        previous = Some(start);

        let Some(offset) = bytes[start..].iter().position(|byte| *byte == b'\n') else {
            return false;
        };
        let end = start + offset;
        let next = end + 1;
        if i + 1 < starts.len() {
            if starts[i + 1] as usize != next {
                return false;
            }
        } else if next != bytes.len() {
            return false;
        }

        let Some(name) = region.get(start..end) else {
            return false;
        };
        if let Some(lens) = char_lens {
            if name.chars().count() != lens[i] as usize {
                return false;
            }
        }
    }
    true
}

pub(crate) fn clean_stale_tmp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(CACHE_TMP_PREFIX) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if now
            .duration_since(modified)
            .map(|age| age >= CACHE_STALE_AGE)
            .unwrap_or(false)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub(crate) fn read_u16(bytes: &[u8], pos: usize) -> Option<u16> {
    let slice = bytes.get(pos..pos.checked_add(2)?)?;
    Some(u16::from_le_bytes(slice.try_into().ok()?))
}

pub(crate) fn read_u32(bytes: &[u8], pos: usize) -> Option<u32> {
    let slice = bytes.get(pos..pos.checked_add(4)?)?;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

pub(crate) fn read_u64(bytes: &[u8], pos: usize) -> Option<u64> {
    let slice = bytes.get(pos..pos.checked_add(8)?)?;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}

pub(crate) fn read_i64(bytes: &[u8], pos: usize) -> Option<i64> {
    let slice = bytes.get(pos..pos.checked_add(8)?)?;
    Some(i64::from_le_bytes(slice.try_into().ok()?))
}
