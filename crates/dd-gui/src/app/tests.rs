#[cfg(test)]
mod legacy_hide_tests {
    /// §11 回滚开关取值口径：只有明确关闭值才算关闭，避免 `=false` 误开。
    #[test]
    fn legacy_flag_parsing() {
        for off in ["", "0", " false ", "FALSE"] {
            assert!(!super::super::legacy_flag_truthy(off), "{off:?} 应为关闭");
        }
        for on in ["1", "true", "yes", " 1 "] {
            assert!(super::super::legacy_flag_truthy(on), "{on:?} 应为开启");
        }
    }
}

#[cfg(test)]
mod appearance_epoch_tests {
    /// D6：外观指纹只随外观设置变，不随逐帧抖动；变化时才作废就绪帧。
    #[test]
    fn fingerprint_is_stable_until_appearance_changes() {
        let app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        let fp = app.appearance_fp_for_test(&ctx);
        assert_eq!(fp, app.appearance_fp_for_test(&ctx), "同帧两次取样必须一致");
        let mut changed = crate::test_support::make_app();
        changed.draft.settings.density = crate::settings::ListDensity::Compact;
        assert_ne!(fp, changed.appearance_fp_for_test(&ctx), "密度档必须进指纹");
        let mut tinted = crate::test_support::make_app();
        tinted.draft.settings.material_opacity =
            tinted.draft.settings.material_opacity.wrapping_add(1);
        assert_ne!(
            fp,
            tinted.appearance_fp_for_test(&ctx),
            "材质不透明度必须进指纹"
        );
    }

    /// D6：变化 → 递增 READY_EPOCH + 作废就绪帧 + 隐藏期预约重画。
    #[test]
    fn change_bumps_epoch_and_drops_ready_frame() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        app.window.visible = false;
        app.sync_appearance_epoch(&ctx); // 首帧登记基线
        let base = crate::fast_path::ready_epoch();
        app.window
            .fast
            .publish_ready((650, 532), base, ctx.pixels_per_point());
        app.window.ready_frame = Some((650, 532));
        // 未变化：不推进、不作废
        app.sync_appearance_epoch(&ctx);
        assert_eq!(crate::fast_path::ready_epoch(), base);
        assert!(app.window.fast.has_ready());
        // 变化：推进 + 作废 + 预约重画
        app.draft.settings.density = crate::settings::ListDensity::Compact;
        app.sync_appearance_epoch(&ctx);
        assert_ne!(crate::fast_path::ready_epoch(), base);
        assert!(!app.window.fast.has_ready());
        assert_eq!(app.window.ready_frame, None);
        assert!(app.window.ready_dirty);
    }
}

#[cfg(test)]
mod size_tests {
    use super::super::*;

