//! §5.1（dd-run-改进分析.md）：使用频次（frecency）——启动器第一体验排序依据。
//!
//! 数据形态（分析文档口径）：`usage.json` 存 `{id: {count, last_ts}}`；
//! - **空查询**：可见列表按 `count` 降序稳定排序（未使用项保持聚合原序）；
//! - **有查询**：模糊同分时以 `count` 降序 tiebreak（得分仍恒优先）。
//! 排序判据只用 `count`（`last_ts` 留作后续 recency 衰减的观测数据，暂不参与）。
//!
//! 记录点 = [`crate::app::invoke` 的 `confirm_selected`]（Root/嵌套页、键盘/鼠标
//! 共用的激活中枢）；每次记录即原子落盘（激活是低频人工动作，写放大可忽略）。
//!
//! 键 = `扩展 id \u{1f} 命令 id`（US 单元分隔符不出现于协议 id；与
//! `ListState::select_by_identity` 的 `(ext_id, id)` 身份对齐）。文件损坏 →
//! 空表 + warn（R-05 同口径：本地统计缺失可容忍，不阻塞面板）。
//!
//! P2-11 观测默认关闭；设置 `DDRUN_FRECENCY_OBSERVE=1` 后，每次 Root 空查询
//! 激活向本地 `frecency-observations.jsonl` 追加一条记录。样本分母 = 记录数，
//! Top5 命中分子 = `hit=true` 的记录数；Top5 构成 = 各 `top5` 键的出现次数。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// 单条使用记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageEntry {
    /// 累计激活次数。
    pub count: u32,
    /// 最近一次激活的 Unix 秒（仅观测记录，暂不参与排序）。
    pub last_ts: u64,
}

/// P2-11：Root 空查询 Top5 观测样本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrecencyObservation {
    /// 激活时刻的 Unix 秒。
    pub ts: u64,
    /// 激活时刻的本地日期（`YYYY-MM-DD`），用于逐日重算样本量。
    pub day: String,
    /// 激活前可见列表的前 5 个使用记录键；不足 5 个时取全部。
    pub top5: Vec<String>,
    /// 实际激活项的使用记录键。
    pub selected: String,
    /// 实际激活项在可见列表中的 1-based 排名。
    pub selected_rank: usize,
    /// 激活前可见项总数。
    pub visible_count: usize,
    /// 是否命中 Top5（`selected_rank <= top5.len()`）。
    pub hit: bool,
}

impl FrecencyObservation {
    pub fn new(
        ts: u64,
        day: impl Into<String>,
        mut top5: Vec<String>,
        selected: impl Into<String>,
        selected_rank: usize,
        visible_count: usize,
    ) -> Self {
        top5.truncate(FRECENCY_TOP_N);
        Self {
            ts,
            day: day.into(),
            hit: selected_rank > 0 && selected_rank <= top5.len(),
            top5,
            selected: selected.into(),
            selected_rank,
            visible_count,
        }
    }
}

/// P2-11 观测环境开关；仅显式 `1` 启用。
pub const FRECENCY_OBSERVE_ENV: &str = "DDRUN_FRECENCY_OBSERVE";
/// 空查询 Top5 的固定口径。
pub const FRECENCY_TOP_N: usize = 5;

/// 使用频次表（进程内权威副本；`PanelState` 只持有不可变快照 [`Usage::scores`]）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    entries: BTreeMap<String, UsageEntry>,
}

/// 注入 [`crate::state::PanelState`] 的排序快照（键 → count）。
/// `Arc` 使「应用侧更新 + 面板侧只读」零拷贝共享。
pub type UsageScores = Arc<BTreeMap<String, u32>>;

/// 使用记录键（`ext_id \u{1f} item_id`）。
pub fn usage_key(ext_id: &str, item_id: &str) -> String {
    format!("{ext_id}\u{1f}{item_id}")
}

/// `usage.json` 路径 = 数据根目录下、与 `config.json` 同目录的兄弟文件。
fn usage_file() -> Option<PathBuf> {
    dd_host::manifest::config_file().map(|p| p.with_file_name("usage.json"))
}

