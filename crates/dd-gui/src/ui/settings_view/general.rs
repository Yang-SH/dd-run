//! O12（2026-10-11）拆分自 `settings_view.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：常规卡族：常规（general）/ 备份导入导出（backup）/ 自定义直达命令（custom_commands）。

use super::*;

/// 常规栏（方案 v3.2 §6.3：6 个 L2 分区 + 24px 分区间距；同分区卡片间距 12）。
/// 分区：启动与界面 / 快捷键 / 扩展与性能 / 效率工具 / 数据 / 关于与诊断。
pub(super) fn draw_general_cards(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let gap = theme::SETTINGS_CARD_GAP;
    // 首个 L2 分区标题与顶栏留 8px 呼吸（其余页首卡直接用卡片上边距）。
    ui.add_space(8.0);
    // ① 启动与界面
    draw_section_title(ui, crate::text::t(lang, "set.group.boot"), p);
    draw_open_view_card(app, ui, p);
    ui.add_space(gap);
    draw_hotkey_card(app, ui, p);
    ui.add_space(gap);
    draw_autostart_card(app, ui, p);
    ui.add_space(gap);
    draw_lang_card(app, ui, p);
    // ② 快捷键（命令热键回到与全局热键同区；按键与交互卡源在 search.rs）
    ui.add_space(24.0);
    draw_section_title(ui, crate::text::t(lang, "set.group.keys"), p);
    draw_command_hotkey_card(app, ui, p);
    ui.add_space(gap);
    super::search::draw_keys_behavior_card(app, ui, p);
    // ③ 扩展与性能
    ui.add_space(24.0);
    draw_section_title(ui, crate::text::t(lang, "set.group.ext"), p);
    draw_warm_capacity_card(app, ui, p);
    // ④ 效率工具
    ui.add_space(24.0);
    draw_section_title(ui, crate::text::t(lang, "set.group.tools"), p);
    draw_custom_commands_card(app, ui, p);
    ui.add_space(gap);
    draw_snippets_card(app, ui, p);
    // ⑤ 数据
    ui.add_space(24.0);
    draw_section_title(ui, crate::text::t(lang, "set.group.data"), p);
    draw_backup_card(app, ui, p);
    ui.add_space(gap);
    draw_usage_card(app, ui, p);
    // ⑥ 关于与诊断（诊断置底）
    ui.add_space(24.0);
    draw_section_title(ui, crate::text::t(lang, "set.group.about"), p);
    draw_about_card(app, ui, p);
    ui.add_space(gap);
    draw_diagnostics_card(app, ui, p);
}

/// 常规栏「打开面板时显示」卡（1-D：自 draw_general_cards 拆出）。
fn draw_open_view_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    // ── 卡 1：打开面板时显示 ──
    let show_all = app.draft.settings.open_view == crate::settings::OpenView::All;
    let mut view_changed: Option<bool> = None;
    let labels = [
        crate::text::t(lang, "set.openview.default"),
        crate::text::t(lang, "set.openview.all"),
    ];
    let selected = usize::from(show_all);
    let combo_w = dropdown_width(ui, &labels);
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        draw_card_header(
            card,
            '\u{E8A9}',
            crate::text::t(lang, "set.openview.name"),
            crate::text::t(lang, "set.openview.desc"),
            theme::PageHue::Basic,
            p,
            glass,
        );
        card.add_space(12.0);
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(ROW_INDENT);
            let left_w = (ui.available_width() - combo_w - 16.0).max(160.0);
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, CONTROL_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new(crate::text::t(lang, "set.openview.row"))
                            .size(14.0)
                            .line_height(Some(20.0))
                            .font(egui::FontId::proportional(14.0))
                            .color(p.text),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().interact_size.y = CONTROL_H;
                if let Some(idx) = draw_fluent_dropdown(ui, selected, &labels, combo_w, p, true) {
                    view_changed = Some(idx == 1);
                }
            });
        });
    });
    if let Some(all) = view_changed {
        app.apply_open_view(ui.ctx(), all);
    }
}

