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
/// 文件行排在兜底项之前**（内联行不算「常规命中」，见 [`Self::has_regular_match`]）；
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
    /// §5.1 使用排序快照（`usage.json` 的预计算加成，`None` = 未启用）：
    /// 空查询中段按 `(raw_boost desc, count desc)` 稳定排序；非空查询命中项
    /// `nucleo 分 + min(24, raw_boost)`（饱和加，不跨层级）。应用侧经
    /// [`Self::set_usage`] 注入。`None` 时：空查询与模糊同分保持原序（与引入前
    /// 一致）；**唯一例外**是标题精确相等的命中项（level 2）仍恒先于其他命中
    /// ——该提升不依赖 usage（方案 §5.2，2026-12-26）。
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
    /// 空查询首屏受保护区间（命令区 `items[..command_end]` 内，2026-12-26）：
    /// 头部 `[0, pinned_len)` = 置顶组（添加序），尾部
    /// `[command_end - recent_len, command_end)` = 最近文件组（mtime 序）。
    /// 两区间不参与 usage 排序，仅中段按使用加成重排；由聚合重建经
    /// [`Self::set_root_spans`] 注入（非空查询构建时二者为 0）。
    pinned_len: usize,
    recent_len: usize,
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
            pinned_len: 0,
            recent_len: 0,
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

    /// 2026-12-26：注入空查询首屏受保护区间（命令区头部的置顶组条数 + 尾部的
    /// 最近文件组条数；聚合重建在装好置顶/最近项之后调用）。两区间不参与 usage
    /// 排序，仅中段按使用加成重排。值变化且当前为空查询时立即重算并钉住选中身份。
    pub fn set_root_spans(&mut self, pinned_len: usize, recent_len: usize) {
        if self.pinned_len == pinned_len && self.recent_len == recent_len {
            return;
        }
        let anchor = self.selected_identity();
        self.pinned_len = pinned_len;
        self.recent_len = recent_len;
        if self.query.trim().is_empty() {
            self.recompute_visible();
            self.restore_identity(anchor);
        }
    }

    /// §5.1：注入使用排序快照（应用侧在启动加载 / 记录 / 重置后调用）。
    /// 快照内容变化才重算——同一 Arc 重复注入是 no-op。空查询中段按
    /// `(raw_boost desc, count desc)` 稳定重排；非空查询命中项叠加有界加成。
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
            // 2026-12-24（A2 去重）：兜底集可能随内联文件行到达/清空而增删条目
            // （「在文件中搜索 …」在有文件行时被剔除）——替换前记选中身份，替换后
            // 按身份恢复，避免删行让下标漂移/越界把高亮跳回首行；身份已不在可见集
            // 时回落夹紧。
            let anchor = self.selected_identity();
            self.fallback = items;
            self.restore_identity(anchor);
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
    ///
    /// 例外（2026-12-24）：兜底模式下文件行排在列首（见 [`Self::filtered`]）。
    /// 文件结果**首次到达**时若选中的仍是兜底默认首行（下标 0、用户没挪过），
    /// 选中改落首行（= 首条文件，Enter 直接打开文件），不按身份钉回被挤到后面
    /// 的兜底项。
    pub fn set_inline_items(&mut self, new_items: Vec<PanelItem>) {
        let at = self.command_end();
        if self.items[at..] == new_items[..] {
            return;
        }
        // 2026-12-24 真机反馈「搜索文件时回车应该是打开选中的文件」：兜底模式下
        // 内联文件行在兜底入口之前，默认首行若仍停在兜底项，回车只会打开文件页。
        let follow_top_row =
            self.inline_len == 0 && self.is_fallback_mode() && self.selected_index() == Some(0);
        let selected = self
            .selected_item()
            .map(|it| (it.ext_id.clone(), it.id.clone(), it.subtitle.clone()));
        self.items.truncate(at);
        self.items.extend(new_items);
        self.inline_len = self.items.len() - at;
        self.recompute_visible();
        if follow_top_row {
            self.reset_selection();
            return;
        }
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

    /// 当前内联文件结果条数（状态机与兜底去重用）。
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
            // 2026-12-24：根页内联文件行在前、兜底项接在其后（2026-12-14 的「兜底
            // 在前」让首行恒为「在文件中搜索 …」，回车打开的是文件页而不是选中的
            // 文件）。文件行不算常规命中、不会把兜底项顶掉；兜底项已按查询渲染
            // 好、文件行本就是扩展的相关性序（含末尾「查看更多」），此处只做拼接
            // 不重排；位置下标 = 拼接后的可见序。
            let command_end = self.command_end();
            return Box::new(
                self.items[command_end..]
                    .iter()
                    .chain(self.fallback.iter())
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
    /// 「常规项」不含根页内联文件行——它们在 [`Self::filtered`] 里排在兜底项
    /// 之前展示。否则文件结果一到达就会把「在 X 搜索 …」这类兜底入口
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

    /// 空查询可见集：先按首屏视图过滤（WithoutApps = 隐藏「应用」类项，
    /// 默认功能视图——应用仍可通过输入查询命中）；「搜索应用」关时应用类项
    /// 在空查询下同样排除（2026-09-12）。再对中段应用使用排序。
    fn empty_query_visible(&self, command_end: usize) -> Vec<usize> {
        let mut vis: Vec<usize> = (0..command_end)
            .filter(|&i| self.apps_shown(i))
            .filter(|&i| self.steam_shown(i))
            .filter(|&i| {
                self.empty_view != EmptyQueryView::WithoutApps || !is_app_item(&self.items[i])
            })
            .collect();
        // §5.1（2026-12-26 排序方案 §5.2）：置顶组（头部）与最近文件组（尾部）
        // 是受保护区间——保持添加序 / mtime 序，不参与使用排序；仅中段按
        // `(raw_boost desc, count desc)` 稳定排序（未记录项 = (0,0) 保原序）。
        if let Some(u) = self.usage.clone() {
            let recent_start = command_end.saturating_sub(self.recent_len.min(command_end));
            let pinned_end = self.pinned_len.min(recent_start);
            let head = vis.iter().take_while(|&&i| i < pinned_end).count();
            let tail = vis.iter().rev().take_while(|&&i| i >= recent_start).count();
            let mid_end = vis.len() - tail;
            let mut mid: Vec<(usize, u32, u32)> = vis[head..mid_end]
                .iter()
                .map(|&i| {
                    let it = &self.items[i];
                    (i, u.raw_boost_for_item(it), u.count_for_item(it))
                })
                .collect();
            mid.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
            let mut sorted = Vec::with_capacity(vis.len());
            sorted.extend_from_slice(&vis[..head]);
            sorted.extend(mid.iter().map(|&(i, _, _)| i));
            sorted.extend_from_slice(&vis[mid_end..]);
            vis = sorted;
        }
        vis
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
            self.visible = self.empty_query_visible(command_end);
            self.title_highlights = None;
            return;
        }
        let query_trim = self.query.trim();
        let query_lower = query_trim.to_lowercase();
        let usage = self.usage.clone();
        let mut fm = crate::fuzzy::FuzzyMatcher::new(&self.query);
        // 分数为「层级 << 32 | nucleo 分」的打包值（字段分层见 `fuzzy::FuzzyMatcher::score`）：
        // 标题命中恒先于副标题/标签命中，层内再按匹配质量排。
        let pack = |it: &PanelItem, packed: u64| -> u64 {
            let tier = packed >> 32;
            let raw = packed as u32;
            // 2026-12-26 方案 §5.2：标题与查询**精确相等**且 nucleo 归为标题层
            //（tier 1）→ 提到 level 2（恒先于其他命中；不依赖 usage 是否启用）。
            let level = if tier == 1 && title_exact_match(&it.title, query_trim, &query_lower) {
                2
            } else {
                tier
            };
            // 有界加性加成（仅模糊命中的命令行；饱和加在低 32 位，不跨层级）。
            let boost = usage.as_ref().map_or(0, |u| u.boost_for_item(it));
            (level << 32) | u64::from(raw.saturating_add(boost))
        };
        let mut scored: Vec<(usize, u64)> = self
            .items
            .iter()
            .take(command_end)
            .enumerate()
            // 「搜索应用」关：应用类项不参与关键词匹配（2026-09-12）
            // 「搜索 Steam 游戏」关：Steam 游戏项不参与关键词匹配（2026-10-07）
            .filter(|&(i, _)| self.apps_shown(i))
            .filter(|&(i, _)| self.steam_shown(i))
            .filter_map(|(i, it)| fm.score(it).map(|s| (i, pack(it, s))))
            .collect();
        // 内联文件行与命令行**同榜排序**（2026-12-07 用户口径：查询结果是合并的，
        // 不是文件结果到达后单独覆盖/堆在尾部）。文件行仍走同一 `FuzzyMatcher`
        // （标题 → 拼音 → 副标题路径 → 标签逐层），因此「文件名命中」可以与命令
        // 同场竞争排序位。
        //
        // 两个必须保住的边界：
        // 1. **不丢行**：Everything 常靠语法命中（`ext:ps1` / `dm:` / 通配符），宿主
        //    本地模糊可能完全不中——此时给地板分 0 保留在列（排在所有命中之后，
        //    且不叠加使用加成），由扩展返回顺序兜底；
        // 2. **稳定序**：同分时命令行在前、文件保持扩展返回顺序（`scored` 先命令
        //    后文件，`sort_by` 是稳定排序）。
        if inline_len > 0 {
            scored.extend((command_end..n).map(|i| {
                let it = &self.items[i];
                (i, fm.score(it).map(|s| pack(it, s)).unwrap_or(0))
            }));
        }
        // 得分降序（稳定排序；加成已并入排序键，比较器不查表、不分配）。
        scored.sort_by_key(|a| std::cmp::Reverse(a.1));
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

/// 标题与查询（已去首尾空白）忽略大小写**完全相等**判定（2026-12-26 排序方案
/// §5.2「精确标题锚定」）。ASCII 快路径零分配；非 ASCII 以 `char::to_lowercase`
/// 展开流式比较（不逐候选分配 `String`）。
fn title_exact_match(title: &str, query_trim: &str, query_lower: &str) -> bool {
    let title = title.trim();
    if title.is_ascii() && query_trim.is_ascii() {
        title.eq_ignore_ascii_case(query_trim)
    } else {
        title
            .chars()
            .flat_map(char::to_lowercase)
            .eq(query_lower.chars())
    }
}

#[cfg(test)]
mod tests;
