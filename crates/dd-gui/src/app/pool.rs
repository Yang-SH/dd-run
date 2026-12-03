//! warm 进程池：LRU 保活、进程取还、桩回落与复热标记。

use crate::aggregator::SourceStatus;
use crate::app::PaletteApp;
use crate::ext_client::ExtClient;
use dd_host::manifest::LoadedExtension;
use dd_protocol::messages::{GetItemsResult, InvokeParams};
use dd_protocol::model::CommandResult;
use std::thread;
use std::time::Duration;

// M3 LRU 保活容量（设计文档 §6.3"最近 N 个"；超出则 close+释放、命令回落 stub，A7）。
// N4（2026-10-03）起容量可配置（`Settings.warm_capacity`，1–16，默认
// `crate::settings::WARM_CAPACITY_DEFAULT` = 原 8 编译期常量——M1–M4 内存
// 基线在该默认下维持有效），实际容量在 `PaletteApp::new` 读配置构造。
/// warm 进程**空闲超时回收**阈值（C 批次性能打磨，2026-09-10）。
///
/// 动机：预热容量默认 8 大于扩展总数（内置 5 + 官方 sidecar 1 = 6）→
/// **LRU 永不触发驱逐**，保活集行为上"只增不减"（稳态常驻全部扩展）。空闲超过
/// 本阈值即按既有驱逐路径释放（close + 回落 stub），下次使用走桩复热。
pub(crate) const WARM_IDLE_TTL: Duration = Duration::from_secs(120);

/// 隐藏期驱动空闲回收巡检的请求重绘间隔（egui 隐藏窗口默认不产帧；保活集清空后
/// 自动停止请求，恢复静默——见 `app::PaletteApp::logic`）。
pub(crate) const WARM_IDLE_HIDDEN_TICK: Duration = Duration::from_secs(15);

impl PaletteApp {
    /// 按清单 id 找已扫描扩展（复热 spawn 用）。
    pub(crate) fn find_ext(&self, ext_id: &str) -> Option<&LoadedExtension> {
        self.pool.exts.iter().find(|e| e.manifest.id == ext_id)
    }
}

impl PaletteApp {
    /// 客户端归还入口（M3）：写回 warm 集 + LRU 触达；超容驱逐最久未用者（A7）。
    /// R-04：in-process 调用**超时滞留**的客户端（扩展对象随工作线程未归还）
    /// 拒绝归回——本会话标记 Failed（扩展卡错误行 + Retry，重试经重聚合重建
    /// 全新客户端），避免 warm 集里存着永远答复「滞留不可用」的空壳。
    pub(crate) fn store_warm_process(&mut self, ext_id: String, proc: ExtClient) {
        if proc.is_in_process_hung() {
            log::warn!(
                "[dd-gui] 扩展 {ext_id} in-process 调用超时滞留 → 本会话标记 Failed（不回 warm 集）"
            );
            self.mark_source_failed(&ext_id, "in-process 调用超时，扩展滞留未归还".to_string());
            return;
        }
        self.pool.processes.push((ext_id.clone(), proc));
        if let Some(victim) = self.pool.lru.access(&ext_id) {
            if victim != ext_id {
                self.evict_warm(&victim);
            }
        }
    }

    /// LRU 驱逐（A7）：close + 终止进程、从保活集移除、源状态回落 stub。
    /// 优雅 close 走后台线程（≤1s+1s 超时），避免卡 UI；失败强杀由 Drop 兜底。
    pub(crate) fn evict_warm(&mut self, victim: &str) {
        if let Some(idx) = self.pool.processes.iter().position(|(id, _)| id == victim) {
            let (_, proc) = self.pool.processes.remove(idx);
            thread::spawn(move || {
                let _ = proc.close();
            });
            log::warn!("[dd-gui] LRU 驱逐：{victim}（warm 超容量，close+释放，命令回落 stub）");
        }
        self.pool.lru.remove(victim);
        if let Some(s) = self.pool.sources.iter_mut().find(|s| s.id == victim) {
            if !s.status.is_failed() {
                let n = match &s.status {
                    SourceStatus::Warm { commands } | SourceStatus::Stub { commands } => *commands,
                    SourceStatus::Failed { .. } => 0,
                };
                s.status = SourceStatus::Stub { commands: n };
            }
        }
        // 文件搜索进程被驱逐：根页已显示的文件行 pid 失效，立即清空分组。
        self.inline_source_removed(victim);
    }

