# 更新日志（Changelog）

本文件记录 dd-run 的版本变更。

## [Unreleased]

- **即时按压反馈（2026-12-31）**：① 列表行按压反馈：`RowFills` 新增 `pressed` 档——回退 / HC 实色 `row_pressed`，玻璃材质按材质分档生成黑色按压 scrim（暗云母 α44 / 暗亚克力 α24 / 亮云母 α32 / 亮亚克力 α18）；按压判定要求主键按下且 `press_origin` 落在行矩形内，从行内按下拖出后 hover 不成立即不显示按压；鼠标悬停接管的选中行同样显示按压填充（accent 竖条保留）；新增纯函数 `press_origin_in_rect` 并补四态单测。② 右键菜单项按下：hover 且指针在项上保持按下时填充由 `row_hover` 切 `row_pressed`，淡出期间不显示。③ 设置开关按下：按下态轨道向黑混 10% 压暗一档（保持原 alpha，不使用会降低透明度的 `gamma_multiply`），HC 跳过压暗。④ 不透明度滑杆拇指：hover / 按下 / 拖动中拇指半径 10 → 11，其余保持 10；轨道、已选段、changed/released 语义、键盘步进与焦点环不变。协议 / 清单 / 设置契约与零新增依赖不变；金图预期零 diff。
- **速查页行右列、热键对话框与设置标题观感修复（2026-12-31）**：① 速查页（`?`）宿主虚拟条目（id `help:` 前缀）不再回落类别标签：右列改显双语说明副标题，图标槽仅占位对齐、不画占位 glyph / 空方框，且不加 `help` 标签；新增纯函数 `is_help_item` 并补单测。② 热键捕获对话框禁用态保存按钮：文字色改用 `SurfacePalette.disabled_text`，并补 `border-strong` 描边（次级形态）；修复保存按钮描边参数与启用态反置的缺陷，保存 / 重置 / 取消行为不变。③ 设置页 L2 小节标题由 `text2` 提亮为 `text`，字号、字重与渐隐线不变。协议 / 清单 / 设置契约与零新增依赖不变。金图预期变化：`help_page.png`、`settings_general.png`、`settings_general_light.png`、`settings_appearance.png`、`settings_appearance_light.png`、`settings_search.png`。
- **根页分组标题对齐行标题列并提亮（2026-12-31）**：根页结果列表分组标题左缘按密度档对齐到结果行标题列（标准 62px / 紧凑 58px / 宽松 66px；缩进 = 图标格 + 图标间距 − 圆点宽 6），非 HC 文字色由 `text3` 提亮为 `text2`；HC 保持无圆点与原 10px 左缩进，字号、字重、上下留白不变。`draw_list_group_header` 增加密度指标参数，新增纯函数 `group_header_label_gap` 并补三档缩进单测；协议 / 清单 / 设置契约与零新增依赖不变。金图按 CI 正典更新 `help_page.png`、`n16_window_category.png`、`n19_invalid_direct_marker.png`（后两张含根页分组标题，差异仅在分组标题区域）。
- **QA 整改批（2026-12-31）**：按 2026-12-31 多智能体全功能/UI QA 报告逐项处置。① 最小化窗口激活恢复加固（`crates/dd-ext/src/builtins/windows.rs`）：恢复调用后改为有界轮询复核（20×10ms = 200ms，首轮未就绪时补发一次 `SW_SHOWNORMAL`），枚举后变不可见的窗口也先尝试恢复；预算耗尽仍回滚原焦点与最小化态，失败文案不变；`WindowActivationOps` 增加 `sleep_ms` 以便注入延迟恢复用例。② 应用屏蔽名单（`crates/dd-gui/src/app/keys/settings_actions.rs`、`app/aggregate_job.rs`）：移除片段改大小写不敏感（与追加去重同口径）；`ext_settings → set_configured_blocklist` 抽取纯函数 `apps_blocklist_from_settings` 并补宿主映射单测。③ 热键捕获对话框改单层 `Foreground` 模态（`ui/settings_view/hotkey_dialog.rs`）：对齐 egui 官方 `Modal` 结构（同一 Area 内先铺全屏遮罩、再画面板 scope），修复命令槽下拉 `Popup` 被夹在 Tooltip 面板与 Foreground 遮罩之间导致点选项关闭对话框的问题；视觉、文案、按钮态与遮罩外点取消语义不变。④ 文件搜索目录行类别标签（`aggregator/items.rs`、`text.rs`）：`filesearch` 带 `dir` 标签的行改标 `cat.dir`（目录 / Folder），不再与文件共用「文件」。⑤ 测试隔离（`app/invoke.rs`、`app/mod.rs`、`app/keys/settings_actions.rs`）：`#[cfg(test)]` 下查询历史不落盘、设置不写 `config.json`、重聚合不向真实缓存抽图标，避免 `cargo test` 污染真实 `%APPDATA%\dd-run`。回归：`builtins::windows::tests::{delayed_restore_is_polled_and_keeps_target_restored,restore_retries_once_then_times_out_and_rolls_back,hidden_non_iconic_target_attempts_restore_before_failing}`、`app::aggregate_job::tests::apps_blocklist_from_settings_maps_only_apps_blocklist`、`app::keys::settings_actions::apps_blocklist_tests::remove_blocklist_fragment_is_case_insensitive`、`aggregator::tests::directory_file_search_rows_use_folder_category_label`、`snapshot_tests::hotkey_dialog_command_slot_dropdown_click_keeps_dialog_open`、`app::invoke::tests::inline_more_row_confirm_opens_file_search_page_with_query`。文档：`docs/search.md` v1.8 分层说明通道超时（Everything IPC / `es.exe` 各约 1.2 秒）与宿主 `get_items` 整体等待 2 秒；`tools/agent-context.mjs` 跳过已忽略的 `qa-*` 验收档案目录（非产品文档）。协议/清单/设置契约与零新增依赖不变。
- **内联文件结果复用为文件页首屏 + 兜底入口去重（2026-12-24，A1+A2）**：① 文件页首屏复用（`crates/dd-gui/src/app/inline_files.rs`、`app/page.rs`）：根页内联 `get_items` 落地时把扩展返回的**完整**结果（未裁剪、含目录行与 `tags`/`more_commands`）缓存在 `InlineFileState::seed`；经「查看更多文件结果」/ 兜底入口 / `Ctrl+F` / 顶层入口进入文件搜索页且进页查询与缓存查询一致、无在途（聚合 / 页请求 / 内联请求 / `inflight`）、未熔断、客户端仍在保活池内时，直接用该副本落地首屏（`set_passthrough`、`is_loading=false`、保留页内 query、`empty` 按空判断），不发起二次 `get_items`——避免「带 seed 进页 + 后台重拉」在 `inflight` 占位期间把首屏 `Enter` 判成「扩展忙」toast 并丢弃；pid 仍指向同一 warm 进程可立即打开，页内再输入走既有 200ms 去抖重拉；查询不一致 / 空查询 / 无缓存 / 客户端不在池内等回退原拉取路径（含 `deferred_page`）。缓存随查询变化、离根页、失败重试、重新显示、聚合重启、进程驱逐/崩溃清空；`is_loading` 的占位结果不缓存；seeded 进页不记 E2E「输入→首屏」样本。② 兜底入口去重（`app/fallback_flow.rs`、`state.rs`）：根页已有内联文件行时渲染兜底集剔除文件搜索兜底入口 `files.search.query`（与「查看更多文件结果」同动作、同屏即重复行），无文件行时保留，其他扩展兜底项与顺序不变；`set_fallback` 由「下标夹紧」改为「按身份恢复选中、身份不在才夹紧」，避免删行使停在后面兜底行上的高亮跳回首行。回归：`app::page::tests::file_page_seeded_from_inline_cache_without_second_fetch`、`app::page::tests::file_page_falls_back_to_fetch_when_seed_mismatch_or_client_gone`、`app::inline_files::tests::page_seed_cleared_by_reset_and_retry`、`app::inline_files::tests::page_seed_skipped_for_loading_placeholder_and_keeps_full_items`、`state::tests::set_fallback_keeps_selected_identity_when_rows_removed`、`app::fallback_flow::tests::sync_fallback_drops_file_search_entry_when_inline_rows_present`；`dd-gui --lib` 573 项全绿。文档 `docs/search.md` §2（v1.7）、`docs/search-file.md` §1（v3.26）同步。零新增依赖、零协议/设置改动。
- **搜索文件时回车打开选中的文件（2026-12-24 真机反馈「搜索文件时回车应该是打开选中的文件」）**：根页输入文件名（如「补丁」）无命令命中时，2026-12-14 起兜底入口「在文件中搜索 …」排在列首、内联文件行接在其后，首行默认选中恒为兜底项——`Enter` 实际执行的是跳文件结果页，而不是打开看到的第一条文件（`usage.json` / `history.json` 可佐证：回车记的是 `files.search.query`）；且内联文件先到、兜底模板后到时，兜底项插到列首还会用下标 0 悄悄顶掉原本选中的首行文件。修复（`crates/dd-gui/src/state.rs`）：兜底模式可见序改为「内联文件行 + 兜底项」（兜底入口仍保留在列、不被顶掉；常规有命中时的同榜混排不变）；`set_inline_items` 在兜底模式、文件结果**首次到达**且选中仍是默认首行（下标 0、用户没挪过）时把选中落到首行（= 首条文件），不走按身份恢复；用户挪到其他行（含兜底行）后再刷新文件结果仍按身份保持选中。兜底模板晚于文件到达时（`set_fallback` 走 `clamp_selection`）选中留在首行文件。回归：`state::tests::inline_files_with_fallback_rows_lead_and_enter_opens_file`、`state::tests::late_fallback_templates_keep_selection_on_first_inline_file`；`dd-gui --lib` 567 项全绿。文档 `docs/search.md` §2、`docs/search-file.md` §1（v3.26）同步。零新增依赖、零协议/设置改动。
- **搜索框底边有输入停呼吸满宽、失焦蓝条保留**：在 0.4.6 聚焦中心展开 + 余弦呼吸基础上调整 `ui/searchbar_underline.rs`：仅在「聚焦且输入为空」时推进余弦呼吸并预约重绘；一旦有输入立即停止呼吸、相位归零并满宽常显（清空输入恢复呼吸时从满宽平滑起振）；失焦不再向中心收回或淡出，2px 品牌蓝底边保持满宽不消失（展开中途失焦也会补全到满宽后停住），聚焦光晕独立为仅聚焦时显示、失焦不残留；关闭动效 / 减少动画与 HC 的静态路径同样底边恒满宽。零 token 数值 / 协议 / 设置 / 依赖改动，补充输入停呼吸、失焦保留与恢复呼吸单测，并按 CI WARP 正典流程仅回写因模态框抢焦点而新增底边的 `confirm_critical` 金图。
- **代码审计批 B：清理 embedded 内嵌物化等死代码（2026-12-30）**：按 2026-12-29 代码审计方案删除零调用方遗留代码，行为零变化、协议/清单/设置/依赖零改动。① 删除 `crates/dd-gui` 内嵌物化模块 `embedded.rs`（`has_embedded()` / `materialize()` 全仓无调用）、`build.rs` 的 `EMBED_EXES` / `EMBEDDED` 生成段与 `assets/embed/` 占位目录，`.gitignore` 移除内嵌 exe 规则；② 删除 `crates/dd-gui/src/fallback.rs` 的死常量 `FALLBACK_TIMEOUT`（生效超时由 `dd_host::process::TIMEOUT_FALLBACK_COMMANDS` 决定）；③ 删除 `dd-protocol` 未被调用的辅助函数 `messages::page_ref`；④ 删除失效截图脚本 `tools/screenshot/capture.py`（写死旧进程名 / 旧环境变量 / 旧路径）。文档同步：README 中英、`implementation.md`、`manifest-schema.md`、`search-file.md` 现状叙述；`tools/package.sh` 移除内嵌目录清理步。
- **移除无消费者的内置薄壳 bin 并同步注释（2026-12-30，批 C）**：① P2-3：删除 `crates/dd-ext/src/bin/` 下 `apps.rs` / `calc.rs` / `websearch.rs` / `shell.rs` 四个薄壳入口与对应 `[[bin]]` 段（保留 `dd-ext-system`，`retired-builtins` feature 门控；`dd_ext::run` 运行时入口保留给 retired 回归与自建进程模式扩展）；`tools/package.sh` 去掉单独 `-p dd-ext` 构建步（宿主构建经依赖自动编译 `dd-ext` lib），README 中英一键出包行与功能总览的 bin 引用同步清理。② P2-6：逐处同步过时注释（内置扩展数量与平台口径、CI 测试构建开关说明与归档取证链接），仅改注释、零逻辑改动。协议 / 清单 / 设置契约与超时常量数值不变，零新增第三方依赖、`Cargo.lock` 不动。

- **热键捕获按组合键无反应（2026-12-24 真机反馈「无法设置热键：Alt+S」，0.4.6 仍复现、2026-12-27 复核留档）**：LL 钩子捕获期钩子吞掉全部按键，winit/egui 收不到输入事件、没有其它重绘源（egui 按需帧）；捕获事件此前只投递进 mpsc，`handle_hotkey_capture` 只在 UI 帧里轮询 → 按下 Alt+S 后对话框不刷新（仍显示提示、保存禁用），用户以为设置失败（日志：打开捕获后直到取消无任何注册命令）。修复：① `platform/capture_hook.rs` 捕获发送端改为 `CaptureSink { session, tx, ctx }`，`send_capture_event` 每次投递（Ready/Failed/Combo/Cancel）后 `ctx.request_repaint()` 主动唤醒 UI（与 `hotkey.rs` 热键线程同口径），`start` / `start_hotkey_capture` / `start_command_hotkey_capture` / `begin_capture` 透传 `egui::Context`；② `handle_hotkey_capture` 捕获期内 `request_repaint_after(CAPTURE_TIMEOUT - elapsed)`，让 30s 兜底超时真正到点唤醒（此前不按任何键时超时永不检查，LL 钩子会一直吞全系统键盘）。回归 `capture_event_wakes_egui_repaint`；零新增依赖、零协议/设置改动。**2026-12-27 真机复核（同一问题第二次）**：修复装上后真机反馈「录入快捷键页面单按只识别 Ctrl/Shift/Alt，按组合键无反应」——Windows 11 25H2 前台本进程时按键可能不经本进程 LL 钩子（注入键确定绕过；钩子吞键时 GetAsyncKeyState 也读不到修饰键、预览不会亮，而真机能看见修饰键亮，证明钩子未回调），键仍经窗口输入层以 egui `Event::Key` 到达，原 `handle_hotkey_capture` 在 `capture_rx.is_some()` 时无条件 `return` 把这类事件丢弃。修复：钩子事件与 egui 窗口输入层双路径并存——钩子有事件的帧优先处理并返回，钩子无事件的帧继续走 egui 事件路径（候选记录与裸 Esc 取消同口径）；钩子送达时已吞键、egui 收不到 Key，两条路径不会重复命中。回归 `hook_active_but_egui_combo_still_captured` / `hook_event_takes_priority_over_egui_same_frame` / `hook_active_but_egui_bare_escape_cancels`。
- **示例扩展同步 Windows close 后快速退出（2026-12-30）**：`crates/dd-ext-sample/src/main.rs` 在 `close` 响应写出并 flush、读循环退出后，与 `dd-ext::run` 同口径在 Windows 上经裸 FFI（`kernel32` 的 `GetCurrentProcess` / `TerminateProcess`，退出码 0）直接结束进程，避开高载下 CRT/DLL 卸载清理偶发拖过协议 §6.6 的 1 s 退出窗口（宿主判 `ForceKilled`）；非 Windows 仍走正常返回路径。零新增 crate 依赖、`Cargo.toml`/`Cargo.lock` 不改；`TIMEOUT_CLOSE_EXIT` 等协议常量与断言不变。

- **in-process 超时按协议分方法映射（2026-12-30，invoke 与子进程 TIMEOUT_INVOKE 10s 口径对齐）**：`dd-gui` 的 `ExtClient::InProcess` 不再用统一 5s 超时，改为经唯一纯函数 `inprocess_timeout(method, timeout_override)` 按方法映射 `dd_host::process` 既有常量——`initialize` 5s / `top_level_commands` 5s（内置 apps 冷枚举留余量，≥ 协议默认建议值 3s）/ `fallback_commands` 2s / `get_command` 5s / `get_items` 统一 2s / `invoke` 10s；未知方法回落 5s。根因：内置 Shell 无头执行自带 3s `EXEC_TIMEOUT_MS` 自限，正常路径到点即 `child.kill()` + `child.wait()` 并返回；此前 in-process `invoke` 统一 5s 阈值短于子进程口径 `TIMEOUT_INVOKE` 10s，自限以外的收尾（kill 后等待子进程退出、读线程 join 等）若越过 5s 会被宿主判超时，in-process 对象随之滞留 → 整会话 Failed；现与第三方/子进程扩展 10s 口径一致。`InProcess` 测试注入字段由 `timeout` / `get_items_timeout` 收为 `timeout_override: Option<Duration>`（生产恒 `None`）；`open_builtin` 不再按 filesearch id 分支 `get_items` 超时（通知桥安装保留）。协议/清单/设置契约与 `TIMEOUT_*` 常量数值零改动，零新增依赖、`Cargo.lock` 不变。

## [0.4.6] - 2026-12-27

> **状态：已发布**（tag `v0.4.6`，2026-12-27；release run `52053597061`）。版本 0.4.6。Windows 包先由维护者在本机 `bash tools/package.sh` 重出（本地 `dd-run-0.4.6.exe` **10,613,760 B**、便携包 **4,711,085 B**）并在真实桌面对打包产物与覆盖安装后的 `G:\Program Files\dd-run\dd-run-0.4.6.exe` 验证——搜索框聚焦底边两轮中心展开/呼吸 OVERALL PASS、搜索正常、六个内置扩展 warm；随后经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`（三平台构建与 verify + draft + publish 全 success，Release 非 draft / 非 prerelease）：CI `dd-run-0.4.6.exe` **10,611,200 B**（zip 内文件）、`dd-run-0.4.6-portable.zip` **4,710,109 B**（`e5b0b1aec251…`）、Linux x86_64 tar.gz **6,456,144 B**（`d5c708ea6a87…`）、macOS aarch64 tar.gz **3,928,901 B**（`3ac1e1d953d6…`）；Release 资产口径（4 项：两平台 tar.gz + portable zip + SHA256SUMS）与 v0.4.5 一致。

- **搜索框聚焦底边中心展开与呼吸动效（2026-12-27）**：启动面板搜索框获得焦点时，2px 品牌蓝底边（`accent_stroke`）不再从左侧淡入，改为每次获得焦点都从中心对称展开到满宽（0.16s cubic-out；失焦中途重新聚焦也先归零重播）；保持聚焦时以 2.4s 周期在满宽与 32% 宽之间做余弦呼吸；失焦时向中心收回并淡出，光晕与底边共用同一包络且不随呼吸脉冲。动效状态收口到新模块 `ui/searchbar_underline.rs`（egui temp data 存线性包络与相位），仅在聚焦或收回过渡且窗口处于前台时按约 60fps 预约重绘，收回归零即停；关闭界面动效 / 系统减少动画或高对比度（HC）时直出满宽静态条，不呼吸、不预约重绘，HC 保持原圆角实条绘制。新增 token `SEARCHBAR_FOCUS_ENV` / `SEARCHBAR_BREATH_PERIOD` / `SEARCHBAR_BREATH_MIN` 与状态推进、呼吸比例单测；零协议 / 设置项 / 依赖改动。
- **搜索排序优化（2026-12-26，[方案 v1.1（归档）](docs/archive/search-ranking-plan-2026-12-26.md)）**：按方案在宿主 `dd-gui` 与内置文件搜索落地，零协议/清单/设置/依赖改动。① **稳定使用身份键**：`usage.rs` 新增 `ranking_key`（借用零分配）/`ranking_identity`——应用 `app:{标题}`、文件（`com.ddrun.filesearch` 的 `files.open.*` 且副标题非空）`file:{完整路径}`、其余 `ext_id␟id`；窗口切换器、最近文件、`inlinefiles:*` 提示行返回 `None` 不参与；`pin_key_for` 复用 app 分支行为不变；激活记录改为 `record_usage_for_item`，`usage.json` 保持 version 1 兼容。② **有界使用加成**：`UsageScores` 改为按落盘键分族的预计算快照 `UsageRanking`（`freq = 8·ln(1+count)`、近 7 天 `+5`、`raw_boost = round(freq+近因)`；搜索态 `boost = min(24, raw)`，空查询不封顶；`last_ts > now` 不计近因）；搜索态把加成饱和加在 nucleo 低 32 位（不跨标题/附属层级，内联地板行不加成），标题与输入精确相等（忽略大小写/首尾空白，ASCII 快路径零分配）且属标题层时提到 level 2（恒先于其他命中，不依赖 usage 是否启用）；空查询置顶组（头）与最近文件组（尾）经 `set_root_spans` 注入为受保护区间、不参与排序，仅中段按 `(raw_boost desc, count desc)` 稳定排序，既有 apps/Steam/首屏视图过滤不变。③ **确定性来源序**：`rebuild_root_from_arrived` 在 `flatten` 前按 `canonical_ext_order` 排序到达集（内建按 `builtin_specs()` 注册序、第三方按 manifest id 字典序、`unknown` 最后），扩展内部顺序不变。④ **文件搜索评分**：新增 `score_needle` 仅 Everything 通道剥离 `[a-z]+:` 语法 token（盘符路径与 URL 豁免；纯语法剥离为空则全员 0 分保持 Everything 原始序，本地索引仍传原 query）；`norm`/`score` 去截顶与 clamp（`norm(name)×1.0 + norm(path)×0.3 + 近 7 天 0.1`）；Everything 与本地索引共用 `sort_scored`：`(score desc, is_dir desc, 输入序)`。⑤ 测试与 bench：`usage`/`state`/`aggregator`/`aggregate_job`/`app::usage`/filesearch 补身份键、加成数值与近因边界、精确标题、不跨层、封顶只在搜索态、受保护区间、地板行、来源序到达无关、`score_needle`/不截顶/排序比较器等回归；`hot_paths` 新增带 usage 的 `set_query_2000_with_usage`。文档：`search-file.md`（v3.25，§2.4/§11.5）、`search.md` §3/§6、`docs/INDEX.md` 同步，方案归档。
- **列表行键盘焦点环改为品牌蓝单环（2026-12-26）**：结果列表选中行的键盘焦点环由黑白双色环改为内缩 1px 的 2px 品牌蓝单环（`accent_stroke`，亮 `#0F6CBD` / 暗 `#479EF5`），与选中行左侧蓝条同色；高对比度模式仍回退原高对比双色环，设置页/对话框/菜单焦点环不变。
- **设置页顶栏收紧（2026-12-26）**：顶栏高度由 72px 调整为 64px，40px 标题行上下各留 12px，减少顶部留白并使设置页内容更紧凑；返回按钮、蓝条、标题与版本徽标规格不变，高对比度及暗/亮四页同步适配，对应更新设置页金图与效果页。
- **设置页与启动面板配色优化（2026-12-25，[方案 v3.2](docs/archive/settings-palette-plan-2026-12-25.md)）**：按 P0 → P1 → P2 落地。① P0：新增派生层 `theme::SurfacePalette::of(dark)`（Brand Wash 选中 / 悬停、顶栏起色、聚焦光晕、控件底与描边、版本 chip 轻染、栏目色相与类别 chip；HC 逐项回退现行 `Palette` 值并关闭装饰性新元素）；设置页字阶 L1 卡题 16/22、L2 小标题 12/16 `text2` 无图标 + 渐隐线、L3 行名 14/20 常规、描述 12/18；28×28 彩色徽章统一卡头（外观紫 / 常规蓝 / 搜索青 / 扩展橙；玻璃卡未预乘叠色）；顶栏 72px 渐变 + 标题蓝条 + 导航 wash 选中 / 悬停；卡片静态描边与几何 hover 描边；版本 chip 轻染（`draw_ext_chip` 不动）；未选控件底 / 描边 / 禁用与辅助文本按 §8 更新；新增 i18n 词条（`set.shape.name/.desc`、`set.search.content.*`、`set.search.file.*`、6 个常规分区名，`set.backdrop.name` 改「窗口材质」并清理未引用旧键）。② P1：外观页拆出「窗口圆角与边框」卡、材质 5 组与背景图 4 组小标题改 L2；常规页重排为 6 分区（启动 / 按键 / 扩展 / 工具 / 数据 / 关于，诊断并入关于区，分区间距 24）；搜索页「搜索行为」→「搜索内容」卡、Everything 并入「文件搜索」卡（索引范围改 L2，下拉保持可用不置灰）、搜索历史补青徽章卡头；扩展页橙徽章 + 屏蔽名单 L2。③ P2：启动面板搜索框聚焦叠 `glow` 外环、底线两端 20px 渐隐、glyph 聚焦或有输入着 `accent_stroke`；选中行改 wash（`row_fills` 玻璃档改 `row_sel_glass`，hover 保持中性分档）；匹配高亮统一 `row_sel_highlight`；页脚 1px 品牌渐变顶边 + Enter 实心主键帽；分组前缀 6px 品牌蓝圆点；行右列类别轻色 chip（`cat_chip_*` / `cat_fg`）。HC 下按 §7 回退清单不绘制装饰元素（根页金图与 main 同机逐像素一致）；新增亮色设置页金图场景 `settings_appearance_light` / `settings_general_light`。零新增依赖、零协议 / 设置项语义改动；`dd-gui` 单测 573 项全绿、clippy 零告警。验收补齐（2026-12-25）：新增设置页卡头 / L2 源码守卫单测（24 个卡片调用点全部挂统一卡头、L2 无 glyph），对比度与派生确定性断言按 §12 对齐（`text2` 对卡面、主键帽白字、`disabled_text` 对面板 / 卡面 ≥3.0、`ctl_fill` / `ctl_stroke` / `row_sel_glass` / 徽章底 / 类别 chip 配方），并在真机走查暗 / 亮 × 无材质 / 云母 / 云母 Alt / 亚克力 8 组合与设置四页、启动面板根页。
- **再次核对设置页（2026-12-26）**：复走查亮/暗四页后补漏。① 常规「按键与交互」卡四行补回 40px 缩进（Esc 行 + 退格/单击/动效三行）；「当前组合」「添加引擎」行名改回 `text` 主文字色并统一 14/20 行高；导入/导出路径行补 40px 缩进。② 外观「恢复默认外观」改用统一 L1 卡头 + 独立 40px 操作行 + 32px 危险次级按钮（`fluent_button_danger_strong`，红字不填充），文案补上实际会重置的「背景图」；背景图卡路径/错误行补 40px 缩进，不透明度与着色强度改用效果页滑杆行栅格（40 缩进 + 14/20 名称 + 12/18 描述 + 220px 滑杆区）；材质滑杆区同步为 12px 间距 + 36px 百分比栏。③ 扩展页台账损坏/清单跳过/空态与高对比度待批准行统一 40px 缩进。④ 设置四栏目使用独立滚动 ID，长页底部切栏不再沿用上一栏滚动偏移而落到页中段。⑤ 精简材质不透明度描述并清理无引用的 `set.corner.desc`。零新增依赖、零协议/设置项语义改动；亮暗真机走查与单测、quality 门禁通过，对应更新设置页金图。
- **对齐方案效果页细节（续，2026-12-26）**：按方案 v3.2 与效果页逐项复核设置四页。① 外观页：主题 radio-card 副标题改用中文 i18n（随 Windows 实时切换 / 明亮浅色界面 / 深色界面）；窗口材质卡移除标题下两条冗余静态说明，「着色 / 强度 / 不透明度 / 自定义颜色」改为效果页行栅格（左缩进 40 + 14/20 行名 + 12/18 描述，右列固定 220px 滑杆区；新增 `draw_slider_setting_row`，禁用态走 `disabled_text` 且不响应，强度行始终显示、仅自定义档可用）；窗口圆角与边框卡去掉圆角说明，边框说明移至 pills 下方作为 helper。② 常规页：「打开面板时显示」由复选框改为行 + 下拉（首屏显示内容：默认功能 / 显示所有应用）；全局热键按钮顺序改为 [更改][恢复默认]。③ 搜索页：文件搜索「索引范围」补回 L3 行名。④ 扩展页：待批准汇总改提示盒（左缩进 40、`wash_soft_on_panel` 底 + 1px 描边 + 信息 glyph，HC 保持原纯文本）。⑤ 设置页顶栏标题距竖条 12→10px。零新增依赖、零协议/设置项语义改动；真机走查亮/暗四页与下拉、主题切换、自定义强度滑杆均正常，对应更新设置页金图。移除已无调用者的 `draw_checkbox`。
- **对齐方案效果页细节（2026-12-25）**：设置页顶栏 72px 品牌渐变与 1px 品牌线改为满幅贴窗口边缘（不再被中央面板 12/8px 内边距裁成内缩块），左栏贴左缘、内容区按效果页边距排布（内容宽 +24px），移除设置页底部说明页脚（左上返回键与 Esc 仍可用），内容区底部留白 18px；「窗口材质」「窗口圆角与边框」两张卡徽章分别改用层叠 / 形状图标（原共用铅笔图标）。对应更新设置页金图。

- **计算器顶层项标题中文化（2026-12-26 真机反馈）**：`dd-ext` 内置计算器 `calc.eval` 的 `title` 原硬编码 `"Calculator"`，中文界面「计算」分组下仍显示英文；改为 `tr("计算器", "Calculator")`，英文界面保持 `Calculator` 不变。`dd-ext` 集成测试 `i18n_set_lang` 补中文/英文两种生效语言下顶层标题断言。协议/设置/依赖零改动。
- **关闭背景图设置并隐藏设置项（2026-12-25）**：`settings.rs` 新增总开关 `BACKGROUND_IMAGE_ENABLED = false` 与 `Settings::active_background_image_path()`。① 设置页「外观」栏不再渲染「背景图」卡（`draw_background_image_card` 隐藏，材质卡 / 密度卡 / 恢复默认外观照旧）；② 运行期统一经 `active_background_image_path()` 读取背景图——`draw_panel_backdrop`、`refresh_backdrop`（互斥判定）、材质卡置灰判定与外观指纹全部忽略历史配置里已保存的 `background_image_path`，材质链路按 `backdrop` 正常生效；③ 设置字段 / 解析 / 导出导入 / 单测保留（配置里的背景图值原样保真），开关改回 `true` 即恢复。协议 / 依赖零改动。
- **根页「内联搜索文件」默认展示 10 条（2026-12-25，原 5 条）**：`dd-gui` 的 `INLINE_RESULT_LIMIT` 5 → 10，根页输入查询后文件名下最多展示 10 条文件预览（「查看更多文件结果」不计入）；同步更新设置页开关描述（中英「最多 10 条 / up to 10」）、`docs/search.md`、`docs/search-file.md`、README 中英与单测夹具（13 条输入截断为 10 + 查看更多）。协议 / 设置项 / 依赖零改动。

- **重构 — 文件搜索并入 dd-run 内置 in-process 扩展（2026-12-25，随包 sidecar 退役）**：`dd-ext-search` sidecar（`com.ddrun.filesearch`）迁入 `dd-ext::builtins::filesearch`（`search/` 与 `search_index/` 子模块按原职责保留），Windows 的 `builtin_specs()` / `dd_host::builtin::BUILTINS` 以 `#[cfg(windows)]` 追加第 6 个内置扩展（模块本体保持全平台编译与单测）；协议 v1.0 零改动。宿主接线：① 运行期配置（Everything 开关 + 索引范围/排除等 `DD_EXT_CFG_*`）改经扩展侧内存覆盖表下发（`apply_host_config` 相同配置幂等、变化时重置状态机并预热），保留进程环境变量兜底给 `dd-run-cli --conformance` 与独立运行；取消 `entry.env` 的 `DDRUN_LANG`/`DDRUN_DISABLE_EVERYTHING` 注入（`dd-gui` 注入点统一走 `aggregator::apply_filesearch_host_config`）。② 通知桥：filesearch 自持宿主通知出口（后台图标/索引状态变化）写入调用方按扩展 id 分键的有界队列（相邻合并、超容丢旧），`InProcessExtension`/`ExtClient::poll_notifications` 排空；不再使用 `dd-ext` 全局 `NOTIFIER`，避免与既有通知器测试锁并发冲突。③ `ExtClient::open_builtin` 增加 `get_items` 超时覆盖：文件搜索沿用 2000ms（其余内置 5s）。④ `inline_files` 复热路径改走 `pool.inproc_specs` 的 in-process 规格重建（不再向已不存在的子进程清单注入语言）。⑤ 空闲回收跳过 in-process 客户端（避免无谓清空根页文件行与反复重建索引客户端）。⑥ 扫描层对历史随包 id `com.ddrun.filesearch` 的非内置残留清单静默跳过（不产生错误跳过/设置页警告行），`merge_builtins` 去重保留；保留 `owned_sidecar_name_key` / `is_first_party_id` / i18n key `ext.name.filesearch` 作历史兼容。清理：删除 `crates/dd-ext-search` 与 `examples/extensions.d/com.ddrun.filesearch.json`、`crates/dd-dev` 与 `cargo dev` 别名；`tools/package.sh` / `portable_zip.ps1` / `release.yml` 改为单 exe（单成员便携 zip、去掉随包 sidecar 归集与扩展签名门禁，第三方扩展签名工具保留）；`tools/cli-integration.mjs` 直接以 `--conformance --ext-id com.ddrun.filesearch` 走内置；退役 `tools/search_acceptance.py` 及 `search-acceptance` 套件（性能口径保留 `dd-ext --lib perf_` ignored 测试），重生成 `docs/testing.md`；`win-preflight.ps1` 去掉 sidecar 硬性要求；`glyph_coverage_check` / `arch-guard` / 包清单测试同步。文档（README 中英、`manifest-schema`、`extensions`、`search-file`、`implementation`、`user-feature-importance-overview`、`cmdpal-platform-agnostic-design`、`CONTRIBUTING`）同步更新，方案与核对记录归档 [`docs/archive/filesearch-inprocess-2026-12-25.md`](docs/archive/filesearch-inprocess-2026-12-25.md)。零新增外部依赖（`Cargo.lock` 仅移除 `dd-ext-search` 包条目）。

- **代码结构梳理收尾（2026-12-24，0-A 全仓内联测试清零）**：把上一轮遗漏的 79 个顶层内联 `#[cfg(test)] mod <name> { … }` 全部外迁为同级测试文件（`foo.rs` → `foo/<name>.rs`，文件内只留 `#[cfg(test)] mod <name>;`；crate 根 `lib.rs`/`main.rs` 与 `mod.rs` 落到同目录 `<name>.rs`），覆盖 `dd-gui` 68 块 / 64 文件、`dd-host` 6 块、`dd-protocol` 3 块、`dd-run-cli` 2 块；`dd-ext` 的 6 处 `mod sys` 内 `include!("…/tests_*.rs")` 包装保持不变。测试函数零改动（`#[test]` 总数 1136、`#[ignore]` 32，搬移前后一致）；`dd-host/src/manifest/tests.rs` 中 5 处跨行原始字符串内容按原样保留；`platform/single_instance` 子进程自调用用的测试名 `platform::single_instance::tests::p1_15_child_acquire` 模块路径不变。至此全仓单元测试均按 `CONTRIBUTING.md`「单测摆放」约定落在同级测试文件，生产文件内不再有内联测试体。
- **代码结构梳理收尾（2026-12-24，0-A/0-C/P2-1 遗留项）**：① 0-A 补齐：`dd-ext` 全部内联 `#[cfg(test)] mod tests { … }` 外迁为同级 `tests.rs`（`lib.rs` → `src/tests.rs`；`file_url`/`i18n`/`png`/`shell_icon`/`win_launch`/`builtins/{calc,websearch,windows}` 各建同名子目录 `tests.rs`；`builtins/mod.rs` → `builtins/tests.rs`；`builtins/apps/{windows,unix}.rs` 经 `#[path]` 挂到 `apps/{windows,unix}/tests.rs`；`bookmarks`/`shell`/`system` 按平台分臂命名 `tests_windows.rs` / `tests_unix.rs`，并在各自的 `#[cfg] mod sys` 内以 `mod tests { include!("…/tests_*.rs"); }` 引入（`include!` 相对调用文件，rustfmt 可按同路径解析））；`win_launch` 测试里的 `include_str!` 相对路径同步为 `../builtins/...`。纯搬移、测试用例零改动，`dd-ext --lib` 默认 160 项 / `--features retired-builtins` 177 项全绿；`CONTRIBUTING.md` 补记「单元测试放同级 `tests.rs`」约定。② 0-C 补齐：`main.rs` 的 `init_process` / `build_viewport` / `apply_startup_settings` / `spawn_redraw_watchdog` / `create_app` 迁入 `dd-gui/src/app/startup.rs`，`main.rs` 只剩进程入口 `main()`（约 50 行）。③ P2-1 补齐：`platform/capture_hook.rs` 测试里的 `!proc_addr.is_none()` 改 `proc_addr.is_some()`，消掉 `rust-toolchain.toml` 钉住的 1.95.0 工具链下 `clippy::nonminimal_bool` 报错（CI 1.98 不受影响）。④ 旧路径注释：`platform/shell.rs`、`ui/fluent.rs`、`ui/row.rs` 中对 `dd-ext/src/bin/search.rs` 的引用改为 `dd-ext-search/src/search/{invoke,icons,items}.rs`。行为、协议、依赖零改动。
- **代码结构梳理实施（续，2026-12-24，0-D 停用扩展隔离）**：`dd-ext/Cargo.toml` 新增 `[features] retired-builtins = []`；`builtins/mod.rs` 的 `bookmarks` / `system` 模块声明加 `#[cfg(feature = "retired-builtins")]`，`[[bin]] dd-ext-system` 加 `required-features = ["retired-builtins"]`；`bookmarks::spec()` / `system::spec()` 断言测试拆为同 feature 门控的 `retired_builtin_specs_keep_expected_ids`。默认构建/测试不再编译停用扩展与 `dd-ext-system`，活动 `builtin_specs()` 仍为 Apps/Calc/WebSearch/Shell/Windows 5 项；CI 三平台统一增跑 `cargo test -p dd-ext --features retired-builtins --no-fail-fast` 保住保留代码回归覆盖。零新依赖、零活动扩展行为改动；默认与 feature 两种构建测试及 `quality` 门禁全绿。
- **代码结构梳理实施（续，2026-12-24，1-B `file://` URL 编解码收敛）**：把原先跨 crate 镜像的 `file://` 编解码规则收敛到新模块 `dd-ext/src/file_url.rs`：`path_to_file_url`（含 UNC authority 与路径段百分号编码）由 `dd-ext-search` 复用，`percent_decode` 由宿主 `dd-gui/platform/paths.rs` 复用；宿主对第三方扩展的宽容候选解析（literal → 去 query/fragment → decode 兜底）保持独立。新增共享往返/编码口径/非法转义单测，宿主跨 crate 契约用例改调真实共享编码器（不再复制编码函数）；现有搜索侧 `path_to_file_url` 与宿主侧 `file_url_candidates` 用例原样保留。纯结构收敛、零行为/协议/依赖改动；三包相关测试与 `quality` 门禁全绿。
- **代码结构梳理实施（续，2026-12-24，0-E worker 样板收敛）**：新增 `dd-gui/src/app/worker.rs`，收敛常驻工作线程的通道创建、命名线程启动、线程创建失败 `log::error!` + 发送端降级 `None`（R-05 口径）与逐条请求-结果循环；`clipboard_worker` / `open_worker` / `recent_icons` 的 `spawn` / `run_worker_loop` 改为调用公共辅助，各自保留请求/结果类型、可注入执行闭包、线程名（`dd-clipboard` / `dd-open` / `dd-recent-icon`）、失败日志文案与降级语义，三个模块单测全绿。新增 `worker::tests` 两项覆盖按序回传与结果端关闭退出；`dd-gui --lib` 566 项全绿、`quality` 门禁全绿。
- **代码结构梳理实施（续，2026-12-24，1-C 第 1 步收尾：ui 层去 `PaletteApp` 字段直读）**：① 设置页 `ui/settings_view.rs` 及 5 个卡片子模块（`appearance`/`general`/`search`/`extensions`/`hotkey_dialog`）改收 `SettingsUi`（显式持有 `draft`/`view`/`window`/`hotkeys`/`pool` 引用），跨子状态与宿主副作用写入收集为 `SettingsAction`，由 `app/keys/settings_actions.rs::apply_settings_actions` 在绘制返回后按序回放；`apps_blocklist_fragments` / `refresh_extension_trust` / `open_settings` 抽为显式状态自由函数与 `PaletteApp` 方法共用，栏目切换与信任刷新仍就地完成（同帧切换不变）。② 面板 `ui/panel.rs` 改收 `PanelUi`（六个子状态引用 + `PanelAction` 队列），`app/panel_actions.rs::draw_panel_frame` 在绘制返回后按序回放（`confirm_selected` 动作在确认框绘制前执行）；`sync_inline_files` / `sync_fallback` / `go_back_focused` / `schedule_page_query_debounce` / `open_ctx_menu` 抽为显式状态自由函数与 `PaletteApp` 方法共用。③ `PaletteApp` 六个顶层字段 `overlay`/`hotkeys`/`draft`/`view`/`pool`/`window` 由 `pub(crate)` 收紧为 `pub(in crate::app)`；crate 根测试（`snapshot_tests.rs` / `doc_contract_tests.rs` / `test_support.rs`）改用新增 `#[cfg(test)]` 访问器。纯结构等价、零行为/协议/依赖改动；`dd-gui --lib` 564 项全绿、`quality` 门禁全绿。
- **代码结构梳理实施（续，2026-12-24，1-C 第一步：5 个 ui 模块显式状态迁移）**：按方案把 `ui/` 逐文件从 `&mut PaletteApp` 改为显式子状态引用：① `ui/icons.rs` 的 `resolve_icons_readonly` / `ingest_icon_writes` 改收 `&UiViewState`；② `ui/toast.rs` 改收 `(&mut OverlayState, &UiViewState, &HotkeyState)`，`OverlayState` 新增 `promote_queued_toast`（`PaletteApp` 同名方法降为 `#[cfg(test)]` 委托）；③ `ui/chrome.rs` 改收 `&mut WindowState`，`chrome_begin` 返回 `ChromeEffects`（`refresh_backdrop` / `hide`）由 `app/mod.rs` 按原顺序执行；④ `ui/confirm.rs` 改收 `(&mut OverlayState, Lang)` 并返回 `ConfirmOutcome`（`invoke` 由 app 层在绘制后分派；仅在确认框本帧真正关闭时按原顺序 `restore_focus`，无框帧不再误请求搜索框焦点），`begin_confirm_exit` 改收 `&mut OverlayState`；⑤ `ui/context_menu.rs` 改收 `&mut OverlayState` 并返回 `CtxMenuAction`（`Close` / `Reopen` / `Activate`），`close_ctx_menu_with_exit` 下沉为 `OverlayState` 方法。纯结构等价、零行为变化；`dd-gui --lib` 564 项全绿、`quality` 门禁全绿。**剩余**：`ui/panel.rs`、`ui/settings_view.rs` 及 5 个设置卡片子模块仍直读 `PaletteApp` 子状态字段（其调用大量跨子状态 `apply_*` 方法，需按动作返回模式改造），6 个顶层字段暂留 `pub(crate)`。
- **修复两处非 Windows CI 红（2026-12-24）**：① `crates/dd-gui/src/platform/fonts.rs` 拆分出的 6 个 Windows 字体加载/族序辅助函数补 `#[cfg(windows)]`——此前在 Linux/macOS 交叉构建下被 `-D warnings` 判为 `never used` 编译失败（非 Windows 走各自的系统字体发现路径，行为不变，本机 `x86_64-unknown-linux-gnu` + `-D warnings` 检查通过）。② `.github/workflows/ci.yml` 的 `perf trend` job：base 与 head 两棵 worktree 不再共用 `CARGO_TARGET_DIR`（共用时两树同名同版本 crate 会按 mtime 把 base 产物误判为 head 的新鲜产物，跨树 API 变化时 head 链接陈旧的 `dd-host` rlib 失败）；改为 base 用 `target-base`、仅把 `criterion/` 基线目录合并进 `target/criterion` 供 `bench_compare` 比对（合并前先 `rm -rf target/criterion`，防 Actions 缓存带回上一轮 head 产物）；并修复 `tools/bench_compare.mjs` 单侧缺失时 `fmt(null)` 崩溃，改为输出「缺失」与注释「不判红」一致。
- **应用枚举提速 + 内置扩展 close 立即退出，修复 `roundtrip_builtins` 偶发超时/强杀（2026-12-23）**：`crates/dd-ext/src/builtins/apps/windows.rs` 三项等价优化：① 开始菜单 `.lnk` 优先按 MS-SHLLINK 直接读取 LinkInfo 本地路径与 StringData 参数（无 COM），仅无 LinkInfo/网络路径/环境变量块等结构不支持时才回落原 `IShellLinkW` COM 实现（本地真机全部开始菜单快捷方式逐项核对结果一致）；② 开始菜单候选采集与 AppsFolder 枚举并行（工作线程独立 STA COM 单元，最终仍在主线程按原顺序做标题/exe 去重合并）；③ 递归目录按规范路径去重，跳过开始菜单「程序」Junction 对 `Programs` 的重复遍历，并在解析 `.lnk` 前短路标题黑名单与 `.url` 去重。④ `crates/dd-ext/src/lib.rs::run` 在 `close` result 写出并 flush 后 Windows 直接 `TerminateProcess(0)`，避开高载下 CRT/DLL 卸载清理偶发拖过协议 §6.6 的 1 s 退出窗口（宿主判 `ForceKilled`）。真机 debug 冷枚举约 3.2 s → 约 1.47 s（结果仍为 104 个应用），`roundtrip_builtins` 连续 10 轮全绿、`dd-ext --lib` 173 项全绿；协议常量、测试与 Cargo.lock 零改动。
- **代码结构梳理实施（续，2026-12-23，1-C 第一步部分收紧）**：`crates/dd-gui/src/app/state.rs` 中仅 `crate::app` 内访问的 79 个子状态字段由 `pub(crate)` 收紧为 `pub(in crate::app)`（覆盖六个子状态及 `HotkeyConfirm` 等辅助类型）；被 `ui/` 与 crate 根测试文件（`snapshot_tests.rs` / `doc_contract_tests.rs` / `test_support.rs`）直读的 80 个字段暂留 `pub(crate)`，待 1-C 第 1 步显式状态引用改造一并收紧。纯可见性调整、零行为变化。

- **代码结构梳理实施（第一批，2026-12-22，[方案 v1.1](docs/archive/code-structure-review-2026-12-22.md)）**：按方案落地阶段 0 与阶段 1 的 1-A/1-B。① 新建 `crates/dd-ext-search`：原 `dd-ext` 的 `bin/search.rs` 改为普通 `main.rs`，`search_index.rs` 归位为 `search_index/` 模块，`fuzzy-matcher` / `everything-ipc` 移入新 crate（`dd-ext` 不再携带搜索侧依赖；`chrono` 留在 `dd-ext`）；`package.sh` / `cli-integration` / `glyph_coverage_check` / `dd-dev` / 验收脚本同步。② `main.rs` 单实例互斥（R-26）整体外迁至 `platform/single_instance.rs`；`atomic_write*` 收敛到 `dd-host` 单一实现。③ 6 个模块的内联 `mod tests` 外迁同级 `tests.rs`。④ `Settings` 持久化 serde 化（逐字段容错、`unknown` flatten、`schema_version` 包装写入；删除手工 `known_keys`/`parse_json`/`to_json_string` 与 `recursion_limit=256`），保留字段级容错与未知字段保真回归。⑤ `IndexScope` 收敛为 `dd-ext::index_scope` 共享枚举（宿主 re-export，sidecar 用 `Option<IndexScope>` 保留 `Legacy` 语义）。行为保持等价、零新增第三方依赖、协议/清单无改动；`quality` / `core` / `cli-integration` 三关全绿。

- **代码结构梳理实施（续，2026-12-22）**：① 1-E：`dd-ext-search` 按职责拆为 `search/{paths,everything,es_fallback,icons,items,invoke}` 与 `search_index/{config,roots,index,scan,query,state,cache}` 子模块（纯搬移、glob 再导出保持原调用面，`main.rs` 仅剩薄壳与测试入口）。② 1-C 部分：`PaletteApp` 的 `hc_poll_at` / `ime_composing` 两个散字段并入 `UiViewState`。③ 1-D 续：拆分 `PaletteApp::new` 为六个子状态构造器，并拆分 `draw_general_cards` / `draw_extensions_card` / `draw_material_card` / `draw_background_image_card` / `draw_search_behavior_card` / `draw_search_engine_card`（行为与排版口径不变，`dd-gui` 564 项单测全绿）。④ P2-2：删除已被 Node 工具取代且无引用的 `docscan.py` / `gen_icon.py` / `gui_e2e_parse.py` / `icon_acceptance.py`。

- **代码结构梳理实施（续，2026-12-23）**：① 1-C 第 2 步：把 `dd-gui` 绘制与平台层 12 个文件中的 14 处 `impl PaletteApp`（`ui/{confirm,context_menu,icons,panel,settings_view,toast}.rs`、`ui/settings_view/{appearance,extensions,general,hotkey_dialog,search}.rs`、`platform/window.rs`）逐一改写为自由函数，首参显式传 `&mut PaletteApp`/`&PaletteApp`；无状态的 `cursor_work_area` / `center_on_cursor` 直接收 `ctx` 并从 `platform.rs` 导出，调用面同步更新。方法体语义、绘制顺序与交互保持不变，`dd-gui` 564 项单测（含快照/无障碍金图）全绿。② `tools/arch-guard.mjs` 规则 ①（`ui/` 与 `platform/` 禁止 `impl PaletteApp`）清零后由告警转为 error 拦截，防回归。③ 1-D 续：`app/lifecycle.rs::poll_hotkey` 拆为事件循环 + 7 个 `handle_hotkey_*` 分支辅助方法；`app/page.rs::poll_page` 拆为结果分流 + `land_page_items` / `land_page_error` / `discard_page_outcome`，行为与超时/过期/E2E 口径不变，`dd-gui` 单测全绿。④ 1-D 续：`hotkey.rs::message_loop`（Windows）拆为消息循环 + `handle_wm_hotkey` / `handle_hotkey_cmd` / `handle_hotkey_slots` / `handle_hotkey_capture_msg`；`message_loop_unix` 拆为轮询循环 + `handle_unix_rebind` / `handle_unix_slots` / `drain_unix_commands` / `drain_unix_hotkey_events`，注册/回滚/事件语义不变，Windows 与 Linux 交叉编译检查通过。⑤ 1-D 续：`ui/toast.rs::draw_toast` 抽 `draw_toast_area`（卡片、图标、正文、关闭按钮与无障碍 live region）；`ui/confirm.rs::draw_confirm_area` 抽 `draw_confirm_keycaps` / `draw_confirm_buttons`；`ui/context_menu.rs::draw_ctx_menu_body` 抽 `draw_ctx_menu_separator` / `draw_ctx_menu_entry`；`ui/panel.rs::draw_status_footer` 抽 `draw_settings_footer`（设置页页脚）。绘制顺序、文案截断、hover/焦点/点击与模态禁用口径不变，`dd-gui` 单测与三关、Linux/macOS 交叉编译检查通过。⑥ 1-D 续：`ui/settings_view/general.rs::draw_hotkey_card` 抽 `draw_hotkey_current_row`（当前组合行与按钮）；`draw_snippets_card` 抽 `draw_snippet_add_form`（添加表单）；`draw_backup_card` 抽 `draw_backup_card_header`（卡头）；`ui/settings_view.rs::draw_settings_nav` 抽 `draw_settings_nav_item`（单项交互、hover/选中过渡、指示条与图标文字）。交互、布局与点击口径不变，`dd-gui` 单测与三关、Linux/macOS 交叉编译检查通过。⑦ 1-D 续：`ui/panel.rs::draw_list` 抽 `prepare_list_frame`（色板/密度/页步长/骨架与滚动状态快照）；`ui/settings_view/widgets.rs::draw_fluent_dropdown` 抽 `draw_fluent_dropdown_item`（弹层单项绘制与点击判定）；`ui/settings_view/search.rs::draw_index_scope_card` 抽 `draw_index_scope_custom_editor`（自定义目录编辑器与提示行）；`app/ctx_menu.rs::activate_ctx_menu` 抽 `activate_ctx_menu_extension`（扩展动作防陈旧校验与回调）。交互、布局与点击口径不变，`dd-gui` 单测与三关、Linux/macOS 交叉编译检查通过。⑧ 1-D 收尾（`arch-guard` 超长函数清零，仅余 2 个超长文件）：`dd-gui/src/tray.rs::message_loop` 抽 `load_tray_icon` / `create_tray_window` / `register_tray_icon` / `run_tray_message_loop`；`dd-gui/src/main.rs::main` 抽 `init_process` / `build_viewport` / `apply_startup_settings` / `spawn_redraw_watchdog` / `create_app`；`dd-run-cli/src/main.rs::conformance_after_open` 按步骤抽 `conformance_initialize` / `conformance_top_level` / `conformance_fallback` / `conformance_get_command` / `conformance_get_items` / `conformance_invoke` / `conformance_host_requests` / `conformance_close`，`main` 抽 `parse_args` / `dispatch`；`dd-ext/src/lib.rs::serve_line` 按协议方法抽 `serve_*` 与 `invalid_params`；`dd-ext-search/src/search_index/cache.rs::load_cache_bytes_impl` 抽 `parse_cache_header` / `validate_cache_header` / `parse_cache_dirs` / `parse_cache_entries`（`cache_reject` 泛型化）；`dd-ext/src/builtins/system.rs` 两个 `commands` 分别抽系统/媒体与 macOS/Linux 分组构造；`dd-run-cli/src/scaffold.rs::main_py` 拆出 `main_py_rest`（生成物字节级比对一致）；`dd-host/src/trust.rs::assess_sidecar_with_policy` 抽 `assess_signed_sidecar` / `assess_pinned_sidecar`。行为、文案与输出口径不变，`quality` / `core` / `cli-integration` 三关全绿。

- **代码结构梳理实施（续，2026-12-23，超长文件收口 + 守卫转拦截）**：① `crates/dd-ext/src/builtins/apps.rs`（2,937 行）拆为目录模块 `builtins/apps/{mod,windows,unix}.rs`：顶层文档/`spec`/屏蔽名单通道/`exe_icon_png`/`exe_display_name`/`pick_translation` 留 `mod.rs`，原 `mod sys` 的 Windows 与 Unix 实现分别经 `#[path]` 挂到 `windows.rs` / `unix.rs`（纯搬移，函数体与单测零改动；`win_launch::tests::launch_path_does_not_use_cmd` 的源码断言同步读取三文件）。② `crates/dd-gui/src/app/mod.rs` 拆出 `app/state.rs`：六个子状态（`OverlayState` / `HotkeyState` / `SettingsDraft` / `UiViewState` / `ExtPool` / `WindowState`）与 `HotkeyConfirm` / `CaptureTarget` / `HOTKEY_CONFIRM_TIMEOUT` 迁入，`pub(crate) use state::{…}` 保持 `crate::app::*` 路径不变；`mod.rs` 由 1,697 行降至约 1,200 行（常量、自由函数、`PaletteApp` 装配与 impl 不动）。③ `tools/arch-guard.mjs` 规则 ③（生产文件 >1,500 行 / 生产函数 >120 行）清零后由告警转 error 拦截，守卫 `errors=0 warnings=0`。行为/协议/依赖零改动；`quality` / `core` / `cli-integration` 三关全绿、`dd-ext` Linux/macOS 交叉编译检查通过。

- **暗色面板边框降噪（2026-12-22 二轮真机反馈「黑色背景还是有白框」）**：上一轮把暗色外框从错用的亮色 `#d1d1d1` 改到 `border_strong` 暗值 `#666666`，但在近黑面板（实测 `#222528`）上 1px `#666666` 仍是一圈发白的轮廓（真机截图实测外框像素 `#666666`）。新增外框专用 token `Palette::window_border`：暗 `#333333`（Fluent 暗色轻描边同档，与面板底只差一档亮度，仅留极淡轮廓）、亮 `#d1d1d1`（不变）、高对比度映射 `window_text`；材质态「中性」描边 `border_color()` 改取该 token（强调色 / 关两档不变），`border_strong` 继续服务控件/卡片描边不受影响。回归测试同步改断言（暗 `#333333` / 亮 `#d1d1d1`）。零新增依赖、零协议/设置改动。
- **暗色模式面板白框修复（2026-12-22 真机反馈「暗色模式，面板有一圈白色的框」）**：材质（云母/亚克力）+ 主题「跟随系统」下，Windows 运行中由亮切暗时 egui 会按新 `system_theme` 自动换暗色 Style（面板变暗），但 `DWMWA_USE_IMMERSIVE_DARK_MODE` 与 `DWMWA_BORDER_COLOR` 是 DWM 窗口属性，此前只在首帧 `refresh_backdrop` / 设置页手动切主题 `apply_theme_pref` 时写一次——描边色停留在旧主题的亮色 `#D1D1D1`，围在暗色面板四周就是那圈白框（真机复现：暗色面板实拍 1px `#D1D1D1` 外框；`DwmSetWindowAttribute(34)` 写入 `#666666` 即恢复暗色中性描边）。修复：新增 `WindowState::dwm_dark: Option<bool>` 记录最近一次写入 DWM 的主题明暗；`refresh_backdrop` / `apply_theme_pref` / `apply_border_mode` 统一经 `apply_dwm_theme`（沉浸式暗色 + 中性/强调/关描边）并记录；`ui()` 每帧在 `sync_appearance_epoch` 后调 `sync_backdrop_theme`，比对实际 `ctx.theme()` 与记录值，变化才重写 DWM 属性（幂等；未变零调用；材质未生效不介入，由 `refresh_backdrop` 全量应用）。回归：`backdrop_theme_tests::sync_only_when_active_theme_differs_from_applied`、`neutral_border_color_follows_theme_and_off_stops_drawing`。零新增依赖、零协议/设置改动。
- **内联文件分组宿主虚拟行显示正确图标（2026-12-22 真机反馈「查看更多文件结果图标显示异常」）**：根页内联文件尾巴「查看更多文件结果」与文件搜索失败重试行此前 `icon: None`，渲染层回落 20×20 圆角空方框占位（真机截图红框处）。`inline_items_from_result` 与 `failed_item` 改为下发已在 `ui/fluent.rs` 登记的 Fluent 搜索图标（`IconKind::Glyph` `E721` → `search.png`，随主题 token tint），并补两行图标断言；协议/设置/依赖零改动。

- **宿主打开动作移出 UI 线程：最近文件 / 文件搜索打开 / 自定义直达 / 日志目录 / 管理员运行不再卡顿（2026-12-22 真机反馈「最近文件打开 txt 时会卡顿一会」+ 同类排查）**：根因是宿主在 UI 线程同步调用 `platform::open_path`（`ShellExecuteW(open)`）或 `webbrowser::open`；本机 `.txt` 默认关联 Windows 11 Store 版记事本（AppX 冷激活），实测同步 `ShellExecuteW` 冷启 454ms / 热启 182ms，期间 egui 帧循环被顶住，面板僵住直到调用返回。与 2026-12-03 应用激活修复同口径：新增宿主 `app/open_worker.rs` 常驻工作线程（单线程 `dd-open`，语义任务 `OpenTask`：`RecentFile` / `HostFileUrl` / `HostWebUrl` / `CustomPath` / `DirectPath` / `LogsDir` / `RunAsAdmin`，失败经 channel 回传原任务供 toast 归因）；`open_recent_file`、`open_url_execute`（`host/open_url` 的 `file://` 与 `http(s)`，文件搜索回车打开文件同源）、`run_custom_command` / `run_direct_item`（`custom:` / `direct:`）、`open_logs_dir`、右键「以管理员身份运行」全部改为 UI 线程只校验/分类/入队：最近文件与自定义直达入队成功即**立即收起面板**，打开失败（或线程不可用）由 `logic()` 的 `poll_open_worker` 重新唤起面板并弹既有对应错误 toast（`toast.recent_open_fail` / `toast.open_fail` / `toast.diag_dir_open_fail` / `ctx.admin_fail`，30ms 预约重绘、归零即停）。相关签名透传 `egui::Context`：`poll_host_requests` / `execute_host_request` / `dispatch_invoke` / `run_custom_command` / `open_url_execute` / `open_logs_dir`（`ui.ctx()`）。回归：`open_worker::tests`（任务后端分类、工作线程往返不阻塞调用方、spawn 闭环）、`recent_file_open_hides_panel_immediately_and_reshows_on_failure`、`recent_file_open_without_worker_reports_error_and_keeps_panel`、`similar_open_entrypoints_use_open_worker_and_optimistic_hide`。零新增依赖、零协议/设置改动。
- **最近文件过滤无文件目标的应用激活记录（2026-12-22 真机反馈红框：WorkBuddy 任务通知 `workbuddy--task-notification-sessionId=…`）**：应用被通知/自定义协议激活时，Windows 会在 `Recent` 目录落一条只记录激活 URI 的 `.lnk`（头部 `LinkFlags` 仅有 `HasLinkTargetIDList | IsUnicode | DisableKnownFolderTracking` = 0x0020_0081，没有 LinkInfo / 相对路径 / 工作目录，双击无目标）。`aggregator::items::enumerate_recent` 在名称判据（`ms-*`）之外新增结构判据 `is_recent_targetless_activation_record`：读 `.lnk` 头 24 字节（校验 `HeaderSize` 0x4C + `LinkCLSID`），`LinkFlags` 不含 `HasLinkInfo`/`HasRelativePath`/`HasWorkingDir` 任一即剔除——不限定应用名，任意通知/协议激活壳都覆盖；真实文件/文件夹必带这些位不误伤；空文件/损坏/无权限读不到头部的保守保留（交既有失效打开报错兜底）。过滤先于 `limit` 截断，真实文件补位。新增 `n11_enumerate_recent_filters_targetless_activation_records` 回归（8 条激活记录 + 真实文件/文件夹/空壳，断言只留后者且按 mtime 降序）。零新增依赖、零 COM、零协议/设置改动。
- **最近文件过滤 Windows 系统激活记录（2026-12-22 真机反馈）**：Windows 11 的 Xbox Game Bar / 照片 / 截图工具等 Store 组件每次弹提示、连接手柄或截图都会在 `Recent` 目录落一条无目标的 `ms-*.lnk`（`ms-gamingoverlay--startuptips-…`、`ms-gamebar--gamepadConnect-…`、`ms-screenclip---…`、`ms-photospareprocess-viewer`），把「最近文件」刷成一片无意义的 `ms-` 条目。`aggregator::items::enumerate_recent` 枚举期新增 `is_recent_system_activation_record`：按去扩展名后的文件名 `ms-` 前缀（ASCII 大小写不敏感）排除，`ms` 不带连字符不误伤；过滤先于 `limit` 截断，真实文件补位。新增 `n11_enumerate_recent_filters_ms_system_activation_records` 回归（12 条系统记录 + 两条真实文件，断言只留真实文件且按 mtime 降序）。协议/设置/依赖零改动。
- **Changed — UI/UX 打磨落地（2026-12-20，对标 Wox / Flow Launcher / uTools；零新增依赖、零协议/设置改动）**：① **首屏去重（U1）**：空查询分组态列表行不再在右列重复组标题的类别徽标（`draw_item_row` 新增 `show_category`，`panel.rs::draw_list` 传 `flat`；`trail_full_for` 仅类别兜底受门控，文件目录 / 窗口进程名 / 提示副标题 / 失效直达红字照旧），非空查询扁平列表照旧显示类别徽标。② **分组标题中文化（U2）**：内置 Shell 三处 `section` 由「Shell」改为 `tr("终端", "Shell")`（英文界面仍 `Shell`，`display_name` 与注册名不动）。③ **行名字重统一（T1）**：无高亮标题与高亮分支同用 `theme::semibold` 族（拉丁 400→600，中文经小字号语义族仍 regular）。④ **说明段落行高（T2）**：设置卡可换行说明段落改走新常量 `theme::DESC_LINE_H`（12/18）；滑块百分比、键帽组合、`+`、等宽路径、单行错误行保持 16。⑤ **占位文案与中文标点（T3）**：`ph.root` 改为「搜索命令，或按 Ctrl+F 搜文件」/「Search commands, or press Ctrl+F for files」，并新增表驱动守卫单测 `i18n_copy_follows_chinese_typography_rules`（CJK 与 ASCII 字母/数字不得直接相邻（先剔占位符）、禁 ASCII `...`、禁连续双空格、全角括号成对）。⑥ **过渡动效与搜索框悬停（M1/M2/M3 悬停半部/T4）**：列表行 hover/选中填充与 accent 竖条、图标按钮（齿轮 / 返回 / 清除）hover 底与 glyph 提亮、设置左栏选中填充与指示条均走 0.10s `theme::anim_bool` + `theme::mix` 过渡（关闭动效 / 减少动画时直出终态）；搜索框未聚焦悬停出 1px `border_strong` 底边；标题 0.05em 字距收口到 `theme::title_tracking`。方案与落地记录归档 [`docs/archive/ui-ux-polish-plan-2026-12-20.md`](docs/archive/ui-ux-polish-plan-2026-12-20.md)。金图已按 CI 正典重生成随 PR 入库（16 张失配差异逐张核对，仅限 U1 / T2 / T3 / M3 预期面）；真机走查清单见该文档 §6。
- **Added — 搜索框一键清除（2026-12-20，M3）**：`draw_searchbar` 新增 `clear_label` 入参（唯一调用点传 `self.tr("ui.tooltip.clear")`），有文字且不在补拉时右端出现 24×24 清除按钮（`\u{E711}`，复用 `draw_icon_button`，悬停名与 UIA 标签同源），点击清空输入并 `request_focus` 回焦搜索框；同时按尾部件宽度预算收缩 `TextEdit` 宽度（busy 16 / 有文字 28 / 空查询不变），busy 期间仅 spinner、清除按钮隐藏。新增 i18n key `ui.tooltip.clear`（「清除搜索内容」/「Clear query」）。
- **最近文件条目显示真实 Shell 图标（2026-12-19 真机反馈「最近文件图标都显示不正常」）**：`recent_file_item` 原固定 `icon: None`（N11 零 COM 口径），渲染层对空图标画 20×20 圆角方框，整组最近文件左侧都是同一个空框。新增宿主 `app/recent_icons.rs`：经 `dd_ext::shell_icon::file_type_icon_png` 按 `.lnk` 真实路径取 32×32 Shell 图标（与文件搜索同一条管线与 `path:<小写完整路径>` 缓存键，共享 `file-icons-v2` 落盘 PNG），会话/磁盘缓存命中首帧即显示、未命中交由单常驻工作线程异步抽取并由 `logic()` 每帧 `poll_recent_icons` 回填 Root 列表（在途 30ms 预约重绘、清空即停）；抽取/线程失败回落既有占位不重试，非 UTF-8 路径按失败处理。协议/设置/依赖零改动；测试构建不触真实 Shell 与真实 `%APPDATA%`（注入假抽取器 + 临时缓存目录覆盖去重派单/成功回填/失败负缓存/磁盘命中/线程不可用），并补 `set_recent_icon` 只改目标项且不动 `visible`/选中的回归。
- **Ctrl+↓ 搜索历史回填可回到空框（2026-12-16 UI 走查，P1）**：历史游标在最新项（0）时用 `saturating_sub(1)` 仍停在 0，按 Ctrl+↓ 无法清空回填。改为 `checked_sub(1)`（过最新回 `None` 空框），抽成纯函数 `history_nav_target` 并新增 `history_nav_returns_to_empty_past_newest_and_clamps_oldest` 覆盖 ↑ 更旧 / 封顶 / ↓ 更新 / 越过最新回空框。
- **热键捕获钩子恢复可用：修正卸载导出名 + 移除会假失败的 F15 自回声门禁（2026-12-16 UI 走查，P1）**：两处独立缺陷叠加导致捕获模态恒回落 egui（弹出「系统级捕获不可用」、Win 键录不进）。① 清理钩子时按不存在的 `UnhookWindowsHookExW` 动态查找，`GetProcAddress` 恒失败 → 取消捕获后钩子无法卸载；改为 user32 真实导出名 `UnhookWindowsHookEx`（仍运行时解析），新增 `unhook_export_name_resolves_in_user32` 回归。② `SetWindowsHookExW` 成功后注入 F15 做自回声验证，但 Windows 11 25H2 下当前台本进程窗口且消息循环在泵时，注入按键（`keybd_event` / `SendInput`，同进程或他进程注入）不会触发本进程 LL 钩子回调（最小复现：另一进程再装空钩子并经 `CallNextHookEx` 续链才到达），自回声把可用钩子必判失败；③ 钩子回调内原用 `GetAsyncKeyState` 读修饰键，但本钩子会吞掉修饰键按下事件且回调早于异步键态更新，实测回调内 Ctrl/Shift 恒为 false → `A` 被归类为普通键、组合永不成立；改为回调自维护修饰键位图（左右分位、安装前用异步键态初始化），新增 `held_modifier_bits_track_combo_without_async_key_state`。④ 回调会话判断不再依赖安装线程 `thread_local`（经链上其它进程钩子 `CallNextHookEx` 续链时可能在其他线程上下文进入），改读全局活动会话。真实 debug 窗口复测：打开捕获模态后经外部空钩子续链注入 Ctrl+Shift+A，模态显示 `Ctrl + Shift + A`，保存后配置 `hotkey_mods=6 / hotkey_vk=65`、日志「全局热键注册成功：Ctrl+Shift+A」。测试改为 `start_reports_ready_after_hook_install`。
- **设置备份说明与实际一致（2026-12-16 UI 走查，P2）**：常规页导出说明原写「不含热键」，实际导出含 `hotkey_mods` / `hotkey_vk` / `command_hotkeys` 字段而导入时保留本机现值。中英文说明改为「热键与命令热键导入时保留本机现值」，与既有导入语义和文档口径一致。
- **宿主内部剪贴板复制不再套用扩展 Toast（2026-12-16 UI 走查，P2）**：文本片段 Enter 复制成功曾提示「扩展 com.ddrun.host 已写入剪贴板」。`ClipboardRequest` / `ClipboardOutcome` 增加来源 `ClipboardOrigin`（`Extension` / `Host`）：片段等宿主内部复制成功提示「已复制到剪贴板」，失败用新增 `toast.copy_fail`（中英文），扩展 `host/set_clipboard` 仍保持原扩展口径与日志。
- **清空应用屏蔽名单后不再残留空扩展配置（2026-12-16 UI 走查，P3）**：删除最后一项后原实现写入 `{"com.ddrun.apps":{"blocklist":""}}`；现在空名单会删除 `blocklist` 键，并在 `com.ddrun.apps` 无其它键时移除整个扩展项（`ext_settings` 回到空对象）；新增 `clearing_blocklist_removes_empty_extension_entry` 回归。

## [0.4.5] - 2026-12-16

> **状态：已发布**（tag `v0.4.5`，2026-12-16；release run `49722166843`）。版本 0.4.4 → 0.4.5。经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`（三平台构建与 verify + draft + publish 全 success，Release 非 draft / 非 prerelease）：`dd-run-0.4.5.exe` **10,118,144 B**（v0.4.4 为 9,826,816 B，+291,328 B：`app.ico` 编进 PE 资源约 +275 KB，其余为本轮修复）/ sidecar **1,020,416 B**（与 v0.4.4 相同）、`dd-run-0.4.5-portable.zip` **4,981,786 B**（`613ded272856…`）、Linux x86_64 tar.gz **6,452,476 B**（`a2dd4e30b4b2…`）、macOS aarch64 tar.gz **3,869,316 B**（`e72cb37844d8…`）；exe 与 sidecar 为 zip 内文件，Release 资产口径（4 项：两平台 tar.gz + portable zip + SHA256SUMS）与 v0.4.4 一致。便携包内 exe 实测 PE 资源类型含 `RT_ICON`(3) / `RT_GROUP_ICON`(14)。

- **exe 终于带图标了：`build.rs` 把 `assets/app.ico` 编进 PE 资源（2026-12-15 真机反馈「打包后解压的应用不显示图标」）**：宿主的 `.ico` 此前只走「运行期字节物化 + `LoadImageW(LR_LOADFROMFILE)`」喂托盘，**PE 资源表里从来没有图标**（实测旧产物只有 `RT_MANIFEST`）——而资源管理器、任务栏固定项、桌面快捷方式、属性页取的都是资源表，所以解压出来是系统默认的白纸图标。修法不引新依赖：`crates/dd-gui/build.rs` 在生成 `embedded.rs` 之后再写一份 `1 ICON "assets/app.ico"` 的 `.rc`，调 mingw-w64 自带的 `windres -O coff` 编成 `.o`，用 `cargo:rustc-link-arg-bins` 只挂到 bin（lib/test 不受影响）；先认 `WINDRES` 环境变量、再在 `PATH` 找 `windres.exe`，非 windows-gnu 目标或缺 windres 时 `cargo:warning` 跳过——图标不成为构建的新单点。顺带订正 `tray.rs` 顶部那条「windows-gnu 无 windres」的历史记档（该前提不成立：本机 `G:\mingw64\bin\windres.exe` 与 CI 的 `choco install mingw` 都有）。验证：产物资源类型由 `24` 变为 `3, 14, 24`，`ExtractAssociatedIcon` 取到真实图标（32×32 档）；exe 体积 +约 275 KB（`app.ico` 含 16/20/24/32/48/256 全档）。

- **搜索框终于接受 UIA 的 `SetValue`（2026-12-15，无障碍/自动化真缺陷）**：Windows 的 UIA 适配层对 `TextInput` 角色一律暴露 ValuePattern，而 egui 0.36 的 `TextEdit` **只把文本与光标写进 accesskit 树、不消费 `Action::SetValue`**（对照：`Slider` / `DragValue` 在 egui 内部自带该处理，文本控件没有）——朗读器与按 ValuePattern 写值的自动化工具调用后，输入框值不变、无任何反馈，对外表现为「只读」。修法在宿主侧补一层接收：`ui::panel::apply_accesskit_set_value` 消费本帧落在搜索框上的 `SetValue` 请求并整段替换（语义 = 全选后键入），随后保持焦点、把 `TextEditState` 光标置尾（否则下一次键入会插到开头）。回归 `searchbar_consumes_accesskit_set_value`（注入 `ActionRequest` 断言整段替换；同值再来一次不算变化，避免每帧重复派发查询）。

- **自建包不再被钉扎哈希拦死：`DDRUN_TRUST_REBUILT`（2026-12-15，开发/验证开关）**：规则 3（同版篡改）无法区分「sidecar 被替换」与「自己重新打包了同一个版本」——二进制变了、版本号没变，指纹完全相同，于是每次 `bash tools/package.sh` 后第一个启动的宿主都会把随包 `dd-ext-search.exe` 判成「疑似被替换」，文件搜索整块不可用、状态栏常驻「有 1 个扩展待批准」。发布场景必须 fail-closed，故默认行为**一字不改**；新增开关（与其它 `DDRUN_*` 同口径：空串 / `0` / `false` 之外都算开启，进程内读一次）打开后规则 3 改为**重新钉扎 + WARN 日志**，且不置 `sidecar_tampered`（既知重建不是「疑似被替换」，设置页不再告警）；首钉 / 钉扎有效 / 升级重钉 / 用户 Deny 优先四条规则不变。实现走新增的 `assess_sidecar_with_policy`（可注入开关），`assess_sidecar_with_ledger` / `assess_sidecar_with_publisher` 保持严格语义（单测既有的三态断言零改动）。回归 `r12_same_version_rebuild_repins_when_allowed`：先断言默认仍 `Pending` + 告警位 + 不写台账，再断言开关打开后 `AutoTrusted`、无告警位、台账改钉新哈希。

- **重复启动改为「委托唤出面板」，不再弹模态框（2026-12-15）**：单实例保护原先命中互斥体就 `MessageBoxW` 提示「已在运行」——阻塞到用户点「确定」，期间第二个进程一直挂着；双击图标的用户看到的是一个提示框，而不是面板（还得自己再点托盘）。改为**委托唤出**：第二实例 `FindWindowW("dd-run-tray")` 找到运行中实例的托盘隐藏窗口，投一条 `WM_LBUTTONUP` 回调消息（与用户左键点托盘同一条路径 → 切换面板），随即 `exit(0)`——双击即见面板、不残留进程。托盘降级（没有隐藏窗口可投递）时才回落到原提示框。托盘类名与回调消息号改为 `pub(crate)` 常量供两边共用（`tray::TRAY_CLASS` / `tray::TRAY_MSG`）。

- **新增开发者开关 `DDRUN_STAY_VISIBLE`：面板常驻可见，供调试/自动化使用（2026-12-15）**：面板「唤起即显、失焦即藏」的标准语义与 UI 自动化天然互斥——截图、无障碍/AX 扫描、点击注入都会夺焦，面板随即被 cloak 到屏外并**停止重绘**，于是自动化里能读到旧 AX 树、能塞进文本，却发现列表一直不刷新（实测：兜底模板已拉到，但兜底行永不出现；窗口矩形量到 6×6 / −20000）。开关打开后松两处刹车：① `show()` 不挂 cloak 亮窗闸门，直接 cloak off；② `handle_focus_loss()` 直接返回，失焦不隐藏。取舍是**首帧完整性让位给可见性**（可能看到「表面未画满」的一瞬），故仅限调试/自动化、不作为发布默认；与 `DDRUN_LEGACY_HIDE` 同口径——构造期读一次，空串 / `0` / `false` 之外都算开启，生效时日志明示。回归：`stay_visible_suppresses_focus_loss_hide`、`stay_visible_skips_cloak_gate_on_show`（各含关闭开关后的对照断言）。

- **`dd-gui` 单测不再随本机「最近文件」目录翻身（2026-12-15，测试隔离；不改产品代码）**：空查询首屏会尾追 `%APPDATA%\Microsoft\Windows\Recent` 的最近文件条目（N11），而 `aggregate_job` 的流式到达 / 刷新轮用例断言的是**可见行数**（期望 3 得 5、期望 1 得 3）——Recent 目录里有 `.lnk` 的开发机必红，CI 的空目录则绿，属于「同一份代码两种结论」的假失败。修法：`test_support::make_app*` 构造后注入一份空 `recent_cache` 快照（30 s TTL 内复用），用例计数只取决于自己塞的项；条目形状与排序仍由 `aggregator` 侧用例（`enumerate_recent` / `recent_file_item`）覆盖。回归即 `cargo test -p dd-gui --lib` 在本机全绿（532 passed）。

- **根页内联文件结果不再顶掉兜底入口（2026-12-14 真机反馈：输入「测试」先显示一屏兜底项，随后整张列表被文件结果换掉一次）**：根页输入无命令命中的查询时，兜底模式的判据原只看「可见表是否非空」，而内联文件行同样进可见表并带地板分 → 文件结果一落地 `visible` 就非空 → 兜底模式退出，「在 Google 搜索 测试」「运行 测试」等入口**整段消失**、选中行也跟着跳。修法：`has_regular_match` / `is_fallback_mode` **不把内联文件行算作命中**（只数 `command_end` 之前的可见项），`filtered()` 在兜底模式下改为「兜底项 + 内联文件行」拼接输出（兜底在前、文件接后，位置下标即拼接后的可见序），选中按 `(ext_id, id)` 身份留在原兜底行；`fallback_commands` 预取闸门同步沿用该判据（文件行与兜底项同屏时兜底模板仍需就绪）。**有命令命中时行为不变**——文件行照旧与命令同榜混排竞争排序位。回归 `inline_files_keep_fallback_rows_in_place`；`docs/search.md`、`search-file.md` §1 同步口径。

- **兜底项按输入形态过滤（2026-12-14 真机反馈：输入「测试」也会列出「= 测试」「运行 测试」）**：兜底模板是静态的（与输入无关），宿主过去对任何查询都原样渲染，中文/普通词也会冒出「= …」「运行 …」——既误导（点了只会「无法计算」/「命令未找到」）又白占排序位。修法走 `tags`（协议既有字段，**零协议改动**）：扩展在模板上声明机读标签，宿主按当前查询决定是否渲染——`fallback:expr`（内置「计算」）= 仅当查询**看起来像表达式**（纯 ASCII 算式字符，且含数字或 `today`/`now`/`pi`/`e`）；`fallback:cmd`（内置「Shell」）= 仅当查询**看起来像命令**（首个词 ASCII 且含字母，`notepad 测试.txt` 仍算命令、纯中文不算）；未带这两个标签的「在 X 搜索 …」「在文件中搜索 …」恒展示，**未知标签不参与过滤**（第三方扩展行为不变）。判据是 `dd-gui::fallback` 的纯函数 `looks_like_expression` / `looks_like_command`，过滤点收在 `FallbackStore::render`（唯一渲染入口）。回归 `render_filters_templates_by_query_shape` / `query_shape_predicates_are_conservative`，并给 `builtin_fallback_commands_contract` 加标签断言（走真实扩展进程，变异验证过会红）；`protocol.md` §6.2、`extensions.md` §5.3、`search.md` v1.6、`search-file.md` §1、功能总览与 README 版本引用同步。**内置扩展有改动，需重建 `dd-ext-calc` / `dd-ext-shell`（或随宿主出包）后生效**。

- **preflight 的 mingw 探测改按 PATH 查 gcc（2026-12-14，工具链；不改产品代码）**：`tools/preflight.mjs` 原把候选目录写死成 `C:\ProgramData\mingw64\bin` 与 `C:\mingw64\bin`，本机装在 `G:\mingw64\bin`（已入用户级 `PATH`、`package.sh` 一直跑得通）却被报 `mingw64=absent`，足以让人误判"本机打不了包"。改为探测抽到 `tools/preflight-mingw.mjs` 的 `findGccDir`：先按 `PATH` 顺序找含 `gcc.exe` 的目录（容忍引号、空段、尾部反斜杠），找不到再回落上述两个历史目录；`found` 时附带命中路径，`absent` 仍只是提示、不参与退出码。回归 `tools/preflight-mingw.test.mjs` 5 条（G 盘回归 / 历史目录兜底 / PATH 优先 / 全缺不误报 / PATH 段脏格式）。

- **任务口径三项裁决（2026-12-13，维护者拍板；仅文档，未改产品代码）**：① **P2-9 销项**——维护者决定不做 winget 分发（README 与用户文档从未把 winget 列为安装渠道），`docs/未完善事项清单` 移除该任务、「决策/运维尾部」标关闭，`altrun-对照优化方案` §5.1 的 winget-pkgs PR 与实机三腿一并关闭；`tools/gen-winget-manifest.mjs` 与 Node 测试保留可用，只是不再提交流程。② **P1-9 收窄**——决定不测 Windows 10，A-33-08 承诺覆盖范围改为「Win11 × Everything 1.4/1.5 × 完整性级别 × 命名实例」；`search-file.md` §1/§5/§7.4、验收报告 §5 #6、`implementation.md` 红线复述与 walkthrough B2 同步为 Win11 口径（Win10 不否定可用，只是不作覆盖承诺）。③ **P2-2 窗口重设**——原 12-10 起算的七天窗口已不可达（样本停在 15 条 / 2 个自然日，12-12、12-13 均 0 条），按选项 A 重设为 **2026-12-13 → 12-19**，期间每日核对当日样本量，12-19 不足 7 个有样本日即按「数据不足、不启用 recency」结项。登记任务由 **12 条（P0 0 / P1 9 / P2 3）** 改为 **11 条（P0 0 / P1 9 / P2 2）**；清单 v1.84、路线图 v1.50、INDEX v1.139 同步。
- **重复计量合并（2026-12-13，维护者拍板；仅文档）**：P1-14（窗口焦点实测与失败回滚）、P1-16（带修饰键 Esc 捕获）、P1-17（多屏 DPI 与小屏 clamp）的剩余工作本就是 P1-7（UAC 拒绝 toast）、P1-11（无拦截真机）、P1-12（多屏/RDP 真机）的腿，独立占号属重复计数。三者并入父项：§1.1 删行、父项标题标「含原 P1-xx」并吸收代码状态与前置；登记任务 **11 条（P0 0 / P1 9 / P2 2）→ 8 条（P0 0 / P1 6 / P2 2）**，清单 v1.85、路线图 v1.51、INDEX v1.140 同步；顺带修复 v1.83/v1.84 版本行粘连。
- **判据降级（2026-12-13，维护者拍板；仅文档）**：① **P1-7/A19 销项**——本机实测高完整性窗口可正常激活，「提权拒绝有 toast」在常规环境不可达；判据改为「提权目标可切换；不可切换时不残留焦点/最小化副作用，toast 由注入回归覆盖」，据此销项（证据：59c5b83 debug 各腿 + 2026-11-30 UAC 激活 + 5 类失败注入回归）。② **A-33-08 提升(UIPI) 格降级**——该格价值是「回落可观测」而非「直连可达」，改为「不承诺直连、以 `es.exe` 回落承接」，不再列入待测；P1-9 余 Everything 1.5 与 1.5 命名实例两格。登记任务 **8 条（P0 0 / P1 6 / P2 2）→ 7 条（P0 0 / P1 5 / P2 2）**，真机正式计数由「平台 5 + ALTRUN 1」改为平台 5；清单 v1.86、路线图 v1.52、INDEX v1.141、search-file v3.22、验收报告 v1.10 同步。
- **关闭 5 条平台外部腿（2026-12-13，维护者拍板；仅文档）**：P1-9（A-33-08 余 Everything 1.5 / 命名实例）、P1-10（Linux/macOS 真机）、P1-11（无拦截机器）、P1-12（多屏/RDP）、P1-13（Linux 中文截图）都依赖另一台机器或另一套系统，本机无法推进，维护者决定一并关闭为「不测」、不再排期。清单 §1.1 删五行、P1 清零，§5 五条标 ⛔ 并在表尾新增「残余风险登记」把「关闭≠验证」写清：文件搜索只声明 Win11 × Everything 1.4 默认实例 × 非提升的实测结论，其余环境靠回落承接；Linux/macOS 只声明 CI 门禁通过，不声称真机可用；Ctrl+Esc 类组合、多屏/RDP、Linux 中文渲染仅由单测/几何断言覆盖。登记任务 **7 条（P0 0 / P1 5 / P2 2）→ 2 条（P0 0 / P1 0 / P2 2）**，真机/外部环境正式计数归零；README 双语去掉「真机验收进行中」、O6 改为 CI 门禁闭环；清单 v1.87、路线图 v1.53、implementation v0.1.111、INDEX v1.142、search-file v3.23、验收报告 v1.11、optimization-plan v1.18、walkthrough v1.33 同步。
- **P2-2 提前结项 + P2-13 改性质（2026-12-13，维护者拍板；仅文档）**：① **P2-2 结项**——核对发现判据结构性不可达：观测只在「根页 + 空查询 + 激活」写入，而当日真实激活（09:32 `apps.run.98`、10:37 `calc.eval.query`）均为输入查询后选中，不产生样本；样本停在 15 条 / 2 个自然日，12-12、12-13 连续 0 条，窗口首日即已注定不可达。且 `usage.json` 每条已含 `count` + `last_ts`，观测文件属重复计量（15 条、命中率 1.0 在偏样本分母下无统计意义）。结论 = **数据不足、不启用 recency**，排序维持 `count` 降序；`frecency-observations.jsonl`、环境变量开关与 `tools/frecency-observation.mjs` 保留为诊断能力（代码不删、不再计量），原 12-19 窗口与每日核对定时任务一并作废。② **P2-13 改性质**——标「待外部审批（条件触发）」，申请提交截止 **2026-12-31**（逾期未提交按「不接入、维持现状」结项），判据措辞修正为「exe 做 Authenticode 签名，zip 不单独签但内含已签 exe（与独立 exe 一致），sidecar 等其它资产不签」。登记任务 **2 条（P0 0 / P1 0 / P2 2）→ 1 条（P0 0 / P1 0 / P2 1，可执行 0 + 外部审批 1）**；清单 v1.88、路线图 v1.54、implementation v0.1.112、INDEX v1.143 同步。
- **SignPath 申请正文与提交登记就绪（2026-12-13；仅文档）**：`code-signing-evaluation` 升 v1.3，新增 §5.7——可直接粘贴的英文申请正文（项目性质 / MIT / 待签产物只含 `dd-run-<ver>.exe` / zip 与 sidecar 不签 / 公开 CI 可复现 / `v0.4.0`–`v0.4.4` 发布证据 / 私钥零落地与 RFC3161 时间戳要求），加提交登记表（截止 **2026-12-31**，逾期按「不接入、维持现状」结项）与被拒后的既定动作。P2-13 仍为唯一剩余项（待外部审批），本次不触碰发版链。

- **P2-13 结项：不提交 SignPath 申请（2026-12-13，维护者拍板；仅文档）**：实际打开 `https://signpath.org/apply` 核对必填项，**Reputation 为必填**且要求「证明项目被广泛使用或受信任」的链接证据（媒体报道 / 博客 / 包管理器收录 / 下载量）。本仓实测 0 star / 0 fork / 0 watcher，10 个 Release 累计约 89 次下载（单版本 1–40 次），无任何外部报道或包管理器收录——无真实证据可填，且不愿编造，故决定不提交，按「资格不满足」结项（不属于「申请被拒转 Azure」分支）。宿主 exe 保持未签名，扩展 `.sig` + `SHA256SUMS` + build provenance 链路不变；README 双语在「构建与打包」表新增「宿主签名」行，写明 UAC「未知发布者」与 SmartScreen 的「更多信息 → 仍要运行」绕过方式，不再把宿主签名当承诺。`code-signing-evaluation` 升 v1.4（§5.7 标结论、登记表回填三次动作与「不适用」行，正文草稿保留供日后复用），清单升 v1.89 并新增 §3.20（依据 / 代价 / 重开条件），§1.1 删最后一行后**清零：0 条执行任务登记（P0 0 / P1 0 / P2 0）**；路线图 v1.55、implementation v0.1.113、INDEX v1.144 同步；原「12-28 提交提醒」定时任务一并删除。零代码、零流程改动。

- **组词中 Ctrl+1 直接执行第一行（2026-12-13 真机实测）**：P2-4 的 N14 腿此前记为「无法进入真实 IME 组词态」，本轮在微软拼音下复现：组词中（候选窗打开、`ni'hao` preedit）按 `Ctrl+1`，面板直接执行了第一行并弹「无法计算」toast。根因是 IME 守卫只看**本帧**有无 `Event::Ime`——而按 Ctrl+1 的那一帧恰恰没有任何 Ime 事件，守卫形同虚设。修法：把组词态做成跨帧状态（`PaletteApp::ime_composing`，非空 `Preedit` 置真，`Commit` / 空 `Preedit` 置假），`Ctrl+1..9` 与 `Ctrl+Enter` 用它守卫；Enter 仍保留「同帧 Ime 事件」口径（上屏与 Enter 同帧到达，R-22 行为不变）。回归：新增 `n14_ctrl_digit_guarded_across_frames_while_ime_composing`（组词帧 → 无事件帧 Ctrl+1 不激活且不消费 → Commit 后恢复激活）；修复后用同一夹具复测，preedit 与候选窗保持、无激活、无 toast。P2-4 销项。
- **设置页标题「设置」看不清（2026-12-13 真机反馈：还是有点看不清楚）**：页标题按 Fluent subtitle1 用 20px 语义 600，但 Windows 没有雅黑 Semibold，CJK 的「600」实际落到 `msyhbd`（Bold 700）；「置」的多横在 20px/700/灰度抗锯齿下并笔（内横间隙被填实），4x 放大可见内横挤成实心。项目在 v1.24 已有「按字号分族」机制（低于阈值走 `semibold-text`：拉丁仍 600、CJK 回落 regular），当时阈值定在 16px 并注明「若后续仍嫌糊可上调」。本次把 `SEMIBOLD_CJK_MIN_PT` 上调到 **21.0**：subtitle1（20px）及以下 CJK 全部回落 regular，title2（24px）以上仍 bold。影响面为 20px 档两处——设置页标题与 `confirm.rs` 确认框标题；16px 空态标题（`states.rs` 16/600）也随之回落，这是单调阈值的必然结果（救 20px 就留不住 16px），v1.24 的「16px 以上 700 仍清晰」假设被本次复报推翻。实测同一窗口同位置截图，笔画由 2px 降为 1px、字腔打开；几何、字号、颜色、行高与字距均未动。回归：`small_semibold_keeps_cjk_regular` 的阈值断言改为 14/16/20 → `semibold-text`、24 → `semibold`（16 一点注明随阈值回落），并保留「小字号族不含 CJK bold、含 `cjk` 与 `segoe-sb`」三条族成员断言。
- **webbrowser 1.2.5 → 1.2.8（跨过 GHSA 安全下限）**：`webbrowser` ≤1.2.5 受 GHSA-j2mc 影响，升到 1.2.8（#39）；仅锁文件版本变化，代码路径零改动，文档门禁已断言不低于 1.2.6。

## [0.4.4] - 2026-12-12

> **状态：已发布**（tag `v0.4.4`，2026-12-12；release run `48938819992`）。版本 0.4.3 → 0.4.4。经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`（三平台构建与 verify + draft + publish 全 success，Release 非 draft / 非 prerelease）：`dd-run-0.4.4.exe` **9,826,816 B**（v0.4.3 为 9,817,088 B，+9,728 B 来自本轮动画键与 UWP 图标路径改动）/ sidecar **1,020,416 B**（与 v0.4.3 相同）、`dd-run-0.4.4-portable.zip` **4,962,271 B**（`9482d8484942…`）、Linux x86_64 tar.gz **6,441,804 B**（`5c59eb29e3f1…`）、macOS aarch64 tar.gz **3,866,280 B**（`f86665e969a8…`）；exe 与 sidecar 为 zip 内文件，Release 资产口径（4 项：两平台 tar.gz + portable zip + SHA256SUMS）与 v0.4.3 一致。

- **设置页滚动时开关「开合闪动」（2026-12-11 真机反馈：鼠标滚轮一滚，开关就在开/关之间抖）**：「按键与交互」卡里「单击激活」「界面动效」两枚开关在滚动时拇指反复被弹回左侧。根因是自绘控件的 0.10s 过渡 key 用了**屏幕坐标**（`ui.id().with(("switch", rect.min.x as i32, rect.min.y as i32))`）：滚动时坐标逐帧变化，而 egui 的 `AnimationManager` 对「id 已存在且目标值变了」的语义是**从当前值重新计时**，于是开态开关滑过关态开关（「退格键返回」= 关，其余三枚 = 开，同一 x 列）此前写过的像素带时就被判成「关→开」，每帧把拇指打回 `18 + 20 × dt/100ms`（16ms 帧实测恒为 21.33），肉眼即开合闪动。改为动画态只跟**控件身份** `Response::id`（egui `allocate_space` 以 `next_auto_id_salt` 递增发号，跨帧稳定、同帧互异，本来就是该 UI 内控件的唯一标识）；同批把另外三处同源坐标键也换成身份键——主题单选卡 hover、密度 pill 选中/hover、Fluent 按钮 hover（这三处只叠底色，表现为滚动时底色脉动）。顺带消掉一处无界增长：坐标键每次滚动都往 `AnimationManager` 插新条目而它没有剪枝（只有 get/insert），滚动越久表越大、且持续 `request_repaint`。核对与用例：设置页 4 张金图改动前后失败像素逐个相符（extensions 497 / appearance 527 / search 453 / general 922，均为本机既有漂移）即**静态帧零像素变化**；新增 `switch_knob_stays_put_while_scrolling`（无 GPU：真实几何两行关/开，滚动 1 / 4.1 / 12.3 px 步长走 0–130px，断言两枚拇指恒在原位——旧实现该用例在 82px 处失败于拇指 21.33）。其余动画 id（导航 hover 用 `nav_id`、浮层入场与搜索框下划线用固定串、列表行用 `item.id`）本就是身份/固定键，不受影响；跨分类切换设置页时同槽位开关若状态不同会有一次 0.10s 过渡，旧实现因位置几乎重叠同样触发，非回归。**仅源码，未出包**。
- **UWP 窗口行借影子窗口的图标（2026-12-11 真机反馈：系统设置的图标没显示）**：窗口由 `ApplicationFrameHost.exe` 承载的 UWP 应用（设置、计算器等）此前整行回落 Fluent 窗口图标——框架宿主自身是「通用宿主」图，抽出来是错的。真图标其实就在同标题的**影子窗口**里：UWP 应用的顶层窗口以 `DWMWA_CLOAKED` 形态存在，进程是真实应用（实测「设置」= `SystemSettings.exe`，图标正是齿轮）。改为在 `enumerate_windows` 里用已收集的 cloaked 行建一张「标题 → 非框架宿主 exe」表，仅当该行 exe 确为框架宿主时借图标；`enum_proc` 本来就对每个顶层窗口取过全路径，**零新增系统调用**。只按标题找任意窗口会把同名可见假窗口配进来（实测有个 `wetype_update.exe` 的窗口也叫「设置」），故限定「cloaked + 非框架宿主」。借用失败仍回落窗口图标（宁可中性、不给错图），普通窗口行为与行数/顺序/激活句柄零变化。用例：`resolved_exe_borrows_uwp_shadow_window_and_keeps_others`（命中 / 标题对不上 / 普通 exe 原样 / 无 exe）；真机探针 `window_rows_real_machine_icon_probe` 由 6/7 真图标变为 7/7。同批把这类行的**副标题**也从通用宿主进程名换成了影子的本地化显示名——取版本资源 `FileDescription`（实测 `SystemSettings.exe` → 「设置」，随系统语言变化），取不到回落文件主干名、再回落进程名；只对「exe 确为框架宿主」的行生效，其余行副标题仍是进程名。窗口行的行内**右列**也一并改成这个应用名（原先该列恒为「窗口」，与段头重复、零信息量；文件行/提示行/失效直达行的右列口径不变）。

## [0.4.3] - 2026-12-11

> **状态：已发布**（tag `v0.4.3`，2026-12-11；release run `48742959695`）。版本 0.4.2 → 0.4.3。Windows 包先由维护者在本机 `bash tools/package.sh` 重出（本地无签名密钥，`.sig` 跳过；装后宿主升级分支自动静默重钉 sidecar）并覆盖安装验证——面板 650×532、六扩展全 warm、无 Pending、自启动项同步指向新 exe；随后经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`——CI 构建 `dd-run-0.4.3.exe` **9,817,088 B** / sidecar **1,020,416 B**（本机出包 9,820,672 B / 1,026,048 B，差异为构建调用面与服务端重编译量级）、`dd-run-0.4.3-portable.zip` **4,957,883 B**（`17c5030ab080…`）、Linux x86_64 tar.gz **6,441,545 B**（`89c4ca47d557…`）、macOS aarch64 tar.gz **3,866,256 B**（`d049ee150e5b…`），Release 已发布（非 draft / 非 prerelease）。发布期 GitHub 透明日志（Sigstore tlog）间歇 500，linux / macOS 的 attest 步骤重跑一次后全部 success。

### 发布摘要（自 0.4.2 起的变更）

- **默认图标 Fluent 2 化**：列表行图标不再依赖系统 Segoe 图标字体（Win10 只有 MDL2，同码位换机器就换图），改由宿主内嵌 14 张 Fluent 2（MIT）单色 PNG 按 `text2` token tint 绘制，覆盖首屏 5 个默认码位与文件搜索回落档 12 类文件类型；未登记码位仍走原字形，右键菜单 / 设置页等宿主静态字形不在本批范围。
- **键盘导航与鼠标悬停解耦**：按 ↓/↑ 或输入改选中后，静止指针所在行不再残留 hover 填充（真机看起来像「两行同时选中」）。改由输入模态驱动——指针有活动就交还鼠标、有键盘输入就只留选中行；事件读 `i.raw.events`（`i.events` 里的事件已被 `consume_key` / `TextEdit` 消费删掉，读错源这修复在真机上完全失效），输入法只出 `Text` 也算键盘输入。
- **窗口行显示所属进程图标**：窗口切换器不再整列同一个 Windows 徽标，改用 `EnumWindows` 回调里已有的进程全路径（零新增系统调用）抽真实图标，独立缓存目录 `window-icons/` 避免与应用列表并发写同一 PNG；UWP 壳 `ApplicationFrameHost.exe`、无路径、抽取失败一律回落 Fluent 窗口图标。

### 明细（归段前 `[Unreleased]` 条目，按原序保留）

- **窗口行改用所属进程的真实图标（2026-12-11 真机反馈：整列同一个 Windows 徽标）**：窗口切换器此前对每行都发 `E7F4` glyph，豆包 / 米哈游启动器 / 设置 长得一模一样。改为取**该窗口进程的真实图标**：`EnumWindows` 回调里本来就用 `OpenProcess` + `QueryFullProcessImageNameW` 取路径（只为 `file_stem` 拿进程名），这次把全路径留在 `WindowEntry.exe` 上——**零新增系统调用**；图标复用「应用」列表同一条 Shell 管线（`SHCreateItemFromParsingName` 48px 优先、`SHGetFileInfoW` 32px 回落、掩码 alpha、零依赖 PNG），落盘到**独立**缓存目录 `window-icons/`（前缀 `win`）：聚合阶段是每扩展一个线程并行拉取（`aggregator/spawn.rs`），若与应用列表共用 `apps-icons/`，两边会对同一个 exe 并发 `store_png` 的非原子 `fs::write`，截断的 PNG 一旦被宿主读到就进负缓存、该行整个会话停在占位方框——独立目录从根上消掉这个竞态。回落矩阵：无 exe 路径 / UWP 壳 `ApplicationFrameHost.exe`（自身是通用宿主图，实测该类窗口连 `WM_GETICON` 都为空，抽出来是**错的图**）/ 非 UTF-8 路径 / Shell 失败 → Fluent 窗口图标 `E7F4`（不是占位页），即「宁可中性、不给错图」；UWP 正解（AUMID → `shell:AppsFolder\…`）与 `WM_GETICON` 兜底不在本批。宿主与协议零改动（`IconKind::Path` 链路早已在应用列表上跑熟，含暗色图标垫浅底处理），Cargo 依赖零新增。用例：`window_icon_uses_process_png_and_falls_back_to_window_glyph`（抽到 PNG → `Path`；四种失败态 → `Glyph E7F4`）、`uwp_host_detection_is_case_insensitive_on_file_name_only`（只认文件名、不误伤 `…exe.bak`）、`exe_icon_png_extracts_into_window_icon_cache`（真实 exe → 产物落在 `window-icons/` 且是合法 PNG，二次调用命中缓存返回同一路径）。实测备注：首次抽取产物是 **32×32**（聚合线程无 STA 初始化 → 48px 档回落 `SHGetFileInfoW`），24 逻辑点图标格足够；`window-icons/` 文件名里的 `-48` 是目标档位而非实际像素。门禁：`cargo test --workspace` 与 clippy / fmt / node / docscan 见发版条目。
- **键盘导航与鼠标悬停不再互相干扰（2026-12-11 真机反馈）**：用 ↓/↑/输入改选中后，静止指针所在行仍画 hover 填充，加上选中行的填充与焦点环，看起来像「两行同时选中」。列表 hover 视觉改由**输入模态**驱动：指针本帧有活动（移动/按下/滚轮）→ 交还鼠标、hover 照常；否则本帧有键盘输入（键按下**或**输入法/键盘提交了文字）→ 进入键盘主导，行**不画 hover 填充与 hover tooltip**，只留选中行；无输入则保持上一帧状态（不逐帧抖动）。判定收成纯函数 `keyboard_leads`（指针活动 > 按键 > 保持），行渲染沿用既有 `hover_enabled` 入参、`row.rs` 零改动。鼠标一动立刻恢复常驻 hover；滚轮/单击也算指针活动，不会被键盘态压住。**事件源必须读 `i.raw.events` 而不是 `i.events`**：egui 的 `consume_key` / `TextEdit` 会从 `i.events` 里**删除**已处理事件，页面键位处理跑在列表绘制之前，→ 与文字键到列表时早已看不到——按旧写法该修复在真机上是**失效**的（套件里 `keyboard_input_suppresses_hover_until_pointer_moves` 用 kittest 真事件驱动一步一断言，正是它把这个缺陷抓出来）。同理把「输入法打拼音只出 `Text`、没有 `Key`」也算键盘输入，否则打字过滤这条最常见的键盘路径不生效。用例：`keyboard_leads_gives_pointer_priority_and_holds_without_input`（指针优先于同帧按键、无输入不翻转）、`keyboard_input_suppresses_hover_until_pointer_moves`（指针进入 → hover 可用；按 → → 键盘主导；无输入保持；指针移 1px → 交还鼠标；发 `Text` → 再次键盘主导）；另加 `hover_modal_preview` 手动出图（650×560，`hover-{pointer,after-key,after-move}.png`）供肉眼核对「键盘移走后不会两行同时亮」。门禁：`dd-gui --lib` **526 passed / 0 failed / 20 ignored**、`cargo test --workspace` 0 failed、clippy `-D warnings` 零告警、fmt 干净、node `124 passed / 5 skipped`、docscan `0 broken / 63 rows / 157 paths`。
- **默认结果图标改用 Fluent 2 官方图标（2026-12-11 真机反馈：默认的查询图标太单调）**：列表行图标此前只走扩展发的 Segoe 字形码位——`计算` 是一台糊掉的计算器、`打开终端` 是一块方框、`窗口` 每一行都是同一个 Windows 四格徽标，文件搜索结果的文件类型也是一整套线条粗细不一的旧图形，观感单调且与 Fluent 2 设计语言不一致；字形还随系统图标字体版本漂移（Win10 只有 MDL2，同码位换机器就不是同一张图）。新增宿主侧默认图标表 `ui::fluent`，**17 个码位 / 14 张图**：首屏默认（`E8EF` 计算器 / `E756` 终端 / `E7C4` 应用兜底 / `E721` 搜索 / `E7F4` 窗口行）+ 文件搜索回落档的 12 类文件类型（`E8B7` 目录 / `E8B8` 压缩包 / `E8A5` 文档 / `E7C3` 未收录扩展名兜底 / `E943` 代码 / `E71D` 可执行 / `E8B9` 图片 / `EC4F` 音频 / `E714` 视频 / `E713` 配置 / `E8D2` 字体 / `E736` 电子书）；同语义共用一张图（代码文件与终端共用 `</>`、兜底 Page 与文档同形、可执行与应用兜底同形）。资产取 [microsoft/fluentui-system-icons](https://github.com/microsoft/fluentui-system-icons)（MIT）的 24 regular 档，光栅化为 64px 单色白 PNG（单张 0.6–2.0 KB，共 14 张 ≈ 16.7 KB）随宿主内嵌，渲染时按 `text2` token tint——亮/暗/高对比三套主题共用一份，跨机器一致，不再受系统图标字体影响；`tools/fluent_icons/fetch.ps1` 可整套复现（`gh api` 取 SVG → 改白色/64px → Chrome headless 截图）。命中表的码位走 `IconView::Fluent` 分支按图标格边长绘制（Fluent 24 格自带 2px 内边距，铺满 24 格后内容约 20px，与 20pt 字形光学大小对齐）；未登记码位、多码位串与内置资产解码失败一律回落原字形，行为与旧版逐像素一致。**作用面只有扩展发来的单个图标码位**：宿主自己的静态字形（设置页齿轮与分类导航、右键菜单各项在 `ui/context_menu.rs` 直接画文本、path 解码失败的占位 glyph 在解析阶段就构造成 `Glyph`）都不查这张表，所以给 `E713`/`E7C3` 登记位图不改变它们的观感。缓存与 path 图标同款：每码位只解码一次（`fluent_glyph_cache`），隐藏帧不清空（≤ 17 张、单张 < 2 KB）。用例：`every_mapped_glyph_decodes_to_square_64`（遍历表本身，资产必须 64×64 且非全透明）、`unknown_glyph_has_no_fluent_icon`（菜单字形与语义复用的 PowerButton 不得登记）、`default_glyphs_resolve_to_fluent_textures`（解析层：表里每个码位解析成 `Fluent`、未登记码位与多码位串回落 `Glyph`、每码位只建一次纹理、缓存命中后不再建——不需要 GPU，进常规三关）；另加 `fluent_icon_preview` 手动出图（`-- --ignored`，650×1560 画布铺满 17 行，写 `target/fluent-trial/fluent-{dark,light,hc}.png`，不比对金图）供换图/调尺寸时肉眼核对，并借 HC 那张确认 tint 取的是 HC 的 windowText（实测图标像素 #FFFFFF）而不是亮/暗主题色写死。**未加金图**：图标是本轮要反复迭代的对象，加一张 runner 侧正典图意味着每次换图都要走一次 `update_snapshots` 重生成，回归价值低于维护成本；解析层用例 + 手动出图覆盖了「映射对不对」，视觉判断留在真机。门禁：`dd-gui --lib` **523 passed / 0 failed / 19 ignored**、`clippy -p dd-gui --all-targets -D warnings` 零告警、`fmt --check` 干净。**仅源码，未出包**；右键菜单/设置页等宿主静态字形不在本批范围（仍走字形）。

## [0.4.2] - 2026-12-11

> **状态：已发布**（tag `v0.4.2`，2026-12-11；release run `48699190235`）。版本 0.4.1 → 0.4.2。Windows 包先由维护者在本机 `bash tools/package.sh` 重出（本地无签名密钥，`.sig` 跳过；装后宿主升级分支自动静默重钉 sidecar）并覆盖安装验证——面板尺寸 650×532、六扩展全 warm、无 Pending；随后经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`——CI 构建 `dd-run-0.4.2.exe` **9,788,928 B** / sidecar **1,020,416 B**（本机出包 9,793,024 B / 1,026,048 B，差异为构建调用面与服务端重编译量级）、`dd-run-0.4.2-portable.zip` **4,936,052 B**、Linux x86_64 tar.gz 6,419,541 B、macOS aarch64 tar.gz 3,845,354 B，Release 已发布（非 draft / 非 prerelease）。

### 发布摘要（自 0.4.1 起的变更）

- **面板尺寸**：修复「设置页几何被当成用户拉伸写进 `panel_size`」——真机症状是新版本启动后面板按设置页基准 780×700 打开（本机应为 650×532），且写入后 root = 记忆值 = 设置页尺寸、`max(基准, 根页)` 恒等，尺寸差消失而永久固化。根因是隐藏路径不经 `ui()` 的 settings_sized 帧间 diff：在设置页隐藏时页面栈已复位回 Root、窗口却停在设置页尺寸且 `MinInnerSize` 未回落，`persist_panel_size` 的「栈顶是否设置页」守卫因此失效。修法把三处口径收成单一 `apply_panel_geometry`（`MinInnerSize` 先于 `InnerSize`、同步 `settings_sized`/`shown_size`/快速路径快照），`hide()` 复位时当场收回根页几何，落盘决策抽为纯函数 `size_memory_write`（设置页几何一律不记）。顺带堵住「从设置页隐藏后经快速路径按设置页尺寸揭示」与「返回根页的收缩被上一页最小尺寸顶住」两条同源路径。

### 明细（归段前 `[Unreleased]` 条目，按原序保留）

- **修「面板开成设置页尺寸 780×700」（2026-12-10 真机反馈：新版本启动后面板宽高与原来不一样）**：现象是根页（首屏）按 780×700 打开——恰好等于设置页基准 `SETTINGS_W/H`，而本机（工作区 1920×1032、标准密度档）根页按 B8 应为 650×532。定位沿三条证据收拢：① 运行中窗口实测 780×700 @96dpi，`config.json` 的 `panel_size = [780, 700]`；② 日志里 `20:30:21 托盘菜单：退出` 后 10 ms 就有一条 `设置已保存`，正是退出路径的 `persist_panel_size`；③ `SETTINGS_W/H` 与污染值逐像素相等（手拖不可能凑整）。机理：**隐藏路径不经 `ui()` 的 settings_sized 帧间 diff**（隐藏期 `ui()` 早返回）——在设置页隐藏时，`apply_ready_appearance()` 已把页面栈 `go_home()` 回 Root，但窗口仍停在设置页尺寸、`MinInnerSize` 还锁在 780×700；此时 `persist_panel_size` 的守卫只看「栈顶是否设置页」，栈顶已成 Root → 780×700 被当成用户 8 向拉伸写进 `panel_size`。写入后 root = 记忆值 = 780×700，而设置页取 `max(基准, 根页)` 也是 780×700，尺寸差消失 → 永久固化。另有两条同源风险：`fast_show()` 不走 `show()`，会把 780×700 的就绪帧直接揭开；`ui()` 的 diff 先发 `InnerSize` 后发 `MinInnerSize`，缩小会被上一页的最小尺寸顶住。修法（单一收口点）：新增纯函数 `panel_min_size`（设置页 = 本页有效尺寸 / 根页 = 460×400）与 `size_memory_write`（落盘决策：`settings_sized` 或尺寸恰等于设置页有效尺寸一律不落盘，其余沿用「偏离 `shown_size` 才算用户拉伸」），新增 `apply_panel_geometry()` 统一「先 `MinInnerSize` 后 `InnerSize` + 同步 `settings_sized` / `shown_size` / 快速路径尺寸快照」，并由 `show()`、`ui()` 的 settings_sized diff、`hide()` 的复位路径三处共用；`hide()` 复位回 Root 时若窗口仍处于设置页几何则当场收回根页尺寸（cloak 之下改尺寸不可见），并跳过按 stale 内框发布尺寸快照。用例：`size_memory_write` 六态（设置页尺寸 / 设置页几何 / 未偏离 / 真拉伸 / 缩回基准清除 / 参照缺失）、`panel_min_size` 两态、`hide_from_settings_restores_root_geometry`（设置页隐藏后 `settings_sized=false`、`shown_size` 回到 650×532、`panel_size` 不落盘、命令序列 `MinInnerSize` 先于 `InnerSize` 且目标为根页尺寸）。门禁：`dd-gui --lib` **520 passed / 0 failed / 18 ignored**、`clippy -p dd-gui --all-targets -D warnings` 零告警、`fmt --check` 干净。**仅源码，未出包**。已受影响的机器需手工把 `config.json` 的 `panel_size` 置 `null`（或删键）后重启面板，尺寸即回落到 650×532。

## [0.4.1] - 2026-12-10

> **状态：已发布**（tag `v0.4.1`，2026-12-10；release run `48529549465`）。版本 0.4.0 → 0.4.1；Windows 包先由维护者在本机 `bash tools/package.sh` 重出并覆盖安装验证，随后经 tag 触发 release 工作流出三平台产物与 `SHA256SUMS.txt`——CI 构建 `dd-run-0.4.1.exe` **9,789,440 B** / sidecar **1,020,416 B**（本机出包 9,793,536 B / 1,026,048 B，差异为构建调用面与服务端重编译量级）、`dd-run-0.4.1-portable.zip` **4,936,330 B**、Linux x86_64 tar.gz 6,421,589 B、macOS aarch64 tar.gz 3,845,423 B，Release 已发布（非 draft / 非 prerelease）。下列条目即 `[Unreleased]` 期累积的全部变更（归段时按原序整体下移，未改写内容）。

### 发布摘要（自 0.4.0 起的变更）

- **文件搜索可用性**：新增「索引范围」四档（默认 / 用户目录 / 所有本地固定盘 / 自定义目录）与「Everything 搜索」开关；修复「所有本地固定盘」静默回落默认三根（`GetDriveTypeW` 根路径拼错导致 `all_fixed` 恒为空）、文件图标改真正的系统图标（COM 口径）、根页文件结果与命令结果混排、内联文件查询失败自动重试一次并留痕、无 Everything 时的本地只读索引（含预算截断提示与时间越界防护）。
- **面板唤起观感**：cloak 常驻 + 就绪帧 + 热键快速路径落地，隐藏/唤起不再走 `ShowWindow` 显隐；每次用户唤起重置到根页并在后台刷新；本次修复「唤起时高亮先跳『计算器』再跳回『打开终端』」与首屏逐项换表的刷屏观感（刷新轮合并到 `Done`、选中钉身份）。
- **设置与外观**：Fluent 2 排印/控件尺寸/小控件/阴影与动效收口，高对比度主题（运行期 1Hz 热刷新）与 `accesskit` 无障碍语义（角色/名称/状态、Toast live-region）接入。
- **信任与安全**：设置页「扩展」信任状态就地刷新（不再需要重启宿主才能批准）；P2-10 宿主签名决策入档（采纳 SignPath OSS，仅发版链 `dist/dd-run-<ver>.exe` 签）；P1-15 socket 用例时序假失败修复；单实例/超时/崩溃分类用例补齐。
- **工程与发布链**：`main` 开启分支保护（一切改动走 PR，5 项必需检查）；新增 `cargo dev`（构建后自动同步 sidecar 到 `target\<profile>\extensions.d`）；统一测试集与金图正典重生成（R10）；`tools/acceptance/` 三件套与逐腿剧本（支持直接指向安装目录）；记录 Windows 出包的 mingw-w64 前提与本地门禁的 `PATH` 前提。
- **测试基线**：Windows 本机 Rust `cargo test --workspace` **1021 passed / 0 failed / 24 ignored**、`dd-gui --lib` **517 passed / 0 failed / 18 ignored**、Node **124 passed / 5 skipped**；`clippy -D warnings` 与 `fmt --check` 干净（`target/gate-20261210-release.log`）。
- **本机包（0.4.1）**：`dist/dd-run-0.4.1.exe` **9,793,024 B**（`03f0c143f713…`）、`dist/extensions.d/dd-ext-search.exe` **1,026,048 B**（`c34d40ca58ef…`）、`dist/dd-run-0.4.1-portable.zip` **4,937,931 B**（`0c6922d0ae64…`）；覆盖安装到 `G:\Program Files\dd-run\`，`HKCU\...\Run` 的 `dd-run` 值同步指向 `dd-run-0.4.1.exe`。安装后首启日志实证「宿主升级（0.4.0 → 0.4.1）→ 静默重钉」+ `文件搜索 warm（1 命令）`——**这次没有再手工改台账**，也印证了上一条的结论（正式发版升版本号即可，别用同版本重打包）。旧件备份 `target/install-backup/20261210-1532`、旧 `dist` 备份 `target/dist-backup-20261210-1530`。

### 明细（归段前 `[Unreleased]` 条目，按原序保留）

- **修 Toast 两个几何缺陷（2026-12-10 真机反馈，截图圈出计算器的「表达式为空」提示）**：① **关闭按钮不贴右缘**——`ui.allocate_ui_with_layout` 结束后会把子 ui 回缩到内容宽度，于是 `×` 紧跟在文字尾巴后面走；单行消息时碰巧落在右缘附近（旧金图 `toast_error` 正是单行，一直没暴露），一旦消息折成两行就停在卡片正中、右侧空出约 100 px 死白，还与首行末字挤在一起。修法：文本列 `ui.set_min_width(text_w)` 锁死宽度，`×` 稳定落在卡片右缘；同处把行布局由 `ui.horizontal`（`Align::Center`）改为 `left_to_right(Align::Min)`，图标与 `×` 都对齐首行，不再随行高漂移。② **Toast 压住页脚键位图例**——面板底部有 36 高固定页脚（`FOOTER_PAD_Y×2 + KEYCAP_H`），Toast 仍按 G-08 的「距窗口底 24」定位，必然压在「执行 Enter / 返回 隐藏 Esc」上把图例切掉一半。新增 `theme::TOAST_BOTTOM = 44`（页脚 36 + 8 留白）只抬底边、右边仍走 `TOAST_MARGIN = 24`，并把「底边距 > 右边距」做成 `tokens.rs` 的编译期断言 `const _: () = assert!(...)`（运行期 `assert!` 会被 clippy 判为常量断言）。本机渲染核对：`UPDATE_SNAPSHOTS=1` 出图两张（单行 `Command failed: access denied`、两行 `表达式为空：输入如 1+2*3、2^10、pi*2`），`×` 均在右缘、卡片整体抬到页脚之上。金图按 §7.2 在 CI 正典环境重生成（`workflow_dispatch` `update_snapshots=true`，run 48522559308）：**改动的不是一张而是两张**——除 `toast_error.png`，`high_contrast_root.png` 的夹具同样调 `show_error_toast`（消息同 `Command failed: access denied`），故一并更新；其余 16 张金图**逐字节未变**，反证 runner 光栅化与既有正典一致、本次差异全部来自 Toast 几何。门禁：`dd-gui --lib` 517 passed / 0 failed、`clippy -D warnings` 干净、`fmt --check` 干净。

- **修「唤起面板时高亮先跳『计算器』再跳回『打开终端』」+ 首屏刷新观感（2026-12-10 真机反馈）**：两个症状同一条链路。① `show()` 起刷新轮后，聚合是**逐扩展流式到达**的（C2），而 `apply_aggregate_ext` 每次到达都整包重建 Root 列表——于是屏幕上先出现**最早完成的那一个扩展**的条目（本机常是 in-process 的「计算器」），选中被 `clamp_selection` 落到第 1 行，高亮跟着跳过去；② 其余扩展到达后整表回来，但 `rebuild_root_from_arrived` 是**先按身份恢复选中、再 `sync_usage_index()` 注入使用频次快照**，`set_usage` 的重排只夹紧行号不钉身份，于是高亮又被挪回「新行号」上的另一条（本机是「打开终端」）。而 `aggregate_rx` 在途时 `logic()` 每帧 `request_repaint`，中间那张「只剩计算器」的列表**确实被画出来了**——这就是「刷新效果很奇怪」。修法：① `ExtPool` 新增 `refresh_coalesce`，`restart_aggregation` 在 Root 列表**非空**时置真（= 本轮是刷新而非首屏），刷新轮逐项到达只入 `arrived` 不换表、`Done`（及线程异常断连兜底）一次性重建——旧表本来就可交互，不损 C2 的「首项可交互」，只把 N 次可见换表压成 1 次；冷启动（列表为空）保持流式不变。② `PanelState::set_usage` 改为先记 `(ext_id, id)` 身份、重算后按身份恢复（`selected_identity` / `restore_identity`），重排不再挪走高亮。用例：`refresh_round_coalesces_until_done`（到达不换表、不挪高亮、Done 换新表且高亮仍在原命令上）、`usage_resort_keeps_selected_identity`（重排后高亮跟身份不跟行号）；既有 `streaming_first_arrival_renders_before_done` / `streaming_arrival_preserves_selection_by_identity` 保持绿。门禁：`dd-gui --lib` **517 passed / 0 failed / 18 ignored**、`clippy -p dd-gui --all-targets` 零告警、`fmt --check` 干净。**仅源码，未出包**——装到本机需重打包并重新批准 sidecar（同版覆盖 → `Pending`）。

- **验收 preflight 支持安装目录布局（2026-12-10，工具链改动）**：`tools/acceptance/win-preflight.ps1` 原先硬要 `-BinDir\dd-run.exe`，而安装目录（`G:\Program Files\dd-run`）里宿主是版本化文件名 `dd-run-<ver>.exe`、sidecar 在 `extensions.d\` 下，直接指过去会报「找不到 dd-run.exe」——2026-12-10 真跑撞到。改法：宿主缺省名不存在时取**唯一**的 `dd-run-*.exe`（多个则报错要求显式指定，不猜），sidecar 同时扫 bin 根与 `extensions.d\`，验收目录里宿主一律复制成 `dd-run.exe`（`-Start` 与剧本按这个名字拉起）。实测两条路径：`-DryRun` 识别「宿主 `dd-run-0.4.0.exe` + sidecar 1 个」；`-Start` 从安装目录起隔离实例（镜像真实 `config.json`），`win-teardown.ps1` 回 `verdict=unchanged`（真实 config/usage/history/trust 逐字节未变）。剧本 `docs/acceptance-leg-runbook-2026-12-09.md` §2 前置同步。

- **本机重出 0.4.0 包（2026-12-10，版本号未变，含 12-08/12-09 全部源码）**：在 main `ea774cb` 上重跑 `bash tools/package.sh`，产物 `dist/dd-run-0.4.0.exe` **9,791,488 B**（`74c44d751e51…`）、`dist/extensions.d/dd-ext-search.exe` **1,026,048 B**（`c8c011af635d…`）、`dist/dd-run-0.4.0-portable.zip` **4,936,927 B**（`07e1e50d0a0f…`），`SHA256SUMS.txt` 四行重算。相较 12-07 那版：宿主 +53,248 B、sidecar +23,040 B，内容增量 = 索引范围四档、扩展信任就地刷新、Everything 搜索开关与 `cargo dev`。旧产物备份 `target/dist-backup-20261210-1140`，旧安装件备份 `target/install-backup/*.20261210-1209`。隔离 `APPDATA` 冒烟：10 s 内聚合完成、`文件搜索 warm`、无 panic；随后覆盖 `G:\Program Files\dd-run\`，装后 `dd-run-cli --conformance` 全表面通过（117 ms），`config.json` 已出现 `index_scope` / `index_roots`。
  两处只有真跑才暴露的前提，本条目一并记档：
  ① **链接前提**：本机 rustup 自带的 gnu `self-contained` 只有 `as` / `dlltool` / `ld` / `gcc` 驱动，缺 `crt2.o`、`crtbegin.o` 与 `cc1`，直接跑 `package.sh` 会在第一个 build script 上 `ld: cannot find crt2.o`；把 mingw-w64 的 `bin`（本机 `G:\mingw64\bin`）前置到 `PATH` 后正常。`rust-mingw` 组件不能替代完整 mingw-w64（见 `CONTRIBUTING.md` 环境搭建第 3 条）。
  ② **同版本覆盖安装的信任语义**：台账里已钉 0.4.0 且 sidecar 字节已变时，宿主按「同版篡改或钉扎版本为空」分支判 `Pending` 并拦下文件搜索（`extensions.d/` 无 `.sig`，走不到发行方签名免同意那条）。**全新机器首次安装不受影响**——首跑钉扎直接 `AutoTrusted`，已用隔离 `APPDATA` 冒烟实证（此前「任何新机器都会撞 Pending」的判断有误，特此更正）。本次按「允许」语义重钉台账（备份 `trust.json.bak-20261210-filesearch` / `trust.json.bak-20261210-1210`），启动即 `冷启动：文件搜索 warm（1 命令）`。**结论**：正式发版应升版本号，让宿主走「宿主升级 → 静默重钉」；同版本重打包只适合本机自用，别用来发版。

- **P2-10 宿主签名决策入档（2026-12-09，零代码改动）**：维护者按 `docs/code-signing-evaluation-2026-11-22.md` 的建议顺序拍板——**采纳 SignPath OSS 计划为首选**，被拒转 Azure Trusted Signing，再被拒则维持现状按需重评（「暂不采纳」降为兜底，不再是并列选项）；签名产物口径 = **仅发版链 `dist/dd-run-<ver>.exe`**（zip 与其它资产不签、本地构建不签）。决策文本写进该文档 §4.1 并升 v1.1，清单 §1.1 P2-10 行同步改写。本次**不产生代码/流程改动**：账号申请、证书与私钥零落地路径、`release.yml` 插入点、双钥过渡期、吊销与密钥轮换的回滚步骤均另立任务；签名上线前现有 `.sig` + attestation 链路与分发信任面零变化。

- **P2-2 观测载体换轨：隔离实例方案作废，改真实 profile 采样（2026-12-09）**：复核 11-30 那轮的原始证据后查清两条硬约束——① 单实例互斥体 `Local\dd-run-single-instance` 按**会话**生效、不随 `APPDATA` 走，日常实例在跑时隔离实例只会弹「已在运行」；② 观测只在带 `DDRUN_FRECENCY_OBSERVE=1` 的进程里落盘，而**真实使用全部落在日常实例上**，隔离实例即使起得来也采不到样本（这正是两轮只攒到 1–2 条样本的原因）。改为在真实 profile 上采样：用户级环境变量 `DDRUN_FRECENCY_OBSERVE=1`（`0`/未设即关）配合已发布且含 2026-11-27 埋点的 `dd-run-0.4.0`，日常实例下次启动即写 `%APPDATA%\dd-run\frecency-observations.jsonl`（仅本地、不上传），七天窗口自该次启动起算。隔离实例、任务计划程序、`start-observation.cmd` 那套不再使用；连续 7 个自然日仍需真人日常使用。

- **验收脚本再补两处只有真跑才会撞上的坑（2026-12-09）**：`win-preflight.ps1 -Start` 现在会**把真实 `config.json` 复制进隔离 `appdata\dd-run`**——隔离实例若走默认热键 `Alt+Space`，会与本机输入法/办公套件撞号（实测 `RegisterHotKey(ALT, SPACE)` 返回 `1409` 已被注册），真人按惯用热键唤不出面板；镜像后隔离实例与日常同设置（本机热键为 `Ctrl+Space`）。因为镜像了配置，`config.json 是否出现`不再能当隔离自证，改看宿主写的 `usage.json`；`session.json` 增 `mirrored_config` 标记。另一条结论：**热键唤出这一步脚本无法代劳**——按正确 40 字节 `INPUT` 布局调 `SendInput` 注入 `Ctrl+Space` 返回 4、`err=0`，但 1.6 s 内面板始终停在隐藏位 `-20000,-20000`（首个版本 `INPUT` 布局写错时返回 0、`err=87`，可作对照）。该次真跑还顺带证明：日常实例被停掉再以同样方式拉起后，互斥体、托盘、面板隐藏位全部恢复正常，`win-teardown.ps1` 复核真实数据 `verdict=unchanged`。

- **修 P1-15 socket 用例的假失败（2026-12-09，测试时序问题，生产无改动）**：开分支保护后首个 PR 的 linux job 里，`tests::p1_15_stale_socket_is_reclaimed` 偶发 `崩溃残留应自愈: AlreadyRunning`，重跑即绿。定位结论：该用例「关掉 listener ⇒ 路径已是死 socket」的前提在**并发 spawn** 时会被打破——`fork` 到 `exec` 之间子进程继承父进程全部 fd，而 `SOCK_CLOEXEC` 只在 `exec` 时才生效，于是刚关闭的 listener 会被子进程「借住」几十微秒，此时 `connect` 成功 → 分类成 `Active` → 返回 `AlreadyRunning`。实测（Linux 6.6 / 2 核，独立复现程序，`rustc` 直编）：并发 spawn 压力下「bind → close → connect」445,805 次有 8,429 次（1.89%）connect 仍成功；同样 spawn 压力但让二者互斥后 23,144 次里 0 次。同时验证了单进程内 rename（含 `RENAME_NOREPLACE`/硬链回落）不影响该语义：60,000 次「关闭后 connect」全部 `ECONNREFUSED`。修法：`main.rs` 测试模块新增 `socket_test_lock()`，7 个会 bind/关闭 socket 或 spawn 的 `p1_15_*` 用例串行化（含干扰源 `p1_15_cross_process_acquirers_allow_exactly_one`），并在注释里写明机制，防止后人「简化」掉。生产路径不受影响：`enforce_single_instance` 在 `main` 里早于任何 spawn。

- **`main` 开启分支保护：改动一律走 PR（2026-12-09）**：按维护者决定建立仓库 ruleset `main-protection`（id `29086117`，`target=branch`、`enforcement=active`、`bootstrap` 无旁路——`current_user_can_bypass=never`，管理员同样受限）。规则：禁止删除 `main`、禁止强推（`non_fast_forward`）、必须经 PR 合并（0 审批、推送后旧评审失效、必须解决会话、`strict` 要求分支与最新 `main` 同步）、5 项必需状态检查 = `build / test / clippy / fmt (windows-gnu)`、`build / test (linux, O6 gate)`、`build / test (macos, O6 gate)`、`dependencies (audit + deny + machete)`、`UI snapshots (windows, WARP)`（`perf trend` 因 `continue-on-error` 观察态暂不纳入，见 P2-1）。实测证据：`git push origin main` 被服务端拒绝（`Changes must be made through a pull request`）。连带影响：P2-1 的「分支保护已确认」前置满足，bench 转阻塞只差移除 `continue-on-error` 并把 perf job 纳入必需检查；清单 §1.2 第 5 条与 P2-1 行同步改写。

- **机器腿验收取证脚本 + 逐腿剧本（2026-12-09）**：新增 `tools/acceptance/` 三个 PowerShell 脚本，把「隔离起实例 → 逐步取证 → 停实例复核」固定成可重复流程：`win-preflight.ps1`（建验收目录、快照真实 `%APPDATA%\dd-run\{config,usage,history,trust}.json` 的 SHA256、复制宿主与 7 个 sidecar、记录显示器拓扑与二进制哈希、以隔离 `APPDATA`/`LOCALAPPDATA` 起实例并按 `appdata\dd-run\config.json` 是否出现自证隔离）、`win-probe.ps1`（P/Invoke 取前台窗口与 dd-run 面板：HWND、标题、窗口类、`integrity_rid`（4096/8192/12288）、所属显示器 `\\.\DISPLAYn`、DPI、`PrintWindow` 截图回落屏幕拷贝）、`win-teardown.ps1`（停 `session.pid` + 只清理验收目录下的残留进程、重哈希真实数据、`verdict=unchanged|changed`）。剧本 `docs/acceptance-leg-runbook-2026-12-09.md` 给出 P1-7/P1-14（UAC 提权腿）、P1-11（无拦截热键）、P1-12/P1-17（多屏/DPI/RDP）的前置、步骤、证据文件名与通过/失败判据。三件套已在本机真跑自检，并据此修掉四处只有跑起来才暴露的问题：PS7 下编译型 `Add-Type` 引用不到 `System.Drawing.Common`（截图逻辑改由脚本侧 `Graphics.GetHdc` 驱动）、`QueryFullProcessImageNameW` 在 `psapi` 取不到（改 `kernel32`）、单实例互斥体 `Local\dd-run-single-instance` 按会话生效导致隔离实例只弹「已在运行」（preflight 前置拦截 + probe 记窗口类与 `panel_is_dialog` 防误读）、单屏机器 `@($rows)` 把有序字典的键当元素展开（改显式 `List[object]`）。清单 §1.2 第 6 条补了工具与剧本入口。**三条腿的真机结论仍未取得**，本次只交付可执行流程与自检证据。

- **搜索设置新增「Everything 搜索」开关（2026-12-07 方案，2026-12-09 落地）**：设置 → 搜索 → 「搜索行为」卡新增第 4 行开关（默认开）。关掉后文件搜索不再探测 Everything，固定走内置索引（桌面 / 文档 / 下载）；开着（默认）时行为与之前完全一致——IPC 直连 → `es.exe` 回落 → 两者都不可用才用内置索引。落地方式：新增持久化 `Settings.file_search_use_everything`（`config.json` 字段同名，旧配置缺字段 = 默认开，`SCHEMA_VERSION` 不变、随设置导出一并迁移）；宿主经既有 `entry.env` 通道注入 `DDRUN_DISABLE_EVERYTHING=0/1`，**冷启动聚合与 `pool.exts` 池快照两条路径都注入**（LRU 驱逐 / 崩溃后复热不会悄悄回到 Everything）；sidecar 在唯一探活入口 `everything_available()` 顶部短路（不探测、不缓存、不调 IPC/es），Ctrl+F 文件页、根页内联文件分组、构建取消探针共用这一个闸门。文案按开关分支：引导项 / 点击 Toast / 兜底入口副标题 / 内联文件描述四处，关闭态不再劝装 Everything。零协议 / 清单 / 新依赖改动；切换在返回首屏后生效（sidecar 以新环境重启）。副作用：`Settings::to_json_string` 的 `json!` 键数顶到默认递归上限，`dd-gui` 加 `#![recursion_limit = "256"]` 并在注释里写明再逼近要改分段构造。方案与偏差见 `docs/file-search-everything-switch-plan-2026-12-07.md`（v1.2），生效口径见 `docs/search-file.md` §11。

- **`dd-ext-search` 测试进程 0xc0000005 收口：测试构建不再调 Shell 图标抽取（2026-12-09）**：整仓 `cargo test --workspace` 在 windows-gnu 上跑 `dd-ext --bin dd-ext-search` 时，测试进程整个以 `STATUS_ACCESS_VIOLATION` 退出（连续八轮 CI），把 check job 长期压成红灯。用 VEH 探针（`AddVectoredExceptionHandler`；`SetUnhandledExceptionFilter` 因 std 的 `SEM_NOGPFAULTERRORBOX` 在本进程里零调用）连查七轮，现场一致：`rip` 的 `AllocationBase=0`、`State=MEM_FREE`，`PEB_LDR` 的 40 个模块里没有它，符号化后调用链稳定为 `icon_worker_loop → file_type_icon_png → shfileinfo_generic_png → SHGetFileInfoW`——即**图标 worker 在 Shell 图标抽取里跳进了已卸载/已释放的映像页**。排除矩阵：镜像（`windows-2022` 与 `windows-latest` 同崩）、测试线程数（`RUST_TEST_THREADS=1` 与 `--test-threads=1` 同崩）、我们的并发调用（两个 `SHGetFileInfoW` 串行锁 + COM 套间生命周期三次改造均未消除）、调用现场（**把该二进制从整仓 run 里拆出来单跑，run 48216973959 仍崩**）。结论：崩溃与我们代码无关，取决于**会话形态**——runner 以服务方式跑在 Session 0，没有 Explorer shell，`SHGetFileInfoW` 的资源模块生命周期与交互桌面不同。处置：`search.rs` 新增编译期开关 `SHELL_ICON_EXTRACTION_ENABLED`，`#[cfg(test)]` 为 `false`（`lookup_icon_png` 入口直接返回 `None`，走既有「图标不可得」负缓存语义，worker 完全不进 Shell），生产构建为 `true` 且行为不变。覆盖不降：`search.rs` 的用例只断言类别 glyph 回落与纯函数（`icon_from_png` / `icon_cache_key_for` / `IconBudget` / `ICON_INFLIGHT`），真实取图依赖交互桌面、由真机走查与 `shell_icon` 纯函数单测覆盖；`tests/suite.json` 保持单条 workspace 命令（拆分实验已回退，不留双口径）。同时清掉这几轮的诊断脚手架（VEH 探针与 `module_map_text`、`dd-ext/Cargo.toml` 四个临时 `windows-sys` feature、CI 的 `RUST_TEST_THREADS` 与 `Diagnose dd-ext-search AV` 步）。取证、排除矩阵与复现路径见 `docs/file-search-icon-crash-2026-12-09.md`。

- **金图正典重生成（R10，2026-12-08）**：镜像再次轮换后，四张设置页金图（`settings_general` / `settings_appearance` / `settings_extensions` / `high_contrast_settings`）出现 18k–26k 像素的纯光栅化漂移（`.diff.png` 只压文字笔画与卡片描边，无任何内容位移），`settings_search` 另有真实改动（新增「索引范围」卡片）。按既定流程用 `workflow_dispatch`（`update_snapshots=true`，run 48062274658）在 snapshot job 环境重生成全部 10 张图并只回写这 5 张有差异的正典（其余 5 张哈希未变，其余产物是 gitignore 的 `.diff` / `.old` 衍生物）。**未调宽容差**：`max_failed_pixels` 保持 10.0。`snapshot_tests.rs` 头注补 R10 记档。

- **升级 serde_json 1.0.151 → 1.0.157（2026-12-08）**：`cargo audit` 报三条 2026-12-06 新发公告（RUSTSEC-2026-0649 / -0650 / -0659，均要求 `>= 1.0.157`），deps job 因此红灯（machete / deny 均 ok）。`cargo update -p serde_json` 单包升级，`Cargo.lock` 无其它变动。

- **索引根解析单测跨平台化（2026-12-08）**：`parse_index_roots_rejects_empty_relative_and_unc` 的「正斜杠 UNC」用例把 `C:\Work` 当绝对前缀，而它在 Linux/macOS 上不是绝对路径，会先命中 `NotAbsolute`，测不到 UNC 判据（linux/macos 的 core 测试因此红）。改为按平台取 `C:\Work` / `/work`，断言语义不变。

- **修复非 Windows 目标的 clippy 红灯（2026-12-08）**：`cargo clippy --workspace --all-targets -- -D warnings` 在 linux / macos 上因三处「Windows 专用符号在别的平台无人调用」被判 `dead_code`——`dd-ext` 的 `drive_root_arg`（非 Windows 的 `real_drive_type` 是恒 `None` 的桩）、`dd-gui` 的 `PLACE_BUDGET_MS`（只有 Windows 的 `reveal_now` 用到）与 `platform::window::rect_at_area`（调用点只有 Windows 的 `target_rect` / `center_on_cursor`）。三处都补 `#[cfg_attr(not(windows), allow(dead_code))]` 而不是整段 `cfg(windows)`：它们是纯逻辑/常量，单测要跨平台跑，整段门控会让 Linux/macOS 失去这段覆盖。**本地按 `--target x86_64-unknown-linux-gnu` 与 `--target aarch64-apple-darwin` 各跑一遍 clippy `-D warnings` 现已 exit 0**（此前两个目标各报 dead_code）；Windows 侧零变化。审计记档：该红灯由本轮索引范围提交引入，推 CI 后暴露，属「本地只看 Windows」的口径缺口。

- **新增 `cargo dev`：构建后自动同步 sidecar 到 dev 的 `extensions.d`（2026-12-08）**：`target\<profile>\extensions.d\dd-ext-search.exe` 此前不随 `cargo build` 更新，重建后必须手工覆盖，否则真机走查会量到**上一版** sidecar（`all_fixed` 曾因此拿到修复前的 469 条）。Cargo 没有构建后钩子，`build.rs` 又在本 crate 链接前运行（只能看见上一轮产物，等于复刻同一个坑），故收进单一入口：新增 `crates/dd-dev`（零外部依赖，`Cargo.lock` 无新增依赖）与 `.cargo/config.toml` 的 `dev = "run -q -p dd-dev --"`，`cargo dev` = `cargo build -p dd-gui --bin dd-run -p dd-ext --bin dd-ext-search` + 把 sidecar 与 `examples/extensions.d/com.ddrun.filesearch.json` 同步进 `target\<profile>\extensions.d\`。行为细节：整文件字节比较，相同则「已是最新」不写；覆盖前留 `.exe.prev` 备份；副本确实变化时**主动提示**「哈希失配 → 首启需在设置页重新批准」（同版篡改要拦是设计，不是回归）；支持 `--no-build` / `--release` / `--debug`；从任意目录调用都按自身位置反推仓库根与目标目录。纯 `cargo build` 仍是快速迭代路径（不碰 `extensions.d`），发布链 `tools/package.sh` 不受影响（`dist/extensions.d/` 由它自己归集）。

- **修复设置页「扩展」信任状态不刷新（2026-12-08）**：`pool.trust` 是聚合期快照，sidecar 在池外被替换后，spawn 侧已按实时双哈希判 `Pending`、首屏也挂了告警，但设置页仍显示「随包 / 已批准」，不出现「允许 / 阻止」——用户只能重启宿主才能批准（2026-12-08 真机走查撞到）。新增 `aggregator::reassess_trust()`（判定口径与扫描期完全一致，内置 id 命中即判 `Builtin`——内置的 `dir` 是名义空路径，`origin_of` 认不出来，漏判会让内置显示成假「待批准」）与 `set_settings_category()`：**切进「扩展」栏时重算判定表**，不重扫目录、不重聚合，其余栏目零副作用。真机验证：不重启宿主，改台账后重进扩展栏即出现「待批准 / 允许 / 阻止」，日志 `扩展信任判定已刷新：6 项（待批准 1）`。新增用例 `entering_extensions_refreshes_stale_trust_map` / `other_categories_leave_trust_map_alone` / `reassess_trust_keeps_builtins_trusted_without_prev`。门禁：`dd-gui` **513 passed / 18 ignored**、clippy 零告警、fmt 干净。
- **修复快速路径定位的回落 DPI 写死 1.0（2026-12-08，审计 R2）**：热键线程调 `target_rect` 时第三参传常量 `1.0`，而 UI 线程传 `ctx.pixels_per_point()`——只在「取不到光标屏 DPI」时生效，但一旦生效，150% / 200% 屏上的面板会按 100% 布局放置（框偏小、位置偏）。改为 `publish_ready()` 一并公布登记时的 `pixels_per_point`（`ready_ppp`，非法值不覆盖），定位时优先用它，缺失时按「物理就绪尺寸 / 逻辑目标尺寸」推导并夹到 `0.5–4.0`，仍取不到才回落 `1.0`。新增用例 `ready_ppp_is_published_with_ready_frame`。

- **修复「所有本地固定盘」静默回落默认三根（2026-12-08）**：`real_drive_type` 拼给 `GetDriveTypeW` 的根路径是 `C::\`（`text[..2]` 已含冒号，格式串又补了一次），恒返回 `DRIVE_NO_ROOT_DIR`(1) → `fixed_drive_roots()` 永远为空，`all_fixed` 档静默退化成桌面 / 文档 / 下载（本机实测 469 条、95 目录，与 `default` 完全一致）；同一缺陷还让映射网络盘（`Z:\`）的 `DRIVE_REMOTE` 判据恒真——此前只有 UNC 路径被拒。抽出 `drive_root_arg()` 统一产出 `X:\`，`real_drive_type` 复用；`fixed_drive_roots_smoke` 补「Windows 枚举结果非空」断言（旧测试在空集时不校验任何东西，CI 因此一直绿灯），新增 `drive_root_arg_normalizes_letter_roots`。修复后真机实测：`all_fixed` **29 022 条 / 1 406 目录 / 2.9 s**（未截断），`INDEX_EXCLUDE=none` 对照 **30 000 条 / truncated** （1.0 s，预算被系统目录吃满），`home` 16 140 条，`custom` 单目录 1 条。门禁：`dd-ext` **155 passed**、clippy `-D warnings` 零告警、`fmt --check` 干净。**仅源码，未出包**。详见 `docs/file-search-index-scope-plan-2026-12-08.md` §11.7 第 2 轮冒烟。
- **搜索设置新增「索引范围」四档（2026-12-08）**：搜索页在「搜索行为」与「搜索引擎」之间新增独立卡片，可选 **默认（桌面 / 文档 / 下载）/ 用户目录 / 所有本地固定盘 / 自定义目录**；三档预设点选即生效，自定义档用分号分隔的绝对路径文本框（上限 16 项、拒绝 UNC 与相对路径、`C:\Work` 与 `C:/Work/` 归一去重），校验失败只显示错误行、不落盘。设置持久化到 `Settings.index_scope` / `index_roots`（`SCHEMA_VERSION` 不变，旧 `config.json` 缺字段即默认档），经既有 `ext_settings` 通道注入 `DD_EXT_CFG_INDEX_SCOPE` / `DD_EXT_CFG_INDEX_ROOTS`——**零新增注入通道、零协议 / 清单 / 依赖改动**。
  范围语义在 sidecar 落地：`all_fixed` 用 `GetLogicalDrives` ∩ `DRIVE_FIXED` 按盘符升序枚举，并自动追加 `Windows` / `Windows.old` / `Program Files` / `Program Files (x86)` / `ProgramData` 五个系统目录排除（幂等、不受用户 32 项排除上限约束，最终最多 37）；`home` = `%USERPROFILE%`；`custom` 经 `read_dir` 过滤不可读根后按 `root_key` 排序扫描；三档过滤后为空一律回落默认三根；未下发档位保持旧语义（不施加过滤）。范围变化经既有 `scope_sig` 使缓存未命中重建；宿主在 Meta / Full 覆盖 `pool.exts` 后各补一次注入，复热不回旧范围；切换后驱逐 warm 并清内联，避免旧范围结果残留。
  门禁：`dd-gui --lib` **509 passed / 0 failed / 18 ignored**、`dd-ext --bin dd-ext-search` **154 passed / 0 failed / 3 ignored**、clippy 两侧 `-D warnings` 零告警、`fmt --check` 通过。真实冒烟（sidecar 直驱，`DDRUN_DISABLE_LOCAL_INDEX=1`）：`custom` → roots=1；`all_fixed` → roots=3（本机 C/E/G）；`default` → 3；旧注入（无 `INDEX_SCOPE`）→ 3 且不加系统排除；`custom` 指向不存在路径 → 「忽略 1 个不可用索引根（隐私：不记路径）」后回落 3。
  **未完成**：`settings_search.png` 金图须由 CI 正典流程重生成（本地比对已证实环境漂移：未改动的 `settings_general` 也失配 27,092 px，故不本地 `UPDATE_SNAPSHOTS=1`）；真机四档走查未做。**仅源码，未出包**。方案、偏差与实施记录见 `docs/file-search-index-scope-plan-2026-12-08.md` §11.7。

- **提示行副标题进右列（2026-12-07）**：内联文件查询失败的留痕行此前只在标题里说「文件搜索没有响应」，真正的操作提示（「按 Enter 重试，或按 Ctrl+F 打开文件搜索页」）藏在 tooltip 里。改为 `failed_item` 打 `hint` 标签，`ui/row.rs` 的右列口径收敛成纯函数 `trail_full_for`（失效直达 → **提示行副标题** → 文件项父目录 → 类别标签），提示行右列上限与文件路径同档（可用宽 45%、下限 120px）。单测 +1（`hint_row_puts_subtitle_in_trail_column`）：`dd-gui --lib` **498 passed / 0 failed / 18 ignored**，clippy / rustfmt 干净。真机（release，`target/verify-row`）：挂起 sidecar 造超时后提示行右列显示完整提示；普通文件行（父路径）、应用行（应用）、文件入口行（文件）无回归。**仅源码，未出包**。

- **设置页左右间距复位为单一 24 内容边距（2026-12-07）**：`draw_settings` 的分栏壳层把「内容边距 24」与旧壳层留白重复叠加——左 `NAV_W + SPLIT_GAP(8) + 24`、右 `split_rect.right() − 12 − 24`。真机实测（780×700 面板、1:1，选中项正好 168×40）：导航栏↔卡片 **32**、卡片右缘距窗 **48**，卡片左紧右松、比规范位窄 20。改为边距只计一次：内容左缘 `split.min.x + NAV_W + SETTINGS_PAD_X`、右缘 `split.right() − SETTINGS_PAD_X`（`split_rect` 只保留底部 12px），`SPLIT_GAP` 常量随之删除（全仓唯一引用）。修后实测卡片 **204..740**：导航↔卡片 24、右侧净边距 24（12 面板 frame + 24，另 3–4px 为滚动条占位，非边距），两侧内容边距相等。验收：`dd-gui --lib` **497 passed / 0 failed / 18 ignored**、`clippy -p dd-gui --all-targets -D warnings` 零告警、本文件 `rustfmt --check` 干净；截图 `target/gui-10-settings-pad.png`（改前同机位 `target/gui-09-settings-pad.png` 为键盘焦点态）。**出包（同日 21:48，只重打宿主）**：只改 `crates/dd-gui`，sidecar 源码未动、重编后字节不变（`09f539857c90257d…` / 1,003,008 B）→ `trust.json` 不必重新批准（实测启动即 `文件搜索 warm`，无「哈希不符」）。宿主 9,734,144 → **9,738,240 B**（`2ee0e5262d3b6160…`），`dd-run-0.4.0-portable.zip` 重出 4,909,515 B（`e11e822efdb3ec80…`），`SHA256SUMS.txt` 四行重算；旧 dist 备份 `target/dist-backup-20261207-2143/`，旧宿主备份 `target/install-backup/dd-run-0.4.0.exe.20261207-2148`，`G:\Program Files\dd-run\` 已替换并重启。冒烟（已装版）：卡片左缘 204 / 右缘 740，截图为证。

- **文件图标改为真正的系统图标（COM 口径修复，2026-12-07）**：`SHGetFileInfoW` 传**真实路径**时依赖 COM，而 `dd-ext-search` 的主线程与 4 个图标 worker 从未初始化 COM → 普通文件静默返回「通用空白页」图标（`.txt` 最明显），目录与走注册表默认图标的类型仍正确，掩盖了问题。`shell_icon.rs` 新增 thread-local `ensure_com()`（**MTA**、每线程一次、不配对 `CoUninitialize`——抽图线程无消息泵，STA 无泵时跨套间调用可能永久挂起），在 `shfileinfo_png` 取图前调用。
  连带两处必须同步的改动：① `dir` 键改走 `SHGFI_USEFILEATTRIBUTES + FILE_ATTRIBUTE_DIRECTORY`——COM 修好后真实路径会对 Downloads / Pictures / 驱动器返回**专用**图标，而 `dir` 是「全目录共用一张图」，不拦就会串位（实测三者哈希互不相同，属性口径与普通文件夹逐字节一致）；② 缓存目录升版 `file-icons` → **`file-icons-v2`**（旧目录 97 张 PNG 含空白页坏图，键空间不变会永久命中；只换目录不改 key，避免破坏 `key_needs_background` 的 `path:` 判据、把 `.exe`/`.lnk` 从后台抽退化成同步抽）。宿主 / 协议 / 依赖零改动。
  真机（debug sidecar 直驱 + 像素分析）：`ext:txt` 由 204 B 空白页 → 827 B「页面 + 7 行文字」；`path:cmd.exe` 抽出黑色 cmd 窗口；`dir` 与旧通用文件夹 PNG **逐字节一致**（`Downloads`/`Pictures` 查询下仍是黄文件夹）。`icon_ms` 冷首抽 106 / 125 ms（旧）vs 124 / 104 ms（新；新码是 debug，对拍占便宜的是旧 release），同查询二次 35 / 25 vs 23 / 18 ms，热缓存 0.1 vs 0.3 ms——无回退。单测 +3（取图模式判据 / 缓存版本位 / `ensure_com` 幂等）：`dd-ext --lib` **168 passed / 0 failed / 3 ignored**，`clippy -D warnings` 与 `rustfmt --check` 干净。
  **出包（同日 21:19，只重打扩展）**：宿主 `dd-run-0.4.0.exe` 字节不变（`a102b233…`），sidecar 1,002,496 → **1,003,008 B**（`09f539857c90257d…`），`dist/dd-run-0.4.0-portable.zip` 重出（4,907,346 B，`32d027c97a9813e0…`），`dev/dd-run-cli.exe` 同步；已覆盖 `G:\Program Files\dd-run\extensions.d\`（旧件备份 `target/install-backup/dd-ext-search.exe.prev`）。冒烟：`.txt` 重抽 827 B / 7 行文字，`cmd.exe` 首屏 glyph → 3s 后 path（596 B 黑色 cmd 窗口）= worker 线程 MTA COM 生效。sidecar 哈希变化 → 首启需再点一次 Allow。

- **内联文件查询失败自动重试一次 + 失败留痕（2026-12-07）**：`get_items` 超时（宿主侧硬超时 2000ms，典型是 Everything 忙、扩展主循环卡一下）不再把同一查询永久标成「已查过」。首次失败隔 1500ms **自动补发一次**；重试仍失败才落一条可点提示行「文件搜索没有响应」（副标题「按 Enter 重试，或按 Ctrl+F 打开文件搜索页」），按 Enter 立即重试（清痕迹、重置调度与冷却），改查询也会自然重新武装。进程已挂/崩溃仍走原崩溃-桩与 60s 冷启动冷却，不与重试混用。`inline_files.rs` 新增 `schedule_retry`/`retry_inline_files`/`failed_item`，`text.rs` 新增 `inline.search_failed*` 与 `section.files`，并补 2 条单测（只重试一次、提示行可走宿主分发）。真机：挂起 `dd-ext-search.exe` 模拟超时 → 日志 `超时 → 1500ms 后自动重试（第 1 次）→ 再次超时 → 出现提示行`，恢复进程后按 Enter 重试成 30 条文件结果。
  **进安装件（同日 21:48）**：改动全在 `crates/dd-gui`，随「设置页左右间距」那次宿主重打一并进入 `dd-run-0.4.0.exe`（`2ee0e526…`），sidecar 未动。已装版复验（挂 `NtSuspendProcess`）：`readme` 基线正常 → 挂起 sidecar 后连续两条 `内联文件查询失败：get_items 超时（2000 ms）`，间隔 **3.5s = 2s 超时 + 1.5s 自动重试**（release 构建不写 DEBUG 行，故「1500ms 后自动重试」这条只在 debug 版日志可见）→ 结果区出现「文件搜索没有响应」行 → 恢复进程后改查询即恢复文件结果，无粘滞。~~已知瑕疵：该行的副标题「按 Enter 重试，或按 Ctrl+F 打开文件搜索页」行内不显示~~ → **已修**（同日 22:33，见上条「提示行副标题进右列」）。另一条「Enter 重试顺带收起面板」经三次真机复现**不成立**（挂起时按 Enter、恢复 sidecar 后再按 Enter，面板均保持打开，行被清掉、重试照常发出；`confirm_selected` 路径里没有 hide，只有 `com.ddrun.apps` 走「激活先收起」），已加回归测试 `inline_failed_row_retries_without_hiding_panel` 锁死。

- **根页文件结果改为混排（2026-12-07）**：内联文件行不再固定追加在命令结果之后，改与命令行**同榜排序**——两者过同一个 `FuzzyMatcher`（标题 → 拼音 → 副标题路径 → 标签逐层），文件名命中可以与命令争排序位；Everything 语法命中但本地模糊未中的文件行给地板分保留在列（不丢行），同分时命令行在前、文件保持扩展返回顺序。有查询时列表**扁平渲染**（不按 section 分组，行右侧类别徽标标识来源），分组标题只留给空查询首屏——避免「文件行没到时有标题、到了标题又消失」的跳动。`state.rs` 新增 3 条单测（混排、地板分不丢行、交错位置）。

### 常驻窗口（DWM Cloak）P2 收尾：回滚开关、抢前台重排、探针入库（2026-12-07）

- **回滚开关**：`DDRUN_LEGACY_HIDE`（非空且不为 `0`/`false` 才生效）→ 首帧不做 cloak、不做 `SW_SHOWNOACTIVATE`，`cloak_supported=false`，显隐整体退回 v0.3 的 `ViewportCommand::Visible(true/false)`；`prime_ready_frame` 直接跳过（不留就绪帧、不起隐藏期重画）。开关只在构造期读一次，日志明示 `DDRUN_LEGACY_HIDE 生效`。用于线上单进程回滚，无需重装。
- **性能**：`activate_window` 重排为「`SetForegroundWindow`（+最多 2ms 轮询确认）→ `BringWindowToTop`/`SetActiveWindow` → 最后才 `AttachThreadInput`（带耗时与 `attached` 日志）」。原实现在 `SetForegroundWindow` 后立刻读 `GetForegroundWindow`，因前台切换是异步的而必然落到 `AttachThreadInput`——该 API **同步阻塞前台线程**，实测抢前台 27–32ms、整条快速路径 22–34ms。重排后前端线程空闲时**抢前台 1.6–2.3ms、整条快速路径 2.0–2.8ms**。
- **修复**：`ui/panel.rs` 骨架分支不再为「隐藏期重画就绪帧」特殊化。就绪帧要反映用户真正看到的内容（聚合未完成时是骨架），故隐藏帧照常绘制；隐藏期 33ms 级重绘脉冲的真实来源是聚合在途（`pool.aggregating` 骨架 + `aggregate_rx` 在途时每帧续约），随聚合完成自止——实测冷启后首 3s 约 76 帧、此后 **1 帧/15s**，非稳态自唤醒循环。
- **探针**：新增 `tools/probes/measure-show.ps1`（屏幕采样，不读日志）：`keybd_event` 注入热键、`CopyFromScreen`+`LockBits` 抓屏、C# 侧抽样比对（避开 PowerShell 逐点 `GetPixel` 带来的 10ms+ 开销），以「与隐藏基线像素差异 ≥ 阈值」判上屏，同时输出前景进程/窗口矩形/颜色种类/白帧结论；`-ProcessName` 兼容开发版与已装版。用于 §9.2 的 V1/V3 取证。
- **口径修正**：屏幕采样读到的「首次上屏」为 **27–52ms**，其中**单次抓屏本身就要 25–30ms**（`CopyFromScreen` 会强制同步合成），即该量已是量程下限而非真实呈现延迟。验收改为「**应用侧 handoff ≤3ms + 合成器一帧**」：应用侧实测 2.0–2.8ms，屏幕侧取证只作为「无白帧、≤1–2 帧」的旁证。
- **验证**：`dd-gui --lib` **493 passed / 0 failed / 18 ignored**；`clippy -D warnings` 零告警；本任务文件 `rustfmt --check` 零差异。真机：回滚模式下日志出现 `DDRUN_LEGACY_HIDE 生效` + `启动 prime 跳过`，热键显隐与前台归还正常；正常模式下快速路径 6 连测命中率 6/6、`fast_show()` 每轮跟进、白帧 0。
- **隐藏期开销（V4，release 构建实测）**：warm 池清空后 60s CPU 增量 **0.000s**、0 帧；warm 池驱逐期（每个 15s tick 驱逐 1 个扩展）60s 增量 0.13–0.19s，来源是 `health.rs` 驱逐后的 `trim_working_set()`（~45ms/次），**不是**隐藏帧绘制（release 0.4–0.5ms/帧）。工作集 7–10MB、私有 99MB，无增长。注意 V4 必须用 release 构建测：debug 单帧 4.5ms，同场景会被放大到 0.14–0.17s/60s。
- **新增探针**：`tools/probes/p3-curves.ps1`（P3 观察期单次采样：一条命令同时出 V1 应用侧/屏幕侧、V3 白帧、V4 CPU·内存，追加一行到 `docs/p3-curves.csv`）。
- **出包（同日）**：`dist/` 已用 P2 代码重打（`dd-run-0.4.0.exe` 9,733,632 B / `dd-run-0.4.0-portable.zip` 4,906,031 B + `extensions.d/` + `dev/` + `SHA256SUMS.txt`），冒烟通过（启动、热键唤起命中快速路径、Esc 收起、退出 0 残留）。本机 `tools/package.sh` 因工具链环境跑不通（裸 `ld.exe` 被塞进 PATH 导致找不到 `-luser32`；`dlltool` 缺 `as.exe`），改用 `RUSTFLAGS="-C link-self-contained=yes -C dlltool=<stable-gnu self-contained>"` 直接构建后手工归集；配方见方案 §18.2。已将旧 `dist/` 备份至 `target/dist-backup-20261207/`。

### 常驻窗口（DWM Cloak）P1 热键线程快速路径（2026-12-07）

- **行为变更**：`slot 0` 热键不再只投 `Toggle`。热键线程先用 `panel_open` 做 `false→true` CAS 抢显示方向，再按 D3 四条准入（有就绪帧 / 目标物理尺寸 == 就绪尺寸 / 外观代号未过期 / `DWMWA_CLOAK(off)` 成功）直接在**线程内**定位 + 揭开 + 抢前台；全部通过 → 回发 `FastPresent`，UI 线程只做状态复位（`fast_show()`，不发 `InnerSize`/`OuterPosition`、不重新居中）。任一条失败回发 `Toggle`，仍走原 `show()` + fallback 闸门（宁慢不脏）。
- **新增**：`fast_path.rs`（`FastCtx` 共享原子量、`READY_EPOCH`、准入判定、`place_window_verified` 3ms 落地确认）、`platform/dwm.rs::activate_window`（SetForegroundWindow → AttachThreadInput → BringWindowToTop/SetActiveWindow 三级降级，判定一律看 `GetForegroundWindow`）、`platform/window.rs::cursor_point/target_rect/place_window/rect_at_area`（与 UI 线程同一居中口径，D5）。
- **修复**：隐藏期不再早返回。eframe 每帧先 clear + present 再跑 `ui()`，隐藏期任何被唤醒的帧（聚合 tick、15s warm 回收 tick）早返回都会把 DWM 里的「就绪帧」换成空表面（P0 实测）；现改为**每个隐藏帧都重画就绪帧**并登记，画完立即释放图标纹理（内存口径不变），工作集修剪仍只在 `hide()` 收尾帧执行。
- **修复**：外观变化统一收口。新增每帧外观指纹（主题 / 高对比度 / 密度 / 材质 / 透明度 / 背景图 / DPI / 面板尺寸），变化时递增 `READY_EPOCH` + 作废就绪帧 + 隐藏期预约重画——不再依赖十几个分散的写点逐个挂钩。
- **健壮性**：`IsIconic`（Win+D）与「`SetWindowPos(SWP_ASYNCWINDOWPOS)` 尚未落地」都判为快速路径拒绝，保持 cloak on 交回 `show()`；`Toggle` 方向改用 `visible || panel_open`，覆盖「快速揭示已发生但 UI 线程尚未处理时再按热键」的窗口期。
- **验证**：`dd-gui --lib` **492 passed / 0 failed / 18 ignored**（新增 2 条外观指纹/代号用例、4 条快速路径准入用例）；fmt 零差异；clippy `-D warnings` 零告警。真机（停掉已安装实例后跑 debug 构建）：`快速路径命中：650x532 @ (635,250)`，`fast_show()` 在 2–14ms 内跟进（首次冷启后有一次 530ms 离群），前台进程切为 `dd-run`；按键后 **8ms** 屏幕采样即见完整内容（17 种颜色，无空白帧），随后多次循环稳定复现（该 8ms 含探针自身抓屏开销，P2 已改口径，见上方 P2 条目）。

### 常驻窗口（DWM Cloak）P0 骨架（2026-12-07）

- **行为变更**：面板不再用 `ShowWindow(SW_HIDE/SW_SHOW)` 显隐，改为窗口自首帧起恒 `WS_VISIBLE`、以 `DWMWA_CLOAK`（默认开启）整体隐藏。首帧在 cloak 之后执行**唯一一次** `SW_SHOWNOACTIVATE`（不激活、不抢焦点）；运行期不再发 `ViewportCommand::Visible`。
- **修复**：删除 v4.16「可见性自愈」块——新模型下 `IsWindowVisible` 恒真，旧判据会必然误触发；改以 1Hz `DWMWA_CLOAK` 读回校验兜底（读回失败自动降级为不校验）。
- **修复**：`panel_open` 在 `show()`/`hide()` 真正写入（旧实现只在自愈块写 true，看门狗从未生效）。
- **就绪帧**：`hide()` 先 cloak、再前置外观复位、再画「干净首页」并登记物理尺寸；启动聚合后 `prime_ready_frame` 按光标屏工作区尺寸在屏幕外预画一帧（首帧 + 1 次补画解决 `InnerSize` 帧末生效的尺寸偏差）。
- **新增**：隐藏时归还系统前台（cloak 不像 `SW_HIDE` 那样自动交还焦点，否则 Esc 后键盘输入会落进隐形面板）；`IsIconic` 检测（Win+D / 最小化销毁 DWM 表面）——非激活恢复（`SW_SHOWNOACTIVATE`）+ 就绪帧作废 + 重新 cloak。
- **验证**：`dd-gui --lib` **484 passed / 0 failed / 18 ignored**；fmt 零差异；clippy `-D warnings` 零告警。真机启动探测：窗口 `(-20000,-20000)` 屏幕外、`fg=False`（未抢焦点）、就绪帧两帧后登记 650×532；本机 `DWMWA_CLOAK` 读回 `E_INVALIDARG` → 按设计降级。
- **范围**：仅 P0（骨架 + fallback 闸门）；热键线程快速路径（P1）未实现，唤起时延与旧版同量级。详见 `docs/cloak-launcher-2026-12-07.md` §15。

### 确认框键盘陷阱修复与走查补测（2026-12-06）

- **修复**：确认框（C3）原先把 `Enter` 一律当作「确认」，而 `Tab` 能把焦点移到「取消」——用户 Tab 到「取消」再按 Enter 会直接执行危险命令。`app/keys/page_keys.rs` 改为「Enter 激活当前焦点按钮」：焦点在「取消」时 Enter 取消，其余情况仍是确认（默认焦点仍在主按钮，保持既有 `Enter=确认` 口径）。
- **测试**：新增纯函数 `confirm_enter_cancels` 与单测 `enter_on_cancel_button_cancels_instead_of_confirming`；`dd-gui --lib` **464 passed / 0 failed / 18 ignored**、fmt 零差异、clippy `-D warnings` 零告警。
- **真机补测**：设置-外观 `Tab` 14 站到达「不透明度」滑杆，`→`/`←` 逐格生效且 UIA `RangeValue` 与 `40%` 标签同步；C3 确认框改用内置 `shell.run` 的危险查询（`takeown`，无参数仅报错）触达，取证默认焦点（「执行」）、`Tab` 循环、`Esc` 取消、`Enter` 确认。证据 `docs/ui-walkthrough-2026-12-06/images/18-slider-keyboard.png`、`19-confirm-critical.png`；`config.json` 与走查前备份 diff = 0。
- **遗留**：本机 `SendKeys` 逐字键入与宿主键盘钩子叠加会出现重复/错序（剪贴板粘贴正常），「`↓` 后继续键入仍过滤」待真实键盘复验。
- **补记（同日）**：上述「乱码」实为系统拼音输入法中文组字（撇号即音节分隔符），先按 `Shift` 切英文后键入干净；`↓` 后键入 `vlc` 查询照常生效、列表重算为 4 行，最后一条键盘腿收口（证据 `docs/ui-walkthrough-2026-12-06/images/20-down-then-type.png`）。另记录观察：过滤后高亮沿用旧下标（`Enter` 会落到非首条），是否改为「查询变化即回首条」待裁决。
- **修复**：查询变化导致结果集改变时，选中回到首条（此前只在越界时夹紧，`↓` 到第 2 行再键入 `vlc` 会停在 4 行里的第 3 行，`Enter` 执行非最优匹配）；仅空白增减（`""` → `"  "`）保持原选中。`dd-gui --lib` 465 passed，真机复验见 `images/21-down-then-type-fixed.png`。
- **补测**：字体冷启动腿——冷启动后不等稳定即唤起（热键第 2 次注射起效，启动 2.07 s 的首个可达帧），中文/图标零方块，`images/22-font-cold-start.png`；热替换不适用（无运行期字体切换入口）。§7.3 七腿全部有结论。

### A-08 / A-09 AccessKit 语义与 Toast live-region（2026-12-06）

- **依赖**：启用 `eframe/accesskit`（依赖树 181→184：`accesskit_consumer` / `accesskit_windows` / `accesskit_winit`，均为 AccessKit 官方 MIT OR Apache-2.0；评审见 `docs/fluent2-a08-a09-accesskit-review.md`）。
- **A-08 角色/名称/状态**：新增 `ui::focus::a11y_label` / `a11y_selected` 助手，为 13 类自绘控件补 `WidgetInfo`——结果行（`标题，类别` + 选中态）、设置导航、图标按钮、标准按钮三档、主题单选卡、密度/圆角 pill、复选框、下拉触发与选项、确认框按钮、右键菜单项；`draw_switch_fn` 与滑杆链路新增 `label` 入参，11 个开关与 4 个滑杆调用点接入行标题（滑杆附 `value`）。
- **A-09 Toast live-region**：Toast 内建固定 id 节点，`Role::Alert` + `Live`（Error=Assertive，其余 Polite）+ 显式 `label`，消息变化即可播报，不依赖焦点。
- **验证**：新增 `a11y_tests` 4 条语义树断言（CheckBox+`Toggled`、Button+label、Alert+`Live::Assertive`，`Harness::new_ui` 无 GPU）；`dd-gui --lib` **461 passed / 0 failed / 18 ignored**、clippy 零告警、fmt 零差异。
- **真机 UIA**：结果行=Button（选中行 Toggle=On）、导航=Button（TogglePattern 可激活）、开关=CheckBox（6 项名称与状态正确）、滑杆=Slider（`不透明度` value=40）、下拉=ComboBox、设置按钮 InvokePattern 可打开。
- **体积**：同源码仅切 feature 的 release A/B，`dd-run.exe` 9,384,960 → 9,710,592 B（+318 KiB / 约 0.31 MiB）。
- **平台覆盖**：Linux / macOS 分别由 CI `build / test (linux, O6 gate)`、`build / test (macos, O6 gate)` 的 workspace 全目标构建编译（`accesskit_unix` / `accesskit_macos`）。
- **遗留**：Narrator 人工听测未做（UIA 树已自动化覆盖）。

### A-06 高对比度主题（2026-12-05 起，2026-12-06 收口）

- **系统检测与配色**：新增 `platform/contrast.rs`，启动时经 `SPI_GETHIGHCONTRAST` 判定、`GetSysColor` 读取 `Window / WindowText / Highlight / HighlightText / ButtonFace / GrayText`（自带等价 `HIGHCONTRASTW` 布局，不扩大 windows-sys 特性面）；`Palette::high_contrast()` 用系统色重映射面板/卡片/输入底、全部文本层级、描边、焦点环、hover/选中面与 chip，success/danger 按窗口底亮度继承亮/暗基准板；`Palette::of` 在 HC 下忽略亮暗偏好。
- **配套**：新增 `Palette::on_accent()`（常规白 / HC `highlightText`），接入确认框与热键框主按钮、开关拇指、复选框勾；Toast 在 HC 下补 1px `windowText` 描边（阴影不可见时保持层级可辨）。
- **运行期热刷新**：HC 方案槽位改为可写（`RwLock`），`app::ui` 以 1Hz 轻量轮询（1 次 `SPI_GETHIGHCONTRAST` + 6 次 `GetSysColor`）检测系统开关切换，仅状态变化时重写全局并立即重绘；隐藏期不排程，显示首帧补检——不再需要重启。
- **验证**：HC 黑/白两套代表色 × 正文/次级文本/描边/指示条/焦点环/选中行/禁用文本 WCAG 断言（正文 ≥7:1、描边 ≥4.5:1、图形 ≥3:1、highlight 对 ≥4.5:1）；方案可热替换/清除单测；`dd-gui --lib` **457 passed / 0 failed / 18 ignored**、fmt 零差异、clippy 零告警。**收口（2026-12-06）**：新增线程本地 HC 覆盖 `theme::with_test_high_contrast` 与两张 HC 金图（`high_contrast_root` / `high_contrast_settings`，本机自比通过）；真机开关走查通过——系统 HC 开启后主面板黑底白字/青色高亮可读，关闭后同一进程 ≤1 s 回到常规主题，系统 HC 设置（flags `0x7E`）已原样恢复。

### Fluent 2 界面整改 C 批（P3，2026-12-05）

- **几何收尾**：行/键帽圆角统一 r4（键帽 padding 5）；Toast 固定宽 292、右下 24px、r4/padding 12/bottom-end；确认框与热键框 padding 24、外宽 ≤552；导航项 40；空态图标 48 + 顶部 32、Loading 顶部 24；设置内容左右内缩 24、卡距 12；右键菜单宽 138–300（padding 6 / gap 4），超宽标签按可用宽截断并补「…」（快捷键优先保位）；搜索聚焦线改为输入框底边通栏 2px、随底部 r4，仅保留 50ms 透明度过渡。
- **细节与小控件**：缺失图标占位改 20px 圆角方框描边（`text4`）；radio 圆点 16/内点 10；搜索图标 20、busy spinner 16；Loading Spinner 24px/2px/1.5s、弧长 30°–255° 呼吸、文案 14/20；徽标描边透明；输入/下拉/按钮默认底 `panel`、hover `row_hover`（设置 textbox 与搜索 URL 框同源）；滚动条静默 0 / 悬停 3 / 拖拽 6 的 overlay 语义。
- **动效与交互语义**：新增 `theme::anim_bool` / `theme::entrance` / `theme::entrance_offset` 与全局动画开关（每帧按「界面动效设置 ∧ 系统减少动画」写入），菜单/确认框/热键框/Toast 入场 200ms 淡入 + 8px 滑入（缺席帧播种，动画关闭时直出）；按钮/开关/导航/radio/pill 的 hover 与选中用 100/200ms 颜色与位置插值；设置页可点控件统一手型光标（几何 hover 判定）；备份路径/引擎模板/扩展来源/命令目标等截断标签可 Tab 聚焦并显示完整 tooltip；齿轮/返回补可见名称 tooltip（`ui.tooltip.settings` / `ui.tooltip.back`）；设置页在 `ScrollArea` 之外新增只读 Banner（`set.readonly.banner`，四栏常显）。
- **登记不做**：filled 图标（I-02）、Win10 MDL2 回落（I-04）、Emoji 兜底（I-06）、冷启动字体闪烁（I-07）、双层阴影（F-03）、卡片默认阴影（F-06）、Toast 动作/堆叠（S-17 余项）、Fluent ColorPicker（S-19）。
- **验证**：`cargo test -p dd-gui --lib` **452 passed / 0 failed / 16 ignored**、`cargo clippy -p dd-gui --all-targets -- -D warnings` 零告警、`cargo fmt --all` 零差异；`cargo test --workspace` 仅 `dd-host --test roundtrip_builtins::builtin_top_level_commands_non_empty` 在本机 3s 超时（与 dd-gui 无依赖关系，单跑可复现，登记环境级 flaky）。金图：§7.2 六张新图（`settings_general` / `settings_search` / `settings_extensions` / `confirm_critical` / `toast_error` / `loading_dark`）已补夹具并本机逐张自比通过；既有 10 张待 CI snapshot job 正典重生成。

### Fluent 2 界面整改 B 批（P2，2026-12-05）

- **排印**：卡头/字段标签/标题/Toast/对话框统一语义 600 与 Fluent 行高（12/16、14/20）；导航选中 600；无 11/13px 残留。
- **控件尺寸**：设置页控件统一 32px（下拉 popup 选项 32/14/r4/padding 8，选中 `row_hover` + 勾选图标）；标准按钮 32/14/600、最小宽 96，预算与绘制同源（`fluent_button_width`）；滑杆 medium 档 32/4/20，拇指与已选轨 `accent_compound`、未选轨 `stroke_accessible`；齿轮 32/20、返回键 32/20。
- **小控件**：自绘 Fluent 复选框（16×16/r2/品牌填充/白勾/焦点环/Space 激活）；开关拇指 18；导航图标 20/文字距 16/指示条 4×20；设置卡片 r4 + `border_strong`；新增 Fluent tooltip（r4/shadow8/最大宽 240/12-16）并接入列表行；片段表单改自绘 32px textbox + 84px 多行变体。
- **阴影与动效**：菜单/下拉阴影升 shadow16、Toast 降 shadow8（含单测）；搜索框聚焦底边动画 0.12s → 0.05s；新增 `system_animations_enabled()`（`SPI_GETCLIENTAREAANIMATION`），系统「减少动画」或界面动效关闭时骨架静态且停止 30fps 轮询。
- **配套**：Toast 改 `panel` 底无描边、r4；占位符统一 `text4`（搜索框/设置输入框）；右键菜单标签 `text2`、hover/焦点图标 `accent_stroke`、几何 hover 判定；卡片描边改 stroke1；无材质时搜索框不透明；菜单/卡头/齿轮/返回图标 16 → 20、下拉箭头 10 → 20。
- **验证**：`cargo test -p dd-gui --lib` **450 passed / 0 failed**、`cargo clippy -p dd-gui --all-targets -- -D warnings` 零告警、`cargo fmt --all` 零差异；`cargo test --workspace` 仅 `dd-host` 内置扩展 roundtrip 在并发 spawn 下偶发 `ERROR_PIPE_BUSY`（单跑/复跑 5/5 全绿，环境级 flaky）。金图与 CI snapshot job 正典待重生成。

### 文件搜索本地索引回落（2026-12-04）

- **新增无 Everything 时的本地索引**：`dd-ext-search` sidecar 内新增只读、范围受限、可落盘缓存的本地索引，仅在 `everything-ipc` 与 `es.exe` 都不可用时接管文件搜索；Everything 可用时行为与排序不变。默认覆盖桌面 / 文档 / 下载，深度 4，条目上限 30,000，缓存 60 分钟。
- **截断提示**：达到条目上限时，文件结果末尾追加 `files.index_truncated` 提示项（不计入 30 条结果上限）；点击弹 Toast 提示用 `DDRUN_INDEX_MAX_ENTRIES` 调大后重启。根页内联文件分组会静默过滤该提示项。
- **配置**：新增 `DDRUN_INDEX_ROOTS` / `DDRUN_INDEX_DEPTH` / `DDRUN_INDEX_MAX_ENTRIES` / `DDRUN_INDEX_REFRESH_MINUTES` / `DDRUN_INDEX_EXCLUDE` 与 `DDRUN_DISABLE_LOCAL_INDEX=1`（`DD_EXT_CFG_INDEX_*` 为宿主预留等价通道）；sidecar 启动时读取，修改后重启 dd-run 生效。禁用不自动删除缓存；缓存位于 `%APPDATA%\dd-run\cache\file-index\index.bin`。
- **边界**：不做拼音、全盘索引 / NTFS MFT、内容搜索、Everything 语法、父目录路径匹配、实时目录监视、设置页 UI、网络 / UNC 根；零协议、清单与依赖改动。
- **边车回收/重启后的自动刷新**：缓存命中时主动发一次 `items_changed(files.results)`；即使首个查询因加载竞态先返回 `Building`，页面也会在缓存就绪后自动重拉，无需用户重新输入。新增回归测试 `state_cache_hit_notifies_page_once`。
- **越界修改时间防护**：本地索引缓存中的 `modified` 若超出可表示时间范围（如 `i64::MAX`）或为负，详情时间按未知留空，不再触发 `SystemTime + Duration` 溢出 panic；新增回归 `file_entry_from_hit_handles_out_of_range_mtime`。
- **工具口径**：`tools/cli-integration.mjs` 的 search-conformance 与 `tools/search_acceptance.py fault` 注入 `DDRUN_DISABLE_LOCAL_INDEX=1`，保持既有「无 Everything → 空页 / guide」观察口径。
- **验证**：Rust **919/0/16**（新增 `search_index::` 73 条、bin 146、3 条 ignored 性能测试）、fmt/Clippy/docscan 全绿；sidecar `dd-ext-search.exe` 868,352 → 1,039,872 B（+171,520 B），超 64 KB 体积门，维护者接受为例外并另立项优化。

### 面板唤起行为调整（2026-12-02）

- **移除 N21 位置记忆**：删除设置页「唤起位置」卡与 `panel_pos_mode` / `panel_last_pos` / `panel_last_pos_physical` 配置；每次用户唤起一律在光标所在屏重新居中。旧配置中的三个键被忽略，并在下一次保存时自然丢弃（不进入 `unknown` 回写）。
- **每次用户唤起重置并刷新**：热键、托盘、失焦后再次唤起都会回到根页、清空查询与选中、滚动回顶，并在后台触发一次根页聚合刷新；不阻塞首帧，旧列表保留到新结果到达。apps 枚举增加强制变更检查，30 秒窗口内未变化仍复用快照。
- **扩展 `Hide` 例外**：协议 §8.3 的「隐藏但保留状态」不变；扩展 `Hide` 后再次唤起仍保留页面与查询，不触发重置/刷新。
- **启动首帧隐藏光标**：`MouseHideScope` 增加首帧基准，托盘点击/残留滚轮不再解除隐藏；窗口在指针下方移动时重设基准，避免把窗口位移误判为用户活动；搜索框、结果行、图标按钮的 Text/Default/PointingHand 光标由帧尾 `enforce_launch_hide` 覆盖。用户真实移动后恢复常规 hover 光标；面板边缘缩放仍保留 Resize 反馈。
- **验证**：`cargo fmt --all -- --check`、Clippy `--workspace --all-targets -- -D warnings`、Rust **812 passed / 0 failed / 13 ignored**、`git diff --check` 通过；Node 未改动未复跑。

## [0.4.0] - 2026-12-01

### 发布摘要（自 0.3.0 起的变更）

- **ALTRun 功能增量（N6–N21）**：标题匹配高亮（含拼音映射）、计算器函数/进制/日期增强、`Ctrl+1..9` 直开可见列表第 N 行与 `Ctrl+Enter` 定位/复制、自定义命令多关键词与失效路径标记/右键转存、空查询「置顶 + 最近文件」首屏、搜索历史（`Ctrl+↑/↓` + 开关/清空）、`?` 键位速查页、文件搜索目录导航（目录行 Enter 进入浏览、`Ctrl+Backspace`/`Right` 辅助键）、窗口切换器（新内置「Windows」）、命令热键（最多 3 槽）、文本片段库、URL/路径直达、应用索引 30 秒门控与 Shell 通知＋签名门（门控热路径中位数 11.784 ms）、更新下载 + `SHA256SUMS` 校验、opt-in 位置记忆。
- **内置扩展收窄（行为变更）**：System 与 Bookmarks 于 2026-11-29 停用（实现、独立入口与单元测试保留），活动内置由 7 降为 **5**（Apps/Calc/WebSearch/Shell/Windows）；System 扩表（52 条设置页直达、回收站、音量/媒体键）与 Bookmarks 四厂商扩面随之不再对用户开放；通用扫描层在 CLI/GUI 之前统一拒绝旧清单、sidecar 与 frozen 桩重新启用。
- **默认热键（行为变更）**：新装/缺省配置的唤起键改为 **Alt+Space**（既有用户配置不迁移）；R-21 黑名单收为 Ctrl+Esc / Ctrl+Shift+Esc / Alt+F4，Alt+Space 改中性接管说明；回落捕获期临时注册接管键，低级钩子被拦截时 Alt+Space 仍可录入。
- **稳定性与数据安全**：显式保存 fsync + `config.json.bak.1..3` 滚动备份环、保存审计与骤降提醒、设置页「从上次备份恢复」；warm capacity 临界提示；Unix socket 单实例 fail-closed（0700 私有目录、`O_NOFOLLOW`、隔离后 inode 复查）；窗口激活失败回滚并恢复焦点/最小化态；带修饰 Esc 可录且钩子会话无竞态；多屏 DPI 换算、超小屏居中与物理位置存档。
- **门禁与发布链**：统一测试集（11 套件 / 8 视图）接入三平台 CI，dependencies 与 snapshot 均改走 runner；UI 快照金图 **10/10**（N6/N16/N19 正典入库）；协议 fuzz 与 search conformance 转阻塞；release 改为逐产物 attestation 校验 + `SHA256SUMS` + draft 全量上传后统一公开，签名密钥最小作用域；Windows Release 工具链钉扎修复；`ed25519-dalek` 3.0.0 / `curve25519-dalek` 5.1.0 闭合 RUSTSEC-2026-0620。
- **测试基线**：main `0728654` 上 Rust **810 passed / 0 failed / 13 ignored**、Node **124 passed / 5 skipped**（5 条 POSIX 专属回归）；CI run `46582262869` 全部适用 job success，bench 按 PR-only 规则 skipped。
- **升级注意**：System/Bookmarks 停用；新装默认唤起键 Alt+Space；文件搜索页目录行 `Enter` 由「资源管理器打开」改为「进入目录浏览」；自定义命令多关键词按逗号分段解析（单关键词配置零迁移）。扩展协议 v1.0 契约零改动。

### P2-2 frecency 持久会话重启（2026-11-30）

- 使用当前 main `161dc0f` release 候选，任务 `dd-run-P2-2-frecency-20261130` 在隔离 APPDATA 中隐藏运行，登录时自动重启，运行时长不限。
- 目标 PID `15932` 环境经 psutil 从进程读取，确认 `DDRUN_FRECENCY_OBSERVE=1`；真实 Root 空查询激活写入首日 1 条样本，Top5 命中、排名 1/7。
- 连续七日时钟重新开始；真实 config/usage/history/trust 哈希不变，数据仅本地。证据 `target/acceptance/p2-2-frecency-20261130/`。
- 2026-11-30 21:26 复核 PID `15932` 仍为 `running`，隔离环境与观测开关正确；汇总 1 个观测日、最长连续 1 天、命中率 100%，结论 `pending`。新增 `process-check-20261130-2126.json` 与 `observation-summary-20261130.json`。

### P2-1 bench 转阻塞前置复核（2026-11-30）

- 纳入最新 PR run `46366280026`，样本扩大为 7 个 PR / 35 组；绝对偏差 p50 0.7%、p90 3.3%、p95 5.2%、最大 6.6%，最大正向退化 +5.2%，0 组超过 +20%。
- 当前 token 仓库权限为 `admin: true`，但 `main` 分支保护 API 仍返回 `404 Branch not protected`，转阻塞前置未满足，继续保留 `continue-on-error`。证据 `target/acceptance/p2-1-bench-summary-20261130.json`。

### 统一测试集 CI 接线收口（2026-11-30）

- dependencies 与 snapshot job 分别改走 `test-suite.mjs run deps/visual`，全部原子套件统一由 runner 执行。
- `visual` 不再硬编码 `UPDATE_SNAPSHOTS=0`，由 CI job 显式传入 0/1，保留快照更新 dispatch 与缺图候选回传语义。
- 新增工作流回归；Node **121 passed / 5 skipped**，suite validate/docs、YAML 解析与 diff 检查通过。CI run `46415748461` 全部适用 job success，dependencies 与 snapshot 的新 runner 入口均通过。

### A19 提权窗口复测（2026-11-30）

- 用户人工确认 UAC 后启动 RID `12288` 的高完整性测试窗口；中等完整性 dd-run 返回 `Dismiss`，前台 HWND 成功切换到目标，未出现预期拒绝 toast。
- 可控最小化分支受 UIPI 与不可见目标重新聚合过滤限制，未稳定复现；P1-7/P1-14 保持开放，不标记通过。
- 候选与提权测试进程已清理，真实 config/usage/history/trust 哈希不变；证据 `target/acceptance/p1-uac-20261130/verification-summary.json`。

### 依赖安全公告修复（2026-11-30）

- 升级 `ed25519-dalek` 至 3.0.0，唯一解析 `curve25519-dalek` 5.1.0，闭合 RUSTSEC-2026-0620（AVX-512 后端标量乘法算术缺陷）。
- CLI 密钥生成迁移到 `getrandom 0.4` 的 `SysRng`；签名格式、验签 API 与既有 `.sig` 兼容性不变。
- 本地 `cargo audit --no-fetch` 无漏洞（仅原有 8 条允许警告），`cargo deny check licenses bans` 与 `cargo machete` 通过；Rust **810/0/13**、Node **120 passed / 5 skipped**。
- 提交 `f89fd0b` 的 CI run `46365983685` 全部适用 job success，三平台测试、快照与 audit/deny/machete 均通过。

### 停用书签与系统扩展（2026-11-29）

- 从活动内置注册表移除 `com.ddrun.bookmarks`、`com.ddrun.system`，并在扩展扫描层过滤这两个 ID；旧用户清单、sidecar 清单与 frozen 桩均不能重新启用。
- 两个扩展的实现、独立入口与单元测试保留；System 专用往返用例已移除，不再作为活动功能验收。README、功能总览、清单规范、打包说明与发布模板同步标注当前停用状态。
- 新增真实 sidecar 与 frozen 清单的停用扫描回归，确保旧清单不进入 GUI 加载集合；普通第三方 sidecar 不受影响。

### N15 应用索引性能收口（2026-11-29）

- 新增 `AppsFolder` Shell 变更通知线程与开始菜单文件签名门；30 秒窗口期满后，两者均未变化时复用应用快照，避免每次支付全量 Shell 枚举成本。
- Shell 通知不可用时回退全量枚举；枚举 panic 的负缓存仍按窗口重试，不因签名未变化而永久缓存空列表。
- 新增开始菜单签名变化、Shell 通知、负缓存状态与三次中位数性能回归；Windows 实机冷枚举 1179.554 ms，门控热路径中位数 12.005 ms（目标 ≤50 ms），P2-3 销项。2026-11-30 最终复验冷枚举 1161.808 ms、门控热路径中位数 11.784 ms（≤50 ms）。

### 统一测试集入口（2026-11-28）

- 新增 `tests/suite.json` 与 `tools/test-suite.mjs`：统一注册 11 个套件和 8 个视图，并校验全局/套件/工具链/命令平台层级，Cargo 退出码 101 归为 FAIL，CLI integration 的 sidecar 路径兼容 CARGO_BUILD_TARGET，非空 artifacts 目录拒绝执行，Node 测试 glob 在实际执行前展开，相对 command.cwd 统一相对 ROOT 解析，Linux/macOS 恢复基于 runner 日志的失败注解，锁 owner 写失败仅回滚自身空目录，summary 保留套件级 suites 状态，CLI 拒绝未知、重复与额外参数，JUnit 总耗时按命令耗时汇总，suite 缺失或 JSON 损坏归为配置错误，workflow selectors 强制字符串数组，显式空 cwd/artifacts/lock 路径拒绝执行，JUnit 清理 XML 非法控制字符，非零退出码禁止映射为 PASS，提供 `validate/list/dry-run/run/docs`、串行协作锁、超时进程树清理、退出码映射、JSON/JUnit/原始日志产物。
- 三平台 CI 的 build/test/clippy/fmt/Node 与 CLI integration 统一通过 `quality`、`core`、`cli-integration` 执行；docscan 在 Windows `quality` 中执行；失败时仍上传 `target/test-results/**`。
- 新增 `docs/testing.md` 生成视图，并更新 CONTRIBUTING、README 与 INDEX；`docs --check` 纳入 quality 门禁。
- 审计余项收口：拒绝锁目录等同或包含产物目录；manual 套件返回 `MANUAL`；Unix integration 显式构建 `dd-ext-sample`；Unix 失败注解移到 integration 之后；snapshot dispatch 明示会执行全部 10 条快照；P2-4 文档区分本地 HEAD 已提交与尚未推送。
- 复核修复：Windows CLI integration 固定 gnu 工具链；POSIX 运行期持续追踪 detached 后代、以继承运行标记识别 reparent 后代，Linux 使用 `/proc` 精确进程身份，进程表不可用时显式报告未验证清理；acceptance 非 Windows 返回不适用，JUnit 清理 XML 非字符，本地无 CI 时 provenance 一致性置空。
- 验证：Rust **801 passed / 0 failed / 11 ignored**（SKIP 0），Node **117 passed / 5 skipped**（5 条 POSIX 专属回归），quality/core/CLI integration 均通过；UTF-8 stdout/stderr 跨块解码与 POSIX detached 后代清理已补回归；visual 本机比对 **0/10**（3 张缺 CI 正典、7 张既有本机失配，既有 diff/new 与测前备份哈希一致），三张新候选留档 `target/acceptance/visual-candidates-20261128/`，测试前快照目录已恢复；显式执行的可选套件失败不再被误报为 `OBSERVED/0`，产物记录同源 commit/tree/dirty/hostPlatform，CI SHA 单列 ciCommit 与 provenanceMatches，并生成 `SHA256SUMS`，拒绝与宿主错配的平台命令执行；目录锁改为原子创建、未知即占用，仅按自身 runId 清理，不再递归删除未知锁；超时与 SIGINT/SIGTERM 走有界清理并取消后续套件；统一测试集已随 `216f131` 推送，首轮 CI run `46220832531` 暴露跨平台回归，修复记录见下。

### CI 跨平台回归修复（2026-11-29）

- Windows `docs --check` 归一化 CRLF/LF 后比较，避免 checkout 行尾差异误报，同时继续拒绝真实内容漂移。
- Linux runner 回归测试改用宿主平台与全平台 side-effect 套件，不再硬编码 Windows 参数。
- macOS 单实例并发竞态根因是 `bind` 返回 `EEXIST` 时未归类为 `AlreadyRunning`；首轮 listener 生命周期判断已纠正并撤回。
- 首轮 CI：dependencies 与三平台 quality 通过；snapshot 既有 7/10 通过，N6/N16/N19 缺正典并回传候选。第二轮 run `46222704557` 的 Windows/Linux/dependencies 成功，macOS 仍因 `EEXIST` 失败，snapshot 保持 7/10；新增错误分类回归后本地 fmt/Clippy `-D warnings`、Rust **802/0/11**、Node **118 passed / 5 skipped** 与 docscan 均通过。第三轮 run `46223685397` 的 Windows/Linux/macOS/dependencies 全部通过，唯一失败为 snapshot 7/10（N6/N16/N19 缺正典，候选已回传）。

### P2-4 金图正典闭环（2026-11-29）

- 从 run `46224223044` 的 Windows WARP 快照作业提取 N6/N16/N19 候选，完成 PNG CRC、650×440 尺寸与画面内容验收。
- 三张正典随 `34a3107` 提交，入库哈希与 CI base64 候选逐字节一致。
- 第四轮 run `46226703221` 全部适用 job success；snapshot **10/10（10 passed / 0 failed）**，P2-4 金图部分闭环。
- N14 真机补证：隔离同代候选 + 8 行直达夹具下 Ctrl+3–8 全部激活当前对应行；IME 组词期 Ctrl+1 因无法进入真实 IME 组词态记为阻塞，N17/N21 仍待补证。
- N17 真机补证：隐藏态 `Ctrl+Alt+G` 触发槽 1，日志与 Edge 地址栏均命中 `https://github.com/Yang-SH/dd-run`，面板未显示；测试标签与候选已清理。
- N21 真机补证：Remember 档离屏记忆位置 `(-500,-500)` 与 `(5000,5000)` 均被 clamp 到工作区内，窗口矩形与日志一致；本机单屏，副屏拖拽/混合 DPI 仍阻塞。

### P2 收口批：bench 复评、主链补证与发布说明（2026-11-27）

- **P2-5**：P1-2 候选隔离 APPDATA 完成 Recent 文件 Enter 与文本片段主链；片段写入后剪贴板序列号变化，记事本 `Ctrl+V` 往返按换行归一后 28 个 Unicode 码位与原文一致，原剪贴板文本恢复。
- **P2-6**：隔离 PATH 使用失败桩副本构造“IPC 探活真、查询失败、es 不可达”；连续 3 次 `ipc->es` 非空 error 后释放 client，下一次查询恢复 `channel=ipc` 并返回 30 条真实结果。真实 `es.exe` 未修改，Everything 桌面实例恢复。
- **P2-12 / A16**：隔离 APPDATA 恢复失效 path 的 canary 文件，日志出现“重新聚合首屏”，右列红字消失并恢复“直达”，无手动重启；原实例与真实数据哈希恢复。
- **P2-1**：复核 6 个 PR / 30 组 bench 中位数，绝对偏差 p50 0.7%、p90 3.0%、p95 5.2%、最大 6.6%，最大正向退化 +5.2%；2026-11-29 复核 `main` 分支保护 API 仍返回 404，继续保留 `continue-on-error` 观察。
- **P2-8**：发布说明内置扩展数最终为 5（System/Bookmarks 保留实现但停用），sidecar 清单提示由已移除的 `f ` 前缀改为 `Ctrl+F`，新增防漂移回归；Node **20/20**、`bash -n` 通过。同代 sidecar exe 变更后的新 `.sig` 真钥验签仍待 CI。
- **P2-2**：新增 frecency JSONL 汇总工具与 10 项 Node 回归（tools 全量 **32/32**，已纳入 CI `Node tool tests`），完成字段统一为 `min_days_complete`；`05225b3` 同代 release 候选写入首日真实样本。2026-11-29 复核观测进程已退出、PID `8176` 已被 `WorkBuddy.exe` 复用，连续七日时钟中断，待持久会话重启，任务未销项。
- **剩余口径**：未完善事项清单升 v1.70，剩余 **15 条执行任务（P0 0 / P1 9 / P2 6）**；P2-2 七日观测中断待重启，P2-3 已闭环，P2-4 方案级补证、P2-8 签名复验与 O15/O16 按前置继续推进。

### P2-11 frecency 观测埋点（2026-11-27）

- 新增默认关闭的 `DDRUN_FRECENCY_OBSERVE=1` 本地观测：Root 空查询激活前采集可见 Top5 与实际选中项，追加 `frecency-observations.jsonl`；分母为样本记录数，分子为 `hit=true` 记录数，Top5 构成与逐日样本量可由本地记录重算。
- 3 条 TDD 回归覆盖环境开关、Top5 第 5/6 项边界、Root/空查询门控、JSONL 追加及逐日/构成重算；Rust **799 passed / 0 failed / 8 ignored**，fmt 与 Clippy `-D warnings` 通过。数据仅本地、不上传；P2-2 七日观测已启动，待连续七个自然日样本齐全。
- 核对修复：纯空白查询按空查询计入；测试态禁用观测落盘；JSONL 写入移到命令分派之后，避免慢盘延迟激活。

### P1-2 发布链加固与候选构建（2026-11-26）

- 三平台构建 job 只构建、attest、上传候选；最终 `publish` job 逐产物核验 build attestation，生成并校验统一 SHA256SUMS，先 draft 上传全部资产，再统一 `--draft=false`，避免缺钥或单平台失败造成部分公开发布。
- `DDRUN_SIGN_KEY` 仅注入 Windows 密钥准备步骤与 publish 缺钥检查步骤，Linux/macOS/candidate-sums 不继承；构建/汇总 job 降为 `contents: read`，Windows 临时密钥文件 `always()` 清理。
- `package.sh` 仅 Windows 准备密钥，CI 模式缺 PowerShell 直接失败；`portable_zip.ps1` 使用成员白名单、拒绝额外文件，存在 `.sig` 时先用内置公钥验签；`.sig` 目录/symlink 归 `Invalid`。
- Node **19/19**、Rust **792 passed / 0 failed / 8 ignored**、fmt/Clippy、Linux/macOS all-targets check、YAML/脚本检查通过。无签名 Windows 候选成员、4 条哈希、search conformance、5 秒 GUI 冒烟、额外成员拒绝与有效 `.sig` 直打包均通过。
- 本地环境密钥与内置公钥不匹配，错误签名在 zip 前被阻断且未生成 zip/SUMS，失败产物随后隔离；三平台 CI 候选（Windows 含 `.sig`）与 provenance 仍待推送后验证，P1-2 保持未销项。

### CI 收口：P0-1 / P1-1 / P1-15 / P2-7（2026-11-26）

- run `45738965580` 所有适用 job success：Windows build/test/clippy/fmt/docscan/Node/search conformance、Linux/macOS、snapshot 与 audit 全绿；bench 按 PR-only 规则 skipped。
- P0-1 工具链测试环境隔离、P1-1 Windows 全门禁、P1-15 Unix socket 回归与 P2-7 `?` 页正典金图比对闭环。
- Unix runner 文件系统不支持 `RENAME_NOREPLACE` 时回退 `hard_link + remove_file`，保持不可覆盖语义；Linux/macOS socket 回归通过。

### P2-7 速查页键表补齐（2026-11-26）

- `?` 速查页补 `Ctrl+Backspace` / `Right` 中英双语说明，并纳入消费清单一致性回归；文件页按键行为不变。
- 新增 `?` 页快照测试；CI run `45736967383` 生成正典 `help_page.png`（22,584 B，SHA256 `C82A14F4F60C538F37B058E3A23AB6C90140702854A1173453344689E0CE5ED3`），既有六图哈希逐一一致，run `45738965580` 的 7/7 阻塞比对通过。
- 验证：Rust **791 passed / 0 failed / 8 ignored**，fmt / Clippy `-D warnings` 通过；Node 工具链测试父环境设置/不设置均 **4/4**。

### 审计修复批：激活回滚、单实例 fail-closed 与钩子会话（2026-11-25）

- **P1-14**：解附着失败不再只报错；先恢复原焦点/最小化态，再重试解附着并合并错误。
- **P1-15**：Unix 清理锁或运行时目录不安全时停止启动，不再降级多实例；listener 持续排空探活连接，隔离名缩短，补跨进程/socket symlink/短路径回归。
- **P1-16**：钩子只解挂 TLS 中仍属于自己的句柄，检查 unhook 返回值；会话注册/取消共用锁，终态清 sender/TID/active session。
- **P0**：Node 测试补父进程 `BASH_ENV` 隔离；sidecar 用户 Allow 的空钉扎版本 + 变哈希改为 fail-closed，并补回归。
- **文档**：修正签名降级/台账损坏验收口径、INDEX 测试基线与版本、实现可见性表述；披露签名与 Unix 删除 TOCTOU 残余风险。

### P0/P1 收口批：工具链隔离、sidecar Deny 与四项代码前置（2026-11-25）

- **P0-1**：打包工具链测试不再展开父进程 `process.env`，新增“调用方省略 `RUSTUP_TOOLCHAIN` 时不得继承”回归；父进程设置/不设置变量均 Node **4/4**，Windows CI 与 search conformance 待复跑。
- **P0-2**：首方 sidecar 的合法签名不再覆盖用户 Deny；抽出可注入验签公钥核心，新增 54 组合矩阵。Deny 同哈希 `Blocked`、变哈希 `Pending`，合法签名免同意与篡改 fail-closed 不回归；台账读—改—写与钉扎共用进程内事务锁。
- **P1-14～P1-17**：窗口激活复核前台 HWND，失败保持附着完成回滚并验证恢复；Unix socket 改 0700 私有运行目录 + bind 优先 + `O_NOFOLLOW` 限时 flock + 隔离后按 inode 复查；带修饰 Esc 双路径可录并消除钩子会话竞态；目标屏 DPI 换算、超小屏居中与物理位置存档落地。
- **验证**：`cargo test --workspace` **790 passed / 0 failed / 7 ignored**（Windows 新增 24 条，另有 9 条 Unix 集成测试待 CI 运行）；fmt、Clippy `-D warnings`、Linux/macOS `--workspace --all-targets` check、release build、Node 3/3、`bash -n`、docscan 全通过。Cargo.lock 零变化；未提交、未打候选包。

### 进度核对与剩余任务归并（2026-11-25）

- **剩余任务唯一入口**：`未完善事项清单` 升 v1.35，新增 P0/P1/P2 总表（2/17/12）与 §1.2 安全执行约束，逐项标明重要性、前置、完成判据和回滚要求；路线图、实施计划、INDEX 与 implementation 当前开放项同步。
- **新增 P0**：打包工具链 Node 测试在 CI 环境变量下 1/2（run `45570253472`，search conformance skipped）；首方 sidecar 合法签名路径早于用户 Deny 台账判定，与 D5 约束冲突。
- **验收口径**：正式真机计数保持平台 5 + ALTRun 6 组；ALTRun 提案级补证与 search 特殊失败分支另计，避免重复记账。
- **产出核对修正**：O14 改为已落地/P0-2 待修；A-33-08 限定为 A-33 唯一红线；开放腿统一使用 P1-2 同代候选包；N6 命中金图纳入 P2-4。本轮仅文档整理，未改产品代码。
- **安全执行红线**：新增隔离 APPDATA/VM、剪贴板与系统副作用恢复、禁止改名真实 `es.exe`、draft 候选不公开、密钥不入库等强制约束；不可回滚的操作禁止执行。
- **依赖顺序修正**：新增 P1-14~P1-17 代码前置与 P2-11 frecency 埋点，任务总数 31；代码前置先于 CI/候选，A16 恢复子腿单列，真机与观测再依赖同代包。

### Windows Release 工具链钉扎修复（2026-11-25）

- **修复：Release 的 1.98.0 钉扎被 `package.sh` 覆盖**——`release.yml` 设置 `RUSTUP_TOOLCHAIN=1.98.0-x86_64-pc-windows-gnu`，但打包脚本硬编码 `cargo +stable-x86_64-pc-windows-gnu`；现改为优先使用 `RUSTUP_TOOLCHAIN`，未设置时保持 stable-gnu。
- self-contained 链接器目录按选中工具链名推导，避免 rustc 与链接器代际错配；`rust-toolchain.toml` 与 `.cargo/config.toml` 注释同步当前 CI 口径。
- 新增 `tools/package-toolchain.test.mjs`，本地 Node **2/2**、`bash -n tools/package.sh` 通过；CI Windows check 新增阻塞步骤，首跑在父进程 `RUSTUP_TOOLCHAIN` 已设置时暴露测试环境隔离缺陷（见上节 P0）。

### N15 跨平台门控与刷新窗口修复（2026-11-25）

- **修复：N15 唤起测试未加 Windows 门控**——刷新判定抽为纯函数，平台/根页/Apps 启停/聚合态/30 秒边界由跨平台测试矩阵覆盖；Windows 行为测试补 `#[cfg(windows)]`。
- **修复：宿主与 Apps 双重 30 秒时钟**——宿主 N15 窗口改用最近聚合完成时刻 `aggregation_completed_at`，与扩展 `enumerated_at` 对齐，避免首次到期唤起只重聚合、实际跳过枚举而需第二次唤起；`aggregation_started_at` 保留作耗时观测。
- TDD 先补缺失判定函数与完成时刻字段的红态，修复后新增 3 条回归；Rust **766 passed / 0 failed / 7 ignored**，fmt 与 clippy `-D warnings` 通过；Linux/macOS `--all-targets` check 通过。

### N14 ? 输入消费修复（2026-11-25）

- **修复：`?` 在非空根页、嵌套页与 IME 组词期被吞**——仅在根页空查询且非 IME 时消费 Text 事件并打开速查页；其余场景保留给 TextEdit。
- TDD 三类反例先红，修复后空根页正向 + 非空/嵌套/IME 反例共 4 条回归全绿；Rust **763 passed / 0 failed / 7 ignored**，fmt 与 clippy `-D warnings` 通过。协议/清单零改动。

### N20 搜索历史开关修复与 A11/A12 验收（2026-11-25）

- **修复：关闭搜索历史时未清空既有记录**——真机发现配置已关闭但 `history.json` 仍保留；新增回归测试并修正清空方向，开启时保留、关闭时清空。三关 **759 passed / 0 failed / 7 ignored**。
- **A11 闭环**：清空按钮删除历史且 `Ctrl+↑` 不再回填；关闭开关清空、开启保留均通过。**A12 部分**：`?` 速查页 Esc 返回根页通过，IME 组词腿保留。ALTRun 部分验收 7 → **6 组**。
- 修复后测试包 `dd-run-0.3.0-portable.zip` = **4,625,993 B**，SHA256 `ecef3da9d6a3bbf26880bd7f268b94a65b1fd92c00679703d83303f895379837`；未配置签名密钥，仍不含 `.sig`。

### P0 文档收口与完整测试包重打（2026-11-25）

- **验收账目校准**：ALTRun O17 真机验收改判通过，部分腿注明已过子项；路线图真机计数当时统一为平台 5 + ALTRun 7 组（**中间快照，随后 A11 闭环改为 6 组**），O15 winget 运维与 O16 宿主 exe 签名拍板作为决策/运维尾部 2 项另列。CI bench 注释补入真实 PR 成功样本，删除已失效的“零 PR 数据”依据。
- **完整测试包从零重打**：`cargo clean` 清理 81.6 GiB 缓存后，以 Rust 1.98.0 Windows GNU 构建 `dd-run-0.3.0-portable.zip`（4,626,001 B；宿主 9,268,736 B / sidecar 859,136 B；SHA256 `e504e104c3c64fa585c41a39e6665a7eb30ebf6e6e2e7ad7d86f99985260ba87`）。未配置签名密钥，包内不含 `.sig`；zip 三个成员逐项哈希一致，search conformance 与 sample roundtrip 均通过。
- 本次仅文档、CI 注释与构建产物变化，未改产品功能代码。

### A10/A20 隔离验收部分记录（2026-11-25）

- **导出通过**：新打 portable 包在独立 APPDATA 预置自定义命令、置顶与多行片段，设置页导出成功；备份含业务数据和 `exported_from=0.3.0`，且不含 `autostart` / `panel_size` / `panel_last_pos`。
- **导入确认待人工**：清空业务字段并写入机器态哨兵后，Computer Use 多次点击“确认导入”未触发应用逻辑，日志无导入记录；A10/A20 保持部分完成。常驻实例已恢复，配置 SHA256 与测试前一致。

### 审计修复批：N15 唤起刷新、Ctrl+Backspace 门控与 O15 winget 产物（2026-11-24）

- **N15 应用索引时效性**：面板在 Windows 根页唤起且 Apps 启用时，若距上次首屏聚合已满 30 秒则触发重聚合；窗口内不重复刷新。聚合完成阶段只补写缺失的发起时刻，不覆盖重聚合开始时间。
- **Ctrl+Backspace 门控**：仅在文件搜索页消费该组合并回退路径；非文件页保留给 TextEdit，恢复删除前词的正常编辑行为。
- **O15 winget 产物**：默认资产改为真实的 `dd-run-<ver>-portable.zip`；`NestedInstallerFiles.RelativeFilePath` 模板化为 `dd-run-<ver>.exe`，`PortableCommandAlias` 保持 `dd-run`；version manifest 补 `DefaultLocale: en-US`，真实 v0.3.0 SUMS 生成的三件套通过 `winget validate`。
- 验证：新增 7 条 Rust 回归测试与 2 条 Node 生成器测试；`cargo test --workspace` **758 passed / 0 failed / 7 ignored**，fmt 通过，clippy `-D warnings` 退出 0，Node O15 测试 **2/2**。

### 文档口径校正（2026-11-24）

- README 中英默认热键同步为 `Alt+Space`，便携包体积更新为 9,244,672 B（约 8.82 MiB），入口命名与 search-file v3.14 对齐。
- optimization-plan 的 O5-a/O5-b/O5-c、O6 与 O7 状态按当前实现回写；security-audit 摘要、设置排版 V-1~V-7 验收状态与 implementation 的 LRU 陈旧段同步修正。

### 金图版本钉扎（2026-11-23）

- **修复：发版 bump 触发 UI 金图漂移**——`v0.3.0` 版本号提升后 `settings_appearance` 金图因右上角版本徽标换字失配（34 px）；版本串属元数据、金图职责为布局/排版回归，故将设置页版本徽标改经 `ui_version()`，**测试态读取快照钉扎值**（`SNAPSHOT_UI_VERSION = 0.2.1` = 金图正典生成代），生产路径仍读 `CARGO_PKG_VERSION`，显示零变化。
- 效果：后续发版 bump 不再需要重生成金图；金图文件零改动，CI snapshot job 全绿（run 45194163268）。
- 测试 751/0/7 不变；扩展协议零改动、lock 零新增。

### ALTRun 对照优化波次一（2026-11-21）

- **system 扩表（N7）**：新增「Windows 设置」入口（嵌套页 52 条设置页直达，页内搜索按标题/slug 过滤）、「清空回收站」（`SHEmptyRecycleBinW` 直调，二次确认门禁）与音量/媒体键 ×7（静音切换/音量加减/播放暂停/上下曲/停止，`SendInput` 虚拟键注入）；命令表去 `OnceLock` 缓存（顺带修复语言切换后标题冻结的隐患，unix 分支同步）；windows-sys 新增 `Win32_UI_Input_KeyboardAndMouse` 特性位（无新依赖包）。
- **书签扩面（N9）**：书签源从 Chrome / Edge 扩至 **Brave / Vivaldi**（四家 Chromium 系；Windows 与 macOS / Linux 同构路径，扫描清单抽取为可单测纯函数）。
- **屏蔽此应用（N13）**：应用行右键新增「屏蔽此应用」——显示名追加进用户屏蔽名单（N2 通道）并即时重聚合生效，toast 引导设置页恢复；含逗号显示名拒绝、重复追加幂等；文件行右键菜单行为零变化。
- **应用索引时效性（N15）**：应用列表缓存改 30 秒窗口门控重枚举——**新装应用免重启**（原 `OnceLock` 须重启宿主才可见）；枚举 panic 的负缓存恢复口径同步放宽（窗口期满自动重试，不再依赖重启）。
- **URL/路径直达（N10）**：输入 `https://…` 或盘符/UNC 路径时聚合尾部出现「打开 …」直达条目（裸域名刻意不识别，防版本号/文件名误报）；URL 走 S-03 白名单、路径走「双击等价」执行；右键提供复制链接/路径。
- **winget manifest 生成器（O15）**：`tools/gen-winget-manifest.mjs`——从 Release 资产（含 `SHA256SUMS.txt` 行提取）确定性生成 winget-pkgs 三份 manifest yaml，全部入参 fail-fast 校验；向 winget-pkgs 提交 PR 属运维腿。
- 行为变更面：系统扩展顶层命令 5 → 14（新增项带「系统」/「音量与媒体」分组）；应用行右键菜单尾部新增独立分隔组「屏蔽此应用」；书签扩展描述文案更新。扩展协议 v1.0 契约零改动、lock 零新增依赖包。

### ALTRun 对照优化波次二（2026-11-21，前五项：N6 / N8 / N14 / N19 / N21）

- **匹配高亮（N6）**：搜索命中字符在标题行按强调色高亮——title 直接命中（nucleo `Pattern::indices` 二遍算，评分热路径零变化）或拼音命中（`pinyin_spans` 映射回源汉字，`jsq` 命中「计算器」逐字高亮）；空查询 / 嵌套页 / fallback 恒不高亮（既有 6 张金图字节安全）。本机 bench 噪声记档，趋势判定交 CI。
- **计算器增强（N8）**：新增数学函数 18 个（`sqrt/abs/round/floor/ceil/exp/ln/log/sin/cos/tan/asin/acos/atan/min/max/pow/mod`，域错误统一提示）、进制字面量（`0x`/`0b`/`0o`）、进制转换（`255 in hex` / `0xff in dec`，非负整数）、日期运算（`today` / `now` / `today ± N day|days|d|week|weeks|w`，带星期后缀）。
- **面板键位扩展（N14）**：`Ctrl+1..9` 直开可见列表第 N 行（越界 no-op）；`Ctrl+Enter` = 应用/文件/路径副标题「打开所在位置」、URL「复制链接」、其余复制文本——右键同款动作的键盘可达路径；IME 组词期守卫（复用 R-22 口径）。
- **自定义命令增强（N19）**：关键词支持**逗号分隔多关键词**（任一段可命中；条目 id 锚定主关键词，执行/删除按主键匹配）；path 型命令失效检测（聚合副标题「路径不存在」提示 + 执行时拒绝）；右键「存为自定义命令」（文件/网页行 → 设置卡预填，不静默写配置）。
- **面板位置记忆（N21，opt-in）**：设置 → 常规新增「唤起位置」——默认「鼠标所在屏居中」（基线行为逐位不变），可选「记住上次位置」（隐藏时落盘、唤起按所在屏工作区 clamp 恢复，失败回落居中）；位置存档属机器态随导入导出剥离，定位模式属用户偏好随迁移。
- 行为变更面：文件/网页行右键菜单尾部新增「存为自定义命令」；自定义命令关键词含逗号时按段解析（旧单关键词配置零迁移）。扩展协议 v1.0 契约零改动、lock 零新增依赖包。波次二余 N11（空查询首屏）/ N20（搜索历史）/ O17（更新下载校验）随下批。
### ALTRun 对照优化波次二真机走查 + 修复批（2026-11-22）

- 五项真机腿走查全过（N14 键位 / N21 位置记忆 / N8 calc 六类 / N6 高亮五态 / N19 命令增强三腿；IME 组词态与副屏腿条件受限记档，详见方案文档附录 C.1）。
- **修复：URL/路径直达条目运行时惰性（N10，波次一缺陷）**——注入原挂在聚合重建（仅启动/配置脏时发生、查询恒空），直达条目实践中永不出现；现按查询逐键维护（`set_direct_item` 自足重算，含同查询早退路径的索引越界 panic 修复，回归单测 ×2）。
- **修复：`Ctrl+Enter` 定位门控失配（N14）**——文件搜索页行与直达行按副标题路径形态定位（原按「应用/文件」类别门控，真实行型误落复制文本）。
- **修复：「存为自定义命令」真实行型不可达（N19）**——直达行右键菜单补挂转存项（URL/路径按形态预填）；文件行动作改类别缺省 + 路径形态兜底门控。
- 行为变更面：URL/路径直达条目实际可用（随查询动态出现，右键含转存）；文件行与直达行 `Ctrl+Enter` 行为从复制文本改为打开所在位置。测试 706 → 708（+2 回归单测），三关全绿、lock 零新增。

### ALTRun 对照优化波次二收口批（2026-11-22：O17 / N11 / N20 / N14 `?` 速查页）

- **更新下载 + SHA256 校验闭环（O17）**：关于卡在「有新版本」态新增「下载新版」——系统 curl 下载便携 zip 至 `cache/updates/` 并同步拉取 Release 附着的 `SHA256SUMS.txt` 比对校验（SHA-256 纯函数实现，NIST 标准向量单测锁定，零新增依赖）；校验通过 → 打开所在目录 + 指引「解压覆盖即完成更新」（**不做自替换**，承原案边界）；失败清理半截文件并 toast 可读原因。`check_updates` 默认关不变。
- **空查询首屏（N11）**：新增「置顶」分组（应用/命令行右键「置顶/取消置顶」——apps 行按显示名片段键、其余按稳定 id 键两族策略，上限 20 淘汰最旧）与「最近文件」分组（`Recent` 目录 `.lnk` 按修改时间降序前 10，30 秒门控枚举；标题去扩展名、Enter 直接打开——零 COM 不解析快捷方式目标，失效条目静默剔除）；置顶属业务态随设置导出迁移。
- **搜索历史（N20）**：`Ctrl+↑/↓` 回填最近查询（根页；空框或历史回填态触发，手输内容一律不劫持；↑ 更旧 / ↓ 更新、越过最新回空框）；历史存独立 `history.json`（去重置顶、上限 50；个人态不随设置迁移）；设置 → 搜索新增「搜索历史」卡（记录开关默认开 + 清空按钮；关闭 = 停止记录并清空既有）。
- **键位速查页（N14 子项）**：根页空框输入 `?` 打开键位速查页（zh/en 双语静态键表 13 行，Esc 返回；一致性单测锁定键位 ⊆ page_keys 消费清单）。键表已收录 Ctrl+1..9 / Ctrl+Enter / Ctrl+↑/↓。
- 行为变更面：根页右键菜单尾部新增「置顶/取消置顶」（自定义命令菜单同步补挂）；搜索框空框 `?` 进入速查页；i18n 键表 198 → 219 键。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 708 → 726（+18），三关全绿；真机腿待录（各项落地注记）。

### 加固点批（2026-11-22：B-①～⑤，承对照分析 v1.1 §3.2/§3.3）

- **显式保存差异化 fsync + 滚动备份环（B-①）**：设置保存与备份导出改 durable 写（tmp `sync_all` 后 rename，崩溃窗口压到零；高频的面板尺寸/位置落盘保持快速写——按频率分层）；`custom_commands` 变更时自动把旧配置轮转进 `config.json.bak.1..3`（无变更不触发；任一时刻可回退最近三次含命令变更的旧配置）。
- **保存审计 + 骤降恢复（B-②）**：显式保存落审计日志（字节量/命令条目数/耗时，可从 dd-run.log grep「保存→为空」窗口时间线）；启动时检测自定义命令较备份环最新档骤降（不足一半且备份非空）→ toast 指引；设置页「导入 / 导出」卡新增「从上次备份恢复」（两步确认；走既有导入应用链，机器态保留本机现值）。
- **warm_capacity 临界实时提示（B-③）**：设置卡动态显示「已装扩展 N 个 / 保活容量 M」，N ≥ M 追加建议调大容量警告（纯展示防呆；默认值 8 / 范围 1–16 不变——内存基线口径）；补池回归单测固化「单归还单驱逐」约束（LRU 级联驱逐观察项的机制防线）。
- **失效直达行右列标记（B-④）**：path 型失效的自定义命令行右列新增 danger 色「路径不存在」标记（数据层结构化 "invalid" tag 判定，语言切换安全；执行拒绝 toast 双层保留）。
- **conformance section 机检（B-⑤）**：`--conformance --extensions-dir <dir> --ext-id com.ddrun.filesearch` 新增顶层命令与页面 items 的 `section` 非空断言（N10 走查踩坑固化——宿主兜底仅容错非契约；search 为 sidecar，须先装配扩展目录）。**id 口径修正（2026-11-22 核对轮）**：初版误写为不存在的 `com.ddrun.search`，致断言恒不触发，已改为实际 id 并本机实跑；CI conformance smoke 已补挂 search 腿（装配清单 + `dd-ext-search.exe` 后走 `--extensions-dir`，**观察态** `continue-on-error`，转阻塞判据见未完善事项清单 §3.5）。
- 行为变更面：设置页导入/导出卡新增「从上次备份恢复」按钮（两步确认）；预热容量卡新增动态容量提示；失效直达行右列红字标记。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 726 → 733（+7），三关全绿；真机腿待录。

### 文件搜索目录导航（N12，2026-11-22；权威口径 search-file.md v3.14）

- **目录浏览**：文件搜索结果页搜索框输入真实存在的目录路径（尾部 `\` 可省）→ 列出该目录**直接子项**（纯本地 `read_dir`，上限 30，按名称排序；Everything 不可用时目录浏览仍可用）。
- **进入目录**：目录行 `Enter` 语义由「资源管理器打开」改为「进入该目录继续浏览」；文件行 `Enter` 打开行为不变，「打开目录本身」保留于右键「显示所在目录」。
- **辅助键位**：`Ctrl+Backspace` 删除最后一段路径（退到根再按即清空查询）；`Right` 把选中行名追加进路径（目录自动补 `\`；仅路径浏览形态生效，自由文本态保留光标移动）。
- 行为变更面：文件搜索页 `Enter` 在目录行上不再打开资源管理器（改进入浏览）。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 733 → 735（+2），三关全绿。**修复（2026-11-22 真机腿）**：宿主侧目录键门控的 ext id 曾误写为不存在的 `com.ddrun.search`（目录 `Enter` 与 `Ctrl+Backspace`/`Right` 全部静默不生效），已改用 `com.ddrun.filesearch` 常量并加清单防漂移单测（测试 → 745）。

### 命令热键（N17，2026-11-22：第二热键基建）

- **命令热键（≤3 槽）**：设置 → 常规新增「命令热键」卡——为自定义命令绑定全局组合键（最多 3 个），按下即直接执行（面板隐藏时亦生效）；录制复用既有捕获模态，对话框内选择目标命令并校验（关键词命中 / 组合键冲突 / 槽位上限）。
- **第二热键基建**：热键线程槽位化——面板唤起热键（slot 0）注册协议逐位不变，命令槽（slot 1..3）批量重注册走独立消息（generation 配对）；非 Windows（global-hotkey）同构实现；绑定属机器态随导入保留本机现值（组合键占用属机器环境，导出物含字段供参考）。
- 行为变更面：设置 → 常规新增「命令热键」卡。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 735 → 738（+3），三关全绿。

### 窗口切换器（N16，2026-11-22：新内置扩展）

- **窗口切换**：新增第 7 个内置扩展「窗口」——列出可见顶层窗口（z-order 前 50；过滤工具窗与 UWP 幽灵窗口），模糊 / 拼音搜索（中文窗口标题天然可拼音命中），`Enter` 一键切换（最小化窗口先还原）；副标题显示所属进程名。
- **边界**：提权（管理员）窗口的切换会被系统 UIPI 拒绝 → toast 降级提示；窗口图标 v1 为占位 glyph；仅 Windows 构建（非 Windows 构建下该扩展为空表）。
- 行为变更面：首屏新增「窗口」分组；README 内置扩展计数 5 → 7（回填书签与窗口切换器）。扩展协议 v1.0 契约零改动、lock 零新增依赖包（windows-sys 新增 Threading / Dwm 特性位）。测试 738 → 740（+2），三关全绿。

### 文本片段（N18，2026-11-22：一档）

- **片段库**：设置 → 常规新增「文本片段」卡——保存常用文本（名称 + 关键词 + 多行正文，最多 200 条 / 单条 ≤5000 字符）；面板内搜索片段（名称与关键词均参与匹配），`Enter` 复制到剪贴板；右键提供复制 / 删除。
- **边界**：`;keyword` 全局展开（任意程序中触发）维持缓办（输入伪造面）；占位符与批量导入不做。
- 行为变更面：设置 → 常规新增「文本片段」卡；首屏新增「片段」分组。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 740 → 743（+3），三关全绿。

### 代码签名评估记档（O16，2026-11-22：无代码）

- 宿主 exe 代码签名信任链评估记档入 docs（`code-signing-evaluation-2026-11-22.md`）：SignPath OSS（开源免费，建议首选）vs Azure Trusted Signing（备选）六维对照 + `release.yml` 签名插入点草案；**采不采纳由维护者拍板**。现有扩展 ed25519 `.sig` 与 GitHub attestation 信任链零改动、并行不悖。

### 全局热键默认值 Alt+Space（2026-11-23）

- **默认值切换**：全局唤起热键由 `Win+Alt+Space` 改为 **`Alt+Space`**（`HOTKEY_MODS_DEFAULT` 由 `0b1001` → `0b0001`，主键 `VK_SPACE` 不变），对齐 ALTRun 默认唤起键。**只影响新装 / 配置字段缺失或非法**；已存在用户配置原样生效（不迁移），需要时用设置页「恢复默认」一键切换。
- **R-21 语义拆分**：系统保留组合黑名单由四组合收为三组合（Ctrl+Esc / Ctrl+Shift+Esc / Alt+F4，仍「建议更换」+ danger 警示色）；Alt+Space 移出黑名单，捕获对话框改中性接管说明（`set.hotkey.warn_takeover` + accent，不劝阻）——注册成功后 Windows 把整个组合从投递链路摘除，其他程序的窗口系统菜单自然不再弹出（真机两轮对照实测，无需 LL 钩子 / 子类化）。
- **文案同步**：两处捕获回落提示的示例组合由 Alt+Space 改为 Ctrl+Esc；托盘 tooltip 兜底 = `dd-run — Alt+Space`。
- 行为变更面：新装用户默认唤起键改变；所有应用失去 Alt+Space 窗口菜单（由 UI 文案明示）。扩展协议 v1.0 契约零改动、lock 零新增依赖包。测试 745 → 746（+1），三关全绿；真机腿见下方 v1.4 修复——本机回落捕获下 Alt+Space 无法录入的前提已解除（不再须先「恢复默认」）。

### 修复：回落捕获下 Alt+Space 仍无法录入（2026-11-23）

- **根因**：本机低级键盘钩子（`WH_KEYBOARD_LL`）被安全软件拦截 → 捕获恒回落 egui 应用层路径；此时按 Alt+Space 被 Windows 解释为「弹出窗口系统菜单」，Space 键不送达 egui，候选永远不成立（此前提案记为「本机不可达，须用『恢复默认』绕过捕获」）。
- **修复**：捕获期临时注册独立 `RegisterHotKey` 接管键（id `0xDD05`，Alt+Space），借 Windows 注册即摘除投递链路的机制把该组合改投热键线程 → 新增 `HotkeyEvent::CaptureCombo` 落候选，对话框正常显示 keycap + takeover 中性说明，「保存」照常走 seq 确认流。捕获结束即注销；slot 0 当前已是 Alt+Space **且注册成功**时不重复注册（由 Toggle 翻译候选），启动注册失败时仍注册接管键（此时没有 Toggle 可翻译）；真实注册前先注销接管键，避免 `ERROR_HOTKEY_ALREADY_REGISTERED` 自锁。回落提示文案同步改为「Alt+Space 可录」。
- 行为变更面：仅捕获期间（≤30s）其他程序的 Alt+Space 窗口菜单会被临时接管；非捕获态零变化。扩展协议 v1.0 契约零改动、lock 零新增依赖包。新增 5 条单测（workspace 751/0/7），fmt / clippy / 测试三关全绿；真机腿已于 2026-11-24 全部通过（7/7）。

### 质量门禁：协议 fuzz 转阻塞（2026-11-23）

- **夜间 fuzz job 转阻塞**：`.github/workflows/fuzz.yml` 摘除 `continue-on-error`（job 名去 observation）——此后夜间 fuzz 失败会标红，不再静默。
- **验收实证**：自 2026-10-31 绿灯首跑起算连续 **20+ 夜零 crash**（gh 实查 11-12 → 11-23 连续 12 夜 schedule 全 success）；单轮执行量 `Done 19,279,144 runs in 601 second(s)`（decoder，≈1.93×10⁷ ≥ 10⁷ 阈值，envelope 同轮同门）。
- **search sidecar conformance 转阻塞**：`ci.yml` Windows `check` job 的 search 装配 conformance 步摘除 `continue-on-error`——首方文件搜索 sidecar 的结构合规自此为阻塞门禁（判据按连续两次 main 运行全绿折算，仓库零 PR run 的口径修正记档于清单 §3.5）。
- 行为变更面：无用户可见变更（仅 CI 门禁加强）。扩展协议 v1.0 契约零改动、lock 零新增依赖包；测试 751/0/7 不变。

## [0.3.0] - 2026-11-23

### 发布摘要（自 0.2.1 起的变更）

- **质量与安全门禁（波次① / S1 收口）**：`cargo-deny` 许可证 + bans 门禁直接阻塞进 CI（`deny.toml` = 实测最小允许集）；协议 fuzz `fuzz/` 独立 crate 双 target（decoder / envelope，断言永不 panic）+ 语料 20 枚 + 每夜 fuzz job（七夜零 crash + 单轮 ≥10⁷ 次执行已于 2026-11-23 验收，job 转阻塞）；列表虚拟化经专项 bench 判定**永不立项**（panel 逐行绘制实测 3.88 ms ≤ 8 ms/帧）；security-audit 验收草案唯一未勾项回写勾销。
- **结构重构（refactor-structure 批次 A–E，逐批纯搬运证明）**：批次 A platform 目录化（8 子模块，paths / shell 拆为可单测单元——落库时漏登 CHANGELOG，本段核对轮补载专节）→ B aggregator 目录化 → C theme 目录化 → D 命名消歧三组重命名 → E `dd_gui::` lib 内自引用清零（257 处 / 46 文件）；≥800 非空行单文件 8 → 6，三关 679/0/7 逐批守恒、release 产物零漂移（批次 B +512 B / +0.005% 符号量级，字节级如实记档）。
- **工程与回归基建（改进分析批次 A–D / B1–B4 / C1–C5）**：构建可复现（`rust-toolchain.toml` 钉扎 MSRV）+ workspace 版本继承单点 + 发布产物 SHA256SUMS / build provenance 链；三平台 clippy 同门禁 + 非 Windows 字体发现 + 写盘失败注入去 OS 权限化；UI 快照金图 6 张（kittest，布局 / 间距 / 配色回归自此机器判定）+ docscan `--write-index` + git-cliff Release body + 契约「实现现状」注断言化 24 处；PaletteApp 六片拆分（像素级零行为证明）+ 首屏流式聚合（先到先渲染）+ 错误三边界（thiserror）+ 设置前向兼容 + 协议死字段收口。
- **性能与功能增量（P2-4.5 / P2-5.1–5.7）**：criterion 四组 bench + CI 趋势回归 job（PR base vs head，>20% 退化判红，观察模式）；使用频次 frecency 排序（`usage.json` + 设置页使用数据卡）；检查更新（GitHub Releases 比对，系统 curl，零新依赖）；日志落盘 + 诊断卡（导出单 JSON 诊断报告）；`--ext-new` 扩展开发脚手架（一键生成 7 件 + conformance CI 模板）；`.cargo/config.toml` 去 `build.target` 钉扎（Linux/macOS 贡献者开箱即用）。
- **跨平台兑现（S3 并行腿）**：内置扩展 bookmarks / apps / system / shell 的 macOS / Linux 真实现（TODO ×4 清零）——书签 Chromium 路径、`/Applications` 与 `.desktop` + PATH 扫描、pmset/osascript 与 systemctl/loginctl 命令表、终端模拟器回退与 `$SHELL` 无头执行；S-06 危险命令确认门跨平台承接；新增 unix 面单测 18 条随 linux/macOS 门禁执行，Windows 分支零字节改动。
- **文档纪律（docscan 二阶段 / O13）**：行号锚基线 157 处重测、107 处清为「文件 + 符号名」锚，机检覆盖 3 → 30 份非豁免文档 0 锚全绿（证据型报告四类豁免）；文档一致性收口门进 CI + 便携包产物链单一来源（`portable_zip.ps1`）随早期节入库。
- **CI 基建**：main 自 10-25 因 runner 镜像漂移两连红 → 三层根因逐层剥离修复（R1–R10 攻坚：self-contained CRT + 工具链钉 1.98.0 + choco mingw-w64 dlltool 路由 + 非 CRT 导入库 shim）全绿恢复；金图正典迁移 CI runner（WARP 文字光栅化漂移处置）；snapshot job 观察期结束转阻塞；fuzz 夜间观察 job 上线。
- **随批修复（2026-10-16 真机反馈）**：回车启动应用后面板滞留（在途期间 30 ms 重绘驱动）、滚动后重开面板不回顶、嵌套页改查询后不回顶——三项用户可见修复。
- **升级注意（行为变更面）**：日志默认落盘 `%APPDATA%\dd-run\logs\`（级别 Info，滚动 5×1 MB）；面板首屏改先到先渲染（快扩展不再被慢扩展扣住）；设置页新增「使用数据重置」「打开日志目录 / 导出诊断报告」「检查更新」卡（启动时检查**默认关**，便携工具隐私优先）；使用频次数据落 `usage.json`（仅本机，可重置）；无破坏性变更，扩展协议 v1.0 契约零改动（清单 `icon` 字段进入弃用注记：解析兼容保留、宿主不消费——manifest-schema §5）。

### 面板呈现环境诊断深查（2026-11-01）

- **三栈取证**：三条二进制（0.2.1 装机版 glow / 10-25 产物 wgpu / HEAD 构建 glow）× GDI CopyFromScreen + PrintWindow(PW_RENDERFULLCONTENT)（双法三二进制全白）+ CUA 截屏（0.2.1 轮，白）；DWM 非 cloak、窗口位置正确、聚合正常（1235 命令）、panic 零——批次 D 记档的「环境级 OpenGL 呈现问题」归因修正为**呈现/合成层环境问题（MPO 硬件覆盖层首嫌，双渲染管线共性）**；kittest/wgpu 离屏全绿维持「非渲染栈代码问题」判定。
- **wgpu 谜底（踩坑记档）**：`target/x86_64-pc-windows-gnu/release/` 为 P2-5.7 去 pin 前旧产物位——10-25 的 `--all-targets` 构建经 dev-deps 特性统一使 eframe 双渲染器（`Renderer::default() = Wgpu`）；**HEAD 真产物在 `target/release/`**，启动验证须用新位。
- **波次④影响不变**：本机腿仍待人眼 oracle 分叉（MPO 提升成功 = 用户可见 → 用户会话解锁；覆盖层故障 = 驱动回滚 / MPO 禁用方向修复）。
- **因果取证（同日续，排除法）**：AMD 驱动包（DriverStore 全量枚举 ~20 包）与 IDD 三件（GameViewer ×2 / Oray）均 ≤ 5-17 落盘、早于 10-07 正常期（排除）；热修 5-17 → 10-15/16 半年空档后连装三更新（**KB5127647/48 = OS 安全更新、KB5127690 = .NET**）= 破坏窗口内 OS 质量更新面唯一变量（其余窗口内更新为 Defender/PowerShell/MSRT 等非显示链面）、**最优因果候选**；修复候选 = 逐个 `wusa /uninstall` 卸载或 MPO 禁用（`OverlayTestMode=5`）——系统级，待维护者执行 + 人眼 oracle 终审。
- **Duplication 探针尝试（time-boxed，已放弃；核对轮口径修正）**：自建 DXGI Desktop Duplication 探针（Rust + windows crate，%TEMP% 零仓库改动）——**有证据的发现**：面板开启、查询光标持续闪烁的 ~30s 窗口内零帧（逐轮 HRESULT 确认 WAIT_TIMEOUT）= **面板内容（含光标闪烁）未达桌面合成**——与 GDI/PrintWindow/CUA 三栈白帧构成四个独立 API 族的一致证据；**无证据而撤回的声称**：「连 Start 动画都零帧 → API 整体失聪」——对照腿因按键投递两次失败（`activation_failed`）从未发生，不成立；探针路径放弃，decisive oracle = 人眼。
- **扫描输出测定（对照腿复活探针后的决定性发现）**：`start calc` 开窗触发帧事件但**帧内容 = 全屏平坦暗灰**（无任何窗口内容；BGRA8 非 HDR）；DXGI 拓扑实证 RX 580 唯一 attached 输出即探针目标、GameViewer IDD 无 DXGI 输出 → **本地 scanout 与桌面合成断裂**（OS 级全机性；合成层正常——用户正常交互）→ dd-run 面板白帧 = 合成内的应用级 present 失败、与 scanout 断裂相互独立；用户视角（极可能远程读合成）与四栈捕获同源 → **面板白帧对用户视角同样成立**；波次④解锁 = KB 卸载 / MPO 禁用后以四栈捕获复测（无需本地屏）。

### 面板白帧修复闭环 + 批次 D/E 真机冒烟补齐（2026-11-01）

- **修复（MPO 禁用，维护者选定先试）**：`HKLM\SOFTWARE\Microsoft\Windows\Dwm\OverlayTestMode=5` + `HKLM\SOFTWARE\Microsoft\Windows\DxgKrnl\DisableOverlays=1` 双值 UAC 提权写入并回读验证——执行前口径核验：本机实为 **Win11 25H2（build 26200）**，经典值在 24H2+ 已不可靠（Winhance #494），25H2 主效值 = `DxgKrnl\DisableOverlays`，双值并写；删值 + 重启即回退。
- **四栈复测（3 绿 1 残）**：GDI CopyFromScreen（distinct 85 / white 0.3%，修复前 99.3% 白）、PrintWindow FRC（86 / 0.5%）、CUA 窗口截屏（2763 完整内容）三栈见面板内容 + 全屏 GDI 对照 1357 色 = **合成层疾病解除、波次④解锁**；DXGI duplication 全屏纯黑 = 本地 scanout 断裂残病仍在（形态由平坦暗灰变异为纯黑），独立于应用级 present、不阻塞远程操作视角（本地物理屏恢复需求保留 KB 卸载候选）。
- **批次 D/E 冒烟五腿全绿（§6.3 余腿）**：热键唤起逐坐标吻合 + 方向键选中跟随 / Enter 执行三证（toast「已写入剪贴板」+ 剪贴板实测「= 2」+ usage 双计数）/ Esc 隐藏与设置页返回（与 `GoBack` 语义逐字吻合）/ 设置页外观与扩展卡全渲染（与 config.json 逐项一致）/ Ctrl+F 本机按设计优雅降级（文件搜索扩展缺位 toast）。清场复原：usage.json 还原、常驻 0.2.1 重启、config.json 零触碰。

### 面板白帧复发记档——MPO 禁用修复失效再确认（机制未知）（2026-11-02/03）

- **复发**：O5-a 本机走查执行中发现面板白帧回归——修复注册表值在位（`Dwm\OverlayTestMode=5` / `DxgKrnl\DisableOverlays=1` 存活）+ 应用日志零渲染错误（应用自认在渲染）而三栈复白（GDI CopyFromScreen 99.3% 白 = 修复前同值形态）。
- **根因机制未知（初判 hiberboot 已否证）**：System 事件日志 Kernel-Boot Event 27 直接证据——11-02 19:58 引导类型 **0x0（完整冷启动）**，与 11-01 08:11 修复引导同型（近四次引导全 0x0），且当日无睡眠/唤醒事件 → 「快启动致驱动值不重读」假说不成立；两日同条件（冷启动 + 值在位）而昨日绿（复测距引导 12 分钟）/ 今日白（首测距引导 3 小时），差异无解释。
- **跨二进制 A/B 对照**：0.2.1 装机件全新实例同白（GDI 99.3% / PrintWindow 99.6%）——疾病为环境级、非构建特异（与 2026-10-31 A/B 结论一致）。
- **无重启杠杆穷尽**：TDR 图形驱动重置（`Win+Ctrl+Shift+B`）后复测仍白；DWM 为受保护进程；`pnputil /restart-device` 两次 UAC 提权均被用户取消（每轮核对设备/显示/事件日志零残余）。
- **波次④落点**：解锁前提撤回，O5-a（全页 tofu 走查 + emoji 用户数据腿）重新挂起——维护者完整重启复测：绿则**立即测量 + ~30 分钟周期复测**刻画会话内稳定性后走查，开机即白则 MPO 禁用路线失效、转 KB 卸载后备（**viability 降级**：KB5127647 已 superseded（CBS state 80）、KB5127648 = LCU 型 Visibility=1，wusa 拒卸预期，DISM / 系统还原点通道待验证）。证据链（捕获脚本 + 三栈截图 + 日志片段）留存本机 %TEMP%，不入库。
- **顺带发现**：实装件 `G:\Program Files\dd-run\dd-run-0.2.1.exe`（8,722,944 B / 2026-10-11 构建）为 **pre-P2-5.3 代际**——无文件日志能力（P2-5.3 提交 a6007ae 不在 v0.2.1 tag 内，git 祖先检验 + 二进制字符串阳性对照实证）→ v0.2.1 用户机器上无 `dd-run.log` 属设计内行为；自启路径已迁至 G: 盘（历史记录的 D: 安装位不存在）。

### 波次③ 步骤 1–2——发版准备：CHANGELOG 归段 + snapshot 转阻塞（2026-10-31）

- **CHANGELOG 归段**（[实施计划](./docs/实施计划-2026-10-28.md) §4.2 / 清单 §6.2）：`[Unreleased]` **27 个批次小节**逐节清点零丢失，归段为 `[0.3.0]` 发版段并补本「发布摘要」；核对轮补载批次 A（platform 目录化，10-21 落库漏登）专节——**发版段计 28 节**；**版本号 0.3.0** 依据 §4.2 内容判据（含批次 B–E 结构重构 + 三个新门禁 → 建议 minor，tag 前可由维护者改定）；README 中英版本口径 v0.2.1 → v0.3.0 同步（产物字节数沿 0.2.1 实测值，随发版批以 0.3.0 产物实测回填；顺带修正 README 叙事行「v0.2.0 published」漏更 v0.2.1 的存量问题）。
- **snapshot job 观察期结束转阻塞**（实施计划 §4.3 / 清单 §3.1）：摘除 `continue-on-error`——转正依据 = 金图正典迁移 CI runner（R9 run 41157013020 重生成入库，双向对称直方图实证为确定性环境差）+ R10（run 41157930401）全绿；**转正后首跑（阻塞模式）已实证——push 后 run 41216469774 全 job success**。stale 注记顺带重写（R7 钉扎理由已被 R8「钉扎不成立」/ R9 正典迁移取代）。
- **bench job 预检保持观察**（实施计划 §4.3 / 清单 §3.2）：gh 实查 CI 历史全为 push（零 PR run）→ bench（仅 PR 触发）观察数据为零，按「观察数据不足不阻塞发版」口径维持 `continue-on-error`、随下一 PR 周期转正；job 注记记因。
- **§4.4（tag 与发布链验证）挂起**：待 fuzz 七夜观察满足（绿灯首跑 2026-10-31 起算）或维护者明确记档偏差后执行；本批不含版本号提升（根 `Cargo.toml` 仍 0.2.1，随 §4.4 单点 bump）。

### CI 基建攻坚——main 全绿恢复 + fuzz 七夜时钟起算 + 金图正典迁移（2026-10-31）

- **首跑三层根因逐层剥离（R1–R10，`5e5dc95..92b0276` 十提交；终局 run 41157930401 全 job success = main 自 10-25 以来首次全绿）**：
  - **windows-gnu / snapshot 构建腿**：runner 精简版 rust-mingw（同 commit hash 的 1.98.0，runner 侧 self-contained 仅 5 文件、无 `as.exe` 与 `libintl-8`/`libzstd`/`zlib1`，本机全量 10 文件——诊断步铁证）使 dlltool 生成 raw-dylib 导入库时 spawn `as` 失败（exit 1 / 0 字节 .lib）。修 = `RUSTFLAGS -C dlltool=` 显式路由 choco mingw-w64（binutils 2.46，真实 def 自测通过）+ 非 CRT 导入库 shim 目录 `-L` 回退（精简集缺 `libshlwapi.a` 等；CRT 关键集显式排除——choco 为 UCRT 变体，与 rust std 的 MSVCRT 运行时混用为红线）；`RUSTUP_TOOLCHAIN` 钉 1.98.0 免疫镜像漂移（rustup `stable` 为冻结安装的归因纠错一并记档）。
  - **macOS 测试腿**：新增 bookmarks 位次断言依赖 `read_dir` 目录序（APFS ≠ ext4，linux 侧绿属运气）——改集合成员断言。
  - **fuzz 腿**：新版 cargo-fuzz 在 x86_64 Linux 默认 musl target（nightly minimal 无 musl std + ASan×静态 musl 不兼容）——两条 run 显式 `--target x86_64-unknown-linux-gnu`。
  - **金图腿**：镜像轮换致 runner WARP 文字光栅化漂移（对 10-25 金图 ~700–9900 像素/图非 AA 噪音失配；本机同工作副本 6/6 全绿 = 批次零嫌疑；windows-2022/latest 同款 → 钉扎不成立）——**金图正典迁移 CI runner**：`UPDATE_SNAPSHOTS=1` 于 runner 重生成 + base64 分块落日志回传入库（fuzz 工件先例，O11 零新增 action）；双向对称直方图实证（791↔791 / 771↔771 / 722↔722 / 800↔800 / 791↔791 / 9877↔9877@1.0）为确定性环境差、非内容变化；本地 opt-in 比对自此失配属已知环境差异（`snapshot_tests.rs` 头注记记档），金图护栏职责由 CI snapshot job 独担。
- **fuzz 七夜时钟起算**：绿灯首跑 run 41150767528（decoder / envelope 双 target 各 600s 步骤级 success）= 2026-10-31 起算；连续七夜 schedule（每晚 21:00 UTC）零 crash + ≥10⁷ 次执行 → 清单 §2.2 销项 + fuzz job 随 S4 发版收口转阻塞。

### S3——内置扩展跨平台 TODO ×4 清零（macOS / Linux 真实现）（2026-10-31）

- **bookmarks**：macOS（`~/Library/Application Support/Google|Microsoft Edge`）与 Linux（`~/.config/google-chrome|microsoft-edge`）书签搜索——同套 Chromium JSON 扁平化 + mtime 门控缓存；空态占位条目（顶层恒非空）。
- **apps**：macOS 扫描 `/Applications` + `~/Applications`（`open` 启动）；Linux 解析 `.desktop`（`Exec` 去字段码直连 argv，NoDisplay/Hidden/Type 过滤）+ PATH 逐目录扫可执行位（同名去重，上限 400）。
- **system**：macOS `pmset` / `osascript`（System Events）、Linux `systemctl` / `loginctl`——锁屏/睡眠/关机/重启/注销 5 命令，危险项（关机/重启/注销）二次确认与 Windows 表同构。
- **shell**：macOS `open -a Terminal`、Linux 终端模拟器依序回退（x-terminal-emulator → gnome-terminal → konsole → xfce4-terminal → xterm）；无头执行 `$SHELL -c`（缺省 `/bin/sh`），3 秒超时 + 输出摘要与 Windows 同构；**S-06 危险命令确认门跨平台承接**——unix 危险词表（rm/dd/mkfs/shutdown 系）+ 嵌套启动器（sudo/bash/eval…）整段过门 + 多段命令切段含 `;` + 反引号/`$()` 整体过门。
- **验收**：`grep "TODO 对应平台轮"` = **0**；新增 unix 面单测 18 条（随 linux/macOS CI 门禁执行）；Windows 侧 `#[cfg(windows)]` 分支**零字节改动**（行为零变化，679/0/7 守恒）；跨目标 `cargo check`/`clippy -D warnings`（x86_64-unknown-linux-gnu + aarch64-apple-darwin）全绿。实机行为（macOS 辅助功能权限、Linux 桌面环境差异）随波次④ O6 ④ 会话复验。
- **CI 基建修复（同批落地，已随 push 后攻坚实证，见上条「CI 基建攻坚」）**：`RUSTFLAGS=-C link-self-contained=yes` 加至 ci.yml（check / snapshot）与 release.yml（release）三处 windows-gnu job——根因 = runner 镜像 10-25 前后变更致 PATH 上 mingw gcc 丢失 sysroot（`crt2.o`/`-lkernel32` not found）；rustup gnu 工具链自带 self-contained CRT（crt2.o / libkernel32.a 等全套）经本地列目录实证齐全，flag 注入机制经本地最小 crate 构建实证（无 flag 0 引用 → 有 flag 链接行引用 self-contained，二进制可跑）。
- **CI 基建发现（记档）**：gh 实查——main 自 **2026-10-25** 起 CI 两连红（windows-gnu + snapshot 双 job `x86_64-w64-mingw32-gcc` 链接失败；纯 docs 提交也红 = runner 镜像漂移非代码回归；linux/macOS job 绿）；上条修复即为处置，push 后首跑实证。

### 波次②步骤 6——P2-5.4 脚手架 conformance 端到端进 CI（2026-10-31）

- **check-linux job 新增「Scaffold end-to-end」步**：`--ext-new com.example.demo --extensions-dir /tmp/ext-demo` 生成 → `--conformance --ext-id com.example.demo` 全表面自检（ubuntu 自带 python3，「首用即验」）——「零基础用户产出通过 conformance 的扩展」的 CI 客观锚。
- **执行前实证三点**：CLI 旗标与解析器逐字吻合；conformance 磁盘路径直扫直 spawn 不经信任门禁（CLI 自检语境，新扩展可直接跑）；脚手架 `start` 已设 0o755 + POSIX 清单 entry（`${EXT_DIR}/start`）开箱即绿。
- **本地 sanity**：`--ext-new` 生成物 7 件实证（生成无需 Python）；`--conformance` 腿按预案以 CI 为准（本机无 Python、不引入依赖），**CI 全绿随 push 首跑实证**；YAML 经 js-yaml 解析校验。
- **波次②（S2）六步全部落地**：refactor 批次 B–E + docscan 二阶段 + 本腿；余 S3 并行腿（内置扩展 TODO ×4）。

### 波次②步骤 5——docscan 第二阶段：行号锚治理扩面（2026-10-31）

- **豁免口径定稿**（[未完善事项清单](./docs/未完善事项清单-2026-10-25.md) §3.4）：证据型报告维持豁免——`docs/archive/**`、以 file:line 为取证本体的 `dd-run-修复实施方案.md`、INDEX §E 类核查/评审报告（严审报告 / security-audit / P2 验收报告 / doc-audit）、`CHANGELOG.md`（发布史时点性记录）；主线与专题方案及导航层全部纳入。
- **基线重测 157 处**（10-25 口径 148）→ **107 处清为「文件 + 符号名」锚**（implementation 11 / 改进分析 41 / settings-personalization 31 / o9-o14 10 / 其余 7 份 14；含批次 B–E 后已漂移的锚；符号不可靠考者退化为「文件 + 性质描述」）。
- **docscan §④ 扩面**：机检覆盖从三份契约扩至**全部非豁免根文档（30 份 0 锚全绿）**；豁免档恰余 50 处；`docs/archive/` 豁免维持。
- **顺带**：`dd-run-改进分析.md` 补登 INDEX §B（曾漏登——唯一入口缺口）。

### 波次②步骤 4——refactor 批次 E：别名清理（2026-10-31）

- **lib 内 `dd_gui::` 自引用清零**（[refactor-structure](./docs/refactor-structure-2026-10-21.md) §4.5）：机械替换 **257 处 / 46 文件**（`dd_gui::` → `crate::`，含 `#[cfg(test)]` 与文档注释内路径）+ 3 处人工改写（theme.rs / aggregator 桥注记的外部路径字面量改等义表述——该二处描述的正是「外部路径不变」契约）+ 删除 `lib.rs` 的 `extern crate self as dd_gui;` 及其说明注释；**bin `main.rs` 12 处保持不动**（真实跨 crate 引用）——**验收 grep（`--exclude=main.rs` 口径）= 0**（§3.4 量化验收达成）。
- **净行数 −18、零符号增删**：行内替换 + `crate::` 排序位次（c < d）触发的 import 重排（净 0）+ 行宽缩短触发的折行归并 + extern 块删除；规模以执行时点重测为准（257 行，v1.1 记档 253 系 10-29 时点，方案预判的增长趋势成立）。
- **门禁**：`cargo test --workspace` **679 passed / 0 failed / 7 ignored 守恒**、clippy `--workspace --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过、release **10,163,712 B 零漂移**（连续第 5 次同值实测）；docscan 全绿。**真机冒烟**与批次 D 余四腿同因（环境级 OpenGL 呈现问题，见批次 D 条目）待环境修复后合并执行。
- **refactor 五批次（A–E）全部落地**；§1 目标口径实测 **8→6**（platform 300 / theme 674 非空达标；aggregator/mod.rs 823 非空越线——tests 原位保留所致，方案 §10.7 记档，再拆属后续裁决）。

### 波次②步骤 3——refactor 批次 D：命名消歧（2026-10-31）

- **三组重命名**（[refactor-structure](./docs/refactor-structure-2026-10-21.md) §4.4，对应 C1/C2/C3）：`app/aggregate.rs → app/aggregate_job.rs`（聚合任务编排，与 `aggregator/` 扫描/映射区分）、`app/keys/navigation.rs → app/keys/page_keys.rs`（键导航，与根 `navigation.rs` 页面栈区分）、`app/toast.rs → app/toast_state.rs`（状态与时长，与 `ui/toast.rs` 绘制区分）。调用点以实测为准（方案清单系撰写时点快照）：**9 文件 16 行引用修正**——C2 仅 `app/keys.rs` 的 `mod` 声明一处（page_keys 为 `impl PaletteApp` 方法块，全仓零模块路径引用）；`pub use` 再导出随模块名同步，bin 侧 `dd_gui::app::spawn_aggregation` 路径不变。
- **重命名证明**：三文件 SHA256 搬运前后一致（内容零字节改动）；`git diff -M --summary` = rename **96% / 100% / 100%**（aggregate 的 4% 差异为该文件批次前既有未提交修改，非本批）。
- **门禁**：`cargo test --workspace` **679 passed / 0 failed / 7 ignored 守恒**、clippy `--workspace --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过、release **10,163,712 B 零漂移**；docscan 初跑 MISSING 3（方案文档 §3.3 旧全路径）随回写修正——机检先行抓住文档漂移。
- **真机冒烟受阻记档**（方案 §6.3）：自动化冒烟完成「热键唤起（实际热键 Ctrl+Space）/ 冷启动聚合经重命名模块（日志 `dd_gui::app::aggregate_job`，1235 命令）/ 窗口居中逐坐标吻合」三证后，面板 GL 内容不上屏（平白）——**A/B 对照同机 0.2.1 旧发行版同样空白**，定性为环境级 OpenGL 呈现问题（eframe glow 渲染器 / RX 580 / 驱动 26.1.1.251211，`backdrop=none` 不缓解，kittest/wgpu 快照与 bench 全绿、波次①②③不涉渲染栈）；方向键 / Enter / 设置页 / 文件页四腿需可见像素，待环境修复后与批次 E 冒烟合并执行（详见方案文档 §10.6）。

### 波次②步骤 2——refactor 批次 C：theme 目录化（2026-10-30）

- **纯搬运零逻辑改动**（[refactor-structure](./docs/refactor-structure-2026-10-21.md) §4.3）：`theme.rs` 1,368 行 → 根文件 699（模块文档 + egui 路径注记原位 + `pub use` 桥 + tests 656 行原位仅 +3 导入）/ `tokens.rs` 118（几何 / 排印 / 页脚键帽 / 设置按钮 token 与 `ListMetrics`）/ `palette.rs` 206（亮暗语义色板与阴影 / 遮罩 + 右键菜单几何）/ `backdrop.rs` 176（材质档注册表与行 / 卡片填充）/ `visuals.rs` 220（着色混合与 egui `Visuals` 装配）= 1,419 行；实际切片 16–130 / 132–329 / 331–498 / 500–711（§4.3 行区间系方案撰写时点快照按条目名定位）。
- **纯搬运证明**：四子模块 body 与原区间**逐字节一致**（行号切片搬运 + diff 实证；根文件 `theme.rs` 原位保留无整文件改名，批次 B 的 rename 识别路径不适用，以逐字节切片对比替代）；行数守恒 1,368 → 1,419。**可见性偏离（方案 §5 红线 3，共 4 项）**：`rgb` / `glass` / `tint_mix` / `mix_panel` private → `pub(super)`（palette 跨模块取用与 tests 所需的最小放宽）。
- **外部路径零改动**：公开项经 `theme.rs` `pub use` 桥再导出——`dd_gui::theme::*` / `crate::theme::*` 全部调用面（27 文件）零修改。
- **门禁**：`cargo test --workspace` **679 passed / 0 failed / 7 ignored 守恒**、clippy `--workspace --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过；release **10,163,712 B vs 当日即时基线 10,163,712 B（零漂移）**。方案文档升 v1.5（§10.5 实测段）；真机冒烟按方案 §6.3 随批次 D / E。

### 波次②步骤 1——refactor 批次 B：aggregator 目录化（2026-10-30）

- **纯搬运零逻辑改动**（[refactor-structure](./docs/refactor-structure-2026-10-21.md) §4.2）：`aggregator.rs` 1,700 行 → 目录模块 `mod.rs` 873（模块文档 + `pub use` 桥 + tests 原位）/ `model.rs` 101（协议常量 + 聚合数据模型）/ `env.rs` 78（扩展环境注入）/ `scan.rs` 298（目录扫描与信任归并）/ `spawn.rs` 283（spawn 与首屏收集，含 C2 新增的 `collect_top_level_streaming`）/ `items.rs` 144（列表合并与条目渲染）。
- **纯搬运证明**：`git diff --cached --summary` = `rename aggregator.rs → aggregator/mod.rs (50%)`；全文件行 multiset 对 HEAD 共 57 行差异全部归因（9 个私有项签名加 `pub(super)` 前缀对 / 桥接 / 文件头与 use / tests 导入块 / fmt 归整）——**零代码行增删**；行数守恒 1,700 → 1,777。
- **外部路径零改动**：公开项经 `mod.rs` `pub use` 桥再导出——`dd_gui::aggregator::flatten` 等路径不变（含 benches/hot_paths.rs，实施计划 §3.1 预判的引用面无需修改）；`flatten_5ext` bench median 229.7 µs（基线 ≈218 µs，量级不变）。
- **门禁**：`cargo test --workspace` **679 passed / 0 failed / 7 ignored 守恒**、clippy `-p dd-gui --all-targets -D warnings` 零告警、fmt 零差异、bin 重链通过；release **10,163,712 B vs 当日基线 10,163,200 B（+512 B / +0.005%，符号路径字符串差异量级）**。方案文档升 v1.4（§10.4 实测段）；真机冒烟按方案 §6.3 随批次 D / E。

### 波次①步骤 4——协议 fuzz 初始化（清单 §2.2，2026-10-30）

- **`fuzz/` 独立 crate**（cargo-fuzz 惯例）：自带隔离 `[workspace]` 表（根 workspace `members = crates/*` 不含之），**主 Cargo.lock 零新增**（`fuzz/Cargo.lock` 独立生成 = 24 项：23 registry 包 + path 依赖 dd-protocol，libfuzzer-sys 0.4.13）；`[package.metadata] cargo-fuzz = true` 识别标记手补（cargo-fuzz ≥0.13 必需，init 模板自带）。
- **两个 target**：`decoder`——任意 bytes → `Decoder::with_default_limit().push`（API 无 Err 分支），断言不 panic + 两条契约不变式（`Message` 行长 ≤ 1 MiB / `TooLarge.size > max`）；`envelope`——UTF-8 后 `validate` 三态（含 `InvalidReason` 全分支），连带 `to_error_response()` 错误响应构造面。
- **语料种子 20 枚入库**：envelope 侧 `ParseError` 与 `InvalidReason` 各分支一枚（合法请求 / 合法响应 / 合法错误响应 / 截断 JSON `-32700` / 批处理数组 / 非对象标量 / 非法 id / 缺 jsonrpc / 版本不符 / 非字符串 method / 数组 params / result+error 并存 / 非对象 error）；decoder 侧除刻意不放的 1 MiB 超限路外全分支（合法帧 / 多帧 / CRLF+空行 / 裸换行 / 截断 UTF-8 / 无换行残留 / 多字节 UTF-8）。JSON 语法机检 18 过 / 1 刻意失败（即 `-32700` 种子），另 2 枚（裸换行 / 二进制截断 UTF-8）不属 JSON 机检面。刻意不放 1 MiB 超限种子——libFuzzer `max_len` 取语料最大单元会拉垮执行吞吐（验收 = 累计 ≥10⁷ 次零 panic），超限双路已有 S-02 专设单测覆盖。
- **夜间观察 job**（`.github/workflows/fuzz.yml`，**独立文件**——不向 ci.yml 加 schedule 以免全套门禁每晚重跑）：每晚 21:00 UTC + `workflow_dispatch` 手动首跑；`RUSTUP_TOOLCHAIN=nightly` 覆盖仓库工具链钉扎；两个 target 各 600 s；观察模式 `continue-on-error`，**连续七夜零 crash 后随 S4 转阻塞**；crash 输入 base64 进日志（仓库无 upload-artifact SHA pin，不引入未验证 action——O11 纪律）。
- **本机记档**：nightly 1.101.0 + cargo-fuzz 0.13.2 装机成功；windows-msvc 下 fuzz 运行不可行（ASan 运行库缺失 + sancov 符号未解析链接错误，cargo-fuzz on msvc 已知摩擦）——本地验证降级为 stable `cargo check`（双 target 编译过）+ 语料机检；运行平台 = CI ubuntu（nightly + 默认 ASan）。执行依据 [实施计划](./docs/实施计划-2026-10-28.md) §2.4；七夜观察结果记 [implementation.md](./docs/implementation.md)。

### 波次①步骤 3——cargo-deny 许可证门禁进 CI（清单 §2.1，2026-10-30）

- **ci.yml audit job**：install-action tool 清单 `cargo-audit,cargo-machete` 追加 **`cargo-deny`**（其支持清单内含该工具，2026-10-30 对 install-action `TOOLS.md` 实证——计划撰写时「manifests 未核验、先试 a 再回退 b」的不确定性消除，`cargo install` 回退方案不触发）+ job 末新增 **`cargo deny check licenses bans` 直接阻塞**（无 `continue-on-error`）；job 名改「dependencies (audit + deny + machete)」。许可证校验对象 = `Cargo.lock`，与平台无关，audit job（ubuntu）单点执行即代表三平台。
- **允许清单**：`deny.toml`（仓库根目录，2026-10-28 落地）= 实测 encounter 最小集——MIT / Apache-2.0 / BSD-2/3 / ISC / Unicode-3.0 + BSL-1.0（clipboard-win）/ MPL-2.0（nucleo）/ OFL-1.1 与 Ubuntu-font-1.0（egui 内嵌字体）/ Zlib，逐条审批理由在文件内注记；新增依赖引入清单外许可证 → CI fail，须逐条审批后扩充。
- **实测**：本机 `cargo deny check licenses bans` 2026-10-28 / 10-30 两轮 `licenses ok / bans ok`；YAML 经 js-yaml 解析校验（audit 五步序正确）。lock 零新增（deny.toml 为配置文件）。
- **CI 首跑腿待验**：改门禁文件的工作副本 push 后由其自身 PR 实证（audit job 全绿且阻塞）。执行依据 [实施计划](./docs/实施计划-2026-10-28.md) §2.3；台账 [implementation.md](./docs/implementation.md) §7。

### 波次①步骤 2——列表虚拟化判定腿（清单 §2.4，2026-10-29）

- **bench 新增三组**（`crates/dd-gui/benches/hot_paths.rs`，430 行夹具 = 真实上限 400 应用 + 30 文件，kittest harness 范式复用快照夹具）：`panel_draw`（软件适配器全帧，快照管线同源）/ `panel_draw_gpu`（硬件适配器全帧，判定组）/ `panel_draw_layout`（零渲染分解，= 虚拟化 `show_rows` 可节省成本的上界）。
- **实测数字（本机 = 真机口径，criterion median）**：布局分解 **3.88 ms**、硬件全帧 **9.48 ms**、软件全帧 **39.94 ms**（适配器：硬件组 = 本机独显 Radeon RX 580，软件组 = Microsoft Basic Render Driver（WARP），布局组零渲染无适配器——由 bench 内置 logger 捕获记档）。
- **判定：虚拟化永不立项、正式关闭**——判据度量对象（panel.rs 逐行绘制）实测 3.88 ms ≤ 8 ms/帧；硬件全帧超阈段 ≈5.6 ms 为可见像素光栅化 + kittest 回读，属虚拟化救不了的固定成本（上虚拟化后全帧仍 ≈6 ms，收益 ~3.7 ms/帧不值得 `show_rows` 复杂度）。
- **计划前提修正（偏差记档）**：kittest 的 `default_wgpu_setup` 在**所有机器**显式优先 CPU 软件适配器（快照确定性设计），非计划所记「本机 GPU / CI WARP 耗时不同」——故判定组拆软件/硬件双份，硬件组经 `WgpuTestRenderer::from_setup` 绕开软件优先选择器。
- **代码面**：两个 `#[doc(hidden)]` 测试钩子（`AggregateEvent::full_fixture` / `PaletteApp::set_window_visible`——bench 独立 crate 触不到 `pub(crate)`，沿 P2-4.5 `FuzzyMatcher` 放宽 pub 先例）；dev-dependencies 增 `egui-wgpu`（树内同版本 0.36.2，lock 零新增包、仅 +1 依赖边）。CI bench job 零改动：无 wgpu 适配器的环境各组经 `catch_unwind` 自跳过（`bench_compare.mjs` 单侧缺失不判红），有则自动进趋势回归。
- **门禁**：`cargo test --workspace` **679 passed / 0 failed / 7 ignored** 守恒、fmt 零差异、clippy `--all-targets -D warnings` 零告警。台账落 [implementation.md](./docs/implementation.md) §3.1 末行 + §7；执行依据 [实施计划](./docs/实施计划-2026-10-28.md) §2.2。

### 波次①步骤 1——security-audit 真机回归验收行回写（2026-10-29）

- **回写勾销**：[security-audit-2026-09-23.md](./docs/security-audit-2026-09-23.md) 验收草案唯一未勾项「真机回归（Apps 启动 / WebSearch / 文件搜索打开 S-03 / Shell 危险命令确认弹窗 / 图标显示 / Calc 剪贴板提示 S-07 / 显示所在目录定位 S-08）」改勾——S 系列真机走查已于 **2026-10-07 用户批量确认收口**（walkthrough checklist §3 五行全勾有档），属验收行回写遗漏、无实质缺口。纯文档零代码。
- **版本**：security-audit 升 **v1.10**，顺带修正头部版本自 v1.9 起漏更仍写 v1.8 的问题；量化验收 `grep -c '\- \[ \]'` = **0**（全文档未勾项归零）。
- **连带回写**：INDEX v1.47（状态/行数）、[未完善事项清单](./docs/未完善事项清单-2026-10-25.md) v1.2 §6.1 销项（文档卫生余 §6.2 归段一项）、implementation.md §7 实施沿革、[实施计划](./docs/实施计划-2026-10-28.md) §2.1 状态推进。执行依据 [实施计划-2026-10-28.md](./docs/实施计划-2026-10-28.md) §2.1。

### 改进分析批次 P2-5.2（检查更新）（2026-10-25）

- **`update_check.rs` 新模块**：读 GitHub Releases `latest`（`tag_name`）与当前产品版本比较——纯逻辑（`parse_tag_name` / `normalize_tag` / `classify` 三段数值比较）+ 系统 `curl` 拉取（`-fsSL --max-time 3` + User-Agent `dd-run/<ver>`）。**HTTP 方案决策记档：不引 HTTP crate**（运行时面 lock 新增 + 二进制体积税；ureq/WinHTTP 弃选）——curl 在 Windows 10 1803+ 为系统组件、POSIX 普遍可用，**lock 零新增**。版本比较**近似记档**：预发布后缀（`-beta`）比较时忽略、展示保留完整 tag；解析失败 → `Failed` 给可读原因不静默。
- **应用装配**：后台线程 + mpsc 回传（与 invoke 轮询同范式，`UiViewState.update_rx`）；`logic()` 轮询转 toast（最新 / 有 v{version} / 失败原因）；**不做自动安装**（原案口径：便携版静默替换 exe 风险大于收益）。
- **设置页「关于」卡**（常规栏，使用数据卡之后）：当前版本 + 「检查更新」按钮 + 「启动时检查更新」开关。**"可关"落实为启动检查开关且默认关**（便携工具隐私优先，记档偏差）——手动按钮常驻不受开关影响。
- **验收**：单测 +4（tag 解析三分支 / 版本比较含预发布与解析失败 / `v` 剥离 / poll 状态机——空轮询保持、断开清位；真实 curl 不进测试）→ **679 passed / 0 failed / 7 ignored**；**真机腿达成**：本机 `curl` 实测 GitHub API **1.05 s 返回 `v0.2.1`** → 分类 UpToDate——「点击后 3 s 内显示」由 `--max-time 3` 硬约束 + 实测背书。匿名限额 60 次/时/IP（手动频度远低）记档。
- 门禁：clippy 三目标零告警、fmt 零差异、金图 6/6（关于卡在 General 分类，Appearance 金图无影响）、docscan 全绿。

### 改进分析批次 P2-5.4（扩展开发脚手架 --ext-new）（2026-10-25）

- **`dd-run-cli --ext-new <ID> [--extensions-dir <DIR>]`**（新模块 `scaffold.rs`）：一键生成「清单 + 最小实现 + 启动器/安装器 + conformance CI 模板」，落点 = 显式 `--extensions-dir` 或当前目录（**不**用默认示例目录——那是自检扫描语境）；已存在同名文件拒绝覆盖（fail-closed）。**偏差记档**：flag 式而非原案的子命令 `ext new`——CLI 是全 flag 手写解析器（文档明言不引 clap），子命令语法不适配既有风格。
- **生成物 7 件**：`<ID>.json`（entry = `${EXT_DIR}/start`，POSIX/CI 直接可用）/ `main.py`（最小实现，**只覆盖必选表面** initialize/top_level_commands/get_command/invoke/close——has_fallback=false、无 page、capabilities=[]，面越窄绿灯语义越干净）/ `start` + `start.cmd`（双平台启动器）/ `install.py`（pymin 同款绝对路径安装器）/ `conformance.yml`（ubuntu CI 模板，CLI 经 `cargo install --git` 获取）/ `README.md`。
- **关键发现记档（实跑暴露）**：首版设计「宿主把 `start` 补全为 `start.cmd`」在 Windows 上**必挂**（`os error 193`）——F4 口径（BatBadBut 纵深防御）可执行补全为「原样优先 → 仅 `.exe`」，**不补 `.cmd`**；且 `entry.args` 不支持 `${EXT_DIR}` 展开。故 Windows 宿主启动一律走 `install.py` 写**绝对路径**清单（pymin 既有模式，零 PATH 依赖）；`start.cmd` 降级为手工调试用。
- **验收**：单测 +3（id 反向域名校验 / **生成物经 dd_host 真实扫描器加载**（清单合法性由权威校验器判定，不靠脚手架自证）/ 覆盖保护）→ **675 passed / 0 failed / 7 ignored**；本机实跑 = 生成 OK + 扫描加载 + 生成物渲染逐文件检视（f-string/`${EXT_DIR}` 转义正确）。**待真机腿**：conformance 端到端实跑需真 Python——本机仅 WindowsApps Store 占位 stub（`python`/`python3` 均非解释器，exit 49）；CI 模板用 ubuntu（自带 Python），首用即验。
- 门禁：clippy 三目标 `-D warnings` 零告警、fmt 零差异、docscan 全绿。
- **核对轮记档（同日）**：① **CI 模板缺 Rust 安装步骤**——GitHub 托管 runner 不预装 Rust，`cargo install --git` 必挂；conformance.yml 补 `actions-rust-lang/setup-rust-toolchain@v1`（版本 tag 而非 SHA 钉扎：模板进的是用户仓库，随上游更新即可），生成物经 js-yaml 校验合法；② `docs/extensions.md` §1 补脚手架捷径指引（可发现性）；③ 声明逐项实证：`entry.args` 不展开 `${EXT_DIR}`（`expand_path` 仅用于 command/cwd，manifest.rs:418/424）、Store stub exit 49 复现、扫描平铺（scan_dir 读目录下 `*.json` 不递归）、conformance 三分支条件（has_fallback=false 跳过调用 / 无 page = warn 非 fail / capabilities=[] 无反向请求属正常）。修正后全量门禁复绿（675 / 0 / 7）。

### 改进分析批次 P2-5.7（config.toml 去 pin build.target）（2026-10-25）

- **`[build] target` 钉扎移除**（`.cargo/config.toml` 重写）：此前硬编码 `x86_64-pc-windows-gnu` 迫使 CI 三处（linux/macos/bench 的 `CARGO_BUILD_TARGET`）与 package.sh 显式覆盖、非 Windows 贡献者 `cargo test` 开箱即坏（O6 首批 E0463 的根因）。去 pin 后 Linux/macOS 贡献者零配置（`rust-toolchain.toml` channel 1.95.0 按平台解析宿主三元组），CI 的 env 覆盖**保留为显式声明**（语义不变，注释更新）。
- **Windows 本机口径不变**：channel 1.95.0 在 Windows 解析为 msvc 宿主（无链接器，2026-09-01 环境事实），日常构建仍用 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu`（与 CI Windows job 同款）或 `cargo +stable-gnu`——与去 pin 前的可用路径逐字相同。CONTRIBUTING 环境搭建节改写（Linux/macOS 提前为第 2 条开箱项，Windows 覆盖机制为第 3 条）。
- **偏差记档**：分析文档建议的 `[alias] build-win` **未加**——从 1.95.0-msvc 工具链交叉 windows-gnu 缺 dlltool（B2 记档实测），alias 必挂；机制上等价且已验证的是工具链覆盖。
- **本机实证**：① bare 解析 = `1.95.0-x86_64-pc-windows-msvc`（rustup show，Windows 需覆盖的事实不变）；② 文档化流程 `RUSTUP_TOOLCHAIN=stable-gnu cargo build` 通过（warm）；③ package.sh Windows 分支 `cargo +stable-gnu build --release` 产物路径 `target/x86_64-pc-windows-gnu/release` **不变**（TOOLCHAIN 为 gnu 宿主 ⇒ 宿主三元组 = 原 pin 值）；④ 三个 workflow/package.sh 语法校验过。
- 门禁：`cargo test --workspace --no-fail-fast` **672 passed / 0 failed / 7 ignored**、clippy 三目标零告警、fmt 零差异。**待验**：CI 真实行为（env 均保留，理论零变化，下次 push 实证）。
- **核对轮记档（同日）**：残留陈旧表述两处清零——① `rust-toolchain.toml` 注释仍写「.cargo/config.toml 的 windows-gnu 目标」（已改写为去 pin 后口径）；② README 中英「一键出包」行仍写「覆盖仓库默认 windows-gnu / overriding the repo's windows-gnu default」（已改写）。全仓终扫（README*/CONTRIBUTING/.github/tools）无其他残留；`portable_zip.ps1` 无硬编码 target 路径（从 dist/ 取件，不受影响）。修正后全量测试与 docscan 复绿。

### 改进分析批次 P2-5.1（使用频次 frecency 排序）（2026-10-25）

- **`usage.json` 使用频次表**（新模块 `dd-gui/src/usage.rs`）：数据形态 = `{id: {count, last_ts}}`（分析文档 §5.1 口径），键 = `扩展 id \u{1f} 命令 id`（与 `select_by_identity` 的 `(ext_id, id)` 身份对齐）；文件 = 数据目录 `config.json` 同目录 `usage.json`，缺失/损坏/更高版本 → 空表 + warn（R-05 同口径，本地统计缺失不阻塞面板）。写入复用 settings 的 `atomic_write`（提为 `pub(crate)`，R-02 同一原子写语义）。
- **排序接线**：`PanelState` 新增 `set_usage(Option<UsageScores>)` 快照注入——**空查询**按 count 降序稳定排序（未使用项保持聚合原序，常用项上浮首屏）；**有查询**得分恒优先、同分以 count 降序 tiebreak；**嵌套页 passthrough 不受影响**（扩展返回序即权威序）。快照 `None`（未启用/重置后）时排序行为与本功能引入前逐字节一致——**金图 6/6 逐字节不变**的根据。
- **记录点 = `confirm_selected`**（Root/嵌套页、键盘/鼠标共用的激活中枢；记录在分派之前——invoke 失败不影响计数）；记录即原子落盘（激活为低频人工动作）。自定义直达命令与嵌套页条目同样计数。
- **装配**：`PaletteApp::new` 保持 8 参数纯注入（B1 实证口径不变），使用数据在 bin 入口 `load_usage()` 装载（usage.json → `pool.usage` 权威副本 → `view.usage_scores` 快照 → Root 列表）；聚合整包替换 Root 列表的两处重建点之后重新同步快照。
- **设置页「使用数据」卡**（常规栏，导入/导出卡之后、键位行为卡之前）：说明（数据仅存本机）+「重置使用数据」按钮——清表 + 落盘 + 快照回退 + 确认 toast；i18n +4 键。
- **依赖记档**：dd-gui 新增 `serde`（derive）直接依赖——`serde`/`serde_derive` 已在树（dd-protocol 传递），**lock 零新增**（核对轮实证：serde/serde_core/serde_derive 均在 HEAD lock）。
- **核对轮记档（同日）**：① **测试污染缺陷即修**——`record_usage`/`reset_usage_data` 的 `save()` 原先无条件执行，`make_app` 夹具下会把开发者**真实** `usage.json` 清空（reset 测试写空表；本机因功能刚落地无实际损失，md5 前后比对已实证修复）；修复 = 落盘调用 `#[cfg(not(test))]` 门控，生产语义不变。② 激活后 Root 列表**立即重排**（`set_usage` → 重算 + 选中夹紧）——非 Dismiss 结果面板未隐藏时可见"常用项即时上浮"，属预期行为记档。③ 其余声明逐项复核成立：记录点唯一（`confirm_selected`，鼠标/键盘、Root/嵌套共用）、聚合两处 Root 重建点（aggregate.rs:290/356）均同步快照、`keys.rs` 的 root 重建为测试夹具、测试 +9 构成（usage 3 + state 4 + app 2）。
- 测试 +9（usage 3 + state 4 + app 2）→ **672 passed / 0 failed / 7 ignored**；金图 6/6；clippy `--all-targets -D warnings` 三目标零告警；fmt 零差异。**验收口径记档**：「连续使用一周 Top5 命中率 ≥ 80%」无法短期实测——由排序结构测试承接（空查询 count 降序 / 同分 tiebreak / None 回退 / passthrough 不变四条），真机腿留给用户日常使用验证。

### 改进分析批次 P2-4.5（性能门槛 bench + CI 趋势回归）（2026-10-25）

- **criterion 三组 bench 落地**（分析文档 §4.5 验收「3 个 bench 有基线数据」）：`dd-gui/benches/hot_paths.rs`（`fuzzy_score_2000`：`FuzzyMatcher::score` 2000 项 × 8 字符查询；`set_query_2000`：`PanelState::set_query` 完整击键路径——`recompute_visible` 为私有方法，`set_query` 是其唯一公共入口，含 matcher 构建 + 打分 + 稳定排序；`flatten_5ext`：5 扩展 × 100 命令合并）+ `dd-protocol/benches/decoder.rs`（`decoder_push_64x1kib`：64 行 × 1 KiB NDJSON 单次 push 切帧，覆盖增量缓冲 / P3 单遍扫描 / UTF-8 校验）。本机基线（release，默认参数）：decoder ≈ 40.4 µs / fuzzy ≈ 294 µs / set_query ≈ 184 µs / flatten ≈ 218 µs。
- **`FuzzyMatcher` 可见性放宽 `pub(crate)` → `pub`**（连带偏差记档，分析文档原案未提）：bench target 是独立 crate，无法触及 `pub(crate)` 项——纯逻辑零副作用封装与 `aggregator::flatten` 同理对外开放，模块文档注明 bench/测试消费口径。
- **口径修正（核对轮）**：`recompute_visible` 为私有，但其**公共入口有多个**（`set_query` / `set_empty_view` / `set_apps_hidden` / `set_steam_hidden` / `reset`）；bench 取用户击键驱动的 `set_query`（含 matcher 构建 + 打分 + 稳定排序的完整路径），非"唯一公共入口"。
- **CI `bench` job（PR-only，观察模式）**：PR base 与 head 各跑一遍 bench（fast 参数压时长：warm-up 1 s / measure 2 s / 20 样本），共享 `CARGO_TARGET_DIR` 后由新工具 `tools/bench_compare.mjs` 比中位数——**退化 > 20% 才红**（runner 裸机噪音大，高阈值防误报，§4.5 口径）；单侧缺失的 bench（新增/删除）只提示不判红。`continue-on-error: true` 与 B1 snapshot 同节奏，首绿观察后转阻塞；push 事件不跑（main 上的回归由 PR 阶段拦下，不双份烧时间）。
- **lock 偏差记档**：`criterion 0.5.1` 及传递依赖进 lock——**仅 dev 面**（与 B1 egui_kittest 同口径，不进产物）；精确计数 = criterion 本体 + 18 个新包名（anes/anstyle/cast/ciborium 三件/clap 三件/is-terminal/oorandom/plotters 三件/regex 三件/tinytemplate）。
- **本机环境记档（核对轮修正归因）**：criterion dev 链（`is-terminal`/`winapi-util` → windows-sys **0.61.2**）要求该包以**新 feature 组合**全新编译，触发 rustc 对 windows-gnu 的 raw-dylib 导入库生成 → 需 `dlltool.exe`；本机 gnu 工具链的 dlltool 位于 `lib/rustlib/<target>/bin/self-contained/` 而 rustc（1.98.0）查找失败（2026-09-03 手工补的工具随工具链升级丢失，既往缓存掩盖）→ 本地构建/测试需把该目录加入 `PATH`（实测即解）。windows-sys 0.61.2 本体在 HEAD lock 已存在且 CI 全绿（runner 工具链可编译该包）；本批新增的 feature 组合在 CI 的首次编译**待下次 push 实证**——已在 CI Windows job 加防御步（见下）。
- **CI 防御步**：`check` / `snapshot` 两 Windows job 在装完工具链后把 gnu 工具链 `bin/self-contained` 目录追加进 `GITHUB_PATH`（rustc 对 raw-dylib 的 dlltool 查找覆盖；若 runner 工具链本就无需 dlltool 则为无害 no-op，与本机 PATH 修复同一机制实证）。
- 门禁：`cargo test --workspace --no-fail-fast` **663 passed / 0 failed / 7 ignored**（数不减）、clippy `--all-targets -D warnings` 零告警（三平台目标交叉验证）、fmt 零差异；`bench_compare.mjs` 绿/红两路自测通过（反向 5% 阈值即红）。

### 改进分析批次 P2-5.3（日志落盘 + 诊断卡）（2026-10-24）

- **① 日志落盘**（`file_log.rs`，仅 bin 入口装配，dd-protocol 零改动）：全局后端从单 stderr 升级为 **Tee 双后端**——stderr 口径逐字不变（`DDRUN_LOG` 显式设置时双腿跟随），文件腿默认 `%APPDATA%\dd-run\logs\dd-run.log`、级别默认 **Info**（Debug 落盘涨得快，§5.3 口径）、滚动保留 **5×1 MB**（超限 shift，Windows rename 不覆盖 → 先移除目标位；滚动/超限/空目录三条单测）。全链路失败降级：目录不可建 → 文件腿退场（stderr-only，R-05 同口径）——release GUI 子系统无控制台，用户日志自此**留存**。
- **② 「打开日志目录」**：设置 → 常规新增「诊断」卡（Fluent 卡 + 双按钮，E9D9 glyph）；目录不存在先创建再打开，失败 toast。
- **③ 导出诊断报告**：单 JSON 落 logs 目录（文件名含时间戳），内容 = 宿主元信息 + 设置 + 扩展清单摘要（id/版本/frozen/启用）+ 信任判定 + 源状态 + 解析失败清单 + **最近 200 行日志尾**。**偏差记档**：原案 zip → 单 JSON 文件（zip 需新 crate，违背 lock 零新增；单文件可直接阅读/附件）。
- **5.6 cargo deny 记入遗留**：本机无 cargo-deny 二进制，deny.toml 许可证清单无法本地验证——不做 CI-only 盲改，待工具可用或下次会话补。
- 测试 +5（file_log 3 + diagnostic 2）→ **663 passed / 0 failed / 7 ignored**；金图 6/6（诊断卡在 General 分类，Appearance 金图无影响）；clippy/fmt/docscan 全绿。**待真机腿**：启动后确认 `logs/dd-run.log` 生成且级别 Info（单测不覆盖 bin 入口装配）。

### 改进分析批次 C3–C5（错误三边界 + 配置前向兼容 + 死字段收口）（2026-10-24）

- **C3 错误类型三边界**（§4.6；`thiserror 2.0.20` 已在依赖树 → lock 零新增）：
  - `dd_host::error::LoadError`（清单/信任/spawn 边界）：`Untrusted` / `NoRegistration` / `Spawn` / `Initialize` 四变体，`Display` 与原拼接文案**逐字一致**（日志与设置页失败行零变化）；`ext_client::open` / `spawn_and_initialize*` 链路换型，调用方测试改结构化匹配（不再对文案做 contains 判型）。
  - `ProtocolErrorKind`（调用失败分类，dd-host `process.rs`）：`Timeout` / `Crashed` / `Other`——分类在错误产生点（`ProtocolError` 强类型处），不再事后判串；invoke 失败 toast 按类分流：超时 →「可稍后重试」、崩溃 →「回落 stub」、其余沿用透传详情（新增 `toast.invoke_timeout` / `toast.invoke_crashed` 双语键）。
  - `SettingsImportError`（设置边界）：`NotJson` / `NotAnObject`，`import_backup` 换型，toast `{e}` 占位文案不变。
  - 口径：只在三边界引入，**不全仓铺开**（`Result<_, String>` 48 → 42，余量为非边界路径）。
- **C4 settings 前向兼容**（§4.8）：① 写盘落 `"schema_version": 1`；读到**更高**版本 → 只读模式（保存被拒 + toast「配置来自更高版本的 dd-run，已禁用写入」，`save_settings_with_feedback` 统一拦截）；② **未知字段保真**——`parse_json` 把未知顶层字段（JSON 编码文本）存进 `Settings.unknown`，`to_json_string` 先写它们再被已知键覆盖：新版本字段在「旧版回退保存一次」场景下不再被永久抹掉（对象/数组/数字/布尔类型均保真，往返稳定）。验收测试 4 条（往返保真 / 已知键不误收 / 版本门禁三分支 / 写盘戳版本）。
- **C5 协议死字段收口**（§4.7）：`Manifest.icon` → **deprecated**（v1.0 冻结面保留解析兼容，宿主不展开不读取——`manifest-schema.md` §5 强提示改写，`doc_contract` 新增锚点断言 icon 原样保留、与 `entry.command` 展开形成对照；启用消费时同步文档）；`has_more_items` → **保持**（非死字段：协议要求扩展回传、CLI conformance 校验其存在，宿主端不消费是 §6.3 既定语义「v1.0 未定义分页参数」）。

### 改进分析批次 C2（首屏流式聚合：先到先渲染）（2026-10-24）

- **聚合改三段式事件流**（`AggregateEvent`）：`Meta`（扫描期即得——清单 / 信任表 / 规格表，设置页先于任何进程拉取就绪）→ `Ext`×N（每扩展**完成即发**，完成序——`collect_top_level_streaming` 以 mpsc 通道回传，快扩展不再被 spawn 序里靠前的慢扩展扣住；线程 panic 转 `Failed` 兜底保持）→ `Done`（收尾计时 / LRU / A2 日志）。旧 `collect_top_level` 重实现为流式包装保留（批量语义兼容）。
- **UI 侧逐事件落地**：每收到 `Ext` 并入已到达集合后**全量重跑纯函数 `flatten`** 重建 Root 列表（扩展数个位数、微秒级，不写增量合并）；选中项按 `(ext_id, id)` 身份恢复——增量到达不打断键盘/鼠标选中。加载骨架只挡**零项期**（`aggregating && visible_count==0`），部分结果到达即画列表。
- **重启轮次无空窗**：旧轮进程在**新轮首个结果**到达时作废（等价旧「整包替换」语义，零项期之前旧列表 / 旧进程照常服务）；A2「数据就绪」口径改为首个结果可交互时刻（`mark_first_interactive` 幂等）。
- **验收**：结构化测试 3 条（首到达即渲染且 `Done` 前保持加载态 / 选中身份恢复 / 旧进程替换时机）；「首项 < 300 ms」由机制保证（完成序通道 + 零项期判定）+ 结构断言承接——不引入 2.5 s 慢扩展夹具进 CI；`frozen`+桩回归由 B2 锚点测试覆盖（仍不 spawn）；**金图 6/6 逐字节不变**（`Full` 变体 = 旧单包语义逐字保留，快照夹具直构列表不经 flatten）。
- 附带：`spawn_aggregation` 去掉 `custom_commands` 参数（UI 侧每次重建时追加，聚合线程不再需要）。

### 改进分析批次 C1（PaletteApp 六片拆分，零行为变更）（2026-10-24）

- **`PaletteApp` 95 字段 → 6 个子结构**（`OverlayState` 5 / `HotkeyState` 11 / `SettingsDraft` 18 / `UiViewState` 13 / `ExtPool` 22 / `WindowState` 26，合计恰 95 无遗漏无重叠）：按「谁拥有谁」分组，每片独立可编译、独立验证，按 5→11→18→13→22→26 顺序分六批落地（每批后 `cargo test -p dd-gui --lib` 300 全绿才进下一批）。访问路径变为 `self.overlay.toast` / `self.window.visible` / `self.pool.processes` 等显式前缀——子模块方法能碰哪片状态由类型系统可读。
- **验收全达成**：直接字段 = 6（≤ 8）；`cargo test --workspace` **650 passed / 0 failed**（测试数与拆分前一致）；`git diff -w` 抽查 = 纯前缀插入（被移动逻辑零改写）；未新增 `pub(crate)` 可见性（字段随片移动，可见性不变）。
- **像素级零行为证明**：6 张 UI 金图拆分后**逐字节不变**（`snapshot -- --ignored` 6/6 过）——比「测试全绿」更强的回归证据。
- **同名字段误伤即编译器拦下**（记档）：`FallbackStore.exts` / 设置页 `ExtRow.trust` / `PanelState.visible` 三处非 PaletteApp 同名字段被批量改写波及，全部在编译期 E0609 当场暴露、逐一回退——与「拆片后越界访问由编译器挡住」的设计意图互为印证。跨行链式访问（`self\n.field`）17 处（view 7 + pool 9 + window 1）由 CRLF 感知的补丁脚本收口。

### 改进分析批次 B2 收尾（现状注断言化第二批，24 处全覆盖）（2026-10-24）

- **契约文档「实现现状」注断言化收尾**：B2 验收口径「✅/⚠️ 两类各覆盖 ≥ 70%」达成（✅ 类 5/5、⚠️ 类 16/19 有运行时断言，其余 3 处为标注原因的 `no-assert`——负向结构性断言无运行时载体；总注 24 = ✅5 + ⚠️19）。新增 19 条契约锚点测试（测试名即文档锚点，实现漂移即红）：
  - `dd-protocol/tests/doc_contract.rs`（5 条）：信封校验表逐条 reason kind 与 §9.1 形状（id 可解析回带 / 否则 null）、批处理数组 `-32600` 非 `-32700`、超限帧 `Frame::TooLarge` + `message_too_large` 线上形状（端到端由既有 roundtrip 测试覆盖）、`GetCommandResult.command: None` 整体省略、`timeouts` 单字段 `get_items_ms`。
  - `dd-ext/tests/doc_contract.rs`（3 条）：`initialize` 无视 `params.protocol_version` 恒回 `"1.0"` 且无 `-32004` 产出、未注册/缺失 `page_id` 统一 `-32005` 非 `-32602`、共享运行时全方法面无 `-32002` 抛出点。
  - `dd-host/tests/doc_contract.rs`（+3 条，首批 3 条同批复核）：`version` 只收三段纯数字（prerelease 判非法）、可执行补全「原样优先 → 仅 `.exe`、不补 `.cmd`/`.bat`」（F4 fail-closed）、内置 `host_frozen()` 对 calc/websearch/shell 三兜底提供者降级。
  - `dd-gui`（8 条，`src/doc_contract_tests.rs` + aggregator 就近 2 条）：`host/show_status` 的 `state` 解析后渲染侧忽略（四种取值一律 Info kind）、`duration_ms = 0` 过期时间即 `now + 0`（下一帧清空、非常驻）、不可见页通知直接丢弃（无脏标记）、命中进 100ms 合并窗口非「立即」、`poll_notifications` 消费式取走（二次 poll 必空）、进程退出码 0（EOF）回落 stub 但**不**进崩溃计数（§11 口径）、frozen 落盘门禁读**清单**侧（`frozen=true` 桩命中不 spawn / `=false` 桩被无视）、spawn 失败产出 `Failed` 且带被尝试命令路径（extensions.md §5）。
- **核对结论记档**：protocol.md §7.2 现状注（state 渲染侧忽略 + duration 0 非常驻）**经锚定核实仍准确**（C 组批次 C3 的 ToastKind 仅宿主自身路径使用，扩展 `ShowToast`/`show_status` 恒 Info）——未发现新漂移。
- **B1 自证实验**（验收「故意把行高 +1px，测试必须失败」）：`ROW_H` 40→41 后 **5/6 金图即红**（含列表行的 empty_query 暗/亮、results_selected、nested_page、ctx_menu 全命中；settings_appearance 无列表行、通过是正确行为），还原后 6/6 绿——金图对 1px 级布局回归的检出力实证。

### 改进分析批次 B3（docscan --write-index）+ B1（UI 快照金图全量）+ B4（git-cliff）（2026-10-24）

- **`tools/docscan.mjs` 新增 `--write-index`**（B3）：行数漂移不再手工回填 INDEX——自动把各登记行的行数列改写为实测值后重校验（「文件不存在」类漂移不可自动修，仍 exit 1）；**CI 门禁不带此参数**（回填仅本地使用，门禁语义不变）。人只维护状态/读者列。
- **快照测试基建**：新增 `egui_kittest 0.36`（wgpu + snapshot + eframe）dev-dependency——UI 改动的布局 / 间距 / 配色 / 层级回归自此可机器判定，替代「改 UI 必三平台手测」的人肉路径。**仅 dev 面**：`Cargo.lock` +93 包全部为测试编译用，不进任何产物（release 面依赖树零变化）。
- **确定性设计**（金图跨机器逐字节稳定）：字体 = dev 面重开 eframe `default_fonts`（egui 内置字体随 epaint 源码分发，不依赖 runner 系统字体；无 CJK → 中文方块但同样确定）；`ui_animations = false`；聚合通道预发完整 `AggregatePayload`（免 Loading 逐帧变化）；固定 650×440 / `pixels_per_point = 1.0`。
- **6 张金图全量落地**（`crates/dd-gui/tests/snapshots/`）：空查询暗/亮、有结果+选中第三行（5 项夹具，选中经 `state_mut` 首帧后摆放——payload 首帧重置 Root 列表）、嵌套页（placeholder/扩展徽标/页脚差异面）、设置-外观（主题卡/材质 pill/滑杆基线）、右键菜单（分隔线/快捷键右对齐）。两轮比对全过（确定性实证）。
- **CI**：新增 `snapshot` job（windows，`-- --ignored` 显式运行；快照测试标 `#[ignore]` 不进常规三关——linux runner 无 GPU 保障）。**continue-on-error 观察模式先行**：金图为本地 GPU 生成，WARP 像素一致性待首跑验证，首绿后转阻塞门禁。
- **Release body 自动化（B4）**：根 `cliff.toml`（Conventional Commits 七分组）；release.yml 的 body 由静态文本改为生成文件——人写 Release Highlights + `git-cliff --unreleased` 提交明细（失败不阻塞发版）；checkout 加 `fetch-depth: 0` 供其读取 tag 历史。仓库内 CHANGELOG.md 保持人工详账不被覆盖。
- 出图 / 更新：`UPDATE_SNAPSHOTS=1 cargo test -p dd-gui --lib snapshot -- --ignored`（快照测试已标 `#[ignore]`，必须带该参数）。
- **契约文档治理（B2 第一批）**：protocol / manifest-schema / extensions 三份契约文档的 16 处 `.rs:行号` 锚全部改为「文件 + 符号名」锚（行号随代码漂移，治理前多处已失效；manifest-schema「静默丢弃」过时表述一并校正为「跳过并上报」）；`docscan` 新增第④项机检「契约文档出现行号锚即 fail」进 CI；新增 `dd-host/tests/doc_contract.rs` 把「实现现状」注变成断言（首批 3 条，`no-assert` 者标注原因）。

### 改进分析批次 A（地基）+ 批次 D（跨平台补正）（2026-10-24）

- **构建可复现**：新增 `rust-toolchain.toml`（钉扎 1.95.0 = MSRV，含 clippy/rustfmt，clone 后零手动步骤）。CI 三 job 以 `RUSTUP_TOOLCHAIN` 环境变量显式覆盖该文件，工具链选择零变化（Windows job 必须保持 gnu 宿主自带 self-contained 链接器）。
- **workspace 版本继承**：产品版本 / edition / rust-version / license 收敛到根 `Cargo.toml` `[workspace.package]`，5 个产品 crate 改 `*.workspace = true` 继承，发版 bump 只改一处；`dd-protocol` 保持独立 1.0.0 版本线。`release.yml` 与 `tools/package.sh` / `tools/portable_zip.ps1` 的版本读取全部改指根 `Cargo.toml`（继承后 crate 内清单不再含字面 version）。
- **发布产物可验证**：Release 新增 `release-sums` job——统一生成 `SHA256SUMS.txt`（覆盖三平台全部资产，`sha256sum -c` 可验）+ `actions/attest-build-provenance` 构建出处证明（`gh attestation verify` 可验来源）。
- **三平台 clippy 同门禁**：清零非 Windows 侧 41 条死代码/未用导入告警（Windows 专属项补同名 cfg；被测试引用项用 `#[cfg(any(windows, test))]`）；`check-linux` / `check-macos` 增 `cargo clippy --workspace --all-targets -- -D warnings`（两目标实测 0 告警）。
- **写盘失败注入去 OS 权限化**：dd-host / dd-gui 各拆出 `atomic_write_with(path, bytes, writer)`（生产路径不变），r02 / r17 三个失败注入测试改恒 `Err` writer 桩——root 容器（无视 `chmod`）与非 Windows 不再必挂，`share_mode(0)` / `chmod` 注入分支删除。
- **非 Windows 字体修复**：O5-a 移除内置字体后非 Windows 构建的字体集**必然为空**（界面文字不可读）——新增系统字体发现（标准目录扫描，CJK 命中优先、无 CJK 回落任意系统字体并 warn、空集 warn），空字体降级日志 debug → warn，新增字体非空回归锚单测。README（中英）与 README-dist 补「中文需系统 CJK 字体（建议 fonts-noto-cjk）」运行时依赖。
- **社区基建**：新增 CONTRIBUTING.md（环境 / 三关命令 / 仓库纪律）、SECURITY.md（私密漏洞报告渠道 + 信任模型简述）、3 个 issue 模板（Bug / 扩展开发 / 功能建议）。

### refactor-structure 批次 A——platform.rs 目录化（2026-10-21；2026-10-31 核对轮补载）

- **纯搬运零行为 / 零 API 变更**（[refactor-structure](./docs/refactor-structure-2026-10-21.md) §4.1，对应 A1 / B2）：`platform.rs`（1,155 行，方案口径）目录化为 8 个子模块——可单测纯文本（`split_file_url` / `percent_decode` / `to_windows_path` / `reveal_path_allowed`）拆出为 `paths` / `shell` 可单测单元，与 Win32 FFI 分离；零 API 变更（提交说明口径）。
- **真机冒烟（方案 §10.3，2026-10-21 自动化执行）**：fonts（截图中 / 英 / 图标无缺字方块）、dwm（`DwmGetWindowAttribute` 取证 Mica + Round）、window（居中逐像素吻合，`(1904−984)/2 = 460`）三模块取证通过。
- **补载记档**：本批落库（`ff7817f`，2026-10-21）时漏登 CHANGELOG 小节与 implementation.md 台账行（同日台账仅记「文档结构整理」批）——`[0.3.0]` 归段核对轮（2026-10-31）发现补载，工作事实以方案 §4.1 / §10.3 与提交说明为准；台账行同轮补记。

### 便携包产物链接口 + 文档收口门（2026-10-17 收口批）

- **`tools/package.sh`（Windows 分支）现在直接产出便携包** `dist/dd-run-<ver>-portable.zip`：新增**单一来源** `tools/portable_zip.ps1`（`package.sh` 与 `release.yml` 同调），消除此前「本地重打包只出 exe + sidecar、zip 靠 CI 补」的成员集合不一致——本地可交付件与 Release 附件自此同口径。zip 条目名一律正斜杠由脚本内 .NET `ZipArchive` 显式指定，并自带反斜杠条目断言（fail-closed）。
- **O13 文档一致性 CI 扫描落地**：`tools/docscan.mjs` 在既有「跨文件链接可达 + INDEX 行数登记」两项之外，新增第③项「**文档引用文件存在性**」机检——只看反引号包裹的**仓库根相对路径**（`crates/` `tools/` `docs/` `examples/` `.github/` 前缀 + 已知扩展名），刻意不判简写源码路径与上游/外部引用以保高精度；`ci.yml` Windows job 增 `node tools/docscan.mjs` 收口门（与项目「文档回写六处」第⑥步同源）。首跑即实修 4 处归档后未更新的链接标签（详见本段「文档状态校正」与 O13 落地记录）。

### 面板滚动与在途重绘修复（2026-10-16 真机反馈两项）

- **回车启动应用后面板滞留才关闭**：egui 按需重绘，invoke 结果经 channel 返回不触发重绘，`Dismiss` 裁决滞留到下一次外部事件。修复 = 在途期间以 30ms 间隔 `request_repaint_after`（与列表 Loading 的 33ms 轮询同范式），结果消费后自动停止。
- **滚动后重开面板不回顶**：egui `ScrollArea` 状态按 widget Id 跨隐藏周期持久化，鼠标滚动留下的 `scroll_follow=false` 使重开停在旧位置。修复 = `show()` 复位分支补 `scroll_follow = true`（扩展 `Hide` 保留状态、`reset_on_show=false` 语义不变）。
- **嵌套页（文件搜索）改查询后停在旧滚动位置**：新增 `PageState.scroll_to_top_pending` / `scroll_to_top` 两态——查询变化丢弃旧回顶请求，非加载态结果落地转一次性回顶，失败/空结果取消；回顶期间抑制选中项 `scroll_to_me` 跟随避免打架，绘制后 `take` 消费（仅一次）。

### 文档状态校正（2026-10-17）

- `implementation.md`「产物与分发」与「§5 版本与发版」由 v0.2.0 校正为 **v0.2.1**（含三平台产物口径）；`INDEX.md` §5「macOS / Linux 实际构建与验收」由「仅设计层，无产物」更正为「已发布 `linux-x86_64` / `macos-aarch64` tar.gz，真机验收腿进行中」。

### 发版验证（2026-11-23，tag v0.3.0）

- `tag v0.3.0` → release run 45190414768 **全 success**（Windows portable zip / linux-x86_64 / macos-aarch64 三个构建 job + 「SHA256SUMS + build provenance」job）。
- Release 附着件：`dd-run-0.3.0-portable.zip` 4,647,368 B（内含 `dd-run-0.3.0.exe` 9,244,672 B + `dd-ext-search.exe` 860,672 B + 清单 + 清单 `.sig`）、`dd-run-0.3.0-linux-x86_64.tar.gz` 5,195,449 B、`dd-run-0.3.0-macos-aarch64.tar.gz` 3,673,353 B、`SHA256SUMS.txt` 291 B。
- 端到端验证：本机下载三件逐条比对 **SHA256SUMS 全中**；`gh attestation verify dd-run-0.3.0-portable.zip --repo Yang-SH/dd-run` **exit 0**（build provenance 可验证）——未完善事项清单 §3.3 销项。
- 版本单点：根 `Cargo.toml` `0.3.0`（5 个产品 crate 经 `version.workspace` 继承；dd-protocol 保持独立 1.0.0 线）。

## [0.2.1] - 2026-10-11

### 发布摘要（自 0.2.0 起的变更）

- **跨平台（O6 代码侧收口）**：三平台阻塞 CI 门禁（windows / linux / macOS：build / test / conformance / roundtrip）；macOS / Linux 运行时对齐第一批——全局热键接入 `global-hotkey` crate（Linux 仅 X11，Wayland 优雅降级）、单实例互斥（Unix socket bind）；**打包链平台化**：发布新增 `dd-run-<ver>-linux-<arch>.tar.gz` 与 `dd-run-<ver>-macos-<arch>.tar.gz`（单二进制 + 运行时依赖 README；文件搜索 sidecar 为 Windows 专属不随包）。真机验收腿进行中。
- **扩展签名（O14）全链落地**：发行方 Ed25519 真钥轮换 + 种子入 CI secret + CI 自动签发实证——发版便携包随附有效 `.sig`，随包扩展「签名 Valid → 免同意」；清单 schema v1.0 零改动。
- **随批修复**：热键重注册降级分支 `rolled_back` 事件契约偏差（防 UI 误报「未注册」）；release.yml 签名 secret 内容/路径错配（原会静默跳过签名）；`dist/dev` 自检工具陈旧；hotkey 重注册 `result` 初始化告警。
- **升级注意**：无行为变更（Steam 搜索等 0.2.0 行为不变）；Windows 单件约 +1.2%（扩展签名链增量）；macOS / Linux 包为 CI 门禁预览版（热键/双开提示等运行时腿待真机验收）。

### O14 密钥仪式完成：发行方真钥轮换（2026-10-11）

- `PUBLISHER_PUBLIC_KEY_HEX` 占位公钥轮换为**发行方真钥公钥**（`signing.rs` 常量与模块头注释同步）；真钥种子仅存于 Release 工作流 secret `DDRUN_SIGN_KEY` 与发行方离线保管，永不入库。占位期无任何有效 `.sig`，兼容面为零。
- **随仪式修正**：① release.yml 补「Materialize signing key」步——secret 内容落 `RUNNER_TEMP` 临时文件供 package.sh 签名钩子按路径消费（原配置 CI 会静默跳过签名）；② package.sh dev 工具（dd-run-cli/dd-ext-sample）拷贝前先构建（原拷 target 残留，曾为缺签名子命令的旧版）。
- 端到端预演通过（2026-10-11）：真钥签发随包 `.sig`（双 SHA256 锚格式逐位符合设计），新内置公钥离线校验 ✅（exit 0）；篡改/换钥拒绝腿批量确认。**CI 自动签发已实证**（同日 Release dispatch run 38139151768 三作业全绿，Windows job 日志 `✅ 已签发`）；正式发版（版本提升 + tag）待定。

### O6 批次四：打包链平台化（三平台发布产物，2026-10-11）

- **Linux/macOS 免安装发布包**：release.yml 三平台矩阵——新增 `dd-run-<ver>-linux-<arch>.tar.gz` 与 `dd-run-<ver>-macos-<arch>.tar.gz`（单二进制 + README-dist.txt：运行时系统库清单 / 数据目录 / filesearch 缺席说明），附着至同一 GitHub Release；`tools/package.sh` 平台分支化单一来源（Windows 分支逐字节不动）；加 `workflow_dispatch` 供无 tag 构建验证。
- **运行时依赖清单**（README-dist 承载，源码实证 winit 0.30 dlopen 面：x11-dl 四模块 + libxcb + xkbcommon-dl + glutin libEGL/libGL）：Linux **按会话类型二选一**——X11 会话需 `libx11-6 libx11-xcb1 libxcb1 libxcursor1 libxi6 libxkbcommon0 libxkbcommon-x11-0 libegl1 libgl1`，Wayland 会话需 `libwayland-client0 libxkbcommon0 libegl1 libgl1`（Debian/Ubuntu 包名）；macOS 系统框架自足。缺库启动即报错、非静默。
- **发布链验证口径**：本批 = 脚本/YAML 校验 + Windows 分支全量回归 + 双目标交叉 check；三平台发布 job 真跑归下一次 tag（或 workflow_dispatch 手动验证）。
- **README 平台口径同步（英中两份）**：「仅发行 Windows 版 / 平台层占位」改为「Windows 主力 + macOS/Linux CI 门禁预览」（注明已跨平台的组件与 Windows 专属降级面）；构建与打包表补非 Windows 产物行与 package.sh 平台分支说明；Windows 单件尺寸实测修正 8,670,720 → **8,778,752 字节**（O14 签名链增量此前未同步）。
- **随批修复（O14 批次二集成缺口，核对产出轮发现）**：release.yml 注入的 `DDRUN_SIGN_KEY` 是 secret **内容**（hex 串），而 package.sh 签名钩子按**文件路径**消费（`-f` 判定 + `--key` 传参）——真钥仪式按原配置执行时 CI 会**静默跳过签名**。已在 release 补「Materialize signing key」步：secret → `RUNNER_TEMP` 临时文件（随 runner 自动清理、不入产物）后经 `GITHUB_ENV` 重指路径；secret 未配置时零操作。
- **随批修复（密钥仪式踩坑）**：`dist/dev/` 的 dd-run-cli.exe 是 O14 批次二之前的旧产物（缺 `--gen-sign-key` 等子命令）——package.sh 的 dev 工具拷贝步从不构建、直接拷 target/release 残留。已改为拷贝前先 `cargo build --release -p dd-run-cli -p dd-ext-sample`；并实测裸 `cargo build --release` 在 PowerShell 下因 windows-gnu 工具链不在 PATH 报 dlltool 缺失（已知环境坑，package.sh 的 PATH 兜底即为此设），本机直跑须先补 self-contained PATH 或用 Git Bash。

### O6 批次三：非 Windows 运行时对齐第一批（全局热键 + 单实例互斥，2026-10-11）

- **全局热键跨平台落地**（optimization-plan §2.6.2）：非 Windows 从「无系统热键占位」升级为 `global-hotkey` crate 0.8 真实现——专用线程 + mpsc 命令通道，事件/seq 协议/失败回滚语义与 Windows 逐位一致；Linux 仅 X11（Wayland 走既有「启动降级为无热键」路径），依赖仅登记 non-Windows target（Windows 构建零影响）。设置页位掩码口径不变（Win 位在 Linux 映射 Super、macOS 映射 Cmd），新增映射纯函数 + 3 条单测随 Linux/macOS 门禁执行。真机腿（热键实按 / Wayland 降级提示）归 O6 ④。
- **单实例互斥跨平台落地**：非 Windows 从「允许双开」升级为 Unix domain socket `bind` 互斥（std-only 零新依赖）——`connect` 探活判活实例、崩溃残留死链自动清理、`AddrInUse` 并发窗口按已在运行处理；路径 `$XDG_RUNTIME_DIR/dd-run.sock`（回落 per-user `$TMPDIR`）；listener 有意泄漏至进程退出（与 Windows 不 CloseHandle 同口径）。第二实例提示暂为 stderr 双语文本。

### 安全与卫生（O9 + F4/O10 + O11 收口批次，2026-10-11）

批次依据《dd-run 优化方向规划（O9–O14）》v1.4 与修复实施方案 F4；验收 `cargo test --workspace` 611 passed / `clippy --workspace --all-targets -- -D warnings` / `fmt --check` 全绿。

- **O9 确认门覆盖嵌套 shell**（严审报告 P4 闭合）：Shell 运行确认门新增嵌套 shell 启动器词表 `cmd` / `call` / `powershell` / `pwsh` / `wmic` / `robocopy`——段首词命中即整段过确认门，闭合 `cmd /C del …`、`call del …`、`powershell -Command "Remove-Item …"`、`robocopy /MIR` 等"借壳执行"绕过面；含 `^` 转义符（`d^el` 类，执行期还原）的查询整体弹确认。新增 7 条绕过样例 + 回归负例单测。定位不变：只扩大确认触发面，不新增拦截（护栏非沙箱）。
- **F4（O10 跟踪）MSRV 声明 + 清单不再补全 `.cmd`/`.bat`**：6 个 crate 声明 `rust-version = "1.95"`（实测依赖图 eframe/egui 0.36.2 下限；≥ BatBadBut/CVE-2024-24576 修复线 1.77.2，安全不变式满足）——旧工具链构建被显式拒绝；`resolve_executable` 裸名只补 `.exe`，清单需要批处理时直写完整路径或 `cmd.exe /C xxx.bat`。**行为变更**：裸名只剩同名 `.cmd`/`.bat` 的第三方清单从"可用"变"扫描跳过 + 设置页可见原因"（fail-closed）；内置扩展全部指向 `.exe` 不受影响。新增测试 `resolve_executable_no_longer_completes_cmd_bat`。
- **O11 CI/仓库卫生三件套**：`ci.yml` / `release.yml` 全部 action SHA pin（`actions/checkout`、`Swatinem/rust-cache`、`taiki-e/install-action`、`softprops/action-gh-release`，均取 deref 后 commit SHA + 行尾版本注释，防 tag 强推）+ 各 job 补 `timeout-minutes`（check/audit 30、release 45，防挂起占满 6 小时配额）；根目录 3 个设计稿 HTML（`cmdpal-ui-mockups` / `cmdpal-ui-optimization-v5` / `cmdpal-window-material-effects`）归档至 `docs/archive/`，README 与文档活链接同步改写。
- **O14/F12 批次一：扩展签名验签落地**（选型稿 §4 推荐方案）：`dd-host::signing` 模块 + trust 判定链三态整合——发行方 ed25519 签名（`.sig` 旁挂，清单字节零改动）Valid 免同意 / Invalid fail-closed 告警（`sig_invalid` 位）/ 无签名现行同意流零变化；用户 Deny 优先于签名免同意（R-12 ⑤ 同款）。内置公钥为占位钥（种子即弃）——真钥签发链随批次二；新测试 12 条先红后绿。依赖：`ed25519-dalek`（纯 Rust，lock 实测 +23 条目）。
- **O6 批次二：spawn 类 roundtrip 接入三平台门禁 + 运行时收敛清单成文**（六消费面守卫审计：热键/托盘/DWM/单实例/钩子/sidecar 的非 Windows 降级语义与真机腿清单，optimization-plan §2.6.1）。
- **O6 首批（Phase 3 启动）：CI 三平台构建矩阵（探索批，非阻塞）+ D2 哈希缺口跨平台收口**——非 Windows 信任门禁改走纯 Rust `sha2`（lock 零新增），S-05/钉扎/签名三态在 Linux/macOS 同语义 fail-closed；NIST 向量测试全平台运行。**探索批已转正为阻塞门禁**（build/test/conformance smoke；CI #96 四作业全绿——首轮红经临时 relay 工作流回放诊断（用后即删）修复：E0463 目标硬编码、O5-a 连带后端缺失、两测试平台前提）。**交叉检查修复两处平台缺口**：O5-a 特性收窄连带关掉 eframe 的 Linux x11/wayland 后端（补回）；`apply_window_chrome`/`set_window_border` 缺 cfg(windows) 门（补门）——`cargo check --target linux/apple` 双目标零 error。
- **O14/F12 批次二（工具链）：签发/校验 CLI**：`dd-run-cli --gen-sign-key / --sign-ext / --verify-ext-sig`（密钥仪式 + 随包 .sig 签发 + 离线校验预演）；package.sh 签名钩子（`DDRUN_SIGN_KEY` 未设置自动跳过）+ release.yml secret 注入。**体积实测**：宿主单件 +100,352 B ≈ **+1.16%**（pre-O14 worktree 基线隔离对比；sidecar 恒定）。仅余人工密钥仪式。
- **O14/F12 批次三（可独立部分）：签名告警与契约登记**：设置页扩展卡新增「发行方签名校验失败」告警行（fail-closed 已拦截的扩展不再沉默）；manifest-schema.md 新增「分发签名」节（当时登记为 §9，现为 §11）（.sig 发现/格式/三态成文，清单字节零改动）；security-audit S-12 入账（v1.9）。
- **O12 巨型文件拆分（同日第二批）**：`ui/settings_view.rs`（4104 行）、`settings.rs`（2299 行）、`app/keys.rs`（1330 行）目录化拆为 15 个文件（最大 976 行），纯搬运 + 重导出、零行为改动（行级 multiset 核对 + conformance/roundtrip 自检）；`crate::settings::*` 等 27 处外部引用路径不变。三个独立 commit，不与功能改动混批。
- **随批修复**：存量 clippy `explicit_auto_deref`（`panel.rs:576`，干净 HEAD 即触发，非本批引入，挡验收门禁顺手收口；该问题亦为推送前 CI #71/#72 连续两轮红灯的根因）。

## [0.2.0] - 2026-10-07

### 发布摘要（自 0.1.1 / 2026-09-10 起的累计变更）

- **文件搜索成型**：`Ctrl+F` 直达 + 文件结果改用 Shell 真实图标（12 类 glyph 降为回落）+ everything-ipc 主通道（`es.exe` 降为回落且失败不再静默）+ 图标分层异步（按真实路径档首抽 191–704 ms → **0.32 ms**）+ 零依赖 PNG 编码器（sidecar 912,384 → **831,488 B**）+ 端到端首屏计时插桩与真机采样（带词进页 **p95 102 ms ≤ 200 PASS**）。
- **安全与稳定性加固**：安全审计 S-01–S-11 **11/11 闭环**（命令注入、NDJSON 无界缓冲、`open_url` scheme 白名单、图标读盘/解码双上限、扩展信任门禁、危险命令二次确认、剪贴板上限+溯源、reveal 路径收紧、缓存名指纹、`entry.env` 保护、序列化 panic 面归零）+ R 系列 **26 项**（`screen_rect` 崩溃、非原子写盘、无界队列、内置超时、panic 取证落盘、单实例互斥、静默失败 toast 化、IME Enter 守卫等）。
- **设置与个性化**（B1–B4 / T9 / T11）：材料注册表化 + 云母 Alt + 着色三模式、Esc/退格/单击/动效行为项、背景图通道一期（Fill/Stretch UV + mtime 门控缓存 + 负缓存）、**Steam 游戏默认不参与搜索**（`steam` 机器标签 + 设置页开关，**行为变更**）、恢复默认外观、N5 导入链同步。
- **功能向增量**（N1–N5）：自定义直达命令、内置扩展配置通道（`DD_EXT_CFG_*`）、浏览器书签搜索（Chrome/Edge，第 6 个内置扩展）、warm 容量可配置（1–16）、设置导出/导入（机器态与 `trust.json` 永不随行）。
- **热键链路**：PowerToys 式捕获对话框 + **seq 确认协议**（根治「冲突只拦截一次、第二次假成功」）、托盘标签随改绑动态化、启动注册失败可见（toast + 未注册徽标）。
- **体积与性能**：O5-a 移除 eframe `default_fonts` → 宿主单件 **-1.35 MiB ≈ -14%**（字形穷举 943/944 全覆盖）；文件搜索图标验收 A-IC 八项 8/8 闭环。
- **工程与文档**：`tools/docscan.mjs`（链接 + INDEX 行数双门禁）、`tools/glyph_coverage_check.mjs`（运行时字体栈字形穷举）、`tools/gui_e2e_parse.mjs`（E2E 判读 Node 版，本机无 Python）。
- **升级注意**：Steam 游戏升级后默认从搜索结果中消失（设置 → 搜索 → 「Steam 游戏」开关打开即恢复）；数据目录与 `config.json` 格式向后兼容，无需迁移。

### 验收（§速度项真机采样收口：输入到首屏 p95 102 ms ≤ 200 PASS，2026-10-07）

- **数据**：用户真机采样（修复后构建）11 条原始样本——带词进页子集 7 条 **min 36 / p50 48 / p95 102 / max 102 ms**，rtt max 93、渲染 max 8 ms；p2 报告 §5 #4 开放项（挂 18 天的「真机采样待做」）正式闭环（search-file v3.13 §6.3 销勾）。
- **埋点口径修正**：`query=0` 清空回 hint 落地不结算样本——其去抖等待（实测 238–440 ms）属设计内防抖、无「输入 → 首屏」语义，计入会拉成假 FAIL（首轮 4 条实证）。此后采样免人工剔除。
- **随轮验证**：Ctrl+F 光标置尾腿通过（当日修复，用户未再报）。
- 三关复跑 596/0 全绿；dist 重打包（**最终交付件** `dd-run-0.1.1.exe` 宿主 8,670,208 B / sha256 `81d04809…`，dist 与 `target/…/release/dd-run.exe` 同哈希；E2E 埋点批记录的 `ae22b56d…` 为该批中间构建，已被口径修正后的重建取代）；判读 `node tools/gui_e2e_parse.mjs`。

### 修复（Ctrl+F 带词进页搜索框光标跑到最前面，2026-10-07）

- **现象**（用户真机反馈）：根页输入关键词按 `Ctrl+F` 进文件搜索页，页内搜索框已回填关键词，但光标停在文本最前面，续接输入语义错乱。
- **根因**：query 经 `open_page` → `set_query` 绕过输入框回填数据模型，屏幕侧 egui `TextEditState` 的光标不随之外移（新档默认行首 / 旧档留在根页位置）。
- **修复**：`panel.rs` `want_focus` 消费点——回填 query 非空时 `load_state` → `set_char_range(尾部)` → `store_state`，与 R-23 粘贴截断置尾同一手法；空 query 零变化，根页召唤携旧词时同样落尾（Windows Run 语义）。
- **验证**：三关全绿（596 passed / fmt 零差异 / clippy 零告警）；无专设单测——TextEdit 焦点/光标属 egui 运行期状态，headless 不可覆盖（同 R-23 置尾腿口径），随真机采样轮验证；dist 重打包。

### 修复（E2E 首屏插桩死代码：`e2e_dispatch_at` 从未赋值，样本 18 天未创建，2026-10-07）

- **发现**：首次真机采样——用户 `Ctrl+F` 带词进页两轮（日志 `Ctrl+F：进入文件搜索页 query=Some("ces"/"asdf")` 在案）而 `E2E 首屏:` 零输出；回读代码实锤 v3.11（`d172260`，2026-09-19）原插桩 `e2e_dispatch_at` 全仓**只有声明 / 置 None / 参与落地 `zip`**，从未赋 `Some` → `zip` 恒 `None` → 样本永不创建。「真机采样待做」期间无人跑过埋点，故 18 天未暴露。
- **修复**：`page.rs` 两处补 `e2e_dispatch_at = Some(Instant::now())`——`fetch_page_warm`（请求实发时刻，thread spawn 前）与 `fetch_page_reheat`（分派起点含复热期，rtt 记「复热 + 往返」保守口径）。
- **回归锚**：新增单测 `e2e_dispatch_at_set_on_warm_fetch`（make_app + dying_client 夹具：带词进页后 input / dispatch 双起点必须同时在位）。
- **验证**：`cargo test --workspace` **596 passed / 0 failed**（基线 595，+1），fmt 零差异、clippy 全仓零告警；dist 重打包（宿主 sha256 `ae22b56d…`——该批中间构建，同日口径修正批重建后最终交付件为 `81d04809…`，见上方采样收口条目）。
- **同批**：E2E 判读工具移植 Node 版 `tools/gui_e2e_parse.mjs`（见下条）。

### 工具（E2E 判读移植 Node 版：`tools/gui_e2e_parse.mjs`，2026-10-07）

- **动因**：本机无 Python 解释器，`gui_e2e_parse.py` 不可运行——E2E 真机采样的判读环节断链；项目已有零依赖 Node 工具先例（`docscan.mjs` / `glyph_coverage_check.mjs`）。
- **移植**：与 Python 版逐行对齐（同一正则埋点、nearest-rank 百分位、`--budget-ms` 门禁、退出码 0/1/2），合成样本三态验证过（PASS / FAIL / 文件不可读）。零运行时依赖（`node:fs` 仅此一项）。
- **配套注记**：`search-file.md` §10.7 判读命令改 Node 版；walkthrough checklist E2E 采样行补「根页输入关键词 → Ctrl+F 带词进页」采样口径与判读命令。

### 验收（用户真机走查批量收口，2026-10-07）

- 用户确认「真机走查基本无问题」——本机可做走查腿全部按批量确认口径收口：R-22（IME 回车守卫）/ R-23（超长粘贴）/ seq 冲突协议替代腿 / S-03·S-07·S-08·S-05 安全走查 / K 批 V-1~V-7 / N1–N5 用户腿（N1 path 腿另有 stderr 日志实证）/ T9·T11 剩余腿 / A-33-03（`%`/`#` 打开验证）。
- **记档口径注**：批量确认为用户总体结论，非逐腿判据 + 截图记录；后续任一腿发现问题即单项重开（相关文档均留此注记）。
- **仍待办**：E2E 首屏采样（需日志数据出 p50/p95 + 200ms 门禁）、V-14 多屏腿（需多显示器/RDP 硬件）、R-21 黄线腿（需无拦截他机）；「捕获期解注册当前组合」记入 stability-plan §7 缓办占位备立项。
- 关联回写：stability-plan v1.25 / future-features-plan v1.9 / settings-personalization-plan v1.5 / settings-keys-typography-plan v1.2 / search-file.md A-33-03 注记 / implementation.md（L11 收口 + 沿革）。零代码改动。

### 验收（自动化真机走查批次：R-08 / O4 / F2 复验 / 体积复核，2026-10-07）

- **R-08 sidecar 链路冒烟（三口径收口）**：停用户会话 Everything 实例（服务实例不承载 IPC 窗口，`es.exe` 实测 rc=8）+ `DDRUN_ES_PATH` 桩 es.exe（探活静默 exit 0；查询输出 300 个 GBK「中」后 exit 0 / 8 两形态）直驱真实 `dd-ext-search.exe`（NDJSON `initialize` → `get_items`）：形态 A（exit 0 + 非 JSON 超长 GBK stdout）→ `files.error` 项 subtitle **恰 200 字符按字符截断、零 panic**；形态 B（exit 8 + 超长 GBK stderr）→ 「es.exe 退出码 8：…」显式上屏，**不再静默降级为空结果**（A-33-06 口径保持）。走查后 Everything 已恢复。详见 stability-plan v1.23。
- **O4 崩溃链路真机复现**：dist 实例运行中外部终止 filesearch sidecar → 1 Hz 看门狗帧当帧检出并落 debug 级分级日志（「扩展进程已退出：com.ddrun.filesearch（崩溃/非 0 退出码）…诊断：退出码 1；stderr 尾行」+「连续崩溃 1/3」熔断计数）。详见 optimization-plan v1.9 §2.4。
- **F2 密度三档 + I1 占位层级真机复验**：config 预置 density 三档 + `PostThreadMessageW(WM_HOTKEY)` 唤起 + CopyFromScreen 截图——三档行高与面板高度逐档递增，真实图标 / glyph 弱色占位层级清晰（截图留档 `%TEMP%\ddrun-walk\density_*.png`）。详见 icons-typography-plan v1.3。
- **重打包体积复核（L11 余待办销项）**：dist 与 release sha256 一致（`caff43a1…`），宿主 8,668,672 B / sidecar 832,000 B——与 T11 批记录一致，implementation.md L11 行更新。
- 全程零代码改动、零新增依赖；走查后 config 已还原、用户实例已重启。

### 功能（T11 落地：Steam 游戏默认不参与搜索 + 搜索开关，2026-10-07）

- **需求**：Steam 游戏不再默认出现在搜索结果中；设置页新增开关控制是否显示。对老用户是**行为变更**（升级后 Steam 游戏默认从搜索中消失），开关打开即恢复。
- **协议零改动**：复用 `CommandItem.tags` 既有可选字段——apps 扩展给 Steam 条目下发机器标签 `"steam"`（同 filesearch `"files"` 标签先例）。`dd-ext/builtins/apps.rs`：`App` 增 `steam: bool`，`.url` 分支按 `steam://` **前缀**打标（不按 `steam_appid()`——后者仅解析 rungameid 形态，白名单放行的 run/open/rungameid 三形态按 appid 会漏标；安装过滤仍走 appid 分支，职责分开），`top_level_from` 统一映射。
- **设置**：`Settings.search_steam_games` 布尔，**默认关**；旧 config 缺字段 / 类型损坏回落关（防御性解析惯例）。`PanelState.steam_hidden` 默认隐藏，空查询首屏与关键词匹配两分支均排除；与「搜索应用」开关 AND 正交叠加（关「搜索应用」时 Steam 游戏本就不在结果中）。
- **生效**：设置页「搜索」分区「搜索行为」卡由单行扩两行（新增「Steam 游戏」开关行，排版同行 1）；变更经 `apply_search_steam_games` 即时生效 + 原子落盘；聚合落地链（`poll_aggregate`）同步。i18n 2 键 zh/en。
- **验证**：新增单测 3 条（打标映射 / `search_steam_games_roundtrip` / 过滤与 AND 叠加），`cargo test --workspace` **595 passed / 0 failed**（基线 592，+3），fmt 零差异、clippy 全仓零告警；release + dist 重打包（sha256 一致，宿主 8,668,672 B，较 O5-a 基线 +5,120 B；sidecar 832,000 B；便携 zip 同步刷新 4,202,937 B——此前停留在 10-03 旧 exe，O5-a 批未刷新，本批补上）；GUI 冒烟 6s 存活、冷启动 848 ms 无回归、6 内置扩展全 warm；字形穷举 943/944（唯一例外 U+000A 非渲染字形，与 O5-a 基线口径一致）。**真机走查待用户会话**。

### 验收（A-IC-02b 空闲复测销项：图标验收八项 8/8 闭环，2026-10-07）

- **复测**：`tools/icon_acceptance.py --cold` 空闲时段重跑——A-IC-02b 按扩展名首抽 max **36.47 ms ≤ 40 通过线**（各档 36.47 / 12.06 / 13.58 / 8.79），其余七项全 PASS、0 失败（证据 `target/acceptance/icon-acceptance.json`）。
- **定性**：此前两轮压线（50.29 / 66.84 ms，观察线 60）确为机器负载——与同轮缓存命中同步抬升（0.10 → 0.14–0.21 ms）、编码单张 0.6188 ms 探针互证；判据不变（≤40 通过线 / 60 观察线），该项不再观察。
- **回写**：`search-file.md` v3.12（§10.6 改写 + 版本演进）、`INDEX.md` §5 未闭环项移除该残留——文件搜索图标验收（A-IC-01…A-IC-10）全部闭环。零代码改动。

### 性能（O5-a 落地：移除 eframe `default_fonts`，宿主单件 -1.35 MiB ≈ -14%，2026-10-07）

- **承接**：[optimization-plan.md](./docs/optimization-plan.md) §2.1 O5-a——2026-10-05 收益量化（10,082,816 → 8,663,552 B）与真机首屏抽查后，唯一悬置为「全量字符串穷举 tofu 走查」前置与维护者拍板。维护者拍板「移除」，本批收口。
- **程序化穷举（前置判据收口）**：新增 `tools/glyph_coverage_check.mjs`（零依赖 Node 脚本，可复跑）——解析运行时字体栈五文件（segoeui / msyh.ttc / seguisym / SegoeIcons / segmdl2）cmap 取码位并集，对 dd-gui / dd-ext / dd-host 全部源码剥注释后的字符串与 char 字面量（含 `\u{...}` 转义）逐码位判覆盖：**942 码位中仅 U+000A（字符串内换行、非渲染字形）无覆盖，PASS**。
- **改动**：`crates/dd-gui/Cargo.toml` eframe features 收窄为 `["glow"]`（唯一改动面）。`FontDefinitions::default()` 无该特性时返回空集，`platform.rs` 叠加逻辑天然兼容；族序重排 `retain` 自动剔除不再注册的 `NotoEmoji-Regular` / `emoji-icon-font`，最终族 `[segoe, cjk, sym, icons]`。**接受副作用**：运行期用户数据（书签 / 扩展结果标题）中的 emoji 呈 tofu（UI 文案穷举零缺字不受影响）——真机走查腿复核（walkthrough checklist §5）。
- **回归修复**：`dropdown_width_clamps_zh_and_en` 依赖 headless 默认字体测宽，空字体集下测宽恒 0——测试装入系统 segoeui.ttf 复原测宽前提（测试仅在 Windows 跑），测试总数不变。
- **验证**：fmt 零差异 / clippy 零告警 / `cargo test --workspace` 592/592 全绿；windows-gnu release 重编实测 **8,663,552 B**，与 2026-10-05 预测值分毫吻合。

### 修复（CI #58 flaky 测试定位与夹具修复，2026-10-06）

- **根因**：`roundtrip_m2_invoke_get_items_items_changed`（`dd-host/tests/roundtrip.rs:333`）——样例扩展按协议设计在**回包后**补发 `items_changed`，而宿主 `poll_notifications` 是非阻塞 `try_recv`；测试消费 invoke 响应后立即断言通知在队，CI runner 上通知尚在管道飞行即轮空（`left: [] right: [None]`）。**定性为测试夹具时序断言缺陷，非产品缺陷**（生产宿主按帧周期轮询）。
- **修复**：测试侧新增 `poll_notifications_until` 有界重试轮询（累计至恰好等于期望，2s 上限），两处断言点（④页级 / ⑤顶层）同修——④同属此竞态只是未发作。
- **取证通道**：失败日志经临时 GitHub Actions 工作流搬运（Actions 内 `GITHUB_TOKEN` 具 `actions:read`，匿名注记无细节、存储 PAT 过期；工作流用完即删）。
- **验证**：受影响测试连跑 5 轮全绿；三关 592/592、fmt 零差异、clippy 零告警、docscan 门禁 0 漂移。注：`run_capture_timeouts_long_command`（5s 墙钟界）与 `cold_start_timer`（2ms 下界）存在理论慢机敏感面，未发作不动，再现 CI 瞬时失败时优先复查。

### 维护（六日产出核对 + 文档回写纪律工具化，2026-10-06）

- **核对**（09-30 → 10-06，35 提交）：台账 559→592 单调一致、声称的 33 条新测试全部真实存在、内置扩展注册与 R 系列勾选一致、窗口 CI 10 次；修正 INDEX 行数漂移 ×3 + **CHANGELOG 存量漂移 412 行**（09-29 体检后各批未同步累积，非本窗口引入）。
- **纪律工具化**：`tools/docscan.mjs` 增「INDEX 行数登记 vs `wc -l` 实测」检查（与链接可达合并，任一漂移 exit 1）；批次纪律「文档回写五处」升**六处**——第⑥步 = docscan 收口门（optimization-plan §3 尾注 + settings-personalization-plan §5 同步）。
- **flaky 排查**：CI #58（纯文档提交）Test(workspace) 瞬时失败，同代码其余 4 次全绿；静态扫描无测试级非确定性模式、本地 3 轮全量稳定——属 CI runner 环境偶发，日志需 admin 权限待维护者核查。

### 功能（T9 落地：背景图通道一期，2026-10-05）

- **承接**：settings-personalization-plan §3.2 P2 / §5（B1–B4 落地后方案内最后一个未实施项）。`Settings` 新增 `background_image_path`（Option，trim 空串归一 None）/ `background_image_opacity`（0–100，默认 20 = 对齐 CmdPal `BackgroundImageOpacity`）/ `background_image_fit`（Fill 等比裁剪铺满 / Stretch 拉伸，默认 Fill）/ `background_image_tint_intensity`（0–100，默认 0）。config.json 往返覆盖、越界 clamp、类型损坏回落、旧版本字段缺失零迁移。
- **一期互斥语义**：设了背景图 = 该图即面板背景——`refresh_backdrop` 按 effective = None 走（材质 / 着色 / 边框链路整体暂停、设置值保持不动），清除后恢复；设置页材质卡同步置灰 + 提示行。亮度 / 模糊滑杆不做（方案 §4 判缓办）。
- **实现**：新 `ui/backdrop_image.rs`——S-04 同款显式解码限幅（宽/高 ≤8192）+ 超 2048 最长边等比缩略省显存；纹理缓存按 (路径, mtime) 门控增量重建、解码失败**负缓存**（同键不重试防逐帧 IO）；Fill/Stretch 为绘制期 UV 纯函数——resize 只重算裁剪窗口不重解码。绘制 = `draw_panel` 帧首铺图 + 页脚 / CentralPanel Frame 填充置透明让图层透出（行 / 卡片自带不透明底）；解码失败回落无图。
- **UI**：设置页「外观」新增「背景图」卡（材质卡之后）——路径文本输入 + 「设为背景 / 清除」+ 适应 pill + 不透明度 / 着色强度双滑杆（即时生效、松手落盘）；文件不存在与运行期解码失败走 danger 错误行。**零文件对话框依赖**（`rfd` 未引入，方案 §3.2 判定：一期路径文本输入 + 提示）。`apply_reset_appearance` 与 N5 导入链同步背景图字段。
- **依赖**：既有 `image` 0.25 启用 `jpeg` / `webp` 特性（非新增 crate；dist 单文件 9.1M → 9.7M）。
- **门禁**：新增单测 5 条（设置默认 / clamp / 归一 / 往返 + UV 裁剪两向 / 解码垃圾容忍与超限缩略），`cargo test --workspace` **592/592 全绿**，fmt 零差异、clippy 全仓零告警；**cargo audit 随批零漏洞零警告**（340 依赖，jpeg/webp 特性引入的 zune-jpeg / image-webp 等传递依赖均无 advisory）；release + dist 重打包，GUI 冒烟 6s 存活、冷启动 868 ms 无回归。
- **自动化真机走查（当批完成，五腿全过）**：A 设图 Fill 100%（图铺满、云母被互斥遮盖）/ B Stretch（整图无裁拉伸）/ C 不透明度 25% / D 不存在路径（回落实色面板、零 panic）/ E 清图基线（恢复云母玻璃 = 互斥恢复）。**走查发现并当批修复一处缺陷**：背景图生效时图下透出的是 `clear_color`（材质未生效路径为半透明暗色）而非面板色，低不透明度档呈暗浊底（像素实测 (81,80,80)）——修复 = `draw_panel` 画图前先铺不透明面板色底；修复后像素取样与混合理论值精确吻合（(244,201,202)/(202,201,245)）。三关复跑 592/592 全绿，dist 重建后复测确认；config 已还原。剩余用户腿：设置页按钮 / 滑杆拖动（需真实点击）、tint 叠层、resize 实时性。
- **交付件终验（重新打包后全量复跑，9 腿全过）**：N1「直达」分组上屏（注记：直达条目按设计排在列表末尾，矮面板折叠于滚动区外属预期）/ N2 blocklist A/B（三行消失其余原样）/ N3「书签」组渲染（1123 条 warm）/ N4 warm=2 → LRU 驱逐 ×4 / T9 A–D 四腿（Fill、Stretch 像素取证、25% 混合修复复验、失败回落零 panic）；清图基线由 N2-A 兼证。详见 implementation.md §7 同日行。

### 真机走查（N1–N4 自动化腿全过：dist 重建版，2026-10-04）

- **dist 重建**：`tools/package.sh` → `dd-run-0.1.1.exe` 9.1M；sidecar 哈希随构建变化 → trust.json pin 判「同版篡改」拦 filesearch（R-12 fail-closed 真机复证，dev 机已知行为——同版重发须 bump 版本的发版要点再次验证）。
- **走查通道**：config 预置 + `PostThreadMessageW(WM_HOTKEY)` 唤起（窗口矩形 635,250,1285,782 与 V-1 基线逐位一致）+ 截图留档（辅助脚本临时存放 `%TEMP%\ddrun-walkthrough\`，不入仓；合成键盘输入被过滤的约束下，首屏空查询 + 停用集裁剪列表替代键入）。
- **N1 ✅ 首屏呈现腿**：「直达」分组两条预置命令上屏（GitHub/url + 系统盘根目录/path，徽标「直达」）；**N2 ✅ A/B 对比**：blocklist `7-Zip, brave, clash` 三片段重启后对应「应用」行消失、其余原样（多片段解析 + 大小写不敏感 + 输出层过滤）；**N3 ✅ Edge 呈现腿**：真实解析 Edge 书签 **1123 条**渲染「书签」分组；**N4 ✅ 调低腿**：`warm_capacity=2` → 「LRU 驱逐」×4 + warm 空闲回收日志；冷启动 865 ms 无回归。
- **剩余用户腿**（需真实键鼠）：N1 url/path 执行 + 拼音命中 + `javascript:` 拦截、N3 Chrome/拼音/打开、N4 调高腿、N5 导出→清→导入还原、安全回归确认弹窗（S-06/S-07/S-08）、R-22 真实 IME、R-23 粘贴、E2E 首屏采样。走查后 config 已从备份还原。

### 功能（N5 落地：设置导入 / 导出——N1–N5 五项提案全部完成，2026-10-04）

- **承接**：future-features-plan §4.5（本规划最后一项）。`Settings::export_backup` 导出数据目录 `dd-settings-backup.json`（R-02 原子写）——全量字段**减去机器态**（autostart / panel_size）并写 `exported_from` 版本标记；**`trust.json` 永不随行**（S-05 fail-closed：信任绑定本机清单/exe 哈希）。
- **导入**：读同文件 → 整体验证（垃圾文件报错 toast，**不**静默回落默认——那等于清空用户设置）→ 字段级容错（未知字段忽略、越界回落，惯例 ②）→ 两步确认（按钮变「确认导入」，5s 未确认自动撤销）→ 覆盖并应用。
- **机器态保留本机现值**：autostart（注册表）、panel_size（分辨率），以及**热键**（实现细化：改绑须走 seq 确认捕获流程，导入期自动注册有冲突风险——导出物仍含该字段供参考）。
- **应用链**：主题/材质/不透明度/圆角/边框走既有 apply 链即时生效；语言经 `apply_lang`（托盘同步）；warm 容量即时调整（含缩容驱逐）；聚合类配置统一 `engines_dirty`（返回首屏重聚合生效）。
- **UI**：设置页「常规」第 7 卡「导入 / 导出设置」——备份路径 mono 上屏 + tooltip 便于拷贝（零文件对话框依赖，spec §4.5）；成功/失败 toast 全 i18n（zh/en 完备性单测自动覆盖）。
- **门禁**：新增单测 1 条（导出裁剪 + 导入容错 + 机器态保留 + 往返还原），`cargo test --workspace` **587/587 全绿**，fmt 零差异、clippy 全仓零告警。真机走查（导出 → 清配置 → 导入 → 逐项还原）待做。

### 功能（N3 落地：浏览器书签搜索——第 6 个内置扩展，2026-10-04）

- **承接**：future-features-plan §4.3。新增内置扩展 `com.ddrun.bookmarks`（仅 in-process、不经 spawn、不涉信任台账、无独立 bin 薄壳；`dd-host BUILTINS` 注册 + 防漂移哨兵测试同步 6 个）。
- **数据**：只读解析 Chrome / Edge 的 `User Data\<profile>\Bookmarks` JSON（每配置档一份），按文件 mtime 门控增量重建（未变文件沿用旧解析）；索引上限 2000 条，超限截断并追加「仅索引前 2000 条」提示条目（invoke 仅 toast）。
- **交互**：顶层命令 = 扁平化书签条目——文件夹路径进 subtitle（`Chrome/书签栏/…`）、类别徽标「书签」、宿主拼音管线按 title 生成索引（中文书签名拼音可命中）；invoke → `host/open_url` https 档打开（S-03 白名单天然生效）。**零网络请求、零新增依赖**（serde_json 复用）。
- **健壮性**：损坏文件（非 JSON / 缺 roots / roots 非对象）跳过不挂起；缺 `url`、空标题、未知 `type` 节点跳过；缺 `type` 但带 `children` 的节点按文件夹递归（结构演进的向前兼容）。平台策略同 apps（Windows 优先，其余占位）。
- **门禁**：新增单测 3 条（Chrome 结构样例扁平化 / 损坏与未知节点容忍 / cap 截断），`cargo test --workspace` **586/586 全绿**，fmt 零差异、clippy 全仓零告警。真机走查（Chrome/Edge 各命中一例、拼音命中、打开）与冷启动无回归验证待做。

### 功能（N2 落地：内置扩展配置通道 + apps 用户屏蔽名单试点，2026-10-04）

- **承接**：future-features-plan §4.2。`Settings` 新增 `ext_settings`（`ext_id → 键值`；值 v1 收窄为字符串，BTreeMap 确定性序列化），config.json 往返覆盖、非字符串值/空 ext_id 跳过、旧版本配置默认空。
- **通用通道**：聚合期 `inject_ext_settings` 把配置合并写入各扩展 `entry.env` **内存副本**（变量名 `DD_EXT_CFG_<KEY 大写>`，泛化 `DD_WEBSEARCH_ENGINES` 单例惯例）；S-10 双保险——键名白名单（ASCII 字母/数字/下划线 1–32）+ 结果名对 `PROTECTED_ENV_KEYS` 复查（前缀约定本身已结构性避开），spawn 路径仍有 `filter_env_overrides` 终检。运行时内存改写不触碰 S-05 信任台账（哈希对象是清单文件字节流）。
- **试点（apps 用户屏蔽名单）**：in-process 内置对 env 不敏感 → 走**内存通道**直接注入（websearch `set_configured_engines_json` 先例）+ **输出层过滤**（`top_level_commands`；枚举层会因 `APP_CACHE` 进程级 OnceLock 滞后到重启）——显示名含任一片段（逗号分隔、大小写不敏感）的应用不进「应用」列表；**条目 id 保持全量枚举原始下标**，`handle_invoke` 索引寻址不变；与 apps-filtering-plan 的静态黑名单分层（用户名单只作用于输出层）。
- **管理 UI**：设置页扩展卡 apps 行内「设置」小按钮展开屏蔽名单编辑器（32px 列表行 + 删除 + 添加输入框；变更落盘 + 重聚合脏标记，离开设置页重聚合后生效）；声明与渲染宿主持有，第三方扩展不涉及。
- **门禁**：新增单测 5 条（dd-gui 3 + dd-ext apps 2），`cargo test --workspace` **583/583 全绿**，fmt 零差异、clippy 全仓零告警。协议/清单零改动、零新增依赖。apps-filtering-plan §4.5「不做用户自定义黑名单 UI」由本项承接销项。真机走查（屏蔽命中/清空恢复）待做。

### 功能（N1 落地：自定义直达命令，2026-10-04）

- **承接**：future-features-plan §4.1。`Settings` 新增 `custom_commands`（`title` / `keyword` / `kind` url·path / `target`；构造规范化 trim + 关键词小写 + 空字段与空白关键词拒绝），`config.json` 往返覆盖、非法条目跳过、旧版本配置默认空。
- **首屏**：聚合期每条配置转为宿主虚拟条目（保留 ext_id `com.ddrun.host`，分组/类别徽标「直达」）——`keyword` 进 tags、`title` 生成拼音索引（M6 管线）、`target` 作副标题；输入即搜、选中即执行，无前缀语法、不带参数（`{q}` 带参直达维持缓办）。
- **执行**：`dispatch_invoke` 对保留 id 走**宿主内部分发**——url 复用自 `host/open_url` 执行体抽出的 `open_url_execute`（S-03 scheme 白名单天然生效，`javascript:` 等一律拦截 toast；http/https 走默认浏览器）；path 走 ShellExecute「双击等价」（含 UNC），失败 R-16 toast 不静默。
- **管理**：设置页「常规」第 6 卡「自定义命令」（搜索引擎卡范式：32px 列表行 + 删除 + 类型下拉/名称/关键词/目标输入 + danger 错误行）；右键菜单「删除此命令」（宿主侧配置操作，重聚合后条目消失）。关键词唯一性校验，i18n 14 键 zh/en（完备性单测自动覆盖）。
- **门禁**：新增单测 2 条（`n1_custom_commands_validate_roundtrip_and_compat` / `custom_command_items_build_host_virtual_entries`），`cargo test --workspace` **578/578 全绿**，fmt 零差异、clippy 全仓零告警。协议/清单零改动、零新增依赖。真机走查（url/path 执行含 UNC、拼音/别名命中、白名单外 scheme 拒绝）待做。

### 功能（N4 落地：LRU 预热容量可配置，2026-10-03）

- **承接**：future-features-plan §4.4（正式承接 optimization-plan §2.7.1 的「LRU 容量可配」转功能项）。`Settings` 新增 `warm_capacity`（1–16，**默认 8 = 原 `LRU_WARM_CAPACITY` 常量值**，M1–M4 内存基线口径不变）；`config.json` 持久化往返覆盖，越界 clamp、缺失/损坏回落默认。
- **设置页**：「常规」第 5 卡「预热容量」（D42 行规格 40px + Fluent 数字下拉 1–16，与语言卡同排版惯例）；切换经 `apply_warm_capacity` 即时生效——落盘 + 缩容时 `LruWarmSet::set_capacity` 按队尾（最久未用）驱逐（close + 回落 stub，走既有 `evict_warm` 路径），扩容不追补。
- **实现面**：`dd-host` `LruWarmSet::set_capacity`（返回受害者列表）；`PaletteApp::new` 构造点改读配置容量；`pool.rs` 的 `LRU_WARM_CAPACITY` 常量删除，默认口径移至 `settings::WARM_CAPACITY_DEFAULT`；i18n `set.warm_capacity.name/desc` zh/en（完备性单测自动覆盖）。
- **门禁**：新增单测 3 条（dd-host `lru_set_capacity_shrinks_with_lru_tail_victims_and_grows_in_place` / dd-gui `n4_warm_capacity_defaults_clamps_and_roundtrips` + `n4_warm_capacity_consumed_at_construction`），`cargo test --workspace` **576/576 全绿**（含 10-02/10-03 R-04/R-26 未逐批回写的 +5 一并计入），fmt 零差异、clippy 全仓零告警。真机走查（调低 → 驱逐回落桩态；调高 → 第三方扩展保活数增加）待做。

### 维护（文档销勾清理：六处台账口径对齐，2026-10-03）

- stability 方案 R-12/R-16/R-19/R-20 四项 checkbox 销勾（行内注记已记走查完成，勾未打）；security-audit A12「进行中」回写为收口（10-01 R-24 补跑 568/568 全绿）+ 文档同步项勾选；memory-optimization-plan「真机复验待做」由 V-13 基线（500 循环 + 10.4 h 挂机）覆盖销项（体感腿注记随 V 走查复核）；search-file.md D0–D6 历史验收门与 §6.3 防重/健壮按既有划线口径销勾（**速度项保持开放**——即 p2 报告 §5 #4 E2E 采样）；README Roadmap 候选项 A2 口径同步（L10 已销项）；INDEX 补 V 编号空间澄清注记（settings-keys V-1~V-7 与 stability V-1~V-16 为两套独立编号）。

### 维护（cargo audit 首检：零漏洞零警告，2026-10-03）

- §7「cargo audit 约定」缓办项首检完成：对 Cargo.lock（339 依赖）扫描 **0 漏洞 / 0 警告**（RustSec advisory-db 1288 条，exit 0）。**约定升级为「发版前随 fmt/clippy 门禁一并执行」**。

### 稳定性（V-14 分辨率变更腿完成，2026-10-03）

- **单屏三拓扑动态切换走查**（1920×1080 → 1600×900 → 1366×768 → 还原，`ChangeDisplaySettingsExW` 动态模式、不落注册表）：期间 10 次 `WM_HOTKEY` 显隐循环**零失败**——每次 `WM_DISPLAYCHANGE` 后 `screen_rect` 重解析正确（「唤起居中」工作区逐拓扑更新），面板**自适应尺寸**（650×532 → 650×452）并居中落位（635,250 / 475,200 / 358,134），还原后位置逐位回基线；panic.log 零新增、进程全程存活。
- **余腿待真实多屏会话**：多显示器热拔插（跨屏 work_area 取样）、DPI 缩放变更、RDP 断连重连——需显示硬件或系统设置操作。
- 环境注记：本机存在 GameViewer 虚拟显示适配器，display API 须显式指定 `\\.\DISPLAY1`（`EnumDisplaySettings(null)` 会落在无模式的伪显示器上）。

### 稳定性（V-7 定性收口：注入输入过滤实证，2026-10-03）

- **机制修正**：SendInput API 受理 2/2 但事件**不入流**——F13 注入后 `GetAsyncKeyState` 回声 0；面板前台 + 查询框聚焦状态下注入 8 字母零到达（截图实证）。本机安全软件在系统级**过滤注入输入**（v1.15/V-1 的「UIPI 拦截」表述据此修正为「注入过滤」——同完整性下并非 UIPI）。
- **V-7 定性**：叠加 10-02 结论（posted 消息不经 IME），真实 IME 的组词/上屏链路无法合成 → V-7 只能在**真实键盘 + 真实 IME 会话**执行；守卫逻辑由 r22 单测锚定（同帧 Preedit/Commit + Enter 不激活、下一帧恢复）。
- **V 系列进度**：14/16 收口（V-1~V-6、V-8~V-13、V-15/V-16）；余 V-7（真实 IME 键盘）、V-14（真实多屏拓扑：热拔插 / DPI / RDP）。

### 稳定性（V-6 完成 + V-9 卡片行视觉实证 + dist 交付重建，2026-10-03）

- **dist 可交付重建**：fmt/clippy 零差异零告警，release 构建通过并冒烟（启动 4 s 存活后干净退出）；单文件 `dd-run-0.1.1.exe` 9,315,328 B（较 9-20 旧包 +376 KB，批三/批四加固增量）、sidecar 832,000 B、`portable.zip` 4,636,064 B 同步重打（内容与产物逐一对齐）。
- **V-6（R-20 扩展卡 skipped 警告行）完成**：`dist\extensions.d` 放置截断 JSON 清单 → 冷启动扫描 → 设置页「扩展」卡片顶部 danger 警告行「清单加载失败：…broken-ext.json——不是合法 JSON: EOF while parsing a value at line 1 column 65」——**路径 + 原因俱全**（用户实机截图留档）。三口径收口（单测 + V-6 视觉 + 回归）。
- **V-9 卡片行真机视觉实证**：dist 重建的 release sidecar 哈希 ≠ 台账 pin（debug 构建哈希）且宿主版本未变 → R-12 规则 3 按设计判「同版篡改」——tamper danger 行 + 「随包 | 待批准」标签 + 行内「允许 / 阻止」+ 卡顶待批准汇总全部上屏（用户实机截图）。**发版流程要点**：同版本重发若 sidecar 内容变化须 bump 宿主版本，否则升级用户全量触发同版告警（fail-closed 为设计行为；升级重钉仅在版本变化时静默）。
- 环境注记：两腿均经**真实输入会话**完成（10-02 判定实验确证 posted 鼠标全局不达 egui，真实鼠标一次通过）。

### 稳定性（V-13 收口：首轮内存基线建立，批四完成，2026-10-03）

- **基线数值**（Win11 25H2 build 26200.9457、debug 构建，已回写 `implementation.md` §3.1.1 台账）：冷启动（托盘常驻、面板隐藏）PRIV ≈93 MB；**稳态（挂机 ≥1 h）PRIV 104.4 MB 恒定**。此后每次真机走查对比，**RSS 增量超 +50 MB 或 +30%（取大者）须排查后方可放行**；增长判据以私有提交内存（PrivateMemorySize64）为准（WS 受隐藏路径 `trim_working_set` 影响，回落至 ~16 MB 属既有行为）。
- **依据**：腿 A——500 次 `WM_HOTKEY` 显隐循环 61.2 s 零失败，PRIV +12.2 MB（门限内），终态窗口位置与基线逐位一致；腿 B——托盘常驻 10.4 h / 74 采样（10 min 粒度）+ 每小时唤起脉冲，PRIV 自第 1 h 起零增长；首跑 6.2 h（103.4 MB）交叉印证。**icon_cache 缓办项凭数据继续缓办**：可见态 WS 涨落有界（~30 MB）且隐藏即清。
- **偏差注记**：判据字面「挂机 24 h（面板常驻）」两度中断——首跑 6.2 h 因同会话探针 taskkill 误杀（流程留痕）、补跑 10.4 h 由用户主动托盘退出（优雅关机、panic.log 零新增）；门限判据已满足，以 10.4 h 平台收口。「面板常驻」按失焦自动隐藏的既有设计操作化为托盘常驻 + 周期唤起脉冲。**批四（R-01~R-09、R-25/R-26）至此全部三口径收口。**

### 稳定性（环境探针收尾 + V-13 腿 B 事故留痕，2026-10-02）

- **环境发现（判定实验升级）**：干净判定实验（命令行 invoke 两连击零响应，精确客户区坐标 + 真实光标同位）证实 **posted 鼠标消息在整个 egui 面板不生效**——v1.15 的「设置页点击受限」实为全局指针路径不可达（winit 0.36 指针输入不走 posted 消息）；设置页导航为纯指针几何（无键盘路径），托盘原生菜单对 posted 键亦不响应（`TrackPopupMenu` TPM_RETURNCMD 模态循环）。据此收口口径：**V-6 卡片视觉 / V-8 黄线腿 / V-9 卡片行 / V-7（真实 IME）/ V-14（真实多屏拓扑）均待真实输入/硬件会话**，代码路径由既有单测锚定（注记口径同 R-08）。
- **V-13 腿 B 首跑事故留痕**：首跑 6.2 h 数据有效（PRIV 103.4 MB 平稳、每小时脉冲正常）但因同会话探针 taskkill 误杀于 t=6.22h 中止（流程教训：常驻实例运行期禁跑含 taskkill 的探针）；已清场重启补跑（10-02 23:28 起，预计 10-03 23:28 收口后回写 implementation.md §3.1 台账关闭 V-13）。

### 稳定性（V-9 三态完成 + R-18 en 复跑完成 + V-13 腿 A，2026-10-02）

- **V-9（R-12 sidecar 首跑钉扎三态）**：首钉 pin 落痕（10-01 首跑创建）；**同版篡改**——exe 追加 1 字节后启动：日志「与钉扎哈希不符且宿主版本未变——疑似被替换」/「trust=Pending → 不拉起（fail-closed）」/「设置页已告警」三连，trust.json 保持原 pin 不重钉，warm 列表无文件搜索，页脚「有 1 个扩展待批准」提示可见（截图+台账落盘 `%TEMP%\ddrun-v13s\`）；**升级重钉**——钉扎版本改写 0.1.0 模拟旧宿主台账携带 → 静默重钉回 0.1.1（零告警）+ 文件搜索 warm 恢复。exe 走查后还原（sha 与 pin 一致）。
- **R-18 en 复跑**：`lang=en_us`（修正后）+ 占用助手持 Ctrl+Space → 英文失败 toast「Global hotkey registration failed — …Pick a different combo in Settings」可见 + 整 UI 英文（截图）。**lang 值口径修正**：合法值 `en_us`/`zh_cn`，`"en"` 解析失败静默回落系统语言（10-01 setlang.ps1 同 bug，当时复跑 toast 实为 zh）；错误 toast TTL 3000 ms，启动期唤起须提前至 ~2 s。
- **V-13 腿 A**：500 次 `WM_HOTKEY` 显隐循环 61.2 s 零失败，PRIV 93→105.2 MB（**+12.2 MB，门限 +50 MB 内**），终态 toggle 位置与基线逐位一致；WS 大幅回落为隐藏路径 `trim_working_set` 既有行为（增长判据以私有提交内存为准）。**腿 B 进行中**：托盘常驻 24 h（分离进程，10 min 采样 + 每小时唤起脉冲；「面板常驻」判据按失焦自动隐藏的既有设计操作化），完成后回写 implementation.md §3.1 台账收口。

### 稳定性（V-4/V-5 真机走查完成 + V-8 注记收口，2026-10-02）

- **V-4（R-16 open_url 失败 toast）**：失败腿 file:// 命令指向不存在文件 → `ShellExecuteW = 2` → 错误 toast「打开失败：ShellExecuteW = 2」可见（截图留档，文案 = `toast.open_fail`"打开失败：{e}" 含原因摘要）；成功腿（sample https 命令两腿）静默零 toast。**判据口径修正**：断网不构成 `open_url` 失败源（`webbrowser::open` 拉起默认浏览器即成功，断网失败宿主不可见）；`webbrowser::open` 失败分支（无默认浏览器关联）需摘除用户默认浏览器关联方可模拟，环境侵入不做 → 注记，与 file:// 腿共用同一 toast 单点 + r16 单测锚定。
- **V-5（R-19 托盘热键标签动态化）**：改绑 Ctrl+Shift+P 后重启，UIAutomation 实读托盘 tooltip = 「dd-run — Ctrl+Shift+P」（NIM_ADD 携带新组合；右键 NIM_MODIFY 懒刷新后二次读数一致）；托盘菜单「显示/隐藏面板 Ctrl+Shift+P」动态尾缀可见（截图）；改绑组合下 Toggle 正常（唤起位置与基线一致）。即时腿注记：`sync_tray_hotkey_label` 唯一写点在 `poll_hotkey` seq 配对确认分支内（未知 seq 事件在 sync 前被忽略），注入不可等价触发；与重启后腿共用同一 sync 单点 + r19 单测锚定（口径同 R-08）。
- **V-8（R-21 热键危险组合）注记口径收口**：等价腿真机——config 直写 Alt+Space（= 黄线警示「仍要保存」终态）启动：`RegisterHotKey` 成功 + 热键链路 alive（Toggle 唤起居中 (635,250)）；黄线警示腿渲染于捕获对话框，合成输入受限未视觉复核（口径同 R-08），黑名单广度由 `r21_hotkey_blacklist_matches` 锚定。
- **环境发现**：egui 设置页对 posted 鼠标点击不响应（10-01 v9s1「设置页截图」实为根页，9-30 v2 同证；GetWindowRect 无阴影偏移、ClientToScreen 修正后仍不响应）→ 设置页视觉腿一律注记口径（R-08 先例）。V-6/V-9/V-18en 待执行（V-18en 首跑 toast 已触发但 TTL 3000 ms 内未捕获——唤起须提前至 ~2 s 重跑）。

### 稳定性（V-10 真机走查完成：R-03 入站队列上界实证，2026-10-02）

- **V-10 判据（Win11 25H2 build 26200.9457、debug 构建）**：
  - **构造**：flood 扩展（用户目录 `com.example.flood`，trust.json 预置 allow 双哈希）完成协议握手后以 128 KiB/帧 合法通知帧高频刷 stdout（扩展侧仪表日志对账：共写 **16,000 帧 ≈2.0 GB @ 128 fps**）；
  - **RSS 收敛于队列上界且不再增长**：队列填满（128 帧 × 128 KiB = 16 MiB）后 94 个 1 s 粒度采样 PRIV 恒 106.4–109.0 MB（波动 ≤2.6 MB），期间 ≥12,000 帧被丢弃而注入持续；另以 640 KiB 帧预跑标定队列涨落全周期（满 173.4 MB → 空闲回收释放后 89.1 MB，Δ84.3 MB ≈ 128 × 640 KiB）；
  - **恢复可见恰一次溢出告警**：t=97 s（已注入 ≈12,150 帧 ≥10,000）唤起 → 错误 toast「扩展 com.example.flood 输出过快，已丢弃 12016 条消息（面板隐藏期间积压溢出）」可见（截图留档 `%TEMP%\ddrun-v10c\`）；
  - **每扩展每会话至多一次**：复注 episode 2（丢弃 1,807 帧，dd-host 逐 episode 日志留痕）→ 二次唤起无新 toast（全日志「toast 告警」恰 1 条，截图对照）；
  - **回归**：告警后 3 次显隐切换正常、config.json 逐字节未变、panic.log 零新增。
- **走查环境注记**：(a) 帧尺寸取 128 KiB 而非判据示例的 1 MiB——`Decoder::push` 的 S-02 增量缓冲每 push 从头重扫找 `\n`，debug 读路径单帧成本 O(F²)（1 MiB 级帧实测 ≈7–17 fps，10,000 帧需 10+ 分钟，超出 warm 池 120 s 空闲回收租期；128 KiB 帧实测 128 fps），队列上界口径不变（上界 = 容量 × 单帧上界，机制与 ≤128 MiB 示例同源）；(b) 隐藏期注入窗口以「单次 warm 租期 ≤120 s」为界——R-03 与 C 批空闲回收构成双层防护（回收即清空队列，实测 PRIV 173.4→89.1 MB）；(c) 注入/采样/取证脚本与 flood 扩展走查后弃置（仓库零残留）。**R-03 至此三口径收口（单测 + V-10 + 回归）**。

### 稳定性（V-11 真机走查完成：R-04 超时降级实证，2026-10-01）

- **V-11 判据（Win11 25H2 build 26200.9457、debug 构建）**：
  - **构造**：用户开始菜单放置指向死 UNC 的 `.lnk`（目标 `\\203.0.113.43\share\dead.exe`，RFC 5737 TEST-NET 保证静默丢包；SMB metadata 实测挂 ~21 s）；
  - **T 内超时返回**：冷启动完成 **5073 ms**（基线 867–990 ms）——apps 首调恰在 T=5 s 超时按期返回（差额 73 ms = 聚合其余开销），非永久「加载中」；
  - **首屏降级落地**：计算器/系统/网络搜索/Shell 四内置照常 warm，挂死滞留线程不影响聚合 scope 其余线程；apps 未 warm（Failed 状态经聚合落定——扩展卡 Failed + Retry 渲染为既有已测路径；设置页卡片现场因会话合成输入受限未视觉复核，注记口径同 R-08）；
  - **收尾复验**：删除 `.lnk` 后冷启动恢复 990 ms、应用 warm 115 命令；全程 panic.log 零新增。
- **走查环境注记**：(a) 命令行转义经 WScript.Shell 造 .lnk 会把 UNC 存坏（读回 `C:\192.0.2.1`），须脚本文件内干净构造；(b) 本机 SMB 对不可达主机 metadata 挂 ~21 s（raw TCP 同），且**失败按目标地址短期缓存**（同目标二查 5 ms）——探测与 .lnk 目标须用不同 IP；(c) 超时滞留线程受 OS 网络超时上界自然结束，符合 R-04「不 kill」设计。**R-04 至此三口径收口（单测 + V-11 + 回归）**。

### 稳定性（R-26：单实例互斥落地 + V-15 真机走查完成，2026-10-01）

- **背景**（R 系列加固批四收官项）：双开的实际危害——① 第二实例热键注册失败触发「可能被其他程序占用」toast，**误导排障方向**（真凶是自己）；② 托盘双图标；③ config.json 并发写丢设置（R-02 原子写只保证文件不损坏，不解决 last-writer-wins）。
- **实现**（`main.rs` `enforce_single_instance`，O4 init 后、eframe 创建前）：
  - `CreateMutexW` 命名 `Local\dd-run-single-instance`（本登录会话命名空间，与 per-user 数据目录口径一致）；`ERROR_ALREADY_EXISTS` → 双语 `MessageBoxW`「dd-run 已在运行…」提示后 `process::exit(0)`；
  - **句柄有意不 CloseHandle**：命名互斥体随进程退出由内核释放，「句柄存活 = 实例存活」正是单实例语义（命名 + 句柄语义留痕函数文档——单测不可达项的代码评审口径）；
  - 互斥体创建失败降级不互斥照常启动（护栏不成为启动失败新单点）；非 Windows 占位 noop；**零新依赖零特性变更**。
- **V-15 真机走查（全自动：双开 → 弹窗取证 → 程序化确认）**：
  - 实例 A 运行中启动实例 B → B 弹双语警告弹窗（窗口类 #32770、标题 dd-run，截图留档）→ 程序化点击「确定」后 B 退出，B 日志命中互斥口径；
  - **原实例三面无损**：A 进程存活、config.json SHA-256 双开前后逐位一致（互斥拦截先于设置读取）、热键链路 alive（`WM_HOTKEY` 注入 Toggle 完整显隐循环，唤起位置 (635,250) 与 V-1 基线一致）、panic.log 零新增；
  - 附带开机自启复启口径：Run 键复启 = 再次执行 dd-run.exe，与本走查第二实例路径相同（命中互斥弹窗退出）。
- **门禁**：`cargo test --workspace` **573/573 全绿**、fmt 零差异、clippy 零告警。**批四代码项（R-03/R-04/R-26）全部落地**；余 V-10/V-11 真机走查与 V-13 内存基线（批四收尾）待执行。

### 稳定性（R-04：in-process 调用超时 + apps 负缓存，2026-10-01）

- **背景**（R 系列加固批四第二项）：in-process 内置调用原「纯函数调用无超时」——但 apps 首调枚举 ~400 应用（COM + 逐项图标提取），死 UNC 快捷方式的 `is_file()` / `GetImage` 可阻塞至网络超时：聚合 `thread::scope` 的 join 被拖死（首屏永久「加载中」）或该扩展 `inflight` 永占（回复 busy 直到重启）。
- **修复**：
  - **统一超时包装**：`ExtClient::InProcess` 改持 `Option<InProcessExtension>` + 可注入 `timeout`（初值 5 s，`INPROCESS_CALL_TIMEOUT`）；全部协议方法（initialize / top_level / fallback / get_command / get_items / invoke）经 `run_with_timeout`——扩展对象移入工作线程 + `recv_timeout`，按时归还放回槽位，**超时返回协议层 `Timeout`、扩展对象随线程自然滞留**（不 kill，受 OS 网络超时上界约束），后续调用答「滞留不可用」；
  - **滞留不回 warm 集**：`store_warm_process` 单点拒绝（invoke / page / fallback 三条归还链路共用），`mark_source_failed` 把该扩展**本会话标记 Failed**——扩展卡错误行 + Retry 按钮（重试经重聚合重建全新客户端）；
  - **apps 负缓存**：枚举体抽 `enumerate_apps` + `negative_cached`——枚举 panic 就地接住，空列表随 `OnceLock` 落负缓存，二次聚合不再重付全量枚举（恢复口径与会话级 Failed 一致：重启宿主）；
  - **panic 隔离面不变**：M9 `catch_unwind` 在扩展侧先行接住（in-process 调用线程消失分支仅为理论兜底）。
- **测试**：r04 两条单测（假慢扩展 300 ms × 注入 50 ms 超时 → `Timeout` + 滞留 → `inflight` 复位 + Failed；枚举 panic → 负缓存命中、枚举体计数恰 1）绿；`cargo test --workspace` **573/573 全绿**（+2），fmt 零差异、clippy 零告警。
- **真机冒烟**：五内置扩展全 warm（115+1+5+1+1 命令）、冷启动 867 ms 与基线一致——in-process 改走工作线程后聚合链路无回归。
- **待执行**：V-11 真机走查（构造指向死 UNC 的 `.lnk` → 首屏降级落地、apps 呈 Failed + Retry、无永久「加载中」；超时阈值 T 初值 5 s）。

### 稳定性（R-03：扩展 stdout / host 请求入站队列定容 + 溢出告警，2026-10-01）

- **背景**（R 系列加固批四首项）：子进程读线程把帧推入**无界** `mpsc::channel`，仅在面板可见的 `ui()` 里排空——流氓/有缺陷扩展在面板隐藏期间刷 stdout（每行 ≤1 MiB 不触发 TooLarge）→ 内存无界增长 → OOM；`host_requests.push` 同构。
- **修复**：
  - **入站帧队列定容 128**（`InboundGate`：`sync_channel(128)` + `try_send`）——满则**丢新帧**并置位溢出标志，不阻塞读线程（阻塞会反压子进程 stdout 管道）；RSS 上界 ≈ 128 帧 × 1 MiB，不再随注入增长；
  - **溢出告警**：`ExtensionProcess::take_inbound_overflow()`（episode 语义，观察即复位）→ dd-host `log::warn` + 面板错误 toast `toast.ext_overflow`（zh/en 双语），**每扩展每会话至多一次**防刷屏（`overflow_warned` 集，与 R-17 同口径）；
  - **`host_requests` 定容 32 drop-oldest**（`push_capped` 参数化，溢出记日志留痕）；
  - **in-process 适配器同口径**：host_requests 定容 32 + 顺带补齐 notifications 的诊断总线截断（64），与子进程路径 M9 R1 终态等价纪律对齐。
- **测试**：r03 三条单测（超容队列恒 128 + 标志置位 + episode 复位 / 恰容不误报负例 / >32 条保留最新 32 条最早丢弃）绿；`cargo test --workspace` **571/571 全绿**（+3），fmt 零差异、clippy 零告警。
- **环境注记**：本会话裸测 GNU 工具链 `dlltool.exe` 不在 PATH（rustup 工具链 `self-contained` 目录内含），补 PATH 后门禁正常——与产品无关。
- **待执行**：V-10 真机走查（隐藏期 ≥10 000 帧注入 → RSS 收敛至队列上界且不再增长 + 恢复可见后一次溢出告警）。

### 稳定性（V-16 真机走查完成：R-25 panic 取证落盘，2026-10-01）

- **V-16 判据（Win11 25H2 build 26200.9457、debug 构建 @ `50d77c6` + 临时探针）**：
  - **注入 panic**：`main.rs` 挂临时环境变量门控探针（`DDRUN_V16_PROBE=1` 时后台线程 `v16-probe` 启动 4 s 后 `panic!`；走查后移除，工作树零残留）→ `%APPDATA%\dd-run\logs\panic.log` **恰新增一条**：`[2026-10-01T10:46:52.808+08:00] thread "v16-probe" panicked at crates\dd-gui\src\main.rs:62:17:` + message——时间戳（RFC3339 本地时区毫秒）/ message / location 三要素齐备（另有线程名）；
  - **回归：默认 panic 流程不变**——panic 落在后台线程：进程同 PID 存活继续运行（ui 循环日志持续输出），stderr 同步出现默认 hook 输出（`thread 'v16-probe' panicked …` + `RUST_BACKTRACE` 提示）= 落盘后标准 panic 流程未被替换；
  - **正常退出路径零新增**：移除探针重建后干净实例运行 12 s（冷启动完成 885 ms）→ 枚举进程顶层窗口 `PostMessageW(WM_CLOSE)` 优雅退出（进程消失）→ `panic.log` 保持 2 行（仅探针条目）不变。
- **环境注记**：winit/eframe 0.36 事件循环不消费线程级 `PostThreadMessageW(WM_QUIT)`（投递返回 True 但进程不退出）——优雅退出改用枚举顶层窗口 `WM_CLOSE`（CloseRequested → `run_native` 正常返回），与托盘「退出」同汇于正常关机链路。
- **文档**：stability-usability-security-plan.md v1.9（§6.4 R-25 勾选与注记、§10 演进、文档头版本补同步 v1.6→v1.9——v1.7/v1.8 两轮头部漏更正）。零代码改动（探针走查后移除）。

### 稳定性（V-12 真机走查完成：R-07 剪贴板写入移出 UI 线程，2026-10-01）

- **V-12 判据（Win11 25H2 build 26200.9457、debug 构建 @ `0258eb1`）**：
  - **基线复制（成功路径）**：calc 查询 `7-3` → Enter → `host/set_clipboard` —— 日志 `入队：3 字节 → 成功`，剪贴板内容实测 `= 4`；
  - **占用态复制（失败路径）**：独立占用器进程持隐藏窗口句柄 `OpenClipboard` 不释放（`OpenClipboard(NULL)` 在本机 200 次尝试恒失败，属环境限制——改真实窗口句柄后即成功；其他进程开启被阻塞实证）→ calc 查询 `4-1` → 日志 `入队 → 失败：The native clipboard is not accessible due to being held by another party.`，**失败 toast 可见**（「扩展 com.ddrun.calc 剪贴板写入失败：…」{e} 含原因摘要，截图留档）；
  - **核心判据：占用期间工作线程阻塞时 UI 零冻结**——6 次显隐迁移 avg 64.2 ms / max 105 ms（与无占用基线 66 ms 无差别）；
  - **无污染**：占用期写入失败未改变剪贴板内容（释放后实测完好），用户原剪贴板文本保存还原。
- **走查注记**：查询含 `/` 字符时 A3 过滤 0 命中（兜底模板不在命中集），改用 `-` 触发 calc；失败 toast 截图须落在到达（~T+1s）与过期（T+4s）窗口内。
- **文档**：stability-usability-security-plan.md v1.8（§6.4 R-07 勾选与注记、§10 演进）。零代码改动。

### 稳定性（V-2 真机走查完成：R-02 原子写 + R-17 保存失败一次性 toast，2026-10-01）

- **V-2 判据（R-02 + R-17 同场，Win11 25H2 build 26200.9457、debug 构建 @ `0258eb1`）**：
  - **20 次原子写（内容各异）**：外部 `MoveWindow` 变尺寸 → 隐藏触发 `persist_panel_size → save_settings_with_feedback → atomic_write`，panel_size 逐次变化（660×540…740×600），rename 替换既有文件 20 次，零 panic、零 `.tmp` 残留；
  - **重启设置保留**：强杀 + 重启后 config.json SHA-256 逐字节一致；
  - **无卡顿回归判据**：连续 20 次唤起-隐藏单次迁移延迟均值 66 ms / 峰值 424 ms（轮询分辨率 40 ms）；
  - **R-17 恰一次口径**：`config.json` 置只读（先以 MoveFileExW 独立实验证实 rename-over-readonly 失败机制）→ 变尺寸后隐藏触发保存失败 → 错误 toast「设置保存失败——本次修改可能未保存，请检查配置目录是否可写」可见（3000ms TTL 内截图留档）→ 过期 3.3 s 后第二次失败保存**无新 toast**（每会话恰一次）→ `attrib -R` 恢复可写 → 保存成功且静默；
  - **终态还原**：尺寸回默认 → panel_size 写回 null → config.json 与基线逐值一致。
- **环境注记**：本会话合成鼠标事件被 winit/egui 忽略（hover 像素级对照实验证实）、修饰键取真实键态（GetAsyncKeyState）——设置页开关无法经注入触达；「切换设置 20 次」以同链路（`atomic_write` 成败反馈完全同源）的变尺寸落盘替代，设置页开关路径由 r02/r17 单测覆盖。首跑时序缺陷（两次失败间隔 < toast TTL，残影误判「重复弹」）发现后以正确时序（间隔 >3 s）补跑收口。
- **文档**：stability-usability-security-plan.md v1.7（§6.4 R-02/R-17 勾选与注记、§10 演进）。零代码改动。

### 稳定性（批一真机走查首批收口：R-01 V-1 完成 + 批一冒烟 + R-24 全量补跑，2026-10-01）

- **V-1（R-01 最小化 `screen_rect` 崩溃面）**：Win11 25H2 build 26200.9457、debug 构建 @ `0258eb1`——普通唤起-隐藏 30 次 + 「可见→SW_MINIMIZE→驻留 ≥1.6 s（≥1 个 1 Hz 看门狗帧落在最小化态）→最小化态下热键唤起」20 次，全程进程存活、零 panic、stderr 零错误日志、`%APPDATA%\dd-run\logs\panic.log` 零新增；基线/终态唤起位置逐位一致（635,250,1285,782 = 1920×1080 工作区居中，遮罩/缩放热区判据内含，截图留档对比一致）。**环境注记**：本会话合成键盘输入被 UIPI 拦截（GetAsyncKeyState 探针证实），唤起改用 `PostThreadMessageW(WM_HOTKEY)` 直注热键线程——与 `RegisterHotKey` 成功后系统投递的消息同源，覆盖的正是 R-01 修复的 show/hide/最小化重绘路径；真实键盘热键链路由 9-30 V-3 走查侧证。
- **批一收尾冒烟（V-1 同场）**：R-05——启动日志确认热键 / 托盘 / CJK 字体三线程全部正常起跳、无降级 `log::error!` 触发，热键线程承载 73 对 show/hide 全程正常；R-06——启动期 websearch 引擎配置读路径正常、全程日志零锁相关异常。
- **R-24 遗留门禁收口**：`cargo test --workspace` **568/568 全绿**补跑确认（21 目标，0 失败，`Os error 231` 环境批已自愈）；fmt 零差异、clippy 全仓零告警。
- **R-08 注记（冒烟未达，留待后续真机会话）**：本机 Everything 运行中（IPC 主通道健康），es.exe 错误分支现场不可达；文件搜索页因会话内合成输入受限（UIPI 拦截 SendInput + winit 不消费投递 WM_CHAR / 修饰键）未能到达，测试会话中检测到用户回场操作后为免干扰主动停止注入。错误路径以 `r08_error_truncate_multibyte_safe` 单测为准。
- **文档**：stability-usability-security-plan.md v1.6（文档头状态「规划中」→「实施中」、§6.4 勾选与注记、§10 演进），INDEX.md 同步（v1.6 / 实施中）。零代码改动。

### 可用性（R-24：sidecar 自述更正——移除已废弃的 `f ` 前缀入口描述，2026-09-30）

- **背景**（R 系列加固批三）：`f ` 前缀直达入口 2026-09-19 已移除（search.md §2 ⚠），但 `dd-ext-search` 的 spec 自述与顶层入口副标题仍写「输入 f 后空格直接进入」——该字段当前未上屏，属潜伏误导，描述一旦展示即穿帮。
- **修复**（`dd-ext/src/bin/search.rs`）：两处文案更正为 Ctrl+F 口径（zh：「Ctrl+F 一键直达」/「或按 Ctrl+F 直达」；en：「Ctrl+F to jump in」/「press Ctrl+F to jump in」），与 search.md §2 一致；双语文案提为四条常量（`EXT_DESC_*` / `TOP_LEVEL_SUBTITLE_*`）供单测双语锚定。
- **回归测试**：`r24_sidecar_description_matches_spec`——zh/en 四条常量逐一断言不含 `f ` 前缀字样、含 Ctrl+F 关键短语；spec.description 与顶层副标题经 `tr` 与常量同源（防绕开常量内联漂移）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `r24_sidecar_description_matches_spec` 及 dd-ext-search 54 条全绿；分目标实测 dd-protocol 30 / websearch 4 / dd-host lib 73 / dd-ext lib 118 / dd-gui lib 260 全绿。全量 `cargo test --workspace`（预期 568/568）被 `Os error 231` 环境批（第二次，spawn 依赖用例挂起/失败，与本改动无关）暂时阻塞，环境自愈后补跑确认。无独立真机 V 项（该字段当前未上屏），文案随批三代码评审核对。

### 可用性（R-23：查询长度 clamp 256 字符，2026-09-30）

- **背景**（R 系列加固批三）：`set_query` 入口无任何 clamp——超大粘贴直入模糊匹配（nucleo 打分），文件搜索页还会经 200ms debounce 把查询送进 es.exe argv，超长输入只会离谱失败。
- **修复**：
  - **`state.rs`**：新增 `PanelState::MAX_QUERY_CHARS = 256`（**字符数**，多字节字符不产生半字符）；`set_query` 入口静默截断，返回**是否发生截断**（早退与普通调用点零破坏——返回值此前为 `()`、无调用方消费）。
  - **`ui/panel.rs`**：截断发生时把输入框光标**置尾**（`TextEdit::load_state/store_state` + `TextCursorState::set_char_range`，光标 = 截断后文本末尾，续接输入语义自然）。
- **回归测试**：`r23_query_clamp_boundary`——恰 256 不截断（返回 false）/ 257、300 截为前 256（返回 true）/ 300 个汉字按字符数截（256 字符 = 768 字节，无半字符）/ 同值重喂走早退返回 false / 空串恢复。200ms debounce 链路消费的是 clamp 后的查询，行为不变。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **567 passed / 0 failed**。真机冒烟（粘贴一次超长文本，文件搜索页不向 es.exe 传离谱参数）随批三收尾执行。

### 可用性（R-22：IME 组词期回车守卫——上屏不再误执行选中项，2026-09-30）

- **背景**（R 系列加固批三）：中文输入组词中回车 =「上屏」手势，但 IME 的 Commit 与 Enter 键事件常**同帧到达**；`handle_keys` 无条件消费 Enter 并激活 → 上屏那一帧可能直接执行选中行（危险命令有确认门，普通命令没有）。
- **修复（`app/keys.rs`）**：键消费后新增 `ime_composing` 帧判定——本帧事件表含 `Event::Ime` 的 **Preedit（组词中）/ Commit（上屏）** 事件则 `enter` 强制为假，激活跳过一次；下一帧无 Ime 事件即恢复正常。Enter 本身已被消费（吞掉）：上屏文本经 Commit 事件入框、与键事件无关，不会被输入框重复接收。IME 开启但非组词（英文直输）无 Ime 事件，行为不变。确认对话框与右键菜单的 Enter 分支同帧同口径被守卫。
- **回归测试**：`r22_ime_frame_skips_activate`（Page 命令项栈深断言，不依赖扩展进程）——① 同帧 Preedit + Enter → 不激活且 Enter 被吞（事件表无残留）；①' 同帧 Commit + Enter 同口径；② 无 Ime 帧 Enter → 正常激活（回归锚）；③ 下一帧恢复（headless 无真实帧边界，以清空事件表模拟）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **566 passed / 0 failed**。真机走查 V-7（微软拼音 / 搜狗组词中回车仅上屏不触发选中项；非组词回车行为不变）待执行。

### 可用性（R-21：热键危险组合警示黑名单补全，2026-09-30）

- **说明**：警示**口径**（对话框黄线警示、不阻止——「保存」即用户确认动作，对齐 PowerToys「可能错误触发检测」语义）已随 2026-09-30 捕获对话框批先行落地，但黑名单当时仅覆盖 Alt+Space。本批补全方案要求的**名单广度**：
  - **`app/keys.rs`**：`is_system_reserved_combo` 由仅 Alt+Space 扩为四组合——`Alt+Space`（窗口菜单，RegisterHotKey 可成功但劫持一切应用）/ `Ctrl+Esc`（开始菜单）/ `Ctrl+Shift+Esc`（任务管理器）/ `Alt+F4`（关闭窗口）。Win 系组合（Win+D/L…）不在名单：基础捕获本就录不进 Win 修饰（回落提示另行覆盖），LL 钩子可录但系统响应优先级更高——名单随真机反馈再扩。
  - **`text.rs`**：`set.hotkey.warn_reserved` 文案由「会打开窗口菜单」（Alt+Space 专属）泛化为「系统常用快捷键……可能被系统优先响应」。
  - **回归测试**：`r21_hotkey_blacklist_matches`——四组合逐一命中；Win+D（方案指名负例）、默认热键 Ctrl+Space（捕获默认路径不得出现警示）、Shift+Esc / Ctrl+Alt+P / Alt+E（修饰键子集不误报）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **565 passed / 0 failed**。真机走查 V-8（捕获 Alt+Space / Ctrl+Shift+Esc → 黄线警示出现 → 仍保存 → 注册成功）待执行。

### 可用性（R-20：清单解析失败的扩展不再无声消失——扩展卡 skipped 警告行，2026-09-30）

- **背景**（R 系列加固批三）：清单 JSON 写错一个逗号 → 扩展**无声消失**——`outcome.skipped`（manifest.rs 逐清单校验的失败原因）在聚合层被整体丢弃，用户无从排查；对比之下信任门 Pending/Blocked、Failed+Retry 都有完整呈现，唯独此面空白（V-6）。
- **修复**：
  - **`aggregator.rs`**：`merge_sidecar_scan` 收集两处扫描的 `outcome.skipped`——**仅 `SkipReason::is_error()` 条目**（`OtherPlatform` 是「设计上静默跳过」，照旧无声，不制造假警告），`Display` 直出宿主校验原因；`sidecar_dir` 参数化便于单测注入。`ExtensionSources` 增 `skipped: Vec<(路径, 原因)>`。
  - **数据链**：`AggregatePayload.skipped` → `PaletteApp.skipped_manifests`（重聚合整体替换）。
  - **`ui/settings_view.rs`**：扩展卡顶部渲染警告行（`set.ext.skipped_warn` 键 zh/en 框架双语；{reason} 为宿主侧 zh 口径的校验原因文本）——danger 色 11px + 截断 + 悬停全文，复用 Failed 行既有样式；**只读、不可 Retry**（无扩展行可重试，修正清单后重聚合即恢复）。
  - **页脚 note 语义零改动**（2026-09-04 用户决策口径维持）。
- **回归测试**：`r20_skipped_aggregated_with_reason`——正例（语法错误清单 → `skipped` 恰含（该路径，非空原因），且不进入 loaded）+ 负例（全合法目录 → `skipped` 为空、合法清单正常加载）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **564 passed / 0 failed**。真机走查 V-6（放置 JSON 语法错误的第三方清单 → 扩展卡顶部出现「路径 + 原因」警告行）待执行。

### 可用性（R-19：托盘热键标签动态化——tooltip 与菜单尾缀跟随改绑，2026-09-30）

- **背景**（R 系列加固批三）：托盘 tooltip 静态「dd-run — Win+Alt+Space」（D25/D38 静态妥协）、菜单「显示/隐藏面板\tWin+Alt+Space」尾缀硬编码——用户改绑热键后托盘持续展示错误组合。
- **修复**：
  - **`tray.rs`**：静态 `TOOLTIP` 改为共享标签 `TRAY_HOTKEY_LABEL`（`Mutex<String>`，跨线程语义同既有 `TRAY_LANG` 原子量口径，R-06 `into_inner` 中毒纪律）；tooltip 纯函数 `tray_tooltip(label)`。NIM_ADD 取当前值；**`show_menu` 每次右键在托盘线程本机做 NIM_MODIFY 懒刷新**——无跨线程推送机制，D38「NIM_MODIFY 跨线程复杂度不成比例」结论维持，改绑后无需重启、下次交互即同步。
  - **`text.rs`**：`tray.toggle` 键去掉内嵌 `\tWin+Alt+Space` 尾缀（zh/en），尾缀由 `show_menu` 按当前组合名动态拼接。
  - **`settings.rs`**：新增 `hotkey_combo_label(mods, vk)` 纯函数（复用既有 `hotkey_mods_label`/`hotkey_vk_label`）。
  - **同步点**：启动初值在 `main.rs`（托盘线程 spawn 前）写入；改绑注册成功经 `poll_hotkey` 唯一写点（「保存」与「恢复默认」共用）`sync_tray_hotkey_label()` 同步。未写入（空串）回落默认组合。
- **回归测试**：`r19_tray_hotkey_label_dynamic`（① 空串回落默认 + 默认组合展示 = D38 静态口径回归锚「dd-run — Win+Alt+Space」；② 写入 `Ctrl+Shift+P` → tooltip = 「dd-run — Ctrl+Shift+P」（V-5）；③ 跨线程写读）；既有 `tooltip_fits_sztip_buffer` 重写为参数化 szTip 128 单元上限守卫（默认 + 最长合理组合）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **563 passed / 0 failed**。真机走查 V-5（改绑非默认组合 → tooltip / 菜单尾缀显示新组合；右键即时 + 重启后两路径）待执行。

### 可用性（R-18：热键 toast 入 i18n——收口锚定，2026-09-30）

- **说明**：核心改动已随 seq 确认协议批（`1a20c8f`）先行落地——`toast.hotkey_updated` / `toast.hotkey_failed` 两键入表（zh/en），两处调用点改走 `t(self.lang_effective, …)`，成功 toast 带动态 `{combo}` 组合名。本批做收口核对与锚定：
  - **复核**：全仓 `show_toast` / `show_error_toast` 调用点 grep 复核，**零硬编码中文字符串残留**（R-18 所述「全 UI 仅有的两处绕过」已清零）。
  - **回归测试**：新增 `r18_hotkey_toasts_localized`——两键 zh/en 非空 + 关键短语语义锚定（zh「全局热键已更新」/「已恢复原热键」、en 对应短语），防后续文案漂移（回归判据「zh 语义不变」）；既有 `i18n_table_complete_both_langs` 双向完备性覆盖在表键。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **562 passed / 0 failed**。en 语言下两条热键 toast 的真机确认随 V-3 en 复跑待执行。

### 可用性（R-17：设置保存失败可见——每会话一次性错误 toast，2026-09-30）

- **背景**（R 系列加固批三）：`Settings::save` 写盘失败仅 `log::warn!`——不可写目录（OneDrive 占位 / AV 锁 / 策略）下所有修改「看似成功」，重启即回滚且无解释（V-2）。
- **修复**：
  - **`settings.rs`**：`save()` 改返回**是否持久化成功**（`()` → `bool`，22 处调用点返回值本就未被使用，零破坏）；抽出可注入核心 `save_to(path)`（单测不触真实 config.json）。原子写落点（R-02 `atomic_write`）不变。
  - **`app/mod.rs`**：全仓 22 处 `settings.save()` 调用点（`keys.rs` ×17 / `settings_view.rs` ×3 / `lifecycle.rs` ×2）统一改走 `save_settings_with_feedback()`——失败且未提醒过 → 置位 `settings_save_warned` + 错误 toast；**每会话至多一次**（flag 不复位，恢复可写后的修改本就会成功，不重复轰炸）；成功路径静默（无 toast）。
  - **i18n**：新增 `toast.settings_save_fail`（zh：「设置保存失败——本次修改可能未保存，请检查配置目录是否可写」/ en 对应），双向完备性单测自动覆盖。
- **回归测试**：`r17_save_to_reports_persisted_and_failure`（可写目录 `true`；Windows `share_mode(0)` 独占锁注入失败 `false`，与 r02 同款注入）+ `r17_settings_save_failure_toasts_once_per_session`（首次失败 toast + 置位 / 过期后再失败不重复 / 成功静默三段）。R-02 既有原子写单测零改动全绿（同一落点）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **561 passed / 0 failed**。真机走查 V-2（配置目录置只读 → 失败 toast 恰一次、恢复可写后不再出现；含 R-02 判据）待执行。

### 可用性（R-16：`host/open_url` 失败可见性 + spawn 门禁测试密闭化，2026-09-30）

- **背景**（R 系列加固批三）：`host/open_url` 两处失败路径此前仅记日志（`file://` ShellExecute 失败 `log::debug!`、`webbrowser::open` 失败 `log::warn!`）——websearch 选中后面板已 Dismiss，浏览器/关联程序启动失败即「应用把命令吃了」，用户无从感知（V-4）。
- **修复（`app/host_actions.rs`）**：两处失败路径接入 `show_error_toast`（与 R-07 剪贴板失败同一套基建），文案键 `toast.open_fail`（zh：「打开失败：{e}」/ en：「Failed to open: {e}」，`{e}` 为失败原因摘要）；`file://` ShellExecute 失败日志由 debug 升 warn。成功路径行为与既有日志零变化（S-03 拦截 toast 口径不变）。
- **顺带修复（R-12 遗留，`aggregator.rs`）**：回归门执行时发现 `spawn_gate_passes_first_party_sidecar` 在本机必红——R-12 起首方 sidecar 每次 spawn 重验双哈希（fail-closed），该测试的假路径与本机真实 trust.json 钉扎状态耦合恒判 Pending。将 spawn 唯一入口的信任判定抽为可注入（新增 `spawn_and_initialize_with` + 生产判定 `assess_for_spawn` / 路由纯函数 `uses_sidecar_assessment`），测试改注入密闭化（不触真实台账），并新增路由单测 `spawn_gate_routes_first_party_sidecar_to_sidecar_assess`（首方 sidecar 走 `assess_sidecar` 分支 / 非首方不走，正负例）。生产判定逻辑零变化（R-12 三态语义不变）。
- **验证**：`cargo fmt --check` 零差异 · clippy 全仓零告警 · `cargo test --workspace` **559 passed / 0 failed**（i18n 双向完备性单测覆盖新键）。真机走查 V-4（无默认浏览器 / 断网两失败源出 toast）待执行。

### 可用性（设置页尺寸优化：基准 650×640 → 780×700 + 最小尺寸动态化，2026-09-30）

- **背景**（真机反馈）：设置页在基准 650×640 下内容列仅 ~454px——主题三卡贴边、材质四键/着色三键紧凑、滑杆顶满，且全局最小尺寸 460×400 允许把设置页拉到布局崩坏（内容列 ~280px）。
- **修复（`app/mod.rs`）**：
  - **基准提升**：`SETTINGS_W/H` 650×640 → **780×700**——内容列 ~584px，主题三卡/材质四键/滑杆宽松化，外观首屏多显 ~1.5 卡；幅度对齐 PowerToys CmdPal 设置窗（~896 宽）保守一档，保持 launcher 内嵌设置页语境；
  - **最小尺寸动态切换**：进/出设置页帧间 diff 收口点（与 `InnerSize` 同帧）发送 `ViewportCommand::MinInnerSize`——进设置页 = 本页 clamp 后有效尺寸（面板拉不小；小屏等比收缩后 min 随之收缩，恒 ≤ 实际尺寸、不反向撑大窗口），返回根页恢复全局下限 460×400（根页行为不变）。egui-winit 0.36 运行时真实应用该命令（`window.set_min_inner_size`，自动 DPI 换算，源码实证）。
- **回归测试**：`settings_size_is_max_of_baseline_and_root` 断言更新（780×700 基准 / 584×~524 小屏收缩；(900,700) 记忆值与 (460,400) 触底两例语义不变）；根页 `root_panel_size` 系列测试零改动（`APP_W` 未动）。
- **验证**：`cargo fmt --check` 无差异 / clippy 零告警 / dd-gui 256 passed（1 项既有机器环境批除外）· release + dist 重打包（sha256 与 release 一致）。真机走查待做：进设置页 780×700 且拖拽拉不小；返回根页恢复原尺寸与 460×400 下限；768p 小屏 780×700 原样放得下（工作区 clamp 数学已验证）。

### 可用性（热键捕获对话框对齐项目 Fluent 规格 + 捕获期双守卫，2026-09-30）

- **背景**（真机复测三项反馈）：① 对话框用裸 `egui::Window` 渲染，与项目设计风格不符（大白框、按钮无主次）；② 捕获期按键后面板隐藏、无法完成设置；③ 重复按键可"强制设置"被拦截的热键。
- **根因（代码核对实证）**：②②' 两个缺口**均只在基础捕获（LL 钩子自验证失败回落 egui）模式下发生**（真机截图红色降级提示佐证）：`poll_hotkey` 的 `Toggle` 分支无条件切换面板——回落模式下按键不被系统级吞掉，按下**当前已注册**的组合键仍送达 `WM_HOTKEY` → 面板即时隐藏 → `hide()` 复位捕获态、对话框销毁；`handle_focus_loss` 无捕获豁免——按 Win/Alt+Space 拉起开始菜单/系统菜单抢焦点 → 失焦自动隐藏，同样打断捕获。③ 核实**无自动应用路径**（钩子/egui 两路 Combo 均只写 `hotkey_pending`，保存是唯一注册入口）——现象即 ② 的切换/失焦循环销毁捕获态后反复重入完成保存；若 OS 层 `RegisterHotKey` 成功则热键真实生效（Ctrl+Space 类键通常只被 IME/第三方钩子在上游吃掉，不占用 Win32 热键表），属系统行为。
- **修复**：
  - **捕获期 Toggle 守卫**（`poll_hotkey`）：`hotkey_capturing` 时忽略 `Toggle`（钩子模式下 WM_HOTKEY 本就不会产生，守卫对钩子模式零行为变化；捕获结束恢复标准切换语义）；
  - **捕获期失焦豁免**（`handle_focus_loss`）：捕获是模态操作，系统 UI 抢焦点不销毁捕获；捕获结束恢复标准失焦隐藏（点击面板控件本身会带回焦点，正常路径无残留影响）；
  - **对话框重写为 `ui/confirm.rs` 同构 Fluent Dialog 规格**：Tooltip 层面板（panel 底 + 1px border + 圆角 8 + `dialog_shadow` + padding 20/20/16，内容显式定高消除大空框）+ Foreground 层 `theme::overlay` 遮罩（**点击遮罩 = 取消**，面板内点击不算，§10.1 语义）+ 高 32 按钮行（保存 = **accent 底白字主按钮**、禁用 = card 底灰字；重置/取消 = secondary；复用 `confirm::draw_dialog_button`）。
- **回归测试（+2）**：`toggle_ignored_while_hotkey_capturing`（捕获期 Toggle 不隐藏面板、捕获态存活；非捕获期照常切换）/ `focus_loss_hidden_while_hotkey_capturing`（捕获期失焦不隐藏；非捕获期照常隐藏；headless ctx 的 `viewport().focused` 恒 None = 未聚焦）。
- **验证**：`cargo fmt --check` 无差异 / clippy 零告警 / dd-gui 256 passed（1 项既有机器环境批除外）· release + dist 重打包 9,239,552 B。真机走查待做：回落模式下按当前热键/Win/Alt+Space——对话框保持打开、捕获态存活；对话框视觉与二次确认框一致。

### 可用性（热键改绑 seq 确认协议 + PowerToys 式捕获对话框，2026-09-30）

- **背景**（真机）：冲突组合（如被 PowerToys 占用的 Ctrl+Space）首次录入被正确拦截，但**同键再次录入显示「设置成功」而全局热键实际未注册**——旧链路「先写设置再异步注册 + 单槽 `hotkey_prev` 按到达顺序盲配回滚」：回滚分支多余补发的 `re_register(old)` 产生一次与用户操作无法区分的「假成功」`ReRegistered(true)`，与下一次尝试的失败事件错位配对后，失败事件落入「启动失败」分支（不还原设置），设置停留为冲突组合。
- **修复（`hotkey.rs` + `app/{mod,keys,lifecycle}.rs` + `ui/settings_view.rs`）**：
  - **seq 协议**：`HotkeyCommand{seq, mods, vk}`（`PostThreadMessageW` wParam=seq、lParam=mods<<32|vk）+ `ReRegistered{seq, ok}`——事件按 seq 配对，过期/未知事件一律忽略（roundtrip 单测锚定）；启动注册结果 seq=0（R-15 语义不变）；
  - **确认流**：捕获与「恢复默认」**只发请求不写设置**——`ReRegistered` 成功回发才是设置唯一写点；失败 → 对话框开着行内红色占用提示（候选保留可重试）/ 已关则 toast；2s 确认超时兜底（线程死亡/消息丢失不永久「应用中」）；UI 侧多余回滚命令删除，热键线程自动回滚保留；`hotkey_prev` 回滚状态机整体删除；
  - **PowerToys 式模态对话框**：全屏遮罩 + 居中窗（实时修饰键徽章 `GetAsyncKeyState` 每帧轮询 / 候选键帽 / 有效性提示行 / 占用红行 / [保存][重置][取消]，保存禁用态 = 无候选·未改动·应用中）；
  - **R-21 警示口径顺路落地**：Alt+Space 等系统保留组合保存前黄线警示、不阻止（对齐 PowerToys「可能错误触发检测」文案语义）。
- **回归测试（+6，`r15_hotkey_failed_state_flags` 按 seq 协议重写）**：`hotkey_confirm_seq_pairing_rejects_stale_and_mismatched`（假成功/错配事件不得清在途确认、不得动设置，失败后重试正常）/ `hotkey_confirm_timeout_fails_without_touching_settings` / `hotkey_command_pack_roundtrip`（含 u32::MAX 边界）/ `hotkey_failed_rollback_status_drives_unregistered_flag`（回滚也失败 → 「未注册」位；回滚成功 → 不误置）/ `hotkey_died_with_pending_confirm_still_toasts`（线程死亡恒有 toast）/ r15 三段流转。
- **核查收尾（同日代码核查识别的 2 个死角）**：① `ReRegistered` 增 `rolled_back` 字段——旧键回滚**也**失败时（新键与旧键同被抢占的极端边界）UI 置 R-15「未注册」位，设置页不再声称旧键生效；② `Died` 恒发错误 toast（原先「确认在途 + 对话框已关」场景完全无感知）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace` 零告警 / `cargo test --workspace` 全绿（除 1 项既有机器环境批）· release + dist 重打包 9,277,952 B。**真机走查已完成（2026-09-30，本机无 PowerToys，以 `RegisterHotKey` 助手进程等价占用）**：候选录入（Ctrl+Alt+J）后助手注册同键，连续两次保存均行内红色占用提示 + 日志 `seq=3/4` 双失败回滚、对话框保持、设置零变形；另完成 V-3（启动冲突错误 toast + 热键卡「未注册」徽标）、正常路径零误报、重注册后徽标复位。环境记档：本机 LL 键盘钩子被安全软件拦截（自回声验证失败）→ 被占用组合键对 egui 捕获层不可见，故以「录入后占用再保存」等价「与 PowerToys 同开连续录入」场景（详见 stability-usability-security-plan.md 批三 R-15 条）。

### 安全（R-12：首方 sidecar 首跑钉扎，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-12（中）——`assess` 对 `id ∈ FIRST_PARTY_IDS` 的随包 sidecar 白名单短路发生在哈希**之前**：`dd-ext-search.exe` 零完整性校验、从不参与 `hashes_match`。便携 zip 分发下 `extensions.d\` 在用户可写位置——同用户程序替换 sidecar exe（或加一份指向自己的 `com.ddrun.filesearch.json`）→ 每次启动（含开机自启）**静默拉起，零审批、台账零痕迹**。
- **修复（`dd-host/trust.rs` + `dd-gui/aggregator.rs` + `ui/settings_view.rs`）**：
  - **白名单短路废除**：`assess` 的 Sidecar 特判移除（S-05 既有测试 `first_party_sidecar_is_auto_trusted` 同步更名锚定新语义：无台账 → Pending）；
  - **新增 `assess_sidecar`（含可注入台账核心 `assess_sidecar_with_ledger`，单测不触真实 trust.json）**：① 首跑钉扎（双哈希 + `Decision::Allow` + `origin="sidecar"` + `pinned_host_version` 入账 → AutoTrusted）；② 钉扎有效（每次 spawn 重验双哈希）→ AutoTrusted；③ **同版篡改**（哈希不符且钉扎版本 == 当前宿主版本）→ `Pending` + `sidecar_tampered` 告警位，**绝不自动重钉**；④ **升级重钉**（哈希不符且钉扎版本 ≠ 当前宿主版本）→ 静默重钉新哈希，零摩擦升级（信任锚 = 应用分发包本身）；⑤ 用户 Deny 记录始终优先（哈希不符 → Pending，不静默覆盖拒绝）；
  - `TrustEntry` 增 `origin` / `pinned_host_version` 字段（serde default，旧台账文件零兼容负担；trust.json 非冻结契约、永不导出，N5 已定）；
  - 聚合（第一道）与 spawn 门（第二道、所有子进程 spawn 唯一入口）双路由接入；
  - 设置页扩展行新增篡改告警行（i18n 键 `set.ext.tamper_warn` zh/en，双语完备性单测绿）。
- **回归测试（+4）**：`r12_sidecar_pin_on_first_sight` / `r12_same_version_tamper_pending`（断言台账不被改写）/ `r12_upgrade_repin_silent` / `r12_deny_entry_overrides_pinning`（超出方案三项的 Deny 优先用例）；S-05 既有 18 项信任门测试全绿（第三方扩展信任行为零变化）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **546 passed / 0 failed**。V-9 真机走查（同版替换 `extensions.d\dd-ext-search.exe` → 设置页 Pending 告警 + Ctrl+F 明确提示；正常升级 → 静默重钉零摩擦）待执行。

### 安全（R-14：清单 / config.json 读盘限幅，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-14（低）——`load_manifest`（对 `extensions.d` 下每个 `.json`）与 `Settings::load`（config.json）的 JSON/schema 校验都发生在**读入之后**：4 GB 外形合法的 JSON → 每次启动整读+解析 → 启动期 OOM/长挂。
- **修复**：两处读入前 `fs::metadata` 限幅 **1 MiB**——`dd-host/manifest.rs` 超限记 `ParseError` 跳过（含 R-14 标记，不整读不解析）；`dd-gui/settings.rs` 的 `load` 最小参数化为 `load_from(path)`（对齐 R-09 参数化纪律）并接入限幅，超限记日志回落默认。
- **回归测试（+2）**：`r14_manifest_over_limit_skipped`（2 MiB 清单 → `ParseError` 跳过，**同目录其余扩展正常加载**，跳过项路径精确断言）/ `r14_config_over_limit_defaults`（2 MiB config.json → 回默认不 panic；限内正常文件照常解析）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **543 passed / 0 failed**。批二冒烟（放置一次超限清单后正常启动）随批二收尾。

### 安全（R-11：Start Menu `.url` 读盘限幅，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-11（中）——`url_target` / `url_icon_file` 对 `.url` 直接 `std::fs::read`，无 metadata 限幅。Start Menu 内容不受信（审计信任假设 C）；本扩展 M9 起 in-process，数 GB `.url`（恶意安装包放置）→ 每次启动首屏聚合整读 → OOM/挂死，无需扩展批准、持久复现（S-04 同类漏网）。
- **修复（`builtins/apps.rs`）**：抽共享 `read_url_limited(path)`——先 `fs::metadata`，**非普通文件或 `len > 64 KiB` 直接 `None`**；`url_target` / `url_icon_file` 两处接入。正常 `.url`（INI 文本，通常 <1 KiB）远小于上限，行为不变。
- **回归测试（+3）**：`r11_url_over_limit_rejected`（70 KiB 含合法 `URL=` 行 → 两个函数均 `None`）/ `r11_url_normal_parsed`（正常小文件照常解析出协议目标）/ `r11_url_directory_rejected`（目录 → `None`）；既有 `url_target_parses_ascii_and_utf16` 回归零改动。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **541 passed / 0 failed**。批二冒烟（正常 `.url` 应用不受影响）随批二收尾。

### 安全（R-13：calc 求值器递归深度上限，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-13（低）——`parse_atom` 的 `'('` 分支递归回 `parse_expr`，深度 ∝ 输入长度；calc 在宿主进程内执行，**栈溢出是 abort（`catch_unwind` 拦不住）**。入口：粘贴 ~10^5 个 `(` 后选中 `= …` 兜底项。
- **修复（`builtins/calc.rs`）**：`Parser` 加 `depth: u32` + `enter()` 守卫——括号嵌套与一元符号链各计一层，超 **256** 回 `EvalError::Domain`（递归在展开前拒绝）。**实现期加固**：`parse_unary` 的 `'+'/'-'` 自递归是方案未列出的同源无界向量（`-----1` 一类），一并纳入守卫。
- **回归测试（+2）**：`r13_depth_over_limit_rejected`（257 层括号 / 257 个负号 → `Domain`）/ `r13_depth_at_limit_ok`（256 层内正常求值 + 括号符号混合合法用例）；calc 既有求值/错误/格式化用例零改动全绿。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **538 passed / 0 failed**。真机冒烟（粘贴超深表达式选 calc 兜底项，宿主不崩）随批二收尾。

### 安全（R-10：S-06 确认门多段命令绕过封堵，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-10（中）——`is_dangerous_command` 只取**首段**首词比对，`echo hi & rd /s /q C:\…\Documents` 首词无害即**不弹确认直接执行破坏段**。S-06 的威胁模型（粘贴误触/社工）恰恰最常以一行多段命令出现。
- **修复（`builtins/shell.rs`）**：新增纯函数 `is_dangerous_query`——按 `&`（含 `&&`）/ `|` / 换行字符级切段后**每段**各自过既有 `is_dangerous_command`，任一段命中即 `Confirm{is_critical:true}`；`shell.run.query` 确认门改接此判定。零协议改动（沿用 §8.3 确认重发机制）；引号内分隔符也切段，属保守方向（宁可多问一次）；`&&` 产生的空段判定恒 false，不误报。
- **回归测试（+6）**：`r10_dangerous_seg_amp` / `r10_dangerous_seg_double_amp` / `r10_dangerous_seg_pipe` / `r10_dangerous_seg_newline`（各含「首段无害、次段危险」正例）+ `r10_safe_multiseg_no_confirm` / `r10_safe_single_no_confirm`（全无害多段与普通单段不误报）；S-06 既有单段判定正/负例测试零改动全绿。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **536 passed / 0 failed**。

### 稳定性（R-07：剪贴板写入移出 UI 线程，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-07（P2）——`host/set_clipboard` 在 UI 线程 `thread::spawn(...).join()`：arboard 打开 Win32 剪贴板（与剪贴板管理器争 `OpenClipboard`）期间整个面板冻结，spawn 毫无收益。
- **改造（新增 `app/clipboard_worker.rs`）**：常驻工作线程 + mpsc——`SET_CLIPBOARD` 分支校验（S-07 长度上限前置不变）后**入队**即返回；工作线程逐条写入（每次新建 arboard 实例，与改前持锁窗口一致），结果回传 UI 线程经 `poll_clipboard_results`（ui 循环同帧消费）反馈：成功沿用 S-07 既有口径（info 日志 + 轻量 toast），失败走 `show_error_toast`（与 R-16 同一套失败提示基建，新增 i18n 键 `toast.clipboard_fail` zh/en）；工作线程创建失败走 R-05 降级口径（`log::error!` + 提示失败，面板其余功能不受影响）。
- **回归测试（+1）**：`r07_clipboard_worker_roundtrip`（假写入注入：请求入队 → 工作线程消费 → 成功/失败结果回传 UI 线程，断言 ext_id/字节数/错误信息；请求端 drop 后工作线程自然退出）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 零告警 / `cargo test --workspace` **530 passed / 0 failed**（含 i18n 双语完备性单测）。V-12 真机走查（剪贴板占用器场景：面板无卡顿 + 结果 toast）待执行。

### 稳定性（R-25：崩溃取证落盘 panic.log，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-25（P1）——全仓无 `panic::set_hook`，O4 日志恒写 stderr 且 release 无控制台（`windows_subsystem = "windows"`）：R-01 这类未知崩溃修复后，未来任何同级崩溃用户手里无痕迹可报、开发者无从诊断。
- **新增 `dd-gui::crashlog`**：进程入口（O4 init 之前最早）挂 `panic::set_hook`——panic 记录（时间戳 + message + location + 线程名）**追加写入** `%APPDATA%\dd-run\logs\panic.log`。纪律：hook 内目录创建/写盘/时间获取任何失败一律静默放弃（不二次 panic）；落盘后调用 `take_hook()` 取回的原默认 hook——**默认 panic 流程不变**。格式化抽纯函数 `format_panic_entry`（多行 message 原样保留，缺 location/线程名显式占位）。
- **配套**：`dd-host::manifest::logs_dir()`（复用 `%APPDATA%\dd-run` 数据根口径）；dd-gui 声明 `chrono = "0.4"`——**Cargo.lock 仅 +1 行依赖声明，包集合与版本零变化**（chrono 已在依赖树内，供应链面零新增；§7 audit 约定结论：无新包引入，本地未装 cargo-audit，待 CI 化时补跑）。
- **回归测试（+3）**：`r25_panic_log_format_states`（含 location / 多行 message / 缺 location 三态 + 线程名与时间戳断言）/ `r25_append_unwritable_path_degrades`（父级是文件 → `append_entry` 返回 `Err` 不 panic）/ `r25_append_is_append`（两次写入同文件均为追加非覆盖）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` **零告警** / `cargo test --workspace` **529 passed / 0 failed**。V-16 真机走查（注入 panic → panic.log 追加一条、正常退出不新增）待执行。

### 稳定性（R-09：测试基线脱机化 + clippy 基线清零，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-09（P2）——`builtins/apps.rs` sys 测试断言本机开始菜单含 Flowframes，任何其他机器/CI 必失败（本机复验确红：枚举列表无 Flowframes，与方案 §2.2 基线一致）。
- **修复（`builtins/apps.rs` / `bin/search.rs`）**：
  - 开始菜单递归枚举自 `app_list` 最小参数化为 `collect_lnk_fallback_from_root(root, …)`（逐字搬移，生产行为不变）；
  - **新增 `r09_apps_enum_from_fixture`**：临时目录经 COM `IShellLinkW::SetPath`（槽 20）+ `IPersistFile::Save`（槽 6）现生成根级/子目录真实 `.lnk` 夹具（目标 `System32\notepad.exe`/`cmd.exe`）→ 枚举结果含两夹具项（根级收录 = Flowframes 回归；递归；目标 exe 过滤走真实链路）；
  - 机器相关断言更名 `machine_steam_installed_shown_uninstalled_filtered_root_lnk_shown` + `#[ignore]`（注明前提与 `--ignored` 复验方法）；
  - thread_local clippy 告警排查：clippy 1.96 `missing_const_for_thread_local` **误报**（初始化式已是 `const {}`，关联常量/结构体字面量/直接调用三种写法均仍触发）→ 定点 `#[allow]` 注明理由，初始化式保持 const 形式。
- **验收**：clippy 全仓 **零告警**（基线清零）/ `cargo fmt --check` 无差异 / 裸机 `cargo test --workspace --no-fail-fast` **连续两次 526 passed / 0 failed 全绿**（即本项验收门）。

### 稳定性（R-08：es.exe 错误信息截断字节边界 panic 修复，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-08（P2）——`parse_response` 的错误信息按**字节**截断（`&t[..t.len().min(200)]`），本地化/中文路径下 200 字节可落在多字节字符内 → `not a char boundary` panic（sidecar 进程内，进程退出由宿主熔断兜底，故低危）。
- **修复（`dd-ext/src/bin/search.rs`）**：抽出 `truncate_chars(s, max)` 纯函数——`s.chars().take(max).collect()` 按整字符截断；`parse_response` 错误路径接入。
- **回归测试（+1）**：`r08_error_truncate_multibyte_safe`——CJK（300×3 字节，字节边界 200 落在第 67 字符内）与 emoji（60×4 字节）各一：整字符截断、字符数 ≤200、端到端解析失败路径不 panic；ASCII 截断行为不变（回归）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 仅既有基线告警（thread_local，属 R-09）/ `cargo test --workspace` **525 passed / 0 failed**。es.exe 出错路径冒烟随批一收尾。

### 稳定性（R-06：锁中毒级联 panic 修复，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-06（P2）——任何持锁 panic 后锁中毒，`websearch.rs` 的 `.expect("引擎配置锁未中毒")` 使 websearch 整会话失效（被 `catch_unwind` 接住变 `-32603`，功能报废至重启）；sidecar `search.rs` 的非测试 `.lock().unwrap()` 中毒即进程退出。
- **修复**：统一改 `lock().unwrap_or_else(|e| e.into_inner())`（`PoisonError` 取回内层数据）——`websearch.rs` 读/写 2 处；`search.rs` 全部非测试 `.lock().unwrap()`（:76/:89/:133/:139/:509/:520 六处生产路径，文档 :116 实为 `#[cfg(test)]` 辅助函数、一并治理）。这些锁保护的都是可整体重建的配置/索引缓存，中毒续用安全。
- **回归测试（+2）**：`r06_websearch_poisoned_lock`（持锁线程 panic 制造中毒 → 读路径取回预置内容完整、写路径仍可注入生效）/ `r06_sidecar_poisoned_lock`（`PATH_INDEX` 中毒后 lookup 仍命中既有条目、register 新条目成功）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 仅既有基线告警（thread_local，属 R-09）/ `cargo test --workspace` **524 passed / 0 failed**。

### 稳定性（R-05：启动期线程创建 `.expect` 降级，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-05（P2）——启动期线程创建失败即 `.expect` panic 整个启动器，是 panic 面清点后仅存的 fail-fast 残留。
- **修复（`hotkey.rs` / `tray.rs` / `platform.rs`）**：6 处全部对齐托盘既有降级口径（失败 `log::error!` + 继续运行）——① Windows 热键线程（降级为无全局热键，回发 `ReRegistered(false)` 事件与注册失败同语义，`HotkeyThread._handle` 改 `Option`）；② 非 Windows 热键占位线程 + ③ 测试桩 dummy（共用 `dummy_handle` 助手）；④ Windows 托盘线程（降级为无托盘，`TrayThread._handle` 改 `Option`）；⑤ 非 Windows 托盘占位线程；⑥ CJK 字体加载线程（降级为默认字体，中文可能显示为方块）。
- **验收（代码评审口径）**：grep 复核 6 处启动期线程 `.expect(` 清零（platform.rs 余 3 处均为测试夹具，非本项范围）；各降级路径均有 `log::error!`；单测不可达（线程创建失败无法稳定注入），无独立 V 项。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 仅既有基线告警（thread_local，属 R-09）/ `cargo test --workspace` **522 passed / 0 failed**。五步冒烟随批一收尾执行。

### 稳定性（R-02：持久化非原子写盘修复，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-02（P0）——config.json / trust.json / 冻结缓存三处直接 `std::fs::write`，写盘中途崩溃/断电即半截文件：config 丢全部设置；trust.json 解析失败 → `LedgerState::Corrupt` fail-closed，**所有已批准扩展回 Pending 需重新审批**。写盘频率高（每次设置切换、每次隐藏面板 `persist_panel_size`）。
- **修复**：两 crate 各落一个 `atomic_write(path, bytes)` 助手（方案口径：同目录写 `.tmp` → `std::fs::rename` 覆盖，Windows 侧 std 已走 `MOVEFILE_REPLACE_EXISTING`；失败尽力清理 `.tmp` 残留；目录缺失自动创建；刻意不做 fsync，崩溃窗口从「整个写入时长」缩到「一次 rename」）——`dd-host`（`lib.rs`，`trust.rs` 台账与 `cache.rs` 冻结桩两处接入）与 `dd-gui`（`settings.rs`，config.json 接入）。
- **回归测试（+6）**：`r02_atomic_write_replaces_existing` / `r02_atomic_write_missing_dir` / `r02_atomic_write_failure_keeps_old` 各 crate × 3——失败注入为 Windows `share_mode(0)` 独占打开目标使 rename 共享冲突失败（Unix 目录置只读），断言原文件完整、无 `.tmp` 残留；零新增依赖（沿用 `std::env::temp_dir` 测试约定）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 仅既有基线告警（thread_local，属 R-09）/ `cargo test --workspace` **522 passed / 0 failed**。V-2 真机走查（切换设置 ≥20 次无 `.tmp` 残留、只读目录一次 toast）待执行——其 toast 口径（R-17）随批三落地后一并验证。

### 稳定性（R-01：修复最小化窗口触发 `screen_rect` unwrap 崩溃，2026-09-29）

- **背景**：[stability-usability-security-plan.md](docs/stability-usability-security-plan.md) R-01（P0）——egui-winit 0.36 在 Windows 窗口最小化时将 `raw.screen_rect` 置 `None`，`ui/chrome.rs` 两处 `unwrap()` 使可见路径（1 Hz 看门狗重绘与 OS 态瞬时错位即可触达）panic 整个启动器，为运行路径上唯一确认的全应用崩溃向量。
- **修复（`chrome.rs` 单文件）**：新增辅助函数 `current_screen_rect`——优先取本帧 `raw.screen_rect`，缺失时回落 egui 已解析的 `viewport_rect`（`begin_pass` 中由上一帧 screen_rect 续接）；`chrome_begin` / `chrome_end` 两处接入，不引入新分支语义。
- **回归测试（+2）**：`r01_screen_rect_prefers_raw`（`raw` 有值优先取 `raw`，防语义漂移）/ `r01_screen_rect_fallback_raw_none`（最小化帧 `raw` 为 `None` → 回落上一帧已解析矩形，不 panic）。
- **验证**：`cargo fmt --check` 无差异 / `cargo clippy --workspace --all-targets` 仅既有基线告警（`dd-ext` thread_local，属 R-09 顺手修）+ 并行构建锁文件噪音 / `cargo test --workspace` **516 passed / 0 failed**。V-1 真机走查（Win+D / 最小化期间唤起-隐藏 ≥50 次）待执行。

### 文档（全仓格式规约审计与补强，2026-09-29）

- **新增** [`docs/doc-audit-2026-09-29.md`](docs/doc-audit-2026-09-29.md)（v1.0，生效中）：按 [INDEX] §4 格式规约的全仓文档审计与补强——状态取值归一（2 处非法 + 里程碑 8 份历史格式，均保留原描述）；元信息块补全 14 份（版本/最后更新取 git 实测）；规约外 emoji → 纯文字 12 文件 62 处（优先级/平台图例连动改写，1 处引文豁免加注）；INDEX 行数字段按 `wc -l` 实测回填 17 行；裸代码围栏补 `text` 标注 7 处；368 个相对链接全部可达。建议项（11 份历史文档版本演进补建等）留档其 §4。登记于 `docs/INDEX.md`（v1.35）。零代码改动。

### 文档（稳定性·可用性·安全性加固方案 R1–R24，2026-09-29）

- **新增** [`docs/stability-usability-security-plan.md`](docs/stability-usability-security-plan.md)（v1.2，**规划中**）：S-01–S-11 审计闭环后的新一轮加固规划——三路只读代码审查（安全/稳定/可用独立取证）+ 全量 file:line 回读源码核对。24 项发现：稳定 R1–R9（❌ `screen_rect` 最小化崩溃 / 非原子写盘丢设置与审批态 / 无界入站队列 / in-process 无超时 / 测试基线红等）、安全 R10–R14（S-06 确认门 `&`/`|` 多段绕过 / `.url` 无限读 / 首方 sidecar 零校验 / calc 栈溢出）、可用 R15–R24（启动热键失败静默 / `open_url` 与设置保存失败静默 / 硬编码中文 toast / IME 误触发等）。全部**零冻结契约改动、零新增依赖**；四批实施顺序（崩溃收敛→安全→可用→改造型）+ §6.4 任务勾选清单 + 真机走查总清单 V-1~V-12 + 不做与缓办清单 + 风险声明。v1.1 按格式规约对齐（状态取值 / 标记 emoji / 行号「约 :NNN」）并更正 2 处子代理误报（R-23 落点、R-06 计数）；v1.2 补任务勾选清单并修 §1 表格内竖线转义。登记于 `docs/INDEX.md`（v1.35）。零代码改动。

### 设置（外观：滑杆百分比移至滑杆同一行，v4.20，2026-09-29）

- **背景**：真机截图反馈——外观页「不透明度」百分比 `40%` 挂在行头描述行右缘，与下方滑杆分离，拖动时读值需跨行；同款还有自定义着色「着色强度」。
- **修复（`settings_view.rs` 单文件）**：新增 `draw_slider_row_with_pct`——滑杆占满除百分比预留宽（最宽 `"100%"`）外的整行，百分比右对齐与滑钮垂直居中**同一行**；取值在滑杆绘制之后，拖动当帧即显新值；预留宽固定，值位数变化不引起行宽抖动。「不透明度」与「着色强度」两处同款接入；`draw_opacity_slider` 增 `width` 参数改由调用方预算轨宽；描述行恢复占满整行（行头锁宽修法随之退役）。
- **文档**：`docs/implementation.md` P2 落点行补 v4.20 注记。
- **验证**：`cargo fmt` 无差异 / `clippy -p dd-gui` 无告警 / `dd-gui --lib` 236 passed / 0 failed；重新打包 `dist/dd-run-0.1.1.exe`（8.7M）。

### 文档（后续功能规划 N1–N5，2026-09-28）

- **新增** [`docs/future-features-plan.md`](docs/future-features-plan.md)（v1.0，规划中）：v0.1.1 后的功能向增量规划——立项判据「可行 × 无冲突」（零冻结契约改动 / 既有惯例可复用 / 零新增依赖 / 信任边界相容）+ 编号空间核查（取 **N 系列**，不预占 D43+）+ 现状底座五惯例取证。五项提案：**N1 自定义直达命令**（URL/路径，刻意规避 `f ` 前缀带参形态）/ **N2 内置扩展配置通道**（泛化 `DD_WEBSEARCH_ENGINES` 惯例，试点 apps 屏蔽名单）/ **N3 浏览器书签搜索**（新内置 in-process 扩展，Chromium 系，零网络）/ **N4 LRU 预热容量可配置**（承接 optimization-plan §2.7.1 转功能项）/ **N5 设置导入导出**（`trust.json` 永不导出）。附不做与缓办边界（扩展商店 / 剪贴板历史 / manifest v1.1 schema / 带参前缀直达等）。零代码改动；登记于 `docs/INDEX.md`（v1.33）。

### 设置（修复：行描述与右侧控件重叠，2026-09-28）

- **背景**：真机截图反馈——外观页「不透明度」行百分比与描述首行行尾叠画、「恢复默认外观」卡「恢复默认」按钮压在描述上。
- **根因**：egui 0.36 `Ui::wrap_mode()`——vertical 内 Label 默认在**整行可用宽**内换行（horizontal 直下才是 Extend）。`horizontal { 图标; vertical(标题+长描述); right_to_left(控件) }` 结构里，长描述换行后左列占满整行，RTL 子区剩余宽度归零，控件自右缘向左叠画在文字上。语言卡 v4.15 / 按键卡 D42 已按「右控件宽预算 + `allocate_ui` 锁左列」修过，本批 5 处漏网同款补齐。
- **修复（`settings_view.rs` 单文件）**：①「不透明度」行——百分比按最宽 `"100%"` 预留，左列锁宽（描述 `.wrap()` 显式化）；②「恢复默认外观」卡——按钮按 `fluent_button` 同口径预算（文字 + 24，36 下限），左列 `allocate_ui` 锁宽；③开机自启卡 / ④搜索应用卡——开关 40 + 16 间距预算（同 D42 公式）；⑤扩展行——右侧控件宽按开关 40 + 按需小按钮（`允许/阻止/重试`，文字 + 16、32 下限）动态预算，左列 `set_max_width` 锁宽（名称 / version·id 换行、来源标签截断均以此为界）。
- **验证**：`cargo fmt` 无差异 / `clippy -p dd-gui` 无告警 / `dd-gui --lib` **236 passed / 0 failed**；真机走查（debug 构建，650px 默认宽，zh 暗色）——外观页「不透明度」`40%` 右对齐独立成列、「恢复默认」按钮与描述间距正常，常规页开机自启 / 按键交互、搜索页搜索应用、扩展页 5 行开关均无重叠。

### 设置（按键与交互排版 + 全设置页控件字号统一，D42 / v4.19，2026-09-27）

- **背景**：真机截图反馈——全设置页控件文字与行名同级（14pt）、32 高控件盒塞进 36 高行块占比 89%，观感「字体偏大、比例失调」；「按键与交互」卡行距局促。方案与逐项验收见 `docs/settings-keys-typography-plan.md`（v1.1 含落地勘误），设计稿决策 **D42**、版本 **v4.19** 入稿 `cmdpal-ui-mockups.html`。
- **K1 排版（同形态行全设置页统一）**：设置行块 36→**40** ×8、行↔行与卡头→行 1 间距 8→**12** ×4、行名-描述间距统一补 `+2` ×4（顺带修正搜索行为卡的错注释）、左宽公式归一（`−40−16` 开关宽）。仅 `settings_view.rs`。
- **K2 控件排印回调一档（部分修订 D34 ③④；正文/行名 14 semibold 与描述 12 不动）**：散落字面量收口为常量组 `CONTROL_H=28` / `CONTROL_FONT_PT=12` / `POPUP_ITEM_H=24`——自绘下拉框、次级按钮、URL 输入框文字 14→12（ramp base200）、盒高 32→28（Fluent compact 成对比例）、popup 选项行高 28→24；按钮宽度预测量同步 14→12。
- **K3 下拉宽度自适应**：新增纯函数 `dropdown_width = clamp(最长选项宽 + 40, 180, 260)`，Esc 键行为卡（原 200）与语言卡（原 180）接入，消除英文长文案溢出盒外；**搜索引擎卡维持 260 定值不接规则**（预设名为短名，接规则会收窄背离 v4.9 加宽初衷——方案 v1.0 认知有误，v1.1 勘误）。
- **实施期更正**：方案 v1.0「zh 落 180（两卡等宽）」估宽前提不成立——Esc 卡最长选项实为「先清除搜索内容，然后返回」（13 全角字），zh 实测 ≈188（headless）/ ≈196（真机雅黑）；单测断言改为两分支精确断言（短集 = 180 / 超长集 = 260）+ 真实 zh/en 集落 (180, 260]。
- **回归测试（+2）**：`control_typography_constants_d42`（常量锚定防漂移）/ `dropdown_width_clamps_zh_and_en`（两分支 + 区间断言，含 headless 无 CJK 字体的 fallback 字形注记）。
- **验证**：`cargo fmt` 单文件校验无差异 / `cargo clippy --workspace --all-targets` 0 告警 / `cargo test --workspace` **515 passed / 0 failed**（基线 513 → 515）；`tools/docscan.py` 失效链接 (none)。累计 diff +137/−39（`settings_view.rs` 单文件，工作副本 2026-09-27 三批完成、未拆批提交）。
- **真机走查（待做）**：V-1~V-7（亮/暗 × 中/英四象限；含优化前后并排截图留档）。

### 安全（低危收尾：S-07 / S-08 / S-09 / S-11，审计 11 项闭环，2026-09-24）

- **背景**：审计 11 项的最后 4 项低危全部落地，**审计闭环**；逐项实现与验收见 `docs/security-audit-2026-09-23.md` §5.2–§5.5。
- **S-07（`host/set_clipboard` 静默改写剪贴板）**：`dd-gui/app/host_actions.rs` —— ① **1 MiB 上限拒绝式前置**（纯函数 `clipboard_text_allowed`，按 UTF-8 字节计；超限 warn + toast，**不截断**——半截账号/地址比不写入更危险）；② 成功路径 `debug!` 升 `info!`（含扩展 id 与字节数，可溯源）；③ 写入后 2 s 轻量 toast「扩展 {id} 已写入剪贴板」（覆盖用户复制中的账号/地址前可见）。「可配置关闭」开关与 S-06 同口径刻意未做。
- **S-08（`explorer /select` 原始命令行仅拦 `"`）**：`dd-ext/src/bin/search.rs` `valid_reveal_path` 收紧为四条——空串 / 双引号 / **控制字符**（含 `\n` `\r` `\t` 与 0x7F）/ **`%` 与 `^`**（cmd 层展开与转义歧义字符）；拒绝发生在 spawn 前（`resolve_path_action` 前置门控回「路径已失效，请重新搜索」Toast，`spawn_reveal` 内同判据纵深防御，零副作用）。合法路径（空格/中文/UNC）不误伤。更彻底的 `SHOpenFolderAndSelectItems` COM 路线列为后续可选项未实施。
- **S-09（`FrozenCache` 文件名碰撞 → 跨扩展桩覆盖）**：`dd-host/src/cache.rs` —— 文件名主干改 `{sanitize(ext_id)}-{fnv1a32(ext_id):08x}`（字符折叠与 32 位指纹两道独立映射，**零依赖**纯本地 FNV-1a）；`load` 新名优先、**旧名兼容一个版本**，两路都校验快照内 `ext_id` 归属（伪造桩即使文件名命中也被拦下）；`invalidate_if_version_changed` / `remove` **双前缀清理**（防遗留旧名桩经兼容路径复活）。
- **S-11（`serve_line` 内 `.expect()` panic 面）**：`dd-ext/src/lib.rs` —— 新增 `make_result_checked`（显式收 `Result`）替换 initialize / top_level / fallback / get_command / get_items **5 处** `.expect("序列化 X")`，失败回 **`-32603 Internal error`** + 日志；`invoke` 结果序列化失败回 `-32603` 并**跳过全部副作用**；信封分支 `to_error_response().expect` 改 match（`None` 记日志不 panic）。`serve_line` 的「不 panic」承诺恢复完整，**无需 `#[cfg(test)]` 钩子**（helper 可直接注入 `Err`）。
- **回归测试（+5）**：`clipboard_text_allows_normal_and_boundary_sizes` / `clipboard_text_rejects_oversize`（10 万汉字放行、40 万汉字拒绝——验证按字节计）/ `frozen_collision_ids_do_not_overwrite`（`a.b` 与 `a_b` 互不覆盖，旧实现必失败）/ `frozen_legacy_name_compat_with_ext_id_check`（兼容读回 + 伪造拒绝）/ `serialization_failure_returns_internal_error_not_panic`。S-08 为扩展既有用例断言（换行/制表/DEL/%/^ 全拒）。
- **验证**：`dd-host --lib` **65 passed**（63+2）；`dd-ext --lib` **105 passed** + 1 既有机器绑定失败；`dd-gui --lib` **228 passed** + 6 failed（全部 `Os error 231` 环境批，失败名单无本批新测试）；`dd-ext-search --bin reveal` **1 passed**；`rustfmt --check` 5 个改动文件无差异；`clippy --workspace --all-targets` **无新增告警**（仅剩既有 `search.rs:614` 工具链误报）。测试基线 508 → **513**。
- **真机走查（待做）**：Calc 复制后出现剪贴板来源提示（S-07）；文件搜索「显示所在目录」定位正确（S-08）。

### 安全（S-05 扩展信任门禁：清单无完整性校验与信任分级，2026-09-24）

- **背景**：`extensions.d/*.json` 里任何通过清单九条规则的扩展都会被**静默拉起**（任意 `command` + 任意 `entry.env` + 任意 `cwd`），宿主既不校验来源与哈希、也不征求用户同意，设置页也看不出哪个是随包首方。方案与逐条验收见 `docs/security-audit-2026-09-23.md` §4.4.1–§4.4.3。
- **判据（选型时修掉一处漏洞）**：原设想「`com.ddrun.*` 自动信任」只按 **id 前缀**判定，而 id 是清单作者自填 → `com.ddrun.evil` 即可白拿信任。实际判据 = 「**来源 ∈ 随包 sidecar 目录**（`<宿主 exe 目录>\extensions.d\`）**AND** **id ∈ 首方白名单**」（当前仅 `com.ddrun.filesearch`，锚定既有 `owned_sidecar_name_key`）；用户数据目录里的一律需首次批准。
- **新增**：`crates/dd-host/src/trust.rs` —— 台账（`%APPDATA%\dd-run\trust.json`，宿主私有文件、非契约）、`assess()` 判定（5 条短路规则，末条 **fail-closed**）、SHA-256（Windows CNG `BCryptHashData`，**64 KiB 分块流式**，不为哈希把 exe 读进内存）。`dd-host` 新增 `chrono`（`decided_at` RFC3339；同版本已在依赖树内，`Cargo.lock` 零新增）与 `[target.'cfg(windows)'.dependencies] windows-sys`（`Win32_Security_Cryptography`）。
- **接线**：`aggregator` 扫描结果携带**来源**，`load_extension_sources` 返回具名结构（含判定表 + 台账状态）；`active` 过滤加**信任维度**（与既有「停用集」同一手法：`exts` 保留全集供设置页审批）；**`spawn_and_initialize_with_info` 加门禁**——它是所有子进程 spawn 的唯一入口（含 GUI 桩复热），无旁路。
- **设置页**：扩展行新增**来源标签**（内置 / 随包 / 用户安装）、**信任状态**（待批准 / 已阻止）、行内「允许 / 阻止」按钮、清单与 exe 路径 tooltip（含「打开所在目录」）、**同 id 撞车告警**（用户目录清单顶掉随包版本时）；卡片头显示待批准数与台账损坏提示。面板页脚在**空位**（无选中项时）提示待批准数，并在首次出现时给一次 toast（不打断）。
- **行为变更（用户可见）**：**用户目录里的第三方扩展首次不会被加载**，需在「设置 › 扩展」点一次「允许」；批准绑定到 `manifest` 与 `exe` 的哈希，**内容改变即回到待批准**；删掉/损坏台账 → 全部回到待批准（fail-closed）。随包 `dd-ext-search`（文件搜索）**零摩擦**，不受影响。
- **回归测试（+19）**：`dd-host::trust` 14 条（内置/首方短路、用户目录不得靠前缀冒充、`allow`+哈希一致放行、exe/清单变化即失效、`deny` 阻止且可撤销、损坏与版本不识别回落空台账、文件不可读仍待批准、**NIST 已知向量**（`""`/`"abc"`/1,000,000×`a`）、文件与内存哈希一致）；`aggregator` 4 条（`is_trusted` fail-closed、`pending_count` 只计待批准、spawn 门禁拒绝未获信任者、首方 sidecar 仍放行）；`settings_view` 1 条（来源与信任状态驱动 UI）。
- **验证**：`dd-host --lib` **63 passed**（+14）；新增单测全绿；`rustfmt --check` 改动文件无差异；`clippy --workspace --all-targets` **无新增告警**。**A11 哈希开销实测**（`.workbuddy/tmp/trust-probe/`，真实 sidecar `dd-ext-search.exe` 836,608 B）：哈希 **0.874 ms**、台账读 **0.068 ms**、已批准判定（两次哈希）**1.068 ms**、首方与待批准走短路 **≈0 ms** —— 判据 <10 ms。⚠️ 全仓 `cargo test --workspace --no-fail-fast` 本轮 = 487 passed / 21 failed，其中 **20 条为已知 `Os error 231`（`ERROR_PIPE_BUSY`）环境批**（piped-stdio spawn，本日已用零仓库代码探针定性）、另 1 条既有机器绑定用例；**失败名单中无本项新测试**，环境自愈后预期 **507 passed / 1 failed**。
- **已声明的缺口**：非 Windows **不做门禁**（保持旧行为 + 一次 warn）——P4 为 Windows 优先，若在该平台 fail-closed 会让任何扩展都无法使用。**定性提醒**：本项实现的是「**用户同意 + 变更检测**」，**不是防篡改**（能写 `extensions.d` 的攻击者同样能写 `trust.json`）；真正防篡改需扩展签名，明确不在本项范围。零协议 / 零清单字段变更。

### 安全（中危批量修复：S-02 / S-03 / S-04 / S-06 + S-10，2026-09-23）

- **背景**：承接 S-01（高危命令注入）之后的中危批次，覆盖「不受信输入打挂宿主」「能力语义越界」「无门槛执行」三类边界；逐项方案与验收见 `docs/security-audit-2026-09-23.md` §4–§5。
- **S-02（NDJSON 解码器无界缓冲 → 内存耗尽）**：`dd-protocol/src/framing.rs` —— `Decoder` 新增 `poisoned` 位，**未终止残留同样受 `max` 约束**；超限即 `reset()` + 毒化并**只报一次** `TooLarge`（后续字节丢弃，避免流错位与帧洪泛）；新增 `is_poisoned()` / `reset()`。PoC 复跑：4 MiB 无换行由 `buffered = 4 MiB`（UNBOUNDED）反转为 `buffered = 0 / frames = 1`（bounded）。
- **S-03（`host/open_url` 无 scheme 白名单）**：`dd-gui/src/platform.rs` 新增 `is_allowed_open_url`（**http / https / file**，大小写不敏感 + 拒绝空串/控制字符/裸引号），`app/host_actions.rs` 前置拦截（`warn` + toast，不静默），`file://` 打开前记 `info`（扩展 id + 路径）以溯源；`docs/protocol.md` §7.4 增「宿主执行策略（实现侧，非契约）」注。⚠️ **方案有意收窄**：初版为"只放行 http(s)"，核对消费者后发现**文件搜索「打开」依赖 `file://`**，故保留该 scheme 以免功能回归；被消除的是 `ms-msdt:` / `search-ms:` / `vbscript:` / `javascript:` / `data:` / `steam://` 等**无合法消费者**的静默处理器唤起。⚠️ **另修正一处本批实施时引入的二次缺陷**：前缀比较原用 `u[..p.len()]`（按**字节长度切 `&str`**），遇多字节开头的合法入参（如 `C:\中文\文件.txt`）会因落在字符边界内**直接 panic** → 改为 `as_bytes()` 比较，并加护栏 `open_url_handles_non_ascii_without_panicking`（取证与教训见审计文档 §4.2.1 注）。
- **S-04（图标读盘/解码无上限）**：`dd-gui/src/ui/icons.rs` —— 新增 `read_icon_limited`（**先 `metadata` 后读内容**，> 512 KB 直接拒，拒绝发生在读盘前）与显式 `image::Limits`（宽高 ≤ 512、`max_alloc` 16 MiB）。同时**修正原报告的事实错误**：`image` 默认已有 512 MiB 分配上限，缺失的是尺寸上限与读盘前校验。
- **S-06（Shell 兜底无门槛执行）**：`dd-ext/src/builtins/shell.rs` —— 新增 `is_dangerous_command`（12 个危险命令名 + `reg delete` / `net user` 子命令组合，**比命令名而非子串**、去路径去扩展名），命中且未确认 → 回 `Confirm{is_critical:true}`（描述含将被执行的原命令），确认后按 §8.3 重发放行；`where del` / `echo format` / `deleted_files.bat` / `reg query` / `net view` **不误伤**。
- **S-10（`entry.env` 可覆盖宿主关键环境变量）**：`dd-host/src/process.rs` —— 新增 `PROTECTED_ENV_KEYS`（18 个：`PATH` / `COMSPEC` / `SYSTEMROOT` / `USERPROFILE` / `TEMP` …）与 `filter_env_overrides`；`spawn` 只注入非受保护键并 `warn` 被拒键；`dd-host` 新增 `log = "0.4"`（facade，零传递依赖）以让拒绝可观测。业务变量 `DDRUN_LANG` / `DD_WEBSEARCH_ENGINES` 不受影响。
- **回归测试（+13）**：`unterminated_stream_is_bounded_and_reports_once` / `poisoned_decoder_discards_until_reset` / `residual_limit_boundary_is_exclusive`（S-02）；`open_url_allows_http_https_file_only` / `open_url_rejects_untrusted_schemes` / `open_url_handles_non_ascii_without_panicking`（S-03）；`read_icon_limited_rejects_oversize_without_reading` / `decode_icon_image_accepts_up_to_dimension_limit` / `decode_icon_image_rejects_over_dimension`（S-04）；`dangerous_command_detection_hits` / `dangerous_command_detection_does_not_over_block`（S-06）；`filter_env_overrides_blocks_protected_keys_case_insensitively` / `filter_env_overrides_keeps_business_vars`（S-10）。
- **验证**：靶向单测全绿 —— `dd-protocol` **30 passed**、`dd-host --lib` **49 passed**、`dd-gui --lib`（`icons`/`open_url`）**11 passed**、`dd-ext --lib`（`win_launch`/`dangerous_command`）**7 passed**；`rustfmt --check` 改动文件无差异；全仓 `cargo test --workspace --no-fail-fast` = **488 passed / 1 failed**（唯一失败为既有**机器绑定**用例 `steam_installed_shown_uninstalled_filtered_root_lnk_shown`，非回归）。
- **未做（待选型）**：S-05 扩展清单信任模型（信任台账 + 设置页审批），三方案 T1/T2/T3 见审计文档 §4.4；S-07/S-08/S-09/S-11 仍待做。零协议/清单字段变更（仅 §7.4 增实现侧策略注）。

### 安全（S-01 命令注入修复：`cmd /C start` 参数引号错配，P0，2026-09-23）

- **背景**：全量代码安全审计（79 个 `.rs` / 35,975 行）确认 11 项缺陷（1 高 / 5 中 / 5 低），清单与修复方案见 `docs/security-audit-2026-09-23.md`；本批处置其中唯一的**高危**项。
- **症状**：`.lnk` / 协议 URL 的启动路径为 `cmd.exe /C start "" <不受信串>`——Rust 的 Windows 参数引用规则（含空格才加引号、参数内 `"` 转义为 `\"`）与 **cmd.exe 不认 `\` 转义**的解析规则错配，参数内 `&` 越界成为命令分隔符。PoC 实测两种形态均注入成功（含 `&` 无空格；含空格 + 裸 `"`）；`.url` 里一行 `URL=https://a/"&calc&"`（可通过既有协议前缀白名单）即可让宿主执行任意命令。
- **修复**（`crates/dd-ext`，**换汇点而非加转义**）：新增 `src/win_launch.rs`——`shell_open` = `ShellExecuteW(verb="open")`（`lpFile` 不参与命令行解析，故注入面消失），配纯函数 `target_is_safe`；`builtins/apps.rs` 的 `launch_shortcut` / `launch_url` 改调它，**不再经 `cmd.exe`**；`lib.rs` 注册模块。`Launch::AppsFolder` 臂（`explorer.exe shell:AppsFolder\…`）保持不动——explorer 不是命令解释器，且 `parsing` 已被 `\` / `/` 过滤。
- **与初版方案的一处有意偏离**：`target_is_safe` 只拒「空串 / 控制字符 / 裸双引号」，**不拒** `&` `%` `|`（它们在 Windows 文件名与 URL 中合法，如 `…\Start Menu\Programs\Foo & Bar\app.lnk`，拒绝会造成既有应用无法启动的功能回归；而本修法下没有解释器可注入，故对安全零增益）。
- **回归测试**（`win_launch.rs`，+3）：`accepts_legitimate_targets`（8 例合法目标放行，防功能回归）/ `rejects_impossible_targets`（含两种注入形态）/ `launch_path_does_not_use_cmd`（源码断言 `apps.rs` 不含 `Command::new("cmd.exe")` 与 `"start"`——把这一类缺陷钉死，防日后被「便捷启动」改回）。
- **验证**：`cargo build -p dd-ext` exit 0；`cargo test -p dd-ext --lib -- win_launch` **3 passed**；全量 `cargo test --workspace --no-fail-fast` **475 passed / 1 failed**（唯一失败 `steam_installed_shown_uninstalled_filtered_root_lnk_shown` 为**机器绑定**用例，断言本机装有 Flowframes；基线同为 1 failed，非本次回归）；`cargo build -p dd-gui --release` 重链宿主 exe。真机验证（`.lnk` / `.url` 条目启动行为不变）待确认。

### 修复（退格键无法删除输入内容，B2 回归，2026-09-23）

- **症状**：默认设置下，文件搜索页及其它嵌套页的输入框**能键入字符，但 Backspace 无法删除已输入内容**（光标不动、字符删不掉）。
- **根因**：`keys.rs::handle_keys` 在函数开头 `consume_key(Modifiers::NONE, Key::Backspace)` **无条件**移除退格事件；而 `backspace_go_back` **默认 false**（B2，2026-09-20，默认 = 既有行为）。被 `consume_key` 移除的事件 TextEdit 收不到 → 默认配置下退格被白白吞掉。**症状选择性**（能打字、删不掉）的机制：字符输入走 `Event::Text`（不受 `consume_key` 影响），退格走 `Key` 事件（被消费）。
- **修复**（`crates/dd-gui/src/app/keys.rs`）：退格消费改为**按需**——初始按键批次不再消费 Backspace（仅保留 Esc / ↑ / ↓ / Enter / Tab / Shift+Tab）；仅当 `backspace_go_back == true` **且** 嵌套页 **且** 搜索框为空三者同真时，才 `consume_key(Backspace)` 并 `go_back_focused()`；其余情况一律不消费，退格留给输入框删字。
- **回归测试**（`crates/dd-gui/src/app/mod.rs`，+3）：`backspace_not_consumed_when_go_back_disabled` / `backspace_go_back_enabled_nested_empty_pops` / `backspace_go_back_enabled_but_query_nonempty_keeps_editing`（配 `key_still_in_queue` 辅助）。
- **验证**：`cargo test -p dd-gui backspace` **4 passed / 0 failed**；全量 `cargo test --workspace --no-fail-fast` **472 passed / 1 failed**（唯一失败 `steam_installed_shown_uninstalled_filtered_root_lnk_shown` 为本机**机器绑定**例，断言本机存在 Flowframes.lnk + Steam 游戏，非作者机必失败，**非回归**，见 `implementation.md` §3.1）；`cargo build -p dd-gui`（debug）+ `tools/package.sh`（release + `dist/`）重链产物。

### 新增（设置 / 个性化 / 材料样式：参照 PowerToys CmdPal，B1–B4，2026-09-20）

- **方案**（设计稿先行，零代码起步）：`docs/settings-personalization-plan.md` v1.1——CmdPal 取证（`SettingsModel` / `BackdropStyles` / `AppearancePage`）→ dd-run 差距分析 → M/P/B 三方面优化 + T1–T10 任务清单。**四批一次落地 T1–T8；T9（背景图）/T10 未做**。
- **材料（B1）**：① **注册表化**——`theme::backdrop_config` 单一来源（`theme::BackdropStyleConfig`：浓淡上限 / 可调位 / 行填充分档），设置页 pill·描述·DWM 映射（`From<Backdrop>`）全部派生，加档不再各处 `match`；② **新增云母 Alt**（`DWMSBT_TABBEDWINDOW`，材质四选：无 / 云母 / 云母 Alt / 亚克力），旧系统应用失败走既有回退链；③ 不透明度滑杆文案澄清为「材质色层的浓淡强度（非窗口透明度）」。
- **行为（B2/B4）**：**Esc 键行为**三档（返回上一级（默认）/ 先清搜索再返回 / 始终隐藏，纯决策函数 + 决策矩阵单测）；**退格键返回**（默认关；嵌套页 + 空搜索框时返回）；**单击激活开关**（默认开 = 既有行为；关 = 单击选中、双击执行）；**界面动效开关**（默认开；关档聚焦下划线等过渡直出终态）。
- **个性化（B3）**：**着色模式**三档（系统强调色（默认 = 既有行为）/ 无 / 自定义色 + 强度 0–100），只作用于**材质浓淡层基色**——Fluent 主题 token 与边框强调色不受影响；自定义档在材质卡条件显隐色块与强度滑杆（强度松手落盘、自定义色在指针松开时落盘）。
- **恢复默认外观（B2/T5）**：外观栏底部两步确认按钮（点击 →「确认重置」，5s 未再点自动撤销），重置主题 / 材质 / 浓淡 / 圆角 / 边框 / 密度，**不含**热键、语言、引擎、扩展、自启与面板尺寸。
- **兼容性**：所有新设置默认值 = 现有行为，旧 `config.json` 缺失字段一律回落默认（防御性解析），**零迁移、零行为变更**；新增枚举值（`mica_alt` / `esc_behavior` / `colorization`）只增不改。
- **验证**：`cargo test --workspace` **470 passed**（465 基线 + 5）；`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `release` 构建 exit 0。

### 新增（GUI 端到端首屏计时插桩：A-33-05 感知指标「输入→首屏 ≤200ms」，2026-09-19）

- **背景**：验收报告 §5 #4 此前只有扩展侧往返（A-33-05 的 IPC p50/p95），「输入到首屏 ≤200ms」的 GUI 段无数据——本批在宿主侧补齐插桩，**真机采样待做**。
- **口径**：`input→paint` 三段分解 = ①去抖/进页等待（页内 query 最后一次输入变化 → `get_items` 实际分派）+ ②`get_items` 往返（分派 → 非过期落地）+ ③渲染（落地 → 本帧 `draw_panel` 完成）。**上界**：不含 egui 呈现/垂直同步。
- **实现**：新增 `dd-gui/src/app/e2e.rs`（`E2eSample` 三段分解纯函数 + `e2e_report` 帧尾结算 + 3 单测）；接线 `app/mod.rs`（3 计时字段 + `draw_panel` 后结算，可见/隐藏帧两处）、`app/page.rs`（分派点 / 非过期落地建样本 / 失败与离页清理 / 带词进页起点）、`ui/panel.rs`（页内 query 变化 = 起点）。埋点**常驻 `log::debug!`**（不加 `debug_assertions` 守卫——感知指标属 release 真机口径；常态成本可忽略）。
- **采样判读（可复现）**：`dist\dd-run-0.1.1.exe 2> gui.log` 跑会话（`Ctrl+F` 进文件搜索页输入若干查询）→ `python tools/gui_e2e_parse.py gui.log` → min/p50/p95/max + 门禁判定（p95 < 200 → PASS）。
- **验证**：`cargo test --workspace` **465 passed**（462 + 3）/ `fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / release 构建 exit 0。

### 优化（文件搜索图标：sidecar 体积回到预算内——零依赖 PNG 编码器，E2，2026-09-19）

- **决策**：采纳下条 E1 记录中的「E2 选项 ②」——自写零依赖 PNG 编码器，`image[png]` 由 `[dependencies]` 移至 `[dev-dependencies]`（仅单测解码 oracle，不进交付产物）；未采纳「修订预算」。
- **实现**：新增 `crates/dd-ext/src/png.rs`（`encode_rgba`：PNG 魔数 + IHDR/IDAT/IEND + 块 CRC-32 + zlib 流[固定 Huffman deflate + 贪心 LZ77，窗口 32 KiB] + Adler-32；行滤波 None/Sub/Up 三档取产物最小）；`shell_icon.rs` 的 `hicon_to_png` / `bitmap_to_png` 编码尾部切换（Shell 抽取 / alpha 修正 / 缓存零改动，apps 经共享模块继承）。刻意不做动态 Huffman / 多块流 / 隔行 / 调色板（图标小图无可感知收益）。
- **正确性验证（非自证）**：单测用 `image`（dev-dependency）解码自产 PNG 并**逐字节比对像素**（平坦 / 渐变 / 圆图标 / 噪声 / 1×1 / 1×300 六组往返）+ 块结构走查 + Adler/CRC 已知向量；另以 **Python zlib / binascii**（与 Rust 实现无关）复验真机产物：file-icons **51/51**、apps-icons **88/88** 全过；release `dd-ext-apps.exe` 冷缓存回归 88 项 path 图标齐全。
- **实测**：`dd-ext-search.exe` **912,384 → 831,488 B（−80,896 B）**，相对改造前基线 769,536 B 增量 **61,952 B ≤ 65,536 B（A-IC-06 转 PASS，余量 3,584 B 压线）**；宿主 `dd-run.exe` 同步 **−12,800 B**（in-process 侧编码链剥除）；`cargo test --workspace` **462 passed**（452 + 10）；fmt 无差异 / clippy 0 告警 / release exit 0；`tools/icon_acceptance.py --cold` 两轮其余判定全 PASS。
- **如实记档**：A-IC-02b（扩展名档首抽）两轮 50.29 / 66.84 ms（判据 ≤40、观察线 60）——同轮缓存命中亦由 0.10 抬至 0.14–0.21 ms，且编码单张 32×32 实测仅 0.6188 ms（release 探针）→ 判为**机器负载敏感压线项**（E1 批次即压线 40.29 ms），非本批回归；建议空闲机器复测定标。
- **dist（同日已闭环）**：实例关闭后 `bash tools/package.sh` exit 0——`dd-run-0.1.1.exe` **8,780,800 B**、`dd-ext-search.exe` **831,488 B**；分发级冒烟全过（conformance 内置/示例各 9 步、GUI 5s 存活、sidecar 通道 `ipc`、zip 成员校验）。

### 修复（文件搜索图标：按真实路径档首抽 191–704 ms → 分层异步 + 自动刷新，E1，2026-09-19）

- **根因**：`get_items` 在同步路径上逐条 `SHGetFileInfoW` 抽图，且 `.exe`/`.lnk`/`.msi`/`.url` 按**真实路径**分键 → 键数随结果条数线性增长（30 条 = 30 次抽取 × 6–25 ms，冷缓存实测 191–704 ms）。在 `A-IC-02` 的「首次 ≤ 40 ms」预算下，**单键最坏成本已占 62%** —— 同步路径几乎没有优化空间（抽 1 个 exe 就吃掉大半预算）。
- **修复（分层异步 + 自动刷新）**：① **按键分层** —— `path:` 键**一律不进同步路径**（立即返回类别 glyph + 投递后台），`ext:`/`dir`/`noext` 键同键复用留在同步路径，并受 `ICON_SYNC_BUDGET = 15 ms` 时间预算兜底；② **后台 worker** 4 线程（首次入队惰性启动、按键去重、取任务时才持队列锁）抽图并写落盘 + 进程内缓存；③ 补齐后按 `ICON_NOTIFY_THROTTLE = 200 ms` 节流发 §7.1 `items_changed(files.results)` → 宿主**既有**链路（命中当前页 → 100 ms 合并窗口 → 重拉）自动把 glyph 换成真实图标。**协议零改动、宿主零改动**；`dd-ext/src/lib.rs` 新增跨线程通知器（共享 stdout 加锁，`write_all + flush` 同临界区，消息不交错；未安装时 no-op）。
- **实测**（`tools/icon_acceptance.py --cold`，release sidecar 直驱）：按真实路径档**同步** `icon_ms` **191–704 ms → 0.32 ms** ✅；后台补齐后重查 **`path=30 / glyph=0`，0.09 ms** ✅；`.lnk` 批补齐后 `path=17 / glyph=13`（不可访问路径回落仍生效）✅；按扩展名首抽 32.23 ms、缓存命中 0.10 ms、10 次查询全 `kind=results` ✅。
- **行为变更**：首次查询中的 exe/lnk/msi/url 行**先显示类别图标**，约 0.2–0.8 s 后自动替换为真实图标（用户无需再输入）。
- **代价与新证据**：`dd-ext-search.exe` 876,544 → **912,384 B（+35,840 B）**；**E2 探针**（临时剥离 `image` 调用后构建）实测 **876,544 → 779,776 B（−96,768 B）** → 若实施 E2 选项 ②（自写零依赖 PNG 编码器 + `image` 转 dev-dependency），sidecar ≈ **818 KB**、增量 ≈ **48 KB**，回到 64 KB 预算内。**E2 已于同日实施（见上条优化记录）**。
- **验证**：`cargo test --workspace` **452 passed / 0 failed**（447 基线 + 5 新增单测）；`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `cargo build --release` **exit 0**；`tools/icon_acceptance.py --cold` 8 项判定中 7 项 PASS（仅 A-IC-06 体积项因 E2 未实施而 FAIL）。

### 文档（文件搜索用户指南解除 `es.exe` 前置表述，2026-09-19）

- **口径变更（零代码改动）**：`docs/search.md` 由「`es.exe` 仍受支持 / 仍建议安装 / 已发布版本仍依赖」改为 —— **唯一必需依赖是 Everything 在运行**；`es.exe` 降为**可选回落通道**（只在 IPC 直连不可用时出场，未安装则给可读提示、不静默失败）。改动面：§1 标题「前置条件」→「准备事项」、步骤 1 标「必需」/步骤 2 标「可选（推荐）」、步骤 4 验证改可选、配置项注、故障排查两行、已知边界引导项、§7 升级说明、§8 FAQ（原「还需要安装 `es.exe` 吗？**需要（建议）**」→「**不必须（可选，推荐）**」）。
- **决策依据**：真机验收两轮完成（A-33-05 / A-33-06 / A-33-07 / A-33-10 **通过**，回落静默失败缺陷已修）→ 原「待决策项」（`search-file.md` §1 / `INDEX.md` §5）**定稿解除**；**A-33-08 仍为唯一红线**（Win10 / Everything 1.5 / 提升 / 命名实例未覆盖），故文档以「直连不可用时回落」表述承接，**不作全覆盖承诺**。
- **同步回写**：`README.md` / `README.zh-CN.md` 文档表、`search-file.md`（v3.8：§1 口径 + §8 版本演进行）、`INDEX.md`（v1.15：§5 行 + 两处行数重算）、验收报告 §1 与 `doc-audit` / `doc-code-diff` 的红线注记（**就地追加「已解除」注、历史结论保留**）、`implementation.md` §2 + §7。

### 新增（文件搜索：面板内 `Ctrl+F` 直达 + 查询结果显示真实图标，2026-09-19）

- **`Ctrl+F` 一键直达**：面板内**任意页**按 `Ctrl+F` 进入文件搜索页（此前须输入 `f ` 前缀、点顶层入口项或兜底模板）。已在文件搜索页时**幂等**（仅聚焦、输入保留）；其他位置先回 Root 再进页（**栈深恒为 2**）；仅 Root 的查询带入（trim 后非空、**原样**带入——前缀剥离逻辑已于同日随 `f ` 前缀直达一起移除，见下条变更），设置页 / 其他嵌套页进空查询；扩展未加载或被禁用 → Error Toast，不产生空页。键位取证：`Ctrl+F` 此前**全仓无绑定**（面板内仅 Esc / ↑↓ / Tab / Shift+Tab / Enter / `Ctrl+,` / Shift+F10）；确认对话框与右键菜单活跃时不穿透，热键捕获模式下仍可作为自定义全局热键候选。根页 placeholder 追加 `Ctrl+F 搜文件` 提示。
- **文件结果图标 → Windows Shell 真实图标**：由「按扩展名的 12 类 Segoe glyph」改为 `dd_ext::shell_icon` 抽 32×32 Shell 图标 → PNG 落盘缓存（`%APPDATA%\dd-run\cache\file-icons\`），经协议**零改动**的 `IconKind::Path` 回传（复用宿主既有 path 图标链路）。缓存键分级：目录 → `dir`；`.exe`/`.lnk`/`.msi`/`.url` → 真实路径（每个程序自身图标）；其余 → `ext:<小写扩展名>`。抽取 / 编码 / 写盘任一失败 → 回落类别 glyph（零退化）；非 Windows 目标编译通过并恒走 glyph。
- **图标管线去重**：`HICON/HBITMAP → PNG`（掩码 alpha、掩码行 DWORD 对齐、`GetDIBits` 负高 top-down）与缓存三函数自 `builtins/apps.rs` **上移**为新模块 `dd-ext/src/shell_icon.rs`，应用图标与文件图标共用一份实现；apps 行为不变（仅可见性与位置）。
- **可观测性**：`get_items` 计时日志新增 `icon=` 段（结果项构造 / 取图耗时；`score_ms` 自本次起不含构造期）；`tools/search_acceptance.py` 的计时解析同步支持（`icon=` 为**可选**段，旧日志仍可解析）。
- **测试竞态修复（既有缺陷，本批暴露）**：`search.rs::path_index_evicts_beyond_capacity` 按 **id 阈值**清空 `PATH_INDEX`，会连带清掉并行用例的 pid（`invoke_copy…` 因此拿到 0 条副作用）；此前偶发，接入真实图标后**并行必现**（实测 5/5 失败、跳过该用例 3/3 通过、单线程 48/48 通过）。修法：8 个读回索引的用例统一持测试内串行锁（生产逻辑零改动）。
- **验证**：`fmt` 无差异 / `clippy --workspace --all-targets` **0 告警** / `cargo test --workspace` **448 passed**（基线 436 + 本批 12）；`cargo build --release` **exit 0**；真机直驱 release sidecar（`--cold` 冷缓存口径）实测 `icon_ms`：缓存命中 **0.09–0.44 ms**（30 条）、按扩展名首抽 **冷启首档 40.29 ms（压线）/ 其余 9.3–10.8 ms**、**按真实路径首抽 191–704 ms（30 新键，随文件构成波动）**；`file-icons/` 39–88 文件 / 34–63 KB。
- **验收工具（可复现）**：新增 `tools/icon_acceptance.py` —— A-IC-01/02a/02b/02c/04/06 **六项自动判定** + JSON 证据（`target/acceptance/icon-acceptance.json`）+ 退出码（0 全过 / 1 有 FAIL / 2 环境未就绪）。**`--cold` 是「首抽」判据的必要口径**：热缓存会把 `ext:exe` 从 703.8 ms 降到 98.7 ms，从而把未达标误读成达标。
- **两处未达标（如实记档，处置待决策，详见 `docs/search-file.md` §10.4）**：① 按真实路径档首次抽取 **703.8 ms**（预算 ≤ 40 ms）；② `dd-ext-search.exe` **769,536 → 876,544 B（+104.5 KB，预算 ≤ 64 KB）**，宿主 `dd-run.exe` 仅 **+3,072 B**。

### 变更（文件搜索：移除 `f ` 前缀直达，2026-09-19）

- **移除**：根页输入 `f ` + 空格**自动进文件搜索页**的便捷触发整条删除 —— `FILE_SEARCH_PREFIX` 常量、纯函数 `file_search_drill_target()`、`PaletteApp::maybe_drill_file_search()` 及其在 `ui()` 的每帧调用、状态 `file_drill` / `file_drill_armed`、`poll_page` 的落地回填分支，全部清掉（**无死代码残留**）；`Ctrl+F` 的查询带入不再剥离前缀。**`f ` 自此是普通搜索词**（`f report` = 搜同时含 `f` 与 `report` 的项）。
- **动机**：前缀会**劫持根视图的字面查询**（想搜字面 `f report` 也会被强制进页），而 v3.6 的 `Ctrl+F` 已提供更明确的一键直达 → 面板内直达入口收敛为一条，进入方式由四条变为**三条**（顶层入口项 / 兜底模板 / `Ctrl+F`）。
- **未改动**：`open_page` 统一回填与 `poll_page` 的 v3.3 query 保留逻辑（`Ctrl+F` 带词进页不变）、「已在文件搜索页 → 幂等」判定、栈深恒 2、扩展不可用 Toast、顶层入口项、兜底模板、扩展侧与协议（零改动）；其余键位与页面栈语义不变。
- **验证**：`fmt --all -- --check` 无差异 / `clippy --workspace --all-targets` **0 告警** / `cargo test --workspace` **447 passed / 0 failed**（基线 448 − 删除 1 个前缀专属用例 `file_drill_prefix_still_works`；`ctrl_f_query_source_rules` 改锚定「`f ` 开头原样带入」）。

### 变更（应用列表：剔除 Windows SDK / 驱动包装的调试诊断工具，2026-09-19）

- **现象**：默认「应用」列表里混入 `Application Verifier (WOW)` / `Application Verifier (X64)`、`Windows App Cert Kit`、`Debuggable Package Manager (1)`、`Developer PowerShell for VS 2022`（含 `(1)`）、`AMD Bug Report Tool`、`Windows Software Development Kit` —— 这些由 Windows SDK / 驱动包 / VS 安装器写进开始菜单，普通用户不会启动，出现在「应用」列表里只会稀释检索质量。
- **修复**：新增 `DEV_TOOL_TITLE_KEYWORDS`（与 `JUNK_TITLE_KEYWORDS` 同走 `is_junk_title` 判定，两类规则各有出处、便于日后增删），全部采用**精确短语** —— `application verifier` / `app cert kit` / `debuggable package manager` / `developer powershell` / `bug report` / `software development kit`，避免 `sdk` / `debug` 这类宽词误杀。
- **验证**：真机 **122** 条样本实测**命中 8 条、误杀 0 条**（`Visual Studio 2022` / `Visual Studio Code` / `Visual Studio Installer` / `PowerShell 7 (x64)` / `Windows 工具` / `Git Bash` 均保留）；新增单测 `dev_tool_titles_are_filtered`（8 条正例 + 6 条反例）；三关 `fmt` 无差异 / `clippy` 0 告警 / `cargo test --workspace` **436 passed**。

### 修复（模糊排序字段分层：标题命中被副标题命中压过，2026-09-19）

- **现象**：输入 `steam` 时，标题精确匹配的「Steam」排在第 5 位 —— `Dead Cells`、`Family Crush` 等 Steam 游戏都在它前面，看起来像「没有按匹配度排序」。
- **根因**：`dd-gui::fuzzy::FuzzyMatcher::score` 把 `title` / `subtitle` / `section` / `pinyin` / `tags` **混在同一池里取最高分**，而 nucleo 对**前缀连续匹配不区分 haystack 长度** —— 实测 `Steam`（标题精确，`140` 分）与 `steam://rungameid/588650`（Steam 游戏副标题，`140` 分）**完全同分**。`recompute_visible` 按分降序**稳定排序**，同分遂回落到扩展侧字母序（`apps.rs` 按标题小写排序），把标题命中项挤到后面。**排序机制本身正常**，问题在「字段无权重」。
- **修复**：**字段分层** —— `score()` 返回 `(层 << 32) | nucleo 分`：**层 1 = 标题层**（`title` 与其派生拼音索引 `pinyin`），**层 0 = 附属层**（`subtitle` / `section` / `tags`）。层不同绝不互比，层内仍按匹配质量排，同层同分继续由稳定排序保持原序。改后 `Steam` 与 `Steam Support Center`（均标题命中）恒排在所有 `steam://` 游戏之前，二者同分且字母序在前 → **`Steam` 落到第 1**。
- **验证**：新增 2 个单测（`fuzzy::tests::title_hit_outranks_subtitle_hit`、`state::tests::query_ranks_title_hit_above_subtitle_hit`）锁定「标题命中恒先于副标题命中」；三关 `fmt` 无差异 / `clippy` 0 告警 / `cargo test --workspace` **435 passed**（基线 433 + 本批 2）。

### 修复（文件搜索回落通道静默失败：`es.exe` 失败被当成「无结果」，2026-09-17）

- **现象**：IPC 不可用且 `es.exe` 也失败时，文件搜索页显示**空列表**（「无匹配结果」），**没有任何提示** —— 用户无从判断是「没搜到」还是「工具坏了」。
- **根因**：`run_es` 把 `es.exe` 的 stderr 丢弃（`Stdio::null()`）且**忽略退出码**，而 `parse_response("")` 被刻意设计为「空输出 = 无匹配结果」→ 二者叠加使「es 失败」与「真的没搜到」**无法区分**。实测失败形态：`es.exe` 以 **`rc=8`** 退出，错误只写在 stderr（`Error 8: Everything IPC not found. Please make sure Everything is running.`）。
- **修复**：新增纯函数 `interpret_es_output(status, stdout, stderr)` 收口判定 —— 仅 `rc=0` 按「无结果」处理（保持既有语义），`rc≠0` 一律转 `Err` 并**保留 es 的 stderr 文案**，由上层落成可读的 `files.error` 项（文案指向安装/运行 Everything 与 `DDRUN_ES_PATH`）；`run_es` 改为 **stdout/stderr 双管道并发消费**（避免写满管道阻塞）并带出退出码。
- **验证**：新增单测 `interpret_es_output_separates_no_result_from_failure`（5 个断言面，含「`rc=8` + 空 stdout 必须报错且带 stderr 文案与退出码」）；三关 `fmt` 无差异 / `clippy` 0 / `cargo test --workspace` **433 passed**。

### 修复（嵌套页标题显示原始 `page_id`，2026-09-17）

- **现象**：进入嵌套页后搜索框 placeholder 显示 **「在「files.results」中筛选…」** —— 把扩展内部的页 id 直接暴露给用户。
- **根因**：`open_page` 把 `page_id` **同时当作页标题**（`PageState::nested(page_id, page_id, …)`），而该标题被渲染进 placeholder。
- **修复**：标题改由**宿主侧信息**提供 —— 点击入口项进页 = **被点击项标题**；`f ` 前缀直达 = 本地化扩展名（`ext.name.filesearch`）；扩展 `GoToPage` 无来源 → 空 → placeholder 回落「筛选命令…」。同步修正 `navigation.rs` 中「标题来自 `PageInfo.title`」的过期注释（协议侧 `PageInfo` 定为**不传递**，见下）。

### 变更（协议两项定稿：`-32002` 与 `PageInfo`，2026-09-17）

- **`-32002 command_not_found`**：改为**终态口径** —— 该码**由扩展 handler 产出**（随指南发布的 Python 示例即产出）、**宿主与内置运行时不产出**（内置回 `ShowToast` 属合法实现选择）；不再是「保留码、待接线」。协议 v1.0 **零改动**（仅注记改写）。
- **`PageInfo`**：明确**维持不传递**（v1.0 预留定义）—— `GetItemsResult` 不携带页元信息，宿主页标题取自宿主侧信息；将来启用须走 §13 `MINOR`。

### 修复（`--conformance` 对 `has_fallback=false` 扩展误报红灯，2026-09-17）

- **现象**：对 `dd-ext-sample`（清单 `has_fallback: false`）跑 `--conformance`，第 `4) fallback` 步**必红** `-32601`，整体自检失败 —— 而该示例**完全合规**。
- **根因**：自检器无条件调用 `fallback_commands`；而 §6.2 的判据是「返回非空 ⟺ `has_fallback`」，扩展在 `has_fallback=false` 时**不必实现**该分发臂（宿主也不会调用）。
- **修复**：`has_fallback=false` 时**跳过**该步并明示原因；`has_fallback=true` 仍校验一致性。内置扩展（`has_fallback=true`）路径无回归，示例扩展自检由「红灯」变为 **9 步全过**。
- **顺带**：`dd-gui` 测试内的 `route_serve_line` 由手工复刻路由改为**委托生产实现** `dd_host::process::route_messages`（单一来源），消除「测试辅助与真实路由不同步」的潜在脆弱点。

### 修复（release 构建阻塞：A3 埋点 cfg 守卫漏配导致分发包无法产出，2026-09-16）

- **症状**：`cargo build --release` 在 `dd-gui` 报 `error[E0425]: cannot find value 'start' in this scope`（`crates/dd-gui/src/state.rs:395`）→ **单文件分发包自 2026-09-13 起无法产出**（`dist/` 长期停留在 `378b89d` 之前的构建，`tools/package.sh` 静默失败在宿主构建步）。
- **根因**：`378b89d`（perf：热路径去重复开销）按要求把 `recompute_visible` 的 A3 计时埋点改为 `#[cfg(debug_assertions)]`（release 免一次 `Instant::now()`/帧），但**只改了 `let start` 定义、漏改使用它的日志调用** —— release（`debug_assertions` 关闭）下该变量不存在。三关（fmt / clippy / test）与 CI 四关**均为 debug profile**，不覆盖 release 编译，故长期未暴露。
- **修复**：为日志调用补上同一 `#[cfg(debug_assertions)]` 守卫（`state.rs` +1 行），即补全 `378b89d` 已声明的设计意图；**行为不变**（该埋点本就仅 debug 构建输出，release 下不产生该次计时与日志）。
- **重新产出**：`bash tools/package.sh` → `dist/dd-run-0.1.1.exe`（8.70 MB）+ `dist/dd-run-0.1.1-portable.zip`（4.36 MB，含 `extensions.d/` sidecar 与清单）。
- **验证**：release 宿主启动正常（事件循环存活）；`dist/extensions.d/dd-ext-search.exe` 经协议驱动正常（`hint`/`empty`/`results` 三类响应齐全，IPC 往返 p50 11.27 ms）；`dd-run-cli --conformance --ext-id com.ddrun.calc` 9 步全绿；三关复跑 fmt 无差异 / clippy 0 告警 / `cargo test --workspace` 432 passed。

### 优化（窗口材质与边框：材质单选 pill + 不透明度滑杆 + 圆角/边框三选 P1–P4，2026-09-13）

- **设置卡更名「窗口材质与边框」**，参考 DeskBox「外观 → 窗口材质与边框」能力面（源码取证），原「云母/亚克力」两互斥开关行重构为四行结构；视觉契约与规格表见根目录 `cmdpal-window-material-effects.html` 效果页。
- **P1 材质单选化**：两互斥开关 → 三段 pill「无材质 / 云母 / 亚克力」（复用 F2 密度卡 pill 口径），选中值仍落单值 `backdrop`，切换防闪链路（倒计时清 DWM）不变。
- **P2 不透明度滑杆（v2 直控式，同日真机反馈修订）**：新增 0–100% 滑杆，语义 = **面板底不透明度直控** `alpha = cap(主题,材质) × pct/100`（cap = 暗·云母 0.75 / 暗·亚克力 1.0 / 亮·云母 0.25 / 亮·亚克力 0.45）——0% = 纯材质，100% = 面板最实（亮色 cap 刻意压低，延续 M1「厚白浓淡=白漆」防线）。**默认 40% 精确复现 M1 真机调定四档锚点**（0.30/0.40/0.10/0.18，默认观感零变化）。修订原因：初版 `基准 × (0.25 + 0.75×pct/100)` 在云母上有效带仅 0.075–0.30，叠在近乎不透明的 DWM 云母上感知极弱（真机反馈「调透明度效果不明显」）；参考 DeskBox 强度滑杆直扫 tint 全带（云母 0.04→0.46）改为全带直控。只走 egui 浓淡层重注册，不碰 DWM，零闪烁面；拖动即时生效不落盘、松手落盘一次（egui 0.36 为 `drag_stopped`）。P2 未发版，换算重定义无迁移。
- **P2 v3 浓淡层基色带系统强调色 + v4 亮色增强（同日显示对齐反馈）**：tint 层基色由纯面板色改为**面板色 × 系统强调色混合**（暗 8% / 亮 30%，DeskBox `BuildContentTintColor` 配方 + 亮度层补偿；复用 P4 的 `DwmGetColorizationColor` 取色，取不到回落纯面板色）。真机截图对比：纯中性白浓淡把 DWM 云母「洗」成无材质感的白平面，同桌面下 DeskBox 呈灰蓝材质面——带色基色后浓淡层在任何 alpha 下都有材质色相；v4 进一步把亮色 cap 放宽（云母 0.25→0.55 / 亚克力 0.45→0.70，默认档 0.10/0.18→0.22/0.28）：v3 带色基色已根治 M1「厚白浓淡=白漆」问题，亮色可安全加厚逼近 DeskBox 存在感（仍低于暗色一档保留采色语义）。`theme::tint_color` 单点收口，visuals 契约单测同步。
- **P3 窗口圆角三选**：圆角 / 小圆角 / 方角（`DWMWCP_ROUND / ROUNDSMALL / DONOTROUND`），默认圆角 = 现状；改选即时重设 DWM 属性（幂等），描边自动贴合新形状（DWM 自绘）。
- **P4 面板边框三选**：中性 / 强调色 / 关（`DWMWA_BORDER_COLOR`），默认中性 = 现状；强调色 = `DwmGetColorizationColor`（系统强调色等价近似，不引 WinRT；取不到回落 `Palette::accent`），跨主题恒色；描边色经 `border_color()` 单点收口，`apply_theme_pref` 同步点同源（中性随明暗、强调色不变）。
- **兼容与降级**：旧配置 `material_opacity`/`corner_pref`/`border_mode` 三键缺失 → 默认值（观感逐像素一致），越界 clamp、未知字符串回落（单测覆盖）；材质未生效（Win10 / 22621-）时滑杆与边框行置灰、圆角行恒可用。明确非目标：MicaAlt、AcrylicBase、边框粗细、材质强度第二滑杆、Win10 旧版亚克力（理由见效果页「非目标」节与 implementation.md P1–P4 小节）。
- **P2 v5 两主题统一 cap + 行填充材质适配（同日反馈）**：①cap 改为按材质定档（云母 0.75 / 亚克力 1.0，不再分主题）——亮色独立低档（0.55/0.70）压低了材质存在感（真机对比 DeskBox 仍差一档），带色基色下统一后亮色默认档 0.22/0.28 → **0.30/0.40**；②结果行填充由单一 `row_hover_glass` 改为 `theme::row_fills` 材质适配对（hover + selected 成对）——同一块 31% 白/灰玻璃在近白云母上不可辨（「不明显」）、在亚克力动态模糊上形成亮块（「太突兀」），现 hover 云母加权（亮·黑 7% / 暗·白 7.8% 玻璃）、亚克力减重（3.5%/3.9%）；**selected 材质档同走玻璃**（比 hover 重一档，回退仍实色）——原不透明 `row_selected` 实色块在半透明材质上随鼠标扫动逐行蹦跳，即真机反馈「鼠标滑动时应用栏目闪烁」，玻璃化后扫动为半透明层平滑过渡（accent 竖条不变，选中辨识度不变）；③**底部页脚同步浓淡层**——页脚原为纯 TRANSPARENT（D31 时代面板无 tint 的一致态），M1 起面板 tint 只由 CentralPanel 绘制、不覆盖页脚矩形，页脚带露出的是未 tint 的原始材质，形成底部色差带（真机反馈「底部栏未同步修复效果」），改为与面板同源 `panel_fill`，材质态页脚与面板一体（回退仍 `panel_2` 实色）；卡片/设置项等其余 hover 不变。
- **P2 v6 设置卡控件设计风格对齐（同日反馈）**：①不透明度滑杆改自绘 Fluent 规格（egui 默认 Slider 的细灰轨 + 行内百分比后缀与整套 pill/开关控件脱节）——轨 4px 圆角 2（未选段 `--border` / 已选段 accent_stroke 小面积强调口径）、钮 16px 白底 border-strong 描边（悬停/拖动加粗 2px），百分比值右对齐行头，禁用置灰不响应；②修复边框三选 pill **竖排**排版缺陷（`add_enabled_ui` 闭包内漏包 `horizontal`）；③`draw_density_pill` 增 `dim` 置灰参数（去 accent、标签 text3、无 hover 反馈），补齐禁用态视觉。
- 零新依赖（`Win32_Graphics_Dwm` 特性既有）；`cargo test --workspace` 全绿（dd-gui 187，新增 settings/theme/hover 单测 5 项），编译 0 警告；真机验收（材质/浓度/圆角/边框矩阵 + Win10 降级）待做。

### 优化（字体与材质显示：F3 拉丁主字纠偏 + M1–M4 材质浓淡/描边/圆角/禁过渡，2026-09-13）

- **F3 字体（参考 DeskBox = WinUI 3 系统排印管线）**：Proportional 族显式重排为 `[segoe, NotoEmoji-Regular, emoji-icon-font, cjk, sym, icons]`——拉丁/数字主字由 egui 内置 **Ubuntu-Light** 纠偏为 **Segoe UI**（此前英文应用名/路径/设置页全用 Ubuntu-Light，与行名 semibold 拉丁的 Segoe UI Semibold 同屏异字体混排）。重排仅动拉丁一处：CJK/emoji/Geometric Shapes（◌）/PUA glyph 回退路由逐一不变；缺文件成员自动剔除（降级安全）。semibold 链继承新序，regular/semibold 从此同为 Segoe 系。落点仅 `platform.rs`（约 20 行 + doc），无字号/密度变化（F1/F2 成果不动）。
- **M1 材质浓淡层**：材质生效时面板底由纯 `TRANSPARENT` 改为**面板色半透明浓淡层**（云母 ×0.35 / 亚克力 ×0.50，`theme.rs` 常量 `TINT_ALPHA_*` 可调）——DWM 材质仍从底下透出，面板轮廓与内容对比度不再随壁纸漂移。D31 切换防闪逻辑不变；`visuals/apply/apply_panel_tint` 签名 bool → `Option<f32>`（3 处调用点同步）。
- **M2 材质描边**：材质生效时 `DWMWA_BORDER_COLOR`（Win11 文档化属性）画 1px 外描边，取色复用 `border_strong` token（暗 `0x666666`/亮 `0xd1d1d1`），跟随 M3 圆角形状；主题切换在 `apply_theme_pref` 同步；材质关闭/Win10 恢复不描边。
- **M3 圆角显式化**：`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`（≈8px，对齐设计 token `window_corner_radius=8`），HWND 捕获后经 `refresh_backdrop` 一次性应用——消除无边框工具窗圆角「随系统判定」的不确定性。
- **M4 禁过渡**：`DWMWA_TRANSITIONS_FORCEDISABLED`——唤起/隐藏瞬时（A1），不随系统「窗口动画」设置漂移。DeskBox 的动画开关不做：启动器无「要动画」需求面，记档直接禁用。
- 均无新设置项/依赖/配置迁移；无材质与 Win10 路径观感不变。`cargo test -p dd-gui` 181 通过、`cargo clippy` 全仓 0 警告；真机截图验收（亮暗 × 三材质矩阵）待做。
- **真机反馈修订一（同日）**：「不用加粗字体」——`theme::semibold()` 回落 **regular 字形**（函数与全部调用点保留，恢复字重只改一处）；`seguisb.ttf` / `msyhbd.ttc` 加粗字体**停载**（热替换少读 ~19MB，更快），`SEMIBOLD_FAMILY` 保留注册指向 regular 链防未知族；0.05em 标题字距作为排印规格保留。
- **真机反馈修订二（同日）**：「云母/亚克力材质没有整个面板和设置页生效」——像素取证（设置页背景 RGB 带壁纸色偏 G/B>R）确认材质**其实已激活**，被 M1 初版单值浓淡层洗白 + 设置卡实色遮挡，属感知问题非链路故障。修复：①浓淡层**分主题四档**（亮 云母 0.10 / 亚克力 0.18；暗 0.30 / 0.40——亮色厚白浓淡等于白漆）；②材质生效时**设置卡片玻璃化**（`theme::card_fill`：card 色 × alpha 暗 190 / 亮 210，材质从卡面透出）；根页行/搜索框/页脚本就透材质，不受影响。`cargo test` 182 通过、clippy 0 警告。

### 文档（文档 ↔ 代码差异清单修复：71 条差异经三路复核验真后逐条落实，2026-09-13）

- **核对与修复记录**：新增 [`docs/archive/doc-code-diff-2026-09-13.md`](./docs/archive/doc-code-diff-2026-09-13.md)（v1.1，已登记 INDEX.md）——P/M/E/I/D/R/S 七系列 71 条差异，三路独立复核验真（修正清单自身 9 处）后按「文档对齐代码」落实约 84 处修复。规范类文档未实现契约**保留条文**、加「⚠️ 实现现状」注记；含 3 处纯注释代码修正（search.rs 超时注释、builtin.rs / aggregator.rs 陈旧注册注释），无行为变更。
- **要点**：`search.md` 移除与 A-33 红线冲突的「无需 es.exe」承诺（高严重度 S-01）；`protocol.md` §9.2 `-32002` 归因更正（兜底在各扩展 handler，Python 示例确实回该码）；`extensions.md` Python 示例补 `stdin.reconfigure(utf-8)`（中文 query 乱码隐患）；README 双语 M7–M9 关账同步；release.yml 「内嵌」表述改「in-process」。
- **遗留待人工确认**：超限消息「回 `-32600` + 关连接」是否补实现（P-01）、方法名常量层（P-18）等，见 INDEX.md §5。

### 修复（返回后搜索框失焦：嵌套页返回重新聚焦，2026-09-12 真机反馈）

- **现象**：从文件搜索页（或任意嵌套页/设置页）返回后，搜索框没有焦点——无法直接键入，须先点一下输入框。
- **修复**：新增 `PaletteApp::go_back_focused()`（出栈成功即置位 `want_focus`，由搜索框绘制统一消费），Esc、嵌套页「←」按钮、设置页返回、扩展 `GoBack` 动作四条返回路径统一走它；已在 Root 时返回 `None`（隐藏语义不变）。

### 撤销（「优先搜索文件」开关：同日加入、同日移除，用户反馈）

- **原因**：自动进页会**劫持常规搜索**——开启后输入任意关键词都被弹进文件结果页，应用/网页搜索被遮蔽，交互过强。
- **移除范围**：`Settings.prioritize_files` 字段与 JSON 读写、`file_search_drill_target` 的优先模式分支（回到纯 `f ` 前缀语义）、设置页开关行、i18n 文案。**保留**：`f ` 前缀直达文件搜索、进页回填（上一条修复）、「搜索应用」开关。配置中残留的 `prioritize_files` 字段按未知字段忽略，零迁移。

### 修复（搜索引擎配置失效：M9 in-process 后环境变量通道断裂，2026-09-12 真机反馈）

- **现象**：设置页删除引擎后（如只留 Bing），返回首屏「网络搜索」仍显示**全部 5 个引擎**。
- **根因**：M9 把内置 websearch 从 spawn 子进程改为 **in-process**（`serve_line` 直调），但引擎配置通道是进程环境变量 `DD_WEBSEARCH_ENGINES`——宿主只把它写进 manifest `entry.env`（**spawn 子进程路径才消费**），in-process 扩展在宿主进程里 `std::env::var` 永远读不到 → 配置被静默忽略、恒回落内置全表。
- **修复**：dd-ext 新增**内存注入通道** `websearch::set_configured_engines_json(Option<String>)`（`RwLock`，优先级：内存注入 → 环境变量 → 内置默认）；dd-gui 聚合线程（首启与重聚合同路径）在 collect 前注入 `Settings::search_engines_env()`。独立 exe 运行（无宿主注入）仍走环境变量，通道②保持兼容。
- **语义修正**：引擎 JSON 为**合法空数组**时原会回落内置全表（「全部关闭」关不干净）——现返回空表尊重用户意图；仅非法 JSON / 非空数组条目全非法才回落默认。
- **验证**：`cargo test -p dd-ext` 77 通过（新增 resolve 优先级 / 注入往返清除 / 空数组语义 3 条），`cargo clippy` 0 警告。

### 修复（文件搜索进页回填：根查询不再丢失，2026-09-12 真机反馈）

- **现象**：根页输入「测试」后点「文件搜索」进入 `files.results` 页，页内搜索框**为空**——根查询虽已作为 `search` 传给 `get_items`（扩展按其过滤），但页内输入框不显示，用户须重打一遍。
- **修复**：`open_page` 统一回填——带非空查询进页时把查询写入页内搜索框（`f ` 前缀 drill 原有的单独回填随之收编为同一路径）。落地后 `poll_page` 的 v3.3 保留逻辑沿用该值：页内 query 与请求 `search` 一致 → 不触发过期补偿重拉（零多余请求）。所有 `Page` 进页路径（列表点击/Enter、`f ` 前缀、页内嵌套进页）语义一致。

### 新增（搜索行为设置：「搜索应用」开关 + 默认仅 Google，2026-09-12 用户决策；「优先搜索文件」后撤销见上）

- **设置 → 搜索新增「搜索应用」开关卡**（开关行，排版同「窗口材质」卡）：
  - **搜索应用**（默认开）：关闭后「应用」类项在根页空查询首屏与关键词匹配中**均排除**（`PanelState::set_apps_hidden`，两条可见表分支都过滤；聚合落地与应用内切换两处接线）。`Settings.search_apps` 持久化；旧配置缺字段/类型损坏回落默认。
- **默认搜索引擎只开 Google**：`Settings::default().search_engines` 由预设 5 引擎改为**仅 Google**（新增 `default_search_engines()`；`preset_search_engines()` 保留为设置页「添加引擎」下拉的可添加目录）。已落盘配置（含完整引擎列表）不受影响——只改默认值。
- **验证**：`cargo test -p dd-gui` 通过（新增：apps 隐藏过滤 1 条、search_apps JSON 往返 1 条、Google 默认 1 条改写），`cargo clippy` 0 警告。

### 新增（图标与字体展示优化：参考 DeskBox 的「图标/文字大小可调」，方案 [`docs/icons-typography-plan.md`](./docs/icons-typography-plan.md)）

- **列表密度三档（F2）**：设置 → 外观新增「列表密度」卡（紧凑/标准/宽松），一档联动行高（36/40/44）、行名与标签字号（13/14/15、11/12/13）、图标格与 glyph 字号（20/24/28、16/20/24）——`theme::ListMetrics` 单点定义，标准档硬性等于既有常量（parity 单测守卫，默认观感与上一版逐像素一致）。`Settings.density` 持久化（手工 JSON 读写沿用 `label/as_str/parse` 枚举模式，旧配置缺字段/未知值回落标准档，零迁移）。**关键联动**：面板默认高度折算 `base_height_for_workarea` / `root_panel_size` / `settings_panel_size` 增 `row_h` 参数（`lifecycle.rs` 唤起与 `ui()` 页面 diff 两处调用点接线），宽/松档默认窗口不会一行显示不下；Loading 骨架行随档同源，加载完成无布局跳动。设置页三选 pill 复用 radio-card 视觉口径（选中 accent_soft + 2px accent_stroke，hover `control_hover` B7 几何判定），zh/en 文案各 5 条。
- **无图标/url 项回落占位 glyph（I1）**：结果行图标列由「空列」改为极弱色（text4）占位 glyph（U+E7C3）——对齐不变，观感从「图标缺失」变为「本来就没有」；与解码失败的 text2 占位区分层级。修订设计稿 04「空列」决策（代码注释同步记档）。
- **glyph 用色显式化（I2）**：图标格 glyph 改为显式取 `Palette::text2`。核实发现 `visuals.weak_text_color` 已被 theme.rs 显式接管为 text2（weak 档≠更弱），**行为零变化**，仅消除经由 states 辅助函数的间接引用（该函数已无调用者，删除）。
- **列表排印 token 化（F1）**：`theme.rs` 新增 `LIST_TITLE_PT/LIST_CAT_PT/LIST_ICON_GAP/LIST_ICON_CELL/LIST_GLYPH_PT`，列表绘制路径（row.rs / icons.rs）全部引用常量——初值 = 现状硬编码值，纯收拢零观感变化，为 F2 铺路。设置页/页脚字号（各有机理与单测锚点）有意不动。
- **明确不做**（同 DeskBox 的取舍，理由见方案 §3/§4）：256px Shell 图标源（48px 源对 24px 格是精确 2×）、url favicon 网络下载（M5 决策不翻案）、两行文件名（与 B5 单行 + tooltip 决策冲突）、逐组件独立字号。
- **验证**：`cargo test -p dd-gui` 178 通过（新增 density 往返/回落 1 条、ListMetrics parity 1 条、密度档高度折算 1 条），`cargo check --workspace` 干净。

### 新增（M8 扩展生态验证：非 Rust 扩展走通协议全链路，协议 v1.0 零改动）

- **扩展开发指南** [`docs/extensions.md`](./docs/extensions.md)：面向第三方开发者的「30 秒心智模型 → 10 分钟上手」路径。含**三条铁律**（stdout 只出协议消息 / UTF-8 且行内无裸换行 / 通知不回复）、**三个 Windows 陷阱**（文本模式的 `\n`→`\r\n`；stdout 默认编码可能是 cp936 而非 UTF-8，后者不容忍）、各方法按「值得实现」排序、`host/*` 反向请求（不必阻塞等应答）、自检说明、**调试手册（8 条症状→原因对照）**、崩溃语义与超时预算。只写规范里没有的东西，重复处一律引用 `protocol.md` / `manifest-schema.md` 并声明「冲突以规范为准」。
- **Python 全表面示例** [`examples/python-minimal/`](./examples/python-minimal/)：仅标准库的 Python 3 扩展，覆盖 7 个 host→ext 方法 + `items_changed` 通知 + 3 种 `host/*` 请求 + `ShowToast`/`Dismiss`/`Confirm`（含确认后重发 `invoke` 的幂等两段式）。附 Windows `.cmd` 启动器——因为清单的 `entry.args` **不支持** `${EXT_DIR}` 展开，无法表达「解释器 + 脚本」两段式命令行；实测宿主 `resolve_executable` 会为无扩展名路径补 `.cmd`，且 Rust `Command` 能直接 spawn `.cmd`。
- **`dd-run-cli --conformance`**：把扩展自检从 4 步（`--roundtrip`）扩到**全表面**——新增 `fallback_commands` 一致性（非空 ⟺ `has_fallback`）、`get_command` 可复热性（顶层 id 不得返回 `null`）、`get_items` 结构、`invoke` 返回值 ∈ §8.3 八种 `kind`、`host/*` 声明一致性、`close`。逐项输出 `✓ / ⚠ / ✗`，**任一 ✗ 退出码非 0**。新增 `--invoke`（`invoke` 有真实副作用，默认跳过）与 `--ext-id`（目录内有多个扩展时指定）。自检刻意基于**原始 JSON** 而非强类型反序列化——规范约束的是线上形状，强类型成功反而掩盖多字段/错类型问题。新增单测 3 条（兜底一致性四象限 / 8 种 `kind` 无重复 / 诊断截断按字符）。
- **实证**：`dd-run-cli --conformance --extensions-dir examples/python-minimal --invoke` → **10 项全 ✓（2386 ms）**，即**一个非 Rust 扩展走通了协议全链路**——「协议与语言无关」由声明变为事实。

### 修复（PyMin 示例：GUI 下无法启动 —— 启动器依赖 PATH，2026-09-10 真机反馈）

- **现象**：示例装进扩展目录后能在「设置 → 扩展」看到，但标为**暂时不可用**且点「重试」无效。
- **根因**：`dd-ext-pymin.cmd` 调用**裸 `python`**，依赖解释器位于 PATH 上；而 **Python 不在 Windows PATH**（`where python` 无输出）。GUI 从资源管理器启动时继承的是**系统 PATH** → cmd 报「'python' 不是内部或外部命令」→ spawn 失败 → 连续 3 次熔断。自检之所以全绿，是因为它从**终端**启动、PATH 里恰好有解释器。
- **修复**：示例改为**安装脚本生成清单**（`install.py`）——把 `sys.executable` 与脚本的**绝对路径**写进 `entry.command` / `entry.args`（宿主直接 spawn、不经 shell → **零 PATH 依赖**）。移除示例目录里的静态清单（一份固定清单对解释型扩展写不对，且正是假阳性来源）；`.cmd` 降级为**备选**，文件头写明前提与陷阱。
- **指南同步**：`docs/extensions.md` 第 4 步改为推荐绝对路径清单；§3 由「两个 Windows 陷阱」扩为**三个**（新增「解释器不在 PATH 上」，并点明 `--conformance` 全绿 ≠ GUI 能启动——两者继承的环境不同）；§8 症状表补两行（「暂时不可用 + 重试无效」、「终端全绿但 GUI 启动失败」）。
- **验证**：把 PATH 摘到只剩 `System32`（**完全无 python**）后 `dd-run-cli --conformance --ext-id com.example.pymin --invoke` → **10 项全 ✓（902 ms）**，证明清单已与 PATH 解耦。
- **真机确认（2026-09-10）**：用户点「重试」后扩展正常启动，PyMin 命令在 GUI 内可用。

### 改进（扩展失败原因可观测：Failed 原因透出到卡片与日志，2026-09-10 真机反馈驱动）

- **问题**：扩展启动失败/崩溃时用户只能看到「暂时不可用 + 重试」，**根因无处可见**——`SourceStatus::Failed.error` 字段早已存在，但设置页只读 `is_failed()` 布尔、**从未渲染过**；而崩溃路径（`refresh_health`）在丢弃进程前**没有读取已捕获的 stderr**（§2.5 本来就抓了），只打一行「已退出」。两次真机排查（解释器不在 PATH、`invoke` 响应形状）都因此绕了远路。
- **`dd-host`**：新增 `ExtensionProcess::failure_detail()`（`退出码 N / 被信号终止；stderr: <末行>`）与 `stderr_last_line()`；配套纯函数 `last_nonempty_line`（取**末条非空行**、按**字符**截断 + 省略号，中文不破字、CRLF 的 `\r` 被 trim）与 `compose_failure_detail`（两部分皆空 → `None`，不产出空壳提示）。新增单测 3 条。
- **`dd-gui` 失败信息带可操作线索**：`spawn 失败` 附**被尝试的命令路径**（PATH / 路径类问题一眼可见）；`initialize 失败` / `top_level_commands 失败` 附 stderr 末行（`（诊断：…）`，无诊断不留空括号）。`refresh_health` / `invoke` / `get_items` 三处崩溃路径**在进程 drop 前**取出摘要，并入日志与 Failed 原因。新增单测 1 条（后缀拼装）。
- **设置页扩展卡片**：新增第三行**失败原因**（11px `danger` 色，单行截断 + 悬停看全文）；`重试` 按钮的显示判据改由失败原因驱动；行数据抽成纯函数 `extension_rows` + `failed_reason`，新增单测 1 条（Failed 透出 / warm·stub 无原因 / 停用集决定开关）。
- **协议 v1.0 零改动**：纯宿主侧可观测性。**效果**：同类问题定位从「抓包两轮」降为「看一眼卡片」。

### 修复（invoke 响应形状：同一个错误被文档/类型/单测/自检器四处固化，2026-09-10 真机反馈）

- **现象**：PyMin 示例装好后，`当前时间` / `添加便签` / `清空便签` / `打开文档` 四条命令点击即报 `命令执行失败：非法 JSON-RPC 信封：missing field ``kind```（`便签列表` 是嵌套页命令、不经 `invoke`，故不受影响）。
- **根因**：§6.5 规定 `invoke` 成功的 JSON-RPC `result` 字段**就是** `CommandResult` 本体（**单层**），但有**四处**都写成了多一层的 `{"result":{"kind":...}}`——`docs/protocol.md` §6.5 与 §14 的示例、`dd-protocol` 的 `InvokeResult` 结构（`result` 域内再嵌一层）、协议一致性单测 `consistency.rs` 的 §6.5 断言、以及 M8 新写的 `docs/extensions.md` 代码示例。M2 已在**宿主侧**修掉（改为直接解析 `CommandResult`），但文档/类型/单测未同步——于是照着文档写的 Python 示例必然踩中。
- **自检器同样是错的**：`--conformance` 的 `invoke` 判据读的是 `v["result"]["kind"]`，**与错误形状恰好吻合** → 对不合规的扩展判绿。两端互相印证，形成"绿灯骗局"。
- **修复**：① 示例改为 `reply(mid, result)`（单层）；② 协议文档 §6.5 / §14 示例改单层并加显式告诫；③ **删除虚构的 `InvokeResult`**（工作区内除一致性单测外无引用），单测改为断言 `Resp<CommandResult>`；④ `--conformance` 判据改判内层 `kind`，并抽成纯函数 `command_result_kind`——**显式识别并指名「多包了一层」**；⑤ 指南 §5.4 明确「信封的 `result` 就是 CommandResult 本体」，§8 症状表补该条。
- **验证**：抓包探针确认四条 `invoke` 响应均为单层；`--conformance --invoke` **10 项全 ✓**；**反向验证**——把示例改回双层后，自检器正确报 `✗ result 被多包了一层...`（修复前对同一份扩展判绿）。新增单测 1 条（单层通过 / 双层被指名 / 缺 `kind` / 非对象）。
- **教训**：形状类契约一旦「文档 + 类型 + 单测 + 工具」四方同错，就没有任何一处会报红——**必须让至少一个环节面对真实线缆**（本次是抓包探针）。协议 v1.0 零改动（只修错误的描述与断言，不改线上契约）。
- **真机确认（2026-09-10）**：修复版脚本装入 `dist/extensions.d/` 后，用户实测四条 `invoke` 命令（`当前时间` / `添加便签` / `清空便签` / `打开文档`）在 GUI 内**全部正常执行**。

### 性能（方向 C 打磨：warm 进程空闲超时回收，协议 v1.0 零改动）

- **warm 进程空闲超时回收**：`LRU_WARM_CAPACITY`(8) 大于扩展总数（内置 5 + 官方 sidecar 1 = 6）→ LRU **永不触发驱逐**，保活集行为上"只增不减"（稳态常驻全部扩展）。`LruWarmSet` 增空闲判定：每次触达记录「最后触达时刻」，`idle_victims(ttl)` 只读返回空闲超阈值者；宿主 `warm_idle_reclaim()` **复用既有驱逐路径**（`close` + 回落 stub），下次使用走桩复热。
- 阈值 `WARM_IDLE_TTL = 120s`；**仅在面板隐藏时**回收（用户正在看列表时不回收）；在途请求（进程已 take 出保活集）跳过；隐藏期以 `WARM_IDLE_HIDDEN_TICK = 15s` 请求重绘驱动巡检（保活集清空后自动停止请求，恢复静默）。
- 新增单测 6 条：`LruWarmSet` 3 条（触达刷新不判空闲 / `ttl` 边界「≥ 即回收」/ 队尾优先 + `last_access` + `remove` 生效）、宿主 2 条（隐藏态仅回收超阈值者且源回落 Stub、可见态不回收）、兜底模板识别 1 条。

### 修复（L5：LRU 驱逐后点兜底模板必失败，协议 v1.0 零改动）

- **现象**：扩展被驱逐成 stub 后，点击其**兜底（模板）项**必然失败——报「命令已失效」，且 `invoke` 从未发出。
- **根因**：协议 §6.4 的 `get_command` **只查顶层命令**（`dd-ext/src/lib.rs`），而兜底模板 id（如 `calc.eval.query`）天然不在顶层注册表 → 桩复热链路拿到 `Ok(None)` 即判「陈旧」并短路。
- **修复**：`FallbackStore` 新增 `contains_template(ext_id, id)`；`dispatch_invoke` / `dispatch_fetch_page` 判定为模板时**跳过 §6.4 校验直接执行**（invoke 侧走 `skip_lookup`，page 侧传 `command_id=None`，等价「无对应命令点击」语义）。**常规命令保持 §6.4 陈旧校验不变**。
- 该缺陷此前不触发（`LRU=8` > 扩展数 6，永不驱逐）；本次空闲回收让驱逐真实发生，故与上一条**同批修复**。

### 新增（M9 内置扩展进程内化：单文件分发，内置不再 spawn 子进程）

- 5 个内置扩展（apps / calc / system / websearch / shell）自 M9 起改为**宿主进程内**运行：宿主直接驱动 `dd_ext::serve_line`，不再 spawn 子进程、不再内嵌扩展 exe（`dd-gui/build.rs` 内嵌空表，`assets/embed/` 仅遗留目录）。
- 发版产物收敛为**单一宿主文件** `dist/dd-run-<ver>.exe`（不再含内置 exe）；文件搜索 sidecar（`dd-ext-search.exe`）仍按 ADR-1 以子进程运行，随绿色包 `dist/extensions.d/` 携带。
- 配套：`dd-run-cli --conformance` 对内置扩展改走 in-process 分支（直驱 `serve_line`）；websearch 引擎配置改由宿主内存注入（`set_configured_engines_json`），不再依赖 spawn 子进程才生效的 `DD_WEBSEARCH_ENGINES` 环境变量（详见上文「搜索引擎配置失效」修复）。
- 协议 v1.0 零改动（in-process 与子进程走同一套 NDJSON 路由，字节等价）；`tools/package.sh` 改为 M9 单文件出包流程（见仓库 `README.md` 构建与打包一节）。

### 新增（apps 扩展垃圾项过滤：安装附属工具黑名单 + 同 exe+参数去重 + AppsFolder 伪应用拦截）

- 应用扩展结果新增**垃圾项过滤**：屏蔽安装器写入的「附属工具 / 卸载程序」等噪音项、按「同 exe + 参数」去重、拦截 `Applications` / `AppsFolder` 伪应用条目，使根视图与关键词匹配结果更干净。

### 性能（运行时内存优化 M1+M2+M3：隐藏后工作集修剪 + 字体栈 mmap 化 + 图标纹理缓存清空）

- 面板隐藏后执行**工作集修剪**；字体栈改为 `mmap` 化（按需分页，降低常驻内存）；图标纹理缓存由宿主在隐藏态清空，避免长期占用显存/内存。三项合计降低空闲期内存占用（协议 v1.0 零改动，纯宿主侧）。

### 文档

- README 双语修正**跨平台宣称口径**：原文「cross-platform (Windows / macOS / Linux)」是设计目标而非现状，改为「核心与平台无关；**当前仅发行 Windows 版**，macOS / Linux 计划 v0.2+」；对比表表头同步为「平台无关设计」，Goals 首条标注「计划中，当前仅 Windows」。

## [0.1.1] - 2026-09-10

### 新增（文件搜索 v3.3 P2：everything-ipc 主通道，es.exe 降级为回落，协议 v1.0 零改动）

- 传输层从「每次按键 spawn `es.exe` 子进程」升级为 **`everything-ipc` crate 直连 Everything IPC**（WM_COPYDATA，纯 Rust，**无外部进程、无 DLL 随包**）为**主通道**；`es.exe` 降级为**回落通道**（主通道不可用 / 查询失败 / 超时自动回落）。
- 依赖形态（`crates/dd-ext/Cargo.toml`）：`everything-ipc = { version = "=0.1.4", default-features = false }`，置于 `[target.'cfg(windows)'.dependencies]`（该 crate 无平台守卫，仅 Windows 可编译）；版本锁死 `=0.1.4` 防 0.1.x 年更 API 漂移，默认 feature 为空（不引入 tokio/pe/folder）。
- client 采用 `EverythingClient::shared()`（全局 Weak，Arc 全释放后自动重建）+ 本模块 `Arc` 缓存；**连续失败 3 次即释放缓存触发重建**，使 Everything 重启 / 实例切换后能从回落态恢复到 IPC（§9.4 A-33-10）。
- 显式 `timeout(1200ms)`（< 宿主 `get_items` 2000ms）；`RequestFlags = FileName|Path|Size|DateModified|Attributes`，目录用 `Attributes & 0x10` 精确判定、修改时间用 `FILETIME`（复用 `filetime_to_unix`）。
- 可用性探活改为 **IPC 轻量探活优先**（`FindWindowW` + `is_ipc_available` + `is_db_loaded`，不建 client / 不起线程），回落 `es.exe -get-everything-version`。
- 抽出两通道共用的纯函数 `make_entry()` / `combine_filetime()`，新增 4 条 L1 单测（FILETIME 高低位合并 / 属性判目录 / 无属性启发式 / FILETIME→Unix）。
- **真机验证**：L2 NDJSON 冒烟——`get_items("cargo")` 返回 30 条真实索引结果，stdout 全为合法 NDJSON（**无 tracing 污染**），stderr 无回落日志（即 IPC 主通道生效）。**协议 v1.0 零改动**。
- 说明：`es.exe` 仍保留为回落通道；待真机验收 A-33-06（回落）/ A-33-10（恢复）/ A-33-08（版本矩阵）通过并发布后，普通用户方可不再安装 `es.exe`。

### 新增（文件搜索 v3.3 P1：上下文菜单三动作，协议 v1.0 零改动）

- 文件结果项新增 **`more_commands` 上下文菜单**（§8.1）：右键 = 打开（默认）/ **显示所在目录**（`files.reveal.{pid}`，扩展侧 `explorer /select` 经 `raw_arg` 规避引号坑）/ **复制路径**（`files.copy.{pid}`，Toast + `host/set_clipboard`）。
- 宿主右键菜单支持渲染扩展声明的 `more_commands`（`PanelItem` 透传），激活时以 `sender=context_menu` + `context.selected_item_id` 回调 `invoke`；扩展自带动作时 GUI 静态类别映射让位（避免重复）。
- `spec()` 与 sidecar manifest（`examples/extensions.d/com.ddrun.filesearch.json`）capabilities 同步追加 `host/set_clipboard`（能力前置 §7.4：未声明将被宿主回 `-32601`），启动时一致性断言覆盖。

### 新增（文件搜索：结果项按文件类型显示图标，协议 v1.0 零改动）

- 文件结果项图标从「目录/文件两态」升级为**按扩展名 12 类映射**（`crates/dd-ext/src/bin/search.rs` 的 `file_category` + `category_glyph`）：文档 / 代码 / 压缩包 / 图片 / 音频 / 视频 / 可执行 / 配置 / 字体 / 电子书 / 文件夹 / 兜底 Page（未收录扩展名、无扩展名、dotfile 均回落 Page）。
- 引导项（`files.hint` / `files.guide` / `files.error`）与顶层 / fallback 入口统一为**搜索图标**（Segoe `Search` U+E721），文件搜索链路图标语义一致。
- 全部 13 个码位已核验在两代图标字体（Win11 `SegoeIcons.ttf` / Win10 `segmdl2.ttf`）的 cmap 中存在；映射为扩展端纯查表（零 IO、零新依赖），不影响 <100ms 搜索响应红线。**协议 v1.0 零改动**（复用 `Icon::Glyph`）。
- 新增 L1 单测 7 条：类别映射 / 大小写不敏感 / dotfile·尾点·多重点边界 / 12 类码位两两互异 / 目录优先 / 图标随类型 / 入口统一搜索图标。

### 修复

- 引导项 `files.hint` / `files.guide` / `files.error` 点击给出**专属文案** Toast（此前落回通用「未知命令」）；`files.guide` 的 subtitle 同步改为 es.exe 通道文案（移除过时的「启用 HTTP 服务器」表述）。
- 嵌套页支持**边打边搜**（200ms 去抖重拉 `get_items`）+ 过期结果补偿 + 落地保留页内 query；嵌套页跳过宿主本地二次过滤（`passthrough`），进页自动聚焦搜索框。
- 文件搜索结果右键菜单与页脚 Enter 提示的默认动作文案从「执行」改为「打开文件」（**遗漏修复**：`footer_action_text` 的 ext_id 映射表自 `com.ddrun.filesearch` 加入以来未同步，文件项被回退到 `footer.invoke`；实际 `files.open.{pid}` 走 `host/open_url` 调 ShellExecute 用系统默认程序打开，与 `apps` 扩展「打开应用」同语义）。`text.rs` 新增 `footer.open_file` i18n 条目，`footer_action_maps_five_builtin_extensions` 与 `ctx_menu_more_commands_override_static_mapping` 测试期望同步。
- 文件搜索结果按 Enter 真正「打开文件」（v3.3 P1.5 修复）：此前 `host/open_url` 对 `file://` URL 一律走 `webbrowser::open`——目录→浏览器索引页；`.txt`/`.html`/`.mp4` 等走浏览器而非关联程序；`.exe`/未知扩展名浏览器报错。改为检测 `file://` 协议后改走 `ShellExecuteW(verb="open")` 自动派发（**目录 → Explorer 窗口；文件 → 关联程序**），`http(s)://` 保持 webbrowser 默认浏览器（websearch 不受影响）。**协议 v1.0 零改动**（复用既有 `host/open_url`）—— 新增 `platform::file_url_to_path` + `platform::open_path`（仿 `run_as_admin` 风格），5 个单测覆盖基础/编码/CJK/非 file 协议/远程 file URL。

### 修复（文件搜索 v3.3 P2：`file://` URL 解析三缺陷，协议 v1.0 零改动）

源码缺陷见 [`docs/search-file.md`](./docs/search-file.md) §9.6（2026-09-10 记录），本批全部修复：

- **`%` 被无条件解码**（文件名含 `%` 打不开）：`report%20final.txt` → 旧链路 `file_url_to_path` 一律 `%XX` 解码 → `report final.txt` 打开失败。改为**候选 + 存在性优选**：`file_url_candidates` 按「原样 → 去 `?query`/`#fragment` → 上述两者的 percent-decode」产出排序候选，`resolve_file_url_to_path` 取**第一个存在**者（全不存在回退首选）。字面路径存在即命中自身，标准编码 URL（`%20`）仍落到解码版——**两种来源互不干扰**。
- **`#` / `?` 未做 fragment/query 截断**：新增 `strip_query_fragment` 作为次要候选；Windows 文件名允许 `#`（原样候选优先）、不允许 `?`（必然回落到截断候选）。
- **UNC 路径不支持**：`file://server/share/x.txt` 旧链路恒返回 `None` → 误落到 `webbrowser::open` 而失败。改为 `split_file_url` 解析 authority 并映射 UNC `\\server\share\x.txt`；**UNC 不做 `exists()` 优选**（离线 SMB 共享会让 `Path::exists()` 阻塞到网络超时），交给 `ShellExecuteW`。扩展侧 `path_to_file_url` 同步：UNC 输入走 `file://<host>/<rest>`，不再拼成必然打不开的 `file:////server/…`。
- **未做 percent-encode（`search.rs` 侧保持原样）**：刻意选择——宿主侧宽容解析已完全覆盖 `%`/`#`，改动扩展侧只会让新旧版本的扩展与宿主产生不必要的耦合（file-search 是 sidecar，版本可独立演进）。
- 验证：`fmt --all --check` 干净、`clippy --workspace --all-targets -- -D warnings` 0 告警、workspace 测试全绿；宿主侧 **8 条**单测（原 5 条改写为「候选列表」口径 + 新增 3 条，含一条真实文件系统夹具：`report%20final.txt` 存在 → 命中字面文件；删除后 → 回退 `report final.txt`），扩展侧新增 **4 条**（本地/CJK/`%`/`#` 不编码、UNC authority、退化形态、UNC invoke 端到端 URL）。
- **环境洼地记录**：本机 Bash 会话 `APPDATA` 为空（`USERPROFILE`/`TEMP` 正常），`cache_dir()` 依赖它 → 未导出时 `dd-ext-apps` 的图标抽取两条测试必失败（覆盖率 0%，因 PNG 无法落盘），`export APPDATA="C:\Users\<user>\AppData\Roaming"` 后 12/12 全过。测试前先看一眼 APPDATA，别把环境缺失误判成代码回归。

## [0.1.0] - 2026-09-06

### 新增

- **文件搜索**（扩展 `com.ddrun.filesearch`）：基于 Everything 的本地文件搜索。
  - 根视图输入 `f ` + 关键词自动进入文件结果页；同时保留顶层入口与 fallback 模板入口。
  - 每次最多返回前 30 条，按「文件名 > 路径」相关度并叠加近因加分排序；回车经 `host/open_url` 用系统默认程序打开。
  - Everything 搜索语法（`ext:` / `dm:` / `path:` / 通配符 / 正则）原样透传。
  - 以 sidecar 形式随绿色包分发（`dist/extensions.d/`），免安装。
- 用户文档：[`docs/search.md`](./docs/search.md)（Everything 配置、语法速查、故障排查）。

### 说明

- 文件搜索依赖 Everything，**仅支持 Windows**；跨平台 fd 兜底 Provider 计划于 **v0.2** 提供。
- 协议 v1.0 **冻结**：本版本未新增任何协议方法，文件结果复用协议已定义的 `get_items` 子页能力。

### 传输层（实现说明：es.exe 通道切换（`6133d96`）晚于 v0.1.0 标签最初落库（2026-09-06）；该标签 2026-09-09 经用户决策删除并重打至 es.exe 实现之后的提交，随重打首次触发 GitHub Release）

- **经 Everything 官方命令行工具 `es.exe`（IPC 通道）检索**，**无需开启 Everything HTTP 服务器**；仅需 Everything 在运行 + `es.exe` 已安装（`winget install --id=voidtools.Everything.Cli`）。
- 配置项改为 `DDRUN_ES_PATH` / `DDRUN_EVERYTHING_DIR`（默认自动定位，无 HTTP/端口概念）。
- es.exe 经管道输出为系统 OEM 代码页（中文 Windows = 936/GBK）而非 UTF-8，已由 `decode_output()`（`MultiByteToWideChar` + `GetConsoleOutputCP`，复用 `shell.rs` 惯例）按代码页转 UTF-8，单测 `decode_with_codepage_converts_gbk_filename` 覆盖——修复此前中文路径乱码导致「搜不到文件」的问题。
