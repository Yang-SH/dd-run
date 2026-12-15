//! 兜底命令模板的纯逻辑层（M4 宿主 fallback 轮，不依赖 egui，可单测）。
//!
//! 职责（对齐 [`docs/protocol.md`](../../docs/protocol.md) §6.2 与
//! [`docs/implementation.md`](../../docs/implementation.md) §M4 A10 批次 2）：
//! - **模板缓存**：`fallback_commands` 返回的是含 `{query}` 占位符的**静态模板**
//!   （与具体输入无关），每扩展**只拉一次**并缓存；后续输入只做本地渲染替换，
//!   不重复 RPC（宿主 fallback 轮决策 3）。
//! - **状态机**：`Unknown → Fetching → Ready | Exhausted`，防并发重拉、防对
//!   "已确认无兜底能力"（空结果/失败）的扩展反复拉取。
//! - **渲染**：按当前查询把模板 `title` 中的 `{query}` 替换为真实搜索词，
//!   产出可渲染的 [`PanelItem`]（复用 [`aggregator::to_panel_item`] 的字段映射）。
//!
//! 使用方（main.rs）流程：查询变化且全局过滤为空 → 对 warm 且 [`Self::wants`]
//! 的扩展后台拉模板 → [`Self::store`] 回填 → [`Self::render`] 出列表展示；
//! Enter 走既有 `confirm_selected`（`invoke_params` 已带 `context.query`）。

use crate::ext_client::ExtClient;
use dd_protocol::messages::error_codes;
use dd_protocol::model::CommandItem;
use std::time::Duration;

use crate::aggregator;
use crate::state::PanelItem;

/// `fallback_commands` 的协议超时（协议 §10：2000 ms）。
pub const FALLBACK_TIMEOUT: Duration = Duration::from_millis(2_000);

/// 兜底模板的「按查询过滤」机读标签（协议 §6.2，`tags` 既有字段、零协议改动）：
/// 带 [`FALLBACK_TAG_EXPR`] 的模板只在查询**看起来像表达式**时展示，带
/// [`FALLBACK_TAG_CMD`] 的只在**看起来像命令**时展示；不带这两个标签 = 恒展示。
///
/// 为什么需要：模板是静态的（与具体输入无关），宿主过去对任何输入都渲染
/// 「= 测试」「运行 测试」，中文/普通词也照出，既误导又抢排序位。
pub const FALLBACK_TAG_EXPR: &str = "fallback:expr";
pub const FALLBACK_TAG_CMD: &str = "fallback:cmd";

/// 单个扩展的兜底状态。
#[derive(Debug, Clone, PartialEq, Eq)]
enum ExtState {
    /// 模板已取回且**非空**（具备兜底能力），含扩展显示名与模板列表。
    Ready {
        name: String,
        templates: Vec<CommandItem>,
    },
    /// 已确认**无兜底能力**（空结果或拉取失败）——本面板会话内不再拉取。
    Exhausted,
}

/// 兜底模板存储与渲染（纯逻辑，主线程独占，无锁）。
#[derive(Debug, Clone, Default)]
pub struct FallbackStore {
    /// 扩展清单 id → 状态。**Vec 保序**：渲染顺序 = 登记顺序（稳定、可预测），
    /// 不用 HashMap（迭代序不定会让 fallback 项每帧乱序跳动）。
    exts: Vec<(String, ExtState)>,
    /// 正在拉取中的扩展 id（防并发重复拉取同一扩展）。
    fetching: std::collections::HashSet<String>,
}

