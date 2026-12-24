use super::atomic_write;
use std::path::PathBuf;

/// 与仓库既有测试同口径的临时目录（进程级唯一，测试负责清理）。
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "dd-host-r02-{tag}-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// R-02：目标已存在时整体替换，不留旧内容片段。
#[test]
fn r02_atomic_write_replaces_existing() {
    let dir = temp_dir("replace");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("data.json");
    std::fs::write(&target, b"{\"old\": 1}").unwrap();
    atomic_write(&target, b"{\"new\": 2}").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"{\"new\": 2}");
    assert!(!dir.join("data.json.tmp").exists(), "无 .tmp 残留");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-02：目标目录缺失时先创建再写入（对齐 `save` 原有 create_dir_all 口径）。
#[test]
fn r02_atomic_write_missing_dir() {
    let dir = temp_dir("missing");
    let target = dir.join("a/b/data.json");
    atomic_write(&target, b"ok").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"ok");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// R-02：写入失败 → 返回 `Err`、原文件保持完整旧内容、无 `.tmp` 残留。
///
/// 失败注入（A4）：writer 桩恒 `Err`——不再依赖 OS 权限语义（root 容器
/// 无视 `chmod`、`share_mode(0)` 仅 Windows 可用），root/非 root 一致。
#[test]
fn r02_atomic_write_failure_keeps_old() {
    use super::atomic_write_with;

    let dir = temp_dir("failure");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("data.json");
    std::fs::write(&target, b"original").unwrap();

    let seen_tmp = std::cell::RefCell::new(None);
    let err = atomic_write_with(&target, b"new", |tmp, _| {
        *seen_tmp.borrow_mut() = Some(tmp.to_path_buf());
        Err(std::io::Error::other("injected"))
    })
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::Other);
    assert!(
        seen_tmp
            .borrow()
            .as_deref()
            .is_some_and(|p| p.to_string_lossy().ends_with(".tmp")),
        "writer 收到的必须是 .tmp 路径（目标本体不可被触碰）"
    );

    assert_eq!(std::fs::read(&target).unwrap(), b"original");
    assert!(!dir.join("data.json.tmp").exists(), "无 .tmp 残留");
    std::fs::remove_dir_all(&dir).unwrap();
}
