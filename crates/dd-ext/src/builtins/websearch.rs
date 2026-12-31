//! dd-ext-websearch —— 内置「网络搜索」扩展（`com.ddrun.websearch`，✅ 跨平台）。
//!
//! 功能（M4 A10 核对点：WebSearch 开 URL）：
//! - **顶层**：每个搜索引擎一条入口命令（无关键词时打开引擎主页/搜索页，
//!   用于本轮真机验证 `host/open_url` 链路）；
//! - **兜底**（§6.2）：每引擎一条模板命令 `websearch.<engine>.query`，
//!   `title = "在 <引擎> 搜索 {query}"`——宿主渲染替换 `{query}`；
//! - **invoke**：按命令 id 定位引擎 → 对 `context.query` 做 URL 百分号编码 →
//!   拼搜索 URL → 发 `host/open_url` 请求（§7.4，capabilities 已声明）→ `Dismiss`。
//!
//! **可配置引擎**（2026-09-05；2026-09-12 通道修正）：两条配置通道按优先级——
//! ①宿主 **in-process 内存注入** `set_configured_engines_json`（M9 内置扩展
//! 进程内化后主通道；manifest `entry.env` 仅对 spawn 子进程生效，in-process
//! 读不到进程环境 → 曾被静默忽略）；②进程环境变量 `DD_WEBSEARCH_ENGINES`
//! （JSON 数组 `[{"name":"...","template":"https://…{q}"}]`，见 dd-gui
//! `Settings::search_engines_env`；环境变量通道保留给进程模式扩展与兼容，
//! in-process 下默认不走此通道）。合法 JSON 数组即生效
//! （**空数组 = 全部关闭**，不回落）；非法 JSON / 全部条目非法 / 两者皆缺省
//! 时回落内置默认 5 引擎。协议 v1.0 冻结零字段新增。
//!
//! 编码为手写 RFC 3986 percent-encode（UTF-8），无第三方依赖。
//! 参考实现：[`docs/m4-record.md`](../../docs/m4-record.md) P4 决策（扩展侧先行）。

use crate::{i18n::tr, Effect, ExtensionSpec};
use dd_protocol::messages::InvokeParams;
use dd_protocol::methods::METHOD_HOST_OPEN_URL;
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Icon, IconKind};

/// 单个搜索引擎（运行时持有；来源 = `DD_WEBSEARCH_ENGINES` 配置或内置默认）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Engine {
    /// 命令 id 后缀（`websearch.<suffix>` 与 `websearch.<suffix>.query`），
    /// 由展示名 slug 化 + 去重保证唯一。
    suffix: String,
    name: String,
    /// 主页（顶层无关键词时打开；由模板推导 scheme://host）
    home: String,
    /// 搜索模板（含 `{q}`）
    search: String,
}

impl Engine {
    /// 校验并构造：name 非空、template 含 `{q}` 且以 `http(s)://` 开头。
    fn new(name: &str, template: &str) -> Option<Self> {
        let name = name.trim();
        let template = template.trim();
        if name.is_empty()
            || !template.contains("{q}")
            || !(template.starts_with("http://") || template.starts_with("https://"))
        {
            return None;
        }
        Some(Self {
            suffix: slugify(name),
            name: name.to_string(),
            home: home_of(template),
            search: template.to_string(),
        })
    }
}

/// 内置默认引擎表（与 dd-gui `settings.rs::preset_search_engines` 保持一致；
/// 两侧各自定义——本表是环境变量缺失时的回落值）。
fn builtin_engines() -> Vec<Engine> {
    [
        ("google", "Google", "https://www.google.com/search?q={q}"),
        ("bing", "Bing", "https://www.bing.com/search?q={q}"),
        ("baidu", "Baidu", "https://www.baidu.com/s?wd={q}"),
        ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={q}"),
        ("github", "GitHub", "https://github.com/search?q={q}"),
    ]
    .iter()
    .map(|(suffix, name, search)| Engine {
        suffix: (*suffix).to_string(),
        name: (*name).to_string(),
        home: home_of(search),
        search: (*search).to_string(),
    })
    .collect()
}

