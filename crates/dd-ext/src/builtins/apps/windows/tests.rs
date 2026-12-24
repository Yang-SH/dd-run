use super::*;
use dd_protocol::model::Sender;

/// 显示名的翻译项选择：系统 UI 语言优先（含中文「设置」这类本地化资源）、
/// 其余按资源顺序、空表回落 None（调用方直接走文件主干名）。
#[test]
fn pick_translation_prefers_ui_language_then_first() {
    let pairs = [(0x0409, 1200u16), (0x0804, 1200)];
    assert_eq!(
        crate::builtins::apps::pick_translation(&pairs, 0x0804),
        Some((0x0804, 1200)),
        "中文 UI 应选中文资源"
    );
    assert_eq!(
        crate::builtins::apps::pick_translation(&pairs, 0x040c),
        Some((0x0409, 1200)),
        "无匹配语言回落资源首条"
    );
    assert_eq!(
        crate::builtins::apps::pick_translation(&[], 0x0804),
        None,
        "空表不得瞎猜"
    );
}

/// N15：门控纯函数——无缓存必枚举；窗口内复用；窗口期满重枚举。
#[test]
fn reenumerate_gate_window() {
    let now = std::time::Instant::now();
    assert!(should_reenumerate(None, now), "无缓存必枚举");
    let fresh = now
        .checked_sub(std::time::Duration::from_secs(10))
        .expect("回退 10 s 可行");
    assert!(!should_reenumerate(Some(fresh), now), "窗口内复用快照");
    let stale = now
        .checked_sub(std::time::Duration::from_secs(31))
        .expect("回退 31 s 可行");
    assert!(should_reenumerate(Some(stale), now), "窗口期满重枚举");
}

/// 宿主强制检查：同代际窗口内复用；代际变化即绕过窗口（仍走签名检查）。
#[test]
fn force_generation_bypasses_window() {
    let now = std::time::Instant::now();
    let cached = AppCacheInner {
        apps: std::sync::Arc::new(Vec::new()),
        enumerated_at: now,
        start_menu_signature: 0,
        enumeration_failed: false,
        refresh_generation: 7,
    };
    assert!(cache_reusable(&cached, 7, now), "同代际窗口内复用");
    assert!(!cache_reusable(&cached, 8, now), "代际变化必须重新检查");
}

#[test]
fn n15_start_menu_signature_tracks_changes() {
    let root = std::env::temp_dir().join(format!(
        "dd-ext-n15-signature-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let shortcut = root.join("app.lnk");
    std::fs::write(&shortcut, b"a").unwrap();
    let first = start_menu_signature_for_roots(std::slice::from_ref(&root));
    std::fs::write(&shortcut, b"longer").unwrap();
    let second = start_menu_signature_for_roots(std::slice::from_ref(&root));
    assert_ne!(first, second);
    std::fs::remove_file(&shortcut).unwrap();
    let third = start_menu_signature_for_roots(std::slice::from_ref(&root));
    assert_ne!(second, third);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "Windows Shell 集成腿：验证 AppsFolder 变更通知"]
fn n15_apps_folder_notification_marks_dirty() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNF_IDLIST};

    ensure_apps_folder_watcher();
    assert!(
        APPS_FOLDER_WATCH_ACTIVE.load(Ordering::Acquire),
        "AppsFolder 监视器应成功注册"
    );
    APPS_FOLDER_DIRTY.store(false, Ordering::Release);
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        assert_eq!(
            SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, std::ptr::null_mut(), &mut pidl,),
            0
        );
        SHChangeNotify(
            SHCNE_UPDATEDIR as i32,
            SHCNF_IDLIST,
            pidl.cast_const().cast(),
            std::ptr::null(),
        );
        CoTaskMemFree(pidl.cast());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !APPS_FOLDER_DIRTY.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(APPS_FOLDER_DIRTY.load(Ordering::Acquire));
}

