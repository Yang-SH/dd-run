use super::*;

/// N6：拼音映射表与 haystack 逐字符对齐——全拼字符 → 源汉字、分隔空格 →
/// GAP、首字母字符 → 同一源汉字；混合中英标题的拉丁字符跳过但下标对齐。
#[test]
fn n6_pinyin_spans_align_with_haystack() {
    let title = "计算器";
    let hay = pinyin_haystack(title);
    assert_eq!(hay, "jisuanqi jsq");
    let spans = pinyin_spans(title);
    assert_eq!(spans.len(), hay.chars().count(), "映射表与 haystack 等长");
    assert_eq!(
        spans,
        vec![
            0,
            0, // j i → 汉字0（计）
            1,
            1,
            1,
            1, // s u a n → 汉字1（算）
            2,
            2,               // q i → 汉字2（器）
            PINYIN_SPAN_GAP, // 分隔空格
            0,
            1,
            2, // 首字母 j s q → 各自源汉字
        ]
    );
    // 混合中英：「计算 A」→ 拉丁字符不进 haystack，但 enumerate 保持下标对齐
    let mixed = "计算 A";
    let hay2 = pinyin_haystack(mixed);
    assert_eq!(hay2, "jisuan js");
    let spans2 = pinyin_spans(mixed);
    assert_eq!(spans2.len(), hay2.chars().count());
    assert_eq!(spans2, vec![0, 0, 1, 1, 1, 1, PINYIN_SPAN_GAP, 0, 1]);
    // 纯英文 → haystack 与 spans 皆空
    assert!(pinyin_spans("Open Settings").is_empty());
}

/// N10（2026-11-22 真机核对轮修正）：查询态直达条目维护——URL 查询注入、
/// 换查询替换、非形态查询清除、id 前缀幂等（不重复堆积）。
#[test]
fn n10_set_direct_item_maintains_query_shaped_entry() {
    let is_direct = |it: &PanelItem| it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX);
    let mut s = PanelState::new(sample_items());
    // URL 查询 → 注入直达条目且参与可见集（副标题精确命中应排首位附近）
    let direct =
        crate::aggregator::url_path_direct_item("https://github.com", crate::settings::Lang::ZhCn);
    s.set_direct_item(direct);
    s.set_query("https://github.com");
    assert!(
        s.filtered().any(|(_, it)| is_direct(it)),
        "URL 查询下直达条目应可见"
    );
    // 换 URL → 旧条目被替换（不堆积）
    let direct2 =
        crate::aggregator::url_path_direct_item("https://example.com", crate::settings::Lang::ZhCn);
    s.set_direct_item(direct2);
    s.set_query("https://example.com");
    assert_eq!(
        s.filtered().filter(|(_, it)| is_direct(it)).count(),
        1,
        "直达条目恰一条（幂等替换）"
    );
    // 非形态查询 → 清除
    s.set_direct_item(None);
    s.set_query("github");
    assert!(
        s.filtered().all(|(_, it)| !is_direct(it)),
        "清除后不再有直达条目"
    );
}

/// N10 回归锚（真机 panic 2026-11-22）：Esc 清空路径先 `set_query("")`
/// （此刻直达条目仍在 items 中），下一帧 `set_direct_item(None)` 移除使
/// items 减一，随后的 `set_query("")` 因**同查询早退**不重算——首版实现
/// 的 `visible` 持过期索引，`filtered()` 越界 panic。修正后
/// `set_direct_item` 自足重算，本序列不得 panic 且无直达条目残留。
#[test]
fn n10_set_direct_item_clear_with_unchanged_query_no_stale_index() {
    let mut s = PanelState::new(sample_items());
    s.set_direct_item(crate::aggregator::url_path_direct_item(
        "https://github.com",
        crate::settings::Lang::ZhCn,
    ));
    s.set_query("https://github.com");
    s.set_query(""); // Esc 清空：此刻 items 仍含直达条目
    s.set_direct_item(None); // 下一帧清除（items 减一，自行重算）
    s.set_query(""); // 同查询早退——不再重算
    assert!(
        s.filtered()
            .all(|(_, it)| !it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX)),
        "同查询早退路径下不得残留过期索引或直达条目"
    );
}

fn inline_file_item(id: &str, title: &str, path: &str) -> PanelItem {
    PanelItem {
        id: id.into(),
        ext_id: "com.ddrun.filesearch".into(),
        title: title.into(),
        subtitle: path.into(),
        section: "文件".into(),
        icon: None,
        tags: vec!["files".into()],
        result_category: Some("文件".into()),
        pinyin: String::new(),
        command: CommandRef::Invoke,
        more_commands: Vec::new(),
    }
}

/// N11 补缺：后台图标回填只改目标 `recent:<路径>` 项的 icon，不碰 `visible`
/// 与选中下标；路径不匹配返回 false 且不改动任何项。
#[test]
fn n11_set_recent_icon_patches_only_target_item() {
    let recent_path = r"C:\Users\Demo\AppData\Roaming\Microsoft\Windows\Recent\Report.txt.lnk";
    let mut items = sample_items();
    items.push(PanelItem {
        id: format!("recent:{recent_path}"),
        ext_id: "com.ddrun.host".into(),
        title: "Report".into(),
        subtitle: "2026-12-18 10:00".into(),
        section: "最近文件".into(),
        icon: None,
        tags: Vec::new(),
        result_category: Some("文件".into()),
        pinyin: String::new(),
        command: CommandRef::Invoke,
        more_commands: Vec::new(),
    });
    let mut s = PanelState::new(items);
    s.move_down();
    s.move_down();
    s.move_down();
    let visible_before = s.visible.clone();
    let selected_before = s.selected_index();
    let png =
        r"C:\Users\Demo\AppData\Roaming\dd-run\cache\file-icons-v2\file-0123456789abcdef-32.png";

    assert!(
        !s.set_recent_icon(r"C:\Users\Demo\Other.lnk", png),
        "路径不匹配不得误伤任何项"
    );
    assert!(s.items.iter().all(|it| it.icon.is_none()), "不匹配零改动");

    assert!(s.set_recent_icon(recent_path, png), "精确 id 命中");
    let hit = s
        .items
        .iter()
        .find(|it| it.id == format!("recent:{recent_path}"))
        .unwrap();
    assert_eq!(
        hit.icon,
        Some(Icon {
            kind: IconKind::Path,
            value: png.to_string()
        }),
        "目标项 icon 变为 IconKind::Path"
    );
    assert!(
        s.items
            .iter()
            .filter(|it| it.id != format!("recent:{recent_path}"))
            .all(|it| it.icon.is_none()),
        "其余条目图标不变"
    );
    assert_eq!(s.visible, visible_before, "visible 索引表不变（无需重算）");
    assert_eq!(s.selected_index(), selected_before, "选中下标不变");
}

