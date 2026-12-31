use super::*;
use crate::test_support::make_app;
use dd_protocol::model::{CommandItem, CommandRef};

fn ext_items(id: &str, titles: &[&str]) -> ExtItems {
    ExtItems::Stub {
        id: id.to_string(),
        name: id.to_string(),
        items: titles
            .iter()
            .map(|t| CommandItem {
                id: format!("{id}.{t}"),
                title: (*t).to_string(),
                subtitle: None,
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            })
            .collect(),
    }
}

fn arrival(id: &str, titles: &[&str]) -> ExtArrival {
    ExtArrival {
        item: ext_items(id, titles),
        proc: None,
    }
}

fn empty_meta() -> AggregateMeta {
    AggregateMeta {
        exts: vec![],
        trust: HashMap::new(),
        ledger_state: dd_host::trust::LedgerState::Ok,
        skipped: vec![],
        inproc_specs: HashMap::new(),
    }
}

#[test]
fn apps_blocklist_from_settings_maps_only_apps_blocklist() {
    type ExtSettings =
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>;
    let empty = ExtSettings::new();
    assert_eq!(apps_blocklist_from_settings(&empty), None);

    let mut other_ext = ExtSettings::new();
    other_ext.insert(
        "com.ddrun.websearch".to_string(),
        [("blocklist".to_string(), "wiztree".to_string())]
            .into_iter()
            .collect(),
    );
    assert_eq!(apps_blocklist_from_settings(&other_ext), None);

    let mut apps_without_blocklist = ExtSettings::new();
    apps_without_blocklist.insert(
        "com.ddrun.apps".to_string(),
        [("other".to_string(), "x".to_string())]
            .into_iter()
            .collect(),
    );
    assert_eq!(apps_blocklist_from_settings(&apps_without_blocklist), None);

    let mut configured = ExtSettings::new();
    configured.insert(
        "com.ddrun.apps".to_string(),
        [("blocklist".to_string(), "WizTree, Helper".to_string())]
            .into_iter()
            .collect(),
    );
    assert_eq!(
        apps_blocklist_from_settings(&configured),
        Some("WizTree, Helper".to_string())
    );

    // 清空后写回空串/移除键：扩展侧按空名单零过滤。
    let mut cleared = ExtSettings::new();
    cleared.insert(
        "com.ddrun.apps".to_string(),
        [("blocklist".to_string(), String::new())]
            .into_iter()
            .collect(),
    );
    assert_eq!(apps_blocklist_from_settings(&cleared), Some(String::new()));
}

#[test]
fn finish_aggregation_preserves_existing_started_at() {
    let mut app = make_app();
    let started = Instant::now() - std::time::Duration::from_secs(5);
    app.pool.aggregation_started_at = Some(started);

    app.finish_aggregation(1);

    assert_eq!(
        app.pool.aggregation_started_at,
        Some(started),
        "完成阶段不得把发起时刻改写为完成时刻"
    );
}

#[test]
fn finish_aggregation_fills_missing_started_at() {
    let mut app = make_app();
    app.pool.aggregation_started_at = None;
    let before = Instant::now();

    app.finish_aggregation(1);

    let started = app
        .pool
        .aggregation_started_at
        .expect("首次聚合缺少发起时刻时应补写");
    assert!(started >= before && started <= Instant::now());
}

#[test]
fn finish_aggregation_records_completion_time() {
    let mut app = make_app();
    let before = Instant::now();

    app.finish_aggregation(1);

    let completed = app
        .pool
        .aggregation_completed_at
        .expect("聚合完成时应记录完成时刻");
    assert!(completed >= before && completed <= Instant::now());
}

#[test]
fn apply_aggregate_full_records_completion_time() {
    let mut app = make_app();
    let before = Instant::now();
    let AggregateEvent::Full(payload) = AggregateEvent::full_fixture(Vec::new()) else {
        panic!("full_fixture 必须构造 Full 事件");
    };

    app.apply_aggregate_full(payload);

    let completed = app
        .pool
        .aggregation_completed_at
        .expect("整包聚合完成时应记录完成时刻");
    assert!(completed >= before && completed <= Instant::now());
}

/// 2026-12-08：Meta 是扫描原样（注入发生在其后）——落地 `pool.exts` 后
/// 必须补注入索引范围，否则 warm 复热拿不到 `DD_EXT_CFG_INDEX_*`。
#[test]
fn aggregate_meta_keeps_index_scope_injected() {
    let mut app = make_app();
    app.draft.settings.index_scope = crate::settings::IndexScope::Custom;
    app.draft.settings.index_roots = vec!["C:\\Work".to_string()];

    let mut meta = empty_meta();
    meta.exts.push(crate::test_support::dying_ext(
        super::super::FILE_SEARCH_EXT_ID,
    ));
    app.apply_aggregate_meta(meta);

    let env = &app.pool.exts[0].manifest.entry.env;
    assert_eq!(
        env.get("DD_EXT_CFG_INDEX_SCOPE").map(String::as_str),
        Some("custom"),
        "Meta 覆盖后仍带范围"
    );
    assert_eq!(
        env.get("DD_EXT_CFG_INDEX_ROOTS").map(String::as_str),
        Some("C:\\Work")
    );
}