/// 生效引擎表（解析顺序）：宿主 **in-process 内存注入**（[`set_configured_engines_json`]）
/// → 进程环境变量 `DD_WEBSEARCH_ENGINES` → 内置默认。
///
/// M9 内置扩展进程内化后，manifest `entry.env`（spawn 子进程才注入）对
/// in-process 扩展失效——宿主进程环境从未设置过 `DD_WEBSEARCH_ENGINES`，
/// 配置被静默忽略、永远回落内置全表（2026-09-12 真机反馈）。故新增内存
/// 通道：宿主聚合前直接写入；环境变量通道保留给进程模式扩展与兼容场景
/// （无宿主内存注入时仍读环境变量）。每次调用现读现解析（开销可忽略）。
fn active_engines() -> Vec<Engine> {
    resolve_engines(
        configured_engines_json(),
        std::env::var("DD_WEBSEARCH_ENGINES").ok(),
    )
}

/// 纯解析（便于单测）：`configured` = 宿主内存注入；`env` = 进程环境变量。
/// 注入的合法 JSON 数组**即生效**（含空数组 = 用户全部关闭，不回落默认）；
/// 非法 JSON 才回落下一优先级。
fn resolve_engines(configured: Option<String>, env: Option<String>) -> Vec<Engine> {
    if let Some(text) = configured {
        // 宿主注入的必为自身序列化的合法数组；极端损坏时回落内置表
        return engines_from_json(&text).unwrap_or_else(builtin_engines);
    }
    env.and_then(|text| engines_from_json(&text))
        .unwrap_or_else(builtin_engines)
}

/// 宿主 in-process 注入的引擎配置（`None` = 未注入/已清除）。
static CONFIGURED_ENGINES_JSON: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// 宿主注入/清除引擎配置（in-process 专用；`None` = 清除，回落环境变量/内置表）。
/// 聚合前调用即可，后续 `top_level_commands`/`fallback_commands`/`invoke` 现读。
/// R-06：锁保护的是可整体重建的配置缓存，中毒经 `into_inner()` 续用安全，
/// 不因任何持锁 panic 使 websearch 整会话失效。
pub fn set_configured_engines_json(text: Option<String>) {
    *CONFIGURED_ENGINES_JSON
        .write()
        .unwrap_or_else(|e| e.into_inner()) = text;
}

/// 读取当前内存注入的引擎配置快照。
fn configured_engines_json() -> Option<String> {
    CONFIGURED_ENGINES_JSON
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// 解析宿主注入的引擎配置 JSON（`[{"name","template"}]`）：
/// 非法条目跳过、suffix 去重；**合法 JSON 数组即生效**——空数组返回
/// `Some(空)`（用户全部关闭，尊重意图不回落默认）；非空数组条目**全部**
/// 非法或非数组/非法 JSON → `None`（回落默认，疑似配置错误）。
fn engines_from_json(text: &str) -> Option<Vec<Engine>> {
    let value = serde_json::from_str::<serde_json::Value>(text).ok()?;
    let arr = value.as_array()?;
    if arr.is_empty() {
        return Some(Vec::new());
    }
    let engines: Vec<Engine> = arr
        .iter()
        .filter_map(|e| {
            Engine::new(
                e.get("name").and_then(|x| x.as_str())?,
                e.get("template").and_then(|x| x.as_str())?,
            )
        })
        .collect();
    if engines.is_empty() {
        return None;
    }
    Some(dedupe_suffixes(engines))
}

/// suffix 去重：重名/同名 slug 依序追加 `-2`、`-3` …，保证命令 id 唯一。
fn dedupe_suffixes(mut engines: Vec<Engine>) -> Vec<Engine> {
    let mut used: Vec<String> = Vec::new();
    for e in &mut engines {
        let base = e.suffix.clone();
        let mut n = 1u32;
        loop {
            let cand = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            if !used.contains(&cand) {
                used.push(cand.clone());
                e.suffix = cand;
                break;
            }
            n += 1;
        }
    }
    engines
}

/// 展示名 → 命令 id slug：小写、ASCII 字母数字保留、空白与 `-_.` 归一为
/// `-`、其余字符（CJK 等）丢弃；结果为空 → `engine`。
/// 例：`DuckDuckGo` → `duckduckgo`、`Stack Overflow` → `stack-overflow`。
fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if (c == ' ' || c == '-' || c == '_' || c == '.') && !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let slug = out.trim_matches('-').to_string();
    if slug.is_empty() {
        "engine".to_string()
    } else {
        slug
    }
}

/// 由搜索模板推导主页 URL：取 `{q}` 前缀、剥掉尾部的 `/ ? & =`，再截到
/// `scheme://host`。例：`https://www.google.com/search?q={q}` →
/// `https://www.google.com`。
fn home_of(template: &str) -> String {
    let base = template.split("{q}").next().unwrap_or(template);
    // origin = scheme://host：从 authority 之后遇到路径/查询/片段分隔符即止。
    let start = base.find("://").map(|i| i + 3).unwrap_or(0);
    match base[start..].find(['/', '?', '#']) {
        Some(j) => base[..start + j].to_string(),
        None => base.to_string(),
    }
}

