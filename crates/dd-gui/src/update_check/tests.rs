use super::*;

/// 2026-12-03 真机回归锚：检查/下载的 curl 子进程统一经本构造器创建
/// （Windows 已带 CREATE_NO_WINDOW，不弹控制台、不抢面板焦点）。
#[test]
fn curl_command_targets_system_curl() {
    assert_eq!(
        curl_command().get_program().to_string_lossy(),
        "curl",
        "必须使用系统 curl"
    );
}

#[test]
fn parse_tag_name_extracts_field() {
    assert_eq!(
        parse_tag_name(r#"{"tag_name":"v0.3.0","name":"x"}"#).as_deref(),
        Some("v0.3.0")
    );
    assert_eq!(parse_tag_name(r#"{"name":"x"}"#), None, "缺 tag_name");
    assert_eq!(parse_tag_name("not json"), None, "非法 JSON");
    assert_eq!(parse_tag_name(r#"{"tag_name":123}"#), None, "类型损坏");
}

#[test]
fn classify_compares_triples_and_ignores_prerelease_suffix() {
    assert_eq!(
        classify("0.2.1", "v0.2.2"),
        UpdateStatus::Available {
            version: "0.2.2".into()
        }
    );
    assert_eq!(classify("0.2.1", "v0.2.1"), UpdateStatus::UpToDate);
    assert_eq!(classify("0.3.0", "v0.2.9"), UpdateStatus::UpToDate);
    assert_eq!(
        classify("0.2.1", "v1.0.0"),
        UpdateStatus::Available {
            version: "1.0.0".into()
        },
        "远端主版本更高 → Available"
    );
    assert_eq!(
        classify("0.2.1", "v0.3.0-beta"),
        UpdateStatus::Available {
            version: "0.3.0-beta".into()
        },
        "比较忽略预发布后缀（0.3.0-beta > 0.2.1）；展示保留完整 tag（近似记档）"
    );
    assert!(
        matches!(classify("0.2.1", "weird"), UpdateStatus::Failed(_)),
        "远端版本号无法解析 → Failed"
    );
}

#[test]
fn normalize_strips_leading_v() {
    assert_eq!(normalize_tag("v0.2.2"), "0.2.2");
    assert_eq!(normalize_tag("0.2.2"), "0.2.2");
    assert_eq!(normalize_tag("V1.0"), "1.0");
}

// ── O17：SHA-256 与 SHA256SUMS 校验 ──────────────────────────────────────

#[test]
fn sha256_nist_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "NIST 空串向量"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "NIST \"abc\" 向量"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        "NIST 56 字节向量（跨块填充边界）"
    );
}

#[test]
fn sha256_nist_million_a() {
    let data = vec![b'a'; 1_000_000];
    assert_eq!(
        sha256_hex(&data),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        "NIST 百万 a 向量（多块累加）"
    );
}

#[test]
fn asset_urls_match_release_chain() {
    let v = "0.3.0";
    assert_eq!(portable_zip_asset(v), "dd-run-0.3.0-portable.zip");
    assert_eq!(
        release_asset_url(&portable_zip_asset(v)),
        format!("{RELEASES_DOWNLOAD_BASE}/dd-run-0.3.0-portable.zip")
    );
    assert_eq!(
        release_asset_url(SHA256SUMS_ASSET),
        format!("{RELEASES_DOWNLOAD_BASE}/SHA256SUMS.txt")
    );
}

#[test]
fn parse_sums_handles_sha256sum_forms() {
    let zip = "dd-run-0.3.0-portable.zip";
    let hex = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    // 两空格 + CRLF + 二进制星号 + 大写哈希行 + 垃圾行混合
    let text = format!("{hex}  {zip}\r\n{hex}  other.zip\r\n{hex} *{zip}\r\njunk\r\nshort");
    assert_eq!(
        parse_sums(&text, zip).as_deref(),
        Some(hex),
        "标准两空格行优先命中"
    );
    assert_eq!(parse_sums(&text, "other.zip").as_deref(), Some(hex));
    assert_eq!(parse_sums(&text, "missing.zip"), None, "缺行 → None");
    assert_eq!(parse_sums("junk", zip), None, "非数据行跳过");
}

#[test]
fn verify_sums_ok_mismatch_and_missing() {
    let zip = "dd-run-0.3.0-portable.zip";
    let hex = sha256_hex(b"abc");
    let sums = format!("{hex}  {zip}\n");
    assert_eq!(verify_zip_bytes(&sums, zip, b"abc"), Ok(()), "一致 → Ok");
    assert!(
        verify_zip_bytes(&sums, zip, b"abd").is_err(),
        "篡改字节 → 哈希不匹配"
    );
    assert!(
        verify_zip_bytes(&sums, "other.zip", b"abc").is_err(),
        "SUMS 缺行 → 失败"
    );
    assert!(
        verify_sums(&sums, zip, &"ABCD".repeat(16)).is_err(),
        "哈希不等 → 失败"
    );
}
