use super::*;

/// 滚动语义：current → .1 → .2 → …（最旧删除）；keep=5 时最多 5 个文件。
#[test]
fn rotate_shifts_and_drops_oldest() {
    let dir = std::env::temp_dir().join(format!(
        "dd-gui-filelog-rotate-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("dd-run.log"), "current").unwrap();
    for n in 1..=4 {
        std::fs::write(dir.join(format!("dd-run.log.{n}")), format!("old{n}")).unwrap();
    }

    rotate_logs(&dir, "dd-run.log", 5);

    assert_eq!(
        std::fs::read_to_string(dir.join("dd-run.log.1")).unwrap(),
        "current"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("dd-run.log.2")).unwrap(),
        "old1"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("dd-run.log.4")).unwrap(),
        "old3"
    );
    assert!(!dir.join("dd-run.log.5").exists(), "keep=5 → 编号止于 4");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 空目录滚动不 panic（首次写满前 rotate 只把 current 挪位）。
#[test]
fn rotate_on_empty_dir_is_safe() {
    let dir = std::env::temp_dir().join(format!(
        "dd-gui-filelog-empty-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    rotate_logs(&dir, "dd-run.log", 5);
    assert!(!dir.join("dd-run.log").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 超限触发滚动：写满阈值后下一行落到新文件，旧内容在 .1。
#[test]
fn write_rotates_at_threshold() {
    let dir = std::env::temp_dir().join(format!(
        "dd-gui-filelog-thresh-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let sink = FileLogSink::open(&dir, "dd-run.log").expect("可写目录");
    let big = "x".repeat(64);
    for _ in 0..(ROTATE_THRESHOLD_BYTES / 64 + 10) {
        sink.write_line(&big);
    }
    assert!(
        dir.join("dd-run.log.1").exists(),
        "超限后应产生 .1 滚动文件"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
