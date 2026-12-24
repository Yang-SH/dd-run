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
