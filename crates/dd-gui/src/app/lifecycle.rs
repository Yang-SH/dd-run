//! 窗口生命周期：显示/隐藏/失焦、热键与托盘事件轮询。

use crate::app::PaletteApp;
use crate::app::{root_panel_size, settings_panel_size, APP_H, APP_W, SIZE_EPSILON};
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
        log::debug!("[dd-gui] show()：visible→false→true，重置状态并唤起");
        self.window.visible = true;
        self.window.paint_hide_frame = false; // 显示时清掉可能残留的隐藏帧标记
        self.window.ever_focused = false;
        self.window.want_focus = true;
        // 复位语义（协议 §8.3 Hide/Dismiss 区分）：
        // - 用户主动隐藏（Esc/热键/失焦）→ 复位（M1 §4 清单第 10 项）；
        // - 扩展 `Hide` → 保留状态不复位（再次唤起仍在当前页/查询）；
        // - 扩展 `Dismiss` → 已在 dismiss() 清空，复位为空操作。
        if self.window.reset_on_show {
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
            // 实际绘制时把 ScrollArea 偏移直接置 0，首帧即从第一项呈现。
            self.window.scroll_reset_instant = true;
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
        let work = self.cursor_work_area(ctx);
        self.window.last_work_area = work;
        // v4.12 D37（推翻 v4.10 D36④「唤起即回默认尺寸」半条）：唤起尺寸 =
        // 基准 650×420 或记忆值（`settings.panel_size`，拉伸落盘）按目标屏
        // 工作区 clamp；设置页打开态隐藏后再唤起（Hide 保留状态）仍按
        // 设置页有效尺寸。与 `ui()` 的 settings_sized diff 收口同口径：
        // 先同步旗标防重复发送。
        let want_settings = self.view.stack.current().is_settings;
        self.window.settings_sized = want_settings;
        let row_h = crate::theme::ListMetrics::of(self.draft.settings.density).row_h;
        let (w, h) = if want_settings {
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
        self.window.shown_size = Some((w, h));
        // 按**目标尺寸**居中（不再读 stale `inner_rect`）：重开设置页后回到根页
        // 时，用根页尺寸定位而非残留的设置页大尺寸，消除位置跳动（issue：
        // 「切换设置项后关闭重开面板位置变化」）。位置记忆已移除：每次用户
        // 唤起一律按目标尺寸在光标所在屏重新居中。
        self.center_on_cursor(ctx, (w, h));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        // 亮窗闸门（见 `WindowState::show_cloak_pending`）：先让 DWM 把窗口藏起来，
        // 等新尺寸的内容帧 present 完再揭开——否则「同帧 Visible + InnerSize」
        // 会让未绘制的表面先亮出来（真机 2026-12-07 的 220ms 空白面板）。
        // hwnd 未取到（启动极早期）时不 cloak，退化为旧行为而不是不显示。
        self.window.show_cloak_pending = true;
        self.window.show_cloak_painted_frames = 0;
        self.window.show_cloak_since = Instant::now();
        if let Some(hwnd) = self.window.hwnd {
            crate::platform::set_window_cloaked(hwnd, true);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        // 显式约一帧：`Visible(true)`/`InnerSize` 本身不保证换来一次重绘（真机
        // 2026-12-07 实测有一次整段 637ms 没有任何 ui() 帧，闸门只能等兜底超时
        // 才解开，面板迟迟不出）。这里补一次重绘请求，`logic()` 的闸门每帧还会
        // 继续续约，直到真正画满。
        ctx.request_repaint();
        // v4.17a 真机修复：唤起时重置指针基准 + hover 基准。
        // 面板隐藏期间指针可能已移到别处，若沿用上次遗留坐标，首帧
        // `last_pointer_pos != current_hover_pos` 会被判成"鼠标移动过"→ hover
        // 行接管选中，表现为「输入文字时鼠标在面板中，默认选中了鼠标所在项」
        // 而非第一项。置 `None` = 首帧只采样不判活动（见 `draw_list` 的
        // `pointer_moved` 匹配分支）。
        self.window.last_pointer_pos = None;
        self.window.last_hovered_index = None;
        // v4.17a：面板唤起后默认隐藏鼠标（静止 → 隐藏，鼠标一动即恢复，
        // 由 `MouseHideScope::apply` 每帧按闲置时长判定）。take() 兜底：
        // 若守卫意外残留（旧 show 未配对 hide），先释放再构造新的。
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
        // `chrome_begin` 在循环结束后补执行。
        if self.window.native_resize {
            self.window.hide_pending = true;
            log::debug!("[dd-gui] hide()：原生模态循环在途 → 推迟至循环结束后执行");
            return;
        }
        log::debug!("[dd-gui] hide()：visible→false（Visible(false) 排队）");
        // 唤起闸门在途就被隐藏（失焦/ESC 早于内容帧）：撤销并立刻解除 cloak，
        // 隐藏态无需再藏，也避免残留状态影响下次唤起。
        if self.window.show_cloak_pending {
            self.window.show_cloak_pending = false;
            self.window.show_cloak_painted_frames = 0;
            if let Some(hwnd) = self.window.hwnd {
                crate::platform::set_window_cloaked(hwnd, false);
            }
            log::debug!("[dd-gui] hide()：撤销在途的唤起亮窗闸门（cloak off）");
        }
        self.window.panel_open.store(false, Ordering::Relaxed);
        self.window.hide_desync_since = None;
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
        // 隐藏当帧继续绘制真实内容一次，避免 present 纯色空帧的「闪黑」
        // （见 `paint_hide_frame` 字段注释）。
        self.window.paint_hide_frame = true;
        self.window.visible = false;
        self.window.want_focus = false;
        self.window.reset_on_show = true; // 用户主动隐藏：默认下次唤起复位
                                          // 右键菜单随窗口隐藏一并关闭（浮层不跨隐藏周期存活）
        self.overlay.ctx_menu = None;
        // F-04：面板整体隐藏/重开时不做菜单淡出（副本一并丢弃）。
        self.overlay.ctx_menu_exit = None;
        self.overlay.want_ctx_menu_for_selected = false;
        // 热键捕获是模态交互，不跨隐藏周期存活（真机 bug 2026-09-29：捕获期
        // 按 Win 弹开始菜单 → 失焦 hide → 再唤起仍卡在捕获态）。`capture_hook`
        // 置 None 同时卸载 LL 钩子（守卫 Drop）——失焦隐藏是钩子的逃生出口。
        self.end_hotkey_capture();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    /// v4.12 D37 ②：把当前窗口尺寸落盘为记忆值（`settings.panel_size`）。
    ///
    /// 判定口径：仅当当前尺寸**偏离 `show()` 时程序设定的 `shown_size`**
    /// （> [`SIZE_EPSILON`]）才落盘——该偏离只可能来自用户 8 向缩放（D36），
    /// 小屏 clamp 的程序尺寸不会被误存为用户记忆。当前尺寸等于基准
    /// `APP_W/APP_H` 时存 `None`（「从未拉伸」语义：用户缩回基准后，日后
    /// 基准调整不残留旧记录）。
    ///
    /// 仅根页/子页态落盘；设置页态的窗口尺寸属设置页，不入根页记忆。
    /// 落盘时机 = `hide()` / 托盘退出——拖拽缩放期间不逐帧写盘（防高频
    /// IO；取舍记档 D37：进程被强杀时丢最后一次拉伸）。
    pub(crate) fn persist_panel_size(&mut self, ctx: &egui::Context) {
        if self.view.stack.current().is_settings {
            return;
        }
        let Some(shown) = self.window.shown_size else {
            return; // 本进程尚未 show() 过：无参照，不落盘
        };
        let cur = ctx.input(|i| i.viewport().inner_rect.map(|r| (r.width(), r.height())));
        let Some((w, h)) = cur else {
            return; // inner_rect 不可得（无头/早期帧）：跳过
        };
        if (w - shown.0).abs() <= SIZE_EPSILON && (h - shown.1).abs() <= SIZE_EPSILON {
            return; // 未偏离程序设定值 = 用户未拉伸
        }
        let rounded = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
        let baseline = (APP_W.round() as u32, APP_H.round() as u32);
        let next = if rounded == baseline {
            None
        } else {
            Some(rounded)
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
    pub(crate) fn hide_keep_state(&mut self, ctx: &egui::Context) {
        log::debug!("[dd-gui] Hide：保留状态隐藏（下次唤起不复位）");
        self.hide(ctx);
        self.window.reset_on_show = false;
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
                    if self.window.visible {
                        self.hide(ctx);
                    } else {
                        self.show(ctx);
                    }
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
                            self.run_custom_command(&format!(
                                "{prefix}{kw}",
                                prefix = crate::aggregator::CUSTOM_ITEM_PREFIX
                            ));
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
mod tests {
    use super::*;
    use crate::test_support::{ctx, make_app, make_app_with};
    use std::sync::mpsc;
    use std::time::Instant;

    #[test]
    fn refresh_on_show_decision() {
        assert!(should_refresh_on_show(true, false), "用户唤起且空闲 → 刷新");
        assert!(!should_refresh_on_show(true, true), "聚合在途 → 不叠加");
        assert!(
            !should_refresh_on_show(false, false),
            "扩展 Hide 保留态 → 不刷新"
        );
        assert!(!should_refresh_on_show(false, true));
    }

    #[cfg(windows)]
    #[test]
    fn show_refreshes_even_when_cache_is_fresh() {
        let mut app = make_app();
        app.pool.aggregating = false;
        app.pool.aggregate_rx = None;
        app.pool.aggregation_completed_at = Some(Instant::now());
        app.window.visible = false;
        app.window.reset_on_show = true;

        app.show(&ctx());

        assert!(app.pool.aggregating, "每次用户唤起都应后台刷新");
        assert!(app.pool.aggregate_rx.is_some());
    }

    #[cfg(windows)]
    #[test]
    fn show_after_extension_hide_keeps_state_without_refresh() {
        let mut app = make_app();
        app.pool.aggregating = false;
        app.pool.aggregate_rx = None;
        app.pool.aggregation_completed_at = None;
        app.window.visible = false;
        app.window.reset_on_show = false;

        app.show(&ctx());

        assert!(!app.pool.aggregating, "扩展 Hide 保留态不触发刷新");
        assert!(app.pool.aggregate_rx.is_none());
    }

    /// 2026-12-03 真机反馈：滚到底部隐藏再开，列表应从顶部**直接**呈现，
    /// 而不是带动画从旧偏移滚回顶部 → show 复位时预约首帧偏移清零。
    #[cfg(windows)]
    #[test]
    fn show_reset_schedules_instant_scroll_top() {
        let mut app = make_app();
        app.window.visible = false;
        app.window.reset_on_show = true;
        app.window.scroll_reset_instant = false;

        app.show(&ctx());

        assert!(
            app.window.scroll_reset_instant,
            "用户主动唤起复位后，下一次列表绘制应立即把滚动偏移清零"
        );
    }

    /// 扩展 `Hide` 保留态不复位：滚动位置语义保持，不应预约强制回顶。
    #[cfg(windows)]
    #[test]
    fn show_keep_state_does_not_schedule_instant_scroll_top() {
        let mut app = make_app();
        app.window.visible = false;
        app.window.reset_on_show = false;
        app.window.scroll_reset_instant = false;

        app.show(&ctx());

        assert!(
            !app.window.scroll_reset_instant,
            "保留态唤起不得强制滚动回顶"
        );
    }

    /// 2026-12-07 真机反馈「启动后有一瞬间白色空白面板」：`show()` 必须挂起
    /// 亮窗闸门（cloak），等新尺寸的内容帧画满再揭开，否则同帧
    /// `Visible+InnerSize` 会先亮出未绘制的表面（实测 220ms 均匀灰白）。
    #[cfg(windows)]
    #[test]
    fn show_cloaks_window_until_sized_frame_painted() {
        let mut app = make_app();
        app.window.visible = false;
        app.window.show_cloak_pending = false;
        app.window.show_cloak_painted_frames = crate::app::SHOW_CLOAK_READY_FRAMES; // 上一轮的残留必须被清掉

        app.show(&ctx());

        assert!(app.window.visible, "应用态立即可见（ui() 需要绘制首帧）");
        assert!(
            app.window.show_cloak_pending,
            "唤起时必须挂起亮窗闸门，等新尺寸首帧 present 后再 cloak off"
        );
        assert_eq!(
            app.window.show_cloak_painted_frames, 0,
            "新一次唤起的「已画满帧数」必须复位，否则会立刻亮窗"
        );
    }

    #[cfg(windows)]
    #[test]
    fn hide_cancels_pending_show_cloak() {
        let mut app = make_app();
        app.window.visible = false;
        app.show(&ctx());
        assert!(app.window.show_cloak_pending);

        app.hide(&ctx());

        assert!(
            !app.window.show_cloak_pending,
            "隐藏时必须撤销在途亮窗闸门，避免隐藏后又 cloak off 点亮窗口"
        );
    }

    #[cfg(windows)]
    #[test]
    fn show_skips_refresh_while_aggregating() {
        let mut app = make_app();
        app.pool.aggregating = true;
        app.pool.aggregate_rx = None;
        app.window.visible = false;
        app.window.reset_on_show = true;

        app.show(&ctx());

        assert!(app.pool.aggregating, "在途聚合保持");
        assert!(app.pool.aggregate_rx.is_none(), "不得叠加第二次聚合");
    }

    /// R-15 验收单测（plan §5 R-15；2026-09-30 seq 协议后重写）：
    /// ① 启动注册失败（`ReRegistered{seq:0, false}`）→ 置「未注册」位 + 错误 toast；
    /// ② 热键线程死亡（`Died`）→ 置同一状态位；
    /// ③ 改绑确认成功（`ReRegistered{seq:1, true}`）→ 此时才写设置 + 复位（徽标消失）。
    #[test]
    fn r15_hotkey_failed_state_flags() {
        // ① 启动注册失败：seq=0 走启动分支。
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        assert!(!app.hotkeys.hotkey_unregistered);
        tx.send(HotkeyEvent::ReRegistered {
            seq: 0,
            ok: false,
            rolled_back: false,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert!(
            app.hotkeys.hotkey_unregistered,
            "启动注册失败应置「未注册」位"
        );
        assert!(app.overlay.toast.is_some(), "启动注册失败应出现错误 toast");

        // ② 热键线程死亡：同一状态位（无在途确认 → toast 提示口径）。
        tx.send(HotkeyEvent::Died).unwrap();
        app.poll_hotkey(&ctx());
        assert!(
            app.hotkeys.hotkey_unregistered,
            "线程死亡应置同一「未注册」位"
        );

        // ③ 改绑确认成功：设置在此刻才写入（此前保持旧值），徽标复位。
        app.apply_captured_hotkey(0b0010, 0x20); // 候选 Ctrl+Space（seq=1）
        assert!(app.hotkeys.hotkey_confirm.is_some());
        tx.send(HotkeyEvent::ReRegistered {
            seq: 1,
            ok: true,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(app.draft.settings.hotkey_mods, 0b0010, "确认成功才写设置");
        assert_eq!(app.draft.settings.hotkey_vk, 0x20);
        assert!(app.hotkeys.hotkey_confirm.is_none(), "确认完成应清在途态");
        assert!(
            !app.hotkeys.hotkey_unregistered,
            "重注册成功应复位「未注册」位"
        );
    }

    /// seq 配对回归（真机「冲突只拦截一次、第二次假成功」根治锚定，2026-09-30）：
    /// ① 过期/未知 seq 事件一律忽略（旧实现盲配的等价场景）；
    /// ② 在途确认收到**不匹配 seq** 的失败事件 → 忽略，设置不动、确认仍在途；
    /// ③ 匹配失败 → 行内失败态，设置不动（永不回滚写盘）；
    /// ④ 失败后重试同款候选 → 正常成功写设置（重试路径不腐蚀状态机）。
    #[test]
    fn hotkey_confirm_seq_pairing_rejects_stale_and_mismatched() {
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        let (old_mods, old_vk) = (app.draft.settings.hotkey_mods, app.draft.settings.hotkey_vk);

        // ① 未知 seq 的「假成功」：无在途确认 → 忽略，无任何状态变化。
        tx.send(HotkeyEvent::ReRegistered {
            seq: 9,
            ok: true,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(app.draft.settings.hotkey_mods, old_mods);
        assert!(app.hotkeys.hotkey_confirm.is_none());

        // ② 在途 seq=1，先到不匹配的 seq=2 失败事件（旧实现此处错位清快照）。
        app.apply_captured_hotkey(0b0010, 0x20);
        tx.send(HotkeyEvent::ReRegistered {
            seq: 2,
            ok: false,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert!(
            app.hotkeys.hotkey_confirm.is_some(),
            "不匹配事件不得清在途确认"
        );
        assert!(!app.hotkeys.hotkey_apply_failed, "不匹配事件不得置失败态");
        assert_eq!(app.draft.settings.hotkey_mods, old_mods, "设置不得提前变动");

        // ③ 匹配的失败事件：行内失败态（对话框开与否由 capturing 决定），
        //    设置不动——冲突组合永不落盘。
        tx.send(HotkeyEvent::ReRegistered {
            seq: 1,
            ok: false,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert!(app.hotkeys.hotkey_confirm.is_none());
        assert!(app.hotkeys.hotkey_apply_failed, "匹配失败应置行内失败态");
        assert_eq!(
            app.draft.settings.hotkey_mods, old_mods,
            "失败后设置保持旧值"
        );
        assert_eq!(app.draft.settings.hotkey_vk, old_vk);

        // ④ 重试（发号新 seq）→ 成功 → 写设置。
        app.apply_captured_hotkey(0b0010, 0x20);
        let retry_seq = app.hotkeys.hotkey_seq;
        tx.send(HotkeyEvent::ReRegistered {
            seq: retry_seq,
            ok: true,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(app.draft.settings.hotkey_mods, 0b0010, "重试成功应写设置");
        assert!(!app.hotkeys.hotkey_apply_failed);
    }

    /// 确认超时兜底：结果 2s 未回发（线程死亡且 Died 丢失等）→ 视同失败，
    /// 设置不动、失败态可见，可重新发起。
    #[test]
    fn hotkey_confirm_timeout_fails_without_touching_settings() {
        let (_tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        let old_mods = app.draft.settings.hotkey_mods;
        app.apply_captured_hotkey(0b0010, 0x20);
        // 回拨发起时刻，绕过真实 2s 等待。
        let confirm = app.hotkeys.hotkey_confirm.as_mut().unwrap();
        confirm.started = Instant::now() - super::super::HOTKEY_CONFIRM_TIMEOUT;
        app.poll_hotkey(&ctx());
        assert!(app.hotkeys.hotkey_confirm.is_none(), "超时应清在途确认");
        assert!(app.hotkeys.hotkey_apply_failed, "超时应置失败态");
        assert_eq!(app.draft.settings.hotkey_mods, old_mods, "超时不得写设置");
    }

    /// 双失败死角（2026-09-30 核查 #2）：改绑失败**且**旧键回滚也失败
    ///（`rolled_back=false`）→ 除改绑失败态外还须置 R-15「未注册」位——
    /// 此时实际无任何生效热键，设置页不得声称旧键仍生效。对照：回滚成功
    ///（`rolled_back=true`）不得误置「未注册」位。
    #[test]
    fn hotkey_failed_rollback_status_drives_unregistered_flag() {
        // 回滚也失败：改绑失败 + 未注册双置位，设置保持旧值。
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        let old_mods = app.draft.settings.hotkey_mods;
        app.apply_captured_hotkey(0b0010, 0x20);
        tx.send(HotkeyEvent::ReRegistered {
            seq: 1,
            ok: false,
            rolled_back: false,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert!(app.hotkeys.hotkey_apply_failed, "改绑失败应置行内失败态");
        assert!(
            app.hotkeys.hotkey_unregistered,
            "回滚也失败应置「未注册」位（当前无生效热键）"
        );
        assert_eq!(
            app.draft.settings.hotkey_mods, old_mods,
            "设置保持旧值不变形"
        );

        // 对照：回滚成功（常规冲突场景）不得误置「未注册」位。
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        app.apply_captured_hotkey(0b0010, 0x20);
        tx.send(HotkeyEvent::ReRegistered {
            seq: 1,
            ok: false,
            rolled_back: true,
        })
        .unwrap();
        app.poll_hotkey(&ctx());
        assert!(app.hotkeys.hotkey_apply_failed);
        assert!(
            !app.hotkeys.hotkey_unregistered,
            "旧键回滚成功 ≠ 无热键，不得置「未注册」位"
        );
    }

    /// Died 盲点（2026-09-30 核查 #3）：确认在途且对话框已关（如「恢复默认」
    /// 路径）时热键线程死亡 → 除作废在途确认 + 失败态外**恒有**错误 toast
    ///（原实现此场景完全无感知）。
    #[test]
    fn hotkey_died_with_pending_confirm_still_toasts() {
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        app.apply_captured_hotkey(0b0010, 0x20); // 捕获未开启 = 对话框已关
        assert!(app.hotkeys.hotkey_confirm.is_some());
        assert!(app.overlay.toast.is_none());
        tx.send(HotkeyEvent::Died).unwrap();
        app.poll_hotkey(&ctx());
        assert!(
            app.hotkeys.hotkey_confirm.is_none(),
            "线程死亡应作废在途确认"
        );
        assert!(app.hotkeys.hotkey_apply_failed, "在途确认应转行内失败态");
        assert!(app.hotkeys.hotkey_unregistered, "线程死亡应置「未注册」位");
        assert!(app.overlay.toast.is_some(), "对话框已关场景 toast 必须兜底");
    }

    /// 捕获期守卫（2026-09-30 真机「按键后界面隐藏」）：回落捕获模式下按
    /// 当前已注册组合键送达 Toggle → 捕获期必须忽略，不得切换面板；对照：
    /// 非捕获态 Toggle 照常切换。
    #[test]
    fn toggle_ignored_while_hotkey_capturing() {
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        app.window.visible = true;
        app.hotkeys.hotkey_capturing = true; // 对话框打开中（回落模式等价场景）
        tx.send(HotkeyEvent::Toggle).unwrap();
        app.poll_hotkey(&ctx());
        assert!(app.window.visible, "捕获期 Toggle 不得隐藏面板");
        assert!(
            app.hotkeys.hotkey_capturing,
            "捕获态必须存活（对话框不被销毁）"
        );

        // 对照：非捕获态 Toggle 正常切换（隐藏）。
        app.hotkeys.hotkey_capturing = false;
        tx.send(HotkeyEvent::Toggle).unwrap();
        app.poll_hotkey(&ctx());
        assert!(!app.window.visible, "非捕获态 Toggle 应照常隐藏面板");
    }

    /// 捕获接管热键事件（回落捕获下 Alt+Space 的录入路径）：捕获期落候选，
    /// 非捕获期的陈旧事件忽略——面板热键永远由 Toggle 驱动，不被录进设置。
    #[test]
    fn capture_combo_event_sets_pending_only_while_capturing() {
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);

        // 非捕获期：陈旧事件必须忽略。
        tx.send(HotkeyEvent::CaptureCombo { mods: 1, vk: 0x20 })
            .unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(app.hotkeys.hotkey_pending, None, "非捕获期不得落候选");

        // 捕获期：与钩子 Combo / egui Key 同语义——只记候选，不写设置。
        let old = (app.draft.settings.hotkey_mods, app.draft.settings.hotkey_vk);
        app.hotkeys.hotkey_capturing = true;
        tx.send(HotkeyEvent::CaptureCombo { mods: 1, vk: 0x20 })
            .unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(
            app.hotkeys.hotkey_pending,
            Some((1, 0x20)),
            "Alt+Space 应落候选"
        );
        assert_eq!(
            (app.draft.settings.hotkey_mods, app.draft.settings.hotkey_vk),
            old,
            "候选阶段设置不得变动（等保存确认）"
        );
    }

    /// 当前热键本就是 Alt+Space（默认值）时，接管热键无法重复注册——其
    /// WM_HOTKEY 以 Toggle 形式到达，捕获期须翻译成候选而非丢弃；当前热键
    /// 不是 Alt+Space 时 Toggle 仍照旧忽略（回落捕获下旧热键存活）。
    #[test]
    fn toggle_during_capture_records_alt_space_only_when_current() {
        let (tx, rx) = mpsc::channel();
        let mut app = make_app_with(rx);
        app.hotkeys.hotkey_capturing = true;
        // 夹具默认 = Alt+Space → Toggle 落候选。
        tx.send(HotkeyEvent::Toggle).unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(app.hotkeys.hotkey_pending, Some((1, 0x20)));

        // 当前热键改为 Ctrl+Space → 同一 Toggle 仅忽略，不改候选。
        app.hotkeys.hotkey_pending = None;
        app.draft.settings.hotkey_mods = 0b0010;
        tx.send(HotkeyEvent::Toggle).unwrap();
        app.poll_hotkey(&ctx());
        assert_eq!(
            app.hotkeys.hotkey_pending, None,
            "非 Alt+Space 旧热键仍应忽略"
        );
    }

    /// 捕获期守卫（2026-09-30 真机）：回落捕获下 Win/Alt+Space 拉起系统 UI
    /// 抢焦点 → 失焦自动隐藏必须豁免捕获期，不得销毁捕获态；对照：非捕获
    /// 期失焦照常隐藏。headless ctx 的 viewport().focused 恒 None = 未聚焦。
    #[test]
    fn focus_loss_hidden_while_hotkey_capturing() {
        let mut app = make_app();
        app.window.visible = true;
        app.window.ever_focused = true;
        app.hotkeys.hotkey_capturing = true;
        app.handle_focus_loss(&ctx());
        assert!(app.window.visible, "捕获期失焦不得自动隐藏面板");
        assert!(app.hotkeys.hotkey_capturing, "捕获态必须存活");

        // 对照：非捕获期失焦照常隐藏。
        app.hotkeys.hotkey_capturing = false;
        app.handle_focus_loss(&ctx());
        assert!(!app.window.visible, "非捕获期失焦应照常隐藏面板");
    }

    /// B 方案小修（2026-09-29）：捕获态不跨隐藏周期存活——`hide()` 复位捕获
    /// 标志并清钩子字段（真机 bug：捕获期按 Win → 开始菜单抢焦点 → 失焦
    /// hide → 再唤起仍卡在捕获提示态；hide 同时是 LL 钩子的逃生出口）。
    /// 注：不调用 `start_hotkey_capture`（会在 Windows 装真钩子），直接置场。
    #[test]
    fn hide_resets_hotkey_capture_state() {
        let mut app = make_app();
        app.hotkeys.hotkey_capturing = true;
        app.hotkeys.capture_started = Some(Instant::now());
        app.hide(&ctx());
        assert!(!app.hotkeys.hotkey_capturing, "hide 应复位捕获标志");
        assert!(
            app.hotkeys.capture_hook.is_none()
                && app.hotkeys.capture_rx.is_none()
                && app.hotkeys.capture_started.is_none(),
            "hide 应清空钩子守卫 / 事件端 / 超时基准"
        );
    }
}
