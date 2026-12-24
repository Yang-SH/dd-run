use super::*;

/// 测试用临时目录（避免引入 tempfile 依赖）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间早于 UNIX 纪元")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("dd-run-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("创建临时目录");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录");
        }
        fs::write(&path, content).expect("写入文件");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn opts(platform: &str, host_version: &str) -> ScanOptions {
    ScanOptions {
        platform: platform.to_string(),
        host_version: host_version.to_string(),
        home: PathBuf::from("/home/tester"),
    }
}

/// 最小清单（§5），command 指向临时目录里的假可执行文件。
fn minimal_manifest(id: &str, command: &str) -> String {
    format!(
        r#"{{"schema_version":"1.0","id":"{id}","name":"Sample","version":"1.0.0","entry":{{"command":"{command}"}}}}"#
    )
}

#[test]
fn expands_ext_dir_token() {
    let dir = Path::new("/ext");
    let home = Path::new("/home/tester");
    assert_eq!(
        expand_path("${EXT_DIR}/bin/dd-run-calc", dir, home),
        PathBuf::from("/ext/bin/dd-run-calc")
    );
    assert_eq!(expand_path("${EXT_DIR}", dir, home), PathBuf::from("/ext"));
}

#[test]
fn expands_tilde_to_home() {
    let dir = Path::new("/ext");
    let home = Path::new("/home/tester");
    assert_eq!(
        expand_path("~/tools/x", dir, home),
        PathBuf::from("/home/tester/tools/x")
    );
    assert_eq!(expand_path("~", dir, home), PathBuf::from("/home/tester"));
}

#[test]
fn expands_relative_to_manifest_dir_and_keeps_absolute() {
    let dir = Path::new("/ext");
    let home = Path::new("/home/tester");
    assert_eq!(expand_path("bin/x", dir, home), PathBuf::from("/ext/bin/x"));
    assert_eq!(
        expand_path("/usr/local/bin/x", dir, home),
        PathBuf::from("/usr/local/bin/x")
    );
}

#[cfg(windows)]
#[test]
fn keeps_windows_drive_path_absolute() {
    let dir = Path::new("/ext");
    let home = Path::new("/home/tester");
    assert_eq!(
        expand_path("C:\\tools\\x", dir, home),
        PathBuf::from("C:\\tools\\x")
    );
}

#[test]
fn semver_requires_three_numeric_parts() {
    assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
    assert_eq!(parse_semver("1.2"), None);
    assert_eq!(parse_semver("1.2.3.4"), None);
    assert_eq!(parse_semver("1.2.x"), None);
}

/// F4（2026-10-11）：裸名不再补全 `.cmd`/`.bat`——目录里只有 foo.cmd/foo.bat
/// 时 `resolve_executable` 返回 None（fail-closed，扫描跳过 + 设置页可见原因）；
/// 同目录存在 foo.exe 时仍正常命中。
#[cfg(windows)]
#[test]
fn resolve_executable_no_longer_completes_cmd_bat() {
    let tmp = TempDir::new("f4-cmd-bat");
    tmp.write("foo.cmd", "@echo off\r\n");
    tmp.write("foo.bat", "@echo off\r\n");
    let bare = tmp.path().join("foo");
    assert!(
        resolve_executable(&bare).is_none(),
        "裸名不应再补全 .cmd/.bat"
    );

    tmp.write("foo.exe", "MZ");
    assert_eq!(
        resolve_executable(&bare),
        Some(tmp.path().join("foo.exe")),
        "存在 foo.exe 时仍应命中"
    );
    assert_eq!(
        resolve_executable(&tmp.path().join("foo.cmd")),
        Some(tmp.path().join("foo.cmd")),
        "清单直写完整 .cmd 路径仍按原样路径命中（§7 规则 8 语义不变）"
    );
}

#[test]
fn minimal_manifest_loads() {
    let tmp = TempDir::new("minimal");
    tmp.write("bin/ext", "#!/bin/sh\n");
    let path = tmp.write("a.json", &minimal_manifest("com.example.a", "bin/ext"));

    let ext = load_manifest(&path, &opts(current_platform(), "0.1.0")).expect("最小清单应通过");
    assert_eq!(ext.manifest.id, "com.example.a");
    assert!(ext.manifest.frozen, "frozen 缺省应为 true（§3）");
    assert_eq!(ext.cwd, tmp.path(), "cwd 缺省为清单所在目录");
    assert_eq!(ext.command, tmp.path().join("bin").join("ext"));
}

