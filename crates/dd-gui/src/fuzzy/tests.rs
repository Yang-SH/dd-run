use super::*;
use dd_protocol::model::CommandRef;

fn item(title: &str, subtitle: &str, section: &str, tags: &[&str]) -> PanelItem {
    PanelItem {
        id: title.to_string(),
        ext_id: "ext.t".to_string(),
        title: title.to_string(),
        subtitle: subtitle.to_string(),
        section: section.to_string(),
        icon: None,
        tags: tags.iter().map(|s| s.to_string()).collect(),
        result_category: None,
        pinyin: crate::state::pinyin_haystack(title),
        command: CommandRef::Invoke,
        more_commands: Vec::new(),
    }
}

#[test]
fn subsequence_matches_without_contiguity() {
    let mut fm = FuzzyMatcher::new("opst");
    assert!(fm.score(&item("Open Settings", "", "", &[])).is_some());
    assert!(fm.score(&item("Copy Path", "", "", &[])).is_none());
}

#[test]
fn case_insensitive_and_multi_field() {
    // 大小写不敏感（CaseMatching::Ignore）
    let mut fm = FuzzyMatcher::new("OPEN");
    assert!(fm.score(&item("Open Settings", "", "", &[])).is_some());
    // subtitle / section / tag 任一字段命中
    let mut fm2 = FuzzyMatcher::new("brws");
    assert!(fm2.score(&item("X", "Browse files", "", &[])).is_some());
    let mut fm3 = FuzzyMatcher::new("cfg");
    assert!(fm3.score(&item("X", "", "", &["config"])).is_some());
}

#[test]
fn blank_query_matches_everything() {
    let mut fm = FuzzyMatcher::new("   ");
    assert!(fm.score(&item("anything", "", "", &[])).is_some());
    assert_eq!(fm.score(&item("anything", "", "", &[])), Some(0));
}

#[test]
fn score_prefers_tighter_match() {
    let mut fm = FuzzyMatcher::new("open");
    // 前缀命中（o 在首位）应比中间命中得分高
    let prefix = fm.score(&item("Open Settings", "", "", &[])).unwrap();
    let middle = fm.score(&item("Reopen File", "", "", &[])).unwrap();
    assert!(prefix > middle, "前缀 {prefix} 应 > 中间 {middle}");
}

#[test]
fn pinyin_full_and_initials_match() {
    // M6 批次 6.1（L4）：拼音索引参与匹配——全拼与首字母缩写均可命中
    let calc = item("计算器", "", "计算", &[]);
    assert_eq!(calc.pinyin, "jisuanqi jsq", "拼音索引 = 全拼 + 首字母");
    let mut fm = FuzzyMatcher::new("jsq");
    assert!(fm.score(&calc).is_some(), "首字母缩写 jsq 命中");
    let mut fm2 = FuzzyMatcher::new("jisuanqi");
    assert!(fm2.score(&calc).is_some(), "全拼 jisuanqi 命中");
    // 非拼音输入仍走原字段；纯英文标题拼音索引为空串
    let en = item("Open Settings", "", "", &[]);
    assert_eq!(en.pinyin, "", "纯英文标题无拼音索引");
    let mut fm3 = FuzzyMatcher::new("jsq");
    assert!(fm3.score(&en).is_none(), "jsq 不命中英文项");
}

/// 2026-09-19（真机反馈「搜 `steam` 时 Steam 不在第一个」）：字段分层 ——
/// 标题命中（含拼音索引）**恒优先**于副标题/标签命中，即便二者 nucleo 分相同。
///
/// 实测复现：`Pattern::parse("steam", Ignore, Smart)` 下
/// `Steam`（标题）与 `steam://rungameid/588650`（Steam 游戏副标题）**同为 140**。
#[test]
fn title_hit_outranks_subtitle_hit() {
    let mut fm = FuzzyMatcher::new("steam");
    let steam = item(
        "Steam",
        "G:\\Program Files (x86)\\Steam\\Steam.exe",
        "应用",
        &[],
    );
    let game = item("Dead Cells", "steam://rungameid/588650", "应用", &[]);
    let a = fm.score(&steam).expect("Steam 应命中标题");
    let b = fm.score(&game).expect("Dead Cells 应经副标题命中");
    assert!(a > b, "标题命中 {a} 应 > 副标题命中 {b}");
    // 同层（标题层）内仍可比：Steam Support Center 亦为标题命中，二者高位一致
    let support = item(
        "Steam Support Center",
        "http://support.steampowered.com/",
        "应用",
        &[],
    );
    assert_eq!(
        fm.score(&support).expect("应命中") >> 32,
        a >> 32,
        "两条标题命中应同属标题层"
    );
}

// ── N6：标题高亮 ────────────────────────────────────────────────

/// N6：title 直接命中 → 命中字符下标（升序去重、界内）。
#[test]
fn highlight_title_direct_match() {
    let mut fm = FuzzyMatcher::new("opst");
    let idx = fm.title_highlight(&item("Open Settings", "", "", &[]));
    assert!(!idx.is_empty());
    assert_eq!(idx.first(), Some(&0), "o 首字符命中");
    assert!(idx.windows(2).all(|w| w[0] < w[1]), "升序去重");
    let n = "Open Settings".chars().count();
    assert!(idx.iter().all(|&i| i < n), "界内");
}

/// N6：空白查询恒空；附属层命中（title 与拼音均未中）→ 标题不高亮。
#[test]
fn highlight_blank_and_secondary_miss_are_empty() {
    let mut fm = FuzzyMatcher::new("   ");
    assert!(
        fm.title_highlight(&item("Open Settings", "", "", &[]))
            .is_empty(),
        "空白查询无高亮"
    );
    let mut fm2 = FuzzyMatcher::new("brws");
    assert!(
        fm2.title_highlight(&item("X", "Browse files", "", &[]))
            .is_empty(),
        "副标题命中不高亮标题"
    );
}

/// N6：拼音命中 → 经 spans 映射回源汉字（全拼连续命中 = 全部三汉字；
/// 首字母命中非空且界内——nucleo 可能择全拼散点或首字母连续段，两者
/// 映射后均落源汉字界内）。
#[test]
fn highlight_pinyin_maps_back_to_hanzi() {
    let mut fm = FuzzyMatcher::new("jisuanqi");
    let idx = fm.title_highlight(&item("计算器", "", "", &[]));
    assert_eq!(idx, vec![0, 1, 2], "全拼连续命中 → 三汉字全高亮");
    let mut fm2 = FuzzyMatcher::new("jsq");
    let idx2 = fm2.title_highlight(&item("计算器", "", "", &[]));
    assert!(!idx2.is_empty(), "首字母命中非空");
    assert!(idx2.iter().all(|&i| i < 3), "映射回源汉字界内");
    assert!(idx2.windows(2).all(|w| w[0] < w[1]), "升序去重");
}
