#[cfg(unix)]
use super::{
    acquire_unix_socket, quarantine_socket_path, rename_socket_noreplace, UnixAcquireError,
};
use super::{
    classify_socket_candidate, runtime_dir_is_private, same_file_identity,
    socket_bind_error_is_in_use, SocketCleanup,
};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(unix)]
use std::sync::{mpsc, Arc, Barrier};

#[test]
fn p1_15_file_identity_requires_same_device_and_inode() {
    assert!(same_file_identity(Some((1, 2)), Some((1, 2))));
    assert!(!same_file_identity(Some((1, 2)), Some((1, 3))));
    assert!(!same_file_identity(Some((1, 2)), Some((2, 2))));
    assert!(!same_file_identity(None, Some((1, 2))));
}

#[test]
fn p1_15_socket_bind_error_classification_covers_macos_already_exists() {
    use std::io::ErrorKind;

    assert!(socket_bind_error_is_in_use(ErrorKind::AddrInUse));
    assert!(socket_bind_error_is_in_use(ErrorKind::AlreadyExists));
    assert!(!socket_bind_error_is_in_use(ErrorKind::PermissionDenied));
}

#[test]
fn p1_15_runtime_directory_must_be_private_and_owned() {
    assert!(runtime_dir_is_private(Some((true, 7, 0o700)), 7));
    assert!(!runtime_dir_is_private(Some((true, 7, 0o755)), 7));
    assert!(!runtime_dir_is_private(Some((true, 8, 0o700)), 7));
    assert!(!runtime_dir_is_private(Some((false, 7, 0o700)), 7));
    assert!(!runtime_dir_is_private(None, 7));
}

#[test]
fn p1_15_socket_cleanup_classifier_never_reclaims_unsafe_paths() {
    use std::io::ErrorKind;

    assert_eq!(
        classify_socket_candidate(Some((true, 7)), Ok(()), 7),
        SocketCleanup::Active
    );
    assert_eq!(
        classify_socket_candidate(Some((true, 7)), Err(ErrorKind::ConnectionRefused), 7),
        SocketCleanup::Stale
    );
    assert_eq!(
        classify_socket_candidate(Some((true, 8)), Err(ErrorKind::ConnectionRefused), 7),
        SocketCleanup::Foreign
    );
    assert_eq!(
        classify_socket_candidate(Some((false, 7)), Err(ErrorKind::ConnectionRefused), 7),
        SocketCleanup::NotSocket
    );
    assert_eq!(
        classify_socket_candidate(None, Err(ErrorKind::PermissionDenied), 7),
        SocketCleanup::Inconclusive
    );
    assert_eq!(
        classify_socket_candidate(None, Err(ErrorKind::NotFound), 7),
        SocketCleanup::Missing
    );
}

