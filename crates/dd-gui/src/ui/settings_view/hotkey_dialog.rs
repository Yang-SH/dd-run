//! O12（2026-10-11）拆分自 `settings_view.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：热键捕获对话框（draw_hotkey_capture_dialog）。

use super::*;

impl PaletteApp {
    /// 热键捕获模态对话框（PowerToys CmdPal「激活快捷键」同构 + **本项目
    /// Fluent Dialog 规格**——与 `ui/confirm.rs` 二次确认框完全同构：Tooltip
    /// 层面板（panel 底 + 1px border + 圆角 8 + dialog_shadow + padding
    /// 20/20/16）+ Foreground 层 `theme::overlay` 遮罩（点击遮罩 = 取消）+
    /// 高 32 按钮（保存 = accent 主按钮，重置/取消 = secondary）。v1 用裸
    /// `egui::Window` 不符设计风格（真机 2026-09-30 反馈），本版重写。
    ///
    /// 内容：实时修饰键徽章 + 候选键帽 + 提示/占用/警示行 + [保存][重置]
    /// [取消]。捕获**只记候选**（`hotkey_pending`），点「保存」走 seq 确认流
    ///（`apply_captured_hotkey`），成功回发后 `end_hotkey_capture` 关闭本窗
    /// ——设置只在确认成功后写入，失败行内报错、候选保留可重试。
    pub(super) fn draw_hotkey_capture_dialog(&mut self, ctx: &egui::Context, p: &theme::Palette) {
        if !self.hotkeys.hotkey_capturing {
            // F-04：缺席帧播种入场进度，使下次打开从 0 起算。
            let _ = theme::entrance(ctx, egui::Id::new("hotkey-dialog-entrance"), false);
            return;
        }
        let entrance = theme::entrance(ctx, egui::Id::new("hotkey-dialog-entrance"), true);
        let lang = self.view.lang_effective;
        let dark = ctx.theme() == egui::Theme::Dark;
        let mut cancelled = false;
        let mut save_clicked = false;
        let mut reset_clicked = false;
        let mut dialog_rect = egui::Rect::NOTHING;

        // A-6/A-05：首帧记录打开前的焦点并把焦点交给「保存」。捕获期按键
        // 优先作为候选热键（钩子独占），Tab 圈闭为尽力而为；id 稳定不随
        // 「应用中」等动态文案变化。
        if !self.hotkeys.capture_focus_init {
            self.hotkeys.capture_focus_init = true;
            self.hotkeys.capture_focus_return = ctx.memory(|m| m.focused());
            ctx.memory_mut(|m| {
                m.request_focus(crate::ui::confirm::dialog_button_id("save"));
            });
        }

        // ── 面板（Tooltip 层：高于遮罩 Foreground，按内容定高）──
        egui::Area::new(egui::Id::new("hotkey_capture_dialog"))
            .order(egui::Order::Tooltip)
            .anchor(
                egui::Align2::CENTER_CENTER,
                [0.0, theme::entrance_offset(entrance)],
            )
            .show(ctx, |ui| {
                ui.set_opacity(entrance);
                let frame = egui::Frame::default()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(8.0)
                    .shadow(theme::dialog_shadow(dark))
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        // G-06：内容 380–552（外宽 ≤600），窄屏 clamp。
                        ui.set_min_width(380.0f32.min(ui.available_width()));
                        ui.set_max_width(552.0);
                        // 标题 subtitle1 16·600 + 副题 caption 12 text3。
                        // N17：按捕获目标路由标题（命令槽 / slot 0）——副题仅
                        // slot 0 呈现（命令槽的说明在关键词选择行）。
                        let is_command_slot =
                            self.hotkeys.capture_target == crate::app::CaptureTarget::CommandSlot;
                        ui.label(
                            crate::theme::semibold_title(
                                crate::text::t(
                                    lang,
                                    if is_command_slot {
                                        "set.commandhotkey.dialog_title"
                                    } else {
                                        "set.hotkey.dialog_title"
                                    },
                                ),
                                20.0,
                            )
                            .color(p.text),
                        );
                        if !is_command_slot {
                            ui.label(
                                egui::RichText::new(crate::text::t(lang, "set.hotkey.dialog_sub"))
                                    .size(12.0)
                                    .line_height(Some(theme::DESC_LINE_H))
                                    .color(p.text3),
                            );
                        }
                        ui.add_space(8.0);
                        // 键帽预览区：固定高 48 水平居中（PowerToys：按住的
                        // 修饰键实时亮起；候选成立后显示完整组合键帽）。
                        let area_w = ui.available_width();
                        ui.allocate_ui(egui::vec2(area_w, 48.0), |ui| {
                            ui.set_min_height(48.0);
                            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                                ui.horizontal(|ui| match self.hotkeys.hotkey_pending {
                                    Some((mods, vk)) => {
                                        let vk_label = crate::settings::hotkey_vk_label(vk);
                                        let mut caps: Vec<String> =
                                            crate::settings::hotkey_mods_label(mods)
                                                .split('+')
                                                .map(str::to_string)
                                                .collect();
                                        caps.push(vk_label);
                                        for (i, cap) in caps.iter().enumerate() {
                                            if i > 0 {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    egui::RichText::new("+")
                                                        .size(12.0)
                                                        .line_height(Some(16.0))
                                                        .color(p.text3),
                                                );
                                                ui.add_space(4.0);
                                            }
                                            draw_keycap(ui, cap, p);
                                        }
                                    }
                                    None => {
                                        #[cfg(windows)]
                                        let held = held_modifier_labels();
                                        #[cfg(not(windows))]
                                        let held: Vec<
                                            &'static str,
                                        > = Vec::new();
                                        if held.is_empty() {
                                            let prompt_key = if self.hotkeys.capture_failed {
                                                "set.hotkey.capturing_fallback"
                                            } else {
                                                "set.hotkey.capturing"
                                            };
                                            ui.label(
                                                egui::RichText::new(crate::text::t(
                                                    lang, prompt_key,
                                                ))
                                                .size(12.0)
                                                .line_height(Some(16.0))
                                                .color(if self.hotkeys.capture_failed {
                                                    p.danger_text
                                                } else {
                                                    p.accent_stroke
                                                }),
                                            );
                                        } else {
                                            for (i, cap) in held.iter().enumerate() {
                                                if i > 0 {
                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        egui::RichText::new("+")
                                                            .size(12.0)
                                                            .line_height(Some(16.0))
                                                            .color(p.text3),
                                                    );
                                                    ui.add_space(4.0);
                                                }
                                                draw_keycap(ui, cap, p);
                                            }
                                        }
                                    }
                                });
                            });
                        });
                        // 提示行 caption 11 text3 + 占用红行 + R-21 警示行。
                        ui.label(
                            egui::RichText::new(crate::text::t(lang, "set.hotkey.hint"))
                                .size(12.0)
                                .line_height(Some(theme::DESC_LINE_H))
                                .color(p.text3),
                        );
                        if self.hotkeys.hotkey_apply_failed {
                            ui.label(
                                egui::RichText::new(crate::text::t(lang, "set.hotkey.occupied"))
                                    .size(12.0)
                                    .line_height(Some(16.0))
                                    .color(p.danger_text),
                            );
                        }
                        if let Some((mods, vk)) = self.hotkeys.hotkey_pending {
                            if Self::is_menu_takeover_combo(mods, vk) {
                                // 默认组合 Alt+Space：中性告知全局接管副作用，不劝阻。
                                ui.label(
                                    egui::RichText::new(crate::text::t(
                                        lang,
                                        "set.hotkey.warn_takeover",
                                    ))
                                    .size(12.0)
                                    .line_height(Some(theme::DESC_LINE_H))
                                    .color(p.accent_stroke),
                                );
                            } else if Self::is_system_reserved_combo(mods, vk) {
                                // R-21 保留组合：仍劝阻，danger 色与中性说明区分。
                                ui.label(
                                    egui::RichText::new(crate::text::t(
                                        lang,
                                        "set.hotkey.warn_reserved",
                                    ))
                                    .size(12.0)
                                    .line_height(Some(theme::DESC_LINE_H))
                                    .color(p.danger_text),
                                );
                            }
                        }
                        // N17：命令槽绑定——关键词选择（必须命中既有自定义命令，
                        // ComboBox = Fluent 下拉同款）+ 行内校验错误行。pending
                        // 未捕获时不渲染（先录组合键）。
                        if is_command_slot && self.hotkeys.hotkey_pending.is_some() {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(crate::text::t(
                                    lang,
                                    "set.commandhotkey.keyword_label",
                                ))
                                .size(12.0)
                                .line_height(Some(16.0))
                                .color(p.text2),
                            );
                            let cmds = &self.draft.settings.custom_commands;
                            let labels: Vec<String> = if cmds.is_empty() {
                                vec![crate::text::t(lang, "set.commandhotkey.none").to_string()]
                            } else {
                                cmds.iter()
                                    .map(|c| format!("{}（{}）", c.title, c.primary_keyword()))
                                    .collect()
                            };
                            let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                            let sel_idx = cmds
                                .iter()
                                .position(|c| {
                                    c.primary_keyword() == self.hotkeys.command_slot_keyword
                                })
                                .unwrap_or(usize::MAX);
                            let combo_w = dropdown_width(ui, &label_refs);
                            if let Some(idx) = draw_fluent_dropdown(
                                ui,
                                sel_idx.min(labels.len().saturating_sub(1)),
                                &label_refs,
                                combo_w,
                                p,
                                true,
                            ) {
                                if let Some(c) = cmds.get(idx) {
                                    self.hotkeys.command_slot_keyword =
                                        c.primary_keyword().to_string();
                                    self.hotkeys.command_slot_err = None;
                                }
                            }
                            if let Some(e) = &self.hotkeys.command_slot_err {
                                ui.label(
                                    egui::RichText::new(e)
                                        .size(12.0)
                                        .line_height(Some(16.0))
                                        .color(p.danger_text),
                                );
                            }
                        }
                        ui.add_space(16.0);
                        // ── 按钮行（高 32、间距 8、右对齐；视觉 [保存][重置][取消]）──
                        let row_w = ui.available_width();
                        let (row, _) =
                            ui.allocate_exact_size(egui::vec2(row_w, 32.0), egui::Sense::hover());
                        let applying = self.hotkeys.hotkey_confirm.is_some();
                        let save_text = if applying {
                            crate::text::t(lang, "set.hotkey.applying")
                        } else {
                            crate::text::t(lang, "set.hotkey.save")
                        };
                        let reset_text = crate::text::t(lang, "set.hotkey.dialog_reset");
                        let cancel_text = crate::text::t(lang, "dialog.cancel");
                        // B-2：与按钮绘制同源预算（14/600 + 2×12，最小 96）
                        let save_w = fluent_button_width(ui, save_text, 32.0);
                        let reset_w = fluent_button_width(ui, reset_text, 32.0);
                        let cancel_w = fluent_button_width(ui, cancel_text, 32.0);
                        // 自右向左排布：取消最右 → 重置居中 → 保存最左。
                        let cancel_rect = egui::Rect::from_min_size(
                            egui::pos2(row.right() - cancel_w, row.min.y),
                            egui::vec2(cancel_w, 32.0),
                        );
                        let reset_rect = egui::Rect::from_min_size(
                            egui::pos2(cancel_rect.left() - 8.0 - reset_w, row.min.y),
                            egui::vec2(reset_w, 32.0),
                        );
                        let save_rect = egui::Rect::from_min_size(
                            egui::pos2(reset_rect.left() - 8.0 - save_w, row.min.y),
                            egui::vec2(save_w, 32.0),
                        );
                        // N17：save 语义按目标分派——slot 0 保留「未改动禁用」；
                        // 命令槽要求关键词已选（未选 = 禁用防误存）。
                        let unchanged = !is_command_slot
                            && self.hotkeys.hotkey_pending
                                == Some((
                                    self.draft.settings.hotkey_mods,
                                    self.draft.settings.hotkey_vk,
                                ));
                        let save_enabled = !applying
                            && !unchanged
                            && self.hotkeys.hotkey_pending.is_some()
                            && (!is_command_slot || !self.hotkeys.command_slot_keyword.is_empty());
                        // 保存 = accent 主按钮（禁用 = card 底 + text_disabled，
                        // 仍绘制但点击不生效——无候选 / 未改动 / 应用中）。
                        let (save_fill, save_tcol) = if save_enabled {
                            // A-06：强调底前景随 HC 切换为 highlightText。
                            (p.accent, p.on_accent())
                        } else {
                            (p.card, p.text_disabled)
                        };
                        // A-4 平台例外：热键捕获期按键优先作为候选（钩子独占），
                        // 按钮只做焦点环 + 鼠标，不做 Space/Enter 激活。
                        if crate::ui::confirm::draw_dialog_button(
                            ui,
                            save_rect,
                            "save",
                            save_text,
                            save_fill,
                            save_tcol,
                            save_enabled,
                            save_enabled,
                            false,
                            p.accent_hover,
                            p.accent.gamma_multiply(0.8),
                        ) && save_enabled
                        {
                            save_clicked = true;
                        }
                        if crate::ui::confirm::draw_dialog_button(
                            ui,
                            reset_rect,
                            "reset",
                            reset_text,
                            p.card,
                            p.text,
                            true,
                            true,
                            false,
                            p.control_hover,
                            p.row_pressed,
                        ) {
                            reset_clicked = true;
                        }
                        if crate::ui::confirm::draw_dialog_button(
                            ui,
                            cancel_rect,
                            "cancel",
                            cancel_text,
                            p.card,
                            p.text,
                            true,
                            true,
                            false,
                            p.control_hover,
                            p.row_pressed,
                        ) {
                            cancelled = true;
                        }
                    });
                dialog_rect = frame.response.rect;
            });

        // ── 全屏遮罩（Foreground 层：盖住设置页，Tooltip 面板在其上）──
        // 点击遮罩 = 取消（落在面板内的点击不算，同 confirm.rs §10.1）。
        let screen = ctx.input(|i| i.raw.screen_rect.unwrap_or_else(|| i.viewport_rect()));
        egui::Area::new(egui::Id::new("hotkey_capture_scrim"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::LEFT_TOP, [0.0, 0.0])
            .show(ctx, |ui| {
                // A-6/A-05：遮罩层即模态层；Sense::CLICK 非 focusable。
                ctx.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
                ui.painter().rect_filled(screen, 0.0, theme::overlay(dark));
                let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::CLICK);
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if !dialog_rect.contains(pos) {
                            cancelled = true;
                        }
                    }
                }
            });

        if cancelled {
            self.end_hotkey_capture();
        } else if reset_clicked {
            if self.hotkeys.capture_target == crate::app::CaptureTarget::CommandSlot {
                self.hotkeys.hotkey_pending = None; // N17：重录（无默认可预填）
            } else {
                self.hotkeys.hotkey_pending = Some((
                    self.draft.settings.hotkey_mods,
                    self.draft.settings.hotkey_vk,
                ));
            }
            self.hotkeys.hotkey_apply_failed = false;
            self.hotkeys.command_slot_err = None;
        } else if save_clicked {
            if let Some((mods, vk)) = self.hotkeys.hotkey_pending {
                if self.hotkeys.capture_target == crate::app::CaptureTarget::CommandSlot {
                    // N17：命令槽绑定——校验 + 写设置 + 槽位同步；失败行内
                    // 报错（窗保持开、候选保留可重试），成功关窗 + toast。
                    self.apply_command_slot(mods, vk);
                } else {
                    // 确认流：结果在 poll_hotkey 按 seq 裁决——成功关窗写设置；
                    // 失败清 confirm + 行内报错（窗保持开、候选保留可重试）。
                    self.apply_captured_hotkey(mods, vk);
                }
            }
        }
    }
}
