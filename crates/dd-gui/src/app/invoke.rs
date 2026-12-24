//! 命令执行：`invoke` 发起/复热/轮询 + Confirm 重发。

use crate::app::pool::invoke_on;
use crate::app::toast_state::ToastKind;
use crate::app::PaletteApp;
use crate::ext_client::ExtClient;
use crate::result;
use dd_host::manifest::LoadedExtension;
use dd_protocol::messages::InvokeParams;
use dd_protocol::methods::METHOD_GET_COMMAND;
use dd_protocol::model::{CommandRef, CommandResult};
use eframe::egui;
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;
use std::thread;

/// 后台 `invoke` 的结果（客户端随结果归还主线程）。
pub(crate) struct InvokeOutcome {
    pub(crate) ext_id: String,
    /// `Some` = 客户端对象（成功或链路内错误都归还，由 poll 按 `stub_reheat` 决定取舍）；
    /// `None` = 复热打开本身失败（无客户端可归还）。
    pub(crate) proc: Option<ExtClient>,
    pub(crate) result: Result<CommandResult, String>,
    /// C3：失败分类（`ProtocolErrorKind`）——UI 据此分流 toast 文案与操作建议
    ///（超时→可重试 / 崩溃→回落 stub / 其余→透传详情）；成功时 `Other`。
    pub(crate) error_kind: dd_host::process::ProtocolErrorKind,
    /// 本次是否由**桩复热**发起（spawn 的新进程）：失败时不归还进程、回退 stub。
    pub(crate) stub_reheat: bool,
}

impl PaletteApp {
    /// `invoke` 结果：归还/取舍进程（M3 按是否桩复热）→ 裁决 8 种 Kind → 应用动作。
    pub(crate) fn poll_invoke(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pool.invoke_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(outcome) => {
                let InvokeOutcome {
                    ext_id,
                    proc,
                    result,
                    error_kind,
                    stub_reheat,
                } = outcome;
                self.pool.inflight.remove(&ext_id);
                self.pool.invoke_rx = None;
                match result {
                    Ok(command_result) => {
                        if let Some(p) = proc {
                            self.store_warm_process(ext_id.clone(), p);
                        }
                        if stub_reheat {
                            self.mark_source_warm(&ext_id);
                            log::debug!("[dd-gui] 桩复热成功：ext={ext_id} 转 warm（LRU 保活）");
                        }
                        let action = result::resolve(&command_result);
                        log::debug!("[dd-gui] invoke 成功：{command_result:?} → 动作 {action:?}");
                        // 应用激活的乐观隐藏路径：若结果需要 UI 反馈（失败 toast /
                        // 确认弹窗），面板必须先重新唤起，否则反馈落在不可见窗口里。
                        if !self.window.visible
                            && matches!(
                                action,
                                crate::result::HostAction::ShowToast { .. }
                                    | crate::result::HostAction::Confirm { .. }
                            )
                        {
                            self.show(ctx);
                        }
                        self.apply_action(ctx, action, &ext_id);
                    }
                    Err(e) => {
                        if stub_reheat {
                            // 复热失败：新进程不归还（drop 即强杀），扩展保持 stub（A6 回退）
                            log::warn!("[dd-gui] 桩复热失败：ext={ext_id}，回退 stub：{e}");
                        } else if let Some(mut p) = proc {
                            if p.has_exited() {
                                // A8：进程在调用期间崩溃——丢弃死进程，命令回落 stub
                                // （下次点击走复热 spawn），宿主继续运行；连续计数进熔断（§11）。
                                let detail = p.failure_detail();
                                log::debug!(
                                    "[dd-gui] invoke 失败：ext={ext_id} 进程已退出（A8 崩溃恢复），丢弃死进程回落 stub：{e}{}",
                                    detail
                                        .as_deref()
                                        .map(|d| format!("；诊断：{d}"))
                                        .unwrap_or_default()
                                );
                                self.drop_source_to_stub(&ext_id);
                                self.record_crash(&ext_id, detail.as_deref());
                            } else {
                                // warm 请求失败但进程还活着：进程归还（超时/错误一般可恢复）
                                self.store_warm_process(ext_id.clone(), p);
                            }
                        }
                        log::warn!("[dd-gui] invoke 失败：{e}");
                        // 应用激活走「先收起面板」的乐观路径：失败时必须重新
                        // 唤起面板，否则错误 toast 落在不可见窗口里（用户无感知）。
                        if !self.window.visible {
                            self.show(ctx);
                        }
                        // C3：分类文案——超时给「可重试」、崩溃给「回落 stub」、
                        // 其余沿用透传详情（`{e}` 占位统一进各键）。
                        let key = match error_kind {
                            dd_host::process::ProtocolErrorKind::Timeout => "toast.invoke_timeout",
                            dd_host::process::ProtocolErrorKind::Crashed => "toast.invoke_crashed",
                            dd_host::process::ProtocolErrorKind::Other => "toast.invoke_fail",
                        };
                        self.show_error_toast(self.tr(key).replace("{e}", &e));
                    }
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.pool.invoke_rx = None,
        }
    }
}

impl PaletteApp {
    // ── 命令执行 ─────────────────────────────────────────────