fn frecency_observation_file() -> Option<PathBuf> {
    dd_host::manifest::config_file().map(|p| p.with_file_name("frecency-observations.jsonl"))
}

fn frecency_observation_enabled_value(value: Option<&str>) -> bool {
    value == Some("1")
}

pub fn frecency_observation_enabled() -> bool {
    frecency_observation_enabled_value(std::env::var(FRECENCY_OBSERVE_ENV).ok().as_deref())
}

fn append_frecency_observation_to(
    path: &Path,
    observation: &FrecencyObservation,
) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(observation)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    line.push(b'\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(&line)?;
    file.flush()
}

/// best-effort 追加本地观测；失败仅 warn，不影响激活主链。
pub fn append_frecency_observation(observation: &FrecencyObservation) {
    let Some(path) = frecency_observation_file() else {
        return;
    };
    if let Err(e) = append_frecency_observation_to(&path, observation) {
        log::warn!("[dd-gui] frecency 观测写盘失败（忽略）：{e}");
    }
}

#[derive(Serialize, Deserialize)]
struct UsageFile {
    version: u32,
    entries: BTreeMap<String, UsageEntry>,
}

impl Usage {
    /// 从 `usage.json` 读；文件缺失 / 读盘失败 / 解析失败 → 空表（失败仅 warn）。
    pub fn load() -> Self {
        let Some(path) = usage_file() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<UsageFile>(&bytes) {
                Ok(file) if file.version == 1 => Self {
                    entries: file.entries,
                },
                Ok(file) => {
                    log::warn!(
                        "[dd-gui] usage.json 版本 {} 不识别（当前 1），忽略使用数据",
                        file.version
                    );
                    Self::default()
                }
                Err(e) => {
                    log::warn!("[dd-gui] usage.json 解析失败，忽略使用数据：{e}");
                    Self::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => {
                log::warn!("[dd-gui] usage.json 读取失败，忽略使用数据：{e}");
                Self::default()
            }
        }
    }

    /// 记录一次激活（count +1、last_ts 刷新）。
    pub fn record(&mut self, ext_id: &str, item_id: &str, now: u64) {
        let entry = self
            .entries
            .entry(usage_key(ext_id, item_id))
            .or_insert(UsageEntry {
                count: 0,
                last_ts: now,
            });
        entry.count = entry.count.saturating_add(1);
        entry.last_ts = now;
    }

    /// 该项的使用计数（未记录 = 0）。
    pub fn count(&self, ext_id: &str, item_id: &str) -> u32 {
        self.entries
            .get(&usage_key(ext_id, item_id))
            .map(|e| e.count)
            .unwrap_or(0)
    }

    /// 不可变排序快照（注入 `PanelState::set_usage`）。
    pub fn scores(&self) -> UsageScores {
        Arc::new(
            self.entries
                .iter()
                .map(|(k, e)| (k.clone(), e.count))
                .collect(),
        )
    }

    /// 原子落盘（复用 settings 的 `atomic_write`，R-02 同口径）；best-effort。
    pub fn save(&self) {
        let Some(path) = usage_file() else {
            return;
        };
        let file = UsageFile {
            version: 1,
            entries: self.entries.clone(),
        };
        match serde_json::to_vec(&file) {
            Ok(bytes) => {
                if let Err(e) = crate::settings::atomic_write(&path, &bytes) {
                    log::warn!("[dd-gui] usage.json 写盘失败（忽略）：{e}");
                }
            }
            Err(e) => log::warn!("[dd-gui] usage.json 序列化失败（忽略）：{e}"),
        }
    }

    /// 清空（设置页「重置使用数据」；调用方负责 save + 快照同步）。
    pub fn reset(&mut self) {
        self.entries.clear();
    }

    /// 是否无任何记录（测试/设置页空态判断）。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_increments_and_updates_ts() {
        let mut u = Usage::default();
        u.record("ext.a", "cmd1", 100);
        u.record("ext.a", "cmd1", 200);
        u.record("ext.a", "cmd2", 300);
        assert_eq!(u.count("ext.a", "cmd1"), 2);
        assert_eq!(u.count("ext.a", "cmd2"), 1);
        assert_eq!(u.count("ext.b", "cmd1"), 0);
        assert_eq!(u.entries[&usage_key("ext.a", "cmd1")].last_ts, 200);
    }

