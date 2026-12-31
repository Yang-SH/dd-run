use super::*;
use crate::settings::Lang;
use dd_protocol::model::CommandRef;

fn template(id: &str, title: &str) -> CommandItem {
    CommandItem {
        id: id.to_string(),
        title: title.to_string(),
        subtitle: Some("固定副标题".to_string()),
        icon: None,
        section: Some("兜底".to_string()),
        tags: None,
        details: None,
        text_to_suggest: None,
        more_commands: None,
        command: CommandRef::Invoke,
    }
}

/// 带「按查询过滤」机读标签的模板（协议 §6.2）。
fn tagged(id: &str, title: &str, tag: &str) -> CommandItem {
    let mut t = template(id, title);
    t.tags = Some(vec![tag.to_string()]);
    t
}

/// 标签过滤：中文输入不再出现「= …」「运行 …」，英文/算式按语义各自放行；
/// 未带标签的模板（「在 X 搜索 …」「在文件中搜索 …」）恒展示。
#[test]
fn render_filters_templates_by_query_shape() {
    let mut store = FallbackStore::new();
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![tagged("calc.eval.query", "= {query}", FALLBACK_TAG_EXPR)],
    );
    store.store(
        "com.ddrun.shell",
        "Shell",
        vec![tagged("shell.run.query", "运行 {query}", FALLBACK_TAG_CMD)],
    );
    store.store(
        "com.ddrun.websearch",
        "Web Search",
        vec![template("websearch.google.query", "在 Google 搜索 {query}")],
    );

    let titles = |q: &str| -> Vec<String> {
        store
            .render(q, Lang::ZhCn)
            .into_iter()
            .map(|i| i.title)
            .collect()
    };

    // 中文「测试」：只有恒展示的搜索项
    assert_eq!(titles("测试"), vec!["在 Google 搜索 测试"]);
    // 算式：计算项在列，命令项不在（首词无字母）
    assert_eq!(titles("2+2*3"), vec!["= 2+2*3", "在 Google 搜索 2+2*3"]);
    // 日期字面量（无数字也算表达式）；「today」同时是 ASCII 单词 → 命令项也在列
    assert_eq!(
        titles("today"),
        vec!["= today", "运行 today", "在 Google 搜索 today"]
    );
    // 命令：命令项在列（含中文参数），计算项不在
    assert_eq!(
        titles("notepad 测试.txt"),
        vec!["运行 notepad 测试.txt", "在 Google 搜索 notepad 测试.txt"]
    );
    // 纯数字既不是命令（无字母）也不是算式以外的东西 → 仍是算式
    assert_eq!(titles("123"), vec!["= 123", "在 Google 搜索 123"]);
    // 普通英文单词：命令项在列，计算项不在（无数字/字面量）
    assert_eq!(
        titles("explorer"),
        vec!["运行 explorer", "在 Google 搜索 explorer"]
    );
}

/// 标签过滤的两个判据各自的边界（保守：宁可少给一条入口）。
#[test]
fn query_shape_predicates_are_conservative() {
    for q in [
        "2+2", "sqrt(2)", "1,5", "2 * 3", "today+1", "0x1F", "pi", "e", "=1+1", "= 2 * 3", "1+2.",
    ] {
        assert!(looks_like_expression(q), "应视为表达式：{q:?}");
    }
    for q in [
        "测试",
        "测试 2+2",
        "hello",
        "hello world",
        "",
        " ",
        "+",
        "()",
        "=",
        "= 测试",
    ] {
        assert!(!looks_like_expression(q), "不应视为表达式：{q:?}");
    }

    for q in [
        "notepad",
        "dir C:\\",
        "cmd /c echo hi",
        "notepad 测试.txt",
        "C:\\Windows\\cmd.exe",
    ] {
        assert!(looks_like_command(q), "应视为命令：{q:?}");
    }
    for q in ["测试", "123", "  ", "", "测试 notepad"] {
        assert!(!looks_like_command(q), "不应视为命令：{q:?}");
    }
}

