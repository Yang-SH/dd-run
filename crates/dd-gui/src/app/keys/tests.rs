use super::*;

/// R-21：系统常用/保留组合黑名单——方案三组合（Ctrl+Esc / Ctrl+Shift+Esc /
/// Alt+F4）逐一命中；非名单组合（含默认热键 Alt+Space 与 Win+D 类）不误报
/// （回归：非黑名单组合捕获流程零新增警示）。Alt+Space 另由
/// `is_menu_takeover_combo` 给中性接管说明。
#[test]
fn r21_hotkey_blacklist_matches() {
    // 正例：方案黑名单三组合（修饰键掩码：0x1=Alt 0x2=Ctrl 0x4=Shift 0x8=Win）。
    assert!(PaletteApp::is_system_reserved_combo(0x2, 0x1B), "Ctrl+Esc");
    assert!(
        PaletteApp::is_system_reserved_combo(0x6, 0x1B),
        "Ctrl+Shift+Esc"
    );
    assert!(PaletteApp::is_system_reserved_combo(0x1, 0x73), "Alt+F4");
    // 负例：Win+D（方案指名的非名单组合）。
    assert!(!PaletteApp::is_system_reserved_combo(0x8, 0x44), "Win+D");
    // 负例：默认热键 Alt+Space（捕获默认路径不得出现保留组合警示）。
    assert!(
        !PaletteApp::is_system_reserved_combo(
            crate::settings::HOTKEY_MODS_DEFAULT,
            crate::settings::HOTKEY_VK_DEFAULT
        ),
        "Alt+Space 是默认热键，不应命中黑名单"
    );
    // 负例：修饰键子集不误报（Shift+Esc / Ctrl+Alt+P / Alt+）。
    assert!(
        !PaletteApp::is_system_reserved_combo(0x4, 0x1B),
        "Shift+Esc"
    );
    assert!(
        !PaletteApp::is_system_reserved_combo(0x3, 0x50),
        "Ctrl+Alt+P"
    );
    assert!(!PaletteApp::is_system_reserved_combo(0x1, 0x45), "Alt+E");
}

/// 默认组合 Alt+Space 的接管说明判定：精确纯 Alt + Space 才命中；
/// Ctrl+Space / Alt+Shift+Space / Alt+F4 不误报，且已移出 R-21 黑名单。
#[test]
fn alt_space_menu_takeover_detection() {
    assert!(PaletteApp::is_menu_takeover_combo(0x1, 0x20), "Alt+Space");
    assert!(!PaletteApp::is_menu_takeover_combo(0x2, 0x20), "Ctrl+Space");
    assert!(
        !PaletteApp::is_menu_takeover_combo(0x5, 0x20),
        "Alt+Shift+Space"
    );
    assert!(!PaletteApp::is_menu_takeover_combo(0x1, 0x73), "Alt+F4");
    assert!(
        !PaletteApp::is_system_reserved_combo(0x1, 0x20),
        "Alt+Space 已移出黑名单"
    );
}

/// 捕获接管热键注册决策：捕获期且当前热键不是「已注册的 Alt+Space」才
/// 注册——与自身重复注册会被 Windows 拒绝（ERROR_HOTKEY_ALREADY_REGISTERED），
/// 该场景由 Toggle 翻译候选；当前组合是 Alt+Space 但启动注册失败时仍须
/// 注册接管键（否则无 Toggle 可翻译）；非捕获期一律不注册。
#[test]
fn capture_sink_registration_policy() {
    // 当前 Ctrl+Space（已注册）→ 需接管键才能录 Alt+Space。
    assert!(PaletteApp::should_register_capture_sink(
        true, 0b0010, 0x20, false
    ));
    // 当前已是 Alt+Space 且注册成功 → 不重复注册，Toggle 分支负责翻译。
    assert!(!PaletteApp::should_register_capture_sink(
        true, 0b0001, 0x20, false
    ));
    // 当前也就是 Alt+Space，但启动注册失败（被占用/线程死亡）→ 必须
    // 注册接管键，此时没有 Toggle 可翻译（真机 2026-11-23 场景）。
    assert!(PaletteApp::should_register_capture_sink(
        true, 0b0001, 0x20, true
    ));
    // Alt+Shift+Space（非纯 Alt）不属 takeover，仍可注册接管键。
    assert!(PaletteApp::should_register_capture_sink(
        true, 0b0101, 0x20, false
    ));
    // 非捕获期一律不注册（命令发得再晚也会注销，不留全局副作用）。
    assert!(!PaletteApp::should_register_capture_sink(
        false, 0b0010, 0x20, false
    ));
    assert!(!PaletteApp::should_register_capture_sink(
        false, 0b0001, 0x20, false
    ));
    assert!(!PaletteApp::should_register_capture_sink(
        false, 0b0001, 0x20, true
    ));
}

