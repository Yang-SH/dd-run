//! M9 B2：内置扩展 in-process 适配器。
//!
//! 与 [`dd_host::process::ExtensionProcess`]（子进程 JSON-RPC 客户端）**同语义**的
//! 调用接口，但底层直接调用 [`dd_ext::serve_line`]（纯函数，见 `dd-ext/src/lib.rs`）
//! —— 不 spawn 子进程、不物化磁盘 exe、不走 stdin/stdout 通道。仅内置扩展使用
//! （Windows 另含 filesearch；设计稿范围），第三方 / sidecar 仍走 `ExtensionProcess` 子进程。
//!
//! ## R1 等价性不变式
//!
//! 宿主侧内置扩展 exe 的 `run` 主循环（`dd-ext/src/lib.rs`）就是：
//!
//! ```text
//! for frame in decoder.push(bytes) {
//!     let (outs, _) = serve_line(spec, &frame.line);
//!     for o in outs { send(o); }   // send = NDJSON 成帧 + 写 stdout
//! }
//! ```
//!
//! 即子进程 stdout 上的消息 = `serve_line` 返回的 `Vec<serde_json::Value>` 逐条
//! NDJSON 成帧。**本适配器把 `serve_line` 的返回值用与 `ExtensionProcess` 同一套
//! [`dd_host::process::classify`] 判别路由**到「响应 / `host/*` 请求 / `items_changed`
//! 通知」总线，因此宿主侧看到的 in-process 行为与 subprocess **逐字节等价**（见
//! 模块底部 `#[cfg(test)]` 的 parity 测试）。
//!
//! ## 崩溃策略
//!
//! 每次 `serve_line` 调用以 [`std::panic::catch_unwind`] 包裹。内置扩展 panic →
//! 该次调用返回 `ProtocolError::Rpc(INTERNAL_ERROR)`，宿主存活、可重试（M9 R2：
//! catch_unwind 仅挡 unwinding panic；内置同源可信）。

use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::sync::{LazyLock, Mutex};

use dd_ext::{serve_line, ExtensionSpec};
use dd_host::manifest::{current_platform, HOST_CAPABILITIES};
use dd_host::process::{
    route_messages, CloseError, ProtocolError, DIAGNOSTIC_BUS_CAP, HOST_REQUESTS_CAP,
};
use dd_protocol::framing::DEFAULT_MAX_MESSAGE_BYTES;
use dd_protocol::messages::{
    error_codes, CommandListResult, GetCommandParams, GetCommandResult, GetItemsParams,
    GetItemsResult, HostInfo, InitializeParams, InitializeResult, InvokeParams, ItemsChangedParams,
    RawMessage, RpcError, TransportInfo, JSONRPC_VERSION,
};
use dd_protocol::methods::{
    METHOD_CLOSE, METHOD_FALLBACK_COMMANDS, METHOD_GET_COMMAND, METHOD_GET_ITEMS,
    METHOD_INITIALIZE, METHOD_INVOKE, METHOD_TOP_LEVEL_COMMANDS, NOTIFY_ITEMS_CHANGED,
};
use dd_protocol::model::{CommandItem, CommandResult};

/// 一次 in-process 调用（无子进程）。状态字段与 [`dd_host::process::ExtensionProcess`]
/// 完全对应，保证宿主侧路由逻辑一致。
pub struct InProcessExtension {
    spec: ExtensionSpec,
    next_id: u64,
    /// `items_changed` / `initialized` 等通知（§7.1 / §5.2）。
    /// **事件语义**：由 [`Self::poll_notifications`] 消费式取走（drain），
    /// 非账本——若只增不清，既无界增长又会被每帧轮询重扫重触发。
    pub notifications: Vec<RawMessage>,
    /// 扩展反向发出的 `host/*` 请求（§7.4），由 UI 层 `drain_host_requests` 取走执行。
    pub host_requests: Vec<RawMessage>,
    /// §3.3：未匹配到 in-flight 请求的响应，记日志用（无消费方，有界截断保留最近
    /// [`DIAGNOSTIC_BUS_CAP`] 条——与子进程路径同口径）。
    pub unmatched: Vec<RawMessage>,
}

