//! 根页内联文件搜索结果调度（根页输入时在命令结果之后追加「文件」分组）。
//!
//! 设计要点（见方案核对结论）：
//! - **复用池内同一个文件搜索客户端**：文件结果 id `files.open.{pid}` 的 pid 是
//!   扩展进程内索引，跨进程 invoke 会失效（打开/右键/复制路径全部失败），故内联
//!   查询与 Ctrl+F 文件页共用池内客户端，占用 `inflight` 串行化。
//! - **文件行可见 ⇒ 无内联请求在途**：查询变化即由 `PanelState::set_query`
//!   丢弃旧文件尾区；离开根页/重新唤起/聚合重启/进程驱逐都会清空分组。因此
//!   Enter/右键不会与内联查询争抢同一客户端。
//! - **Ctrl+F 延迟补发**：内联在途时页面请求登记 `deferred_page`，等客户端
//!   归还后按页面当前查询补发，不报「扩展忙」。
//! - 派发只在 `ui/panel.rs` 搜索框处理（`set_query`）之后执行，避免按旧查询
//!   发出过期请求；`logic` 只负责轮询、清理与延迟页补发。

use crate::aggregator::{self, HOST_CUSTOM_EXT_ID};
use crate::app::{PaletteApp, FILE_SEARCH_EXT_ID, FILE_SEARCH_PAGE_ID};
use crate::ext_client::ExtClient;
use crate::settings::Lang;
use crate::state::{pinyin_haystack, PanelItem};
use dd_protocol::messages::GetItemsResult;
use dd_protocol::model::{Icon, IconKind};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

/// 根页输入停止后发起文件搜索的去抖窗口。
pub(crate) const INLINE_DEBOUNCE: Duration = Duration::from_millis(250);

/// 根页内联文件结果条数上限（「查看更多」不计入）。
pub(crate) const INLINE_RESULT_LIMIT: usize = 5;

/// spawn/初始化失败后的静默冷却：避免每次输入都重复尝试拉起 sidecar。
const INLINE_SPAWN_COOLDOWN: Duration = Duration::from_secs(60);

/// 查询失败（典型是 `get_items` 2s 超时）后的自动重试间隔。
///
/// 2026-12-07 真机：Everything 忙时 ext 主循环可能被卡住一次，宿主侧就只剩
/// 「超时」这一种观感，而旧实现会把同一查询标成已查过、**同串输入不再重发**，
/// 用户看到的就是「文件结果就这么没了」。故失败先隔一段时间自动补发。
pub(crate) const INLINE_RETRY_DELAY: Duration = Duration::from_millis(1500);

/// 同一查询最多自动重试次数（超过即留痕并交给用户手动重试）。
const INLINE_MAX_RETRIES: u8 = 1;

/// 「文件搜索没有响应」占位行 id（`dispatch_invoke` 内部分发 = 立即重试）。
pub(crate) const INLINE_FAILED_ITEM_ID: &str = "inlinefiles:failed";

/// 「查看更多文件结果」宿主虚拟条目 id（`dispatch_invoke` 内部分发）。
pub(crate) const INLINE_MORE_ITEM_ID: &str = "inlinefiles:more";

/// 内联查询状态（挂在 `ExtPool`；单槽在途）。
#[derive(Default)]
pub(crate) struct InlineFileState {
    /// 在途 `get_items` 结果接收端。
    pub(crate) rx: Option<Receiver<InlineOutcome>>,
    /// 请求代次：查询变化 / 离开根页 / 重置时递增，用于丢弃过期结果。
    pub(crate) generation: u64,
    /// 最近一次已调度的查询（用于检测查询变化）。
    pub(crate) last_query: Option<String>,
    /// 当前已落地的文件结果对应查询（诊断 / 选中恢复判定）。
    pub(crate) applied_query: Option<String>,
    /// 去抖到期时刻。
    pub(crate) due: Option<Instant>,
    /// spawn 失败冷却截止时刻。
    pub(crate) cooldown_until: Option<Instant>,
    /// 当前查询已自动重试的次数（查询变化 / 重置时清零）。
    pub(crate) retries: u8,
}

impl InlineFileState {
    /// 重置调度状态（不丢弃在途接收端——结果返回后仍需归还客户端）。
    pub(crate) fn reset_scheduling(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.last_query = None;
        self.applied_query = None;
        self.due = None;
        self.retries = 0;
    }

