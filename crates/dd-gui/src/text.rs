//! 纯文本函数（零 egui 依赖）：路径/URL 形态判断、动作 glyph 映射、
//! 搜索框占位文案、页脚动作文案、i18n 文案表（v4.13 D38）。

use crate::settings::Lang;
use crate::state::PanelItem;
use dd_protocol::model::CommandRef;

/// 右键菜单 glyph（Segoe Fluent/MDL2，10B.0 解剖图）。
pub(crate) const CTX_GLYPH_OPEN: char = '\u{E8E5}'; // OpenFile

pub(crate) const CTX_GLYPH_ADMIN: char = '\u{E7EF}'; // Admin（盾牌）

pub(crate) const CTX_GLYPH_FOLDER: char = '\u{E8DA}'; // FolderOpen

pub(crate) const CTX_GLYPH_COPY: char = '\u{E8C8}'; // Copy

pub(crate) const CTX_GLYPH_PLAY: char = '\u{E768}'; // Play

pub(crate) const CTX_GLYPH_LINK: char = '\u{E71B}'; // Link

pub(crate) const CTX_GLYPH_DELETE: char = '\u{E74D}'; // Delete
pub(crate) const CTX_GLYPH_PIN: char = '\u{E718}'; // Pin

/// N19：右键「存为自定义命令」（Add 字形——Segoe 通用加号）。
pub(crate) const CTX_GLYPH_SAVE: char = '\u{E710}'; // Add

/// 默认动作 glyph（10B.0）：进入页 = FolderOpen、打开类（apps/system/websearch）
/// = OpenFile、执行类 = Play。
pub(crate) fn default_action_glyph(item: &PanelItem) -> char {
    if matches!(item.command, CommandRef::Page { .. }) {
        return CTX_GLYPH_FOLDER;
    }
    let short = item
        .ext_id
        .strip_prefix("com.ddrun.")
        .unwrap_or(&item.ext_id);
    match short {
        "apps" | "system" | "websearch" | "bookmarks" => CTX_GLYPH_OPEN,
        _ => CTX_GLYPH_PLAY,
    }
}

/// 判断文本是否为**绝对路径形态**（盘符 `X:\` 或 UNC `\\`），去除首尾引号/空白。
/// 仅做形态判断（无 I/O）——路径有效性在动作执行时校验并经 Toast 反馈。
pub(crate) fn path_like(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('"');
    let b = s.as_bytes();
    let drive = b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/');
    let unc = s.starts_with("\\\\");
    (drive || unc).then(|| s.to_string())
}

/// 判断文本是否为 http(s) URL 形态（「复制链接」门控）。
pub(crate) fn url_like(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('"');
    (s.starts_with("http://") || s.starts_with("https://")).then(|| s.to_string())
}

// ── i18n 文案表（v4.13 D38）────────────────────────────────────────