/// 内联文件行：非空查询下与命令行**同榜排序**（合并），空查询不显示。
#[test]
fn inline_items_merge_with_commands_and_hide_on_empty_query() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    let commands = s.visible_count();
    s.set_inline_items(vec![
        inline_file_item("files.open.1", "report.txt", r"C:\report.txt"),
        inline_file_item("files.open.2", "notes.md", r"C:\notes.md"),
    ]);
    assert_eq!(s.visible_count(), commands + 2, "文件行全部在列（不丢行）");
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert!(
        titles.contains(&"report.txt") && titles.contains(&"notes.md"),
        "文件行必须可见：{titles:?}"
    );
    assert_eq!(s.inline_len(), 2);

    s.set_query("");
    assert_eq!(
        s.visible_count(),
        sample_items().len(),
        "空查询不显示内联文件行"
    );
}

/// 合并语义的核心断言：文件名命中时与命令行**交错**排序，而不是被钉在
/// 全部命令结果之后（旧行为）。
#[test]
fn inline_items_interleave_with_command_rows() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    assert!(s.visible_count() > 0, "前置：open 应命中命令行");

    s.set_inline_items(vec![inline_file_item(
        "files.open.1",
        "open.txt",
        r"C:\deep\dir\open.txt",
    )]);
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    let file_pos = titles
        .iter()
        .position(|t| *t == "open.txt")
        .expect("文件行在列");
    assert!(
        file_pos + 1 < titles.len(),
        "文件行应插进命令结果中间而不是固定在末尾：{titles:?}"
    );
}

/// Everything 语法命中但本地模糊不中的文件行不得被丢弃（地板分兜底）。
#[test]
fn inline_items_kept_even_without_local_match() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    s.set_inline_items(vec![inline_file_item(
        "files.open.1",
        "zzz.dat",
        r"C:\zzz.dat",
    )]);
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert!(
        titles.contains(&"zzz.dat"),
        "本地不中也要保留（扩展侧命中）：{titles:?}"
    );
}

/// 查询变化立即丢弃旧文件尾区，避免旧结果残留在新查询下。
#[test]
fn inline_items_dropped_on_query_change() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    s.set_inline_items(vec![inline_file_item(
        "files.open.1",
        "report.txt",
        r"C:\report.txt",
    )]);
    assert_eq!(s.inline_len(), 1);
    s.set_query("copy");
    assert_eq!(s.inline_len(), 0, "查询变化即丢弃文件尾区");
    assert!(
        s.filtered().all(|(_, it)| it.title != "report.txt"),
        "旧文件结果不得出现在新查询下"
    );
}

/// 扩展重新注册 pid 导致 id 漂移时，按路径副标题恢复选中。
#[test]
fn inline_selection_restored_by_path_when_id_changes() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    s.set_inline_items(vec![inline_file_item(
        "files.open.1",
        "report.txt",
        r"C:\report.txt",
    )]);
    s.move_end();
    assert_eq!(
        s.selected_item().map(|it| it.title.as_str()),
        Some("report.txt")
    );
    s.set_inline_items(vec![inline_file_item(
        "files.open.2",
        "report.txt",
        r"C:\report.txt",
    )]);
    assert_eq!(
        s.selected_item().map(|it| it.title.as_str()),
        Some("report.txt"),
        "id 变化后按路径恢复选中，不跳回首项"
    );
}

/// 查询态直达条目仍位于命令区，不得排到文件尾区之后。
#[test]
fn direct_item_stays_before_inline_tail() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    s.set_inline_items(vec![inline_file_item(
        "files.open.1",
        "report.txt",
        r"C:\report.txt",
    )]);
    let mut direct = PanelItem::new("open https://example.com");
    direct.id = format!(
        "{}https://example.com",
        crate::aggregator::DIRECT_ITEM_PREFIX
    );
    s.set_direct_item(Some(direct));
    let idx: Vec<(&str, usize)> = s
        .filtered()
        .enumerate()
        .filter(|(_, (_, it))| {
            it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX) || it.title == "report.txt"
        })
        .map(|(i, (_, it))| (it.id.as_str(), i))
        .collect();
    assert_eq!(idx.len(), 2);
    assert!(idx[0].1 < idx[1].1, "直达条目应在文件尾区之前：{idx:?}");
}

fn sample_items() -> Vec<PanelItem> {
    vec![
        PanelItem {
            id: "settings".into(),
            ext_id: "ext.a".into(),
            title: "Open Settings".into(),
            subtitle: "Open the settings page".into(),
            section: "System".into(),
            icon: None,
            tags: vec!["config".into()],
            result_category: None,
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        },
        PanelItem {
            id: "file".into(),
            ext_id: "ext.a".into(),
            title: "Open File".into(),
            subtitle: "Browse files".into(),
            section: "Files".into(),
            icon: None,
            tags: vec!["browse".into()],
            result_category: None,
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        },
        PanelItem {
            id: "copy".into(),
            ext_id: "ext.a".into(),
            title: "Copy Path".into(),
            subtitle: "Copy current path".into(),
            section: "Files".into(),
            icon: None,
            tags: vec!["clipboard".into()],
            result_category: None,
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        },
    ]
}

#[test]
fn empty_query_shows_all_and_selects_first() {
    let s = PanelState::new(sample_items());
    assert_eq!(s.visible_count(), 3);
    assert_eq!(s.selected_index(), Some(0));
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Open Settings")
    );
}

/// 真机反馈（2026-09-04）：首屏默认不铺全部应用（WithoutApps 视图），
/// 「应用」类项在空查询下隐藏、查询时仍参与匹配。
#[test]
fn empty_view_without_apps_hides_apps_on_empty_query_only() {
    let mut app = PanelItem::new("7-Zip File Manager");
    app.result_category = Some("应用".into());
    let mut calc = PanelItem::new("= 表达式");
    calc.result_category = Some("命令".into());
    let items = vec![app, calc];

    // WithoutApps：空查询只见默认功能
    let mut s = PanelState::with_empty_view(items.clone(), EmptyQueryView::WithoutApps);
    assert_eq!(s.visible_count(), 1, "空查询应隐藏「应用」项");
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("= 表达式")
    );

    // 非空查询：应用照常参与模糊匹配
    s.set_query("7-zip");
    assert_eq!(s.visible_count(), 1);
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("7-Zip File Manager")
    );

    // All（旧行为）：空查询显示全部
    let s = PanelState::with_empty_view(items.clone(), EmptyQueryView::All);
    assert_eq!(s.visible_count(), 2);

    // 运行中切换视图：立即生效并夹紧选中
    let mut s = PanelState::with_empty_view(items, EmptyQueryView::All);
    assert_eq!(s.visible_count(), 2);
    s.set_empty_view(EmptyQueryView::WithoutApps);
    assert_eq!(s.visible_count(), 1, "切换后空查询立即重算");
}

