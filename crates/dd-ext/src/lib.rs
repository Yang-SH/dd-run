//! dd-ext —— 共享扩展运行时。
//!
//! 背景与决策：M4 实施决策 **D1-A「共享扩展运行时」**（见 [`docs/m4-record.md`](../../docs/m4-record.md) §0）——
//! 当前注册的内置扩展（Apps / Calc / WebSearch / Shell / Windows，Windows 另含
//! File Search）共用一套协议样板：
//! stdin 主循环、NDJSON 成帧、JSON-RPC 信封解析、方法分发、结果/错误/通知发送。
//! M9 当时的 6 个内置包含 System / Bookmarks；二者自 2026-11-29 起产品停用、实现保留。
//! 当时若其余 5 个扩展手写（`dd-ext-sample` 单文件 ~500 行样板），将产生 ~2500 行重复；
//! 抽到本 crate 后，扩展只声明 [`ExtensionSpec`]（身份 + 命令集合 + invoke 处理器），
//! 产物仍是 1 进程/扩展（ADR-1 子进程隔离不变，见 [`docs/implementation.md`](../../docs/implementation.md) §4）。
//!
//! 契约来源：[`docs/protocol.md`](../../docs/protocol.md)——
//! §2（NDJSON 成帧）、§3（信封与 id 空间）、§5（握手）、§6（host→ext 方法）、
//! §7（ext→host 方法）、§8（数据模型）、§9（错误码）。
//!
//! 支持的方法（host → extension）：
//! - `initialize`（§5.1）：回 [`messages::InitializeResult`]，`provider` 字段取自 [`ExtensionSpec`]；
//! - `top_level_commands`（§6.1）：回 [`spec.top_level`] 的结果；
//! - `fallback_commands`（§6.2）：回 [`spec.fallback`] 的结果（无兜底时回空列表，
//!   不报错——宿主只在 `has_fallback=true` 时才调用，这里做防御）；
//! - `get_command`（§6.4）：按 id 从顶层命令中查找，找不到回 `command: null`（正常结果）；
//! - `invoke`（§6.5）：交 [`spec.invoke`] 处理，成功回 [`model::CommandResult`]，
//!   处理器返回的副作用（host/* 请求、items_changed 通知）在响应**之后**按序发出；
//! - `get_items`（§6.3）：若扩展声明了 `pages`（`PageHandler`），按 `page_id` +
//!   `search_text` 返回整页项；未声明（`pages: None`，如内置扩展）则回
//!   `-32005 Page not found`；
//! - `close`（§6.6）：回 `{}` 并置退出标志（后置规则 2：尽快自行退出）。
//!
//! 未注册的方法 → `-32601 Method not found`（§9.2）。

use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};

use dd_protocol::envelope::{self, error_response, Envelope};
use dd_protocol::framing::{encode, Decoder, Frame};
use dd_protocol::messages::{
    error_codes, CommandListResult, GetCommandParams, GetCommandResult, GetItemsParams,
    GetItemsResult, InitializeResult, InvokeParams, ProviderInfo, JSONRPC_VERSION,
};
use dd_protocol::methods::{
    METHOD_CLOSE, METHOD_FALLBACK_COMMANDS, METHOD_GET_COMMAND, METHOD_GET_ITEMS,
    METHOD_INITIALIZE, METHOD_INVOKE, METHOD_TOP_LEVEL_COMMANDS, NOTIFY_ITEMS_CHANGED,
};
use dd_protocol::model::{CommandItem, CommandResult};

/// 跨 crate `file://` URL 编解码契约（文件搜索编码，宿主解码）。
pub mod file_url;
/// 内置扩展轻量 i18n（批次 D）：环境注入生效语言，按 zh/en 选文案。
pub mod i18n;

/// 本地索引扫描范围（宿主设置与搜索 sidecar 共享）。
pub mod index_scope;

/// M9：内置扩展集合（集中 5 个 `ExtensionSpec`，运行期按生效语言构造；
/// 原各 `bin/*.rs` 的 `spec()` 已上移至此）。宿主（dd-gui）经 `builtin_specs()`
/// 拿到规格做 in-process 调用。
pub mod builtins;

/// 零依赖 PNG 编码器（E2，2026-09-19）：RGBA8 → PNG 字节流。
/// 仅为剥掉 `image[png]` 依赖（实测 sidecar −96,768 B）；正确性由单测用
/// `image`（dev-dependency）解码比对保证。
pub mod png;