/// 静态文案表：`(key, zh, en)` 三元组。新增文案 = 表尾加一行
/// （`i18n_table_complete` 单测自动校验两列非空 + key 唯一）；调用点经 [`t`]
/// 取值。**不引入 fluent/gettext 等重依赖**（文案量 ~150 条、中英无复数规则、
/// 编译期表可测）。
///
/// 含运行时值的文案用 `{name}` 占位符（如 `{id}`/`{e}`/`{n}`/`{title}`），
/// 调用点 `.replace("{id}", …)` 填充——规避 `format!` 要求字面量格式串的
/// 限制，且中英词序可各自成句。**协议数据不进表**：`result_category` /
/// `section` 的中文值（"应用"/"命令"…）是协议侧数据（聚合器生成、扩展返回、
/// 内部比对同源），非界面文案（D38 ③）。
const I18N: &[(&str, &str, &str)] = &[
    // ── 设置页 · 语言卡（v4.13 D38，批次 B）──
    ("settings.lang.name", "语言 Language", "Language"),
    (
        "settings.lang.desc",
        "界面与内置扩展的显示语言；「跟随系统」按 Windows UI 语言自动选择，切换即时生效",
        "Display language for the UI and built-in extensions. \"Use system setting\" follows the Windows UI language; changes apply immediately",
    ),
    ("lang.follow_system", "跟随系统", "Use system setting"),
    // 语言自称恒为原文（两列同值，Fluent 语言选择惯例）。
    ("lang.zh_cn", "简体中文", "简体中文"),
    ("lang.en_us", "English", "English"),
    // ── 通用（对话框 / 加载）──
    ("dialog.confirm", "确认", "Confirm"),
    ("dialog.cancel", "取消", "Cancel"),
    ("panel.loading", "正在加载…", "Loading…"),
    ("page.settings", "设置", "Settings"),
    // ── 图标按钮可见名称（A-13：纯图标出口，含快捷键提示）──
    ("ui.tooltip.settings", "设置（Ctrl+,）", "Settings (Ctrl+,)"),
    ("ui.tooltip.back", "返回（Esc）", "Back (Esc)"),
    ("ui.tooltip.close", "关闭", "Close"),
    ("ui.tooltip.clear", "清除搜索内容", "Clear query"),
    // ── 主面板：搜索占位 / 空态 ──
    // v0.1.4（2026-09-19）：根页 placeholder 追加 `Ctrl+F` 提示——该快捷键
    // 无提示不可发现（方案 docs/search-file-ctrl-f-icons-plan.md §3.4）。
    // 仅根页生效：嵌套页 placeholder 由 `ph.filter*` 承担，不重复提示。
    // T3（2026-12-20）：改为一句完整提示句——「…（」两标点相邻在 40px 输入框里
    // 把提示切成碎块；保留 Ctrl+F 的可发现性，拉丁快捷键两侧留半角空格。
    (
        "ph.root",
        "搜索命令，或按 Ctrl+F 搜文件",
        "Search commands, or press Ctrl+F for files",
    ),
    ("ph.filter", "筛选命令…", "Filter commands…"),
    ("ph.filter_in", "在「{title}」中筛选…", "Filter in \"{title}\"…"),
    (
        "empty.no_commands",
        "未发现命令",
        "No commands found",
    ),
    (
        "empty.no_commands_hint",
        "检查扩展清单或扩展运行状态",
        "Check extension manifests or whether extensions are running",
    ),
    ("empty.no_match", "未找到匹配的命令", "No matching commands"),
    ("empty.no_match_hint", "试试其他关键词。", "Try different keywords."),
    // ── 页脚（动作文本 / 键位图例 / 设置页页脚提示）──
    ("footer.enter", "进入", "Open"),
    ("footer.open_apps", "打开应用", "Open app"),
    ("footer.open_file", "打开文件", "Open file"),
    ("footer.open_settings", "打开设置", "Open settings"),
    ("footer.run_command", "运行命令", "Run command"),
    ("footer.open_web", "打开网页", "Open web"),
    ("footer.calc", "计算", "Calculate"),
    ("footer.invoke", "执行", "Run"),
    // ── 结果类别徽标（aggregator 按 ext_id 推导，GUI 层硬编码映射）──
    // 设计稿 §6.2 映射；中英词序独立，名称取 Fluent 习惯短词。
    ("cat.apps", "应用", "Apps"),
    ("cat.system", "设置", "Settings"),
    ("cat.websearch", "网页", "Web"),
    ("cat.bookmarks", "书签", "Bookmarks"),
    ("cat.command", "命令", "Command"),
    ("cat.custom", "直达", "Quick links"),
    ("cat.windows", "窗口", "Windows"),
    ("cat.file", "文件", "Files"),
    ("cat.pinned", "置顶", "Pinned"),
    ("cat.recent", "最近文件", "Recent"),
    ("footer.key_execute", "执行", "Run"),
    ("footer.key_hide", "返回·隐藏", "Back·Hide"),
    ("footer.back", "返回", "Back"),
    (
        "footer.settings_hint",
        "设置修改自动保存；搜索引擎更改返回首屏后生效",
        "Settings save automatically; search engine changes apply after returning to the main screen",
    ),
    // ── 右键菜单（10B.2 映射；默认动作经 footer.* 复用）──
    ("ctx.admin", "以管理员身份运行", "Run as administrator"),
    ("ctx.locate", "打开所在位置", "Open file location"),
    ("ctx.copy_path", "复制路径", "Copy path"),
    ("ctx.copy_text", "复制文本", "Copy text"),
    ("ctx.copy_link", "复制链接", "Copy link"),
    ("ctx.copied", "已复制到剪贴板", "Copied to clipboard"),
    ("ctx.delete_custom", "删除此命令", "Delete this command"),
    ("ctx.hide_app", "屏蔽此应用", "Hide this app"),
    (
        "ctx.hide_app_done",
        "已屏蔽「{title}」——可在 设置 → 扩展 → 应用 → 用户屏蔽名单 恢复",
        "Hidden \"{title}\" — restore it in Settings → Extensions → Apps → User blocklist",
    ),
    (
        "ctx.hide_app_comma",
        "显示名含逗号，请在 设置 → 扩展 → 应用 → 用户屏蔽名单 手动添加",
        "Name contains a comma — add it manually in Settings → Extensions → Apps → User blocklist",
    ),
    ("ctx.admin_fail", "以管理员身份运行失败：{e}", "Failed to run as administrator: {e}"),
    ("ctx.locate_fail", "打开所在位置失败：{e}", "Failed to open file location: {e}"),
    // ── N10 URL/路径直达条目 ──
    ("direct.open", "打开 {}", "Open {}"),
    // ── N19 自定义命令增强 ──
    ("ctx.save_as_command", "存为自定义命令", "Save as custom command"),
    ("ctx.pin", "置顶", "Pin to top"),
    ("ctx.unpin", "取消置顶", "Unpin"),
    ("n19.path_missing", "路径不存在", "Path not found"),
    (
        "n19.path_missing_invoke",
        "路径不存在：{target}",
        "Path not found: {target}",
    ),
    // ── host/open_url 执行策略（S-03，2026-09-23）──
    (
        "toast.open_url_blocked",
        "已拦截不安全的外部打开请求（仅允许 http / https / file）",
        "Blocked an unsafe open request (only http / https / file allowed)",
    ),
    // R-16：open_url 执行失败（ShellExecute / webbrowser 报错 → 错误 toast，
    // {e} = 失败原因摘要。websearch 选中后面板已 Dismiss，失败不提示即
    // 「命令被吃了」，V-4 判据要求文案含失败原因）
    ("toast.open_fail", "打开失败：{e}", "Failed to open: {e}"),
    // ── host/set_clipboard 执行策略（S-07，2026-09-24）──
    (
        "toast.clipboard_written",
        "扩展 {id} 已写入剪贴板",
        "Extension {id} wrote to the clipboard",
    ),
    (
        "toast.clipboard_oversize",
        "已拒绝扩展 {id} 的剪贴板写入（内容超过 1 MiB 上限）",
        "Rejected clipboard write from extension {id} (content exceeds the 1 MiB limit)",
    ),
    // R-07：剪贴板异步写入失败（工作线程结果回传 → 错误 toast，{e} = 失败原因摘要）
    (
        "toast.clipboard_fail",
        "扩展 {id} 剪贴板写入失败：{e}",
        "Extension {id} failed to write the clipboard: {e}",
    ),
    // UI 走查回归（2026-12-16）：宿主内部复制（文本片段等）失败，不再套用扩展口径
    (
        "toast.copy_fail",
        "复制到剪贴板失败：{e}",
        "Failed to copy to clipboard: {e}",
    ),
    // R-15：全局热键未注册（启动注册失败 / 热键线程死亡 → 错误 toast + 热键卡徽标）
    (
        "toast.hotkey_unregistered",
        "全局热键注册失败，可能被其他程序占用——请到设置更换组合键",
        "Global hotkey registration failed — it may be taken by another app. Pick a different combo in Settings",
    ),
    // R-17：设置保存失败（每会话首次失败 → 一次性错误 toast，不重复轰炸；
    // 「本次修改可能未保存」口径）
    (
        "toast.settings_save_fail",
        "设置保存失败——本次修改可能未保存，请检查配置目录是否可写",
        "Failed to save settings — your changes may not be persisted. Check that the config directory is writable",
    ),
    (
        "set.hotkey.unregistered",
        "未注册",
        "Not registered",
    ),
    // R-18：热键改绑结果 toast（原先硬编码中文，全 UI 仅有的两处绕过 t()）
    (
        "toast.hotkey_updated",
        "全局热键已更新为 {combo}——按它可显示/隐藏面板",
        "Global hotkey updated to {combo} — press it to show/hide the panel",
    ),
    (
        "toast.hotkey_failed",
        "新热键注册失败（可能被其他程序或输入法占用），已恢复原热键",
        "New hotkey registration failed (may be taken by another app or the IME) — the previous hotkey was restored",
    ),
    // 热键捕获回落（LL 钩子安装失败）：Ctrl+Esc 等系统组合会弹系统 UI，
    // Win 键不可录——必须让用户知道当前处于降级捕获。Alt+Space 已由临时
    // 接管热键（RegisterHotKey）兜底可录，文案据实区分。
    (
        "set.hotkey.capture_fallback",
        "系统级捕获不可用（可能被安全软件拦截），已回落基础捕获——Win 键与 Ctrl+Esc 等系统组合键无法录入（Alt+Space 可录）",
        "System-level capture unavailable (possibly blocked by security software); fell back to basic capture — Win and system combos like Ctrl+Esc cannot be captured (Alt+Space still works)",
    ),
    // ── Toast（invoke / page / health / refresh / keys）──
    (
        "toast.ext_busy",
        "扩展进程不可用（可能正在处理上一个请求）",
        "Extension unavailable (may still be processing the previous request)",
    ),
    (
        "toast.ext_unavailable",
        "扩展 {id} 暂时不可用，可在设置→扩展管理点击重试",
        "Extension {id} is temporarily unavailable — retry it under Settings → Extensions",
    ),
    (
        "toast.ext_unavailable_crash",
        "扩展 {id} 暂时不可用（连续崩溃 {n} 次），可在设置→扩展管理重试",
        "Extension {id} is temporarily unavailable ({n} consecutive crashes) — retry it under Settings → Extensions",
    ),
    (
        "toast.ext_overflow",
        "扩展 {id} 输出过快，已丢弃 {n} 条消息（面板隐藏期间积压溢出）",
        "Extension {id} is producing output too fast — {n} message(s) dropped (backlog overflowed while the panel was hidden)",
    ),
    ("toast.ext_missing", "扩展信息缺失，无法执行", "Extension info missing; cannot run"),
    ("toast.invoke_fail", "命令执行失败：{e}", "Failed to run command: {e}"),
    // C3（§4.6）：失败分类文案——超时与崩溃不再共用「命令执行失败：{e}」，
    // 各给可操作建议（超时可重试 / 崩溃看扩展诊断）。
    (
        "toast.invoke_timeout",
        "命令超时（{e}），可稍后重试",
        "Command timed out ({e}) — try again in a moment",
    ),
    (
        "toast.invoke_crashed",
        "扩展进程已退出（{e}），命令回落暂存",
        "Extension process exited ({e}) — command fell back to stub",
    ),
    // C4（§4.8）：配置来自更高 schema 版本 → 只读模式，保存被拒。
    (
        "toast.settings_read_only",
        "配置来自更高版本的 dd-run，已禁用写入（请先升级）",
        "Settings were written by a newer dd-run — writing is disabled (please upgrade)",
    ),
    // P2-5.3②③：诊断卡（打开日志目录 / 导出诊断报告）。
    // A-14：只读横幅——四栏常显，任何一栏都先说明「改了也不会保存」。
    (
        "set.readonly.banner",
        "配置由更高版本的 dd-run 写入，当前为只读模式（修改不会保存）",
        "Settings were written by a newer dd-run — read-only mode (changes won't be saved)",
    ),
    ("set.diag.name", "诊断", "Diagnostics"),
    ("set.diag.desc", "日志留存于数据目录，排障时可一并导出", "Logs are kept in the data directory; export them together when troubleshooting"),
    ("set.diag.open_logs", "打开日志目录", "Open log folder"),
    ("set.diag.export", "导出诊断报告", "Export diagnostic report"),
    ("toast.diag_dir_missing", "数据目录不可定位，日志功能不可用", "Data directory unavailable — logging disabled"),
    ("toast.diag_dir_open_fail", "打开日志目录失败：{e}", "Failed to open log folder: {e}"),
    ("toast.diag_exported", "诊断报告已导出：{file}", "Diagnostic report exported: {file}"),
    ("toast.diag_export_fail", "诊断报告导出失败：{e}", "Failed to export diagnostic report: {e}"),
    // §5.1：使用频次（frecency）卡。
    ("set.usage.name", "使用数据", "Usage data"),
    ("set.usage.desc", "按使用频次排序空查询首屏与同分搜索结果；数据仅存本机", "Orders the empty-query home screen and ties in search results by usage frequency; data stays on this device"),
    ("set.usage.reset", "重置使用数据", "Reset usage data"),
    ("toast.usage_reset", "使用数据已重置", "Usage data reset"),
    // §5.2：检查更新（关于卡）。
    ("set.about.name", "关于", "About"),
    ("set.about.desc", "dd-run v{version}——便携启动器，数据全部留在本机", "dd-run v{version} — portable launcher, all data stays on this device"),
    ("set.about.check", "检查更新", "Check for updates"),
    ("set.about.autostart_check", "启动时检查更新", "Check for updates on startup"),
    ("set.about.download", "下载新版", "Download update"),
    ("set.about.downloading", "下载中…", "Downloading…"),
    ("toast.update_checking", "正在检查更新…", "Checking for updates…"),
    ("toast.update_latest", "已是最新版本", "You're up to date"),
    ("toast.update_available", "有新版本：v{version}（请到 GitHub Releases 下载）", "New version available: v{version} (download from GitHub Releases)"),
    ("toast.update_failed", "检查更新失败：{e}", "Update check failed: {e}"),
    ("toast.update_downloading", "正在下载更新…", "Downloading update…"),
    ("toast.update_downloaded", "已下载并校验通过：解压覆盖安装目录即完成更新", "Downloaded & verified — extract over the install folder to finish updating"),
    ("toast.update_verify_failed", "下载校验失败：{e}", "Update verification failed: {e}"),
    ("toast.pinned", "已置顶：空查询首屏顶部显示", "Pinned: shown at the top of the home screen"),
    ("toast.unpinned", "已取消置顶", "Unpinned"),
    ("toast.recent_open_fail", "打开失败：{e}", "Failed to open: {e}"),
    ("set.history.name", "搜索历史", "Search history"),
    ("set.history.desc", "记录最近查询，Ctrl+↑/↓ 回填；本地存储，可关可清", "Record recent queries, fill with Ctrl+Up/Down; stored locally, can be disabled and cleared"),
    ("set.history.clear", "清空历史", "Clear history"),
    ("toast.history_cleared", "搜索历史已清空", "Search history cleared"),
    ("help.title", "键位速查", "Key reference"),
    ("help.group.basics", "通用", "Basics"),
    ("help.group.list", "列表", "List"),
    ("help.group.search", "搜索框", "Search box"),
    ("help.group.results", "结果行", "Results"),
    ("set.backup.restore", "从上次备份恢复", "Restore last backup"),
    ("set.backup.restore_armed", "确认恢复？", "Confirm restore?"),
    ("toast.config_drop_detected", "检测到自定义命令数量异常回落（备份含 {n} 条）——可在设置页一键恢复", "Custom commands dropped unexpectedly (backup has {n}) — restore from Settings"),
    ("toast.settings_restored", "已从上次备份恢复设置", "Restored from last backup"),
    ("toast.settings_restore_fail", "恢复失败：{e}", "Restore failed: {e}"),
    ("set.warm_capacity.dynamic", "已装扩展 {n} 个 / 保活容量 {m}", "{n} extensions installed / keep-alive capacity {m}"),
    ("set.warm_capacity.warn", "已装扩展数已达保活容量：瞬态超额将回落桩——建议调大容量", "Installed extensions reached capacity: transient overflow falls back to stub — consider raising it"),
    ("set.commandhotkey.name", "命令热键", "Command hotkeys"),
    ("set.commandhotkey.desc", "全局组合键直接触发自定义命令（最多 3 个；面板隐藏时亦生效）", "Global shortcuts that trigger custom commands directly (up to 3; works while hidden)"),
    ("set.commandhotkey.record", "录制组合键", "Record shortcut"),
    ("set.commandhotkey.delete", "删除", "Remove"),
    ("set.commandhotkey.dialog_title", "命令热键", "Command hotkey"),
    ("set.commandhotkey.keyword_label", "触发哪个自定义命令？", "Which custom command?"),
    ("set.commandhotkey.none", "（暂无自定义命令——请先在「自定义命令」卡添加）", "(no custom commands — add one first)"),
    ("toast.command_slot_saved", "命令热键已保存并注册", "Command hotkey saved and registered"),
    ("toast.command_slots_partial", "部分命令热键注册失败——组合键可能已被其他程序占用", "Some command hotkeys failed to register — the shortcut may be in use"),
    ("cat.snippets", "片段", "Snippets"),
    ("set.snippet.name", "文本片段", "Snippets"),
    ("set.snippet.desc", "面板内搜片段，Enter 复制到剪贴板（最多 200 条，单条 ≤5000 字符）", "Search snippets in the panel, Enter copies to clipboard (up to 200, ≤5000 chars each)"),
    ("set.snippet.name_label", "名称", "Name"),
    ("set.snippet.keyword_label", "关键词", "Keyword"),
    ("set.snippet.text_label", "内容", "Content"),
    ("set.snippet.add", "添加片段", "Add snippet"),
    ("set.snippet.delete", "删除此片段", "Delete snippet"),
    ("toast.snippet_deleted", "片段已删除（{kw}）", "Snippet deleted ({kw})"),
    ("toast.cmd_updated", "扩展命令已更新", "Extension commands updated"),
    ("toast.ext_retry", "正在重试扩展 {id}", "Retrying extension {id}"),
    (
        "toast.autostart_fail",
        "开机自启设置失败：{e}",
        "Failed to configure launch at startup: {e}",
    ),
    // ── 子页空态（page.rs）──
    ("page.empty", "该页暂无内容", "This page has no content"),
    ("page.fetch_fail", "拉取失败：{e}", "Failed to fetch: {e}"),
    (
        "page.ext_unavailable_restart",
        "扩展 {id} 暂时不可用，重启宿主后恢复",
        "Extension {id} is temporarily unavailable; restart the host to recover",
    ),
    ("page.ext_missing", "扩展信息缺失，无法打开页面", "Extension info missing; cannot open page"),
    // v0.1.4（2026-09-19，方案 §3.1 D1-5）：`Ctrl+F` 直达但文件搜索不可用
    // （扩展未加载 / 被禁用）→ 明确反馈，不留空白页。
    (
        "toast.filesearch_unavailable",
        "文件搜索不可用（扩展未加载或已禁用）",
        "File Search unavailable (extension not loaded or disabled)",
    ),
    (
        "page.cmd_stale",
        "命令已失效：扩展未找到该命令（get_command 返回 null）",
        "Command is stale: the extension no longer knows it (get_command returned null)",
    ),
    ("page.invoke_crashed", "进程在调用期间崩溃", "The process crashed during the call"),
    // ── 设置页：左栏导航 + 顶行 ──
    ("nav.appearance", "外观", "Appearance"),
    ("nav.general", "常规", "General"),
    ("nav.search", "搜索", "Search"),
    ("nav.extensions", "扩展", "Extensions"),
    // ── 设置页 · 外观（主题 / 材质）──
    ("set.theme.name", "主题外观", "Theme"),
    (
        "set.theme.desc",
        "选择亮暗主题；「跟随系统」随 Windows 主题实时切换",
        "Choose light or dark; \"Use system setting\" follows the Windows theme live",
    ),
    ("set.theme.follow", "跟随系统", "Use system setting"),
    ("set.theme.light", "亮色", "Light"),
    ("set.theme.dark", "暗色", "Dark"),
    ("set.backdrop.name", "窗口材质与边框", "Window material & border"),
    (
        "set.backdrop.desc",
        "窗口材质、圆角与面板描边，均即时生效",
        "Window material, corner shape and panel border, applied instantly",
    ),
    // ── 窗口材质与边框卡四行（2026-09-13，参考 DeskBox 外观设置）──
    ("set.material.name", "材质", "Material"),
    (
        "set.material.desc",
        "Windows 11 系统材质，即时生效",
        "Windows 11 system materials, applied instantly",
    ),
    (
        "set.material.none.desc",
        "不透明面板；材质 API 不可用时的回退观感",
        "Opaque panel; the fallback look when system materials are unavailable",
    ),
    (
        "set.material.mica.desc",
        "云母：随桌面壁纸柔化采色，性能开销低",
        "Mica: soft color sampling from the desktop wallpaper, low overhead",
    ),
    (
        "set.material.acrylic.desc",
        "亚克力：实时模糊，视觉更通透、GPU 开销略高",
        "Acrylic: live blur — clearer look, slightly higher GPU cost",
    ),
    // M2（2026-09-20）：云母 Alt 档（Win11 22H2+）
    (
        "set.material.mica_alt.desc",
        "云母变体：色彩更浓、明暗对比更强（Win11 22H2+）",
        "Mica variant: heavier tint and stronger contrast (Win11 22H2+)",
    ),
    ("set.material.none", "无材质", "None"),
    ("set.material.mica", "云母", "Mica"),
    ("set.material.mica_alt", "云母 Alt", "Mica Alt"),
    // ── 按键行为卡（B1/B2，2026-09-20）──
    ("set.keys.name", "按键与交互", "Keys & interaction"),
    (
        "set.keys.desc",
        "Esc、退格、单击与动效的行为，即时生效并保存",
        "Escape, Backspace, click and animation behavior, applied instantly and saved",
    ),
    ("set.esc.name", "Esc 键行为", "Escape key behavior"),
    ("set.esc.desc", "选择 Esc 键的行为", "Choose what the Escape key does"),
    ("set.esc.go_back", "返回上一级（默认）", "Go back (default)"),
    (
        "set.esc.clear_then_back",
        "先清除搜索内容，然后返回",
        "Clear the search first, then go back",
    ),
    ("set.esc.always_hide", "始终隐藏面板", "Always hide the panel"),
    ("set.backspace.name", "退格键返回", "Backspace goes back"),
    (
        "set.backspace.desc",
        "搜索框为空时按 Backspace 返回上一级",
        "Press Backspace on an empty search box to go back",
    ),
    // ── 恢复默认外观卡（T5，2026-09-20）──
    // ── 单击激活 / 界面动效（T7/T8，2026-09-20）──
    ("set.click.name", "单击激活", "Single-click activates"),
    (
        "set.click.desc",
        "关闭后：单击仅选中，双击才执行",
        "When off: a single click selects, double click activates",
    ),
    ("set.anim.name", "界面动效", "Interface animations"),
    (
        "set.anim.desc",
        "关闭后界面过渡（如聚焦下划线）直出终态",
        "When off, UI transitions (e.g. focus underline) jump to the final state",
    ),
    ("set.reset.name", "恢复默认外观", "Reset appearance"),
    (
        "set.reset.desc",
        "将主题、材质、浓淡、圆角、边框与密度恢复为默认值（不含热键、语言与扩展）",
        "Reset theme, material, tint, corner, border and density to defaults (hotkey, language and extensions are kept)",
    ),
    ("set.reset.action", "恢复默认", "Reset"),
    ("set.reset.armed", "确认重置", "Confirm"),
    ("set.reset.toast", "外观已恢复默认", "Appearance reset to defaults"),
    ("set.material.acrylic", "亚克力", "Acrylic"),
    // ── 着色行（T6，2026-09-20）──
    ("set.color.name", "着色", "Colorization"),
    (
        "set.color.desc",
        "材质色层的着色来源（不影响主题强调色与选中色）",
        "Where the material tint colour comes from (theme accent and selection are unaffected)",
    ),
    ("set.color.system_accent", "系统强调色", "System accent"),
    ("set.color.none", "无着色", "None"),
    ("set.color.custom", "自定义", "Custom"),
    ("set.color.custom_color", "颜色", "Color"),
    ("set.color.intensity", "强度", "Intensity"),
    ("set.color.intensity.desc", "仅自定义档生效；拖动即时生效，松手保存", "Only applies to the custom mode; live while dragging, saved on release"),
    ("set.opacity.name", "不透明度", "Opacity"),
    (
        "set.opacity.desc",
        "材质色层的浓淡强度（非窗口透明度）：0 为纯材质、拉满面板最实；40 为推荐值；拖动即时生效，松手保存",
        "Strength of the material tint layer (not window transparency): 0 = pure material, 100 = most solid; 40 recommended. Applies live, saved on release",
    ),
    ("set.corner.name", "窗口圆角", "Corner shape"),
    (
        "set.corner.desc",
        "窗口四角的圆角偏好，与材质选择无关",
        "Corner preference for the window, independent of the material",
    ),
    ("set.corner.round", "圆角", "Round"),
    ("set.corner.small", "小圆角", "Small"),
    ("set.corner.square", "方角", "Square"),
    ("set.border.name", "面板边框", "Panel border"),
    (
        "set.border.desc",
        "材质生效时绘制的 1px 描边；「强调色」跟随系统强调色",
        "A 1px outline drawn while a material is active; \"Accent\" follows the system accent",
    ),
    ("set.border.neutral", "中性", "Neutral"),
    ("set.border.accent", "强调色", "Accent"),
    ("set.border.off", "关", "Off"),
    // ── 背景图卡（T9，2026-10-05）──
    ("set.bgimg.name", "背景图", "Background image"),
    (
        "set.bgimg.desc",
        "用本机图片作面板背景（互斥：生效期间材质、着色与边框暂停，清除后恢复）",
        "Use a local image as the panel background (exclusive: material, colorization and border are suspended while active, restored when cleared)",
    ),
    ("set.bgimg.path", "图片路径", "Image path"),
    (
        "set.bgimg.path_hint",
        "输入本机图片文件的完整路径（支持 PNG / JPEG / WebP）",
        "Full path of a local image file (PNG / JPEG / WebP)",
    ),
    ("set.bgimg.apply", "设为背景", "Apply"),
    ("set.bgimg.clear", "清除", "Clear"),
    ("set.bgimg.fit", "适应方式", "Fit"),
    ("set.bgimg.fit_fill", "填满", "Fill"),
    ("set.bgimg.fit_stretch", "拉伸", "Stretch"),
    ("set.bgimg.opacity", "图片不透明度", "Image opacity"),
    (
        "set.bgimg.opacity.desc",
        "图层的浓淡强度：默认 20 保证行内容可读；拖动即时生效，松手保存",
        "Strength of the image layer: 20 by default to keep rows readable. Applies live, saved on release",
    ),
    ("set.bgimg.tint", "着色强度", "Tint intensity"),
    (
        "set.bgimg.tint.desc",
        "在图上叠加一层面板色压制高亮图片；拖动即时生效，松手保存",
        "Overlay a panel-colour layer to tame bright images. Applies live, saved on release",
    ),
    (
        "set.bgimg.active_hint",
        "背景图生效中：材质、着色与边框暂停，清除背景图后恢复",
        "Background image active: material, colorization and border are suspended until cleared",
    ),
    (
        "set.bgimg.err_not_found",
        "文件不存在，请检查路径",
        "File not found — check the path",
    ),
    (
        "set.bgimg.err_decode",
        "图片解码失败（损坏或不受支持的格式）",
        "Failed to decode the image (corrupt or unsupported format)",
    ),
    ("set.density.name", "列表密度", "List density"),
    (
        "set.density.desc",
        "行高与图标、字号一档联动；面板默认高度在下次唤起时生效",
        "Row height, icon and text size change together; the default panel size applies the next time the panel opens",
    ),
    ("set.density.compact", "紧凑", "Compact"),
    ("set.density.standard", "标准", "Standard"),
    ("set.density.relaxed", "宽松", "Relaxed"),
    // ── 设置页 · 常规 ──
    ("set.openview.name", "打开面板时显示", "Shown when the panel opens"),
    (
        "set.openview.desc",
        "「默认功能」只显示计算、网页搜索等入口；输入查询时应用仍会参与匹配",
        "\"Default\" shows only entries like calculator and web search; apps still match once you type",
    ),
    ("set.openview.all", "显示所有应用", "Show all apps"),
    ("set.hotkey.name", "全局热键", "Global hotkey"),
    ("set.hotkey.desc", "自定义唤起/隐藏面板的组合键", "Customize the combo that shows/hides the panel"),
    ("set.hotkey.current", "当前组合", "Current combo"),
    ("set.hotkey.capturing", "请按下新的组合键（支持 Win，Esc 取消）…", "Press the new key combo (Win supported, Esc to cancel)…"),
    ("set.hotkey.capturing_fallback", "请按下新的组合键（基础捕获：不支持 Win / Ctrl+Esc，Alt+Space 可录，Esc 取消）…", "Press the new key combo (basic capture: Win / Ctrl+Esc unsupported, Alt+Space supported, Esc to cancel)…"),
    ("set.hotkey.capturing_btn", "捕获中…", "Capturing…"),
    ("set.hotkey.change", "更改", "Change"),
    ("set.hotkey.reset", "恢复默认", "Reset to default"),
    // PowerToys 式捕获对话框（2026-09-30 seq 确认流配套）：标题/副题/提示行/
    // 占用报错（行内红字）/应用中/系统保留组合警示（R-21 警示口径）/按钮。
    ("set.hotkey.dialog_title", "激活快捷键", "Activation shortcut"),
    ("set.hotkey.dialog_sub", "按组合键以更改此快捷键", "Press a key combo to change this shortcut"),
    ("set.hotkey.hint", "只有以 Windows 键、Ctrl、Alt 或 Shift 开头的组合才会生效。", "Only combos starting with the Windows key, Ctrl, Alt or Shift take effect."),
    ("set.hotkey.occupied", "组合键已被其他程序占用，请更换后重试。", "This combo is taken by another app — pick a different one and retry."),
    ("set.hotkey.applying", "应用中…", "Applying…"),
    // R-21：系统常用/保留组合警示（对话框黄线，不阻止——「保存」即确认）。
    (
        "set.hotkey.warn_reserved",
        "该组合为系统常用快捷键（如打开开始菜单 / 任务管理器 / 关闭窗口），可能被系统优先响应，建议更换。",
        "This combo is a common system shortcut (Start menu / Task Manager / closing windows) and may be handled by the system first — consider a different one.",
    ),
    // 默认组合 Alt+Space 的接管说明（2026-11-23）：注册成功后系统菜单不再弹出，
    // 属已知可控副作用，中性告知、不劝阻（与 R-21 保留组合警示分列）。
    (
        "set.hotkey.warn_takeover",
        "该组合会被 dd-run 全局接管，其他程序的窗口系统菜单将不再弹出。",
        "This combo is taken over globally by dd-run; the window system menu of other apps will no longer appear.",
    ),
    ("set.hotkey.save", "保存", "Save"),
    ("set.hotkey.dialog_reset", "重置", "Reset"),
    ("set.autostart.name", "开机自启", "Launch at startup"),
    (
        "set.autostart.desc",
        "登录 Windows 后自动后台运行（当前用户注册表）",
        "Run in the background after signing in to Windows (current-user registry)",
    ),
    // ── 设置页 · 预热容量（N4，2026-10-03）──
    ("set.warm_capacity.name", "预热容量", "Warm capacity"),
    (
        "set.warm_capacity.desc",
        "扩展进程保活池容量（1–16）：超出后最久未用的扩展被关闭释放，再次使用时重新拉起；默认 8",
        "How many extension processes stay warm (1–16). The least recently used one is closed beyond the limit and relaunched on demand; default 8",
    ),
    // ── 设置页 · 自定义命令（N1，2026-10-04）──
    ("set.custom.name", "自定义命令", "Custom commands"),
    (
        "set.custom.desc",
        "关键词直达 URL 或本地路径：输入即搜、选中即执行，出现在首屏「直达」分组",
        "Keyword shortcuts to URLs or local paths. Type to search, Enter to open; shown under \"Quick links\" on the home screen",
    ),
    ("set.custom.none", "暂无自定义命令", "No custom commands"),
    ("set.custom.add", "添加", "Add"),
    ("set.custom.delete", "删除", "Delete"),
    ("set.custom.title_hint", "名称（如 GitHub）", "Name (e.g. GitHub)"),
    ("set.custom.keyword_hint", "关键词（如 gh；多个用逗号分隔）", "Keyword (e.g. gh; comma-separate for multiple)"),
    (
        "set.custom.target_hint",
        "目标：https://… 或 C:\\path",
        "Target: https://… or C:\\path",
    ),
    ("set.custom.kind_url", "URL", "URL"),
    ("set.custom.kind_path", "本地路径", "Local path"),
    ("set.custom.invalid", "名称、关键词与目标均不能为空", "Name, keyword and target are all required"),
    ("set.custom.dup_keyword", "该关键词已存在", "This keyword already exists"),
    // ── 设置页 · 扩展卡 apps 行内设置（N2，2026-10-04）──
    ("set.ext.configure", "设置", "Configure"),
    ("set.apps.blocklist.name", "用户屏蔽名单", "User blocklist"),
    (
        "set.apps.blocklist.desc",
        "显示名含任一片段的应用不进「应用」列表（返回首屏重聚合后生效）",
        "Apps whose name contains any fragment are hidden from the Apps list (applies after re-aggregation)",
    ),
    (
        "set.apps.blocklist.hint",
        "片段（如 卸载）",
        "Fragment (e.g. uninstall)",
    ),
    // ── 设置页 · 导入 / 导出（N5，2026-10-04）──
    ("set.backup.name", "导入 / 导出设置", "Import / export settings"),
    (
        "set.backup.desc",
        "导出为数据目录下的 dd-settings-backup.json（不含开机自启 / 面板尺寸 / 信任台账；热键与命令热键导入时保留本机现值），拷贝到其他机器后在此导入覆盖",
        "Exports dd-settings-backup.json to the data directory (excludes autostart / panel size / trust ledger; hotkey and command hotkeys keep this machine's values on import); copy it to another machine and import here to overwrite",
    ),
    ("set.backup.export", "导出", "Export"),
    ("set.backup.import", "导入并覆盖", "Import and overwrite"),
    ("set.backup.armed", "确认导入", "Confirm import"),
    ("toast.settings_export_ok", "设置已导出：{p}", "Settings exported: {p}"),
    ("toast.settings_export_fail", "导出失败：{e}", "Export failed: {e}"),
    (
        "toast.settings_import_ok",
        "设置已导入并应用（聚合类配置在返回首屏后生效）",
        "Settings imported and applied (aggregation-affecting options apply after returning to the home screen)",
    ),
    ("toast.settings_import_fail", "导入失败：{e}", "Import failed: {e}"),
    // ── 设置页 · 搜索引擎 ──
    ("set.search.name", "搜索引擎", "Search engines"),
    (
        "set.search.desc",
        "配置「网络搜索」分组展示的引擎；更改将在返回首屏后生效",
        "Configure the engines in the \"Web search\" group; changes apply after returning to the main screen",
    ),
    ("set.search.delete", "删除", "Delete"),
    ("set.search.none", "未启用任何引擎（「网络搜索」分组为空）", "No engines enabled (the \"Web search\" group is empty)"),
    ("set.search.add_engine", "添加引擎", "Add engine"),
    ("set.search.presets_done", "预设引擎已全部启用", "All preset engines are enabled"),
    ("set.search.pick", "选择预设引擎…", "Pick a preset engine…"),
    ("set.search.add", "添加", "Add"),
    (
        "set.search.url_hint",
        "自定义引擎 URL（名称自动取域名）https://example.com/search?q={q}",
        "Custom engine URL (name taken from the domain) https://example.com/search?q={q}",
    ),
    ("set.search.err_exists", "已存在同名引擎「{name}」", "An engine named \"{name}\" already exists"),
    (
        "set.search.err_url",
        "URL 须以 http(s):// 开头且包含 {q} 占位符",
        "URL must start with http(s):// and contain a {q} placeholder",
    ),
    // ── 设置页 · 搜索行为开关（2026-09-12）──
    // （「优先搜索文件」开关同日加入、同日撤销：自动进页劫持常规搜索，
    // 用户反馈后移除——当时保留 `f ` 前缀直达；该前缀亦已于 2026-09-19 移除，现由 `Ctrl+F` 一键直达承担。）
    ("set.search.apps.name", "搜索应用", "Search apps"),
    (
        "set.search.apps.desc",
        "关闭后，本机应用不再出现在首屏与搜索结果中",
        "When off, installed apps no longer appear on the main screen or in search results",
    ),
    // ── 设置页 · Steam 游戏开关（2026-10-07）──
    ("set.search.steam.name", "Steam 游戏", "Steam games"),
    (
        "set.search.steam.desc",
        "开启后，Steam 游戏出现在首屏与搜索结果中",
        "When on, Steam games appear on the main screen and in search results",
    ),
    // ── 设置页 · 根页内联文件搜索（2026-12-03）──
    (
        "set.search.inline_files.name",
        "内联搜索文件",
        "Inline file results",
    ),
    (
        "set.search.inline_files.desc",
        "输入查询时在命令结果之后显示本地文件（最多 5 条）",
        "Show local files after command results while typing (up to 5)",
    ),
    // ── 设置页 · 文件搜索后端（2026-12-07）──
    (
        "set.search.everything.name",
        "Everything 搜索",
        "Everything search",
    ),
    (
        "set.search.everything.desc",
        "开启后优先使用 Everything，关闭后使用内置索引",
        "Prefer Everything when on; use the built-in index when off",
    ),
    (
        "inline.more_files",
        "查看更多文件结果",
        "See all file results",
    ),
    (
        "inline.more_files_desc",
        "在文件搜索页查看完整结果（Ctrl+F）",
        "Open the file search page for all results (Ctrl+F)",
    ),
    (
        "inline.search_failed",
        "文件搜索没有响应",
        "File search didn't respond",
    ),
    (
        "inline.search_failed_desc",
        "按 Enter 重试，或按 Ctrl+F 打开文件搜索页",
        "Press Enter to retry, or Ctrl+F for the file search page",
    ),
    ("section.files", "文件", "Files"),
    // ── 设置页 · 索引范围（2026-12-08）──
    // 四档 = 内置索引扫哪里；Everything 可用时范围不影响结果（只在回落时生效）。
    ("set.search.index.name", "索引范围", "Index scope"),
    (
        "set.search.index.desc",
        "内置索引在 Everything 不可用时使用；全盘档跳过系统目录，受 3 万条全局上限，可能只覆盖部分目录。",
        "Used when Everything is unavailable; the all-drives option skips system folders and shares a 30,000-entry global cap, so coverage may be partial.",
    ),
    (
        "set.search.index.scope.default",
        "默认（桌面 / 文档 / 下载）",
        "Default (Desktop / Documents / Downloads)",
    ),
    (
        "set.search.index.scope.home",
        "用户目录",
        "User profile",
    ),
    (
        "set.search.index.scope.all_fixed",
        "所有本地固定盘",
        "All local fixed drives",
    ),
    (
        "set.search.index.scope.custom",
        "自定义目录",
        "Custom folders",
    ),
    (
        "set.search.index.roots_hint",
        "例如 C:\\Work; D:\\Projects",
        "e.g. C:\\Work; D:\\Projects",
    ),
    (
        "set.search.index.roots_note",
        "不存在 / 非目录 / 不可读的目录会被忽略；全部无效时回落默认。",
        "Missing, non-folder or unreadable folders are ignored; if none are usable, the default scope is used.",
    ),
    ("set.search.index.apply", "应用", "Apply"),
    (
        "set.search.index.pending",
        "点击应用后生效",
        "Apply to take effect",
    ),
    (
        "set.search.index.roots_err.empty",
        "请输入至少一个目录",
        "Enter at least one folder",
    ),
    (
        "set.search.index.roots_err.not_absolute",
        "仅支持绝对路径，例如 C:\\Work",
        "Use absolute paths, e.g. C:\\Work",
    ),
    (
        "set.search.index.roots_err.unc",
        "不支持网络路径",
        "Network paths are not supported",
    ),
    (
        "set.search.index.roots_err.too_many",
        "最多 16 个目录",
        "Up to 16 folders",
    ),
    // ── 设置页 · 扩展管理 ──
    ("set.ext.name", "扩展管理", "Extensions"),
    (
        "set.ext.desc",
        "停用的扩展不再出现在面板中；更改在返回首屏后生效",
        "Disabled extensions no longer appear in the panel; changes apply after returning to the main screen",
    ),
    (
        "set.ext.empty",
        "未发现扩展（检查 extensions.d 清单目录）",
        "No extensions found (check the extensions.d manifest directory)",
    ),
    ("set.ext.retry", "重试", "Retry"),
    // ── 设置页 · 扩展信任（S-05，2026-09-24）──
    // 来源三分：内置（宿主进程内）/ 随包 sidecar / 用户安装（%APPDATA%）。
    ("set.ext.origin.builtin", "内置", "Built-in"),
    ("set.ext.origin.sidecar", "随包", "Bundled"),
    ("set.ext.origin.user", "用户安装", "User-installed"),
    ("set.ext.trust.pending", "待批准", "Pending approval"),
    ("set.ext.trust.blocked", "已阻止", "Blocked"),
    ("set.ext.allow", "允许", "Allow"),
    ("set.ext.block", "阻止", "Block"),
    (
        "set.ext.pending_summary",
        "有 {n} 个扩展待批准（在你允许前不会被加载）",
        "{n} extension(s) awaiting approval (not loaded until you allow them)",
    ),
    (
        "set.ext.shadow_warn",
        "与随包扩展同 id，但来自用户目录（会顶掉随包版本）",
        "Same id as a bundled extension, but installed in the user directory",
    ),
    // R-12：随包 sidecar 同版篡改嫌疑（哈希与首跑钉扎不符、宿主版本未变）
    (
        "set.ext.tamper_warn",
        "随包扩展文件与首次记录不符（宿主版本未变），疑似被替换，已暂停该扩展",
        "Bundled extension files no longer match their first-run record (host version unchanged); possibly replaced — paused",
    ),
    // O14/F12 批次三：发行方签名校验失败（.sig 解析/验签/双哈希任一失败）
    (
        "set.ext.sig_warn",
        "发行方签名校验失败（清单或程序可能与签名时不一致），已暂停该扩展",
        "Publisher signature check failed (manifest or binary may differ from what was signed) — paused",
    ),
    (
        "set.ext.ledger_corrupt",
        "信任台账（trust.json）损坏或版本不识别，已按「全部待批准」处理",
        "Trust ledger (trust.json) is corrupt or has an unknown version; treated as empty",
    ),
    (
        "set.ext.builtin_note",
        "内置扩展（宿主进程内运行，无子进程）",
        "Built-in (runs inside the host process, no subprocess)",
    ),
    ("set.ext.exe_path", "可执行文件：{p}", "Executable: {p}"),
    // 面板页脚待批准提示：**只在无选中项时**占用左块空位——页脚是严格单行的几何
    // 契约（D35），不新增行、不改高度。
    (
        "footer.ext_pending",
        "有 {n} 个扩展待批准 → 设置 › 扩展",
        "{n} extension(s) pending → Settings › Extensions",
    ),
    ("toast.ext_allowed", "已允许 {id}", "Allowed {id}"),
    (
        "toast.ext_pending",
        "有 {n} 个扩展待批准，可在「设置 › 扩展」中允许",
        "{n} extension(s) awaiting approval — allow them in Settings › Extensions",
    ),
    ("toast.ext_blocked", "已阻止 {id}", "Blocked {id}"),
    (
        "toast.ext_trust_fail",
        "信任台账写入失败：{e}",
        "Failed to write trust ledger: {e}",
    ),
    // 宿主自有 sidecar 的显示名（清单 `name` 无 i18n 字段；内置名取自 dd-ext 规格
    // 自述，见 `aggregator::apply_owned_names`）。
    ("ext.name.filesearch", "文件搜索", "File Search"),
    // R-20：清单解析失败警告行（扩展卡顶部，只读不可 Retry；{path} = 清单
    // 路径、{reason} = dd-host 校验失败原因摘要——原因文本为宿主侧 zh 口径）
    (
        "set.ext.skipped_warn",
        "清单加载失败：{path}——{reason}",
        "Manifest failed to load: {path} — {reason}",
    ),
    // ── 托盘（10C.2；菜单每次右键即席创建，经 TRAY_LANG 原子量取语言）──
    // R-19：组合名尾缀由 show_menu 动态拼接（跟随当前热键设置），键内不再内嵌。
    ("tray.toggle", "显示/隐藏面板", "Show/Hide panel"),
    ("tray.settings", "设置", "Settings"),
    ("tray.exit", "退出", "Exit"),
];