    /// Enter/单击：按 `CommandRef` 分派（执行 / 进入页）。
    /// M3：扩展进程 warm → 直接执行；未 warm（frozen 桩）→ 复热后执行（A6）。
    pub(crate) fn confirm_selected(&mut self, ctx: &egui::Context) {
        let Some(item) = self.view.stack.current().list.confirm().cloned() else {
            return;
        };
        // P2-11：必须在 usage 快照刷新前采集，保留用户激活时实际看到的 Top5。
        #[cfg(not(test))]
        let frecency_observation = if crate::usage::frecency_observation_enabled() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            self.capture_frecency_observation(now, &day)
        } else {
            None
        };
        // §5.1：激活即计入使用频次（Root/嵌套页、键盘/鼠标共用本中枢；
        // 记录在分派之前——即使后续 invoke 失败，"用户想用"这个事实仍成立）。
        self.record_usage(&item.ext_id, &item.id);
        let query = self.view.stack.current().list.query().to_owned();
        // N20：激活即记录查询历史（开关关 = 不记录；空/纯空白 record 内跳过）。
        self.record_query_history(&query);
        match &item.command {
            CommandRef::Invoke => {
                // 2026-12-03 真机反馈：启动应用要等扩展返回 `Dismiss` 才隐藏，
                // 而应用启动（ShellExecute/AppsFolder，UWP 尤甚）可能阻塞数十到
                // 数百毫秒 → 面板「顿一下」。应用激活改为**先收起面板**，invoke
                // 继续在后台线程执行；失败时由 `poll_invoke` 重新唤起面板呈错误
                // toast（否则错误信息会落在不可见的面板里）。
                if item.ext_id == "com.ddrun.apps" {
                    self.hide(ctx);
                }
                let params = result::invoke_params(&item.id, &query);
                self.dispatch_invoke(ctx, &item.ext_id, params);
            }
            CommandRef::Page { page_id } => {
                let page_id = page_id.clone();
                let search = (!query.is_empty()).then_some(query);
                self.open_page(
                    &item.ext_id,
                    &page_id,
                    search,
                    Some(item.id.clone()),
                    Some(item.title.clone()),
                );
            }
        }
        // 观测写盘放在命令分派之后，避免慢盘延迟实际激活。
        #[cfg(not(test))]
        if let Some(observation) = frecency_observation {
            crate::usage::append_frecency_observation(&observation);
        }
    }
}

impl PaletteApp {
    // ── N20：搜索历史 ────────────────────────────────────────────────────────

    /// 记录一条查询历史（开关关 = 不记录；trim、去重置顶、cap 50、即时原子
    /// 落盘——文件小频次低，history.json 独立文件）。
    pub(crate) fn record_query_history(&mut self, query: &str) {
        if !self.draft.settings.record_search_history {
            return;
        }
        crate::query_history::record(&mut self.view.search_history, query);
        crate::query_history::save_history(&self.view.search_history);
    }

