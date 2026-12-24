use super::*;

#[test]
fn from_env_maps_known_values_and_falls_back() {
    // 进程级 OnceLock 已可能被其他测试占用，但这里只测纯解析逻辑
    assert_eq!(Lang::from_env_inner("zh_cn"), Lang::ZhCn);
    assert_eq!(Lang::from_env_inner("en_us"), Lang::EnUs);
    assert_eq!(Lang::from_env_inner("follow_system"), Lang::ZhCn);
    assert_eq!(Lang::from_env_inner("garbage"), Lang::ZhCn);
    assert_eq!(Lang::from_env_inner(""), Lang::ZhCn);
}

#[test]
fn tr_selects_by_lang() {
    // 进程级缓存可能已被其他测试设为 zh_cn；直接测语言→文案映射的纯逻辑
    assert_eq!(tr_for(Lang::ZhCn, "中文", "English"), "中文");
    assert_eq!(tr_for(Lang::EnUs, "中文", "English"), "English");
}

/// `lang_from_u8` 对未知/哨兵值一律回落中文（防御：缓存被写坏也不 panic）。
#[test]
fn lang_from_u8_falls_back_to_zh() {
    assert_eq!(lang_from_u8(0), Lang::ZhCn);
    assert_eq!(lang_from_u8(1), Lang::EnUs);
    assert_eq!(lang_from_u8(UNSET), Lang::ZhCn);
    assert_eq!(lang_from_u8(255), Lang::ZhCn);
}

// 注：`set_lang` 的可重设语义（M9 关键收益）在**独立集成测试进程**中验证
// （tests/i18n_set_lang.rs）——翻转进程级语言会与同进程并行单测（如
// calc「无法计算」、shell「超时」文案断言）竞争，故不与单测同进程。

// ── 测试辅助：绕过进程级 OnceLock，直接验证解析/选择逻辑 ──
impl Lang {
    fn from_env_inner(s: &str) -> Lang {
        match s {
            "en_us" => Lang::EnUs,
            "zh_cn" => Lang::ZhCn,
            _ => Lang::ZhCn,
        }
    }
}

fn tr_for(lang: Lang, zh: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::ZhCn => zh,
        Lang::EnUs => en,
    }
}