/// 共享图标管线（2026-09-19）：Windows Shell 图标 → PNG → 落盘缓存。
/// 使用者：`builtins::apps`（应用图标 48px）与 `bin/search`（文件类型图标 32px）。
/// 上移原因见模块文档（同一管线含 4 处真机坑，双份实现易漂移）。
pub mod shell_icon;

/// Shell 启动原语（安全加固 S-01，2026-09-23）：`ShellExecuteW(open)` 取代
/// `cmd /C start <不受信>`，消除「Rust 参数引号 ↔ cmd.exe 解析」错配导致的命令注入。
/// 使用者：`builtins::apps` 的 `.lnk` / 协议 URL 启动路径。
pub mod win_launch;

/// §5.3：扩展回"不高于宿主所发版本"的版本；v1.0 阶段恒为 `"1.0"`。
pub const PROTOCOL_VERSION: &str = "1.0";

/// §7.1 `items_changed` 的**跨线程发送器**（2026-09-19，文件搜索图标后台补齐）。
///
/// 背景：`run()` 的主循环**阻塞在 stdin 读**上，扩展侧后台线程（如文件搜索的图标
/// worker）若不能自行写 stdout，通知就只能等「下一次请求」捎带 —— 那会把「图标自动
/// 补齐」退化成「下次输入才补齐」。故 `run()` 启动时经 [`install_notifier`] 注入共享
/// stdout 写入器，任意线程可调 [`notify_items_changed`]；未安装（单测 / 非 `run()`）
/// 时为 **no-op**（不影响任何既有行为）。
///
/// 不变量：写入器内部持 `Mutex`，`write_all` + `flush` 在同一临界区完成 →
/// 后台通知与请求响应**不会交错**（§2.2 一行一条消息）。
type Notifier = dyn Fn(Option<String>) + Send + Sync + 'static;

/// 共享 stdout：主循环与后台通知共用同一把锁。
pub(crate) type SharedOut = std::sync::Arc<std::sync::Mutex<std::io::Stdout>>;

static NOTIFIER: std::sync::Mutex<Option<std::sync::Arc<Notifier>>> = std::sync::Mutex::new(None);

/// 安装通知发送器（由 [`run`] 调用；**覆盖式**，便于单测重置）。
pub fn install_notifier(f: impl Fn(Option<String>) + Send + Sync + 'static) {
    if let Ok(mut g) = NOTIFIER.lock() {
        *g = Some(std::sync::Arc::new(f));
    }
}

/// 卸载通知发送器（进程收尾 / 单测重置用）。
pub fn clear_notifier() {
    if let Ok(mut g) = NOTIFIER.lock() {
        *g = None;
    }
}

/// §7.1：从**任意线程**发 `items_changed`（未安装发送器时 no-op）。
pub fn notify_items_changed(page_id: Option<String>) {
    let f = NOTIFIER
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(std::sync::Arc::clone));
    if let Some(f) = f {
        f(page_id);
    }
}

/// 一次 `invoke` 的副作用（在成功响应**之后**按序发给宿主）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// §3.3 / §7.2–§7.4：扩展 → 宿主请求（`host/*`）。宿主应答并记录，本运行时不等待。
    HostRequest {
        method: &'static str,
        params: serde_json::Value,
    },
    /// §7.1：通知宿主"某页/顶层集合变了"（不携带数据，宿主自行全量重拉）。
    ItemsChanged { page_id: Option<String> },
}

/// `invoke` 处理器：返回命令结果与副作用。
///
/// 与 `dd-ext-sample` 的"处理器内直写 stdout"不同，本模型是**纯函数**——
/// 副作用集中返回、由运行时统一发送，便于单测与保证发送顺序（响应先于副作用）。
pub type InvokeHandler = fn(&InvokeParams) -> (CommandResult, Vec<Effect>);

/// 顶层 / 兜底命令集合的构造器（无状态纯函数）。
pub type ListHandler = fn() -> Vec<CommandItem>;

/// 子页内容构造器（§6.3 `get_items`）：按 `page_id` + `search_text` 返回整页项。
///
/// 协议 §6.3 已定义 `get_items` 方法，本运行时此前未提供注册点（内置扩展
/// 均无子页，一律回 `-32005`）。新增 `PageHandler` 仅是"补齐协议合规"，**不改
/// 协议**——有子页的扩展（如文件搜索）声明 `pages: Some(handler)` 即可。
pub type PageHandler = fn(&GetItemsParams) -> GetItemsResult;

