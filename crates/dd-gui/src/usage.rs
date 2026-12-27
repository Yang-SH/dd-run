//! §5.1（dd-run-改进分析.md）：使用频次（frecency）——启动器第一体验排序依据。
//!
//! 数据形态（`usage.json` 冻结为 version 1，存量文件直接兼容）：`{key: {count, last_ts}}`。
//! 2026-12-26 排序方案（`docs/archive/search-ranking-plan-2026-12-26.md`）：
//! - **稳定身份键**（[`ranking_key`] / [`ranking_identity`]）：应用 = `app:{标题}`、
//!   文件 = `file:{完整路径}`、其余 = `扩展 id \u{1f} 命令 id`；窗口切换器 /
//!   最近文件 / 内联文件提示行等宿主虚拟条目返回 `None`（不参与加成）。
//! - **加性使用加成**（[`UsageRanking`]）：`freq = 8·ln(1+count)`；`last_ts` 在
//!   最近 7 天内（`0 <= now - last_ts <= 7 天`）另 `+5`；`raw_boost = round(freq+近因)`；
//!   搜索态 `boost = min(24, raw_boost)`，空查询态不封顶（按 `raw_boost` 排序）。
//! - **空查询**：置顶组（头部）与最近文件组（尾部）不参与排序，仅中段按
//!   `(raw_boost desc, count desc)` 稳定排序（布局区间由 `PanelState::set_root_spans` 注入）。
//! - **有查询**：模糊命中项 `nucleo 分 + min(24, raw_boost)`（饱和加，不跨层级）；
//!   标题与查询精确相等且 nucleo 归为标题层（tier 1）时提到 level 2（恒先于其他命中，
//!   与是否启用 usage 无关）；内联地板行不加成。
//!
//! 记录点 = [`crate::app::invoke` 的 `confirm_selected`]（Root/嵌套页、键盘/鼠标
//! 共用的激活中枢）；每次记录即原子落盘（激活是低频人工动作，写放大可忽略）。
//! 文件损坏 → 空表 + warn（R-05 同口径：本地统计缺失可容忍，不阻塞面板）。
//!
//! P2-11 观测默认关闭；设置 `DDRUN_FRECENCY_OBSERVE=1` 后，每次 Root 空查询
//! 激活向本地 `frecency-observations.jsonl` 追加一条记录。样本分母 = 记录数，
//! Top5 命中分子 = `hit=true` 的记录数；Top5 构成 = 各 `top5` 键的出现次数。

use crate::state::PanelItem;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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

/// 应用类扩展 id（与 `aggregator::items::category_label_for` / `pin_key_for` 同口径）。
const APPS_EXT_ID: &str = "com.ddrun.apps";
/// 文件搜索扩展 id。
const FILESEARCH_EXT_ID: &str = "com.ddrun.filesearch";
/// 窗口切换器扩展 id（窗口集合随前台切换变化，不参与使用排序）。
const WINDOWS_EXT_ID: &str = "com.ddrun.windows";

/// 注入 [`crate::state::PanelState`] 的排序快照（按落盘键分族的预计算加成）。
/// `Arc` 使「应用侧更新 + 面板侧只读」零拷贝共享。
pub type UsageScores = Arc<UsageRanking>;

/// 使用记录键（`ext_id \u{1f} item_id`）。
pub fn usage_key(ext_id: &str, item_id: &str) -> String {
    format!("{ext_id}\u{1f}{item_id}")
}

// ── 排序方案（2026-12-26）：稳定身份键 + 有界使用加成 ─────────────────────

/// 频次项系数：`freq = FREQ_COEF · ln(1 + count)`。
pub const FREQ_COEF: f64 = 8.0;
/// 近因加成（最近 7 天内用过 +5）。
pub const RECENT_BONUS: u32 = 5;
/// 近因窗口（秒，7 天）。
pub const RECENT_WINDOW_SECS: u64 = 7 * 86_400;
/// 搜索态加性加成的上限（空查询态不封顶）。
pub const BOOST_CAP: u32 = 24;

