use super::*;
use dd_protocol::messages::InvokeContext;
use dd_protocol::model::{CommandRef, Icon, IconKind, Sender};

/// 测试用最小 spec：顶层 2 命令、fallback 1 模板、invoke 分发。
fn spec() -> ExtensionSpec {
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
                        value: "\u{E8C8}".into(),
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
            "fix.echo" => (
                CommandResult::ShowToast {
                    message: format!(
                        "= {}",
                        params
                            .context
                            .as_ref()
                            .and_then(|c| c.query.clone())
                            .unwrap_or_default()
                    ),
                    duration_ms: None,
                },
                Vec::new(),
            ),
            _ => (
                CommandResult::ShowToast {
                    message: "未知".into(),
                    duration_ms: None,
                },
                Vec::new(),
            ),
        },
        pages: None,
    }
}

fn invoke_line(id: &str, query: Option<&str>) -> String {
    serde_json::to_string(&serde_json::json!({
        "jsonrpc": "2.0", "id": 9, "method": "invoke",
        "params": {
            "id": id,
            "sender": "top_level",
            "context": { "query": query }
        }
    }))
    .unwrap()
}

#[test]
fn initialize_returns_spec_fields() {
    let (out, exit) = serve_line(
        &spec(),
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    );
    assert!(!exit);
    assert_eq!(out.len(), 1);
    let result = &out[0]["result"];
    assert_eq!(result["protocol_version"], "1.0");
    assert_eq!(result["provider"]["id"], "com.ddrun.fixture");
    assert_eq!(result["provider"]["display_name"], "Fixture");
    assert_eq!(result["provider"]["frozen"], true);
    assert_eq!(result["provider"]["has_fallback"], true);
    assert_eq!(result["capabilities"], serde_json::json!(["host/open_url"]));
}

#[test]
fn top_level_commands_returns_command_list() {
    let (out, _) = serve_line(
        &spec(),
        r#"{"jsonrpc":"2.0","id":2,"method":"top_level_commands","params":{}}"#,
    );
    let cmds = &out[0]["result"]["commands"];
    assert_eq!(cmds.as_array().unwrap().len(), 2);
    assert_eq!(cmds[0]["id"], "fix.hello");
    assert_eq!(cmds[1]["command"]["kind"], "page");
}

#[test]
fn fallback_commands_returns_templates() {
    let (out, _) = serve_line(
        &spec(),
        r#"{"jsonrpc":"2.0","id":3,"method":"fallback_commands","params":{}}"#,
    );
    let cmds = &out[0]["result"]["commands"];
    assert_eq!(cmds.as_array().unwrap().len(), 1);
    assert_eq!(cmds[0]["id"], "fix.fallback");
    assert_eq!(
        cmds[0]["title"], "Do {query}",
        "{{query}} 占位由宿主渲染替换"
    );
}

#[test]
fn fallback_commands_empty_when_no_fallback() {
    let mut s = spec();
    s.has_fallback = false;
    s.fallback = None;
    let (out, _) = serve_line(
        &s,
        r#"{"jsonrpc":"2.0","id":3,"method":"fallback_commands","params":{}}"#,
    );
    assert_eq!(out[0]["result"]["commands"].as_array().unwrap().len(), 0);
}

#[test]
fn get_command_finds_top_level_or_returns_null() {
    let line = r#"{"jsonrpc":"2.0","id":4,"method":"get_command","params":{"id":"fix.hello"}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["result"]["command"]["id"], "fix.hello");

    let line = r#"{"jsonrpc":"2.0","id":4,"method":"get_command","params":{"id":"fix.missing"}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert!(
        out[0]["result"]["command"].is_null(),
        "找不到 → null（非错误）"
    );
}

#[test]
fn invoke_returns_result_then_effects_in_order() {
    // 结果响应在前，host 请求在后（§3.3 反向请求）
    let (out, _) = serve_line(&spec(), &invoke_line("fix.open", None));
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["result"]["kind"], "Dismiss");
    assert_eq!(out[1]["method"], "host/open_url");
    assert_eq!(out[1]["params"]["url"], "https://example.com");
    assert!(out[1]["id"].is_u64(), "host 请求带自增 id");
    // host 请求与宿主响应的 id 空间独立（扩展侧从此请求 id 之后继续自增）
}

