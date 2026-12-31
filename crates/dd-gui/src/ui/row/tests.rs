use super::*;

/// N6：高亮 LayoutJob 分段——连续命中段聚合、常规段走占位色、越界下标
/// 忽略、全命中/全不命中退化为单段。（egui 0.36：section 持 `byte_range`
/// 指回 `job.text`，分段文本按区间切片断言。）
#[test]
fn n6_title_job_segments_merge_contiguous_hits() {
    fn seg_text(job: &egui::text::LayoutJob) -> Vec<&str> {
        use egui::epaint::text::ByteRangeExt as _;
        job.sections
            .iter()
            .map(|s| s.byte_range.slice(&job.text))
            .collect()
    }
    // "Open Settings"：O(0) p(1) e(2) n(3) ' '(4) S(5) e(6) t(7) t(8) i(9) n(10) g(11) s(12)
    let job = title_job("Open Settings", &[0, 1, 5, 6], 14.0, egui::Color32::RED);
    assert_eq!(
        seg_text(&job),
        vec!["Op", "en ", "Se", "ttings"],
        "连续命中段聚合"
    );
    // 命中段强调色 / 常规段占位色
    assert_eq!(job.sections[0].format.color, egui::Color32::RED);
    assert_eq!(job.sections[1].format.color, egui::Color32::PLACEHOLDER);
    // 全命中 / 无命中 → 单段
    let job = title_job("AB", &[0, 1], 14.0, egui::Color32::RED);
    assert_eq!(job.sections.len(), 1);
    assert_eq!(job.sections[0].format.color, egui::Color32::RED);
    let job = title_job("AB", &[], 14.0, egui::Color32::RED);
    assert_eq!(job.sections.len(), 1);
    // 越界下标忽略
    let job = title_job("AB", &[0, 7], 14.0, egui::Color32::RED);
    assert_eq!(seg_text(&job), vec!["A", "B"]);
}

#[test]
fn looks_like_path_accepts_drive_and_unc() {
    assert!(looks_like_path("C:\\Users\\me\\a.txt"));
    assert!(looks_like_path("D:/work/a.txt"));
    assert!(looks_like_path("\\\\server\\share\\a.txt"));
    assert!(!looks_like_path("输入关键词搜索本地文件"));
    assert!(!looks_like_path(""), "空串不是路径");
    assert!(!looks_like_path("C:relative.txt"), "无分隔符的非绝对路径");
}

#[test]
fn is_file_item_requires_files_tag_and_path_subtitle() {
    // 有路径副标题但无 files 标签（普通应用项）→ 不是文件结果
    let mut app = PanelItem::new("Visual Studio Code");
    app.subtitle = "C:\\Program Files\\Code\\Code.exe".into();
    assert!(!is_file_item(&app), "无 files 标签 → 不按文件结果渲染");

    // 有 files 标签但副标题是说明文案（入口项 files.search）→ 不能误判
    let mut entry = PanelItem::new("文件搜索");
    entry.tags.push("files".into());
    entry.subtitle = "输入关键词搜索本地文件（或输入 f 后空格直接进入）".into();
    assert!(!is_file_item(&entry), "说明文案副标题 → 不按文件结果渲染");

    // 两者齐备（真实文件结果 files.open.*）→ 文件结果
    let mut hit = PanelItem::new("report-2026.pdf");
    hit.tags.push("files".into());
    hit.subtitle = "C:\\Users\\me\\Documents\\report-2026.pdf".into();
    assert!(is_file_item(&hit), "files 标签 + 路径副标题 → 文件结果");
}

#[test]
fn hint_row_puts_subtitle_in_trail_column() {
    // 提示行（内联文件查询失败的占位行）：右列 = 副标题里的操作提示，
    // 而不是类别标签——否则「按 Enter 重试」只藏在 tooltip 里。
    let mut hint = PanelItem::new("文件搜索没有响应");
    hint.tags.push("hint".into());
    hint.subtitle = "按 Enter 重试，或按 Ctrl+F 打开文件搜索页".into();
    hint.result_category = Some("文件".into());
    assert_eq!(
        trail_full_for(&hint, true).as_deref(),
        Some("按 Enter 重试，或按 Ctrl+F 打开文件搜索页"),
        "提示行右列 = 副标题"
    );

    // 空副标题 → 右列留空，不塞空串
    let mut bare = PanelItem::new("文件搜索没有响应");
    bare.tags.push("hint".into());
    bare.result_category = Some("文件".into());
    assert_eq!(trail_full_for(&bare, true), None);

    // 普通命令行不受影响：仍取类别标签（副标题不进右列）
    let mut cmd = PanelItem::new("打开设置");
    cmd.subtitle = "打开设置页".into();
    cmd.result_category = Some("命令".into());
    assert_eq!(trail_full_for(&cmd, true).as_deref(), Some("命令"));

    // 文件行口径不变：父目录
    let mut hit = PanelItem::new("report-2026.pdf");
    hit.tags.push("files".into());
    hit.subtitle = "C:\\Users\\me\\Documents\\report-2026.pdf".into();
    assert_eq!(
        trail_full_for(&hit, true).as_deref(),
        Some("C:\\Users\\me\\Documents")
    );
}