    /// 清空搜索历史（内存表 + history.json + 回填游标失效；「写设置即生效」
    /// 口径——设置页开关关闭与「清空历史」按钮共用本路径）。
    pub(crate) fn clear_query_history(&mut self) {
        self.view.search_history.clear();
        self.view.history_nav = None;
        crate::query_history::clear_history();
    }

    /// bin 入口装配——history.json → 内存表（`pub`：调用方是 bin，在 lib 外；
    /// load_usage 先例同口径——保持 `PaletteApp::new` 纯注入）。
    pub fn load_query_history(&mut self) {
        self.view.search_history = crate::query_history::load_history();
    }
}

impl PaletteApp {
    /// `invoke` 分派：warm 进程在 → 直接后台执行；不在 → 桩复热（A6）。
    /// M4：熔断（连续崩溃，§11）的扩展**不再尝试 spawn**，等重启/手动重试。
    pub(crate) fn dispatch_invoke(
        &mut self,
        ctx: &egui::Context,
        ext_id: &str,
        params: InvokeParams,
    ) {
        // N1（2026-10-04）：自定义直达命令走**宿主内部分发**（§3 惯例 ⑤）——
        // 不对应任何扩展进程，无 busy / 熔断面；`params.id` = `custom:{keyword}`。
        if ext_id == crate::aggregator::HOST_CUSTOM_EXT_ID {
            // 根页内联文件分组的「查看更多文件结果」→ 复用 Ctrl+F 直达链路
            // （带当前根页查询进文件搜索页）。
            if params.id == crate::app::inline_files::INLINE_MORE_ITEM_ID {
                self.open_file_search_from_panel();
                return;
            }
            // 内联文件失败的占位行 → 立即重试同一查询（清痕迹、重置调度）。
            if params.id == crate::app::inline_files::INLINE_FAILED_ITEM_ID {
                self.retry_inline_files();
                return;
            }
            // N18（2026-11-22）：文本片段条目（id = `snippet:<关键词>`）→ 剪贴板
            // 队列（R-07 工作线程同径；S-07 上限/溯源语义沿用）。
            if let Some(kw) = params.id.strip_prefix("snippet:") {
                self.copy_snippet(kw);
                return;
            }
            // N11（2026-11-22）：最近文件宿主条目（id = `recent:<路径>`）→
            // 后台线程 open_path（2026-12-22：先收起面板，避免 ShellExecuteW
            // 同步阻塞 UI 线程；失败由 poll_open_worker 重新唤起 + toast）。
            if let Some(path) = params.id.strip_prefix("recent:") {
                self.open_recent_file(ctx, path);
                return;
            }
            // N14 子项：`?` 速查页条目（id = `help:<n>`）——纯展示行，invoke
            // 无动作（早退防「未知命令」误报 toast）。
            if params.id.starts_with("help:") {
                return;
            }
            self.run_custom_command(ctx, &params.id);
            return;
        }
        if self.pool.invoke_rx.is_some() || self.pool.inflight.contains(ext_id) {
            log::warn!("[dd-gui] invoke 失败：ext={ext_id} 上一请求仍在处理");
            self.show_toast_kind(ToastKind::Error, self.tr("toast.ext_busy"), Some(2_000));
            return;
        }
        if self.is_crash_tripped(ext_id) {
            log::warn!("[dd-gui] invoke 拒绝：ext={ext_id} 暂时不可用（连续崩溃熔断）");
            self.show_toast_kind(
                ToastKind::Error,
                self.tr("toast.ext_unavailable").replace("{id}", ext_id),
                Some(2_500),
            );
            return;
        }
        if self.pool.processes.iter().any(|(id, _)| id == ext_id) {
            self.start_invoke(ext_id, params);
        } else if let Some(ext) = self.find_ext(ext_id).cloned() {
            // L5：兜底模板 id 不在扩展顶层命令注册表内 → §6.4 校验对其必然失败，
            // 模板项跳过校验直接 invoke（常规命令保持 §6.4 语义不变）。
            let skip_lookup = self
                .pool
                .fallback_store
                .contains_template(ext_id, &params.id);
            self.start_invoke_reheat(&ext, params, skip_lookup); // 桩复热
        } else {
            log::warn!("[dd-gui] invoke 失败：ext={ext_id} 无扩展信息");
            self.show_error_toast(self.tr("toast.ext_missing"));
        }
    }