impl InProcessExtension {
    /// 由运行期构造的 [`ExtensionSpec`] 建立 in-process 扩展（D1：`builtin_specs()`）。
    pub fn new(spec: ExtensionSpec) -> Self {
        Self {
            spec,
            next_id: 1,
            notifications: Vec::new(),
            host_requests: Vec::new(),
            unmatched: Vec::new(),
        }
    }

    /// 清单 id（= `spec.id`）。
    pub fn id(&self) -> &str {
        self.spec.id
    }

    /// §5.1 握手 + §5.3 版本协商（与 `ExtensionProcess::initialize` 同语义）。
    pub fn initialize(
        &mut self,
        protocol_version: &str,
        host_version: &str,
    ) -> Result<InitializeResult, ProtocolError> {
        let params = InitializeParams {
            protocol_version: protocol_version.to_string(),
            host: HostInfo {
                name: "dd-run".to_string(),
                version: host_version.to_string(),
                platform: current_platform().to_string(),
            },
            transport: TransportInfo {
                framing: "ndjson".to_string(),
                max_message_bytes: DEFAULT_MAX_MESSAGE_BYTES as u64,
            },
            capabilities: HOST_CAPABILITIES.iter().map(|s| (*s).to_string()).collect(),
            locale: None,
        };
        let value = self.call(METHOD_INITIALIZE, serde_json::to_value(params)?)?;
        let result: InitializeResult = serde_json::from_value(value)?;

        let bad = || ProtocolError::BadProtocolVersion {
            got: result.protocol_version.clone(),
            requested: protocol_version.to_string(),
        };
        let got =
            dd_host::process::parse_protocol_version(&result.protocol_version).ok_or_else(bad)?;
        let requested =
            dd_host::process::parse_protocol_version(protocol_version).ok_or_else(bad)?;
        if got > requested {
            return Err(bad());
        }
        Ok(result)
    }

    /// §6.1 取首屏顶层命令。
    pub fn top_level_commands(&mut self) -> Result<Vec<CommandItem>, ProtocolError> {
        let value = self.call(METHOD_TOP_LEVEL_COMMANDS, serde_json::json!({}))?;
        let result: CommandListResult = serde_json::from_value(value)?;
        Ok(result.commands)
    }

    /// §6.2 兜底命令模板。
    pub fn fallback_commands(&mut self) -> Result<Vec<CommandItem>, ProtocolError> {
        let value = self.call(METHOD_FALLBACK_COMMANDS, serde_json::json!({}))?;
        let result: CommandListResult = serde_json::from_value(value)?;
        Ok(result.commands)
    }

    /// §6.4 按 id 取回真实命令（`Ok(None)` = 扩展答复 `command: null`，正常结果）。
    pub fn get_command(&mut self, id: &str) -> Result<Option<CommandItem>, ProtocolError> {
        let value = self.call(
            METHOD_GET_COMMAND,
            serde_json::to_value(GetCommandParams { id: id.to_string() })?,
        )?;
        let result: GetCommandResult = serde_json::from_value(value)?;
        Ok(result.command)
    }

    /// §6.3 拉取整页项（协议全量，宿主侧二次过滤见 [`crate::state`]）。
    pub fn get_items(
        &mut self,
        page_id: &str,
        search_text: Option<&str>,
    ) -> Result<GetItemsResult, ProtocolError> {
        let params = GetItemsParams {
            page_id: page_id.to_string(),
            search_text: search_text.map(|s| s.to_string()),
        };
        let value = self.call(METHOD_GET_ITEMS, serde_json::to_value(params)?)?;
        let result: GetItemsResult = serde_json::from_value(value)?;
        Ok(result)
    }

    /// §6.5 执行一条命令，返回 §8.3 `CommandResult`。
    pub fn invoke(&mut self, params: &InvokeParams) -> Result<CommandResult, ProtocolError> {
        let value = self.call(METHOD_INVOKE, serde_json::to_value(params)?)?;
        let result: CommandResult = serde_json::from_value(value)?;
        Ok(result)
    }