/// `inject_filesearch_index_on_pool` 是 Meta / Full / 运行期收口的公共入口：
/// 只改池内快照，不碰持久化 `ext_settings`，非 Custom 档 roots 置空。
#[test]
fn inject_index_scope_updates_pool_snapshot_only() {
    let mut app = make_app();
    app.draft.settings.index_scope = crate::settings::IndexScope::Home;
    app.draft.settings.index_roots = vec!["C:\\Stale".to_string()];
    app.pool.exts.push(crate::test_support::dying_ext(
        super::super::FILE_SEARCH_EXT_ID,
    ));

    app.inject_filesearch_index_on_pool();

    let env = &app.pool.exts[0].manifest.entry.env;
    assert_eq!(
        env.get("DD_EXT_CFG_INDEX_SCOPE").map(String::as_str),
        Some("home")
    );
    assert_eq!(
        env.get("DD_EXT_CFG_INDEX_ROOTS").map(String::as_str),
        Some(""),
        "非 Custom 档不得下发旧自定义根"
    );
    assert!(
        app.draft.settings.ext_settings.is_empty(),
        "池快照注入不写回持久化配置"
    );
    // 2026-12-25：文件搜索并入 in-process 后，Everything 开关与 `DD_EXT_CFG_*`
    // 改走扩展侧内存覆盖表（`apply_filesearch_host_config`），不再写
    // `entry.env`（进程环境对 in-process 无效）。
    assert!(
        !env.contains_key("DDRUN_DISABLE_EVERYTHING"),
        "in-process 后 entry.env 不再承载 Everything 开关"
    );
}

/// C2 验收口径（结构化）：快扩展到达即进列表——聚合未完成（aggregating
/// 仍真、Done 未到）时 Root 列表已有可交互项；Done 后列表含全部扩展项。
#[test]
fn streaming_first_arrival_renders_before_done() {
    let mut app = make_app();
    app.pool.aggregate_rx = None; // 直接驱动事件方法（不走通道）
    app.pool.aggregating = true;

    app.apply_aggregate_meta(empty_meta());
    assert!(app.pool.aggregating, "Meta 段不结束加载态");
    assert!(
        app.view.stack.root().list.visible_count() == 0,
        "零项期列表为空（绘制层展示加载骨架）"
    );

    app.apply_aggregate_ext(arrival("fast", &["A1"]));
    assert!(
        app.view.stack.root().list.visible_count() > 0,
        "首个结果到达即重建列表（不等慢扩展/Done）"
    );
    assert!(
        app.pool.aggregating,
        "Done 前加载态保持（fallback 门禁语义不变）"
    );

    app.apply_aggregate_ext(arrival("slow", &["B1", "B2"]));
    let n = app.view.stack.root().list.visible_count();
    assert_eq!(n, 3, "后续到达并入（全量重算 flatten），实际 {n}");

    app.finish_aggregation(42);
    assert!(!app.pool.aggregating, "Done 停加载态");
    assert!(
        app.pool.arrived.is_empty(),
        "Done 后释放已到达集（防双份内存）"
    );
    assert_eq!(
        app.view.stack.root().list.visible_count(),
        3,
        "列表保持全量"
    );
}

/// C2 验收口径：慢扩展到达后列表**增量追加而非重排**——已选中项按
/// (ext_id, id) 身份恢复，选中不跳。
#[test]
fn streaming_arrival_preserves_selection_by_identity() {
    let mut app = make_app();
    app.pool.aggregate_rx = None;
    app.apply_aggregate_meta(empty_meta());
    app.apply_aggregate_ext(arrival("fast", &["A1", "A2", "A3"]));
    let root = app.view.stack.root_mut();
    root.list.move_down();
    root.list.move_down(); // 选中 A3（可见序 2）
    let selected_before = app
        .view
        .stack
        .root()
        .list
        .selected_item()
        .map(|it| (it.ext_id.clone(), it.id.clone()))
        .expect("已有选中");
    assert_eq!(selected_before.1, "fast.A3");

    // 慢扩展到达：即使其项排到前面，选中身份不丢
    app.apply_aggregate_ext(arrival("slow", &["B1"]));
    let selected_after = app
        .view
        .stack
        .root()
        .list
        .selected_item()
        .map(|it| (it.ext_id.clone(), it.id.clone()));
    assert_eq!(
        selected_after,
        Some(selected_before),
        "增量到达后选中项按身份恢复（不跳）"
    );
}