#[test]
fn help_row_puts_subtitle_in_trail_column_without_tag() {
    // 速查页行（宿主虚拟、id `help:` 前缀）：右列 = 双语说明副标题，
    // 不回落类别标签；无图标、不带标签。
    let mut help = PanelItem::new("Escape");
    help.id = "help:0".into();
    help.ext_id = crate::aggregator::HOST_CUSTOM_EXT_ID.into();
    help.subtitle = "关闭面板（根页）· 返回上级（嵌套页）".into();
    help.result_category = Some("命令".into());
    assert!(is_help_item(&help));
    assert!(help.tags.is_empty(), "速查页行不带标签");
    assert_eq!(
        trail_full_for(&help, true).as_deref(),
        Some("关闭面板（根页）· 返回上级（嵌套页）"),
        "速查页行右列 = 副标题"
    );

    // 空副标题 → 右列留空，不塞空串
    let mut bare = PanelItem::new("Escape");
    bare.id = "help:1".into();
    bare.ext_id = crate::aggregator::HOST_CUSTOM_EXT_ID.into();
    bare.result_category = Some("命令".into());
    assert!(is_help_item(&bare));
    assert_eq!(trail_full_for(&bare, true), None);

    // 非宿主扩展但同 `help:` 前缀 → 不被判为帮助项（身份键 = ext_id + id 前缀）
    let mut foreign = PanelItem::new("帮助");
    foreign.id = "help:2".into();
    foreign.ext_id = "com.example.other".into();
    foreign.subtitle = "第三方帮助条目".into();
    foreign.result_category = Some("命令".into());
    assert!(!is_help_item(&foreign));
    assert_eq!(trail_full_for(&foreign, true).as_deref(), Some("命令"));

    // 普通命令行不误判：副标题不进右列，仍取类别标签
    let mut cmd = PanelItem::new("打开设置");
    cmd.subtitle = "打开设置页".into();
    cmd.result_category = Some("命令".into());
    assert!(!is_help_item(&cmd));
    assert_eq!(trail_full_for(&cmd, true).as_deref(), Some("命令"));
}

#[test]
fn window_row_puts_process_name_in_trail_column() {
    // 窗口行：右列 = 所属应用/进程名（UWP 框架窗口 = 影子应用显示名，如
    // 「设置」），不再是恒为「窗口」的类别标签。
    let mut win = PanelItem::new("设置");
    win.ext_id = "com.ddrun.windows".into();
    win.subtitle = "设置".into();
    win.result_category = Some("窗口".into());
    assert!(is_window_item(&win));
    assert_eq!(trail_full_for(&win, true).as_deref(), Some("设置"));

    // 普通命令行即使同标题也不按窗口行处理
    let mut cmd = PanelItem::new("设置");
    cmd.subtitle = "设置".into();
    cmd.result_category = Some("命令".into());
    assert!(!is_window_item(&cmd));
    assert_eq!(trail_full_for(&cmd, true).as_deref(), Some("命令"));

    // 窗口行副标题异常为空 → 右列留空，不回退成「窗口」
    let mut bare = PanelItem::new("未命名窗口");
    bare.ext_id = "com.ddrun.windows".into();
    bare.result_category = Some("窗口".into());
    assert_eq!(trail_full_for(&bare, true), None);
}

#[test]
fn file_location_strips_file_name() {
    assert_eq!(
        file_location("C:\\Users\\me\\Documents\\report-2026.pdf"),
        "C:\\Users\\me\\Documents"
    );
    assert_eq!(file_location("C:\\f.txt"), "C:\\", "裸盘符补回分隔符");
    assert_eq!(
        file_location("\\\\server\\share\\f.txt"),
        "\\\\server\\share",
        "UNC 保留服务器与共享名"
    );
    assert_eq!(
        file_location("no-separator"),
        "no-separator",
        "无分隔符原样返回"
    );
}

