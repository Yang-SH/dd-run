use super::*;

fn reason(e: &Envelope) -> InvalidReason {
    match e {
        Envelope::InvalidRequest { reason, .. } => *reason,
        other => panic!("期望 InvalidRequest，实际 {other:?}"),
    }
}

#[test]
fn accepts_request_notification_and_response() {
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"top_level_commands","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"items_changed","params":{"page_id":"calc.history"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"commands":[]}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#,
    ] {
        assert!(
            matches!(validate(line), Envelope::Valid(_)),
            "应判合法：{line}"
        );
    }
}

#[test]
fn accepts_null_id_as_absent() {
    // §2.3：无法确定 id 的错误响应即 `"id": null`，必须判合法（否则往返互喷）。
    let e = validate(r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"x"}}"#);
    match e {
        Envelope::Valid(msg) => assert_eq!(msg.id, None),
        other => panic!("`id: null` 应判合法，实际 {other:?}"),
    }
}

#[test]
fn reports_parse_error_for_non_json() {
    assert_eq!(validate("not json at all"), Envelope::ParseError);
    assert_eq!(validate(""), Envelope::ParseError);
}

#[test]
fn rejects_batch_array() {
    // §3.4：数组 → -32600（不是 -32700）
    assert_eq!(
        reason(&validate(
            r#"[{"jsonrpc":"2.0","id":1,"method":"initialize"}]"#
        )),
        InvalidReason::BatchArray
    );
}

#[test]
fn rejects_non_object_json() {
    assert_eq!(reason(&validate("42")), InvalidReason::NotAnObject);
    assert_eq!(reason(&validate("\"str\"")), InvalidReason::NotAnObject);
}

#[test]
fn rejects_missing_or_wrong_jsonrpc() {
    assert_eq!(
        reason(&validate(r#"{"id":1,"method":"initialize"}"#)),
        InvalidReason::MissingJsonrpc
    );
    assert_eq!(
        reason(&validate(
            r#"{"jsonrpc":"1.0","id":1,"method":"initialize"}"#
        )),
        InvalidReason::UnsupportedJsonrpcVersion
    );
    assert_eq!(
        reason(&validate(r#"{"jsonrpc":2,"id":1,"method":"initialize"}"#)),
        InvalidReason::UnsupportedJsonrpcVersion
    );
}

#[test]
fn rejects_invalid_id_types() {
    for line in [
        r#"{"jsonrpc":"2.0","id":"1","method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","id":-1,"method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","id":1.5,"method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","id":true,"method":"initialize"}"#,
    ] {
        assert_eq!(reason(&validate(line)), InvalidReason::InvalidId, "{line}");
    }
}

#[test]
fn keeps_parsable_id_in_invalid_request() {
    // `jsonrpc` 非法但 id 可解析 → 回错时带上 id（§2.3 只在无法解析时才用 null）
    match validate(r#"{"jsonrpc":"1.0","id":7,"method":"x"}"#) {
        Envelope::InvalidRequest { id, .. } => assert_eq!(id, Some(7)),
        other => panic!("期望 InvalidRequest，实际 {other:?}"),
    }
}

#[test]
fn rejects_invalid_method_params_and_error() {
    assert_eq!(
        reason(&validate(r#"{"jsonrpc":"2.0","id":1,"method":5}"#)),
        InvalidReason::InvalidMethod
    );
    assert_eq!(
        reason(&validate(
            r#"{"jsonrpc":"2.0","id":1,"method":"get_items","params":[]}"#
        )),
        InvalidReason::NonObjectParams
    );
    assert_eq!(
        reason(&validate(r#"{"jsonrpc":"2.0","id":1,"error":"boom"}"#)),
        InvalidReason::InvalidErrorObject
    );
}

#[test]
fn rejects_result_and_error_together() {
    assert_eq!(
        reason(&validate(
            r#"{"jsonrpc":"2.0","id":1,"result":{},"error":{"code":-32603,"message":"x"}}"#
        )),
        InvalidReason::ResultAndError
    );
}

#[test]
fn error_response_shape_follows_section_9_1() {
    let parse = validate("oops").to_error_response().unwrap();
    assert_eq!(parse["jsonrpc"], "2.0");
    assert_eq!(parse["id"], Value::Null);
    assert_eq!(parse["error"]["code"], error_codes::PARSE_ERROR);

    let invalid = validate(r#"[1]"#).to_error_response().unwrap();
    assert_eq!(invalid["id"], Value::Null);
    assert_eq!(invalid["error"]["code"], error_codes::INVALID_REQUEST);
    assert_eq!(invalid["error"]["data"]["reason"], "batch_array");

    // 合法信封不回错
    assert!(validate(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#)
        .to_error_response()
        .is_none());
}