/// 一个扩展的完整声明（id / 展示信息 / 特性 / 命令集合 / invoke 处理器）。
#[derive(Debug, Clone)]
pub struct ExtensionSpec {
    /// 必须与宿主侧清单的 `id` 一致（清单 schema §8：不一致时宿主以清单为准并记警告）。
    pub id: &'static str,
    pub display_name: &'static str,
    /// 一句话描述（详情面板 / 诊断用）。
    pub description: &'static str,
    /// §5.1 `provider.frozen`：顶层命令是否可磁盘缓存（manifest `frozen` 的预期值一致）。
    pub frozen: bool,
    /// §5.1 `provider.has_fallback`：是否有兜底命令；`true` 时宿主**必须**视为 fresh。
    pub has_fallback: bool,
    /// 扩展需要用到（会在反向请求中发出）的 `host/*` 方法名集合（§7.4 能力前置）。
    pub capabilities: &'static [&'static str],
    /// 日志前缀（stderr），如 `"dd-ext-calc"`——每扩展一个进程，便于区分诊断。
    pub log_tag: &'static str,
    /// §6.1：顶层命令（首屏聚合）。
    pub top_level: ListHandler,
    /// §6.2：兜底命令**模板**。命令 `title` 中可含 `{query}` 占位符，
    /// 由宿主渲染时替换为当前搜索词；invoke 时经 `context.query` 携带原始搜索词。
    /// `None` 表示无兜底（等价 `has_fallback=false`）。
    pub fallback: Option<ListHandler>,
    /// §6.5：命令执行。按 `params.id`（+ `context.query`）分派到具体行为。
    pub invoke: InvokeHandler,
    /// §6.3：子页内容构造器。`None` 表示无子页（运行时回 `-32005`）。
    pub pages: Option<PageHandler>,
}

/// 运行扩展主循环（进程入口）：读 stdin 的 NDJSON，逐条响应，直到 `close` 或 stdin EOF。
///
/// 内置扩展已全部 in-process 注册；本入口仅保留给 `dd-ext-system`（retired 回归）
/// 与自建进程模式扩展。
pub fn run(spec: &ExtensionSpec) {
    // O4：扩展子进程装配日志后端（恒 stderr——§2.5 规定 stdout 只出协议消息）。
    dd_protocol::logging::init();

    let mut stdin = io::stdin().lock();
    // 共享 stdout：主循环与后台通知（[`notify_items_changed`]）共用同一把锁，
    // 保证「一次 write_all + flush」不被交错（§2.2）。
    let stdout: SharedOut = Arc::new(Mutex::new(io::stdout()));
    {
        let tag = spec.log_tag;
        let out = Arc::clone(&stdout);
        install_notifier(move |page_id| {
            let msg = make_items_changed(tag, page_id);
            write_message(&out, tag, &msg);
        });
    }

    log(spec, "已启动，等待 initialize");

    let mut decoder = Decoder::with_default_limit();
    let mut buf = [0u8; 4096];
    loop {
        match stdin.read(&mut buf) {
            Ok(0) => break, // stdin EOF：宿主已关闭管道
            Ok(n) => {
                let mut should_exit = false;
                for frame in decoder.push(&buf[..n]) {
                    match frame {
                        Frame::Message(line) => {
                            let (outputs, exit) = serve_line(spec, &line);
                            for msg in outputs {
                                write_message(&stdout, spec.log_tag, &msg);
                            }
                            should_exit |= exit;
                        }
                        // §2.3 + §9.3：超限帧 → 回 `-32600`（id 无法可靠取得，用 `null`）
                        // 并**关闭连接**（退出进程）——继续读取会导致流错位。
                        Frame::TooLarge { size, max } => {
                            log(
                                spec,
                                &format!("单条消息 {size} 字节超过上限 {max} 字节，关闭（§2.3）"),
                            );
                            write_message(
                                &stdout,
                                spec.log_tag,
                                &error_response(
                                    None,
                                    error_codes::INVALID_REQUEST,
                                    "Invalid Request",
                                    Some(serde_json::json!({
                                        "reason": "message_too_large",
                                        "size": size,
                                        "max": max,
                                    })),
                                ),
                            );
                            should_exit = true;
                        }
                        // §2.2 规则 6：非 UTF-8 视同无效帧（无对应 JSON-RPC 错误码），丢弃
                        Frame::InvalidUtf8 => log(spec, "收到非 UTF-8 帧，已丢弃（§2.2 规则 6）"),
                    }
                }
                if should_exit {
                    break;
                }
            }
            Err(e) => {
                log(spec, &format!("读取 stdin 失败：{e}"));
                break;
            }
        }
    }
    log(spec, "退出");
    // §6.6：close result 已由 write_message 写出并 flush；Windows 正常返回会走
    // CRT/DLL 卸载清理，高载下偶发超过 1 s 退出窗口（宿主判 ForceKilled）。
    // 协议只要求返回 result 后尽快自行退出，直接以退出码 0 结束进程最稳。
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Threading::TerminateProcess(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            0,
        );
    }
}

