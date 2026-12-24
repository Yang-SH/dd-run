//! 页面栈（纯逻辑，不依赖 egui，可单测）。
//!
//! 对齐设计文档 §4.3 步骤 5 与 implementation.md M2「页面栈」任务：
//! - 栈底恒为 **Root 视图**（首屏聚合页，`page_id = None`）；
//! - 选中 `CommandRef::Page` 命令 → [`PageStack::push`] 进入嵌套页
//!   （§6.3 `get_items` 的 `page_id`）；
//! - 返回导航**由命令执行结果驱动**：`GoBack` 弹栈（已在 Root 时返回 `None`，
//!   由 UI 层决定关闭面板）、`GoHome` 清空到只剩 Root。
//!
//! 每页的列表状态机复用 [`PanelState`]（过滤/选中/夹紧语义一致）。

use crate::state::{PanelItem, PanelState};
use std::time::{Duration, Instant};

/// 嵌套页补拉「延迟骨架」窗口（真机 2026-09-14：输入后删一个字「页面闪一下」）。
///
/// 快速补拉（Everything 温热 IPC ~50ms）若在发起瞬间就切骨架屏，骨架只显示
/// 几帧随即被结果替换 → 视觉上「闪一下」。因此补拉发起时**不立即**切骨架，
/// 而是记录到期时刻；到期仍未落地才切。慢补拉（冷启动 sidecar ~1s）照常显示骨架。
pub const PAGE_LOADING_DELAY: Duration = Duration::from_millis(250);

/// 页面栈中的一页。
#[derive(Debug, Clone, PartialEq)]
pub struct PageState {
    /// `None` = Root 视图；`Some` = 嵌套页 id（§6.3 `get_items` 的 `page_id`）。
    pub page_id: Option<String>,
    /// 该页内容所属扩展的清单 id（**Root 为空**——它是多扩展聚合结果）；
    /// 嵌套页的刷新（`items_changed` → `get_items`）据此定位子进程。
    pub ext_id: String,
    /// 页标题（进搜索框 placeholder，设计稿 §07.1 D2）。
    /// **由宿主侧提供**：点击入口项进页 = 被点击项标题；`Ctrl+F` 直达（无被点击项）= 本地化扩展名；
    /// 扩展 `GoToPage` 无来源 → 空串（placeholder 回落「筛选命令…」）。
    /// ⚠️ 协议 `PageInfo` 定为**不传递**（`protocol.md` §8.5），本字段不来自扩展。
    pub title: String,
    /// 该页的列表状态机（过滤/选中/环绕/夹紧）。
    pub list: PanelState,
    /// 是否正在拉取（Loading 态，设计稿界面 11）。
    pub is_loading: bool,
    /// 空态提示文案（`list` 为空且 `is_loading == false` 时展示，界面 10）。
    pub empty: Option<String>,
    /// 「延迟骨架」到期时刻（[`Self::begin_refetch`] 在列表为空时设置）：
    /// 到期仍未落地 → 渲染骨架；快速补拉在到期前落地 → 全程无骨架闪烁。
    /// `None` = 无延迟骨架（首拉由 `is_loading` 承担 / 有旧结果保留展示）。
    pub skeleton_after: Option<Instant>,
    /// 当前查询变化后，等待非加载态结果落地再回顶。
    pub scroll_to_top_pending: bool,
    /// 列表下一次绘制时执行的一次性回顶请求。
    pub scroll_to_top: bool,
    /// M5 批次 4.0：是否为**宿主设置页**（GUI 本地页，非扩展嵌套页）。
    /// 渲染层据此切换到设置视图（不走 searchbar/列表/兜底链路），
    /// 数据仍由 `list`（空列表）承载以复用键盘状态机。
    pub is_settings: bool,
}

impl PageState {
    /// Root 视图页（首屏聚合结果，不隶属于单个扩展）。
    pub fn root(items: Vec<PanelItem>) -> Self {
        Self {
            page_id: None,
            ext_id: String::new(),
            title: String::new(),
            list: PanelState::new(items),
            is_loading: false,
            empty: None,
            skeleton_after: None,
            scroll_to_top_pending: false,
            scroll_to_top: false,
            is_settings: false,
        }
    }

    /// 嵌套页（`get_items` 拉取后的列表，`ext_id` 为内容来源扩展）。
    pub fn nested(
        page_id: impl Into<String>,
        title: impl Into<String>,
        ext_id: impl Into<String>,
        items: Vec<PanelItem>,
    ) -> Self {
        let list = PanelState::new(items);
        let mut list = list;
        list.set_passthrough(); // 嵌套页“直通”模式：扩展已过滤/排序，宿主不再二次过滤
        Self {
            page_id: Some(page_id.into()),
            ext_id: ext_id.into(),
            title: title.into(),
            list,
            is_loading: false,
            empty: None,
            skeleton_after: None,
            scroll_to_top_pending: false,
            scroll_to_top: false,
            is_settings: false,
        }
    }

