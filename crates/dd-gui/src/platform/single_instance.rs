//! R-26 单实例互斥（自 main.rs 迁出，逻辑逐字未改；Windows 命名互斥体 + 委托唤出，Unix socket + 过期回收）。

/// R-26：单实例互斥（启动早期调用——O4 init 之后、eframe 创建之前）。
///
/// 双开的实际危害（方案 §3 R-26）：① 第二实例热键注册失败 → R-15「可能被
/// 其他程序占用」toast，**误导排障方向**（真凶是自己）；② 托盘双图标；
/// ③ config.json 并发写丢设置——R-02 原子写只保证文件不损坏，不解决
/// last-writer-wins。
///
/// **互斥体命名**：`Local\dd-run-single-instance`——`Local\` 前缀 = 本登录
/// 会话命名空间，不同终端会话（不同用户）各自独立，与面板 per-user 数据
/// 目录（`%APPDATA%\dd-run`）口径一致。
///
/// **句柄生命周期**：取得句柄后**有意不 CloseHandle**——命名互斥体随进程
/// 退出由内核释放，「句柄存活 = 实例存活」正是单实例语义；提前关闭会让
/// 后续双开误判「无实例运行」。第二实例命中 `ERROR_ALREADY_EXISTS` 后**优先
/// 委托唤出**：`FindWindowW("dd-run-tray")` 拿到运行中实例的托盘窗口，投一条
/// `WM_LBUTTONUP` 回调消息（= 用户左键点托盘 → 切换面板），随即
/// `process::exit(0)`——双击图标就能看到面板，且不残留进程。只有托盘降级
/// （没有隐藏窗口）时才回落到 `MessageBoxW` 提示框。句柄同样随进程释放。
/// 开机自启（HKCU Run 键执行 dd-run.exe）复启时命中的就是同一条第二实例路径。
///
/// 提示语中英并列（此阶段 GUI 语言尚未解析、i18n 未装配）；创建失败（极少）
/// 降级为不互斥照常启动——互斥是防误排障的护栏，不应成为启动失败的新单点。
#[cfg(windows)]
pub fn enforce_single_instance() {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MessageBoxW, PostMessageW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND,
        WM_LBUTTONUP,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let name = to_wide("Local\\dd-run-single-instance");
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        log::warn!("[dd-gui] 单实例互斥体创建失败，降级为不互斥启动（照常运行）");
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // 2026-12-15：第二实例不再弹模态框。以前是 MessageBoxW（阻塞到用户点确定）
        // → 自动化/双击场景里既看不到反馈（面板在托盘里）、又白留一个进程。
        // 现在改成「委托唤出」：把托盘左键那条消息投给运行中实例的托盘窗口，
        // 等价于用户点了一下托盘图标（切换面板），随即退出。
        let class = to_wide(crate::tray::TRAY_CLASS);
        let tray = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
        if !tray.is_null() {
            let posted = unsafe {
                PostMessageW(
                    tray,
                    crate::tray::TRAY_MSG,
                    1, // 图标 id（托盘 wndproc 不校验）
                    WM_LBUTTONUP as isize,
                )
            };
            log::info!(
                "[dd-gui] 已有实例在运行（单实例互斥命中）→ 委托唤出面板（PostMessage={posted}），本进程退出"
            );
            std::process::exit(0);
        }
        // 托盘降级（没有隐藏窗口可投递）才回落到提示框，且不再无限期滞留：
        // 用户确认即退。
        log::warn!("[dd-gui] 已有 dd-run 实例在运行（单实例互斥命中），弹窗提示后退出");
        let text = to_wide(
            "dd-run 已在运行（请用托盘图标或热键唤起面板），无需重复启动。\n\
             dd-run is already running (use the tray icon or the hotkey) — no need to start it again.",
        );
        let caption = to_wide("dd-run");
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
            );
        }
        std::process::exit(0);
    }
    // 首实例：持句柄至进程退出（不 CloseHandle，见函数文档），互斥体保持占用。
}

#[cfg(any(unix, test))]
fn same_file_identity(left: Option<(u64, u64)>, right: Option<(u64, u64)>) -> bool {
    matches!((left, right), (Some(a), Some(b)) if a == b)
}

#[cfg(any(unix, test))]
fn runtime_dir_is_private(metadata: Option<(bool, u32, u32)>, euid: u32) -> bool {
    matches!(metadata, Some((true, uid, 0o700)) if uid == euid)
}

#[cfg(any(unix, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SocketCleanup {
    Active,
    Stale,
    Foreign,
    NotSocket,
    Inconclusive,
    Missing,
}

