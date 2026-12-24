//! O12（2026-10-11）拆分自 `app/keys.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：键盘导航分发（handle_keys / capture_vk）与查询清理（clear_current_query）。

use super::*;
/// 1-D：handle_keys 的按键采集结果（与采集顺序一致）。
#[derive(Clone, Copy, Default)]
struct KeyPresses {
    esc: bool,
    down: bool,
    up: bool,
    enter: bool,
    tab: bool,
    shift_tab: bool,
    home: bool,
    end: bool,
    page_up: bool,
    page_down: bool,
    ctrl_comma: bool,
    ctrl_f: bool,
    shift_f10: bool,
    ctrl_enter: bool,
    ctrl_digit: Option<u8>,
    ime_composing: bool,
    settings_focus: bool,
}

/// 主键消费：Esc / ↑↓ / Enter / Tab / Shift+Tab（设置页焦点让位）。
fn consume_primary_keys(ctx: &egui::Context, settings_focus: bool) -> KeyPresses {
    // ⚠️ Backspace **不在此处消费**（2026-09-23 修复）：见 `handle_escape_backspace_settings`。
    let (esc, down, up, enter, tab, shift_tab) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
            !settings_focus && i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab),
        )
    });
    KeyPresses {
        esc,
        down,
        up,
        enter,
        tab,
        shift_tab,
        ..Default::default()
    }
}

/// 其余键消费：Ctrl+, / Ctrl+F / Shift+F10 / Home·End·PgUp·PgDn / Ctrl+Enter / Ctrl+1..9。
fn consume_extra_keys(
    ctx: &egui::Context,
    settings_focus: bool,
    ime_composing: bool,
    keys: &mut KeyPresses,
) {
    // 批次 4.0：Ctrl+, 打开设置；Ctrl+F 一键进入文件搜索页；Shift+F10 右键菜单。
    keys.ctrl_comma = ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma));
    keys.ctrl_f = ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F));
    keys.shift_f10 = ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10));
    let (home, end, page_up, page_down) = ctx.input_mut(|i| {
        (
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::Home),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::End),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::PageUp),
            !settings_focus && i.consume_key(egui::Modifiers::NONE, egui::Key::PageDown),
        )
    });
    keys.home = home;
    keys.end = end;
    keys.page_up = page_up;
    keys.page_down = page_down;
    keys.ctrl_enter = !settings_focus
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter));
    keys.ctrl_digit = (!ime_composing && !settings_focus)
        .then(|| {
            ctx.input_mut(|i| {
                const DIGITS: [(egui::Key, u8); 9] = [
                    (egui::Key::Num1, 1),
                    (egui::Key::Num2, 2),
                    (egui::Key::Num3, 3),
                    (egui::Key::Num4, 4),
                    (egui::Key::Num5, 5),
                    (egui::Key::Num6, 6),
                    (egui::Key::Num7, 7),
                    (egui::Key::Num8, 8),
                    (egui::Key::Num9, 9),
                ];
                for (key, n) in DIGITS {
                    if i.consume_key(egui::Modifiers::CTRL, key) {
                        return Some(n);
                    }
                }
                None
            })
        })
        .flatten();
}

