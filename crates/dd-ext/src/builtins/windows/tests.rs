use super::*;

fn entry(title: &str, process: &str) -> WindowEntry {
    WindowEntry {
        hwnd: 42,
        title: title.to_string(),
        process: process.to_string(),
        exe: None,
    }
}

/// 过滤谓词：可见 + 标题非空 + 非工具窗 + 非 cloak + 非自身（PID 优先，
/// dd-run 进程名前缀继续排除其它实例）。
#[test]
fn n16_keep_filter_predicates() {
    assert!(keep_with_pid(
        "记事本",
        "notepad",
        123,
        456,
        true,
        false,
        false
    ));
    assert!(
        !keep_with_pid("", "notepad", 123, 456, true, false, false),
        "空标题排除"
    );
    assert!(
        !keep_with_pid("  ", "notepad", 123, 456, true, false, false),
        "纯空白排除"
    );
    assert!(
        !keep_with_pid("X", "notepad", 123, 456, false, false, false),
        "不可见排除"
    );
    assert!(
        !keep_with_pid("X", "notepad", 123, 456, true, true, false),
        "工具窗排除"
    );
    assert!(
        !keep_with_pid("X", "notepad", 123, 456, true, false, true),
        "cloak 排除（UWP 幽灵）"
    );
    assert!(
        !keep_with_pid("dd-run", "dd-run-0.3.0", 123, 456, true, false, false),
        "其它 dd-run 实例按进程名前缀排除"
    );
    assert!(keep_with_pid(
        "其它实例",
        "explorer",
        123,
        456,
        true,
        false,
        false
    ));
}

#[test]
fn p1_19_keep_filter_uses_pid_before_process_name() {
    assert!(
        !keep_with_pid("dd-run", "", 123, 123, true, false, false),
        "进程名未知时仍须按 PID 排除自身"
    );
    assert!(
        keep_with_pid("其它窗口", "", 123, 456, true, false, false),
        "PID 不同且进程名未知的普通窗口应保留"
    );
    assert!(
        !keep_with_pid("dd-run", "dd-run-0.3.0", 123, 456, true, false, false),
        "进程名兼容继续排除其它 dd-run 实例"
    );
    assert!(
        !keep_with_pid("未知窗口", "", 0, 456, true, false, false),
        "PID 未知时不得把自身排除失败误放行"
    );
}

/// 条目形态：id = `windows.activate.<hwnd>`（句柄内嵌无注册表）、副标题 =
/// 进程名、分组「窗口」、Invoke；cap 50（61 条 fabricated 截 50）。
#[test]
fn n16_window_item_shape_and_cap() {
    let w = entry("记事本 - 无标题", "notepad");
    let item = window_item(&w, icon_from_png(None));
    assert_eq!(item.id, "windows.activate.42");
    assert_eq!(item.title, "记事本 - 无标题");
    assert_eq!(item.subtitle.as_deref(), Some("notepad"));
    assert_eq!(item.section.as_deref(), Some(tr("窗口", "Windows")));
    assert!(matches!(item.command, CommandRef::Invoke));

    let many: Vec<WindowEntry> = (0..61)
        .map(|i| WindowEntry {
            hwnd: i,
            title: format!("w{i}"),
            process: "app".into(),
            exe: None,
        })
        .collect();
    let items: Vec<CommandItem> = many
        .into_iter()
        .take(WINDOW_CAP)
        .map(|w| window_item(&w, icon_from_png(None)))
        .collect();
    assert_eq!(items.len(), 50, "cap 50");
}

