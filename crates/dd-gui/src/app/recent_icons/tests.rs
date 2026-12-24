use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const LNK_PATH: &str = r"C:\Users\Demo\AppData\Roaming\Microsoft\Windows\Recent\Report.TXT.lnk";

/// 轮询结果直到条件满足或超时（避免固定 sleep 造成慢/抖）。
fn wait_ready(r: &mut RecentIconResolver, deadline: Duration) -> Vec<(String, String)> {
    let start = Instant::now();
    loop {
        let ready = r.poll();
        if !ready.is_empty() || !r.has_inflight() {
            return ready;
        }
        assert!(start.elapsed() < deadline, "等待最近文件图标后台结果超时");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 缓存键：与文件搜索 `.lnk` 档一致（`path:` + 小写完整路径）。
#[test]
fn cache_key_lowercases_full_path_with_path_prefix() {
    assert_eq!(
        recent_icon_cache_key(r"C:\Users\Demo\Report.TXT.LNK"),
        r"path:c:\users\demo\report.txt.lnk"
    );
}

/// 冷未命中：首次派单、在途重复调用不重复派单；结果回传后返回
/// `IconKind::Path`，且会话缓存命中不再调抽取器。
#[test]
fn cold_miss_enqueues_once_then_ready_and_cached() {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_in = Arc::clone(&calls);
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let png = PathBuf::from(r"C:\fake\file-icon-32.png");
    let png_in = png.clone();
    let mut r = RecentIconResolver::spawn(
        None,
        Box::new(move |_key, _path| {
            calls_in.fetch_add(1, Ordering::SeqCst);
            let _ = gate_rx.recv();
            Some(png_in.clone())
        }),
    );

    assert!(r.icon_for(LNK_PATH).is_none(), "首次未命中本帧回落占位");
    assert!(r.icon_for(LNK_PATH).is_none(), "在途期间再次调用仍为占位");
    assert!(r.has_inflight(), "任务应在途");
    // 占位：icon_for 不等抽取结果（假抽取器会阻塞在 gate_rx 上）。

    gate_tx.send(()).unwrap();
    let ready = wait_ready(&mut r, Duration::from_secs(2));
    assert_eq!(ready.len(), 1, "恰一条结果回流");
    assert_eq!(ready[0].0, LNK_PATH, "回填路径为入队时的原始路径");
    assert_eq!(ready[0].1, png.to_str().unwrap(), "回填 PNG 字符串");
    assert!(!r.has_inflight(), "结果回流后在途集清空");

    let icon = r.icon_for(LNK_PATH).expect("会话缓存命中");
    assert_eq!(icon.kind, IconKind::Path);
    assert_eq!(icon.value, png.to_str().unwrap());
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "会话缓存命中/在途去重：只抽一次"
    );
}

/// 抽取失败：结果回流后进负缓存，不返回图标、不再重复派单。
#[test]
fn failure_is_negatively_cached_and_not_retried() {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_in = Arc::clone(&calls);
    let mut r = RecentIconResolver::spawn(
        None,
        Box::new(move |_key, _path| {
            calls_in.fetch_add(1, Ordering::SeqCst);
            None
        }),
    );
    assert!(r.icon_for(LNK_PATH).is_none());
    let ready = wait_ready(&mut r, Duration::from_secs(2));
    assert!(ready.is_empty(), "失败无图标回流");
    assert!(!r.has_inflight());
    assert!(r.icon_for(LNK_PATH).is_none(), "负缓存命中仍占位");
    assert_eq!(calls.load(Ordering::SeqCst), 1, "失败后本会话不重试");
}

/// 磁盘缓存命中：同步返回 `IconKind::Path`，不派单、不启动抽取。
#[test]
fn disk_cache_hit_returns_icon_without_dispatch() {
    let dir = std::env::temp_dir().join(format!("ddrun-recent-icons-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let key = recent_icon_cache_key(LNK_PATH);
    // 只需合法 PNG 魔数即可通过 shell_icon::is_png 校验。
    let png_bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let stored = dd_ext::shell_icon::store_png(
        &dir,
        FILE_ICON_CACHE_PREFIX,
        &key,
        FILE_ICON_SIZE,
        &png_bytes,
    )
    .expect("写临时缓存 PNG");

    let calls = Arc::new(AtomicUsize::new(0));
    let calls_in = Arc::clone(&calls);
    let mut r = RecentIconResolver::spawn(
        Some(dir.clone()),
        Box::new(move |_key, _path| {
            calls_in.fetch_add(1, Ordering::SeqCst);
            None
        }),
    );
    let icon = r.icon_for(LNK_PATH).expect("磁盘缓存命中直接给图标");
    assert_eq!(icon.kind, IconKind::Path);
    assert_eq!(icon.value, stored.to_str().unwrap());
    assert!(!r.has_inflight(), "磁盘缓存命中不派单");
    assert_eq!(calls.load(Ordering::SeqCst), 0, "不触抽取器");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 工作线程不可用（`tx = None`，模拟线程创建失败）：记负缓存、回落占位、
/// 不 panic，也不反复尝试派单。
#[test]
fn missing_worker_degrades_to_placeholder_without_retry() {
    let (_done_tx, done_rx) = mpsc::channel::<Outcome>();
    let mut r = RecentIconResolver {
        cache: HashMap::new(),
        inflight: HashSet::new(),
        tx: None,
        rx: done_rx,
        cache_sub_dir: None,
    };
    assert!(r.icon_for(LNK_PATH).is_none());
    assert!(!r.has_inflight(), "未派单");
    assert!(r.icon_for(LNK_PATH).is_none(), "负缓存命中不再尝试");
    assert_eq!(r.cache.len(), 1, "只记一条负缓存");
}
