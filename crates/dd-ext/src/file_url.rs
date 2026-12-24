//! `file://` URL 编解码跨 crate 契约（2026-12-24 1-B：编码与解码收敛到同一模块）。
//!
//! 编码侧：`dd-ext-search` 打开文件结果时调用 [`path_to_file_url`]；
//! 解码侧：宿主 `dd-gui/platform/paths.rs::file_url_candidates` 用 [`percent_decode`]
//! 还原路径。两侧规则必须一致：路径段经 [`percent_encode_path`] 编码时保留
//! `A-Za-z0-9-._~` 与 `/`、`:`，其余字节一律 `%XX`；解码按字节处理，避免拆分
//! UTF-8 多字节序列，非法/不完整转义按字面保留。
//!
//! 宿主对第三方扩展传来的 `file://` URL 仍走 `platform/paths.rs` 的宽容候选解析
//! （literal → 去 query/fragment → decode 兜底），与这里的编解码契约正交。

/// `file://` URL 路径段的极简 RFC 3986 编码（零新依赖）。保留 unreserved
/// （`A-Za-z0-9-._~`）+ `/`（路径分隔）+ `:`（盘符冒号），其余字节
/// （空格/`%`/`#`/`?`/控制/非 ASCII UTF-8 序列）一律 `%XX`。
fn percent_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 最小 `%XX` → byte 解码（**按字节处理**，避免把 UTF-8 多字节序列拆成多个
/// Latin-1 codepoint）。非法/不完整转义按字面保留。
pub fn percent_decode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_byte(bytes[i + 1]), hex_byte(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_byte(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 本地路径 → `file://` URL（v3.3 P2 §9.6 缺陷 3：支持 UNC）。
///
/// - UNC（`\\server\share\x`）→ `file://server/share/x`——authority 承载主机名，
///   宿主据此还原成 `\\server\share\x`（此前拼成 `file:////server/…`，被解析成
///   根相对路径而必然打不开）；
/// - 常规路径 → `file:///<path>`（`\` → `/`），路径段经 [`percent_encode_path`]
///   编码（F11/P6.2，2026-10-10）：空格/`%`/`#`/中文等非 unreserved 字节一律
///   `%XX`——宿主 `file_url_candidates` 的 literal→decode 双候选链可无损还原
///   （字面候选不存在时落 decode 候选），修复含 `%`/`#`/中文文件名直拼 URL
///   被按 URL 语义误解析的缺陷（§9.6 缺陷 1 关闭）。
/// - host 段保持原样（主机名不含保留字符）。
pub fn path_to_file_url(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\") {
        if let Some((host, tail)) = rest.split_once('\\') {
            if !host.is_empty() && !tail.is_empty() {
                return format!(
                    "file://{host}/{}",
                    percent_encode_path(&tail.replace('\\', "/"))
                );
            }
        }
    }
    format!("file:///{}", percent_encode_path(&path.replace('\\', "/")))
}

#[cfg(test)]
mod tests {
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
}