impl FallbackStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 该扩展是否**需要**拉取模板：未登记 且 不在拉取中。
    pub fn wants(&self, ext_id: &str) -> bool {
        !self.fetching.contains(ext_id) && self.state(ext_id).is_none()
    }

    /// 作废全部缓存（配置变更后重聚合调用）：进程以新环境变量（搜索引擎/
    /// 语言）重启，旧兜底模板已失效（如引擎 5→1 仍显示全部）。清空后各扩展
    /// 重新进入 `Unknown`，下一帧由新进程重新拉取正确模板；同时清在途标记。
    pub fn clear(&mut self) {
        self.exts.clear();
        self.fetching.clear();
    }

    /// 标记开始拉取（幂等：已在拉取中则忽略）。
    pub fn begin_fetch(&mut self, ext_id: &str) {
        if self.state(ext_id).is_none() {
            self.fetching.insert(ext_id.to_string());
        }
    }

    /// 回填拉取结果。`templates` 非空 → `Ready`（具备兜底能力）；空 → `Exhausted`
    /// （协议 §6.2：**空数组表示无兜底能力**，宿主以此判定 fresh/不再拉取）。
    pub fn store(&mut self, ext_id: &str, name: &str, templates: Vec<CommandItem>) {
        self.fetching.remove(ext_id);
        // 已在 Exhausted/Ready 的直接覆盖为最新结果（幂等回填）
        let state = if templates.is_empty() {
            ExtState::Exhausted
        } else {
            ExtState::Ready {
                name: name.to_string(),
                templates,
            }
        };
        match self.exts.iter_mut().find(|(id, _)| id == ext_id) {
            Some((_, s)) => *s = state,
            None => self.exts.push((ext_id.to_string(), state)),
        }
    }

    /// 拉取失败（超时/进程退出/协议错误）→ 视为无兜底（本会话不重试），
    /// 避免每次无匹配都触发对坏扩展的 RPC。
    pub fn store_failure(&mut self, ext_id: &str) {
        self.store(ext_id, "", Vec::new());
    }

    /// 该扩展当前状态（None = 未登记，即 Unknown）。
    fn state(&self, ext_id: &str) -> Option<&ExtState> {
        self.exts
            .iter()
            .find(|(id, _)| id == ext_id)
            .map(|(_, s)| s)
    }

    /// 当前处于 Ready 的扩展是否为空（无可渲染的兜底模板）。
    pub fn is_empty(&self) -> bool {
        !self
            .exts
            .iter()
            .any(|(_, s)| matches!(s, ExtState::Ready { .. }))
    }

    /// 某扩展已缓存的模板条数（0 = 未 Ready，诊断日志用）。
    pub fn template_count(&self, ext_id: &str) -> usize {
        match self.state(ext_id) {
            Some(ExtState::Ready { templates, .. }) => templates.len(),
            _ => 0,
        }
    }

    /// 该扩展的 `command_id` 是否为其兜底**模板** id（协议 §6.2）。
    ///
    /// 用途（L5 修复）：兜底模板**不在**扩展的顶层命令注册表内，而协议 §6.4
    /// 的 `get_command` 只查顶层命令（`dd-ext/src/lib.rs`）→ 对模板 id 必然
    /// 返回 `null`。桩复热链路（`start_invoke_reheat` / `fetch_page_reheat`）
    /// 据此跳过校验直接执行，否则扩展被 LRU 驱逐成 stub 后点兜底项**必然失败**
    /// （报「命令已失效」且 invoke 根本没发出）。
    ///
    /// 仅对 `Ready` 态生效：`Exhausted`（无兜底）/未登记一律 `false`，
    /// 常规命令保持 §6.4 的陈旧校验语义不变。
    pub fn contains_template(&self, ext_id: &str, command_id: &str) -> bool {
        match self.state(ext_id) {
            Some(ExtState::Ready { templates, .. }) => templates.iter().any(|t| t.id == command_id),
            _ => false,
        }
    }

    /// 按当前查询渲染全部 Ready 模板为 [`PanelItem`]（`title` 中 `{query}` →
    /// 真实搜索词）。空查询不调用（调用方保证 query 非空时才展示兜底）。
    /// `lang` 传入为当前生效语言（v4.14 D40：类别徽标随 GUI 语言切换）。
    pub fn render(&self, query: &str, lang: crate::settings::Lang) -> Vec<PanelItem> {
        let mut out = Vec::new();
        for (ext_id, state) in &self.exts {
            if let ExtState::Ready { name, templates } = state {
                for tmpl in templates {
                    if !fallback_applies(tmpl, query) {
                        continue;
                    }
                    let mut item = aggregator::to_panel_item(tmpl, ext_id, name, lang);
                    item.title = render_title(&item.title, query);
                    out.push(item);
                }
            }
        }
        out
    }
}

