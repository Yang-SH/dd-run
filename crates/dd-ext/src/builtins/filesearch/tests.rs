use super::*;
use dd_protocol::model::Sender;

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

fn scored_entry(name: &str, dir: &str, is_dir: bool, modified: i64) -> FileEntry {
    FileEntry {
        name: name.into(),
        dir: dir.into(),
        size: 0,
        modified,
        modified_raw: String::new(),
        is_dir,
    }
}

#[test]
fn score_normalizes_and_ranks_name_over_path() {
    let q = "dd";
    let name_hit = scored_entry("dd-run", "C:\\x", false, 0);
    let path_only = scored_entry("readme", "C:\\dd-run", false, 0);
    let matcher = SkimMatcherV2::default();
    let floor = now_7days_unix();
    let s_name = score(&name_hit, q, &matcher, floor);
    let s_path = score(&path_only, q, &matcher, floor);
    // 2026-12-26 方案 §5.4：去掉 0~1 截断后值域不再有上界；非负且文件名命中更高。
    assert!(s_name > 0.0);
    assert!(s_path > 0.0);
    assert!(s_name > s_path, "文件名命中应高于仅路径命中");
}

#[test]
fn score_recency_bonus_for_recent() {
    let floor = now_7days_unix();
    let recent = scored_entry("x", "", false, floor + 3600);
    let old = scored_entry("x", "", false, floor - 3600);
    let matcher = SkimMatcherV2::default();
    assert!(score(&recent, "x", &matcher, floor) > score(&old, "x", &matcher, floor));
}

/// 2026-12-26 方案 §5.4：剥离 Everything 语法 token；盘符路径 / URL 豁免；
/// 纯语法剥离为空。
#[test]
fn score_needle_strips_everything_syntax_and_keeps_paths_and_urls() {
    assert_eq!(score_needle("ext:pdf report"), "report");
    assert_eq!(score_needle("ext:pdf report dm:today path:docs"), "report");
    assert_eq!(score_needle("EXT:pdf report"), "report", "语法大小写不敏感");
    assert_eq!(score_needle("ext:pdf"), "", "纯语法剥离为空");
    assert_eq!(
        score_needle("C:\\Users\\me\\report*.txt"),
        "C:\\Users\\me\\report*.txt",
        "盘符路径（单字母 + 反斜杠）豁免"
    );
    assert_eq!(
        score_needle("D:/docs/report.txt"),
        "D:/docs/report.txt",
        "盘符路径（单字母 + 斜杠）豁免"
    );
    assert_eq!(
        score_needle("https://example.com/a report"),
        "https://example.com/a report",
        "URL（冒号后 //）豁免"
    );
    assert_eq!(
        score_needle("  ext:pdf   report  "),
        "report",
        "token 以单空格连接"
    );
}

/// `ext:pdf report` 与裸 `report` 评分一致；纯语法查询全员 0 分并保持输入序。
#[test]
fn score_uses_stripped_needle_and_keeps_everything_order_for_syntax_only() {
    let entry = scored_entry("report.pdf", "C:\\docs", false, 0);
    let matcher = SkimMatcherV2::default();
    let floor = now_7days_unix();
    let stripped = score_needle("ext:pdf report");
    assert_eq!(stripped, "report");
    assert_eq!(
        score(&entry, &stripped, &matcher, floor),
        score(&entry, "report", &matcher, floor),
        "语法 token 不参与评分"
    );
    let syntax_only = score_needle("ext:pdf");
    let mut scored = vec![
        (
            score(&entry, &syntax_only, &matcher, floor),
            scored_entry("report.pdf", "C:\\docs", false, 0),
        ),
        (
            score(
                &scored_entry("other_dir", "C:\\docs", true, 0),
                &syntax_only,
                &matcher,
                floor,
            ),
            scored_entry("other_dir", "C:\\docs", true, 0),
        ),
    ];
    assert!(scored.iter().all(|(s, _)| *s == 0.0), "纯语法查询全员 0 分");
    // 全员 0 分不套用同分目录优先：文件在前、目录在后也必须保持原输入序。
    sort_scored(&mut scored);
    let order: Vec<&str> = scored.iter().map(|(_, e)| e.name.as_str()).collect();
    assert_eq!(
        order,
        vec!["report.pdf", "other_dir"],
        "全员同分保 Everything 原始序（目录/文件混合也不重排）"
    );
}

