//! 窗口生命周期：显示/隐藏/失焦、热键与托盘事件轮询。

use crate::app::PaletteApp;
use crate::app::{
    panel_min_size, root_panel_size, settings_panel_size, size_memory_write, PANEL_MIN_H,
    PANEL_MIN_W,
};
use crate::hotkey::HotkeyEvent;
use crate::tray::TrayEvent;
use eframe::egui;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// 用户主动唤起（非扩展 `Hide` 保留态）且当前没有聚合在途时，后台刷新数据。
fn should_refresh_on_show(reset_on_show: bool, aggregating: bool) -> bool {
    reset_on_show && !aggregating
}

impl PaletteApp {
    // ── 窗口可见性 ───────────────────────────────────────────

    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        log::debug!("[dd-gui] show()：可见 + 状态复位 + 定位（cloak 由 fallback 闸门控制）");
        // 隐藏期零唤醒意味着「Win+D / 最小化」可能直到本次唤起才被发现：
        // 最小化窗口不产帧、egui 也不会应用位置/尺寸命令。必须**先**恢复
        // （cloak 仍为 on，用户看不到），否则下面的闸门永远等不到绘制帧。
        if let Some(hwnd) = self.window.hwnd {
            if crate::platform::is_window_iconic(hwnd) {
                log::warn!("[dd-gui] show()：窗口处于系统最小化（隐藏期 Win+D）→ 先恢复再呈现");
                if !crate::platform::restore_iconic_window(hwnd) {
                    log::warn!("[dd-gui] show()：SW_SHOWNOACTIVATE 恢复最小化窗口失败");
                }
                self.window.ready_frame = None;
            }
        }
        self.window.visible = true;
        self.window.paint_hide_frame = false; // 显示时清掉可能残留的隐藏帧标记
        self.window.ready_dirty = false; // 即将呈现真实内容，就绪帧交棒给真实帧
        self.window.ever_focused = false;
        self.window.want_focus = true;
        // 常驻窗口 + cloak 不改变键盘焦点（方案 §4.2 的隐含前提）：记录唤起
        // 前的系统前台窗口，`hide()` 时归还，否则用户按 Esc 后输入会落进
        // 已经隐形的面板。只在本次唤起记录一次。
        if self.window.foreground_before_show.is_none() {
            self.window.foreground_before_show = crate::platform::foreground_window();
        }
        // 复位语义（协议 §8.3 Hide/Dismiss 区分）：
        // - 用户主动隐藏（Esc/热键/失焦）→ 复位（M1 §4 清单第 10 项）；
        // - 扩展 `Hide` → 保留状态不复位（再次唤起仍在当前页/查询）；
        // - 扩展 `Dismiss` → 已在 dismiss() 清空，复位为空操作。
        //
        // v0.4 cloak 常驻（方案 D4）：复位的外观部分已**前置到 hide() 末尾**
        // 画进就绪帧，这里的调用只是幂等确认（快速路径揭开时缓冲里已是干净
        // 首页，不能再等到 show 才复位，否则会看到上一次查询结果跳变）。
        if self.window.reset_on_show {
            self.apply_ready_appearance();
        } else {
            // 保留态（扩展 `Hide`）：清掉可能残留的预约（例如上次 show 后
            // 列表尚未绘制就被隐藏），避免保留态被误强制回顶。
            self.window.scroll_reset_instant = false;
        }
        // 根页内联文件分组：重新显示一律清空并重置调度（保留查询的扩展 Hide
        // 场景也一样）——文件行引用扩展进程内 pid，重开后面板必须先重新查询，
        // 避免在重新查询在途时对旧文件行执行 Enter/右键。
        self.pool.inline_files.on_show();
        self.view.stack.root_mut().list.clear_inline_items();
        // 延迟页请求不在此清除：复位路径会因当前页不再是目标页而由
        // `try_dispatch_deferred_page` 丢弃；扩展 `Hide` 保留页面时仍需补发。
        // 每次用户主动唤起都在后台刷新根页数据：不阻塞首帧，旧列表保留到新
        // 结果到达；扩展 `Hide` 保留态（reset_on_show=false）不刷新。
        if should_refresh_on_show(self.window.reset_on_show, self.pool.aggregating) {
            dd_ext::builtins::apps::request_reenumeration();
            self.pool.recent_cache = None;
            self.restart_aggregation();
        }
        // 每次唤起都在**光标所在屏居中**（grill 决策 A1；PowerToys Run 行为）。
        // 不能复用 egui `center_on_screen`：它按窗口**当前所在 monitor** 居中，
        // 而启动期窗口被放到屏幕外（OFFSCREEN）→ 会取错屏居中到负象限。
        // 这里用 Win32 `GetCursorPos + MonitorFromPoint` 自算目标屏工作区。
        // v4.12 D37：先取光标屏工作区（逻辑点）驱动本屏自适应尺寸 clamp；
        // 单帧内指针不动，与下方居中取同一屏（见 `platform::cursor_work_area`）。
        let work = crate::platform::cursor_work_area(ctx);
        self.window.last_work_area = work;
        // v4.12 D37（推翻 v4.10 D36④「唤起即回默认尺寸」半条）：唤起尺寸 =
        // 基准 650×420 或记忆值（`settings.panel_size`，拉伸落盘）按目标屏
        // 工作区 clamp；设置页打开态隐藏后再唤起（Hide 保留状态）仍按
        // 设置页有效尺寸。与 `ui()` 的 settings_sized diff 收口同口径：尺寸、
        // 最小尺寸、`shown_size` 参照、快速路径快照统一由
        // [`Self::apply_panel_geometry`] 下发（先同步旗标防重复发送）。
        let want_settings = self.view.stack.current().is_settings;
        let (w, h) = self.apply_panel_geometry(ctx, want_settings);
        // 按**目标尺寸**居中（不再读 stale `inner_rect`）：重开设置页后回到根页
        // 时，用根页尺寸定位而非残留的设置页大尺寸，消除位置跳动（issue：
        // 「切换设置项后关闭重开面板位置变化」）。位置记忆已移除：每次用户
        // 唤起一律按目标尺寸在光标所在屏重新居中。
        crate::platform::center_on_cursor(ctx, (w, h));
        // 面板「应用态打开」：热键线程判断当前是否已显示的唯一真相（方案 D1，
        // 看门狗也以它为口径）。修复旧实现从不在此写入、看门狗从未工作的问题。
        self.window.panel_open.store(true, Ordering::Relaxed);
        if self.window.cloak_supported {
            if self.window.stay_visible {
                // DDRUN_STAY_VISIBLE（调试/自动化）：不挂闸门、立即 cloak off。
                // 闸门的作用是「等首帧画满再揭开」，代价是窗口在一小段时间里是
                // cloak 状态——截图与 AX 自动化都盯不住；这里用首帧完整性换
                // 可见性（取舍见 `stay_visible_from_env`）。
                if let Some(hwnd) = self.window.hwnd {
                    self.set_cloaked(hwnd, false);
                }
            } else {
                // fallback 闸门（方案 §4.4）：**保持 cloak on**，等新尺寸的内容
                // 帧画满、`logic()` 下一拍再揭开——第一眼即完整面板，绝不先亮出
                // 未绘制的表面（真机 2026-12-07 的 220ms 灰白空白）。
                // P0 无快速路径：每次唤起都走这条兜底；P1 由热键线程提前 cloak off
                // 并投 `FastPresent`，本函数届时只做状态复位。
                if let Some(hwnd) = self.window.hwnd {
                    self.set_cloaked(hwnd, true);
                }
                self.window.show_cloak_pending = true;
                self.window.show_cloak_painted_frames = 0;
                self.window.show_cloak_since = Instant::now();
            }
        } else {
            // DWM cloak 不可用（老系统/特殊策略）：回退旧 `Visible` 显隐路径，
            // 行为与 v0.3 一致（方案 §7 #12 的运行时降级）。
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        // 显式约一帧：`Focus`/`InnerSize` 本身不保证换来一次重绘（真机
        // 2026-12-07 实测有一次整段 637ms 没有任何 ui() 帧，闸门只能等兜底
        // 超时）。这里补一次重绘请求，`logic()` 的闸门每帧还会继续续约。
        ctx.request_repaint();
        // v4.17a 真机修复：唤起时重置指针基准 + hover 基准。
        self.reset_pointer_baseline();
    }