impl PaletteApp {
    // ── 键盘 ─────────────────────────────────────────────────
    /// 应用层拦截导航键（`consume_key` 移除事件，FilterBox 的 TextEdit 收不到
    /// → 输入光标不动）。设计文档 §4.3：`↑/↓` **或** `Tab/Shift+Tab` 移动、
    /// `Enter` 执行、`Esc` 关闭或返回上一级。
    ///
    /// 1-D（2026-12-22）：按「浮层优先 → Esc/退格/设置 → 列表键」拆子函数，
    /// 按键消费顺序与原实现逐项一致。
    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) {
        // M6 批次 6.3：热键捕获模式优先拦截全部按键（Esc 取消；组合键生效）。
        if self.hotkeys.hotkey_capturing {
            self.handle_hotkey_capture(ctx);
            return;
        }
        // A-4（X-3）：设置页把导航键让给 egui 焦点系统——Tab/Shift+Tab 焦点
        // 遍历、↑↓/Home/End/PgUp/PgDn 与 Space/Enter 由控件接管；Root 与嵌套
        // 页路径完全不变。条件只读状态，可在消费前求值。
        let settings_focus = self.view.stack.current().is_settings
            && self.overlay.confirm.is_none()
            && !self.hotkeys.hotkey_capturing
            && self.overlay.ctx_menu.is_none();
        // 主键（Esc/↑↓/Enter/Tab）先消费，随后读 IME 事件，再消费 Ctrl/Home 等。
        let mut keys = consume_primary_keys(ctx, settings_focus);
        keys.settings_focus = settings_focus;
        keys.ime_composing = self.update_ime_composing(ctx);
        keys.enter = keys.enter && !keys.ime_composing;
        consume_extra_keys(ctx, settings_focus, keys.ime_composing, &mut keys);

        // 确认对话框活跃时：Enter=确认、Esc=取消，其余键不穿透到列表。
        if self.handle_confirm_overlay_keys(ctx, &keys) {
            return;
        }
        // 右键菜单打开时：键盘上下文移交菜单（10B.1 键盘行）——↑↓ 移动焦点、
        // Enter 激活、Esc 关闭并回到列表；Tab/Ctrl+, 一并吞掉不穿透（D19 冻结）。
        if self.handle_ctx_menu_keys(ctx, &keys) {
            return;
        }
        // v4.4（D19）：Shift+F10 = 对选中行打开菜单。行矩形只在绘制期可得，
        // 这里仅置旗标，`draw_list` 绘制选中行后消费落位（锚定行底边左缘）。
        if keys.shift_f10 && !settings_focus {
            self.overlay.want_ctx_menu_for_selected = true;
            ctx.request_repaint();
        }
        if self.handle_escape_backspace_settings(ctx, &keys) {
            return;
        }
        self.handle_list_keys(ctx, &keys);
    }

    /// R-22 + P2-4/N14：IME 组词期守卫（跨帧状态），返回本帧是否处于组词期。
    fn update_ime_composing(&mut self, ctx: &egui::Context) -> bool {
        let (ime_event_frame, preedit_active, compose_ended) = ctx.input(|i| {
            let mut event_frame = false;
            let mut preedit_active = false;
            let mut ended = false;
            for e in &i.events {
                if let egui::Event::Ime(ev) = e {
                    event_frame = true;
                    match ev {
                        egui::ImeEvent::Preedit { text, .. } => {
                            if text.is_empty() {
                                ended = true;
                            } else {
                                preedit_active = true;
                            }
                        }
                        egui::ImeEvent::Commit(_) => ended = true,
                        _ => {}
                    }
                }
            }
            (event_frame, preedit_active, ended)
        });
        if compose_ended {
            self.view.ime_composing = false;
        } else if preedit_active {
            self.view.ime_composing = true;
        }
        self.view.ime_composing || ime_event_frame
    }

    /// 确认对话框活跃时：Enter=确认、Esc=取消，其余键不穿透到列表。
    fn handle_confirm_overlay_keys(&mut self, ctx: &egui::Context, keys: &KeyPresses) -> bool {
        if self.overlay.confirm.is_none() {
            return false;
        }
        // A-6/A-05：无论取消还是确认，关闭后都归还打开前的焦点。
        // 2026-12-06 修正：Enter 尊重对话框内的焦点位置——Tab 把焦点移到「取消」
        // 之后按 Enter 必须取消。
        let cancel_focused = ctx.memory(|m| confirm_enter_cancels(m.focused()));
        if keys.esc || (keys.enter && cancel_focused) {
            // F-04：关框留一份淡出快照（取消没有动作可执行，取消即终态）。
            let focus_return = self.overlay.confirm.as_ref().and_then(|d| d.focus_return);
            crate::ui::confirm::begin_confirm_exit(&mut self.overlay);
            crate::ui::confirm::restore_focus(ctx, focus_return);
        } else if keys.enter {
            // F-04：确认动作在这一帧就执行完，快照只负责把「已关闭」画完。
            if let Some(dialog) = self.overlay.confirm.take() {
                self.overlay.confirm_exit =
                    Some(crate::app::toast_state::ConfirmExit::new(&dialog));
                let params = dialog.pending.confirmed_params();
                self.dispatch_invoke(ctx, &dialog.ext_id, params);
                crate::ui::confirm::restore_focus(ctx, dialog.focus_return);
            }
        }
        true
    }

    /// 右键菜单打开时：↑↓/Tab 移动焦点、Enter 激活、Esc 关闭并回到列表。
    fn handle_ctx_menu_keys(&mut self, ctx: &egui::Context, keys: &KeyPresses) -> bool {
        if self.overlay.ctx_menu.is_none() {
            return false;
        }
        if keys.esc {
            self.overlay.close_ctx_menu_with_exit();
        } else if keys.enter {
            self.activate_ctx_menu(ctx);
        } else if keys.down || keys.tab {
            let n = ctx_entry_count(self.overlay.ctx_menu.as_ref());
            if let Some(state) = self.overlay.ctx_menu.as_mut() {
                if n > 0 {
                    state.focus = (state.focus + 1) % n;
                }
            }
        } else if keys.up || keys.shift_tab {
            let n = ctx_entry_count(self.overlay.ctx_menu.as_ref());
            if let Some(state) = self.overlay.ctx_menu.as_mut() {
                if n > 0 {
                    state.focus = (state.focus + n - 1) % n;
                }
            }
        }
        true
    }

    /// Esc 三档 / 退格返回 / 设置页焦点让位；命中并处理返回 true。
    fn handle_escape_backspace_settings(&mut self, ctx: &egui::Context, keys: &KeyPresses) -> bool {
        if keys.esc {
            // B1（2026-09-20）：Esc 行为三档（设置 `esc_behavior`），默认档 =
            // 既有行为（非 Root 返回并聚焦回落后页面、Root 隐藏）。
            let is_root = self.view.stack.current().page_id.is_none();
            let query_empty = self.view.stack.current().list.query().is_empty();
            match self
                .draft
                .settings
                .esc_behavior
                .decide(is_root, query_empty)
            {
                crate::settings::EscAction::ClearSearch => self.clear_current_query(ctx),
                crate::settings::EscAction::GoBack => {
                    if self.go_back_focused().is_none() {
                        self.hide(ctx);
                    }
                }
                crate::settings::EscAction::Hide => self.hide(ctx),
            }
            return true;
        }
        // B2（2026-09-20）：退格键返回（默认关）。仅在「开关开 + 嵌套页 + 搜索框为空」
        // 时**消费 Backspace** 并返回；其余情况一律不消费——退格留给输入框删字。
        if self.draft.settings.backspace_go_back {
            let is_root = self.view.stack.current().page_id.is_none();
            let query_empty = self.view.stack.current().list.query().is_empty();
            // A-4：设置页焦点可能落在文本框中——Backspace 归输入框删除，
            // 不触发「退格返回」。
            let go_back = !keys.settings_focus
                && !is_root
                && query_empty
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace));
            if go_back {
                self.go_back_focused();
                return true;
            }
        }
        // A-4（X-3）：设置页在确认框/右键菜单/热键捕获/Esc 分支之后直接返回，
        // 不再落入列表 move_* / confirm_selected；Esc、Ctrl+,、Ctrl+F 语义不变。
        if keys.settings_focus {
            if keys.ctrl_comma {
                self.open_settings(); // 已在设置页 → 幂等
            }
            if keys.ctrl_f {
                self.open_file_search_from_panel();
            }
            return true;
        }
        false
    }

    /// 根页 / 嵌套页的列表导航、激活、历史回填与文件页目录浏览键。
    fn handle_list_keys(&mut self, ctx: &egui::Context, keys: &KeyPresses) {
        // A-4：文本输入（搜索框键入）时隐藏列表键盘焦点环。
        let typed = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_))));
        if typed {
            self.window.keyboard_nav_visible = false;
        }
        if keys.down || keys.tab {
            self.view.stack.current_mut().list.move_down();
            self.window.scroll_follow = true; // 键盘选中：恢复滚动跟随
            self.window.keyboard_nav_visible = true;
        }
        if keys.up || keys.shift_tab {
            self.view.stack.current_mut().list.move_up();
            self.window.scroll_follow = true;
            self.window.keyboard_nav_visible = true;
        }
        // F7：Home/End/PgUp/PgDn 与 ↑↓ 同分支分发（scroll_follow 同步置位）
        if keys.home {
            self.view.stack.current_mut().list.move_home();
            self.window.scroll_follow = true;
            self.window.keyboard_nav_visible = true;
        }
        if keys.end {
            self.view.stack.current_mut().list.move_end();
            self.window.scroll_follow = true;
            self.window.keyboard_nav_visible = true;
        }
        if keys.page_down {
            self.view.stack.current_mut().list.move_page_down();
            self.window.scroll_follow = true;
            self.window.keyboard_nav_visible = true;
        }
        if keys.page_up {
            self.view.stack.current_mut().list.move_page_up();
            self.window.scroll_follow = true;
            self.window.keyboard_nav_visible = true;
        }
        if keys.enter {
            // N12（2026-11-22）：文件搜索页目录行 Enter = 进入目录浏览（先于
            // invoke 分派拦截；文件行 Enter 打开不变，「打开目录」保留于右键
            // reveal——search-file.md v3.14 权威口径）。
            if self.try_enter_directory() {
                ctx.request_repaint();
            } else {
                self.confirm_selected(ctx);
            }
        }
        // N14：Ctrl+Enter = 选中项定位/复制（右键同款动作的键盘可达路径）。
        if keys.ctrl_enter && !keys.ime_composing {
            self.ctrl_enter_selected(ctx);
        }
        // N14：Ctrl+1..9 = 置选中第 N 行（1 基）并激活；越界 no-op。
        if let Some(n) = keys.ctrl_digit {
            let idx = n as usize - 1;
            let in_bounds = idx < self.view.stack.current().list.visible_count();
            if in_bounds {
                self.view.stack.current_mut().list.set_selected(idx);
                self.window.scroll_follow = true;
                self.window.keyboard_nav_visible = true; // A-4：键盘置选中 → 焦点环
                self.confirm_selected(ctx);
            }
        }
        if keys.ctrl_comma {
            self.open_settings();
        }
        if keys.ctrl_f {
            self.open_file_search_from_panel();
        }
        self.handle_history_and_file_nav_keys(ctx, keys);
    }

    /// N20 搜索历史回填（Ctrl+↑/↓）、`?` 速查页、N12 文件页目录浏览键。
    fn handle_history_and_file_nav_keys(&mut self, ctx: &egui::Context, keys: &KeyPresses) {
        // N20（2026-11-22）：Ctrl+↑/↓ 搜索历史回填（仅根页；空框或处于历史
        // 回填态才劫持——框内有手输内容 = 常规编辑，不劫持；IME 组词期同守卫
        // 跳过）。↑ = 更旧（i+1）、↓ = 更新（i-1，越过最新回空框）。
        let (ctrl_up, ctrl_down) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::CTRL, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::CTRL, egui::Key::ArrowDown),
            )
        });
        if (ctrl_up || ctrl_down) && !keys.ime_composing {
            let current = self.view.stack.current();
            let is_root = current.page_id.is_none() && !current.is_settings;
            if is_root {
                let query = current.list.query().to_owned();
                // 游标失效判定：内容 ≠ 游标所指历史项（手输改写）→ 复位，
                // 下一次 ↑ 从最新开始。
                if let Some(i) = self.view.history_nav {
                    if self.view.search_history.get(i).map(String::as_str) != Some(query.as_str()) {
                        self.view.history_nav = None;
                    }
                }
                // 可回填态：空框起步，或正处历史回填态（内容 = 游标所指项）。
                let nav_live = match self.view.history_nav {
                    Some(i) => {
                        self.view.search_history.get(i).map(String::as_str) == Some(query.as_str())
                    }
                    None => query.is_empty(),
                };
                if nav_live && !self.view.search_history.is_empty() {
                    let n = self.view.search_history.len();
                    let new_nav = history_nav_target(self.view.history_nav, n, ctrl_up);
                    self.view.history_nav = new_nav;
                    let filled = new_nav
                        .and_then(|i| self.view.search_history.get(i).cloned())
                        .unwrap_or_default();
                    self.view.stack.current_mut().list.set_query(&filled);
                    ctx.request_repaint();
                }
            }
        }
        // N14 子项（2026-11-22）：`?` 键位速查页——根页空框触发（消费 Text 事件
        // 防上屏；非空框 = 普通字符不触发；IME 组词期守卫；已在速查页不重推）。
        if !keys.ime_composing {
            let current = self.view.stack.current();
            let is_root = current.page_id.is_none() && !current.is_settings;
            if is_root && current.list.query().is_empty() {
                let question_typed = ctx.input_mut(|i| {
                    let idx = i
                        .events
                        .iter()
                        .position(|e| matches!(e, egui::Event::Text(t) if t == "?"));
                    idx.map(|k| i.events.remove(k)).is_some()
                });
                if question_typed {
                    self.open_help_page();
                }
            }
        }
        // N12（2026-11-22）：文件搜索页目录浏览键（search-file.md v3.14）——
        // Ctrl+Backspace = 搜索框删除最后一段路径；Right = 选中行名追加进搜索框。
        let on_files_page = {
            let cur = self.view.stack.current();
            cur.page_id.as_deref() == Some(crate::app::FILE_SEARCH_PAGE_ID)
                && cur.ext_id == crate::app::FILE_SEARCH_EXT_ID
        };
        if on_files_page
            && !keys.ime_composing
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Backspace))
        {
            let backed = path_back(self.view.stack.current().list.query());
            self.view.stack.current_mut().list.set_query(&backed);
            self.rearm_page_query_debounce();
            ctx.request_repaint();
        }
        let browsing = on_files_page && {
            let q = self.view.stack.current().list.query();
            q.ends_with('\\') || q.ends_with('/')
        };
        let right = browsing
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight));
        if right && !keys.ime_composing {
            let selected = self.view.stack.current().list.confirm().cloned();
            if let Some(item) = selected {
                let mut q = self.view.stack.current().list.query().to_owned();
                if !q.ends_with('\\') && !q.ends_with('/') {
                    q.push('\\');
                }
                q.push_str(&item.title);
                if item.tags.iter().any(|t| t == "dir") {
                    q.push('\\');
                }
                self.view.stack.current_mut().list.set_query(&q);
                self.rearm_page_query_debounce();
                ctx.request_repaint();
            }
        }
    }
    /// N12：文件搜索页目录行 Enter = 进入目录浏览。命中（files.results 页 +
    /// 选中行带 `dir` 标签）→ 搜索框写入路径（补尾 `\`）+ 页查询去抖重拉 →
    /// true；未命中 → false（调用方走常规 confirm 激活——文件行打开不变）。
    pub(crate) fn try_enter_directory(&mut self) -> bool {
        let cur = self.view.stack.current();
        let on_files_page = cur.page_id.as_deref() == Some(crate::app::FILE_SEARCH_PAGE_ID)
            && cur.ext_id == crate::app::FILE_SEARCH_EXT_ID;
        if !on_files_page {
            return false;
        }
        let Some(item) = cur.list.confirm().cloned() else {
            return false;
        };
        if !item.tags.iter().any(|t| t == "dir") {
            return false;
        }
        let path = format!("{}\\", item.subtitle.trim_end_matches(['\\', '/']));
        self.view.stack.current_mut().list.set_query(&path);
        self.rearm_page_query_debounce();
        log::debug!("[dd-gui] N12 进入目录：{path}");
        true
    }

    /// 热键捕获候选键 → 虚拟键码（M6 批次 6.3：字母/数字 = ASCII，
    /// F1–F12 = 0x70–0x7B，Space = 0x20，Esc = 0x1B；其余键不作为热键主键）。
    pub(super) fn capture_vk(key: egui::Key) -> Option<u32> {
        use egui::Key;
        Some(match key {
            Key::A => 0x41,
            Key::B => 0x42,
            Key::C => 0x43,
            Key::D => 0x44,
            Key::E => 0x45,
            Key::F => 0x46,
            Key::G => 0x47,
            Key::H => 0x48,
            Key::I => 0x49,
            Key::J => 0x4A,
            Key::K => 0x4B,
            Key::L => 0x4C,
            Key::M => 0x4D,
            Key::N => 0x4E,
            Key::O => 0x4F,
            Key::P => 0x50,
            Key::Q => 0x51,
            Key::R => 0x52,
            Key::S => 0x53,
            Key::T => 0x54,
            Key::U => 0x55,
            Key::V => 0x56,
            Key::W => 0x57,
            Key::X => 0x58,
            Key::Y => 0x59,
            Key::Z => 0x5A,
            Key::Num0 => 0x30,
            Key::Num1 => 0x31,
            Key::Num2 => 0x32,
            Key::Num3 => 0x33,
            Key::Num4 => 0x34,
            Key::Num5 => 0x35,
            Key::Num6 => 0x36,
            Key::Num7 => 0x37,
            Key::Num8 => 0x38,
            Key::Num9 => 0x39,
            Key::F1 => 0x70,
            Key::F2 => 0x71,
            Key::F3 => 0x72,
            Key::F4 => 0x73,
            Key::F5 => 0x74,
            Key::F6 => 0x75,
            Key::F7 => 0x76,
            Key::F8 => 0x77,
            Key::F9 => 0x78,
            Key::F10 => 0x79,
            Key::F11 => 0x7A,
            Key::F12 => 0x7B,
            Key::Space => 0x20,
            Key::Escape => 0x1B,
            _ => return None,
        })
    }

    /// B1：Esc「先清除搜索内容」档——清空当前页搜索框。嵌套页的过滤由扩展侧
    /// 完成，清空后按空查询去抖重拉（根页走本地过滤，清空即恢复全量）。
    fn clear_current_query(&mut self, ctx: &egui::Context) {
        let is_nested = self.view.stack.current().page_id.is_some();
        self.view.stack.current_mut().list.set_query(String::new());
        if is_nested {
            self.rearm_page_query_debounce();
        }
        ctx.request_repaint();
    }
}

