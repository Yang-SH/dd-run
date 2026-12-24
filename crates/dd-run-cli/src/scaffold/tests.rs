use super::*;

#[test]
fn id_validation_accepts_reverse_dns_and_rejects_bad_shapes() {
    assert!(validate_ext_id("com.example.hello").is_ok());
    assert!(validate_ext_id("io.github.someone.my-ext").is_ok());
    assert!(validate_ext_id("hello").is_err(), "单段非反向域名");
    assert!(validate_ext_id("com..hello").is_err(), "空段");
    assert!(validate_ext_id("com.Hello").is_err(), "大写");
    assert!(validate_ext_id("com.1hello").is_err(), "段不以字母开头");
    assert!(validate_ext_id("com.ex ample").is_err(), "空格");
}

/// 生成物经 dd_host 真实扫描器加载——"清单合法"由权威校验器判定，
/// 不靠脚手架自证（§5.4 验收的自动化部分）。
#[test]
fn generated_manifest_loads_via_real_scanner() {
    let tmp = std::env::temp_dir().join(format!("dd-run-scaffold-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let dir = ext_new("com.example.scaffold", &tmp).unwrap();
    let opts = dd_host::manifest::ScanOptions {
        platform: "windows".into(),
        host_version: "0.2.1".into(),
        home: std::path::PathBuf::new(),
    };
    let outcome = dd_host::manifest::scan_dir(&dir, &opts);
    assert!(
        outcome.dir_error.is_none(),
        "目录错误：{:?}",
        outcome.dir_error
    );
    assert!(
        outcome.skipped.is_empty(),
        "生成清单不应被扫描器跳过：{:?}",
        outcome.skipped
    );
    assert_eq!(outcome.loaded.len(), 1, "应恰好加载 1 个扩展");
    let ext = &outcome.loaded[0];
    assert_eq!(ext.manifest.id, "com.example.scaffold");
    assert_eq!(ext.manifest.entry.command, "${EXT_DIR}/start");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// 覆盖保护：已有同名清单时拒绝生成。
#[test]
fn refuses_to_overwrite_existing_files() {
    let tmp = std::env::temp_dir().join(format!("dd-run-scaffold-test2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("com.example.x.json"), b"{}").unwrap();
    let err = ext_new("com.example.x", &tmp).unwrap_err();
    assert!(err.contains("已存在"), "应拒绝覆盖：{err}");
    let _ = std::fs::remove_dir_all(&tmp);
}
