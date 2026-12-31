use super::*;

#[test]
fn n14_help_rows_include_file_navigation_keys_in_both_languages() {
    let zh = help_items(Lang::ZhCn);
    let en = help_items(Lang::EnUs);
    for key in ["Ctrl+Backspace", "Right"] {
        assert!(CONSUMED_KEYS.contains(&key), "速查页键位 {key} 未登记消费");
        let zh_item = zh
            .iter()
            .find(|item| item.title == key)
            .unwrap_or_else(|| panic!("中文速查页缺少键位 {key}"));
        let en_item = en
            .iter()
            .find(|item| item.title == key)
            .unwrap_or_else(|| panic!("英文速查页缺少键位 {key}"));
        assert!(!zh_item.subtitle.is_empty());
        assert!(!en_item.subtitle.is_empty());
        assert_ne!(
            zh_item.subtitle, en_item.subtitle,
            "键位 {key} 缺少双语说明"
        );
    }
}

#[test]
fn n14_help_rows_shape_and_consumed_keys_consistency() {
    let items = help_items(Lang::ZhCn);
    assert_eq!(items.len(), HELP_ROWS.len());
    // 一致性断言：行键位 ⊆ page_keys 消费清单口径（防键表漂移）
    for r in HELP_ROWS {
        assert!(
            CONSUMED_KEYS.contains(&r.keys),
            "速查页键位 {} 未在 page_keys 消费清单登记",
            r.keys
        );
    }
    // 条目形态：id 唯一、宿主虚拟、Invoke（dispatch 侧 help: 早退无动作）
    let mut ids: Vec<_> = items.iter().map(|i| i.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), items.len(), "id 唯一");
    assert!(items.iter().all(|i| i.ext_id == HOST_CUSTOM_EXT_ID));
    assert!(items.iter().all(|i| i.tags.is_empty()));
    assert!(items
        .iter()
        .all(|i| matches!(i.command, CommandRef::Invoke)));
    assert!(items.iter().all(|i| !i.subtitle.is_empty()));
    assert!(items.iter().all(|i| !i.section.is_empty()));
    // 分组键齐全（zh 渲染非原键名）
    assert!(items.iter().all(|i| !i.section.starts_with("help.")));
}