/// N4：warm 保活容量的消费点——① 默认配置构造 → LRU 容量 = 8（= 原
/// `LRU_WARM_CAPACITY` 常量，M1–M4 基线口径不变）；② `warm_capacity = 2`
/// 的配置构造 → LRU 容量跟随 = 2。驱逐行为本体（缩容队尾优先 / 扩容不
/// 追补）由 dd-host `lru_set_capacity_*` 单测锚定，此处不重复。
#[test]
fn n4_warm_capacity_consumed_at_construction() {
    let app = crate::test_support::make_app();
    assert_eq!(app.pool.lru.capacity(), 8, "默认配置 → LRU 容量 8");
    let settings = crate::settings::Settings {
        warm_capacity: 2,
        ..crate::settings::Settings::default()
    };
    let app = crate::test_support::make_app_with_settings(settings);
    assert_eq!(app.pool.lru.capacity(), 2, "构造点读配置容量");
}

/// R-22：IME 组词期回车守卫——① 同帧 Ime(Preedit/Commit) + Enter → 不激活
/// 且 Enter 被吞；② 无 Ime 帧 Enter → 正常激活（负例，回归锚）；③ 下一帧恢复。
#[test]
fn r22_ime_frame_skips_activate() {
    // 夹具：Root 页一个 Page 命令项——激活 = 推入嵌套页（栈深 1 → 2），
    // 纯状态断言、不依赖扩展进程。
    let make_app_with_item = || {
        let mut app = crate::test_support::make_app();
        let item = crate::test_support::item_with(
            "com.example.a",
            dd_protocol::model::CommandRef::Page {
                page_id: "sub".to_string(),
            },
        );
        *app.view.stack.root_mut() = crate::navigation::PageState::root(vec![item]);
        app.view.stack.current_mut().list.move_down(); // 选中唯一项
        app
    };
    // ① 同帧 Preedit + Enter：不激活（栈深不变）。
    let mut app = make_app_with_item();
    let ctx = crate::test_support::ctx();
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
            text: "ipconfig".to_string(),
            active_range_chars: None,
        }));
    });
    press_enter(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(app.view.stack.depth(), 1, "组词帧回车不得激活选中项");
    assert!(
        !key_enter_in_queue(&ctx),
        "该 Enter 应被吞掉（不留给输入框重复上屏）"
    );

    // ①' 同帧 Commit + Enter：同口径。
    let mut app = make_app_with_item();
    let ctx = crate::test_support::ctx();
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Ime(egui::ImeEvent::Commit(
            "ipconfig".to_string(),
        )));
    });
    press_enter(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(app.view.stack.depth(), 1, "上屏帧回车不得激活选中项");

    // ② 无 Ime 帧 Enter：正常激活（回归锚——非 IME 环境行为不变）。
    let mut app = make_app_with_item();
    let ctx = crate::test_support::ctx();
    press_enter(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(
        app.view.stack.depth(),
        2,
        "无组词帧回车应正常激活（推入嵌套页）"
    );

    // ③ 下一帧恢复：组词帧吞掉一次后，后续无 Ime 帧 Enter 正常激活。
    // （headless 队列无真实帧边界——手动清空事件模拟「下一帧」，生产中
    // egui begin_pass 会整帧重建事件表。）
    let mut app = make_app_with_item();
    let ctx = crate::test_support::ctx();
    ctx.input_mut(|i| {
        i.events
            .push(egui::Event::Ime(egui::ImeEvent::Commit("上".to_string())));
    });
    press_enter(&ctx);
    app.handle_keys(&ctx);
    ctx.input_mut(|i| i.events.clear()); // 帧边界
    press_enter(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(app.view.stack.depth(), 2, "下一帧恢复正常激活");
}

/// P2-4/N14（2026-12-13 真机实测）：组词中按 `Ctrl+1` 不得执行第一行。
/// 组词态必须**跨帧**持有——按下 `Ctrl+1` 的那一帧没有任何 Ime 事件，
/// 单帧判定会漏防（真机症状：微软拼音组词中点 Ctrl+1 直接跑了第一行）。
#[test]
fn n14_ctrl_digit_guarded_across_frames_while_ime_composing() {
    let mut app = crate::test_support::make_app();
    let item = crate::test_support::item_with(
        "com.example.a",
        dd_protocol::model::CommandRef::Page {
            page_id: "sub".to_string(),
        },
    );
    *app.view.stack.root_mut() = crate::navigation::PageState::root(vec![item]);
    app.view.stack.current_mut().list.move_down();
    let ctx = crate::test_support::ctx();

    // 帧 1：组词帧（Preedit 非空）。
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
            text: "nihao".to_string(),
            active_range_chars: None,
        }));
    });
    app.handle_keys(&ctx);
    assert!(app.view.ime_composing, "非空 Preedit 应置组词态");

    // 帧 2：组词中按 Ctrl+1 —— 本帧没有 Ime 事件（这正是旧判定的盲区）。
    ctx.input_mut(|i| i.events.clear());
    press_ctrl_num1(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(app.view.stack.depth(), 1, "组词中 Ctrl+1 不得激活第一行");
    assert!(
        key_num1_in_queue(&ctx),
        "该键应留给 IME / 输入框，不被本层消费"
    );

    // 帧 3：上屏（Commit）→ 组词态结束。
    ctx.input_mut(|i| {
        i.events.clear();
        i.events
            .push(egui::Event::Ime(egui::ImeEvent::Commit("你好".to_string())));
    });
    app.handle_keys(&ctx);
    assert!(!app.view.ime_composing, "Commit 应结束组词态");

    // 帧 4：组词结束后 Ctrl+1 恢复正常激活（负例锚，防守卫永远为真）。
    ctx.input_mut(|i| i.events.clear());
    press_ctrl_num1(&ctx);
    app.handle_keys(&ctx);
    assert_eq!(app.view.stack.depth(), 2, "组词结束后 Ctrl+1 恢复激活");
}