/// 借用的排序身份键（零分配；查表/判定用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankingKey<'a> {
    /// 应用：`app:{标题}`（应用列表行 id 随枚举漂移，标题稳定）。
    App(&'a str),
    /// 文件：`file:{完整路径}`（Everything/本地索引项 id 随序号漂移）。
    File(&'a str),
    /// 其余扩展条目：`ext_id \u{1f} id`。
    Generic(&'a str, &'a str),
}

/// 条目的排序身份键；`None` = 不参与使用加成（见 [`ranking_key`]）。
pub fn ranking_key(item: &PanelItem) -> Option<RankingKey<'_>> {
    if item.ext_id == APPS_EXT_ID {
        return Some(RankingKey::App(&item.title));
    }
    // 文件搜索项：仅真实文件行（id = `files.open.<序号>` 且副标题 = 完整路径）用路径键；
    // 入口/提示/错误行（`files.dir` / `files.hint` / `files.error` / 截断提示等）副标题
    // 非路径，落到 Generic（或空副标题时同样兜底 Generic）。
    if item.ext_id == FILESEARCH_EXT_ID
        && item.id.starts_with("files.open.")
        && !item.subtitle.is_empty()
    {
        return Some(RankingKey::File(&item.subtitle));
    }
    if item.ext_id == WINDOWS_EXT_ID {
        return None;
    }
    // 宿主虚拟条目：最近文件（mtime 序尾追）与内联文件提示行（`inlinefiles:more/failed`）
    // 不参与使用加成；custom:/snippet:/direct: 等其余宿主虚拟条目走 Generic。
    if item.ext_id == crate::aggregator::HOST_CUSTOM_EXT_ID
        && (item.id.starts_with("inlinefiles:") || item.id.starts_with("recent:"))
    {
        return None;
    }
    Some(RankingKey::Generic(&item.ext_id, &item.id))
}

/// 落盘使用键（仅激活记录等需要持久化键的冷路径调用）；`None` = 不记录。
pub fn ranking_identity(item: &PanelItem) -> Option<String> {
    match ranking_key(item)? {
        RankingKey::App(title) => Some(format!("app:{title}")),
        RankingKey::File(path) => Some(format!("file:{path}")),
        RankingKey::Generic(ext_id, id) => Some(usage_key(ext_id, id)),
    }
}

/// 单条键的预计算加成（快照内按落盘键分族缓存，查表零分配）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoostEntry {
    /// 累计激活次数。
    pub count: u32,
    /// 空查询排序值（不封顶）。
    pub raw_boost: u32,
    /// 搜索态加性加成（`min(BOOST_CAP, raw_boost)`）。
    pub boost: u32,
}

impl BoostEntry {
    fn from_entry(entry: &UsageEntry, now: u64) -> Self {
        let freq = if entry.count == 0 {
            0.0
        } else {
            FREQ_COEF * (1.0 + f64::from(entry.count)).ln()
        };
        let recency = if entry.last_ts <= now && now - entry.last_ts <= RECENT_WINDOW_SECS {
            RECENT_BONUS
        } else {
            0
        };
        let raw_boost = (freq + f64::from(recency)).round() as u32;
        Self {
            count: entry.count,
            raw_boost,
            boost: raw_boost.min(BOOST_CAP),
        }
    }
}

/// 不可变排序快照（由 `Usage::scores(now)` 构建）：按落盘键前缀分族——
/// `app:` → [`Self::apps`]、`file:` → [`Self::files`]、其余含 `\u{1f}` 的
/// `ext_id \u{1f} id` → [`Self::items`]（无分隔符的异常键忽略）。
/// 查表全程借用 [`RankingKey`]，不分配 `String`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsageRanking {
    /// 快照构建时刻（Unix 秒；近因窗口判定的基准）。
    pub now: u64,
    apps: HashMap<String, BoostEntry>,
    files: HashMap<String, BoostEntry>,
    items: HashMap<String, HashMap<String, BoostEntry>>,
}

