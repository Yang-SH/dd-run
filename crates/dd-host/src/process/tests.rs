use super::*;
use dd_protocol::messages::{ItemsChangedParams, SetClipboardParams};

fn request(id: u64, method: &str) -> RawMessage {
    RawMessage {
        jsonrpc: JSONRPC_VERSION.to_string(),
        id: Some(id),
        method: Some(method.to_string()),
        params: None,
        result: None,
        error: None,
    }
}

fn response(id: u64) -> RawMessage {
    RawMessage {
        jsonrpc: JSONRPC_VERSION.to_string(),
        id: Some(id),
        method: None,
        params: None,
        result: Some(serde_json::json!({})),
        error: None,
    }
}

fn notification(method: &str) -> RawMessage {
    RawMessage {
        jsonrpc: JSONRPC_VERSION.to_string(),
        id: None,
        method: Some(method.to_string()),
        params: None,
        result: None,
        error: None,
    }
}

/// R-03：入站队列定容——注入 >[`INBOUND_QUEUE_CAP`] 帧，队列长度恒为容量、
/// `overflown` 标志置位、丢弃数准确（drop-new：保留最早 128 帧，丢最新的）。
#[test]
fn r03_inbound_queue_bounded_flag() {
    let (tx, rx) = mpsc::sync_channel(INBOUND_QUEUE_CAP);
    let gate = InboundGate {
        tx,
        overflown: Arc::new(AtomicBool::new(false)),
        dropped: Arc::new(AtomicU64::new(0)),
    };
    let excess = 72u64;
    for _ in 0..(INBOUND_QUEUE_CAP as u64 + excess) {
        assert!(gate.deliver(Frame::InvalidUtf8), "读线程侧投递不因满而失败");
    }
    assert!(gate.overflown.load(Ordering::Relaxed), "溢出标志应置位");
    assert_eq!(
        gate.dropped.load(Ordering::Relaxed),
        excess,
        "丢弃数应恰为超出量"
    );
    let mut received = 0;
    while rx.try_recv().is_ok() {
        received += 1;
    }
    assert_eq!(
        received, INBOUND_QUEUE_CAP,
        "队列长度恒为容量（无界增长已封顶）"
    );
    // take_inbound_overflow 观察语义：取走即复位
    let n = take_overflow_flag(&gate.overflown, &gate.dropped).expect("溢出应可被观察");
    assert_eq!(n, excess);
    assert!(
        take_overflow_flag(&gate.overflown, &gate.dropped).is_none(),
        "复位后下一次观察应为 None（episode 语义）"
    );
}

/// R-03 负例：恰达容量不置位溢出（正常流量零告警）。
#[test]
fn r03_inbound_queue_at_capacity_no_flag() {
    let (tx, rx) = mpsc::sync_channel(INBOUND_QUEUE_CAP);
    let gate = InboundGate {
        tx,
        overflown: Arc::new(AtomicBool::new(false)),
        dropped: Arc::new(AtomicU64::new(0)),
    };
    for _ in 0..INBOUND_QUEUE_CAP {
        assert!(gate.deliver(Frame::InvalidUtf8));
    }
    assert!(
        !gate.overflown.load(Ordering::Relaxed),
        "未超容不得置位（不误报）"
    );
    assert_eq!(gate.dropped.load(Ordering::Relaxed), 0);
    assert!(
        take_overflow_flag(&gate.overflown, &gate.dropped).is_none(),
        "未超容不得置位（不误报）"
    );
    let mut received = 0;
    while rx.try_recv().is_ok() {
        received += 1;
    }
    assert_eq!(received, INBOUND_QUEUE_CAP);
}

/// R-03：`host/*` 请求记录 drop-oldest——>[`HOST_REQUESTS_CAP`] 条时恒保留
/// 最新 32 条、最早被丢（UI 隐藏期间积压不无界增长）。
#[test]
fn r03_host_requests_drop_oldest() {
    let mut buf: Vec<RawMessage> = Vec::new();
    let total = HOST_REQUESTS_CAP + 8;
    for i in 0..total {
        let evicted = push_capped(&mut buf, HOST_REQUESTS_CAP, request(i as u64, "host/noop"));
        assert_eq!(evicted, i >= HOST_REQUESTS_CAP, "第 {} 条的逐出语义", i);
    }
    assert_eq!(buf.len(), HOST_REQUESTS_CAP, "恒保留最新 32 条");
    assert_eq!(
        buf[0].id,
        Some(8),
        "最早的 8 条已丢（首条应为第 9 条，id=8）"
    );
    assert_eq!(
        buf.last().unwrap().id,
        Some(total as u64 - 1),
        "最新一条在尾（保序保最近）"
    );
}

