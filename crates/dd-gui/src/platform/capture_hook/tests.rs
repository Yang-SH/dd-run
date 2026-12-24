use super::*;

/// mods 编码锚定：位布局 = ALT=1 / CONTROL=2 / SHIFT=4 / WIN=8，
/// 与 `settings::HOTKEY_MODS_MASK` 一致（Win+Alt 编码锚 = 0b1001，非当前默认值）。
#[cfg(windows)]
#[test]
fn p1_16_own_hook_guard_prevents_stale_double_unhook() {
    let hook = 0x1234 as *mut core::ffi::c_void;
    assert!(should_unhook_own_hook(hook, hook));
    assert!(!should_unhook_own_hook(std::ptr::null_mut(), hook));
    assert!(!should_unhook_own_hook(
        0x5678 as *mut core::ffi::c_void,
        hook
    ));
}

#[test]
fn mods_encoding_matches_mod_star_layout() {
    assert_eq!(mods_from_keys(false, true, false, true), 0b1001, "Win+Alt");
    assert_eq!(mods_from_keys(true, false, false, false), 0b0010, "Ctrl");
    assert_eq!(mods_from_keys(false, false, true, false), 0b0100, "Shift");
    assert_eq!(mods_from_keys(false, false, false, false), 0b0000);
    // 纯 Shift 不含 Ctrl/Alt/Win → 组合判定掩码 0b1011 下为 0（不成立）。
    assert_eq!(mods_from_keys(false, false, true, false) & 0b1011, 0);
}

/// 回归（2026-12-16 实测）：钩子吞掉修饰键导致 `GetAsyncKeyState` 在回调内
/// 恒为 false；改由回调自维护位图后，Ctrl+Shift 按下、A 按下必须得到 Ctrl+Shift。
/// 松开一侧修饰键不影响另一侧，Win 键单独映射到 WIN 位。
#[test]
fn held_modifier_bits_track_combo_without_async_key_state() {
    let mut mask = 0;
    mask = update_held_modifiers(mask, 0xA2, true); // 左 Ctrl 按下
    mask = update_held_modifiers(mask, 0xA0, true); // 左 Shift 按下
    mask = update_held_modifiers(mask, 0x41, true); // A 按下不改位图
    assert_eq!(mods_from_held_mask(mask), 0b0110, "Ctrl+Shift");
    assert_eq!(
        classify_capture_key(0x41, mods_from_held_mask(mask)),
        CaptureKeyAction::Combo {
            mods: 0b0110,
            vk: 0x41
        }
    );
    mask = update_held_modifiers(mask, 0xA0, false); // 松开左 Shift
    assert_eq!(mods_from_held_mask(mask), 0b0010, "仍保留 Ctrl");
    mask = update_held_modifiers(mask, 0xA3, true); // 右 Ctrl 也按下
    mask = update_held_modifiers(mask, 0xA2, false); // 松开左 Ctrl
    assert_eq!(mods_from_held_mask(mask), 0b0010, "右 Ctrl 仍按住");
    mask = update_held_modifiers(mask, 0xA3, false);
    assert_eq!(mods_from_held_mask(mask), 0, "全部松开");
    mask = update_held_modifiers(0, 0x5B, true); // 左 Win
    assert_eq!(mods_from_held_mask(mask), 0b1000, "Win");
    mask = update_held_modifiers(mask, 0xA4, true); // 左 Alt
    assert_eq!(mods_from_held_mask(mask), 0b1001, "Win+Alt");
}

#[test]
fn p1_16_capture_classification_modified_escape() {
    use crate::platform::capture_hook::CaptureKeyAction;

    assert_eq!(classify_capture_key(0x1B, 0), CaptureKeyAction::Cancel);
    assert_eq!(
        classify_capture_key(0x1B, 0b0010),
        CaptureKeyAction::Combo {
            mods: 0b0010,
            vk: 0x1B
        }
    );
    assert_eq!(
        classify_capture_key(0x1B, 0b0110),
        CaptureKeyAction::Combo {
            mods: 0b0110,
            vk: 0x1B
        }
    );
    assert_eq!(classify_capture_key(0x1B, 0b0100), CaptureKeyAction::Ignore);
    assert_eq!(classify_capture_key(0x41, 0), CaptureKeyAction::Ignore);
    assert_eq!(
        classify_capture_key(0x41, 0b0010),
        CaptureKeyAction::Combo {
            mods: 0b0010,
            vk: 0x41
        }
    );
    assert_eq!(classify_capture_key(0x7E, 0b0010), CaptureKeyAction::Ignore);
    assert_eq!(classify_capture_key(0x11, 0b0010), CaptureKeyAction::Ignore);
}

