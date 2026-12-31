use super::set_apps_blocklist;
use std::collections::BTreeMap;

type ExtSettings = BTreeMap<String, BTreeMap<String, String>>;

/// 回归（UI 走查 2026-12-16）：删掉屏蔽名单最后一项后 `ext_settings`
/// 必须回到空对象，不残留 `{"com.ddrun.apps":{"blocklist":""}}`；
/// 同扩展下若有其它键则只删 `blocklist`。
#[test]
fn clearing_blocklist_removes_empty_extension_entry() {
    let mut ext = ExtSettings::new();
    set_apps_blocklist(&mut ext, "");
    assert!(ext.is_empty(), "空名单不创建空扩展项");

    set_apps_blocklist(&mut ext, "卸载, update");
    assert_eq!(
        ext.get("com.ddrun.apps")
            .and_then(|m| m.get("blocklist"))
            .map(String::as_str),
        Some("卸载, update")
    );

    set_apps_blocklist(&mut ext, "");
    assert!(ext.is_empty(), "删除最后一项后整个扩展项移除");

    ext.insert(
        "com.ddrun.apps".to_string(),
        BTreeMap::from([
            ("blocklist".to_string(), "x".to_string()),
            ("other".to_string(), "keep".to_string()),
        ]),
    );
    set_apps_blocklist(&mut ext, "  ");
    assert_eq!(
        ext.get("com.ddrun.apps").cloned(),
        Some(BTreeMap::from([("other".to_string(), "keep".to_string())])),
        "只删除 blocklist，其它扩展设置保留"
    );
}

/// 移除分支与追加分支同口径：大小写不敏感匹配同一片段。
#[test]
fn remove_blocklist_fragment_is_case_insensitive() {
    let mut app = crate::test_support::make_app();
    app.draft.settings.ext_settings.clear();
    app.draft.apps_blocklist_buf = "WizTree".to_string();
    app.apps_blocklist_add();
    assert_eq!(app.apps_blocklist_fragments(), vec!["WizTree".to_string()]);
    // 重复追加大小写变体应被忽略（既有去重口径）。
    app.draft.apps_blocklist_buf = "wiztree".to_string();
    app.apps_blocklist_add();
    assert_eq!(app.apps_blocklist_fragments(), vec!["WizTree".to_string()]);

    app.apps_blocklist_remove("wiztree");
    assert!(app.apps_blocklist_fragments().is_empty());
    assert!(
        app.draft.settings.ext_settings.is_empty(),
        "移除最后一项后扩展配置键回空"
    );
}