/// 「搜索应用」开关（2026-09-12）：关闭后应用类项在空查询与关键词
/// 匹配下**均**排除；重新开启即恢复。
#[test]
fn apps_hidden_excludes_app_category_from_match() {
    let mut app = PanelItem::new("7-Zip File Manager");
    app.result_category = Some("应用".into());
    let calc = PanelItem::new("= 表达式");
    let items = vec![app, calc];

    let mut s = PanelState::new(items);
    s.set_apps_hidden(true);
    // 空查询：应用类项隐藏（即使 All 视图）
    assert_eq!(s.visible_count(), 1, "关「搜索应用」后空查询排除应用");
    // 关键词命中应用名：同样排除
    s.set_query("7-zip");
    assert_eq!(s.visible_count(), 0, "关「搜索应用」后应用不参与匹配");

    // 重新开启：恢复（空查询 + 查询两条分支都重算）
    s.set_apps_hidden(false);
    s.set_query("");
    assert_eq!(s.visible_count(), 2, "重新开启后空查询恢复全量");
    s.set_query("7-zip");
    assert_eq!(s.visible_count(), 1, "重新开启后应用恢复参与匹配");
}

#[test]
fn english_apps_follow_app_visibility_settings() {
    let mut app = PanelItem::new("7-Zip File Manager");
    app.ext_id = "com.ddrun.apps".into();
    app.result_category = Some("Apps".into());
    let mut calc = PanelItem::new("= Expression");
    calc.ext_id = "com.ddrun.calc".into();
    calc.result_category = Some("Command".into());
    let items = vec![app, calc];

    let mut s = PanelState::with_empty_view(items.clone(), EmptyQueryView::WithoutApps);
    assert_eq!(s.visible_count(), 1, "英文 Apps 应在空查询默认视图中隐藏");
    s.set_query("7-zip");
    assert_eq!(s.visible_count(), 1, "英文 Apps 应参与关键词查询");

    let mut s = PanelState::new(items);
    s.set_apps_hidden(true);
    assert_eq!(s.visible_count(), 1, "关闭搜索应用后空查询应排除英文 Apps");
    s.set_query("7-zip");
    assert_eq!(
        s.visible_count(),
        0,
        "关闭搜索应用后关键词查询应排除英文 Apps"
    );
    s.set_apps_hidden(false);
    s.set_query("7-zip");
    assert_eq!(s.visible_count(), 1, "重新开启搜索应用后英文 Apps 应恢复");
}

#[test]
fn steam_hidden_excludes_steam_tagged_items() {
    // 2026-10-07：默认隐藏（设置 `search_steam_games` 默认关）——带
    // `"steam"` 机器标签的项在空查询与关键词匹配两分支均排除；开关打开
    // 后恢复。与「搜索应用」正交叠加（AND）。
    let mut game = PanelItem::new("45号电车");
    game.result_category = Some("应用".into());
    game.tags.push("steam".into());
    let calc = PanelItem::new("= 表达式");
    let items = vec![game, calc];

    let mut s = PanelState::new(items);
    assert!(s.steam_hidden, "默认隐藏 Steam 游戏");
    // 空查询：Steam 游戏隐藏（即使 All 视图）
    assert_eq!(s.visible_count(), 1, "默认空查询排除 Steam 游戏");
    // 关键词命中游戏名：同样排除
    s.set_query("45");
    assert_eq!(s.visible_count(), 0, "默认 Steam 游戏不参与匹配");
    // 普通「应用」类项不受影响（无 steam 标签）
    s.set_query("");
    assert_eq!(s.visible_count(), 1, "非 Steam 项不被误伤");

    // 打开「搜索 Steam 游戏」：恢复（空查询 + 查询两条分支都重算）
    s.set_steam_hidden(false);
    s.set_query("");
    assert_eq!(s.visible_count(), 2, "开启后空查询恢复全量");
    s.set_query("45");
    assert_eq!(s.visible_count(), 1, "开启后 Steam 游戏恢复参与匹配");

    // 与「搜索应用」AND 叠加：应用类全隐时 Steam 游戏同样不在
    s.set_steam_hidden(true);
    s.set_apps_hidden(true);
    s.set_query("45");
    assert_eq!(s.visible_count(), 0, "双重过滤叠加");
}

#[test]
fn query_filters_case_insensitively() {
    let mut s = PanelState::new(sample_items());
    // P5 模糊语义："open" 对 "Copy Path" 的 subtitle「Copy current path」
    // 构成子序列（o…p…e…n）→ 3 项命中（旧 contains 为 2 项）。
    s.set_query("open");
    assert_eq!(s.visible_count(), 3);
    s.set_query("OPEN");
    assert_eq!(s.visible_count(), 3);
    s.set_query("copy");
    assert_eq!(s.visible_count(), 1);
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Copy Path")
    );
}

#[test]
fn query_matches_subtitle_and_tags_and_section() {
    let mut s = PanelState::new(sample_items());
    s.set_query("clipboard"); // tag
    assert_eq!(s.visible_count(), 1);
    s.set_query("browse"); // subtitle
    assert_eq!(s.visible_count(), 1);
    s.set_query("files"); // section（且大小写不敏感：Files → files）
    assert_eq!(s.visible_count(), 2);
}

/// M4 P5（切片 2）：按分数重排——弱匹配（中间命中）在前、强匹配（前缀
/// 命中）在后时，排序后强匹配应排到前面。
#[test]
fn query_orders_matches_by_score() {
    let items = vec![
        PanelItem::new("Reopen File"),   // 原序 0：中间命中（弱）
        PanelItem::new("Open Settings"), // 原序 1：前缀命中（强）
    ];
    let mut s = PanelState::new(items);
    s.set_query("open");
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Open Settings", "Reopen File"],
        "前缀命中应排在中间命中之前"
    );
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Open Settings"),
        "选中应跟随重排落在最强匹配上"
    );
}

/// M4 P5（切片 2）：同分保持原始顺序（稳定排序）。
#[test]
fn query_keeps_original_order_on_tie() {
    let items = vec![PanelItem::new("Open A"), PanelItem::new("Open B")];
    let mut s = PanelState::new(items);
    s.set_query("open"); // 两项同为前缀命中 → 同分
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert_eq!(titles, vec!["Open A", "Open B"], "同分应保持原始顺序");
}

// ── §5.1 frecency / 2026-12-26 排序方案 ────────────────────────────────

/// 快照基准时刻（测试夹具统一口径：`last_ts = 0` 均不在 7 天近因窗口内）。
const USAGE_NOW: u64 = 1_800_000_000;

fn usage_item(ext_id: &str, id: &str, title: &str, subtitle: &str) -> PanelItem {
    let mut it = PanelItem::new(title);
    it.ext_id = ext_id.into();
    it.id = id.into();
    it.subtitle = subtitle.into();
    it
}

