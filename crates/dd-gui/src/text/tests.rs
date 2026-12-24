use super::*;
use crate::test_support::item_with;

// ── 批次 4.1：页脚上下文动作映射（C7，§6.3 映射表） ────────────

// ── C 组批次 C1：嵌套页统一顶行（§07.1，验收 A1） ──────────────

#[test]
fn nested_placeholder_uses_page_title() {
    assert_eq!(
        nested_search_placeholder(Lang::ZhCn, "应用列表"),
        "在「应用列表」中筛选…",
        "页标题进 placeholder（D2：不占独立行）"
    );
    assert_eq!(
        nested_search_placeholder(Lang::ZhCn, ""),
        "筛选命令…",
        "空标题回落通用文案"
    );
    // 英文：模板占位符替换 + 词序独立成句
    assert_eq!(
        nested_search_placeholder(Lang::EnUs, "Apps"),
        "Filter in \"Apps\"…"
    );
}

#[test]
fn footer_action_maps_supported_extensions() {
    let cases = [
        ("com.ddrun.apps", "打开应用"),
        ("com.ddrun.filesearch", "打开文件"),
        ("com.ddrun.calc", "计算"),
        ("com.ddrun.websearch", "打开网页"),
        ("com.ddrun.shell", "运行命令"),
    ];
    for (ext, expected) in cases {
        let item = item_with(ext, CommandRef::Invoke);
        assert_eq!(
            footer_action_text(Lang::ZhCn, &item),
            expected,
            "{ext} 动作映射"
        );
    }
    // 英文口径抽查处方 + 第三方回退
    assert_eq!(
        footer_action_text(Lang::EnUs, &item_with("com.ddrun.apps", CommandRef::Invoke)),
        "Open app"
    );
}

#[test]
fn footer_action_falls_back_for_third_party_and_empty() {
    // 第三方未命中 → 执行；无 ext_id（如宿主兜底项之外的场合）→ 执行
    let third = item_with("com.acme.thing", CommandRef::Invoke);
    assert_eq!(footer_action_text(Lang::ZhCn, &third), "执行");
    let empty = item_with("", CommandRef::Invoke);
    assert_eq!(footer_action_text(Lang::ZhCn, &empty), "执行");
}

#[test]
fn footer_action_page_commands_become_enter_verb() {
    // CommandRef::Page 优先于 ext_id 映射：任何来源的页命令都是「进入」
    let page = item_with(
        "com.ddrun.apps",
        CommandRef::Page {
            page_id: "sub".to_string(),
        },
    );
    assert_eq!(footer_action_text(Lang::ZhCn, &page), "进入");
    let page_unknown = item_with(
        "com.acme.thing",
        CommandRef::Page {
            page_id: "p".to_string(),
        },
    );
    assert_eq!(footer_action_text(Lang::ZhCn, &page_unknown), "进入");
}

#[test]
fn default_action_glyph_follows_command_ref_and_ext() {
    // 进入页 = FolderOpen；打开类 = OpenFile；执行类 = Play
    let page = item_with(
        "com.ddrun.apps",
        CommandRef::Page {
            page_id: "sub".to_string(),
        },
    );
    assert_eq!(default_action_glyph(&page), CTX_GLYPH_FOLDER);
    let app = item_with("com.ddrun.apps", CommandRef::Invoke);
    assert_eq!(default_action_glyph(&app), CTX_GLYPH_OPEN);
    let calc = item_with("com.ddrun.calc", CommandRef::Invoke);
    assert_eq!(default_action_glyph(&calc), CTX_GLYPH_PLAY);
}

