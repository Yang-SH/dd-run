//! 缓存与懒加载（纯逻辑，不依赖 GUI/子进程，可单测）。
//!
//! 对齐 implementation.md §M3 与 design 文档 §6 / §8：
//! - [`FrozenCache`]：扩展 `top_level_commands` 落盘桩，键 = 扩展 id + `version`；
//!   version 变即失效。冷启动时先渲染桩（不拉起进程）满足 **A6** 的"frozen 不拉起"。
//! - [`LruWarmSet`]：保活 N 个扩展，超出则弹最久未用者（返回其 id 供宿主
//!   `close` + 终止进程 + 重新标 stub），满足 **A7**。
//! - [`ColdStartTimer`]：冷启动计时钩子，**A2** 的 200ms 为目标值、需真机实测；
//!   本结构只负责记录与计算耗时，不修改目标值。
//!
//! 本文件为 M3 的"逻辑层先行"部分；与 `dd-gui` 的聚合/进程接线（冷启动渲染桩、
//! 点击桩项复热）属下一轮 P-UI，不在本文件。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Duration;
use std::time::Instant;

use dd_protocol::model::CommandItem;
use serde::{Deserialize, Serialize};

/// 某扩展在某 `version` 下的冻结快照（即 `top_level_commands` 结果）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FrozenSnapshot {
    pub ext_id: String,
    pub version: String,
    pub commands: Vec<CommandItem>,
}

/// 冻结桩磁盘缓存（键 = 扩展 id + version）。
///
/// 落盘后冷启动可直接读回命令列表而**不拉起子进程**（A6 的"不拉起"判定在
/// 逻辑层即成立：调用方只需 `load` 而无需 `spawn`）。
#[derive(Clone)]
pub struct FrozenCache {
    dir: PathBuf,
}

impl FrozenCache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// 缓存文件路径：`{dir}/{stem}.{version}.json`。
    ///
    /// S-09（2026-09-24）：`stem = {sanitize(ext_id)}-{fnv1a32(ext_id):08x}`——
    /// 仅靠 `sanitize` 时不同 id 可映射到同一安全名（`a.b` 与 `a_b` 均为
    /// `a_b`），互相覆盖/伪造桩；追加原串 FNV-1a 指纹后，跨扩展碰撞需同时
    /// 通过字符折叠与 32 位指纹两道独立的映射（概率 ≈ 2^-32）。
    fn path(&self, ext_id: &str, version: &str) -> PathBuf {
        self.dir
            .join(format!("{}.{}.json", cache_stem(ext_id), sanitize(version)))
    }

    /// S-09 兼容路径（**一个版本**）：S-09 之前的旧文件名
    /// `{sanitize(ext_id)}.{sanitize(version)}.json`。
    fn legacy_path(&self, ext_id: &str, version: &str) -> PathBuf {
        self.dir
            .join(format!("{}.{}.json", sanitize(ext_id), sanitize(version)))
    }

    /// 读回快照；文件缺失 / 损坏 / 反序列化失败均返回 `None`（视为无桩）。
    ///
    /// 读取顺序：新名（含指纹）优先；缺失时回落旧名（升级兼容，一个版本）。
    /// 两条路径都**校验快照内 `ext_id` 与请求一致**——旧名存在碰撞窗口
    ///（S-09 之前即可被同安全名的其他扩展写入），ext_id 不符一律不采信。
    pub fn load(&self, ext_id: &str, version: &str) -> Option<FrozenSnapshot> {
        if let Ok(bytes) = std::fs::read(self.path(ext_id, version)) {
            return read_verified(&bytes, ext_id);
        }
        let bytes = std::fs::read(self.legacy_path(ext_id, version)).ok()?;
        read_verified(&bytes, ext_id)
    }

    /// 写入快照；目录不存在时自动创建。R-02：经 [`crate::atomic_write`]
    /// 原子落盘，写盘中途崩溃不产生半截桩文件。
    pub fn save(&self, snap: &FrozenSnapshot) -> std::io::Result<()> {
        let json = serde_json::to_vec(snap)?;
        crate::atomic_write(&self.path(&snap.ext_id, &snap.version), &json)
    }

    /// 若已存在同 id 但**不同 version** 的桩，删除之（返回是否删除）。
    /// 调用方在扩展 version 变化时调用，确保旧桩不污染冷启动。
    ///
    /// **版本判定以快照内 `version` 字段的精确字符串为准**（反序列化后比较），
    /// 不依赖文件名解析——文件名中的 version 经过 `sanitize`（`1.0`→`1_0`），
    /// 若直接拿它与原始 `version`（`1.0`）比较会恒不等，导致"同版本也被误删"
    /// （见下方单测）。解析失败的文件视为失效，一并删除。
    pub fn invalidate_if_version_changed(&self, ext_id: &str, version: &str) -> bool {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return false;
        };
        // S-09：新旧两套文件名前缀都清理——遗留旧名桩若不清，会经 load 的
        // 兼容回落路径被再次读到（复活已失效版本）。
        let prefixes = [
            format!("{}.", cache_stem(ext_id)),
            format!("{}.", sanitize(ext_id)),
        ];
        let mut removed = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if prefixes.iter().any(|p| name.starts_with(p)) && name.ends_with(".json") {
                let bytes = std::fs::read(entry.path()).unwrap_or_default();
                let parsed: Option<FrozenSnapshot> = serde_json::from_slice(&bytes).ok();
                let stale = match parsed {
                    Some(s) => s.version != version,
                    None => true,
                };
                if stale {
                    let _ = std::fs::remove_file(entry.path());
                    removed = true;
                }
            }
        }
        removed
    }

    /// 删除该扩展的**全部版本**桩（返回是否删除过）。
    ///
    /// 用途（M4 P4 宿主 fallback 轮）：设计文档 §6.3 规定"含兜底能力者一律视为
    /// fresh"——这类扩展必须保持活进程才能响应 `fallback_commands`，因此发现其
    /// 具备兜底能力后要把历史桩清掉，避免下次冷启动又读桩（无进程 → 兜底拉不到）。
    pub fn remove(&self, ext_id: &str) -> bool {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return false;
        };
        // S-09：同 invalidate——新旧两套前缀都清（遗留旧名桩也属"该扩展的历史桩"）
        let prefixes = [
            format!("{}.", cache_stem(ext_id)),
            format!("{}.", sanitize(ext_id)),
        ];
        let mut removed = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if prefixes.iter().any(|p| name.starts_with(p))
                && name.ends_with(".json")
                && std::fs::remove_file(entry.path()).is_ok()
            {
                removed = true;
            }
        }
        removed
    }
}

