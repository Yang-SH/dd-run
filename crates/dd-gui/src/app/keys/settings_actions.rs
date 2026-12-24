//! O12（2026-10-11）拆分自 `app/keys.rs`（O12 巨型文件拆分批次）。
//! 纪律（refactor-layering-plan 同款）：搬运单位 = 完整定义块（含文档注释），
//! 函数体一字不改；仅按编译器指示将跨子模块项 `pub(super)` 化。
//! 本文件承载：设置页动作入口族（apply_* 39 项：外观/材质/背景图/搜索行为/扩展信任/备份导入导出/语言/密度/自启/warm 容量等）与 restart_aggregation。

use super::*;

/// 写入/清除应用屏蔽名单（纯逻辑，单测锚点）：非空写入逗号串；空串删除
/// `blocklist` 键，若 `com.ddrun.apps` 对象因此为空则一并移除该扩展项
/// （UI 走查 2026-12-16：删掉最后一项后不再残留空对象/空串）。
fn set_apps_blocklist(
    ext_settings: &mut std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, String>,
    >,
    joined: &str,
) {
    let joined = joined.trim();
    if joined.is_empty() {
        let remove_entry = if let Some(entry) = ext_settings.get_mut("com.ddrun.apps") {
            entry.remove("blocklist");
            entry.is_empty()
        } else {
            false
        };
        if remove_entry {
            ext_settings.remove("com.ddrun.apps");
        }
    } else {
        ext_settings
            .entry("com.ddrun.apps".to_string())
            .or_default()
            .insert("blocklist".to_string(), joined.to_string());
    }
}

