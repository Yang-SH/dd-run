use super::*;
use std::fs;
use std::path::PathBuf;

/// 临时目录（避免引入 tempfile 依赖，与 roundtrip.rs 同款）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let mut dir = std::env::temp_dir();
        dir.push(format!("dd-host-builtin-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn touch(path: &Path) {
    fs::write(path, b"").expect("写入空文件");
}

#[test]
fn registry_matches_dd_ext_specs() {
    let ids: Vec<&str> = BUILTINS.iter().map(|s| s.id).collect();
    let mut expected_ids = vec![
        "com.ddrun.apps",
        "com.ddrun.calc",
        "com.ddrun.websearch",
        "com.ddrun.shell",
        "com.ddrun.windows",
    ];
    if cfg!(windows) {
        expected_ids.push("com.ddrun.filesearch");
    }
    assert_eq!(ids, expected_ids);
    // Apps / Windows / FileSearch fresh，其余 3 个自述“顶层固定可缓存”。
    let frozen_map: Vec<(&str, bool)> = BUILTINS.iter().map(|s| (s.id, s.frozen)).collect();
    let mut expected_frozen = vec![
        ("com.ddrun.apps", false),
        ("com.ddrun.calc", true),
        ("com.ddrun.websearch", true),
        ("com.ddrun.shell", true),
        ("com.ddrun.windows", false),
    ];
    if cfg!(windows) {
        expected_frozen.push(("com.ddrun.filesearch", false));
    }
    assert_eq!(frozen_map, expected_frozen);
    // 兜底能力与 crates/dd-ext 各 spec().has_fallback 对齐
    let fallback_ids: Vec<&str> = BUILTINS
        .iter()
        .filter(|s| s.has_fallback)
        .map(|s| s.id)
        .collect();
    let mut expected_fallback = vec!["com.ddrun.calc", "com.ddrun.websearch", "com.ddrun.shell"];
    if cfg!(windows) {
        expected_fallback.push("com.ddrun.filesearch");
    }
    assert_eq!(fallback_ids, expected_fallback);
    // 宿主缓存策略 host_frozen：含兜底 → false（fresh，§6.3）；无兜底按自述。
    let host_frozen_map: Vec<(&str, bool)> =
        BUILTINS.iter().map(|s| (s.id, s.host_frozen())).collect();
    let mut expected_host_frozen = vec![
        ("com.ddrun.apps", false),
        ("com.ddrun.calc", false),      // 含兜底 → 不落桩（fresh）
        ("com.ddrun.websearch", false), // 含兜底 → fresh
        ("com.ddrun.shell", false),     // 含兜底 → fresh
        ("com.ddrun.windows", false),   // 自述 fresh（窗口列表随时可变）
    ];
    if cfg!(windows) {
        expected_host_frozen.push(("com.ddrun.filesearch", false));
    }
    assert_eq!(host_frozen_map, expected_host_frozen);
    // §6.3：含兜底能力者一律 fresh
    assert!(
        BUILTINS
            .iter()
            .filter(|s| s.has_fallback)
            .all(|s| s.is_fresh()),
        "含兜底能力的扩展必须 fresh（否则无进程可调 fallback_commands）"
    );
    // 能力声明 ⊆ 宿主白名单（manifest.rs HOST_CAPABILITIES）
    for spec in BUILTINS {
        for cap in spec.capabilities {
            assert!(
                crate::manifest::HOST_CAPABILITIES.contains(cap),
                "{} 声明未知能力 {cap}",
                spec.id
            );
        }
    }
}

#[test]
fn ensure_builtins_registers_only_existing_exes() {
    let tmp = TempDir::new("only-existing");
    // 只放 calc + shell 两个 exe
    let calc = tmp.0.join(exe_name("dd-ext-calc"));
    let shell = tmp.0.join(exe_name("dd-ext-shell"));
    touch(&calc);
    touch(&shell);

    let exts = ensure_builtins(&tmp.0);
    assert_eq!(exts.len(), 2);
    assert_eq!(exts[0].manifest.id, "com.ddrun.calc");
    assert_eq!(exts[1].manifest.id, "com.ddrun.shell");
    // 元数据透传：calc 含兜底 → fresh（不落桩），capabilities 与注册表一致
    assert!(
        !exts[0].manifest.frozen,
        "calc 含兜底能力 → fresh，不落 frozen 桩"
    );
    assert_eq!(exts[0].manifest.capabilities, vec!["host/set_clipboard"]);
    assert_eq!(exts[0].manifest.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(exts[0].command, calc, "command 指向真实 exe");
}

#[test]
fn ensure_builtins_empty_dir_yields_empty() {
    let tmp = TempDir::new("empty");
    let exts = ensure_builtins(&tmp.0);
    assert!(exts.is_empty(), "目录无 exe → 不注册任何内置扩展");
}

/// M9：in-process 注册**不依赖**磁盘 exe——始终返回全部已启用内置（Windows 6 / 其余 5）。
#[test]
fn builtin_registrations_needs_no_exe() {
    let exts = builtin_registrations();
    let ids: Vec<&str> = exts.iter().map(|e| e.manifest.id.as_str()).collect();
    let mut expected = vec![
        "com.ddrun.apps",
        "com.ddrun.calc",
        "com.ddrun.websearch",
        "com.ddrun.shell",
        "com.ddrun.windows",
    ];
    if cfg!(windows) {
        expected.push("com.ddrun.filesearch");
    }
    assert_eq!(
        ids, expected,
        "in-process 注册恒返回全部已启用内置（无需 exe 存在）"
    );
    // 宿主缓存策略口径不变：含兜底者 fresh（§6.3）
    let frozen: Vec<bool> = exts.iter().map(|e| e.manifest.frozen).collect();
    assert!(
        frozen.iter().all(|f| !f),
        "全部内置按 fresh 注册（含兜底/随时变化项）"
    );
    // command 为名义路径（不会被 spawn），与 BUILTINS[*].exe 对齐
    for (ext, spec) in exts.iter().zip(BUILTINS) {
        assert_eq!(
            ext.command.file_name().and_then(|s| s.to_str()),
            Some(exe_name(spec.exe).as_str()),
            "{} 名义路径应为 {}",
            spec.id,
            exe_name(spec.exe)
        );
    }
}

#[test]
fn disabled_builtins_stay_out_of_active_registries() {
    assert!(is_disabled_builtin("com.ddrun.bookmarks"));
    assert!(is_disabled_builtin("com.ddrun.system"));
    assert!(!is_disabled_builtin("com.ddrun.windows"));
    for spec in BUILTINS {
        assert!(!is_disabled_builtin(spec.id));
    }
    for ext in builtin_registrations() {
        assert!(!is_disabled_builtin(&ext.manifest.id));
    }
    let tmp = TempDir::new("disabled");
    touch(&tmp.0.join(exe_name("dd-ext-system")));
    assert!(ensure_builtins(&tmp.0).is_empty());
}

#[test]
fn merge_builtins_dedupes_scanned_same_id() {
    let tmp = TempDir::new("merge");
    let exe = tmp.0.join(exe_name("dd-ext-calc"));
    touch(&exe);
    let builtins = ensure_builtins(&tmp.0);
    assert_eq!(builtins.len(), 1);

    // 磁盘扫描到同 id（模拟用户手写 com.ddrun.calc.json）→ 内置优先，不重复
    let dup = from_builtin(
        exe.clone(),
        "com.ddrun.calc",
        "Calculator (user)",
        true,
        &[],
        "9.9.9",
    );
    let merged = merge_builtins(builtins.clone(), vec![dup.clone()]);
    assert_eq!(merged.len(), 1, "同 id 磁盘清单被去重");
    assert_eq!(merged[0].manifest.name, "Calculator", "内置优先");

    // 磁盘上的第三方扩展（不同 id）照常并入
    let third = from_builtin(
        tmp.0.join("third.exe"),
        "com.third.party",
        "Third Party",
        true,
        &[],
        "1.0.0",
    );
    let merged = merge_builtins(builtins, vec![third]);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[1].manifest.id, "com.third.party");
}
