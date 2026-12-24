use super::path_back;

/// 段删除 / 尾分隔符 / 根边界（盘符 + UNC）/ 自由文本四类边界。
#[test]
fn n12_path_back_segments_and_boundaries() {
    assert_eq!(path_back(r"C:\a\b"), r"C:\a\");
    assert_eq!(path_back(r"C:\a"), r"C:\");
    assert_eq!(path_back(r"C:\a\"), r"C:\", "尾分隔符先剥再删段");
    assert_eq!(path_back(r"C:\"), "", "盘符根 → 清空");
    assert_eq!(path_back("C:"), "", "盘符 → 清空");
    assert_eq!(path_back(""), "", "空 → 原样");
    assert_eq!(path_back("abc"), "", "无分隔符（自由文本）→ 清空");
    assert_eq!(path_back(r"\\srv\share\d"), r"\\srv\share\");
    assert_eq!(path_back(r"\\srv\share"), "", "UNC share 根 → 清空");
}