/// 常规栏「全局热键」卡（1-D：自 draw_general_cards 拆出）。
fn draw_hotkey_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let capturing = app.hotkeys.hotkey_capturing;
    // R-15：热键未注册（启动注册失败 / 热键线程死亡）→ 标题行「未注册」徽标。
    let hotkey_unregistered = app.hotkeys.hotkey_unregistered;
    // 捕获回落（钩子 Failed = egui 基础捕获）：提示文案切降级口径
    // （Win / Alt+Space 等系统组合不可录），2026-09-29 真机诊断洞补。
    let capture_fallback = app.hotkeys.hotkey_capturing && app.hotkeys.capture_failed;
    let mods_label = crate::settings::hotkey_mods_label(app.draft.settings.hotkey_mods);
    let vk_label = crate::settings::hotkey_vk_label(app.draft.settings.hotkey_vk);
    let mut caps: Vec<&str> = mods_label.split('+').collect();
    caps.push(vk_label.as_str());
    let mut capture_clicked = false;
    let mut default_clicked = false;
    let change_text_btn = if capturing {
        crate::text::t(lang, "set.hotkey.capturing_btn")
    } else {
        crate::text::t(lang, "set.hotkey.change")
    };
    let reset_text_btn = crate::text::t(lang, "set.hotkey.reset");
    // B-2：与 fluent_button 绘制同源预算（最小 96，含 12px 左右 padding）
    let change_w = fluent_button_width(ui, change_text_btn, CONTROL_H);
    let reset_w = fluent_button_width(ui, reset_text_btn, CONTROL_H);
    // 8 = Change 与 Reset 之间的 gap，4 = 卡片内右边距
    let buttons_total_w = change_w + reset_w + 8.0 + 4.0;
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            draw_card_badge(ui, '\u{E92E}', theme::PageHue::Basic, p, glass);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_min_height(36.0);
                ui.horizontal(|ui| {
                    ui.label(
                        crate::theme::semibold_title(crate::text::t(lang, "set.hotkey.name"), 16.0)
                            .color(p.text),
                    );
                    // R-15：失败渲染口径（与扩展卡 shadow_warn 同款 danger 色），
                    // 提示当前组合键帽仅是「设置值」，实际并未注册生效。
                    if hotkey_unregistered {
                        ui.add_space(theme::SETTINGS_CARD_GAP);
                        ui.label(
                            egui::RichText::new(crate::text::t(lang, "set.hotkey.unregistered"))
                                .size(12.0)
                                .line_height(Some(16.0))
                                .color(p.danger_text),
                        );
                    }
                });
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(crate::text::t(lang, "set.hotkey.desc"))
                            .size(12.0)
                            .line_height(Some(theme::DESC_LINE_H))
                            .color(p.text3),
                    )
                    .wrap(),
                );
            });
        });
        card.add_space(4.0);
        let (row_capture_clicked, row_default_clicked) = draw_hotkey_current_row(
            card,
            p,
            lang,
            capturing,
            capture_fallback,
            &caps,
            change_text_btn,
            reset_text_btn,
            buttons_total_w,
        );
        capture_clicked = row_capture_clicked;
        default_clicked = row_default_clicked;
    });
    if capture_clicked {
        app.start_hotkey_capture();
    }
    if default_clicked {
        app.apply_hotkey_default();
    }
}

/// 常规栏「全局热键」卡：当前组合行 + 恢复默认 / 更改按钮。
#[allow(clippy::too_many_arguments)]
fn draw_hotkey_current_row(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    lang: crate::settings::Lang,
    capturing: bool,
    capture_fallback: bool,
    caps: &[&str],
    change_text_btn: &str,
    reset_text_btn: &str,
    buttons_total_w: f32,
) -> (bool, bool) {
    let mut capture_clicked = false;
    let mut default_clicked = false;
    // 当前组合行：「当前组合」+ 大号键帽 …… 右侧 [恢复默认][更改]
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(ROW_INDENT);
        ui.set_min_height(36.0);
        // combo 区：宽度 = available - buttons_total_w，下限 80px
        let combo_w = (ui.available_width() - buttons_total_w).max(80.0);
        ui.allocate_ui(egui::vec2(combo_w, 36.0), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(
                    egui::RichText::new(crate::text::t(lang, "set.hotkey.current"))
                        .size(14.0)
                        .line_height(Some(20.0))
                        .color(p.text),
                );
                ui.add_space(12.0);
                if capturing {
                    let prompt_key = if capture_fallback {
                        "set.hotkey.capturing_fallback"
                    } else {
                        "set.hotkey.capturing"
                    };
                    ui.label(
                        egui::RichText::new(crate::text::t(lang, prompt_key))
                            .size(14.0)
                            .color(if capture_fallback {
                                p.danger_text
                            } else {
                                p.accent_stroke
                            }),
                    );
                } else {
                    for (i, cap) in caps.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("+").size(12.0).color(p.text3));
                            ui.add_space(4.0);
                        }
                        draw_keycap(ui, cap, p);
                    }
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            // v4.9：Fluent 标准次级按钮（32px/文字 14）——旧 26px/12px
            // 纯文字样式不符合 Fluent 控件规范（真机 2026-09-06 反馈
            // "恢复默认/更改不像按钮"）。
            // 2026-09-29 B 方案后 Win 修饰可经 LL 钩子捕获（Win+X 组合
            // 可录）；「恢复默认」仍保留——一键还原默认组合 Alt+Space。
            // 效果页顺序：右侧自右向左依次为 [恢复默认][更改] 的镜像——
            // 视觉从左到右为 [更改][恢复默认]。
            if !capturing && fluent_button(ui, reset_text_btn, p) {
                default_clicked = true;
            }
            // v4.15 三轮反馈：两按钮贴在一起——外层 horizontal 已置
            // item_spacing.x=0 且被本子 ui 继承，按钮间需显式 8px
            // （buttons_total_w 预算里已含此 8）。
            ui.add_space(theme::SETTINGS_CARD_GAP);
            if fluent_button(ui, change_text_btn, p) {
                capture_clicked = true;
            }
        });
    });
    (capture_clicked, default_clicked)
}