/// 处理单行请求（纯函数，便于单测）。返回 `(待发送消息列表, 是否应退出)`。
pub fn serve_line(spec: &ExtensionSpec, line: &str) -> (Vec<serde_json::Value>, bool) {
    let msg = match envelope::validate(line) {
        Envelope::Valid(msg) => msg,
        // §3.2/§3.4 的 `-32600` 与 §9.2 的 `-32700` 由共享校验层判定（单一来源，
        // 与宿主侧逐条一致）：批处理数组、缺 `jsonrpc`、非 `"2.0"`、`id` 类型非法、
        // `params` 非对象、`result`/`error` 并存均在此拦下。回错后连接保持（§9.3 非致命）。
        other => {
            // S-11（2026-09-24）：该分支结构上必有错误响应；万一为 `None`
            //（不应发生）则不回、记日志——serve_line 保持「不 panic」承诺。
            match other.to_error_response() {
                Some(err) => return (vec![err], false),
                None => {
                    log(
                        spec,
                        "envelope 校验失败但无错误响应可回（不应发生），已忽略",
                    );
                    return (Vec::new(), false);
                }
            }
        }
    };

    // §3.3：只有"有 method 且有 id"才是请求；通知与响应本扩展不处理
    let (Some(method), Some(id)) = (msg.method.clone(), msg.id) else {
        return (Vec::new(), false);
    };

    log(spec, &format!("<- {method} (id={id})"));
    match method.as_str() {
        METHOD_INITIALIZE => serve_initialize(spec, id),
        METHOD_TOP_LEVEL_COMMANDS => serve_top_level_commands(spec, id),
        METHOD_FALLBACK_COMMANDS => serve_fallback_commands(spec, id),
        METHOD_GET_COMMAND => serve_get_command(spec, id, msg.params),
        METHOD_INVOKE => serve_invoke(spec, id, msg.params),
        METHOD_GET_ITEMS => serve_get_items(spec, id, msg.params),
        METHOD_CLOSE => {
            // §6.6 后置规则 2：返回 result 后尽快自行退出
            (vec![make_result(id, serde_json::json!({}))], true)
        }
        other => (
            vec![error_response(
                Some(id),
                error_codes::METHOD_NOT_FOUND,
                "Method not found",
                Some(serde_json::json!({ "method": other })),
            )],
            false,
        ),
    }
}

/// `initialize`（§5.1）：把 [`ExtensionSpec`] 投影为 `InitializeResult`。
fn serve_initialize(spec: &ExtensionSpec, id: u64) -> (Vec<serde_json::Value>, bool) {
    let result = make_result_checked(
        spec,
        id,
        "InitializeResult",
        serde_json::to_value(initialize_result(spec)),
    );
    (vec![result], false)
}

/// `top_level_commands`（§6.1）：调用注册的顶层命令构造器。
fn serve_top_level_commands(spec: &ExtensionSpec, id: u64) -> (Vec<serde_json::Value>, bool) {
    let result = make_result_checked(
        spec,
        id,
        "CommandListResult",
        serde_json::to_value(CommandListResult {
            commands: (spec.top_level)(),
        }),
    );
    (vec![result], false)
}

/// `fallback_commands`（§6.2）：无兜底时回空列表（防御——宿主只在
/// has_fallback=true 时调用）。
fn serve_fallback_commands(spec: &ExtensionSpec, id: u64) -> (Vec<serde_json::Value>, bool) {
    let commands = spec.fallback.map(|f| f()).unwrap_or_default();
    log(
        spec,
        &format!("-> fallback_commands => {} 条模板", commands.len()),
    );
    let result = make_result_checked(
        spec,
        id,
        "CommandListResult",
        serde_json::to_value(CommandListResult { commands }),
    );
    (vec![result], false)
}

