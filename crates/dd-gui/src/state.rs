//! 面板纯逻辑层（不依赖 egui，可独立单测）。
//!
//! `PanelState` 承载单页列表的状态机：过滤查询、选中索引、可见性切换。
//! 键盘语义对齐设计文档 §4.3：
//! - `↑`/`↓` 或 `Tab`/`Shift+Tab`：在过滤后的列表项间移动
//!   （`move_up` / `move_down`）；
//! - `Enter`：`confirm` 返回当前选中项（默认命令/进入页）；
//! - `Esc`：关闭面板或返回上一级（由 [`crate::navigation`] 页面栈裁决）。
//!
//! 本节是 M1–M2 的"逻辑自动化"部分：所有过滤/选中/循环语义
//! 都在这里单测覆盖，egui 层只做渲染与按键转发。

use dd_protocol::model::{CommandItem, CommandRef, Icon, IconKind};

/// 一个可展示的列表项（对应设计文档 §4.4 `IListItem` 的核心字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelItem {
    /// 命令 id（`invoke` / `get_command` 的入参，§8.1 `CommandItem.id`）。
    pub id: String,
    /// 命令所属扩展的清单 id（`invoke` / `get_items` 时用于定位子进程）。
    pub ext_id: String,
    pub title: String,
    pub subtitle: String,
    /// 所属分组名（§4.4 `Section`）。
    pub section: String,
    /// 图标（§8.6 三态 glyph/path/url；`None` = 无图标，渲染空列对齐）。
    /// M5 UI 批次 2：`aggregator::to_panel_item` 从 `CommandItem.icon` 透传，
    /// 渲染层统一解析为 20px 图标列。
    pub icon: Option<Icon>,
    /// 标签（§4.4 `Tags`，渲染为 chip）。
    pub tags: Vec<String>,
    /// 结果类别显示标签（设计文档 §6.2：按 `ext_id` 推导，如「应用/命令/设置/网页」）。
    /// 协议层无此字段（`CommandItem` 无 kind），由 GUI 聚合器本地填充。
    pub result_category: Option<String>,
    /// 拼音匹配索引（M6 批次 6.1，L4）：`title` 汉字部分生成的
    /// 「全拼 + 首字母」混合串（如 计算器 → `"jisuanqi jsq"`），供模糊匹配
    /// 命中拼音输入；非汉字字符跳过，纯英文标题为空串。宿主侧预计算
    /// （协议 v1.0 冻结零新增），由 [`pinyin_haystack`] 生成。
    pub pinyin: String,
    /// 选中这一项会发生什么（§8.2：直接执行 / 进入嵌套页）。
    pub command: CommandRef,
    /// 扩展声明的上下文菜单动作（§8.1 `more_commands`；v3.3 P1 透传）。
    /// 非空时右键菜单渲染扩展提供的动作，GUI 静态类别映射（D18）让位——
    /// 扩展最清楚自己的二级动作；激活时以 `sender=context_menu` 回调 `invoke`。
    pub more_commands: Vec<CommandItem>,
}

/// 生成拼音匹配索引：逐字取无声调全拼拼接，再附首字母缩写（M6 批次 6.1）。
///
/// 例：`"计算器"` → `"jisuanqi jsq"`；无汉字（纯英文/数字）→ 空串（原字符
/// 本就是 title 匹配字段，无需重复）。多音字取 pinyin crate 的默认读音。
pub(crate) fn pinyin_haystack(s: &str) -> String {
    use pinyin::ToPinyin;
    let mut full = String::new();
    let mut initials = String::new();
    let mut any = false;
    for p in s.to_pinyin().flatten() {
        any = true;
        full.push_str(p.plain());
        if let Some(c) = p.plain().chars().next() {
            initials.push(c);
        }
    }
    if any {
        full.push(' ');
        full.push_str(&initials);
        full
    } else {
        String::new()
    }
}

/// N6：拼音映射表的「非源字符」哨兵（haystack 中全拼与首字母之间的分隔空格，
/// 不映射到 title 任何字符）。
pub(crate) const PINYIN_SPAN_GAP: usize = usize::MAX;

/// N6：拼音 haystack 的字符映射表——[`pinyin_haystack`] 产出的**每个字符**对应
/// `s` 的哪个字符下标：全拼字符 → 源汉字下标；首字母字符 → 同一源汉字下标；
/// 全拼与首字母之间的分隔空格 → [`PINYIN_SPAN_GAP`]。非汉字字符跳过（与
/// [`pinyin_haystack`] 同一迭代口径，`enumerate` 保持字符对齐）。纯函数可单测；
/// N6 高亮用（拼音命中的 haystack 字符下标经此映射回 title 字符）。
pub(crate) fn pinyin_spans(s: &str) -> Vec<usize> {
    use pinyin::ToPinyin;
    let mut spans: Vec<usize> = Vec::new();
    for (char_idx, p) in s.to_pinyin().enumerate() {
        if let Some(p) = p {
            for _ in 0..p.plain().chars().count() {
                spans.push(char_idx);
            }
        }
    }
    if !spans.is_empty() {
        // 与 pinyin_haystack 的 `if any` 分支逐位对齐：' ' 分隔 + 首字母串
        spans.push(PINYIN_SPAN_GAP);
        for (char_idx, p) in s.to_pinyin().enumerate() {
            if p.is_some() {
                spans.push(char_idx);
            }
        }
    }
    spans
}

impl PanelItem {
    /// 仅凭标题构造（id 缺省与标题相同，命令缺省为直接执行，无扩展来源）。
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        let pinyin = pinyin_haystack(&title);
        Self {
            id: title.clone(),
            ext_id: String::new(),
            title,
            subtitle: String::new(),
            section: String::new(),
            icon: None,
            tags: Vec::new(),
            result_category: None,
            pinyin,
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        }
    }
}

/// 空查询（打开面板首屏）的显示范围（设置页「打开面板时」配置项，
/// 真机反馈 2026-09-04：默认不铺全部应用，只显示默认功能）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptyQueryView {
    /// 全部项（旧行为）。
    #[default]
    All,
    /// 隐藏 Apps 扩展项（`ext_id == "com.ddrun.apps"`，类别标签兼容中英文）；
    /// 输入查询时应用仍参与模糊匹配。
    WithoutApps,
}

fn is_app_item(item: &PanelItem) -> bool {
    item.ext_id == "com.ddrun.apps"
        || matches!(item.result_category.as_deref(), Some("应用" | "Apps"))
}

/// 过滤后列表中当前选中的索引。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    /// 过滤结果为空，无选中项。
    None,
    /// 选中过滤后列表的第 `idx` 项（`0 ≤ idx < visible_count`）。
    Some(usize),
}

/// Root View 面板状态机。
///
/// M4 P5（A3/D3-A）：`visible` 是**查询变化时一次性计算**的可见索引表
/// （`items` 下标，按 nucleo 得分降序、同分保原序——稳定排序）。
/// `filtered()` 等全部可见性查询都走这张表：既保证"查询字符串 ↔ 可见列表
/// ↔ 选中索引"三者一致（SSOT：查询变则重算），又避免每帧多次重跑匹配
/// （`draw_panel` 每帧调 `set_query`，`filtered()` 每帧被多次消费）。
///
/// M4 宿主 fallback 轮：`fallback` 是"当前查询无匹配时的兜底展示集"
/// （宿主按 §6.2 从扩展 `fallback_commands` 模板渲染得到，见 [`crate::fallback`]）。
/// 显示规则：查询**非空**且常规 `items` **全部不匹配**时，可见列表切换为
/// `fallback`（原样展示，不再二次过滤——它们已按当前查询渲染好），**根页内联
/// 文件行接在兜底项之后**（内联行不算「常规命中」，见 [`Self::has_regular_match`]）；
/// 其余情况（空查询 / 常规有匹配）与 M1–M3 一致，fallback 不参与。
#[derive(Debug, Clone, PartialEq)]
pub struct PanelState {
    items: Vec<PanelItem>,
    query: String,
    /// 可见索引表（items 下标；按得分降序、同分保原序）。查询变化时重算。
    visible: Vec<usize>,
    /// 当前查询无匹配时的兜底展示集（空 = 无兜底项可用）。
    fallback: Vec<PanelItem>,
    selected: Selected,
    /// 空查询首屏显示范围（设置项；仅影响空查询分支，见 [`Self::recompute_visible`]）。
    empty_view: EmptyQueryView,
    /// 是否隐藏「应用」类项（设置项「搜索应用」关；空查询与关键词匹配**均**
    /// 排除，2026-09-12）。嵌套页 passthrough 分支不受影响（页内无应用类项）。
    apps_hidden: bool,
    /// 是否隐藏 Steam 游戏项（设置项「搜索 Steam 游戏」关；空查询与关键词
    /// 匹配**均**排除，2026-10-07）。判据 = `tags` 含机器标签 `"steam"`（apps
    /// 扩展下发，同 filesearch `"files"` 标签先例）。与 `apps_hidden` 正交叠加
    ///（AND）——「搜索应用」关时 Steam 游戏本就不在结果里。
    steam_hidden: bool,
    /// 嵌套页是否跳过宿主本地二次过滤（`true` = 扩展 `get_items` 已按查询过滤/排序完毕，
    /// 宿主 `visible` 直接 = 全部 `items`，保持扩展返回顺序）。Root 页恒为 `false`。
    passthrough: bool,
    /// PgUp/PgDn 页步长（F7，2026-10-10）：`panel.rs` 的 `draw_list` 每帧按
    /// ScrollArea 可视高 / 行高（密度三档 `metrics.row_h`）实测回写；未回写时
    /// 默认 10。私有字段，经 [`Self::set_page_step`] 更新。
    page_step: usize,
    /// §5.1 使用频次排序快照（`usage.json` 的 count 表，`None` = 未启用）：
    /// 空查询按 count 降序稳定排序、非空查询同分 tiebreak。应用侧经
    /// [`Self::set_usage`] 注入；`None` 时排序行为与本功能引入前逐字节一致
    /// （快照金图与既有测试不受影响的关键）。
    usage: Option<crate::usage::UsageScores>,
    /// N6：标题高亮表——与 `visible` **平行**，每项 = 该行 title 的命中**字符
    /// 下标**（升序去重；空 = 无高亮）。仅在非空查询 + 非 passthrough 的
    /// 模糊重算分支产出（评分热路径零变化——indices 属二遍计算，只算可见行；
    /// bench 面不受影响：set_query_2000 零命中、panel 组空查询）。空查询 /
    /// 嵌套页恒 `None`（金图字节安全）。
    title_highlights: Option<Vec<Vec<usize>>>,
    /// 根页内联文件结果条数（恒位于 `items` 尾部）：不参与模糊评分与排序，
    /// 空查询不显示；由 [`Self::set_inline_items`] 维护。嵌套页恒 0。
    inline_len: usize,
}

