use super::*;

/// M9 B5：内置 id 解析——命中返回规格；未知 id / 无 id → `None`。
#[test]
fn builtin_spec_resolves_only_known_ids() {
    let spec = builtin_spec_by_id(Some("com.ddrun.calc")).expect("calc 应为内置");
    assert_eq!(spec.id, "com.ddrun.calc");
    assert!(builtin_spec_by_id(Some("com.ddrun.nope")).is_none());
    assert!(builtin_spec_by_id(Some("com.example.sample")).is_none());
    assert!(builtin_spec_by_id(None).is_none());
}

/// M9 B5：in-process 后端对内置扩展跑通「握手 → 顶层命令 → 关闭」，
/// 全程不 spawn 子进程（直驱 `serve_line`）。
#[test]
fn in_process_backend_conforms_on_builtin() {
    let spec = builtin_spec_by_id(Some("com.ddrun.calc")).expect("calc 应为内置");
    let mut backend = Backend::InProcess(InProcessExt::new(spec));

    let init = backend
        .initialize(PROTOCOL_VERSION, HOST_VERSION)
        .expect("in-process initialize");
    assert_eq!(init.protocol_version, "1.0");
    assert_eq!(init.provider.id, "com.ddrun.calc");

    let top = call_json(
        &mut backend,
        "top_level_commands",
        serde_json::json!({}),
        process::TIMEOUT_TOP_LEVEL_COMMANDS,
    )
    .expect("top_level_commands");
    assert!(
        top.get("commands").and_then(Value::as_array).is_some(),
        "应返回 commands 数组（§6.1）"
    );

    assert!(backend.stderr().is_empty(), "in-process 无子进程 stderr");
    assert!(backend.close().is_ok(), "in-process close 应成功（noop）");
}

/// M9 B5：`conformance` 对内置扩展端到端**走 in-process 分支**并返回成功。
///
/// 给一个不存在的目录 + `explicit_dir=true`，证明内置分支在**扫描磁盘之前**短路
/// （否则会因目录空/不存在而失败），即确实没有 spawn 子进程、没有扫盘。
#[test]
fn conformance_dispatch_routes_builtin_in_process() {
    let opts = ScanOptions {
        platform: manifest::current_platform().to_string(),
        host_version: HOST_VERSION.to_string(),
        home: manifest::home_dir().unwrap_or_default(),
    };
    let code = conformance(
        Path::new("no-such-dir-for-builtin"),
        &opts,
        true,
        false,
        Some("com.ddrun.calc"),
    );
    assert_eq!(
        code,
        ExitCode::SUCCESS,
        "内置 calc 的 in-process 自检应全绿"
    );
}

/// §6.2 一致性判据的四象限——两个「不一致」方向都必须被拦下。
///
/// 该用例的存在理由：`--conformance` 首版把判据写反（`is_empty() ==
/// has_fallback`），对**完全正确**的示例报了红。纯函数 + 单测消费掉这类反转。
#[test]
fn fallback_consistency_matrix() {
    assert!(
        fallback_is_consistent(1, true),
        "非空 + has_fallback → 一致"
    );
    assert!(fallback_is_consistent(0, false), "空 + 无兜底 → 一致");
    assert!(
        !fallback_is_consistent(1, false),
        "给了兜底项却没声明 has_fallback → 不一致"
    );
    assert!(
        !fallback_is_consistent(0, true),
        "声明了 has_fallback 却没给兜底项 → 不一致"
    );
}

/// §8.3 规定 `CommandResult` 恰 8 种 `kind`，且互不重复。
#[test]
fn result_kinds_cover_all_eight() {
    assert_eq!(RESULT_KINDS.len(), 8, "§8.3 CommandResult 共 8 种");
    let unique: std::collections::HashSet<&str> = RESULT_KINDS.iter().copied().collect();
    assert_eq!(unique.len(), 8, "8 种 kind 不得重复");
}

/// §6.5 的 `invoke` 形状判据——**单层才对**，双层必须被拦下并指名。
///
/// 该用例的存在理由：首版自检器读 `v["result"]["kind"]`，与错误形状吻合，
/// 于是对双层响应的扩展判了绿，直到真机 GUI 才报
/// `非法 JSON-RPC 信封：missing field \`kind\``。
#[test]
fn invoke_result_must_be_single_wrapped() {
    let single = serde_json::json!({
        "kind": "ShowToast",
        "args": {"message": "hi", "duration_ms": 2000}
    });
    assert_eq!(command_result_kind(&single).unwrap(), "ShowToast");

    let double = serde_json::json!({
        "result": {"kind": "ShowToast", "args": {"message": "hi"}}
    });
    let err = command_result_kind(&double).unwrap_err();
    assert!(
        err.contains("多包了一层"),
        "双层必须被指名拦下，实得：{err}"
    );

    let no_kind = serde_json::json!({ "args": {} });
    assert!(command_result_kind(&no_kind).is_err(), "缺 kind 必须报错");

    for not_object in [serde_json::Value::Null, serde_json::json!("ShowToast")] {
        assert!(
            command_result_kind(&not_object).is_err(),
            "非对象必须报错：{not_object}"
        );
    }
}

/// 诊断截断按**字符**计数（中文不应被按字节截断成乱码）。
#[test]
fn tail_slices_by_chars() {
    assert_eq!(tail("abcdef", 3), "def");
    assert_eq!(tail("abc", 5), "abc");
    assert_eq!(tail("", 5), "");
    assert_eq!(tail("中文诊断日志", 2), "日志");
}

/// 加固⑤：缺 section 计数（缺失 / 空白 / null 三形态；非空不计）。
#[test]
fn b5_count_blank_section_shapes() {
    assert_eq!(
        count_blank_section(&[serde_json::json!({"section": "文件"})]),
        0
    );
    assert_eq!(
        count_blank_section(&[serde_json::json!({}), serde_json::json!({"section": "  "})]),
        2,
        "缺失 + 纯空白均计"
    );
    assert_eq!(
        count_blank_section(&[serde_json::json!({"section": null})]),
        1
    );
}

/// 加固⑤ 防漂移：门控用的 `FILES_EXT_ID` 必须与仓库内 sidecar 清单
/// 的 `id` 逐字一致（初版误写 `com.ddrun.search` → 断言恒不触发）。
#[test]
fn b5_files_ext_id_matches_sidecar_manifest() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/extensions.d/com.ddrun.filesearch.json"
    );
    let text = std::fs::read_to_string(path).expect("sidecar 清单应存在（仓库内）");
    let v: Value = serde_json::from_str(&text).expect("清单应为合法 JSON");
    assert_eq!(
        v.get("id").and_then(Value::as_str),
        Some(FILES_EXT_ID),
        "清单 id 与 conformance 门控常量漂移"
    );
}