/// R-14：>1 MiB 清单记 `ParseError` 跳过，**同目录其余扩展正常加载**。
#[test]
fn r14_manifest_over_limit_skipped() {
    let tmp = TempDir::new("r14");
    tmp.write("bin/ext", "#!/bin/sh\n");
    // 超限文件：外形是 JSON 开头，但体积 >1 MiB（校验在读入前，内容不参与）
    let mut huge = minimal_manifest("com.example.huge", "bin/ext");
    huge.push_str(&" ".repeat(2 * 1024 * 1024));
    tmp.write("huge.json", &huge);
    tmp.write("ok.json", &minimal_manifest("com.example.ok", "bin/ext"));

    let outcome = scan_dir(tmp.path(), &opts(current_platform(), "0.1.0"));
    assert_eq!(
        outcome.loaded.len(),
        1,
        "同目录其余扩展应正常加载：{:?}",
        outcome
            .loaded
            .iter()
            .map(|e| &e.manifest.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(outcome.loaded[0].manifest.id, "com.example.ok");
    assert_eq!(
        outcome.skipped.len(),
        1,
        "仅超限清单被跳过：{:?}",
        outcome.skipped
    );
    assert!(
        outcome.skipped[0].path.ends_with("huge.json"),
        "跳过的是超限文件：{:?}",
        outcome.skipped[0].path
    );
    assert!(
        matches!(&outcome.skipped[0].reason, SkipReason::ParseError(m) if m.contains("R-14")),
        "超限原因记 ParseError：{:?}",
        outcome.skipped[0].reason
    );
}

#[test]
fn unknown_fields_are_ignored() {
    let tmp = TempDir::new("unknown");
    tmp.write("bin/ext", "");
    let json = r#"{"schema_version":"1.0","id":"com.example.a","name":"A","version":"1.0.0",
            "entry":{"command":"bin/ext"},"future_field":{"anything":true}}"#;
    let path = tmp.write("a.json", json);

    load_manifest(&path, &opts(current_platform(), "0.1.0")).expect("未知字段应被忽略（§9）");
}

#[test]
fn rule1_rejects_invalid_json() {
    let tmp = TempDir::new("rule1");
    let path = tmp.write("a.json", "{not json");

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert!(matches!(err, SkipReason::ParseError(_)), "got {err:?}");
}

#[test]
fn rule2_rejects_unsupported_schema() {
    let tmp = TempDir::new("rule2");
    let path = tmp.write(
        "a.json",
        r#"{"schema_version":"2.0","id":"a","name":"A","version":"1.0.0","entry":{"command":"x"}}"#,
    );

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert_eq!(
        err,
        SkipReason::UnsupportedSchema {
            found: "2.0".into(),
            supported: "1.0".into()
        }
    );
}

#[test]
fn rule3_rejects_missing_required_field() {
    let tmp = TempDir::new("rule3");
    // 缺 version
    let path = tmp.write(
        "a.json",
        r#"{"schema_version":"1.0","id":"a","name":"A","entry":{"command":"x"}}"#,
    );

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert!(matches!(err, SkipReason::MissingField(_)), "got {err:?}");
}

#[test]
fn rule4_rejects_invalid_version() {
    let tmp = TempDir::new("rule4");
    let json =
        r#"{"schema_version":"1.0","id":"a","name":"A","version":"1.0","entry":{"command":"x"}}"#;
    let path = tmp.write("a.json", json);

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert_eq!(err, SkipReason::InvalidVersion("1.0".into()));
}

#[test]
fn rule5_skips_other_platform_silently() {
    let tmp = TempDir::new("rule5");
    let json = r#"{"schema_version":"1.0","id":"a","name":"A","version":"1.0.0",
            "entry":{"command":"x"},"platforms":["macos"]}"#;
    let path = tmp.write("a.json", json);

    let err = load_manifest(&path, &opts("linux", "0.1.0")).unwrap_err();
    assert_eq!(
        err,
        SkipReason::OtherPlatform {
            current: "linux".into()
        }
    );
    assert!(!err.is_error(), "规则 5 是静默跳过，非错误（§7）");

    let tmp2 = TempDir::new("rule5b");
    tmp2.write("bin/ext", "");
    let json2 = r#"{"schema_version":"1.0","id":"a","name":"A","version":"1.0.0",
            "entry":{"command":"bin/ext"},"platforms":["macos","linux"]}"#;
    let path2 = tmp2.write("a.json", json2);
    assert!(load_manifest(&path2, &opts("linux", "0.1.0")).is_ok());
}

#[test]
fn rule6_rejects_host_too_old() {
    let tmp = TempDir::new("rule6");
    tmp.write("bin/ext", "");
    let json = r#"{"schema_version":"1.0","id":"a","name":"A","version":"1.0.0",
            "entry":{"command":"bin/ext"},"min_host_version":"0.2.0"}"#;
    let path = tmp.write("a.json", json);

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert_eq!(
        err,
        SkipReason::HostTooOld {
            required: "0.2.0".into(),
            actual: "0.1.0".into()
        }
    );

    let ok = load_manifest(&path, &opts(current_platform(), "0.2.0"));
    assert!(ok.is_ok(), "宿主版本达标时应通过");
}

#[test]
fn rule7_rejects_duplicate_id_and_keeps_first() {
    let tmp = TempDir::new("rule7");
    tmp.write("bin/ext", "");
    tmp.write("a.json", &minimal_manifest("com.example.a", "bin/ext"));
    tmp.write("b.json", &minimal_manifest("com.example.a", "bin/ext"));

    let outcome = scan_dir(tmp.path(), &opts(current_platform(), "0.1.0"));
    assert_eq!(outcome.loaded.len(), 1);
    assert_eq!(outcome.skipped.len(), 1);
    assert_eq!(
        outcome.skipped[0].reason,
        SkipReason::DuplicateId {
            id: "com.example.a".into()
        }
    );
    assert!(outcome.skipped[0].path.ends_with("b.json"));
}

