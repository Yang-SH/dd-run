//! 1-A（2026-12-22）：`Settings` 的 serde 持久化适配。
//!
//! - 写方向：`Settings` 派生 `Serialize`，枚举经 `as_str()` 输出稳定字符串；
//!   `unknown` 以 `#[serde(flatten)]` 顶格还原真实 JSON 类型；`schema_version`
//!   由 [`Settings::to_json_string`] 包装层写入。
//! - 读方向：**逐字段容错**（单个字段类型损坏只回落该字段默认值，不影响其他
//!   字段）；`unknown` 收集所有未识别顶层键（含 `schema_version` 与已下线的
//!   历史键），由 `normalize` 清理并判定只读门禁。

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::*;

/// 已下线 / 元数据顶层键：解析后从 `unknown` 中剔除（不回写）。
pub(super) const DROPPED_KEYS: [&str; 5] = [
    "schema_version",
    "panel_pos_mode",
    "panel_last_pos",
    "panel_last_pos_physical",
    "exported_from",
];

macro_rules! str_enum_serde {
    ($($t:ty),* $(,)?) => {
        $(
            impl Serialize for $t {
                fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                    s.serialize_str(self.as_str())
                }
            }
            impl<'de> Deserialize<'de> for $t {
                fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                    let v = Value::deserialize(d)?;
                    Ok(v.as_str().and_then(<$t>::parse).unwrap_or_default())
                }
            }
        )*
    };
}

str_enum_serde!(
    ThemePref,
    OpenView,
    Backdrop,
    CornerPref,
    BorderMode,
    EscBehavior,
    ColorizationMode,
    Lang,
    ListDensity,
    BgImageFit,
    CustomCommandKind,
);

macro_rules! de {
    ($name:ident, $ty:ty, |$v:ident| $body:expr) => {
        pub(super) fn $name<'de, D: Deserializer<'de>>(d: D) -> Result<$ty, D::Error> {
            let $v = Value::deserialize(d)?;
            Ok($body)
        }
    };
}

de!(de_bool_true, bool, |v| v.as_bool().unwrap_or(true));
de!(de_bool_false, bool, |v| v.as_bool().unwrap_or(false));

/// 共享枚举 `IndexScope` 定义在 `dd-ext`（该 crate 不依赖 serde），
/// 在此以字段级序列化/反序列化适配。
pub(super) fn ser_index_scope<S: Serializer>(v: &IndexScope, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(v.as_str())
}

de!(de_index_scope, IndexScope, |v| v
    .as_str()
    .and_then(IndexScope::parse)
    .unwrap_or_default());

de!(de_material_opacity, u8, |v| v
    .as_u64()
    .map(|n| n.clamp(0, 100) as u8)
    .unwrap_or(40));
de!(de_tint_intensity, u8, |v| v
    .as_u64()
    .map(|n| n.clamp(0, 100) as u8)
    .unwrap_or(100));
de!(de_bg_opacity, u8, |v| v
    .as_u64()
    .map(|n| n.clamp(0, 100) as u8)
    .unwrap_or(BG_IMAGE_OPACITY_DEFAULT));
de!(de_bg_tint, u8, |v| v
    .as_u64()
    .map(|n| n.clamp(0, 100) as u8)
    .unwrap_or(BG_IMAGE_TINT_DEFAULT));
de!(de_warm_capacity, u8, |v| v
    .as_u64()
    .map(|n| n.clamp(WARM_CAPACITY_MIN as u64, WARM_CAPACITY_MAX as u64) as u8)
    .unwrap_or(WARM_CAPACITY_DEFAULT));

de!(de_hotkey_mods, u32, |v| {
    match v.as_u64() {
        Some(m) => {
            let masked = (m as u32) & HOTKEY_MODS_MASK;
            // 至少含 Ctrl/Alt/Win 之一（纯 Shift 不作为热键修饰）
            if masked & 0b1011 != 0 {
                masked
            } else {
                HOTKEY_MODS_DEFAULT
            }
        }
        None => HOTKEY_MODS_DEFAULT,
    }
});
de!(de_hotkey_vk, u32, |v| v
    .as_u64()
    .map(|k| k as u32)
    .unwrap_or(HOTKEY_VK_DEFAULT));

de!(de_bg_path, Option<String>, |v| v
    .as_str()
    .map(str::trim)
    .filter(|p| !p.is_empty())
    .map(String::from));

de!(de_tint_color, [u8; 3], |v| {
    let rgb: Option<Vec<u8>> = v.as_array().and_then(|arr| {
        arr.iter()
            .map(|c| c.as_u64().filter(|n| *n <= 255).map(|n| n as u8))
            .collect()
    });
    match rgb {
        Some(rgb) if rgb.len() == 3 => [rgb[0], rgb[1], rgb[2]],
        _ => CUSTOM_TINT_DEFAULT,
    }
});