#[test]
#[ignore = "N15 真机性能腿：需 Windows 实机，目标 ≤50 ms"]
fn n15_enumeration_budget() {
    let cold_started = std::time::Instant::now();
    let cold_apps = app_list();
    let cold_elapsed = cold_started.elapsed();
    let mut samples = Vec::new();
    let mut app_count = cold_apps.len();
    for _ in 0..3 {
        {
            let cache = APP_CACHE.get().expect("app_list 应初始化缓存");
            let mut cached = cache.write().unwrap_or_else(|error| error.into_inner());
            cached.as_mut().expect("app_list 应填充缓存").enumerated_at =
                std::time::Instant::now() - REENUM_MIN_INTERVAL - std::time::Duration::from_secs(1);
        }
        let started = std::time::Instant::now();
        let apps = app_list();
        samples.push(started.elapsed());
        app_count = apps.len();
    }
    samples.sort();
    let median = samples[1];
    println!(
        "N15 enumeration: cold {} apps in {:.3} ms; gated {} apps in {:.3} ms (target ≤50 ms)",
        cold_apps.len(),
        cold_elapsed.as_secs_f64() * 1000.0,
        app_count,
        median.as_secs_f64() * 1000.0
    );
    assert!(
        median <= std::time::Duration::from_millis(50),
        "N15 重枚举超阈：{} apps / {:.3} ms",
        app_count,
        median.as_secs_f64() * 1000.0
    );
}

/// N2 夹具：最小 App（图标回落 glyph、AppsFolder 启动——单测不触 COM）。
fn fixture_app(title: &str) -> App {
    App {
        title: title.to_string(),
        subtitle: None,
        icon: Icon {
            kind: IconKind::Glyph,
            value: FALLBACK_GLYPH.to_string(),
        },
        launch: Launch::AppsFolder(format!("{title}!app")),
        steam: false,
    }
}

/// N2：用户屏蔽名单输出层过滤——① 片段包含匹配、大小写不敏感；
/// ② 空名单零过滤（回归锚）；③ **条目 id 保持全量枚举原始下标**
/// （过滤跳过条目不重排 id，`handle_invoke` 索引寻址不变）。
#[test]
fn n2_user_blocklist_filters_top_level_with_stable_ids() {
    let apps = vec![
        fixture_app("Visual Studio 2022"),
        fixture_app("Foo Uninstall Helper"),
        fixture_app("计算器"),
    ];
    // ① 命中过滤：小写片段命中大写标题
    let blocked = top_level_from(&apps, &["uninstall".to_string()]);
    assert_eq!(blocked.len(), 2);
    assert_eq!(blocked[0].title, "Visual Studio 2022");
    assert_eq!(blocked[1].title, "计算器");
    // ③ id = 全量枚举原始下标（计算器在 app_list 里是第 3 项 → apps.run.2）
    assert_eq!(blocked[1].id, "apps.run.2");
    // 中文片段命中
    let zh = top_level_from(&apps, &["计算".to_string()]);
    assert_eq!(zh.len(), 2);
    assert_eq!(zh[1].id, "apps.run.1");
    // ② 空名单零过滤
    assert_eq!(top_level_from(&apps, &[]).len(), 3);
}

/// Steam 游戏机器标签：`steam` 标记的 App 经 `top_level_from` 下发
/// `"steam"` 标签（「搜索 Steam 游戏」开关的过滤判据），普通应用不带
/// 任何标签（协议零改动，同 filesearch `"files"` 标签先例）。
#[test]
fn steam_game_items_carry_machine_tag() {
    let mut game = fixture_app("45号电车");
    game.steam = true;
    let apps = vec![fixture_app("计算器"), game];
    let items = top_level_from(&apps, &[]);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].tags, None, "普通应用不打标");
    assert_eq!(
        items[1].tags,
        Some(vec!["steam".to_string()]),
        "Steam 游戏下发 steam 机器标签"
    );
}

/// N2：屏蔽名单原文解析——逗号分隔、trim、空片段丢弃、大小写归一。
#[test]
fn n2_user_blocklist_parse_fragments() {
    set_configured_blocklist(Some(" 卸载 , Update Helper,,repair ".to_string()));
    assert_eq!(
        user_blocklist(),
        vec![
            "卸载".to_string(),
            "update helper".to_string(),
            "repair".to_string()
        ]
    );
    // 清除 → 零过滤
    set_configured_blocklist(None);
    assert!(user_blocklist().is_empty());
}

/// R-04：枚举失败（panic）路径落**负缓存**——失败后空列表随 `OnceLock`
/// 落定，第二次调用不再执行枚举体（二次聚合不重付全量枚举）。
#[test]
fn r04_apps_negative_cache() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static CACHE: OnceLock<Vec<App>> = OnceLock::new();

    let first_enum = || {
        CALLS.fetch_add(1, Ordering::SeqCst);
        panic!("注入的枚举失败");
    };
    let first = CACHE.get_or_init(|| negative_cached(first_enum));
    assert!(first.is_empty(), "失败路径应落空列表负缓存");

    let second_enum = || {
        CALLS.fetch_add(1, Ordering::SeqCst);
        panic!("注入的枚举失败");
    };
    let second = CACHE.get_or_init(|| negative_cached(second_enum));
    assert!(second.is_empty());
    assert_eq!(
        CALLS.load(Ordering::SeqCst),
        1,
        "枚举体只应执行一次（负缓存命中，不重付全量枚举）"
    );
}