#[test]
fn path_like_recognizes_drive_and_unc_only() {
    // 形态判断：盘符（大小写 / 正反斜杠）、UNC、引号包裹；其余形态不命中
    assert_eq!(
        path_like(r"C:\WINDOWS\system32\AgentService.exe").as_deref(),
        Some(r"C:\WINDOWS\system32\AgentService.exe")
    );
    assert_eq!(
        path_like(r#"  "d:/tools/7z.exe"  "#).as_deref(),
        Some(r#"d:/tools/7z.exe"#)
    );
    assert_eq!(
        path_like(r"\\server\share\app.exe").as_deref(),
        Some(r"\\server\share\app.exe")
    );
    assert_eq!(path_like("快捷方式"), None, "中文文案不是路径");
    assert_eq!(path_like("在浏览器中搜索"), None, "提示文案不是路径");
    assert_eq!(path_like(r"tools\7z.exe"), None, "相对路径不命中");
    assert_eq!(path_like("C:"), None, "裸盘符不命中");
}

#[test]
fn url_like_recognizes_http_s_only() {
    assert_eq!(
        url_like("https://example.com/search?q=dd").as_deref(),
        Some("https://example.com/search?q=dd")
    );
    assert!(url_like("http://localhost:8080").is_some());
    assert_eq!(url_like("ftp://example.com"), None, "非 http(s) 不命中");
    assert_eq!(url_like("example.com"), None, "裸域名不命中");
}

// ── i18n 文案表（v4.13 D38，批次 B） ───────────────────────────

#[test]
fn i18n_table_complete_both_langs() {
    // 完整性（D38 H5 单测锚）：每个 key 两列非空、key 全表唯一。
    for (i, (k, zh, en)) in I18N.iter().enumerate() {
        assert!(!k.is_empty(), "第 {i} 行 key 为空");
        assert!(!zh.is_empty(), "{k} 缺 zh 文案");
        assert!(!en.is_empty(), "{k} 缺 en 文案");
        assert!(!I18N[..i].iter().any(|(k2, _, _)| k2 == k), "key 重复：{k}");
    }
}

/// R-18：热键改绑两条 toast 必须走 i18n（原为全 UI 仅有的两处硬编码中文
/// 绕过 `t()`）。zh/en 均在表内且非空 + 语义锚定（文案允许超集扩展，关键
/// 短语不得漂移——回归判据「zh 语义不变」）。
#[test]
fn r18_hotkey_toasts_localized() {
    for key in ["toast.hotkey_updated", "toast.hotkey_failed"] {
        assert!(!t(Lang::ZhCn, key).is_empty(), "{key} zh 不得为空");
        assert!(!t(Lang::EnUs, key).is_empty(), "{key} en 不得为空");
    }
    assert!(
        t(Lang::ZhCn, "toast.hotkey_updated").contains("全局热键已更新"),
        "更新成功 toast 语义锚定"
    );
    assert!(
        t(Lang::ZhCn, "toast.hotkey_failed").contains("已恢复原热键"),
        "失败回滚 toast 语义锚定"
    );
    assert!(
        t(Lang::EnUs, "toast.hotkey_updated").contains("Global hotkey updated"),
        "en 更新成功 toast 锚定"
    );
    assert!(
        t(Lang::EnUs, "toast.hotkey_failed").contains("the previous hotkey was restored"),
        "en 失败回滚 toast 锚定"
    );
}

#[test]
fn t_resolves_zh_en_and_falls_back() {
    assert_eq!(t(Lang::ZhCn, "lang.follow_system"), "跟随系统");
    assert_eq!(t(Lang::EnUs, "lang.follow_system"), "Use system setting");
    // 语言自称选项两语言同值（恒原文）。
    assert_eq!(t(Lang::EnUs, "lang.zh_cn"), "简体中文");
    assert_eq!(t(Lang::ZhCn, "lang.en_us"), "English");
    // FollowSystem 未解析时兜底 zh（调用方应传 lang_effective 解析值）。
    assert_eq!(t(Lang::FollowSystem, "lang.follow_system"), "跟随系统");
    // 未知 key 原样返回（开发期兜底，表完整性单测保证正常路径不发生）。
    assert_eq!(t(Lang::EnUs, "no.such.key"), "no.such.key");
}

/// T3（2026-12-20）：中文文案规范守卫（表驱动，全表生效，只防回归）。
/// 规则口径（方案 §4 T3）：
/// 1. zh-CN 值中汉字与 ASCII 字母/数字不得直接相邻（中文与拉丁/数字之间
///    留半角空格；全角标点如「、」「：」紧贴拉丁不在此列——标点本就无空格），
///    判前先剔除 `{name}` 占位符（否则「扩展 {id} 已…」类句子会误报）；
/// 2. 任一文案不得出现 ASCII `...`（省略号统一用 `…`）；
/// 3. 不得出现连续两个半角空格——对原始串判，不可在剔除占位符后判
///    （剔除后占位符两侧空格会相邻，造成假阳性）；
/// 4. 全角圆括号 `（` `）` 必须成对。
#[test]
fn i18n_copy_follows_chinese_typography_rules() {
    // 只判汉字（CJK 统一表意文字）：全角标点（、：，。）与拉丁紧贴是正确
    // 中文排版（如「通透、GPU 开销」），不纳入相邻禁则。
    fn is_cjk(c: char) -> bool {
        matches!(c as u32, 0x4E00..=0x9FFF)
    }
    // 剔除 `{name}` 占位符（`{` 到最近的 `}` 整段删掉，含花括号）。
    fn strip_placeholders(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut in_ph = false;
        for c in s.chars() {
            match c {
                '{' if !in_ph => in_ph = true,
                '}' if in_ph => in_ph = false,
                _ if !in_ph => out.push(c),
                _ => {}
            }
        }
        out
    }
    for (key, zh, en) in I18N {
        // 规则 1（仅 zh 列，先剔占位符再判相邻）。
        let stripped = strip_placeholders(zh);
        let chars: Vec<char> = stripped.chars().collect();
        for w in chars.windows(2) {
            let bad = (is_cjk(w[0]) && w[1].is_ascii_alphanumeric())
                || (w[0].is_ascii_alphanumeric() && is_cjk(w[1]));
            assert!(
                !bad,
                "T3 规则 1：{key} 的 zh 文案出现 CJK 与 ASCII 字母/数字直接相邻：{zh}"
            );
        }
        // 规则 2/3/4（两列都判）。
        for (lang, text) in [("zh", *zh), ("en", *en)] {
            assert!(
                !text.contains("..."),
                "T3 规则 2：{key} 的 {lang} 文案含 ASCII \"...\"（省略号请用 …）：{text}"
            );
            assert!(
                !text.contains("  "),
                "T3 规则 3：{key} 的 {lang} 文案含连续两个半角空格：{text}"
            );
            let mut depth: i32 = 0;
            for c in text.chars() {
                match c {
                    '（' => depth += 1,
                    '）' => depth -= 1,
                    _ => {}
                }
                assert!(
                    depth >= 0,
                    "T3 规则 4：{key} 的 {lang} 文案出现无配对的「）」：{text}"
                );
            }
            assert_eq!(
                depth, 0,
                "T3 规则 4：{key} 的 {lang} 文案全角圆括号未成对：{text}"
            );
        }
    }
}