fn usage_snapshot_generic(entries: &[(&str, &str, u32, u64)]) -> crate::usage::UsageScores {
    let map: std::collections::BTreeMap<String, crate::usage::UsageEntry> = entries
        .iter()
        .map(|&(ext, id, count, last_ts)| {
            (
                crate::usage::usage_key(ext, id),
                crate::usage::UsageEntry { count, last_ts },
            )
        })
        .collect();
    std::sync::Arc::new(crate::usage::UsageRanking::from_entries(&map, USAGE_NOW))
}

fn usage_snapshot_keys(entries: &[(&str, u32, u64)]) -> crate::usage::UsageScores {
    let map: std::collections::BTreeMap<String, crate::usage::UsageEntry> = entries
        .iter()
        .map(|&(key, count, last_ts)| {
            (key.to_string(), crate::usage::UsageEntry { count, last_ts })
        })
        .collect();
    std::sync::Arc::new(crate::usage::UsageRanking::from_entries(&map, USAGE_NOW))
}

/// 空查询：中段按 `(raw_boost desc, count desc)` **稳定**排序——常用项上浮首屏，
/// 未使用项（0）保持聚合原序。
#[test]
fn empty_query_orders_by_usage_count_desc() {
    let mut s = PanelState::new(sample_items());
    s.set_usage(Some(usage_snapshot_generic(&[
        ("ext.a", "copy", 5, 0),
        ("ext.a", "file", 2, 0),
    ])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["copy", "file", "settings"],
        "加成降序：copy(count5 raw14) > file(count2 raw9) > settings(0，未使用保持原序)"
    );
}

/// 有查询：模糊命中的同分候选以有界加成上浮（仍同分保原序）。
#[test]
fn equal_score_tiebreak_by_usage() {
    let mut items = sample_items();
    let mut twin = items[0].clone(); // 同标题 → 与 settings 同分
    twin.id = "settings2".into();
    items.push(twin);
    let mut s = PanelState::new(items);
    s.set_query("open");
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order.first(),
        Some(&"settings"),
        "无使用记录时同分保原序（settings 在前）"
    );
    s.set_usage(Some(usage_snapshot_generic(&[(
        "ext.a",
        "settings2",
        7,
        0,
    )])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order.first(),
        Some(&"settings2"),
        "同分加成：高使用项应上浮（count7 → boost 17）"
    );
}

/// `set_usage(None)` 回退：空查询快照撤除后排序回到聚合原序
///（重置使用数据 / 快照金图零影响的回归锚）。
#[test]
fn unsetting_usage_restores_pre_frecency_order() {
    let mut s = PanelState::new(sample_items());
    s.set_usage(Some(usage_snapshot_generic(&[("ext.a", "copy", 5, 0)])));
    s.set_usage(None);
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(order, vec!["settings", "file", "copy"], "应回到聚合原序");
}

/// 2026-12-10 真机反馈：唤起时高亮先跳「计算器」再跳回「打开终端」。
/// 根因之一是排序快照注入后按**行号**保留选中——重排后同一行号已换命令。
/// 选中必须钉在 `(ext_id, id)` 身份上。
#[test]
fn usage_resort_keeps_selected_identity() {
    let mut s = PanelState::new(sample_items());
    s.move_down(); // settings(0) → file(1)
    assert_eq!(s.selected_item().map(|it| it.id.as_str()), Some("file"));

    s.set_usage(Some(usage_snapshot_generic(&[("ext.a", "copy", 9, 0)])));

    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(order, vec!["copy", "settings", "file"], "copy 升到首行");
    assert_eq!(
        s.selected_item().map(|it| it.id.as_str()),
        Some("file"),
        "重排后高亮仍钉在 file（身份），而不是原行号上的 settings"
    );
    assert_eq!(s.selected_index(), Some(2), "file 的新位置是第 3 行");
}

/// 嵌套页 passthrough 不受 frecency 影响（扩展返回序即权威序，A11）。
#[test]
fn passthrough_ignores_usage() {
    let mut s = PanelState::new(sample_items());
    s.set_passthrough();
    s.set_usage(Some(usage_snapshot_generic(&[("ext.a", "copy", 5, 0)])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["settings", "file", "copy"],
        "直通模式保持扩展序"
    );
}

// ── 2026-12-26 排序方案 §5.2：精确标题锚定 / 有界加成 / 受保护区间 ────────

#[test]
fn title_exact_match_handles_case_whitespace_and_unicode() {
    assert!(super::title_exact_match("  Open  ", "open", "open"));
    assert!(super::title_exact_match("Notepad", "notepad", "notepad"));
    assert!(!super::title_exact_match("Notepad++", "notepad", "notepad"));
    assert!(super::title_exact_match("计算器", "计算器", "计算器"));
    assert!(super::title_exact_match("ÄÖ", "äö", "äö"));
    assert!(!super::title_exact_match("", "x", "x"));
}

/// 精确标题（level 2）恒先于高位使用加成的模糊命中（即便对手满加成 24）。
#[test]
fn exact_title_beats_heavily_used_fuzzy_hit() {
    let items = vec![
        usage_item("ext.a", "settings", "Open Settings", ""),
        usage_item("ext.a", "open", "Open", ""),
    ];
    let mut s = PanelState::new(items);
    // count=50 + 近因 → 搜索态满加成 24，仍不得越过精确标题。
    s.set_usage(Some(usage_snapshot_generic(&[(
        "ext.a", "settings", 50, USAGE_NOW,
    )])));
    s.set_query("open");
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order.first(),
        Some(&"open"),
        "精确标题（level 2）恒先于带使用加成的模糊命中：{order:?}"
    );
}

/// level 2 不依赖 usage：usage=None 时精确标题仍排在同层（甚至更高原始分）
/// 的模糊命中之前。
#[test]
fn exact_title_level_applies_without_usage() {
    let items = vec![
        usage_item("ext.a", "settings", "Open Settings", ""),
        usage_item("ext.a", "open", "Open", ""),
    ];
    // 前提锚定：两项同属标题层（tier 1），且模糊原始分不高于精确项时稳定排序
    // 本会把先出现的 settings 留在前面；level 2 才把它翻过来。
    let mut fm = crate::fuzzy::FuzzyMatcher::new("open");
    let competitor = fm.score(&items[0]).expect("Open Settings 应命中");
    let exact = fm.score(&items[1]).expect("Open 应命中");
    assert_eq!(competitor >> 32, 1);
    assert_eq!(exact >> 32, 1);
    assert!(
        competitor >= exact,
        "前提：若无 level 2，settings 原始分不低于 open 且先出现（{competitor:#x} vs {exact:#x}）"
    );
    let mut s = PanelState::new(items);
    s.set_query("open");
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order.first(),
        Some(&"open"),
        "usage=None 时精确标题仍恒先：{order:?}"
    );
}

/// 加成饱和加在低 32 位，不跨层级：标题层低分项仍先于满加成的副标题层命中。
#[test]
fn usage_boost_does_not_cross_title_over_subtitle_tier() {
    let items = vec![
        usage_item("ext.a", "sub", "Other", "abc abc abc"),
        usage_item("ext.a", "title", "abc helper", ""),
    ];
    let mut s = PanelState::new(items);
    s.set_usage(Some(usage_snapshot_generic(&[(
        "ext.a", "sub", 50, USAGE_NOW,
    )])));
    s.set_query("abc");
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(order, vec!["title", "sub"], "标题层恒先于副标题层");
}

