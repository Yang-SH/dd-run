use super::*;

#[test]
fn record_increments_and_updates_ts() {
    let mut u = Usage::default();
    u.record("ext.a", "cmd1", 100);
    u.record("ext.a", "cmd1", 200);
    u.record("ext.a", "cmd2", 300);
    assert_eq!(u.count("ext.a", "cmd1"), 2);
    assert_eq!(u.count("ext.a", "cmd2"), 1);
    assert_eq!(u.count("ext.b", "cmd1"), 0);
    assert_eq!(u.entries[&usage_key("ext.a", "cmd1")].last_ts, 200);
}

#[test]
fn json_roundtrip_and_corrupt_defaults() {
    let mut u = Usage::default();
    u.record("ext.a", "cmd1", 42);
    let file = UsageFile {
        version: 1,
        entries: u.entries.clone(),
    };
    let bytes = serde_json::to_vec(&file).unwrap();
    let parsed: UsageFile = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.entries, u.entries);

    let dir = std::env::temp_dir().join("dd-run-usage-test");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("corrupt.json");
    std::fs::write(&path, b"{not json").unwrap();
    assert!(Usage::load_from(&path).is_empty(), "损坏文件 → 空表");

    let path2 = dir.join("future_version.json");
    std::fs::write(
        &path2,
        br#"{"version":99,"entries":{"x":{"count":1,"last_ts":0}}}"#,
    )
    .unwrap();
    assert!(
        Usage::load_from(&path2).is_empty(),
        "更高版本 → 空表 + warn"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn key_uses_unit_separator() {
    assert_eq!(usage_key("ext.a", "cmd1"), "ext.a\u{1f}cmd1");
    // 键单射前提 = ext_id / item_id 不含 \u{1f}（协议 id 为 token 文法，
    // 控制字符不出现；见模块文档）。混淆注入攻击面不存在：键只用于本机排序。
}

#[test]
fn frecency_observation_gate_is_opt_in() {
    assert_eq!(FRECENCY_OBSERVE_ENV, "DDRUN_FRECENCY_OBSERVE");
    assert!(!frecency_observation_enabled_value(None));
    assert!(!frecency_observation_enabled_value(Some("")));
    assert!(!frecency_observation_enabled_value(Some("0")));
    assert!(!frecency_observation_enabled_value(Some("true")));
    assert!(frecency_observation_enabled_value(Some("1")));
}

#[test]
fn frecency_observation_top5_boundary_and_jsonl_roundtrip() {
    let top5 = vec![
        "ext.a\u{1f}cmd1".to_string(),
        "ext.a\u{1f}cmd2".to_string(),
        "ext.a\u{1f}cmd3".to_string(),
        "ext.a\u{1f}cmd4".to_string(),
        "ext.a\u{1f}cmd5".to_string(),
    ];
    let hit = FrecencyObservation::new(
        1_700_000_000,
        "2026-11-27",
        top5.clone(),
        "ext.a\u{1f}cmd5",
        5,
        7,
    );
    assert!(hit.hit, "第 5 项仍属 Top5 分子");

    let miss = FrecencyObservation::new(1_700_000_001, "2026-11-27", top5, "ext.a\u{1f}cmd6", 6, 7);
    assert!(!miss.hit, "第 6 项只进分母不进分子");

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dd-run-frecency-observe-test-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("frecency-observations.jsonl");
    append_frecency_observation_to(&path, &hit).unwrap();
    append_frecency_observation_to(&path, &miss).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "观测应追加而不是覆盖");
    let parsed_hit: FrecencyObservation = serde_json::from_str(lines[0]).unwrap();
    let parsed_miss: FrecencyObservation = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(parsed_hit, hit);
    assert_eq!(parsed_miss, miss);

    let records = [parsed_hit, parsed_miss];
    let samples = records.len();
    let hits = records.iter().filter(|record| record.hit).count();
    assert_eq!((samples, hits), (2, 1), "分母=样本数，分子=hit 数");

    let mut daily_samples = BTreeMap::new();
    let mut top5_composition = BTreeMap::new();
    for record in &records {
        *daily_samples.entry(record.day.as_str()).or_insert(0) += 1;
        for key in &record.top5 {
            *top5_composition.entry(key.as_str()).or_insert(0) += 1;
        }
    }
    assert_eq!(daily_samples["2026-11-27"], 2);
    assert_eq!(top5_composition["ext.a\u{1f}cmd1"], 2);

    std::fs::remove_dir_all(dir).unwrap();
}

