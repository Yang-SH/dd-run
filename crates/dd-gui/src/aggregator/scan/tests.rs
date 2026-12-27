use super::*;
use dd_host::manifest::from_builtin;

#[test]
fn disabled_builtins_are_filtered_from_scanned_extensions() {
    let make =
        |id: &str| from_builtin(PathBuf::from("unused.exe"), id, "Test", false, &[], "1.0.0");
    let scanned = vec![
        (make("com.ddrun.bookmarks"), ExtOrigin::UserDir),
        (make("com.ddrun.system"), ExtOrigin::UserDir),
        (make("com.ddrun.calc"), ExtOrigin::Sidecar),
        (make("com.third.party"), ExtOrigin::UserDir),
    ];
    let active: Vec<_> = filter_disabled_builtins(scanned)
        .into_iter()
        .map(|(ext, _)| ext.manifest.id)
        .collect();
    assert_eq!(active, ["com.ddrun.calc", "com.third.party"]);
}

/// 上一轮判定表缺项时（内置的 `dir` 是名义空路径，`origin_of` 认不出来），
/// 重判不得把内置扩展误判成用户目录（→ 假「待批准」+ 多出「允许」按钮）。
#[test]
fn reassess_trust_keeps_builtins_trusted_without_prev() {
    let exts = dd_host::builtin::builtin_registrations();
    assert!(!exts.is_empty());
    let (map, _) = reassess_trust(&exts, &HashMap::new());
    for ext in &exts {
        let a = &map[&ext.manifest.id];
        assert_eq!(a.origin, ExtOrigin::Builtin, "{} 来源", ext.manifest.id);
        assert!(a.is_trusted(), "{} 应免批准", ext.manifest.id);
    }
}

fn write_manifest(dir: &std::path::Path, id: &str, frozen: bool) {
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let entry = dir.join("bin").join("ext");
    std::fs::write(&entry, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&entry, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        dir.join(format!("{id}.json")),
        format!(
            r#"{{"schema_version":"1.0","id":"{id}","name":"Test","version":"1.0.0","frozen":{frozen},"entry":{{"command":"bin/ext"}}}}"#
        ),
    )
    .unwrap();
}

#[test]
fn disabled_sidecar_manifests_never_enter_active_sources() {
    let root = std::env::temp_dir().join(format!(
        "dd-gui-disabled-sidecar-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let user_dir = root.join("user");
    let sidecar_dir = root.join("sidecar");
    write_manifest(&sidecar_dir, "com.ddrun.bookmarks", false);
    write_manifest(&sidecar_dir, "com.ddrun.system", false);
    write_manifest(&sidecar_dir, "com.third.party", false);

    let mut note = String::new();
    let mut skipped = Vec::new();
    let active =
        scan_enabled_extensions(Some(user_dir), Some(sidecar_dir), &mut note, &mut skipped);
    let ids: Vec<_> = active
        .into_iter()
        .map(|(ext, origin)| (ext.manifest.id, origin))
        .collect();
    assert_eq!(ids, [("com.third.party".to_string(), ExtOrigin::Sidecar)]);
    assert!(skipped.is_empty(), "合法清单不应产生解析错误：{skipped:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn disabled_manifests_never_enter_real_source_assembly() {
    let root = std::env::temp_dir().join(format!(
        "dd-gui-disabled-sources-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let user_dir = root.join("user");
    let sidecar_dir = root.join("sidecar");
    write_manifest(&user_dir, "com.ddrun.bookmarks", false);
    write_manifest(&sidecar_dir, "com.ddrun.system", true);
    write_manifest(&sidecar_dir, "com.third.party", false);

    let sources = load_extension_sources_from_dirs(Lang::ZhCn, Some(user_dir), Some(sidecar_dir));
    assert!(sources
        .exts
        .iter()
        .all(|ext| !is_disabled_builtin(&ext.manifest.id)));
    assert!(sources
        .exts
        .iter()
        .any(|ext| ext.manifest.id == "com.third.party"));
    let expected_inproc = if cfg!(windows) { 6 } else { 5 };
    assert_eq!(sources.inproc_specs.len(), expected_inproc);
    assert!(sources
        .inproc_specs
        .keys()
        .all(|id| !is_disabled_builtin(id)));
    assert!(sources.skipped.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn disabled_frozen_sidecar_never_reaches_stub_loading() {
    let root = std::env::temp_dir().join(format!(
        "dd-gui-disabled-frozen-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let sidecar_dir = root.join("sidecar");
    write_manifest(&sidecar_dir, "com.ddrun.system", true);
    write_manifest(&sidecar_dir, "com.third.party", true);

    let mut note = String::new();
    let mut skipped = Vec::new();
    let active = scan_enabled_extensions(None, Some(sidecar_dir), &mut note, &mut skipped);
    let ids: Vec<_> = active.into_iter().map(|(ext, _)| ext.manifest.id).collect();
    assert_eq!(ids, ["com.third.party"]);
    std::fs::remove_dir_all(root).unwrap();
}