impl PanelState {
    /// R-23：查询长度上限（**字符数**，2026-09-30）。`set_query` 入口静默
    /// 截断——超大粘贴直入模糊匹配、文件搜索页经 200ms debounce 进入
    /// es.exe argv，超长输入只会离谱失败。
    pub const MAX_QUERY_CHARS: usize = 256;

    pub fn new(items: Vec<PanelItem>) -> Self {
        Self::with_empty_view(items, EmptyQueryView::All)
    }

    /// 切换为「直通」模式（嵌套页专用）：扩展 `get_items` 已按查询过滤/排序，
    /// 宿主 `visible` 恒 = 全部 items，不再做本地二次模糊过滤（A11 文件搜索）。
    pub fn set_passthrough(&mut self) {
        self.passthrough = true;
        self.recompute_visible();
        self.reset_selection();
    }

    /// 指定空查询首屏视图构造（宿主按设置项调用）。
    pub fn with_empty_view(items: Vec<PanelItem>, empty_view: EmptyQueryView) -> Self {
        let mut s = Self {
            items,
            query: String::new(),
            visible: Vec::new(),
            fallback: Vec::new(),
            selected: Selected::None,
            empty_view,
            apps_hidden: false,
            // 默认隐藏（设置 `search_steam_games` 默认关 = 游戏不参与搜索）。
            steam_hidden: true,
            passthrough: false,
            // F7：PgUp/PgDn 页步长默认 10（panel.rs 每帧按可视行高实测回写覆盖）。
            page_step: 10,
            // §5.1：默认未启用（应用侧启动加载 usage.json 后注入）。
            usage: None,
            // N6：高亮表随查询重算产出；构造点空查询 → None（recompute 收口）。
            title_highlights: None,
            inline_len: 0,
        };
        s.recompute_visible();
        s.reset_selection();
        s
    }

    /// 切换空查询首屏视图（设置页变更时调用）；空查询下立即重算可见表。
    pub fn set_empty_view(&mut self, view: EmptyQueryView) {
        if self.empty_view == view {
            return;
        }
        self.empty_view = view;
        if self.query.is_empty() {
            self.recompute_visible();
            self.clamp_selection();
        }
    }

    /// 切换「搜索应用」开关（设置页变更时调用；`true` = 隐藏应用类项）：
    /// 空查询与关键词匹配两条分支都重算可见表。
    pub fn set_apps_hidden(&mut self, hidden: bool) {
        if self.apps_hidden == hidden {
            return;
        }
        self.apps_hidden = hidden;
        self.recompute_visible();
        self.clamp_selection();
    }

    /// 切换「搜索 Steam 游戏」开关（设置页变更时调用；`true` = 隐藏 Steam
    /// 游戏项）：空查询与关键词匹配两条分支都重算可见表（同 [`Self::set_apps_hidden`]）。
    pub fn set_steam_hidden(&mut self, hidden: bool) {
        if self.steam_hidden == hidden {
            return;
        }
        self.steam_hidden = hidden;
        self.recompute_visible();
        self.clamp_selection();
    }

    /// §5.1：注入使用频次排序快照（应用侧在启动加载 / 记录 / 重置后调用）。
    /// 快照内容变化才重算——同一 Arc 重复注入是 no-op。空查询分支按 count
    /// 降序稳定重排；非空查询仅作同分 tiebreak（得分恒优先）。
    pub fn set_usage(&mut self, scores: Option<crate::usage::UsageScores>) {
        if self.usage == scores {
            return;
        }
        // 2026-12-10 真机反馈（唤起时高亮先跳「计算器」再跳回「打开终端」）：
        // 排序权重变化会重排可见表，而选中是**下标**——不钉身份就等于把高亮
        // 留在旧行号上（重排后指向另一条）。先记身份、重算后按身份恢复。
        let anchor = self.selected_identity();
        self.usage = scores;
        self.recompute_visible();
        self.restore_identity(anchor);
    }

    pub fn items(&self) -> &[PanelItem] {
        &self.items
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// 设置当前查询的兜底展示集（宿主在拉取模板并渲染后调用）。
    /// 空查询时忽略（兜底仅在查询非空场景参与显示）。
    ///
    /// 幂等早退：`sync_fallback` **每帧**调用本方法，同集重复注入（查询未变）
    /// 直接跳过——避免每帧重建 Vec + 重夹紧选中（渲染项本身已按查询渲染好）。
    pub fn set_fallback(&mut self, items: Vec<PanelItem>) {
        if !self.query.is_empty() {
            if self.fallback == items {
                return;
            }
            self.fallback = items;
            self.clamp_selection();
        }
    }

    /// 清空兜底集（如进入嵌套页 / 回根视图时重置）。
    pub fn clear_fallback(&mut self) {
        self.fallback.clear();
        self.clamp_selection();
    }

    /// 设置查询文本；查询变化时重算可见索引表（模糊打分 + 排序），
    /// 选中索引自动夹紧（可能变成 None）。
    ///
    /// 性能（A3）：`draw_panel` **每帧**以当前输入框文本调用本方法，
    /// 查询未变化时直接早退——匹配/排序成本只发生在真正按键的帧。
    ///
    /// R-23（2026-09-30）：入口 clamp 至 [`PanelState::MAX_QUERY_CHARS`]
    /// 字符（静默截断）——超大粘贴直入模糊匹配，文件搜索页还会把查询
    /// 送进 es.exe argv。返回**是否发生截断**（调用方据此把输入框光标
    /// 置尾；未截断恒 `false`，早退路径也 `false`）。
    pub fn set_query(&mut self, q: impl Into<String>) -> bool {
        let q = q.into();
        let truncated = q.chars().count() > Self::MAX_QUERY_CHARS;
        let q = if truncated {
            q.chars().take(Self::MAX_QUERY_CHARS).collect::<String>()
        } else {
            q
        };
        if q == self.query {
            return false;
        }
        self.query = q;
        // 查询变化：旧内联文件结果不再具有权威性，立即丢弃（同帧生效，
        // 避免旧查询的文件行残留到新查询下）。
        self.truncate_inline_items();
        // 2026-12-06 真机（走查发现⑧）：查询变化后列表按得分重排，旧的选中
        // 下标会指向新列表里另一项——`↓` 到第 2 行再键入 `vlc`，过滤后高亮
        // 停在 4 行里的第 3 行，此时 `Enter` 执行的是非最优匹配。**结果集真的
        // 变了**就回到首条；只是空白增减（`""` → `"  "` 这类渲染完全相同）
        // 则保持原选中，避免无谓跳动。
        let prev_visible = std::mem::take(&mut self.visible);
        self.recompute_visible();
        if self.visible == prev_visible {
            self.clamp_selection();
        } else {
            self.reset_selection();
        }
        truncated
    }

    /// N10（2026-11-22 真机核对轮修正）：维护**查询态直达条目**（URL/路径形态
    /// 查询 →「打开 …」）。`Some` = 以该项替换既有直达条目；`None` = 清除。
    ///
    /// 为什么在逐键路径维护：聚合重建（`rebuild_root_from_arrived`）仅在启动 /
    /// 配置脏时发生（`restart_aggregation` 门控），其读取的查询恒为空——wave-1
    /// 把直达条目注入挂在聚合重建上，实践中**永不出现**（真机 2026-11-22 核对
    /// 轮抓出）。根页输入路径（`ui/panel.rs`）逐帧调用本方法；rebuild 处的注入
    /// 保留为聚合时刻兜底（前缀去重，两处幂等）。
    ///
    /// **自行重算**：`items` 变化会使 `visible` 的索引失效，而调用方的
    /// `set_query` 可能因同查询早退不再触发重算（Esc 清空后的下一帧等场景——
    /// 首版实现漏掉此路径致索引越界 panic，真机抓出后修正）。同 id+同内容的
    /// 重复注入零操作，稳态帧零重付。
    pub fn set_direct_item(&mut self, item: Option<PanelItem>) {
        let prefix = crate::aggregator::DIRECT_ITEM_PREFIX;
        let recompute = |s: &mut Self| {
            s.recompute_visible();
            s.clamp_selection();
        };
        let existing = self.items.iter().position(|i| i.id.starts_with(prefix));
        match (existing, item) {
            (None, None) => {}
            (Some(_), None) => {
                self.items.retain(|i| !i.id.starts_with(prefix));
                recompute(self);
            }
            (Some(pos), Some(new)) => {
                if self.items[pos].id == new.id
                    && self.items[pos].title == new.title
                    && self.items[pos].subtitle == new.subtitle
                {
                    // 同条目重复注入（非打字帧逐帧调用）→ 零变化
                } else {
                    self.items.retain(|i| !i.id.starts_with(prefix));
                    let at = self.command_end();
                    self.items.insert(at, new);
                    recompute(self);
                }
            }
            (None, Some(new)) => {
                let at = self.command_end();
                self.items.insert(at, new);
                recompute(self);
            }
        }
    }

    /// 命令区末尾下标（= `items` 中内联文件尾区的起点）。
    fn command_end(&self) -> usize {
        self.items.len().saturating_sub(self.inline_len)
    }

    /// 移除内联文件尾区（不重算可见表；调用方负责后续 recompute / selection）。
    fn truncate_inline_items(&mut self) {
        if self.inline_len == 0 {
            return;
        }
        let at = self.command_end();
        self.items.truncate(at);
        self.inline_len = 0;
    }

    /// 替换内联文件结果（根页尾部，不参与模糊评分/排序）。
    ///
    /// 空查询下即使注入也不会显示（见 `recompute_visible`）；正常调用方只在
    /// 根页非空查询且结果落地时调用。选中项按 `(ext_id, id)` 恢复，id 因
    /// 扩展重新注册而漂移时按 `(ext_id, subtitle)` 兜底恢复（文件行 subtitle
    /// 为稳定路径）。
    pub fn set_inline_items(&mut self, new_items: Vec<PanelItem>) {
        let at = self.command_end();
        if self.items[at..] == new_items[..] {
            return;
        }
        let selected = self
            .selected_item()
            .map(|it| (it.ext_id.clone(), it.id.clone(), it.subtitle.clone()));
        self.items.truncate(at);
        self.items.extend(new_items);
        self.inline_len = self.items.len() - at;
        self.recompute_visible();
        let restored = selected
            .as_ref()
            .is_some_and(|(ext_id, id, _)| self.select_by_identity(ext_id, id));
        if !restored {
            let by_path = selected.as_ref().and_then(|(ext_id, _, subtitle)| {
                self.filtered()
                    .position(|(_, it)| &it.ext_id == ext_id && &it.subtitle == subtitle)
            });
            match by_path {
                Some(i) => self.selected = Selected::Some(i),
                None => self.clamp_selection(),
            }
        }
    }

    /// 清空内联文件结果（空查询 / 离开根页 / 功能关闭时调用）。
    pub fn clear_inline_items(&mut self) {
        if self.inline_len == 0 {
            return;
        }
        self.truncate_inline_items();
        self.recompute_visible();
        self.clamp_selection();
    }

    /// 当前内联文件结果条数（测试与状态机用）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn inline_len(&self) -> usize {
        self.inline_len
    }

