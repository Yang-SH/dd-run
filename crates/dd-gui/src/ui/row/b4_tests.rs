use super::*;

/// invalid_direct_trail：失效直达行 → 副标题首段（数据层已本地化前缀）；
/// 非失效 / 非直达 / 无前缀 → None。
#[test]
fn b4_invalid_direct_trail_extracts_localized_prefix() {
    let mut item = crate::state::PanelItem {
        id: "custom:gone".into(),
        ext_id: "com.ddrun.host".into(),
        title: "缺失".into(),
        subtitle: r"路径不存在 C:\x.txt".into(),
        section: String::new(),
        icon: None,
        tags: vec!["gone".into(), "invalid".into()],
        result_category: None,
        pinyin: String::new(),
        command: dd_protocol::model::CommandRef::Invoke,
        more_commands: Vec::new(),
    };
    assert_eq!(
        invalid_direct_trail(&item).as_deref(),
        Some("路径不存在"),
        "首段 = 数据层已本地化前缀"
    );
    item.subtitle = r"Path not found: C:\x.txt".into();
    assert_eq!(
        invalid_direct_trail(&item).as_deref(),
        Some("Path not found"),
        "英文前缀含空格，不应被截断为 Path"
    );
    // 非直达行（无 custom: 前缀）→ None
    item.id = "app:4".into();
    assert_eq!(invalid_direct_trail(&item), None);
    // 直达行但无 invalid tag → None
    item.id = "custom:gone".into();
    item.tags = vec!["gone".into()];
    assert_eq!(invalid_direct_trail(&item), None);
}