#[test]
fn n15_negative_cache_status_forces_retry() {
    let (apps, failed) = negative_cached_with_status(|| panic!("注入的枚举失败"));
    assert!(apps.is_empty());
    assert!(failed);

    let (apps, failed) = negative_cached_with_status(Vec::new);
    assert!(apps.is_empty());
    assert!(!failed);
}

/// R-09 夹具专用：`IShellLinkW` vtbl 只到 SetPath（槽 20——IDL 序
/// GetPath=3, GetIDList=4, …, SetHotkey=18, GetHotkey=19, SetPath=20，
/// 与生产 `IShellLinkWVtbl` 注释的槽序一致）。
#[repr(C)]
struct IShellLinkSetPathVtbl {
    _iunknown: [*const core::ffi::c_void; 3],
    _slots_3_to_19: [*const core::ffi::c_void; 17],
    set_path: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
}

/// R-09 夹具专用：`IPersistFile` vtbl 只到 Save
///（IUnknown 3 + GetClassID=3 + IsDirty=4 + Load=5 + Save=6）。
#[repr(C)]
struct IPersistFileSaveVtbl {
    _iunknown: [*const core::ffi::c_void; 3],
    _get_class_id: *const core::ffi::c_void,
    _is_dirty: *const core::ffi::c_void,
    _load: *const core::ffi::c_void,
    save: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *const u16,
        i32, // BOOL fRemember
    ) -> HRESULT,
}

#[test]
fn windows_app_list_is_non_empty_and_unique() {
    // 真机/CI 的 Windows 环境必有 AppsFolder 应用与开始菜单；列表非空且标题唯一（小写不重复）
    let apps = app_list();
    assert!(!apps.is_empty(), "Windows 上应至少枚举到一个应用");
    let mut lower: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
    lower.sort();
    lower.dedup();
    assert_eq!(lower.len(), apps.len(), "应用标题不应重复");
    assert!(apps.len() <= MAX_APPS);
}

#[test]
fn appsfolder_enumeration_present() {
    // 主源守卫：AppsFolder 枚举链路必须产出应用本体（Launch::AppsFolder）。
    // 全为空说明 SHGetKnownFolderIDList/BindToHandler 链路坏了。
    let apps = app_list();
    assert!(
        apps.iter()
            .any(|a| matches!(a.launch, Launch::AppsFolder(_))),
        "AppsFolder 应至少枚举到一个应用本体"
    );
}

#[test]
fn top_level_ids_map_back_into_list() {
    let cmds = top_level_commands();
    assert!(!cmds.is_empty());
    // id 为 apps.run.<index>，index 必须能回查 app_list()
    let last = cmds.last().unwrap().id.clone();
    let idx: usize = last.strip_prefix("apps.run.").unwrap().parse().unwrap();
    assert!(app_list().get(idx).is_some());
}

#[test]
fn start_menu_roots_point_under_windows_dirs() {
    // 只验证目录构造（不触碰文件系统副作用）：两个根都应是 …\Start Menu
    // （不再强制 Programs 后缀——现枚举开始菜单根，Programs 是其子目录、
    // 由递归自然覆盖，以纳入「固定到开始」的根级 .lnk/.url，如 Flowframes）。
    let roots = start_menu_roots();
    assert_eq!(roots.len(), 2);
    for r in &roots {
        assert!(
            r.to_string_lossy().contains("Start Menu")
                && !r.to_string_lossy().ends_with("Programs"),
            "got {}",
            r.display()
        );
    }
}

/// 真机覆盖率守卫：绝大多数 app 应拿到 Path 真实图标（而非回落 apps 占位 glyph）。
///
/// 阈值取 90%：个别 app 因目标被卸载/路径失效等拿不到图标属正常；但整体
/// 大面积回落说明抽取链路（GetImage / SHGetFileInfoW / PNG 落盘）坏了。
#[test]
fn real_icon_covers_most_apps() {
    let apps = app_list();
    assert!(!apps.is_empty(), "Windows 上应至少枚举到一个应用");
    let path_n = apps
        .iter()
        .filter(|a| matches!(a.icon.kind, IconKind::Path))
        .count();
    let ratio = path_n as f64 / apps.len() as f64;
    assert!(
        ratio >= 0.9,
        "真实图标覆盖率过低：{path_n}/{} = {:.1}%（阈值 90%）",
        apps.len(),
        ratio * 100.0
    );
}