    /// 当前查询下可见项个数（fallback 模式时 = fallback 长度）。
    pub fn visible_count(&self) -> usize {
        self.filtered().count()
    }

    /// N6：可见列表第 `idx` 项的标题命中**字符下标**（升序去重；空 = 无高亮）。
    /// 空查询 / 嵌套页（passthrough）/ fallback 模式恒空切片；越界（含
    /// fallback 模式的 fallback 下标——高亮表此时为空表）→ 空切片。
    pub fn title_highlight(&self, idx: usize) -> &[usize] {
        match &self.title_highlights {
            Some(hs) => hs.get(idx).map(|v| v.as_slice()).unwrap_or(&[]),
            None => &[],
        }
    }

    /// 可见项迭代器（**fallback 模式下不二次过滤**——项已按查询渲染好）：
    /// `(可见下标, 原始项)`，供渲染与选中高亮使用。
    ///
    /// M4 P5（A3/D3-A）：可见序 = nucleo 得分降序（同分保原序，稳定排序），
    /// 由 [`Self::recompute_visible`] 在查询变化时一次性算好。
    pub fn filtered(&self) -> Box<dyn Iterator<Item = (usize, &PanelItem)> + '_> {
        if self.is_fallback_mode() {
            // 2026-12-14：兜底项在前、根页内联文件行紧随其后（文件行不算常规
            // 命中，不会再把兜底项顶掉）。兜底项已按查询渲染好、文件行本就是扩展
            // 的相关性序（含末尾「查看更多」），此处只做拼接不重排；位置下标 =
            // 拼接后的可见序。
            let command_end = self.command_end();
            return Box::new(
                self.fallback
                    .iter()
                    .chain(self.items[command_end..].iter())
                    .enumerate(),
            );
        }
        Box::new(
            self.visible
                .iter()
                .enumerate()
                .map(move |(i, &idx)| (i, &self.items[idx])),
        )
    }

    /// 是否处于 fallback 展示模式：查询非空、常规项全部不匹配、且有兜底项。
    ///
    /// 「常规项」不含根页内联文件行——它们在 [`Self::filtered`] 里作为兜底项
    /// 的后续段落展示。否则文件结果一到达就会把「在 X 搜索 …」这类兜底入口
    /// 整段顶掉（列表看起来被替换了一次）。
    pub fn is_fallback_mode(&self) -> bool {
        !self.query.is_empty() && !self.fallback.is_empty() && !self.has_regular_match()
    }

    /// 常规过滤（不含 fallback、**不含内联文件行**）是否有匹配项——宿主据此决定
    /// 是否触发 `fallback_commands` 拉取（有匹配则不拉，§6.2"搜索无匹配时"）。
    pub fn has_regular_match(&self) -> bool {
        if self.query.is_empty() {
            return true;
        }
        let command_end = self.command_end();
        self.visible.iter().any(|&i| i < command_end)
    }

    pub fn selected(&self) -> Selected {
        self.selected
    }

    /// 选中项的下标（过滤后列表中的位置），无选中时返回 None。
    pub fn selected_index(&self) -> Option<usize> {
        match self.selected {
            Selected::Some(i) => Some(i),
            Selected::None => None,
        }
    }

    /// 当前选中的列表项（原始 `items` 中的引用）。
    pub fn selected_item(&self) -> Option<&PanelItem> {
        self.selected_index()
            .and_then(|i| self.filtered().nth(i).map(|(_, it)| it))
    }

    /// N11 补缺：后台最近文件图标结果回填——按条目 id（`recent:<路径>`，与装配期
    /// `recent_file_item` 同一字符串逐字节精确匹配）只改 `icon` 字段；图标不参与
    /// 匹配/排序，故不动 `visible`、选中下标与标题高亮，无需重算可见表。命中返回
    /// `true`。
    pub(crate) fn set_recent_icon(&mut self, path: &str, png: &str) -> bool {
        let id = format!("recent:{path}");
        let Some(item) = self.items.iter_mut().find(|it| it.id == id) else {
            return false;
        };
        item.icon = Some(Icon {
            kind: IconKind::Path,
            value: png.to_string(),
        });
        true
    }

    /// 按 `(ext_id, id)` 身份恢复选中（C2 流式聚合：增量到达触发列表重建，
    /// 下标会漂移、身份不变）。命中 → 选中并返回 `true`；未命中（项被过滤
    /// 或尚未到达）→ 保持替换后的默认选中，返回 `false`。
    pub fn select_by_identity(&mut self, ext_id: &str, id: &str) -> bool {
        // 先把位置算成独立值（`filtered()` 的借用随语句结束），再赋选中。
        let hit = self
            .filtered()
            .position(|(_, it)| it.ext_id == ext_id && it.id == id);
        if let Some(i) = hit {
            self.selected = Selected::Some(i);
            true
        } else {
            false
        }
    }

    /// `↓`：下移一个；已在末尾时回到开头（环绕）。空列表无操作。
    pub fn move_down(&mut self) {
        let n = self.visible_count();
        if n == 0 {
            self.selected = Selected::None;
            return;
        }
        self.selected = match self.selected {
            Selected::None => Selected::Some(0),
            Selected::Some(i) if i + 1 < n => Selected::Some(i + 1),
            Selected::Some(_) => Selected::Some(0), // 环绕
        };
    }

    /// `↑`：上移一个；已在开头时回到末尾（环绕）。空列表无操作。
    pub fn move_up(&mut self) {
        let n = self.visible_count();
        if n == 0 {
            self.selected = Selected::None;
            return;
        }
        self.selected = match self.selected {
            Selected::None => Selected::Some(n - 1),
            Selected::Some(0) => Selected::Some(n - 1), // 环绕
            Selected::Some(i) => Selected::Some(i - 1),
        };
    }

    /// PgUp/PgDn 页步长回写（F7）：`panel.rs` 的 `draw_list` 每帧按可视行数
    /// 实测计算后调用；`n` 下限 1（防零步长原地踏步）。
    pub fn set_page_step(&mut self, n: usize) {
        self.page_step = n.max(1);
    }

    /// `Home`：跳到第一项。空列表无操作。
    pub fn move_home(&mut self) {
        if self.visible_count() > 0 {
            self.selected = Selected::Some(0);
        }
    }

    /// `End`：跳到最后一项。空列表无操作。
    pub fn move_end(&mut self) {
        let n = self.visible_count();
        if n > 0 {
            self.selected = Selected::Some(n - 1);
        }
    }

    /// `PgDn`：下移一页（`page_step` 项）。**不回绕**——与 `move_down` 的环绕
    /// 语义刻意不同：翻页是跳转手势，越界即停在末项（F7 取舍，注释与
    /// 设计稿键位表同步记档）。
    pub fn move_page_down(&mut self) {
        let n = self.visible_count();
        if n == 0 {
            return;
        }
        let cur = self.selected_index().unwrap_or(0);
        self.selected = Selected::Some((cur + self.page_step).min(n - 1));
    }

    /// `PgUp`：上移一页。同 [`Self::move_page_down`]，不回绕，越界停在首项。
    pub fn move_page_up(&mut self) {
        let n = self.visible_count();
        if n == 0 {
            return;
        }
        let cur = self.selected_index().unwrap_or(0);
        self.selected = Selected::Some(cur.saturating_sub(self.page_step));
    }

    /// `Enter`：返回当前选中项（若存在）。
    pub fn confirm(&self) -> Option<&PanelItem> {
        self.selected_item()
    }

    /// 鼠标点击/悬停：把选中项定位到过滤后列表的第 `idx` 项。
    /// 越界（如 `idx ≥ visible_count`）则忽略，不改变当前选中（防御性）。
    /// 返回选中是否**真的变化**（调用方据此决定是否强制重绘——
    /// egui 按需重绘模型下，false 时的重绘是纯浪费）。
    pub fn set_selected(&mut self, idx: usize) -> bool {
        if idx < self.visible_count() && self.selected_index() != Some(idx) {
            self.selected = Selected::Some(idx);
            true
        } else {
            false
        }
    }

    /// 查询与选中回落到初始态（面板重新唤起时调用）。
    pub fn reset(&mut self) {
        self.query.clear();
        self.fallback.clear();
        self.truncate_inline_items();
        self.recompute_visible();
        self.reset_selection();
    }

    /// 重算可见索引表（M4 P5/A3-D3-A）：
    /// - 空白查询 → 全部项、原顺序（等价 P5 前的"空查询显示全部"）；
    /// - 非空查询 → nucleo 逐项打分（[`crate::fuzzy`]：多字段取最高），
    ///   未命中剔除，按得分**降序稳定排序**（同分保原序）。
    ///
    /// 性能要点：仅在本方法内跑匹配（查询变化时 / `reset` 时各一次），
    /// `filtered()` 等每帧多次的只读路径只走索引表（A3 埋点见计时日志）。
    fn recompute_visible(&mut self) {
        #[cfg(debug_assertions)]
        let start = std::time::Instant::now(); // A3 埋点（仅 debug 构建）：一次重算 = 一次按键的过滤成本
        let n = self.items.len();
        let inline_len = self.inline_len.min(n);
        let command_end = n - inline_len;
        if self.passthrough {
            // 嵌套页：扩展 get_items 已按查询过滤/排序完毕，宿主不再做二次模糊过滤，
            // 全量展示扩展返回顺序（文件搜索场景 Everything 结果自带相关性序）。
            self.visible = (0..n).collect();
            self.title_highlights = None;
            return;
        }
        if self.query.trim().is_empty() {
            // 空查询：按首屏视图过滤（WithoutApps = 隐藏「应用」类项，
            // 默认功能视图——应用仍可通过输入查询命中）；「搜索应用」关时
            // 应用类项在空查询下同样排除（2026-09-12）。
            let mut vis: Vec<usize> = (0..command_end)
                .filter(|&i| self.apps_shown(i))
                .filter(|&i| self.steam_shown(i))
                .filter(|&i| {
                    self.empty_view != EmptyQueryView::WithoutApps || !is_app_item(&self.items[i])
                })
                .collect();
            // §5.1 frecency：使用计数降序**稳定**排序——未使用项（count=0）
            // 保持聚合原序，常用项上浮首屏（面板每次打开 reset() 都会走到这里）。
            if let Some(u) = self.usage.clone() {
                vis.sort_by(|&a, &b| {
                    u.get(&crate::usage::usage_key(
                        &self.items[b].ext_id,
                        &self.items[b].id,
                    ))
                    .cmp(&u.get(&crate::usage::usage_key(
                        &self.items[a].ext_id,
                        &self.items[a].id,
                    )))
                });
            }
            self.visible = vis;
            self.title_highlights = None;
            return;
        }
        let mut fm = crate::fuzzy::FuzzyMatcher::new(&self.query);
        // 分数为「层级 << 32 | nucleo 分」的打包值（字段分层见 `fuzzy::FuzzyMatcher::score`）：
        // 标题命中恒先于副标题/标签命中，层内再按匹配质量排。
        let mut scored: Vec<(usize, u64)> = self
            .items
            .iter()
            .take(command_end)
            .enumerate()
            // 「搜索应用」关：应用类项不参与关键词匹配（2026-09-12）
            // 「搜索 Steam 游戏」关：Steam 游戏项不参与关键词匹配（2026-10-07）
            .filter(|&(i, _)| self.apps_shown(i))
            .filter(|&(i, _)| self.steam_shown(i))
            .filter_map(|(i, it)| fm.score(it).map(|s| (i, s)))
            .collect();
        // 得分降序（稳定排序）；§5.1：得分同分时以使用计数降序 tiebreak，
        // 仍同分保持原始顺序。`usage = None` 时行为与本功能引入前逐字节一致。
        let usage = self.usage.clone();
        // 内联文件行与命令行**同榜排序**（2026-12-07 用户口径：查询结果是合并的，
        // 不是文件结果到达后单独覆盖/堆在尾部）。文件行仍走同一 `FuzzyMatcher`
        // （标题 → 拼音 → 副标题路径 → 标签逐层），因此「文件名命中」可以与命令
        // 同场竞争排序位。
        //
        // 两个必须保住的边界：
        // 1. **不丢行**：Everything 常靠语法命中（`ext:ps1` / `dm:` / 通配符），宿主
        //    本地模糊可能完全不中——此时给地板分 0 保留在列（排在所有命中之后），
        //    由扩展返回顺序兜底；
        // 2. **稳定序**：同分时命令行在前、文件保持扩展返回顺序（`scored` 先命令
        //    后文件，`sort_by` 是稳定排序）。
        if inline_len > 0 {
            scored.extend((command_end..n).map(|i| (i, fm.score(&self.items[i]).unwrap_or(0))));
        }
        scored.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| match &usage {
                Some(u) => u
                    .get(&crate::usage::usage_key(
                        &self.items[b.0].ext_id,
                        &self.items[b.0].id,
                    ))
                    .cmp(&u.get(&crate::usage::usage_key(
                        &self.items[a.0].ext_id,
                        &self.items[a.0].id,
                    ))),
                None => std::cmp::Ordering::Equal,
            })
        });
        self.visible = scored.into_iter().map(|(i, _)| i).collect();
        // N6：标题高亮二遍算（仅可见行；评分路径未动）。title 直接命中 →
        // title 字符下标；拼音命中 → 经 `pinyin_spans` 映射回源汉字；附属层
        // 命中（title 与拼音均未中）→ 空表（不高亮标题）。空命中（visible 空）
        // 时 collect 空迭代器，成本 ≈ 一次空 Vec 分配。文件尾部行不做宿主高亮。
        self.title_highlights = Some(
            self.visible
                .iter()
                .map(|&i| {
                    if i >= command_end {
                        Vec::new()
                    } else {
                        fm.title_highlight(&self.items[i])
                    }
                })
                .collect(),
        );
        #[cfg(debug_assertions)]
        log::debug!(
            "[dd-gui] A3 过滤：{n} 项 → {} 命中，query {} 字符，耗时 {} µs",
            self.visible.len(),
            self.query.chars().count(),
            start.elapsed().as_micros()
        );
    }

    fn reset_selection(&mut self) {
        self.selected = if self.visible_count() > 0 {
            Selected::Some(0)
        } else {
            Selected::None
        };
    }

    /// 第 `i` 项是否受「搜索应用」开关排除（关 = 隐藏「应用」类项）。
    fn apps_shown(&self, i: usize) -> bool {
        !self.apps_hidden || !is_app_item(&self.items[i])
    }

    /// 第 `i` 项是否受「搜索 Steam 游戏」开关排除（关 = 隐藏带 `"steam"`
    /// 机器标签的项，2026-10-07）。
    fn steam_shown(&self, i: usize) -> bool {
        !self.steam_hidden || !self.items[i].tags.iter().any(|t| t == "steam")
    }

    /// 选中身份快照 `(ext_id, id)`（无选中时 None）。重排/重过滤前后用它
    /// 把高亮钉在同一条命令上，而不是同一个行号上。
    fn selected_identity(&self) -> Option<(String, String)> {
        self.selected_item()
            .map(|it| (it.ext_id.clone(), it.id.clone()))
    }

    /// 按身份恢复选中；身份已不在可见集（被过滤/本轮尚未到达）才回落 clamp。
    fn restore_identity(&mut self, identity: Option<(String, String)>) {
        match identity {
            Some((ext_id, id)) if self.select_by_identity(&ext_id, &id) => {}
            _ => self.clamp_selection(),
        }
    }

    /// 选中索引夹紧到 [0, visible_count)，越界则归零；空列表置 None。
    fn clamp_selection(&mut self) {
        let n = self.visible_count();
        self.selected = match self.selected {
            Selected::None if n > 0 => Selected::Some(0),
            Selected::Some(i) if i >= n && n > 0 => Selected::Some(0),
            Selected::Some(_) if n == 0 => Selected::None,
            other => other,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N6：拼音映射表与 haystack 逐字符对齐——全拼字符 → 源汉字、分隔空格 →
    /// GAP、首字母字符 → 同一源汉字；混合中英标题的拉丁字符跳过但下标对齐。
    #[test]
    fn n6_pinyin_spans_align_with_haystack() {
        let title = "计算器";
        let hay = pinyin_haystack(title);
        assert_eq!(hay, "jisuanqi jsq");
        let spans = pinyin_spans(title);
        assert_eq!(spans.len(), hay.chars().count(), "映射表与 haystack 等长");
        assert_eq!(
            spans,
            vec![
                0,
                0, // j i → 汉字0（计）
                1,
                1,
                1,
                1, // s u a n → 汉字1（算）
                2,
                2,               // q i → 汉字2（器）
                PINYIN_SPAN_GAP, // 分隔空格
                0,
                1,
                2, // 首字母 j s q → 各自源汉字
            ]
        );
        // 混合中英：「计算 A」→ 拉丁字符不进 haystack，但 enumerate 保持下标对齐
        let mixed = "计算 A";
        let hay2 = pinyin_haystack(mixed);
        assert_eq!(hay2, "jisuan js");
        let spans2 = pinyin_spans(mixed);
        assert_eq!(spans2.len(), hay2.chars().count());
        assert_eq!(spans2, vec![0, 0, 1, 1, 1, 1, PINYIN_SPAN_GAP, 0, 1]);
        // 纯英文 → haystack 与 spans 皆空
        assert!(pinyin_spans("Open Settings").is_empty());
    }

    /// N10（2026-11-22 真机核对轮修正）：查询态直达条目维护——URL 查询注入、
    /// 换查询替换、非形态查询清除、id 前缀幂等（不重复堆积）。
    #[test]
    fn n10_set_direct_item_maintains_query_shaped_entry() {
        let is_direct = |it: &PanelItem| it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX);
        let mut s = PanelState::new(sample_items());
        // URL 查询 → 注入直达条目且参与可见集（副标题精确命中应排首位附近）
        let direct = crate::aggregator::url_path_direct_item(
            "https://github.com",
            crate::settings::Lang::ZhCn,
        );
        s.set_direct_item(direct);
        s.set_query("https://github.com");
        assert!(
            s.filtered().any(|(_, it)| is_direct(it)),
            "URL 查询下直达条目应可见"
        );
        // 换 URL → 旧条目被替换（不堆积）
        let direct2 = crate::aggregator::url_path_direct_item(
            "https://example.com",
            crate::settings::Lang::ZhCn,
        );
        s.set_direct_item(direct2);
        s.set_query("https://example.com");
        assert_eq!(
            s.filtered().filter(|(_, it)| is_direct(it)).count(),
            1,
            "直达条目恰一条（幂等替换）"
        );
        // 非形态查询 → 清除
        s.set_direct_item(None);
        s.set_query("github");
        assert!(
            s.filtered().all(|(_, it)| !is_direct(it)),
            "清除后不再有直达条目"
        );
    }

    /// N10 回归锚（真机 panic 2026-11-22）：Esc 清空路径先 `set_query("")`
    /// （此刻直达条目仍在 items 中），下一帧 `set_direct_item(None)` 移除使
    /// items 减一，随后的 `set_query("")` 因**同查询早退**不重算——首版实现
    /// 的 `visible` 持过期索引，`filtered()` 越界 panic。修正后
    /// `set_direct_item` 自足重算，本序列不得 panic 且无直达条目残留。
    #[test]
    fn n10_set_direct_item_clear_with_unchanged_query_no_stale_index() {
        let mut s = PanelState::new(sample_items());
        s.set_direct_item(crate::aggregator::url_path_direct_item(
            "https://github.com",
            crate::settings::Lang::ZhCn,
        ));
        s.set_query("https://github.com");
        s.set_query(""); // Esc 清空：此刻 items 仍含直达条目
        s.set_direct_item(None); // 下一帧清除（items 减一，自行重算）
        s.set_query(""); // 同查询早退——不再重算
        assert!(
            s.filtered()
                .all(|(_, it)| !it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX)),
            "同查询早退路径下不得残留过期索引或直达条目"
        );
    }

    fn inline_file_item(id: &str, title: &str, path: &str) -> PanelItem {
        PanelItem {
            id: id.into(),
            ext_id: "com.ddrun.filesearch".into(),
            title: title.into(),
            subtitle: path.into(),
            section: "文件".into(),
            icon: None,
            tags: vec!["files".into()],
            result_category: Some("文件".into()),
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        }
    }

    /// N11 补缺：后台图标回填只改目标 `recent:<路径>` 项的 icon，不碰 `visible`
    /// 与选中下标；路径不匹配返回 false 且不改动任何项。
    #[test]
    fn n11_set_recent_icon_patches_only_target_item() {
        let recent_path = r"C:\Users\Demo\AppData\Roaming\Microsoft\Windows\Recent\Report.txt.lnk";
        let mut items = sample_items();
        items.push(PanelItem {
            id: format!("recent:{recent_path}"),
            ext_id: "com.ddrun.host".into(),
            title: "Report".into(),
            subtitle: "2026-12-18 10:00".into(),
            section: "最近文件".into(),
            icon: None,
            tags: Vec::new(),
            result_category: Some("文件".into()),
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        });
        let mut s = PanelState::new(items);
        s.move_down();
        s.move_down();
        s.move_down();
        let visible_before = s.visible.clone();
        let selected_before = s.selected_index();
        let png = r"C:\Users\Demo\AppData\Roaming\dd-run\cache\file-icons-v2\file-0123456789abcdef-32.png";

        assert!(
            !s.set_recent_icon(r"C:\Users\Demo\Other.lnk", png),
            "路径不匹配不得误伤任何项"
        );
        assert!(s.items.iter().all(|it| it.icon.is_none()), "不匹配零改动");

        assert!(s.set_recent_icon(recent_path, png), "精确 id 命中");
        let hit = s
            .items
            .iter()
            .find(|it| it.id == format!("recent:{recent_path}"))
            .unwrap();
        assert_eq!(
            hit.icon,
            Some(Icon {
                kind: IconKind::Path,
                value: png.to_string()
            }),
            "目标项 icon 变为 IconKind::Path"
        );
        assert!(
            s.items
                .iter()
                .filter(|it| it.id != format!("recent:{recent_path}"))
                .all(|it| it.icon.is_none()),
            "其余条目图标不变"
        );
        assert_eq!(s.visible, visible_before, "visible 索引表不变（无需重算）");
        assert_eq!(s.selected_index(), selected_before, "选中下标不变");
    }

    /// 内联文件行：非空查询下与命令行**同榜排序**（合并），空查询不显示。
    #[test]
    fn inline_items_merge_with_commands_and_hide_on_empty_query() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        let commands = s.visible_count();
        s.set_inline_items(vec![
            inline_file_item("files.open.1", "report.txt", r"C:\report.txt"),
            inline_file_item("files.open.2", "notes.md", r"C:\notes.md"),
        ]);
        assert_eq!(s.visible_count(), commands + 2, "文件行全部在列（不丢行）");
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert!(
            titles.contains(&"report.txt") && titles.contains(&"notes.md"),
            "文件行必须可见：{titles:?}"
        );
        assert_eq!(s.inline_len(), 2);

        s.set_query("");
        assert_eq!(
            s.visible_count(),
            sample_items().len(),
            "空查询不显示内联文件行"
        );
    }

    /// 合并语义的核心断言：文件名命中时与命令行**交错**排序，而不是被钉在
    /// 全部命令结果之后（旧行为）。
    #[test]
    fn inline_items_interleave_with_command_rows() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        assert!(s.visible_count() > 0, "前置：open 应命中命令行");

        s.set_inline_items(vec![inline_file_item(
            "files.open.1",
            "open.txt",
            r"C:\deep\dir\open.txt",
        )]);
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        let file_pos = titles
            .iter()
            .position(|t| *t == "open.txt")
            .expect("文件行在列");
        assert!(
            file_pos + 1 < titles.len(),
            "文件行应插进命令结果中间而不是固定在末尾：{titles:?}"
        );
    }

    /// Everything 语法命中但本地模糊不中的文件行不得被丢弃（地板分兜底）。
    #[test]
    fn inline_items_kept_even_without_local_match() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        s.set_inline_items(vec![inline_file_item(
            "files.open.1",
            "zzz.dat",
            r"C:\zzz.dat",
        )]);
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert!(
            titles.contains(&"zzz.dat"),
            "本地不中也要保留（扩展侧命中）：{titles:?}"
        );
    }

    /// 查询变化立即丢弃旧文件尾区，避免旧结果残留在新查询下。
    #[test]
    fn inline_items_dropped_on_query_change() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        s.set_inline_items(vec![inline_file_item(
            "files.open.1",
            "report.txt",
            r"C:\report.txt",
        )]);
        assert_eq!(s.inline_len(), 1);
        s.set_query("copy");
        assert_eq!(s.inline_len(), 0, "查询变化即丢弃文件尾区");
        assert!(
            s.filtered().all(|(_, it)| it.title != "report.txt"),
            "旧文件结果不得出现在新查询下"
        );
    }

    /// 扩展重新注册 pid 导致 id 漂移时，按路径副标题恢复选中。
    #[test]
    fn inline_selection_restored_by_path_when_id_changes() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        s.set_inline_items(vec![inline_file_item(
            "files.open.1",
            "report.txt",
            r"C:\report.txt",
        )]);
        s.move_end();
        assert_eq!(
            s.selected_item().map(|it| it.title.as_str()),
            Some("report.txt")
        );
        s.set_inline_items(vec![inline_file_item(
            "files.open.2",
            "report.txt",
            r"C:\report.txt",
        )]);
        assert_eq!(
            s.selected_item().map(|it| it.title.as_str()),
            Some("report.txt"),
            "id 变化后按路径恢复选中，不跳回首项"
        );
    }

    /// 查询态直达条目仍位于命令区，不得排到文件尾区之后。
    #[test]
    fn direct_item_stays_before_inline_tail() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        s.set_inline_items(vec![inline_file_item(
            "files.open.1",
            "report.txt",
            r"C:\report.txt",
        )]);
        let mut direct = PanelItem::new("open https://example.com");
        direct.id = format!(
            "{}https://example.com",
            crate::aggregator::DIRECT_ITEM_PREFIX
        );
        s.set_direct_item(Some(direct));
        let idx: Vec<(&str, usize)> = s
            .filtered()
            .enumerate()
            .filter(|(_, (_, it))| {
                it.id.starts_with(crate::aggregator::DIRECT_ITEM_PREFIX) || it.title == "report.txt"
            })
            .map(|(i, (_, it))| (it.id.as_str(), i))
            .collect();
        assert_eq!(idx.len(), 2);
        assert!(idx[0].1 < idx[1].1, "直达条目应在文件尾区之前：{idx:?}");
    }

    fn sample_items() -> Vec<PanelItem> {
        vec![
            PanelItem {
                id: "settings".into(),
                ext_id: "ext.a".into(),
                title: "Open Settings".into(),
                subtitle: "Open the settings page".into(),
                section: "System".into(),
                icon: None,
                tags: vec!["config".into()],
                result_category: None,
                pinyin: String::new(),
                command: CommandRef::Invoke,
                more_commands: Vec::new(),
            },
            PanelItem {
                id: "file".into(),
                ext_id: "ext.a".into(),
                title: "Open File".into(),
                subtitle: "Browse files".into(),
                section: "Files".into(),
                icon: None,
                tags: vec!["browse".into()],
                result_category: None,
                pinyin: String::new(),
                command: CommandRef::Invoke,
                more_commands: Vec::new(),
            },
            PanelItem {
                id: "copy".into(),
                ext_id: "ext.a".into(),
                title: "Copy Path".into(),
                subtitle: "Copy current path".into(),
                section: "Files".into(),
                icon: None,
                tags: vec!["clipboard".into()],
                result_category: None,
                pinyin: String::new(),
                command: CommandRef::Invoke,
                more_commands: Vec::new(),
            },
        ]
    }

    #[test]
    fn empty_query_shows_all_and_selects_first() {
        let s = PanelState::new(sample_items());
        assert_eq!(s.visible_count(), 3);
        assert_eq!(s.selected_index(), Some(0));
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Open Settings")
        );
    }

    /// 真机反馈（2026-09-04）：首屏默认不铺全部应用（WithoutApps 视图），
    /// 「应用」类项在空查询下隐藏、查询时仍参与匹配。
    #[test]
    fn empty_view_without_apps_hides_apps_on_empty_query_only() {
        let mut app = PanelItem::new("7-Zip File Manager");
        app.result_category = Some("应用".into());
        let mut calc = PanelItem::new("= 表达式");
        calc.result_category = Some("命令".into());
        let items = vec![app, calc];

        // WithoutApps：空查询只见默认功能
        let mut s = PanelState::with_empty_view(items.clone(), EmptyQueryView::WithoutApps);
        assert_eq!(s.visible_count(), 1, "空查询应隐藏「应用」项");
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("= 表达式")
        );

        // 非空查询：应用照常参与模糊匹配
        s.set_query("7-zip");
        assert_eq!(s.visible_count(), 1);
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("7-Zip File Manager")
        );

        // All（旧行为）：空查询显示全部
        let s = PanelState::with_empty_view(items.clone(), EmptyQueryView::All);
        assert_eq!(s.visible_count(), 2);

        // 运行中切换视图：立即生效并夹紧选中
        let mut s = PanelState::with_empty_view(items, EmptyQueryView::All);
        assert_eq!(s.visible_count(), 2);
        s.set_empty_view(EmptyQueryView::WithoutApps);
        assert_eq!(s.visible_count(), 1, "切换后空查询立即重算");
    }

    /// 「搜索应用」开关（2026-09-12）：关闭后应用类项在空查询与关键词
    /// 匹配下**均**排除；重新开启即恢复。
    #[test]
    fn apps_hidden_excludes_app_category_from_match() {
        let mut app = PanelItem::new("7-Zip File Manager");
        app.result_category = Some("应用".into());
        let calc = PanelItem::new("= 表达式");
        let items = vec![app, calc];

        let mut s = PanelState::new(items);
        s.set_apps_hidden(true);
        // 空查询：应用类项隐藏（即使 All 视图）
        assert_eq!(s.visible_count(), 1, "关「搜索应用」后空查询排除应用");
        // 关键词命中应用名：同样排除
        s.set_query("7-zip");
        assert_eq!(s.visible_count(), 0, "关「搜索应用」后应用不参与匹配");

        // 重新开启：恢复（空查询 + 查询两条分支都重算）
        s.set_apps_hidden(false);
        s.set_query("");
        assert_eq!(s.visible_count(), 2, "重新开启后空查询恢复全量");
        s.set_query("7-zip");
        assert_eq!(s.visible_count(), 1, "重新开启后应用恢复参与匹配");
    }

    #[test]
    fn english_apps_follow_app_visibility_settings() {
        let mut app = PanelItem::new("7-Zip File Manager");
        app.ext_id = "com.ddrun.apps".into();
        app.result_category = Some("Apps".into());
        let mut calc = PanelItem::new("= Expression");
        calc.ext_id = "com.ddrun.calc".into();
        calc.result_category = Some("Command".into());
        let items = vec![app, calc];

        let mut s = PanelState::with_empty_view(items.clone(), EmptyQueryView::WithoutApps);
        assert_eq!(s.visible_count(), 1, "英文 Apps 应在空查询默认视图中隐藏");
        s.set_query("7-zip");
        assert_eq!(s.visible_count(), 1, "英文 Apps 应参与关键词查询");

        let mut s = PanelState::new(items);
        s.set_apps_hidden(true);
        assert_eq!(s.visible_count(), 1, "关闭搜索应用后空查询应排除英文 Apps");
        s.set_query("7-zip");
        assert_eq!(
            s.visible_count(),
            0,
            "关闭搜索应用后关键词查询应排除英文 Apps"
        );
        s.set_apps_hidden(false);
        s.set_query("7-zip");
        assert_eq!(s.visible_count(), 1, "重新开启搜索应用后英文 Apps 应恢复");
    }

    #[test]
    fn steam_hidden_excludes_steam_tagged_items() {
        // 2026-10-07：默认隐藏（设置 `search_steam_games` 默认关）——带
        // `"steam"` 机器标签的项在空查询与关键词匹配两分支均排除；开关打开
        // 后恢复。与「搜索应用」正交叠加（AND）。
        let mut game = PanelItem::new("45号电车");
        game.result_category = Some("应用".into());
        game.tags.push("steam".into());
        let calc = PanelItem::new("= 表达式");
        let items = vec![game, calc];

        let mut s = PanelState::new(items);
        assert!(s.steam_hidden, "默认隐藏 Steam 游戏");
        // 空查询：Steam 游戏隐藏（即使 All 视图）
        assert_eq!(s.visible_count(), 1, "默认空查询排除 Steam 游戏");
        // 关键词命中游戏名：同样排除
        s.set_query("45");
        assert_eq!(s.visible_count(), 0, "默认 Steam 游戏不参与匹配");
        // 普通「应用」类项不受影响（无 steam 标签）
        s.set_query("");
        assert_eq!(s.visible_count(), 1, "非 Steam 项不被误伤");

        // 打开「搜索 Steam 游戏」：恢复（空查询 + 查询两条分支都重算）
        s.set_steam_hidden(false);
        s.set_query("");
        assert_eq!(s.visible_count(), 2, "开启后空查询恢复全量");
        s.set_query("45");
        assert_eq!(s.visible_count(), 1, "开启后 Steam 游戏恢复参与匹配");

        // 与「搜索应用」AND 叠加：应用类全隐时 Steam 游戏同样不在
        s.set_steam_hidden(true);
        s.set_apps_hidden(true);
        s.set_query("45");
        assert_eq!(s.visible_count(), 0, "双重过滤叠加");
    }

    #[test]
    fn query_filters_case_insensitively() {
        let mut s = PanelState::new(sample_items());
        // P5 模糊语义："open" 对 "Copy Path" 的 subtitle「Copy current path」
        // 构成子序列（o…p…e…n）→ 3 项命中（旧 contains 为 2 项）。
        s.set_query("open");
        assert_eq!(s.visible_count(), 3);
        s.set_query("OPEN");
        assert_eq!(s.visible_count(), 3);
        s.set_query("copy");
        assert_eq!(s.visible_count(), 1);
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Copy Path")
        );
    }

    #[test]
    fn query_matches_subtitle_and_tags_and_section() {
        let mut s = PanelState::new(sample_items());
        s.set_query("clipboard"); // tag
        assert_eq!(s.visible_count(), 1);
        s.set_query("browse"); // subtitle
        assert_eq!(s.visible_count(), 1);
        s.set_query("files"); // section（且大小写不敏感：Files → files）
        assert_eq!(s.visible_count(), 2);
    }

    /// M4 P5（切片 2）：按分数重排——弱匹配（中间命中）在前、强匹配（前缀
    /// 命中）在后时，排序后强匹配应排到前面。
    #[test]
    fn query_orders_matches_by_score() {
        let items = vec![
            PanelItem::new("Reopen File"),   // 原序 0：中间命中（弱）
            PanelItem::new("Open Settings"), // 原序 1：前缀命中（强）
        ];
        let mut s = PanelState::new(items);
        s.set_query("open");
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert_eq!(
            titles,
            vec!["Open Settings", "Reopen File"],
            "前缀命中应排在中间命中之前"
        );
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Open Settings"),
            "选中应跟随重排落在最强匹配上"
        );
    }

    /// M4 P5（切片 2）：同分保持原始顺序（稳定排序）。
    #[test]
    fn query_keeps_original_order_on_tie() {
        let items = vec![PanelItem::new("Open A"), PanelItem::new("Open B")];
        let mut s = PanelState::new(items);
        s.set_query("open"); // 两项同为前缀命中 → 同分
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert_eq!(titles, vec!["Open A", "Open B"], "同分应保持原始顺序");
    }

    // ── §5.1 frecency（2026-10-25）──────────────────────────────────────

    /// 空查询：使用计数降序**稳定**排序——常用项上浮首屏，未使用项（count=0）
    /// 保持聚合原序。
    #[test]
    fn empty_query_orders_by_usage_count_desc() {
        let mut s = PanelState::new(sample_items());
        let mut map = std::collections::BTreeMap::new();
        map.insert(crate::usage::usage_key("ext.a", "copy"), 5u32);
        map.insert(crate::usage::usage_key("ext.a", "file"), 2u32);
        s.set_usage(Some(std::sync::Arc::new(map)));
        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(
            order,
            vec!["copy", "file", "settings"],
            "count 降序：copy(5) > file(2) > settings(0，未使用保持原序)"
        );
    }

    /// 有查询：得分恒优先，**同分**才以使用计数降序 tiebreak（仍同分保原序）。
    #[test]
    fn equal_score_tiebreak_by_usage() {
        let mut items = sample_items();
        let mut twin = items[0].clone(); // 同标题 → 与 settings 同分
        twin.id = "settings2".into();
        items.push(twin);
        let mut s = PanelState::new(items);
        let mut map = std::collections::BTreeMap::new();
        map.insert(crate::usage::usage_key("ext.a", "settings2"), 7u32);
        s.set_query("open");
        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(
            order.first(),
            Some(&"settings"),
            "无使用记录时同分保原序（settings 在前）"
        );
        s.set_usage(Some(std::sync::Arc::new(map)));
        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(
            order.first(),
            Some(&"settings2"),
            "同分 tiebreak：高使用项应上浮"
        );
    }

    /// `set_usage(None)` 回退：快照撤除后排序行为与本功能引入前逐字节一致
    ///（重置使用数据 / 快照金图零影响的回归锚）。
    #[test]
    fn unsetting_usage_restores_pre_frecency_order() {
        let mut s = PanelState::new(sample_items());
        let mut map = std::collections::BTreeMap::new();
        map.insert(crate::usage::usage_key("ext.a", "copy"), 5u32);
        s.set_usage(Some(std::sync::Arc::new(map)));
        s.set_usage(None);
        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(order, vec!["settings", "file", "copy"], "应回到聚合原序");
    }

    /// 2026-12-10 真机反馈：唤起时高亮先跳「计算器」再跳回「打开终端」。
    /// 根因之一是排序快照注入后按**行号**保留选中——重排后同一行号已换命令。
    /// 选中必须钉在 `(ext_id, id)` 身份上。
    #[test]
    fn usage_resort_keeps_selected_identity() {
        let mut s = PanelState::new(sample_items());
        s.move_down(); // settings(0) → file(1)
        assert_eq!(s.selected_item().map(|it| it.id.as_str()), Some("file"));

        let mut map = std::collections::BTreeMap::new();
        map.insert(crate::usage::usage_key("ext.a", "copy"), 9u32);
        s.set_usage(Some(std::sync::Arc::new(map)));

        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(order, vec!["copy", "settings", "file"], "copy 升到首行");
        assert_eq!(
            s.selected_item().map(|it| it.id.as_str()),
            Some("file"),
            "重排后高亮仍钉在 file（身份），而不是原行号上的 settings"
        );
        assert_eq!(s.selected_index(), Some(2), "file 的新位置是第 3 行");
    }

    /// 嵌套页 passthrough 不受 frecency 影响（扩展返回序即权威序，A11）。
    #[test]
    fn passthrough_ignores_usage() {
        let mut s = PanelState::new(sample_items());
        let mut map = std::collections::BTreeMap::new();
        map.insert(crate::usage::usage_key("ext.a", "copy"), 5u32);
        s.set_passthrough();
        s.set_usage(Some(std::sync::Arc::new(map)));
        let order: Vec<&str> = s.filtered().map(|(_, it)| it.id.as_str()).collect();
        assert_eq!(
            order,
            vec!["settings", "file", "copy"],
            "直通模式保持扩展序"
        );
    }

    /// 2026-09-19（真机反馈「搜 `steam` 时 Steam 不在第一个」）：标题命中恒优先于
    /// 副标题命中——即便原序把副标题命中项排在前面。Steam 游戏的副标题是
    /// `steam://rungameid/<appid>`，与标题命中在 nucleo 下**同为 140 分**，
    /// 分层前会被稳定排序回落到字母序、把 `Steam` 挤到第 5。
    #[test]
    fn query_ranks_title_hit_above_subtitle_hit() {
        let mut game = PanelItem::new("Dead Cells"); // 原序 0（字母序也在前）
        game.subtitle = "steam://rungameid/588650".into();
        let steam = PanelItem::new("Steam"); // 原序 1
        let mut s = PanelState::new(vec![game, steam]);
        s.set_query("steam");
        let titles: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert_eq!(
            titles,
            vec!["Steam", "Dead Cells"],
            "标题命中应排在副标题命中之前"
        );
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Steam"),
            "选中应落在标题命中项上"
        );
    }

    /// M4 P5（切片 2）：重排后 ↑↓ 导航仍按**可见列表位置**工作（环绕/confirm）。
    #[test]
    fn navigation_follows_score_order() {
        let items = vec![
            PanelItem::new("Reopen File"),   // 排序后可见位置 1
            PanelItem::new("Open Settings"), // 排序后可见位置 0
        ];
        let mut s = PanelState::new(items);
        s.set_query("open");
        assert_eq!(s.selected_index(), Some(0), "重排后选中第 0 项 = 最强匹配");
        s.move_down();
        assert_eq!(
            s.confirm().map(|i| i.title.as_str()),
            Some("Reopen File"),
            "可见位置 1 = Reopen File"
        );
    }

    /// M4 P5（A3 实测，**不调目标**）：大列表一次重算（打分+排序）的耗时记录。
    /// 规模取真实上限的裕量（MAX_APPS=400 → 2000 项）；断言为宽松病态上限
    /// （debug 构建），实测值打印供 m4-record.md 记录；未达标则记录实测与瓶颈。
    #[test]
    fn filter_latency_on_large_list_is_recorded() {
        let items: Vec<PanelItem> = (0..2_000)
            .map(|i| PanelItem::new(format!("Command {i:04} settings page browse")))
            .collect();
        let mut s = PanelState::new(items);
        let start = std::time::Instant::now();
        s.set_query("sett");
        let elapsed = start.elapsed();
        println!(
            "[A3] 2000 项模糊过滤一次重算实测：{} µs（{} ms）",
            elapsed.as_micros(),
            elapsed.as_millis()
        );
        assert!(
            elapsed.as_millis() < 100,
            "病态回归：一次重算 {} ms（应远低于 16ms/帧 目标量级）",
            elapsed.as_millis()
        );
        assert_eq!(
            s.visible_count(),
            2_000,
            "构造的项全部应命中（含 sett 子序列）"
        );
    }

    /// M4 P5（A3/D3-A）：模糊子序列匹配——query 字符按顺序命中即可，
    /// 无需连续子串（`"opst"` ⊂ "Open **S**ettings" 的 o…p…s…t）。
    /// 两个用例都刻意选「子序列但**非**子串」，旧 contains 实现下必然失败。
    #[test]
    fn query_matches_fuzzy_subsequence() {
        let mut s = PanelState::new(sample_items());
        s.set_query("opst"); // o-p-s…t ∈ "Open Settings"
        assert_eq!(s.visible_count(), 1, "仅 Open Settings 子序列命中");
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Open Settings")
        );
        s.set_query("cpy"); // c-p-y ∈ "Copy Path"（非子串）
        assert_eq!(s.visible_count(), 1);
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("Copy Path")
        );
    }

    #[test]
    fn no_match_yields_none_selection() {
        let mut s = PanelState::new(sample_items());
        s.set_query("zzz-no-such-query");
        assert_eq!(s.visible_count(), 0);
        assert_eq!(s.selected(), Selected::None);
        assert_eq!(s.confirm(), None);
        // 空列表上移动键无操作
        s.move_down();
        s.move_up();
        assert_eq!(s.selected(), Selected::None);
    }

    #[test]
    fn move_down_wraps_around() {
        let mut s = PanelState::new(sample_items());
        s.move_down();
        assert_eq!(s.selected_index(), Some(1));
        s.move_down();
        assert_eq!(s.selected_index(), Some(2));
        s.move_down(); // 环绕回开头
        assert_eq!(s.selected_index(), Some(0));
    }

    #[test]
    fn move_up_wraps_around() {
        let mut s = PanelState::new(sample_items());
        s.move_up(); // 在开头向上 → 环绕到末尾
        assert_eq!(s.selected_index(), Some(2));
        s.move_up();
        assert_eq!(s.selected_index(), Some(1));
    }

    /// F7：Home 跳首项；空列表无操作。
    #[test]
    fn move_home_selects_first() {
        let mut s = PanelState::new(sample_items());
        s.move_end();
        s.move_home();
        assert_eq!(s.selected_index(), Some(0));
        let mut empty = PanelState::new(vec![]);
        empty.move_home();
        assert_eq!(empty.selected_index(), None);
    }

    /// F7：End 跳末项；空列表无操作。
    #[test]
    fn move_end_on_empty_list_is_noop() {
        let mut empty = PanelState::new(vec![]);
        empty.move_end();
        assert_eq!(empty.selected_index(), None);
        let mut s = PanelState::new(sample_items());
        s.move_end();
        assert_eq!(s.selected_index(), Some(2));
    }

    /// F7：PgUp/PgDn 按页步长跳转、**不回绕**（与 ↑↓ 环绕刻意不同）；
    /// 默认步长 10 与自定义 3 两档；越界钳制到边界。
    #[test]
    fn move_page_clamps_without_wrap() {
        let base = sample_items();
        let items: Vec<PanelItem> = (0..25)
            .map(|i| {
                let mut it = base[i % base.len()].clone();
                it.title = format!("Item {i}");
                it
            })
            .collect();
        // 默认步长 10
        let mut s = PanelState::new(items.clone());
        s.move_page_down();
        assert_eq!(s.selected_index(), Some(10));
        s.move_page_down();
        assert_eq!(s.selected_index(), Some(20));
        s.move_page_down(); // 20 + 10 = 30 → 钳到 24，不回绕
        assert_eq!(s.selected_index(), Some(24));
        s.move_page_up();
        assert_eq!(s.selected_index(), Some(14));
        // 自定义步长 3
        let mut s3 = PanelState::new(items);
        s3.set_page_step(3);
        s3.move_page_down();
        assert_eq!(s3.selected_index(), Some(3));
        s3.move_page_up();
        assert_eq!(s3.selected_index(), Some(0));
        s3.move_page_up(); // 0 − 3 saturating → 停在首项，不回绕到末尾
        assert_eq!(s3.selected_index(), Some(0));
        // 步长下限防御：0 会被钳到 1
        s3.set_page_step(0);
        s3.move_page_down();
        assert_eq!(s3.selected_index(), Some(1));
    }

    #[test]
    fn query_change_returns_selection_to_first_match() {
        let mut s = PanelState::new(sample_items());
        s.set_query("open");
        s.move_down(); // 选中第 2 个（Open File）
        assert_eq!(s.selected_index(), Some(1));
        s.set_query("copy"); // 过滤后只剩 1 项 → 回到首条
        assert_eq!(s.selected_index(), Some(0));
        assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Copy Path"));
        s.set_query(""); // 清空查询 → 重新选中第一项
        assert_eq!(s.selected_index(), Some(0));
    }

    /// 2026-12-06 走查发现⑧：查询变化后旧下标仍落在新列表范围内（列表按
    /// 得分重排，下标指向的已是另一项），旧实现只在越界时夹紧 → 高亮停在
    /// 非首条、`Enter` 执行非最优匹配。查询一变即回首条。
    #[test]
    fn query_change_resets_selection_even_when_index_still_in_range() {
        let titles = [
            "VLC media player",
            "VLC media player - reset preferences and cache files",
            "VLC media player skinned",
            "Visual Studio Code",
        ];
        let items: Vec<PanelItem> = titles.iter().map(|t| PanelItem::new(*t)).collect();
        let mut s = PanelState::new(items);

        s.set_query("vlc");
        assert_eq!(s.selected_index(), Some(0), "键入后落在首条");
        s.move_down();
        s.move_down();
        assert_eq!(s.selected_index(), Some(2));

        // 再键入一个字符：列表仍够长，旧下标 2 依然合法 → 旧实现会保留第 3 行
        s.set_query("vlc m");
        assert!(s.visible_count() > 1, "前置：过滤后仍有多个候选");
        assert_eq!(s.selected_index(), Some(0), "查询变化一律回到首条");
        assert_eq!(
            s.confirm().map(|i| i.title.as_str()),
            Some("VLC media player"),
            "`Enter` 执行的是最优匹配"
        );
    }

    #[test]
    fn confirm_returns_selected() {
        let mut s = PanelState::new(sample_items());
        assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Open Settings"));
        s.move_down();
        s.move_down();
        assert_eq!(s.confirm().map(|i| i.title.as_str()), Some("Copy Path"));
    }

    #[test]
    fn reset_clears_query_and_selection() {
        let mut s = PanelState::new(sample_items());
        s.set_query("copy");
        s.reset();
        assert_eq!(s.query(), "");
        assert_eq!(s.visible_count(), 3);
        assert_eq!(s.selected_index(), Some(0));
    }

    #[test]
    fn set_selected_positions_and_ignores_out_of_bounds() {
        let mut s = PanelState::new(sample_items()); // 3 项
        assert!(s.set_selected(2)); // 变化 → true
        assert_eq!(s.selected_index(), Some(2));
        assert!(!s.set_selected(99)); // 越界：忽略 → false
        assert_eq!(s.selected_index(), Some(2));
        assert!(s.set_selected(0));
        assert_eq!(s.selected_index(), Some(0));
        assert!(!s.set_selected(0)); // 同项重复设置：无变化 → false
        assert_eq!(s.selected_index(), Some(0));
    }

    fn fallback_item(id: &str, title: &str) -> PanelItem {
        PanelItem {
            id: id.to_string(),
            ext_id: "com.ddrun.calc".to_string(),
            title: title.to_string(),
            subtitle: String::new(),
            section: "计算".to_string(),
            icon: None,
            tags: Vec::new(),
            result_category: Some("命令".to_string()),
            pinyin: String::new(),
            command: CommandRef::Invoke,
            more_commands: Vec::new(),
        }
    }

    #[test]
    fn fallback_shows_only_when_query_nonempty_and_no_regular_match() {
        let mut s = PanelState::new(sample_items());

        // 空查询：fallback 不参与，全部常规项可见（此时 set_fallback 被忽略）
        s.set_fallback(vec![fallback_item("calc.eval.query", "= {query}")]);
        assert_eq!(s.query(), "");
        assert!(!s.is_fallback_mode());
        assert_eq!(s.visible_count(), 3);

        // 查询命中常规项：fallback 不参与（即使注入了 fallback 集）
        // P5 模糊语义："open" 命中 3 项（含 Copy Path 的 subtitle 子序列）
        s.set_query("open");
        s.set_fallback(vec![fallback_item("calc.eval.query", "= open")]);
        assert!(!s.is_fallback_mode(), "常规有匹配时不进入 fallback");
        assert_eq!(s.visible_count(), 3);

        // 查询无匹配：注入渲染好的兜底项 → 进入 fallback 模式
        s.set_query("zzz-no-match");
        s.set_fallback(vec![fallback_item("calc.eval.query", "= zzz-no-match")]);
        assert!(s.is_fallback_mode());
        assert_eq!(s.visible_count(), 1);
        assert_eq!(
            s.selected_item().map(|i| i.id.as_str()),
            Some("calc.eval.query")
        );
        assert_eq!(s.selected_index(), Some(0));
        // 兜底项在 fallback 模式下可见 title 为渲染后文本
        assert_eq!(
            s.selected_item().map(|i| i.title.as_str()),
            Some("= zzz-no-match")
        );
    }

    #[test]
    fn set_fallback_updates_items_and_selection_clamps() {
        let mut s = PanelState::new(sample_items());
        s.set_query("zzz");
        // 先给 2 个兜底项，选中第二个
        s.set_fallback(vec![fallback_item("a", "A"), fallback_item("b", "B")]);
        s.move_down();
        assert_eq!(s.selected_index(), Some(1));
        // fallback 集缩小到 1 → 选中夹紧回 0
        s.set_fallback(vec![fallback_item("c", "C")]);
        assert_eq!(s.selected_index(), Some(0));
        assert_eq!(s.confirm().map(|i| i.id.as_str()), Some("c"));
    }

    #[test]
    fn set_fallback_ignored_when_query_empty() {
        let mut s = PanelState::new(sample_items());
        // 空查询时 set_fallback 不生效（fallback 仅在查询非空参与）
        s.set_fallback(vec![fallback_item("x", "X")]);
        assert!(!s.is_fallback_mode());
        assert_eq!(s.visible_count(), 3);
    }

    #[test]
    fn has_regular_match_distinguishes() {
        let mut s = PanelState::new(sample_items());
        s.set_fallback(vec![fallback_item("x", "X")]);
        assert!(s.has_regular_match(), "空查询视为有匹配（显示全部）");
        s.set_query("open");
        assert!(s.has_regular_match());
        s.set_query("zzz-no-match");
        assert!(!s.has_regular_match(), "常规项全不匹配 → 触发兜底拉取");
    }

    #[test]
    fn reset_clears_fallback() {
        let mut s = PanelState::new(sample_items());
        s.set_query("zzz");
        s.set_fallback(vec![fallback_item("x", "X")]);
        assert!(s.is_fallback_mode());
        s.reset();
        assert_eq!(s.query(), "");
        assert!(!s.is_fallback_mode());
        assert_eq!(s.visible_count(), 3);
    }

    #[test]
    fn clear_fallback_restores_regular_empty_state() {
        let mut s = PanelState::new(sample_items());
        s.set_query("zzz");
        s.set_fallback(vec![fallback_item("x", "X")]);
        assert_eq!(s.visible_count(), 1);
        s.clear_fallback();
        assert_eq!(s.visible_count(), 0, "清空兜底后回到常规空态");
        assert_eq!(s.selected(), Selected::None);
    }

    /// 2026-12-14 真机反馈（输入「测试」先看到第一屏兜底项，文件结果到达后
    /// 整张列表被换掉一次）：内联文件行**不得把兜底项顶掉**。兜底项保持原位置
    /// 在列首，文件行接在其后，选中按身份留在原行。
    #[test]
    fn inline_files_keep_fallback_rows_in_place() {
        let mut s = PanelState::new(sample_items());
        s.set_query("测试");
        s.set_fallback(vec![
            fallback_item("websearch.google.query", "在 Google 搜索 测试"),
            fallback_item("shell.run.query", "运行 测试"),
        ]);
        assert!(s.is_fallback_mode(), "前置：无常规命中 → 兜底模式");
        assert!(!s.has_regular_match(), "只有兜底项时不算常规命中");
        let before: Vec<String> = s.filtered().map(|(_, it)| it.title.clone()).collect();
        assert_eq!(before.len(), 2);
        let selected_before = s.selected_item().map(|it| it.id.clone());

        s.set_inline_items(vec![
            inline_file_item("files.open.1", "测试.docx", r"E:\Work\测试.docx"),
            inline_file_item("files.open.2", "测试.txt", r"E:\Work\测试.txt"),
        ]);

        let after: Vec<&str> = s.filtered().map(|(_, it)| it.title.as_str()).collect();
        assert!(s.is_fallback_mode(), "文件行到达不夺走兜底模式");
        assert_eq!(
            after[..2],
            [before[0].as_str(), before[1].as_str()],
            "兜底项位置不变（列表不再被整体替换）：{after:?}"
        );
        assert_eq!(
            &after[2..],
            ["测试.docx", "测试.txt"],
            "文件行接在兜底项之后：{after:?}"
        );
        assert_eq!(s.visible_count(), 4);
        assert_eq!(
            s.selected_item().map(|it| it.id.clone()),
            selected_before,
            "选中按身份留在原兜底项，不跳到文件行"
        );

        // 常规命中仍在时，fallback 不参与（混排口径不变）
        s.set_query("open");
        assert!(!s.is_fallback_mode(), "常规有匹配 → 不进入兜底");
        assert!(s.has_regular_match());
    }

    /// R-23：查询 clamp 边界——300 字符截为前 256（返回 true = 发生截断）；
    /// 恰 256 不截断；257 截断且保留前 256；再喂同值不重复触发（早退语义不变）。
    /// 多字节字符按**字符数**截（CJK 半截字符不可能出现）。
    #[test]
    fn r23_query_clamp_boundary() {
        let mut s = PanelState::new(sample_items());
        // 恰 256：不截断（返回 false）。
        assert!(!s.set_query("a".repeat(256)));
        assert_eq!(s.query().chars().count(), 256);
        // 257：截断（返回 true），保留前 256。
        assert!(s.set_query("b".repeat(257)));
        assert_eq!(s.query().chars().count(), 256, "超限应截为前 256 字符");
        assert_eq!(s.query(), "b".repeat(256), "保留的应是前 256 个字符");
        // 300：同口径。
        assert!(s.set_query("c".repeat(300)));
        assert_eq!(s.query().chars().count(), 256);
        // 多字节：300 个汉字按字符数截（字节 900 → 256 字符 768 字节，无半字符）。
        assert!(s.set_query("账".repeat(300)));
        assert_eq!(s.query().chars().count(), 256);
        assert_eq!(s.query().len(), 768, "CJK 按 UTF-8 3 字节/字符计");
        // 同值重喂：早退路径返回 false（不视为截断）。
        assert!(!s.set_query("账".repeat(256)));
        // 空串恢复。
        assert!(!s.set_query(""));
        assert_eq!(s.query(), "");
    }
}