// ── 2026-12-26 排序方案：稳定身份键 + 有界加性加成 ─────────────────────────

const NOW: u64 = 1_800_000_000;

fn key_entries(pairs: &[(&str, u32, u64)]) -> BTreeMap<String, UsageEntry> {
    pairs
        .iter()
        .map(|&(k, count, last_ts)| (k.to_string(), UsageEntry { count, last_ts }))
        .collect()
}

fn entry_of(count: u32, last_ts: u64, now: u64) -> BoostEntry {
    let map = key_entries(&[("k\u{1f}x", count, last_ts)]);
    let ranking = UsageRanking::from_entries(&map, now);
    ranking
        .entry_for_key(Some(RankingKey::Generic("k", "x")))
        .expect("entry")
}

#[test]
fn ranking_identity_keys_are_stable() {
    let mut app = PanelItem::new("Notepad");
    app.id = "app-enum-42".into();
    app.ext_id = "com.ddrun.apps".into();
    assert_eq!(ranking_identity(&app).as_deref(), Some("app:Notepad"));
    assert_eq!(ranking_key(&app), Some(RankingKey::App("Notepad")));

    let mut file = PanelItem::new("report.pdf");
    file.id = "files.open.7".into();
    file.ext_id = "com.ddrun.filesearch".into();
    file.subtitle = "C:\\docs\\report.pdf".into();
    assert_eq!(
        ranking_identity(&file).as_deref(),
        Some("file:C:\\docs\\report.pdf")
    );
    // id 随序号漂移不影响身份（同一路径 → 同一键）。
    let mut same_path = file.clone();
    same_path.id = "files.open.99".into();
    assert_eq!(ranking_identity(&same_path), ranking_identity(&file));

    // filesearch 入口/提示/错误行：不是 files.open.* → 通用键。
    let mut hint = PanelItem::new("hint");
    hint.id = "files.hint".into();
    hint.ext_id = "com.ddrun.filesearch".into();
    hint.subtitle = "C:\\not-a-path".into();
    assert_eq!(
        ranking_identity(&hint).as_deref(),
        Some("com.ddrun.filesearch\u{1f}files.hint")
    );
    // files.open.* 但副标题为空 → 通用键。
    let mut no_path = file.clone();
    no_path.subtitle.clear();
    assert_eq!(
        ranking_identity(&no_path).as_deref(),
        Some("com.ddrun.filesearch\u{1f}files.open.7")
    );

    // 窗口切换器不参与。
    let mut win = PanelItem::new("cmd");
    win.id = "hwnd:1".into();
    win.ext_id = "com.ddrun.windows".into();
    assert_eq!(ranking_key(&win), None);
    assert_eq!(ranking_identity(&win), None);

    // 宿主虚拟条目：内联文件提示行 / 最近文件不参与；custom 走通用键。
    for id in ["inlinefiles:more", "inlinefiles:failed", "recent:C:\\a.lnk"] {
        let mut it = PanelItem::new("x");
        it.id = id.into();
        it.ext_id = crate::aggregator::HOST_CUSTOM_EXT_ID.into();
        assert_eq!(ranking_identity(&it), None, "{id} 不应参与使用排序");
        assert_eq!(ranking_key(&it), None);
    }
    let mut custom = PanelItem::new("直达");
    custom.id = "custom:kw".into();
    custom.ext_id = crate::aggregator::HOST_CUSTOM_EXT_ID.into();
    assert_eq!(
        ranking_identity(&custom).as_deref(),
        Some("com.ddrun.host\u{1f}custom:kw")
    );

    // 通用扩展键。
    let mut generic = PanelItem::new("Open");
    generic.id = "cmd1".into();
    generic.ext_id = "ext.a".into();
    assert_eq!(
        ranking_identity(&generic).as_deref(),
        Some("ext.a\u{1f}cmd1")
    );
}