    /// 一次失败之后：还有额度就排定一次自动重试并返回 true；
    /// 额度用完（或已经重试过）则只记下查询、返回 false，由调用方留痕。
    pub(crate) fn schedule_retry(&mut self, query: &str) -> bool {
        self.last_query = Some(query.to_string());
        self.applied_query = None;
        if self.retries >= INLINE_MAX_RETRIES {
            return false;
        }
        self.retries += 1;
        self.due = Some(Instant::now() + INLINE_RETRY_DELAY);
        true
    }

    /// 面板重新显示：清空调度与冷却，保留在途接收端（其代次已失效，仅用于归还客户端）。
    pub(crate) fn on_show(&mut self) {
        self.reset_scheduling();
        self.cooldown_until = None;
    }

    /// 聚合重启：丢弃在途接收端（旧进程属旧环境），完整重置。
    pub(crate) fn reset_for_aggregation(&mut self) {
        self.rx = None;
        self.reset_scheduling();
        self.cooldown_until = None;
    }
}

/// 内联 `get_items` 的后台结果。
pub(crate) struct InlineOutcome {
    pub(crate) generation: u64,
    pub(crate) query: String,
    pub(crate) proc: Option<ExtClient>,
    pub(crate) result: Result<GetItemsResult, String>,
    /// 本次是否由桩复热发起（成功时标记 source warm）。
    pub(crate) reheat: bool,
}

/// Ctrl+F / 文件页入口在内联在途时的延迟请求。
pub(crate) struct DeferredPage {
    pub(crate) ext_id: String,
    pub(crate) page_id: String,
    pub(crate) command_id: Option<String>,
}

/// 根页文件搜索结果是否具备查询条件（不含查询内容/可见性判定）。
fn inline_file_eligible_in(draft: &crate::app::SettingsDraft, pool: &crate::app::ExtPool) -> bool {
    let file_search_present = pool
        .exts
        .iter()
        .any(|e| e.manifest.id == FILE_SEARCH_EXT_ID)
        && !draft
            .settings
            .disabled_extensions
            .iter()
            .any(|d| d == FILE_SEARCH_EXT_ID);
    let crash_tripped = pool
        .crash_guards
        .get(FILE_SEARCH_EXT_ID)
        .map(|g| g.is_tripped())
        .unwrap_or(false);
    draft.settings.inline_file_search
        && file_search_present
        && aggregator::is_trusted(&pool.trust, FILE_SEARCH_EXT_ID)
        && !crash_tripped
}

/// 搜索框同步点（`ui/panel.rs` 中 `set_query` 之后调用）：
/// 维护分组清空、查询变化去抖与到期派发（显式状态引用版本，供绘制层
/// 视图结构与 `PaletteApp` 共用）。
pub(crate) fn sync_inline_files_in(
    ctx: &egui::Context,
    draft: &crate::app::SettingsDraft,
    view: &mut crate::app::UiViewState,
    pool: &mut crate::app::ExtPool,
) {
    let at_root = {
        let page = view.stack.current();
        page.page_id.is_none() && !page.is_settings
    };
    if !at_root {
        pool.inline_files.reset_scheduling();
        view.stack.root_mut().list.clear_inline_items();
        return;
    }
    let query = view.stack.current().list.query().trim().to_string();
    if query.is_empty() || !inline_file_eligible_in(draft, pool) {
        pool.inline_files.reset_scheduling();
        view.stack.current_mut().list.clear_inline_items();
        return;
    }
    // 聚合期间暂停派发；聚合重启已重置调度，完成后由查询变化路径重新武装。
    if pool.aggregating {
        pool.inline_files.reset_scheduling();
        return;
    }
    {
        let st = &mut pool.inline_files;
        if st.last_query.as_deref() != Some(query.as_str()) {
            st.reset_scheduling();
            st.last_query = Some(query.clone());
            st.applied_query = None;
            st.due = Some(Instant::now() + INLINE_DEBOUNCE);
        }
    }
    if pool.inline_files.rx.is_some() {
        return; // 在途：结果返回后再按最新查询重排
    }
    if let Some(until) = pool.inline_files.cooldown_until {
        if Instant::now() < until {
            return;
        }
    }
    if pool.inflight.contains(FILE_SEARCH_EXT_ID) || pool.page_rx.is_some() {
        log::debug!(
            "[dd-gui] 内联文件：等待客户端归还（inflight={} page_rx={}）",
            pool.inflight.contains(FILE_SEARCH_EXT_ID),
            pool.page_rx.is_some()
        );
        return; // 页面/调用/兜底请求在途：等待归还
    }
    let Some(due) = pool.inline_files.due else {
        return;
    };
    let now = Instant::now();
    if now < due {
        ctx.request_repaint_after(due - now);
        return;
    }
    log::debug!("[dd-gui] 内联文件：发起查询 query={query:?}");
    dispatch_inline_query_in(ctx, view.lang_effective, pool, &query);
}

