use super::*;
use crate::aggregator::{SourceStatus, SourceSummary};
use crate::ext_inprocess::InProcessExtension;
use crate::test_support::{ctx, dying_client, make_app};
use dd_ext::ExtensionSpec;
use dd_host::process::ProtocolError;
use dd_protocol::model::Sender;

/// 2026-12-03 真机反馈：应用激活应立即收起面板（不等扩展 invoke 返回），
/// 避免 ShellExecute/AppsFolder 启动耗时导致的「顿一下」。
#[cfg(windows)]
#[test]
fn app_activation_hides_panel_immediately() {
    let c = ctx();
    let mut app = make_app();
    app.window.visible = true;
    let mut item = crate::state::PanelItem::new("app:7-Zip");
    item.ext_id = "com.ddrun.apps".to_string();
    item.command = CommandRef::Invoke;
    app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);

    app.confirm_selected(&c);

    assert!(!app.window.visible, "应用激活应第一时间收起面板");
}

/// 内联文件失败的留痕行：Enter 只做「重试」（清痕迹 + 重置额度 + 重新派发），
/// **不得收起面板**——用户要能当场看到重试结果，而不是重开面板才知道。
/// 回归锁定：[`INLINE_FAILED_ITEM_ID`] 走宿主内部分发，与「应用激活先收起」
/// 那条规则无关，别被后续改动并进「激活即隐藏」。
#[cfg(windows)]
#[test]
fn inline_failed_row_retries_without_hiding_panel() {
    let c = ctx();
    let mut app = make_app();
    app.window.visible = true;
    let item = crate::app::inline_files::failed_item(crate::settings::Lang::ZhCn);
    app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);
    app.pool.inline_files.applied_query = Some("readme".to_string());
    app.pool.inline_files.retries = 1;

    app.confirm_selected(&c);

    assert!(app.window.visible, "Enter 重试不得收起面板");
    assert_eq!(app.pool.inline_files.retries, 0, "重试须重置自动重试额度");
    assert!(
        app.pool.inline_files.applied_query.is_none(),
        "痕迹须清空，下一次 sync 才会重新派发"
    );
}

/// 根页内联文件尾行「查看更多文件结果」走 `confirm_selected` 分发：
/// 必须带根页查询进入文件搜索页（与 Ctrl+F 同链路），不收起面板、不二次
/// `get_items`、不占 `inflight`。回归 2026-12-31 QA：f 项原有测试只直调
/// `open_file_search_from_panel`，缺更多行 → 分发的用例。
#[cfg(windows)]
#[test]
fn inline_more_row_confirm_opens_file_search_page_with_query() {
    use crate::app::inline_files::INLINE_MORE_ITEM_ID;
    use crate::app::FILE_SEARCH_EXT_ID;
    use crate::app::FILE_SEARCH_PAGE_ID;
    let c = ctx();
    let mut app = make_app();
    app.pool.aggregating = false;
    app.window.visible = true;
    app.pool
        .exts
        .push(crate::test_support::exiting_ext(FILE_SEARCH_EXT_ID, 0));
    app.pool.processes.push((
        FILE_SEARCH_EXT_ID.to_string(),
        dying_client(FILE_SEARCH_EXT_ID),
    ));
    app.view.stack.root_mut().list.set_query("readme");
    let res = dd_protocol::messages::GetItemsResult {
        items: vec![dd_protocol::model::CommandItem {
            id: "files.open.1".into(),
            title: "README.md".into(),
            subtitle: Some(r"G:\demo\README.md".into()),
            icon: None,
            section: Some("文件".into()),
            tags: Some(vec!["files".into()]),
            details: None,
            text_to_suggest: None,
            more_commands: None,
            command: CommandRef::Invoke,
        }],
        has_more_items: false,
        is_loading: false,
    };
    // 经真实内联落地通道：root 尾区 = 文件行 + 「查看更多」，种子缓存同帧写入。
    let generation = app.pool.inline_files.generation;
    let (tx, rx) = mpsc::channel();
    tx.send(crate::app::inline_files::InlineOutcome {
        generation,
        query: "readme".into(),
        proc: None,
        result: Ok(res),
        reheat: false,
    })
    .unwrap();
    app.pool.inline_files.rx = Some(rx);
    app.poll_inline_files(&c);
    assert_eq!(app.view.stack.root().list.inline_len(), 2);
    assert!(
        app.pool.inline_files.seed.is_some(),
        "内联落地应写入文件页首屏缓存"
    );
    assert!(
        app.view
            .stack
            .root_mut()
            .list
            .select_by_identity(crate::aggregator::HOST_CUSTOM_EXT_ID, INLINE_MORE_ITEM_ID),
        "更多行应可被选中"
    );

    app.confirm_selected(&c);

    let page = app.view.stack.current();
    assert_eq!(page.page_id.as_deref(), Some(FILE_SEARCH_PAGE_ID));
    assert_eq!(page.list.query(), "readme", "根页查询原样带入文件页");
    assert!(app.window.visible, "查看更多是导航，不收起面板");
    assert!(app.pool.page_rx.is_none(), "有内联缓存时不得二次 get_items");
    assert!(
        !app.pool.inflight.contains(FILE_SEARCH_EXT_ID),
        "进页不占 inflight"
    );
}

