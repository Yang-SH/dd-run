use super::*;
use dd_ext::Effect;
use dd_protocol::model::{CommandRef, Icon, IconKind, Sender};

/// 测试用最小 spec：顶层 2 命令、fallback 1 模板、invoke 分发（含 host 请求与
/// items_changed 副作用）。字段均为 `&'static str`，闭包非捕获可 coerce 为 `fn` 指针。
fn fixture_spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.fixture",
        display_name: "Fixture",
        description: "单测夹具",
        frozen: true,
        has_fallback: true,
        capabilities: &["host/open_url"],
        log_tag: "dd-ext-fixture",
        top_level: || {
            vec![
                CommandItem {
                    id: "fix.hello".into(),
                    title: "Hello".into(),
                    subtitle: None,
                    icon: Some(Icon {
                        kind: IconKind::Glyph,
                        value: "H".into(),
                    }),
                    section: None,
                    tags: None,
                    details: None,
                    text_to_suggest: None,
                    more_commands: None,
                    command: CommandRef::Invoke,
                },
                CommandItem {
                    id: "fix.page".into(),
                    title: "Page".into(),
                    subtitle: None,
                    icon: None,
                    section: None,
                    tags: None,
                    details: None,
                    text_to_suggest: None,
                    more_commands: None,
                    command: CommandRef::Page {
                        page_id: "fix.sub".into(),
                    },
                },
            ]
        },
        fallback: Some(|| {
            vec![CommandItem {
                id: "fix.fallback".into(),
                title: "Do {query}".into(),
                subtitle: None,
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            }]
        }),
        invoke: |params: &InvokeParams| match params.id.as_str() {
            "fix.open" => (
                CommandResult::Dismiss,
                vec![Effect::HostRequest {
                    method: "host/open_url",
                    params: serde_json::json!({ "url": "https://example.com" }),
                }],
            ),
            "fix.notify" => (
                CommandResult::KeepOpen,
                vec![Effect::ItemsChanged {
                    page_id: Some("fix.sub".into()),
                }],
            ),
            _ => (
                CommandResult::ShowToast {
                    message: "未知道具".into(),
                    duration_ms: None,
                },
                Vec::new(),
            ),
        },
        pages: None,
    }
}

fn invoke_line(id: &str) -> String {
    serde_json::to_string(&serde_json::json!({
        "jsonrpc": "2.0", "id": 9, "method": "invoke",
        "params": { "id": id, "sender": "top_level", "context": {} }
    }))
    .unwrap()
}

#[test]
fn initialize_returns_protocol_1_0() {
    let mut ext = InProcessExtension::new(fixture_spec());
    let init = ext.initialize("1.0", "0.1.1").expect("initialize 成功");
    assert_eq!(init.protocol_version, "1.0");
    assert_eq!(init.provider.id, "com.ddrun.fixture");
    assert!(init.capabilities.contains(&"host/open_url".to_string()));
}

#[test]
fn top_level_commands_returns_list() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    let cmds = ext.top_level_commands().expect("top_level 成功");
    assert_eq!(cmds.len(), 2);
    assert_eq!(cmds[0].id, "fix.hello");
}

#[test]
fn invoke_routes_host_request_to_bus() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    let result = ext
        .invoke(&InvokeParams {
            id: "fix.open".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .expect("invoke 成功");
    assert_eq!(result, CommandResult::Dismiss);
    // host/* 请求被记录到总线（与 subprocess 路径一致：UI 层取走执行）
    let reqs = ext.drain_host_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].method.as_deref(), Some("host/open_url"));
    assert_eq!(
        reqs[0].params.as_ref().unwrap()["url"],
        "https://example.com"
    );
    // fix.open 不发 items_changed → 通知总线空
    assert!(ext.poll_notifications().is_empty());
}

#[test]
fn invoke_routes_items_changed_to_bus() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    let result = ext
        .invoke(&InvokeParams {
            id: "fix.notify".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .expect("invoke 成功");
    assert_eq!(result, CommandResult::KeepOpen);
    assert_eq!(ext.poll_notifications(), vec![Some("fix.sub".to_string())]);
    assert!(ext.drain_host_requests().is_empty());
}

/// 通知轮询为**事件语义**（消费式取走）：同一条 `items_changed` 只在第一次
/// poll 报告，后续 poll 为空——若不 drain，每帧轮询会对同一条通知重复触发
/// 刷新（旧实现的隐患：通知 Vec 只增不清 + 每帧全量重扫）。
#[test]
fn poll_notifications_drains_so_events_fire_once() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    ext.invoke(&InvokeParams {
        id: "fix.notify".into(),
        sender: Sender::TopLevel,
        context: None,
    })
    .unwrap();
    assert_eq!(ext.poll_notifications(), vec![Some("fix.sub".to_string())]);
    assert!(ext.poll_notifications().is_empty(), "取走后不得重复报告");
    assert!(ext.notifications.is_empty(), "通知总线应已清空");
}

