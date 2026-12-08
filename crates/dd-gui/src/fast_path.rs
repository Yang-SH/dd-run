//! 热键线程快速路径（docs/cloak-launcher-2026-12-07.md §4.1 / §6.2 / D3–D7）。
//!
//! 职责边界（§3.2）：热键线程**只做「隐藏 → 显示」的即时呈现**——定位、
//! cloak off、抢前台；复位业务状态、改页面栈、发 `Visible` 一律不在这里。
//!
//! 唯一真相仍是 `panel_open`（D1）：显示方向用 CAS `false→true` 抢跑，
//! 隐藏方向由 UI 线程普通写。CAS 失败（已打开）就回发 `Toggle`，交给 UI
//! 线程执行隐藏——两条方向各有单一写者。
//!
//! 准入四条（D3，缺一不可，宁慢不脏）：
//! 1. `ready_tick != 0`（缓冲里有已验证的就绪帧）；
//! 2. 目标物理尺寸 == `ready_size`（不出现 DWM 拉伸旧内容）；
//! 3. 就绪帧 epoch 未过期（主题/密度/DPI/材质未变）；
//! 4. `DwmSetWindowAttribute(DWMWA_CLOAK, off)` 成功。
//!
//! 读写的原子量全部是「UI 线程写、热键线程读」的单向流；`prev_foreground`
//! 反过来（热键线程写、UI 线程读），用于 `hide()` 归还前台。

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

/// 就绪帧外观代号（D6）。仓库没有现成的主题版本号，这里造一个专用计数器：
/// UI 线程在「外观指纹」变化时递增，同时作废就绪帧。
static READY_EPOCH: AtomicU64 = AtomicU64::new(1);

/// 跨线程定位的确认预算（毫秒）：`SetWindowPos(SWP_ASYNCWINDOWPOS)` 只是排队，
/// 必须确认落地后再 cloak off（否则面板会在旧位置闪一下）。
///
/// 只有 Windows 的 `reveal_now` 用得到；非 Windows 侧快速路径整体短路，
/// 常量随之无人引用（`clippy -D warnings` 会当 `dead_code` 报错）。
#[cfg_attr(not(windows), allow(dead_code))]
const PLACE_BUDGET_MS: u32 = 3;

/// 当前外观代号。
pub fn ready_epoch() -> u64 {
    READY_EPOCH.load(Ordering::Acquire)
}

/// 递增外观代号（返回新值）。调用方负责同时作废/重画就绪帧。
pub fn bump_ready_epoch() -> u64 {
    let next = READY_EPOCH.fetch_add(1, Ordering::AcqRel) + 1;
    if next == 0 {
        // 溢出（天文数字）：回到 1 并接受一次额外的 fallback
        READY_EPOCH.store(1, Ordering::Release);
        return 1;
    }
    next
}

/// (w, h) → u64；0 保留为「无快照/无就绪帧」。
pub fn pack_size(w: u32, h: u32) -> u64 {
    ((w as u64) << 32) | h as u64
}

/// u64 → (w, h)；0 或任一维为 0 时返回 `None`（视为无效）。
pub fn unpack_size(packed: u64) -> Option<(u32, u32)> {
    let w = (packed >> 32) as u32;
    let h = packed as u32;
    (w > 0 && h > 0).then_some((w, h))
}

/// UI 线程 ↔ 热键线程共享的快速路径上下文。
#[derive(Debug)]
pub struct FastCtx {
    /// 面板窗口 HWND（首帧捕获后写入；0 = 尚未就绪）。
    pub hwnd: AtomicIsize,
    /// 复用 `panel_open`（D1：不新增第二个可见性真相）。
    pub panel_open: Arc<AtomicBool>,
    /// 下一次唤起的目标**逻辑**尺寸（`pack_size`；UI 线程写）。
    pub size_snapshot: AtomicU64,
    /// 就绪帧序号，0 = 无有效就绪帧（UI 线程写）。
    pub ready_tick: AtomicU64,
    /// 就绪帧**物理**尺寸（`pack_size`；UI 线程写）。
    pub ready_size: AtomicU64,
    /// 就绪帧绘制时的 `pixels_per_point`（f32 bits；UI 线程写，0 = 未登记）。
    ///
    /// 定位的 DPI 由光标所在屏决定；只有「取不到屏 DPI」时才回落到这里。
    /// 历史实现在该回落位写死 `1.0`，会把 150% / 200% 屏上的面板按 100%
    /// 布局放（框偏小、位置偏），与 UI 线程 `ctx.pixels_per_point()` 口径不一致。
    pub ready_ppp: AtomicU32,
    /// 就绪帧绘制时的外观代号（UI 线程写）。
    pub ready_epoch: AtomicU64,
    /// DWM cloak 是否可用（首帧探测；false 时快速路径整体禁用 → 旧 Visible 路径）。
    pub cloak_ok: AtomicBool,
    /// 本次揭示前的系统前台窗口（热键线程写、UI 线程取走；0 = 无）。
    pub prev_foreground: AtomicIsize,
    /// 诊断计数：快速路径命中 / 拒绝 / 抢前台失败。
    pub fast_hits: AtomicU64,
    pub fast_fallbacks: AtomicU64,
    pub activate_failures: AtomicU64,
}

