use super::*;
use dd_protocol::model::Sender;

/// R-06：持锁线程 panic 制造中毒后，主路径经 `into_inner()` 取回数据
/// 仍可读写且内容完整（任何持锁 panic 不再使 websearch 整会话失效）。
#[test]
fn r06_websearch_poisoned_lock() {
    // 预置一份配置，供中毒后读回
    set_configured_engines_json(Some(
        r#"[{"name":"Pre","template":"https://pre.example/?q={query}"}]"#.to_string(),
    ));
    // 持锁线程内 panic → RwLock 中毒
    let joined = std::thread::spawn(|| {
        let _guard = CONFIGURED_ENGINES_JSON
            .write()
            .unwrap_or_else(|e| e.into_inner());
        panic!("poison the engines lock");
    })
    .join();
    assert!(joined.is_err(), "注入 panic 应失败返回（制造中毒）");

    // 读路径：中毒锁经 into_inner() 取回预置内容，不 panic
    let read_back = configured_engines_json();
    assert!(read_back.is_some(), "中毒后读路径仍取回数据");
    assert!(read_back.unwrap().contains("pre.example"), "内容完整");

    // 写路径：中毒后仍可注入并现读生效
    set_configured_engines_json(Some(
        r#"[{"name":"Post","template":"https://post.example/?q={query}"}]"#.to_string(),
    ));
    assert!(
        configured_engines_json().unwrap().contains("post.example"),
        "中毒后写路径生效"
    );
    set_configured_engines_json(None); // 清理，防影响并行用例
}

fn invoke(id: &str, query: &str) -> InvokeParams {
    InvokeParams {
        id: id.to_string(),
        sender: Sender::TopLevel,
        context: Some(dd_protocol::messages::InvokeContext {
            query: (!query.is_empty()).then(|| query.to_string()),
            selected_item_id: None,
            form_data: None,
            confirmed: None,
        }),
    }
}

fn open_url(effects: &[Effect]) -> String {
    for e in effects {
        if let Effect::HostRequest { method, params } = e {
            assert_eq!(*method, "host/open_url");
            return params["url"].as_str().unwrap().to_string();
        }
    }
    panic!("缺少 host/open_url 副作用");
}

#[test]
fn encode_keeps_unreserved_and_encodes_rest() {
    assert_eq!(encode_query_component("hello world"), "hello%20world");
    assert_eq!(encode_query_component("a+b=c"), "a%2Bb%3Dc");
    assert_eq!(encode_query_component("中文"), "%E4%B8%AD%E6%96%87");
    assert_eq!(encode_query_component("a-b.c~d_"), "a-b.c~d_");
}

#[test]
fn fallback_query_builds_search_url() {
    let (result, effects) =
        handle_invoke(&invoke("websearch.google.query", "rust command palette"));
    assert_eq!(result, CommandResult::Dismiss);
    let url = open_url(&effects);
    assert_eq!(
        url,
        "https://www.google.com/search?q=rust%20command%20palette"
    );
}

#[test]
fn baidu_uses_wd_and_encodes_cjk() {
    let (_, effects) = handle_invoke(&invoke("websearch.baidu.query", "预算系统"));
    assert_eq!(
        open_url(&effects),
        "https://www.baidu.com/s?wd=%E9%A2%84%E7%AE%97%E7%B3%BB%E7%BB%9F"
    );
}

#[test]
fn top_level_without_query_opens_home() {
    let (result, effects) = handle_invoke(&invoke("websearch.github", ""));
    assert_eq!(result, CommandResult::KeepOpen);
    assert_eq!(open_url(&effects), "https://github.com");
}

#[test]
fn top_level_with_query_searches() {
    let (_, effects) = handle_invoke(&invoke("websearch.bing", "dd-run"));
    assert_eq!(open_url(&effects), "https://www.bing.com/search?q=dd-run");
}

#[test]
fn unknown_id_reports_toast() {
    let (result, effects) = handle_invoke(&invoke("websearch.nope.query", "x"));
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    assert!(effects.is_empty());
}

#[test]
fn fallback_catalog_has_query_placeholder() {
    let cmds = fallback_commands();
    assert_eq!(cmds.len(), active_engines().len());
    assert!(
        cmds.iter().all(|c| c.title.contains("{query}")),
        "兜底模板必须含 {{query}} 占位"
    );
    // 顶层与兜底命令集 = 2 × 引擎数
    assert_eq!(top_level_commands().len(), active_engines().len());
}

/// 顶层标题走 `tr()`（此前硬编码 `"Search with X"` → 中文模式仍显示英文）。
/// 默认（中文）语言下校验标题已本地化；非中文环境直接跳过（不误报）。
#[test]
fn top_level_title_is_localized() {
    if crate::i18n::current_lang() != crate::i18n::Lang::ZhCn {
        return;
    }
    let cmds = top_level_commands();
    assert!(!cmds.is_empty());
    for c in &cmds {
        assert!(
            c.title.contains("搜索"),
            "中文模式标题应本地化：{}",
            c.title
        );
        assert!(
            !c.title.starts_with("Search with "),
            "标题不应残留硬编码英文：{}",
            c.title
        );
    }
}

// ── 可配置引擎（DD_WEBSEARCH_ENGINES）──

#[test]
fn env_json_overrides_engine_table() {
    let engines = engines_from_json(
        r#"[{"name":"Stack Overflow","template":"https://stackoverflow.com/search?q={q}"}]"#,
    )
    .expect("合法配置");
    assert_eq!(engines.len(), 1);
    assert_eq!(engines[0].suffix, "stack-overflow");
    assert_eq!(engines[0].name, "Stack Overflow");
    assert_eq!(engines[0].home, "https://stackoverflow.com");
    assert_eq!(engines[0].search, "https://stackoverflow.com/search?q={q}");
}