#[cfg(any(unix, test))]
fn classify_socket_candidate(
    metadata: Option<(bool, u32)>,
    connect: Result<(), std::io::ErrorKind>,
    euid: u32,
) -> SocketCleanup {
    match connect {
        Ok(()) => SocketCleanup::Active,
        Err(std::io::ErrorKind::NotFound) => SocketCleanup::Missing,
        Err(error) => match metadata {
            Some((false, _)) => SocketCleanup::NotSocket,
            Some((true, uid)) if uid != euid => SocketCleanup::Foreign,
            Some((true, _)) if error == std::io::ErrorKind::ConnectionRefused => {
                SocketCleanup::Stale
            }
            _ => SocketCleanup::Inconclusive,
        },
    }
}

/// 非 Windows 单实例互斥（O6 批次三，2026-10-11；P1-15 加固）。
///
/// **路径**：优先当前用户 0700 的 `$XDG_RUNTIME_DIR/dd-run.sock`，否则
/// `$TMPDIR/dd-run-{euid}/dd-run.sock`。先 `bind`，只有 `AddrInUse` 才在跨进程
/// 限时 `flock` 保护下复查；候选先原子 rename 到私有隔离路径，再按同一 inode
/// 复查类型、属主与 `ConnectionRefused`，确认后才 unlink。普通文件、symlink、
/// 他人 socket 或证据不足的路径不被删除。
///
/// listener 有意泄漏至进程退出；清理锁文件保留，`flock` 随进程退出自动释放。
#[cfg(unix)]
#[derive(Debug)]
enum UnixAcquireError {
    AlreadyRunning,
    UnsafePath(String),
    Io(std::io::Error),
}

#[cfg(unix)]
unsafe extern "C" {
    fn geteuid() -> u32;
    fn flock(fd: i32, operation: i32) -> i32;
}

#[cfg(unix)]
fn lock_socket_cleanup(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    #[cfg(target_os = "linux")]
    const O_NOFOLLOW: i32 = 0o400000;
    #[cfg(target_os = "macos")]
    const O_NOFOLLOW: i32 = 0o400;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    const O_NOFOLLOW: i32 = 0;

    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock");
    let lock_path = std::path::PathBuf::from(lock_name);
    let euid = unsafe { geteuid() };
    if let Ok(metadata) = std::fs::symlink_metadata(&lock_path) {
        if !metadata.file_type().is_file() || metadata.uid() != euid || metadata.mode() & 0o077 != 0
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "清理锁文件不是当前用户的私有普通文件",
            ));
        }
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW)
        .open(lock_path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.uid() != euid || metadata.mode() & 0o077 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "清理锁文件属主或权限不安全",
        ));
    }

    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
            return Ok(file);
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::WouldBlock || std::time::Instant::now() >= deadline {
            return Err(error);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(unix)]
fn unix_runtime_dir() -> std::io::Result<std::path::PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    let euid = unsafe { geteuid() };
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            let path = std::path::PathBuf::from(dir);
            let metadata = std::fs::symlink_metadata(&path)
                .ok()
                .map(|m| (m.file_type().is_dir(), m.uid(), m.mode() & 0o777));
            if runtime_dir_is_private(metadata, euid) {
                return Ok(path);
            }
        }
    }

    let path = std::env::temp_dir().join(format!("dd-run-{euid}"));
    match std::fs::DirBuilder::new().mode(0o700).create(&path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let metadata = std::fs::symlink_metadata(&path)?;
    if !runtime_dir_is_private(
        Some((
            metadata.file_type().is_dir(),
            metadata.uid(),
            metadata.mode() & 0o777,
        )),
        euid,
    ) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "运行时目录不是当前用户的 0700 目录",
        ));
    }
    Ok(path)
}

#[cfg(any(unix, test))]
fn socket_bind_error_is_in_use(kind: std::io::ErrorKind) -> bool {
    matches!(
        kind,
        std::io::ErrorKind::AddrInUse | std::io::ErrorKind::AlreadyExists
    )
}

#[cfg(unix)]
fn bind_and_keep_alive(path: &std::path::Path) -> Result<(), UnixAcquireError> {
    let listener = std::os::unix::net::UnixListener::bind(path).map_err(|e| {
        // macOS 在并发 bind 竞态下可能返回 EEXIST，语义等同 EADDRINUSE。
        if socket_bind_error_is_in_use(e.kind()) {
            UnixAcquireError::AlreadyRunning
        } else {
            UnixAcquireError::Io(e)
        }
    })?;
    listener
        .set_nonblocking(true)
        .map_err(UnixAcquireError::Io)?;
    std::thread::Builder::new()
        .name("dd-run-single-instance".into())
        .spawn(move || loop {
            match listener.accept() {
                Ok((stream, _)) => drop(stream),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(_) => return,
            }
        })
        .map_err(UnixAcquireError::Io)?;
    Ok(())
}