impl FastCtx {
    pub fn new(panel_open: Arc<AtomicBool>) -> Arc<Self> {
        Arc::new(Self {
            hwnd: AtomicIsize::new(0),
            panel_open,
            size_snapshot: AtomicU64::new(0),
            ready_tick: AtomicU64::new(0),
            ready_size: AtomicU64::new(0),
            ready_ppp: AtomicU32::new(0),
            ready_epoch: AtomicU64::new(0),
            cloak_ok: AtomicBool::new(false),
            prev_foreground: AtomicIsize::new(0),
            fast_hits: AtomicU64::new(0),
            fast_fallbacks: AtomicU64::new(0),
            activate_failures: AtomicU64::new(0),
        })
    }

    /// 首帧：写入 HWND 与 cloak 探测结果。
    pub fn publish_window(&self, hwnd: isize, cloak_ok: bool) {
        self.hwnd.store(hwnd, Ordering::Release);
        self.cloak_ok.store(cloak_ok, Ordering::Release);
    }

    /// 登记「下一次唤起的目标逻辑尺寸」（show / hide / prime / 设置页尺寸切换）。
    pub fn publish_size_snapshot(&self, logical: (f32, f32)) {
        let w = logical.0.round().max(1.0) as u32;
        let h = logical.1.round().max(1.0) as u32;
        self.size_snapshot.store(pack_size(w, h), Ordering::Release);
    }

    /// 登记就绪帧（隐藏期每次绘制后调用）：先写尺寸/像素比/代号，最后才抬 tick——
    /// 热键线程以 tick 为闸门，读到非 0 时尺寸/代号必然已就绪（Release/Acquire）。
    pub fn publish_ready(&self, size_px: (u32, u32), epoch: u64, ppp: f32) {
        self.ready_size.store(
            pack_size(size_px.0.max(1), size_px.1.max(1)),
            Ordering::Release,
        );
        // 非有限 / 非正值不登记（留给读取侧按物理/逻辑尺寸比推导）。
        if ppp.is_finite() && ppp > 0.0 {
            self.ready_ppp.store(ppp.to_bits(), Ordering::Release);
        }
        self.ready_epoch.store(epoch, Ordering::Release);
        let tick = self.ready_tick.fetch_add(1, Ordering::AcqRel) + 1;
        if tick == 0 {
            self.ready_tick.store(1, Ordering::Release);
        }
    }

    /// 作废就绪帧（隐藏收尾前、外观变化、最小化/表面丢失时）。
    pub fn invalidate_ready(&self) {
        self.ready_tick.store(0, Ordering::Release);
    }

    pub fn has_ready(&self) -> bool {
        self.ready_tick.load(Ordering::Acquire) != 0
    }

    /// 就绪帧登记时的 `pixels_per_point`（未登记 / 非法值 → `None`）。
    pub fn ready_ppp(&self) -> Option<f32> {
        let bits = self.ready_ppp.load(Ordering::Acquire);
        if bits == 0 {
            return None;
        }
        let ppp = f32::from_bits(bits);
        (ppp.is_finite() && ppp > 0.0).then_some(ppp)
    }

    /// 取走「揭示前的前台窗口」（`hide()` 归还焦点用）。
    pub fn take_prev_foreground(&self) -> Option<isize> {
        match self.prev_foreground.swap(0, Ordering::AcqRel) {
            0 => None,
            hwnd => Some(hwnd),
        }
    }

    /// 热键线程入口：尝试「隐藏 → 显示」快速呈现。
    ///
    /// 返回 `true` = 已 cloak off 并定位（UI 线程只需状态复位）；
    /// `false` = 未呈现，调用方回发 `Toggle` 走原路径（此时 `panel_open`
    /// 已回滚为 false，`show()` 会自行 set true）。
    pub fn try_reveal(&self) -> bool {
        // 显示方向唯一赢家（D1/§6.4）：CAS 失败说明面板已开 → 隐藏方向。
        if self
            .panel_open
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        if self.reveal_now() {
            self.fast_hits.fetch_add(1, Ordering::Relaxed);
            true
        } else {
            // 回滚：把「已打开」的假状态还回去，让 Toggle→show() 正常接管。
            self.panel_open.store(false, Ordering::Release);
            self.fast_fallbacks.fetch_add(1, Ordering::Relaxed);
            false
        }
    }

