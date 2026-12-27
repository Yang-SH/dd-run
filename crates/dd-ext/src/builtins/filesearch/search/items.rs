use super::*;

pub(crate) fn human_size(bytes: u64) -> String {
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

pub(crate) fn to_command_item(entry: &FileEntry, budget: &IconBudget) -> CommandItem {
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
pub(crate) fn hint_item() -> CommandItem {
    hint_item_with_subtitle(tr("Everything 已就绪", "Everything is ready"))
}

/// 空查询提示：副标题按本地索引状态选择（方案 §5.7）。
pub(crate) fn hint_item_with_subtitle(subtitle: &str) -> CommandItem {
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
pub(crate) fn hint_subtitle(
    status: crate::builtins::filesearch::search_index::LocalStatus,
) -> &'static str {
    use crate::builtins::filesearch::search_index::LocalStatus;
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
pub(crate) fn guide_item() -> CommandItem {
    guide_item_with(everything_disabled())
}

/// 引导项文案（按后端开关分支）：关闭 Everything 是用户主动选择，不得再提示
/// 「安装 / 运行 Everything」。
pub(crate) fn guide_item_with(everything_off: bool) -> CommandItem {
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
pub(crate) fn guide_toast(everything_off: bool) -> &'static str {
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

pub(crate) fn error_item(msg: &str) -> CommandItem {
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
pub(crate) const EXT_DESC_ZH: &str = "基于 Everything 的本地文件搜索（Ctrl+F 一键直达）";
pub(crate) const EXT_DESC_EN: &str = "Local file search powered by Everything (Ctrl+F to jump in)";
pub(crate) const TOP_LEVEL_SUBTITLE_ZH: &str = "输入关键词搜索本地文件（或按 Ctrl+F 直达）";
pub(crate) const TOP_LEVEL_SUBTITLE_EN: &str =
    "Type a query to search local files (or press Ctrl+F to jump in)";

pub(crate) fn spec() -> ExtensionSpec {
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

pub(crate) fn top_level_commands() -> Vec<CommandItem> {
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
pub(crate) fn fallback_subtitle(everything_off: bool) -> &'static str {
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

pub(crate) fn fallback_commands() -> Vec<CommandItem> {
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
pub(crate) fn get_file_items(params: &GetItemsParams) -> GetItemsResult {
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
        if t.channel.is_empty() {
            "none"
        } else {
            t.channel
        },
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
pub(crate) fn list_dir_children(dir_query: &str, limit: usize) -> Option<Vec<FileEntry>> {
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
pub(crate) enum LocalIndexMode {
    /// 生产：使用进程级本地索引状态机。
    Global,
    /// 关闭本地索引：回落引导项（测试/CI 注入用；生产关闭由状态机自行处理）。
    #[cfg(test)]
    Disabled,
    /// 单测：注入预构建索引，不依赖全局状态。
    #[cfg(test)]
    Prebuilt(Arc<crate::builtins::filesearch::search_index::Index>),
    /// 单测：强制「构建中」分支。
    #[cfg(test)]
    ForcedBuilding,
}

pub(crate) fn local_status(
    mode: &LocalIndexMode,
) -> crate::builtins::filesearch::search_index::LocalStatus {
    match mode {
        LocalIndexMode::Global => crate::builtins::filesearch::search_index::status(),
        #[cfg(test)]
        LocalIndexMode::Disabled => {
            crate::builtins::filesearch::search_index::LocalStatus::Disabled
        }
        #[cfg(test)]
        LocalIndexMode::Prebuilt(index) => {
            crate::builtins::filesearch::search_index::status_of(index)
        }
        #[cfg(test)]
        LocalIndexMode::ForcedBuilding => {
            crate::builtins::filesearch::search_index::LocalStatus::Loading
        }
    }
}

/// 可用性注入版（§9.3 L1：单测不依赖 Everything/es.exe——离线确定性）。
pub(crate) fn get_file_items_with(params: &GetItemsParams, available: bool) -> GetItemsResult {
    get_file_items_with_sources(params, available, LocalIndexMode::Global)
}

pub(crate) fn get_file_items_with_sources(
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
            // 2026-12-26 方案 §5.4：仅 Everything 通道剥离 `ext:` / `path:` / `dm:` 等
            // 语法 token 后再评分（纯语法查询剥离为空 → 全员 0 分，稳定排序保持
            // Everything 原始返回序）。本地索引分支仍传原 query。
            let needle = score_needle(query);
            let mut scored: Vec<(f64, FileEntry)> = entries
                .into_iter()
                .map(|e| (score(&e, &needle, &matcher, recency_floor), e))
                .collect();
            sort_scored(&mut scored);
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
pub(crate) fn guide_result() -> GetItemsResult {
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
pub(crate) fn file_entry_from_hit(
    hit: crate::builtins::filesearch::search_index::LocalHit,
) -> FileEntry {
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
pub(crate) fn index_truncated_item(max_entries: usize) -> CommandItem {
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
pub(crate) fn local_items(query: &str, local: &LocalIndexMode) -> GetItemsResult {
    let t_query = Instant::now();
    let result = match local {
        LocalIndexMode::Global => crate::builtins::filesearch::search_index::search(query),
        #[cfg(test)]
        LocalIndexMode::Disabled => {
            crate::builtins::filesearch::search_index::LocalSearch::Disabled
        }
        #[cfg(test)]
        LocalIndexMode::Prebuilt(index) => {
            crate::builtins::filesearch::search_index::search_in(index, query)
        }
        #[cfg(test)]
        LocalIndexMode::ForcedBuilding => {
            crate::builtins::filesearch::search_index::LocalSearch::Building
        }
    };
    let query_ms = elapsed_ms(t_query);

    match result {
        crate::builtins::filesearch::search_index::LocalSearch::Ready {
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
            // 与 Everything 通道共用排序：`(score desc, is_dir desc, 输入序)`。
            sort_scored(&mut scored);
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
        crate::builtins::filesearch::search_index::LocalSearch::Building => {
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
        crate::builtins::filesearch::search_index::LocalSearch::Unavailable
        | crate::builtins::filesearch::search_index::LocalSearch::Disabled => guide_result(),
    }
}