#[cfg(all(test, unix))]
fn temp_socket_path(tag: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("dd-run-single-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("创建 socket 测试目录");
    dir.join("dd-run.sock")
}

/// P1-15 里会 bind / 关闭 socket 的用例共用的一把锁。
///
/// **起因（2026-12-09 CI 假失败）**：`p1_15_stale_socket_is_reclaimed` 关掉
/// listener 后断言路径已是「死 socket」，但同一进程里并发的跨进程用例正在
/// `Command::spawn`——`fork` 到 `exec` 之间子进程继承父进程的全部 fd
/// （`SOCK_CLOEXEC` 只在 `exec` 时才生效），刚关闭的 listener 会被「借住」
/// 几十微秒，此时 `connect` 成功 → 分类成 `Active` → 返回
/// `AlreadyRunning` → 用例假失败。
///
/// **实测（2026-12-09，Linux 6.6 / 2 核）**：并发 spawn 压力下
/// 「bind → close → connect」445,805 次里有 8,429 次（1.89%）connect 仍然
/// 成功；同样的 spawn 压力但让二者互斥后，23,144 次里 0 次。与生产无关
/// （`enforce_single_instance` 在任何 spawn 之前执行），纯测试时序问题。
#[cfg(all(test, unix))]
fn socket_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_live_socket_is_not_removed() {
    use std::os::unix::net::{UnixListener, UnixStream};

    let _serial = socket_test_lock();
    let path = temp_socket_path("live");
    let listener = UnixListener::bind(&path).expect("绑定活 socket");
    assert!(matches!(
        acquire_unix_socket(&path),
        Err(UnixAcquireError::AlreadyRunning)
    ));
    assert!(UnixStream::connect(&path).is_ok(), "活 socket 必须保留");
    drop(listener);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_stale_socket_is_reclaimed() {
    use std::os::unix::net::{UnixListener, UnixStream};

    // 必须持锁：并发 spawn 会让刚关闭的 listener 在 fork→exec 窗口里
    // 短暂仍可连接，本用例的「死 socket」前提会被打破（见 socket_test_lock）。
    let _serial = socket_test_lock();
    let path = temp_socket_path("stale");
    let listener = UnixListener::bind(&path).expect("绑定 socket");
    drop(listener);
    assert!(path.exists(), "listener drop 后路径应残留");
    acquire_unix_socket(&path).expect("崩溃残留应自愈");
    assert!(UnixStream::connect(&path).is_ok(), "新 listener 应可连接");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_quarantine_name_stays_short() {
    let path = temp_socket_path("short-quarantine");
    let quarantine = quarantine_socket_path(&path);
    assert_eq!(quarantine.parent(), path.parent());
    assert!(quarantine.file_name().unwrap().len() <= 32);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_socket_path_symlink_is_not_followed_or_removed() {
    use std::os::unix::fs::symlink;

    let _serial = socket_test_lock();
    let path = temp_socket_path("socket-symlink");
    let target = path.parent().unwrap().join("keep.txt");
    std::fs::write(&target, b"keep me").expect("写普通文件");
    symlink(&target, &path).expect("建 socket 路径 symlink");
    assert!(matches!(
        acquire_unix_socket(&path),
        Err(UnixAcquireError::UnsafePath(_))
    ));
    assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
    assert!(std::fs::symlink_metadata(&path)
        .unwrap()
        .file_type()
        .is_symlink());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_quarantine_rename_never_overwrites_existing_path() {
    let socket_path = temp_socket_path("rename-noreplace");
    let dir = socket_path.parent().unwrap();
    let source = dir.join("source");
    let target = dir.join("target");
    std::fs::write(&source, b"source").expect("写源文件");
    std::fs::write(&target, b"target").expect("写目标文件");
    assert!(matches!(
        rename_socket_noreplace(&source, &target),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists
    ));
    assert_eq!(std::fs::read(&source).unwrap(), b"source");
    assert_eq!(std::fs::read(&target).unwrap(), b"target");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_symlink_lock_file_is_rejected() {
    use std::os::unix::fs::symlink;

    let _serial = socket_test_lock();
    let path = temp_socket_path("lock-symlink");
    let target = path.parent().unwrap().join("keep.txt");
    std::fs::write(&target, b"keep me").expect("写锁目标");
    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock");
    symlink(&target, std::path::PathBuf::from(lock_name)).expect("建锁 symlink");
    let listener = std::os::unix::net::UnixListener::bind(&path).expect("绑定残留 socket");
    drop(listener);
    assert!(matches!(
        acquire_unix_socket(&path),
        Err(UnixAcquireError::UnsafePath(_))
    ));
    assert_eq!(std::fs::read(&target).expect("锁目标仍在"), b"keep me");
    assert!(path.exists(), "socket 不得被不安全的锁路径清理");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_regular_file_is_never_deleted() {
    let _serial = socket_test_lock();
    let path = temp_socket_path("regular");
    std::fs::write(&path, b"keep me").expect("写普通文件");
    assert!(matches!(
        acquire_unix_socket(&path),
        Err(UnixAcquireError::UnsafePath(_))
    ));
    assert_eq!(std::fs::read(&path).expect("文件仍在"), b"keep me");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_cross_process_acquirers_allow_exactly_one() {
    const N: usize = 4;
    // 本用例是「借住」干扰源：spawn 的子进程会短暂继承父进程的 socket fd。
    // 持锁保证没有别的用例正处在 bind → close → connect 的判定窗口里。
    let _serial = socket_test_lock();
    let path = temp_socket_path("cross-process");
    let mut children = Vec::new();
    for _ in 0..N {
        children.push(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "platform::single_instance::tests::p1_15_child_acquire",
                    "--ignored",
                ])
                .env("DDRUN_TEST_SOCKET", &path)
                .spawn()
                .expect("启动子进程"),
        );
    }
    let mut acquired = 0;
    let mut already_running = 0;
    for child in children {
        let status = child.wait_with_output().expect("等待子进程");
        match status.status.code() {
            Some(0) => acquired += 1,
            Some(2) => already_running += 1,
            code => panic!("子进程异常退出：{code:?}"),
        }
    }
    assert_eq!(acquired, 1);
    assert_eq!(already_running, N - 1);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(all(test, unix))]
#[ignore]
#[test]
fn p1_15_child_acquire() {
    let path = std::env::var_os("DDRUN_TEST_SOCKET").expect("测试 socket 路径");
    match acquire_unix_socket(std::path::Path::new(&path)) {
        Ok(()) => {
            std::thread::sleep(std::time::Duration::from_secs(10));
            std::process::exit(0);
        }
        Err(UnixAcquireError::AlreadyRunning) => std::process::exit(2),
        Err(_) => std::process::exit(3),
    }
}

#[cfg(all(test, unix))]
#[test]
fn p1_15_concurrent_acquirers_allow_exactly_one() {
    const N: usize = 8;
    let _serial = socket_test_lock();
    let path = Arc::new(temp_socket_path("concurrent"));
    let barrier = Arc::new(Barrier::new(N));
    let (tx, rx) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..N {
            let tx = tx.clone();
            let path = Arc::clone(&path);
            let barrier = Arc::clone(&barrier);
            scope.spawn(move || {
                barrier.wait();
                tx.send(acquire_unix_socket(&path)).expect("发送结果");
            });
        }
    });
    drop(tx);

    let mut acquired = 0;
    let mut already_running = 0;
    for _ in 0..N {
        match rx.recv().expect("收到并发结果") {
            Ok(()) => acquired += 1,
            Err(UnixAcquireError::AlreadyRunning) => already_running += 1,
            other => panic!("不应出现不安全路径或 IO 降级：{other:?}"),
        }
    }
    assert_eq!(acquired, 1, "并发只放行一个实例");
    assert_eq!(already_running, N - 1);
}