/// Path 图标必须指向**真实存在**的 PNG 文件（host 端 decode 依赖落盘文件，
/// 悬空路径会在 dd-gui 表现为"解码失败 → 占位 glyph"）。
#[test]
fn path_icons_point_to_existing_png_files() {
    for app in app_list().iter().take(20) {
        if app.icon.kind == IconKind::Path {
            let p = std::path::Path::new(&app.icon.value);
            assert!(
                p.is_file(),
                "Path 图标应已落盘：{}（app={}）",
                app.icon.value,
                app.title
            );
            let head = std::fs::read(p).unwrap();
            assert_eq!(
                &head[..8],
                &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
                "落盘文件应为 PNG：{}",
                app.icon.value
            );
        }
    }
}

#[test]
fn file_icon_png_succeeds_for_real_exe() {
    // 抽取一个真实 .exe（IShellItemImageFactory 全链路，含回退 SHGetFileInfoW）
    // 验证：①返回 Some(path)；②路径在 cache 目录里；③文件存在且为合法 PNG
    let exe =
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    let path = std::path::PathBuf::from(&exe);
    if !path.is_file() {
        eprintln!("[file_icon_png_succeeds_for_real_exe] skip: {exe:?} 不存在");
        return;
    }
    let out = unsafe { file_icon_png(&path) }.unwrap_or_else(|| panic!("抽 {exe:?} 图标应成功"));
    assert!(out.is_file(), "落盘 PNG 应存在：{}", out.display());
    let head = std::fs::read(&out).unwrap();
    assert!(head.len() > 8, "PNG 文件应非空：{}", out.display());
    assert_eq!(
        &head[..8],
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
    );
}

/// AppsFolder 应用不应携带「快捷方式」类副标题（应用本体，干净列表）。
#[test]
fn appsfolder_apps_have_no_shortcut_subtitle() {
    for app in app_list().iter() {
        if matches!(app.launch, Launch::AppsFolder(_)) {
            assert!(
                app.subtitle.is_none(),
                "AppsFolder 应用不应有副标题：{}（{:?}）",
                app.title,
                app.subtitle
            );
        }
    }
}

/// `.lnk` 兜底项守卫：副标题必须指向 `.exe` 目标（IShellLinkW 解析 +
/// 非应用链接过滤生效），图标取自目标 exe（无「快捷方式箭头」覆盖）。
#[test]
fn lnk_items_point_to_exe_targets() {
    for app in app_list().iter() {
        if matches!(app.launch, Launch::Lnk(_)) {
            let sub = app.subtitle.as_deref().unwrap_or("");
            assert!(
                sub.to_lowercase().ends_with(".exe"),
                "Lnk 项副标题应为目标 exe 路径：{}（{sub}）",
                app.title
            );
        }
    }
}

#[test]
fn steam_appid_parses_rungameid() {
    assert_eq!(
        steam_appid("steam://rungameid/2459000"),
        Some("2459000".to_string())
    );
    assert_eq!(
        steam_appid("steam://rungameid/588650?foo=1"),
        Some("588650".to_string())
    );
    assert_eq!(steam_appid("https://example.com"), None);
    assert_eq!(steam_appid("steam://store/app/123"), None);
    assert_eq!(steam_appid("steam://rungameid/"), None);
}