#[cfg(windows)]
#[test]
fn p1_16_cancel_before_register_and_stale_guard_are_safe() {
    let session = 9_000_001;
    ACTIVE_SESSION.store(0, Ordering::Relaxed);
    CAPTURE_TX.lock().unwrap().take();
    *THREAD_ID.lock().unwrap() = None;

    let (tx, rx) = mpsc::channel();
    assert!(!register_capture_sender(session, 0, tx.clone()));
    assert!(rx.try_recv().is_err(), "取消后不得注册发送端");

    ACTIVE_SESSION.store(session, Ordering::Relaxed);
    assert!(register_capture_sender(session, 0, tx));
    assert_eq!(*THREAD_ID.lock().unwrap(), Some((session, 0)));
    drop(CaptureHookGuard { session });
    assert_eq!(ACTIVE_SESSION.load(Ordering::Relaxed), 0);
    assert!(CAPTURE_TX.lock().unwrap().is_none());

    let active = session + 1;
    let (new_tx, _new_rx) = mpsc::channel();
    ACTIVE_SESSION.store(active, Ordering::Relaxed);
    *CAPTURE_TX.lock().unwrap() = Some((active, new_tx));
    *THREAD_ID.lock().unwrap() = Some((active, 0));
    drop(CaptureHookGuard { session });
    assert_eq!(ACTIVE_SESSION.load(Ordering::Relaxed), active);
    assert_eq!(CAPTURE_TX.lock().unwrap().as_ref().unwrap().0, active);

    ACTIVE_SESSION.store(0, Ordering::Relaxed);
    CAPTURE_TX.lock().unwrap().take();
    *THREAD_ID.lock().unwrap() = None;
}

/// `SetWindowsHookExW` 成功即回 Ready（不再依赖注入自回声；后者在
/// 本进程前台时会被 Windows 11 25H2 跳过导致假失败）。
#[cfg(windows)]
#[test]
fn start_reports_ready_after_hook_install() {
    let (tx, rx) = mpsc::channel();
    let guard = start(tx).expect("spawn hook thread");
    let ev = rx.recv_timeout(std::time::Duration::from_secs(3));
    drop(guard);
    assert!(
        matches!(ev, Ok(CaptureEvent::Ready)),
        "hook install should report Ready, got {ev:?}"
    );
}

/// 回归（UI 走查 2026-12-16）：卸载钩子必须按真实导出名
/// `UnhookWindowsHookEx` 解析成功（旧名多一个 W 后缀恒为 null）。
#[cfg(windows)]
#[test]
fn unhook_export_name_resolves_in_user32() {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    // SAFETY：只读查询已加载模块的导出表，无副作用。
    unsafe {
        let user32 = GetModuleHandleA(c"user32".as_ptr().cast());
        assert!(!user32.is_null(), "user32 应已加载");
        let proc_addr = GetProcAddress(user32, UNHOOK_EXPORT_NAME.as_ptr().cast());
        assert!(
            proc_addr.is_some(),
            "user32 应按 {UNHOOK_EXPORT_NAME:?} 解析到 UnhookWindowsHookEx"
        );
    }
}

/// 主键白名单：与 egui 路径 `capture_vk` 的映射集一致。
#[test]
fn capture_vk_allowed_set_matches_egui_path() {
    for vk in [0x1B, 0x20, 0x30, 0x39, 0x41, 0x5A, 0x70, 0x7B] {
        assert!(capture_vk_allowed(vk), "白名单内被误拒：{vk:#x}");
    }
    // F15（自回声键历史用键）必须在白名单**外**——任何扩展键都不应形成组合。
    for vk in [0x11, 0x12, 0x5B, 0x5C, 0xA0, 0x25, 0x2D, 0x14, 0x6A, 0x7E] {
        assert!(!capture_vk_allowed(vk), "白名单外被误放：{vk:#x}");
    }
}
