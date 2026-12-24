    use super::*;

    /// 终端起始目录：Windows 应能解析出 `USERPROFILE`（否则退回继承 CWD，
    /// 即真机反馈的「与手动打开不一致」）。
    #[test]
    #[cfg(windows)]
    fn home_dir_resolves_user_profile() {
        assert!(home_dir().is_some(), "Windows 应能解析 USERPROFILE");
    }

    /// 「打开终端」使用 Windows 默认终端 PowerShell（中英文副标题都应
    /// 明示，避免用户在 cmd / PowerShell 间产生歧义）。
    #[test]
    fn open_terminal_targets_powershell() {
        let items = top_level_commands();
        let item = items
            .iter()
            .find(|i| i.id == "shell.open_terminal")
            .expect("应有打开终端命令");
        let subtitle = item.subtitle.as_deref().unwrap_or("");
        assert!(
            subtitle.contains("PowerShell"),
            "打开终端应指向 PowerShell，实得副标题：{subtitle}"
        );
    }

    #[test]
    fn summarize_handles_empty_long_and_multiline() {
        assert_eq!(summarize("   \n\t "), "执行完成（无输出）");
        let long = "x".repeat(300);
        let s = summarize(&long);
        assert!(s.ends_with('…'));
        assert!(s.chars().count() <= MAX_SUMMARY + 1);
        let multi = "hello\r\nworld\n\n\n!";
        assert_eq!(summarize(multi), "hello world !");
    }

    #[test]
    fn run_capture_executes_echo() {
        // cmd 必存在于 Windows；echo 输出应包含 hello
        let out = run_capture("cmd.exe", &["/C", "echo hello"]).expect("echo 应成功");
        assert!(out.contains("hello"), "got {out}");
    }

    /// 无头执行的工作目录 = 用户主目录（与「打开终端」统一，不继承宿主 CWD）。
    #[test]
    #[cfg(windows)]
    fn run_capture_runs_in_home_dir() {
        let out = run_capture("cmd.exe", &["/C", "cd"]).expect("cd 应成功");
        let home = home_dir().expect("应有主目录");
        assert!(
            out.trim()
                .eq_ignore_ascii_case(home.to_string_lossy().trim()),
            "无头执行应在主目录，实得：{out:?}，期望：{home:?}"
        );
    }

    /// P1 回归锚：输出远超 OS 管道缓冲（~64KB）时不得被超时误杀——修复前
    /// 子进程阻塞在管道写端、永不退出，3s 被 kill 误报「执行超时」。
    #[test]
    fn run_capture_drains_output_larger_than_pipe_buffer() {
        let big = std::env::temp_dir().join("ddrun_run_capture_big.txt");
        std::fs::write(&big, "a".repeat(300 * 1024)).unwrap();
        // ⚠️ cmd 经 `Command::args` 传参走 MSVCRT 转义规则，路径**不能带内嵌引号**
        //（`\"` 会被 cmd 误解，BatBadBut 语义面——2026-10-09 首跑实锤）。
        // 故免引号直传；TEMP 路径含空格的环境跳过（本机与 CI 的 TEMP 均无空格）。
        let path = big.to_string_lossy().to_string();
        if path.contains(' ') {
            let _ = std::fs::remove_file(&big);
            eprintln!("跳过：TEMP 路径含空格，cmd /C 无法免引号传参：{path}");
            return;
        }
        let out = run_capture("cmd.exe", &["/C", &format!("type {path}")]);
        let _ = std::fs::remove_file(&big);
        let out = out.expect("大输出命令不得误判超时");
        assert!(
            out.len() >= 300 * 1024,
            "输出应完整排空，实得 {} 字节",
            out.len()
        );
    }

    /// UI-6/P4 回归锚：危险命令确认弹窗的 description 必须明示「不拦截」
    /// 语义——旧文案「该操作可能不可撤销」易让用户高估防护、反而敢粘贴
    /// 不明命令。进程级语言不能在单测翻转（与 i18n 集成测试同口径，见
    /// i18n.rs tests 尾注），英文文案由 tr 双字面量静态保证 + 真机腿覆盖。
    #[test]
    fn confirm_description_declares_no_blocking() {
        let params = InvokeParams {
            id: "shell.run.query".to_string(),
            sender: dd_protocol::model::Sender::TopLevel,
            context: Some(dd_protocol::messages::InvokeContext {
                query: Some("format q:".to_string()),
                selected_item_id: None,
                form_data: None,
                confirmed: None,
            }),
        };
        let (result, effects) = handle_invoke(&params);
        assert!(effects.is_empty(), "确认分支不产生 effect");
        match result {
            CommandResult::Confirm {
                description,
                is_critical,
                ..
            } => {
                assert!(is_critical, "critical 红底语义不变");
                assert!(
                    description.contains("不会拦截"),
                    "中文文案须明示不拦截：{description}"
                );
                assert!(
                    description.contains("用户权限"),
                    "须声明以用户权限直接执行：{description}"
                );
                assert!(
                    description.contains("format q:"),
                    "必须显示将执行的命令：{description}"
                );
                assert!(
                    !description.contains("{query}"),
                    "占位符应已替换：{description}"
                );
            }
            _ => panic!("危险命令未确认应返回 Confirm"),
        }
    }

    #[test]
    fn run_capture_timeouts_long_command() {
        let started = Instant::now();
        let r = run_capture("cmd.exe", &["/C", "ping -n 10 127.0.0.1"]);
        assert!(r.is_err(), "超过 3s 的命令应被终止");
        let err = r.unwrap_err();
        assert!(err.contains("超时"), "got {err}");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "超时终止不应拖过长"
        );
    }

    // ── S-06（2026-09-23）：危险命令二次确认的判定 ─────────────────

    /// 危险命令命中（含去路径/扩展名、大小写、`(命令,子命令)` 组合）。
    #[test]
    fn dangerous_command_detection_hits() {
        for bad in [
            "format D: /q",
            "FORMAT C:",
            r"C:\Windows\System32\format.com C:",
            "del /s /q C:\\tmp",
            "rd /s /q D:\\data",
            "rmdir /s /q D:\\data",
            "cipher /w:C:",
            "diskpart",
            "vssadmin delete shadows /all",
            "bcdedit /set testsigning on",
            "shutdown /s /t 0",
            "  Takeown /f C:\\Windows\\System32",
            "reg delete HKLM\\SOFTWARE\\Foo /f",
            "net user administrator newpass",
        ] {
            assert!(is_dangerous_command(bad), "应判危险：{bad}");
        }
    }

    /// 日常命令与**同命令的查询类子命令**不得误拦（否则面板会处处弹窗）。
    #[test]
    fn dangerous_command_detection_does_not_over_block() {
        for ok in [
            "echo hello",
            "dir",
            "git status",
            "ipconfig /all",
            "ping -n 2 127.0.0.1",
            "reg query HKLM\\SOFTWARE",
            "net view",
            "where del",         // del 不是命令名
            "echo format",       // 首个词是 echo
            "deleted_files.bat", // 名字含 del 但命令名不同
            "",
        ] {
            assert!(!is_dangerous_command(ok), "不应判危险：{ok}");
        }
    }

    /// R-10：多段命令逐段判定——首段无害、次段危险的组合必须被确认门拦截。
    /// S-06 原实现只查首段首词，`echo hi & rd /s /q …` 可绕过。
    #[test]
    fn r10_dangerous_seg_amp() {
        assert!(
            is_dangerous_query("echo hi & rd /s /q C:\\Users\\me\\Documents"),
            "单 & 次段危险应拦截"
        );
    }

    #[test]
    fn r10_dangerous_seg_double_amp() {
        assert!(
            is_dangerous_query("echo hi && del /q C:\\tmp\\a.txt"),
            "双 && 次段危险应拦截"
        );
    }

    #[test]
    fn r10_dangerous_seg_pipe() {
        assert!(
            is_dangerous_query("echo x | format q: /fs:ntfs"),
            "管道次段危险应拦截"
        );
    }

    #[test]
    fn r10_dangerous_seg_newline() {
        assert!(
            is_dangerous_query("echo hi\ndel /q C:\\tmp\\a.txt"),
            "换行次段危险应拦截"
        );
    }

    /// R-10 负例：全无害的多段命令不得误报（否则日常组合处处弹窗）。
    #[test]
    fn r10_safe_multiseg_no_confirm() {
        assert!(
            !is_dangerous_query("echo hi & dir & ipconfig | findstr IPv4"),
            "全无害多段不应误拦"
        );
        assert!(!is_dangerous_query("echo a && echo b && echo c"));
        assert!(!is_dangerous_query("dir\r\ndel被拆在词中间\r\nipconfig"));
    }

    /// R-10 负例：普通单段命令照常直接执行（S-06 既有行为零变化）。
    #[test]
    fn r10_safe_single_no_confirm() {
        assert!(!is_dangerous_query("ipconfig /all"));
        assert!(!is_dangerous_query("git status && cargo test"));
    }

    /// O9（2026-10-11，严审报告 P4 + 补两类）：段首词为嵌套 shell 启动器时，
    /// 其参数中的危险命令此前不触发确认——7 条绕过样例逐条断言过确认门。
    #[test]
    fn o9_nested_shell_heads_confirm() {
        for bad in [
            "cmd /C del /s /q C:\\x",                    // P4 补：cmd /C 借壳
            "call del /s /q C:\\x",                      // P4：call 承载
            "powershell -Command \"Remove-Item C:\\x\"", // P4：powershell -Command
            "pwsh -Command \"Remove-Item C:\\x\"",       // 本文补：pwsh
            "wmic process call delete pid=123",          // P4：wmic
            "robocopy C:\\a C:\\b /MIR",                 // P4：/MIR 镜像删除
            "cmd.exe /C rd /s /q C:\\x",                 // 扩展名剥离后命中
        ] {
            assert!(is_dangerous_query(bad), "嵌套 shell 应过确认门：{bad}");
        }
    }

    /// O9：含 `^`（cmd 转义符，`d^el` 执行期还原为 `del`）的查询整体过确认门。
    #[test]
    fn o9_caret_escape_confirm() {
        assert!(is_dangerous_query("d^el /s /q C:\\x"), "^ 转义应过确认门");
    }

    /// O9 负例：既有非危险命令回归不弹确认。
    #[test]
    fn o9_safe_queries_no_confirm() {
        assert!(!is_dangerous_query("echo hello"));
        assert!(!is_dangerous_query("git status"));
        assert!(
            !is_dangerous_query("robust_check.exe --flag"),
            "前缀相近不误伤"
        );
    }

    #[test]
    #[cfg(windows)]
    fn decode_with_codepage_converts_gbk() {
        // "不是内部或外部命令" 的 GBK(CP936) 编码字节
        // （python: '...'.encode('gbk') → B2BB CAC7 C4DA B2BF BBF2 CDE2 B2BF C3FC C1EE）
        let gbk = [
            0xB2u8, 0xBB, 0xCA, 0xC7, 0xC4, 0xDA, 0xB2, 0xBF, 0xBB, 0xF2, 0xCD, 0xE2, 0xB2,
            0xBF, 0xC3, 0xFC, 0xC1, 0xEE,
        ];
        assert_eq!(
            decode_with_codepage(&gbk, 936).as_deref(),
            Some("不是内部或外部命令"),
            "GBK 字节应按 CP936 正确转码"
        );
        // 合法 UTF-8 直接走快路径
        assert_eq!(decode_output("你好 utf8".as_bytes()), "你好 utf8");
        // 无效字节回落 lossy 不 panic
        assert!(!decode_output(&[0xFF, 0xFE]).is_empty());
    }