/// 当前屏蔽名单片段（`ext_settings["com.ddrun.apps"]["blocklist"]` 逗号
/// 分隔解析；trim、去空）。
pub(crate) fn blocklist_fragments_of(draft: &crate::app::SettingsDraft) -> Vec<String> {
    draft
        .settings
        .ext_settings
        .get("com.ddrun.apps")
        .and_then(|m| m.get("blocklist"))
        .map(|s| {
            s.split(',')
                .map(|f| f.trim().to_string())
                .filter(|f| !f.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// 打开设置页（显式状态引用版本，供绘制层视图结构与 `PaletteApp` 共用）。
pub(crate) fn open_settings_in(
    draft: &mut crate::app::SettingsDraft,
    view: &mut crate::app::UiViewState,
    window: &mut crate::app::WindowState,
) {
    if view.stack.current().is_settings {
        return;
    }
    log::debug!("[dd-gui] 打开设置页（PageStack 推页）");
    draft.settings_category = SettingsCategory::default();
    view.stack.push(PageState::settings());
    // A-5（A-02）：进入设置页首帧聚焦当前栏目导航项。
    window.settings_focus_pending = true;
}

/// 重算扩展信任判定（纯逻辑，供设置页就地切换栏目与 `PaletteApp` 共用）。
pub(crate) fn refresh_extension_trust_in_pool(pool: &mut crate::app::ExtPool) {
    if pool.exts.is_empty() {
        return;
    }
    let (trust, ledger_state) = crate::aggregator::reassess_trust(&pool.exts, &pool.trust);
    if trust == pool.trust && ledger_state == pool.ledger_state {
        return;
    }
    let pending = crate::aggregator::pending_count(&trust);
    log::debug!(
        "[dd-gui] 扩展信任判定已刷新：{} 项（待批准 {pending}）",
        trust.len()
    );
    pool.trust = trust;
    pool.ledger_state = ledger_state;
}

impl PaletteApp {
    /// 按序执行设置页绘制层收集的动作。
    pub(crate) fn apply_settings_actions(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<SettingsAction>,
    ) {
        for action in actions {
            match action {
                SettingsAction::GoBack => {
                    self.go_back_focused();
                }
                SettingsAction::SetExtensionTrust { id, decision } => {
                    self.set_extension_trust(&id, decision);
                }
                SettingsAction::ApplyExtensionEnabled { id, enabled } => {
                    self.apply_extension_enabled(&id, enabled);
                }
                SettingsAction::AppsBlocklistAdd => self.apps_blocklist_add(),
                SettingsAction::AppsBlocklistRemove(frag) => self.apps_blocklist_remove(&frag),
                SettingsAction::ResetCrash(id) => self.reset_crash(&id),
                SettingsAction::RestartAggregation => self.restart_aggregation(),
                SettingsAction::ShowToast {
                    message,
                    duration_ms,
                } => self.show_toast(message, duration_ms),
                SettingsAction::ApplyOpenView(show_all) => self.apply_open_view(ctx, show_all),
                SettingsAction::StartHotkeyCapture => self.start_hotkey_capture(),
                SettingsAction::ApplyHotkeyDefault => self.apply_hotkey_default(),
                SettingsAction::ApplyAutostart(on) => self.apply_autostart(on),
                SettingsAction::ApplyLang(lang) => self.apply_lang(lang),
                SettingsAction::ApplyWarmCapacity(cap) => self.apply_warm_capacity(cap),
                SettingsAction::SaveSettingsWithFeedback => self.save_settings_with_feedback(),
                SettingsAction::SyncCommandHotkeySlots => self.sync_command_hotkey_slots(),
                SettingsAction::StartCommandHotkeyCapture => self.start_command_hotkey_capture(),
                SettingsAction::StartUpdateCheck => self.start_update_check(),
                SettingsAction::StartUpdateDownload => self.start_update_download(),
                SettingsAction::ResetUsageData => self.reset_usage_data(),
                SettingsAction::ExportSettingsBackup => self.export_settings_backup(),
                SettingsAction::ImportSettingsBackup => self.import_settings_backup(ctx),
                SettingsAction::RestoreFromBackupRing => self.restore_from_backup_ring(ctx),
                SettingsAction::DeleteCustomCommand(keyword) => {
                    self.delete_custom_command(&keyword);
                }
                SettingsAction::OpenLogsDir => self.open_logs_dir(ctx),
                SettingsAction::ExportDiagnostic => self.export_diagnostic(),
                SettingsAction::ApplyThemePref(pref) => self.apply_theme_pref(ctx, pref),
                SettingsAction::ApplyBackdrop(backdrop) => self.apply_backdrop(ctx, backdrop),
                SettingsAction::ApplyMaterialOpacity(pct) => self.apply_material_opacity(ctx, pct),
                SettingsAction::ApplyColorization(mode) => self.apply_colorization(ctx, mode),
                SettingsAction::ApplyCustomTintColor(rgb) => self.apply_custom_tint_color(ctx, rgb),
                SettingsAction::ApplyCustomTintIntensity(pct) => {
                    self.apply_custom_tint_intensity(ctx, pct);
                }
                SettingsAction::ApplyCornerPref(pref) => self.apply_corner_pref(pref),
                SettingsAction::ApplyBorderMode(mode) => self.apply_border_mode(ctx, mode),
                SettingsAction::ApplyBackgroundPath(path) => self.apply_background_path(ctx, path),
                SettingsAction::ApplyBackgroundFit(fit) => self.apply_background_fit(fit),
                SettingsAction::ApplyBackgroundOpacity(pct) => self.apply_background_opacity(pct),
                SettingsAction::ApplyBackgroundTint(pct) => self.apply_background_tint(pct),
                SettingsAction::ApplyResetAppearance => self.apply_reset_appearance(ctx),
                SettingsAction::EndHotkeyCapture => self.end_hotkey_capture(),
                SettingsAction::ApplyCommandSlot { mods, vk } => self.apply_command_slot(mods, vk),
                SettingsAction::ApplyCapturedHotkey { mods, vk } => {
                    self.apply_captured_hotkey(mods, vk);
                }
                SettingsAction::ApplySearchApps(on) => self.apply_search_apps(ctx, on),
                SettingsAction::ApplySearchSteamGames(on) => {
                    self.apply_search_steam_games(ctx, on);
                }
                SettingsAction::ApplyInlineFileSearch(on) => self.apply_inline_file_search(ctx, on),
                SettingsAction::ApplyFileSearchUseEverything(on) => {
                    self.apply_file_search_use_everything(ctx, on);
                }
                SettingsAction::ApplyIndexScope { scope, roots } => {
                    self.apply_index_scope(ctx, scope, roots);
                }
                SettingsAction::ClearQueryHistory => self.clear_query_history(),
                SettingsAction::ApplyEscBehavior(b) => self.apply_esc_behavior(b),
                SettingsAction::ApplyBackspaceGoBack(on) => self.apply_backspace_go_back(on),
                SettingsAction::ApplySingleClickActivation(on) => {
                    self.apply_single_click_activation(on);
                }
                SettingsAction::ApplyUiAnimations(on) => self.apply_ui_animations(on),
                SettingsAction::ApplySearchEngines => self.apply_search_engines(ctx),
            }
        }
    }
    /// 设置页开机自启开关（M6 批次 6.3）：注册表先落，成功才持久化；
    /// 失败 Toast 错误并保持原状态。
    pub(crate) fn apply_autostart(&mut self, on: bool) {
        if self.draft.settings.autostart == on {
            return;
        }
        match crate::platform::set_autostart(on) {
            Ok(()) => {
                self.draft.settings.autostart = on;
                self.save_settings_with_feedback();
            }
            Err(e) => self.show_toast(self.tr("toast.autostart_fail").replace("{e}", &e), None),
        }
    }

    /// 设置页语言切换（v4.13 D38）：更新偏好 + 重算生效语言 + 落盘 + 同步托盘
    /// 菜单语言（菜单每次右键即席创建，读共享原子量，无需重建托盘）；
    /// egui immediate mode 下一帧全量重绘即生效。纯内存 + 落盘操作，无失败路径。
    pub(crate) fn apply_lang(&mut self, lang: crate::settings::Lang) {
        if self.draft.settings.lang == lang {
            return;
        }
        self.draft.settings.lang = lang;
        self.view.lang_effective = Self::resolve_lang(&self.draft.settings);
        self.save_settings_with_feedback();
        crate::tray::set_tray_lang(self.view.lang_effective);
        // 扩展进程须以新 DDRUN_LANG 重启才生效；离开设置页时重聚合消费。
        self.draft.lang_dirty = true;
    }

    /// 设置页预热容量切换（N4，2026-10-03）：更新偏好 + 落盘 + 立即调整
    /// `LruWarmSet` 容量——缩容时按队尾（最久未用）驱逐受害者（close + 回落
    /// stub，走既有 `evict_warm` 路径；其内部 `lru.remove` 对已出队 id 为无操作）；
    /// 扩容不追补，后续触达照常入队。纯内存 + 落盘操作，无失败路径。
    pub(crate) fn apply_warm_capacity(&mut self, cap: u8) {
        if self.draft.settings.warm_capacity == cap {
            return;
        }
        self.draft.settings.warm_capacity = cap;
        self.save_settings_with_feedback();
        for victim in self.pool.lru.set_capacity(cap as usize) {
            self.evict_warm(&victim);
        }
    }

    // ── N2（2026-10-04）：apps 用户屏蔽名单编辑（设置页扩展卡行内「设置」）──

    /// 当前屏蔽名单片段（`ext_settings["com.ddrun.apps"]["blocklist"]` 逗号
    /// 分隔解析；trim、去空）。
    pub(crate) fn apps_blocklist_fragments(&self) -> Vec<String> {
        blocklist_fragments_of(&self.draft)
    }

    /// 名单变更统一落盘：写 `ext_settings` + 持久化 + 重聚合脏标记
    ///（离开设置页重聚合 → 内存通道重注入 + 首屏重拉，扩展侧即生效）。
    pub(crate) fn apply_apps_blocklist(&mut self, joined: String) {
        set_apps_blocklist(&mut self.draft.settings.ext_settings, &joined);
        self.save_settings_with_feedback();
        self.draft.engines_dirty = true;
    }

    /// 追加片段（输入缓冲 trim；空忽略；重复忽略）。
    pub(crate) fn apps_blocklist_add(&mut self) {
        let frag = self.draft.apps_blocklist_buf.trim().to_string();
        if frag.is_empty() {
            return;
        }
        let mut list = self.apps_blocklist_fragments();
        if list.iter().any(|x| x.eq_ignore_ascii_case(&frag)) {
            self.draft.apps_blocklist_buf.clear();
            return;
        }
        list.push(frag);
        self.draft.apps_blocklist_buf.clear();
        self.apply_apps_blocklist(list.join(", "));
    }

    /// 移除片段（精确匹配）。
    pub(crate) fn apps_blocklist_remove(&mut self, frag: &str) {
        let mut list = self.apps_blocklist_fragments();
        list.retain(|x| x != frag);
        self.apply_apps_blocklist(list.join(", "));
    }

    // ── N5（2026-10-04）：设置导入 / 导出（本机迁移）──

    /// 备份文件路径（数据根目录下 [`crate::settings::BACKUP_FILE_NAME`]，
    /// 与 config.json 同目录——`config_file()` 不可定位 → `None`）。
    pub(crate) fn settings_backup_path() -> Option<std::path::PathBuf> {
        dd_host::manifest::config_file()
            .map(|p| p.with_file_name(crate::settings::BACKUP_FILE_NAME))
    }

    /// 导出设置备份（原子写；成功 toast 带路径便于拷贝，失败 toast 不静默）。
    pub(crate) fn export_settings_backup(&mut self) {
        let Some(path) = Self::settings_backup_path() else {
            self.show_error_toast(
                self.tr("toast.settings_export_fail")
                    .replace("{e}", "数据目录不可定位"),
            );
            return;
        };
        if self.draft.settings.save_backup_to(&path) {
            self.show_toast(
                self.tr("toast.settings_export_ok")
                    .replace("{p}", &path.display().to_string()),
                Some(4_000),
            );
        } else {
            self.show_error_toast(
                self.tr("toast.settings_export_fail")
                    .replace("{e}", "写盘失败"),
            );
        }
    }

    /// 导入并覆盖（已在 UI 层两步确认）：读备份文件 → 容错解析（机器态保留
    /// 本机现值）→ 逐组应用（主题/材质/圆角/边框走既有 apply 链即时生效；
    /// 语言经 apply_lang 同步托盘 + 聚合脏标记；warm 容量即时调整含缩容驱逐；
    /// 聚合类配置统一 `engines_dirty`——离开设置页重聚合消费）→ 落盘 + toast。
    pub(crate) fn import_settings_backup(&mut self, ctx: &eframe::egui::Context) {
        let Some(path) = Self::settings_backup_path() else {
            self.show_error_toast(
                self.tr("toast.settings_import_fail")
                    .replace("{e}", "数据目录不可定位"),
            );
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("[dd-gui] 备份读取失败（{}）：{e}", path.display());
                self.show_error_toast(
                    self.tr("toast.settings_import_fail")
                        .replace("{e}", &e.to_string()),
                );
                return;
            }
        };
        let imported = match crate::settings::Settings::import_backup(&text, &self.draft.settings) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("[dd-gui] 备份导入校验失败：{e}");
                self.show_error_toast(
                    self.tr("toast.settings_import_fail")
                        .replace("{e}", &e.to_string()),
                );
                return;
            }
        };
        // UI 即时项经公共应用链（加固②抽段：N5 文件导入与备份环一键恢复共用）。
        self.apply_imported_settings(ctx, imported);
        log::info!("[dd-gui] 设置备份已导入并应用（{}）", path.display());
        self.show_toast(self.tr("toast.settings_import_ok"), Some(4_000));
    }

    /// 加固②（2026-11-22）：导入应用链公共尾段（apply 链 + 落盘 + 重聚合脏
    /// 标记）——N5 文件导入与备份环一键恢复共用（行为逐位一致）。UI 即时项
    /// 先经既有 apply 链（各自内部检查差异 + 落盘 + ctx 生效；须在整体赋值前
    /// 调用——赋值后差值归零会跳过 set_theme 等副作用）；toast 由调用方按
    /// 语义自选（导入 ok / 恢复 restored）。
    pub(crate) fn apply_imported_settings(
        &mut self,
        ctx: &eframe::egui::Context,
        imported: crate::settings::Settings,
    ) {
        self.apply_theme_pref(ctx, imported.theme);
        self.apply_backdrop(ctx, imported.backdrop);
        self.apply_material_opacity(ctx, imported.material_opacity);
        // T9：背景图路径变化走 apply_background_path（材质链互斥切换）；
        // 导入后 UI 输入缓冲同步为导入值（自增字段随整体赋值生效）。
        self.apply_background_path(ctx, imported.background_image_path.clone());
        self.apply_background_fit(imported.background_image_fit);
        self.apply_background_opacity(imported.background_image_opacity);
        self.apply_background_tint(imported.background_image_tint_intensity);
        self.draft.bg_path_buf = imported.background_image_path.clone().unwrap_or_default();
        self.draft.bg_err = None;
        self.apply_corner_pref(imported.corner_pref);
        self.apply_border_mode(ctx, imported.border_mode);
        if self.draft.settings.lang != imported.lang {
            self.apply_lang(imported.lang);
        }
        self.draft.settings = imported;
        // 2026-12-08 索引范围：整体赋值后同步下拉待应用值与输入缓冲
        // （范围/根属自增字段，随赋值生效；UI 状态不会自动跟随）。
        self.draft.index_scope_ui = self.draft.settings.index_scope;
        self.draft.index_roots_buf = self.draft.settings.index_roots.join("; ");
        self.draft.index_roots_err = None;
        // warm 容量：走 apply_warm_capacity 的驱逐口径（缩容立即回落 stub）。
        for victim in self
            .pool
            .lru
            .set_capacity(self.draft.settings.warm_capacity as usize)
        {
            self.evict_warm(&victim);
        }
        // 聚合类配置（搜索引擎 / 停用集 / 自定义命令 / ext_settings / 语言）
        // 统一脏标记——离开设置页重聚合消费（与逐项开关同路径）。
        self.draft.engines_dirty = true;
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 加固②（2026-11-22）：一键恢复——读备份环最新档（`config.json.bak.1`，
    /// 加固①滚动备份）→ import_backup 通道（机器态保留本机现值）→ 公共应用
    /// 链 → toast。备份不存在/校验失败 → Error toast（不静默）。
    /// 偏离记档：实施计划原设计「确认对话框（PendingConfirm）」——该框架面向
    /// 命令执行确认（command_id 载荷），复用为设置动作确认属抽象错配；恢复
    /// 目标 = 上一次保存态（误触代价 = 重做一次修改）——采用与同卡导入按钮
    /// 相同的**两步武装确认**（armed 窗口，UI 层）。
    pub(crate) fn restore_from_backup_ring(&mut self, ctx: &eframe::egui::Context) {
        let Some(cfg) = dd_host::manifest::config_file() else {
            self.show_error_toast(
                self.tr("toast.settings_restore_fail")
                    .replace("{e}", "数据目录不可定位"),
            );
            return;
        };
        let (b1, _, _) = crate::settings::backup_ring_paths(&cfg);
        let text = match std::fs::read_to_string(&b1) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("[dd-gui] 备份环读取失败（{}）：{e}", b1.display());
                self.show_error_toast(
                    self.tr("toast.settings_restore_fail")
                        .replace("{e}", &e.to_string()),
                );
                return;
            }
        };
        let imported = match crate::settings::Settings::import_backup(&text, &self.draft.settings) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("[dd-gui] 备份环导入校验失败：{e}");
                self.show_error_toast(
                    self.tr("toast.settings_restore_fail")
                        .replace("{e}", &e.to_string()),
                );
                return;
            }
        };
        self.apply_imported_settings(ctx, imported);
        self.show_toast(self.tr("toast.settings_restored"), Some(4_000));
        log::info!("[dd-gui] 已从备份环恢复设置（{}）", b1.display());
    }

    /// 加固②（2026-11-22）：启动骤降检测——config custom_commands 较备份环
    /// 最新档（bak.1）骤降（严格小于一半且备份非空）→ Error toast 指引设置页
    /// 「从上次备份恢复」。备份缺失/损坏/空表 = 无基线，静默不虚警。
    /// `pub`：调用方是 bin（main.rs 启动装配），在 lib 外（load_usage 先例）。
    pub fn check_startup_config_drop(&mut self) {
        let Some(cfg) = dd_host::manifest::config_file() else {
            return;
        };
        let (b1, _, _) = crate::settings::backup_ring_paths(&cfg);
        let backup = std::fs::read_to_string(&b1).ok();
        let current = &self.draft.settings.custom_commands;
        if let Some(n) = crate::settings::detect_custom_commands_drop(current, backup.as_deref()) {
            log::warn!(
                "[dd-gui] 启动骤降检测：custom_commands {} 条，备份环最新档 {} 条",
                current.len(),
                n
            );
            self.show_error_toast(
                self.tr("toast.config_drop_detected")
                    .replace("{n}", &n.to_string()),
            );
        }
    }

    /// 设置页扩展**信任决策**（S-05，2026-09-24）：写台账 → 落盘 → 立即重聚合。
    ///
    /// 与 [`Self::apply_extension_enabled`] 的分工（两者都影响"是否被拉起"，但语义不同）：
    /// - **停用集**：用户主动关掉一个**已获信任**的扩展；只改内存/配置，**不写信任台账**；
    /// - **信任决策**：决定一个扩展**是否有资格**被拉起；必须写台账（跨启动持久），
    ///   且哈希随内容绑定（内容一变即回到待批准）。
    ///
    /// 失败一律 toast（不静默）：用户点了「允许」却什么都没发生是最坏体验。
    /// 成功则**立即重聚合**——批准后首屏即出现其命令，阻止后立即停掉。
    pub(crate) fn set_extension_trust(&mut self, id: &str, decision: Decision) {
        let Some(ext) = self.pool.exts.iter().find(|e| e.manifest.id == id).cloned() else {
            self.show_toast(self.tr("toast.ext_missing").to_string(), Some(3_000));
            return;
        };
        if let Err(e) = TrustLedger::record_decision(&ext, decision) {
            log::warn!("[dd-gui] 信任台账记录失败（{id}）：{e}");
            let msg = self.tr("toast.ext_trust_fail").replace("{e}", &e);
            self.show_toast(msg, Some(4_000));
            return;
        }
        log::info!("[dd-gui] 扩展 {id} 信任决策已记录：{decision:?}");
        self.restart_aggregation();
        let key = match decision {
            Decision::Allow => "toast.ext_allowed",
            Decision::Deny => "toast.ext_blocked",
        };
        let msg = self.tr(key).replace("{id}", id);
        self.show_toast(msg, Some(2_000));
    }

    /// 设置页扩展启停（M6 批次 6.3）：更新停用表 + 落盘 + 置脏标记
    /// （离开设置页时重聚合，见 mod.rs 收口点）；幂等调用无副作用。
    pub(crate) fn apply_extension_enabled(&mut self, id: &str, enabled: bool) {
        let mut next = self.draft.settings.disabled_extensions.clone();
        if enabled {
            next.retain(|x| x != id);
        } else if !next.iter().any(|x| x == id) {
            next.push(id.to_string());
        }
        if next == self.draft.settings.disabled_extensions {
            return; // 幂等
        }
        self.draft.settings.disabled_extensions = next;
        self.save_settings_with_feedback();
        self.draft.exts_dirty = true;
    }

    /// 刷新设置页「扩展」栏的信任判定（2026-12-08 真机走查缺陷）。
    ///
    /// `pool.trust` 是**聚合期快照**：sidecar 在池外被替换后，spawn 侧按实时
    /// 双哈希判 `Pending` 并挂告警，但设置页仍显示旧判定、不出现「允许 /
    /// 阻止」，用户只能重启宿主才能批准。进入「扩展」栏时重判一次即可。
    ///
    /// 只重算判定表：不重扫扩展目录、不重聚合、不动命令列表。
    #[cfg(test)]
    pub(crate) fn refresh_extension_trust(&mut self) {
        refresh_extension_trust_in_pool(&mut self.pool);
    }

    /// 设置页切换栏目：切入「扩展」栏时刷新信任判定，其余栏目零副作用。
    #[cfg(test)]
    pub(crate) fn set_settings_category(&mut self, cat: SettingsCategory) {
        if self.draft.settings_category == cat {
            return;
        }
        self.draft.settings_category = cat;
        if cat == SettingsCategory::Extensions {
            self.refresh_extension_trust();
        }
    }

    /// 打开设置页（批次 4.0）：推入页面栈（复用嵌套页语义，Esc 返回）。
    /// 已在设置页时幂等（不重复推栈）。每次进入重置左栏栏目到首栏「外观」
    /// （§08 v4.6 B5：栏目为纯视图状态，与 go_home 复位语义一致）。
    pub(crate) fn open_settings(&mut self) {
        open_settings_in(&mut self.draft, &mut self.view, &mut self.window);
    }

    /// 设置页改选主题（批次 4.0）：立即生效 + 持久化（best-effort）。
    pub(crate) fn apply_theme_pref(
        &mut self,
        ctx: &egui::Context,
        pref: crate::settings::ThemePref,
    ) {
        if self.draft.settings.theme == pref {
            return;
        }
        log::debug!("[dd-gui] 主题偏好变更：{} → 立即生效并保存", pref.label());
        self.draft.settings.theme = pref;
        ctx.set_theme(theme::theme_preference(pref));
        // v4.7 D31：材质生效时同步 DWM 明暗染色（跟随新主题；best-effort）
        if self.window.backdrop_active {
            if let Some(hwnd) = self.window.hwnd {
                let dark = ctx.theme() == egui::Theme::Dark;
                // M2 + P4：描边色随主题切换——与 refresh_backdrop 同一单点收口
                // `border_color`（中性档随明暗、强调色档跨主题恒色）。
                self.apply_dwm_theme(hwnd, dark);
            }
        }
        self.save_settings_with_feedback();
    }

    /// 设置页材质开关（v4.7 D30/D31）：更新设置 → 落盘 → 立即应用。
    /// 两开关互斥·后开优先由单值 `backdrop` 派生（开关状态 = 与该值比较），
    /// 开关行点击语义：已开 → 关（None）；未开 → 开（该项）。
    pub(crate) fn apply_backdrop(
        &mut self,
        ctx: &egui::Context,
        backdrop: crate::settings::Backdrop,
    ) {
        if self.draft.settings.backdrop == backdrop {
            return;
        }
        log::debug!("[dd-gui] 窗口材质：{} → 立即生效并保存", backdrop.label());
        self.draft.settings.backdrop = backdrop;
        self.save_settings_with_feedback();
        self.refresh_backdrop(ctx);
    }

    /// T9（2026-10-05）：背景图路径（互斥语义开关）——落盘 + 重走材质链
    /// （设图 → effective = None 回退路径；清图 → 恢复 `settings.backdrop`）。
    /// 纹理缓存按 (路径, mtime) 门控，路径变更自动重载，无需显式失效。
    pub(crate) fn apply_background_path(&mut self, ctx: &egui::Context, path: Option<String>) {
        let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        if self.draft.settings.background_image_path == path {
            return;
        }
        log::info!(
            "[dd-gui] 背景图：{} → 立即生效并保存",
            match &path {
                Some(p) => p.as_str(),
                None => "清除",
            }
        );
        self.draft.settings.background_image_path = path;
        self.save_settings_with_feedback();
        self.refresh_backdrop(ctx);
    }

    /// T9：背景图不透明度（0–100）——拖动即时生效（纯绘制层读值）、松手落盘
    /// （UI 层 `drag_stopped` 统一 `save_settings_with_feedback`，同材质
    /// 不透明度口径）。
    pub(crate) fn apply_background_opacity(&mut self, pct: u8) {
        let pct = pct.clamp(0, 100);
        self.draft.settings.background_image_opacity = pct;
    }

    /// T9：背景图适应方式（Fill / Stretch）——纯设置项，绘制层每帧读值。
    pub(crate) fn apply_background_fit(&mut self, fit: crate::settings::BgImageFit) {
        if self.draft.settings.background_image_fit == fit {
            return;
        }
        self.draft.settings.background_image_fit = fit;
        self.save_settings_with_feedback();
    }

    /// T9：背景图着色强度（0–100）——拖动即时生效、松手落盘（同上）。
    pub(crate) fn apply_background_tint(&mut self, pct: u8) {
        self.draft.settings.background_image_tint_intensity = pct.clamp(0, 100);
    }

    /// 设置页「不透明度」滑杆（P2 v2，2026-09-13）：即时重算 egui 浓淡层
    /// （`alpha = cap × pct/100`，0 = 纯材质、100 = 面板最实），**不落盘**——
    /// 拖动中每帧触发，写盘由 UI 层在松手（`drag_stopped`）时调
    /// `save_settings_with_feedback()`，避免拖动期间逐帧写盘。材质未生效时无
    /// 视觉可调，仅更新内存值（UI 层此时置灰，正常路径不会进来）。
    pub(crate) fn apply_material_opacity(&mut self, ctx: &egui::Context, pct: u8) {
        let pct = pct.clamp(0, 100);
        if self.draft.settings.material_opacity == pct {
            return;
        }
        self.draft.settings.material_opacity = pct;
        if self.window.backdrop_active {
            let dark = ctx.theme() == egui::Theme::Dark;
            theme::apply_panel_tint(
                ctx,
                theme::panel_tint_with_opacity(dark, self.draft.settings.backdrop, pct),
                self.colorization(),
            );
        }
    }

    /// 设置页「窗口圆角」（P3，2026-09-13）：落盘 + 即时重设 DWM 圆角偏好
    /// （属性幂等，与 egui 帧内容无关，无防闪面）。HWND 未捕获（首帧前）时
    /// 仅落盘——首帧 `refresh_backdrop` 会按设置应用。
    pub(crate) fn apply_corner_pref(&mut self, pref: crate::settings::CornerPref) {
        if self.draft.settings.corner_pref == pref {
            return;
        }
        log::debug!("[dd-gui] 窗口圆角：{} → 立即生效并保存", pref.label());
        self.draft.settings.corner_pref = pref;
        self.save_settings_with_feedback();
        if let Some(hwnd) = self.window.hwnd {
            crate::platform::apply_window_chrome(hwnd, pref);
        }
    }

    /// 设置页「面板边框」（P4，2026-09-13）：落盘 + 即时重设描边色；描边仅
    /// 材质生效时绘制（既有语义），未生效时只落盘（UI 层该行置灰）。
    pub(crate) fn apply_border_mode(
        &mut self,
        ctx: &egui::Context,
        mode: crate::settings::BorderMode,
    ) {
        if self.draft.settings.border_mode == mode {
            return;
        }
        log::info!("[dd-gui] 面板边框：{} → 立即生效并保存", mode.label());
        self.draft.settings.border_mode = mode;
        self.save_settings_with_feedback();
        if self.window.backdrop_active {
            if let Some(hwnd) = self.window.hwnd {
                let dark = ctx.theme() == egui::Theme::Dark;
                self.apply_dwm_theme(hwnd, dark);
            }
        }
    }

    /// P4 描边色单点收口（`refresh_backdrop` / `apply_theme_pref` /
    /// `apply_border_mode` / `sync_backdrop_theme` 同源）：中性 = `window_border`
    /// （外框专用，暗 `#333333` 弱描边 / 亮 `#d1d1d1`——暗色不再用 `border_strong`
    /// 的 `#666666`，那在近黑底上仍像白框，2026-12-22 二轮真机反馈）；强调色 =
    /// 系统强调色（`DwmGetColorizationColor`，取不到回落 `Palette::accent`——
    /// 跨主题恒色）；关 = `None` 停画。材质未生效时调用方本就不画描边，本函数
    /// 不判 `backdrop_active`。
    fn border_color(&self, dark: bool) -> Option<egui::Color32> {
        use crate::settings::BorderMode;
        match self.draft.settings.border_mode {
            BorderMode::Neutral => Some(theme::Palette::of(dark).window_border),
            BorderMode::Accent => Some(
                crate::platform::system_accent_color()
                    .unwrap_or_else(|| theme::Palette::of(dark).accent),
            ),
            BorderMode::None => None,
        }
    }

    /// 主题明暗 → DWM 窗口属性的唯一写点（沉浸式暗色染色 + 1px 描边），
    /// 并记下最近应用值（`window.dwm_dark`）供 `sync_backdrop_theme` 判变。
    fn apply_dwm_theme(&mut self, hwnd: isize, dark: bool) {
        crate::platform::set_immersive_dark(hwnd, dark);
        crate::platform::set_window_border(hwnd, self.border_color(dark));
        self.window.dwm_dark = Some(dark);
    }

    /// 运行期主题明暗变化 → 同步 DWM 窗口着色与描边（2026-12-22 真机反馈：
    /// 「暗色模式，面板有一圈白色的框」）。
    ///
    /// 成因：主题 = 跟随系统时，Windows 运行中切到暗色，egui 依新的
    /// `system_theme` 自动换暗色 Style（面板内容变暗），但
    /// `DWMWA_USE_IMMERSIVE_DARK_MODE` 与 `DWMWA_BORDER_COLOR` 是 DWM 窗口属性，
    /// 此前只在首帧 `refresh_backdrop` / 设置页手动切换（`apply_theme_pref`）
    /// 时写一次 → 描边色停留在旧主题：亮色 `#D1D1D1` 留在暗面板四周即那圈白框。
    /// 每帧比对 `ctx.theme()` 与上次应用值，变了才重写（幂等；未变零调用）。
    pub(crate) fn sync_backdrop_theme(&mut self, ctx: &egui::Context) {
        let dark = ctx.theme() == egui::Theme::Dark;
        if !backdrop_theme_needs_sync(self.window.backdrop_active, self.window.dwm_dark, dark) {
            return;
        }
        let Some(hwnd) = self.window.hwnd else {
            return;
        };
        log::info!(
            "[dd-gui] 主题明暗随系统切换：{} → 同步 DWM 着色与描边",
            if dark { "暗色" } else { "亮色" }
        );
        self.apply_dwm_theme(hwnd, dark);
    }

    /// 按当前设置应用 DWM 材质（v4.7 D31 + M1–M4 2026-09-13）。成功 → 面板底
    /// 切为浓淡层（`apply_panel_tint`，亮暗两套 Style 同步注册）+ 明暗染色与
    /// 1px 描边跟随主题；失败（Win10 / 22621 以下）→ 保持
    /// 不透明（platform 层已记日志，回退不阻断）。HWND 未捕获（首帧前）时
    /// 跳过——`ui()` 捕获后会再调用一次。
    ///
    /// **切换防闪（v4.7 真机反馈）**：透明化方向 DWM 先行——材质先在当前
    /// （尚不透明）帧后面就位，下一帧透明面板呈现时即有材质可透出；不透明化
    /// 方向（切到「无材质」）**不能立即清 DWM**——DWM 属性即时生效而 egui 要
    /// 下一帧才画出不透明面板，间隙内桌面穿透一闪。改为置
    /// `backdrop_clear_countdown`，由 `ui()` 末尾在不透明帧呈现之后倒计时清材质。
    pub(crate) fn refresh_backdrop(&mut self, ctx: &egui::Context) {
        let Some(hwnd) = self.window.hwnd else {
            return;
        };
        // T9（2026-10-05）：背景图生效 → 材质链路整体按「无材质」走（互斥语义
        // ——设置值保持不动，清图后经 apply_background_path 重调本函数即恢复
        // 原材质），本函数内一律以 effective 判定。
        let effective = if self.draft.settings.background_image_path.is_some() {
            crate::settings::Backdrop::None
        } else {
            self.draft.settings.backdrop
        };
        // M3/M4（2026-09-13）：窗口 chrome（圆角 + 禁过渡动画）一次性应用，
        // 与材质选择无关（无材质路径同样圆角）；P3 起圆角档来自设置，改选时
        // 经 `apply_corner_pref` 重调；Win10 无对应属性 → platform 层失败跳过。
        if !self.window.chrome_applied {
            self.window.chrome_applied = true;
            crate::platform::apply_window_chrome(hwnd, self.draft.settings.corner_pref);
        }
        // ── 不透明化方向（backdrop = None）：先绘制不透明，后清材质 ──
        if effective == crate::settings::Backdrop::None {
            if self.window.backdrop_active {
                self.window.backdrop_active = false;
                // M1：面板底回实色；M2：材质场景结束 → 停画描边。
                theme::apply_panel_tint(ctx, None, self.colorization());
                crate::platform::set_window_border(hwnd, None);
                self.window.dwm_dark = None;
                // 倒计时 3 帧：点击帧（旧透明视觉）→ 第 1 个不透明帧绘制并呈现
                // → 第 2 个不透明帧呈现后清 DWM 材质。全程无透明帧暴露窗口。
                self.window.backdrop_clear_countdown = 3;
            }
            return;
        }
        // ── 透明化方向（云母 / 亚克力）：DWM 先行，再切透明视觉 ──
        // M1：材质 → DWM 类型收敛为 `From<Backdrop>` 单一来源（platform.rs），
        // 新增档位无需改本处。
        let kind = crate::platform::SystemBackdrop::from(effective);
        let ok = crate::platform::apply_system_backdrop(hwnd, kind);
        let active = ok;
        if active {
            let dark = ctx.theme() == egui::Theme::Dark;
            // M2 + P4：材质生效 → 1px 描边，颜色按边框模式单点收口（中性随
            // 主题 / 强调色恒色 / 关 = 停画）；同时记下本次明暗，运行期系统主题
            // 切换由 `sync_backdrop_theme` 按该记录检测并重写（2026-12-22）。
            self.apply_dwm_theme(hwnd, dark);
            // M1 + P2：面板底浓淡层随主题、材质与不透明度设置（云母/亚克力互
            // 切、不透明度拖动都要刷新面板底——原实现两档同为全透明无需刷新，
            // M1 起语义不同）。
            theme::apply_panel_tint(
                ctx,
                theme::panel_tint_with_opacity(
                    dark,
                    effective,
                    self.draft.settings.material_opacity,
                ),
                self.colorization(),
            );
        }
        if active != self.window.backdrop_active {
            self.window.backdrop_active = active;
            if !active {
                // apply_system_backdrop 失败（Win10 / 22621 以下）→ 回退不透明
                // 面板底 + 停描边，视觉与 v4.6 一致。
                theme::apply_panel_tint(ctx, None, self.colorization());
                crate::platform::set_window_border(hwnd, None);
                self.window.dwm_dark = None;
            }
        }
    }

    /// B1（2026-09-20）：Esc 键行为。纯设置项（无附加副作用），照既有范式
    /// 「落盘 + 日志」即可——按键分支每次读取生效值。
    pub(crate) fn apply_esc_behavior(&mut self, b: crate::settings::EscBehavior) {
        if self.draft.settings.esc_behavior == b {
            return;
        }
        log::debug!("[dd-gui] Esc 键行为：{} → 立即生效并保存", b.label());
        self.draft.settings.esc_behavior = b;
        self.save_settings_with_feedback();
    }

    /// T7（2026-09-20）：单击激活开关（默认开 = 既有行为）。纯设置项：
    /// 行点击分支每次读取生效值。
    pub(crate) fn apply_single_click_activation(&mut self, on: bool) {
        if self.draft.settings.single_click_activation == on {
            return;
        }
        log::debug!(
            "[dd-gui] 单击激活：{} → 立即生效并保存",
            if on {
                "开"
            } else {
                "关（单击选中、双击执行）"
            }
        );
        self.draft.settings.single_click_activation = on;
        self.save_settings_with_feedback();
    }

    /// T8（2026-09-20）：界面动效开关（默认开 = 既有行为）。纯设置项：
    /// 过渡调用点每次读取生效值（关闭 = 直出终态）。
    pub(crate) fn apply_ui_animations(&mut self, on: bool) {
        if self.draft.settings.ui_animations == on {
            return;
        }
        log::debug!(
            "[dd-gui] 界面动效：{} → 立即生效并保存",
            if on { "开" } else { "关" }
        );
        self.draft.settings.ui_animations = on;
        self.save_settings_with_feedback();
    }

    /// T6（2026-09-20）：着色配置投影（设置 → `theme::Colorization`）——
    /// 所有 `apply_panel_tint` 调用点统一经此取值，避免各处重复拼装。
    pub(crate) fn colorization(&self) -> theme::Colorization {
        theme::Colorization::from_settings(&self.draft.settings)
    }

    /// T6：着色模式（系统强调色 / 无 / 自定义）——即时重注册浓淡层 + 落盘。
    pub(crate) fn apply_colorization(
        &mut self,
        ctx: &egui::Context,
        mode: crate::settings::ColorizationMode,
    ) {
        if self.draft.settings.colorization == mode {
            return;
        }
        log::debug!("[dd-gui] 着色模式：{} → 立即生效并保存", mode.label());
        self.draft.settings.colorization = mode;
        self.save_settings_with_feedback();
        self.repaint_panel_tint(ctx);
    }

    /// T6：自定义浓淡色——即时生效；**指针未按下时**才落盘（色盘拖动期逐帧
    /// 触发，避免拖动期间频繁写盘）。
    pub(crate) fn apply_custom_tint_color(&mut self, ctx: &egui::Context, rgb: [u8; 3]) {
        if self.draft.settings.custom_tint_color == rgb {
            return;
        }
        self.draft.settings.custom_tint_color = rgb;
        self.repaint_panel_tint(ctx);
        // 指钟未按下才落盘（色盘拖动期逐帧触发，避免频繁写盘）
        if !ctx.input(|i| i.pointer.any_down()) {
            self.save_settings_with_feedback();
        }
    }

    /// T6：自定义着色强度（0–100）——拖动即时生效、松手落盘（同材质不透明度口径）。
    pub(crate) fn apply_custom_tint_intensity(&mut self, ctx: &egui::Context, pct: u8) {
        let pct = pct.min(100);
        if self.draft.settings.custom_tint_intensity == pct {
            return;
        }
        self.draft.settings.custom_tint_intensity = pct;
        self.repaint_panel_tint(ctx);
    }

    /// T6：按当前设置重注册面板浓淡层（着色变更的统一出口；材质未生效时
    /// 无视觉可调，仅更新内存值）。
    pub(crate) fn repaint_panel_tint(&mut self, ctx: &egui::Context) {
        if !self.window.backdrop_active {
            return;
        }
        let dark = ctx.theme() == egui::Theme::Dark;
        let tint = theme::panel_tint_with_opacity(
            dark,
            self.draft.settings.backdrop,
            self.draft.settings.material_opacity,
        );
        theme::apply_panel_tint(ctx, tint, self.colorization());
    }

    /// B2（2026-09-20）：退格键返回开关（同上，纯设置项）。
    pub(crate) fn apply_backspace_go_back(&mut self, on: bool) {
        if self.draft.settings.backspace_go_back == on {
            return;
        }
        log::debug!(
            "[dd-gui] 退格键返回：{} → 立即生效并保存",
            if on { "开" } else { "关" }
        );
        self.draft.settings.backspace_go_back = on;
        self.save_settings_with_feedback();
    }

    /// T5（2026-09-20）：「恢复默认外观」——复用既有 `apply_*` 即时生效链路
    /// （各自幂等、各自落盘），默认值唯一来源 = `Settings::default()`；
    /// 范围**刻意不含**热键 / 语言 / 搜索引擎 / 扩展启停 / 自启 / 面板尺寸
    /// （那些属功能配置，重置外观不应改动）。
    pub(crate) fn apply_reset_appearance(&mut self, ctx: &egui::Context) {
        let d = crate::settings::Settings::default();
        self.apply_theme_pref(ctx, d.theme);
        self.apply_backdrop(ctx, d.backdrop);
        self.apply_material_opacity(ctx, d.material_opacity);
        self.apply_background_path(ctx, d.background_image_path);
        self.apply_background_fit(d.background_image_fit);
        self.apply_background_opacity(d.background_image_opacity);
        self.apply_background_tint(d.background_image_tint_intensity);
        self.draft.bg_path_buf.clear();
        self.draft.bg_err = None;
        self.apply_corner_pref(d.corner_pref);
        self.apply_border_mode(ctx, d.border_mode);
        if self.draft.settings.density != d.density {
            self.draft.settings.density = d.density;
        }
        self.save_settings_with_feedback();
        log::info!("[dd-gui] 外观已恢复默认（主题/材质/浓淡/圆角/边框/密度）");
        self.show_toast(self.tr("set.reset.toast"), Some(1_500));
    }

    /// 设置页改选「打开面板时显示」：立即生效（重算 root 首屏可见表）+ 持久化。
    pub(crate) fn apply_open_view(&mut self, ctx: &egui::Context, show_all: bool) {
        let view = if show_all {
            crate::settings::OpenView::All
        } else {
            crate::settings::OpenView::Default
        };
        if self.draft.settings.open_view == view {
            return;
        }
        log::debug!("[dd-gui] 首屏视图变更：{}", view.label());
        self.draft.settings.open_view = view;
        self.view.stack.root_mut().list.set_empty_view(if show_all {
            crate::state::EmptyQueryView::All
        } else {
            crate::state::EmptyQueryView::WithoutApps
        });
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 设置页改「搜索应用」（2026-09-12）：立即重算根页可见表（空查询与
    /// 关键词匹配两条分支都在 `set_apps_hidden` 内重算）+ 持久化。
    pub(crate) fn apply_search_apps(&mut self, ctx: &egui::Context, on: bool) {
        if self.draft.settings.search_apps == on {
            return;
        }
        log::debug!("[dd-gui] 搜索应用：{on}");
        self.draft.settings.search_apps = on;
        self.view.stack.root_mut().list.set_apps_hidden(!on);
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 设置页改「搜索 Steam 游戏」（2026-10-07）：立即重算根页可见表（空查询
    /// 与关键词匹配两条分支都在 `set_steam_hidden` 内重算）+ 持久化。
    pub(crate) fn apply_search_steam_games(&mut self, ctx: &egui::Context, on: bool) {
        if self.draft.settings.search_steam_games == on {
            return;
        }
        log::debug!("[dd-gui] 搜索 Steam 游戏：{on}");
        self.draft.settings.search_steam_games = on;
        self.view.stack.root_mut().list.set_steam_hidden(!on);
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 设置页改「启动面板内联搜索文件」（2026-12-03）：即时清空根页文件分组
    /// （关闭时）并持久化；重新开启后由搜索框同步点自动重新去抖查询。
    pub(crate) fn apply_inline_file_search(&mut self, ctx: &egui::Context, on: bool) {
        if self.draft.settings.inline_file_search == on {
            return;
        }
        log::debug!("[dd-gui] 启动面板内联搜索文件：{on}");
        self.draft.settings.inline_file_search = on;
        self.view.stack.root_mut().list.clear_inline_items();
        self.pool.inline_files.reset_scheduling();
        self.pool.inline_files.cooldown_until = None;
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 设置页改「Everything 搜索」（2026-12-07）：文件搜索后端切换。
    ///
    /// 关闭 = 跳过 Everything、直接使用内置索引。sidecar 只在进程启动时读
    /// 环境，故：① 立即改写池内清单副本并驱逐旧进程，避免重聚合完成前的
    /// 复热仍用旧后端；② 置 `engines_dirty`，离开设置页由既有 size-diff
    /// 收口点重聚合，新进程带 `DDRUN_DISABLE_EVERYTHING` 重启。
    pub(crate) fn apply_file_search_use_everything(&mut self, ctx: &egui::Context, on: bool) {
        if self.draft.settings.file_search_use_everything == on {
            return;
        }
        log::debug!("[dd-gui] 文件搜索后端：Everything={on}");
        self.draft.settings.file_search_use_everything = on;
        self.mark_filesearch_runtime_changed(ctx);
    }

    /// 设置页改「索引范围」（2026-12-08）：落盘 + 池快照注入 + 驱逐 sidecar +
    /// 脏标记。预设档传 `Vec::new()`；Custom 传已校验的绝对路径。
    ///
    /// 变化经 `scope_sig` 使缓存未命中，新 sidecar 首次查询即重建索引；
    /// 离开设置页的既有 `engines_dirty` 收口负责真正重聚合。
    pub(crate) fn apply_index_scope(
        &mut self,
        ctx: &egui::Context,
        scope: crate::settings::IndexScope,
        roots: Vec<String>,
    ) {
        let root_count = roots.len();
        let roots_changed = scope == crate::settings::IndexScope::Custom
            && self.draft.settings.index_roots != roots;
        if self.draft.settings.index_scope == scope && !roots_changed {
            self.draft.index_scope_ui = scope;
            return;
        }
        self.draft.settings.index_scope = scope;
        if scope == crate::settings::IndexScope::Custom {
            self.draft.settings.index_roots = roots;
            self.draft.index_roots_buf = self.draft.settings.index_roots.join("; ");
        }
        self.draft.index_scope_ui = scope;
        self.draft.index_roots_err = None;
        self.mark_filesearch_runtime_changed(ctx);
        log::debug!(
            "[dd-gui] 索引范围变更：scope={} roots={}（离开设置页后重建）",
            scope.as_str(),
            root_count
        );
    }

    /// 文件搜索运行期配置变更的公共尾部：池快照注入 → 驱逐 warm → 清内联 →
    /// 落盘 → 置脏。Everything 开关方案实施时同样复用本函数。
    fn mark_filesearch_runtime_changed(&mut self, ctx: &egui::Context) {
        self.inject_filesearch_index_on_pool();
        self.evict_warm(crate::app::FILE_SEARCH_EXT_ID);
        self.pool.inline_files.reset_for_aggregation();
        self.view.stack.root_mut().list.clear_inline_items();
        self.save_settings_with_feedback();
        self.draft.engines_dirty = true;
        ctx.request_repaint();
    }

    /// 把文件搜索的运行期配置写进池内清单快照：索引范围（`DD_EXT_CFG_*`）+
    /// 语言 + Everything 开关（`DDRUN_DISABLE_EVERYTHING`）。Meta / Full 覆盖
    /// `pool.exts` 后都要补一次，否则 warm 复热会回到扫描时的旧配置。
    /// （方法名沿用「index」的历史来源：初版只注入索引范围。）
    pub(crate) fn inject_filesearch_index_on_pool(&mut self) {
        let cfg = self.draft.settings.ext_settings_with_index_scope();
        crate::aggregator::inject_ext_settings(&mut self.pool.exts, &cfg);
        let lang = self.view.lang_effective.as_str().to_string();
        let use_everything = self.draft.settings.file_search_use_everything;
        for ext in &mut self.pool.exts {
            crate::aggregator::inject_filesearch_env(ext, &lang, use_everything);
        }
    }

    /// 设置页搜索引擎变更（勾选预设/添加/删除自定义，2026-09-05）：
    /// 立即持久化 + 置脏标记；**离开设置页时**由 `ui()` 的 size-diff 收口点
    /// 消费并全量重聚合（websearch 进程须以新环境变量重启才能生效）。
    pub(crate) fn apply_search_engines(&mut self, ctx: &egui::Context) {
        log::debug!(
            "[dd-gui] 搜索引擎配置变更：{} 个引擎已保存（离开设置页后重新聚合生效）",
            self.draft.settings.search_engines.len()
        );
        self.draft.engines_dirty = true;
        self.save_settings_with_feedback();
        ctx.request_repaint();
    }

    /// 全量重聚合：重走 scan → 注入当前配置 → collect → 替换 Root 列表
    /// （复用首屏聚合的全部既有机制，含进程替换与 LRU）。
    pub(crate) fn restart_aggregation(&mut self) {
        log::debug!("[dd-gui] 重新聚合首屏");
        self.pool.aggregation_started_at = Some(std::time::Instant::now());
        // 进程按当前搜索引擎/语言/扩展配置重建：作废已缓存的兜底模板与
        // 在途拉取，否则会残留旧配置的兜底项（如仅启用 Bing 仍显示全部
        // 搜索引擎的「在 X 搜索 …」）。下一帧由新进程重新拉取正确模板。
        self.pool.fallback_store.clear();
        self.pool.inflight.clear();
        self.pool.fallback_rx = None; // 丢弃旧在途拉取（其进程属旧环境）
                                      // 内联文件查询同属旧环境：丢弃在途接收端并清空根页文件分组。
        self.pool.inline_files.reset_for_aggregation();
        self.view.stack.root_mut().list.clear_inline_items();
        let (tx, rx) = mpsc::channel();
        crate::app::spawn_aggregation(
            tx,
            self.pool.cache.clone(),
            self.draft.settings.search_engines_env(),
            self.draft.settings.disabled_extensions.clone(),
            self.view.lang_effective,
            // 2026-12-07 文件搜索后端：新进程须带正确的 DDRUN_DISABLE_EVERYTHING。
            self.draft.settings.file_search_use_everything,
            // 2026-12-08 索引范围：重聚合同样下发覆盖副本（含 INDEX_SCOPE /
            // INDEX_ROOTS），否则新 sidecar 会回到旧范围。
            self.draft.settings.ext_settings_with_index_scope(),
        );
        self.pool.aggregate_rx = Some(rx);
        self.pool.aggregating = true;
        // 2026-12-10：列表已有内容 → 本轮是「刷新」而非「首屏」。逐扩展到达不
        // 重建列表（否则屏幕上会先只剩最早完成的那一个扩展的条目、选中跟着
        // 跳到它，再被整表替换回原位）；Done 时一次性换新（见 finish_aggregation）。
        self.pool.refresh_coalesce = !self.view.stack.root().list.items().is_empty();
    }
}

/// 运行期主题明暗同步判定（纯函数，`sync_backdrop_theme` 的决策核）：
/// 仅当材质生效（有描边/染色可改）且当前明暗与上次写入 DWM 的值不一致时需要重写。
/// 材质未生效时由 `refresh_backdrop` 全量应用，本路径不介入。
fn backdrop_theme_needs_sync(backdrop_active: bool, dwm_dark: Option<bool>, dark: bool) -> bool {
    backdrop_active && dwm_dark != Some(dark)
}

#[cfg(test)]
mod backdrop_theme_tests {
    use super::backdrop_theme_needs_sync;
    use crate::settings::BorderMode;
    use eframe::egui;

    /// 2026-12-22 真机反馈「暗色模式，面板有一圈白色的框」回归：
    /// 材质生效时，实际明暗与最近一次写入 DWM 的明暗不一致就必须重写属性；
    /// 一致则零调用；材质未生效时不由本路径介入。
    #[test]
    fn sync_only_when_active_theme_differs_from_applied() {
        // 系统亮 → 暗：上次写的是亮色描边 #D1D1D1，必须按暗色重写（否则白框）。
        assert!(backdrop_theme_needs_sync(true, Some(false), true));
        // 暗 → 亮：同样要跟随。
        assert!(backdrop_theme_needs_sync(true, Some(true), false));
        // 明暗未变：不重复发 DWM 调用（每帧调用零开销）。
        assert!(!backdrop_theme_needs_sync(true, Some(true), true));
        assert!(!backdrop_theme_needs_sync(true, Some(false), false));
        // 材质未生效：无描边/染色可改，交 refresh_backdrop 全量应用。
        assert!(!backdrop_theme_needs_sync(false, Some(true), false));
        assert!(!backdrop_theme_needs_sync(false, None, true));
        // 异常兜底：材质生效但尚无记录 → 补写一次。
        assert!(backdrop_theme_needs_sync(true, None, true));
    }

    /// 中性描边色必须随明暗切换：暗色取外框专用 `window_border` #333333（近黑
    /// 面板上不再像白框——亮色 #D1D1D1 与暗底 border_strong #666666 都曾被真机
    /// 反馈为「白框」）；边框模式「关」时恒停画，不随主题变化。
    #[test]
    fn neutral_border_color_follows_theme_and_off_stops_drawing() {
        let mut app = crate::test_support::make_app();
        app.draft.settings.border_mode = BorderMode::Neutral;
        assert_eq!(
            app.border_color(true),
            Some(egui::Color32::from_rgb(0x33, 0x33, 0x33)),
            "暗色主题中性描边 = window_border 深灰弱描边"
        );
        assert_eq!(
            app.border_color(false),
            Some(egui::Color32::from_rgb(0xD1, 0xD1, 0xD1)),
            "亮色主题中性描边 = window_border（= 亮调 border_strong）"
        );
        app.draft.settings.border_mode = BorderMode::None;
        assert_eq!(app.border_color(true), None);
        assert_eq!(app.border_color(false), None);
    }
}

#[cfg(test)]
mod apps_blocklist_tests {
    use super::set_apps_blocklist;
    use std::collections::BTreeMap;

    type ExtSettings = BTreeMap<String, BTreeMap<String, String>>;

    /// 回归（UI 走查 2026-12-16）：删掉屏蔽名单最后一项后 `ext_settings`
    /// 必须回到空对象，不残留 `{"com.ddrun.apps":{"blocklist":""}}`；
    /// 同扩展下若有其它键则只删 `blocklist`。
    #[test]
    fn clearing_blocklist_removes_empty_extension_entry() {
        let mut ext = ExtSettings::new();
        set_apps_blocklist(&mut ext, "");
        assert!(ext.is_empty(), "空名单不创建空扩展项");

        set_apps_blocklist(&mut ext, "卸载, update");
        assert_eq!(
            ext.get("com.ddrun.apps")
                .and_then(|m| m.get("blocklist"))
                .map(String::as_str),
            Some("卸载, update")
        );

        set_apps_blocklist(&mut ext, "");
        assert!(ext.is_empty(), "删除最后一项后整个扩展项移除");

        ext.insert(
            "com.ddrun.apps".to_string(),
            BTreeMap::from([
                ("blocklist".to_string(), "x".to_string()),
                ("other".to_string(), "keep".to_string()),
            ]),
        );
        set_apps_blocklist(&mut ext, "  ");
        assert_eq!(
            ext.get("com.ddrun.apps").cloned(),
            Some(BTreeMap::from([("other".to_string(), "keep".to_string())])),
            "只删除 blocklist，其它扩展设置保留"
        );
    }
}