/// 查文案表。`lang` 应传**已解析**的具体语言（`Lang::FollowSystem` 按 ZhCn
/// 兜底——调用方应传 `PaletteApp::lang_effective` 解析值）；key 不存在原样
/// 返回 key（开发期兜底，`i18n_table_complete` 单测保证不发生）。
pub(crate) fn t(lang: Lang, key: &'static str) -> &'static str {
    let Some((_, zh, en)) = I18N.iter().find(|(k, _, _)| *k == key) else {
        return key;
    };
    match lang {
        Lang::ZhCn | Lang::FollowSystem => zh,
        Lang::EnUs => en,
    }
}

/// ueli 式搜索栏（设计稿 01 界面 + 05 note）：46px 高、圆角 6、`input` 底色、
/// 1px `border-strong` 描边 + 底部 2px（聚焦时换 `accent` 下划线）、左侧 search
/// glyph 前缀（text-2 15px）、placeholder 用 `text-3`、输入 16px。
///
/// **实现要点**：先 `allocate_exact_size` 锁 46px 高度（`Frame::show` + `set_min_height`
/// 在 egui 0.36 + `TextEdit::desired_width(INFINITY)` 组合下会把 searchbar 撑成
/// 「列表剩余高度」——实拍 350px+、list 区被压成空。改成手工绘 fill/stroke/accent，
/// child Ui 用 `Layout::left_to_right(Align::Center)` 强制 46px 内容区）。
///
/// 返回 TextEdit 的 [`egui::Response`]（焦点请求/输入事件由调用方处理——
/// `want_focus` 唤起聚焦机制不变）。组件色一律经 [`theme::Palette`] 取，不写裸色值。
/// 嵌套页搜索框 placeholder（设计稿 §07.1「页标题」行：不占独立行，
/// 放入搜索框 placeholder）。空标题回落「筛选命令…」。
pub(crate) fn nested_search_placeholder(lang: Lang, page_title: &str) -> String {
    if page_title.is_empty() {
        t(lang, "ph.filter").to_string()
    } else {
        t(lang, "ph.filter_in").replace("{title}", page_title)
    }
}

/// 页脚上下文动作文本（设计稿 §6.3，批次 4.1）。
///
/// 动词由 `CommandRef` 决定：`Page` → 进入类；`Invoke` → 执行类。
/// 宾语由 `ext_id` 决定——GUI 层硬编码映射表（去 `com.ddrun.` 前缀后匹配，
/// 与 [`aggregator`] 的类别映射同口径）；第三方/未知扩展回退「执行」。
/// 协议层零改动（C9/C13：`CommandItem` 无 kind，映射仅在本层）。
/// 文案经 i18n 表按 `lang` 取（v4.13 D38）。
pub(crate) fn footer_action_text(lang: Lang, item: &PanelItem) -> String {
    if matches!(item.command, CommandRef::Page { .. }) {
        return t(lang, "footer.enter").to_string();
    }
    let short = item
        .ext_id
        .strip_prefix("com.ddrun.")
        .unwrap_or(&item.ext_id);
    let key = match short {
        "apps" => "footer.open_apps",
        "filesearch" => "footer.open_file",
        "system" => "footer.open_settings",
        "shell" => "footer.run_command",
        "websearch" => "footer.open_web",
        "bookmarks" => "footer.open_web",
        "calc" => "footer.calc",
        _ => "footer.invoke",
    };
    t(lang, key).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::item_with;

    // ── 批次 4.1：页脚上下文动作映射（C7，§6.3 映射表） ────────────

    // ── C 组批次 C1：嵌套页统一顶行（§07.1，验收 A1） ──────────────

    #[test]
    fn nested_placeholder_uses_page_title() {
        assert_eq!(
            nested_search_placeholder(Lang::ZhCn, "应用列表"),
            "在「应用列表」中筛选…",
            "页标题进 placeholder（D2：不占独立行）"
        );
        assert_eq!(
            nested_search_placeholder(Lang::ZhCn, ""),
            "筛选命令…",
            "空标题回落通用文案"
        );
        // 英文：模板占位符替换 + 词序独立成句
        assert_eq!(
            nested_search_placeholder(Lang::EnUs, "Apps"),
            "Filter in \"Apps\"…"
        );
    }

    #[test]
    fn footer_action_maps_supported_extensions() {
        let cases = [
            ("com.ddrun.apps", "打开应用"),
            ("com.ddrun.filesearch", "打开文件"),
            ("com.ddrun.calc", "计算"),
            ("com.ddrun.websearch", "打开网页"),
            ("com.ddrun.shell", "运行命令"),
        ];
        for (ext, expected) in cases {
            let item = item_with(ext, CommandRef::Invoke);
            assert_eq!(
                footer_action_text(Lang::ZhCn, &item),
                expected,
                "{ext} 动作映射"
            );
        }
        // 英文口径抽查处方 + 第三方回退
        assert_eq!(
            footer_action_text(Lang::EnUs, &item_with("com.ddrun.apps", CommandRef::Invoke)),
            "Open app"
        );
    }

    #[test]
    fn footer_action_falls_back_for_third_party_and_empty() {
        // 第三方未命中 → 执行；无 ext_id（如宿主兜底项之外的场合）→ 执行
        let third = item_with("com.acme.thing", CommandRef::Invoke);
        assert_eq!(footer_action_text(Lang::ZhCn, &third), "执行");
        let empty = item_with("", CommandRef::Invoke);
        assert_eq!(footer_action_text(Lang::ZhCn, &empty), "执行");
    }

    #[test]
    fn footer_action_page_commands_become_enter_verb() {
        // CommandRef::Page 优先于 ext_id 映射：任何来源的页命令都是「进入」
        let page = item_with(
            "com.ddrun.apps",
            CommandRef::Page {
                page_id: "sub".to_string(),
            },
        );
        assert_eq!(footer_action_text(Lang::ZhCn, &page), "进入");
        let page_unknown = item_with(
            "com.acme.thing",
            CommandRef::Page {
                page_id: "p".to_string(),
            },
        );
        assert_eq!(footer_action_text(Lang::ZhCn, &page_unknown), "进入");
    }

    #[test]
    fn default_action_glyph_follows_command_ref_and_ext() {
        // 进入页 = FolderOpen；打开类 = OpenFile；执行类 = Play
        let page = item_with(
            "com.ddrun.apps",
            CommandRef::Page {
                page_id: "sub".to_string(),
            },
        );
        assert_eq!(default_action_glyph(&page), CTX_GLYPH_FOLDER);
        let app = item_with("com.ddrun.apps", CommandRef::Invoke);
        assert_eq!(default_action_glyph(&app), CTX_GLYPH_OPEN);
        let calc = item_with("com.ddrun.calc", CommandRef::Invoke);
        assert_eq!(default_action_glyph(&calc), CTX_GLYPH_PLAY);
    }

    #[test]
    fn path_like_recognizes_drive_and_unc_only() {
        // 形态判断：盘符（大小写 / 正反斜杠）、UNC、引号包裹；其余形态不命中
        assert_eq!(
            path_like(r"C:\WINDOWS\system32\AgentService.exe").as_deref(),
            Some(r"C:\WINDOWS\system32\AgentService.exe")
        );
        assert_eq!(
            path_like(r#"  "d:/tools/7z.exe"  "#).as_deref(),
            Some(r#"d:/tools/7z.exe"#)
        );
        assert_eq!(
            path_like(r"\\server\share\app.exe").as_deref(),
            Some(r"\\server\share\app.exe")
        );
        assert_eq!(path_like("快捷方式"), None, "中文文案不是路径");
        assert_eq!(path_like("在浏览器中搜索"), None, "提示文案不是路径");
        assert_eq!(path_like(r"tools\7z.exe"), None, "相对路径不命中");
        assert_eq!(path_like("C:"), None, "裸盘符不命中");
    }

    #[test]
    fn url_like_recognizes_http_s_only() {
        assert_eq!(
            url_like("https://example.com/search?q=dd").as_deref(),
            Some("https://example.com/search?q=dd")
        );
        assert!(url_like("http://localhost:8080").is_some());
        assert_eq!(url_like("ftp://example.com"), None, "非 http(s) 不命中");
        assert_eq!(url_like("example.com"), None, "裸域名不命中");
    }

    // ── i18n 文案表（v4.13 D38，批次 B） ───────────────────────────

    #[test]
    fn i18n_table_complete_both_langs() {
        // 完整性（D38 H5 单测锚）：每个 key 两列非空、key 全表唯一。
        for (i, (k, zh, en)) in I18N.iter().enumerate() {
            assert!(!k.is_empty(), "第 {i} 行 key 为空");
            assert!(!zh.is_empty(), "{k} 缺 zh 文案");
            assert!(!en.is_empty(), "{k} 缺 en 文案");
            assert!(!I18N[..i].iter().any(|(k2, _, _)| k2 == k), "key 重复：{k}");
        }
    }

    /// R-18：热键改绑两条 toast 必须走 i18n（原为全 UI 仅有的两处硬编码中文
    /// 绕过 `t()`）。zh/en 均在表内且非空 + 语义锚定（文案允许超集扩展，关键
    /// 短语不得漂移——回归判据「zh 语义不变」）。
    #[test]
    fn r18_hotkey_toasts_localized() {
        for key in ["toast.hotkey_updated", "toast.hotkey_failed"] {
            assert!(!t(Lang::ZhCn, key).is_empty(), "{key} zh 不得为空");
            assert!(!t(Lang::EnUs, key).is_empty(), "{key} en 不得为空");
        }
        assert!(
            t(Lang::ZhCn, "toast.hotkey_updated").contains("全局热键已更新"),
            "更新成功 toast 语义锚定"
        );
        assert!(
            t(Lang::ZhCn, "toast.hotkey_failed").contains("已恢复原热键"),
            "失败回滚 toast 语义锚定"
        );
        assert!(
            t(Lang::EnUs, "toast.hotkey_updated").contains("Global hotkey updated"),
            "en 更新成功 toast 锚定"
        );
        assert!(
            t(Lang::EnUs, "toast.hotkey_failed").contains("the previous hotkey was restored"),
            "en 失败回滚 toast 锚定"
        );
    }

    #[test]
    fn t_resolves_zh_en_and_falls_back() {
        assert_eq!(t(Lang::ZhCn, "lang.follow_system"), "跟随系统");
        assert_eq!(t(Lang::EnUs, "lang.follow_system"), "Use system setting");
        // 语言自称选项两语言同值（恒原文）。
        assert_eq!(t(Lang::EnUs, "lang.zh_cn"), "简体中文");
        assert_eq!(t(Lang::ZhCn, "lang.en_us"), "English");
        // FollowSystem 未解析时兜底 zh（调用方应传 lang_effective 解析值）。
        assert_eq!(t(Lang::FollowSystem, "lang.follow_system"), "跟随系统");
        // 未知 key 原样返回（开发期兜底，表完整性单测保证正常路径不发生）。
        assert_eq!(t(Lang::EnUs, "no.such.key"), "no.such.key");
    }

    /// T3（2026-12-20）：中文文案规范守卫（表驱动，全表生效，只防回归）。
    /// 规则口径（方案 §4 T3）：
    /// 1. zh-CN 值中汉字与 ASCII 字母/数字不得直接相邻（中文与拉丁/数字之间
    ///    留半角空格；全角标点如「、」「：」紧贴拉丁不在此列——标点本就无空格），
    ///    判前先剔除 `{name}` 占位符（否则「扩展 {id} 已…」类句子会误报）；
    /// 2. 任一文案不得出现 ASCII `...`（省略号统一用 `…`）；
    /// 3. 不得出现连续两个半角空格——对原始串判，不可在剔除占位符后判
    ///    （剔除后占位符两侧空格会相邻，造成假阳性）；
    /// 4. 全角圆括号 `（` `）` 必须成对。
    #[test]
    fn i18n_copy_follows_chinese_typography_rules() {
        // 只判汉字（CJK 统一表意文字）：全角标点（、：，。）与拉丁紧贴是正确
        // 中文排版（如「通透、GPU 开销」），不纳入相邻禁则。
        fn is_cjk(c: char) -> bool {
            matches!(c as u32, 0x4E00..=0x9FFF)
        }
        // 剔除 `{name}` 占位符（`{` 到最近的 `}` 整段删掉，含花括号）。
        fn strip_placeholders(s: &str) -> String {
            let mut out = String::with_capacity(s.len());
            let mut in_ph = false;
            for c in s.chars() {
                match c {
                    '{' if !in_ph => in_ph = true,
                    '}' if in_ph => in_ph = false,
                    _ if !in_ph => out.push(c),
                    _ => {}
                }
            }
            out
        }
        for (key, zh, en) in I18N {
            // 规则 1（仅 zh 列，先剔占位符再判相邻）。
            let stripped = strip_placeholders(zh);
            let chars: Vec<char> = stripped.chars().collect();
            for w in chars.windows(2) {
                let bad = (is_cjk(w[0]) && w[1].is_ascii_alphanumeric())
                    || (w[0].is_ascii_alphanumeric() && is_cjk(w[1]));
                assert!(
                    !bad,
                    "T3 规则 1：{key} 的 zh 文案出现 CJK 与 ASCII 字母/数字直接相邻：{zh}"
                );
            }
            // 规则 2/3/4（两列都判）。
            for (lang, text) in [("zh", *zh), ("en", *en)] {
                assert!(
                    !text.contains("..."),
                    "T3 规则 2：{key} 的 {lang} 文案含 ASCII \"...\"（省略号请用 …）：{text}"
                );
                assert!(
                    !text.contains("  "),
                    "T3 规则 3：{key} 的 {lang} 文案含连续两个半角空格：{text}"
                );
                let mut depth: i32 = 0;
                for c in text.chars() {
                    match c {
                        '（' => depth += 1,
                        '）' => depth -= 1,
                        _ => {}
                    }
                    assert!(
                        depth >= 0,
                        "T3 规则 4：{key} 的 {lang} 文案出现无配对的「）」：{text}"
                    );
                }
                assert_eq!(
                    depth, 0,
                    "T3 规则 4：{key} 的 {lang} 文案全角圆括号未成对：{text}"
                );
            }
        }
    }
}
