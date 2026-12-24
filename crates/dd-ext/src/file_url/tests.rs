use super::{path_to_file_url, percent_decode};

fn decoded_str(encoded: &str) -> String {
    String::from_utf8(percent_decode(encoded.as_bytes())).expect("编解码应还原合法 UTF-8")
}

/// 共享双向往返用例：编码侧 `path_to_file_url` → 解码侧 `percent_decode`
/// 必须无损还原（含空格/中文/`%`/`#`），本地路径与 UNC 均覆盖。
#[test]
fn path_to_file_url_and_percent_decode_roundtrip() {
    for (path, expect_path) in [
        (r"C:\proj\src\main.rs", "C:/proj/src/main.rs"),
        (
            r"C:\my files\报告 100% #1.txt",
            "C:/my files/报告 100% #1.txt",
        ),
    ] {
        let url = path_to_file_url(path);
        let encoded = url.strip_prefix("file:///").expect("常规路径应带三斜杠");
        assert_eq!(decoded_str(encoded), expect_path, "往返还原：{url}");
    }

    let url = path_to_file_url(r"\\server\share\dir\报告 1%.txt");
    let encoded = url
        .strip_prefix("file://server/")
        .expect("UNC 应走 host authority");
    assert_eq!(
        decoded_str(encoded),
        "share/dir/报告 1%.txt",
        "UNC 往返还原"
    );
}

/// 编码口径：保留 unreserved + `/` + `:`，空格/`%`/`#`/中文一律大写 `%XX`。
#[test]
fn path_to_file_url_encodes_reserved_and_non_ascii() {
    assert_eq!(
        path_to_file_url(r"C:\my files\报告 100% #1.txt"),
        "file:///C:/my%20files/%E6%8A%A5%E5%91%8A%20100%25%20%231.txt"
    );
    assert_eq!(
        path_to_file_url(r"C:\a-b_c.d~e\f.txt"),
        "file:///C:/a-b_c.d~e/f.txt"
    );
}

/// 解码按字节处理 UTF-8，非法/不完整转义按字面保留，不 panic。
#[test]
fn percent_decode_handles_utf8_and_invalid_escapes() {
    assert_eq!(decoded_str("%E4%BD%A0%E5%A5%BD%20%25"), "你好 %");
    assert_eq!(decoded_str("%ZZ%2%"), "%ZZ%2%");
    assert_eq!(decoded_str("%e4%bd%a0"), "你", "十六进制大小写不敏感");
}
