use super::{append_entry, format_panic_entry};

/// R-25：格式化纯函数三态断言——含 location / 多行 message / 缺 location。
#[test]
fn r25_panic_log_format_states() {
    // ① 常规态：时间戳 + 线程名 + location + 单行 message
    let entry = format_panic_entry(
        "2026-09-29T12:00:00.000+08:00",
        "called `Option::unwrap()` on a `None` value",
        Some("src\\ui\\chrome.rs:133:50"),
        Some("main"),
    );
    assert!(entry.starts_with("[2026-09-29T12:00:00.000+08:00] "));
    assert!(entry.contains("thread \"main\""));
    assert!(entry.contains("panicked at src\\ui\\chrome.rs:133:50:"));
    assert!(entry.contains("called `Option::unwrap()` on a `None` value"));
    assert!(entry.ends_with('\n'), "记录以换行收尾");

    // ② 多行 message：换行原样保留（与 std 默认输出同构）
    let entry = format_panic_entry(
        "2026-09-29T12:00:01.000+08:00",
        "line one\nline two\nline three",
        Some("src\\a.rs:1:1"),
        Some("dd-hotkey"),
    );
    assert!(entry.contains("line one\nline two\nline three"));
    assert_eq!(entry.lines().count(), 4, "头行 + 3 行消息");

    // ③ 缺 location / 未命名线程：显式占位，不 panic
    let entry = format_panic_entry("2026-09-29T12:00:02.000Z", "boom", None, None);
    assert!(entry.contains("thread <unnamed>"));
    assert!(entry.contains("panicked at <location 不可用>:"));
    assert!(entry.contains("boom"));
}

/// R-25：路径不可写（父级是文件）时 `append_entry` 返回 `Err` 而非 panic
/// ——hook 的降级纪律。
#[test]
fn r25_append_unwritable_path_degrades() {
    let base = std::env::temp_dir().join(format!(
        "dd-gui-r25-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    // base 本身建成一个**文件**——其下创建目录必然失败
    std::fs::write(&base, b"not a dir").unwrap();
    let dir = base.join("logs");
    let result = std::panic::catch_unwind(|| append_entry(&dir, "[t] boom\n"));
    assert!(result.is_ok(), "append_entry 不得 panic");
    assert!(result.unwrap().is_err(), "不可写路径应返回 Err");
    let _ = std::fs::remove_file(&base);
}

/// R-25：可写路径下追加语义——两次写入同文件，两条记录都在（追加非覆盖）。
#[test]
fn r25_append_is_append() {
    let dir = std::env::temp_dir().join(format!(
        "dd-gui-r25-append-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    append_entry(&dir, "[t1] first\n").unwrap();
    append_entry(&dir, "[t2] second\n").unwrap();
    let text = std::fs::read_to_string(dir.join("panic.log")).unwrap();
    assert!(text.contains("[t1] first"));
    assert!(text.contains("[t2] second"));
    let _ = std::fs::remove_dir_all(&dir);
}