/// 搜索态加成封顶 24、空查询 raw 不封顶：同分双胞胎 A/B——
/// A=count50+近因（raw 36 / boost 24），B=count100 无近因（raw 37 / boost 24）。
/// 搜索查询下二者 boost 同为 24 → 同分稳定排序保 A 在前；空查询按 raw 37>36 → B 在前。
#[test]
fn usage_cap_applies_only_to_search_query() {
    let items = vec![
        usage_item("ext.a", "a", "Alpha", ""),
        usage_item("ext.a", "b", "Alpha", ""),
    ];
    let mut s = PanelState::new(items);
    s.set_query("alp");
    s.set_usage(Some(usage_snapshot_generic(&[
        ("ext.a", "a", 50, USAGE_NOW),
        ("ext.a", "b", 100, 0),
    ])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["a", "b"],
        "搜索态双 cap=24 同分，稳定排序保原序（未封顶则 B(37) 会越过 A(36)）"
    );
    s.set_query("");
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(order, vec!["b", "a"], "空查询 raw 不封顶：B(37) > A(36)");
}

/// 内联地板行（模糊未命中 → 0 分）不叠加使用加成：满加成的第二条文件行
/// 不会越过同分的第一条文件行；模糊命中的命令行仍恒在其前。
#[test]
fn floor_inline_rows_get_no_boost() {
    let mut s = PanelState::new(vec![usage_item("ext.a", "settings", "Open Settings", "")]);
    let file_a = usage_item(
        "com.ddrun.filesearch",
        "files.open.1",
        "alpha.txt",
        "C:\\alpha.txt",
    );
    let file_b = usage_item(
        "com.ddrun.filesearch",
        "files.open.2",
        "beta.txt",
        "C:\\beta.txt",
    );
    s.set_usage(Some(usage_snapshot_keys(&[(
        "file:C:\\beta.txt",
        50,
        USAGE_NOW,
    )])));
    // 查询变化会清空旧内联结果（set_query 内 truncate_inline_items）——按真实
    // 流程先键入查询、再收文件行。
    s.set_query("settings");
    s.set_inline_items(vec![file_a, file_b]);
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["settings", "files.open.1", "files.open.2"],
        "地板行不加成：beta 满加成也保持扩展原序在 alpha 之后"
    );
}

/// 模糊命中的内联文件行正常叠加使用加成（可越过同层命令行）。
#[test]
fn matched_inline_row_gets_boost() {
    let mut s = PanelState::new(vec![usage_item("ext.a", "cmd", "alpha helper", "")]);
    let file = usage_item(
        "com.ddrun.filesearch",
        "files.open.1",
        "alpha.txt",
        "C:\\alpha.txt",
    );
    s.set_usage(Some(usage_snapshot_keys(&[(
        "file:C:\\alpha.txt",
        50,
        USAGE_NOW,
    )])));
    // 先键入查询、再收内联文件行（set_query 会清空旧内联结果）。
    s.set_query("alpha");
    s.set_inline_items(vec![file]);
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order.first(),
        Some(&"files.open.1"),
        "命中文件行叠加满加成 24 后上浮：{order:?}"
    );
}

/// 空查询受保护区间：置顶组（头）/ 最近文件组（尾）不参与 usage 排序；
/// 仅中段按 (raw_boost desc, count desc) 稳定重排；投屏层过滤照常生效。
#[test]
fn pinned_and_recent_groups_are_protected_from_usage_sort() {
    let items = vec![
        usage_item("ext.a", "pin1", "Pin One", ""),
        usage_item("ext.a", "pin2", "Pin Two", ""),
        usage_item("ext.a", "m1", "Middle One", ""),
        usage_item("ext.a", "m2", "Middle Two", ""),
        usage_item("ext.a", "m3", "Middle Three", ""),
        usage_item(
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "recent:C:\\r1.lnk",
            "Recent One",
            "2026-12-26",
        ),
        usage_item(
            crate::aggregator::HOST_CUSTOM_EXT_ID,
            "recent:C:\\r2.lnk",
            "Recent Two",
            "2026-12-25",
        ),
    ];
    let mut s = PanelState::new(items);
    s.set_root_spans(2, 2); // 头 2 = 置顶组；尾 2 = 最近文件组
    s.select_by_identity("ext.a", "m1");
    s.set_usage(Some(usage_snapshot_generic(&[
        ("ext.a", "pin2", 50, USAGE_NOW),
        ("ext.a", "m2", 5, 0),
        ("ext.a", "m3", 3, 0),
        ("com.ddrun.host", "recent:C:\\r2.lnk", 100, USAGE_NOW),
    ])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec![
            "pin1",
            "pin2",
            "m2",
            "m3",
            "m1",
            "recent:C:\\r1.lnk",
            "recent:C:\\r2.lnk",
        ],
        "置顶保持添加序、最近保持 mtime 序，仅中段按加成排序（m2 raw14 > m3 raw11 > m1 0）"
    );
    assert_eq!(
        s.selected_item().map(|it| it.id.as_str()),
        Some("m1"),
        "中段重排后选中仍钉在身份 m1 上"
    );
}

/// 空查询置顶/最近保护与既有过滤（apps_hidden / steam_hidden / empty_view）兼容。
#[test]
fn protected_groups_still_respect_empty_query_filters() {
    let mut pin_app = usage_item("com.ddrun.apps", "app-1", "Notepad", "");
    pin_app.result_category = Some("apps".into());
    let mut middle = usage_item("ext.a", "steam-game", "Game", "");
    middle.tags = vec!["steam".into()];
    let recent = usage_item(
        crate::aggregator::HOST_CUSTOM_EXT_ID,
        "recent:C:\\r1.lnk",
        "Recent One",
        "2026-12-26",
    );
    let items = vec![
        pin_app,
        usage_item("ext.a", "plain", "Plain", ""),
        middle,
        recent,
    ];
    let mut s = PanelState::new(items);
    s.set_root_spans(1, 1);
    s.set_usage(Some(usage_snapshot_generic(&[("ext.a", "plain", 5, 0)])));
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["app-1", "plain", "recent:C:\\r1.lnk"],
        "默认 steam_hidden 过滤掉中段 Steam 项，置顶与最近照常保留"
    );
    s.set_apps_hidden(true);
    let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
    assert_eq!(
        order,
        vec!["plain", "recent:C:\\r1.lnk"],
        "apps_hidden 时置顶应用项被过滤，其余不变"
    );
}