    /// §6.6 优雅关闭：in-process 无进程可退，noop（保留接口对称，仍触发 handler 以贴合协议）。
    pub fn close(self) -> Result<(), CloseError> {
        let line = serde_json::to_string(&serde_json::json!({
            "jsonrpc": JSONRPC_VERSION,
            "id": 0,
            "method": METHOD_CLOSE,
            "params": {},
        }))
        .expect("序列化 close 请求");
        // 忽略 panic / 结果：in-process 关闭即标记扩展不可用，无进程可杀。
        let _ = catch(&self.spec, &line);
        Ok(())
    }

    /// §7.1 通知轮询（非阻塞）：**取走并清空**积压通知，返回其中 `items_changed`
    /// 的 `page_id`（`None` = 顶层命令变了），语义与 `ExtensionProcess::poll_notifications`
    /// 一致（事件只报告一次，不重复触发）。
    pub fn poll_notifications(&mut self) -> Vec<Option<String>> {
        let notifications = std::mem::take(&mut self.notifications);
        let mut changed = Vec::new();
        for msg in notifications {
            if msg.method.as_deref() == Some(NOTIFY_ITEMS_CHANGED) {
                let page_id = msg
                    .params
                    .as_ref()
                    .and_then(|v| serde_json::from_value::<ItemsChangedParams>(v.clone()).ok())
                    .and_then(|p| p.page_id);
                changed.push(page_id);
            }
        }
        changed
    }

    /// 取走并清空积压的 `host/*` 请求（UI 层消费执行真实副作用）。
    pub fn drain_host_requests(&mut self) -> Vec<RawMessage> {
        std::mem::take(&mut self.host_requests)
    }