/// 2026-12-10 真机反馈：唤起面板时列表先只剩「计算器」（最早完成的扩展）、
/// 高亮跟着跳过去，再被整表替换回「打开终端」。
/// 刷新轮（列表已有上一轮完整内容）必须攒到 `Done` 再换表——中途到达不动
/// 屏幕，且选中按身份保留。
#[test]
fn refresh_round_coalesces_until_done() {
    let mut app = make_app();
    app.pool.aggregate_rx = None;
    app.pool.aggregating = true;
    app.apply_aggregate_meta(empty_meta());
    // 上一轮的完整内容：1 条，选中第 1 行
    app.apply_aggregate_ext(arrival("old", &["打开终端"]));
    let selected_before = app
        .view
        .stack
        .root()
        .list
        .selected_item()
        .map(|it| it.id.clone())
        .expect("旧表已有选中");
    assert_eq!(selected_before, "old.打开终端");

    // 模拟 show() 起的刷新轮（列表非空 → 合并到 Done）
    app.pool.refresh_coalesce = true;
    app.apply_aggregate_ext(arrival("calc", &["计算器"]));
    assert_eq!(
        app.view.stack.root().list.visible_count(),
        1,
        "刷新轮首项到达不得把屏幕上的列表缩成 1 条新项"
    );
    assert_eq!(
        app.view
            .stack
            .root()
            .list
            .selected_item()
            .map(|it| it.id.as_str()),
        Some("old.打开终端"),
        "中途到达不得挪动高亮"
    );

    app.apply_aggregate_ext(arrival("shell", &["重启"]));
    assert_eq!(
        app.view.stack.root().list.visible_count(),
        1,
        "其余到达同样不换表"
    );

    app.finish_aggregation(7);
    assert_eq!(
        app.view.stack.root().list.visible_count(),
        3,
        "Done 一次性换成新表（old + calc + shell）"
    );
    assert_eq!(
        app.view
            .stack
            .root()
            .list
            .selected_item()
            .map(|it| it.id.as_str()),
        Some("old.打开终端"),
        "换表后高亮仍钉在原来那条命令上"
    );
    assert!(
        !app.pool.refresh_coalesce,
        "Done 后标志复位，下一次冷启动/新增轮次恢复流式"
    );
}

/// 旧轮进程在**新轮首个结果**到达时作废（等价旧「payload 整体替换」，
/// 零项期之前旧进程照常服务——无空窗）。
#[test]
fn streaming_first_arrival_replaces_old_processes() {
    let mut app = make_app();
    app.pool.aggregate_rx = None;
    app.pool
        .processes
        .push(("old".to_string(), crate::test_support::dying_client("old")));
    app.apply_aggregate_meta(empty_meta());
    assert_eq!(app.pool.processes.len(), 1, "Meta 不动作废（旧进程服务中）");
    app.apply_aggregate_ext(arrival("new", &["N1"]));
    assert_eq!(app.pool.processes.len(), 0, "首个结果到达即替换旧轮进程");
}

/// 2026-12-26 排序方案 §5.2/§5.3 集成：聚合重建时来源序 canonical（与到达先后
/// 无关：`a.ext` 虽后到仍排 `z.ext` 前）；置顶组保持头部、不参与 usage 重排，
/// 中段按使用加成排序。
#[test]
fn rebuild_applies_canonical_order_and_pinned_protection() {
    let mut app = make_app();
    app.pool.aggregate_rx = None;
    app.apply_aggregate_meta(empty_meta());
    // 到达先后：z.ext 先到，a.ext 后到。
    app.apply_aggregate_ext(arrival("z.ext", &["Pinned", "Z1"]));
    app.apply_aggregate_ext(arrival("a.ext", &["A1", "A2"]));
    // 置顶 z.ext.Pinned；中段 z.ext.Z1 有使用记录（应上浮到中段最前）。
    app.draft.settings.pinned_keys = vec![crate::usage::usage_key("z.ext", "z.ext.Pinned")];
    let now = crate::usage::now_unix();
    app.pool.usage.record("z.ext", "z.ext.Z1", now);
    app.pool.usage.record("z.ext", "z.ext.Z1", now);
    app.rebuild_root_from_arrived();
    let order: Vec<String> = app
        .view
        .stack
        .root()
        .list
        .filtered()
        .map(|(_, it)| it.id.clone())
        .filter(|id| !id.starts_with("recent:"))
        .collect();
    assert_eq!(
        order,
        vec!["z.ext.Pinned", "z.ext.Z1", "a.ext.A1", "a.ext.A2"],
        "置顶项头部保护 + canonical 来源序（a.ext 在 z.ext 前）+ 中段使用加成"
    );
}
