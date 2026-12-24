use super::*;

/// 合法输入必须放行——**这是防功能回归的主判据**：Windows 文件名/URL 中合法出现
/// `&` `%` `|` `^` `'` `#` `?` 等字符，收紧校验会误伤真实应用。
#[test]
fn accepts_legitimate_targets() {
    for ok in [
        r"C:\Program Files\7-Zip\7zFM.exe",
        // 含 cmd 元字符但**合法**的真实路径形态（加固前会被 cmd 误解析）
        r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Foo & Bar\app.lnk",
        r"C:\tools\100%\app.exe",
        r"C:\tools\a|b\app.exe",
        r"\\server\share\app.exe",
        "https://example.com/search?q=a%20b&x=1",
        "steam://rungameid/12345",
        "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
    ] {
        assert!(target_is_safe(ok), "合法目标被误拒：{ok}");
    }
}

/// 非法输入必须拒绝：空串、控制字符、裸双引号（三者都不可能出现在合法路径/URL 中）。
#[test]
fn rejects_impossible_targets() {
    for bad in [
        "",
        "   ",
        "\n",
        "C:\\a\r\nb\\app.exe",
        "C:\\a\0b\\app.exe",
        "https://example.com/?q=a\ttab",
        // S-01 PoC 的两种注入形态（含裸引号）必须被拒
        "https://example.com/\"&calc&\"",
        "C:\\a b\\x\"&cd.>C:\\marker&\"z",
    ] {
        assert!(!target_is_safe(bad), "非法目标被放行：{bad:?}");
    }
}

/// 回归护栏：启动路径**不得再引入 `cmd.exe`**（S-01 是一类缺陷，不是单点 bug——
/// 任何人日后用 `cmd /C start` 加回"便捷启动"都会把注入面带回来）。
/// 读源码断言：注入点只能经 [`shell_open`]。
#[test]
fn launch_path_does_not_use_cmd() {
    let src = concat!(
        include_str!("../builtins/apps/mod.rs"),
        include_str!("../builtins/apps/windows.rs"),
        include_str!("../builtins/apps/unix.rs"),
    );
    assert!(
        !src.contains("Command::new(\"cmd.exe\")"),
        "builtins/apps/ 不得再用 cmd.exe 承载启动参数（S-01）"
    );
    assert!(
        !src.contains("\"start\""),
        "builtins/apps/ 不得再用 cmd 的 start 内建（S-01）"
    );
    // 正向：启动两臂应经 shell_open
    assert!(
        src.contains("win_launch::shell_open"),
        "启动路径应经 win_launch::shell_open"
    );
}