/// `get_command`（§6.4）：只在顶层命令中查找；找不到 → `command: null`
/// （正常结果，非错误；兜底模板随输入动态生成，无 id 缓存语义，宿主用
/// fallback_commands 重新获取）。
fn serve_get_command(
    spec: &ExtensionSpec,
    id: u64,
    params: Option<serde_json::Value>,
) -> (Vec<serde_json::Value>, bool) {
    let parsed = params.and_then(|v| serde_json::from_value::<GetCommandParams>(v).ok());
    let Some(params) = parsed else {
        return invalid_params(id);
    };
    let command = (spec.top_level)().into_iter().find(|c| c.id == params.id);
    log(
        spec,
        &format!(
            "-> get_command {} => {}",
            params.id,
            if command.is_some() { "found" } else { "null" }
        ),
    );
    let result = make_result_checked(
        spec,
        id,
        "GetCommandResult",
        serde_json::to_value(GetCommandResult { command }),
    );
    (vec![result], false)
}

/// `invoke`（§6.5）：执行命令并把副作用（`host/*` 请求、`items_changed`）
/// 排在结果响应之后输出。
fn serve_invoke(
    spec: &ExtensionSpec,
    id: u64,
    params: Option<serde_json::Value>,
) -> (Vec<serde_json::Value>, bool) {
    let parsed = params.and_then(|v| serde_json::from_value::<InvokeParams>(v).ok());
    let Some(params) = parsed else {
        return invalid_params(id);
    };
    log(
        spec,
        &format!(
            "<- invoke id={} query={:?}",
            params.id,
            params.context.as_ref().and_then(|c| c.query.as_deref())
        ),
    );
    let (result, effects) = (spec.invoke)(&params);
    log(spec, &format!("-> invoke {} => {:?}", params.id, result));
    // S-11：结果序列化失败 → 回 `-32603` 并**跳过全部副作用**
    //（响应都发不出的请求，其 host/* 请求不应继续外发）。
    let serialized = match serde_json::to_value(&result) {
        Ok(v) => v,
        Err(e) => {
            log(
                spec,
                &format!("序列化 CommandResult 失败：{e}（回 -32603）"),
            );
            return (
                vec![error_response(
                    Some(id),
                    error_codes::INTERNAL_ERROR,
                    "Internal error",
                    None,
                )],
                false,
            );
        }
    };
    // 发送顺序：结果响应在前，副作用（host/* 请求、items_changed）在后
    let mut outputs = vec![make_result(id, serialized)];
    for effect in effects {
        match effect {
            Effect::HostRequest { method, params } => {
                outputs.push(make_host_request(spec.log_tag, method, params));
            }
            Effect::ItemsChanged { page_id } => {
                outputs.push(make_items_changed(spec.log_tag, page_id));
            }
        }
    }
    (outputs, false)
}

/// `get_items`（§6.3）：有子页注册点 → 调用 PageHandler 返回整页项；
/// 未声明子页（或参数缺失）→ 维持 `-32005`（内置扩展默认）。
fn serve_get_items(
    spec: &ExtensionSpec,
    id: u64,
    params: Option<serde_json::Value>,
) -> (Vec<serde_json::Value>, bool) {
    let params = params.and_then(|v| serde_json::from_value::<GetItemsParams>(v).ok());
    // 提前取出 page_id 供 -32005 分支记录/回传（params 在 match 中被移动）
    let page_id_for_err = params
        .as_ref()
        .map(|p| p.page_id.clone())
        .unwrap_or_default();
    match (&spec.pages, params) {
        // 有子页注册点 → 调用 PageHandler 返回整页项（协议 §6.3）
        (Some(handler), Some(p)) => {
            let handler_fn = *handler;
            log(spec, &format!("-> get_items {} => 子页", p.page_id));
            (
                vec![make_result_checked(
                    spec,
                    id,
                    "GetItemsResult",
                    serde_json::to_value(handler_fn(&p)),
                )],
                false,
            )
        }
        // 未声明子页（或参数缺失）→ 维持 -32005（内置扩展默认）
        _ => {
            log(
                spec,
                &format!("-> get_items {page_id_for_err} => 无子页（-32005）"),
            );
            (
                vec![error_response(
                    Some(id),
                    error_codes::PAGE_NOT_FOUND,
                    "Page not found",
                    Some(serde_json::json!({ "page_id": page_id_for_err })),
                )],
                false,
            )
        }
    }
}