/// 2026-09-19（真机反馈「搜 `steam` 时 Steam 不在第一个」）：标题命中恒优先于
/// 副标题命中——即便原序把副标题命中项排在前面。Steam 游戏的副标题是
/// `steam://rungameid/<appid>`，与标题命中在 nucleo 下**同为 140 分**，
/// 分层前会被稳定排序回落到字母序、把 `Steam` 挤到第 5。
#[test]
fn query_ranks_title_hit_above_subtitle_hit() {
    let mut game = PanelItem::new("Dead Cells"); // 原序 0（字母序也在前）
    game.subtitle = "steam://rungameid/588650".into();
    let steam = PanelItem::new("Steam"); // 原序 1
    let mut s = PanelState::new(vec![game, steam]);
    s.set_query("steam");
    let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Steam", "Dead Cells"],
        "标题命中应排在副标题命中之前"
    );
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Steam"),
        "选中应落在标题命中项上"
    );
}

/// M4 P5（切片 2）：重排后 ↑↓ 导航仍按**可见列表位置**工作（环绕/confirm）。
#[test]
fn navigation_follows_score_order() {
    let items = vec![
        PanelItem::new("Reopen File"),   // 排序后可见位置 1
        PanelItem::new("Open Settings"), // 排序后可见位置 0
    ];
    let mut s = PanelState::new(items);
    s.set_query("open");
    assert_eq!(s.selected_index(), Some(0), "重排后选中第 0 项 = 最强匹配");
    s.move_down();
    assert_eq!(
        s.confirm().map(|i| i.title.as_str()),
        Some("Reopen File"),
        "可见位置 1 = Reopen File"
    );
}

/// M4 P5（A3 实测，**不调目标**）：大列表一次重算（打分+排序）的耗时记录。
/// 规模取真实上限的裕量（MAX_APPS=400 → 2000 项）；断言为宽松病态上限
/// （debug 构建），实测值打印供 m4-record.md 记录；未达标则记录实测与瓶颈。
#[test]
fn filter_latency_on_large_list_is_recorded() {
    let items: Vec<PanelItem> = (0..2_000)
        .map(|i| PanelItem::new(format!("Command {i:04} settings page browse")))
        .collect();
    let mut s = PanelState::new(items);
    let start = std::time::Instant::now();
    s.set_query("sett");
    let elapsed = start.elapsed();
    println!(
        "[A3] 2000 项模糊过滤一次重算实测：{} µs（{} ms）",
        elapsed.as_micros(),
        elapsed.as_millis()
    );
    assert!(
        elapsed.as_millis() < 100,
        "病态回归：一次重算 {} ms（应远低于 16ms/帧 目标量级）",
        elapsed.as_millis()
    );
    assert_eq!(
        s.visible_count(),
        2_000,
        "构造的项全部应命中（含 sett 子序列）"
    );
}

/// M4 P5（A3/D3-A）：模糊子序列匹配——query 字符按顺序命中即可，
/// 无需连续子串（`"opst"` ⊂ "Open **S**ettings" 的 o…p…s…t）。
/// 两个用例都刻意选「子序列但**非**子串」，旧 contains 实现下必然失败。
#[test]
fn query_matches_fuzzy_subsequence() {
    let mut s = PanelState::new(sample_items());
    s.set_query("opst"); // o-p-s…t ∈ "Open Settings"
    assert_eq!(s.visible_count(), 1, "仅 Open Settings 子序列命中");
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Open Settings")
    );
    s.set_query("cpy"); // c-p-y ∈ "Copy Path"（非子串）
    assert_eq!(s.visible_count(), 1);
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("Copy Path")
    );
}

#[test]
fn no_match_yields_none_selection() {
    let mut s = PanelState::new(sample_items());
    s.set_query("zzz-no-such-query");
    assert_eq!(s.visible_count(), 0);
    assert_eq!(s.selected(), Selected::None);
    assert_eq!(s.confirm(), None);
    // 空列表上移动键无操作
    s.move_down();
    s.move_up();
    assert_eq!(s.selected(), Selected::None);
}

#[test]
fn move_down_wraps_around() {
    let mut s = PanelState::new(sample_items());
    s.move_down();
    assert_eq!(s.selected_index(), Some(1));
    s.move_down();
    assert_eq!(s.selected_index(), Some(2));
    s.move_down(); // 环绕回开头
    assert_eq!(s.selected_index(), Some(0));
}

#[test]
fn move_up_wraps_around() {
    let mut s = PanelState::new(sample_items());
    s.move_up(); // 在开头向上 → 环绕到末尾
    assert_eq!(s.selected_index(), Some(2));
    s.move_up();
    assert_eq!(s.selected_index(), Some(1));
}

/// F7：Home 跳首项；空列表无操作。
#[test]
fn move_home_selects_first() {
    let mut s = PanelState::new(sample_items());
    s.move_end();
    s.move_home();
    assert_eq!(s.selected_index(), Some(0));
    let mut empty = PanelState::new(vec![]);
    empty.move_home();
    assert_eq!(empty.selected_index(), None);
}

/// F7：End 跳末项；空列表无操作。
#[test]
fn move_end_on_empty_list_is_noop() {
    let mut empty = PanelState::new(vec![]);
    empty.move_end();
    assert_eq!(empty.selected_index(), None);
    let mut s = PanelState::new(sample_items());
    s.move_end();
    assert_eq!(s.selected_index(), Some(2));
}

/// F7：PgUp/PgDn 按页步长跳转、**不回绕**（与 ↑↓ 环绕刻意不同）；
/// 默认步长 10 与自定义 3 两档；越界钳制到边界。
#[test]
fn move_page_clamps_without_wrap() {
    let base = sample_items();
    let items: Vec<PanelItem> = (0..25)
        .map(|i| {
            let mut it = base[i % base.len()].clone();
            it.title = format!("Item {i}");
            it
        })
        .collect();
    // 默认步长 10
    let mut s = PanelState::new(items.clone());
    s.move_page_down();
    assert_eq!(s.selected_index(), Some(10));
    s.move_page_down();
    assert_eq!(s.selected_index(), Some(20));
    s.move_page_down(); // 20 + 10 = 30 → 钳到 24，不回绕
    assert_eq!(s.selected_index(), Some(24));
    s.move_page_up();
    assert_eq!(s.selected_index(), Some(14));
    // 自定义步长 3
    let mut s3 = PanelState::new(items);
    s3.set_page_step(3);
    s3.move_page_down();
    assert_eq!(s3.selected_index(), Some(3));
    s3.move_page_up();
    assert_eq!(s3.selected_index(), Some(0));
    s3.move_page_up(); // 0 − 3 saturating → 停在首项，不回绕到末尾
    assert_eq!(s3.selected_index(), Some(0));
    // 步长下限防御：0 会被钳到 1
    s3.set_page_step(0);
    s3.move_page_down();
    assert_eq!(s3.selected_index(), Some(1));
}

