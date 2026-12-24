//! dd-ext 内置扩展轻量 i18n（批次 D，2026-09-06）。
//!
//! 机制：宿主 spawn 内置扩展时经环境变量 `DDRUN_LANG` 注入生效语言
//! （取值 = `dd_gui::settings::Lang::as_str` 的具体语言：`zh_cn` / `en_us`，
//! `FollowSystem` 已先由宿主解析为具体语言，见 `dd_gui::app::PaletteApp::resolve_lang`）；
//! 扩展进程启动时读一次，按语言选 zh/en 文案。
//!
//! 通道 = manifest `entry.env` 既有机制（`ExtensionProcess::spawn` 统一 `envs()` 注入），
//! 协议 v1.0 冻结零字段新增。扩展侧**无中心文案表依赖**——与 GUI 侧
//! `dd_gui::text` 静态表解耦（扩展是独立进程，只按 env 选双语文案）。
//!
//! M9 修订（in-process 内置）：内置扩展改为**宿主进程内**调用后，`DDRUN_LANG`
//! 不再是"每扩展进程各自的 env"，而是宿主进程的 env——且宿主内语言可在运行时
//! 经设置页切换。原先用 `OnceLock` 缓存一次的实现无法反映这种切换（`tr()` 会
//! 永久停留在首次读到的语言）。故改为进程级 `AtomicU8` + [`set_lang`]：宿主在
//! 每次（重）聚合前显式设语言，保证内置文案随设置页切换即时生效；子进程扩展
//! 仍走 env 注入（`Lang::from_env` 兜底语义不变）。

use std::sync::atomic::{AtomicU8, Ordering};

/// 生效语言（扩展侧只关心具体语言，已不含 `FollowSystem`）。
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    /// 简体中文（默认/回落）。
    ZhCn = 0,
    /// English。
    EnUs = 1,
}

impl Lang {
    /// 由 `DDRUN_LANG` 字符串解析（`zh_cn` / `en_us`）；
    /// 未知值或缺失均回落 [`Lang::ZhCn`](中文为项目优先级，与注释语言一致)。
    pub fn from_env() -> Lang {
        match std::env::var("DDRUN_LANG").as_deref() {
            Ok("en_us") => Lang::EnUs,
            Ok("zh_cn") => Lang::ZhCn,
            _ => Lang::ZhCn,
        }
    }
}

/// 生效语言的进程级缓存。`UNSET`（=2）表示尚未初始化 → 首次访问按 env 解析。
///
/// 用 `AtomicU8` 而非 `OnceLock`：M9 起内置扩展 in-process 运行，宿主需在设置页
/// 切换语言后**重设**该值（见 [`set_lang`]），`OnceLock` 无法重设。
const UNSET: u8 = 2;
static EFFECTIVE_LANG: AtomicU8 = AtomicU8::new(UNSET);

fn lang_from_u8(v: u8) -> Lang {
    match v {
        1 => Lang::EnUs,
        _ => Lang::ZhCn,
    }
}

fn effective() -> Lang {
    let v = EFFECTIVE_LANG.load(Ordering::Relaxed);
    if v != UNSET {
        return lang_from_u8(v);
    }
    // 首次访问：按 env 解析并落缓存（CAS 失败说明已被并发设置，以已存值为准）。
    let resolved = Lang::from_env();
    match EFFECTIVE_LANG.compare_exchange(
        UNSET,
        resolved as u8,
        Ordering::Relaxed,
        Ordering::Relaxed,
    ) {
        Ok(_) => resolved,
        Err(existing) => lang_from_u8(existing),
    }
}

/// 显式设置生效语言（M9：宿主在（重）聚合前调用，使 in-process 内置文案随
/// 设置页语言切换即时生效）。覆盖 env 解析结果；后续 [`tr`] 一律取该值。
pub fn set_lang(lang: Lang) {
    EFFECTIVE_LANG.store(lang as u8, Ordering::Relaxed);
}

/// 当前生效语言（诊断/单测用）。
pub fn current_lang() -> Lang {
    effective()
}

/// 按生效语言选文案：`tr("中文", "English")`。
///
/// 含值文案（如 `应用不存在：{id}`）请用占位符写在两个字符串里、并以
/// `.replace("{id}", ...)` 替换（与 GUI 侧约定一致；`format!` 不接受运行时
/// 格式串，故用 replace 而非 format）。
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    match effective() {
        Lang::ZhCn => zh,
        Lang::EnUs => en,
    }
}

#[cfg(test)]
mod tests;