/// headless 注入 Ctrl+Num1 按下事件。
fn press_ctrl_num1(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key: egui::Key::Num1,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        })
    });
}

/// 该帧事件队列是否仍含未消费的 Num1 按下事件。
fn key_num1_in_queue(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Num1,
                    pressed: true,
                    ..
                }
            )
        })
    })
}

/// headless 注入 Enter 按下事件（同 `press_key`）。
fn press_enter(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
    });
}

/// 该帧事件队列是否仍含未消费的 Enter 按下事件。
fn key_enter_in_queue(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                }
            )
        })
    })
}

fn press_escape(ctx: &egui::Context, modifiers: egui::Modifiers) {
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        })
    });
}

#[test]
fn p1_16_fallback_capture_accepts_modified_escape() {
    for modifiers in [
        egui::Modifiers::CTRL,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    ] {
        let mut app = crate::test_support::make_app();
        app.hotkeys.hotkey_capturing = true;
        app.hotkeys.capture_rx = None;
        let ctx = crate::test_support::ctx();
        press_escape(&ctx, modifiers);
        app.handle_hotkey_capture(&ctx);
        let expected_mods = ((modifiers.ctrl as u32) << 1)
            | (modifiers.alt as u32)
            | ((modifiers.shift as u32) << 2);
        assert_eq!(app.hotkeys.hotkey_pending, Some((expected_mods, 0x1B)));
        assert!(app.hotkeys.hotkey_capturing, "带修饰 Esc 不是取消");
    }
}

