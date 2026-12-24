//! M4 宿主 fallback 轮：兜底模板拉取链路与渲染（协议 §6.2）。

use crate::app::inline_files::FILE_SEARCH_FALLBACK_ITEM_ID;
use crate::app::{PaletteApp, FILE_SEARCH_EXT_ID};
use crate::ext_client::ExtClient;
use crate::state::PanelItem;
use dd_protocol::model::CommandItem;
use eframe::egui;
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;
use std::thread;

/// 后台 `fallback_commands` 拉取的结果（M4 宿主 fallback 轮）。
pub(crate) struct FallbackFetchOutcome {
    pub(crate) ext_id: String,
    /// `Some` = warm 客户端取走后归还；`None` = 桩复热场景（拉完即丢，
    /// 不保活——兜底模板与客户端生命周期解耦）。
    pub(crate) proc: Option<ExtClient>,
    /// 扩展显示名（渲染 section 兜底用；与模板一起存入 store）。
    pub(crate) name: String,
    pub(crate) result: Result<Vec<CommandItem>, String>,
}

/// 查询同步点（显式状态引用版本，供绘制层视图结构与 `PaletteApp` 共用）。
pub(crate) fn sync_fallback_in(view: &mut crate::app::UiViewState, pool: &mut crate::app::ExtPool) {
    let page = view.stack.current();
    if page.page_id.is_some() || pool.aggregating || page.is_loading {
        return; // 嵌套页有自己的过滤（get_items search）；加载中不打扰
    }
    let query = page.list.query().to_string();
    if query.is_empty() || page.list.has_regular_match() {
        view.stack.current_mut().list.clear_fallback();
        return;
    }
    // 无匹配：渲染缓存模板（缓存空 → 空集，列表区回落"没有匹配项"）
    let rendered = render_fallback_items_in(view, pool, &query);
    view.stack.current_mut().list.set_fallback(rendered);
    // 若还有扩展未拉取模板且当前无在途请求 → 链式发起（每轮 1 个）
    start_fallback_fetch_chain_in(view, pool);
}

/// 渲染当前查询的兜底项（`sync_fallback_in` / `rerender_fallback` 共用）。
///
/// A2 去重：根页已有内联文件行时剔除文件搜索兜底入口（`files.search.query`
/// 「在文件中搜索 {query}」）——它与文件分组末尾的「查看更多文件结果」是同一动作
/// （带当前查询进文件页），同屏出现就是重复行；无内联文件行（无命中 / 内联关闭 /
/// 尚未返回 / 被清空）时保留，用户仍可从兜底入口进文件页。其他扩展的兜底项
/// 不受影响、顺序不变。
pub(crate) fn render_fallback_items_in(
    view: &crate::app::UiViewState,
    pool: &crate::app::ExtPool,
    query: &str,
) -> Vec<PanelItem> {
    let mut rendered = pool.fallback_store.render(query, view.lang_effective);
    if view.stack.current().list.inline_len() > 0 {
        rendered.retain(|it| {
            !(it.ext_id == FILE_SEARCH_EXT_ID && it.id == FILE_SEARCH_FALLBACK_ITEM_ID)
        });
    }
    rendered
}

/// 链式拉取（显式状态引用版本）：找第一个「需要模板 且 有 warm 进程」的
/// 扩展，take 进程后在后台线程调 `fallback_commands`；完成后
/// [`PaletteApp::poll_fallback`] 存模板并继续下一个（每次 1 个在途）。
pub(crate) fn start_fallback_fetch_chain_in(
    view: &crate::app::UiViewState,
    pool: &mut crate::app::ExtPool,
) {
    if pool.fallback_rx.is_some() {
        return; // 已有在途
    }
    // 当前根页查询已出现常规匹配时不再预取兜底模板：模板只在「无匹配」时
    // 使用。判据不含根页内联文件行——它们与兜底项同屏（排在兜底项之前），
    // 兜底模板仍需要就绪。
    let page = view.stack.current();
    if page.page_id.is_none()
        && !page.is_settings
        && !page.list.query().is_empty()
        && page.list.has_regular_match()
    {
        return;
    }
    let target = pool
        .processes
        .iter()
        .find(|(id, _)| pool.fallback_store.wants(id))
        .map(|(id, _)| id.clone());
    let Some(ext_id) = target else {
        return;
    };
    let name = pool
        .exts
        .iter()
        .find(|e| e.manifest.id == ext_id)
        .map(|e| e.manifest.name.clone())
        .unwrap_or_default();
    pool.fallback_store.begin_fetch(&ext_id);
    let idx = pool
        .processes
        .iter()
        .position(|(id, _)| *id == ext_id)
        .expect("target 来自 processes，必在");
    let (_, mut proc) = pool.processes.remove(idx);
    pool.inflight.insert(ext_id.clone());
    log::debug!("[dd-gui] 拉取兜底模板：ext={ext_id}");
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = crate::fallback::fetch_fallback_commands(&mut proc);
        let _ = tx.send(FallbackFetchOutcome {
            ext_id,
            proc: Some(proc),
            name,
            result,
        });
    });
    pool.fallback_rx = Some(rx);
}

