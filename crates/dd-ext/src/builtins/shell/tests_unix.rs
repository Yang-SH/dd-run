    use super::*;

    /// S3：unix 危险词面——rm/dd/systemctl 系命中；无害命令不命中；
    /// 去路径生效（`/bin/rm` 命中）；大小写敏感（`RM` 不命中，unix 惯例）。
    #[test]
    fn danger_list_covers_unix_commands() {
        assert!(is_dangerous_command("rm -rf /tmp/x"));
        assert!(is_dangerous_command("/bin/rm -rf /tmp/x"));
        assert!(is_dangerous_command("dd if=x of=/dev/sda"));
        assert!(is_dangerous_command("shutdown -h now"));
        assert!(!is_dangerous_command("echo hello"));
        assert!(!is_dangerous_command("ls -la"));
        assert!(!is_dangerous_command("RM -rf /"), "unix 大小写敏感");
    }

    /// S3：嵌套 shell 启动器整段过门（sudo/bash/eval…）。
    #[test]
    fn nested_shell_heads_require_confirm() {
        assert!(is_dangerous_command("sudo apt install foo"));
        assert!(is_dangerous_command("bash -c 'echo hi'"));
        assert!(is_dangerous_command("eval $cmd"));
        assert!(!is_dangerous_command("sudoless-pager"), "前缀同名不误伤");
    }

    /// S3：多段 + 命令替换——`;` 切段（unix 语句分隔符）与反引号 / `$()`
    /// 整体过门（O9 同款保守面）。
    #[test]
    fn multi_segment_and_substitution_trigger_confirm() {
        assert!(is_dangerous_query("echo hi; rm -rf /tmp/x"));
        assert!(is_dangerous_query("echo hi && rm -rf /tmp/x"));
        assert!(is_dangerous_query("echo `rm -rf /`"));
        assert!(is_dangerous_query("echo $(rm -rf /)"));
        assert!(!is_dangerous_query("echo hello; ls"));
    }

    /// S3：摘要——空输出、压缩、截断（与 Windows 分支同构）。
    #[test]
    fn summarize_trims_and_truncates() {
        assert_eq!(summarize("  \n "), "执行完成（无输出）");
        assert_eq!(summarize("a\n\n\nb"), "a b");
        let long = "x".repeat(MAX_SUMMARY + 10);
        let out = summarize(&long);
        assert_eq!(out.chars().count(), MAX_SUMMARY + 1, "截断 + 省略号");
        assert!(out.ends_with('…'));
    }

    /// S3：无头执行真跑（CI/本机 unix 侧均可——`/bin/sh` 恒在）。
    #[test]
    fn run_capture_echoes_output() {
        let out = run_capture("/bin/sh", &["-c", "echo hello-s3"]).unwrap();
        assert!(out.contains("hello-s3"));
    }

    /// S3：`$SHELL` 缺省回落 `/bin/sh`（计划口径）。
    #[test]
    fn user_shell_falls_back_to_bin_sh() {
        if std::env::var_os("SHELL").is_none() {
            assert_eq!(user_shell(), "/bin/sh");
        }
    }