#[cfg(unix)]
fn rename_socket_noreplace(
    old_path: &std::path::Path,
    new_path: &std::path::Path,
) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let old = CString::new(old_path.as_os_str().as_bytes())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let new = CString::new(new_path.as_os_str().as_bytes())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    #[cfg(target_os = "linux")]
    unsafe extern "C" {
        fn renameat2(oldfd: i32, old: *const i8, new: *const i8, flags: u32) -> i32;
    }
    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        fn renamex_np(old: *const i8, new: *const i8, flags: u32) -> i32;
    }

    #[cfg(target_os = "linux")]
    let result = unsafe {
        renameat2(
            -100,
            old.as_ptr(),
            new.as_ptr(),
            1, // RENAME_NOREPLACE
        )
    };
    #[cfg(target_os = "macos")]
    let result = unsafe {
        renamex_np(old.as_ptr(), new.as_ptr(), 4) // RENAME_EXCL
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (old, new);
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "当前 Unix 平台不支持不可覆盖重命名",
        ));
    }
    if result == 0 {
        Ok(())
    } else {
        let error = std::io::Error::last_os_error();
        if matches!(
            error.kind(),
            std::io::ErrorKind::InvalidInput | std::io::ErrorKind::Unsupported
        ) {
            // 某些 runner 文件系统不支持 RENAME_NOREPLACE；硬链保留 create-new 语义。
            std::fs::hard_link(old_path, new_path)?;
            if let Err(error) = std::fs::remove_file(old_path) {
                let _ = std::fs::remove_file(new_path);
                return Err(error);
            }
            Ok(())
        } else {
            Err(error)
        }
    }
}

#[cfg(unix)]
fn path_file_identity(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path)
        .ok()
        .map(|m| (m.dev(), m.ino()))
}

#[cfg(unix)]
fn socket_candidate_metadata(path: &std::path::Path) -> Option<(bool, u32, u64, u64)> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    std::fs::symlink_metadata(path)
        .ok()
        .map(|m| (m.file_type().is_socket(), m.uid(), m.dev(), m.ino()))
}

#[cfg(unix)]
fn quarantine_socket_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    path.parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(format!(
            ".ds-{:x}-{:08x}-{id}",
            std::process::id(),
            nanos as u32
        ))
}

#[cfg(unix)]
fn restore_quarantined_socket(
    quarantine: &std::path::Path,
    path: &std::path::Path,
) -> Result<(), UnixAcquireError> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            rename_socket_noreplace(quarantine, path).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    UnixAcquireError::UnsafePath(format!(
                        "清理期间原路径被占用，隔离文件保留在 {}",
                        quarantine.display()
                    ))
                } else {
                    UnixAcquireError::Io(e)
                }
            })
        }
        Ok(_) => Err(UnixAcquireError::UnsafePath(format!(
            "清理期间原路径被占用，隔离文件保留在 {}",
            quarantine.display()
        ))),
        Err(e) => Err(UnixAcquireError::Io(e)),
    }
}