/// 发起一次内联 `get_items`：warm 直发；不在池内则后台复热。
fn dispatch_inline_query_in(
    ctx: &egui::Context,
    lang: Lang,
    pool: &mut crate::app::ExtPool,
    query: &str,
) {
    let generation = pool.inline_files.generation;
    pool.inline_files.due = None;
    let q = query.to_string();
    pool.inflight.insert(FILE_SEARCH_EXT_ID.to_string());
    if let Some(idx) = pool
        .processes
        .iter()
        .position(|(id, _)| id == FILE_SEARCH_EXT_ID)
    {
        let (_, mut proc) = pool.processes.remove(idx);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result =
                crate::app::pool::get_items_on(&mut proc, FILE_SEARCH_PAGE_ID, Some(q.clone()));
            let _ = tx.send(InlineOutcome {
                generation,
                query: q,
                proc: Some(proc),
                result,
                reheat: false,
            });
        });
        pool.inline_files.rx = Some(rx);
        ctx.request_repaint();
        return;
    }
    let Some(mut ext) = pool
        .exts
        .iter()
        .find(|e| e.manifest.id == FILE_SEARCH_EXT_ID)
        .cloned()
    else {
        pool.inflight.remove(FILE_SEARCH_EXT_ID);
        return;
    };
    // 复热路径显式注入生效语言（与聚合期 active 集合同口径）。
    ext.manifest
        .entry
        .env
        .insert("DDRUN_LANG".to_string(), lang.as_str().to_string());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut proc = match crate::ext_client::open(None, Some(&ext)) {
            Ok((p, _init)) => p,
            Err(e) => {
                let _ = tx.send(InlineOutcome {
                    generation,
                    query: q,
                    proc: None,
                    result: Err(e.to_string()),
                    reheat: true,
                });
                return;
            }
        };
        let result =
            crate::app::pool::get_items_on(&mut proc, FILE_SEARCH_PAGE_ID, Some(q.clone()));
        let _ = tx.send(InlineOutcome {
            generation,
            query: q,
            proc: Some(proc),
            result,
            reheat: true,
        });
    });
    pool.inline_files.rx = Some(rx);
    ctx.request_repaint();
}

impl PaletteApp {
    /// 根页文件结果是否具备查询条件（显式状态引用委托）。
    fn inline_file_eligible(&self) -> bool {
        inline_file_eligible_in(&self.draft, &self.pool)
    }