/// 图标链路（2026-12-11 真机反馈：整列同一个窗口徽标）：
/// 抽出 PNG → `Path` 图标；其余全部回落 Fluent 窗口 glyph `E7F4`。
#[test]
fn window_icon_uses_process_png_and_falls_back_to_window_glyph() {
    let png =
        PathBuf::from(r"C:\Users\u\AppData\Roaming\dd-run\cache\window-icons\win-0123-48.png");
    let icon = icon_from_png(Some(png.clone()));
    assert_eq!(icon.kind, IconKind::Path, "抽到 PNG 应走真实图标");
    assert_eq!(icon.value, png.to_string_lossy().to_string());

    for (case, icon) in [
        ("抽取失败", icon_from_png(None)),
        (
            "UWP 壳窗口",
            window_icon(Some(Path::new(
                r"C:\Windows\System32\ApplicationFrameHost.exe",
            ))),
        ),
        (
            "exe 不存在",
            window_icon(Some(Path::new(r"C:\nope\missing.exe"))),
        ),
        ("无 exe 路径", window_icon(None)),
    ] {
        assert_eq!(icon.kind, IconKind::Glyph, "{case} 应回落字形");
        assert_eq!(
            icon.value, "\u{E7F4}",
            "{case} 应回落 Fluent 窗口图标（不是占位页）"
        );
    }
}

/// 2026-12-11 真机反馈（系统设置的图标没显示）：框架窗口借同标题影子窗口的
/// 真实应用 exe；借不到就交给 glyph 兜底，普通窗口一律不受影响。
#[test]
fn resolved_exe_borrows_uwp_shadow_window_and_keeps_others() {
    use std::collections::HashMap;
    let frame_host = Path::new("System32").join("ApplicationFrameHost.exe");
    let settings = Path::new("ImmersiveControlPanel").join("SystemSettings.exe");
    let trae = Path::new("Trae CN").join("Trae CN.exe");
    let mut ghosts: HashMap<String, PathBuf> = HashMap::new();
    ghosts.insert("设置".to_string(), settings.clone());

    assert_eq!(
        resolved_exe(Some(&frame_host), "设置", &ghosts),
        Some(settings.clone()),
        "框架窗口应借到影子窗口的真实应用 exe"
    );
    assert_eq!(
        resolved_exe(Some(&frame_host), "未收录的标题", &ghosts),
        None,
        "标题对不上不得乱猜（由 glyph 兜底）"
    );
    assert_eq!(
        resolved_exe(Some(&trae), "设置", &ghosts),
        Some(trae.clone()),
        "普通应用原样通过，不受同名影子窗口影响"
    );
    assert_eq!(resolved_exe(None, "设置", &ghosts), None, "无 exe 恒 None");
}

#[test]
fn uwp_host_detection_is_case_insensitive_on_file_name_only() {
    // 用 Path::join 拼路径：字面量里的 `\` 在 Unix 上不是分隔符，`file_name()`
    // 会拿整串去比，用例就得跟着平台变形（CI 的 linux/macos 门禁会红）。
    // 被测的是「只认文件名、且大小写不敏感」，与分隔符形态无关。
    let dir = Path::new("Windows").join("System32");
    assert!(is_uwp_host(&dir.join("applicationframehost.exe")));
    assert!(
        !is_uwp_host(&dir.join("DoubaoWork.exe")),
        "普通应用不算 UWP 壳"
    );
    assert!(
        !is_uwp_host(&dir.join("ApplicationFrameHost.exe.bak")),
        "只认文件名，不做子串匹配"
    );
}

/// 真实抽取链路（Windows）：exe → PNG 落在**独立** `window-icons/` 缓存目录，
/// 且是合法 PNG；再调一次命中缓存返回同一路径（不重复抽取）。
#[cfg(windows)]
#[test]
fn exe_icon_png_extracts_into_window_icon_cache() {
    let exe =
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    let path = PathBuf::from(&exe);
    if !path.is_file() {
        eprintln!("[exe_icon_png_extracts_into_window_icon_cache] skip: {exe:?} 不存在");
        return;
    }
    let out = crate::builtins::apps::exe_icon_png(&path)
        .unwrap_or_else(|| panic!("抽 {exe:?} 图标应成功"));
    assert!(out.is_file(), "落盘 PNG 应存在：{}", out.display());
    assert!(
        out.to_string_lossy().contains("window-icons"),
        "必须写独立 window-icons 目录（与应用图标缓存分开，避免并行写撞车）：{}",
        out.display()
    );
    let head = std::fs::read(&out).expect("读 PNG");
    assert_eq!(&head[..8], b"\x89PNG\r\n\x1a\n", "合法 PNG 魔数");
    assert_eq!(
        crate::builtins::apps::exe_icon_png(&path).as_deref(),
        Some(out.as_path()),
        "第二次命中缓存、返回同一路径"
    );
}

