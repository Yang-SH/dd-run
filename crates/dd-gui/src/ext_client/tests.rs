use super::*;
use dd_host::process::TIMEOUT_TOP_LEVEL_COMMANDS;
use dd_protocol::model::{CommandRef, Sender};

/// 最小内置规格夹具（供 in-process 分支验证）。
fn fixture_spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.fixture",
        display_name: "Fixture",
        description: "单测夹具",
        frozen: true,
        has_fallback: false,
        capabilities: &[],
        log_tag: "dd-ext-fixture",
        top_level: || {
            vec![CommandItem {
                id: "fix.hello".into(),
                title: "Hello".into(),
                subtitle: None,
                icon: None,
                section: None,
                tags: None,
                details: None,
                text_to_suggest: None,
                more_commands: None,
                command: CommandRef::Invoke,
            }]
        },
        fallback: None,
        invoke: |_| {
            (
                CommandResult::ShowToast {
                    message: "ok".into(),
                    duration_ms: None,
                },
                Vec::new(),
            )
        },
        pages: None,
    }
}

/// M9 B3：`spec` 命中 → in-process 客户端（**不 spawn 子进程**）；协议调用正常，
/// 且崩溃巡检相关方法对 in-process 恒为"未退出/无诊断"。
#[test]
fn open_with_spec_yields_in_process_client() {
    let (mut client, init) =
        open(Some(fixture_spec()), None).expect("内置 spec 应能打开 in-process 客户端");
    assert!(client.is_in_process(), "spec 命中 → 必须走 in-process 后端");
    assert_eq!(init.provider.id, "com.ddrun.fixture");
    assert_eq!(init.protocol_version, "1.0");

    // 协议调用可用（顶层命令）
    let cmds = client.top_level_commands().expect("top_level 成功");
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].id, "fix.hello");

    // invoke 亦可用
    let result = client
        .invoke(&InvokeParams {
            id: "fix.hello".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .expect("invoke 成功");
    assert_eq!(
        result,
        CommandResult::ShowToast {
            message: "ok".into(),
            duration_ms: None,
        }
    );

    // 无子进程：崩溃巡检相关方法恒为"未退出/无状态/无诊断"
    assert!(!client.has_exited(), "in-process 恒未退出");
    assert!(client.exit_status().is_none());
    assert!(client.failure_detail().is_none());
    assert!(client.poll_notifications().is_empty());
    assert!(client.drain_host_requests().is_empty());
    client.close().expect("in-process close 为 noop");
}

/// 既无 spec 也无 exe → 明确报错（不 panic）。
#[test]
fn open_without_any_source_errors() {
    // 不用 `expect_err`：`ExtClient` 无可 `Debug`（其内含 `ExtensionProcess`），
    // 用 match 取出 Err 侧即可。
    let err = match open(None, None) {
        Ok(_) => panic!("无注册信息应报错"),
        Err(e) => e,
    };
    // C3：结构化变体 + Display 文案契约。
    assert!(
        matches!(err, dd_host::error::LoadError::NoRegistration),
        "应为 NoRegistration，实际 {err:?}"
    );
    assert!(err.to_string().contains("无注册信息"), "got {err}");
}

/// §3.1：in-process 超时按协议方法映射到 `dd_host::process` 既有常量，与子进程路径同口径。
#[test]
fn inprocess_timeout_maps_protocol_table() {
    assert_eq!(
        inprocess_timeout(METHOD_INITIALIZE, None),
        TIMEOUT_INITIALIZE
    );
    assert_eq!(
        inprocess_timeout(METHOD_TOP_LEVEL_COMMANDS, None),
        INPROCESS_CALL_TIMEOUT
    );
    assert!(
        INPROCESS_CALL_TIMEOUT >= TIMEOUT_TOP_LEVEL_COMMANDS,
        "top_level 内置余量不得低于协议默认建议值"
    );
    assert_eq!(
        inprocess_timeout(METHOD_FALLBACK_COMMANDS, None),
        TIMEOUT_FALLBACK_COMMANDS
    );
    assert_eq!(
        inprocess_timeout(METHOD_GET_COMMAND, None),
        TIMEOUT_GET_COMMAND
    );
    assert_eq!(inprocess_timeout(METHOD_GET_ITEMS, None), TIMEOUT_GET_ITEMS);
    assert_eq!(inprocess_timeout(METHOD_INVOKE, None), TIMEOUT_INVOKE);
    // 未知方法回落 `INPROCESS_CALL_TIMEOUT`。
    assert_eq!(
        inprocess_timeout("some_unknown_method", None),
        INPROCESS_CALL_TIMEOUT
    );
}

/// 测试注入的 `timeout_override` 对任意方法都优先返回（生产恒为 `None`）。
#[test]
fn inprocess_timeout_override_wins() {
    let injected = Some(Duration::from_millis(50));
    for method in [
        METHOD_INITIALIZE,
        METHOD_TOP_LEVEL_COMMANDS,
        METHOD_FALLBACK_COMMANDS,
        METHOD_GET_ITEMS,
        METHOD_GET_COMMAND,
        METHOD_INVOKE,
        "some_unknown_method",
    ] {
        assert_eq!(
            inprocess_timeout(method, injected),
            Duration::from_millis(50),
            "方法 {method} 的注入超时应优先生效"
        );
    }
}