/// 常规栏「开机自启」卡（1-D：自 draw_general_cards 拆出）。
fn draw_autostart_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let autostart_on = app.draft.settings.autostart;
    let mut autostart_toggled = false;
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            draw_card_badge(ui, '\u{E7E8}', theme::PageHue::Basic, p, glass);
            ui.add_space(12.0);
            // 右侧开关 40 宽 + 16 间距预算，左列 allocate_ui 锁宽——长英文
            // 描述在左列范围内换行，不再占满整行把开关顶到右缘叠画
            // （同语言卡 v4.15 / 按键卡 D42 修法）。
            let left_w = (ui.available_width() - 40.0 - 16.0).max(160.0);
            ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_min_height(40.0);
                    ui.label(
                        crate::theme::semibold_title(
                            crate::text::t(lang, "set.autostart.name"),
                            16.0,
                        )
                        .color(p.text),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::text::t(lang, "set.autostart.desc"))
                                .size(12.0)
                                .line_height(Some(theme::DESC_LINE_H))
                                .color(p.text3),
                        )
                        .wrap(),
                    );
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                autostart_toggled = draw_switch_fn(
                    ui,
                    autostart_on,
                    crate::text::t(lang, "set.autostart.name"),
                    p,
                );
            });
        });
    });
    if autostart_toggled {
        app.apply_autostart(!autostart_on);
    }
}

/// 常规栏「语言」卡（1-D：自 draw_general_cards 拆出）。
fn draw_lang_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang_pref = app.draft.settings.lang;
    let lang_eff = app.view.lang_effective;
    let mut lang_picked: Option<crate::settings::Lang> = None;
    let labels = [
        crate::text::t(lang_eff, "lang.follow_system"),
        crate::text::t(lang_eff, "lang.zh_cn"),
        crate::text::t(lang_eff, "lang.en_us"),
    ];
    // Lang 序：FollowSystem=0 / ZhCn=1 / EnUs=2，与 labels 严格对齐。
    let selected_idx = lang_pref as usize;
    // D42/K3：宽度自适应——内容短恒落下限 180（= D38 规格，行为不变）。
    let combo_w = dropdown_width(ui, &labels);
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // 左：徽章 + 标题描述（强制宽度 = available - combo_w - gap，
            // 确保描述 Label 在此范围内 wrap，不再延伸覆盖右侧下拉）
            let left_w = (ui.available_width() - combo_w - 16.0).max(160.0);
            ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    draw_card_badge(ui, '\u{E774}', theme::PageHue::Basic, p, glass);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_min_height(40.0);
                        ui.label(
                            crate::theme::semibold_title(
                                crate::text::t(lang_eff, "settings.lang.name"),
                                16.0,
                            )
                            .color(p.text),
                        );
                        ui.add_space(2.0);
                        // 关键修复：wrap() 让长描述在左列范围内换行
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(crate::text::t(lang_eff, "settings.lang.desc"))
                                    .size(12.0)
                                    .line_height(Some(theme::DESC_LINE_H))
                                    .color(p.text3),
                            )
                            .wrap(),
                        );
                    });
                });
            });
            // 右：自绘 Fluent 下拉（替换 egui ComboBox）
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                use crate::settings::Lang;
                if let Some(idx) = draw_fluent_dropdown(ui, selected_idx, &labels, combo_w, p, true)
                {
                    lang_picked = Some(match idx {
                        0 => Lang::FollowSystem,
                        1 => Lang::ZhCn,
                        _ => Lang::EnUs,
                    });
                }
            });
        });
    });
    if let Some(l) = lang_picked {
        app.apply_lang(l);
    }
}

/// 常规栏「预热容量」卡（1-D：自 draw_general_cards 拆出）。
fn draw_warm_capacity_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang_eff = app.view.lang_effective;
    let warm_labels: Vec<String> = (1..=crate::settings::WARM_CAPACITY_MAX as u32)
        .map(|n| n.to_string())
        .collect();
    let warm_labels: Vec<&str> = warm_labels.iter().map(String::as_str).collect();
    // 序：idx 0..15 ↔ 容量 1..16，严格对齐。
    let warm_selected = app.draft.settings.warm_capacity as usize - 1;
    let mut warm_picked: Option<u8> = None;
    let warm_combo_w = dropdown_width(ui, &warm_labels);
    // 加固③：临界实时提示数据（克隆进闭包避免借位冲突）——已装扩展数
    // （内置 + sidecar 清单，pool.exts）vs 当前容量。
    let warm_installed = app.pool.exts.len();
    let warm_cap = app.draft.settings.warm_capacity as usize;
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let left_w = (ui.available_width() - warm_combo_w - 16.0).max(160.0);
            ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    draw_card_badge(ui, '\u{E9F5}', theme::PageHue::Basic, p, glass);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_min_height(40.0);
                        ui.label(
                            crate::theme::semibold_title(
                                crate::text::t(lang_eff, "set.warm_capacity.name"),
                                16.0,
                            )
                            .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(crate::text::t(
                                    lang_eff,
                                    "set.warm_capacity.desc",
                                ))
                                .size(12.0)
                                .line_height(Some(theme::DESC_LINE_H))
                                .color(p.text3),
                            )
                            .wrap(),
                        );
                        // 加固③：临界实时提示——已装 N 个 / 容量 M；N ≥ M 时
                        // 追加 danger 警告行（纯展示防呆，不动池逻辑/默认值）。
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(
                                crate::text::t(lang_eff, "set.warm_capacity.dynamic")
                                    .replace("{n}", &warm_installed.to_string())
                                    .replace("{m}", &warm_cap.to_string()),
                            )
                            .size(12.0)
                            .line_height(Some(16.0))
                            .color(p.text3),
                        );
                        if warm_installed >= warm_cap {
                            ui.label(
                                egui::RichText::new(crate::text::t(
                                    lang_eff,
                                    "set.warm_capacity.warn",
                                ))
                                .size(12.0)
                                .line_height(Some(16.0))
                                .color(p.danger_text),
                            );
                        }
                    });
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(idx) =
                    draw_fluent_dropdown(ui, warm_selected, &warm_labels, warm_combo_w, p, true)
                {
                    warm_picked = Some((idx + 1) as u8);
                }
            });
        });
    });
    if let Some(cap) = warm_picked {
        app.apply_warm_capacity(cap);
    }
}

