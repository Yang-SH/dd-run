use super::*;

/// S-07：1 MiB 以内放行。
#[test]
fn clipboard_text_allows_normal_and_boundary_sizes() {
    assert!(clipboard_text_allowed(""));
    assert!(clipboard_text_allowed("hello 剪贴板"));
    // 恰好等于上限：放行（≤ 判据）
    assert!(clipboard_text_allowed(&"a".repeat(MAX_CLIPBOARD_BYTES)));
}

/// S-07：超限拒绝（验收判据「超长文本被拒绝」）。
#[test]
fn clipboard_text_rejects_oversize() {
    assert!(!clipboard_text_allowed(
        &"a".repeat(MAX_CLIPBOARD_BYTES + 1)
    ));
    // 多字节字符按 UTF-8 字节数计（10 万个汉字 ≈ 300 KB，放行；
    // 40 万个汉字 ≈ 1.2 MB，拒绝）
    assert!(clipboard_text_allowed(&"账".repeat(100_000)));
    assert!(!clipboard_text_allowed(&"账".repeat(400_000)));
}

#[test]
fn clipboard_toast_keys_separate_extension_and_host_copy() {
    assert_eq!(
        clipboard_toast_keys(ClipboardOrigin::Extension),
        ("toast.clipboard_written", "toast.clipboard_fail"),
        "扩展 host/set_clipboard 仍走扩展口径"
    );
    assert_eq!(
        clipboard_toast_keys(ClipboardOrigin::Host),
        ("ctx.copied", "toast.copy_fail"),
        "片段等宿主内部复制提示已复制到剪贴板，不冒充扩展写入"
    );
}

/// N13：屏蔽名单片段追加——追加 / 去重（大小写不敏感幂等） / 空名单与
/// 空片段容忍（含逗号的拒绝在调用方，见 `hide_app_in_blocklist`）。
#[test]
fn append_blocklist_fragment_appends_dedups_and_tolerates() {
    assert_eq!(
        append_blocklist_fragment("", "7-Zip").as_deref(),
        Some("7-Zip"),
        "空名单首条"
    );
    assert_eq!(
        append_blocklist_fragment("卸载, update", "7-Zip").as_deref(),
        Some("卸载, update, 7-Zip"),
        "既有片段保留、新片段追加"
    );
    assert_eq!(
        append_blocklist_fragment("7-Zip", "7-zip"),
        None,
        "大小写不敏感幂等"
    );
    assert_eq!(
        append_blocklist_fragment("a ,, b", "c").as_deref(),
        Some("a, b, c"),
        "空片段与多余逗号被规整"
    );
}

/// N14：Ctrl+Enter 分派——路径形态副标题 → Reveal（**形状门控**：应用/
/// 文件/直达/类别缺省行一视同仁）；URL 副标题 → Copy(链接)；无路径形态
/// 应用 → Copy(标题回落)；普通文本行 → Copy(标题)。
#[test]
fn n14_ctrl_enter_kind_dispatch() {
    use CtrlEnterKind as K;
    assert!(matches!(
        ctrl_enter_kind(r"C:\x\y.exe", "App"),
        K::Reveal(_)
    ));
    assert!(matches!(
        ctrl_enter_kind(r"G:\a\报告.txt", "报告"),
        K::Reveal(_)
    ));
    // 真机核对轮修正回归：类别缺省（文件搜索页行）与「直达」类别（N10 行）
    // 携路径副标题 → Reveal（旧类别门控误落 Copy）
    assert!(
        matches!(
            ctrl_enter_kind(r"C:\Users\me\report.txt", "报告"),
            K::Reveal(_)
        ),
        "类别缺省（文件搜索页行）路径 → Reveal"
    );
    assert!(
        matches!(
            ctrl_enter_kind(r"C:\Windows", "打开 C:\\Windows"),
            K::Reveal(_)
        ),
        "直达行路径 → Reveal"
    );
    assert_eq!(
        ctrl_enter_kind("https://example.com", "标题"),
        K::Copy("https://example.com".into()),
        "URL 副标题复制链接"
    );
    assert_eq!(
        ctrl_enter_kind("", "无路径应用"),
        K::Copy("无路径应用".into()),
        "无路径回落复制标题"
    );
    assert_eq!(
        ctrl_enter_kind("计算结果 4", "= 4"),
        K::Copy("= 4".into()),
        "普通文本复制标题"
    );
}
