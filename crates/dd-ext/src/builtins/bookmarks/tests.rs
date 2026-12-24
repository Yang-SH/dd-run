use super::*;

/// N3：Chrome 真实结构样例——三根（书签栏/其他/移动设备）、嵌套文件夹、
/// url 节点；扁平化顺序 = 根序 + 深度优先，folder 路径 = `浏览器/根/子文件夹`。
#[test]
fn n3_parse_chrome_fixture_flattens_folders() {
    let json = r#"{
        "roots": {
            "bookmark_bar": {
                "children": [
                    {"type": "url", "name": "GitHub", "url": "https://github.com"},
                    {"type": "folder", "name": "开发", "children": [
                        {"type": "url", "name": "Rust", "url": "https://rust-lang.org"},
                        {"type": "url", "name": "docs.rs", "url": "https://docs.rs"}
                    ]},
                    {"type": "url", "name": "  带空格名  ", "url": "https://example.com"}
                ],
                "name": "书签栏", "type": "folder"
            },
            "other": {"children": [], "name": "其他书签", "type": "folder"},
            "synced": {"children": [
                {"type": "url", "name": "手机收藏", "url": "https://m.example.com"}
            ], "name": "移动设备书签", "type": "folder"}
        },
        "version": 1
    }"#;
    let out = parse_bookmarks_json(json, "Chrome").expect("合法结构应解析成功");
    assert_eq!(out.len(), 5);
    assert_eq!(out[0].title, "GitHub");
    assert_eq!(out[0].folder, "Chrome/书签栏");
    assert_eq!(out[1].title, "Rust");
    assert_eq!(out[1].folder, "Chrome/书签栏/开发");
    assert_eq!(out[2].title, "docs.rs");
    assert_eq!(out[2].folder, "Chrome/书签栏/开发");
    assert_eq!(out[3].title, "带空格名", "标题 trim");
    assert_eq!(out[4].title, "手机收藏");
    assert_eq!(out[4].folder, "Chrome/移动设备书签");
}

/// N3：损坏 / 非法结构回落 None（调用方跳过该文件，不挂起不 panic）；
/// 缺 url 字段的节点跳过、未知 type 跳过（向前兼容）。
#[test]
fn n3_parse_corrupt_and_unknown_nodes_are_tolerated() {
    assert!(parse_bookmarks_json("not json", "Chrome").is_none());
    assert!(parse_bookmarks_json("{}", "Chrome").is_none(), "缺 roots");
    assert!(
        parse_bookmarks_json(r#"{"roots": "x"}"#, "Chrome").is_none(),
        "roots 非对象"
    );
    let weird = r#"{"roots": {
        "bookmark_bar": {"children": [
            {"type": "url", "name": "缺url"},
            {"type": "weird", "name": "未知类型"},
            {"type": "url", "name": "正常", "url": "https://ok"},
            {"type": "url", "name": "", "url": "https://empty-title"}
        ]},
        "other": {"children": [], "type": "folder"},
        "synced": {"children": [], "type": "folder"}
    }}"#;
    let out = parse_bookmarks_json(weird, "Edge").expect("结构合法应成功");
    assert_eq!(out.len(), 1, "缺 url / 空 title / 未知 type 均跳过");
    assert_eq!(out[0].title, "正常");
    assert_eq!(out[0].folder, "Edge/书签栏");
}

/// N3：条目上限——超过 [`MAX_ENTRIES`] 截断且解析不挂起（cap 语义在
/// 解析层收口，顶层构建与 invoke 共用同一快照）。
#[test]
fn n3_parse_truncates_at_cap() {
    let children: Vec<String> = (0..MAX_ENTRIES + 500)
        .map(|i| format!(r#"{{"type": "url", "name": "b{i}", "url": "https://x/{i}"}}"#))
        .collect();
    let json = format!(
        r#"{{"roots": {{"bookmark_bar": {{"children": [{}], "type": "folder"}},
        "other": {{"children": [], "type": "folder"}}, "synced": {{"children": [], "type": "folder"}}}}}}"#,
        children.join(",")
    );
    let out = parse_bookmarks_json(&json, "Chrome").expect("应解析成功");
    assert_eq!(out.len(), MAX_ENTRIES, "恰在 cap 截断");
    assert_eq!(out[MAX_ENTRIES - 1].title, format!("b{}", MAX_ENTRIES - 1));
}