#[test]
fn env_json_invalid_entries_skipped_empty_falls_back() {
    // 非法条目跳过；合法的留下
    let engines = engines_from_json(
        r#"[
            {"name":"Good","template":"https://a.com/?q={q}"},
            {"name":"NoQ","template":"https://b.com/"},
            {"template":"https://c.com/?q={q}"},
            {"name":"Ftp","template":"ftp://d.com/?q={q}"}
        ]"#,
    )
    .expect("存在合法条目");
    assert_eq!(engines.len(), 1);
    assert_eq!(engines[0].suffix, "good");
    // 空数组 = 用户全部关闭（尊重意图，**不**回落内置默认，2026-09-12 语义修正）
    assert!(engines_from_json("[]").unwrap().is_empty());
    // 非空数组但条目全部非法 / 非数组 / 非法 JSON → None（回落内置默认）
    assert!(engines_from_json(r#"[{"name":"NoQ","template":"https://b.com/"}]"#).is_none());
    assert!(engines_from_json("not json").is_none());
    assert!(engines_from_json(r#"{"name":"X"}"#).is_none());
}

#[test]
fn resolve_engines_prefers_inprocess_injection_then_env() {
    // ①宿主内存注入优先；②其次环境变量；③皆缺省回落内置默认
    let builtin_len = builtin_engines().len();
    assert_eq!(
        resolve_engines(None, None).len(),
        builtin_len,
        "皆缺省 → 内置默认表"
    );
    let cfg = r#"[{"name":"Injected","template":"https://inj.example/?q={q}"}]"#.to_string();
    let env = r#"[{"name":"FromEnv","template":"https://env.example/?q={q}"}]"#.to_string();
    assert_eq!(
        resolve_engines(Some(cfg.clone()), Some(env.clone()))[0].name,
        "Injected"
    );
    assert_eq!(resolve_engines(None, Some(env.clone()))[0].name, "FromEnv");
    // 注入的空数组 = 全部关闭（不回落默认/环境变量）
    assert!(resolve_engines(Some("[]".to_string()), Some(env)).is_empty());
    // 注入非法 JSON（理论不发生：宿主序列化自身配置）→ 回落内置表
    assert_eq!(
        resolve_engines(Some("garbage".to_string()), None).len(),
        builtin_len
    );
}

#[test]
fn configured_engines_json_roundtrip_and_clear() {
    // 内存注入通道：写入 → 可读 → None 清除（不触碰进程环境变量，
    // 与并行测试无共享状态）
    assert_eq!(configured_engines_json(), None);
    set_configured_engines_json(Some(
        r#"[{"name":"T","template":"https://t.example/?q={q}"}]"#.into(),
    ));
    assert!(configured_engines_json().is_some());
    set_configured_engines_json(None);
    assert_eq!(configured_engines_json(), None);
}

#[test]
fn env_json_duplicate_names_get_unique_suffixes() {
    let engines = engines_from_json(
        r#"[
            {"name":"My Engine","template":"https://a.com/?q={q}"},
            {"name":"my engine","template":"https://b.com/?q={q}"},
            {"name":"我的引擎","template":"https://c.com/?q={q}"}
        ]"#,
    )
    .expect("合法配置");
    let suffixes: Vec<&str> = engines.iter().map(|e| e.suffix.as_str()).collect();
    assert_eq!(suffixes, vec!["my-engine", "my-engine-2", "engine"]);
    // 命令 id 唯一（顶层 + 兜底均由 suffix 构造）
    let mut ids: Vec<String> = engines
        .iter()
        .flat_map(|e| {
            [
                format!("websearch.{}", e.suffix),
                format!("websearch.{}.query", e.suffix),
            ]
        })
        .collect();
    ids.sort();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "suffix 去重后命令 id 不得冲突");
}

#[test]
fn home_is_derived_from_template_host() {
    assert_eq!(
        home_of("https://www.google.com/search?q={q}"),
        "https://www.google.com"
    );
    assert_eq!(home_of("https://example.com?q={q}"), "https://example.com");
    assert_eq!(home_of("https://example.com/{q}"), "https://example.com");
    assert_eq!(home_of("https://example.com?q={q}"), "https://example.com");
}

#[test]
fn slugify_rules() {
    assert_eq!(slugify("DuckDuckGo"), "duckduckgo");
    assert_eq!(slugify("Stack Overflow"), "stack-overflow");
    assert_eq!(slugify("  Bing  "), "bing");
    assert_eq!(slugify("百度"), "engine", "全 CJK 名回落 engine");
    assert_eq!(slugify("Wiki 搜索"), "wiki");
}

#[test]
fn builtin_defaults_are_five_valid_engines() {
    let engines = builtin_engines();
    assert_eq!(engines.len(), 5);
    for e in &engines {
        assert!(!e.suffix.is_empty());
        assert!(e.home.starts_with("https://"));
        assert!(e.search.contains("{q}"));
    }
    // 内置 suffix 与 dd-gui preset 名的 slug 一致（双侧表对齐哨兵）
    let suffixes: Vec<&str> = engines.iter().map(|e| e.suffix.as_str()).collect();
    assert_eq!(
        suffixes,
        vec!["google", "bing", "baidu", "duckduckgo", "github"]
    );
}
