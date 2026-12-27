//! §5.1（dd-run-改进分析.md）：使用频次（frecency）的应用侧装配——
//! 启动加载 / 激活记录 / 排序快照注入 / 设置页重置。
//!
//! 数据权威副本在 `pool.usage`（[`crate::usage::Usage`]）；`PanelState` 只持
//! `view.usage_scores` 快照参与排序。Root 列表被聚合整包替换（`aggregate.rs`
//! 的 `*root_mut() = root`）会丢快照——两处重建点之后均调 [`PaletteApp::sync_usage_index`]
//! 重新注入。

use super::*;
use crate::app::toast_state::ToastKind;

impl PaletteApp {
    /// bin 入口装配：从 `usage.json` 装载使用频次并注入排序快照。
    /// 刻意不在 [`PaletteApp::new`] 内做（保持纯注入——测试夹具不碰文件系统）。
    /// `pub`：调用方是 bin（`main.rs`），在 lib 外。
    pub fn load_usage(&mut self) {
        self.pool.usage = crate::usage::Usage::load();
        self.sync_usage_index();
    }

    /// `pool.usage` → `view.usage_scores` → Root 列表。空表注入 `None`
    ///（排序回落基础序——快照金图零影响的关键）；快照按当前时刻重建
    ///（近因窗口基准 `now`）。`PanelState::set_usage` 自判快照未变化时为
    /// no-op，不触发重算。
    pub(crate) fn sync_usage_index(&mut self) {
        let scores = if self.pool.usage.is_empty() {
            None
        } else {
            Some(self.pool.usage.scores(crate::usage::now_unix()))
        };
        self.view.usage_scores = scores.clone();
        self.view.stack.root_mut().list.set_usage(scores);
    }

    /// P2-11：采集激活前用户实际看到的 Root 空查询 Top5。
    /// 非 Root、非空查询、空列表或选中项不可见均不产生样本。
    pub(crate) fn capture_frecency_observation(
        &self,
        ts: u64,
        day: &str,
    ) -> Option<crate::usage::FrecencyObservation> {
        if !self.view.stack.at_root() {
            return None;
        }
        let list = &self.view.stack.current().list;
        if !list.query().trim().is_empty() {
            return None;
        }
        let visible: Vec<_> = list.filtered().collect();
        if visible.is_empty() {
            return None;
        }
        let selected = list.selected_item()?;
        let selected_rank = visible
            .iter()
            .position(|(_, item)| item.ext_id == selected.ext_id && item.id == selected.id)?
            + 1;
        let top5 = visible
            .iter()
            .take(crate::usage::FRECENCY_TOP_N)
            .map(|(_, item)| frecency_observation_key(item))
            .collect();
        Some(crate::usage::FrecencyObservation::new(
            ts,
            day.to_string(),
            top5,
            frecency_observation_key(selected),
            selected_rank,
            visible.len(),
        ))
    }

    /// 记录一次条目激活（`confirm_selected` 唯一调用点——Root/嵌套页、
    /// 键盘/鼠标共用）。稳定身份键由 [`crate::usage::ranking_identity`] 给出
    ///（`None` = 窗口切换器/最近文件/内联提示行等，不记录）。记录即原子落盘
    ///（激活为低频人工动作）。
    pub(crate) fn record_usage_for_item(&mut self, item: &crate::state::PanelItem) {
        let Some(key) = crate::usage::ranking_identity(item) else {
            return;
        };
        self.pool.usage.record_key(&key, crate::usage::now_unix());
        // 测试不落盘（核对轮记档）：`make_app` 夹具无路径注入，`save()` 写的是
        // 真实 `%APPDATA%\dd-run\usage.json`——reset 测试会把开发者真实数据清空。
        #[cfg(not(test))]
        self.pool.usage.save();
        self.sync_usage_index();
    }

    /// 设置页「重置使用数据」：清表 + 落盘 + 快照回退 + 确认 toast。
    pub(crate) fn reset_usage_data(&mut self) {
        self.pool.usage.reset();
        // 同 [`Self::record_usage_for_item`]：测试不落盘。
        #[cfg(not(test))]
        self.pool.usage.save();
        self.sync_usage_index();
        let lang = self.view.lang_effective;
        self.show_toast_kind(
            ToastKind::Info,
            crate::text::t(lang, "toast.usage_reset"),
            Some(2_000),
        );
    }
}

#[cfg(test)]
mod tests;

/// P2-11 观测键：与激活记录同口径（稳定身份键；无键条目回落通用 `usage_key`）。
fn frecency_observation_key(item: &crate::state::PanelItem) -> String {
    crate::usage::ranking_identity(item)
        .unwrap_or_else(|| crate::usage::usage_key(&item.ext_id, &item.id))
}