#[test]
fn middle_ellipsis_chars_keeps_head_and_tail() {
    // "abcdef" 截断到 5 字符（含 1 省略号）→ 头 2 + … + 尾 2
    assert_eq!(middle_ellipsis_chars("abcdef", 5), "ab…ef");
    // 原串更短 / 上限 ≤1：原样返回
    assert_eq!(middle_ellipsis_chars("abc", 10), "abc");
    assert_eq!(middle_ellipsis_chars("abc", 1), "abc");
    // 盘符长路径：首段保留盘符与 Users、尾段保留最靠近文件的父目录
    let long = "C:\\Users\\Administrator\\Documents\\Projects\\very-long-folder-name";
    let out = middle_ellipsis_chars(long, 24);
    assert!(out.starts_with("C:\\Users"), "head 应保留盘符：|{out}|");
    assert!(
        out.ends_with("folder-name"),
        "tail 应保留最靠近文件的父目录：|{out}|"
    );
    assert!(out.contains('\u{2026}'), "应含中段省略号");
    assert_eq!(out.chars().count(), 24, "总长度应为 24（含 1 省略号）");
}

#[test]
fn grouped_mode_drops_category_badge_but_keeps_informative_trail() {
    // U1：分组态（show_category=false）——类别徽标丢弃；文件目录 / 窗口进程名 /
    // 提示行副标题 / 失效直达前缀四类有信息量的右列照旧。
    let mut cmd = PanelItem::new("查找文件");
    cmd.result_category = Some("命令".into());
    assert_eq!(
        trail_full_for(&cmd, true).as_deref(),
        Some("命令"),
        "扁平态保留类别徽标"
    );
    assert_eq!(trail_full_for(&cmd, false), None, "分组态丢弃类别徽标");

    let mut file = PanelItem::new("report-2026.pdf");
    file.tags.push("files".into());
    file.subtitle = "C:\\Users\\me\\Documents\\report-2026.pdf".into();
    file.result_category = Some("命令".into());
    assert_eq!(
        trail_full_for(&file, false).as_deref(),
        Some("C:\\Users\\me\\Documents"),
        "分组态仍显文件所在目录"
    );

    let mut win = PanelItem::new("设置");
    win.ext_id = "com.ddrun.windows".into();
    win.subtitle = "设置".into();
    win.result_category = Some("窗口".into());
    assert_eq!(
        trail_full_for(&win, false).as_deref(),
        Some("设置"),
        "分组态仍显窗口进程名"
    );

    let mut hint = PanelItem::new("文件搜索没有响应");
    hint.tags.push("hint".into());
    hint.subtitle = "按 Enter 重试，或按 Ctrl+F 打开文件搜索页".into();
    hint.result_category = Some("文件".into());
    assert_eq!(
        trail_full_for(&hint, false).as_deref(),
        Some("按 Enter 重试，或按 Ctrl+F 打开文件搜索页"),
        "分组态仍显提示行副标题"
    );

    let invalid = crate::state::PanelItem {
        id: "custom:gone".into(),
        ext_id: "com.ddrun.host".into(),
        title: "缺失".into(),
        subtitle: r"路径不存在 C:\x.txt".into(),
        section: String::new(),
        icon: None,
        tags: vec!["gone".into(), "invalid".into()],
        result_category: Some("命令".into()),
        pinyin: String::new(),
        command: dd_protocol::model::CommandRef::Invoke,
        more_commands: Vec::new(),
    };
    assert_eq!(
        trail_full_for(&invalid, false).as_deref(),
        Some("路径不存在"),
        "分组态仍显失效直达红字"
    );
}

#[test]
fn press_origin_in_rect_requires_down_and_origin_inside() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(80.0, 40.0));
    let inside = egui::pos2(50.0, 30.0);
    let outside = egui::pos2(200.0, 30.0);
    // 未按下：即使 origin 在 rect 内也不算按压。
    assert!(
        !press_origin_in_rect(false, Some(inside), rect),
        "primary_down=false → 不按压"
    );
    // 按下但无 press_origin：不算按压。
    assert!(
        !press_origin_in_rect(true, None, rect),
        "press_origin=None → 不按压"
    );
    // 按下且 origin 在 rect 内：按压成立。
    assert!(
        press_origin_in_rect(true, Some(inside), rect),
        "按下且 origin 在 rect 内 → 按压"
    );
    // origin 在 rect 外：不按压。
    assert!(
        !press_origin_in_rect(true, Some(outside), rect),
        "origin 在 rect 外 → 不按压"
    );
}