/// 常规栏「命令热键」卡（N17，2026-11-22）：第二热键基建——≤3 槽全局
/// 组合键直接触发自定义命令。绑定行（组合键 → 关键词 + 删除）+「录制
/// 组合键」（复用捕获模态，capture_target = CommandSlot；对话框内选
/// 关键词后保存，校验失败行内报错）。绑定属机器态随导入保留本机现值。
pub(super) fn draw_command_hotkey_card(
    app: &mut SettingsUi<'_>,
    ui: &mut egui::Ui,
    p: &theme::Palette,
) {
    let lang = app.view.lang_effective;
    let mut delete_idx: Option<usize> = None;
    let mut record_clicked = false;
    let bindings = app.draft.settings.command_hotkeys.clone();
    let full = bindings.len() >= crate::settings::COMMAND_HOTKEY_CAP;
    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_card_header(
            card,
            '\u{E92E}',
            crate::text::t(lang, "set.commandhotkey.name"),
            crate::text::t(lang, "set.commandhotkey.desc"),
            theme::PageHue::Basic,
            p,
            app.window.backdrop_active,
        );
        card.add_space(8.0);
        for (i, h) in bindings.iter().enumerate() {
            card.horizontal(|ui| {
                ui.add_space(ROW_INDENT);
                ui.label(
                    egui::RichText::new(crate::settings::hotkey_combo_label(h.mods, h.vk))
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.text),
                );
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("→ {}", h.keyword))
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.text3),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fluent_button_small(ui, crate::text::t(lang, "set.commandhotkey.delete"), p)
                    {
                        delete_idx = Some(i);
                    }
                });
            });
            card.add_space(4.0);
        }
        card.add_space(4.0);
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            if !full && fluent_button_small(ui, crate::text::t(lang, "set.commandhotkey.record"), p)
            {
                record_clicked = true;
            }
        });
    });
    if let Some(i) = delete_idx {
        app.draft.settings.command_hotkeys.remove(i);
        app.save_settings_with_feedback();
        app.sync_command_hotkey_slots();
    }
    if record_clicked {
        app.start_command_hotkey_capture();
    }
}

/// 常规栏「文本片段」卡（N18，2026-11-22）：一档 = 面板内搜片段 → Enter
/// 复制剪贴板。列表行（名称 → 关键词 + 删除）+ 添加表单（名称 / 关键词 /
/// 多行正文；校验失败行内报错）。`;keyword` 全局展开维持缓办（§3.2）。
pub(super) fn draw_snippets_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let mut delete_kw: Option<String> = None;
    let mut add_clicked = false;
    let snippets = app.draft.settings.snippets.clone();
    let full = snippets.len() >= crate::settings::SNIPPET_CAP;
    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_card_header(
            card,
            '\u{E8C8}',
            crate::text::t(lang, "set.snippet.name"),
            crate::text::t(lang, "set.snippet.desc"),
            theme::PageHue::Basic,
            p,
            app.window.backdrop_active,
        );
        card.add_space(8.0);
        for sn in &snippets {
            card.horizontal(|ui| {
                ui.add_space(ROW_INDENT);
                ui.label(
                    egui::RichText::new(&sn.name)
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.text),
                );
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("→ {}", sn.keyword))
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.text3),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fluent_button_small(ui, crate::text::t(lang, "set.snippet.delete"), p) {
                        delete_kw = Some(sn.keyword.clone());
                    }
                });
            });
        }
        if !snippets.is_empty() {
            card.add_space(8.0);
        }
        add_clicked = draw_snippet_add_form(app, card, p, lang, full);
    });
    if let Some(kw) = delete_kw {
        if app.draft.settings.remove_snippet(&kw) {
            app.save_settings_with_feedback();
            app.draft.engines_dirty = true;
        }
    }
    if add_clicked {
        let name = app.draft.snippet_name_buf.clone();
        let keyword = app.draft.snippet_keyword_buf.clone();
        let text = app.draft.snippet_text_buf.clone();
        match app.draft.settings.add_snippet(&name, &keyword, &text) {
            Ok(()) => {
                app.draft.snippet_name_buf.clear();
                app.draft.snippet_keyword_buf.clear();
                app.draft.snippet_text_buf.clear();
                app.draft.snippet_err = None;
                app.save_settings_with_feedback();
                app.draft.engines_dirty = true;
            }
            Err(e) => app.draft.snippet_err = Some(e),
        }
    }
}