#[test]
fn store_ready_and_render_replaces_placeholder() {
    let mut store = FallbackStore::new();
    assert!(store.is_empty(), "未登记时无兜底项");
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![
            template("calc.eval.query", "= {query}"),
            template("calc.fmt.query", "格式化 {query} 再来一次 {query}"),
        ],
    );
    assert!(!store.is_empty());
    let items = store.render("1+1", Lang::ZhCn);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title, "= 1+1", "占位符替换为真实查询");
    assert_eq!(items[0].ext_id, "com.ddrun.calc");
    assert_eq!(items[0].section, "兜底", "模板 section 透传");
    assert_eq!(items[0].subtitle, "固定副标题", "subtitle 不参与替换");
    assert_eq!(
        items[1].title, "格式化 1+1 再来一次 1+1",
        "多处占位符全替换"
    );
}

#[test]
fn empty_result_marks_exhausted_and_no_rerender() {
    let mut store = FallbackStore::new();
    store.store("com.ddrun.apps", "Apps", Vec::new());
    assert!(store.is_empty(), "空结果 → 无兜底项");
    assert!(!store.wants("com.ddrun.apps"), "已确认无兜底 → 不再拉取");
    assert!(store.render("x", Lang::ZhCn).is_empty());
}

/// L5：模板识别——仅 `Ready` 且 id 精确命中时 true；未登记 / `Exhausted` /
/// 常规（非模板）id / 跨扩展一律 false（保持 §6.4 陈旧校验语义不扩大）。
#[test]
fn contains_template_only_matches_ready_templates() {
    let mut store = FallbackStore::new();
    assert!(
        !store.contains_template("com.ddrun.calc", "calc.eval.query"),
        "未登记 → false"
    );
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![template("calc.eval.query", "= {query}")],
    );
    assert!(
        store.contains_template("com.ddrun.calc", "calc.eval.query"),
        "Ready 且 id 精确命中 → true"
    );
    assert!(
        !store.contains_template("com.ddrun.calc", "calc.open"),
        "常规（非模板）id → false"
    );
    assert!(
        !store.contains_template("com.ddrun.other", "calc.eval.query"),
        "跨扩展不误判 → false"
    );
    store.store("com.ddrun.shell", "Shell", Vec::new());
    assert!(
        !store.contains_template("com.ddrun.shell", "shell.run"),
        "Exhausted（无兜底）→ false"
    );
}

#[test]
fn calc_template_strips_leading_equals_from_query() {
    // 用户照兜底提示输入 '=1+11'：标题不得出现双等号 '= =1+11'
    assert_eq!(render_title("= {query}", "=1+11"), "= 1+11");
    assert_eq!(render_title("= {query}", " = 1+11"), "= 1+11");
    // 普通查询不受影响
    assert_eq!(render_title("= {query}", "1+1"), "= 1+1");
    // 查询全是 '='：剥无可剥，保留原查询
    assert_eq!(render_title("= {query}", "=="), "= ==");
    // 非 '= ' 模板不剥（shell 等语义不同）
    assert_eq!(render_title("运行 {query}", "=dir"), "运行 =dir");
}

#[test]
fn wants_and_fetching_dedup() {
    let mut store = FallbackStore::new();
    assert!(store.wants("com.ddrun.calc"), "未拉取过 → wants");
    store.begin_fetch("com.ddrun.calc");
    assert!(!store.wants("com.ddrun.calc"), "拉取中 → 不再 wants");
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![template("t", "= {query}")],
    );
    assert!(!store.wants("com.ddrun.calc"), "已 Ready → 不再 wants");
    // 再 store 同扩展（幂等覆盖）不产生重复项
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![template("t2", "x {query}")],
    );
    assert_eq!(store.render("q", Lang::ZhCn).len(), 1, "同扩展覆盖而非追加");
}

#[test]
fn failure_marks_exhausted() {
    let mut store = FallbackStore::new();
    store.begin_fetch("com.ddrun.shell");
    store.store_failure("com.ddrun.shell");
    assert!(store.is_empty());
    assert!(!store.wants("com.ddrun.shell"), "失败后本会话不重试");
}

#[test]
fn render_order_follows_registration() {
    let mut store = FallbackStore::new();
    store.store(
        "com.ddrun.calc",
        "Calculator",
        vec![template("a", "= {query}")],
    );
    store.store(
        "com.ddrun.websearch",
        "Web Search",
        vec![template("b", "搜 {query}")],
    );
    store.store(
        "com.ddrun.shell",
        "Shell",
        vec![template("c", "跑 {query}")],
    );
    let items = store.render("hi", Lang::ZhCn);
    let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c"], "渲染顺序 = 登记顺序");
}

