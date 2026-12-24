use super::*;

/// 测试专用密钥对（**非**内置占位公钥——内置钥种子已弃，任何测试都不可能
/// 用它签出 Valid；三态 Valid 腿经注入 `vk` 覆盖）。
fn test_signing_key() -> SigningKey {
    // 固定 32 字节种子：测试可复现，与发行方钥无关
    SigningKey::from_bytes(&[7u8; 32])
}

fn write_fixtures(dir: &Path) -> (PathBuf, PathBuf, Vec<u8>, Vec<u8>) {
    std::fs::create_dir_all(dir).expect("创建临时目录");
    let manifest = dir.join("com.example.x.json");
    let exe = dir.join("x.exe");
    let m_bytes = br#"{"schema_version":"1.0","id":"com.example.x"}"#.to_vec();
    let x_bytes = b"MZ fake exe bytes".to_vec();
    std::fs::write(&manifest, &m_bytes).expect("写清单");
    std::fs::write(&exe, &x_bytes).expect("写 exe");
    (manifest, exe, m_bytes, x_bytes)
}

fn make_ext(dir: &Path) -> LoadedExtension {
    use crate::manifest::{Entry, Manifest};
    use std::collections::BTreeMap;
    let manifest = dir.join("com.example.x.json");
    let exe = dir.join("x.exe");
    LoadedExtension {
        manifest: Manifest {
            schema_version: "1.0".to_string(),
            id: "com.example.x".to_string(),
            name: "Test".to_string(),
            version: "0.1.0".to_string(),
            description: String::new(),
            author: String::new(),
            license: String::new(),
            homepage: String::new(),
            icon: None,
            entry: Entry {
                command: "${EXT_DIR}/x.exe".to_string(),
                args: Vec::new(),
                env: BTreeMap::new(),
                cwd: None,
            },
            frozen: false,
            capabilities: Vec::new(),
            platforms: None,
            min_host_version: None,
        },
        path: manifest,
        dir: dir.to_path_buf(),
        command: exe,
        cwd: dir.to_path_buf(),
    }
}

#[test]
fn built_in_key_parses() {
    // 内置发行方公钥必须可解析（轮换时防手误）
    assert!(built_in_verifying_key().is_some(), "内置公钥常量应可解析");
}