    /// 查询变化后，丢弃旧回顶请求，等待新结果落地。
    pub fn mark_query_scroll_pending(&mut self) {
        self.scroll_to_top = false;
        self.scroll_to_top_pending = true;
    }

    /// 当前查询加载完成后，将非空结果转换为一次性回顶请求。
    pub fn finish_query_scroll(&mut self, is_loading: bool) {
        if self.scroll_to_top_pending && !is_loading {
            self.scroll_to_top_pending = false;
            self.scroll_to_top = self.list.visible_count() > 0;
        }
    }

    /// 当前查询失败时清除待处理回顶。
    pub fn cancel_query_scroll(&mut self) {
        self.scroll_to_top_pending = false;
        self.scroll_to_top = false;
    }

    /// 绘制当前页列表时消费一次性回顶请求。
    pub fn take_scroll_to_top(&mut self) -> bool {
        std::mem::take(&mut self.scroll_to_top)
    }

    /// 页内补拉发起前的状态预备（两轮真机反馈合并语义）。
    ///
    /// - **有旧结果** → 保持展示（stale-while-revalidate），不切骨架；在飞指示由
    ///   搜索框右端 spinner 承担（一轮 2026-09-14：边打边搜不闪骨架）；
    /// - **列表为空** → **不立即**切骨架，而是记录延迟到期时刻（[`PAGE_LOADING_DELAY`]）
    ///   ——快速补拉在到期前落地则全程无骨架闪烁（二轮 2026-09-14：输入后删一个字
    ///   「页面闪一下」）；慢补拉到期才显示骨架；
    /// - **不清 `empty`** → 列表为空时清空态会瞬时渲染出另一种空态（`empty.no_match`）
    ///   同样闪烁；过期空态交由落地统一替换。
    pub fn begin_refetch(&mut self, now: Instant) {
        self.skeleton_after = if self.list.visible_count() == 0 {
            Some(now + PAGE_LOADING_DELAY)
        } else {
            None
        };
    }

    /// 延迟骨架是否已到期（渲染层用：`is_loading || skeleton_due(now)` 决定画骨架）。
    pub fn skeleton_due(&self, now: Instant) -> bool {
        self.skeleton_after.is_some_and(|deadline| now >= deadline)
    }

    /// 落地时清除延迟骨架标记（无论成功 / 失败）。
    pub fn clear_refetch(&mut self) {
        self.skeleton_after = None;
    }

    /// M5 批次 4.0：宿主设置页（`page_id` 用 GUI 保留标记
    /// [`crate::settings::SETTINGS_PAGE_ID`]，列表恒为空）。
    pub fn settings() -> Self {
        Self {
            page_id: Some(crate::settings::SETTINGS_PAGE_ID.to_string()),
            ext_id: String::new(),
            title: "设置".to_string(),
            list: PanelState::new(Vec::new()),
            is_loading: false,
            empty: None,
            skeleton_after: None,
            scroll_to_top_pending: false,
            scroll_to_top: false,
            is_settings: true,
        }
    }
}

/// 页面栈：栈底恒为 Root。
#[derive(Debug, Clone)]
pub struct PageStack {
    pages: Vec<PageState>,
}

impl PageStack {
    /// 以 Root 页初始化（`depth == 1`）。
    pub fn new(root: PageState) -> Self {
        Self { pages: vec![root] }
    }

    /// 当前栈深（1 = 在 Root）。
    pub fn depth(&self) -> usize {
        self.pages.len()
    }

    /// 是否在 Root 视图。
    pub fn at_root(&self) -> bool {
        self.pages.len() == 1
    }

    /// 当前页引用。
    pub fn current(&self) -> &PageState {
        self.pages.last().expect("栈底恒为 Root，永不为空")
    }

    /// 当前页可变引用。
    pub fn current_mut(&mut self) -> &mut PageState {
        self.pages.last_mut().expect("栈底恒为 Root，永不为空")
    }

    /// Root 页可变引用（聚合结果到达时替换列表用）。
    pub fn root_mut(&mut self) -> &mut PageState {
        self.pages.first_mut().expect("栈底恒为 Root，永不为空")
    }

    /// Root 页只读引用（C2 流式聚合：绘制层判定「零项期」——部分结果
    /// 到达即画列表，加载骨架只挡真正的无数据窗口）。
    pub fn root(&self) -> &PageState {
        self.pages.first().expect("栈底恒为 Root，永不为空")
    }

    /// 进入嵌套页（`CommandRef::Page` 命中时）。
    pub fn push(&mut self, page: PageState) {
        self.pages.push(page);
    }

    /// `GoBack`：返回上一级。已在 Root 时返回 `None`（由 UI 层决定关闭面板）。
    pub fn go_back(&mut self) -> Option<PageState> {
        if self.pages.len() <= 1 {
            return None;
        }
        self.pages.pop()
    }

    /// `GoHome`：回根视图（清空到只剩 Root）。
    pub fn go_home(&mut self) {
        self.pages.truncate(1);
    }
}

#[cfg(test)]
mod tests;