#[test]
fn query_change_returns_selection_to_first_match() {
    let mut s = PanelState::new(sample_items());
    s.set_query("open");
    s.move_down(); // 选中第 2 个（Open File）
    assert_eq!(s.selected_index(), Some(1));
    s.set_query("copy"); // 过滤后只剩 1 项 → 回到首条
    assert_eq!(s.selected_index(), Some(0));
    assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Copy Path"));
    s.set_query(""); // 清空查询 → 重新选中第一项
    assert_eq!(s.selected_index(), Some(0));
}

/// 2026-12-06 走查发现⑧：查询变化后旧下标仍落在新列表范围内（列表按
/// 得分重排，下标指向的已是另一项），旧实现只在越界时夹紧 → 高亮停在
/// 非首条、`Enter` 执行非最优匹配。查询一变即回首条。
#[test]
fn query_change_resets_selection_even_when_index_still_in_range() {
    let titles = [
        "VLC media player",
        "VLC media player - reset preferences and cache files",
        "VLC media player skinned",
        "Visual Studio Code",
    ];
    let items: Vec<PanelItem> = titles.iter().map(|t| PanelItem::new(*t)).collect();
    let mut s = PanelState::new(items);

    s.set_query("vlc");
    assert_eq!(s.selected_index(), Some(0), "键入后落在首条");
    s.move_down();
    s.move_down();
    assert_eq!(s.selected_index(), Some(2));

    // 再键入一个字符：列表仍够长，旧下标 2 依然合法 → 旧实现会保留第 3 行
    s.set_query("vlc m");
    assert!(s.visible_count() > 1, "前置：过滤后仍有多个候选");
    assert_eq!(s.selected_index(), Some(0), "查询变化一律回到首条");
    assert_eq!(
        s.confirm().map(|i| i.title.as_str()),
        Some("VLC media player"),
        "`Enter` 执行的是最优匹配"
    );
}

#[test]
fn confirm_returns_selected() {
    let mut s = PanelState::new(sample_items());
    assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Open Settings"));
    s.move_down();
    s.move_down();
    assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Copy Path"));
}

#[test]
fn reset_clears_query_and_selection() {
    let mut s = PanelState::new(sample_items());
    s.set_query("copy");
    s.reset();
    assert_eq!(s.query(), "");
    assert_eq!(s.visible_count(), 3);
    assert_eq!(s.selected_index(), Some(0));
}

#[test]
fn set_selected_positions_and_ignores_out_of_bounds() {
    let mut s = PanelState::new(sample_items()); // 3 项
    assert!(s.set_selected(2)); // 变化 → true
    assert_eq!(s.selected_index(), Some(2));
    assert!(!s.set_selected(99)); // 越界：忽略 → false
    assert_eq!(s.selected_index(), Some(2));
    assert!(s.set_selected(0));
    assert_eq!(s.selected_index(), Some(0));
    assert!(!s.set_selected(0)); // 同项重复设置：无变化 → false
    assert_eq!(s.selected_index(), Some(0));
}

fn fallback_item(id: &str, title: &str) -> PanelItem {
    PanelItem {
        id: id.to_string(),
        ext_id: "com.ddrun.calc".to_string(),
        title: title.to_string(),
        subtitle: String::new(),
        section: "计算".to_string(),
        icon: None,
        tags: Vec::new(),
        result_category: Some("命令".to_string()),
        pinyin: String::new(),
        command: CommandRef::Invoke,
        more_commands: Vec::new(),
    }
}

#[test]
fn fallback_shows_only_when_query_nonempty_and_no_regular_match() {
    let mut s = PanelState::new(sample_items());

    // 空查询：fallback 不参与，全部常规项可见（此时 set_fallback 被忽略）
    s.set_fallback(vec![fallback_item("calc.eval.query", "= {query}")]);
    assert_eq!(s.query(), "");
    assert!(!s.is_fallback_mode());
    assert_eq!(s.visible_count(), 3);

    // 查询命中常规项：fallback 不参与（即使注入了 fallback 集）
    // P5 模糊语义："open" 命中 3 项（含 Copy Path 的 subtitle 子序列）
    s.set_query("open");
    s.set_fallback(vec![fallback_item("calc.eval.query", "= open")]);
    assert!(!s.is_fallback_mode(), "常规有匹配时不进入 fallback");
    assert_eq!(s.visible_count(), 3);

    // 查询无匹配：注入渲染好的兜底项 → 进入 fallback 模式
    s.set_query("zzz-no-match");
    s.set_fallback(vec![fallback_item("calc.eval.query", "= zzz-no-match")]);
    assert!(s.is_fallback_mode());
    assert_eq!(s.visible_count(), 1);
    assert_eq!(
        s.selected_item().map(|i| i.id.as_str()),
        Some("calc.eval.query")
    );
    assert_eq!(s.selected_index(), Some(0));
    // 兜底项在 fallback 模式下可见 title 为渲染后文本
    assert_eq!(
        s.selected_item().map(|i| i.title.as_str()),
        Some("= zzz-no-match")
    );
}

#[test]
fn set_fallback_updates_items_and_selection_clamps() {
    let mut s = PanelState::new(sample_items());
    s.set_query("zzz");
    // 先给 2 个兜底项，选中第二个
    s.set_fallback(vec![fallback_item("a", "A"), fallback_item("b", "B")]);
    s.move_down();
    assert_eq!(s.selected_index(), Some(1));
    // fallback 集缩小到 1 → 选中夹紧回 0
    s.set_fallback(vec![fallback_item("c", "C")]);
    assert_eq!(s.selected_index(), Some(0));
    assert_eq!(s.confirm().map(|i| i.id.as_str()), Some("c"));
}

#[test]
fn set_fallback_ignored_when_query_empty() {
    let mut s = PanelState::new(sample_items());
    // 空查询时 set_fallback 不生效（fallback 仅在查询非空参与）
    s.set_fallback(vec![fallback_item("x", "X")]);
    assert!(!s.is_fallback_mode());
    assert_eq!(s.visible_count(), 3);
}

#[test]
fn has_regular_match_distinguishes() {
    let mut s = PanelState::new(sample_items());
    s.set_fallback(vec![fallback_item("x", "X")]);
    assert!(s.has_regular_match(), "空查询视为有匹配（显示全部）");
    s.set_query("open");
    assert!(s.has_regular_match());
    s.set_query("zzz-no-match");
    assert!(!s.has_regular_match(), "常规项全不匹配 → 触发兜底拉取");
}

#[test]
fn reset_clears_fallback() {
    let mut s = PanelState::new(sample_items());
    s.set_query("zzz");
    s.set_fallback(vec![fallback_item("x", "X")]);
    assert!(s.is_fallback_mode());
    s.reset();
    assert_eq!(s.query(), "");
    assert!(!s.is_fallback_mode());
    assert_eq!(s.visible_count(), 3);
}