    /// v4.12 D37 尺寸**唯一收口点**（2026-12-10 收编）：按页面语义算出目标尺寸，
    /// 下发 `MinInnerSize` + `InnerSize`，并同步三样状态——`settings_sized`
    /// （窗口是否处于设置页几何）/ `shown_size`（程序设定值参照，`persist_panel_size`
    /// 与漂移判定都用它）/ 快速路径尺寸快照（热键线程的准入基准）。
    ///
    /// 调用点：`show()`（唤起）、`ui()` 的 settings_sized 帧间 diff（可见期进/出
    /// 设置页）、`hide()`（复位回根页时把几何收回，见其内注释）。三处共用一份
    /// 逻辑，避免再出现「某条路径漏发命令/漏同步参照」——2026-12-10 真机的
    /// 780×700 记忆污染就是这么来的。
    ///
    /// **顺序**：先 `MinInnerSize` 再 `InnerSize`。反过来时，「返回根页」的收缩
    /// 会被上一页的最小尺寸顶住（程序性 resize 是否套用 `WM_GETMINMAXINFO`
    /// 依平台实现而定，这里不依赖它）。
    ///
    /// 返回目标逻辑尺寸（调用方据此居中）。
    pub(crate) fn apply_panel_geometry(
        &mut self,
        ctx: &egui::Context,
        want_settings: bool,
    ) -> (f32, f32) {
        let row_h = crate::theme::ListMetrics::of(self.draft.settings.density).row_h;
        let target = if want_settings {
            settings_panel_size(
                self.window.last_work_area,
                self.draft.settings.panel_size,
                row_h,
            )
        } else {
            root_panel_size(
                self.window.last_work_area,
                self.draft.settings.panel_size,
                row_h,
            )
        };
        let (mw, mh) = panel_min_size(want_settings, target);
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(mw, mh)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            target.0, target.1,
        )));
        self.window.settings_sized = want_settings;
        self.window.shown_size = Some(target);
        // 快速路径（P1）：公布「下一次唤起的目标逻辑尺寸」，热键线程据此
        // 判断目标物理尺寸是否与就绪帧一致（D3 第二条）。
        self.window.fast.publish_size_snapshot(target);
        target
    }

    /// v4.17a 真机修复：唤起时重置指针与 hover 基准 + 重新接管鼠标隐藏。
    /// 隐藏期间指针可能已移到别处，若沿用上次遗留坐标，首帧
    /// `last_pointer_pos != current_hover_pos` 会被判成"鼠标移动过" → hover
    /// 行接管选中，表现为「输入文字时鼠标在面板中，默认选中了鼠标所在项」
    /// 而非第一项。置 `None` = 首帧只采样不判活动（见 `draw_list` 的
    /// `pointer_moved` 匹配分支）。`show()` 与快速路径 `fast_show()` 共用。
    fn reset_pointer_baseline(&mut self) {
        self.window.last_pointer_pos = None;
        self.window.last_hovered_index = None;
        // 面板唤起后默认隐藏鼠标（静止 → 隐藏，鼠标一动即恢复，由
        // `MouseHideScope::apply` 每帧按闲置时长判定）。take() 兜底：若守卫
        // 意外残留（旧 show 未配对 hide），先释放再构造新的。
        if let Some(stale) = self.window.mouse_hide.take() {
            stale.release();
        }
        self.window.mouse_hide = Some(crate::platform::MouseHideScope::new());
    }

    pub(crate) fn hide(&mut self, ctx: &egui::Context) {
        // v4.16 真机修复（拖拽后面板空白）：原生拖拽/缩放模态循环在途时，
        // `Visible(false)`（ShowWindow SW_HIDE）会被 Windows 静默忽略 →
        // 应用态 visible=false 而窗口仍可见，ui() 早返回只呈现透明帧 =
        // 纯材质空白底（真机截图形态）。故循环在途时推迟 hide，由
        // `chrome_begin` 在循环结束后补执行。cloak 不受模态循环影响，但仍
        // 保留推迟语义：隐藏要落盘尺寸/记历史，不能在半完成态执行。
        if self.window.native_resize {
            self.window.hide_pending = true;
            log::debug!("[dd-gui] hide()：原生模态循环在途 → 推迟至循环结束后执行");
            return;
        }
        // 扩展 `Hide`（保留状态）必须在任何复位前取走；用户路径恒 false。
        let keep_state = std::mem::take(&mut self.window.keep_state_on_next_show);
        log::debug!(
            "[dd-gui] hide()：{}（keep_state={keep_state}）",
            if self.window.cloak_supported {
                "cloak on"
            } else {
                "Visible(false)（回滚/降级路径）"
            }
        );
        // 就绪帧从这一刻起作废：热键线程若在本帧重画完成前抢读，会拒绝快速
        // 路径（`ready_tick == 0`），不会揭开一张过期的旧内容（D3 第一条）。
        self.window.fast.invalidate_ready();
        // **第一步就隐形**：用户立即看到消失，且此后本帧绘制不会外泄。
        // 顺序要点（方案 §4.2）：必须先 cloak on 再画就绪帧——反过来用户会
        // 看到「内容瞬间被清空」再消失。
        if self.window.cloak_supported {
            if let Some(hwnd) = self.window.hwnd {
                self.set_cloaked(hwnd, true);
            }
            // 唤起闸门在途就被隐藏：撤销闸门并保持 cloak on（方案 §8 C4：
            // 旧实现此处是 cloak off，语义反了）。
            if self.window.show_cloak_pending {
                self.window.show_cloak_pending = false;
                self.window.show_cloak_painted_frames = 0;
                log::debug!("[dd-gui] hide()：撤销在途的唤起亮窗闸门（保持 cloak on）");
            }
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        // 归还前台：cloak 不像 SW_HIDE 那样把前台交还给上一个窗口，不补这
        // 一步用户按 Esc 后键盘输入会落进隐形面板（详见该函数文档）。
        if let Some(hwnd) = self.window.hwnd {
            crate::platform::restore_foreground_if_ours(
                hwnd,
                self.window.foreground_before_show.take(),
            );
        }
        self.window.panel_open.store(false, Ordering::Relaxed);
        // v4.17 亚克力体验优化：面板关闭时 take 鼠标守卫并**立即恢复默认光标**。
        // 主动恢复是因为面板隐藏后 ui() 早返回（`paint_hide_frame` 之后不再
        // 调 apply），单靠下一帧 apply() 兜底不够稳。模态循环在途的 hide() 已
        // early return（守卫继续 hold），chrome_begin 补执行本函数时再 take。
        if self.window.mouse_hide.take().is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Default);
        }
        // v4.12 D37：隐藏前落盘本显示周期的拉伸尺寸（best-effort，见
        // `persist_panel_size`）——此时窗口尺寸即本周期最终尺寸。
        self.persist_panel_size(ctx);
        // N20：隐藏前记录查询历史（非空 query 才记——方案「激活或隐藏」双时机
        // 之一）+ 回填游标复位（下次唤起干净状态）。
        let query = self.view.stack.current().list.query().to_owned();
        self.record_query_history(&query);
        self.view.history_nav = None;
        self.window.visible = false;
        self.window.want_focus = false;
        // 外观复位前置到 hide（方案 D4）：就绪帧必须是「下次唤起第一眼该看到
        // 的样子」。扩展 `Hide` 保留查询与页面栈，原样绘制就绪帧。
        let restored_geometry = if keep_state {
            false
        } else {
            self.apply_ready_appearance();
            // 2026-12-10 真机修复（面板开成 780×700）：复位回 Root 之后，窗口
            // 必须同步收回**根页几何**。隐藏路径不经 `ui()` 的 settings_sized
            // 帧间 diff（隐藏期 ui() 早返回），设置页尺寸与它的 `MinInnerSize`
            // 会原样留到下次唤起——就绪帧/快速路径按设置页尺寸揭示，托盘「退出」
            // 还会把该尺寸当用户拉伸写进 `panel_size`（守卫只看栈顶，而栈顶已被
            // 复位成 Root）。此处 cloak 之下改尺寸用户不可见；`MinInnerSize`
            // 由 `apply_panel_geometry` 先发，收缩不会被旧 min 顶住。
            if self.window.settings_sized {
                self.apply_panel_geometry(ctx, false);
                true
            } else {
                false
            }
        };
        // 与今天一致的语义：用户主动隐藏后，下次唤起复位；扩展 Hide 保留。
        self.window.reset_on_show = !keep_state;
        // 右键菜单随窗口隐藏一并关闭（浮层不跨隐藏周期存活）
        self.overlay.ctx_menu = None;
        // F-04：面板整体隐藏/重开时不做菜单淡出（副本一并丢弃）。
        self.overlay.ctx_menu_exit = None;
        self.overlay.want_ctx_menu_for_selected = false;
        // 热键捕获是模态交互，不跨隐藏周期存活（真机 bug 2026-09-29：捕获期
        // 按 Win 弹开始菜单 → 失焦 hide → 再唤起仍卡在捕获态）。`capture_hook`
        // 置 None 同时卸载 LL 钩子（守卫 Drop）——失焦隐藏是钩子的逃生出口。
        self.end_hotkey_capture();
        // 预约就绪帧：下一帧 ui() 在 cloak 之后画一次真实内容（含内存口径的
        // 图标释放 + 工作集修剪），画完登记 `ready_frame`。
        self.window.paint_hide_frame = true;
        self.window.ready_dirty = true;
        // 快速路径：公布隐藏后「下一次唤起的目标尺寸」。优先取**当前实际
        // 内框**（用户可能刚拖拽缩放过，`shown_size` 是程序设定值），这样
        // 尺寸快照与紧接着绘制的就绪帧一致，下一次唤起才能命中快速路径。
        // 例外：上面刚把几何收回根页时，实际内框仍是设置页尺寸（resize 帧末
        // 才落地），此时必须以程序目标为准——`apply_panel_geometry` 已发布，
        // 这里不能再按 stale 内框覆盖回去。
        if !restored_geometry {
            let target = ctx
                .input(|i| i.viewport().inner_rect.map(|r| (r.width(), r.height())))
                .or(self.window.shown_size)
                .unwrap_or((PANEL_MIN_W, PANEL_MIN_H));
            self.window.fast.publish_size_snapshot(target);
        }
        ctx.request_repaint();
    }

    /// 设置 cloak 并同步「期望状态」。失败仅告警（调用方按未 cloaked 处理，
    /// 最坏退化为旧行为，不会不显示）。
    pub(crate) fn set_cloaked(&mut self, hwnd: isize, cloaked: bool) -> bool {
        let ok = crate::platform::set_window_cloaked_verified(hwnd, cloaked);
        if ok {
            self.window.cloaked = cloaked;
        } else {
            log::warn!(
                "[dd-gui] DWMWA_CLOAK({cloaked}) 未生效（期望状态保持 {}）",
                self.window.cloaked
            );
        }
        ok
    }

    /// cloak 状态读回校验（1Hz，方案 §8 C3 的替代物）：常驻窗口下
    /// `IsWindowVisible` 恒真，无法再用它判断「窗口是否真的隐形」；改读
    /// `DWMWA_CLOAK`。读回属非文档化行为，不可用即永久降级为不校验。
    pub(crate) fn verify_cloak_state(&mut self) {
        if !self.window.cloak_supported || !self.window.cloak_readback_ok {
            return;
        }
        let Some(hwnd) = self.window.hwnd else {
            return;
        };
        let now = Instant::now();
        if self
            .window
            .cloak_check_at
            .is_some_and(|t| now.duration_since(t) < std::time::Duration::from_secs(1))
        {
            return;
        }
        self.window.cloak_check_at = Some(now);
        match crate::platform::get_window_cloaked(hwnd) {
            None => {
                self.window.cloak_readback_ok = false;
                log::debug!("[dd-gui] cloak 读回不可用 → 关闭读回校验（功能不受影响）");
            }
            Some(actual) if actual != self.window.cloaked => {
                let want = self.window.cloaked;
                log::warn!("[dd-gui] cloak 读回={actual} 与期望={want} 不一致 → 重新设置");
                self.set_cloaked(hwnd, want);
            }
            Some(_) => {}
        }
    }

    /// 外观复位（方案 D4）：页面栈回 Root、列表清空、选中归零、滚动跟随恢复。
    /// 在 `hide()` 末尾调用（就绪帧前置），`show()` 里只做幂等确认。
    /// 数据复位（`restart_aggregation` / `recent_cache`）仍在 show：需要子进程
    /// 与 IO，不能在隐藏期白跑。
    pub(crate) fn apply_ready_appearance(&mut self) {
        // 嵌套页一并出栈回 Root：设置页打开时失焦/Esc 之外路径隐藏（热键
        // Toggle）后再次唤起，必须回到首屏而非停留在设置页（真机反馈）。
        self.view.stack.go_home();
        self.view.stack.root_mut().list.reset();
        // 复位后选中已归零，恢复滚动跟随：首帧 `scroll_to_me(选中项 0)` 把
        // 列表滚回顶部。否则 egui ScrollArea 状态按 widget Id 跨隐藏周期
        // 持久化，上次鼠标滚动/悬停选留下的 `scroll_follow=false` 会让重开
        // 面板停留在旧滚动位置（真机反馈 2026-10-16）。扩展 `Hide`（保留
        // 状态，`reset_on_show=false`）不进此分支，滚动保留语义不变。
        self.window.scroll_follow = true;
        // 2026-12-03 真机反馈：仅靠 `scroll_to_me` 会从上次底部偏移**带动画**
        // 滚回顶部（「滚到底部关闭再打开，从下面滚到上面」）。预约下一次
        // 实际绘制时把 ScrollArea 偏移直接置 0，首帧即从第一项呈现——就绪帧
        // 绘制时即消费，揭开时不会看到滚动动画。
        self.window.scroll_reset_instant = true;
    }

    /// 登记就绪帧（方案 D4）：记录本帧绘制时的**物理**尺寸，供 P1 快速路径
    /// 做尺寸准入判定（`目标物理尺寸 == ready_frame.size`）。
    pub(crate) fn mark_ready_frame(&mut self, ctx: &egui::Context) {
        let Some(rect) = ctx.input(|i| i.viewport().inner_rect) else {
            self.window.ready_frame = None;
            self.window.fast.invalidate_ready();
            return;
        };
        let ppp = ctx.pixels_per_point();
        let size = (
            (rect.width() * ppp).round() as u32,
            (rect.height() * ppp).round() as u32,
        );
        self.window.ready_frame = Some(size);
        // 公布给热键线程（D3 第一条）：就绪帧存在 且有绘制 tick 才允许快速揭示。
        self.window
            .fast
            .publish_ready(size, crate::fast_path::ready_epoch(), ppp);
        log::debug!("[dd-gui] 就绪帧登记：{}×{}（物理像素）", size.0, size.1);
    }

    /// 启动 prime（方案 §4.3 缺口 A2）：现有代码没有任何启动期隐藏帧绘制，
    /// 若不补这一步 `ready_frame` 恒为空、首次唤起永远走 fallback；且启动窗口
    /// 是 viewport 默认尺寸，画出来的就绪帧尺寸必然与首次目标不符。
    /// 此处按「记忆/基准尺寸」定尺寸（窗口仍在屏幕外），预约一帧隐藏期绘制。
    ///
    /// `pub`（而非 `pub(crate)`）：调用方是 bin 入口（`main.rs`），在 lib 外——
    /// 与 `load_usage` / `load_query_history` 同口径。
    pub fn prime_ready_frame(&mut self, ctx: &egui::Context) {
        if self.window.legacy_hide {
            // 回滚路径（§11）下没有就绪帧概念：窗口仍是 `with_visible(false)`
            // 的真隐藏，eframe 不会跑隐藏帧，预热绘制毫无意义。
            log::debug!("[dd-gui] 启动 prime 跳过（DDRUN_LEGACY_HIDE 回滚路径）");
            return;
        }
        let row_h = crate::theme::ListMetrics::of(self.draft.settings.density).row_h;
        // 用光标所在屏工作区算目标尺寸（与 `show()` 同一口径）；取不到时才
        // 退回无 clamp 的基准尺寸。就绪帧尺寸与首次唤起目标不符会直接导致
        // 快速路径拒绝（D3 第二条）。
        let work = crate::platform::cursor_work_area(ctx);
        self.window.last_work_area = work;
        let (w, h) = root_panel_size(work, self.draft.settings.panel_size, row_h);
        self.window.shown_size = Some((w, h));
        self.window.fast.publish_size_snapshot((w, h));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        self.window.ready_frame = None;
        self.window.fast.invalidate_ready();
        self.window.ready_dirty = true;
        ctx.request_repaint();
        // InnerSize 在帧末才被 winit 应用，首帧仍按旧尺寸（650×440）绘制并登记；
        // 补一次延迟重绘，让下一帧按新尺寸重画就绪帧（真机 2026-12-07：只画
        // 首帧会登记成 650×440，与首次唤起目标 650×532 不符 → P1 尺寸准入必拒）。
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
        log::debug!("[dd-gui] 启动 prime：预约就绪帧 {w:.0}×{h:.0}（窗口仍在屏幕外）");
    }

    /// v4.12 D37 ②：把当前窗口尺寸落盘为记忆值（`settings.panel_size`）。
    ///
    /// 判定口径全部收在纯函数 [`crate::app::size_memory_write`]：仅当当前尺寸
    /// **偏离程序设定的 `shown_size`** 才落盘（该偏离只可能来自用户 8 向缩放
    /// D36），且窗口处于设置页几何（`settings_sized`）或尺寸**恰等于设置页
    /// 有效尺寸**时一律跳过——设置页尺寸不属于根页记忆（2026-12-10 真机：
    /// 780×700 曾因此被写成记忆，根页此后永久按设置页尺寸打开）。当前尺寸
    /// 等于基准 `APP_W/APP_H` 时存 `None`（「从未拉伸」语义）。
    ///
    /// 落盘时机 = `hide()` / 托盘退出——拖拽缩放期间不逐帧写盘（防高频
    /// IO；取舍记档 D37：进程被强杀时丢最后一次拉伸）。
    pub(crate) fn persist_panel_size(&mut self, ctx: &egui::Context) {
        let row_h = crate::theme::ListMetrics::of(self.draft.settings.density).row_h;
        // 设置页几何按**基准口径**算（`remembered = None`）：不随记忆值漂移，
        // 否则一旦用户把根页拖到 ≥ 设置页基准，护栏会把「恰好等于某个用户
        // 尺寸」误判成设置页几何而漏记。
        let settings_size = Some(settings_panel_size(self.window.last_work_area, None, row_h));
        let cur = ctx.input(|i| i.viewport().inner_rect.map(|r| (r.width(), r.height())));
        // `settings_sized` = 窗口处于设置页几何；栈顶判定兜住 `Hide` 保留态
        // （窗口与栈顶都在设置页）。
        let at_settings = self.window.settings_sized || self.view.stack.current().is_settings;
        let Some(next) = size_memory_write(self.window.shown_size, cur, settings_size, at_settings)
        else {
            return; // 未拉伸 / 设置页几何 / 参照缺失：均不落盘
        };
        let Some((w, h)) = cur else {
            return; // 纯函数已保证 cur 存在，此处仅为取日志字段
        };
        if next != self.draft.settings.panel_size {
            log::debug!(
                "[dd-gui] 面板尺寸落盘：{w:.0}×{h:.0}（记忆 {}）",
                {
                    match next {
                        Some((sw, sh)) => format!("{sw}×{sh}"),
                        None => "清除".to_string(),
                    }
                }
            );
            self.draft.settings.panel_size = next;
            self.save_settings_with_feedback();
        }
    }

    /// 扩展请求 `Dismiss`（协议 §8.3：关闭面板）：清空页面栈回 Root 再隐藏，
    /// 下次唤起回到首页——与 `Hide`（保留状态）形成可观察区别。
    pub(crate) fn dismiss(&mut self, ctx: &egui::Context) {
        log::debug!("[dd-gui] Dismiss：清空页面栈回 Root 后隐藏");
        self.view.stack.go_home();
        self.view.stack.root_mut().list.reset();
        self.hide(ctx);
    }

    /// 扩展请求 `Hide`（协议 §8.3：隐藏但不关闭、保留状态）：
    /// 下次唤起不复位查询与选中，仍回到调用时的页面栈位置。
    ///
    /// 常驻窗口方案下复位发生在 `hide()` 内部（就绪帧前置），因此「保留状态」
    /// 必须在调用 `hide()` **之前**置旗标（否则外观已被复位，就绪帧是首页）。
    pub(crate) fn hide_keep_state(&mut self, ctx: &egui::Context) {
        log::debug!("[dd-gui] Hide：保留状态隐藏（下次唤起不复位）");
        self.window.keep_state_on_next_show = true;
        self.hide(ctx);
    }

    /// 快速路径揭开后的 UI 侧收尾（方案 §4.1、D3）。
    ///
    /// 到达这里时窗口已经在屏幕上：热键线程完成了 cloak off + 激活，缓冲里
    /// 就是那张「就绪帧」（干净首页、复位后的外观、按光标屏算好的位置和
    /// 尺寸）。本函数**只做状态复位**，绝不发 `InnerSize` / `OuterPosition`
    /// ——任何 viewport 命令都会在帧末触发一次真实 resize/move，把快速路径
    /// 省下的时间还回去，还可能闪一帧（方案 D3 第 4 条）。
    ///
    /// 与 `show()` 的刻意差异：
    /// - 不重新居中、不动 `last_work_area`（热键线程按同一 `target_rect`
    ///   口径定位，UI 侧再算一遍只会引入偏差）；
    /// - 不复位滚动（`scroll_reset_instant` 已在隐藏收尾帧消费掉）；
    /// - 不补发 `MinInnerSize`（进/出设置页的 diff 收口点在 `ui()` 里，可见后
    ///   照常收口）。
    pub(crate) fn fast_show(&mut self, ctx: &egui::Context) {
        log::debug!("[dd-gui] fast_show()：快速路径已揭示 → 仅状态复位");
        // cloak 归零由本线程负责（热键线程只碰 Win32，不碰 UI 状态）；
        // 失败则退回标准 show()，由 fallback 闸门重新画满再揭开。
        let Some(hwnd) = self.window.hwnd else {
            self.show(ctx);
            return;
        };
        if !self.ensure_cloak_off(hwnd) {
            self.show(ctx);
            return;
        }
        self.window.visible = true;
        self.window.paint_hide_frame = false;
        self.window.ready_dirty = false;
        self.window.ever_focused = false;
        self.window.want_focus = true;
        self.reset_pointer_baseline();
        // 揭示前的系统前台窗口由热键线程在 cloak off 之前取好（现场再取已经
        // 是我们自己了），取不到才退回现场查询。
        if self.window.foreground_before_show.is_none() {
            self.window.foreground_before_show = self
                .window
                .fast
                .take_prev_foreground()
                .or_else(crate::platform::foreground_window);
        }
        if self.window.reset_on_show {
            self.apply_ready_appearance();
        } else {
            self.window.scroll_reset_instant = false;
        }
        self.pool.inline_files.on_show();
        self.view.stack.root_mut().list.clear_inline_items();
        if should_refresh_on_show(self.window.reset_on_show, self.pool.aggregating) {
            dd_ext::builtins::apps::request_reenumeration();
            self.pool.recent_cache = None;
            self.restart_aggregation();
        }
        // 就绪帧已上屏、真实交互从下一帧开始；显式要一帧把焦点交给过滤框。
        ctx.request_repaint();
    }

    /// 确保 cloak 已关闭（快速路径的 UI 侧确认）。返回 false 表示 DWM 不可用
    /// 或关闭失败，调用方应走标准 `show()`。
    pub(crate) fn ensure_cloak_off(&mut self, hwnd: isize) -> bool {
        if !self.window.cloak_supported {
            return false;
        }
        if crate::platform::set_window_cloaked(hwnd, false) {
            self.window.cloaked = false;
            return true;
        }
        log::warn!("[dd-gui] 快速路径：cloak off 失败 → 回落标准 show()");
        false
    }

    pub(crate) fn poll_hotkey(&mut self, ctx: &egui::Context) {
        // 确认超时兜底：正常回发毫秒级；线程死亡（Died 分支也会清）或消息
        // 丢失时不至于永久「应用中」。超时 = 视同失败（设置未写，无需回滚）。
        if let Some(c) = &self.hotkeys.hotkey_confirm {
            if c.started.elapsed() > super::HOTKEY_CONFIRM_TIMEOUT {
                log::warn!("[dd-gui] 热键改绑确认超时（seq={}）——视同失败", c.seq);
                self.hotkeys.hotkey_confirm = None;
                self.hotkeys.hotkey_apply_failed = true;
            }
        }
        while let Ok(ev) = self.hotkeys.hotkey.events.try_recv() {
            match ev {
                HotkeyEvent::Toggle => {
                    // 捕获期守卫（2026-09-30 真机）：回落（egui）捕获模式下按
                    // 键不被系统级吞掉，按下**当前已注册**的组合键仍会送达
                    // WM_HOTKEY → 面板即时切换隐藏 → hide() 复位捕获态 → 对
                    // 话框销毁（「按键后界面隐藏，不能正常进行设置」）。钩子
                    // 模式下全键盘被吞、WM_HOTKEY 不会产生，本守卫对钩子模
                    // 式零行为变化。捕获结束后新热键照常切换。
                    if self.hotkeys.hotkey_capturing {
                        // 当前 slot 0 本就是 Alt+Space 时接管热键无法重复注册，
                        // 该组合的 WM_HOTKEY 仍以 Toggle 形式到达——捕获期把它
                        // 翻译成候选而非丢弃，使默认值也能在回落模式下被「录到」。
                        // 其余组合的 Toggle 继续忽略（旧热键仍存活，防面板被隐藏）。
                        if Self::is_menu_takeover_combo(
                            self.draft.settings.hotkey_mods,
                            self.draft.settings.hotkey_vk,
                        ) {
                            log::debug!("[dd-gui] 捕获期 Toggle = Alt+Space（当前热键），落候选");
                            self.hotkeys.hotkey_pending = Some((
                                crate::settings::HOTKEY_MODS_DEFAULT,
                                crate::settings::HOTKEY_VK_DEFAULT,
                            ));
                        } else {
                            log::debug!("[dd-gui] 捕获期忽略热键 Toggle（回落捕获下旧热键仍存活）");
                        }
                        continue;
                    }
                    // 方向判定（D3 补充）：热键线程的快速揭示只在「应该显示」
                    // 时发生；若它刚揭开而本线程尚未处理（`visible` 仍 false），
                    // 用户再按一次热键本意是关闭——用 `panel_open` 兜住这个窗口
                    // 期，否则会再 show() 一次（`show()` 幂等但会重新居中/复位）。
                    if self.window.visible || self.window.panel_open.load(Ordering::Relaxed) {
                        self.hide(ctx);
                    } else {
                        self.show(ctx);
                    }
                }
                HotkeyEvent::FastPresent => {
                    // 热键线程已在快速路径里 cloak off 并激活窗口；本线程只做
                    // 状态复位（不发 InnerSize/OuterPosition、不碰 cloak），
                    // 让下一帧 ui() 直接进入可见分支继续真实交互。
                    if self.hotkeys.hotkey_capturing || self.window.visible {
                        log::warn!(
                            "[dd-gui] FastPresent 到达时状态不符（capturing/visible），忽略"
                        );
                        continue;
                    }
                    self.fast_show(ctx);
                }
                HotkeyEvent::Trigger { slot } => {
                    // N17：命令热键槽触发——按槽位查绑定表执行对应自定义命令
                    //（面板隐藏态亦生效；关键词失效 = 配置已删除，静默忽略与
                    // run_custom_command 同口径）。捕获期不拦截（用户显式绑定
                    // 的全局动作；slot 0 的捕获期守卫仅针对面板切换语义）。
                    let idx = slot as usize;
                    let keyword = self
                        .draft
                        .settings
                        .command_hotkeys
                        .get(idx.saturating_sub(1))
                        .map(|h| h.keyword.clone());
                    match keyword {
                        Some(kw) => {
                            log::debug!("[dd-gui] 命令热键槽 {slot} 触发：{kw}");
                            self.run_custom_command(
                                ctx,
                                &format!(
                                    "{prefix}{kw}",
                                    prefix = crate::aggregator::CUSTOM_ITEM_PREFIX
                                ),
                            );
                        }
                        None => {
                            log::warn!("[dd-gui] 命令热键槽 {slot} 无绑定（配置已清空），忽略")
                        }
                    }
                }
                HotkeyEvent::CommandSlots {
                    generation,
                    ok_mask,
                } => {
                    // N17：槽注册结果——generation 匹配当前请求才反馈（陈旧
                    // 事件忽略）；全成功静默（设置卡即时呈现绑定），部分失败
                    // Error toast（组合键可能被占用）。
                    let n = self.draft.settings.command_hotkeys.len().min(3);
                    let expected = if n == 0 { 0u8 } else { (1u8 << n) - 1 };
                    if generation == self.hotkeys.slots_generation && ok_mask != expected {
                        log::warn!(
                            "[dd-gui] 命令热键槽部分注册失败（ok_mask={ok_mask:#04b} / 期望 {expected:#04b}）"
                        );
                        self.show_error_toast(
                            crate::text::t(self.view.lang_effective, "toast.command_slots_partial")
                                .to_string(),
                        );
                    }
                }
                HotkeyEvent::CaptureCombo { mods, vk } => {
                    // 捕获期接管热键命中（回落捕获下 Alt+Space 被系统吞掉，改由
                    // RegisterHotKey 摘除投递链后回发的 WM_HOTKEY）——与钩子 Combo /
                    // egui Key 同语义：只记候选，等对话框「保存」走确认流。
                    // 非捕获期到达的陈旧事件一律忽略（面板热键仍由 Toggle 驱动）。
                    if self.hotkeys.hotkey_capturing {
                        log::debug!("[dd-gui] 捕获接管热键落候选：{mods}+{vk}");
                        self.hotkeys.hotkey_pending = Some((mods, vk));
                    } else {
                        log::debug!("[dd-gui] 忽略非捕获期接管热键事件（{mods}+{vk}）");
                    }
                }
                HotkeyEvent::ReRegistered {
                    seq,
                    ok,
                    rolled_back,
                } => {
                    // seq 配对（2026-09-30 协议化）：事件只对「同 seq 的在途
                    // 确认」生效；过期/未知事件一律忽略（旧实现按到达顺序
                    // 盲配 + 单槽快照，重试场景错位——真机「冲突第二次假
                    // 成功」根因，本分支为根治后的唯一裁决点）。
                    if seq == crate::hotkey::HOTKEY_SEQ_STARTUP {
                        // 启动注册结果（线程 spawn 失败 / 启动注册失败）。
                        // R-15：置「未注册」状态位（设置页徽标）+ 错误 toast。
                        if !ok {
                            self.hotkeys.hotkey_unregistered = true;
                            self.show_error_toast(
                                crate::text::t(
                                    self.view.lang_effective,
                                    "toast.hotkey_unregistered",
                                )
                                .to_string(),
                            );
                        }
                        continue;
                    }
                    let Some(c) = self.hotkeys.hotkey_confirm.filter(|c| c.seq == seq) else {
                        log::debug!(
                            "[dd-gui] 忽略过期/未知热键事件（seq={seq}，ok={ok}，rolled_back={rolled_back}）"
                        );
                        continue;
                    };
                    if ok {
                        // 注册成功 → 此时才写设置（唯一写点）+ 成功 toast +
                        // 复位「未注册」位 + 退出捕获（对话框随 capture 态关闭）。
                        self.draft.settings.hotkey_mods = c.mods;
                        self.draft.settings.hotkey_vk = c.vk;
                        self.save_settings_with_feedback();
                        self.hotkeys.hotkey_confirm = None;
                        self.hotkeys.hotkey_unregistered = false;
                        // R-19：托盘 tooltip / 菜单尾缀随改绑同步（下次右键可见）。
                        self.sync_tray_hotkey_label();
                        let combo = crate::settings::hotkey_combo_label(c.mods, c.vk);
                        // R-18：toast 入 i18n + 带新组合名 + 点明「按它可显隐
                        // 面板」（按新热键面板隐藏是 Toggle 设计行为非 bug）。
                        self.show_toast(
                            crate::text::t(self.view.lang_effective, "toast.hotkey_updated")
                                .replace("{combo}", &combo),
                            None,
                        );
                        self.end_hotkey_capture();
                    } else {
                        // 注册失败（设置未动）。rolled_back=true = 线程已自动
                        // 回滚旧键：对话框开着 → 行内红色占用提示（候选保留
                        // 可重试）；已关 → toast 兜底（「恢复默认」路径）。
                        // rolled_back=false = 旧键回滚**也**失败（旧键刚被第
                        // 三方抢占等）——当前实际**无生效热键**，除改绑失败外
                        // 还须置 R-15「未注册」位（徽标可见），否则设置页声
                        // 称旧键生效而实际为空（核查识别的死角 #2）。
                        self.hotkeys.hotkey_confirm = None;
                        self.hotkeys.hotkey_apply_failed = true;
                        // 保存失败但对话框仍开（回滚到旧热键）→ 恢复接管键，
                        // 让回落模式下 Alt+Space 可重新录入重试。
                        self.refresh_capture_sink();
                        if !rolled_back {
                            self.hotkeys.hotkey_unregistered = true;
                        }
                        if !self.hotkeys.hotkey_capturing {
                            self.show_toast(
                                crate::text::t(self.view.lang_effective, "toast.hotkey_failed")
                                    .to_string(),
                                None,
                            );
                        }
                    }
                }
                HotkeyEvent::Died => {
                    // R-15：热键线程异常死亡（GetMessageW 返回 -1）——置「未
                    // 注册」状态位 + **恒有**错误 toast（对话框开着时行内占
                    // 用提示由 apply_failed 承担，但 toast 兜底「对话框已关
                    // / 面板隐藏」路径——核查识别的盲点 #3：确认在途时原先
                    // 完全无感知）。在途确认一并作废。
                    self.hotkeys.hotkey_unregistered = true;
                    if self.hotkeys.hotkey_confirm.take().is_some() {
                        self.hotkeys.hotkey_apply_failed = true;
                    }
                    self.show_error_toast(
                        crate::text::t(self.view.lang_effective, "toast.hotkey_unregistered")
                            .to_string(),
                    );
                }
            }
        }
    }

    /// 托盘事件（设计稿 10C.2 菜单项 → 行为映射）。
    pub(crate) fn poll_tray(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.window.tray_events.try_recv() {
            match ev {
                // D23：左键 / 「显示/隐藏面板」= 与热键同一 toggle 入口。
                // Toggle 事件消费即复位「点击在途」旗标（与 tray.rs 置位严格成对）。
                TrayEvent::Toggle => {
                    self.window.tray_click_flag.store(false, Ordering::Relaxed);
                    if self.window.visible {
                        self.hide(ctx);
                    } else if self.hidden_by_recent_focus_loss() {
                        // 刚因失焦隐藏（本次托盘点击在鼠标按下瞬间夺焦，早于
                        // WM_LBUTTONUP 的 Toggle 到达）：隐藏意图已由失焦路径
                        // 完成，维持隐藏——否则 hide→show = 「闪黑又展示」。
                    } else {
                        self.show(ctx);
                    }
                }
                // 10C.2「设置」：显示面板并 in-place 切到设置视图（D3）；
                // 已可见时不复位（保留当前页面栈，直接推设置页，与 Ctrl+, 同款）。
                TrayEvent::OpenSettings => {
                    if !self.window.visible {
                        self.show(ctx);
                    }
                    self.open_settings();
                }
                // 10C.2「退出」：唯一显式退出入口；关闭窗口 → run_native 返回
                // → main 返回 → 进程结束（托盘图标由系统随进程死亡移除）。
                TrayEvent::Exit => {
                    log::info!("[dd-gui] 托盘菜单：退出（结束进程）");
                    // v4.12 D37：退出前兜底落盘拉伸尺寸（面板可见时直接退出
                    // 不经 hide()——hide 落盘会漏掉这一路径）。
                    self.persist_panel_size(ctx);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

impl PaletteApp {
    /// 失焦自动隐藏（设计文档 §4.3 / 界面 01）。
    pub(crate) fn handle_focus_loss(&mut self, ctx: &egui::Context) {
        if !self.window.visible {
            return;
        }
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(false);
        if focused {
            self.window.ever_focused = true;
        }
        // DDRUN_STAY_VISIBLE（调试/自动化）：失焦不隐藏。截图 / AX 扫描 / 点击
        // 注入都会夺焦，标准语义下面板会立刻藏起来并停止重绘——自动化就再也
        // 看不到它（取舍见 `stay_visible_from_env`）。
        if self.window.stay_visible {
            return;
        }
        if self.window.ever_focused && !focused {
            // 捕获期守卫（2026-09-30 真机）：回落捕获模式下按 Win / Alt+Space
            // 会拉起开始菜单/系统菜单抢焦点 → 失焦自动隐藏 → hide() 复位捕获
            // 态、对话框销毁。捕获是模态操作，焦点抢占不应销毁它——捕获期
            // 不自动隐藏（结束后恢复标准失焦语义；点击面板控件本身会带回焦
            // 点，正常路径无残留影响）。
            if self.hotkeys.hotkey_capturing {
                return;
            }
            // 托盘 Toggle 点击在途：本次失焦由用户点击托盘引起，隐藏交给
            // poll_tray 的 Toggle 完成一次干净 hide——否则失焦先 hide、Toggle
            // 再 show = 「闪黑又展示」竞态（真机 2026-09-05 反馈，10C D23）。
            if self.window.tray_click_flag.load(Ordering::Relaxed) {
                return;
            }
            self.window.last_focus_loss_hide = Some(Instant::now());
            self.hide(ctx);
        }
    }

    /// 面板是否刚因失焦自动隐藏（<300ms）。
    ///
    /// 托盘 Toggle 的兜底判据：点击托盘时任务栏在鼠标**按下**瞬间夺焦
    /// （失焦隐藏可能先于 WM_LBUTTONUP → Toggle 到达主线程），此时隐藏意图
    /// 已由失焦路径完成，Toggle 不应再 show（见 poll_tray）。
    fn hidden_by_recent_focus_loss(&self) -> bool {
        self.window
            .last_focus_loss_hide
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(300))
    }
}

#[cfg(test)]
mod tests;