// ── N12：路径回退（2026-11-22，search-file.md v3.14）────────────────────────
/// N12：路径回退纯函数——删最后一段路径段。尾分隔符先剥（"C:\a\" → 剥后
/// "C:\a" → 上级 "C:\"）；盘符根（"C:"）/ UNC share 根（"\\srv\share"）/
/// 无分隔符（自由文本）→ 清空查询（方案「退无可退则清空」口径）。可单测。
fn path_back(query: &str) -> String {
    let trimmed = query.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return String::new();
    }
    let bytes = trimmed.as_bytes();
    let is_drive_root =
        bytes.len() == 2 && bytes[1] == b':' && (bytes[0] as char).is_ascii_alphabetic();
    let is_unc_share_root = trimmed.starts_with(r"\\") && trimmed.matches('\\').count() == 3;
    if is_drive_root || is_unc_share_root {
        return String::new();
    }
    match trimmed.rfind(['\\', '/']) {
        Some(idx) => trimmed[..=idx].to_string(),
        None => String::new(),
    }
}

/// N20 搜索历史游标步进（纯函数，单测锚点）：
/// ↑（`ctrl_up`）= 更旧：空框从最新（0）起步，已有游标向更旧 +1，封顶 `len - 1`；
/// ↓ = 更新：游标 -1，**越过最新（0）回空框（`None`）**。
fn history_nav_target(cur: Option<usize>, len: usize, ctrl_up: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if ctrl_up {
        Some(match cur {
            None => 0,
            Some(i) => (i + 1).min(len - 1),
        })
    } else {
        cur.and_then(|i| i.checked_sub(1))
    }
}