/// 该兜底模板是否适用于当前查询（纯函数，标签语义见 [`FALLBACK_TAG_EXPR`] /
/// [`FALLBACK_TAG_CMD`]；未知标签不影响展示）。
pub fn fallback_applies(tmpl: &CommandItem, query: &str) -> bool {
    let tags = tmpl.tags.as_deref().unwrap_or(&[]);
    if tags.iter().any(|t| t == FALLBACK_TAG_EXPR) && !looks_like_expression(query) {
        return false;
    }
    if tags.iter().any(|t| t == FALLBACK_TAG_CMD) && !looks_like_command(query) {
        return false;
    }
    true
}

/// 查询是否「看起来像表达式」——用于决定「= {query}」兜底项是否展示。
///
/// 保守口径（多给一分会误导，少给一分只是少一条入口）：只认 calc 求值器真的
/// 吃下的字符集（ASCII 算式字符），且**必须**含数字或日期/常量字面量
/// （`today` / `now` / `pi` / `e`）。中文、普通英文单词、纯标点一律不适用。
/// 前导 `=` 按 calc 自身口径剥掉再判（用户会照「= …」提示直接敲 `=1+1`）。
pub fn looks_like_expression(query: &str) -> bool {
    let q = query.trim().trim_start_matches('=').trim_start();
    if q.is_empty() {
        return false;
    }
    if !q.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')' | '.' | ',' | '_' | ' ' | '\t'
            )
    }) {
        return false;
    }
    if q.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    q.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|word| matches!(word, "today" | "now" | "pi" | "e"))
}

/// 查询是否「看起来像命令」——用于决定「运行 {query}」兜底项是否展示。
///
/// 首个词是程序名：必须是 ASCII 且含字母（中文输入不适用；纯数字也不适用），
/// 其后的参数不限（`notepad 测试.txt` 仍然算命令）。
pub fn looks_like_command(query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() || q.chars().any(|c| c.is_control()) {
        return false;
    }
    let first = q.split_whitespace().next().unwrap_or("");
    first.is_ascii() && first.chars().any(|c| c.is_ascii_alphabetic())
}

/// 模板 `title` 渲染：把全部 `{query}` 占位符替换为真实搜索词。
/// 协议 §6.2：占位符约定在 `title`；subtitle/其余字段不替换。
///
/// 特例：`"= "` 开头的模板（calc 兜底 `"= {query}"`）——用户会照兜底提示
/// 直接输入带前导 `=` 的查询（如 `=1+11`），无脑替换会产生 `= =1+11`
/// 双等号（真机反馈）。替换值统一剥掉前导 `=`，与 calc 求值端
/// `query_after_prefix` 的语义一致（求值结果仍 `= 12`）。
pub fn render_title(template: &str, query: &str) -> String {
    let effective = if template.starts_with("= ") {
        let stripped = query.trim_start().trim_start_matches('=').trim_start();
        if stripped.is_empty() {
            // 查询全是 '='：剥无可剥，退回原查询（求值端会给出引导提示）
            query
        } else {
            stripped
        }
    } else {
        query
    };
    template.replace("{query}", effective)
}

/// 在给定客户端上拉取一次兜底模板（协议 §6.2）。供 main.rs 后台线程调用。
///
/// `Err` = 协议/超时/进程故障；`Ok(空)` = 该扩展无兜底能力（正常结果）。
pub fn fetch_fallback_commands(proc: &mut ExtClient) -> Result<Vec<CommandItem>, String> {
    proc.fallback_commands()
        .map_err(|e| match e.as_rpc_error() {
            Some(rpc) if rpc.code == error_codes::EXTENSION_TIMEOUT => {
                "fallback_commands 超时".to_string()
            }
            Some(rpc) => format!("fallback_commands 错误：{}", rpc.message),
            None => format!("fallback_commands 失败：{e}"),
        })
}

#[cfg(test)]
mod tests {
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
            "2+2", "sqrt(2)", "1,5", "2 * 3", "today+1", "0x1F", "pi", "e", "=1+1", "= 2 * 3",
            "1+2.",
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
}
