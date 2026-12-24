use super::*;

/// 1×1 最小合法 PNG（RGBA 黑色不透明），python zlib/struct 生成。
/// 注意：IDAT 解压后必须含完整扫描线（1 filter 字节 + 4 RGBA 字节 = 5 字节）。
const PNG_1PX: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60, 0x60, 0x60, 0xf8,
    0x0f, 0x00, 0x01, 0x04, 0x01, 0x00, 0x5f, 0xe5, 0xc3, 0x4b, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn png_magic_check() {
    assert!(is_png(PNG_1PX));
    assert!(!is_png(b"not a png"), "非 PNG 内容 → 视为未命中（自愈）");
    assert!(!is_png(&[]), "空文件 → 未命中");
    assert!(!is_png(&PNG_1PX[..7]), "不足 8 字节 → 未命中");
}

#[test]
fn cache_key_is_stable_and_filename_safe() {
    let a = cache_key("ext:rs");
    assert_eq!(a, cache_key("ext:rs"), "同键同值（跨运行稳定）");
    assert_ne!(a, cache_key("ext:ts"), "不同键不同值");
    assert_eq!(a.len(), 16);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn cache_file_name_layout() {
    let n = cache_file_name("file", "ext:rs", 32);
    assert!(n.starts_with("file-"), "{n}");
    assert!(n.ends_with("-32.png"), "{n}");
    assert_eq!(
        n,
        format!("file-{}-32.png", cache_key("ext:rs")),
        "命名 = prefix-hash-size.png"
    );
}

#[test]
fn store_png_rejects_non_png_and_is_idempotent() {
    let dir = std::env::temp_dir().join("dd-run-shellicon-test");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        store_png(&dir, "file", "k", 32, b"garbage").is_none(),
        "非 PNG 不落盘"
    );
    let p = store_png(&dir, "file", "k", 32, PNG_1PX).expect("合法 PNG 落盘");
    assert!(p.is_file());
    assert_eq!(
        cached_png(&dir, "file", "k", 32).as_deref(),
        Some(p.as_path()),
        "命中缓存返回同一路径"
    );
    // 自愈：内容被破坏后视为未命中
    std::fs::write(&p, b"broken").expect("写坏缓存");
    assert!(
        cached_png(&dir, "file", "k", 32).is_none(),
        "非法内容 → 未命中"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn icon_lookup_uses_generic_folder_only_for_dir_key() {
    assert_eq!(
        icon_lookup(FILE_ICON_KEY_DIR),
        IconLookup::GenericFolder,
        "dir 键全目录共用一张图 → 必须走属性口径，否则专用图标串位"
    );
    for key in ["ext:txt", "noext", "path:c:\\a\\b.exe"] {
        assert_eq!(
            icon_lookup(key),
            IconLookup::RealPath,
            "{key} 要按真实路径取自身图标"
        );
    }
}

#[test]
fn cache_sub_carries_format_version() {
    // 口径一变（本次：补 COM 初始化）就必须升版本位——旧目录里的坏图键空间不变，
    // 不换目录会永久命中。改这个常量时请同步 docs/search-file.md §10。
    assert_eq!(FILE_ICON_CACHE_SUB, "file-icons-v2");
    assert!(
        !FILE_ICON_CACHE_SUB.starts_with("apps"),
        "不得与 apps 图标缓存目录混用"
    );
}

#[cfg(windows)]
#[test]
fn ensure_com_is_idempotent_on_a_thread() {
    // 第二次 CoInitializeEx 返回 S_FALSE，不 panic、不改套间。
    ensure_com();
    ensure_com();
    assert_eq!(icon_lookup(FILE_ICON_KEY_DIR), IconLookup::GenericFolder);
}