/// 常规栏「文本片段」卡：名称 / 关键词 / 多行正文添加表单。
fn draw_snippet_add_form(
    app: &mut SettingsUi<'_>,
    card: &mut egui::Ui,
    p: &theme::Palette,
    lang: crate::settings::Lang,
    full: bool,
) -> bool {
    let mut add_clicked = false;
    // ── 添加表单（名称 / 关键词 / 多行正文）──
    // S-18：与同页 textbox 同源的 32px 自绘 Fluent 输入框（多行正文
    // 走 84px 多行变体），不再混用 egui 默认 TextEdit 外观。
    card.horizontal(|ui| {
        ui.add_space(ROW_INDENT);
        ui.label(
            egui::RichText::new(crate::text::t(lang, "set.snippet.name_label"))
                .size(12.0)
                .line_height(Some(16.0))
                .color(p.text2),
        );
        ui.add_space(6.0);
        draw_fluent_textbox(
            ui,
            140.0,
            "set-snippet-name",
            &mut app.draft.snippet_name_buf,
            "",
            p,
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(crate::text::t(lang, "set.snippet.keyword_label"))
                .size(12.0)
                .line_height(Some(16.0))
                .color(p.text2),
        );
        ui.add_space(6.0);
        draw_fluent_textbox(
            ui,
            120.0,
            "set-snippet-keyword",
            &mut app.draft.snippet_keyword_buf,
            "",
            p,
        );
    });
    card.add_space(4.0);
    card.horizontal(|ui| {
        ui.add_space(ROW_INDENT);
        let row_w = ui.available_width();
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(crate::text::t(lang, "set.snippet.text_label"))
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.text2),
            );
            ui.add_space(4.0);
            draw_fluent_textbox_multiline(
                ui,
                row_w,
                "set-snippet-text",
                &mut app.draft.snippet_text_buf,
                "",
                p,
            );
        });
    });
    if let Some(e) = &app.draft.snippet_err {
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            ui.label(
                egui::RichText::new(e)
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.danger_text),
            );
        });
    }
    card.add_space(4.0);
    card.horizontal(|ui| {
        ui.add_space(ROW_INDENT);
        if !full && fluent_button_small(ui, crate::text::t(lang, "set.snippet.add"), p) {
            add_clicked = true;
        }
    });
    add_clicked
}

/// 常规栏「关于」卡（§5.2）：当前版本 + 「检查更新」按钮 + 「启动时检查」
/// 开关。检查经后台 curl（3s 超时）→ toast；无网络/超时给出可读失败原因。
pub(super) fn draw_about_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let mut check_clicked = false;
    let mut download_clicked = false;
    // O17：下载态快照（克隆避免闭包借位冲突；`update_rx.is_some()` 覆盖检查在途）。
    let downloading = app.view.update_downloading || app.view.update_rx.is_some();
    let update_available = app.view.update_available.clone();
    let autostart_check_on = app.draft.settings.check_updates;
    let mut autostart_check_toggled = false;
    let glass = app.window.backdrop_active;
    draw_settings_card_frame(ui, p, glass, |card| {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            draw_card_badge(ui, '\u{E946}', theme::PageHue::Basic, p, glass);
            ui.add_space(12.0);
            // 右侧开关 40 宽 + 16 间距预算，左列锁宽（autostart 卡同款修法）
            let left_w = (ui.available_width() - 40.0 - 16.0).max(160.0);
            ui.allocate_ui(egui::vec2(left_w, 40.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_min_height(40.0);
                    ui.label(
                        crate::theme::semibold_title(crate::text::t(lang, "set.about.name"), 16.0)
                            .color(p.text),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                crate::text::t(lang, "set.about.desc")
                                    .replace("{version}", crate::update_check::CURRENT_VERSION),
                            )
                            .size(12.0)
                            .line_height(Some(theme::DESC_LINE_H))
                            .color(p.text3),
                        )
                        .wrap(),
                    );
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                autostart_check_toggled = draw_switch_fn(
                    ui,
                    autostart_check_on,
                    crate::text::t(lang, "set.about.autostart_check"),
                    p,
                );
            });
        });
        card.add_space(8.0);
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            if fluent_button_small(ui, crate::text::t(lang, "set.about.check"), p) {
                check_clicked = true;
            }
        });
        // O17：Available 态第二行——「下载新版」（下载在途改显进行中文案，
        // 不渲染按钮防重复触发；不做自替换，下载+校验+指引边界承原案）。
        if update_available.is_some() {
            card.add_space(8.0);
            card.horizontal(|ui| {
                ui.add_space(ROW_INDENT);
                if downloading {
                    ui.label(
                        egui::RichText::new(crate::text::t(lang, "set.about.downloading"))
                            .size(12.0)
                            .line_height(Some(16.0))
                            .color(p.text3),
                    );
                } else if fluent_button_small(ui, crate::text::t(lang, "set.about.download"), p) {
                    download_clicked = true;
                }
            });
        }
    });
    if check_clicked {
        app.start_update_check();
    }
    if download_clicked {
        app.start_update_download();
    }
    if autostart_check_toggled {
        app.draft.settings.check_updates = !autostart_check_on;
        app.save_settings_with_feedback();
    }
}