/// 2026-12-06：确认框内 Enter 的落点——焦点停在「取消」时 Enter 视为取消。
/// 默认焦点在主按钮（`ui::confirm` 首帧把焦点交给 confirm），因此只有用户
/// 明确 Tab 到「取消」才会命中本分支；键盘陷阱由此闭合。
fn confirm_enter_cancels(focused: Option<egui::Id>) -> bool {
    focused == Some(crate::ui::confirm::dialog_button_id("cancel"))
}

#[cfg(test)]
mod confirm_enter_tests {
    use super::confirm_enter_cancels;
    use crate::ui::confirm::dialog_button_id;

    #[test]
    fn enter_on_cancel_button_cancels_instead_of_confirming() {
        assert!(
            confirm_enter_cancels(Some(dialog_button_id("cancel"))),
            "焦点在「取消」时 Enter 必须取消"
        );
        assert!(
            !confirm_enter_cancels(Some(dialog_button_id("confirm"))),
            "焦点在「执行」时 Enter 仍是确认（默认焦点）"
        );
        assert!(
            !confirm_enter_cancels(Some(dialog_button_id("save"))),
            "其它对话框按钮不参与确认框判定"
        );
        assert!(!confirm_enter_cancels(None), "无焦点时按确认路径处理");
    }
}