    #[test]
    fn json_roundtrip_and_corrupt_defaults() {
        let mut u = Usage::default();
        u.record("ext.a", "cmd1", 42);
        let file = UsageFile {
            version: 1,
            entries: u.entries.clone(),
        };
        let bytes = serde_json::to_vec(&file).unwrap();
        let parsed: UsageFile = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.entries, u.entries);

        let dir = std::env::temp_dir().join("dd-run-usage-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("corrupt.json");
        std::fs::write(&path, b"{not json").unwrap();
        assert!(Usage::load_from(&path).is_empty(), "损坏文件 → 空表");

        let path2 = dir.join("future_version.json");
        std::fs::write(
            &path2,
            br#"{"version":99,"entries":{"x":{"count":1,"last_ts":0}}}"#,
        )
        .unwrap();
        assert!(
            Usage::load_from(&path2).is_empty(),
            "更高版本 → 空表 + warn"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_uses_unit_separator() {
        assert_eq!(usage_key("ext.a", "cmd1"), "ext.a\u{1f}cmd1");
        // 键单射前提 = ext_id / item_id 不含 \u{1f}（协议 id 为 token 文法，
        // 控制字符不出现；见模块文档）。混淆注入攻击面不存在：键只用于本机排序。
    }

    #[test]
    fn frecency_observation_gate_is_opt_in() {
        assert_eq!(FRECENCY_OBSERVE_ENV, "DDRUN_FRECENCY_OBSERVE");
        assert!(!frecency_observation_enabled_value(None));
        assert!(!frecency_observation_enabled_value(Some("")));
        assert!(!frecency_observation_enabled_value(Some("0")));
        assert!(!frecency_observation_enabled_value(Some("true")));
        assert!(frecency_observation_enabled_value(Some("1")));
    }

    #[test]
    fn frecency_observation_top5_boundary_and_jsonl_roundtrip() {
        let top5 = vec![
            "ext.a\u{1f}cmd1".to_string(),
            "ext.a\u{1f}cmd2".to_string(),
            "ext.a\u{1f}cmd3".to_string(),
            "ext.a\u{1f}cmd4".to_string(),
            "ext.a\u{1f}cmd5".to_string(),
        ];
        let hit = FrecencyObservation::new(
            1_700_000_000,
            "2026-11-27",
            top5.clone(),
            "ext.a\u{1f}cmd5",
            5,
            7,
        );
        assert!(hit.hit, "第 5 项仍属 Top5 分子");

        let miss =
            FrecencyObservation::new(1_700_000_001, "2026-11-27", top5, "ext.a\u{1f}cmd6", 6, 7);
        assert!(!miss.hit, "第 6 项只进分母不进分子");

        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dd-run-frecency-observe-test-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("frecency-observations.jsonl");
        append_frecency_observation_to(&path, &hit).unwrap();
        append_frecency_observation_to(&path, &miss).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2, "观测应追加而不是覆盖");
        let parsed_hit: FrecencyObservation = serde_json::from_str(lines[0]).unwrap();
        let parsed_miss: FrecencyObservation = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(parsed_hit, hit);
        assert_eq!(parsed_miss, miss);

        let records = [parsed_hit, parsed_miss];
        let samples = records.len();
        let hits = records.iter().filter(|record| record.hit).count();
        assert_eq!((samples, hits), (2, 1), "分母=样本数，分子=hit 数");

        let mut daily_samples = BTreeMap::new();
        let mut top5_composition = BTreeMap::new();
        for record in &records {
            *daily_samples.entry(record.day.as_str()).or_insert(0) += 1;
            for key in &record.top5 {
                *top5_composition.entry(key.as_str()).or_insert(0) += 1;
            }
        }
        assert_eq!(daily_samples["2026-11-27"], 2);
        assert_eq!(top5_composition["ext.a\u{1f}cmd1"], 2);

        std::fs::remove_dir_all(dir).unwrap();
    }
}