/// 目标 exe 黑名单：主流安装器附属命名全命中，正常应用名零误杀。
#[test]
fn junk_exe_blacklist_hits_and_passes() {
    // 命中：卸载器（Inno/NSIS/自定义）、更新器、安装器残留、崩溃/维护/辅助
    for p in [
        r"C:\app\unins000.exe",
        r"C:\app\uninst.exe",
        r"C:\app\Uninstall MyApp.exe",
        r"C:\app\myapp_uninst.exe",
        r"C:\app\un.exe",
        r"C:\app\update.exe",
        r"C:\app\updater.exe",
        r"C:\app\autoupdate.exe",
        r"C:\app\setup.exe",
        r"C:\app\Setup64.exe",
        r"C:\app\install.exe",
        r"C:\app\vcredist_x64.exe",
        r"C:\app\dotnetfx45.exe",
        r"C:\app\dxsetup.exe",
        r"C:\app\crashpad_handler.exe",
        r"C:\app\crashreporter.exe",
        r"C:\app\MaintenanceTool.exe",
        r"C:\app\helper.exe",
        r"C:\app\installernotes.exe", // install 前缀
    ] {
        assert!(is_junk_exe(Path::new(p)), "应为垃圾项（黑名单命中）：{p}");
    }
    // 反例：正常应用主程序（含近似名边界）不误杀
    for p in [
        r"C:\app\notepad.exe",
        r"C:\app\noteins000.exe", // 非 "unins" 前缀
        r"C:\app\undo.exe",       // "un" 仅精确匹配，不作前缀
        r"C:\app\7zFM.exe",
        r"C:\app\Code.exe",
        r"C:\app\steam.exe",
        r"C:\app\upnote.exe",       // 非 "update" 前缀
        r"C:\app\MyApp_update.exe", // _update 后缀不设规则（微信输入法教训）
    ] {
        assert!(!is_junk_exe(Path::new(p)), "不应误杀正常应用：{p}");
    }
}

/// 标题黑名单：英文/中文双语命中，正常应用名不误杀。
#[test]
fn junk_title_blacklist_bilingual() {
    for t in [
        "Uninstall 7-Zip",
        "uninstall notepad++",
        "卸载 微信",
        "微信 卸载程序",
        "Calculator Update",
        "更新程序",
        "Setup /x",
        "帮助文档",
        "Readme",
        "License Agreement",
        "Maintenance",
        "Crash Reporter",
    ] {
        assert!(is_junk_title(t), "标题应命中黑名单：{t}");
    }
    for t in ["7-Zip", "微信", "Notepad", "计算器", "Dead Cells", "Steam"] {
        assert!(!is_junk_title(t), "不应误杀正常应用：{t}");
    }
}

/// 开发工具 / SDK / 诊断类剔除（2026-09-19 真机反馈：`Application
/// Verifier` 等由 Windows SDK / 驱动包装进开始菜单，普通用户不会启动）。
#[test]
fn dev_tool_titles_are_filtered() {
    // 真机实测命中的 8 条（来源：System32 / SysWOW64 / Windows Kits）
    for t in [
        "Application Verifier (WOW)",
        "Application Verifier (X64)",
        "Windows App Cert Kit",
        "Debuggable Package Manager (1)",
        "Developer PowerShell for VS 2022",
        "Developer PowerShell for VS 2022 (1)",
        "AMD Bug Report Tool",
        "Windows Software Development Kit",
    ] {
        assert!(is_junk_title(t), "应剔除开发者工具：{t}");
    }
    // 零误杀：同期列表里的合法应用必须保留（含名字相近的 VS 全家桶）
    for t in [
        "Visual Studio 2022",
        "Visual Studio Code",
        "Visual Studio Installer",
        "PowerShell 7 (x64)",
        "Windows 工具",
        "Git Bash",
    ] {
        assert!(!is_junk_title(t), "不应误杀正常应用：{t}");
    }
}

/// 同 exe+参数 去重键：盘符/目录大小写差异归一；参数参与键
/// （同 exe 不同参数的快捷方式——如米哈游启动器按游戏分发——不算重复）。
#[test]
fn exe_dedup_key_case_insensitive_with_args() {
    assert_eq!(
        exe_dedup_key(Path::new(r"C:\Apps\Notepad++.exe"), ""),
        exe_dedup_key(Path::new(r"c:\apps\NOTEPAD++.exe"), "")
    );
    assert_ne!(
        exe_dedup_key(Path::new(r"C:\Apps\a.exe"), ""),
        exe_dedup_key(Path::new(r"C:\Apps\b.exe"), "")
    );
    // 同 exe、不同参数 → 不同键
    assert_ne!(
        exe_dedup_key(Path::new(r"G:\l\launcher.exe"), "game:a"),
        exe_dedup_key(Path::new(r"G:\l\launcher.exe"), "game:b")
    );
}