/// 参数反序列化失败的标准 `-32602` 响应。
fn invalid_params(id: u64) -> (Vec<serde_json::Value>, bool) {
    (
        vec![error_response(
            Some(id),
            error_codes::INVALID_PARAMS,
            "Invalid params",
            None,
        )],
        false,
    )
}

/// §5.1 `initialize` 的成功响应；字段全部取自 [`ExtensionSpec`]。
fn initialize_result(spec: &ExtensionSpec) -> InitializeResult {
    InitializeResult {
        protocol_version: PROTOCOL_VERSION.to_string(),
        provider: ProviderInfo {
            id: spec.id.to_string(),
            display_name: spec.display_name.to_string(),
            frozen: spec.frozen,
            has_fallback: spec.has_fallback,
        },
        // §7.4 能力前置：声明后宿主才会应答对应 host/* 方法
        capabilities: spec.capabilities.iter().map(|s| s.to_string()).collect(),
        timeouts: None,
    }
}

/// §3.3：扩展向宿主发 `host/*` **请求**（带自增 id，等待应答——宿主在 in-flight
/// 等待期间或空闲轮询时应答；本运行时 fire-and-forget，不阻塞主循环）。
fn make_host_request(
    log_tag: &str,
    method: &'static str,
    params: serde_json::Value,
) -> serde_json::Value {
    static REQ_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = REQ_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    log::debug!("[{log_tag}] -> {method} (id={id})");
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "method": method,
        "params": params
    })
}

/// §7.1 `items_changed` 通知；`page_id=None` 表示顶层命令变了。
fn make_items_changed(log_tag: &str, page_id: Option<String>) -> serde_json::Value {
    log::debug!("[{log_tag}] -> {NOTIFY_ITEMS_CHANGED}");
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "method": NOTIFY_ITEMS_CHANGED,
        "params": { "page_id": page_id }
    })
}

fn make_result(id: u64, result: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "jsonrpc": JSONRPC_VERSION, "id": id, "result": result })
}

/// S-11（2026-09-24）：序列化失败不再 panic——回 `-32603 Internal error`
/// 并记日志，保持 [`serve_line`] 的「不 panic」承诺（in-process 与子进程
/// 两侧的稳定性契约，见审计文档 §5 S-11）。
///
/// `value` 显式取 `Result`（而非在内部序列化）：单测可直接注入 `Err`
/// 构造性失败，无需 `#[cfg(test)]` 钩子。
fn make_result_checked(
    spec: &ExtensionSpec,
    id: u64,
    what: &str,
    value: Result<serde_json::Value, serde_json::Error>,
) -> serde_json::Value {
    match value {
        Ok(v) => make_result(id, v),
        Err(e) => {
            log(
                spec,
                &format!("序列化 {what} 失败：{e}（回 -32603 Internal error）"),
            );
            error_response(
                Some(id),
                error_codes::INTERNAL_ERROR,
                "Internal error",
                None,
            )
        }
    }
}

// 注：错误响应构造统一走 `dd_protocol::envelope::error_response`（单一来源，O1）——
// 宿主与扩展两侧的 `-32700`/`-32600` 形状因此由同一份代码保证。

/// §2.2：一行一条紧凑 JSON，以 `\n` 结尾；失败只记日志（§2.5 日志走 stderr）。
///
/// 接受共享 stdout（[`SharedOut`]）：主循环与后台通知走同一条路径，
/// 写与 flush 在同一临界区内完成，避免两条消息字节交错。
fn write_message(out: &SharedOut, log_tag: &str, value: &serde_json::Value) {
    match serde_json::to_string(value) {
        Ok(line) => match encode(&line) {
            Ok(bytes) => {
                if let Ok(mut w) = out.lock() {
                    let _ = w.write_all(&bytes);
                    let _ = w.flush();
                }
            }
            Err(_) => log::debug!("[{log_tag}] 消息内含裸换行，已丢弃（§2.2 规则 2）"),
        },
        Err(e) => log::debug!("[{log_tag}] 序列化失败：{e}"),
    }
}

/// §2.5：日志只走 stderr。
fn log(spec: &ExtensionSpec, message: &str) {
    log::debug!("[{}] {message}", spec.log_tag);
}

#[cfg(test)]
mod tests;