    /// `logic` 轮询：落地/丢弃结果、归还客户端、补发延迟页请求。
    pub(crate) fn poll_inline_files(&mut self, ctx: &egui::Context) {
        let (outcome, disconnected) = match &self.pool.inline_files.rx {
            Some(rx) => match rx.try_recv() {
                Ok(o) => (Some(o), false),
                Err(TryRecvError::Empty) => (None, false),
                Err(TryRecvError::Disconnected) => (None, true),
            },
            None => (None, false),
        };
        if disconnected {
            self.pool.inline_files.rx = None;
            self.pool.inflight.remove(FILE_SEARCH_EXT_ID);
            self.pool.inline_files.applied_query = None;
            log::warn!("[dd-gui] 内联文件查询线程异常结束（结果通道断开）");
            self.try_dispatch_deferred_page(ctx);
            return;
        }
        let Some(outcome) = outcome else {
            return;
        };
        self.pool.inline_files.rx = None;
        self.pool.inflight.remove(FILE_SEARCH_EXT_ID);
        let lang = self.view.lang_effective;
        let InlineOutcome {
            generation,
            query,
            mut proc,
            result,
            reheat,
        } = outcome;
        let alive = proc.as_mut().map(|p| !p.has_exited()).unwrap_or(false);
        if reheat && alive && result.is_ok() {
            self.mark_source_warm(FILE_SEARCH_EXT_ID);
        }
        if let Ok(res) = &result {
            let applicable = self.window.visible
                && self.view.stack.at_root()
                && !self.view.stack.current().is_settings
                && self.draft.settings.inline_file_search
                && self.pool.inline_files.generation == generation
                && self.view.stack.current().list.query().trim() == query;
            log::debug!(
                "[dd-gui] 内联文件：结果 items={} applicable={} gen={}",
                res.items.len(),
                applicable,
                generation
            );
            if applicable {
                let items = inline_items_from_result(res, lang);
                self.view.stack.root_mut().list.set_inline_items(items);
                self.pool.inline_files.applied_query = Some(query.clone());
                self.pool.inline_files.last_query = Some(query.clone());
                self.pool.inline_files.cooldown_until = None;
                ctx.request_repaint();
            }
        } else if let Err(e) = &result {
            log::warn!("[dd-gui] 内联文件查询失败：{e}");
            if proc.is_none() || !alive {
                self.pool.inline_files.cooldown_until =
                    Some(Instant::now() + INLINE_SPAWN_COOLDOWN);
            }
            // 只有「还在这条查询上、面板可见、功能开着、客户端还活着」才值得
            // 重试或留痕；进程挂了走下面的崩溃/桩路径（连冷却一起接管）。
            let still_wanted = alive
                && self.window.visible
                && self.view.stack.at_root()
                && !self.view.stack.current().is_settings
                && self.draft.settings.inline_file_search
                && self.view.stack.current().list.query().trim() == query;
            if still_wanted && self.pool.inline_files.schedule_retry(&query) {
                // 进程还在但这一下没答上来（典型：Everything 忙，IPC 查询卡住）：
                // 隔一段时间自动补发一次，而不是把同一查询永久标记成「已查过」。
                log::debug!(
                    "[dd-gui] 内联文件：{}ms 后自动重试（第 {} 次）",
                    INLINE_RETRY_DELAY.as_millis(),
                    self.pool.inline_files.retries
                );
                ctx.request_repaint_after(INLINE_RETRY_DELAY);
            } else {
                if still_wanted {
                    // 终态：抑制同查询自动重发（改查询 / 按 Enter 重试才再发），
                    // 并在结果区留一行可点的提示——静默消失是最糟的反馈。
                    let item = failed_item(self.view.lang_effective);
                    self.view.stack.root_mut().list.set_inline_items(vec![item]);
                } else if self.view.stack.at_root() {
                    self.pool.inline_files.last_query = Some(query);
                }
                ctx.request_repaint();
            }
        }
        if let Some(mut p) = proc {
            if alive {
                if self.pool.aggregating {
                    // 聚合重启期间归还的旧环境客户端：直接关闭，避免与新池重复。
                    thread::spawn(move || {
                        let _ = p.close();
                    });
                } else {
                    self.store_warm_process(FILE_SEARCH_EXT_ID.to_string(), p);
                }
            } else {
                let detail = p.failure_detail();
                self.drop_source_to_stub(FILE_SEARCH_EXT_ID);
                self.record_crash(FILE_SEARCH_EXT_ID, detail.as_deref());
                self.pool.inline_files.cooldown_until =
                    Some(Instant::now() + INLINE_SPAWN_COOLDOWN);
            }
        }
        self.try_dispatch_deferred_page(ctx);
    }

    /// `logic` 清理点（不派发）：非根页 / 空查询 / 关闭 / 不可用时清空分组。
    pub(crate) fn cleanup_inline_files(&mut self) {
        let at_root = {
            let page = self.view.stack.current();
            page.page_id.is_none() && !page.is_settings
        };
        if !at_root {
            self.pool.inline_files.reset_scheduling();
            self.view.stack.root_mut().list.clear_inline_items();
            return;
        }
        let query = self.view.stack.current().list.query().trim().to_string();
        if query.is_empty() || !self.inline_file_eligible() {
            self.pool.inline_files.reset_scheduling();
            self.view.stack.current_mut().list.clear_inline_items();
            return;
        }
        if self.pool.aggregating {
            self.pool.inline_files.reset_scheduling();
        }
    }