    fn assert_close(a: (f32, f32), b: (f32, f32)) {
        assert!(
            (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01,
            "{a:?} != {b:?}"
        );
    }

    // F2：尺寸推导函数新增 row_h 参数（密度档）。测试便捷包装 = 标准档 40
    // （F2 前唯一行为）；本地定义遮蔽 `use super::super::*` 的 glob 导入。
    fn root_panel_size(work: Option<(f32, f32)>, remembered: Option<(u32, u32)>) -> (f32, f32) {
        super::super::root_panel_size(work, remembered, crate::theme::ROW_H)
    }
    fn settings_panel_size(work: Option<(f32, f32)>, remembered: Option<(u32, u32)>) -> (f32, f32) {
        super::super::settings_panel_size(work, remembered, crate::theme::ROW_H)
    }
    fn base_height_for_workarea(work_h: f32) -> f32 {
        super::super::base_height_for_workarea(work_h, crate::theme::ROW_H)
    }

    #[test]
    fn baseline_used_when_workarea_plentiful() {
        // G1（B8 修订）：无记忆值时基准高按工作区推导（宽恒基准 650）——
        // 1080p → 11 行 532；2K / 4K → 12 行上限 572
        assert_close(
            root_panel_size(Some((1920.0, 1040.0)), None),
            (650.0, 532.0),
        );
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), None),
            (650.0, 572.0),
        );
        assert_close(
            root_panel_size(Some((3840.0, 2160.0)), None),
            (650.0, 572.0),
        );
        // 800×600 小本屏：可用区 (784, 584) → 9 行下限 452 原样容纳
        assert_close(root_panel_size(Some((800.0, 600.0)), None), (650.0, 452.0));
    }

    #[test]
    fn remembered_used_over_baseline() {
        // G2：有记忆值且工作区充裕 → 用记忆值
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), Some((900, 700))),
            (900.0, 700.0),
        );
        // 无 work area 信息（取不到显示器）→ 不 clamp 原样返回
        assert_close(root_panel_size(None, Some((900, 700))), (900.0, 700.0));
        assert_close(root_panel_size(None, None), (APP_W, APP_H));
    }

    #[test]
    fn workarea_insufficient_shrinks_proportionally() {
        // G1：工作区不足 → 等比收缩（每轴留 16 边距）。
        // B8 起无记忆值时基准高先按工作区推导（本组样本均落 9 行下限 452）。
        // work (660, 470)：推导 rows=(454−92)×0.5÷40=4.525 → 9 行 → 基准 452；
        // 可用 (644, 454)；scale = min(644/650=0.99077, 454/452=1.00442)
        //   = 0.99077 → (644.0, 447.83)（宽先触界）
        assert_close(
            root_panel_size(Some((660.0, 470.0)), None),
            (644.0, 452.0 * 644.0 / 650.0),
        );
        // (700, 470)：基准 452；可用 (684, 454)；scale = min(1.0523, 1.0044) = 1.0
        //   → 未缩（宽 684≥650 且高 454≥452）
        assert_close(root_panel_size(Some((700.0, 470.0)), None), (650.0, 452.0));
        // 真高度触界 (660, 456)：推导基准 452；可用 (644, 440)；
        // scale = min(0.99077, 440/452) = 0.97345 → (632.74, 440.0)
        assert_close(
            root_panel_size(Some((660.0, 456.0)), None),
            (650.0 * 0.97345, 452.0 * 0.97345),
        );
        // 记忆值超屏同样等比收缩：work (800,800)，记忆 (900,700)
        // 可用 (784,784)；scale = 784/900 = 0.87111 → (784, 609.78)
        assert_close(
            root_panel_size(Some((800.0, 800.0)), Some((900, 700))),
            (784.0, 700.0 * 784.0 / 900.0),
        );
    }

    #[test]
    fn min_size_wins_on_tiny_workarea() {
        // G3：极小工作区 → 下限 460×400 恒成立（允许超出工作区）
        assert_close(root_panel_size(Some((470.0, 410.0)), None), (460.0, 400.0));
        assert_close(root_panel_size(Some((100.0, 100.0)), None), (460.0, 400.0));
    }

    #[test]
    fn settings_size_is_max_of_baseline_and_root() {
        // G4：未拉伸 → 设置页 = 780×700（2026-09-30 尺寸优化后基准）
        assert_close(
            settings_panel_size(Some((2560.0, 1440.0)), None),
            (780.0, 700.0),
        );
        // 根页拉伸 (900,700) → max(780×700, 900×700) = 900×700（不缩小）
        assert_close(
            settings_panel_size(Some((2560.0, 1440.0)), Some((900, 700))),
            (900.0, 700.0),
        );
        // 设置页超屏等比收缩 + 下限成立
        assert_close(
            settings_panel_size(Some((600.0, 700.0)), None),
            (584.0, 700.0 * 584.0 / 780.0),
        );
        assert_close(
            settings_panel_size(Some((100.0, 100.0)), None),
            (460.0, 400.0),
        );
    }

    #[test]
    fn clamp_baseline_itself_is_noop_on_plentiful() {
        assert_close(
            clamp_to_workarea(650.0, 420.0, 1920.0, 1040.0),
            (650.0, 420.0),
        );
    }

    #[test]
    fn min_size_follows_page_semantics() {
        // 设置页：min = 本页 clamp 后有效尺寸（面板拉不小）
        assert_eq!(panel_min_size(true, (780.0, 700.0)), (780.0, 700.0));
        // 根页：恢复全局下限（460×400），与目标尺寸无关
        assert_eq!(
            panel_min_size(false, (650.0, 532.0)),
            (PANEL_MIN_W, PANEL_MIN_H)
        );
        assert_eq!(
            panel_min_size(false, (900.0, 640.0)),
            (PANEL_MIN_W, PANEL_MIN_H)
        );
    }

    /// 2026-12-10 真机回归：设置页 780×700 曾被当成用户拉伸写进 `panel_size`，
    /// 根页此后永久按设置页尺寸打开（且因 root = max 恒等，尺寸差消失而固化）。
    #[test]
    fn settings_geometry_is_never_remembered() {
        let root = Some((650.0, 532.0));
        let settings = Some((780.0, 700.0));
        // ① 窗口恰为设置页尺寸（resize 未落地 / 被旧 min 顶住）→ 不落盘
        assert_eq!(
            size_memory_write(root, Some((780.0, 700.0)), settings, false),
            None
        );
        // ② 窗口仍处于设置页几何（隐藏后尚未收回根页尺寸）→ 不落盘
        assert_eq!(
            size_memory_write(root, Some((900.0, 640.0)), settings, true),
            None
        );
        // ③ 未偏离程序设定值 = 用户未拉伸 → 不落盘
        assert_eq!(size_memory_write(root, root, settings, false), None);
        // ④ 用户真拉伸 → 落盘取整值
        assert_eq!(
            size_memory_write(root, Some((900.0, 640.4)), settings, false),
            Some(Some((900, 640)))
        );
        // ⑤ 缩回基准 → 清除记忆（「从未拉伸」语义）
        assert_eq!(
            size_memory_write(root, Some((APP_W, APP_H)), settings, false),
            Some(None)
        );
        // ⑥ 参照缺失 → 跳过（本进程尚未 show / 取不到 inner_rect）
        assert_eq!(
            size_memory_write(None, Some((900.0, 640.0)), settings, false),
            None
        );
        assert_eq!(size_memory_write(root, None, settings, false), None);
    }

    #[test]
    fn base_height_derives_rows_from_workarea() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} != {b}");
        // B8：无记忆值时基准高按工作区推导（avail_h = work_h − 16）
        // 1080p（工作区 1040）：(1024−92)×0.5÷40 = 11.65 → 11 行 → 532
        close(base_height_for_workarea(1040.0), 532.0);
        // 1440p / 4K（充裕）：12 行上限 → 572
        close(base_height_for_workarea(1400.0), 572.0);
        close(base_height_for_workarea(2100.0), 572.0);
        // 768 小屏（工作区 728）：7.75 → 9 行下限 → 452
        close(base_height_for_workarea(728.0), 452.0);
        // 极小工作区：同样落 9 行下限（最终由 clamp 兜底 460×400）
        close(base_height_for_workarea(120.0), 452.0);
        // 派生接入根页：无记忆值 + 充裕屏 → (650, 572)
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), None),
            (650.0, 572.0),
        );
        // 记忆值优先：推导不参与
        assert_close(
            root_panel_size(Some((2560.0, 1440.0)), Some((650, 440))),
            (650.0, 440.0),
        );
    }

    #[test]
    fn base_height_follows_density_row_h() {
        // F2：行高随密度档联动。工作区 1040 → avail 1024 → 折算空间 466：
        // 紧凑 36 → floor(466/36)=12 行 → 524；宽松 44 → floor(466/44)=10 行 → 532。
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} != {b}");
        close(
            super::super::base_height_for_workarea(
                1040.0,
                crate::theme::ListMetrics::of(crate::settings::ListDensity::Compact).row_h,
            ),
            524.0,
        );
        close(
            super::super::base_height_for_workarea(
                1040.0,
                crate::theme::ListMetrics::of(crate::settings::ListDensity::Relaxed).row_h,
            ),
            532.0,
        );
    }

    // ── Ctrl+F 一键直达（2026-09-19，方案 §3/§6.1 A-CF-01~07）─────────────

    /// 注入一个「按下」键事件（headless：直接写 input 事件队列）。
    fn press_key(ctx: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            })
        });
    }

    /// A-CF-01：Root 页 `Ctrl+F` → 进文件搜索页、栈深 2、Root 查询带入、
    /// 页标题为宿主本地化文案（不得泄漏原始 `page_id`）。
    #[test]
    fn ctrl_f_from_root_opens_file_search_page() {
        let mut app = crate::test_support::make_app();
        app.pool.exts.push(crate::test_support::dying_ext(
            super::super::FILE_SEARCH_EXT_ID,
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("报告".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.depth(),
            2,
            "Ctrl+F 应推入一页（Root + 文件搜索）"
        );
        let page = app.view.stack.current();
        assert_eq!(
            page.page_id.as_deref(),
            Some(super::super::FILE_SEARCH_PAGE_ID)
        );
        assert_eq!(page.list.query(), "报告", "Root 查询应带入页内搜索框");
        assert!(!page.title.is_empty());
        assert_ne!(
            page.title,
            super::super::FILE_SEARCH_PAGE_ID,
            "页标题必须是本地化文案，不得是原始 page_id（placeholder 会泄漏 id）"
        );
    }

    /// A-CF-02：已在文件搜索页再按 `Ctrl+F` → 栈深不变、已输入内容不变。
    #[test]
    fn ctrl_f_in_file_search_page_is_idempotent() {
        let mut app = crate::test_support::make_app();
        app.pool.exts.push(crate::test_support::dying_ext(
            super::super::FILE_SEARCH_EXT_ID,
        ));
        app.view.stack.push(crate::navigation::PageState::nested(
            super::super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abc".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "幂等：不重复进页");
        assert_eq!(
            app.view.stack.current().list.query(),
            "abc",
            "已输入内容保留"
        );
    }

    /// A-CF-03：从其他嵌套页 `Ctrl+F` → 收敛到 Root 之上单页（栈深 2）、
    /// 且**不带入**该页 query。
    #[test]
    fn ctrl_f_from_nested_page_converges_stack_and_drops_query() {
        let mut app = crate::test_support::make_app();
        app.pool.exts.push(crate::test_support::dying_ext(
            super::super::FILE_SEARCH_EXT_ID,
        ));
        app.view.stack.push(crate::navigation::PageState::nested(
            "other.page",
            "别页",
            "com.ddrun.calc",
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("789".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.depth(),
            2,
            "其他页进入也收敛为 Root + 文件搜索"
        );
        assert_eq!(
            app.view.stack.current().page_id.as_deref(),
            Some(super::super::FILE_SEARCH_PAGE_ID)
        );
        assert_eq!(
            app.view.stack.current().list.query(),
            "",
            "其他页的 query 语义属于该页，不得当作文件搜索词"
        );
    }

    /// A-CF-04：无修饰 `F` 不触发进页（保持既有键位语义）。
    #[test]
    fn plain_f_does_not_open_file_search() {
        let mut app = crate::test_support::make_app();
        app.pool.exts.push(crate::test_support::dying_ext(
            super::super::FILE_SEARCH_EXT_ID,
        ));
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::NONE);
        app.handle_keys(&ctx);
        assert!(app.view.stack.at_root(), "无修饰 F 不得进页");
    }

    /// A-CF-05：扩展缺失（未加载）时 `Ctrl+F` → 不进页 + Error Toast。
    #[test]
    fn ctrl_f_without_extension_shows_toast_and_stays() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::F, egui::Modifiers::CTRL);
        app.handle_keys(&ctx);

        assert!(app.view.stack.at_root(), "扩展不可用不得产生空页");
        let toast = app.overlay.toast.as_ref().expect("应给出明确失败反馈");
        assert!(
            toast.message.contains("文件搜索") || toast.message.contains("File Search"),
            "Toast 文案应指明文件搜索不可用：{}",
            toast.message
        );
    }

    // ── 退格键回归（2026-09-23）────────────────────────────────────────
    // B2 引入 `backspace_go_back` 时，把 Backspace 在 `handle_keys` 开头无条件
    // `consume_key`，导致默认关时输入框也收不到退格 —— 文件搜索页无法删除已
    // 输入内容。以下三例锁定修复后的语义：仅「开关开 + 嵌套页 + 空查询」才消费。

    /// 判定某键的「按下」事件是否仍在 input 队列中（未被 `consume_key` 移除）。
    fn key_still_in_queue(ctx: &egui::Context, key: egui::Key) -> bool {
        ctx.input(|i| {
            i.events.iter().any(|e| match e {
                egui::Event::Key {
                    pressed: true,
                    key: k,
                    ..
                } => *k == key,
                _ => false,
            })
        })
    }

    fn press_text(ctx: &egui::Context, text: &str) {
        ctx.input_mut(|i| i.events.push(egui::Event::Text(text.to_owned())));
    }

    fn text_still_in_queue(ctx: &egui::Context, text: &str) -> bool {
        ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == text))
        })
    }

    /// 默认关（`backspace_go_back=false`）：Backspace **不消费** → 留在事件队列
    /// 交给 FilterBox 的 TextEdit 删字；且不得返回。
    #[test]
    fn backspace_not_consumed_when_go_back_disabled() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            super::super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abc".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "默认关：退格不得返回");
        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "默认关时 Backspace 必须留给输入框（不得被 consume_key 吞掉）"
        );
    }

    /// 开关开 + 嵌套页 + 搜索框为空：Backspace 被消费并返回上一级。
    #[test]
    fn backspace_go_back_enabled_nested_empty_pops() {
        let mut app = crate::test_support::make_app();
        app.draft.settings.backspace_go_back = true;
        app.view.stack.push(crate::navigation::PageState::nested(
            super::super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "嵌套页空查询：退格应返回上一级");
        assert!(
            !key_still_in_queue(&ctx, egui::Key::Backspace),
            "返回时 Backspace 应被消费（不穿透到输入框）"
        );
    }

    /// 开关开但搜索框**非空**：不得返回，Backspace 留给输入框删字。
    #[test]
    fn backspace_go_back_enabled_but_query_nonempty_keeps_editing() {
        let mut app = crate::test_support::make_app();
        app.draft.settings.backspace_go_back = true;
        app.view.stack.push(crate::navigation::PageState::nested(
            super::super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query("abcd".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::NONE);
        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "非空查询：退格不得返回");
        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "非空查询时 Backspace 必须留给输入框"
        );
    }

    #[test]
    fn ctrl_backspace_not_consumed_off_file_search_page() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::CTRL);

        app.handle_keys(&ctx);

        assert!(
            key_still_in_queue(&ctx, egui::Key::Backspace),
            "非文件搜索页的 Ctrl+Backspace 必须留给 TextEdit"
        );
    }

    #[test]
    fn ctrl_backspace_on_file_search_page_consumed_and_backs_path() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            super::super::FILE_SEARCH_PAGE_ID,
            "文件搜索",
            super::super::FILE_SEARCH_EXT_ID,
            Vec::new(),
        ));
        app.view
            .stack
            .current_mut()
            .list
            .set_query(r"C:\Windows\System".to_string());
        let ctx = crate::test_support::ctx();
        press_key(&ctx, egui::Key::Backspace, egui::Modifiers::CTRL);

        app.handle_keys(&ctx);

        assert!(
            !key_still_in_queue(&ctx, egui::Key::Backspace),
            "文件搜索页应消费 Ctrl+Backspace"
        );
        assert_eq!(
            app.view.stack.current().list.query(),
            r"C:\Windows\",
            "文件搜索页应回退最后一段路径"
        );
    }

    #[test]
    fn question_mark_empty_root_opens_help_and_consumes_text() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(
            app.view.stack.current().page_id.as_deref(),
            Some(super::super::help_page::HELP_PAGE_ID),
            "空根页的 ? 应打开速查页"
        );
        assert!(!text_still_in_queue(&ctx, "?"), "打开速查页后 ? 不得再上屏");
    }

    #[test]
    fn question_mark_nonempty_root_query_remains_text() {
        let mut app = crate::test_support::make_app();
        app.view
            .stack
            .current_mut()
            .list
            .set_query("report".to_string());
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "非空根页不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "非空根页的 ? 必须留给 TextEdit"
        );
    }

    #[test]
    fn question_mark_nested_page_remains_text() {
        let mut app = crate::test_support::make_app();
        app.view.stack.push(crate::navigation::PageState::nested(
            "nested.page",
            "嵌套页",
            "com.example.nested",
            Vec::new(),
        ));
        let ctx = crate::test_support::ctx();
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 2, "嵌套页不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "嵌套页的 ? 必须留给 TextEdit"
        );
    }

    #[test]
    fn question_mark_ime_composition_remains_text() {
        let mut app = crate::test_support::make_app();
        let ctx = crate::test_support::ctx();
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
                text: "?组词".to_string(),
                active_range_chars: None,
            }));
        });
        press_text(&ctx, "?");

        app.handle_keys(&ctx);

        assert_eq!(app.view.stack.depth(), 1, "IME 组词期不得打开速查页");
        assert!(
            text_still_in_queue(&ctx, "?"),
            "IME 组词期的 ? 必须留给 TextEdit"
        );
    }

    /// 纯决策：仅 Root 带入；首尾空白 trim；**不做前缀剥离**（`f ` 已是普通搜索
    /// 词）；空 / 仅空白 → 空查询进页。
    #[test]
    fn ctrl_f_query_source_rules() {
        use super::super::file_search_source_query as q;
        assert_eq!(q(true, "报告"), Some("报告".to_string()));
        assert_eq!(
            q(true, "f 测试"),
            Some("f 测试".to_string()),
            "前缀语义已移除：`f ` 开头也原样带入"
        );
        assert_eq!(q(true, " 报告 "), Some("报告".to_string()));
        assert_eq!(q(false, "报告"), None, "非 Root 不带入");
        assert_eq!(q(true, ""), None);
        assert_eq!(q(true, "   "), None);
    }

    /// R-17：设置保存失败**每会话只提醒一次**——① 首次失败弹错误 toast + 置位；
    /// ② toast 过期后再次失败不重复弹（V-2「恰出现一次、不重复轰炸」）；
    /// ③ 成功路径静默（正常保存无 toast，回归锚定）；flag 会话内不复位。
    #[test]
    fn r17_settings_save_failure_toasts_once_per_session() {
        let mut app = crate::test_support::make_app();
        assert!(!app.draft.settings_save_warned);

        // ① 首次失败：错误 toast（settings_save_fail 键文案）+ 置位
        app.report_settings_save_failure(false);
        assert!(app.draft.settings_save_warned, "首次失败应置一次性提醒位");
        {
            let t = app.overlay.toast.as_ref().expect("首次失败应有错误 toast");
            assert_eq!(t.kind, toast_state::ToastKind::Error, "失败口径 = Error");
            assert!(
                t.message.contains("设置保存失败") || t.message.contains("Failed to save settings"),
                "文案应取 toast.settings_save_fail（zh/en），实得：{}",
                t.message
            );
        }

        // ② toast 过期清掉后再失败：不重复弹
        app.overlay.toast = None;
        app.report_settings_save_failure(false);
        assert!(app.overlay.toast.is_none(), "已提醒过不得重复轰炸");

        // ③ 成功：静默，flag 不动
        app.report_settings_save_failure(true);
        assert!(app.overlay.toast.is_none(), "成功路径不应有 toast");
        assert!(app.draft.settings_save_warned, "flag 每会话不复位");
    }
}