#[test]
fn boost_formula_pins_plan_numbers() {
    let once = entry_of(1, 0, NOW);
    assert_eq!((once.count, once.raw_boost, once.boost), (1, 6, 6));
    let once_recent = entry_of(1, NOW, NOW);
    assert_eq!((once_recent.raw_boost, once_recent.boost), (11, 11));
    let five = entry_of(5, 0, NOW);
    assert_eq!((five.raw_boost, five.boost), (14, 14));
    let five_recent = entry_of(5, NOW, NOW);
    assert_eq!((five_recent.raw_boost, five_recent.boost), (19, 19));
    let seventeen = entry_of(17, 0, NOW);
    assert_eq!(seventeen.boost, 23, "count=17 无近因未达封顶");
    let eighteen = entry_of(18, 0, NOW);
    assert_eq!(eighteen.boost, 24, "count=18 无近因即达封顶 24");
    let ten_recent = entry_of(10, NOW, NOW);
    assert_eq!(ten_recent.boost, 24, "近 7 天用过 count=10 即达封顶 24");
    let fifty = entry_of(50, 0, NOW);
    assert_eq!(
        (fifty.raw_boost, fifty.boost),
        (31, 24),
        "空查询 raw 不封顶；搜索态 boost 封顶 24"
    );
    let fifty_recent = entry_of(50, NOW, NOW);
    assert_eq!((fifty_recent.raw_boost, fifty_recent.boost), (36, 24));
}

#[test]
fn recency_bonus_window_boundaries() {
    assert_eq!(
        entry_of(1, NOW, NOW).boost,
        11,
        "last_ts == now 计入近因（+5）"
    );
    assert_eq!(
        entry_of(1, NOW - RECENT_WINDOW_SECS, NOW).boost,
        11,
        "恰好 7 天边界计入近因"
    );
    assert_eq!(
        entry_of(1, NOW - RECENT_WINDOW_SECS - 1, NOW).boost,
        6,
        "超过 7 天无近因"
    );
    assert_eq!(
        entry_of(1, NOW + 1, NOW).boost,
        6,
        "last_ts 晚于 now（时钟回拨）不计近因"
    );
}

#[test]
fn ranking_snapshot_splits_key_families_and_ignores_malformed() {
    let map = key_entries(&[
        ("app:Notepad", 3, 0),
        ("file:C:\\a.txt", 2, 0),
        ("ext.a\u{1f}cmd1", 4, 0),
        ("malformed-key", 9, 0),
    ]);
    let r = UsageRanking::from_entries(&map, NOW);
    assert_eq!(r.boost_for_key(Some(RankingKey::App("Notepad"))), 11);
    assert_eq!(r.boost_for_key(Some(RankingKey::File("C:\\a.txt"))), 9);
    assert_eq!(
        r.boost_for_key(Some(RankingKey::Generic("ext.a", "cmd1"))),
        13
    );
    assert_eq!(r.count_for_key(Some(RankingKey::App("Notepad"))), 3);
    assert_eq!(r.boost_for_key(Some(RankingKey::App("Other"))), 0);
    assert_eq!(r.raw_boost_for_key(None), 0);
    // 无 \u{1f} 的异常键被忽略（不属于任何族）。
    assert!(!r.is_empty());
    let only_malformed = key_entries(&[("malformed-key", 9, 0)]);
    assert!(UsageRanking::from_entries(&only_malformed, NOW).is_empty());
}

#[test]
fn record_key_and_scores_use_stable_key_and_now() {
    let mut u = Usage::default();
    u.record_key("app:Notepad", NOW - 10);
    u.record_key("app:Notepad", NOW);
    assert_eq!(u.entries["app:Notepad"].count, 2);
    assert_eq!(u.entries["app:Notepad"].last_ts, NOW);
    let snapshot = u.scores(NOW);
    let mut item = PanelItem::new("Notepad");
    item.ext_id = "com.ddrun.apps".into();
    assert_eq!(snapshot.count_for_item(&item), 2);
    // count=2 → round(8·ln3)=9；近因 +5 → 14。
    assert_eq!(snapshot.raw_boost_for_item(&item), 14);
    assert_eq!(snapshot.boost_for_item(&item), 14);
}