    #[cfg(windows)]
    fn reveal_now(&self) -> bool {
        let t0 = std::time::Instant::now();
        // 准入 0：窗口已就绪且 cloak 可用
        let hwnd = self.hwnd.load(Ordering::Acquire);
        if hwnd == 0 || !self.cloak_ok.load(Ordering::Acquire) {
            return false;
        }
        // 系统最小化（Win+D / 显示桌面）：cloak off 也看不到内容，且
        // `SW_RESTORE` 会激活窗口——交回 UI 线程的 `show()` 统一恢复（§7 #21）。
        if crate::platform::is_window_iconic(hwnd) {
            log::debug!("[dd-gui] 快速路径跳过：窗口处于系统最小化，交 show() 恢复");
            return false;
        }
        // 准入 1：就绪帧存在
        if self.ready_tick.load(Ordering::Acquire) == 0 {
            return false;
        }
        // 准入 3：外观代号未过期（先读 epoch 再读尺寸，顺序与 publish 相反）
        let epoch = self.ready_epoch.load(Ordering::Acquire);
        if epoch == 0 || epoch != ready_epoch() {
            return false;
        }
        let Some(logical) = unpack_size(self.size_snapshot.load(Ordering::Acquire)) else {
            return false;
        };
        let Some(ready) = unpack_size(self.ready_size.load(Ordering::Acquire)) else {
            return false;
        };
        // 定位：以热键到达时的光标屏为准（与 UI 线程同一纯函数，D5）。
        let Some(cursor) = crate::platform::cursor_point() else {
            return false;
        };
        // 回落 DPI 用就绪帧登记时公布的 `pixels_per_point`：取不到屏 DPI 时
        // 也能按真实缩放折算，不再写死 1.0（否则 150% 屏上面板会按 100% 布局）。
        let fallback_ppp = self.ready_ppp().unwrap_or_else(|| {
            // 未公布时按「物理就绪尺寸 / 逻辑目标尺寸」推导；两者都有效才有意义。
            let derived = ready.0 as f32 / logical.0 as f32;
            if derived.is_finite() && derived > 0.0 {
                derived.clamp(0.5, 4.0)
            } else {
                1.0
            }
        });
        let Some(rect) = crate::platform::target_rect(
            cursor,
            (logical.0 as f32, logical.1 as f32),
            fallback_ppp,
        ) else {
            return false;
        };
        let target_px = ((rect.2 - rect.0) as u32, (rect.3 - rect.1) as u32);

        // 准入 2：尺寸必须一致，否则 DWM 会把旧内容拉伸一帧
        if target_px != ready {
            // 尺寸不符：仍然把窗口搬到目标位置（保持隐形），
            // 交 fallback 闸门画满再揭开（§4.4）。
            crate::platform::place_window(hwnd, rect);
            let _ = crate::platform::set_window_cloaked(hwnd, true);
            log::debug!(
                "[dd-gui] 快速路径拒绝：尺寸不符（目标 {}x{} ≠ 就绪 {}x{}）→ fallback",
                target_px.0,
                target_px.1,
                ready.0,
                ready.1
            );
            return false;
        }

        // 记住揭示前的前台窗口（激活之后就不再是它了）。放在所有准入之后、
        // cloak off 之前：被拒绝的尝试不能留下过期值。
        let prev = crate::platform::foreground_window().unwrap_or(0);
        self.prev_foreground.store(prev, Ordering::Release);

        // 定位 + 确认落地（异步 SetWindowPos 可能还在排队，见 place_window_verified）。
        // 落地前绝不 cloak off：否则用户会先看到面板在上一次的位置/尺寸上跳一下。
        if !crate::platform::place_window_verified(hwnd, rect, PLACE_BUDGET_MS) {
            let _ = crate::platform::set_window_cloaked(hwnd, true);
            return false;
        }
        let t_place = t0.elapsed();
        // 准入 4：cloak 调用失败 → 保持隐形并回滚（宁慢不脏）
        if !crate::platform::set_window_cloaked(hwnd, false) {
            let _ = crate::platform::set_window_cloaked(hwnd, true);
            log::warn!("[dd-gui] 快速路径拒绝：DWMWA_CLOAK(off) 失败 → fallback");
            return false;
        }
        let t_cloak = t0.elapsed();
        // 焦点必须在 cloak off 之后（D7：cloaked 窗口无法被激活）
        if !crate::platform::activate_window(hwnd) {
            self.activate_failures.fetch_add(1, Ordering::Relaxed);
            log::warn!("[dd-gui] 快速路径：cloak 已揭开但抢前台失败（UI 线程 Focus 补偿）");
        }
        log::debug!(
            "[dd-gui] 快速路径命中：{}x{} @ ({},{}) epoch={epoch} 耗时={}µs（定位 {}µs / 揭开 {}µs / 抢前台 {}µs）",
            target_px.0,
            target_px.1,
            rect.0,
            rect.1,
            t0.elapsed().as_micros(),
            t_place.as_micros(),
            (t_cloak - t_place).as_micros(),
            (t0.elapsed() - t_cloak).as_micros()
        );
        true
    }