/// 2026-12-22 真机反馈：最近文件打开 txt 时卡顿——`ShellExecuteW` 不得在
/// UI 线程同步执行。激活即收起面板 + 请求交给打开工作线程；成功静默，失败
/// 由 `poll_open_worker` 重新唤起面板并复用 `toast.recent_open_fail` 反馈。
#[cfg(windows)]
#[test]
fn recent_file_open_hides_panel_immediately_and_reshows_on_failure() {
    use crate::app::open_worker::{OpenOutcome, OpenTask};
    let c = ctx();
    let mut app = make_app();
    let (req_tx, req_rx) = mpsc::channel();
    let (out_tx, out_rx) = mpsc::channel();
    app.view.open_worker_tx = Some(req_tx);
    app.view.open_worker_rx = out_rx;
    app.window.visible = true;
    let path = r"C:\Users\Demo\Desktop\提示词.txt";

    app.open_recent_file(&c, path);
    assert!(!app.window.visible, "最近文件激活应第一时间收起面板");
    assert_eq!(app.view.open_worker_pending, 1, "应登记一条在途打开请求");
    let req = req_rx.try_recv().expect("打开请求应已交给工作线程");
    assert_eq!(
        req.0,
        OpenTask::RecentFile {
            path: path.to_string()
        },
        "请求原样携带最近文件任务"
    );

    // 成功：面板保持隐藏、无 toast、在途计数归零
    out_tx
        .send(OpenOutcome {
            task: req.0.clone(),
            result: Ok(()),
        })
        .unwrap();
    app.poll_open_worker(&c);
    assert!(!app.window.visible, "打开成功后面板保持收起");
    assert!(app.overlay.toast.is_none(), "成功不打扰（无 toast）");
    assert_eq!(app.view.open_worker_pending, 0, "成功结果应清在途计数");

    // 失败：重新唤起面板 + 错误 toast 携带原因
    app.window.visible = true;
    app.open_recent_file(&c, path);
    assert!(!app.window.visible);
    let req = req_rx.try_recv().expect("第二次请求应已入队");
    out_tx
        .send(OpenOutcome {
            task: req.0,
            result: Err("ShellExecuteW = 2".to_string()),
        })
        .unwrap();
    app.poll_open_worker(&c);
    assert!(app.window.visible, "打开失败应重新唤起面板呈现反馈");
    let toast = app.overlay.toast.as_ref().expect("失败应有错误 toast");
    assert!(
        toast.message.contains("ShellExecuteW = 2"),
        "toast 应携带失败原因：{}",
        toast.message
    );
    assert_eq!(app.view.open_worker_pending, 0, "失败结果同样清在途计数");
}

/// 打开工作线程不可用（线程创建失败）：不收起面板、不阻塞，直接报错。
#[cfg(windows)]
#[test]
fn recent_file_open_without_worker_reports_error_and_keeps_panel() {
    let c = ctx();
    let mut app = make_app();
    app.view.open_worker_tx = None;
    app.window.visible = true;

    app.open_recent_file(&c, r"C:\Users\Demo\Desktop\提示词.txt");

    assert!(app.window.visible, "工作线程不可用时不得收起面板");
    let toast = app.overlay.toast.as_ref().expect("应提示打开失败");
    assert!(
        toast.message.contains("open worker unavailable"),
        "应说明工作线程不可用：{}",
        toast.message
    );
    assert_eq!(app.view.open_worker_pending, 0, "未入队不登记在途");
}