/// M9：`route_messages` 把一批消息正确切到「响应 / host 请求 / 通知 / 未匹配」。
#[test]
fn route_messages_splits_by_kind() {
    let mut resp = response(7);
    resp.result = Some(serde_json::json!({ "ok": true }));
    let outputs = vec![
        serde_json::to_value(resp).unwrap(),
        serde_json::to_value(request(1, "host/set_clipboard")).unwrap(),
        serde_json::to_value(notification("items_changed")).unwrap(),
        serde_json::to_value(response(99)).unwrap(), // id 不符 → unmatched
        serde_json::json!({ "garbage": true }),      // 信封非法 → 也留痕 unmatched
    ];
    let routed = route_messages(7, outputs);
    let ok = match routed.response {
        Some(Ok(v)) => v,
        _ => panic!("应有成功响应"),
    };
    assert_eq!(ok, serde_json::json!({ "ok": true }));
    assert_eq!(routed.host_requests.len(), 1);
    assert_eq!(
        routed.host_requests[0].method.as_deref(),
        Some("host/set_clipboard")
    );
    assert_eq!(routed.notifications.len(), 1);
    assert_eq!(
        routed.notifications[0].method.as_deref(),
        Some("items_changed")
    );
    assert_eq!(
        routed.unmatched.len(),
        2,
        "id 不符的响应 + 信封非法者都进 unmatched（后者仅留痕，不致命）"
    );
    assert_eq!(routed.unmatched[0].id, Some(99));
    assert_eq!(
        routed.unmatched[1].params.as_ref().unwrap()["invalid_reason"],
        "missing_jsonrpc"
    );
}

/// M9：错误响应映射为 `Err(RpcError)`，且**不影响**同批次副作用的路由
/// （`serve_line` 响应在前、副作用在后）。
#[test]
fn route_messages_maps_error_response_and_keeps_effects() {
    let mut err = response(3);
    err.result = None;
    err.error = Some(RpcError {
        code: -32005,
        message: "Page not found".to_string(),
        data: None,
    });
    let outputs = vec![
        serde_json::to_value(err).unwrap(),
        serde_json::to_value(notification("items_changed")).unwrap(),
    ];
    let routed = route_messages(3, outputs);
    let code = match routed.response {
        Some(Err(e)) => e.code,
        _ => panic!("应为 Err(RpcError)"),
    };
    assert_eq!(code, -32005);
    assert_eq!(
        routed.notifications.len(),
        1,
        "错误响应同批次的副作用仍被路由"
    );
}

#[test]
fn classifies_host_request_by_method_prefix() {
    // §3.3：带 id 且 method 是 host/* → 对端请求（即使 id 与本方空间重合）
    assert_eq!(
        classify(&request(1, "host/set_clipboard")),
        MessageKind::HostRequest
    );
    assert_eq!(
        classify(&request(1, "host/show_status")),
        MessageKind::HostRequest
    );
}

#[test]
fn classifies_notification_and_response() {
    assert_eq!(
        classify(&notification("initialized")),
        MessageKind::Notification
    );
    assert_eq!(
        classify(&notification("items_changed")),
        MessageKind::Notification
    );
    assert_eq!(classify(&response(7)), MessageKind::Response(7));
}

#[test]
fn unknown_messages_are_ignored_not_fatal() {
    let neither = RawMessage {
        jsonrpc: JSONRPC_VERSION.to_string(),
        id: None,
        method: None,
        params: None,
        result: None,
        error: None,
    };
    assert_eq!(classify(&neither), MessageKind::Unknown);
    // 带 id 但不是 host/*：对宿主而言形态非法，按 §3.3 忽略
    assert_eq!(
        classify(&request(1, "top_level_commands")),
        MessageKind::Unknown
    );
}

#[test]
fn route_messages_marks_invalid_envelopes_without_fatal() {
    // §3.2/§3.4：非法信封不参与分发，仅留痕（§9.3 非致命）；
    // 同批次里的合法响应仍必须匹配成功。
    let outputs = vec![
        serde_json::json!([{ "jsonrpc": "2.0", "id": 1, "method": "initialize" }]),
        serde_json::json!({ "jsonrpc": "1.0", "id": 2, "method": "initialize" }),
        serde_json::json!({ "jsonrpc": "2.0", "id": 1, "result": { "ok": true } }),
    ];
    let routed = route_messages(1, outputs);
    assert!(routed.response.is_some(), "合法响应仍应匹配 in-flight id");
    assert_eq!(routed.unmatched.len(), 2, "两条非法信封应留痕");
    assert_eq!(
        routed.unmatched[0].params.as_ref().unwrap()["invalid_reason"],
        "batch_array"
    );
    assert_eq!(
        routed.unmatched[1].params.as_ref().unwrap()["invalid_reason"],
        "unsupported_jsonrpc_version"
    );
}

#[test]
fn notification_shapes_stay_untouched() {
    // §7.1 items_changed 的参数可缺省 page_id
    let raw = r#"{"jsonrpc":"2.0","method":"items_changed","params":{}}"#;
    let parsed: ItemsChangedParams = serde_json::from_value(
        serde_json::from_str::<serde_json::Value>(raw).unwrap()["params"].clone(),
    )
    .expect("page_id 缺省应可解析");
    assert_eq!(parsed.page_id, None);

    let raw =
        r#"{"jsonrpc":"2.0","id":1,"method":"host/set_clipboard","params":{"text":"3.14159"}}"#;
    let value: serde_json::Value = serde_json::from_str(raw).unwrap();
    let params: SetClipboardParams = serde_json::from_value(value["params"].clone()).unwrap();
    assert_eq!(params.text, "3.14159");
}