/// 2026-11-22（真机腿抓出的第二处同类缺陷）：`FILE_SEARCH_EXT_ID` 必须与内置
/// 注册表的 `id` 逐字一致——N12 的宿主键位门控与 conformance 的 `section`
/// 断言都曾误写成不存在的 `com.ddrun.search`，导致整条链路静默失效。
/// 2026-12-25：文件搜索并入内置 in-process，事实源改为 `dd_ext::builtins::builtin_specs()`
/// （Windows 注册、其余平台不注册）。
#[cfg(test)]
mod file_search_id_tests {
    use super::super::*;

    #[test]
    fn file_search_ext_id_matches_builtin_spec() {
        assert_eq!(FILE_SEARCH_EXT_ID, "com.ddrun.filesearch");
        assert_eq!(
            FILE_SEARCH_PAGE_ID, "files.results",
            "页 id 与 builtins::filesearch 对齐"
        );
        let specs = dd_ext::builtins::builtin_specs();
        let found = specs.iter().find(|s| s.id == FILE_SEARCH_EXT_ID);
        if cfg!(windows) {
            let spec = found.expect("Windows 内置表应含文件搜索");
            assert!(spec.pages.is_some(), "文件搜索须带 get_items 页面");
        } else {
            assert!(found.is_none(), "非 Windows 内置表不含文件搜索");
        }
    }

    /// 2026-12-08 走查缺陷：`pool.trust` 是聚合期快照，sidecar 在池外被替换后
    /// 页面仍显示旧判定。切进「扩展」栏必须重算判定表（不重聚合）。
    #[test]
    fn entering_extensions_refreshes_stale_trust_map() {
        let mut app = crate::test_support::make_app();
        app.pool.exts = vec![crate::test_support::dying_ext("com.example.stale")];
        app.pool.trust.clear();
        app.set_settings_category(SettingsCategory::Extensions);
        assert!(
            app.pool.trust.contains_key("com.example.stale"),
            "进入扩展栏必须重算信任表，否则用户看不到「允许」"
        );
    }

    /// 切到别的栏目不得顺手重算（避免每帧 / 每次切页做哈希）。
    #[test]
    fn other_categories_leave_trust_map_alone() {
        let mut app = crate::test_support::make_app();
        app.pool.exts = vec![crate::test_support::dying_ext("com.example.stale")];
        app.pool.trust.clear();
        app.set_settings_category(SettingsCategory::General);
        assert!(app.pool.trust.is_empty(), "非扩展栏目不应触发重判");
    }
}