#[test]
fn clear_fallback_restores_regular_empty_state() {
    let mut s = PanelState::new(sample_items());
    s.set_query("zzz");
    s.set_fallback(vec![fallback_item("x", "X")]);
    assert_eq!(s.visible_count(), 1);
    s.clear_fallback();
    assert_eq!(s.visible_count(), 0, "清空兜底后回到常规空态");
    assert_eq!(s.selected(), Selected::None);
}

/// 2026-12-24 真机反馈（搜索文件时回车应该是打开选中的文件）：兜底模式下
/// 内联文件行排在兜底入口之前；文件结果到达后默认选中落在首行文件，Enter
/// 直接打开选中的文件。兜底入口仍留在列（不会被文件结果顶掉）；用户挪到兜底
/// 行后同查询再刷新文件结果，选中按身份留在原行。
#[test]
fn inline_files_with_fallback_rows_lead_and_enter_opens_file() {
    let mut s = PanelState::new(sample_items());
    s.set_query("测试");
    s.set_fallback(vec![
        fallback_item("websearch.google.query", "在 Google 搜索 测试"),
        fallback_item("shell.run.query", "运行 测试"),
    ]);
    assert!(s.is_fallback_mode(), "前置：无常规命中 → 兜底模式");
    assert!(!s.has_regular_match(), "只有兜底项时不算常规命中");
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("websearch.google.query"),
        "前置：没有文件行时默认首行是兜底项"
    );

    // 文件结果到达：文件行到列首并接住默认选中（首次到达、用户没挪过）
    s.set_inline_items(vec![
        inline_file_item("files.open.1", "测试.docx", r"E:\Work\测试.docx"),
        inline_file_item("files.open.2", "测试.txt", r"E:\Work\测试.txt"),
    ]);
    let after: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert_eq!(
        after,
        ["测试.docx", "测试.txt", "在 Google 搜索 测试", "运行 测试"],
        "文件行在列首、兜底项接在其后：{after:?}"
    );
    assert!(s.is_fallback_mode(), "文件行到达不夺走兜底模式");
    assert_eq!(s.visible_count(), 4);
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("files.open.1"),
        "Enter 应打开选中的文件（默认首行 = 首条文件）"
    );

    // 用户挪到兜底行后同查询再刷新文件结果：选中按身份留在原行
    s.move_end();
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("shell.run.query")
    );
    s.set_inline_items(vec![
        inline_file_item("files.open.3", "测试.docx", r"E:\Work\测试.docx"),
        inline_file_item("files.open.4", "测试.txt", r"E:\Work\测试.txt"),
    ]);
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("shell.run.query"),
        "用户挪过的兜底行按身份保持选中"
    );

    // 常规命中仍在时，fallback 不参与（混排口径不变）
    s.set_query("open");
    assert!(!s.is_fallback_mode(), "常规有匹配 → 不进入兜底");
    assert!(s.has_regular_match());
}

/// 反向到达序（内联文件先落地、兜底模板后到）：兜底项只能接在文件行之后，
/// 不得把默认选中从首行文件抢回「在文件中搜索 …」（真机回车进文件页的成因）。
#[test]
fn late_fallback_templates_keep_selection_on_first_inline_file() {
    let mut s = PanelState::new(sample_items());
    s.set_query("补丁");
    s.set_inline_items(vec![
        inline_file_item("files.open.1", "汉化补丁.zip", r"G:\补丁\汉化补丁.zip"),
        inline_file_item("inlinefiles:more", "查看更多文件结果", ""),
    ]);
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("files.open.1"),
        "文件先到时首行文件默认选中"
    );

    s.set_fallback(vec![
        fallback_item("files.search.query", "在文件中搜索「补丁」"),
        fallback_item("websearch.google.query", "在 Google 搜索 补丁"),
    ]);
    let after: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
    assert_eq!(
        after,
        [
            "汉化补丁.zip",
            "查看更多文件结果",
            "在文件中搜索「补丁」",
            "在 Google 搜索 补丁"
        ],
        "文件行在前、兜底项接在其后：{after:?}"
    );
    assert_eq!(
        s.confirm().map(|it| it.id.as_str()),
        Some("files.open.1"),
        "兜底模板后到不得把选中从文件抢回兜底项"
    );
}

/// R-23：查询 clamp 边界——300 字符截为前 256（返回 true = 发生截断）；
/// 恰 256 不截断；257 截断且保留前 256；再喂同值不重复触发（早退语义不变）。
/// 多字节字符按**字符数**截（CJK 半截字符不可能出现）。
#[test]
fn r23_query_clamp_boundary() {
    let mut s = PanelState::new(sample_items());
    // 恰 256：不截断（返回 false）。
    assert!(!s.set_query("a".repeat(256)));
    assert_eq!(s.query().chars().count(), 256);
    // 257：截断（返回 true），保留前 256。
    assert!(s.set_query("b".repeat(257)));
    assert_eq!(s.query().chars().count(), 256, "超限应截为前 256 字符");
    assert_eq!(s.query(), "b".repeat(256), "保留的应是前 256 个字符");
    // 300：同口径。
    assert!(s.set_query("c".repeat(300)));
    assert_eq!(s.query().chars().count(), 256);
    // 多字节：300 个汉字按字符数截（字节 900 → 256 字符 768 字节，无半字符）。
    assert!(s.set_query("账".repeat(300)));
    assert_eq!(s.query().chars().count(), 256);
    assert_eq!(s.query().len(), 768, "CJK 按 UTF-8 3 字节/字符计");
    // 同值重喂：早退路径返回 false（不视为截断）。
    assert!(!s.set_query("账".repeat(256)));
    // 空串恢复。
    assert!(!s.set_query(""));
    assert_eq!(s.query(), "");
}

/// A2 去重（2026-12-24）：兜底集删行（根页有内联文件行时剔除「在文件中搜索 …」）
/// 后选中按身份留在原兜底项，不因下标越界跳回首行。
#[test]
fn set_fallback_keeps_selected_identity_when_rows_removed() {
    let mut s = PanelState::new(sample_items());
    s.set_query("补丁");
    s.set_fallback(vec![
        fallback_item("files.search.query", "在文件中搜索「补丁」"),
        fallback_item("websearch.google.query", "在 Google 搜索 补丁"),
        fallback_item("calc.eval.query", "= 补丁"),
    ]);
    s.move_end();
    assert_eq!(s.selected_index(), Some(2));
    assert_eq!(
        s.confirm().map(|i| i.id.as_str()),
        Some("calc.eval.query"),
        "前置：选中最后一条兜底项"
    );
    // 内联文件行到达 → 剔除 files.search.query（其它兜底项保留）
    s.set_fallback(vec![
        fallback_item("websearch.google.query", "在 Google 搜索 补丁"),
        fallback_item("calc.eval.query", "= 补丁"),
    ]);
    assert_eq!(
        s.selected_index(),
        Some(1),
        "选中跟着原兜底项挪到新下标（旧 clamp 会把越界的 2 夹回 0）"
    );
    assert_eq!(s.confirm().map(|i| i.id.as_str()), Some("calc.eval.query"));
}