/// 2026-12-22 同类排查：`host/open_url`（文件搜索打开文件 / 浏览器）、
/// `direct:` 直达与 `custom:` 自定义命令同样不得在 UI 线程同步打开——
/// 全部入队到打开工作线程；自定义/直达入队成功即收起面板，失败经
/// `poll_open_worker` 重新唤起并 toast。
#[cfg(windows)]
#[test]
fn similar_open_entrypoints_use_open_worker_and_optimistic_hide() {
    use crate::app::open_worker::{OpenOutcome, OpenTask};
    let c = ctx();
    let mut app = make_app();
    let (req_tx, req_rx) = mpsc::channel();
    let (out_tx, out_rx) = mpsc::channel();
    app.view.open_worker_tx = Some(req_tx);
    app.view.open_worker_rx = out_rx;
    app.window.visible = true;

    // ① host/open_url file://（文件搜索回车打开文件）：只入队，不在 UI 线程执行；
    //    可见性由扩展 Dismiss 决定，本函数不自行收起。
    let file_url = "file:///C:/Users/Demo/note.txt";
    assert!(
        app.open_url_execute(&c, file_url, "com.ddrun.search"),
        "合法 file:// 应成功入队"
    );
    match req_rx.try_recv().expect("file:// 应已入队").0 {
        OpenTask::HostFileUrl { source, path } => {
            assert_eq!(source, "com.ddrun.search");
            assert!(path.ends_with("note.txt"), "应解析为本地路径：{path}");
        }
        other => panic!("应为 HostFileUrl 任务，实际 {other:?}"),
    }
    assert!(app.window.visible, "host/open_url 本身不决定收起面板");

    // ② 白名单拦截：不入队、同步给 blocked toast、返回 false
    assert!(!app.open_url_execute(&c, "javascript:alert(1)", "evil"));
    assert!(req_rx.try_recv().is_err(), "被拦截 scheme 不得入队");
    app.overlay.toast = None;

    // ③ direct: URL → HostWebUrl 入队 + 立即收起
    app.window.visible = true;
    app.run_custom_command(&c, "direct:https://example.com/a");
    assert!(!app.window.visible, "直达 URL 入队后应立即收起面板");
    match req_rx.try_recv().expect("直达 URL 应已入队").0 {
        OpenTask::HostWebUrl { source, url } => {
            assert_eq!(source, "direct");
            assert_eq!(url, "https://example.com/a");
        }
        other => panic!("应为 HostWebUrl 任务，实际 {other:?}"),
    }

    // ④ direct: 路径 → DirectPath 入队 + 立即收起
    app.window.visible = true;
    app.run_custom_command(&c, r"direct:C:\Windows");
    assert!(!app.window.visible, "直达路径入队后应立即收起面板");
    match req_rx.try_recv().expect("直达路径应已入队").0 {
        OpenTask::DirectPath { path } => assert_eq!(path, r"C:\Windows"),
        other => panic!("应为 DirectPath 任务，实际 {other:?}"),
    }

    // ⑤ 失败回流：重新唤起面板 + 错误 toast 携带原因（R-16 不静默）
    out_tx
        .send(OpenOutcome {
            task: OpenTask::DirectPath {
                path: r"C:\Windows".into(),
            },
            result: Err("ShellExecuteW = 2".to_string()),
        })
        .unwrap();
    app.poll_open_worker(&c);
    assert!(app.window.visible, "打开失败应重新唤起面板");
    let toast = app.overlay.toast.as_ref().expect("失败应有错误 toast");
    assert!(
        toast.message.contains("ShellExecuteW = 2"),
        "toast 应携带失败原因：{}",
        toast.message
    );
    assert_eq!(
        app.view.open_worker_pending, 2,
        "只消费一条结果，其余在途请求仍计数"
    );
}

/// 乐观隐藏后，扩展返回需要 UI 的结果（如启动失败 `ShowToast`）→ 面板
/// 重新唤起呈现反馈，避免错误信息落在不可见窗口里。
#[cfg(windows)]
#[test]
fn hidden_panel_reshows_for_ui_result() {
    let c = ctx();
    let mut app = make_app();
    app.window.visible = false;
    let (tx, rx) = mpsc::channel();
    tx.send(InvokeOutcome {
        ext_id: "com.ddrun.apps".to_string(),
        proc: None,
        result: Ok(CommandResult::ShowToast {
            message: "启动失败".to_string(),
            duration_ms: Some(2_000),
        }),
        error_kind: dd_host::process::ProtocolErrorKind::Other,
        stub_reheat: false,
    })
    .unwrap();
    app.pool.invoke_rx = Some(rx);

    app.poll_invoke(&c);

    assert!(app.window.visible, "需要 UI 反馈的结果应重新唤起面板");
}

/// 非应用命令保持既有语义：面板由扩展返回的 `Dismiss` 决定是否隐藏。
#[cfg(windows)]
#[test]
fn non_app_activation_waits_for_result() {
    let c = ctx();
    let mut app = make_app();
    app.window.visible = true;
    let mut item = crate::state::PanelItem::new("calc.eval");
    item.ext_id = "com.ddrun.calc".to_string();
    item.command = CommandRef::Invoke;
    app.view.stack.root_mut().list = crate::state::PanelState::new(vec![item]);

    app.confirm_selected(&c);

    assert!(app.window.visible, "非应用命令不应提前隐藏");
}

