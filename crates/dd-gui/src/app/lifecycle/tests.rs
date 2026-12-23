#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::test_support::{ctx, make_app, make_app_with, make_app_with_settings};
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

    /// 2026-12-10 真机回归（780×700 面板）：在设置页隐藏时，隐藏路径不经
    /// `ui()` 的 settings_sized 帧间 diff（隐藏期 ui() 早返回），必须由
    /// `hide()` 自己把窗口收回根页几何；否则隐藏期就绪帧/快速路径按设置页
    /// 尺寸揭示，托盘「退出」还会把该尺寸当成用户拉伸写进 `panel_size`。
    #[test]
    fn hide_from_settings_restores_root_geometry() {
        // 不落搜索历史（`hide()` 会记账；避免单测触碰真实 history.json）
        let settings = crate::settings::Settings {
            record_search_history: false,
            ..Default::default()
        };
        let mut app = make_app_with_settings(settings);
        app.window.last_work_area = Some((1920.0, 1032.0));
        app.window.visible = true;
        app.open_settings();
        assert!(app.view.stack.current().is_settings);
        // 模拟「已按设置页尺寸调整」的窗口态
        app.window.settings_sized = true;
        app.window.shown_size = Some((650.0, 532.0));

        let ctx = ctx();
        app.hide(&ctx);

        assert!(!app.view.stack.current().is_settings, "复位应回 Root");
        assert!(!app.window.settings_sized, "几何应收回根页语义");
        assert_eq!(
            app.window.shown_size,
            Some((650.0, 532.0)),
            "参照必须是根页目标尺寸（1080p 11 行 532）"
        );
        assert_eq!(app.draft.settings.panel_size, None, "设置页几何不得落盘");

        // 命令顺序：MinInnerSize 必须先于 InnerSize（否则收缩被旧 min 顶住）
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear(); // 无后端消费纹理增量：丢弃前必须显式清空
        let cmds: Vec<egui::ViewportCommand> = out
            .viewport_output
            .values()
            .flat_map(|v| v.commands.iter().cloned())
            .collect();
        let min_at = cmds
            .iter()
            .position(|c| matches!(c, egui::ViewportCommand::MinInnerSize(_)));
        let size_at = cmds
            .iter()
            .position(|c| matches!(c, egui::ViewportCommand::InnerSize(_)));
        let (min_at, size_at) = (
            min_at.expect("应下发 MinInnerSize"),
            size_at.expect("应下发 InnerSize"),
        );
        assert!(min_at < size_at, "MinInnerSize 必须先发：{cmds:?}");
        assert!(
            matches!(
                cmds[size_at],
                egui::ViewportCommand::InnerSize(v) if (v.x - 650.0).abs() < 0.01 && (v.y - 532.0).abs() < 0.01
            ),
            "收缩目标应为根页尺寸：{cmds:?}"
        );
        assert!(
            matches!(
                cmds[min_at],
                egui::ViewportCommand::MinInnerSize(v) if (v.x - PANEL_MIN_W).abs() < 0.01 && (v.y - PANEL_MIN_H).abs() < 0.01
            ),
            "根页最小尺寸应回落全局下限：{cmds:?}"
        );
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
    /// 常驻窗口方案（v0.4 P0）下这是 fallback 路径，判据仍成立。
    #[cfg(windows)]
    #[test]
    fn show_arms_fallback_cloak_gate_and_marks_open() {
        let mut app = make_app();
        app.window.visible = false;
        app.window.show_cloak_pending = false;
        app.window.show_cloak_painted_frames = crate::app::SHOW_CLOAK_READY_FRAMES; // 上一轮的残留必须被清掉
        app.window.panel_open.store(false, Ordering::Relaxed);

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
        assert!(
            app.window.panel_open.load(Ordering::Relaxed),
            "D1：show() 必须写 panel_open（看门狗/热键线程的唯一真相）"
        );
    }

    #[cfg(windows)]
    #[test]
    fn hide_clears_pending_gate_and_keeps_cloaked() {
        let mut app = make_app();
        app.window.visible = false;
        app.show(&ctx());
        assert!(app.window.show_cloak_pending);

        app.hide(&ctx());

        assert!(
            !app.window.show_cloak_pending,
            "隐藏时必须撤销在途亮窗闸门（cloak 保持 on，不再 cloak off 点亮窗口）"
        );
        assert!(
            !app.window.panel_open.load(Ordering::Relaxed),
            "D1：hide() 必须清 panel_open，否则看门狗在隐藏期空转"
        );
        assert!(app.window.paint_hide_frame, "隐藏后必须预约就绪帧绘制");
        assert!(
            app.window.ready_dirty,
            "隐藏后必须置 ready_dirty（D10 保鲜）"
        );
    }

    /// D4：用户主动隐藏时，外观复位必须**前置到 hide 末尾**——就绪帧要是
    /// 「下次唤起第一眼该看到的样子」，否则快速路径揭开时会看到上次的查询
    /// 结果跳变（空白→填充才是预期观感）。
    #[cfg(windows)]
    #[test]
    fn hide_frontloads_appearance_reset() {
        let mut app = make_app();
        app.window.visible = true;
        app.draft.settings.record_search_history = false; // 测试不落盘用户历史
        app.open_settings();
        app.view.stack.root_mut().list.set_query("残留查询");
        app.window.scroll_follow = false;
        app.window.reset_on_show = true;

        app.hide(&ctx());

        assert!(
            !app.view.stack.current().is_settings,
            "用户隐藏后页面栈必须回 Root（就绪帧=首页）"
        );
        assert!(
            app.view.stack.root_mut().list.query().is_empty(),
            "用户隐藏后查询必须清空（就绪帧=空白首页）"
        );
        assert!(app.window.scroll_follow, "滚动跟随必须恢复");
        assert!(
            app.window.scroll_reset_instant,
            "就绪帧绘制时滚动偏移必须直接归零（不留动画）"
        );
        assert!(app.window.reset_on_show);
    }

    /// D4 对照：扩展 `Hide` 保留状态——不得前置复位，就绪帧应原样保留当前
    /// 查询与页面栈；`reset_on_show` 保持 false（下次唤起不复位）。
    #[cfg(windows)]
    #[test]
    fn hide_keep_state_preserves_appearance() {
        let mut app = make_app();
        app.window.visible = true;
        app.draft.settings.record_search_history = false; // 测试不落盘用户历史
        app.view.stack.root_mut().list.set_query("保留查询");
        app.window.reset_on_show = false;

        app.hide_keep_state(&ctx());

        assert_eq!(
            app.view.stack.root_mut().list.query(),
            "保留查询",
            "扩展 Hide 保留态不得清空查询"
        );
        assert!(!app.window.reset_on_show, "保留态：下次唤起不复位");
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
        confirm.started = Instant::now() - super::super::super::HOTKEY_CONFIRM_TIMEOUT;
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

    /// DDRUN_STAY_VISIBLE（2026-12-15 调试/自动化）：失焦不隐藏。
    /// 标准语义下截图 / AX 扫描 / 点击注入一夺焦，面板就藏起来并停止重绘，
    /// 自动化再也看不到它；开关打开后失焦路径直接返回。
    #[test]
    fn stay_visible_suppresses_focus_loss_hide() {
        let mut app = make_app();
        app.window.visible = true;
        app.window.ever_focused = true;
        app.window.stay_visible = true;

        app.handle_focus_loss(&ctx());

        assert!(app.window.visible, "常驻可见模式下失焦不得隐藏面板");
        assert!(
            app.window.last_focus_loss_hide.is_none(),
            "未发生隐藏就不该留「刚因失焦隐藏」的时间戳（否则托盘 Toggle 会误判）"
        );

        // 对照：关掉开关即恢复标准语义。
        app.window.stay_visible = false;
        app.handle_focus_loss(&ctx());
        assert!(!app.window.visible, "开关关闭后失焦照常隐藏");
    }

    /// DDRUN_STAY_VISIBLE：`show()` 不挂 cloak 亮窗闸门，窗口立即可见。
    #[test]
    fn stay_visible_skips_cloak_gate_on_show() {
        let mut app = make_app();
        app.window.stay_visible = true;
        app.window.visible = false;
        app.window.show_cloak_pending = false;

        app.show(&ctx());

        assert!(app.window.visible, "常驻可见模式下唤起即可见");
        assert!(
            !app.window.show_cloak_pending,
            "常驻可见模式不得挂起亮窗闸门（自动化盯不住 cloak 期间的窗口）"
        );

        // 对照：标准语义仍挂闸门等首帧。
        let mut app2 = make_app();
        app2.window.visible = false;
        app2.show(&ctx());
        assert!(
            app2.window.show_cloak_pending,
            "默认（未开开关）仍走 cloak 闸门"
        );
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