/// 文件名安全化：非字母数字统一替换为 `_`。
fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}

/// FNV-1a 32 位哈希（S-09）：为安全化文件名补充原串指纹，防字符折叠碰撞。
/// 纯本地实现，零依赖（dd-host 的依赖克制约束）。
fn fnv1a32(s: &str) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for b in s.as_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// S-09 缓存文件名主干：`{safe}-{hash:08x}`。
fn cache_stem(ext_id: &str) -> String {
    format!("{}-{:08x}", sanitize(ext_id), fnv1a32(ext_id))
}

/// S-09：读取并校验快照归属——`ext_id` 不符的桩一律不采信
///（跨扩展伪造即使文件名命中也被此拦下）。
fn read_verified(bytes: &[u8], ext_id: &str) -> Option<FrozenSnapshot> {
    let snap: FrozenSnapshot = serde_json::from_slice(bytes).ok()?;
    (snap.ext_id == ext_id).then_some(snap)
}

/// LRU 保活集合：最多保活 `capacity` 个扩展，超出则弹最久未用者。
///
/// 被弹出的 id 由调用方负责 `close` + 终止进程 + 重新标 stub（**A7**）。
pub struct LruWarmSet {
    capacity: usize,
    /// 队首 = 最近使用，队尾 = 最久未用；每项带**最后触达时刻**
    /// （供 [`Self::idle_victims`] 做空闲超时回收判定）。
    order: VecDeque<(String, Instant)>,
}

