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
        // 2026-12-26：键由稳定身份判定（应用标题 / 文件完整路径 / 通用键；窗口
        // 切换器、最近文件、内联提示行等无稳定身份条目跳过记录）。
        self.record_usage_for_item(&item);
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
        // 测试不落盘（与 usage.rs 的 record_usage_for_item 同口径）：`make_app`
        // 夹具无路径注入，save_history 写的是真实 `%APPDATA%\dd-run\history.json`。
        #[cfg(not(test))]
        crate::query_history::save_history(&self.view.search_history);
    }

    /// 清空搜索历史（内存表 + history.json + 回填游标失效；「写设置即生效」
    /// 口径——设置页开关关闭与「清空历史」按钮共用本路径）。
    pub(crate) fn clear_query_history(&mut self) {
        self.view.search_history.clear();
        self.view.history_nav = None;
        // 同 [`Self::record_query_history`]：测试不删真实 history.json。
        #[cfg(not(test))]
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
mod tests;
