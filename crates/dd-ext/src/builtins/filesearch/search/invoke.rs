use super::*;

// ─── v3.3 P1：上下文菜单动作（显示所在目录 / 复制路径）────────────────

/// 「显示所在目录」路径合法性（纯函数，单测锚点）。
///
/// S-08（2026-09-24）收紧：路径来自 Everything 索引（文件名可被攻击者构造），
/// 将被拼进 `explorer /select,"<path>"` 的**原始命令行**，故除双引号外一并拒绝：
/// - 双引号 `"`：与手写引号冲突（原始缺陷面）；
/// - 控制字符（含 `\n`/`\r`/`\t` 与 0x7F）：可切断/伪造命令行参数边界；
/// - `%` 与 `^`：cmd 层环境变量展开与转义歧义字符（explorer 命令行经
///   shell 层解析时存在二次解释面）。
///
/// 合法文件名几乎不含 `%`/`^`（误伤面可忽略；确有此类文件时用户仍可
/// 「复制路径」后手工打开）。更彻底的 `SHOpenFolderAndSelectItems` COM
/// 路线（不经命令行）列为后续可选项，未在本轮实施。
pub(crate) fn valid_reveal_path(path: &str) -> bool {
    !path.is_empty()
        && !path
            .chars()
            .any(|c| c == '"' || c == '%' || c == '^' || c.is_control())
}

/// 执行「显示所在目录」。
///
/// Windows 必须 `CommandExt::raw_arg`：Rust 默认给含空格参数自动加引号，与
/// 手写的 `/select,"..."` 引号叠加会导致含空格路径解析异常（§9.2 P1.4 引号坑）。
/// 非 Windows 平台无 explorer 语义，回退打开父目录（xdg-open）。
#[cfg(windows)]
pub(crate) fn spawn_reveal(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !valid_reveal_path(path) {
        return Err(tr("路径不合法", "Invalid path").to_string());
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub(crate) fn spawn_reveal(path: &str) -> Result<(), String> {
    if !valid_reveal_path(path) {
        return Err(tr("路径不合法", "Invalid path").to_string());
    }
    let Some(parent) = std::path::Path::new(path)
        .parent()
        .and_then(|p| p.to_str())
        .map(str::to_string)
    else {
        return Err(tr("路径不合法", "Invalid path").to_string());
    };
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// reveal/copy 的**纯决策**（不执行副作用，单测不拉起 explorer / 不碰剪贴板，
/// §9.3 L1）：前缀 + pid 数字 + pid 在索引中 + `context.selected_item_id`
/// 冗余一致，任一失败即拒绝。成功返回（动作前缀，路径）。
pub(crate) fn resolve_path_action(
    prefix: &'static str,
    pid_str: &str,
    context: Option<&dd_protocol::messages::InvokeContext>,
) -> Result<(&'static str, String), ()> {
    let Ok(pid) = pid_str.parse::<u64>() else {
        return Err(());
    };
    // pid 已嵌入 id；selected_item_id 仅作冗余校验（应指向同 pid 的主命令）
    if let Some(ctx) = context {
        if let Some(sel) = &ctx.selected_item_id {
            if *sel != format!("files.open.{pid}") {
                return Err(());
            }
        }
    }
    let Some(path) = lookup_path(pid) else {
        return Err(());
    };
    if prefix == "files.reveal." && !valid_reveal_path(&path) {
        return Err(());
    }
    Ok((prefix, path))
}

pub(crate) fn handle_invoke(params: &InvokeParams) -> (CommandResult, Vec<Effect>) {
    // v3.3 P1：上下文菜单动作路由（files.reveal.{pid} / files.copy.{pid}）。
    for prefix in ["files.reveal.", "files.copy."] {
        if let Some(pid_str) = params.id.strip_prefix(prefix) {
            return match resolve_path_action(prefix, pid_str, params.context.as_ref()) {
                // 拒绝：明确 Toast，无副作用（§9.2 P1.3）
                Err(()) => (
                    CommandResult::ShowToast {
                        message: tr("路径已失效，请重新搜索", "Path is stale — search again")
                            .to_string(),
                        duration_ms: Some(2000),
                    },
                    Vec::new(),
                ),
                Ok(("files.reveal.", path)) => match spawn_reveal(&path) {
                    Ok(()) => (CommandResult::Dismiss, Vec::new()),
                    Err(e) => (
                        CommandResult::ShowToast {
                            message: tr("打开所在目录失败：", "Failed to reveal: ").to_string()
                                + &e,
                            duration_ms: Some(2500),
                        },
                        Vec::new(),
                    ),
                },
                Ok((_, path)) => (
                    // 复制路径：Toast 先回，剪贴板副作用由运行时在响应后按序发送
                    CommandResult::ShowToast {
                        message: tr("路径已复制", "Path copied").to_string(),
                        duration_ms: Some(2000),
                    },
                    vec![Effect::HostRequest {
                        method: METHOD_HOST_SET_CLIPBOARD,
                        params: serde_json::json!({ "text": path }),
                    }],
                ),
            };
        }
    }
    if let Some(n_str) = params.id.strip_prefix("files.open.") {
        if let Ok(n) = n_str.parse::<u64>() {
            if let Some(path) = lookup_path(n) {
                let url = path_to_file_url(&path);
                return (
                    CommandResult::Dismiss,
                    vec![Effect::HostRequest {
                        method: METHOD_HOST_OPEN_URL,
                        params: serde_json::json!({ "url": url }),
                    }],
                );
            }
        }
    }
    // 静态占位项点击：不落回通用「未知命令」（§7.4 已知边界修复）——给出与该项
    // 含义匹配的提示：hint = 需先输入关键词；guide/error = Everything/错误说明。
    match params.id.as_str() {
        "files.hint" => (
            CommandResult::ShowToast {
                message: tr(
                    "请在搜索框输入关键词后回车",
                    "Type a keyword in the search box and press Enter",
                )
                .to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
        "files.guide" => (
            CommandResult::ShowToast {
                message: guide_toast(everything_disabled()).to_string(),
                duration_ms: Some(3000),
            },
            Vec::new(),
        ),
        "files.index_truncated" => {
            let max = crate::builtins::filesearch::search_index::configured_max_entries();
            (
                CommandResult::ShowToast {
                    message: tr(
                        "本地索引已达 {max} 条上限；可用 DDRUN_INDEX_MAX_ENTRIES 调大后重启",
                        "Local index reached its {max}-entry limit; raise DDRUN_INDEX_MAX_ENTRIES and restart",
                    )
                    .replace("{max}", &max.to_string()),
                    duration_ms: Some(3000),
                },
                Vec::new(),
            )
        }
        "files.error" => (
            CommandResult::ShowToast {
                message: tr(
                    "文件搜索出现错误，请查看详情",
                    "File search hit an error — see the item details",
                )
                .to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
        _ => (
            CommandResult::ShowToast {
                message: tr("未知命令", "Unknown command").to_string(),
                duration_ms: Some(2000),
            },
            Vec::new(),
        ),
    }
}