impl LruWarmSet {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity >= 1, "LRU 容量至少为 1");
        Self {
            capacity,
            order: VecDeque::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn contains(&self, ext_id: &str) -> bool {
        self.order.iter().any(|(id, _)| id == ext_id)
    }

    /// 触达（访问/保活）某扩展：已存在则移到队首；不存在则入队首。
    /// 若超出容量，弹出队尾（最久未用）并返回其 id，供调用方释放并标 stub。
    /// 返回 `None` 表示未触发驱逐。
    pub fn access(&mut self, ext_id: &str) -> Option<String> {
        self.access_at(ext_id, Instant::now())
    }

    /// [`Self::access`] 的显式时刻版本（单测注入用，避免依赖真实时钟）。
    pub fn access_at(&mut self, ext_id: &str, now: Instant) -> Option<String> {
        if let Some(pos) = self.order.iter().position(|(id, _)| id == ext_id) {
            self.order.remove(pos);
        }
        self.order.push_front((ext_id.to_string(), now));
        if self.order.len() > self.capacity {
            return self.order.pop_back().map(|(id, _)| id);
        }
        None
    }

    /// 主动移除（如扩展崩溃退出后从保活集剔除）。
    pub fn remove(&mut self, ext_id: &str) {
        if let Some(pos) = self.order.iter().position(|(id, _)| id == ext_id) {
            self.order.remove(pos);
        }
    }

    /// 该扩展的最后触达时刻（不在集内 → `None`）。
    pub fn last_access(&self, ext_id: &str) -> Option<Instant> {
        self.order
            .iter()
            .find(|(id, _)| id == ext_id)
            .map(|(_, t)| *t)
    }

    /// 空闲超 `ttl` 的扩展 id（**只读**，不改动集合；调用方负责驱逐）。
    /// 判据 =「最后触达时刻」距 `now` ≥ `ttl`；返回顺序 = 队尾（最久未用）优先。
    ///
    /// 用途：warm 进程**空闲超时回收**——`capacity` 大于扩展总数时 LRU 永不触发
    /// 驱逐，保活集行为上"只增不减"（宿主侧见 `dd-gui` 的 `warm_idle_reclaim`）。
    pub fn idle_victims_at(&self, now: Instant, ttl: Duration) -> Vec<String> {
        self.order
            .iter()
            .rev()
            .filter(|(_, last)| now.saturating_duration_since(*last) >= ttl)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// [`Self::idle_victims_at`] 的当前时刻便捷版。
    pub fn idle_victims(&self, ttl: Duration) -> Vec<String> {
        self.idle_victims_at(Instant::now(), ttl)
    }

    /// N4（2026-10-03）：运行时调整容量（设置页「预热容量」），返回因缩容
    /// 被驱逐的 id（队尾 = 最久未用优先，调用方负责 close + 回落 stub）。
    /// 扩容不追补——已保活的扩展保持原状，后续触达照常入队。
    pub fn set_capacity(&mut self, capacity: usize) -> Vec<String> {
        assert!(capacity >= 1, "LRU 容量至少为 1");
        self.capacity = capacity;
        let mut victims = Vec::new();
        while self.order.len() > self.capacity {
            if let Some((id, _)) = self.order.pop_back() {
                victims.push(id);
            }
        }
        victims
    }
}

/// 冷启动计时钩子（A2 实测用）。
///
/// 仅记录两个时点并计算耗时；不修改 200ms 目标值——实测不达标时做法是
/// 记录实测值与瓶颈并据此决策，而非下调目标（见 implementation.md R2）。
pub struct ColdStartTimer {
    spawn_start: Option<Instant>,
    first_interactive: Option<Instant>,
}

impl ColdStartTimer {
    pub fn new() -> Self {
        Self {
            spawn_start: None,
            first_interactive: None,
        }
    }

    /// 标记"开始拉起扩展/渲染桩"的时刻（冷启动起点）。
    pub fn mark_spawn_start(&mut self) {
        self.spawn_start = Some(Instant::now());
    }

    /// 标记"首屏可交互"的时刻（仅在首次有效，避免重复覆盖）。
    pub fn mark_first_interactive(&mut self) {
        if self.first_interactive.is_none() {
            self.first_interactive = Some(Instant::now());
        }
    }

    /// 冷启动耗时（毫秒）；两个时点都标记后才可得。
    pub fn duration_ms(&self) -> Option<u64> {
        match (self.spawn_start, self.first_interactive) {
            (Some(s), Some(f)) => Some(f.duration_since(s).as_millis() as u64),
            _ => None,
        }
    }
}

impl Default for ColdStartTimer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