#[test]
fn render_title_replaces_all_occurrences() {
    assert_eq!(render_title("= {query}", "2+2"), "= 2+2");
    assert_eq!(render_title("a {query} b {query}", "x"), "a x b x");
    assert_eq!(render_title("无占位符", "x"), "无占位符");
    assert_eq!(render_title("", "x"), "");
}

#[test]
fn wants_unknown_is_true_then_false_after_state() {
    let mut store = FallbackStore::new();
    assert!(store.wants("nope"));
    // 未 fetch 直接 store（异常路径也兜住）：空 → Exhausted
    store.store("nope", "X", Vec::new());
    assert!(!store.wants("nope"));
}

/// 跨 crate 契约（替代已移除的 `roundtrip_builtins` 兜底契约）：真实内置规格
/// 经 RPC 层 `fallback_commands`（`dd_ext::serve_line`，与宿主 in-process 调用
/// 同一条入口）返回的兜底模板，标签必须与宿主过滤常量一致——calc 带
/// [`FALLBACK_TAG_EXPR`]、shell 带 [`FALLBACK_TAG_CMD`]、websearch 不带标签
/// （恒展示）；再经 [`fallback_applies`] 确认中文输入不再冒出「= 测试」「运行 测试」。
#[test]
fn real_builtin_fallback_tags_match_host_filter() {
    let specs = dd_ext::builtins::builtin_specs();
    let fallback_templates = |id: &str| -> Vec<CommandItem> {
        let spec = specs
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("内置注册表缺少 {id}"));
        let (out, _) = dd_ext::serve_line(
            spec,
            r#"{"jsonrpc":"2.0","id":1,"method":"fallback_commands","params":{}}"#,
        );
        let resp = out.first().unwrap_or_else(|| panic!("{id} 未返回响应"));
        assert!(
            resp.get("error").is_none(),
            "{id} fallback_commands 报错：{resp}"
        );
        serde_json::from_value(resp["result"]["commands"].clone())
            .unwrap_or_else(|e| panic!("{id} 兜底模板反序列化失败：{e}"))
    };
    let has_tag = |c: &CommandItem, tag: &str| {
        c.tags
            .as_deref()
            .is_some_and(|tags| tags.iter().any(|t| t == tag))
    };

    let calc = fallback_templates("com.ddrun.calc");
    assert!(!calc.is_empty(), "calc 应返回兜底模板");
    assert!(
        calc.iter().all(|c| has_tag(c, FALLBACK_TAG_EXPR)),
        "calc 兜底模板必须带 {FALLBACK_TAG_EXPR}"
    );
    assert!(
        !fallback_applies(&calc[0], "测试"),
        "中文输入不应出现「= 测试」"
    );
    assert!(
        fallback_applies(&calc[0], "2+2*3"),
        "算式输入应放行 calc 兜底"
    );

    let shell = fallback_templates("com.ddrun.shell");
    assert!(!shell.is_empty(), "shell 应返回兜底模板");
    assert!(
        shell.iter().all(|c| has_tag(c, FALLBACK_TAG_CMD)),
        "shell 兜底模板必须带 {FALLBACK_TAG_CMD}"
    );
    assert!(
        !fallback_applies(&shell[0], "测试"),
        "中文输入不应出现「运行 测试」"
    );
    assert!(
        fallback_applies(&shell[0], "notepad 测试.txt"),
        "命令输入应放行 shell 兜底"
    );

    let websearch = fallback_templates("com.ddrun.websearch");
    assert!(!websearch.is_empty(), "websearch 应返回默认引擎兜底模板");
    assert!(
        websearch
            .iter()
            .all(|c| !has_tag(c, FALLBACK_TAG_EXPR) && !has_tag(c, FALLBACK_TAG_CMD)),
        "websearch 兜底模板不带按输入形态过滤的标签（恒展示）"
    );
    assert!(fallback_applies(&websearch[0], "测试"));

    // apps 无兜底能力：RPC 层同样回空列表（防御口径）。
    assert!(fallback_templates("com.ddrun.apps").is_empty());
}