pub fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.websearch",
        display_name: tr("网络搜索", "Web Search"),
        description: tr(
            "在配置的搜索引擎（默认 Google / Bing / Baidu / DuckDuckGo / GitHub）中搜索",
            "Search with the configured engines (defaults: Google / Bing / Baidu / DuckDuckGo / GitHub)",
        ),
        frozen: true,
        has_fallback: true,
        capabilities: &[METHOD_HOST_OPEN_URL],
        log_tag: "dd-ext-websearch",
        pages: None, // 网络搜索为顶层命令，无子页（§6.3）
        top_level: top_level_commands,
        fallback: Some(fallback_commands),
        invoke: handle_invoke,
    }
}

/// 顶层：每引擎一条入口（无关键词 → 打开主页；subtitle 提示兜底用法）。
fn top_level_commands() -> Vec<CommandItem> {
    active_engines()
        .iter()
        .map(|e| CommandItem {
            id: format!("websearch.{}", e.suffix),
            // 与 subtitle 一致走 `tr`（此前硬编码英文 → 中文模式标题仍显示英文）。
            title: tr("使用 {name} 搜索", "Search with {name}").replace("{name}", &e.name),
            subtitle: Some(
                tr(
                    "打开 {name}（输入关键词后选「在 {name} 搜索 …」结果项）",
                    "Open {name} (type a query, then pick “Search in {name} …”)",
                )
                .replace("{name}", &e.name),
            ),
            icon: Some(Icon {
                kind: IconKind::Glyph,
                value: "\u{E721}".to_string(), // Search
            }),
            section: Some(tr("网络搜索", "Web Search").to_string()),
            tags: Some(vec!["search".to_string(), e.suffix.clone()]),
            details: None,
            text_to_suggest: None,
            more_commands: None,
            command: CommandRef::Invoke,
        })
        .collect()
}

/// 兜底：每引擎一条模板命令（`title` 含 `{query}`，宿主渲染时替换）。
fn fallback_commands() -> Vec<CommandItem> {
    active_engines()
        .iter()
        .map(|e| CommandItem {
            id: format!("websearch.{}.query", e.suffix),
            title: tr("在 {name} 搜索 {query}", "Search {name} for {query}")
                .replace("{name}", &e.name),
            subtitle: Some(tr("{name} 搜索", "{name} Search").replace("{name}", &e.name)),
            icon: Some(Icon {
                kind: IconKind::Glyph,
                value: "\u{E721}".to_string(),
            }),
            section: Some(tr("网络搜索", "Web Search").to_string()),
            tags: None,
            details: None,
            text_to_suggest: None,
            more_commands: None,
            command: CommandRef::Invoke,
        })
        .collect()
}

/// invoke 分发：`websearch.<suffix>`（无 query → 主页）与
/// `websearch.<suffix>.query`（query → 搜索 URL）。
fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
    let query = params
        .context
        .as_ref()
        .and_then(|c| c.query.as_deref())
        .unwrap_or("")
        .trim();

    // 解析命令 id → 引擎
    let id = params.id.as_str();
    let engines = active_engines();
    let engine = engines.iter().find(|e| {
        id == format!("websearch.{}", e.suffix) || id == format!("websearch.{}.query", e.suffix)
    });
    let Some(engine) = engine else {
        return (
            CommandResult::ShowToast {
                message: tr("未知搜索命令：{id}", "Unknown search command: {id}")
                    .replace("{id}", id),
                duration_ms: Some(2_500),
            },
            Vec::new(),
        );
    };

    if query.is_empty() {
        // 顶层入口无关键词 → 打开主页
        return (
            CommandResult::KeepOpen,
            vec![Effect::HostRequest {
                method: METHOD_HOST_OPEN_URL,
                params: serde_json::json!({ "url": engine.home }),
            }],
        );
    }
    let url = engine.search.replace("{q}", &encode_query_component(query));
    (
        // 打开搜索结果后关闭面板
        CommandResult::Dismiss,
        vec![Effect::HostRequest {
            method: METHOD_HOST_OPEN_URL,
            params: serde_json::json!({ "url": url }),
        }],
    )
}

/// RFC 3986 百分号编码（UTF-8 字节；保留 `-_.~` 与非保留字符）。
pub fn encode_query_component(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(*b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests;