/// 常规栏「使用数据」卡（§5.1）：说明 + 「重置使用数据」按钮
///（卡式样复用诊断卡——图标 + 标题/说明 + 小按钮行）。
pub(super) fn draw_usage_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.view.lang_effective;
    let mut reset = false;
    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_card_header(
            card,
            '\u{E9D2}',
            crate::text::t(lang, "set.usage.name"),
            crate::text::t(lang, "set.usage.desc"),
            theme::PageHue::Basic,
            p,
            app.window.backdrop_active,
        );
        card.add_space(8.0);
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            if fluent_button_small(ui, crate::text::t(lang, "set.usage.reset"), p) {
                reset = true;
            }
        });
    });
    if reset {
        app.reset_usage_data();
    }
}

/// 常规栏「导入 / 导出设置」卡（N5，2026-10-04）：导出 = 数据目录下
/// `dd-settings-backup.json`（原子写，机器态剔除，路径上屏便于拷贝）；
/// 导入 = 同文件读回 → 容错解析 → 两步确认（点击变「确认导入」，5s
/// 未确认自动撤销——`appearance_reset_armed` 同范式）→ 覆盖并应用。
/// 失败一律 toast（复用既有 toast 组件；spec §4.5 零文件对话框依赖——
/// 固定路径 + 展示路径）。
pub(super) fn draw_backup_card(app: &mut SettingsUi<'_>, ui: &mut egui::Ui, p: &theme::Palette) {
    use std::time::{Duration, Instant};
    const ARM_WINDOW: Duration = Duration::from_secs(5);
    let lang = app.view.lang_effective;
    let armed = app
        .draft
        .settings_import_armed
        .map(|t| t.elapsed() < ARM_WINDOW)
        .unwrap_or(false);
    if app.draft.settings_import_armed.is_some() && !armed {
        app.draft.settings_import_armed = None; // 超时自动撤销
    }
    let import_label = crate::text::t(
        lang,
        if armed {
            "set.backup.armed"
        } else {
            "set.backup.import"
        },
    );
    // 加固②：备份环一键恢复按钮（两步武装确认，同导入按钮口径；恒可用
    // ——无备份时点击给出可读失败 toast，不静默）。
    let restore_armed = app
        .draft
        .backup_restore_armed
        .map(|t| t.elapsed() < ARM_WINDOW)
        .unwrap_or(false);
    if app.draft.backup_restore_armed.is_some() && !restore_armed {
        app.draft.backup_restore_armed = None; // 超时自动撤销
    }
    let restore_label = crate::text::t(
        lang,
        if restore_armed {
            "set.backup.restore_armed"
        } else {
            "set.backup.restore"
        },
    );
    let mut export_clicked = false;
    let mut import_clicked = false;
    let mut restore_clicked = false;
    let backup_path = PaletteApp::settings_backup_path();

    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_backup_card_header(card, p, lang, app.window.backdrop_active);
        card.add_space(8.0);
        // ── 备份路径上屏（mono 截断，便于用户整行拷贝）──
        if let Some(path) = &backup_path {
            card.horizontal(|ui| {
                ui.add_space(ROW_INDENT);
                let path_resp = ui.add(
                    egui::Label::new(
                        egui::RichText::new(path.display().to_string())
                            .size(12.0)
                            .line_height(Some(16.0))
                            .color(p.text3)
                            .monospace(),
                    )
                    .truncate()
                    // A-12：路径标签可 Tab 聚焦，聚焦时同样显示完整路径。
                    .sense(egui::Sense::focusable_noninteractive()),
                );
                if crate::ui::focus::hover_ok(ui, path_resp.rect) || path_resp.has_focus() {
                    path_resp.show_tooltip_text(path.display().to_string());
                }
            });
        }
        card.add_space(4.0);
        // ── 动作行：导出 + 导入并覆盖（两步确认）+ 备份环恢复（两步确认）──
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                import_clicked = fluent_button(ui, import_label, p);
                ui.add_space(theme::SETTINGS_CARD_GAP);
                export_clicked = fluent_button(ui, crate::text::t(lang, "set.backup.export"), p);
                ui.add_space(theme::SETTINGS_CARD_GAP);
                restore_clicked = fluent_button(ui, restore_label, p);
            });
        });
    });

    if export_clicked {
        app.export_settings_backup();
    }
    if import_clicked {
        if armed {
            app.draft.settings_import_armed = None;
            app.import_settings_backup(ui.ctx());
        } else {
            app.draft.settings_import_armed = Some(Instant::now());
            ui.ctx().request_repaint_after(ARM_WINDOW); // 超时后重绘 → 按钮复原
        }
    }
    if restore_clicked {
        if restore_armed {
            app.draft.backup_restore_armed = None;
            app.restore_from_backup_ring(ui.ctx());
        } else {
            app.draft.backup_restore_armed = Some(Instant::now());
            ui.ctx().request_repaint_after(ARM_WINDOW); // 超时后重绘 → 按钮复原
        }
    }
}

/// 常规栏「导入 / 导出设置」卡：L1 卡头（蓝徽章 + 16/22 标题 + 12/18 描述）。
fn draw_backup_card_header(
    card: &mut egui::Ui,
    p: &theme::Palette,
    lang: crate::settings::Lang,
    glass_card: bool,
) {
    draw_card_header(
        card,
        '\u{E8AB}',
        crate::text::t(lang, "set.backup.name"),
        crate::text::t(lang, "set.backup.desc"),
        theme::PageHue::Basic,
        p,
        glass_card,
    );
}

