use super::*;

/// 显式栈扫描：深度限制、条目上限、排除目录、隐藏/系统、目录 reparse 跳过。
///
/// `cancel` 必须廉价（是否探测 Everything、如何节流由调用方负责）。
pub(crate) fn build_index(cfg: &Config, cancel: &dyn Fn() -> bool) -> BuildOutcome {
    lower_thread_priority();

    let mut index = Index::new(unix_now(), scope_sig(cfg), cfg.max_entries);
    let mut dir_keys: HashMap<String, u32> = HashMap::new();
    // 根按配置顺序处理：反序入栈，`pop()` 后第一个根最先扫描（方案 §5.3「按根顺序先到先得」）。
    let mut stack: Vec<(PathBuf, usize)> = cfg
        .roots
        .iter()
        .rev()
        .cloned()
        .map(|root| (root, 0usize))
        .collect();

    let mut scanned = 0usize;
    let mut root_failed = false;

    'scan: while let Some((dir, depth)) = stack.pop() {
        if cancel() {
            return BuildOutcome::Cancelled;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                index.unreadable += 1;
                if depth == 0 {
                    root_failed = true;
                }
                log::debug!("[dd-ext-filesearch] 本地索引目录不可读（depth={depth}），跳过");
                continue;
            }
        };
        if depth == 0 {
            index.roots_readable += 1;
        }

        let mut children: Vec<(String, fs::DirEntry)> = entries
            .filter_map(Result::ok)
            .map(|entry| (entry.file_name().to_string_lossy().to_lowercase(), entry))
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));

        let parent = dir.to_string_lossy().into_owned();
        let parent_dir_id = intern_dir(&mut index.dirs, &mut dir_keys, &parent);

        // 子目录收集后反序入栈，使排序在前的子目录先被扫描（确定性 + 升序 DFS）。
        let mut descend: Vec<PathBuf> = Vec::new();
        for (_, entry) in children {
            scanned += 1;
            if scanned.is_multiple_of(2048) {
                std::thread::yield_now();
                if cancel() {
                    return BuildOutcome::Cancelled;
                }
            }

            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                continue;
            };
            if !valid_name(name) {
                continue;
            }

            let metadata = match entry.metadata() {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let attrs = file_attributes(&metadata);
            if is_hidden_or_system(attrs, cfg!(windows), name) {
                continue;
            }

            let is_symlink = entry.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            let is_reparse = is_reparse_point(attrs) || is_symlink;
            // reparse 条目（junction / symlink / OneDrive 占位符）需要跟随一次
            // 元数据判断目标是否目录；文件级占位符仍收录，目录级跳过。
            let is_dir = if is_reparse {
                fs::metadata(entry.path())
                    .map(|target| target.is_dir())
                    .unwrap_or_else(|_| metadata.is_dir())
            } else {
                metadata.is_dir()
            };
            if skip_dir_reparse(is_dir, is_reparse) {
                continue;
            }
            if is_dir && is_excluded(name, &cfg.excludes) {
                continue;
            }

            let size = if is_dir { 0 } else { metadata.len() };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0);
            append_entry(&mut index, name, parent_dir_id, size, modified, is_dir);

            // 达到条目上限立即停止全部扫描（方案 §5.3），不再读取后续根/目录。
            if index.info.len() >= cfg.max_entries {
                index.truncated = true;
                break 'scan;
            }

            if is_dir && depth + 1 < cfg.max_depth {
                descend.push(entry.path());
            }
        }
        for path in descend.into_iter().rev() {
            stack.push((path, depth + 1));
        }
    }

    index.incomplete = root_failed || cfg.roots.is_empty();
    BuildOutcome::Completed(index)
}

pub(crate) fn intern_dir(
    dirs: &mut Vec<Box<str>>,
    keys: &mut HashMap<String, u32>,
    path: &str,
) -> u32 {
    let key = root_key(Path::new(path));
    if let Some(&id) = keys.get(&key) {
        return id;
    }
    let id = dirs.len() as u32;
    dirs.push(path.into());
    keys.insert(key, id);
    id
}

pub(crate) fn append_entry(
    index: &mut Index,
    name: &str,
    dir_id: u32,
    size: u64,
    modified: i64,
    is_dir: bool,
) {
    let lower = name.to_lowercase();
    let lower_start = index.lower_names.len() as u32;
    index.lower_names.push_str(&lower);
    index.lower_names.push('\n');

    let name_start = index.display_names.len() as u32;
    index.display_names.push_str(name);
    index.display_names.push('\n');

    let char_len = name.chars().count().min(u16::MAX as usize) as u16;
    index.info.push(EntryInfo {
        size,
        modified,
        lower_start,
        name_start,
        dir_id,
        char_len,
        flags: u8::from(is_dir),
        _pad: 0,
    });
}

/// 纯谓词：目录 reparse（junction / symlink）跳过；文件级 reparse 保留。
pub(crate) fn skip_dir_reparse(is_dir: bool, is_reparse: bool) -> bool {
    is_dir && is_reparse
}

pub(crate) fn is_reparse_point(attrs: u32) -> bool {
    attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// 纯谓词：Windows 看属性位，非 Windows 以 `.` 开头视为隐藏。
pub(crate) fn is_hidden_or_system(attrs: u32, is_windows: bool, name: &str) -> bool {
    if is_windows {
        attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
    } else {
        name.starts_with('.')
    }
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(|ch| ch.is_control())
}

pub(crate) fn is_excluded(name: &str, excludes: &[String]) -> bool {
    let lower = name.to_lowercase();
    excludes.iter().any(|item| item == &lower)
}

#[cfg(windows)]
pub(crate) fn file_attributes(metadata: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes()
}

#[cfg(not(windows))]
pub(crate) fn file_attributes(_metadata: &std::fs::Metadata) -> u32 {
    0
}

pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// 扫描线程降到低于普通优先级；失败忽略。
#[cfg(windows)]
pub(crate) fn lower_thread_priority() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };

    // SAFETY: `GetCurrentThread` 返回当前线程伪句柄，无需释放；失败不影响正确性。
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
pub(crate) fn lower_thread_priority() {}

/// 仅测试：由现成命中构造 Index，供 T4/T8/T9 的 Prebuilt 用例使用。
#[cfg(test)]
pub(crate) fn index_from_hits(hits: Vec<LocalHit>, truncated: bool, max_entries: usize) -> Index {
    let mut index = Index::new(unix_now(), 0, max_entries);
    let mut dir_keys = HashMap::new();
    for hit in hits {
        let dir_id = intern_dir(&mut index.dirs, &mut dir_keys, &hit.dir);
        append_entry(
            &mut index,
            &hit.name,
            dir_id,
            hit.size,
            hit.modified,
            hit.is_dir,
        );
    }
    index.truncated = truncated;
    index.roots_readable = 1;
    index
}