#[cfg(unix)]
fn reclaim_stale_socket(path: &std::path::Path) -> Result<(), UnixAcquireError> {
    use std::os::unix::net::UnixStream;

    let Some(original_identity) = path_file_identity(path) else {
        return Err(UnixAcquireError::UnsafePath(
            "隔离前无法读取原路径 inode".to_string(),
        ));
    };
    let mut quarantine = None;
    for _ in 0..16 {
        let candidate = quarantine_socket_path(path);
        match rename_socket_noreplace(path, &candidate) {
            Ok(()) => {
                quarantine = Some(candidate);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return bind_and_keep_alive(path),
            Err(e) => return Err(UnixAcquireError::Io(e)),
        }
    }
    let quarantine = quarantine.ok_or_else(|| {
        UnixAcquireError::UnsafePath("无法分配不可覆盖的 socket 隔离路径".to_string())
    })?;
    if !same_file_identity(Some(original_identity), path_file_identity(&quarantine)) {
        restore_quarantined_socket(&quarantine, path)?;
        return Err(UnixAcquireError::UnsafePath(
            "隔离前后 dev+inode 不一致".to_string(),
        ));
    }

    let euid = unsafe { geteuid() };
    let connect = UnixStream::connect(&quarantine)
        .map(|_| ())
        .map_err(|e| e.kind());
    let metadata = socket_candidate_metadata(&quarantine);
    let decision = classify_socket_candidate(
        metadata.map(|(is_socket, uid, _, _)| (is_socket, uid)),
        connect,
        euid,
    );
    match decision {
        SocketCleanup::Active | SocketCleanup::Foreign => {
            restore_quarantined_socket(&quarantine, path)?;
            Err(UnixAcquireError::AlreadyRunning)
        }
        SocketCleanup::Stale => {
            let identity = path_file_identity(&quarantine);
            let connect = UnixStream::connect(&quarantine)
                .map(|_| ())
                .map_err(|e| e.kind());
            let metadata = socket_candidate_metadata(&quarantine);
            let rechecked = classify_socket_candidate(
                metadata.map(|(is_socket, uid, _, _)| (is_socket, uid)),
                connect,
                euid,
            );
            if !same_file_identity(Some(original_identity), identity)
                || rechecked != SocketCleanup::Stale
            {
                restore_quarantined_socket(&quarantine, path)?;
                return Err(UnixAcquireError::UnsafePath(
                    "删除前 inode 或存活状态复查失败".to_string(),
                ));
            }
            match std::fs::remove_file(&quarantine) {
                Ok(()) => bind_and_keep_alive(path),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => bind_and_keep_alive(path),
                Err(e) => Err(UnixAcquireError::Io(e)),
            }
        }
        _ => {
            restore_quarantined_socket(&quarantine, path)?;
            Err(UnixAcquireError::UnsafePath(
                "隔离后复查确认不是可清理的当前用户死 socket".to_string(),
            ))
        }
    }
}

#[cfg(unix)]
fn reclaim_and_bind(path: &std::path::Path) -> Result<(), UnixAcquireError> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::os::unix::net::UnixStream;

    let _cleanup_lock = lock_socket_cleanup(path).map_err(|e| {
        UnixAcquireError::UnsafePath(format!("清理锁不可用，拒绝降级为多实例：{e}"))
    })?;
    let connect = UnixStream::connect(path).map(|_| ()).map_err(|e| e.kind());
    let metadata = std::fs::symlink_metadata(path)
        .ok()
        .map(|m| (m.file_type().is_socket(), m.uid()));
    let euid = unsafe { geteuid() };
    match classify_socket_candidate(metadata, connect, euid) {
        SocketCleanup::Active | SocketCleanup::Foreign => Err(UnixAcquireError::AlreadyRunning),
        SocketCleanup::Stale => reclaim_stale_socket(path),
        SocketCleanup::Missing => bind_and_keep_alive(path),
        SocketCleanup::NotSocket => Err(UnixAcquireError::UnsafePath(
            "单实例路径已存在但不是 socket，拒绝删除".to_string(),
        )),
        SocketCleanup::Inconclusive => Err(UnixAcquireError::UnsafePath(
            "无法确认单实例路径所有权与存活状态，拒绝删除".to_string(),
        )),
    }
}

#[cfg(unix)]
fn acquire_unix_socket(path: &std::path::Path) -> Result<(), UnixAcquireError> {
    match bind_and_keep_alive(path) {
        Ok(()) => Ok(()),
        Err(UnixAcquireError::AlreadyRunning) => reclaim_and_bind(path),
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
pub fn enforce_single_instance() {
    const ALREADY_RUNNING: &str = "dd-run 已在运行（请用托盘图标或热键唤起面板），无需重复启动。\n\
         dd-run is already running (use the tray icon or the hotkey) — no need to start it again.";

    let path = match unix_runtime_dir() {
        Ok(dir) => dir.join("dd-run.sock"),
        Err(e) => {
            log::warn!("[dd-gui] 单实例运行时目录不安全（{e}），停止启动");
            eprintln!("dd-run 单实例运行时目录不安全：{e}；已停止启动。");
            std::process::exit(1);
        }
    };

    match acquire_unix_socket(&path) {
        Ok(()) => {}
        Err(UnixAcquireError::AlreadyRunning) => {
            log::warn!("[dd-gui] 已有 dd-run 实例在运行，提示后退出");
            eprintln!("{ALREADY_RUNNING}");
            std::process::exit(0);
        }
        Err(UnixAcquireError::UnsafePath(reason)) => {
            log::warn!("[dd-gui] 单实例路径不安全：{reason}，停止启动");
            eprintln!("dd-run 单实例路径不安全：{reason}；已停止启动。");
            std::process::exit(1);
        }
        Err(UnixAcquireError::Io(e)) => {
            log::warn!("[dd-gui] 单实例 socket 失败（{e}），降级为不互斥启动（照常运行）");
        }
    }
}

/// 非 Windows 且非 Unix 的其余目标占位（与 hotkey/tray 的跨平台占位同口径）。
#[cfg(not(any(windows, unix)))]
pub fn enforce_single_instance() {}

#[cfg(test)]
mod tests;