#[test]
fn poll_invoke_on_dead_process_drops_to_stub_and_records_crash() {
    let mut app = make_app();
    let c = ctx();
    let ext_id = "com.example.dying";
    app.pool.sources.push(SourceSummary {
        id: ext_id.to_string(),
        name: "Dying".to_string(),
        status: SourceStatus::Warm { commands: 3 },
    });
    // 保活集放一个死进程（供 drop_source_to_stub 移除断言）
    app.pool
        .processes
        .push((ext_id.to_string(), dying_client(ext_id)));

    // 构造「调用期间进程崩溃」的 InvokeOutcome（proc 为另一个死进程）
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(InvokeOutcome {
        ext_id: ext_id.to_string(),
        proc: Some(dying_client(ext_id)),
        result: Err("进程在调用期间崩溃".to_string()),
        error_kind: dd_host::process::ProtocolErrorKind::Other,
        stub_reheat: false,
    });
    app.pool.invoke_rx = Some(rx);
    app.pool.inflight.insert(ext_id.to_string());

    app.poll_invoke(&c);

    assert!(
        app.pool.processes.iter().all(|(id, _)| id != ext_id),
        "死进程应从保活集移除（回落 stub）"
    );
    assert!(
        app.pool
            .crash_guards
            .get(ext_id)
            .map(|g| g.consecutive())
            .unwrap_or(0)
            >= 1,
        "应记录一次崩溃"
    );
}

/// R-04：in-process 调用超时链路——假慢扩展（invoke 300 ms）× 50 ms 注入
/// 超时 → 协议 `Timeout` 错误 + 扩展对象滞留（`is_in_process_hung`）；
/// 滞留 outcome 回归 → `inflight` 复位、**不回 warm 集**、扩展呈 Failed
///（扩展卡错误行 + Retry 可重试）。
#[test]
fn r04_slow_ext_timeout_failed_reset() {
    let c = ctx();

    // ① 客户端级：慢扩展 × 短超时 → Timeout + 滞留
    fn slow_spec() -> ExtensionSpec {
        ExtensionSpec {
            id: "com.ddrun.slow",
            display_name: "Slow",
            description: "慢扩展夹具（R-04）",
            frozen: false,
            has_fallback: false,
            capabilities: &[],
            log_tag: "dd-ext-slow",
            top_level: || Vec::new(),
            fallback: None,
            invoke: |_| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                (CommandResult::Dismiss, Vec::new())
            },
            pages: None,
        }
    }
    let mut client = ExtClient::InProcess {
        ext: Some(InProcessExtension::new(slow_spec())),
        timeout_override: Some(std::time::Duration::from_millis(50)),
    };
    let err = client
        .invoke(&InvokeParams {
            id: "slow.x".into(),
            sender: Sender::TopLevel,
            context: None,
        })
        .expect_err("慢扩展应超时");
    assert!(
        matches!(err, ProtocolError::Timeout { .. }),
        "应为协议 Timeout 错误，实际 {err}"
    );
    assert!(
        client.is_in_process_hung(),
        "超时后扩展对象应滞留（槽位 None）"
    );

    // ② 应用级：滞留客户端随失败 outcome 回归 → Failed（经 store_warm_process 拒绝）
    let mut app = make_app();
    let ext_id = "com.ddrun.slow";
    app.pool.sources.push(SourceSummary {
        id: ext_id.to_string(),
        name: "Slow".to_string(),
        status: SourceStatus::Warm { commands: 1 },
    });
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(InvokeOutcome {
        ext_id: ext_id.to_string(),
        proc: Some(client),
        result: Err(err.to_string()),
        error_kind: dd_host::process::ProtocolErrorKind::Other,
        stub_reheat: false,
    });
    app.pool.invoke_rx = Some(rx);
    app.pool.inflight.insert(ext_id.to_string());

    app.poll_invoke(&c);

    assert!(app.pool.inflight.is_empty(), "inflight 应复位（不再永占）");
    assert!(
        app.pool.processes.iter().all(|(id, _)| id != ext_id),
        "滞留客户端不得回 warm 集（否则永远答复滞留不可用）"
    );
    let s = app.pool.sources.iter().find(|s| s.id == ext_id).unwrap();
    assert!(
        s.status.is_failed(),
        "扩展应呈 Failed（Retry 可重试），实际 {:?}",
        s.status
    );
}
