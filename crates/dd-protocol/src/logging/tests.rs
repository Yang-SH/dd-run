use super::*;

#[test]
fn default_level_keeps_legacy_visibility() {
    // 未设环境变量 → 与接入前「所有日志都输出」等价
    assert_eq!(Filters::parse("").default_level(), DEFAULT_LEVEL);
    assert_eq!(Filters::parse("").default_level(), LevelFilter::Debug);
}

#[test]
fn bare_level_sets_default_and_last_wins() {
    assert_eq!(Filters::parse("warn").default_level(), LevelFilter::Warn);
    assert_eq!(
        Filters::parse("info,error").default_level(),
        LevelFilter::Error,
        "后出现的裸级别覆盖先出现的"
    );
}

#[test]
fn level_names_are_case_insensitive_and_tolerant() {
    assert_eq!(parse_level("WARN"), Some(LevelFilter::Warn));
    assert_eq!(parse_level("Warning"), Some(LevelFilter::Warn));
    assert_eq!(parse_level("Debug"), Some(LevelFilter::Debug));
    assert_eq!(parse_level("nonsense"), None);
    // 无法识别的片段被忽略，不影响其余解析
    let f = Filters::parse("warn,bogus,dd-gui=debug");
    assert_eq!(f.default_level(), LevelFilter::Warn);
    assert_eq!(f.level_for("dd-gui"), LevelFilter::Debug);
}

#[test]
fn target_filter_uses_longest_prefix() {
    let f = Filters::parse("info,dd-gui=debug,dd-gui::app=trace");
    assert_eq!(f.level_for("dd-host"), LevelFilter::Info, "无匹配 → 默认");
    assert_eq!(f.level_for("dd-gui"), LevelFilter::Debug);
    assert_eq!(
        f.level_for("dd-gui::app::refresh"),
        LevelFilter::Trace,
        "最长前缀优先"
    );
}

#[test]
fn allows_respects_level_order() {
    let f = Filters::parse("warn");
    assert!(f.allows("any", Level::Error));
    assert!(f.allows("any", Level::Warn));
    assert!(!f.allows("any", Level::Info));
    assert!(!f.allows("any", Level::Debug));
}

#[test]
fn off_silences_everything() {
    let f = Filters::parse("off");
    assert!(!f.allows("any", Level::Error));
    assert_eq!(f.level_for("dd-gui"), LevelFilter::Off);
}

#[test]
fn logger_filters_by_target_and_level() {
    fn md<'a>(target: &'a str, level: Level) -> Metadata<'a> {
        Metadata::builder().target(target).level(level).build()
    }
    let logger = StderrLogger::new(Filters::parse("info,dd-gui=debug"));
    assert!(logger.enabled(&md("dd-gui", Level::Debug)));
    assert!(!logger.enabled(&md("dd-host", Level::Debug)));
    assert!(logger.enabled(&md("dd-host", Level::Info)));
    assert!(logger.filters().allows("dd-gui::app", Level::Debug));
}

#[test]
fn max_level_covers_target_overrides() {
    // max_level 必须覆盖定向表的最高级别，否则定向 debug 会被上界挡掉
    let f = Filters::parse("warn,dd-gui=debug");
    assert_eq!(f.default_level(), LevelFilter::Warn);
    assert_eq!(f.max_target_level(), LevelFilter::Debug);
    assert_eq!(
        f.default_level().max(f.max_target_level()),
        LevelFilter::Debug
    );
}
