//! M4 P5（A3 / 决策 D3-A）：nucleo 模糊匹配封装（纯逻辑，可独立单测）。
//!
//! 匹配语义（P5 用户确认）：
//! - 查询按空白拆分为多个 atom（AND 组合，fzf 风格）；
//! - 大小写**不敏感**（`CaseMatching::Ignore`——保持 P5 前 contains 的语义）；
//! - Unicode 规范化开启（`Normalization::Smart`，重音等价）；
//! - 每个字段（title / subtitle / section / tags）**独立**打分，取最高分为
//!   该项得分——任一字段子序列命中即视为匹配（避免跨字段拼接产生的
//!   「查询横跨 title 尾 + subtitle 头」的伪命中）；
//! - 空白查询视为「全部可见」（与 P5 前 `q.is_empty() → true` 语义一致）。
//!
//! 拼音匹配**不在 P5 范围**（nucleo 原生不支持，需额外转换 crate，
//! 用户决策本轮不做、留作后续独立项）。

use crate::state::PanelItem;
use nucleo::pattern::{CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};

/// 一次查询的匹配器（`PanelState::set_query` 时构建，重算可见列表用）。
///
/// `pub`（§4.5）：纯逻辑零副作用，与 [`crate::aggregator::flatten`] 同理
/// 对外可构造——criterion bench（`benches/hot_paths.rs`）与单测直达。
pub struct FuzzyMatcher {
    pattern: Pattern,
    matcher: Matcher,
    /// [`Utf32Str::new`] 的复用缓冲（避免每字段每次分配）。
    buf: Vec<char>,
    /// 空白查询（trim 后为空）→ 全部可见。
    blank: bool,
}

impl FuzzyMatcher {
    pub fn new(query: &str) -> Self {
        Self {
            pattern: Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart),
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
            blank: query.trim().is_empty(),
        }
    }

    /// 该项得分（**字段分层** × 层内 nucleo 最高分；空白查询 → `Some(0)`；
    /// 无一命中 → `None`）。匹配判定 = `score(...).is_some()`。
    ///
    /// 返回值 = `(层 << 32) | nucleo 分` —— **层不同绝不互比**：
    /// - **层 1（标题层）**：`title` 及其派生拼音索引 `pinyin`；
    /// - **层 0（附属层）**：`subtitle` / `section` / `tags`。
    ///
    /// M6 批次 6.1（L4）：`item.pinyin`（全拼 + 首字母混合串）作为独立字段
    /// 参与打分——输入 `jsq` / `jisuanqi` 均可命中「计算器」；它属**标题层**
    /// （是 title 的派生表示，命中即等价于命中标题）。
    ///
    /// 分层由来（2026-09-19，真机反馈「搜 `steam` 时 Steam 不在第一个」）：
    /// 此前所有字段混在同一个池里取最高分，而 nucleo 对**前缀连续匹配不区分
    /// haystack 长度** —— 实测 `Steam`（标题精确，140 分）与
    /// `steam://rungameid/588650`（Steam 游戏副标题，140 分）**完全同分**，
    /// `recompute_visible` 的稳定排序遂回落到扩展侧字母序，把标题精确匹配的
    /// Steam 挤到第 5。分层后标题命中恒先于副标题命中，同层内仍按匹配质量排。
    pub fn score(&mut self, item: &PanelItem) -> Option<u64> {
        if self.blank {
            return Some(0);
        }
        let mut primary = self.field_score(&item.title);
        primary = primary.max(self.field_score(&item.pinyin));
        let mut secondary = self.field_score(&item.subtitle);
        secondary = secondary.max(self.field_score(&item.section));
        for tag in &item.tags {
            secondary = secondary.max(self.field_score(tag));
        }
        let (tier, score) = match (primary, secondary) {
            (Some(s), _) => (1u64, s),
            (None, Some(s)) => (0u64, s),
            (None, None) => return None,
        };
        Some((tier << 32) | u64::from(score))
    }

    /// 单字段打分（空字段不参与——空串对非空 query 恒不命中）。
    fn field_score(&mut self, hay: &str) -> Option<u32> {
        if hay.is_empty() {
            return None;
        }
        let h = Utf32Str::new(hay, &mut self.buf);
        self.pattern.score(h, &mut self.matcher)
    }

    /// N6：标题高亮**字符下标**（升序去重；空 = 无高亮）——二遍计算，评分
    /// 热路径（[`Self::score`]）不经过本函数。
    ///
    /// 取序：① title 直接命中（nucleo `Pattern::indices`——多 atom 索引逐
    /// atom 追加不排序，`sort_unstable + dedup` 收口）；② title 未中而拼音
    /// 索引命中 → 命中下标经 [`crate::state::pinyin_spans`] 映射回源汉字；
    /// ③ 附属层命中（title 与拼音均未中，如 `brws` 命中 subtitle）→ 空
    /// （不高亮标题）。空白查询 → 空。
    pub fn title_highlight(&mut self, item: &PanelItem) -> Vec<usize> {
        if self.blank {
            return Vec::new();
        }
        if let Some(mut idx) = self.field_indices(&item.title) {
            idx.sort_unstable();
            idx.dedup();
            return idx.into_iter().map(|i| i as usize).collect();
        }
        if !item.pinyin.is_empty() {
            if let Some(mut idx) = self.field_indices(&item.pinyin) {
                idx.sort_unstable();
                idx.dedup();
                let spans = crate::state::pinyin_spans(&item.title);
                let mut out: Vec<usize> = idx
                    .into_iter()
                    .filter_map(|i| spans.get(i as usize).copied())
                    .filter(|&t| t != crate::state::PINYIN_SPAN_GAP)
                    .collect();
                out.sort_unstable();
                out.dedup();
                return out;
            }
        }
        Vec::new()
    }

    /// 单字段命中下标（空字段不参与；无命中 → `None`，局部追加的索引随
    /// 每次调用的独立缓冲一起丢弃）。
    fn field_indices(&mut self, hay: &str) -> Option<Vec<u32>> {
        if hay.is_empty() {
            return None;
        }
        let h = Utf32Str::new(hay, &mut self.buf);
        let mut idx = Vec::new();
        self.pattern.indices(h, &mut self.matcher, &mut idx)?;
        Some(idx)
    }
}

#[cfg(test)]
mod tests;