impl PaletteApp {
    // ── M4 宿主 fallback（协议 §6.2：搜索无匹配时展示兜底命令） ──────────

    /// 查询同步点：Root 页且查询非空且**常规无匹配**时，用缓存的兜底模板
    /// 渲染出展示项并注入列表；有匹配/空查询/嵌套页则清空展示（模板缓存保留）。
    /// 每帧由 `draw_panel` 调用（模板渲染开销极小，且 `store` 内做过去重）。
    #[cfg(test)]
    pub(crate) fn sync_fallback(&mut self) {
        sync_fallback_in(&mut self.view, &mut self.pool);
    }

    /// 链式拉取：找第一个「需要模板 且 有 warm 进程」的扩展，take 进程后在
    /// 后台线程调 `fallback_commands`；完成后 [`Self::poll_fallback`] 存模板并
    /// 继续下一个（每次 1 个在途，遵守协议 §4 同进程串行化）。
    pub(crate) fn start_fallback_fetch_chain(&mut self) {
        start_fallback_fetch_chain_in(&self.view, &mut self.pool);
    }

    /// 后台 `fallback_commands` 结果：存模板（非空 → Ready；空/失败 → Exhausted
    /// 不再重拉）→ 归还/丢弃进程 → 链式拉下一个 → 重渲染当前查询的兜底项。
    pub(crate) fn poll_fallback(&mut self, ctx: &egui::Context) {
        let (outcome, disconnected) = match &self.pool.fallback_rx {
            Some(rx) => match rx.try_recv() {
                Ok(o) => (Some(o), false),
                Err(TryRecvError::Empty) => (None, false),
                Err(TryRecvError::Disconnected) => (None, true),
            },
            None => (None, false),
        };
        if disconnected {
            self.pool.fallback_rx = None;
        }
        let Some(outcome) = outcome else {
            return;
        };
        let FallbackFetchOutcome {
            ext_id,
            proc,
            name,
            result,
        } = outcome;
        self.pool.inflight.remove(&ext_id);
        self.pool.fallback_rx = None;
        match result {
            Ok(templates) => {
                self.pool.fallback_store.store(&ext_id, &name, templates);
                log::debug!(
                    "[dd-gui] 兜底模板就绪：ext={ext_id}（{} 条）",
                    self.pool.fallback_store.template_count(&ext_id)
                );
                ctx.request_repaint(); // 模板到达 → 立即重绘展示兜底项
            }
            Err(e) => {
                log::warn!("[dd-gui] fallback_commands 失败：ext={ext_id}：{e}（本会话不再重试）");
                self.pool.fallback_store.store_failure(&ext_id);
            }
        }
        if let Some(mut p) = proc {
            if p.has_exited() {
                // A8：拉取期间进程崩溃 → 丢弃死进程、回落 stub（不误判为正常）
                self.drop_source_to_stub(&ext_id);
            } else {
                self.store_warm_process(ext_id.clone(), p);
            }
        }
        // 链式拉下一个未取模板的扩展
        self.start_fallback_fetch_chain();
        // 当前查询可能已匹配到新模板 → 重渲染
        self.rerender_fallback();
        ctx.request_repaint();
    }

    /// 无匹配时用 store 最新状态重渲染兜底项（拉取完成后调用）。
    pub(crate) fn rerender_fallback(&mut self) {
        let page = self.view.stack.current();
        if page.page_id.is_some() || page.is_loading || page.list.has_regular_match() {
            return;
        }
        let query = page.list.query().to_string();
        if query.is_empty() {
            return;
        }
        let rendered = render_fallback_items_in(&self.view, &self.pool, &query);
        self.view.stack.current_mut().list.set_fallback(rendered);
    }
}

#[cfg(test)]
mod tests;