/// 真机探针（`cargo test -p dd-ext --lib window_rows_real_machine -- --ignored --nocapture`）：
/// 打印当前桌面每个窗口行的图标来源，并断言至少一行拿到真实图标。
#[cfg(windows)]
#[test]
#[ignore = "真机探针：读当前桌面窗口，CI 无交互会话"]
fn window_rows_real_machine_icon_probe() {
    let items = top_level_commands();
    let mut real = 0;
    for item in &items {
        let icon = item.icon.as_ref().expect("窗口行必带图标");
        let source = match icon.kind {
            IconKind::Path => {
                real += 1;
                format!("Path {}", icon.value)
            }
            _ => format!("Glyph {:?}", icon.value),
        };
        println!(
            "{} | {} | {:?} | {}",
            item.title,
            item.subtitle.as_deref().unwrap_or(""),
            icon.kind,
            source
        );
    }
    println!("窗口行 {} 个，其中真实图标 {real} 个", items.len());
    assert!(real > 0, "当前桌面至少应有一行拿到进程图标");
}

struct FakeWindowOps {
    foreground: isize,
    foreground_after_set: Option<isize>,
    minimized: bool,
    visible: bool,
    restore_error: bool,
    restore_noop: bool,
    restore_hidden: bool,
    /// 恢复请求在多少轮 poll 后才真正生效（0 = 立即可见）。
    pending_restore_polls: u32,
    slept_ms: u64,
    set_error: bool,
    rollback_focus_error: bool,
    rollback_minimize_error: bool,
    attach_ok: bool,
    detach_ok: bool,
    attachments: Vec<(u32, u32)>,
    actions: Vec<(&'static str, isize, i32)>,
}

impl FakeWindowOps {
    fn new() -> Self {
        Self {
            foreground: 1,
            foreground_after_set: None,
            minimized: false,
            visible: true,
            restore_error: false,
            restore_noop: false,
            restore_hidden: false,
            pending_restore_polls: 0,
            slept_ms: 0,
            set_error: false,
            rollback_focus_error: false,
            rollback_minimize_error: false,
            attach_ok: true,
            detach_ok: true,
            attachments: Vec::new(),
            actions: Vec::new(),
        }
    }
}

impl WindowActivationOps for FakeWindowOps {
    fn is_window_visible(&mut self, _hwnd: isize) -> bool {
        self.visible
    }

    fn is_iconic(&mut self, hwnd: isize) -> bool {
        self.actions.push(("iconic", hwnd, 0));
        self.minimized
    }

    fn show_window(&mut self, hwnd: isize, command: i32) -> Result<(), String> {
        self.actions.push(("show", hwnd, command));
        if command == SW_RESTORE_CMD {
            if self.restore_error {
                return Err("restore failed".to_string());
            }
            if !self.restore_noop && self.pending_restore_polls == 0 {
                self.minimized = false;
                self.visible = !self.restore_hidden;
            }
        } else if command == SW_SHOWMINNOACTIVE_CMD {
            if self.rollback_minimize_error {
                return Err("minimize rollback failed".to_string());
            }
            self.minimized = true;
        }
        Ok(())
    }

    fn sleep_ms(&mut self, millis: u64) {
        self.actions.push(("sleep", 0, millis as i32));
        self.slept_ms += millis;
        if self.pending_restore_polls > 0 {
            self.pending_restore_polls -= 1;
            if self.pending_restore_polls == 0 {
                self.minimized = false;
                self.visible = !self.restore_hidden;
            }
        }
    }

    fn foreground_window(&mut self) -> isize {
        self.actions.push(("foreground", 0, 0));
        self.foreground
    }

    fn current_thread_id(&self) -> u32 {
        30
    }

    fn window_thread_id(&self, hwnd: isize) -> u32 {
        match hwnd {
            1 => 10,
            10 => 20,
            _ => 0,
        }
    }

    fn attach_thread_input(&mut self, from: u32, to: u32) -> bool {
        self.attachments.push((from, to));
        self.actions.push(("attach", 0, 0));
        self.attach_ok
    }