    /// 内部：发一次请求并就地路由返回属于该请求的响应（含 host/*、通知副作用记录）。
    ///
    /// 与 `ExtensionProcess::call` 不同：不写 stdin、不读子进程 stdout，而是直接
    /// `serve_line` 拿回消息并路由。协议语义、消息形状、副作用路由完全一致（R1）。
    ///
    /// 注意：`serve_line` 返回的 Vec 中**响应在前、副作用在后**（见 lib.rs `invoke`
    /// 分支），故必须先收齐响应、再把同批次的 `host/*` / 通知全部路由进总线后再返回，
    /// 这与 subprocess 把后续帧缓冲进 `host_requests` / `notifications` 的终态等价。
    fn call(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, ProtocolError> {
        let id = self.next_id;
        self.next_id += 1;
        let request = serde_json::json!({
            "jsonrpc": JSONRPC_VERSION,
            "id": id,
            "method": method,
            "params": params,
        });
        let line = serde_json::to_string(&request).expect("序列化请求");

        // catch_unwind：内置扩展 panic → 宿主存活（M9 R2）。
        let (outputs, _exit) = match catch(&self.spec, &line) {
            Ok(out) => out,
            Err(msg) => {
                return Err(ProtocolError::Rpc(RpcError {
                    code: error_codes::INTERNAL_ERROR,
                    message: format!("内置扩展 panic：{msg}"),
                    data: Some(serde_json::json!({ "ext": self.spec.id })),
                }));
            }
        };

        // 路由规则与子进程路径**共用** `dd_host::process::route_messages`（单一事实
        // 来源；M9 R1 逐字节等价由此保证）。`serve_line` 响应在前、副作用在后，故先把
        // 同批次的 host/* 与通知全部并入总线，再决定返回值。
        let routed = route_messages(id, outputs);
        // R-03：host/* 请求总线 drop-oldest 定容（与子进程路径同口径）——UI 隐藏
        // 期间积压不无界增长；溢出需连续 32 条未被取走的反向请求，记日志留痕。
        self.host_requests.extend(routed.host_requests);
        if self.host_requests.len() > HOST_REQUESTS_CAP {
            let excess = self.host_requests.len() - HOST_REQUESTS_CAP;
            self.host_requests.drain(..excess);
            log::warn!(
                "[dd-gui] in-process 扩展 {} host/* 请求积压超 {} 条，丢弃最旧 {excess} 条",
                self.spec.id,
                HOST_REQUESTS_CAP
            );
        }
        self.notifications.extend(routed.notifications);
        // 诊断总线有界化：通知 / unmatched 无消费方，超容截断保留最近
        //（子进程路径同口径——R-03 顺带把此前缺失的通知截断补齐）
        if self.notifications.len() > DIAGNOSTIC_BUS_CAP {
            self.notifications
                .drain(..self.notifications.len() - DIAGNOSTIC_BUS_CAP);
        }
        self.unmatched.extend(routed.unmatched);
        if self.unmatched.len() > DIAGNOSTIC_BUS_CAP {
            self.unmatched
                .drain(..self.unmatched.len() - DIAGNOSTIC_BUS_CAP);
        }

        match routed.response {
            Some(Ok(value)) => Ok(value),
            Some(Err(err)) => Err(ProtocolError::Rpc(err)),
            None => Err(ProtocolError::Rpc(RpcError {
                code: error_codes::INTERNAL_ERROR,
                message: "serve_line 未返回匹配的响应".to_string(),
                data: Some(serde_json::json!({ "method": method, "ext": self.spec.id })),
            })),
        }
    }
}

/// in-process 扩展**异步通知队列**（2026-12-25，文件搜索并入后新增）。
///
/// 同步调用（`serve_line`）产生的通知仍走 [`InProcessExtension::notifications`]；
/// 后台线程（索引加载完成 / 图标补齐 / 状态机变化）通过
/// [`dd_ext::builtins::filesearch::install_host_notifier`] 推送到本队列，
/// 由 [`crate::ext_client::ExtClient::poll_notifications`] 按扩展 id 排空。
/// 有界（[`INPROC_NOTIFY_CAP`]，超容丢最旧）且相邻同键合并，避免长时间无人
/// 轮询时无界增长或重复触发。
pub(crate) const INPROC_NOTIFY_CAP: usize = 64;

type NotifyEntry = (String, Option<String>);
type NotifyQueue = VecDeque<NotifyEntry>;

static INPROC_NOTIFY: LazyLock<Mutex<NotifyQueue>> = LazyLock::new(|| Mutex::new(VecDeque::new()));

/// 推送一条 in-process 异步通知。
pub fn push_notification(ext_id: &str, page_id: Option<String>) {
    let mut q = INPROC_NOTIFY.lock().unwrap_or_else(|e| e.into_inner());
    let key = (ext_id.to_string(), page_id);
    if q.back() == Some(&key) {
        return;
    }
    if q.len() >= INPROC_NOTIFY_CAP {
        q.pop_front();
    }
    q.push_back(key);
}

/// 取走并清空指定扩展的异步通知（保持发生顺序）。
pub fn drain_notifications(ext_id: &str) -> Vec<Option<String>> {
    let mut q = INPROC_NOTIFY.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    let mut kept = VecDeque::with_capacity(q.len());
    for (id, page_id) in q.drain(..) {
        if id == ext_id {
            out.push(page_id);
        } else {
            kept.push_back((id, page_id));
        }
    }
    *q = kept;
    out
}

/// 为内置文件搜索安装宿主通知出口（幂等）。文案/索引状态机通知由此入队，
/// 不再写 stdout；调用方在聚合启动前与打开内置客户端时均可调用。
pub fn install_filesearch_notifier() {
    dd_ext::builtins::filesearch::install_host_notifier(|page_id| {
        push_notification(crate::app::FILE_SEARCH_EXT_ID, page_id);
    });
}

/// `catch_unwind` 包装的 [`serve_line`]：返回 `Ok((消息, 退出标志))` 或 `Err(panic 信息)`。
fn catch(spec: &ExtensionSpec, line: &str) -> Result<(Vec<serde_json::Value>, bool), String> {
    std::panic::catch_unwind(AssertUnwindSafe(|| serve_line(spec, line))).map_err(|payload| {
        // panic 载荷通常是 &str 或 String；尽量取出可读信息。
        if let Some(s) = payload.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "未知 panic 载荷".to_string()
        }
    })
}

#[cfg(test)]
mod tests;