/// AppsFolder 标题过滤：真 UWP（parsing 含 `!`）豁免，伪应用套黑名单。
#[test]
fn appsfolder_title_filter_uwp_exempt() {
    // 真 UWP：parsing name 含 `!`（PackageFamily!AppId），标题含黑名单词也放行
    assert!(appsfolder_title_allowed(
        "Microsoft.GetHelp_8wekyb3d8bbwe!App",
        "获取帮助"
    ));
    assert!(appsfolder_title_allowed("X.Y_z!App", "帮助"));
    // 快捷方式注册伪应用（parsing = 显示名）：标题黑名单生效
    assert!(!appsfolder_title_allowed("卸载百度网盘", "卸载百度网盘"));
    assert!(!appsfolder_title_allowed("Uninstall Foo", "Uninstall Foo"));
    // 伪应用但标题干净：放行
    assert!(appsfolder_title_allowed("记事本", "记事本"));
}

/// `.url` 协议白名单：Steam 运行协议 + Epic + http(s) 放行，
/// 其余自定义协议（安装器推广/PWA 链接）不收录。
#[test]
fn url_protocol_whitelist() {
    for u in [
        "steam://rungameid/2459000",
        "steam://run/588650",
        "steam://open/588650",
        "com.epicgames.launcher://apps/Cataclismo?action=launch",
        "http://example.com",
        "https://example.com/path?q=1",
        "STEAM://RUNGAMEID/123", // 大小写不敏感
    ] {
        assert!(url_protocol_allowed(u), "应放行：{u}");
    }
    for u in [
        "steam://store/app/123", // Steam 商店页非运行协议
        "steam://invalid",
        "discord://",
        "skype:",
        "ftp://example.com",
        "com.otherprotocol://x",
    ] {
        assert!(!url_protocol_allowed(u), "应拦截：{u}");
    }
}

/// 真机集成守卫：`.lnk` 兜底项全部通过垃圾过滤（黑名单/去重后
/// 不应有卸载器/更新器类条目漏网）。
#[test]
fn lnk_items_pass_junk_filters() {
    for app in app_list().iter() {
        if let Launch::Lnk(_) = app.launch {
            let target = Path::new(app.subtitle.as_deref().unwrap_or(""));
            assert!(
                !is_junk_exe(target),
                "Lnk 项目标不应为安装附属工具：{}（{}）",
                app.title,
                app.subtitle.as_deref().unwrap_or("")
            );
            assert!(
                !is_junk_title(&app.title),
                "Lnk 项标题不应命中黑名单：{}",
                app.title
            );
        }
    }
}

