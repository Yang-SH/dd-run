use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// 任务分类：路径型（含日志目录）/ http(s) URL / 管理员运行 各走正确入口。
#[test]
fn task_backend_routes_each_kind() {
    let path_tasks = [
        OpenTask::RecentFile {
            path: r"C:\x.txt".into(),
        },
        OpenTask::HostFileUrl {
            source: "com.ddrun.search".into(),
            path: r"C:\x.txt".into(),
        },
        OpenTask::CustomPath {
            keyword: "proj".into(),
            path: r"C:\proj".into(),
        },
        OpenTask::DirectPath {
            path: r"C:\proj".into(),
        },
        OpenTask::LogsDir {
            dir: r"C:\logs".into(),
        },
    ];
    for t in &path_tasks {
        assert_eq!(
            t.backend(),
            OpenBackend::Path,
            "应走 ShellExecute open：{t:?}"
        );
        assert!(
            !t.target().is_empty(),
            "目标串不得丢失（日志/失败定位依赖）：{t:?}"
        );
    }
    let web = OpenTask::HostWebUrl {
        source: "com.ddrun.websearch".into(),
        url: "https://example.com/?q=1".into(),
    };
    assert_eq!(web.backend(), OpenBackend::Url, "http(s) 走默认浏览器");
    assert_eq!(web.target(), "https://example.com/?q=1");
    let admin = OpenTask::RunAsAdmin {
        path: r"C:\app\a.exe".into(),
    };
    assert_eq!(admin.backend(), OpenBackend::Admin, "管理员运行走 runas");
    assert_eq!(admin.target(), r"C:\app\a.exe");
}

/// 执行在工作线程而非调用线程：假实现阻塞在 gate 上时调用方 `send` 立即
/// 返回、结果尚未产生；放行后成功/失败结果按序回传，任务原样携带。
#[test]
fn open_runs_off_caller_thread_and_roundtrips_outcomes() {
    let (req_tx, req_rx) = mpsc::channel::<OpenRequest>();
    let (out_tx, out_rx) = mpsc::channel::<OpenOutcome>();
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        run_worker_loop(req_rx, out_tx, |task| {
            let _ = gate_rx.recv();
            if task.target().ends_with("bad.txt") {
                Err("ShellExecuteW = 2".to_string())
            } else {
                Ok(())
            }
        })
    });

    let ok_task = OpenTask::RecentFile {
        path: r"C:\Users\Demo\提示词.txt".into(),
    };
    req_tx
        .send(OpenRequest(ok_task.clone()))
        .expect("入队不得被阻塞中的打开动作拖住");
    assert!(
        out_rx.recv_timeout(Duration::from_millis(50)).is_err(),
        "打开动作阻塞时调用方不应收到提前结果（证实在工作线程执行）"
    );
    gate_tx.send(()).unwrap();
    let ok = out_rx.recv().unwrap();
    assert_eq!(ok.task, ok_task, "成功结果原样携带任务");
    assert!(ok.result.is_ok());

    let err_task = OpenTask::HostFileUrl {
        source: "com.ddrun.search".into(),
        path: r"C:\Users\Demo\bad.txt".into(),
    };
    req_tx.send(OpenRequest(err_task.clone())).unwrap();
    gate_tx.send(()).unwrap();
    let err = out_rx.recv().unwrap();
    assert_eq!(err.task, err_task, "失败结果原样携带任务（供 toast 归因）");
    assert_eq!(err.result.unwrap_err(), "ShellExecuteW = 2");

    drop(req_tx); // 关闭请求端 → 工作线程自然退出
    handle.join().unwrap();
}

/// spawn 出的真实通道：注入假执行验证请求 → 结果闭环（不触真实系统入口）。
#[test]
fn spawn_with_fake_open_roundtrip() {
    let (tx, rx) = spawn_with(|task| match task {
        OpenTask::HostWebUrl { .. } => Err("no browser".to_string()),
        _ => Ok(()),
    });
    let tx = tx.expect("工作线程应创建成功");
    tx.send(OpenRequest(OpenTask::LogsDir {
        dir: r"C:\tmp\logs".into(),
    }))
    .unwrap();
    tx.send(OpenRequest(OpenTask::HostWebUrl {
        source: "custom".into(),
        url: "https://example.com".into(),
    }))
    .unwrap();
    drop(tx);
    let ok = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(ok.result.is_ok());
    let err = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(err.result.unwrap_err(), "no browser");
}