#[cfg(test)]
mod history_nav_tests {
    use super::history_nav_target;

    /// 回归（UI 走查 2026-12-16）：Ctrl+↓ 从最新历史项（0）必须回空框，
    /// 旧实现 `saturating_sub` 把 0 钳成 Some(0) 永远回不去。
    #[test]
    fn history_nav_returns_to_empty_past_newest_and_clamps_oldest() {
        assert_eq!(
            history_nav_target(None, 2, true),
            Some(0),
            "空框 ↑ 从最新起步"
        );
        assert_eq!(history_nav_target(Some(0), 2, true), Some(1), "↑ 更旧");
        assert_eq!(
            history_nav_target(Some(1), 2, true),
            Some(1),
            "↑ 到最旧封顶"
        );
        assert_eq!(history_nav_target(Some(1), 2, false), Some(0), "↓ 更新");
        assert_eq!(
            history_nav_target(Some(0), 2, false),
            None,
            "↓ 越过最新回空框"
        );
        assert_eq!(history_nav_target(None, 2, false), None, "空框 ↓ 不动");
        assert_eq!(history_nav_target(None, 0, true), None, "无历史不设游标");
    }
}

#[cfg(test)]
mod n12_tests {
    use super::path_back;

    /// 段删除 / 尾分隔符 / 根边界（盘符 + UNC）/ 自由文本四类边界。
    #[test]
    fn n12_path_back_segments_and_boundaries() {
        assert_eq!(path_back(r"C:\a\b"), r"C:\a\");
        assert_eq!(path_back(r"C:\a"), r"C:\");
        assert_eq!(path_back(r"C:\a\"), r"C:\", "尾分隔符先剥再删段");
        assert_eq!(path_back(r"C:\"), "", "盘符根 → 清空");
        assert_eq!(path_back("C:"), "", "盘符 → 清空");
        assert_eq!(path_back(""), "", "空 → 原样");
        assert_eq!(path_back("abc"), "", "无分隔符（自由文本）→ 清空");
        assert_eq!(path_back(r"\\srv\share\d"), r"\\srv\share\");
        assert_eq!(path_back(r"\\srv\share"), "", "UNC share 根 → 清空");
    }
}