#[test]
fn steam_library_paths_parses_vdf() {
    // 构造临时 Steam 目录 + steamapps/libraryfolders.vdf，验证 vdf 解析。
    // vdf 真实格式用 `\\` 转义反斜杠（源字面量 `\\\\` = 文件内双反斜杠）。
    let tmp = std::env::temp_dir().join(format!("ddrun_steam_t_{}", std::process::id()));
    let steamapps = tmp.join("steamapps");
    std::fs::create_dir_all(&steamapps).ok();
    let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"g:\\\\program files (x86)\\\\steam\"\n\t}\n}\n";
    std::fs::write(steamapps.join("libraryfolders.vdf"), vdf).ok();
    let libs = steam_library_paths(&tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    let has_default = libs.iter().any(|p| p.ends_with("steamapps"));
    let has_vdf_lib = libs.iter().any(|p| {
        let s = p.to_string_lossy().replace('\\', "/");
        s.contains("g:/program files (x86)/steam/steamapps")
    });
    assert!(has_default, "应含默认库 steamapps：{:?}", libs);
    assert!(has_vdf_lib, "应解析出 vdf 中的库路径：{:?}", libs);
}

/// P8 回归锚：`DDRUN_STEAM_ROOT` 显式覆盖进入枚举清单（便携/测试钩子，
/// 与 `DDRUN_EVERYTHING_DIR` 命名一致）；盘符硬编码已删除——全文件
/// 仅剩 `exe_dedup_key` 任意字符串夹具两行（生产代码零盘符字面量）。
/// 经可注入主体测试，避免进程级 env 修改与并行测试竞态。
#[test]
fn steam_install_dirs_env_override_injected() {
    // 夹具：临时目录 + steamapps 子目录（过 retain 过滤）
    let tmp = std::env::temp_dir().join(format!("ddrun_steam_root_{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("steamapps")).unwrap();
    let dirs = steam_install_dirs_with(Some(tmp.to_str().unwrap()));
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(
        dirs.iter().any(|d| d == &tmp),
        "显式覆盖目录应进入候选清单，实得 {dirs:?}"
    );
}

/// 真机集成守卫：三问题修复的端到端验证。
///
/// **机器相关（R-09）：默认 `#[ignore]`**——断言本机安装 Flowframes
/// / Dead Cells、且未安装 Cataclismo，任何其他机器/CI 必失败。
/// 如需真机复验：`cargo test -p dd-ext -- --ignored machine_`。
/// 夹具化的等价验证见 [`r09_apps_enum_from_fixture`]。
#[test]
#[ignore = "机器相关：依赖本机安装 Flowframes / Dead Cells、未装 Cataclismo"]
fn machine_steam_installed_shown_uninstalled_filtered_root_lnk_shown() {
    let apps = app_list();
    let titles: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
    assert!(
        titles.iter().any(|t| t.contains("flowframes")),
        "Flowframes 应被枚举（开始菜单根级 .lnk）：{:?}",
        titles
    );
    assert!(
        titles.iter().any(|t| t.contains("dead cells")),
        "Dead Cells 应保留（已安装 Steam 游戏）：{:?}",
        titles
    );
    assert!(
        !titles.iter().any(|t| t.contains("cataclismo")),
        "Cataclismo 应被过滤（未安装 Steam 游戏）：{:?}",
        titles
    );
}

/// R-09：合成夹具枚举——临时目录注入**根级**与**子目录** `.lnk`
///（COM IShellLink 现生成，目标 `System32\notepad.exe`）→ 枚举结果
/// 含两个夹具项（根级收录 = Flowframes 回归；递归覆盖；目标 exe
/// 过滤与去重链路走真实代码）。不依赖本机安装状态。
#[test]
fn r09_apps_enum_from_fixture() {
    // 目标 exe：Win10/11 均存在于 System32（.lnk 过滤要求目标存在）。
    // 两个夹具指向**不同** exe——同 exe+参数去重是生产语义，相同目标
    // 会被第二个去重丢弃（该项行为由既有去重单测覆盖）。
    let system32 = std::env::var_os("SystemRoot")
        .map(|r| std::path::PathBuf::from(r).join("System32"))
        .unwrap_or_default();
    let notepad = system32.join("notepad.exe");
    let cmd = system32.join("cmd.exe");
    assert!(notepad.is_file(), "夹具前提：System32\\notepad.exe 存在");
    assert!(cmd.is_file(), "夹具前提：System32\\cmd.exe 存在");

    let root = std::env::temp_dir().join(format!(
        "dd-ext-apps-r09-{}-{}",
        std::process::id(),
        std::time::Instant::now().elapsed().as_nanos()
    ));
    let sub = root.join("Programs").join("fixture-sub");
    std::fs::create_dir_all(&sub).unwrap();
    let root_lnk = root.join("ddrun-r09-root-fixture.lnk");
    let sub_lnk = sub.join("ddrun-r09-sub-fixture.lnk");
    assert!(
        create_lnk_fixture(&root_lnk, &notepad),
        "生成根级 .lnk 夹具"
    );
    assert!(create_lnk_fixture(&sub_lnk, &cmd), "生成子目录 .lnk 夹具");

    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_exe = HashSet::new();
    collect_lnk_fallback_from_root(root.clone(), &mut apps, &mut seen, &mut seen_exe);
    let _ = std::fs::remove_dir_all(&root);

    let titles: Vec<String> = apps.iter().map(|a| a.title.to_lowercase()).collect();
    assert!(
        titles.iter().any(|t| t.contains("ddrun-r09-root-fixture")),
        "根级 .lnk 夹具应被枚举（Flowframes 回归）：{:?}",
        titles
    );
    assert!(
        titles.iter().any(|t| t.contains("ddrun-r09-sub-fixture")),
        "子目录 .lnk 夹具应被递归枚举：{:?}",
        titles
    );
}

/// R-09 夹具助手：经 COM `IShellLinkW::SetPath` + `IPersistFile::Save`
/// 生成真实 `.lnk`（与生产 `lnk_target` 同一解析链路可读回）。
fn create_lnk_fixture(path: &std::path::Path, target: &std::path::Path) -> bool {
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut link: *mut core::ffi::c_void = std::ptr::null_mut();
        if CoCreateInstance(
            &CLSID_SHELL_LINK,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINKW,
            &mut link,
        ) != 0
            || link.is_null()
        {
            return false;
        }
        // IShellLinkW 槽 3 = SetPath(pszFile)
        let vt = *(link as *const *const IShellLinkSetPathVtbl);
        let target_wide: Vec<u16> = target
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        if ((*vt).set_path)(link, target_wide.as_ptr()) != 0 {
            com_release(link);
            return false;
        }
        let Some(persist) = com_qi(link, &IID_IPERSIST_FILE) else {
            com_release(link);
            return false;
        };
        // IPersistFile 槽 5 = Save(pszFileName, fRemember)
        let pvt = *(persist as *const *const IPersistFileSaveVtbl);
        let path_wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = ((*pvt).save)(persist, path_wide.as_ptr(), 1) == 0;
        com_release(persist);
        com_release(link);
        ok
    }
}

#[test]
fn invoke_unknown_index_toasts() {
    let p = InvokeParams {
        id: "apps.run.999999".into(),
        sender: Sender::TopLevel,
        context: None,
    };
    let (result, _) = handle_invoke(&p);
    assert!(matches!(result, CommandResult::ShowToast { .. }));
}

#[test]
fn url_target_parses_ascii_and_utf16() {
    // 真实场景：Steam 自动生成的 .url 是 ANSI/UTF-8；少数工具写为 UTF-16 + BOM。
    let dir = std::env::temp_dir().join(format!("dd-ext-apps-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    // ANSI/UTF-8：Steam 风格
    let ascii = dir.join("45号电车.url");
    std::fs::write(
        &ascii,
        "[{000214A0-0000-0000-C000-000000000046}]\n\
             Prop3=19,0\n\
             [InternetShortcut]\n\
             URL=steam://rungameid/3711590\n\
             IconIndex=0\n",
    )
    .unwrap();
    assert_eq!(
        url_target(&ascii).as_deref(),
        Some("steam://rungameid/3711590")
    );

    // UTF-16 LE + BOM
    let utf16: Vec<u16> = {
        let mut s = vec![0xFEFF]; // BOM
        for cu in "[InternetShortcut]\nURL=https://example.com/\n".encode_utf16() {
            s.push(cu);
        }
        s
    };
    let bytes: Vec<u8> = utf16.iter().flat_map(|c| c.to_le_bytes()).collect();
    let u16p = dir.join("example.url");
    std::fs::write(&u16p, &bytes).unwrap();
    assert_eq!(url_target(&u16p).as_deref(), Some("https://example.com/"));

    // 不存在的文件 → None
    assert!(url_target(&dir.join("missing.url")).is_none());

    // URL= 缺失 → None
    let nokey = dir.join("nokey.url");
    std::fs::write(&nokey, "[InternetShortcut]\nIconIndex=0\n").unwrap();
    assert!(url_target(&nokey).is_none());

    std::fs::remove_dir_all(&dir).ok();
}

/// R-11：超过 64 KiB 的 `.url` 被拒（即便内容含合法 `URL=` 行）——
/// S-04 同类口径，恶意超大文件不再整读。
#[test]
fn r11_url_over_limit_rejected() {
    let dir = std::env::temp_dir().join(format!("dd-ext-r11-big-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.url");
    let mut body = String::from("[InternetShortcut]\nURL=https://example.com/\n");
    body.push_str(&"x".repeat(70 * 1024));
    std::fs::write(&big, &body).unwrap();
    assert!(body.len() as u64 > URL_MAX_BYTES);
    assert!(url_target(&big).is_none(), "超限 .url 应返回 None");
    assert!(url_icon_file(&big).is_none(), "超限 .url 抽图标同样应拒绝");
    std::fs::remove_dir_all(&dir).ok();
}

/// R-11：正常小文件解析不受限幅影响（`URL=` 照常取出）。
#[test]
fn r11_url_normal_parsed() {
    let dir = std::env::temp_dir().join(format!("dd-ext-r11-ok-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("normal.url");
    std::fs::write(&p, "[InternetShortcut]\nURL=steam://rungameid/3711590\n").unwrap();
    assert_eq!(url_target(&p).as_deref(), Some("steam://rungameid/3711590"));
    std::fs::remove_dir_all(&dir).ok();
}

/// R-11：目录 / 非普通文件 → `None`（metadata 的 `is_file` 判定）。
#[test]
fn r11_url_directory_rejected() {
    let dir = std::env::temp_dir().join(format!("dd-ext-r11-dir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // 直接把目录当 .url 路径传入
    assert!(url_target(&dir).is_none(), "目录应返回 None");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn file_stem_strips_url_extension() {
    let dir = std::env::temp_dir().join(format!("dd-ext-stem-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("45号电车.url");
    assert_eq!(file_stem(&p).as_deref(), Some("45号电车"));
    std::fs::remove_dir_all(&dir).ok();
}