    /// A8：进程已退出（崩溃或正常退出）时把该扩展从保活集移除、LRU 清出、源状态回落 stub。
    /// 进程对象本身由调用方 drop（此处仅清理宿主侧簿记，供下次点击走复热 spawn）。
    pub(crate) fn drop_source_to_stub(&mut self, ext_id: &str) {
        self.pool.processes.retain(|(pid, _)| pid != ext_id);
        self.pool.lru.remove(ext_id);
        if let Some(s) = self.pool.sources.iter_mut().find(|s| s.id == ext_id) {
            if !s.status.is_failed() {
                let n = match &s.status {
                    SourceStatus::Warm { commands } | SourceStatus::Stub { commands } => *commands,
                    SourceStatus::Failed { .. } => 0,
                };
                s.status = SourceStatus::Stub { commands: n };
            }
        }
        // 文件搜索进程退出/崩溃：根页文件行 pid 失效，立即清空分组。
        self.inline_source_removed(ext_id);
    }

    /// 源状态转 warm（桩复热成功 / cold start warm 时调用；Failed→Warm 同理恢复）。
    pub(crate) fn mark_source_warm(&mut self, ext_id: &str) {
        if let Some(s) = self.pool.sources.iter_mut().find(|s| s.id == ext_id) {
            if s.status.is_stub() || s.status.is_failed() {
                let n = match &s.status {
                    SourceStatus::Warm { commands } | SourceStatus::Stub { commands } => *commands,
                    SourceStatus::Failed { .. } => 0,
                };
                s.status = SourceStatus::Warm { commands: n };
            }
        }
        // M4/§11：warm = 成功恢复 → 清零连续崩溃计数（解除熔断）
        self.reset_crash(ext_id);
    }

    /// R-04：源状态标 Failed（in-process 调用超时滞留）——扩展卡错误行可见，
    /// Retry 按钮可重试（重聚合 → `open()` 重建全新客户端）。仅当当前非 Failed
    /// 时覆写（保留聚合期更早的失败原因）。
    pub(crate) fn mark_source_failed(&mut self, ext_id: &str, error: String) {
        if let Some(s) = self.pool.sources.iter_mut().find(|s| s.id == ext_id) {
            if !s.status.is_failed() {
                s.status = SourceStatus::Failed { error };
            }
        }
    }
}

/// 在给定客户端上执行一次 `invoke`（协议 §6.5），返回 `CommandResult` 本体。
///
/// 委托 [`ExtClient::invoke`]（内置 in-process / 子进程同语义）。`call` 已解开
/// JSON-RPC 信封，内层 `result` 即 §8.3 `CommandResult` 本体——不能按
/// `InvokeResult` 再包一层（M2 修复记录）。
pub(crate) fn invoke_on(
    proc: &mut ExtClient,
    params: &InvokeParams,
) -> Result<CommandResult, String> {
    proc.invoke(params).map_err(|e| e.to_string())
}

/// 在给定客户端上全量拉取一页（协议 §6.3 `get_items`）。
pub(crate) fn get_items_on(
    proc: &mut ExtClient,
    page_id: &str,
    search: Option<String>,
) -> Result<GetItemsResult, String> {
    proc.get_items(page_id, search).map_err(|e| e.to_string())
}

// ── 加固③：池约束回归（2026-11-22）──────────────────────────────────────────
#[cfg(test)]
mod b3_tests {
    use crate::test_support::{dying_client, make_app};

    /// 固化「单归还单驱逐」约束（方案附录 C.3 LRU 级联驱逐观察项的机制防线，
    /// 分析 v1.1 §3.2-B1 建议）：容量 2 + 4 扩展逐次归还 → 集合大小恒 ≤ 容量
    ///（满容后每次归还恰好挤出一个）且刚归还者必在池内（victim ≠ ext_id）。
    /// 夹具 = 已退出子进程客户端（驱逐 close 对已退出进程无害，机制同径）。
    #[test]
    fn b3_store_warm_process_single_eviction_per_return() {
        let mut app = make_app();
        app.pool.lru.set_capacity(2);
        for i in 0..4 {
            let id = format!("ext{i}");
            app.store_warm_process(id.clone(), dying_client(&id));
            assert!(
                app.pool.processes.len() <= 2,
                "归还 ext{i} 后池大小 {} 超容（级联驱逐回归）",
                app.pool.processes.len()
            );
            assert!(
                app.pool.processes.iter().any(|(x, _)| *x == id),
                "刚归还的 {id} 被驱逐（victim == ext_id 回归）"
            );
        }
    }
}