#[test]
fn rule8_rejects_missing_entry_command() {
    let tmp = TempDir::new("rule8");
    let path = tmp.write("a.json", &minimal_manifest("com.example.a", "bin/nope"));

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    let expected = tmp.path().join("bin").join("nope");
    assert_eq!(err, SkipReason::EntryNotExecutable(expected));
}

#[test]
fn rule9_rejects_unknown_capability() {
    let tmp = TempDir::new("rule9");
    tmp.write("bin/ext", "");
    let json = r#"{"schema_version":"1.0","id":"a","name":"A","version":"1.0.0",
            "entry":{"command":"bin/ext"},"capabilities":["host/show_status","host/launch_nuke"]}"#;
    let path = tmp.write("a.json", json);

    let err = load_manifest(&path, &opts(current_platform(), "0.1.0")).unwrap_err();
    assert_eq!(
        err,
        SkipReason::UnknownCapability("host/launch_nuke".into())
    );
}

#[test]
fn scan_rejects_disabled_builtins_before_cli_or_gui_can_spawn_them() {
    let tmp = TempDir::new("disabled-builtins");
    tmp.write("bin/ext", "");
    tmp.write(
        "bookmarks.json",
        &minimal_manifest("com.ddrun.bookmarks", "bin/ext"),
    );
    tmp.write(
        "system.json",
        &minimal_manifest("com.ddrun.system", "bin/ext"),
    );
    tmp.write(
        "third-party.json",
        &minimal_manifest("com.third.party", "bin/ext"),
    );

    let outcome = scan_dir(tmp.path(), &opts(current_platform(), "0.1.0"));
    let ids: Vec<_> = outcome
        .loaded
        .iter()
        .map(|ext| ext.manifest.id.as_str())
        .collect();
    assert_eq!(ids, ["com.third.party"]);
    assert_eq!(outcome.skipped.len(), 2);
    assert!(
        outcome.skipped.iter().all(|item| !item.reason.is_error()),
        "产品停用是静默跳过，不应冒充清单错误：{:?}",
        outcome.skipped
    );
}

#[test]
fn scan_is_sorted_and_non_recursive_and_json_only() {
    let tmp = TempDir::new("scan");
    tmp.write("bin/ext", "");
    tmp.write("b.json", &minimal_manifest("com.example.b", "bin/ext"));
    tmp.write("a.json", &minimal_manifest("com.example.a", "bin/ext"));
    tmp.write(
        "nested/c.json",
        &minimal_manifest("com.example.c", "bin/ext"),
    );
    tmp.write("readme.txt", "not a manifest");

    let outcome = scan_dir(tmp.path(), &opts(current_platform(), "0.1.0"));
    let ids: Vec<&str> = outcome
        .loaded
        .iter()
        .map(|e| e.manifest.id.as_str())
        .collect();
    // 字典序：a.json 先于 b.json；子目录与非 json 文件不参与
    assert_eq!(ids, vec!["com.example.a", "com.example.b"]);
    assert!(outcome.skipped.is_empty());
    assert!(outcome.dir_error.is_none());
}

#[test]
fn scan_treats_missing_dir_as_empty() {
    // 首跑契约：扩展目录尚未创建 = "该目录下没有扩展"，不写 dir_error。
    // 旧断言曾是 `dir_error.is_some()`，与新契约冲突（仅非 NotFound 才写）。
    let tmp = TempDir::new("missing");
    let missing = tmp.path().join("nope");

    let outcome = scan_dir(&missing, &ScanOptions::default());
    assert!(
        outcome.loaded.is_empty(),
        "目录不存在应视作空（无人可加载）"
    );
    assert!(outcome.skipped.is_empty(), "目录不存在不应触发任何 skip");
    assert!(
        outcome.dir_error.is_none(),
        "目录不存在（NotFound）≠错误；权限拒绝等其它错误才写 dir_error"
    );
}

#[test]
fn scan_reports_non_not_found_dir_error() {
    // 锁住契约"仅非 NotFound 写 dir_error"——这里我们制造一个**路径合法但
    // 不可读**的场景（链向一个文件而非目录），让 Windows/Linux 都返回
    // `ErrorKind::Other` 而非 `NotFound`。
    let tmp = TempDir::new("nonread");
    let file_path = tmp.path().join("not-a-dir.json");
    std::fs::write(&file_path, "{}").expect("写一个真文件");

    let outcome = scan_dir(&file_path, &ScanOptions::default());
    assert!(outcome.loaded.is_empty());
    assert!(
        outcome.dir_error.is_some(),
        "非 NotFound 错误（如把文件当目录读）必须写 dir_error"
    );
    assert!(
        outcome
            .dir_error
            .as_deref()
            .unwrap()
            .contains("not-a-dir.json"),
        "dir_error 应包含具体路径以便诊断"
    );
}