/// 常规栏「自定义命令」卡（N1，2026-10-04）：关键词直达 URL / 本地路径。
/// 交互范式复用搜索引擎卡——列表行（名称 + 关键词 + 目标截断 + 删除，
/// D42 行规格 32px）+ 底部添加区（类型下拉 + 名称/关键词/目标输入 +
/// 「添加」按钮）。校验经 [`crate::settings::CustomCommand::new`]（trim /
/// 小写化 / 空字段与空白关键词拒绝）+ 关键词唯一性，错误行 danger 提示。
pub(super) fn draw_custom_commands_card(
    app: &mut SettingsUi<'_>,
    ui: &mut egui::Ui,
    p: &theme::Palette,
) {
    let lang = app.view.lang_effective;
    let cmds = app.draft.settings.custom_commands.clone();
    let kind_idx = app.draft.custom_kind_idx;
    let mut remove_keyword: Option<String> = None;
    let mut kind_picked: Option<usize> = None;
    let mut add_clicked = false;

    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_custom_commands_header(app, card, lang, p);
        draw_custom_command_rows(card, &cmds, lang, p, &mut remove_keyword);
        card.add_space(8.0);
        let (picked, added) = draw_custom_command_add_form(app, card, lang, p, kind_idx);
        kind_picked = picked;
        add_clicked = added;
    });

    // ── 闭包外应用交互结果 ──
    if let Some(idx) = kind_picked {
        app.draft.custom_kind_idx = idx;
    }
    if let Some(keyword) = remove_keyword {
        app.delete_custom_command(&keyword);
    }
    if add_clicked {
        apply_custom_command_add(app, lang);
    }
}

/// 自定义命令卡头：L1 卡头（蓝徽章）+ 间距。
fn draw_custom_commands_header(
    app: &SettingsUi<'_>,
    card: &mut egui::Ui,
    lang: crate::settings::Lang,
    p: &theme::Palette,
) {
    draw_card_header(
        card,
        '\u{E71B}',
        crate::text::t(lang, "set.custom.name"),
        crate::text::t(lang, "set.custom.desc"),
        theme::PageHue::Basic,
        p,
        app.window.backdrop_active,
    );
    card.add_space(8.0);
}

/// 添加区（下拉类型 + 名称/关键词 + 目标 + 错误行），返回 `(类型选择, 是否添加)`。
fn draw_custom_command_add_form(
    app: &mut SettingsUi<'_>,
    card: &mut egui::Ui,
    lang: crate::settings::Lang,
    p: &theme::Palette,
    kind_idx: usize,
) -> (Option<usize>, bool) {
    let kind_labels = [
        crate::text::t(lang, "set.custom.kind_url"),
        crate::text::t(lang, "set.custom.kind_path"),
    ];
    let mut kind_picked = None;
    let mut add_clicked = false;
    // ── 添加区 · 行 1：类型下拉 + 名称 + 关键词（均 CONTROL_H 高同线）──
    card.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(ROW_INDENT);
        if let Some(idx) = draw_fluent_dropdown(ui, kind_idx, &kind_labels, 110.0, p, true) {
            kind_picked = Some(idx);
        }
        let pair_w = (ui.available_width() - 8.0) / 2.0;
        draw_fluent_textbox(
            ui,
            pair_w,
            "dd-custom-title",
            &mut app.draft.custom_title_buf,
            crate::text::t(lang, "set.custom.title_hint"),
            p,
        );
        draw_fluent_textbox(
            ui,
            pair_w,
            "dd-custom-keyword",
            &mut app.draft.custom_keyword_buf,
            crate::text::t(lang, "set.custom.keyword_hint"),
            p,
        );
    });
    card.add_space(8.0);
    // ── 添加区 · 行 2：目标输入（flex）+「添加」按钮 ──
    card.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(ROW_INDENT);
        let add_label = crate::text::t(lang, "set.custom.add");
        let btn_w = fluent_button_width(ui, add_label, CONTROL_H);
        let target_w = (ui.available_width() - btn_w - 8.0).max(160.0);
        draw_fluent_textbox(
            ui,
            target_w,
            "dd-custom-target",
            &mut app.draft.custom_target_buf,
            crate::text::t(lang, "set.custom.target_hint"),
            p,
        );
        if fluent_button(ui, add_label, p) {
            add_clicked = true;
        }
    });
    if let Some(err) = &app.draft.custom_add_err {
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            ui.label(
                egui::RichText::new(err.clone())
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.danger_text),
            );
        });
    }
    (kind_picked, add_clicked)
}