    #[cfg(not(windows))]
    fn reveal_now(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> (Arc<FastCtx>, Arc<AtomicBool>) {
        let open = Arc::new(AtomicBool::new(false));
        (FastCtx::new(Arc::clone(&open)), open)
    }

    #[test]
    fn size_pack_roundtrip_and_zero_is_invalid() {
        assert_eq!(unpack_size(pack_size(650, 532)), Some((650, 532)));
        assert_eq!(unpack_size(0), None);
        assert_eq!(unpack_size(pack_size(0, 532)), None);
        assert_eq!(unpack_size(pack_size(650, 0)), None);
    }

    /// D3 第一条：没有就绪帧 → 快速路径必须拒绝，并把 panel_open 回滚。
    #[cfg(windows)]
    #[test]
    fn fast_path_requires_ready_frame() {
        let (fast, open) = ctx();
        assert!(!fast.try_reveal());
        assert!(!open.load(Ordering::Relaxed), "拒绝后必须回滚 panel_open");
        assert_eq!(fast.fast_fallbacks.load(Ordering::Relaxed), 1);
    }

    /// D3 第三条：外观代号变化 → 拒绝。
    #[cfg(windows)]
    #[test]
    fn fast_path_rejects_stale_epoch() {
        let (fast, open) = ctx();
        fast.publish_window(1, true);
        fast.publish_size_snapshot((650.0, 532.0));
        fast.publish_ready((650, 532), ready_epoch(), 1.0);
        bump_ready_epoch(); // 主题/密度变了
        assert!(!fast.try_reveal());
        assert!(!open.load(Ordering::Relaxed));
    }

    /// D1：面板已打开时 CAS 失败 → 不抢显示方向（返回 false 让调用方发 Toggle）。
    #[test]
    fn cas_rejects_when_already_open_and_keeps_state() {
        let (fast, open) = ctx();
        open.store(true, Ordering::Relaxed);
        assert!(!fast.try_reveal());
        assert!(open.load(Ordering::Relaxed), "已打开状态不得被回滚");
        assert_eq!(fast.fast_fallbacks.load(Ordering::Relaxed), 0);
    }

    /// 就绪帧发布/作废的基本不变量。
    #[test]
    fn publish_and_invalidate_ready_tick() {
        let (fast, _open) = ctx();
        assert!(!fast.has_ready());
        fast.publish_ready((650, 532), ready_epoch(), 1.0);
        assert!(fast.has_ready());
        assert_eq!(
            unpack_size(fast.ready_size.load(Ordering::Relaxed)),
            Some((650, 532))
        );
        fast.invalidate_ready();
        assert!(!fast.has_ready());
    }

    /// 像素比随就绪帧公布：定位的回落 DPI 不再是写死的 1.0。
    #[test]
    fn ready_ppp_is_published_with_ready_frame() {
        let (fast, _open) = ctx();
        assert_eq!(fast.ready_ppp(), None, "未登记时就绪帧像素比未知");
        fast.publish_ready((1300, 1064), ready_epoch(), 2.0);
        assert_eq!(fast.ready_ppp(), Some(2.0));
        // 非法值不覆盖已登记值（读取侧继续用上一次的有效值）。
        fast.publish_ready((1300, 1064), ready_epoch(), 0.0);
        assert_eq!(fast.ready_ppp(), Some(2.0));
        fast.publish_ready((1300, 1064), ready_epoch(), f32::NAN);
        assert_eq!(fast.ready_ppp(), Some(2.0));
    }

    #[test]
    fn prev_foreground_take_is_one_shot() {
        let (fast, _open) = ctx();
        assert_eq!(fast.take_prev_foreground(), None);
        fast.prev_foreground.store(0x1234, Ordering::Relaxed);
        assert_eq!(fast.take_prev_foreground(), Some(0x1234));
        assert_eq!(fast.take_prev_foreground(), None);
    }
}
