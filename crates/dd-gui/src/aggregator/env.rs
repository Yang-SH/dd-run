//! 批次 B（refactor-structure-2026-10-21.md §4.2）：扩展进程环境注入。
//! 自 `aggregator.rs` 原块（148–217 行）逐字节搬入、零逻辑改动；
//! 外部路径经 `aggregator/mod.rs` 的 `pub use` 桥保持不变。

use std::collections::BTreeMap;

use dd_host::manifest::LoadedExtension;

/// 配置通道 = manifest `entry.env` 既有机制（`ExtensionProcess::spawn` 统一
/// `envs()` 注入），协议 v1.0 冻结零字段新增；扩展侧未注入/解析失败时回落
/// 其内置默认引擎表。`engines_json` 格式见 `Settings::search_engines_env`。
///
/// 内置 websearch 自 M9 起为 in-process，主通道是内存注入
/// `dd_ext::builtins::websearch::set_configured_engines_json`；本函数写入的
/// `entry.env` 只对进程模式扩展生效（保留给进程模式/兼容）。
pub fn inject_websearch_env(exts: &mut [LoadedExtension], engines_json: &str) {
    for ext in exts
        .iter_mut()
        .filter(|e| e.manifest.id == "com.ddrun.websearch")
    {
        ext.manifest
            .entry
            .env
            .insert("DD_WEBSEARCH_ENGINES".to_string(), engines_json.to_string());
    }
}

/// 文件搜索 sidecar 的扩展 id（与 `crate::app::FILE_SEARCH_EXT_ID` 同值；
/// 聚合层不反向依赖 app，故此处独立定义，drift 由单测锚定）。
pub const FILESEARCH_EXT_ID: &str = "com.ddrun.filesearch";

/// 文件搜索后端开关：`1` = 禁用 Everything（只用内置索引），`0` = 启用。
///
/// 与 `DDRUN_DISABLE_LOCAL_INDEX` 同一命名口径；sidecar 启动时只读一次。
pub const ENV_DISABLE_EVERYTHING: &str = "DDRUN_DISABLE_EVERYTHING";

/// 文件搜索的运行期配置（2026-12-25 并入 in-process 后的内存通道）。
///
/// 独立 sidecar 时代宿主经 `entry.env` 注入 `DDRUN_LANG` /
/// `DDRUN_DISABLE_EVERYTHING` 与 `DD_EXT_CFG_*`；文件搜索成为内置扩展后无子进程、
/// 进程环境不生效，改为把同一份配置（Everything 开关 + `ext_settings` 中
/// `com.ddrun.filesearch` 的条目，映射规则与 [`inject_ext_settings`] 一致）交给
/// [`apply_filesearch_host_config`]，由扩展侧覆盖表（优先级高于进程环境变量）
/// 承接。保留 `DDRUN_DISABLE_EVERYTHING` / `DD_EXT_CFG_*` 进程环境变量兜底给
/// 独立运行与 `dd-run-cli --conformance`。
pub fn filesearch_host_env(
    cfg: &BTreeMap<String, BTreeMap<String, String>>,
    use_everything: bool,
) -> Vec<(String, String)> {
    let disable = if use_everything { "0" } else { "1" };
    let mut env = vec![(ENV_DISABLE_EVERYTHING.to_string(), disable.to_string())];
    let Some(kv) = cfg.get(FILESEARCH_EXT_ID) else {
        return env;
    };
    for (key, value) in kv {
        let Some(name) = ext_cfg_env_name(key) else {
            log::warn!(
                "[dd-gui] 扩展配置键 {key:?} 非法（仅限字母/数字/下划线，1–32），已跳过（ext={FILESEARCH_EXT_ID}）"
            );
            continue;
        };
        if dd_host::process::PROTECTED_ENV_KEYS
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&name))
        {
            log::warn!(
                "[dd-gui] 扩展配置键 {key:?} 映射到受保护环境变量 {name}，已跳过（S-10 纵深防御，ext={FILESEARCH_EXT_ID}）"
            );
            continue;
        }
        env.push((name, value.clone()));
    }
    env
}

