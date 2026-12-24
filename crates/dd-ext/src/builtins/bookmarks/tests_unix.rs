    use super::*;

    /// S3 + N9：vendor 目录随平台布局（macOS Application Support / Linux
    /// .config），四家 Chromium 系各一；macOS Edge 目录名带空格。
    #[test]
    fn vendor_dirs_cover_four_chromium_vendors_per_platform() {
        let home = Path::new("/home/u");
        let dirs = vendor_dirs(home);
        assert_eq!(dirs.len(), 4, "Chrome + Edge + Brave + Vivaldi");
        let names: Vec<&str> = dirs.iter().map(|(_, b)| *b).collect();
        assert_eq!(names, vec!["Chrome", "Edge", "Brave", "Vivaldi"]);
        let joined = |i: usize| dirs[i].0.to_string_lossy().replace('\\', "/");
        if cfg!(target_os = "macos") {
            assert!(joined(0).ends_with("Library/Application Support/Google/Chrome"));
            assert!(joined(1).ends_with("Library/Application Support/Microsoft Edge"));
            assert!(
                joined(2).ends_with("Library/Application Support/BraveSoftware/Brave-Browser")
            );
            assert!(joined(3).ends_with("Library/Application Support/Vivaldi"));
        } else {
            assert!(joined(0).ends_with(".config/google-chrome"));
            assert!(joined(1).ends_with(".config/microsoft-edge"));
            assert!(joined(2).ends_with(".config/BraveSoftware/Brave-Browser"));
            assert!(joined(3).ends_with(".config/vivaldi"));
        }
    }

    /// S3：配置档发现口径 = 「含 Bookmarks 文件的子目录」（与 Windows
    /// 分支同构）；无 Bookmarks 的子目录与文件条目跳过。
    #[test]
    fn collect_profiles_only_picks_dirs_with_bookmarks_file() {
        let tmp = std::env::temp_dir().join(format!("ddrun-bm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        for prof in ["Default", "Profile 1", "System Profile"] {
            std::fs::create_dir_all(tmp.join(prof)).unwrap();
        }
        std::fs::write(tmp.join("Default/Bookmarks"), "{}").unwrap();
        std::fs::write(tmp.join("Profile 1/Bookmarks"), "{}").unwrap();
        std::fs::write(tmp.join("loose-file"), "x").unwrap();
        let mut out = Vec::new();
        collect_profiles(&tmp, "Chrome", &mut out);
        let _ = std::fs::remove_dir_all(&tmp);
        assert_eq!(out.len(), 2, "Default + Profile 1 含书签文件");
        assert!(
            out.iter().all(|(_, b)| *b == "Chrome"),
            "浏览器名恒为 Chrome"
        );
        // read_dir 位次平台相关（2026-10-31 CI 实证：macos APFS 与 linux
        // ext4 目录序不同），断言集合成员而非位次。
        assert!(
            out.iter().any(|(p, _)| p.ends_with("Default/Bookmarks")),
            "Default 配置档在列"
        );
    }
