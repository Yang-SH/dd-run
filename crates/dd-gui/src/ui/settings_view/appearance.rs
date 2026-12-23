//! O12（2026-10-11）拆分自 `settings_view.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：外观卡族：主题三选（appearance）/ 材质（material）/ 背景图（background_image）/ 密度（density）/ 恢复默认外观（reset_appearance）。

use super::*;

impl PaletteApp {
    /// 外观栏：主题外观卡（radio-card 三选，§08.1 沿用；验收 B1/B2）。
    ///
    /// 选中态 = 2px accent + accent_soft 底 + 实心圆点；未选 = 1px
    /// border-strong + input_fill 底 + 空心圆点（1.5px stroke）。
    /// 选择即生效：点击 radio-card 立即 `apply_theme_pref`（set_theme + save）。
    pub(super) fn draw_appearance_card(&mut self, ui: &mut egui::Ui, p: &theme::Palette) {
        let dark = ui.visuals().dark_mode;
        let lang = self.view.lang_effective;
        let mut pick: Option<crate::settings::ThemePref> = None;
        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            // 主题 icon + 名称 + 描述（16px / 14/20 / 12/16 fg-2 / text / text-3）
            // item_spacing.x 清零：gap 严格 12px（§08 CSS setting-row gap），不受
            // egui 默认 8px item_spacing 叠加影响。
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(CARD_ICON, CARD_ICON), egui::Sense::hover());
                ui.painter().text(
                    icon_rect.center() + egui::vec2(0.0, 1.0), // +1px 光学下移：Fluent glyph 墨迹重心偏上，对齐标题行
                    egui::Align2::CENTER_CENTER,
                    '\u{E790}',
                    egui::FontId::proportional(CARD_ICON),
                    p.text2,
                );
                ui.add_space(12.0); // gap 12（§08 CSS setting-row gap）
                ui.vertical(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(
                        crate::theme::semibold_title(crate::text::t(lang, "set.theme.name"), 14.0)
                            .color(p.text),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::text::t(lang, "set.theme.desc"))
                                .size(12.0)
                                .line_height(Some(theme::DESC_LINE_H))
                                .color(p.text3),
                        )
                        .wrap(),
                    );
                });
            });
            card.add_space(8.0);
            // radio-cards（三张等宽，gap 8px）
            // 真机 2026-09-04 修复"右边框线被盖/超出"：宽度必须在**卡片内**实测
            // （外层 total_w 未扣卡片 padding/描边，且 egui item_spacing 8px 会叠加
            // 在 add_space 之上，导致三卡总宽超卡内宽、盖住右边框）——
            // 本行 item_spacing.x 清零、间隙全部手动控制，宽度 = (内宽 - 2×gap)/3。
            let gap = 8.0;
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let avail = ui.available_width();
                let card_w = ((avail - 2.0 * gap) / 3.0).floor().max(64.0);
                // B6③：缩略图种类跟随目标主题（跟随系统 = 亮暗拼接）
                let prefs = [
                    (
                        crate::settings::ThemePref::System,
                        crate::text::t(lang, "set.theme.follow"),
                        "System",
                        ThemeThumb::System,
                    ),
                    (
                        crate::settings::ThemePref::Light,
                        crate::text::t(lang, "set.theme.light"),
                        "Light",
                        ThemeThumb::Light,
                    ),
                    (
                        crate::settings::ThemePref::Dark,
                        crate::text::t(lang, "set.theme.dark"),
                        "Dark",
                        ThemeThumb::Dark,
                    ),
                ];
                for (i, (pref, zh, en, thumb)) in prefs.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    let selected = self.draft.settings.theme == *pref;
                    if draw_radio_card(ui, card_w, zh, en, *thumb, selected, p, dark) {
                        pick = Some(*pref);
                    }
                }
            });
        });
        if let Some(pref) = pick {
            self.apply_theme_pref(ui.ctx(), pref);
        }
    }

    /// 外观栏：「窗口材质与边框」卡（窗口材质与边框方案 P1–P4，2026-09-13，
    /// 参考 DeskBox「外观 → 窗口材质与边框」）：卡头描述跟随当前材质；四行 =
    /// 材质三选 pill（P1，互斥单值 `backdrop`）+ 不透明度滑杆（P2）+ 窗口圆角
    /// 三选（P3）+ 面板边框三选（P4）。pill 复用 `draw_density_pill` 口径
    /// （F2 同构，三选等宽）；材质未生效（回退 / Win10）时滑杆与边框行置灰
    /// （`add_enabled_ui`，与 S6 降级语义一致——圆角行与材质无关保持可用）。
    /// P2 滑杆即时生效不落盘，松手（`drag_released`）时统一 `settings.save()`。
    pub(super) fn draw_material_card(
        &mut self,
        ui: &mut egui::Ui,
        p: &theme::Palette,
        ctx: &egui::Context,
    ) {
        let dark = ui.visuals().dark_mode;
        let lang = self.view.lang_effective;
        let material = self.draft.settings.backdrop;
        let material_active = self.window.backdrop_active;
        // T9（2026-10-05）：背景图生效 → 材质行整体置灰（互斥语义——材质 /
        // 着色 / 边框链路暂停生效），卡头下提示恢复条件。
        let bg_set = self.draft.settings.background_image_path.is_some();
        // 开关状态在闭包外读取、闭包内只收集点击结果（避免闭包内 &mut self 冲突）。
        let mut picked_material: Option<crate::settings::Backdrop> = None;
        let mut picked_corner: Option<crate::settings::CornerPref> = None;
        let mut picked_border: Option<crate::settings::BorderMode> = None;
        let mut opacity_tmp = self.draft.settings.material_opacity;
        let mut opacity_changed = false;
        let mut opacity_released = false;
        // T6（2026-09-20）：着色行状态（模式 pill + 自定义色 + 强度）
        let colorization = self.draft.settings.colorization;
        let mut picked_colorization: Option<crate::settings::ColorizationMode> = None;
        let mut color_tmp = self.draft.settings.custom_tint_color;
        let mut color_changed = false;
        let mut intensity_tmp = self.draft.settings.custom_tint_intensity;
        let mut intensity_changed = false;
        let mut intensity_released = false;
        let corner_current = self.draft.settings.corner_pref;
        let border_current = self.draft.settings.border_mode;
        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            Self::draw_material_header(card, lang, p, material, bg_set);
            if let Some(b) = Self::draw_backdrop_pills(card, lang, p, dark, material, bg_set) {
                picked_material = Some(b);
            }
            let edit = Self::draw_colorization_section(
                card,
                lang,
                p,
                dark,
                colorization,
                material_active,
                bg_set,
                &mut color_tmp,
                &mut intensity_tmp,
            );
            if edit.picked.is_some() {
                picked_colorization = edit.picked;
            }
            color_changed |= edit.color_changed;
            intensity_changed |= edit.intensity_changed;
            intensity_released |= edit.intensity_released;
            let (oc, or) = Self::draw_material_opacity_section(
                card,
                lang,
                p,
                material_active && !bg_set,
                &mut opacity_tmp,
            );
            opacity_changed = oc;
            opacity_released = or;
            if let Some(c) = Self::draw_corner_pills(card, lang, p, dark, corner_current) {
                picked_corner = Some(c);
            }
            if let Some(b) = Self::draw_border_pills(
                card,
                lang,
                p,
                dark,
                material_active && !bg_set,
                border_current,
            ) {
                picked_border = Some(b);
            }
        });
        if let Some(backdrop) = picked_material {
            self.apply_backdrop(ctx, backdrop);
        }
        if opacity_changed {
            self.apply_material_opacity(ctx, opacity_tmp);
        }
        if opacity_released {
            self.save_settings_with_feedback();
        }
        // T6（2026-09-20）：着色变更即时生效（强度松手落盘、自定义色在指针
        // 松开时落盘——见 `apply_custom_tint_color`）
        if let Some(m) = picked_colorization {
            self.apply_colorization(ctx, m);
        }
        if color_changed {
            self.apply_custom_tint_color(ctx, color_tmp);
        }
        if intensity_changed {
            self.apply_custom_tint_intensity(ctx, intensity_tmp);
        }
        if intensity_released {
            self.save_settings_with_feedback();
        }
        if let Some(pref) = picked_corner {
            self.apply_corner_pref(pref);
        }
        if let Some(mode) = picked_border {
            self.apply_border_mode(ctx, mode);
        }
    }

    /// 材质卡头部 + 背景图生效提示（1-D：自 draw_material_card 拆出）。
    fn draw_material_header(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        material: crate::settings::Backdrop,
        bg_set: bool,
    ) {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(CARD_ICON, CARD_ICON), egui::Sense::hover());
            ui.painter().text(
                icon_rect.center() + egui::vec2(0.0, 1.0), // +1px 光学下移：Fluent glyph 墨迹重心偏上，对齐标题行
                egui::Align2::CENTER_CENTER,
                '\u{E771}',
                egui::FontId::proportional(CARD_ICON),
                p.text2,
            );
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_min_height(36.0);
                ui.label(
                    crate::theme::semibold_title(crate::text::t(lang, "set.backdrop.name"), 14.0)
                        .color(p.text),
                );
                ui.add(
                    egui::Label::new(
                        // M1：描述键由注册表派生（`Backdrop::desc_key`）
                        egui::RichText::new(crate::text::t(lang, material.desc_key()))
                            .size(12.0)
                            .line_height(Some(theme::DESC_LINE_H))
                            .color(p.text3),
                    )
                    .wrap(),
                );
            });
        });
        // T9：背景图生效提示（材质行置灰的原因与恢复条件）
        if bg_set {
            card.label(
                egui::RichText::new(crate::text::t(lang, "set.bgimg.active_hint"))
                    .size(12.0)
                    .line_height(Some(theme::DESC_LINE_H))
                    .color(p.text3),
            );
            card.add_space(2.0);
        }
    }

    /// 材质三选 pill（1-D：自 draw_material_card 拆出）。
    fn draw_backdrop_pills(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        dark: bool,
        material: crate::settings::Backdrop,
        bg_set: bool,
    ) -> Option<crate::settings::Backdrop> {
        let mut picked = None;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.material.name"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.material.desc"))
                .size(12.0)
                .line_height(Some(theme::DESC_LINE_H))
                .color(p.text3),
        );
        card.add_space(6.0);
        // M1（2026-09-20）：pill 列表与文案键由注册表派生（`Backdrop::ALL`
        // + `name_key()`），宽度按档数均分——加档无需改本处。
        let gap = 8.0;
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let avail = ui.available_width();
            let n = crate::settings::Backdrop::ALL.len() as f32;
            let pill_w = (avail - (n - 1.0) * gap) / n;
            for (i, backdrop) in crate::settings::Backdrop::ALL.into_iter().enumerate() {
                if i > 0 {
                    ui.add_space(gap);
                }
                if draw_density_pill(
                    ui,
                    pill_w,
                    crate::text::t(lang, backdrop.name_key()),
                    material == backdrop,
                    p,
                    dark,
                    bg_set,
                ) {
                    picked = Some(backdrop);
                }
            }
        });
        picked
    }

    /// 着色行：模式 pill + 自定义色/强度（1-D：自 draw_material_card 拆出）。
    #[allow(clippy::too_many_arguments)]
    fn draw_colorization_section(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        dark: bool,
        colorization: crate::settings::ColorizationMode,
        material_active: bool,
        bg_set: bool,
        color_tmp: &mut [u8; 3],
        intensity_tmp: &mut u8,
    ) -> MaterialColorEdit {
        let mut edit = MaterialColorEdit::default();
        let gap = 8.0;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.color.name"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.color.desc"))
                .size(12.0)
                .line_height(Some(theme::DESC_LINE_H))
                .color(p.text3),
        );
        card.add_space(6.0);
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let avail = ui.available_width();
            let n = crate::settings::ColorizationMode::ALL.len() as f32;
            let pill_w = (avail - (n - 1.0) * gap) / n;
            for (i, mode) in crate::settings::ColorizationMode::ALL
                .into_iter()
                .enumerate()
            {
                if i > 0 {
                    ui.add_space(gap);
                }
                if draw_density_pill(
                    ui,
                    pill_w,
                    crate::text::t(lang, mode.name_key()),
                    colorization == mode,
                    p,
                    dark,
                    !material_active || bg_set,
                ) {
                    edit.picked = Some(mode);
                }
            }
        });
        if colorization == crate::settings::ColorizationMode::Custom {
            // 自定义档：色块 + 强度滑杆（材质未生效同样置灰）
            card.add_space(6.0);
            card.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(crate::text::t(lang, "set.color.custom_color"))
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.text3),
                );
                ui.add_space(theme::SETTINGS_CARD_GAP);
                ui.add_enabled_ui(material_active && !bg_set, |ui| {
                    if ui.color_edit_button_srgb(color_tmp).changed() {
                        edit.color_changed = true;
                    }
                });
            });
            card.add_space(6.0);
            card.label(
                egui::RichText::new(crate::text::t(lang, "set.color.intensity"))
                    .size(12.0)
                    .line_height(Some(16.0))
                    .color(p.text3),
            );
            card.add_space(6.0);
            // 独立 id 作用域：`draw_opacity_slider` 内部按名取 id，
            // 与下方材质不透明度滑杆同卡相邻，必须隔开避免 id 冲突。
            let (changed, released) = card
                .push_id("tint_intensity", |ui| {
                    draw_slider_row_with_pct(
                        ui,
                        material_active && !bg_set,
                        intensity_tmp,
                        crate::text::t(lang, "set.color.intensity"),
                        p,
                    )
                })
                .inner;
            if changed {
                edit.intensity_changed = true;
            }
            if released {
                edit.intensity_released = true;
            }
        }
        edit
    }

    /// 材质不透明度滑杆行（1-D：自 draw_material_card 拆出）。
    fn draw_material_opacity_section(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        enabled: bool,
        opacity_tmp: &mut u8,
    ) -> (bool, bool) {
        let mut changed = false;
        let mut released = false;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.opacity.name"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.add(
            egui::Label::new(
                egui::RichText::new(crate::text::t(lang, "set.opacity.desc"))
                    .size(12.0)
                    .line_height(Some(theme::DESC_LINE_H))
                    .color(p.text3),
            )
            .wrap(),
        );
        card.add_space(6.0);
        let (slider_changed, slider_released) = draw_slider_row_with_pct(
            card,
            enabled,
            opacity_tmp,
            crate::text::t(lang, "set.opacity.name"),
            p,
        );
        if slider_changed {
            changed = true;
        }
        if slider_released {
            released = true;
        }
        (changed, released)
    }

    /// 窗口圆角三选 pill 行（1-D：自 draw_material_card 拆出）。
    fn draw_corner_pills(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        dark: bool,
        current: crate::settings::CornerPref,
    ) -> Option<crate::settings::CornerPref> {
        let gap = 8.0;
        let mut picked = None;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.corner.name"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.corner.desc"))
                .size(12.0)
                .line_height(Some(theme::DESC_LINE_H))
                .color(p.text3),
        );
        card.add_space(6.0);
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let avail = ui.available_width();
            let pill_w = (avail - 2.0 * gap) / 3.0;
            for (i, (pref, key)) in [
                (crate::settings::CornerPref::Round, "set.corner.round"),
                (crate::settings::CornerPref::Small, "set.corner.small"),
                (crate::settings::CornerPref::Square, "set.corner.square"),
            ]
            .into_iter()
            .enumerate()
            {
                if i > 0 {
                    ui.add_space(gap);
                }
                if draw_density_pill(
                    ui,
                    pill_w,
                    crate::text::t(lang, key),
                    current == pref,
                    p,
                    dark,
                    false,
                ) {
                    picked = Some(pref);
                }
            }
        });
        picked
    }

    /// 面板边框三选 pill 行（1-D：自 draw_material_card 拆出）。
    fn draw_border_pills(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        dark: bool,
        enabled: bool,
        current: crate::settings::BorderMode,
    ) -> Option<crate::settings::BorderMode> {
        let gap = 8.0;
        let mut picked = None;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.border.name"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.border.desc"))
                .size(12.0)
                .line_height(Some(theme::DESC_LINE_H))
                .color(p.text3),
        );
        card.add_space(6.0);
        // v6 修复：三个 pill 必须包在 horizontal 里（此前直接落在垂直
        // 闭包中被逐行堆叠——真机截图「面板边框排版」问题根因）。
        card.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let avail = ui.available_width();
                let pill_w = (avail - 2.0 * gap) / 3.0;
                for (i, (mode, key)) in [
                    (crate::settings::BorderMode::Neutral, "set.border.neutral"),
                    (crate::settings::BorderMode::Accent, "set.border.accent"),
                    (crate::settings::BorderMode::None, "set.border.off"),
                ]
                .into_iter()
                .enumerate()
                {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    if draw_density_pill(
                        ui,
                        pill_w,
                        crate::text::t(lang, key),
                        current == mode,
                        p,
                        dark,
                        !enabled,
                    ) {
                        picked = Some(mode);
                    }
                }
            });
        });
        picked
    }

    /// 外观栏：「背景图」卡（T9，2026-10-05；材质卡之后）——路径输入 +
    /// 设为背景 / 清除 + 适应方式 pill + 不透明度 / 着色强度滑杆。一期零文件
    /// 对话框依赖（`rfd` 未引入，方案 §3.2 判定）——路径文本输入 + 提示文案；
    /// 校验失败（文件不存在）与运行期解码失败（负缓存命中）走 danger 错误行
    /// （搜索引擎 / 自定义命令卡同款范式）。滑杆即时生效、松手落盘（材质
    /// 不透明度同口径）。
    pub(super) fn draw_background_image_card(
        &mut self,
        ui: &mut egui::Ui,
        p: &theme::Palette,
        ctx: &egui::Context,
    ) {
        let dark = ui.visuals().dark_mode;
        let lang = self.view.lang_effective;
        let bg_set = self.draft.settings.background_image_path.is_some();
        // 运行期解码失败（负缓存命中且路径与当前设置一致）→ 错误行提示
        let decode_failed = self
            .view
            .backdrop_cache
            .load_failed(self.draft.settings.background_image_path.as_deref());
        let mut apply_clicked = false;
        let mut clear_clicked = false;
        let mut picked_fit: Option<crate::settings::BgImageFit> = None;
        let mut opacity_tmp = self.draft.settings.background_image_opacity;
        let mut opacity_changed = false;
        let mut opacity_released = false;
        let mut tint_tmp = self.draft.settings.background_image_tint_intensity;
        let mut tint_changed = false;
        let mut tint_released = false;
        let fit_current = self.draft.settings.background_image_fit;
        let bg_err = self.draft.bg_err.clone();
        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            Self::draw_bg_header(card, lang, p);
            let (apply, clear) = Self::draw_bg_path_row(
                card,
                lang,
                p,
                bg_set,
                decode_failed,
                &mut self.draft.bg_path_buf,
                bg_err.as_deref(),
            );
            apply_clicked = apply;
            clear_clicked = clear;
            if let Some(fit) = Self::draw_bg_fit_pills(card, lang, p, dark, bg_set, fit_current) {
                picked_fit = Some(fit);
            }
            let (oc, or) = Self::draw_bg_opacity_row(card, lang, p, bg_set, &mut opacity_tmp);
            opacity_changed = oc;
            opacity_released = or;
            let (tc, tr) = Self::draw_bg_tint_row(card, lang, p, bg_set, &mut tint_tmp);
            tint_changed = tc;
            tint_released = tr;
        });
        // ── 闭包外应用交互结果 ──
        if apply_clicked {
            let path = self.draft.bg_path_buf.trim();
            if path.is_empty() {
                // 空输入 + 「设为背景」= 清除（提供无「清除」按钮依赖的出路）
                self.draft.bg_err = None;
                self.apply_background_path(ctx, None);
            } else if !std::path::Path::new(path).is_file() {
                self.draft.bg_err =
                    Some(crate::text::t(lang, "set.bgimg.err_not_found").to_string());
            } else {
                self.draft.bg_err = None;
                self.apply_background_path(ctx, Some(path.to_string()));
            }
        }
        if clear_clicked {
            self.draft.bg_path_buf.clear();
            self.draft.bg_err = None;
            self.apply_background_path(ctx, None);
        }
        if let Some(fit) = picked_fit {
            self.apply_background_fit(fit);
        }
        if opacity_changed {
            self.apply_background_opacity(opacity_tmp);
        }
        if opacity_released {
            self.save_settings_with_feedback();
        }
        if tint_changed {
            self.apply_background_tint(tint_tmp);
        }
        if tint_released {
            self.save_settings_with_feedback();
        }
    }

    /// 背景图卡头部（1-D：自 draw_background_image_card 拆出）。
    fn draw_bg_header(card: &mut egui::Ui, lang: crate::settings::Lang, p: &theme::Palette) {
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(CARD_ICON, CARD_ICON), egui::Sense::hover());
            ui.painter().text(
                icon_rect.center() + egui::vec2(0.0, 1.0), // +1px 光学下移：Fluent glyph 墨迹重心偏上
                egui::Align2::CENTER_CENTER,
                '\u{E91B}',
                egui::FontId::proportional(CARD_ICON),
                p.text2,
            );
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_min_height(36.0);
                ui.label(
                    crate::theme::semibold_title(crate::text::t(lang, "set.bgimg.name"), 14.0)
                        .color(p.text),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(crate::text::t(lang, "set.bgimg.desc"))
                            .size(12.0)
                            .line_height(Some(theme::DESC_LINE_H))
                            .color(p.text3),
                    )
                    .wrap(),
                );
            });
        });
    }

    /// 背景图路径输入 + 应用/清除 + 错误行（1-D 拆出）。
    #[allow(clippy::too_many_arguments)]
    fn draw_bg_path_row(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        bg_set: bool,
        decode_failed: bool,
        path_buf: &mut String,
        bg_err: Option<&str>,
    ) -> (bool, bool) {
        let mut apply_clicked = false;
        let mut clear_clicked = false;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.bgimg.path"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(6.0);
        card.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let apply_label = crate::text::t(lang, "set.bgimg.apply");
            let clear_label = crate::text::t(lang, "set.bgimg.clear");
            // 按钮宽必须走 `fluent_button_width`（含 2×12 padding 与 96 最小宽），
            // 再补上「输入框↔设为背景↔清除」之间 2 个 item_spacing；漏算会把整行
            // 顶出 `available_width`，卡片被撑宽后与同栏其他卡片右边缘错位。
            let gap = ui.spacing().item_spacing.x;
            let (path_w, _) = bg_path_row_widths(
                ui.available_width(),
                fluent_button_width(ui, apply_label, CONTROL_H),
                fluent_button_width(ui, clear_label, CONTROL_H),
                gap,
            );
            draw_fluent_textbox(
                ui,
                path_w,
                "dd-bgimg-path",
                path_buf,
                crate::text::t(lang, "set.bgimg.path_hint"),
                p,
            );
            if fluent_button(ui, apply_label, p) {
                apply_clicked = true;
            }
            ui.add_enabled_ui(bg_set, |ui| {
                if fluent_button(ui, clear_label, p) {
                    clear_clicked = true;
                }
            });
        });
        if let Some(err) = bg_err {
            card.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(err)
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.danger_text),
                );
            });
        }
        if decode_failed {
            card.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(crate::text::t(lang, "set.bgimg.err_decode"))
                        .size(12.0)
                        .line_height(Some(16.0))
                        .color(p.danger_text),
                );
            });
        }
        (apply_clicked, clear_clicked)
    }

    /// 背景图适应方式 pill（1-D 拆出）。
    fn draw_bg_fit_pills(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        dark: bool,
        bg_set: bool,
        current: crate::settings::BgImageFit,
    ) -> Option<crate::settings::BgImageFit> {
        let mut picked = None;
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.bgimg.fit"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(6.0);
        card.add_enabled_ui(bg_set, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let avail = ui.available_width();
                let n = crate::settings::BgImageFit::ALL.len() as f32;
                let gap = 8.0;
                let pill_w = (avail - (n - 1.0) * gap) / n;
                for (i, fit) in crate::settings::BgImageFit::ALL.into_iter().enumerate() {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    if draw_density_pill(
                        ui,
                        pill_w,
                        crate::text::t(lang, fit.name_key()),
                        current == fit,
                        p,
                        dark,
                        !bg_set,
                    ) {
                        picked = Some(fit);
                    }
                }
            });
        });
        picked
    }

    /// 背景图不透明度滑杆行（1-D 拆出）。
    fn draw_bg_opacity_row(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        bg_set: bool,
        opacity_tmp: &mut u8,
    ) -> (bool, bool) {
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.bgimg.opacity"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.add(
            egui::Label::new(
                egui::RichText::new(crate::text::t(lang, "set.bgimg.opacity.desc"))
                    .size(12.0)
                    .line_height(Some(theme::DESC_LINE_H))
                    .color(p.text3),
            )
            .wrap(),
        );
        card.add_space(6.0);
        let (changed, released) = card
            .push_id("bgimg_opacity", |ui| {
                draw_slider_row_with_pct(
                    ui,
                    bg_set,
                    opacity_tmp,
                    crate::text::t(lang, "set.bgimg.opacity"),
                    p,
                )
            })
            .inner;
        let changed_out = changed;
        let released_out = released;
        (changed_out, released_out)
    }

    /// 背景图着色强度滑杆行（1-D 拆出）。
    fn draw_bg_tint_row(
        card: &mut egui::Ui,
        lang: crate::settings::Lang,
        p: &theme::Palette,
        bg_set: bool,
        tint_tmp: &mut u8,
    ) -> (bool, bool) {
        card.add_space(8.0);
        card.label(
            egui::RichText::new(crate::text::t(lang, "set.bgimg.tint"))
                .font(crate::theme::semibold(14.0))
                .line_height(Some(20.0))
                .color(p.text),
        );
        card.add_space(2.0);
        card.add(
            egui::Label::new(
                egui::RichText::new(crate::text::t(lang, "set.bgimg.tint.desc"))
                    .size(12.0)
                    .line_height(Some(theme::DESC_LINE_H))
                    .color(p.text3),
            )
            .wrap(),
        );
        card.add_space(6.0);
        let (changed, released) = card
            .push_id("bgimg_tint", |ui| {
                draw_slider_row_with_pct(
                    ui,
                    bg_set,
                    tint_tmp,
                    crate::text::t(lang, "set.bgimg.tint"),
                    p,
                )
            })
            .inner;
        let changed_out = changed;
        let released_out = released;
        (changed_out, released_out)
    }

    /// 外观栏：「列表密度」卡（F2，icons-typography-plan.md；参考 DeskBox
    /// 「图标/文字大小可调」）——紧凑/标准/宽松三选 pill，一档联动行高、
    /// 字号与图标格（`theme::ListMetrics`）。点击即落盘；面板默认高度在
    /// 下次唤起时按新档推导（`base_height_for_workarea`）。
    pub(super) fn draw_density_card(&mut self, ui: &mut egui::Ui, p: &theme::Palette) {
        let dark = ui.visuals().dark_mode;
        let lang = self.view.lang_effective;
        let current = self.draft.settings.density;
        let mut pick: Option<crate::settings::ListDensity> = None;
        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            // 卡头：图标 + 名称 + 描述（同主题/材质卡口径）
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(CARD_ICON, CARD_ICON), egui::Sense::hover());
                ui.painter().text(
                    icon_rect.center() + egui::vec2(0.0, 1.0), // +1px 光学下移：Fluent glyph 墨迹重心偏上，对齐标题行
                    egui::Align2::CENTER_CENTER,
                    '\u{E8FD}', // BulletedList（Segoe MDL2/Fluent，列表语义）
                    egui::FontId::proportional(CARD_ICON),
                    p.text2,
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(
                        crate::theme::semibold_title(
                            crate::text::t(lang, "set.density.name"),
                            14.0,
                        )
                        .color(p.text),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::text::t(lang, "set.density.desc"))
                                .size(12.0)
                                .line_height(Some(theme::DESC_LINE_H))
                                .color(p.text3),
                        )
                        .wrap(),
                    );
                });
            });
            card.add_space(8.0);
            // 三选 pill 行（同 radio-card 行的宽度口径：item_spacing.x 清零，
            // 间隙 8px 手动控制，宽度 = (内宽 − 2×gap)/3）
            let gap = 8.0;
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let avail = ui.available_width();
                let pill_w = (avail - 2.0 * gap) / 3.0;
                for (i, (density, key)) in [
                    (crate::settings::ListDensity::Compact, "set.density.compact"),
                    (
                        crate::settings::ListDensity::Standard,
                        "set.density.standard",
                    ),
                    (crate::settings::ListDensity::Relaxed, "set.density.relaxed"),
                ]
                .into_iter()
                .enumerate()
                {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    let selected = current == density;
                    if draw_density_pill(
                        ui,
                        pill_w,
                        crate::text::t(lang, key),
                        selected,
                        p,
                        dark,
                        false,
                    ) {
                        pick = Some(density);
                    }
                }
            });
        });
        if let Some(density) = pick {
            self.draft.settings.density = density;
            self.save_settings_with_feedback();
        }
    }
    /// 外观栏：「恢复默认外观」卡（T5，2026-09-20）——两步确认（点击 → 按钮变
    /// 「确认重置」，5s 未再点自动撤销），避免误触一次性重置外观。
    ///
    /// 刻意**不复用** `ConfirmDialog`：该组件语义绑定「扩展 invoke 的二次确认」
    /// （携带 ext_id + pending 参数），几何与生命周期也不同；此处为宿主本地操作。
    pub(super) fn draw_reset_appearance_card(&mut self, ui: &mut egui::Ui, p: &theme::Palette) {
        use std::time::{Duration, Instant};
        const ARM_WINDOW: Duration = Duration::from_secs(5);
        let lang = self.view.lang_effective;
        let armed = self
            .view
            .appearance_reset_armed
            .map(|t| t.elapsed() < ARM_WINDOW)
            .unwrap_or(false);
        if self.view.appearance_reset_armed.is_some() && !armed {
            self.view.appearance_reset_armed = None; // 超时自动撤销（按钮回「恢复默认」）
        }
        let btn_label = crate::text::t(
            lang,
            if armed {
                "set.reset.armed"
            } else {
                "set.reset.action"
            },
        );
        let mut clicked = false;
        draw_settings_card_frame(ui, p, self.window.backdrop_active, |card| {
            card.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(CARD_ICON, CARD_ICON), egui::Sense::hover());
                ui.painter().text(
                    icon_rect.center() + egui::vec2(0.0, 1.0),
                    egui::Align2::CENTER_CENTER,
                    '\u{E777}', // Refresh
                    egui::FontId::proportional(CARD_ICON),
                    p.text2,
                );
                ui.add_space(12.0);
                // 右侧按钮按 fluent_button 同口径预算宽（B-2：文本 + 2×12
                // padding、最小 96；与绘制同源防溢出），左列 allocate_ui 锁宽——
                // 长描述在左列范围内换行，不再占满整行把按钮顶到右缘叠画。
                let btn_w = fluent_button_width(ui, btn_label, CONTROL_H);
                let left_w = (ui.available_width() - btn_w - 16.0).max(160.0);
                ui.allocate_ui(egui::vec2(left_w, 36.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_height(36.0);
                        ui.label(
                            crate::theme::semibold_title(
                                crate::text::t(lang, "set.reset.name"),
                                14.0,
                            )
                            .color(p.text),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(crate::text::t(lang, "set.reset.desc"))
                                    .size(12.0)
                                    .line_height(Some(theme::DESC_LINE_H))
                                    .color(p.text3),
                            )
                            .wrap(),
                        );
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = fluent_button(ui, btn_label, p);
                });
            });
        });
        if clicked {
            if armed {
                self.view.appearance_reset_armed = None;
                self.apply_reset_appearance(ui.ctx());
            } else {
                self.view.appearance_reset_armed = Some(Instant::now());
                ui.ctx().request_repaint_after(ARM_WINDOW); // 超时后重绘 → 按钮复原
            }
        }
    }
}

