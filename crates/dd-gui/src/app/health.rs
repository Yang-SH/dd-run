//! 崩溃保护：健康巡检、崩溃计数、熔断（协议 §11）。

use crate::aggregator::SourceStatus;
use crate::app::pool::WARM_IDLE_TTL;
use crate::app::PaletteApp;
use crate::robustness::CrashGuard;
use crate::robustness::MAX_CONSECUTIVE_CRASHES;

impl PaletteApp {
    /// 崩溃检测 + 连续崩溃保护（M4/协议 §11，A8）：
    /// 每帧检查保活集，已退出进程按退出码区分——**非 0 退出码 = 崩溃**，
    /// 记录到 [`Self::crash_guards`]（连续 N 次 → 熔断"暂时不可用"）；
    /// **0 退出码 = 正常退出**（如扩展自行 close），仅回落 stub 不计数。
    /// 两种情形都：从保活集移除、LRU 清出、源状态回落（下次点击复热 spawn）。
    pub(crate) fn refresh_health(&mut self) {
        if self.pool.processes.is_empty() {
            return;
        }
        // 诊断摘要必须在**进程被 drop 之前**取出（stderr 随进程对象一起消失）：
        // 退出码 + stderr 末行。2026-09-10 真机反馈驱动——此前这里只打「已退出」，
        // 扩展写在 stderr 的根因（如 `'python' 不是内部或外部命令`）被直接丢掉。
        let exited: Vec<(String, bool, Option<String>)> = self
            .pool
            .processes
            .iter_mut()
            .filter_map(|(id, p)| {
                // §11：非 0 退出码 = 崩溃；0 = 正常退出
                p.exit_status().map(|st| {
                    let detail = p.failure_detail();
                    (id.clone(), !st.success(), detail)
                })
            })
            .collect();
        for (id, crashed, detail) in exited {
            log::debug!(
                "[dd-gui] 扩展进程已退出：{id}（{}，移除保活，点击命令将重新拉起）{}",
                if crashed {
                    "崩溃/非 0 退出码"
                } else {
                    "正常退出"
                },
                detail
                    .as_deref()
                    .map(|d| format!("；诊断：{d}"))
                    .unwrap_or_default()
            );
            self.drop_source_to_stub(&id);
            if crashed {
                self.record_crash(&id, detail.as_deref());
            }
        }
        // C 批次：warm 空闲超时回收（独立于崩溃巡检——进程仍存活但长期未使用）
        self.warm_idle_reclaim();
    }

    /// C 批次（性能打磨）：warm 进程**空闲超时回收**。
    ///
    /// 背景：预热容量（默认 8，N4 起可配置 1–16）> 扩展总数(7) → LRU **永不触发驱逐**，保活集
    /// 行为上"只增不减"（稳态常驻全部扩展，私有工作集约 13MB）。本方法把空闲超
    /// [`WARM_IDLE_TTL`] 的保活进程按**既有驱逐路径**释放（[`Self::evict_warm`]：
    /// `close` + 回落 stub），下次点击走桩复热（含 L5 修复后的兜底模板直执行）。
    ///
    /// 守卫：① 仅**面板隐藏**时回收——用户正在看列表时不回收，避免"看着就变慢"；
    /// ② 进程已被 take（in-flight 请求在途）的扩展跳过，等结果归还后再判。
    pub(crate) fn warm_idle_reclaim(&mut self) {
        if self.window.visible || self.pool.processes.is_empty() {
            return;
        }
        let mut evicted = false;
        for id in self.pool.lru.idle_victims(WARM_IDLE_TTL) {
            if !self.pool.processes.iter().any(|(pid, _)| pid == &id) {
                continue; // 在途请求（进程已 take 出保活集）：等归还后再判
            }
            // 2026-12-25：in-process 内置（Windows 含文件搜索）无子进程内存可回收；
            // 空闲驱逐还会回落 stub 并触发 `inline_source_removed` 清空根页文件行，
            // 白白打断已预热的索引与内联客户端——空闲回收只针对子进程扩展。
            if self
                .pool
                .processes
                .iter()
                .any(|(pid, p)| pid == &id && p.is_in_process())
            {
                continue;
            }
            let idle = self
                .pool
                .lru
                .last_access(&id)
                .map(|t| t.elapsed().as_secs())
                .unwrap_or(0);
            log::debug!(
                "[dd-gui] warm 空闲回收：{id}（空闲 {idle}s ≥ {}s，close+释放，回落 stub）",
                WARM_IDLE_TTL.as_secs()
            );
            self.evict_warm(&id);
            evicted = true;
        }
        // 内存优化 M1（docs/memory-optimization-plan.md §3）：驱逐后同步修剪
        // 工作集——本 tick 由 request_repaint_after 驱动，无额外唤醒源。
        if evicted {
            crate::platform::trim_working_set();
        }
    }