    /// 延迟页请求补发：内联结果返回、客户端归还后，按页面当前查询重新发起。
    pub(crate) fn try_dispatch_deferred_page(&mut self, ctx: &egui::Context) {
        if !self.window.visible {
            return;
        }
        let Some(d) = self.pool.deferred_page.as_ref() else {
            return;
        };
        if self.view.stack.current().page_id.as_deref() != Some(d.page_id.as_str()) {
            self.pool.deferred_page = None;
            return;
        }
        if self.pool.aggregating
            || self.pool.inline_files.rx.is_some()
            || self.pool.inflight.contains(FILE_SEARCH_EXT_ID)
            || self.pool.page_rx.is_some()
        {
            return;
        }
        let Some(d) = self.pool.deferred_page.take() else {
            return;
        };
        let query = self.view.stack.current().list.query().to_owned();
        let search = (!query.is_empty()).then_some(query);
        self.dispatch_fetch_page(&d.ext_id, &d.page_id, search, d.command_id);
        ctx.request_repaint();
    }

    /// 用户按 Enter 重试（点击/回车 `inlinefiles:failed` 行）：清掉占位行并立即
    /// 重新武装——等价于「把这条查询当成从没查过」，让下一次 `sync` 直接派发。
    pub(crate) fn retry_inline_files(&mut self) {
        self.view.stack.root_mut().list.clear_inline_items();
        let st = &mut self.pool.inline_files;
        st.retries = 0;
        st.last_query = None;
        st.due = None;
        st.applied_query = None;
        st.cooldown_until = None;
    }

    /// 文件搜索源被驱逐/崩溃：清空根页分组并抑制同一查询自动重试。
    pub(crate) fn inline_source_removed(&mut self, ext_id: &str) {
        if ext_id != FILE_SEARCH_EXT_ID {
            return;
        }
        let visible = self.window.visible;
        let at_root = self.view.stack.at_root() && !self.view.stack.current().is_settings;
        let query = self.view.stack.root().list.query().trim().to_string();
        let had_rows = self.pool.inline_files.applied_query.as_deref() == Some(query.as_str());
        self.view.stack.root_mut().list.clear_inline_items();
        let st = &mut self.pool.inline_files;
        st.generation = st.generation.wrapping_add(1);
        st.applied_query = None;
        st.due = None;
        // 仅「根页可见且确有已落地文件行」时抑制同一查询自动重试；
        // 其余情况（未落地/已离开根页/隐藏）重置为 None，返回根页后重新查询。
        st.last_query = if visible && at_root && had_rows {
            Some(query)
        } else {
            None
        };
    }
}

/// 内联文件分组宿主虚拟行（「查看更多文件结果」/ 搜索失败重试行）的图标：
/// `E721` 已在 `ui/fluent.rs` 登记为 Fluent `search.png`，按主题 tint。
/// 不给 `icon: None`——那会落成 20px 空方框占位（2026-12-22 真机反馈）。
fn inline_host_row_icon() -> Icon {
    Icon {
        kind: IconKind::Glyph,
        value: "\u{E721}".to_string(),
    }
}

/// 把扩展结果转为根页内联文件条目：仅保留 `files.open.*` 且非目录项，
/// 截断 [`INLINE_RESULT_LIMIT`] 条，末尾追加「查看更多文件结果」。
///
/// 文件行 subtitle 为真实路径，渲染层沿用既有「文件结果」右列/右键动作；
/// 「查看更多」使用固定非路径副标题，避免被误判为文件行。
pub(crate) fn inline_items_from_result(res: &GetItemsResult, lang: Lang) -> Vec<PanelItem> {
    let mut out: Vec<PanelItem> = Vec::new();
    for cmd in &res.items {
        if !cmd.id.starts_with("files.open.") {
            continue;
        }
        let is_dir = cmd
            .tags
            .as_ref()
            .is_some_and(|tags| tags.iter().any(|t| t == "dir"));
        if is_dir {
            continue;
        }
        out.push(aggregator::to_panel_item(cmd, FILE_SEARCH_EXT_ID, "", lang));
        if out.len() >= INLINE_RESULT_LIMIT {
            break;
        }
    }
    if out.is_empty() {
        return out;
    }
    let section = out[0].section.clone();
    let title = crate::text::t(lang, "inline.more_files").to_string();
    out.push(PanelItem {
        id: INLINE_MORE_ITEM_ID.to_string(),
        ext_id: HOST_CUSTOM_EXT_ID.to_string(),
        pinyin: pinyin_haystack(&title),
        title,
        subtitle: crate::text::t(lang, "inline.more_files_desc").to_string(),
        section: section.clone(),
        icon: Some(inline_host_row_icon()),
        tags: Vec::new(),
        result_category: Some(section),
        command: dd_protocol::model::CommandRef::Invoke,
        more_commands: Vec::new(),
    });
    out
}