    fn detach_thread_input(&mut self, from: u32, to: u32) -> bool {
        self.attachments.push((from, to));
        self.actions.push(("detach", 0, 0));
        self.detach_ok
    }

    fn set_foreground_window(&mut self, hwnd: isize) -> Result<(), String> {
        self.actions.push(("set", hwnd, 0));
        if hwnd == 10 && self.set_error {
            return Err("SetForegroundWindow denied".to_string());
        }
        if hwnd == 1 && self.rollback_focus_error {
            return Err("focus rollback failed".to_string());
        }
        self.foreground = if hwnd == 10 {
            self.foreground_after_set.unwrap_or(hwnd)
        } else {
            hwnd
        };
        Ok(())
    }
}

#[test]
fn p1_19_activation_attaches_caller_to_original_foreground_thread() {
    let mut ops = FakeWindowOps::new();
    activate_window_with(10, &mut ops).expect("目标成为前台即成功");
    assert_eq!(ops.attachments, vec![(30, 10), (30, 10)]);
}

#[test]
fn p1_14_activation_verifies_foreground_and_restores_minimized_target() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.foreground_after_set = Some(99);
    let err = activate_window_with(10, &mut ops).expect_err("焦点未落到目标必须失败");
    assert!(err.contains("前台"), "{err}");
    assert_eq!(ops.foreground, 1, "失败后恢复原焦点");
    assert!(ops.minimized, "失败后恢复原最小化态");
    assert_eq!(ops.actions[0], ("foreground", 0, 0));
    assert_eq!(ops.actions[1], ("iconic", 10, 0));
    assert!(ops.actions.contains(&("set", 1, 0)));
    assert!(ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)));
}

#[test]
fn p1_14_activation_success_keeps_target_restored() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    activate_window_with(10, &mut ops).expect("目标成为前台即成功");
    assert_eq!(ops.foreground, 10);
    assert!(!ops.minimized);
    assert!(!ops.actions.contains(&("set", 1, 0)));
    assert!(!ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)));
    assert!(ops.actions.contains(&("detach", 0, 0)));
}

#[test]
fn p1_14_activation_failure_restores_focus_without_minimizing_normal_target() {
    let mut ops = FakeWindowOps::new();
    ops.set_error = true;
    let err = activate_window_with(10, &mut ops).expect_err("提权拒绝必须失败");
    assert!(err.contains("SetForegroundWindow"), "{err}");
    assert_eq!(ops.foreground, 1);
    assert!(!ops.minimized);
    assert!(!ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)));
    assert!(ops.actions.contains(&("set", 1, 0)));
}

#[test]
fn p1_14_restore_must_leave_target_visible() {
    let mut ops = FakeWindowOps::new();
    ops.visible = false;
    ops.restore_noop = true;
    assert!(activate_window_with(10, &mut ops).is_err());
    assert!(!ops.actions.iter().any(|action| action.0 == "set"));
}

#[test]
fn p1_14_restore_hidden_rolls_back_focus_and_minimized_state() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.restore_hidden = true;
    let err = activate_window_with(10, &mut ops).expect_err("恢复后不可见必须失败");
    assert!(err.contains("恢复后不可见"), "{err}");
    assert_eq!(ops.foreground, 1, "恢复校验失败后恢复原焦点");
    assert!(ops.minimized, "恢复校验失败后恢复原最小化态");
    assert!(ops.actions.contains(&("set", 1, 0)));
    assert!(ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)));
}

#[test]
fn p1_14_activation_failure_retries_failed_detach() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.set_error = true;
    ops.detach_ok = false;
    let err = activate_window_with(10, &mut ops).expect_err("激活失败必须上报");
    assert!(err.contains("SetForegroundWindow"), "{err}");
    assert!(err.contains("解附着失败"), "{err}");
    assert!(err.contains("重试解附着失败"), "{err}");
    assert_eq!(ops.foreground, 1, "重试前仍须恢复原焦点");
    assert!(ops.minimized, "重试前仍须恢复原最小化态");
    assert_eq!(
        ops.actions
            .iter()
            .filter(|action| action.0 == "detach")
            .count(),
        2,
        "激活失败路径也应重试解附着"
    );
}

