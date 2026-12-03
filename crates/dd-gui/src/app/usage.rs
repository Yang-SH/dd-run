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
    ///（排序行为与本功能引入前逐字节一致——快照金图零影响的关键）；
    /// `PanelState::set_usage` 自判快照未变化时为 no-op，不触发重算。
    pub(crate) fn sync_usage_index(&mut self) {
        let scores = if self.pool.usage.is_empty() {
            None
        } else {
            Some(self.pool.usage.scores())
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
            .map(|(_, item)| crate::usage::usage_key(&item.ext_id, &item.id))
            .collect();
        Some(crate::usage::FrecencyObservation::new(
            ts,
            day.to_string(),
            top5,
            crate::usage::usage_key(&selected.ext_id, &selected.id),
            selected_rank,
            visible.len(),
        ))
    }

    /// 记录一次条目激活（`confirm_selected` 唯一调用点——Root/嵌套页、
    /// 键盘/鼠标共用）。记录即原子落盘（激活为低频人工动作）。
    pub(crate) fn record_usage(&mut self, ext_id: &str, item_id: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.pool.usage.record(ext_id, item_id, now);
        // 测试不落盘（核对轮记档）：`make_app` 夹具无路径注入，`save()` 写的是
        // 真实 `%APPDATA%\dd-run\usage.json`——reset 测试会把开发者真实数据清空。
        #[cfg(not(test))]
        self.pool.usage.save();
        self.sync_usage_index();
    }

    /// 设置页「重置使用数据」：清表 + 落盘 + 快照回退 + 确认 toast。
    pub(crate) fn reset_usage_data(&mut self) {
        self.pool.usage.reset();
        // 同 [`Self::record_usage`]：测试不落盘。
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
mod tests {
    use crate::state::PanelItem;
    use crate::state::PanelState;
    use crate::test_support::{ctx, make_app};
    use dd_protocol::model::CommandRef;

    /// 激活记录：confirm_selected（找不到扩展、invoke 不发）仍计数 + 快照注入。
    #[test]
    fn confirm_selected_records_usage_and_syncs_snapshot() {
        let mut app = make_app();
        let mut item = PanelItem::new("cmd1");
        item.ext_id = "ext.a".into();
        item.command = CommandRef::Invoke;
        app.view.stack.root_mut().list = PanelState::new(vec![item]);

        app.confirm_selected(&ctx());

        assert_eq!(app.pool.usage.count("ext.a", "cmd1"), 1, "激活应计数");
        assert!(app.view.usage_scores.is_some(), "记录后应注入排序快照");
        // 重复激活累计
        app.confirm_selected(&ctx());
        assert_eq!(app.pool.usage.count("ext.a", "cmd1"), 2);
    }

    /// 重置：清表 + 快照回退为 None（排序行为回到引入前）。
    #[test]
    fn reset_usage_data_clears_and_unsets_snapshot() {
        let mut app = make_app();
        let mut item = PanelItem::new("cmd1");
        item.ext_id = "ext.a".into();
        app.view.stack.root_mut().list = PanelState::new(vec![item]);
        app.record_usage("ext.a", "cmd1");
        assert!(app.view.usage_scores.is_some());

        app.reset_usage_data();

        assert!(app.pool.usage.is_empty(), "重置应清空记录");
        assert!(app.view.usage_scores.is_none(), "重置后快照应回 None");
        assert!(app.pool.usage.scores().is_empty());
    }

    #[test]
    fn frecency_observation_captures_empty_query_root_top5_and_actual_hit() {
        let mut app = make_app();
        let items = (1..=7)
            .map(|n| {
                let mut item = PanelItem::new(format!("cmd{n}"));
                item.ext_id = "ext.a".into();
                item
            })
            .collect();
        app.view.stack.root_mut().list = PanelState::new(items);

        app.view
            .stack
            .root_mut()
            .list
            .select_by_identity("ext.a", "cmd6");
        let miss = app
            .capture_frecency_observation(1_700_000_000, "2026-11-27")
            .expect("空查询 Root 且选中项可见应产生样本");
        assert_eq!(
            miss.top5,
            vec![
                crate::usage::usage_key("ext.a", "cmd1"),
                crate::usage::usage_key("ext.a", "cmd2"),
                crate::usage::usage_key("ext.a", "cmd3"),
                crate::usage::usage_key("ext.a", "cmd4"),
                crate::usage::usage_key("ext.a", "cmd5"),
            ]
        );
        assert_eq!(miss.selected, crate::usage::usage_key("ext.a", "cmd6"));
        assert_eq!(miss.selected_rank, 6);
        assert_eq!(miss.visible_count, 7);
        assert!(!miss.hit, "Top5 外激活只计入分母");

        app.view
            .stack
            .root_mut()
            .list
            .select_by_identity("ext.a", "cmd3");
        let hit = app
            .capture_frecency_observation(1_700_000_001, "2026-11-27")
            .unwrap();
        assert_eq!(hit.selected_rank, 3);
        assert!(hit.hit, "Top5 内激活计入分子");

        app.view.stack.root_mut().list.set_query("   ");
        let whitespace = app
            .capture_frecency_observation(1_700_000_002, "2026-11-27")
            .expect("纯空白查询与空查询呈现相同 Top5，应计入样本");
        assert_eq!(whitespace.selected_rank, 3);
        assert!(whitespace.hit);

        app.view.stack.root_mut().list.set_query("cmd");
        assert!(
            app.capture_frecency_observation(1_700_000_003, "2026-11-27")
                .is_none(),
            "非空查询不进入空查询 Top5 观测"
        );

        app.view.stack.root_mut().list.set_query("");
        app.view.stack.push(crate::navigation::PageState::nested(
            "page.a",
            "Page A",
            "ext.a",
            Vec::new(),
        ));
        assert!(
            app.capture_frecency_observation(1_700_000_004, "2026-11-27")
                .is_none(),
            "嵌套页不进入 Root 空查询观测"
        );
    }
}
