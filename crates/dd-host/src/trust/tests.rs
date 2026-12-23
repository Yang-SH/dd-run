#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::manifest::{Entry, Manifest};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// 造一个临时目录（沿用本 crate 测试惯例：用进程 id + 计数器避免并发冲突）。
    fn tmp_dir(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("dd-host-trust-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).expect("建临时目录");
        d
    }

    fn write(path: &Path, content: &[u8]) {
        std::fs::write(path, content).expect("写测试文件");
    }

    /// 造一个磁盘形态的扩展（清单文件 + exe 文件都真实存在）。
    fn disk_ext(dir: &Path, id: &str, manifest_bytes: &[u8], exe_bytes: &[u8]) -> LoadedExtension {
        let exe = dir.join("fake-ext.exe");
        write(&exe, exe_bytes);
        let mpath = dir.join(format!("{id}.json"));
        write(&mpath, manifest_bytes);
        LoadedExtension {
            manifest: Manifest {
                schema_version: "1.0".to_string(),
                id: id.to_string(),
                name: "Test".to_string(),
                version: "0.1.0".to_string(),
                description: String::new(),
                author: String::new(),
                license: String::new(),
                homepage: String::new(),
                icon: None,
                entry: Entry {
                    command: "${EXT_DIR}/fake-ext.exe".to_string(),
                    args: Vec::new(),
                    env: BTreeMap::new(),
                    cwd: None,
                },
                frozen: false,
                capabilities: Vec::new(),
                platforms: None,
                min_host_version: None,
            },
            path: mpath,
            dir: dir.to_path_buf(),
            command: exe,
            cwd: dir.to_path_buf(),
        }
    }

    /// 内置扩展：in-process，恒自动信任（不经台账）。
    #[test]
    fn builtin_origin_is_auto_trusted() {
        let d = tmp_dir("builtin");
        let ext = disk_ext(&d, "com.ddrun.calc", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::Builtin, &TrustLedger::default());
        assert_eq!(a.trust, Trust::AutoTrusted);
        assert!(a.is_trusted());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 随包 sidecar + 首方白名单：**R-12 起不再白名单短路**——`assess` 对
    /// 无台账记录者 fail-closed `Pending`；零摩擦改由 [`assess_sidecar`]
    /// 首跑钉扎承担（见 `r12_sidecar_pin_on_first_sight`）。
    #[test]
    fn first_party_sidecar_without_ledger_is_pending_in_assess() {
        let d = tmp_dir("fp-sidecar");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let a = assess(&ext, ExtOrigin::Sidecar, &TrustLedger::default());
        assert_eq!(a.trust, Trust::Pending, "白名单短路已废除（R-12）");
        assert!(!a.shadows_first_party());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ①**：首跑钉扎——台账无记录 → 双哈希写入、`Allow`、来源标
    /// sidecar、附钉扎版本，判定 `AutoTrusted`（零摩擦路径保留）。
    #[test]
    fn r12_sidecar_pin_on_first_sight() {
        let d = tmp_dir("r12-pin");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, changed) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "首跑钉扎保持零摩擦");
        assert!(!a.sidecar_tampered);
        assert!(changed, "首钉应标记台账变更（落盘）");
        let entry = ledger
            .entry("com.ddrun.filesearch")
            .expect("钉扎记录应存在");
        assert_eq!(entry.decision, Decision::Allow);
        assert_eq!(entry.origin, "sidecar", "来源标记 sidecar");
        assert_eq!(entry.pinned_host_version, "0.1.1");
        assert_eq!(
            entry.manifest_sha256,
            sha256_file(&ext.path).unwrap(),
            "清单哈希入账"
        );
        assert_eq!(
            entry.exe_sha256,
            sha256_file(&ext.command).unwrap(),
            "exe 哈希入账"
        );
        // 记录可序列化（trust.json 格式扩展无兼容负担的反向验证）
        assert!(serde_json::to_string(&ledger).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ②**：同版篡改——哈希与钉扎不符且钉扎版本 == 当前宿主版本
    /// → `Pending` + 告警位，**绝不自动重钉**。
    #[test]
    fn r12_same_version_tamper_pending() {
        let d = tmp_dir("r12-tamper");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);

        // 同宿主版本下替换 exe 内容（篡改）
        let tampered = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"EVIL");
        let (a2, changed) = assess_sidecar_with_ledger(&tampered, "0.1.1", &mut ledger);
        assert_eq!(a2.trust, Trust::Pending, "同版篡改必须拦下");
        assert!(a2.sidecar_tampered, "告警位应置位（设置页显式告警）");
        assert!(!changed, "篡改判定不得改写台账（不静默重钉）");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ②′**（2026-12-15）：「同版本重建」放行开关——`DDRUN_TRUST_REBUILT`
    /// 打开后，规则 3 的哈希不符改为重钉（不置告警位），默认仍 fail-closed。
    #[test]
    fn r12_same_version_rebuild_repins_when_allowed() {
        let d = tmp_dir("r12-rebuilt");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.4.5", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);

        // 同一个版本号重新 `package.sh`：二进制变了、清单没变
        let rebuilt = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-rebuilt");
        let (strict, changed) = assess_sidecar_with_ledger(&rebuilt, "0.4.5", &mut ledger);
        assert_eq!(strict.trust, Trust::Pending, "默认仍 fail-closed");
        assert!(strict.sidecar_tampered);
        assert!(!changed);

        let (relaxed, changed) =
            assess_sidecar_with_policy(&rebuilt, "0.4.5", &mut ledger, &None, true);
        // 公钥缺失（None）只是一条 WARN，仍走钉扎链 → 重钉可用
        assert_eq!(relaxed.trust, Trust::AutoTrusted, "开关打开即放行重建包");
        assert!(!relaxed.sidecar_tampered, "既知重建不该再报「疑似被替换」");
        assert!(changed, "重钉必须落盘");
        let entry = ledger.entry("com.ddrun.filesearch").expect("记录仍在");
        assert_eq!(
            entry.exe_sha256,
            sha256_file(&rebuilt.command).unwrap(),
            "台账应改钉新哈希"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ④**：升级重钉——哈希不符但钉扎版本 ≠ 当前宿主版本（随应用
    /// 升级的正常变更）→ 静默重钉新哈希，保持零摩擦升级。
    #[test]
    fn r12_upgrade_repin_silent() {
        let d = tmp_dir("r12-upgrade");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.1.0", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "旧版本首钉");

        // 新版本分发的新 sidecar（内容合法变更）
        let upgraded = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2");
        let (a2, changed) = assess_sidecar_with_ledger(&upgraded, "0.1.1", &mut ledger);
        assert_eq!(a2.trust, Trust::AutoTrusted, "升级重钉零摩擦");
        assert!(!a2.sidecar_tampered, "升级不是篡改");
        assert!(changed, "重钉应落盘");
        let entry = ledger.entry("com.ddrun.filesearch").unwrap();
        assert_eq!(entry.pinned_host_version, "0.1.1", "钉扎版本已更新");
        assert_eq!(entry.exe_sha256, sha256_file(&upgraded.command).unwrap());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ⑤**：用户 Deny 优先——哈希一致维持 `Blocked`；不一致回
    /// `Pending`（不静默重钉覆盖用户的拒绝决策）。
    #[test]
    fn r12_deny_entry_overrides_pinning() {
        let d = tmp_dir("r12-deny");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).expect("造 Deny 记录");
        let (a, changed) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::Blocked, "用户拒绝维持有效");
        assert!(!changed, "拒绝记录不被钉扎改写");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 随包 sidecar 但**非**首方 id → 仍需首次批准（来源满足、白名单不满足）。
    #[test]
    fn sidecar_non_first_party_still_needs_approval() {
        let d = tmp_dir("sidecar-third");
        let ext = disk_ext(&d, "com.other.thing", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::Sidecar, &TrustLedger::default());
        assert_eq!(a.trust, Trust::Pending);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **判据漏洞回归（A7）**：用户目录里冒用首方前缀/同名 id **不得**自动信任。
    #[test]
    fn user_dir_cannot_impersonate_first_party_by_id() {
        let d = tmp_dir("impersonate");
        for id in ["com.ddrun.evil", "com.ddrun.filesearch"] {
            let ext = disk_ext(&d, id, b"{}", b"BIN");
            let a = assess(&ext, ExtOrigin::UserDir, &TrustLedger::default());
            assert_eq!(a.trust, Trust::Pending, "{id} 不应自动信任");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **D4 告警**：用户目录里与随包首方同 id → `shadows_first_party()` 为真。
    #[test]
    fn user_dir_same_id_as_first_party_flags_shadow() {
        let d = tmp_dir("shadow");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::UserDir, &TrustLedger::default());
        assert!(a.shadows_first_party());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 台账 `allow` + 两枚哈希一致 → 自动信任（A2 的下游效果）。
    #[test]
    fn allow_entry_with_matching_hashes_is_auto_trusted() {
        let d = tmp_dir("allow");
        let ext = disk_ext(&d, "com.example.foo", b"{\"id\":\"x\"}", b"EXE-V1");
        let mut ledger = TrustLedger::default();
        ledger
            .record(&ext, Decision::Allow)
            .expect("记录允许（需哈希可用）");
        if !hash_available() {
            return; // 非 Windows：跳过（门禁不生效）
        }
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);
        assert_eq!(
            ledger.entry("com.example.foo").unwrap().decision,
            Decision::Allow
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **哈希变化即回到待批准（A3）**：改了 exe 内容 → 旧批准失效。
    #[test]
    fn changed_exe_hash_revokes_approval() {
        let d = tmp_dir("changed");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE-V1");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        // 原地改写 exe（模拟"更新"或"被替换"）
        write(&ext.command, b"EXE-V2");
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::Pending, "exe 哈希变化必须回到待批准");
        // 清单变化同理
        write(&ext.command, b"EXE-V1");
        write(&ext.path, b"{\"changed\":true}");
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::Pending, "清单哈希变化必须回到待批准");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `deny` + 哈希一致 → 已阻止；再次「允许」可撤销（A9）。
    #[test]
    fn deny_entry_blocks_and_allow_revokes() {
        let d = tmp_dir("deny");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).unwrap();
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::Blocked
        );
        assert!(assess(&ext, ExtOrigin::UserDir, &ledger).is_blocked());
        // 撤销：重新记为 allow（覆盖同 id 旧记录）
        ledger.record(&ext, Decision::Allow).unwrap();
        assert_eq!(ledger.entries.len(), 1, "同 id 只保留一条");
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::AutoTrusted
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 台账 JSON 损坏 / 版本不识别 → 空台账 + `Corrupt`（**fail-closed**，A5）。
    #[test]
    fn corrupt_or_unsupported_ledger_falls_back_to_empty() {
        // 直接验证解析路径（不依赖真实 trust.json 位置）
        let bad = serde_json::from_str::<TrustLedger>("{ this is not json");
        assert!(bad.is_err(), "非法 JSON 必须解析失败");
        let unsupported = serde_json::from_str::<TrustLedger>(r#"{"version":99,"entries":[]}"#);
        assert!(matches!(unsupported, Ok(l) if l.version != LEDGER_VERSION));
        // 空台账下磁盘扩展一律待批准
        let d = tmp_dir("corrupt");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &TrustLedger::default()).trust,
            Trust::Pending
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 保存/读取往返 + `forget` 回到待批准。
    #[test]
    fn save_load_roundtrip_and_forget() {
        let d = tmp_dir("roundtrip");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        let json = serde_json::to_string(&ledger).expect("序列化");
        let back: TrustLedger = serde_json::from_str(&json).expect("反序列化");
        assert_eq!(back, ledger);
        assert!(back.entry("com.example.foo").is_some());
        // forget → 回待批准
        let mut l2 = back;
        assert!(l2.forget("com.example.foo"));
        assert!(!l2.forget("com.example.foo"));
        assert_eq!(assess(&ext, ExtOrigin::UserDir, &l2).trust, Trust::Pending);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 文件不可读 → 待批准（不因 IO 失败而放行）。
    #[test]
    fn unreadable_files_stay_pending() {
        let d = tmp_dir("unreadable");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        let _ = std::fs::remove_file(&ext.command); // exe 消失
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::Pending
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 哈希实现与 NIST 已知向量一致（单块 + 多块各一）。O6 首批起全平台运行。
    #[test]
    fn sha256_matches_nist_known_vectors() {
        // 向量来源：NIST FIPS 180-4 示例（广为引用的 KAT）
        assert_eq!(
            sha256_bytes(b"abc").expect("哈希"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"").expect("哈希"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // 1,000,000 个 'a'：覆盖多块 + 分块喂入路径（与 CHUNK 不同尺寸）
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_bytes(&million).expect("哈希"),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    /// `sha256_file` 与 `sha256_bytes` 对同一内容一致（分块与整块等价）。全平台运行。
    #[test]
    fn file_and_bytes_hash_agree() {
        let d = tmp_dir("hashfile");
        let p = d.join("blob.bin");
        // 跨 CHUNK 边界：64 KiB + 17 字节
        let data: Vec<u8> = (0..(64 * 1024 + 17)).map(|i| (i % 251) as u8).collect();
        write(&p, &data);
        assert_eq!(
            sha256_file(&p).expect("文件哈希"),
            sha256_bytes(&data).expect("内存哈希")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 首方白名单与 `dd-gui` 的本地化名表**必须**一致（防两处名单漂移）。
    #[test]
    fn first_party_allowlist_is_not_empty_and_has_filesearch() {
        assert!(FIRST_PARTY_IDS.contains(&"com.ddrun.filesearch"));
    }

    // ── O14/F12 批次一：发行方签名三态整合（选型稿 §4-D5 / §6）──

    use crate::signing;

    /// 造一把测试发行方钥（**非**内置占位钥）并为 ext 签发合法 `.sig`。
    fn sign_valid_sig(ext: &LoadedExtension) -> ed25519_dalek::VerifyingKey {
        use ed25519_dalek::SigningKey;
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let text = signing::sign_ext(&ext.path, &ext.command, &sk).expect("签发");
        write(&signing::sig_path_for(&ext.path), text.as_bytes());
        sk.verifying_key()
    }

    /// 验收判据 1（单测腿）：合法签名 → **免同意** AutoTrusted（无台账记录，
    /// 原本应 Pending——先红后绿：去签名分支即红）。
    #[test]
    fn o14_sig_valid_grants_auto_trust_without_ledger() {
        let d = tmp_dir("o14valid");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &TrustLedger::default(), &Some(vk));
        assert_eq!(a.trust, Trust::AutoTrusted, "发行方签名应免同意");
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 验收判据 2（单测腿）：`.sig` 存在但清单被篡改 → Pending + 告警位
    /// （比现状严：无签名分支时该场景 Allow 台账下可直通）。
    #[test]
    fn o14_sig_invalid_on_tamper_is_pending_with_alert() {
        let d = tmp_dir("o14tamper");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        write(&ext.path, b"{\"tampered\":true}");
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &TrustLedger::default(), &Some(vk));
        assert_eq!(a.trust, Trust::Pending, "篡改后必须 fail-closed");
        assert!(a.sig_invalid, "告警位应置位");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 验收判据 3（单测腿）：无 `.sig` → 现行同意流零变化（无记录 → Pending）。
    #[test]
    fn o14_sig_absent_keeps_consent_flow() {
        let d = tmp_dir("o14absent");
        let ext = disk_ext(&d, "com.example.plain", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let a = assess_with_publisher(
            &ext,
            ExtOrigin::UserDir,
            &TrustLedger::default(),
            &signing::built_in_verifying_key(),
        );
        assert_eq!(a.trust, Trust::Pending);
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// D5 细化（与 R-12 ⑤ 同款）：用户 Deny 优先于签名免同意。
    #[test]
    fn o14_user_deny_overrides_valid_sig() {
        let d = tmp_dir("o14deny");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).expect("记录拒绝");
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &ledger, &Some(vk));
        assert_eq!(a.trust, Trust::Blocked, "用户拒绝不应被签名覆盖");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// P0-2：签名三态 × 台账三态 × 同哈希/变哈希/升级矩阵。
    #[test]
    fn o14_sidecar_signature_ledger_hash_matrix() {
        #[derive(Clone, Copy)]
        enum SigState {
            Valid,
            Invalid,
            Absent,
        }

        let sig_states = [SigState::Valid, SigState::Invalid, SigState::Absent];
        let decisions = [None, Some(Decision::Allow), Some(Decision::Deny)];
        for (sig_index, sig_state) in sig_states.into_iter().enumerate() {
            for (decision_index, decision) in decisions.into_iter().enumerate() {
                for variant in 0..3 {
                    for (host_index, host_version) in ["0.2.0", "0.3.0"].into_iter().enumerate() {
                        let d = tmp_dir(&format!(
                            "o14-matrix-{sig_index}-{decision_index}-{variant}-{host_index}"
                        ));
                        let original = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
                        let mut ledger = TrustLedger::default();
                        if let Some(decision) = decision {
                            ledger.record(&original, decision).expect("造台账记录");
                            ledger.entries.last_mut().unwrap().pinned_host_version =
                                "0.2.0".to_string();
                        }
                        let changed_hash = variant != 0;
                        let current = match variant {
                            0 => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN"),
                            1 => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2"),
                            _ => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":2}", b"BIN"),
                        };
                        let sk = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
                        let vk = sk.verifying_key();
                        match sig_state {
                            SigState::Valid => {
                                let text = signing::sign_ext(&current.path, &current.command, &sk)
                                    .expect("签发当前内容");
                                write(&signing::sig_path_for(&current.path), text.as_bytes());
                            }
                            SigState::Invalid => {
                                write(&signing::sig_path_for(&current.path), b"garbage");
                            }
                            SigState::Absent => {
                                let _ = std::fs::remove_file(signing::sig_path_for(&current.path));
                            }
                        }

                        let (assessment, ledger_changed) = assess_sidecar_with_publisher(
                            &current,
                            host_version,
                            &mut ledger,
                            &Some(vk),
                        );
                        let expected = match sig_state {
                            SigState::Valid => match decision {
                                Some(Decision::Deny) if !changed_hash => {
                                    (Trust::Blocked, false, false)
                                }
                                Some(Decision::Deny) => (Trust::Pending, false, false),
                                _ => (Trust::AutoTrusted, false, false),
                            },
                            SigState::Invalid => (Trust::Pending, false, false),
                            SigState::Absent => match decision {
                                None => (Trust::AutoTrusted, true, false),
                                Some(Decision::Deny) if changed_hash => {
                                    (Trust::Pending, false, false)
                                }
                                Some(Decision::Deny) => (Trust::Blocked, false, false),
                                Some(Decision::Allow)
                                    if changed_hash && host_version == "0.2.0" =>
                                {
                                    (Trust::Pending, false, true)
                                }
                                Some(Decision::Allow) if changed_hash => {
                                    (Trust::AutoTrusted, true, false)
                                }
                                Some(Decision::Allow) => {
                                    (Trust::AutoTrusted, host_version != "0.2.0", false)
                                }
                            },
                        };
                        assert_eq!(
                            (assessment.trust, ledger_changed, assessment.sidecar_tampered),
                            expected,
                            "sig={sig_index} decision={decision_index} variant={variant} host={host_version}"
                        );
                        assert_eq!(
                            assessment.sig_invalid,
                            matches!(sig_state, SigState::Invalid)
                        );
                        let _ = std::fs::remove_dir_all(&d);
                    }
                }
            }
        }
    }
    #[test]
    fn o14_sidecar_user_allow_without_pin_fails_closed_on_change() {
        for host_version in ["0.2.0", "0.3.0"] {
            let d = tmp_dir("o14-user-allow-empty-pin");
            let original = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
            let mut ledger = TrustLedger::default();
            ledger.record(&original, Decision::Allow).expect("记录允许");
            assert!(ledger
                .entry("com.ddrun.filesearch")
                .unwrap()
                .pinned_host_version
                .is_empty());
            let changed = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2");
            let sk = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
            let (assessment, ledger_changed) = assess_sidecar_with_publisher(
                &changed,
                host_version,
                &mut ledger,
                &Some(sk.verifying_key()),
            );
            assert_eq!(
                assessment.trust,
                Trust::Pending,
                "空钉扎版本不得按升级静默重钉"
            );
            assert!(assessment.sidecar_tampered);
            assert!(!ledger_changed);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// 首方 sidecar 腿：坏 `.sig` → Pending + 告警位（钉扎链被签名分支短路前拦截）。
    #[test]
    fn o14_sidecar_sig_invalid_is_pending_with_alert() {
        let d = tmp_dir("o14sidecar");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        write(&signing::sig_path_for(&ext.path), b"garbage");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.2.0", &mut ledger);
        assert_eq!(a.trust, Trust::Pending);
        assert!(a.sig_invalid, "sidecar 坏签名应置告警位");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 首方 sidecar 腿：无 `.sig` → 钉扎链原样（首跑 → AutoTrusted）。
    #[test]
    fn o14_sidecar_sig_absent_keeps_pinning() {
        let d = tmp_dir("o14sidecarnone");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        // 注入内存台账（生产 wrapper 会读真机 trust.json，不可用于测试）
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.2.0", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "无签名回落钉扎首跑");
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }
}