#[test]
fn p1_14_detach_failure_rolls_back_and_retries() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.detach_ok = false;
    let err = activate_window_with(10, &mut ops).expect_err("解附着失败必须上报");
    assert!(err.contains("解附着失败"), "{err}");
    assert_eq!(ops.foreground, 1, "解附着失败也必须恢复原焦点");
    assert!(ops.minimized, "解附着失败也必须恢复原最小化态");
    let first_detach = ops.actions.iter().position(|a| a.0 == "detach").unwrap();
    let restore_focus = ops
        .actions
        .iter()
        .position(|a| a.0 == "set" && a.1 == 1)
        .unwrap();
    let second_detach = ops
        .actions
        .iter()
        .skip(first_detach + 1)
        .position(|a| a.0 == "detach");
    assert!(restore_focus > first_detach, "首次解附着失败后才回滚");
    assert!(second_detach.is_some(), "回滚后应重试解附着");
}

#[test]
fn p1_14_rollback_failure_is_reported_after_detach() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.set_error = true;
    ops.rollback_focus_error = true;
    let err = activate_window_with(10, &mut ops).expect_err("回滚失败必须显式上报");
    assert!(err.contains("回滚失败"), "{err}");
    let detach = ops.actions.iter().position(|a| a.0 == "detach").unwrap();
    let restore_focus = ops
        .actions
        .iter()
        .position(|a| a.0 == "set" && a.1 == 1)
        .unwrap();
    assert!(detach > restore_focus, "附着必须保持到回滚完成之后");
}

#[test]
fn p1_14_activation_tolerates_attach_failure_when_target_gets_focus() {
    let mut ops = FakeWindowOps::new();
    ops.attach_ok = false;
    activate_window_with(10, &mut ops).expect("attach 失败不否决实际焦点结果");
    assert!(!ops.actions.contains(&("detach", 0, 0)));
}

#[test]
fn p1_14_restore_failure_stops_before_activation() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.restore_error = true;
    assert!(activate_window_with(10, &mut ops).is_err());
    assert!(!ops.actions.iter().any(|action| action.0 == "set"));
}

#[test]
fn delayed_restore_is_polled_and_keeps_target_restored() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.pending_restore_polls = 3;
    activate_window_with(10, &mut ops).expect("延迟恢复在预算内完成即成功");
    assert_eq!(ops.foreground, 10);
    assert!(!ops.minimized);
    assert_eq!(ops.slept_ms, 30, "轮询等待 3×10ms 后恢复");
    assert!(
        !ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)),
        "恢复成功不得回滚为最小化"
    );
}

#[test]
fn restore_retries_once_then_times_out_and_rolls_back() {
    let mut ops = FakeWindowOps::new();
    ops.minimized = true;
    ops.restore_noop = true;
    let err = activate_window_with(10, &mut ops).expect_err("预算耗尽仍最小化必须失败");
    assert!(err.contains("恢复后不可见"), "{err}");
    assert!(!err.contains("回滚失败"), "{err}");
    assert_eq!(ops.foreground, 1, "失败后恢复原焦点");
    assert!(ops.minimized, "失败后恢复原最小化态");
    let restore_calls = ops
        .actions
        .iter()
        .filter(|action| action.0 == "show" && action.2 == SW_RESTORE_CMD)
        .count();
    assert_eq!(restore_calls, 2, "首轮未就绪只补发一次恢复");
    assert_eq!(ops.slept_ms, 200, "复核预算有界：20×10ms");
    assert!(ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)));
    assert!(ops.actions.contains(&("set", 1, 0)));
}

#[test]
fn hidden_non_iconic_target_attempts_restore_before_failing() {
    let mut ops = FakeWindowOps::new();
    ops.visible = false;
    activate_window_with(10, &mut ops).expect("不可见但可恢复的目标应被恢复");
    assert_eq!(ops.foreground, 10);
    assert!(ops.actions.contains(&("show", 10, SW_RESTORE_CMD)));
    assert!(
        !ops.actions.contains(&("show", 10, SW_SHOWMINNOACTIVE_CMD)),
        "非最小化目标失败时不得被回滚成最小化"
    );
}