#[test]
fn p1_16_fallback_bare_escape_still_cancels() {
    let mut app = crate::test_support::make_app();
    app.hotkeys.hotkey_capturing = true;
    app.hotkeys.capture_started = Some(Instant::now());
    app.hotkeys.capture_rx = None;
    let ctx = crate::test_support::ctx();
    press_escape(&ctx, egui::Modifiers::NONE);
    app.handle_hotkey_capture(&ctx);
    assert!(!app.hotkeys.hotkey_capturing);
    assert!(app.hotkeys.capture_started.is_none());
    assert!(app.hotkeys.hotkey_pending.is_none());
}

/// A-4（X-3）：Root 页 Tab 仍移动列表选中（既有语义零变化），并点亮
/// 列表键盘焦点环标记。
#[test]
fn root_tab_still_moves_selection() {
    let mut app = crate::test_support::make_app();
    let items = (0..3)
        .map(|i| {
            crate::test_support::item_with(
                "com.example.a",
                dd_protocol::model::CommandRef::Page {
                    page_id: format!("sub{i}"),
                },
            )
        })
        .collect();
    *app.view.stack.root_mut() = PageState::root(items);
    app.view.stack.current_mut().list.set_selected(0);
    assert!(!app.window.keyboard_nav_visible);
    let ctx = crate::test_support::ctx();
    press_key(&ctx, egui::Key::Tab);
    app.handle_keys(&ctx);
    assert_eq!(
        app.view.stack.current().list.selected_index(),
        Some(1),
        "Root Tab 应移动选中"
    );
    assert!(app.window.keyboard_nav_visible, "键盘导航应标记焦点环可见");
    assert!(!key_in_queue(&ctx, egui::Key::Tab), "Root Tab 应被列表消费");
}

/// A-4（X-3）：设置页 Tab 不被 `handle_keys` 消费，留给 egui 焦点系统。
#[test]
fn settings_tab_not_consumed() {
    let mut app = crate::test_support::make_app();
    app.open_settings();
    assert!(app.view.stack.current().is_settings);
    let ctx = crate::test_support::ctx();
    press_key(&ctx, egui::Key::Tab);
    app.handle_keys(&ctx);
    assert!(
        key_in_queue(&ctx, egui::Key::Tab),
        "设置页 Tab 必须留给 egui 焦点导航"
    );
}

/// A-4：根页 `↓` 只移动列表选中、不抢搜索框焦点（键盘焦点环另行绘制）。
#[test]
fn root_arrow_keeps_search_focus() {
    let mut app = crate::test_support::make_app();
    let items = (0..3)
        .map(|i| {
            crate::test_support::item_with(
                "com.example.a",
                dd_protocol::model::CommandRef::Page {
                    page_id: format!("sub{i}"),
                },
            )
        })
        .collect();
    *app.view.stack.root_mut() = PageState::root(items);
    let ctx = crate::test_support::ctx();
    let search_id = egui::Id::new(crate::ui::panel::QUERY_BOX_ID_STR);
    ctx.memory_mut(|m| m.request_focus(search_id));
    press_key(&ctx, egui::Key::ArrowDown);
    app.handle_keys(&ctx);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(search_id),
        "↓ 后搜索框仍须持有输入焦点"
    );
    assert!(app.window.keyboard_nav_visible);
}

/// A-6/A-05：结束热键捕获时把打开前焦点转存为待归还目标，供
/// `draw_panel` 在下一帧 `request_focus`。
#[test]
fn end_hotkey_capture_returns_focus_target() {
    let mut app = crate::test_support::make_app();
    app.hotkeys.hotkey_capturing = true;
    app.hotkeys.capture_focus_init = true;
    let opener = egui::Id::new("settings-change-hotkey-btn");
    app.hotkeys.capture_focus_return = Some(opener);
    app.end_hotkey_capture();
    assert!(!app.hotkeys.hotkey_capturing);
    assert_eq!(
        app.hotkeys.focus_restore,
        Some(opener),
        "焦点目标应转存待归还"
    );
    assert!(app.hotkeys.capture_focus_return.is_none());
    assert!(!app.hotkeys.capture_focus_init, "下次捕获重新初始化");
}

fn press_key(ctx: &egui::Context, key: egui::Key) {
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
    });
}