de!(de_panel_size, Option<(u32, u32)>, |v| {
    v.as_array().and_then(|a| {
        let w = a.first()?.as_u64()?;
        let h = a.get(1)?.as_u64()?;
        if (1..=100_000).contains(&w) && (1..=100_000).contains(&h) {
            Some((w as u32, h as u32))
        } else {
            None
        }
    })
});

de!(de_disabled_extensions, Vec<String>, |v| {
    match v.as_array() {
        Some(arr) => arr
            .iter()
            .filter_map(|e| e.as_str().map(str::to_string))
            .collect(),
        None => Vec::new(),
    }
});

de!(de_index_roots, Vec<String>, |v| match v.as_array() {
    Some(arr) => arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .take(MAX_INDEX_ROOTS)
        .map(str::to_string)
        .collect(),
    None => Vec::new(),
});

de!(de_pinned_keys, Vec<String>, |v| match v.as_array() {
    Some(arr) => arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(str::to_string)
        .filter(|k| !k.is_empty())
        .take(PINNED_KEYS_CAP)
        .collect(),
    None => Vec::new(),
});

de!(
    de_search_engines,
    Vec<SearchEngine>,
    |v| match v.as_array() {
        Some(arr) => arr
            .iter()
            .filter_map(|e| {
                SearchEngine::new(
                    e.get("name").and_then(|x| x.as_str())?,
                    e.get("template").and_then(|x| x.as_str())?,
                )
            })
            .collect(),
        None => default_search_engines(),
    }
);

de!(
    de_custom_commands,
    Vec<CustomCommand>,
    |v| match v.as_array() {
        Some(arr) => arr
            .iter()
            .filter_map(|e| {
                CustomCommand::new(
                    e.get("title").and_then(|x| x.as_str())?,
                    e.get("keyword").and_then(|x| x.as_str())?,
                    e.get("kind")
                        .and_then(|x| x.as_str())
                        .and_then(CustomCommandKind::parse)?,
                    e.get("target").and_then(|x| x.as_str())?,
                )
            })
            .collect(),
        None => Vec::new(),
    }
);

de!(de_snippets, Vec<Snippet>, |v| match v.as_array() {
    Some(arr) => arr
        .iter()
        .filter_map(|e| {
            Snippet::new(
                e.get("name").and_then(|x| x.as_str())?,
                e.get("keyword").and_then(|x| x.as_str())?,
                e.get("text").and_then(|x| x.as_str())?,
            )
        })
        .take(SNIPPET_CAP)
        .collect(),
    None => Vec::new(),
});

de!(
    de_command_hotkeys,
    Vec<CommandHotkey>,
    |v| match v.as_array() {
        Some(arr) => arr
            .iter()
            .filter_map(|e| {
                let mods = e.get("mods").and_then(|x| x.as_u64())? as u32;
                let vk = e.get("vk").and_then(|x| x.as_u64())? as u32;
                let keyword = e.get("keyword").and_then(|x| x.as_str())?.to_string();
                (mods != 0 && vk != 0 && !keyword.is_empty()).then_some(CommandHotkey {
                    mods,
                    vk,
                    keyword,
                })
            })
            .take(COMMAND_HOTKEY_CAP)
            .collect(),
        None => Vec::new(),
    }
);

de!(de_ext_settings, BTreeMap<String, BTreeMap<String, String>>, |v| {
    let mut out = BTreeMap::new();
    if let Some(obj) = v.as_object() {
        for (ext_id, kv) in obj {
            if ext_id.is_empty() {
                continue;
            }
            let Some(kv_obj) = kv.as_object() else {
                continue;
            };
            let entry: BTreeMap<String, String> = kv_obj
                .iter()
                .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string())))
                .collect();
            if !entry.is_empty() {
                out.insert(ext_id.clone(), entry);
            }
        }
    }
    out
});

/// 未知顶层字段保真容器：值是原字段的 JSON 编码文本（`Value::to_string()`），
/// 写盘时还原真实类型。保留 `BTreeMap` 的确定性顺序。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnknownFields(pub BTreeMap<String, String>);

impl std::ops::Deref for UnknownFields {
    type Target = BTreeMap<String, String>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for UnknownFields {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Serialize for UnknownFields {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, encoded) in &self.0 {
            if let Ok(val) = serde_json::from_str::<Value>(encoded) {
                map.serialize_entry(k, &val)?;
            }
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for UnknownFields {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(d)?;
        Ok(Self(
            map.into_iter().map(|(k, v)| (k, v.to_string())).collect(),
        ))
    }
}