/// unmatched 诊断总线有界：超容后保留最近 [`DIAGNOSTIC_BUS_CAP`] 条
/// （截断发生在每次 `call` 的路由收尾）。
#[test]
fn unmatched_is_capped_to_diagnostic_bus_cap() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    for i in 0..(DIAGNOSTIC_BUS_CAP as u64 + 10) {
        ext.unmatched.push(RawMessage {
            jsonrpc: "1.0".into(), // 非 2.0 → classify 未匹配
            id: Some(i),
            method: None,
            params: None,
            result: None,
            error: None,
        });
    }
    // 任一次正常 call 的路由收尾都会执行截断
    ext.top_level_commands().unwrap();
    assert!(ext.unmatched.len() <= DIAGNOSTIC_BUS_CAP);
}

#[test]
fn get_items_without_pages_returns_32005() {
    let mut ext = InProcessExtension::new(fixture_spec());
    ext.initialize("1.0", "0.1.1").unwrap();
    let err = ext
        .get_items("fix.sub", None)
        .expect_err("无子页应回 -32005");
    match err {
        ProtocolError::Rpc(rpc) => assert_eq!(rpc.code, error_codes::PAGE_NOT_FOUND),
        _ => panic!("应为 -32005"),
    }
}

// ── R1 逐字节等价：in-process 路由后的消息集 == serve_line 直接产出 ──

/// 测试内路由辅助：**直接复用生产实现** `dd_host::process::route_messages`（单一来源），
/// 返回 (response, host_requests, notifications)，用于与适配器内部状态对比。
///
/// ⚠️ 2026-09-17 修：此前这里是**手工复刻**的 `classify` + `jsonrpc` 检查，与真实
/// `route_messages` 已不同步（它不过 `envelope::validate`、也不收集 `unmatched`，
/// 喂非法信封会静默跳过）——测试结论可能因此失真。改为委托生产路由后，
/// 「宿主怎么路由」只有一处定义。
/// `request_id` 必须与 fixture 请求的 `id` 一致（响应按 id 匹配）。
fn route_serve_line(
    spec: &ExtensionSpec,
    line: &str,
    request_id: u64,
) -> (Option<serde_json::Value>, Vec<RawMessage>, Vec<RawMessage>) {
    let (outputs, _) = serve_line(spec, line);
    let routed = dd_host::process::route_messages(request_id, outputs);
    let response = match routed.response {
        Some(Ok(v)) => Some(v),
        // 错误响应保留错误对象（旧手工版会把它压成 `null`，丢信息）
        Some(Err(e)) => Some(serde_json::json!({ "error": e })),
        None => None,
    };
    (response, routed.host_requests, routed.notifications)
}

#[test]
fn invoke_output_matches_serve_line_byte_for_byte() {
    let spec = fixture_spec();
    let line = invoke_line("fix.open");

    // in-process 适配器
    let mut ext = InProcessExtension::new(spec.clone());
    ext.initialize("1.0", "0.1.1").unwrap();
    let result = ext
        .invoke(&InvokeParams {
            id: "fix.open".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .unwrap();
    let ext_host = ext.drain_host_requests();

    // serve_line 直出（subprocess stdout 的来源）；fixture 请求 id = 9
    let (resp, host, notes) = route_serve_line(&spec, &line, 9);

    // 响应字节一致（响应 id 由宿主侧 next_id 决定，确定性）
    let result_json = serde_json::to_value(&result).unwrap();
    assert_eq!(result_json, resp.unwrap(), "响应 JSON 逐字节一致");
    // host/* 请求：比较 method / params / jsonrpc（UI 实际执行的就是这些）。
    // 注意**不比较 id**——`make_host_request` 用进程级全局计数器（§3.3 两端
    // id 空间独立），同一消息在不同调用次序下 id 不同，属正常；且 subprocess
    // 路径下 `answer_host_request` 记录的也是同一 method/params，与 in-process 等价。
    assert_eq!(ext_host.len(), host.len());
    for (a, b) in ext_host.iter().zip(host.iter()) {
        assert_eq!(a.method, b.method, "host 请求 method 一致");
        assert_eq!(a.params, b.params, "host 请求 params 逐字节一致");
        assert_eq!(a.jsonrpc, b.jsonrpc);
    }
    assert!(notes.is_empty(), "fix.open 不应产生通知");
}

#[test]
fn panic_in_invoke_does_not_propagate_and_marks_failed() {
    let spec = ExtensionSpec {
        id: "com.ddrun.bomb",
        display_name: "Bomb",
        description: "panic 夹具",
        frozen: false,
        has_fallback: false,
        capabilities: &[],
        log_tag: "dd-ext-bomb",
        top_level: || vec![],
        fallback: None,
        invoke: |_| panic!("boom from builtin"),
        pages: None,
    };
    let mut ext = InProcessExtension::new(spec);
    ext.initialize("1.0", "0.1.1").unwrap();
    // panic 被 catch_unwind 捕获 → 返回 Err（宿主存活），而非 unwind 整个线程
    let err = ext
        .invoke(&InvokeParams {
            id: "x".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .expect_err("panic 应映射为 Err");
    match err {
        ProtocolError::Rpc(rpc) => {
            assert_eq!(rpc.code, error_codes::INTERNAL_ERROR);
            assert!(rpc.message.contains("boom"), "错误应含 panic 信息");
        }
        _ => panic!("应为 ProtocolError::Rpc"),
    }
}