/// 把文件搜索运行期配置下发给 in-process 内置扩展（聚合线程与设置变更共用入口）。
///
/// 返回 `true` 表示配置确有变化（扩展侧重置索引状态机并预热）；相同配置重复
/// 下发返回 `false`，不打断已就绪的索引。非 Windows 平台内置表不含文件搜索，
/// 本函数为空操作。
pub fn apply_filesearch_host_config(
    cfg: &BTreeMap<String, BTreeMap<String, String>>,
    use_everything: bool,
) -> bool {
    #[cfg(windows)]
    {
        let env = filesearch_host_env(cfg, use_everything);
        // 单测环境不得启动真实索引（会探测本机 Everything / 扫描真实用户目录 /
        // 写真实 APPDATA）；纯映射由单测覆盖，状态机由 `dd-ext` 注入临时根的
        // 单测覆盖。进程内集成/出包构建（`cfg(not(test))`）走真实下发。
        #[cfg(test)]
        {
            let _ = env;
            false
        }
        #[cfg(not(test))]
        {
            dd_ext::builtins::filesearch::apply_host_config(env)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (cfg, use_everything);
        false
    }
}

/// N2（2026-10-04）：扩展用户可调配置的环境变量名前缀——`DD_EXT_CFG_<KEY>`。
/// 前缀约定使结果名**结构性避开** S-10 保护名单（`PATH` 等宿主关键变量）。
pub const EXT_CFG_ENV_PREFIX: &str = "DD_EXT_CFG_";

/// N2：配置键 → 环境变量名（纯函数，单测锚点）。键仅接受 ASCII 字母/数字/
/// 下划线（1–32），大写化拼接前缀；非法键 → `None`。
pub(super) fn ext_cfg_env_name(key: &str) -> Option<String> {
    if key.is_empty()
        || key.len() > 32
        || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(format!("{EXT_CFG_ENV_PREFIX}{}", key.to_ascii_uppercase()))
}

/// N2（2026-10-04）：把用户可调扩展配置合并注入各扩展 `entry.env` **内存副本**
///（§3 惯例 ① 泛化——`inject_websearch_env` 的「多扩展 + 多键」版；运行时
/// 内存改写不触碰 S-05 信任台账，其哈希对象是清单**文件字节流**）。
///
/// - `cfg` = `ext_id → (键 → 值)`（`Settings.ext_settings`）；不在表内的扩展
///   零改动。in-process 内置对 `entry.env` 不敏感，宿主另走内存通道直接注入
///   （websearch 引擎表先例，见 `app/aggregate.rs`）。
/// - S-10 边界双保险：键名白名单（见 [`ext_cfg_env_name`]）+ 结果名对
///   `dd_host::process::PROTECTED_ENV_KEYS` 复查（命中记日志跳过——纵深防御，
///   前缀约定本身已使碰撞不可能）。
/// - 子进程 spawn 路径仍有 `filter_env_overrides` 终检（S-10 既有第二道门）。
pub fn inject_ext_settings(
    exts: &mut [LoadedExtension],
    cfg: &BTreeMap<String, BTreeMap<String, String>>,
) {
    for (ext_id, kv) in cfg {
        let Some(ext) = exts.iter_mut().find(|e| &e.manifest.id == ext_id) else {
            continue;
        };
        for (key, value) in kv {
            let Some(name) = ext_cfg_env_name(key) else {
                log::warn!(
                    "[dd-gui] 扩展配置键 {key:?} 非法（仅限字母/数字/下划线，1–32），已跳过（ext={ext_id}）"
                );
                continue;
            };
            if dd_host::process::PROTECTED_ENV_KEYS
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&name))
            {
                log::warn!(
                    "[dd-gui] 扩展配置键 {key:?} 映射到受保护环境变量 {name}，已跳过（S-10 纵深防御，ext={ext_id}）"
                );
                continue;
            }
            ext.manifest.entry.env.insert(name, value.clone());
        }
    }
}