    /// 后台 `invoke`（warm：take 进程 → 线程调用 → 结果经 channel 归还）。
    pub(crate) fn start_invoke(&mut self, ext_id: &str, params: InvokeParams) {
        self.pool.last_command_id = Some(params.id.clone());
        self.pool.last_invoke = Some(params.clone()); // Confirm 重发沿用
        log::debug!("[dd-gui] invoke 发起：ext={ext_id} cmd={}", params.id);
        let Some(idx) = self.pool.processes.iter().position(|(id, _)| id == ext_id) else {
            log::warn!("[dd-gui] invoke 失败：ext={ext_id} 进程不可用（可能 in-flight）");
            self.show_error_toast(self.tr("toast.ext_busy"));
            return;
        };
        let (_, mut proc) = self.pool.processes.remove(idx);
        self.pool.inflight.insert(ext_id.to_string());
        let ext_id = ext_id.to_string();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            // C3：分类在错误产生点（ProtocolError 仍是强类型），不再事后判串。
            let (result, error_kind) = match proc.invoke(&params) {
                Ok(r) => (Ok(r), dd_host::process::ProtocolErrorKind::Other),
                Err(e) => (Err(e.to_string()), e.kind()),
            };
            let _ = tx.send(InvokeOutcome {
                ext_id,
                proc: Some(proc),
                result,
                error_kind,
                stub_reheat: false,
            });
        });
        self.pool.invoke_rx = Some(rx);
    }

    /// 桩复热 + `invoke`（A6 / 协议 §6.4）：spawn → initialize → `get_command(id)` → invoke。
    /// 复热失败（spawn/握手/命令失效/超时）→ 不保活新进程、扩展保持 stub 并报错。
    ///
    /// `skip_lookup` = 目标 id 是**兜底模板**（`FallbackStore::contains_template`）：
    /// 模板不在顶层命令注册表内，§6.4 校验必然回 `null`，故跳过校验直接 invoke —— L5 修复
    /// （否则扩展被 LRU 驱逐成 stub 后，点兜底项报「命令已失效」且 invoke 从未发出）。
    pub(crate) fn start_invoke_reheat(
        &mut self,
        ext: &LoadedExtension,
        params: InvokeParams,
        skip_lookup: bool,
    ) {
        self.pool.last_command_id = Some(params.id.clone());
        self.pool.last_invoke = Some(params.clone());
        log::debug!(
            "[dd-gui] 桩复热：ext={} cmd={}（spawn→initialize→{}→invoke）",
            ext.manifest.id,
            params.id,
            if skip_lookup {
                "跳过 get_command（兜底模板）"
            } else {
                METHOD_GET_COMMAND
            }
        );
        self.pool.inflight.insert(ext.manifest.id.clone());
        let ext = ext.clone();
        let ext_id = ext.manifest.id.clone();
        // M9：内置扩展按 in-process 重建（spec 直调），其余 spawn 子进程。
        let spec = self.pool.inproc_specs.get(&ext_id).cloned();
        let (tx, rx) = mpsc::channel();
        let lang = self.view.lang_effective; // 线程闭包无法借 self：按值捕获生效语言
        thread::spawn(move || {
            let mut proc = match crate::ext_client::open(spec, Some(&ext)) {
                Ok((p, _init)) => p,
                Err(e) => {
                    // spawn/握手失败：无进程可归还，直接报错
                    let _ = tx.send(InvokeOutcome {
                        ext_id,
                        proc: None,
                        result: Err(e.to_string()),
                        error_kind: dd_host::process::ProtocolErrorKind::Other,
                        stub_reheat: true,
                    });
                    return;
                }
            };
            let result: Result<CommandResult, String> = if skip_lookup {
                // L5：兜底模板不在顶层注册表内，§6.4 校验必失败 → 直接执行
                invoke_on(&mut proc, &params)
            } else {
                match proc.get_command(&params.id).map_err(|e| e.to_string()) {
                    // §6.4：取回真实命令后再执行
                    Ok(Some(_)) => invoke_on(&mut proc, &params),
                    Ok(None) => Err(crate::text::t(lang, "page.cmd_stale").to_string()),
                    Err(e) => Err(e),
                }
            };
            let _ = tx.send(InvokeOutcome {
                ext_id,
                proc: Some(proc),
                result,
                error_kind: dd_host::process::ProtocolErrorKind::Other,
                stub_reheat: true,
            });
        });
        self.pool.invoke_rx = Some(rx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aggregator::{SourceStatus, SourceSummary};
    use crate::ext_inprocess::InProcessExtension;
    use crate::test_support::{ctx, dying_client, make_app};
    use dd_ext::ExtensionSpec;
    use dd_host::process::ProtocolError;
    use dd_protocol::model::Sender;

    /// 2026-12-03 真机反馈：应用激活应立即收起面板（不等扩展 invoke 返回），
    /// 避免 ShellExecute/AppsFolder 启动耗时导致的「顿一下」。
    #[cfg(windows)]
    #[test]
    fn app_activation_hides_panel_immediately() {
        let c = ctx();
        let mut app = make_app();
        app.window.visible = true;
        let mut item = crate::state::PanelItem::new("app:7-Zip");
        item.ext_id = "com.ddrun.apps".to_string();
        item.command = CommandRef::Invoke;
        app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);

        app.confirm_selected(&c);

        assert!(!app.window.visible, "应用激活应第一时间收起面板");
    }

    /// 内联文件失败的留痕行：Enter 只做「重试」（清痕迹 + 重置额度 + 重新派发），
    /// **不得收起面板**——用户要能当场看到重试结果，而不是重开面板才知道。
    /// 回归锁定：[`INLINE_FAILED_ITEM_ID`] 走宿主内部分发，与「应用激活先收起」
    /// 那条规则无关，别被后续改动并进「激活即隐藏」。
    #[cfg(windows)]
    #[test]
    fn inline_failed_row_retries_without_hiding_panel() {
        let c = ctx();
        let mut app = make_app();
        app.window.visible = true;
        let item = crate::app::inline_files::failed_item(crate::settings::Lang::ZhCn);
        app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);
        app.pool.inline_files.applied_query = Some("readme".to_string());
        app.pool.inline_files.retries = 1;

        app.confirm_selected(&c);

        assert!(app.window.visible, "Enter 重试不得收起面板");
        assert_eq!(app.pool.inline_files.retries, 0, "重试须重置自动重试额度");
        assert!(
            app.pool.inline_files.applied_query.is_none(),
            "痕迹须清空，下一次 sync 才会重新派发"
        );
    }

    /// 2026-12-22 真机反馈：最近文件打开 txt 时卡顿——`ShellExecuteW` 不得在
    /// UI 线程同步执行。激活即收起面板 + 请求交给打开工作线程；成功静默，失败
    /// 由 `poll_open_worker` 重新唤起面板并复用 `toast.recent_open_fail` 反馈。
    #[cfg(windows)]
    #[test]
    fn recent_file_open_hides_panel_immediately_and_reshows_on_failure() {
        use crate::app::open_worker::{OpenOutcome, OpenTask};
        let c = ctx();
        let mut app = make_app();
        let (req_tx, req_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();
        app.view.open_worker_tx = Some(req_tx);
        app.view.open_worker_rx = out_rx;
        app.window.visible = true;
        let path = r"C:\Users\Demo\Desktop\提示词.txt";

        app.open_recent_file(&c, path);
        assert!(!app.window.visible, "最近文件激活应第一时间收起面板");
        assert_eq!(app.view.open_worker_pending, 1, "应登记一条在途打开请求");
        let req = req_rx.try_recv().expect("打开请求应已交给工作线程");
        assert_eq!(
            req.0,
            OpenTask::RecentFile {
                path: path.to_string()
            },
            "请求原样携带最近文件任务"
        );

        // 成功：面板保持隐藏、无 toast、在途计数归零
        out_tx
            .send(OpenOutcome {
                task: req.0.clone(),
                result: Ok(()),
            })
            .unwrap();
        app.poll_open_worker(&c);
        assert!(!app.window.visible, "打开成功后面板保持收起");
        assert!(app.overlay.toast.is_none(), "成功不打扰（无 toast）");
        assert_eq!(app.view.open_worker_pending, 0, "成功结果应清在途计数");

        // 失败：重新唤起面板 + 错误 toast 携带原因
        app.window.visible = true;
        app.open_recent_file(&c, path);
        assert!(!app.window.visible);
        let req = req_rx.try_recv().expect("第二次请求应已入队");
        out_tx
            .send(OpenOutcome {
                task: req.0,
                result: Err("ShellExecuteW = 2".to_string()),
            })
            .unwrap();
        app.poll_open_worker(&c);
        assert!(app.window.visible, "打开失败应重新唤起面板呈现反馈");
        let toast = app.overlay.toast.as_ref().expect("失败应有错误 toast");
        assert!(
            toast.message.contains("ShellExecuteW = 2"),
            "toast 应携带失败原因：{}",
            toast.message
        );
        assert_eq!(app.view.open_worker_pending, 0, "失败结果同样清在途计数");
    }

    /// 打开工作线程不可用（线程创建失败）：不收起面板、不阻塞，直接报错。
    #[cfg(windows)]
    #[test]
    fn recent_file_open_without_worker_reports_error_and_keeps_panel() {
        let c = ctx();
        let mut app = make_app();
        app.view.open_worker_tx = None;
        app.window.visible = true;

        app.open_recent_file(&c, r"C:\Users\Demo\Desktop\提示词.txt");

        assert!(app.window.visible, "工作线程不可用时不得收起面板");
        let toast = app.overlay.toast.as_ref().expect("应提示打开失败");
        assert!(
            toast.message.contains("open worker unavailable"),
            "应说明工作线程不可用：{}",
            toast.message
        );
        assert_eq!(app.view.open_worker_pending, 0, "未入队不登记在途");
    }

    /// 2026-12-22 同类排查：`host/open_url`（文件搜索打开文件 / 浏览器）、
    /// `direct:` 直达与 `custom:` 自定义命令同样不得在 UI 线程同步打开——
    /// 全部入队到打开工作线程；自定义/直达入队成功即收起面板，失败经
    /// `poll_open_worker` 重新唤起并 toast。
    #[cfg(windows)]
    #[test]
    fn similar_open_entrypoints_use_open_worker_and_optimistic_hide() {
        use crate::app::open_worker::{OpenOutcome, OpenTask};
        let c = ctx();
        let mut app = make_app();
        let (req_tx, req_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();
        app.view.open_worker_tx = Some(req_tx);
        app.view.open_worker_rx = out_rx;
        app.window.visible = true;

        // ① host/open_url file://（文件搜索回车打开文件）：只入队，不在 UI 线程执行；
        //    可见性由扩展 Dismiss 决定，本函数不自行收起。
        let file_url = "file:///C:/Users/Demo/note.txt";
        assert!(
            app.open_url_execute(&c, file_url, "com.ddrun.search"),
            "合法 file:// 应成功入队"
        );
        match req_rx.try_recv().expect("file:// 应已入队").0 {
            OpenTask::HostFileUrl { source, path } => {
                assert_eq!(source, "com.ddrun.search");
                assert!(path.ends_with("note.txt"), "应解析为本地路径：{path}");
            }
            other => panic!("应为 HostFileUrl 任务，实际 {other:?}"),
        }
        assert!(app.window.visible, "host/open_url 本身不决定收起面板");

        // ② 白名单拦截：不入队、同步给 blocked toast、返回 false
        assert!(!app.open_url_execute(&c, "javascript:alert(1)", "evil"));
        assert!(req_rx.try_recv().is_err(), "被拦截 scheme 不得入队");
        app.overlay.toast = None;

        // ③ direct: URL → HostWebUrl 入队 + 立即收起
        app.window.visible = true;
        app.run_custom_command(&c, "direct:https://example.com/a");
        assert!(!app.window.visible, "直达 URL 入队后应立即收起面板");
        match req_rx.try_recv().expect("直达 URL 应已入队").0 {
            OpenTask::HostWebUrl { source, url } => {
                assert_eq!(source, "direct");
                assert_eq!(url, "https://example.com/a");
            }
            other => panic!("应为 HostWebUrl 任务，实际 {other:?}"),
        }

        // ④ direct: 路径 → DirectPath 入队 + 立即收起
        app.window.visible = true;
        app.run_custom_command(&c, r"direct:C:\Windows");
        assert!(!app.window.visible, "直达路径入队后应立即收起面板");
        match req_rx.try_recv().expect("直达路径应已入队").0 {
            OpenTask::DirectPath { path } => assert_eq!(path, r"C:\Windows"),
            other => panic!("应为 DirectPath 任务，实际 {other:?}"),
        }

        // ⑤ 失败回流：重新唤起面板 + 错误 toast 携带原因（R-16 不静默）
        out_tx
            .send(OpenOutcome {
                task: OpenTask::DirectPath {
                    path: r"C:\Windows".into(),
                },
                result: Err("ShellExecuteW = 2".to_string()),
            })
            .unwrap();
        app.poll_open_worker(&c);
        assert!(app.window.visible, "打开失败应重新唤起面板");
        let toast = app.overlay.toast.as_ref().expect("失败应有错误 toast");
        assert!(
            toast.message.contains("ShellExecuteW = 2"),
            "toast 应携带失败原因：{}",
            toast.message
        );
        assert_eq!(
            app.view.open_worker_pending, 2,
            "只消费一条结果，其余在途请求仍计数"
        );
    }

    /// 乐观隐藏后，扩展返回需要 UI 的结果（如启动失败 `ShowToast`）→ 面板
    /// 重新唤起呈现反馈，避免错误信息落在不可见窗口里。
    #[cfg(windows)]
    #[test]
    fn hidden_panel_reshows_for_ui_result() {
        let c = ctx();
        let mut app = make_app();
        app.window.visible = false;
        let (tx, rx) = mpsc::channel();
        tx.send(InvokeOutcome {
            ext_id: "com.ddrun.apps".to_string(),
            proc: None,
            result: Ok(CommandResult::ShowToast {
                message: "启动失败".to_string(),
                duration_ms: Some(2_000),
            }),
            error_kind: dd_host::process::ProtocolErrorKind::Other,
            stub_reheat: false,
        })
        .unwrap();
        app.pool.invoke_rx = Some(rx);

        app.poll_invoke(&c);

        assert!(app.window.visible, "需要 UI 反馈的结果应重新唤起面板");
    }

    /// 非应用命令保持既有语义：面板由扩展返回的 `Dismiss` 决定是否隐藏。
    #[cfg(windows)]
    #[test]
    fn non_app_activation_waits_for_result() {
        let c = ctx();
        let mut app = make_app();
        app.window.visible = true;
        let mut item = crate::state::PanelItem::new("calc.eval");
        item.ext_id = "com.ddrun.calc".to_string();
        item.command = CommandRef::Invoke;
        app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);

        app.confirm_selected(&c);

        assert!(app.window.visible, "非应用命令不应提前隐藏");
    }

    #[test]
    fn poll_invoke_on_dead_process_drops_to_stub_and_records_crash() {
        let mut app = make_app();
        let c = ctx();
        let ext_id = "com.example.dying";
        app.pool.sources.push(SourceSummary {
            id: ext_id.to_string(),
            name: "Dying".to_string(),
            status: SourceStatus::Warm { commands: 3 },
        });
        // 保活集放一个死进程（供 drop_source_to_stub 移除断言）
        app.pool
            .processes
            .push((ext_id.to_string(), dying_client(ext_id)));

        // 构造「调用期间进程崩溃」的 InvokeOutcome（proc 为另一个死进程）
        let (tx, rx) = mpsc::channel();
        let _ = tx.send(InvokeOutcome {
            ext_id: ext_id.to_string(),
            proc: Some(dying_client(ext_id)),
            result: Err("进程在调用期间崩溃".to_string()),
            error_kind: dd_host::process::ProtocolErrorKind::Other,
            stub_reheat: false,
        });
        app.pool.invoke_rx = Some(rx);
        app.pool.inflight.insert(ext_id.to_string());

        app.poll_invoke(&c);

        assert!(
            app.pool.processes.iter().all(|(id, _)| id != ext_id),
            "死进程应从保活集移除（回落 stub）"
        );
        assert!(
            app.pool
                .crash_guards
                .get(ext_id)
                .map(|g| g.consecutive())
                .unwrap_or(0)
                >= 1,
            "应记录一次崩溃"
        );
    }

    /// R-04：in-process 调用超时链路——假慢扩展（invoke 300 ms）× 50 ms 注入
    /// 超时 → 协议 `Timeout` 错误 + 扩展对象滞留（`is_in_process_hung`）；
    /// 滞留 outcome 回归 → `inflight` 复位、**不回 warm 集**、扩展呈 Failed
    ///（扩展卡错误行 + Retry 可重试）。
    #[test]
    fn r04_slow_ext_timeout_failed_reset() {
        let c = ctx();

        // ① 客户端级：慢扩展 × 短超时 → Timeout + 滞留
        fn slow_spec() -> ExtensionSpec {
            ExtensionSpec {
                id: "com.ddrun.slow",
                display_name: "Slow",
                description: "慢扩展夹具（R-04）",
                frozen: false,
                has_fallback: false,
                capabilities: &[],
                log_tag: "dd-ext-slow",
                top_level: || Vec::new(),
                fallback: None,
                invoke: |_| {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    (CommandResult::Dismiss, Vec::new())
                },
                pages: None,
            }
        }
        let mut client = ExtClient::InProcess {
            ext: Some(InProcessExtension::new(slow_spec())),
            timeout: std::time::Duration::from_millis(50),
        };
        let err = client
            .invoke(&InvokeParams {
                id: "slow.x".into(),
                sender: Sender::TopLevel,
                context: None,
            })
            .expect_err("慢扩展应超时");
        assert!(
            matches!(err, ProtocolError::Timeout { .. }),
            "应为协议 Timeout 错误，实际 {err}"
        );
        assert!(
            client.is_in_process_hung(),
            "超时后扩展对象应滞留（槽位 None）"
        );

        // ② 应用级：滞留客户端随失败 outcome 回归 → Failed（经 store_warm_process 拒绝）
        let mut app = make_app();
        let ext_id = "com.ddrun.slow";
        app.pool.sources.push(SourceSummary {
            id: ext_id.to_string(),
            name: "Slow".to_string(),
            status: SourceStatus::Warm { commands: 1 },
        });
        let (tx, rx) = mpsc::channel();
        let _ = tx.send(InvokeOutcome {
            ext_id: ext_id.to_string(),
            proc: Some(client),
            result: Err(err.to_string()),
            error_kind: dd_host::process::ProtocolErrorKind::Other,
            stub_reheat: false,
        });
        app.pool.invoke_rx = Some(rx);
        app.pool.inflight.insert(ext_id.to_string());

        app.poll_invoke(&c);

        assert!(app.pool.inflight.is_empty(), "inflight 应复位（不再永占）");
        assert!(
            app.pool.processes.iter().all(|(id, _)| id != ext_id),
            "滞留客户端不得回 warm 集（否则永远答复滞留不可用）"
        );
        let s = app.pool.sources.iter().find(|s| s.id == ext_id).unwrap();
        assert!(
            s.status.is_failed(),
            "扩展应呈 Failed（Retry 可重试），实际 {:?}",
            s.status
        );
    }
}