/// 「背景图 · 图片路径」行的宽度预算（纯函数，便于回归测试）。
///
/// 返回 `(输入框宽, 整行占用宽)`。**整行必须 ≤ 可用宽**：egui 的
/// `horizontal` 里超宽会把 `Frame` 撑大，卡片比同栏其他卡片宽，右侧被
/// `ScrollArea` 裁切（真机截图 2026-12-07：背景图卡片的「清除」按钮被切掉）。
/// `apply_w` / `clear_w` 须传 `fluent_button_width` 的真实盒宽（含 padding
/// 与 96 最小宽下限），`gap` 为该行的 `item_spacing.x`（输入框左右各一次）。
pub(super) fn bg_path_row_widths(
    available: f32,
    apply_w: f32,
    clear_w: f32,
    gap: f32,
) -> (f32, f32) {
    let fixed = apply_w + clear_w + 2.0 * gap;
    let path_w = (available - fixed).max(160.0);
    (path_w, path_w + fixed)
}

#[cfg(test)]
mod row_width_tests {
    use super::bg_path_row_widths;

    /// 中文「设为背景」「清除」都触发 96 最小宽：96+96+2×8 = 208 固定占用。
    #[test]
    fn bg_path_row_fits_available_width() {
        let (path_w, row_w) = bg_path_row_widths(390.0, 96.0, 96.0, 8.0);
        assert!((path_w - 182.0).abs() < 0.01, "path_w = {path_w}");
        assert!(row_w <= 390.0 + 0.01, "整行溢出会撑宽卡片：row_w = {row_w}");
    }

    /// 设置页内容列实测 438～584：都不能溢出。
    #[test]
    fn bg_path_row_fits_real_settings_column() {
        for available in [438.0_f32, 520.0, 584.0] {
            let (_, row_w) = bg_path_row_widths(available, 96.0, 96.0, 8.0);
            assert!(
                row_w <= available + 0.01,
                "available={available} row_w={row_w}"
            );
        }
    }

    /// 极窄时保底 160（输入框不再压缩），允许溢出，由外层裁切。
    #[test]
    fn bg_path_row_keeps_floor_when_narrow() {
        let (path_w, row_w) = bg_path_row_widths(200.0, 96.0, 96.0, 8.0);
        assert_eq!(path_w, 160.0);
        assert!(row_w > 200.0);
    }
}

/// 材质着色行交互收集位（1-D）。
#[derive(Default)]
struct MaterialColorEdit {
    picked: Option<crate::settings::ColorizationMode>,
    color_changed: bool,
    intensity_changed: bool,
    intensity_released: bool,
}