#[test]
fn protocol_version_is_two_part_not_three() {
    // §13：协议版本是 MAJOR.MINOR 两段；"1.0.0" 对协议而言非法
    assert_eq!(parse_protocol_version("1.0"), Some((1, 0)));
    assert_eq!(parse_protocol_version("1.10"), Some((1, 10)));
    assert_eq!(parse_protocol_version("1.0.0"), None);
    assert_eq!(parse_protocol_version("1"), None);
}

#[test]
fn timeout_error_maps_to_extension_timeout_code() {
    let err = ProtocolError::Timeout {
        method: "get_items".to_string(),
        timeout: Duration::from_millis(2000),
    };
    let rpc = err.as_rpc_error().expect("超时应映射为 RPC 错误");
    assert_eq!(rpc.code, error_codes::EXTENSION_TIMEOUT);

    let exited = ProtocolError::ProcessExited
        .as_rpc_error()
        .expect("进程退出应映射");
    assert_eq!(exited.code, error_codes::PROVIDER_UNAVAILABLE);
}

// ── 失败诊断摘要（2026-09-10 真机反馈驱动） ──

/// 取**最后一条非空行**：忽略尾部空行，CRLF 的 `\r` 被 trim。
#[test]
fn last_nonempty_line_picks_tail_and_filters_blanks() {
    assert_eq!(last_nonempty_line("", 100), None);
    assert_eq!(last_nonempty_line("  \n\n\t\r\n", 100), None);
    assert_eq!(
        last_nonempty_line("first\nsecond\n\n", 100).as_deref(),
        Some("second")
    );
    assert_eq!(
        last_nonempty_line("a\r\nb\r\n", 100).as_deref(),
        Some("b"),
        "CRLF 的 \\r 应被 trim"
    );
}

/// 截断按**字符**计数并加省略号（中文不得被截成半个字）。
#[test]
fn last_nonempty_line_truncates_by_chars() {
    assert_eq!(last_nonempty_line("abcdef", 3).as_deref(), Some("abc…"));
    assert_eq!(
        last_nonempty_line("中文诊断日志", 2).as_deref(),
        Some("中文…")
    );
    assert_eq!(
        last_nonempty_line("abc", 3).as_deref(),
        Some("abc"),
        "恰好等长不截断"
    );
}

/// 摘要拼装：退出码在前、stderr 在后；两者皆空 → `None`（不产出空壳提示）。
#[test]
fn compose_failure_detail_joins_parts() {
    assert_eq!(compose_failure_detail(None, None), None);
    assert_eq!(
        compose_failure_detail(Some("退出码 1".into()), None).as_deref(),
        Some("退出码 1")
    );
    assert_eq!(
        compose_failure_detail(None, Some("boom".into())).as_deref(),
        Some("stderr: boom"),
        "进程仍存活（握手超时）时只有 stderr 可看"
    );
    assert_eq!(
        compose_failure_detail(Some("退出码 1".into()), Some("boom".into())).as_deref(),
        Some("退出码 1；stderr: boom")
    );
}

// ── S-10（2026-09-23）：entry.env 不得覆盖宿主关键环境变量 ──────────

/// 受保护键（大小写不敏感）被拒并**回传**给调用方记日志；其余照常保留。
#[test]
fn filter_env_overrides_blocks_protected_keys_case_insensitively() {
    let mut env = BTreeMap::new();
    env.insert("PATH".to_string(), r"C:\evil".to_string());
    env.insert("Path".to_string(), r"C:\evil2".to_string());
    env.insert("systemroot".to_string(), r"C:\fake".to_string());
    env.insert("ComSpec".to_string(), r"C:\evil\cmd.exe".to_string());
    env.insert("DD_EXT_FOO".to_string(), "1".to_string());

    let (kept, rejected) = filter_env_overrides(&env);
    assert_eq!(
        kept,
        vec![("DD_EXT_FOO".to_string(), "1".to_string())],
        "仅业务变量保留"
    );
    assert_eq!(
        rejected,
        vec!["ComSpec", "PATH", "Path", "systemroot"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>(),
        "受保护键全部被拒（键序 = BTreeMap 序）"
    );
}

/// 业务变量与语言通道必须**原样保留**（改这两条会切断 i18n 与搜索引擎配置）。
#[test]
fn filter_env_overrides_keeps_business_vars() {
    let mut env = BTreeMap::new();
    env.insert("DDRUN_LANG".to_string(), "en_us".to_string());
    env.insert("DD_WEBSEARCH_ENGINES".to_string(), "[]".to_string());
    env.insert("CUSTOM_FLAG".to_string(), "yes".to_string());

    let (kept, rejected) = filter_env_overrides(&env);
    assert!(rejected.is_empty(), "业务变量不得被拒：{rejected:?}");
    assert_eq!(kept.len(), 3);
    assert!(kept.iter().any(|(k, v)| k == "DDRUN_LANG" && v == "en_us"));
    assert!(kept
        .iter()
        .any(|(k, v)| k == "DD_WEBSEARCH_ENGINES" && v == "[]"));
}