    /// M4/§11：记录一次崩溃，连续 [`MAX_CONSECUTIVE_CRASHES`] 次 → 熔断（暂时不可用）。
    ///
    /// `detail` = 该次崩溃的**诊断摘要**（[`dd_host::process::ExtensionProcess::failure_detail`]：
    /// 退出码 + stderr 末行）。熔断时并入 Failed 原因与日志——设置页扩展卡片会直接
    /// 展示它，用户无需再去翻日志（2026-09-10 真机反馈）。
    pub(crate) fn record_crash(&mut self, ext_id: &str, detail: Option<&str>) {
        let lang = self.view.lang_effective; // 预捕获：sources.iter_mut() 借用期内不能调 self.tr
        let guard = self
            .pool
            .crash_guards
            .entry(ext_id.to_string())
            .or_insert_with(|| CrashGuard::new(ext_id));
        if guard.is_tripped() {
            return;
        }
        let just_tripped = guard.record_crash();
        let n = guard.consecutive();
        if just_tripped {
            let mut error = crate::text::t(lang, "toast.ext_unavailable_crash")
                .replace("{id}", ext_id)
                .replace("{n}", &n.to_string());
            if let Some(d) = detail {
                error.push_str(&format!("（诊断：{d}）"));
            }
            log::debug!(
                "[dd-gui] 扩展 {ext_id} 连续崩溃 {n} 次 ≥ {MAX_CONSECUTIVE_CRASHES}，标记暂时不可用（设置→扩展管理可手动重试）；诊断：{}",
                detail.unwrap_or("无")
            );
            self.show_error_toast(
                self.tr("toast.ext_unavailable_crash")
                    .replace("{id}", ext_id)
                    .replace("{n}", &n.to_string()),
            );
            if let Some(s) = self.pool.sources.iter_mut().find(|s| s.id == ext_id) {
                s.status = SourceStatus::Failed { error };
            }
        } else {
            log::debug!(
                "[dd-gui] 扩展 {ext_id} 连续崩溃 {n}/{MAX_CONSECUTIVE_CRASHES} 次；诊断：{}",
                detail.unwrap_or("无")
            );
        }
    }

    /// M4/§11：扩展成功恢复（warm/复热成功）→ 清零连续崩溃计数、解除熔断。
    pub(crate) fn reset_crash(&mut self, ext_id: &str) {
        if let Some(g) = self.pool.crash_guards.get_mut(ext_id) {
            if g.is_tripped() || g.consecutive() > 0 {
                log::warn!("[dd-gui] 扩展 {ext_id} 恢复成功，清零连续崩溃计数");
            }
            g.reset();
        }
    }

    /// M4/§11：该扩展是否处于熔断（暂时不可用）态。
    pub(crate) fn is_crash_tripped(&self, ext_id: &str) -> bool {
        self.pool
            .crash_guards
            .get(ext_id)
            .map(|g| g.is_tripped())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