#[test]
fn invoke_carries_query_into_handler() {
    let (out, _) = serve_line(&spec(), &invoke_line("fix.echo", Some("1+1")));
    assert_eq!(out[0]["result"]["kind"], "ShowToast");
    assert_eq!(
        out[0]["result"]["args"]["message"], "= 1+1",
        "context.query 透传"
    );
}

#[test]
fn invoke_items_changed_notification() {
    let (out, _) = serve_line(&spec(), &invoke_line("fix.notify", None));
    assert_eq!(out.len(), 2);
    assert_eq!(out[1]["method"], "items_changed");
    assert_eq!(out[1]["params"]["page_id"], "fix.sub");
    assert!(out[1].get("id").is_none(), "通知无 id");
}

#[test]
fn get_items_unknown_page_returns_32005() {
    let line = r#"{"jsonrpc":"2.0","id":5,"method":"get_items","params":{"page_id":"fix.sub"}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], -32005);
    assert_eq!(out[0]["error"]["data"]["page_id"], "fix.sub");
}

#[test]
fn get_items_page_handler_returns_items_when_registered() {
    use dd_protocol::messages::GetItemsResult;
    let mut s = spec();
    // 非捕获闭包 → 可 coerce 为 `fn` 指针（PageHandler）
    s.pages = Some(|p: &GetItemsParams| {
        assert_eq!(p.page_id, "fix.sub");
        assert_eq!(p.search_text.as_deref(), Some("q"));
        GetItemsResult {
            items: vec![CommandItem {
                id: "p.x".into(),
                title: "X".into(),
                subtitle: None,
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            }],
            has_more_items: false,
            is_loading: false,
        }
    });
    let line = r#"{"jsonrpc":"2.0","id":5,"method":"get_items","params":{"page_id":"fix.sub","search_text":"q"}}"#;
    let (out, _) = serve_line(&s, line);
    assert_eq!(out.len(), 1);
    assert!(
        out[0].get("result").is_some(),
        "有子页 → 返回 result 而非 error"
    );
    assert_eq!(out[0]["result"]["items"][0]["id"], "p.x");
    assert_eq!(out[0]["result"]["has_more_items"], false);
}

#[test]
fn close_returns_result_and_exit_flag() {
    let (out, exit) = serve_line(
        &spec(),
        r#"{"jsonrpc":"2.0","id":7,"method":"close","params":{}}"#,
    );
    assert!(exit, "close 后应退出");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0]["result"], serde_json::json!({}));
}

#[test]
fn unknown_method_returns_32601() {
    let line = r#"{"jsonrpc":"2.0","id":8,"method":"nope","params":{}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::METHOD_NOT_FOUND);
    assert_eq!(out[0]["error"]["data"]["method"], "nope");
}

/// S-11 验收：序列化失败注入 `Err` → 回 `-32603` 错误响应而非 panic。
#[test]
fn serialization_failure_returns_internal_error_not_panic() {
    let s = spec();
    // 构造性失败：借 serde_json 对坏输入的解析错误作为 Err 注入
    let err = serde_json::from_str::<serde_json::Value>("{bad").unwrap_err();
    let resp = make_result_checked(&s, 7, "CommandListResult", Err(err));
    assert_eq!(resp["error"]["code"], error_codes::INTERNAL_ERROR);
    assert_eq!(resp["id"], 7, "错误响应保留原 id");
    assert!(resp.get("result").is_none(), "错误响应不含 result");
    // 正常路径不受影响：Ok 仍回 result
    let ok = make_result_checked(&s, 7, "X", Ok(serde_json::json!({"a": 1})));
    assert_eq!(ok["result"]["a"], 1);
}

#[test]
fn unparsable_line_returns_32700_with_null_id() {
    let (out, _) = serve_line(&spec(), "{not json");
    assert_eq!(out[0]["error"]["code"], error_codes::PARSE_ERROR);
    assert!(out[0]["id"].is_null(), "解析失败 id 为 null（§9.2）");
}

#[test]
fn wrong_jsonrpc_version_returns_32600() {
    let line = r#"{"jsonrpc":"1.0","id":1,"method":"initialize","params":{}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
}

#[test]
fn batch_array_returns_32600_not_32700() {
    // §3.4：批处理数组 → -32600（此前误回 -32700），且非致命（§9.3）
    let line = r#"[{"jsonrpc":"2.0","id":1,"method":"initialize"}]"#;
    let (out, exit) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(out[0]["error"]["data"]["reason"], "batch_array");
    assert!(out[0]["id"].is_null(), "取不到 id → null（§2.3）");
    assert!(!exit, "信封错误非致命");
}