fn key_in_queue(ctx: &egui::Context, key: egui::Key) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: k,
                    pressed: true,
                    ..
                } if *k == key
            )
        })
    })
}

#[test]
fn p1_16_fallback_shift_escape_is_ignored() {
    let mut app = crate::test_support::make_app();
    app.hotkeys.hotkey_capturing = true;
    app.hotkeys.capture_rx = None;
    let ctx = crate::test_support::ctx();
    press_escape(&ctx, egui::Modifiers::SHIFT);
    app.handle_hotkey_capture(&ctx);
    assert!(app.hotkeys.hotkey_capturing);
    assert!(app.hotkeys.hotkey_pending.is_none());
}

fn press_key_with(ctx: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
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

/// 2026-12-27 真机复核：钩子已装（`capture_rx` 有值）但按键不过钩子时（Windows 11
/// 25H2 前台本进程的输入可绕过本进程 LL 钩子），键仍经窗口输入层以 egui 事件到达。
/// 原实现在 `capture_rx.is_some()` 时无条件 return，把这类事件全部丢弃 → 真机表现
/// 「单按只识别 Ctrl/Shift/Alt、组合键不识别」。修复后钩子无事件的帧继续走 egui 路径。
#[test]
fn hook_active_but_egui_combo_still_captured() {
    for (key, vk, modifiers, expected_mods) in [
        (egui::Key::S, 0x53u32, egui::Modifiers::CTRL, 0x2u32),
        (egui::Key::S, 0x53, egui::Modifiers::ALT, 0x1),
        (
            egui::Key::A,
            0x41,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
            0x6,
        ),
    ] {
        let mut app = crate::test_support::make_app();
        app.hotkeys.hotkey_capturing = true;
        app.hotkeys.capture_started = Some(Instant::now());
        let (_tx, rx) = mpsc::channel();
        app.hotkeys.capture_rx = Some(rx); // 钩子已装且就绪，但本帧无钩子事件
        let ctx = crate::test_support::ctx();
        press_key_with(&ctx, key, modifiers);
        app.handle_hotkey_capture(&ctx);
        assert_eq!(
            app.hotkeys.hotkey_pending,
            Some((expected_mods, vk)),
            "钩子无事件时 egui 窗口输入层应兜底捕获组合键"
        );
        assert!(app.hotkeys.hotkey_capturing, "候选仅记录，不提前结束捕获");
    }
}

/// 双路径优先级：同一帧钩子已投递 Combo 时以钩子候选为准（钩子工作即吞键，
/// 正常不会与 egui 事件同帧共存；此锚定保证顺序契约不被后续改动打乱）。
#[test]
fn hook_event_takes_priority_over_egui_same_frame() {
    let mut app = crate::test_support::make_app();
    app.hotkeys.hotkey_capturing = true;
    app.hotkeys.capture_started = Some(Instant::now());
    let (tx, rx) = mpsc::channel();
    tx.send(crate::platform::capture_hook::CaptureEvent::Combo {
        mods: 0x1,
        vk: 0x53,
    })
    .unwrap();
    app.hotkeys.capture_rx = Some(rx);
    let ctx = crate::test_support::ctx();
    press_key_with(&ctx, egui::Key::S, egui::Modifiers::CTRL);
    app.handle_hotkey_capture(&ctx);
    assert_eq!(
        app.hotkeys.hotkey_pending,
        Some((0x1, 0x53)),
        "钩子候选优先"
    );
}

/// 钩子已装但无事件时，裸 Esc 经 egui 事件同样能取消捕获（避免钩子不送达时
/// 只能等 30s 超时）。
#[test]
fn hook_active_but_egui_bare_escape_cancels() {
    let mut app = crate::test_support::make_app();
    app.hotkeys.hotkey_capturing = true;
    app.hotkeys.capture_started = Some(Instant::now());
    let (_tx, rx) = mpsc::channel();
    app.hotkeys.capture_rx = Some(rx);
    let ctx = crate::test_support::ctx();
    press_escape(&ctx, egui::Modifiers::NONE);
    app.handle_hotkey_capture(&ctx);
    assert!(!app.hotkeys.hotkey_capturing);
    assert!(app.hotkeys.hotkey_pending.is_none());
}