/// 排序比较器：score 降序 → is_dir 优先（仅同分）→ 输入序（稳定）。
#[test]
fn sort_scored_orders_by_score_then_dir_then_input() {
    let mut scored = vec![
        (1.0, scored_entry("a_file.txt", "C:\\", false, 0)),
        (2.0, scored_entry("b_dir", "C:\\", true, 0)),
        (1.0, scored_entry("a_dir", "C:\\", true, 0)),
        (1.0, scored_entry("b_file.txt", "C:\\", false, 0)),
        (1.5, scored_entry("c_file.txt", "C:\\", false, 0)),
    ];
    sort_scored(&mut scored);
    let order: Vec<&str> = scored.iter().map(|(_, e)| e.name.as_str()).collect();
    assert_eq!(
        order,
        vec!["b_dir", "c_file.txt", "a_dir", "a_file.txt", "b_file.txt"],
        "高分优先；同分目录在前；同分同类型保输入序；is_dir 不跨分"
    );
}

/// 不截顶：强命中（长查询连续匹配）原始分可 > 1.0，近因 +0.1 不被截断吞掉。
#[test]
fn score_is_not_clamped_and_recency_survives_strong_match() {
    let q = "a".repeat(60);
    let floor = now_7days_unix();
    let recent = scored_entry(&q, "", false, floor + 3600);
    let old = scored_entry(&q, "", false, floor - 3600);
    let matcher = SkimMatcherV2::default();
    let s_recent = score(&recent, &q, &matcher, floor);
    let s_old = score(&old, &q, &matcher, floor);
    assert!(
        s_old > 1.0,
        "强命中不截顶（旧实现 .min(1.0) 会压到 1.0）：{s_old}"
    );
    assert!(
        (s_recent - s_old - 0.1).abs() < 1e-9,
        "近因 +0.1 在强命中时不因截顶被吞：{s_recent} vs {s_old}"
    );
}

/// 文件名优先口径锚定（去掉截顶后仍是文件名主序）：
/// 强文件名命中 > 弱文件名 + 强路径命中（路径权重 0.3 不越主序）。
#[test]
fn score_filename_priority_anchor_over_strong_path() {
    let q = "report";
    let matcher = SkimMatcherV2::default();
    let floor = now_7days_unix();
    let strong_name = scored_entry("report.txt", "C:\\x", false, 0);
    let weak_name_strong_path = scored_entry("r_e_p_o_r_t.txt", "C:\\report\\report", false, 0);
    let path_only = scored_entry("zzz.txt", "C:\\report\\report", false, 0);
    let s_strong = score(&strong_name, q, &matcher, floor);
    let s_weak = score(&weak_name_strong_path, q, &matcher, floor);
    let s_path = score(&path_only, q, &matcher, floor);
    assert!(
        s_strong > s_weak,
        "强文件名应高于弱文件名+强路径：{s_strong} vs {s_weak}"
    );
    assert!(
        s_weak > s_path,
        "弱文件名命中仍加在路径之上：{s_weak} vs {s_path}"
    );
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
fn spec_capabilities_match_expected_host_methods() {
    // 能力前置游标 §7.4：复制路径 / 显示目录 / 打开依赖的三项 host/* 能力必须声明
    //（宿主 `BUILTINS` 注册表与本 spec 的跨 crate 对齐由 `dd-gui` 单测锚定）。
    let mut spec_caps: Vec<String> = spec().capabilities.iter().map(|s| s.to_string()).collect();
    spec_caps.sort();
    assert_eq!(
        spec_caps,
        vec![
            "host/open_url".to_string(),
            "host/set_clipboard".to_string(),
            "host/show_status".to_string(),
        ]
    );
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

// ─── 文件搜索后端开关（2026-12-07：DDRUN_DISABLE_EVERYTHING）─────
#[test]
fn disable_everything_env_flag_parsing() {
    for raw in [Some("1"), Some("true"), Some("YES"), Some(" on ")] {
        assert!(parse_disable_everything(raw), "{raw:?} 应判为关闭");
    }
    for raw in [None, Some("0"), Some("false"), Some("off"), Some("")] {
        assert!(!parse_disable_everything(raw), "{raw:?} 不应判为关闭");
    }
}

#[test]
fn everything_off_copy_does_not_ask_to_install_everything() {
    let off = guide_item_with(true);
    let on = guide_item_with(false);
    assert_eq!(off.id, "files.guide");
    assert_ne!(off.title, on.title, "关闭态的引导标题必须区分");
    assert!(
        off.title.contains("内置") || off.title.contains("Built-in"),
        "关闭态应指向内置索引：{}",
        off.title
    );
    assert_ne!(
        guide_toast(true),
        guide_toast(false),
        "条目与 Toast 必须同口径"
    );
}

#[test]
fn fallback_subtitle_reflects_backend_switch() {
    assert!(fallback_subtitle(false).contains("Everything"));
    assert!(
        !fallback_subtitle(true).contains("Everything"),
        "关闭态不得再宣称用 Everything 搜索"
    );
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
    let png = PathBuf::from(r"C:\Users\x\AppData\Roaming\dd-run\cache\file-icons\file-1-32.png");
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