impl UsageRanking {
    /// 由落盘表构建快照（`now` = 当前 Unix 秒）。
    pub fn from_entries(entries: &BTreeMap<String, UsageEntry>, now: u64) -> Self {
        let mut ranking = Self {
            now,
            ..Self::default()
        };
        for (key, entry) in entries {
            let boost = BoostEntry::from_entry(entry, now);
            if let Some(title) = key.strip_prefix("app:") {
                ranking.apps.insert(title.to_string(), boost);
            } else if let Some(path) = key.strip_prefix("file:") {
                ranking.files.insert(path.to_string(), boost);
            } else if let Some((ext_id, item_id)) = key.split_once('\u{1f}') {
                ranking
                    .items
                    .entry(ext_id.to_string())
                    .or_default()
                    .insert(item_id.to_string(), boost);
            }
            // 无 `\u{1f}` 分隔符的未知键：忽略（不参与排序）。
        }
        ranking
    }

    /// 是否没有任何有效键（测试/空态判断）。
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.files.is_empty() && self.items.is_empty()
    }

    fn entry_for_key(&self, key: Option<RankingKey<'_>>) -> Option<BoostEntry> {
        match key? {
            RankingKey::App(title) => self.apps.get(title).copied(),
            RankingKey::File(path) => self.files.get(path).copied(),
            RankingKey::Generic(ext_id, item_id) => self.items.get(ext_id)?.get(item_id).copied(),
        }
    }

    /// 搜索态加性加成（`min(BOOST_CAP, raw_boost)`；未记录 / 无键 = 0）。
    pub fn boost_for_key(&self, key: Option<RankingKey<'_>>) -> u32 {
        self.entry_for_key(key).map_or(0, |e| e.boost)
    }

    /// 空查询排序值（不封顶；未记录 / 无键 = 0）。
    pub fn raw_boost_for_key(&self, key: Option<RankingKey<'_>>) -> u32 {
        self.entry_for_key(key).map_or(0, |e| e.raw_boost)
    }

    /// 使用次数（未记录 / 无键 = 0；空查询次级排序键）。
    pub fn count_for_key(&self, key: Option<RankingKey<'_>>) -> u32 {
        self.entry_for_key(key).map_or(0, |e| e.count)
    }

    /// 条目搜索态加成（借用查表，零分配）。
    pub fn boost_for_item(&self, item: &PanelItem) -> u32 {
        self.boost_for_key(ranking_key(item))
    }

    /// 条目空查询排序值（不封顶）。
    pub fn raw_boost_for_item(&self, item: &PanelItem) -> u32 {
        self.raw_boost_for_key(ranking_key(item))
    }

    /// 条目使用次数。
    pub fn count_for_item(&self, item: &PanelItem) -> u32 {
        self.count_for_key(ranking_key(item))
    }
}

/// 当前 Unix 秒（系统时钟异常回拨到纪元前 → 0）。
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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

    /// 按落盘键记录一次激活（count +1、last_ts 刷新）——激活记录主入口
    /// （键来自 [`ranking_identity`]）。
    pub fn record_key(&mut self, key: &str, now: u64) {
        let entry = self.entries.entry(key.to_string()).or_insert(UsageEntry {
            count: 0,
            last_ts: now,
        });
        entry.count = entry.count.saturating_add(1);
        entry.last_ts = now;
    }

    /// 记录一次激活（`ext_id \u{1f} item_id` 通用键；保留给测试与通用路径）。
    pub fn record(&mut self, ext_id: &str, item_id: &str, now: u64) {
        self.record_key(&usage_key(ext_id, item_id), now);
    }

    /// 该项的使用计数（未记录 = 0）。
    pub fn count(&self, ext_id: &str, item_id: &str) -> u32 {
        self.count_key(&usage_key(ext_id, item_id))
    }

    /// 按落盘键查询累计激活次数（未记录 = 0）。
    pub fn count_key(&self, key: &str) -> u32 {
        self.entries.get(key).map(|e| e.count).unwrap_or(0)
    }

    /// 不可变排序快照（注入 `PanelState::set_usage`）；`now` = 快照构建时刻。
    pub fn scores(&self, now: u64) -> UsageScores {
        Arc::new(UsageRanking::from_entries(&self.entries, now))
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
mod tests;
