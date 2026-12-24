use super::*;
use dd_protocol::model::CommandItem;

fn snap(ext_id: &str, version: &str, n: usize) -> FrozenSnapshot {
    FrozenSnapshot {
        ext_id: ext_id.to_string(),
        version: version.to_string(),
        commands: (0..n)
            .map(|i| CommandItem {
                id: format!("{ext_id}.{i}"),
                title: format!("Cmd {i}"),
                subtitle: None,
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: dd_protocol::model::CommandRef::Invoke,
            })
            .collect(),
    }
}

#[test]
fn frozen_save_load_roundtrip() {
    let dir = std::env::temp_dir().join("dd-run-cache-test");
    let _ = std::fs::remove_dir_all(&dir);
    let cache = FrozenCache::new(&dir);
    let s = snap("sample", "1.0", 2);
    cache.save(&s).expect("save 应成功");
    let loaded = cache.load("sample", "1.0").expect("load 应成功");
    assert_eq!(loaded, s, "往返一致（A6：落盘后可无进程取回）");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn frozen_missing_or_corrupt_is_none() {
    let dir = std::env::temp_dir().join("dd-run-cache-test2");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cache = FrozenCache::new(&dir);
    assert_eq!(cache.load("absent", "1.0"), None, "无桩返回 None");
    // 写坏文件
    std::fs::write(cache.path("bad", "1.0"), b"{not json").unwrap();
    assert_eq!(cache.load("bad", "1.0"), None, "损坏文件返回 None");
    let _ = std::fs::remove_dir_all(&dir);
}

/// S-09 验收：`a.b` 与 `a_b` 经 sanitize 同映射为 `a_b`，但各自带
/// 原串指纹 → 两个桩互不覆盖。
#[test]
fn frozen_collision_ids_do_not_overwrite() {
    let dir = std::env::temp_dir().join("dd-run-cache-test-s09");
    let _ = std::fs::remove_dir_all(&dir);
    let cache = FrozenCache::new(&dir);
    // 安全名相同（均折叠为 a_b）——旧实现此处第二个 save 会覆盖第一个
    assert_eq!(sanitize("a.b"), sanitize("a_b"));
    cache.save(&snap("a.b", "1.0", 1)).unwrap();
    cache.save(&snap("a_b", "1.0", 3)).unwrap();
    let loaded_ab = cache.load("a.b", "1.0").expect("a.b 的桩应独立存在");
    let loaded_ab_ = cache.load("a_b", "1.0").expect("a_b 的桩应独立存在");
    assert_eq!(loaded_ab.commands.len(), 1, "a.b 桩未被 a_b 覆盖");
    assert_eq!(loaded_ab_.commands.len(), 3, "a_b 桩未被 a.b 覆盖");
    // 指纹使两文件名不同
    assert_ne!(
        cache.path("a.b", "1.0"),
        cache.path("a_b", "1.0"),
        "同安全名但指纹不同 → 路径不同"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// S-09 兼容：旧名桩（升级前落盘）在 ext_id 一致时可读回；
/// ext_id 不符（碰撞窗口内他扩展写入）一律不采信。
#[test]
fn frozen_legacy_name_compat_with_ext_id_check() {
    let dir = std::env::temp_dir().join("dd-run-cache-test-s09-legacy");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cache = FrozenCache::new(&dir);
    // 手工落一个旧名文件（S-09 前的格式）
    let legacy = dir.join(format!("{}.{}.json", sanitize("ext.a"), sanitize("1.0")));
    std::fs::write(
        &legacy,
        serde_json::to_vec(&snap("ext.a", "1.0", 2)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        cache.load("ext.a", "1.0").map(|s| s.commands.len()),
        Some(2),
        "新名缺失时回落旧名，ext_id 一致即采信"
    );
    // ext_id 不符的旧名文件：不采信（防跨扩展伪造）
    let forged = dir.join(format!("{}.{}.json", sanitize("victim"), sanitize("1.0")));
    std::fs::write(
        &forged,
        serde_json::to_vec(&snap("attacker", "1.0", 9)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        cache.load("victim", "1.0"),
        None,
        "快照内 ext_id 与请求不符 → 拒绝"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn frozen_invalidates_on_version_change() {
    let dir = std::env::temp_dir().join("dd-run-cache-test3");
    let _ = std::fs::remove_dir_all(&dir);
    let cache = FrozenCache::new(&dir);
    cache.save(&snap("ext.a", "1.0", 1)).unwrap();
    assert!(
        cache.invalidate_if_version_changed("ext.a", "2.0"),
        "version 变应删除旧桩"
    );
    assert_eq!(cache.load("ext.a", "1.0"), None, "旧版本桩已失效");
    // 同版本不应删除
    cache.save(&snap("ext.a", "2.0", 1)).unwrap();
    assert!(
        !cache.invalidate_if_version_changed("ext.a", "2.0"),
        "同版本不应删除"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn frozen_remove_deletes_all_versions() {
    // M4：含兜底能力者清除全部历史桩（设计文档 §6.3 → fresh）
    let dir = std::env::temp_dir().join("dd-run-cache-test4");
    let _ = std::fs::remove_dir_all(&dir);
    let cache = FrozenCache::new(&dir);
    cache.save(&snap("ext.a", "1.0", 1)).unwrap();
    cache.save(&snap("ext.a", "2.0", 1)).unwrap();
    cache.save(&snap("other", "1.0", 1)).unwrap();

    assert!(cache.remove("ext.a"), "应删除 ext.a 的历史桩");
    assert_eq!(cache.load("ext.a", "1.0"), None);
    assert_eq!(cache.load("ext.a", "2.0"), None);
    // 其他扩展不受影响；再次 remove 无可删 → false
    assert!(cache.load("other", "1.0").is_some(), "无关扩展桩保留");
    assert!(!cache.remove("ext.a"), "无桩可删时返回 false");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lru_evicts_least_recently_used_when_over_capacity() {
    // A7：容量 2，超出释放最久未用并重新标 stub
    let mut lru = LruWarmSet::new(2);
    assert_eq!(lru.access("a"), None);
    assert_eq!(lru.access("b"), None);
    // 第三次访问触发驱逐最久未用者 "a"
    assert_eq!(lru.access("c"), Some("a".to_string()), "a 被驱逐");
    assert!(!lru.contains("a"));
    // 再访问已不在集内的 "a"：驱逐当前最久未用者 "b"
    assert_eq!(lru.access("a"), Some("b".to_string()), "b 被驱逐");
    assert!(lru.contains("a"));
    assert!(lru.contains("c"));
}

#[test]
fn lru_touch_keeps_recently_used() {
    let mut lru = LruWarmSet::new(2);
    lru.access("a");
    lru.access("b");
    // 重新触达 a，使其成为最近使用；再访问 c 时应驱逐 b 而非 a
    lru.access("a");
    assert_eq!(lru.access("c"), Some("b".to_string()));
    assert!(lru.contains("a"));
    assert!(!lru.contains("b"));
}

#[test]
fn lru_remove_drops_from_set() {
    let mut lru = LruWarmSet::new(3);
    lru.access("a");
    lru.access("b");
    lru.remove("a");
    assert!(!lru.contains("a"));
    assert_eq!(lru.len(), 1);
}

#[test]
fn lru_set_capacity_shrinks_with_lru_tail_victims_and_grows_in_place() {
    // N4：缩容按队尾（最久未用）优先驱逐并返回受害者；扩容不追补。
    let mut lru = LruWarmSet::new(4);
    lru.access("a");
    lru.access("b");
    lru.access("c");
    lru.access("d");
    lru.access("a"); // a 成为最近使用 → 队序 a d c b（尾 = b 最久未用）
                     // 缩到 2：依次驱逐 b、c（队尾优先）
    assert_eq!(lru.set_capacity(2), vec!["b".to_string(), "c".to_string()]);
    assert_eq!(lru.capacity(), 2);
    assert!(lru.contains("a") && lru.contains("d"));
    assert_eq!(lru.len(), 2);
    // 缩到同值：无事发生
    assert!(lru.set_capacity(2).is_empty());
    // 扩到 4：已有条目保留、容量生效（再入队 2 个不驱逐）
    assert_eq!(lru.set_capacity(4), Vec::<String>::new());
    assert_eq!(lru.capacity(), 4);
    assert_eq!(lru.access("e"), None);
    assert_eq!(lru.access("f"), None);
    assert_eq!(lru.len(), 4);
    // 第 5 个触发常规 LRU 驱逐（最久未用 = d）
    assert_eq!(lru.access("g"), Some("d".to_string()));
}

/// C 批次（空闲回收）：触达刷新「最后触达时刻」——刚触达者不判空闲。
#[test]
fn lru_idle_victims_ignores_recently_touched() {
    let t0 = Instant::now();
    let mut lru = LruWarmSet::new(4);
    lru.access_at("a", t0);
    lru.access_at("b", t0);
    // a 在 t0+200s 被重新触达 → 只有 b 超时（ttl 120s）
    lru.access_at("a", t0 + Duration::from_secs(200));
    assert_eq!(
        lru.idle_victims_at(t0 + Duration::from_secs(200), Duration::from_secs(120)),
        vec!["b".to_string()],
        "仅久未触达者入选；刚触达的 a 不算空闲"
    );
}

/// C 批次（空闲回收）：边界——恰好等于 ttl 即视为空闲；不足则不动。
#[test]
fn lru_idle_victims_at_ttl_boundary() {
    let t0 = Instant::now();
    let mut lru = LruWarmSet::new(4);
    lru.access_at("a", t0);
    let ttl = Duration::from_secs(120);
    assert!(
        lru.idle_victims_at(t0 + Duration::from_secs(119), ttl)
            .is_empty(),
        "差 1s 未达阈值 → 不回收"
    );
    assert_eq!(
        lru.idle_victims_at(t0 + ttl, ttl),
        vec!["a".to_string()],
        "恰好等于 ttl → 回收（≥ 判据）"
    );
}

/// C 批次：返回顺序 = 队尾（最久未用）优先；`last_access` 与集内状态一致；
/// `remove` 后不再参与空闲判定。
#[test]
fn lru_idle_victims_order_and_last_access() {
    let t0 = Instant::now();
    let mut lru = LruWarmSet::new(4);
    lru.access_at("a", t0);
    lru.access_at("b", t0 + Duration::from_secs(10));
    lru.access_at("c", t0 + Duration::from_secs(20));
    let now = t0 + Duration::from_secs(300);
    assert_eq!(
        lru.idle_victims_at(now, Duration::from_secs(60)),
        vec!["a".to_string(), "b".to_string(), "c".to_string()],
        "队尾（最久未用）优先返回"
    );
    assert_eq!(lru.last_access("a"), Some(t0));
    assert_eq!(lru.last_access("nope"), None);
    lru.remove("b");
    assert!(
        lru.idle_victims_at(now, Duration::from_secs(60))
            .iter()
            .all(|id| id != "b"),
        "已移除项不再参与空闲判定"
    );
}

#[test]
fn cold_start_timer_computes_duration() {
    let mut t = ColdStartTimer::new();
    assert_eq!(t.duration_ms(), None, "未标记时无耗时");
    t.mark_spawn_start();
    std::thread::sleep(std::time::Duration::from_millis(2));
    t.mark_first_interactive();
    let d = t.duration_ms().expect("两点标记后有耗时");
    assert!(d >= 2, "耗时应 >= 实际经过");
    // 二次标记不应覆盖首次
    std::thread::sleep(std::time::Duration::from_millis(2));
    t.mark_first_interactive();
    assert_eq!(t.duration_ms(), Some(d), "首次可交互时刻不被覆盖");
}