/// 「文件搜索没有响应」占位行：既留痕（不再静默消失）也是重试按钮
/// （Enter / 点击 → [`PaletteApp::retry_inline_files`]）。
pub(crate) fn failed_item(lang: Lang) -> PanelItem {
    let title = crate::text::t(lang, "inline.search_failed").to_string();
    let section = crate::text::t(lang, "section.files").to_string();
    PanelItem {
        id: INLINE_FAILED_ITEM_ID.to_string(),
        ext_id: HOST_CUSTOM_EXT_ID.to_string(),
        pinyin: pinyin_haystack(&title),
        title,
        subtitle: crate::text::t(lang, "inline.search_failed_desc").to_string(),
        section: section.clone(),
        icon: Some(inline_host_row_icon()),
        // `hint`：告诉 `ui/row.rs` 这是宿主提示行——右列改显本行副标题（操作提示），
        // 否则用户只能看到「文件搜索没有响应」而看不到「按 Enter 重试」。
        tags: vec!["hint".into()],
        result_category: Some(section),
        command: dd_protocol::model::CommandRef::Invoke,
        more_commands: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dd_protocol::model::{CommandItem, CommandRef, Icon, IconKind};

    fn file_cmd(id: &str, name: &str, path: &str, dir: bool) -> CommandItem {
        CommandItem {
            id: id.into(),
            title: name.into(),
            subtitle: Some(path.into()),
            icon: Some(Icon {
                kind: IconKind::Glyph,
                value: "F".into(),
            }),
            section: Some("文件".into()),
            tags: Some(if dir {
                vec!["files".into(), "dir".into()]
            } else {
                vec!["files".into()]
            }),
            details: None,
            text_to_suggest: None,
            more_commands: None,
            command: CommandRef::Invoke,
        }
    }

    fn result(items: Vec<CommandItem>) -> GetItemsResult {
        GetItemsResult {
            items,
            has_more_items: false,
            is_loading: false,
        }
    }

    /// 只保留真实文件行、过滤目录与提示行、截断 5 条并追加「查看更多」。
    #[test]
    fn inline_items_filter_truncate_and_more_row() {
        let mut items = Vec::new();
        for i in 0..7 {
            items.push(file_cmd(
                &format!("files.open.{i}"),
                &format!("f{i}.txt"),
                &format!(r"C:\f{i}.txt"),
                false,
            ));
        }
        items.push(file_cmd("files.open.99", "dir", r"C:\dir", true));
        items.push(file_cmd("files.hint", "输入关键词", "", false));
        let out = inline_items_from_result(&result(items), Lang::ZhCn);
        assert_eq!(out.len(), INLINE_RESULT_LIMIT + 1, "5 条文件 + 查看更多");
        assert!(out[..INLINE_RESULT_LIMIT]
            .iter()
            .all(|it| it.id.starts_with("files.open.")));
        assert_eq!(out[INLINE_RESULT_LIMIT].id, INLINE_MORE_ITEM_ID);
        assert!(
            matches!(
                out[INLINE_RESULT_LIMIT].icon.as_ref(),
                Some(Icon { kind: IconKind::Glyph, value }) if value == "\u{E721}"
            ),
            "查看更多行须带已登记的搜索图标，避免空方框占位"
        );
        assert!(
            !out[INLINE_RESULT_LIMIT].subtitle.contains(r"C:\"),
            "查看更多不使用原始查询/路径副标题"
        );
        assert_eq!(out[0].section, "文件");
        assert_eq!(out[0].result_category.as_deref(), Some("文件"));
    }

    /// 目录行 / 引导行 / 错误行 / 本地索引截断提示不进入根页内联分组；
    /// 全被过滤时无「查看更多」。
    #[test]
    fn inline_items_no_files_returns_empty() {
        let items = vec![
            file_cmd("files.open.1", "dir", r"C:\dir", true),
            file_cmd("files.hint", "hint", "", false),
            file_cmd("files.error", "err", "", false),
            file_cmd("files.index_truncated", "limit", "", false),
        ];
        assert!(inline_items_from_result(&result(items), Lang::ZhCn).is_empty());
    }

    /// 本地索引截断提示项必须被内联文件分组静默过滤，只保留 `files.open.*`。
    #[test]
    fn inline_items_skips_index_truncated() {
        let items = vec![
            file_cmd("files.open.1", "a.txt", r"C:\a.txt", false),
            file_cmd("files.index_truncated", "本地索引已达条目上限", "", false),
            file_cmd("files.open.2", "b.txt", r"C:\b.txt", false),
        ];
        let out = inline_items_from_result(&result(items), Lang::ZhCn);
        assert_eq!(out.len(), 3, "2 条文件 + 查看更多");
        assert!(out[..2].iter().all(|it| it.id.starts_with("files.open.")));
        assert!(
            out.iter().all(|it| it.id != "files.index_truncated"),
            "截断提示不得进入内联文件分组"
        );
    }

    /// 去抖状态：查询变化重置代次与到期时刻；reset_scheduling 保留在途接收端。
    #[test]
    fn inline_state_query_change_resets_generation_and_keeps_rx() {
        let mut st = InlineFileState {
            rx: Some(mpsc::channel().1),
            ..Default::default()
        };
        let g = st.generation;
        st.last_query = Some("old".into());
        st.due = Some(Instant::now());
        st.reset_scheduling();
        assert_eq!(st.generation, g.wrapping_add(1));
        assert!(st.last_query.is_none());
        assert!(st.due.is_none());
        assert!(st.rx.is_some(), "离开根页不得丢弃在途接收端");
        st.reset_for_aggregation();
        assert!(st.rx.is_none(), "聚合重启丢弃旧环境在途请求");
    }

    /// 超时后同查询只自动补发一次：第一次排定重试，第二次交给留痕。
    #[test]
    fn inline_failure_retries_once_then_gives_up() {
        let mut st = InlineFileState::default();
        assert_eq!(st.retries, 0);
        assert!(st.schedule_retry("readme"), "首次失败应排定自动重试");
        assert_eq!(st.retries, 1);
        assert_eq!(st.last_query.as_deref(), Some("readme"));
        assert!(st.due.is_some(), "重试必须有自己的到期时刻，不能立刻重发");
        assert!(!st.schedule_retry("readme"), "同一查询不重复重试");
        assert_eq!(st.retries, 1);
        // 改查询 → 重置 → 新查询重新拥有一次重试额度。
        st.reset_scheduling();
        assert_eq!(st.retries, 0);
        assert!(st.schedule_retry("cargo"));
        assert_eq!(st.retries, 1);
    }

    /// 失败占位行：走宿主内部分发（Enter 重试），且不能被当成文件行。
    #[test]
    fn failed_item_is_clickable_host_row() {
        let it = failed_item(Lang::ZhCn);
        assert_eq!(it.id, INLINE_FAILED_ITEM_ID);
        assert_eq!(it.ext_id, HOST_CUSTOM_EXT_ID);
        assert!(!it.title.is_empty());
        assert!(!it.subtitle.contains('\\'), "提示行副标题不得是路径");
        assert!(
            matches!(
                it.icon.as_ref(),
                Some(Icon { kind: IconKind::Glyph, value }) if value == "\u{E721}"
            ),
            "失败重试行同样须带搜索图标"
        );
        assert!(
            it.tags.iter().any(|t| t == "hint"),
            "提示行须带 hint 标签（ui/row.rs 据此把副标题放右列）"
        );
        assert!(matches!(it.command, CommandRef::Invoke));
        assert_eq!(it.section, "文件");
        let en = failed_item(Lang::EnUs);
        assert_eq!(en.section, "Files");
        assert_ne!(en.title, it.title);
    }
}
