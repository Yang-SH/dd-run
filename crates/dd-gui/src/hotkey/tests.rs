use super::*;

/// 捕获接管热键的 id / 命令消息必须与 slot 0..3 及既有命令消息不撞号——
/// 撞号会把「录 Alt+Space」误判成面板 Toggle 或命令槽触发。
#[cfg(windows)]
#[test]
fn capture_sink_ids_are_distinct() {
    assert_ne!(HOTKEY_CAPTURE_ID, HOTKEY_ID, "不得与面板热键撞号");
    for slot in 1..=3 {
        assert_ne!(
            HOTKEY_CAPTURE_ID,
            HOTKEY_SLOT_BASE + slot - 1,
            "不得与命令槽 {slot} 撞号"
        );
    }
    assert_ne!(HOTKEY_CAPTURE_MSG, HOTKEY_CMD_MSG);
    assert_ne!(HOTKEY_CAPTURE_MSG, HOTKEY_SLOTS_MSG);
}

/// 捕获接管命令发送端在桩线程（id=0）/ 非 Windows 上恒不 panic——
/// UI 侧 begin/end 无条件调用，不能因热键线程缺席而中断捕获对话框。
#[test]
fn capture_sink_on_dummy_thread_is_noop() {
    let thread = HotkeyThread::dummy();
    thread.capture_sink(
        crate::settings::HOTKEY_MODS_DEFAULT,
        crate::settings::HOTKEY_VK_DEFAULT,
    );
    thread.capture_sink(0, 0);
}

/// seq 协议命令打包 roundtrip（PostThreadMessageW 只有 2 个整型槽，
/// mods<<32|vk 装包不可失真——含高位 vk 与全部 MOD 位组合）。
#[cfg(windows)]
#[test]
fn hotkey_command_pack_roundtrip() {
    for cmd in [
        HotkeyCommand {
            seq: 0,
            mods: 0b0001,
            vk: 0x20,
        }, // 启动 Alt+Space
        HotkeyCommand {
            seq: 1,
            mods: 0b0010,
            vk: 0x20,
        }, // 改绑 Ctrl+Space
        HotkeyCommand {
            seq: u32::MAX,
            mods: 0b1111,
            vk: 0x7B,
        }, // 边界：全 MOD + F12
        HotkeyCommand {
            seq: 7,
            mods: 0,
            vk: 0x41,
        }, // 无修饰 + A
    ] {
        let (w, l) = cmd.pack();
        assert_eq!(HotkeyCommand::unpack(w, l), cmd);
    }
}

/// vk → Code 映射：设置页可捕获全键集（与 `settings::hotkey_vk_label`
/// 的 match 域同域）逐键 Some；域外代表键码（含 VK_LWIN 等 Windows 专属
/// 不可捕获键）一律 None——映射域收窄在测试里钉死。
#[cfg(not(windows))]
#[test]
fn vk_to_code_covers_label_key_set() {
    let mut labeled: Vec<u32> = vec![0x20, 0x21, 0x22, 0x2D];
    labeled.extend(0x70..=0x7B);
    labeled.extend(0x30..=0x39);
    labeled.extend(0x41..=0x5A);
    labeled.extend([
        0xBA, 0xBB, 0xBC, 0xBD, 0xBE, 0xBF, 0xC0, 0xDB, 0xDC, 0xDD, 0xDE,
    ]);
    for vk in labeled {
        assert!(vk_to_code(vk).is_some(), "VK_{vk:02X} 应可映射");
    }
    for vk in [0x00, 0x03, 0x14, 0x5B, 0x6F, 0x7C, 0xE2, 0xFF] {
        assert!(vk_to_code(vk).is_none(), "VK_{vk:02X} 不应可映射");
    }
}

/// 修饰键位掩码 → Modifiers 逐位映射（含空掩码与全掩码边界）。
#[cfg(not(windows))]
#[test]
fn mods_mask_to_modifiers_maps_all_bits() {
    use global_hotkey::hotkey::Modifiers;
    assert!(mods_mask_to_modifiers(0).is_empty());
    assert!(mods_mask_to_modifiers(0b0001).contains(Modifiers::ALT));
    assert!(mods_mask_to_modifiers(0b0010).contains(Modifiers::CONTROL));
    assert!(mods_mask_to_modifiers(0b0100).contains(Modifiers::SHIFT));
    assert!(mods_mask_to_modifiers(0b1000).contains(Modifiers::SUPER));
    let all = mods_mask_to_modifiers(0b1111);
    assert!(all.contains(Modifiers::ALT));
    assert!(all.contains(Modifiers::CONTROL));
    assert!(all.contains(Modifiers::SHIFT));
    assert!(all.contains(Modifiers::SUPER));
}

/// to_hotkey 组合：默认 Alt+Space 可构造；空掩码走 None modifiers
/// 分支；不可映射主键整体返回 None。
#[cfg(not(windows))]
#[test]
fn to_hotkey_combines_mask_and_key() {
    use global_hotkey::hotkey::{Code, Modifiers};
    let hk = to_hotkey(0b0001, 0x20).expect("Alt+Space 应可构造");
    assert_eq!(hk.mods, mods_mask_to_modifiers(0b0001));
    assert_eq!(hk.key, Code::Space);
    // 空掩码：HotKey::new(None, _) 分支
    let bare = to_hotkey(0, 0x41).expect("裸键应可构造");
    assert_eq!(bare.mods, Modifiers::empty());
    assert_eq!(bare.key, Code::KeyA);
    // 主键不可映射 → None
    assert!(to_hotkey(0b1001, 0x5B).is_none());
}

/// N17：命令热键槽打包 roundtrip（12 位/槽：mods 4bit<<8 | vk 8bit；
/// 空槽 vk 0；3 槽互不串扰）。
#[test]
fn n17_pack_command_slots_roundtrip() {
    let slots = [(3u32, 0x47u32), (0, 0), (0b1001, 0x20)];
    let packed = pack_command_slots(&slots);
    for (i, (mods, vk)) in slots.iter().enumerate() {
        let v = (packed >> (12 * i)) & 0xFFF;
        assert_eq!((v >> 8) as u32, mods & 0xF, "槽 {} mods", i + 1);
        assert_eq!((v & 0xFF) as u32, vk & 0xFF, "槽 {} vk", i + 1);
    }
    // 超出 3 槽的输入截断（take(3)）
    assert_eq!(
        pack_command_slots(&[(1, 0x41), (2, 0x42), (4, 0x43), (8, 0x44)]),
        pack_command_slots(&[(1, 0x41), (2, 0x42), (4, 0x43)]),
        "仅前 3 槽参与打包"
    );
}
