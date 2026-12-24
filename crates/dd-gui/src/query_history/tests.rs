use super::*;

#[test]
fn n20_record_dedups_moves_top_and_caps() {
    let mut q = Vec::new();
    record(&mut q, "  hello ");
    assert_eq!(q, vec!["hello".to_string()], "trim 入表");
    record(&mut q, "world");
    assert_eq!(q, vec!["world", "hello"]);
    record(&mut q, "hello");
    assert_eq!(q, vec!["hello", "world"], "去重置顶");
    record(&mut q, "   ");
    assert_eq!(q.len(), 2, "空/纯空白跳过");
    for i in 0..60 {
        record(&mut q, &format!("q{i}"));
    }
    assert_eq!(q.len(), HISTORY_CAP, "上限 50");
    assert_eq!(q[0], "q59", "最新在前");
}

#[test]
fn n20_save_load_roundtrip_and_corrupt_defaults_empty() {
    let dir = std::env::temp_dir().join(format!("ddrun-n20-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("history.json");
    let queries = vec!["α查询".to_string(), "beta".to_string()];
    assert!(save_to(&p, &queries));
    assert_eq!(load_from(&p), queries, "往返一致");
    std::fs::write(&p, "not json").unwrap();
    assert!(load_from(&p).is_empty(), "损坏 → 空表");
    assert!(
        load_from(&dir.join("missing.json")).is_empty(),
        "缺失 → 空表"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
