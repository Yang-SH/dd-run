// 托盘全部实现腿（含测试引用的 helper）都在 Windows 下——非 Windows
// 编译时 glob 无可导入项，保留会产生 unused import 告警。
#[cfg(windows)]
use super::*;

#[cfg(windows)]
#[test]
fn to_wide_appends_nul_terminator() {
    assert_eq!(to_wide(""), vec![0]);
    assert_eq!(to_wide("dd"), vec![100, 100, 0]);
    assert_eq!(to_wide("—"), vec![0x2014, 0]); // U+2014（BMP 内单单元）
}

#[cfg(windows)]
#[test]
fn tooltip_fits_sztip_buffer() {
    // NOTIFYICONDATAW.szTip = [u16; 128]（含 NUL）。默认组合与最长合理
    // 改绑组合（Ctrl+Alt+Shift+Win + F12 类）都不得越界。
    for label in [DEFAULT_HOTKEY_LABEL, "Ctrl+Alt+Shift+Win+F12"] {
        let tip = tray_tooltip(label);
        let units = tip.encode_utf16().count();
        assert!(units < 128, "tooltip 过长：{units}（label={label}）");
    }
}

/// R-19：tooltip / 组合名动态化——① 默认组合展示与 D38 静态口径一致
/// （回归锚）；② 自定义改绑（Ctrl+Shift+P）进入 tooltip 与组合名；
/// ③ 主线程未写入时空串回落默认；④ `set_tray_hotkey_label` 跨线程写读。
#[cfg(windows)]
#[test]
fn r19_tray_hotkey_label_dynamic() {
    // ③ 空串回落默认（主线程尚未写入的启动窗口期）。
    set_tray_hotkey_label(String::new());
    assert_eq!(tray_hotkey_label(), DEFAULT_HOTKEY_LABEL);
    assert_eq!(
        tray_tooltip(&tray_hotkey_label()),
        "dd-run — Alt+Space",
        "默认组合展示必须与 D38 静态口径一致"
    );
    // ② 改绑：主线程写入新组合 → tooltip 与菜单尾缀取到新值。
    set_tray_hotkey_label("Ctrl+Shift+P".to_string());
    assert_eq!(tray_hotkey_label(), "Ctrl+Shift+P");
    assert_eq!(
        tray_tooltip(&tray_hotkey_label()),
        "dd-run — Ctrl+Shift+P",
        "tooltip 应显示改绑后的新组合（V-5）"
    );
    // 复位默认（不影响其他测试）。
    set_tray_hotkey_label(String::new());
}

#[cfg(windows)]
#[test]
fn dpi_takes_design_doc_tiers() {
    // D22：100%→16 / 125%→20 / 150%→24 / 200%→32（四舍五入）。
    assert_eq!(icon_px_for_dpi(96), 16);
    assert_eq!(icon_px_for_dpi(120), 20);
    assert_eq!(icon_px_for_dpi(144), 24);
    assert_eq!(icon_px_for_dpi(192), 32);
    // 非整档：165% → (16*264+48)/96 = 44（整数像素向下取整）。
    assert_eq!(icon_px_for_dpi(264), 44);
}

#[cfg(windows)]
#[test]
fn menu_maps_fixed_four_items() {
    assert_eq!(menu_event(menu_id::TOGGLE), Some(TrayEvent::Toggle));
    assert_eq!(menu_event(menu_id::SETTINGS), Some(TrayEvent::OpenSettings));
    assert_eq!(menu_event(menu_id::EXIT), Some(TrayEvent::Exit));
    // 分隔线 / 未点击（TrackPopupMenu 未选返回 0）→ None。
    assert_eq!(menu_event(0), None);
    assert_eq!(menu_event(999), None);
}

#[cfg(windows)]
#[test]
fn embedded_ico_has_dpi_tier_entries() {
    // ICO 容器：ICONDIR(6) + ICONDIRENTRY(16)×n。宽在偏移 6+16i（0 = 256）。
    assert!(APP_ICO.len() > 22, "ico 容器不完整");
    let count = u16::from_le_bytes([APP_ICO[4], APP_ICO[5]]) as usize;
    assert_eq!(
        count, 6,
        "应有 16/20/24/32/48/256 六档条目（256 = M7 打包档）"
    );
    let widths: Vec<usize> = (0..count)
        .map(|i| {
            let base = 6 + 16 * i;
            if APP_ICO[base] == 0 {
                256
            } else {
                APP_ICO[base] as usize
            }
        })
        .collect();
    assert_eq!(
        widths,
        vec![16, 20, 24, 32, 48, 256],
        "DPI 档 + 256 打包档（M7 批次 7.2）"
    );
}