#[test]
fn missing_jsonrpc_returns_32600_and_keeps_id() {
    let line = r#"{"id":4,"method":"top_level_commands","params":{}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(out[0]["error"]["data"]["reason"], "missing_jsonrpc");
    assert_eq!(out[0]["id"], 4, "id 可解析时回带上（§2.3）");
}

#[test]
fn invalid_id_type_returns_32600_with_null_id() {
    let line = r#"{"jsonrpc":"2.0","id":"1","method":"initialize"}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(out[0]["error"]["data"]["reason"], "invalid_id");
    assert!(out[0]["id"].is_null());
}

#[test]
fn non_object_params_returns_32600() {
    let line = r#"{"jsonrpc":"2.0","id":5,"method":"get_items","params":[]}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(out[0]["error"]["data"]["reason"], "non_object_params");
}

#[test]
fn result_and_error_together_returns_32600() {
    let line = r#"{"jsonrpc":"2.0","id":6,"result":{},"error":{"code":-32603,"message":"x"}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(out[0]["error"]["data"]["reason"], "result_and_error");
}

#[test]
fn null_id_response_is_accepted_not_rejected() {
    // ⚠️ 回归：`"id": null` 是本协议自身错误响应的合法形状（§2.3）。
    // 若判为非法，对端收到合法错误响应会被再次判非法 → 往返互喷。
    let line = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
    let (out, exit) = serve_line(&spec(), line);
    assert!(out.is_empty(), "响应不是请求，不应回复：{out:?}");
    assert!(!exit);
}

#[test]
fn invoke_with_bad_params_returns_32602() {
    let line = r#"{"jsonrpc":"2.0","id":9,"method":"invoke","params":{"sender":"top_level"}}"#;
    let (out, _) = serve_line(&spec(), line);
    assert_eq!(out[0]["error"]["code"], error_codes::INVALID_PARAMS);
}

#[test]
fn notifications_and_responses_are_ignored() {
    // 无 method（响应）与无 id（通知）都不分发、不回复
    let resp = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
    let (out, _) = serve_line(&spec(), resp);
    assert!(out.is_empty());

    let note = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;
    let (out, _) = serve_line(&spec(), note);
    assert!(out.is_empty());
}

#[test]
fn invoke_sender_and_context_types_roundtrip() {
    // 确认 InvokeParams 反序列化覆盖 sender 枚举与 context 全字段
    let line = r#"{"jsonrpc":"2.0","id":9,"method":"invoke","params":{"id":"fix.echo","sender":"context_menu","context":{"query":"x","selected_item_id":"fix.hello","confirmed":true}}}"#;
    let parsed: InvokeParams = serde_json::from_str(
        &serde_json::to_string(&serde_json::from_str::<serde_json::Value>(line).unwrap()["params"])
            .unwrap(),
    )
    .unwrap();
    assert_eq!(parsed.sender, Sender::ContextMenu);
    let ctx: InvokeContext = parsed.context.unwrap();
    assert_eq!(ctx.query.as_deref(), Some("x"));
    assert_eq!(ctx.selected_item_id.as_deref(), Some("fix.hello"));
    assert_eq!(ctx.confirmed, Some(true));
}

/// 通知器是全局单例 → 相关用例串行执行（避免并发安装互相覆盖）。
fn notifier_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// E1/C1：未安装发送器时通知为 **no-op**（不 panic、无副作用）。
#[test]
fn notify_without_hook_is_noop() {
    let _g = notifier_test_lock();
    clear_notifier();
    notify_items_changed(Some("files.results".into()));
    notify_items_changed(None);
}

/// E1/C1：安装后**从其他线程**调用也能送达 `page_id` ——
/// 这是文件搜索图标 worker 依赖的契约。
#[test]
fn installed_notifier_receives_page_id_from_other_thread() {
    let _g = notifier_test_lock();
    static GOT: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
    GOT.lock().unwrap().clear();
    install_notifier(|p| GOT.lock().unwrap().push(p));
    std::thread::spawn(|| notify_items_changed(Some("files.results".into())))
        .join()
        .expect("worker 线程不应 panic");
    assert_eq!(
        GOT.lock().unwrap().as_slice(),
        &[Some("files.results".to_string())],
        "后台线程发的通知应原样送达"
    );
    clear_notifier();
    notify_items_changed(Some("not.recorded".into()));
    assert_eq!(GOT.lock().unwrap().len(), 1, "卸载后不得再收到");
}
