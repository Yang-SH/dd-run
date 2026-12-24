use super::*;

/// S3：.desktop 解析——NoDisplay / Hidden / 非 Application / 缺 Exec
/// 全部跳过；`Type` 缺省（规范默认 Application）放行。
#[test]
fn parse_desktop_filters_nondisplay_and_requires_exec() {
    assert!(parse_desktop("not a desktop").is_none());
    assert!(
        parse_desktop("[Desktop Entry]\nName=X\n").is_none(),
        "缺 Exec"
    );
    assert!(
        parse_desktop("[Desktop Entry]\nName=X\nExec=x %U\nNoDisplay=true\n").is_none(),
        "NoDisplay=true 跳过"
    );
    assert!(
        parse_desktop("[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").is_none(),
        "Hidden=true 跳过"
    );
    assert!(
        parse_desktop("[Desktop Entry]\nName=X\nExec=x\nType=Link\n").is_none(),
        "Type=Link 跳过"
    );
    let ok = parse_desktop("[Desktop Entry]\nName=计算器\nExec=calc %U\n").unwrap();
    assert_eq!(ok, ("计算器".to_string(), "calc %U".to_string()));
    let no_type = parse_desktop("[Desktop Entry]\nName=Y\nExec=y\n").unwrap();
    assert_eq!(no_type.0, "Y");
}

/// S3：Exec → argv——独立字段码丢弃、引号段合并且内部空格保留。
#[test]
fn exec_to_argv_strips_field_codes_and_respects_quotes() {
    let (p, a) = exec_to_argv("google-chrome-stable %U").unwrap();
    assert_eq!(p, "google-chrome-stable");
    assert!(a.is_empty());
    let (p, a) = exec_to_argv("/usr/bin/code -n %F").unwrap();
    assert_eq!(p, "/usr/bin/code");
    assert_eq!(a, vec!["-n"]);
    let (p, a) = exec_to_argv("sh -c \"exec foo --bar=1\" %k").unwrap();
    assert_eq!(p, "sh");
    assert_eq!(a, vec!["-c", "exec foo --bar=1"]);
    assert!(exec_to_argv("%U").is_none(), "纯字段码 → 无程序词");
}

/// S3：PATH 扫描——可执行位判据 + 同名先到先得去重。
#[test]
fn path_executables_dedupe_and_require_exec_bit() {
    let d1 = std::env::temp_dir().join(format!("ddext-path1-{}", std::process::id()));
    let d2 = std::env::temp_dir().join(format!("ddext-path2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d1);
    let _ = std::fs::remove_dir_all(&d2);
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    use std::os::unix::fs::PermissionsExt;
    let exe = d1.join("mytool");
    std::fs::write(&exe, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let noexec = d1.join("plain");
    std::fs::write(&noexec, "data").unwrap();
    std::fs::set_permissions(&noexec, std::fs::Permissions::from_mode(0o644)).unwrap();
    let dup = d2.join("mytool");
    std::fs::write(&dup, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&dup, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut out = Vec::new();
    path_executables(&format!("{}:{}", d1.display(), d2.display()), &mut out);
    let _ = (std::fs::remove_dir_all(&d1), std::fs::remove_dir_all(&d2));
    let names: Vec<&str> = out.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(names, vec!["mytool"], "plain 无执行位跳过；d2 同名去重");
    assert_eq!(out[0].subtitle.as_deref(), Some(d1.to_str().unwrap()));
}

/// S3（macOS 门内）：/Applications 扫描——仅 .app 目录、去后缀命名。
#[test]
#[cfg(target_os = "macos")]
fn macos_apps_scans_bundles() {
    let d = std::env::temp_dir().join(format!("ddext-apps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Foo.app")).unwrap();
    std::fs::create_dir_all(d.join("Bar.app/Contents")).unwrap();
    std::fs::write(d.join("notes.txt"), "x").unwrap();
    let mut out = Vec::new();
    macos_apps(&d, &mut out);
    let _ = std::fs::remove_dir_all(&d);
    let titles: Vec<&str> = out.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, vec!["Foo", "Bar"], "仅 .app 目录、去后缀");
}