#[test]
fn no_sig_file_is_absent() {
    let dir = std::env::temp_dir().join(format!("dd-sig-{}", std::process::id()));
    let (manifest, _, _, _) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let _ = manifest;
    let vk = test_signing_key().verifying_key();
    assert_eq!(check_signature(&ext, &vk), SigCheck::Absent);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sig_directory_is_invalid_not_absent() {
    let dir = std::env::temp_dir().join(format!("dd-sig-dir-{}", std::process::id()));
    let (_, _, _, _) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    std::fs::create_dir(sig_path_for(&ext.path)).expect("创建 .sig 目录");
    let vk = test_signing_key().verifying_key();
    assert!(
        matches!(check_signature(&ext, &vk), SigCheck::Invalid(_)),
        ".sig 为目录必须判 Invalid，不得回落 Absent"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn sig_symlink_is_invalid_not_absent() {
    use std::os::unix::fs::symlink;

    let dir = std::env::temp_dir().join(format!("dd-sig-link-{}", std::process::id()));
    let (_, _, _, _) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let target = dir.join("keep.sig");
    std::fs::write(&target, b"keep").expect("写签名目标");
    symlink(&target, sig_path_for(&ext.path)).expect("创建 .sig symlink");
    let vk = test_signing_key().verifying_key();
    assert!(
        matches!(check_signature(&ext, &vk), SigCheck::Invalid(_)),
        ".sig symlink 必须判 Invalid，不得跟随"
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn valid_sig_verifies() {
    let dir = std::env::temp_dir().join(format!("dd-sig-v-{}", std::process::id()));
    let (_, _, m, x) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let sk = test_signing_key();
    let m_hex = crate::trust::sha256_bytes(&m).expect("清单哈希");
    let x_hex = crate::trust::sha256_bytes(&x).expect("exe 哈希");
    let sig_path = sig_path_for(&ext.path);
    let body = format!(
        "untrusted comment: dd-run extension signature v1\n{}\ntrusted comment: manifest={m_hex} exe={x_hex}\n",
        encode_base64(&sk.sign(&bundle_message(&m_hex, &x_hex)).to_bytes())
    );
    std::fs::write(&sig_path, body).expect("写 .sig");
    let vk = sk.verifying_key();
    assert_eq!(check_signature(&ext, &vk), SigCheck::Valid);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tampered_manifest_fails() {
    let dir = std::env::temp_dir().join(format!("dd-sig-t-{}", std::process::id()));
    let (_, _, m, x) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let sk = test_signing_key();
    let m_hex = crate::trust::sha256_bytes(&m).expect("清单哈希");
    let x_hex = crate::trust::sha256_bytes(&x).expect("exe 哈希");
    let sig_path = sig_path_for(&ext.path);
    let body = format!(
        "untrusted comment: dd-run extension signature v1\n{}\ntrusted comment: manifest={m_hex} exe={x_hex}\n",
        encode_base64(&sk.sign(&bundle_message(&m_hex, &x_hex)).to_bytes())
    );
    std::fs::write(&sig_path, body).expect("写 .sig");
    // 篡改清单一字节（验收判据 2：fail-closed）
    std::fs::write(
        &ext.path,
        b"{\"schema_version\":\"1.0\",\"id\":\"com.example.y\"}",
    )
    .expect("篡改清单");
    let vk = sk.verifying_key();
    assert!(
        matches!(check_signature(&ext, &vk), SigCheck::Invalid(_)),
        "篡改一字节应判 Invalid"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wrong_key_fails() {
    let dir = std::env::temp_dir().join(format!("dd-sig-w-{}", std::process::id()));
    let (_, _, m, x) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let sk = test_signing_key();
    let m_hex = crate::trust::sha256_bytes(&m).expect("清单哈希");
    let x_hex = crate::trust::sha256_bytes(&x).expect("exe 哈希");
    let sig_path = sig_path_for(&ext.path);
    let body = format!(
        "untrusted comment: dd-run extension signature v1\n{}\ntrusted comment: manifest={m_hex} exe={x_hex}\n",
        encode_base64(&sk.sign(&bundle_message(&m_hex, &x_hex)).to_bytes())
    );
    std::fs::write(&sig_path, body).expect("写 .sig");
    // 用另一把钥匙验
    let vk = SigningKey::from_bytes(&[9u8; 32]).verifying_key();
    assert!(
        matches!(check_signature(&ext, &vk), SigCheck::Invalid(_)),
        "错误公钥应判 Invalid"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn malformed_sig_fails() {
    let dir = std::env::temp_dir().join(format!("dd-sig-m-{}", std::process::id()));
    let (_, _, _, _) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    std::fs::write(sig_path_for(&ext.path), "garbage").expect("写坏 .sig");
    let vk = test_signing_key().verifying_key();
    assert!(
        matches!(check_signature(&ext, &vk), SigCheck::Invalid(_)),
        "坏格式 .sig 应判 Invalid（fail-closed）"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 批次二：sign_ext → parse_sig / check_signature 严格互逆
/// （签发与验签共用同一格式来源；换钥验签必须失败）。
#[test]
fn sign_ext_roundtrips_through_check_signature() {
    let dir = std::env::temp_dir().join(format!("dd-sig-r-{}", std::process::id()));
    let (_, _, _, _) = write_fixtures(&dir);
    let ext = make_ext(&dir);
    let sk = test_signing_key();
    let text = sign_ext(&ext.path, &ext.command, &sk).expect("签发");
    std::fs::write(sig_path_for(&ext.path), text).expect("写 .sig");
    assert_eq!(check_signature(&ext, &sk.verifying_key()), SigCheck::Valid);
    let other = SigningKey::from_bytes(&[11u8; 32]);
    assert!(matches!(
        check_signature(&ext, &other.verifying_key()),
        SigCheck::Invalid(_)
    ));
    let _ = std::fs::remove_dir_all(&dir);
}