/// 应用「添加自定义命令」：校验、重复关键词检查、写入并保存。
fn apply_custom_command_add(app: &mut SettingsUi<'_>, lang: crate::settings::Lang) {
    let kind = if app.draft.custom_kind_idx == 0 {
        crate::settings::CustomCommandKind::Url
    } else {
        crate::settings::CustomCommandKind::Path
    };
    match crate::settings::CustomCommand::new(
        &app.draft.custom_title_buf,
        &app.draft.custom_keyword_buf,
        kind,
        &app.draft.custom_target_buf,
    ) {
        Some(c) => {
            if app.draft.settings.custom_commands.iter().any(|x| {
                // N19：段级唯一——新命令的任一关键词段与既有任一段
                // 重复即拒绝（单关键词形态 = 单段，行为不变）。
                c.keyword
                    .split(',')
                    .any(|seg| x.keyword.split(',').any(|e| e == seg))
            }) {
                app.draft.custom_add_err =
                    Some(crate::text::t(lang, "set.custom.dup_keyword").to_string());
            } else {
                app.draft.settings.custom_commands.push(c);
                app.draft.custom_title_buf.clear();
                app.draft.custom_keyword_buf.clear();
                app.draft.custom_target_buf.clear();
                app.draft.custom_add_err = None;
                // 与删除同一落盘 + 重聚合口径（复用 engines_dirty 消费点）。
                app.draft.engines_dirty = true;
                app.save_settings_with_feedback();
            }
        }
        None => {
            app.draft.custom_add_err = Some(crate::text::t(lang, "set.custom.invalid").to_string());
        }
    }
}

/// 已有自定义命令列表（名称 + 关键词 + 目标截断 + 删除；空态提示）。
fn draw_custom_command_rows(
    card: &mut egui::Ui,
    cmds: &[crate::settings::CustomCommand],
    lang: crate::settings::Lang,
    p: &theme::Palette,
    remove_keyword: &mut Option<String>,
) {
    // ── 已有命令列表：名称 + 关键词 + 目标截断 + 删除（同引擎行 32px，
    // hover 底与 tooltip 惯用法一致）──
    for c in cmds {
        let (row_rect, _row_resp) = card.allocate_exact_size(
            egui::vec2(card.available_width(), 32.0),
            egui::Sense::hover(),
        );
        let hovered_now = crate::ui::focus::hover_ok(card, row_rect);
        if hovered_now {
            card.painter()
                .rect_filled(row_rect, egui::CornerRadius::same(4), p.control_hover);
        }
        let mut row_ui = card.new_child(
            egui::UiBuilder::new()
                .max_rect(row_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row_ui.spacing_mut().item_spacing.x = 0.0;
        row_ui.add_space(ROW_INDENT);
        row_ui.label(egui::RichText::new(&c.title).size(14.0).color(p.text));
        row_ui.add_space(12.0);
        row_ui.label(
            egui::RichText::new(format!("@{}", c.keyword))
                .size(12.0)
                .line_height(Some(16.0))
                .color(p.text3)
                .monospace(),
        );
        row_ui.add_space(12.0);
        let del_label = crate::text::t(lang, "set.custom.delete");
        let font12 = egui::FontId::proportional(12.0);
        let btn_w = (text_width(&row_ui, del_label, font12) + 16.0).max(32.0);
        let font_mono = egui::FontId::monospace(12.0);
        let target_avail = (row_ui.available_width() - btn_w - 12.0).max(1.0);
        let target_truncated = text_width(&row_ui, &c.target, font_mono) > target_avail;
        let target_resp = row_ui.add_sized(
            egui::vec2(target_avail, 16.0),
            egui::Label::new(
                egui::RichText::new(&c.target)
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.text3)
                    .monospace(),
            )
            .truncate()
            // A-12：命令目标可 Tab 聚焦，聚焦时出完整文本。
            .sense(egui::Sense::focusable_noninteractive()),
        );
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            if fluent_button_small(ui, del_label, p) {
                *remove_keyword = Some(c.keyword.clone());
            }
        });
        if target_truncated && (hovered_now || target_resp.has_focus()) {
            target_resp.show_tooltip_text(c.target.clone());
        }
    }
    if cmds.is_empty() {
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            ui.label(
                egui::RichText::new(crate::text::t(lang, "set.custom.none"))
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.text3),
            );
        });
    }
}

/// P2-5.3②③（dd-run-改进分析.md §5.3）：「诊断」卡——日志留存说明 +
/// 「打开日志目录」/「导出诊断报告」两个动作。逻辑收在
/// `PaletteApp::open_logs_dir` / `export_diagnostic`（本卡只做触发与反馈）。
pub(super) fn draw_diagnostics_card(
    app: &mut SettingsUi<'_>,
    ui: &mut egui::Ui,
    p: &theme::Palette,
) {
    let lang = app.view.lang_effective;
    let mut open_logs = false;
    let mut export_diag = false;
    draw_settings_card_frame(ui, p, app.window.backdrop_active, |card| {
        draw_card_header(
            card,
            '\u{E9D9}',
            crate::text::t(lang, "set.diag.name"),
            crate::text::t(lang, "set.diag.desc"),
            theme::PageHue::Basic,
            p,
            app.window.backdrop_active,
        );
        card.add_space(8.0);
        card.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            if fluent_button_small(ui, crate::text::t(lang, "set.diag.open_logs"), p) {
                open_logs = true;
            }
            ui.add_space(theme::SETTINGS_CARD_GAP);
            if fluent_button_small(ui, crate::text::t(lang, "set.diag.export"), p) {
                export_diag = true;
            }
        });
    });
    if open_logs {
        app.open_logs_dir(ui.ctx());
    }
    if export_diag {
        app.export_diagnostic();
    }
}
