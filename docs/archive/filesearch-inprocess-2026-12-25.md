# 文件搜索并入内置 in-process 扩展（2026-12-25 落地记录）

> 状态：已落地（工作区完成，待提交 PR 合入）。历史 M9 方案 [`m9-inprocess-builtins.md`](./m9-inprocess-builtins.md) 保持原样。

## 目标

把独立 `dd-ext-search` sidecar（文件搜索扩展 `com.ddrun.filesearch`）合并进 `dd-run` 一起打包：
迁为 `dd-ext::builtins::filesearch` 的 in-process 内置扩展，随宿主单文件分发；删除独立 crate / exe / 清单与随包 `extensions.d/`。协议 v1.0 零改动。

## 关键决定（核对后修订）

1. **复用 M9 in-process 路径**：`dd_ext::builtins::builtin_specs()` + `dd_host::builtin::BUILTINS` + `ExtClient::open_builtin`（`InProcessExtension` 经 `dd_ext::serve_line`）。不采用「内嵌 exe 启动时释放再 spawn」，也不绕过协议重写内联链路。
2. **平台策略**：模块本体全平台编译（保留 Linux/macOS 单测）；注册表以 `#[cfg(windows)]` 追加第 6 个内置项（`dd-host` 非 Windows 表仍为空表）。
3. **配置通道**：宿主不下发 `entry.env`（in-process 无子进程），改为扩展侧内存覆盖表（优先级高于进程环境变量）：`apply_host_config(env)` 相同则 no-op，变化时清 Everything 探活缓存、重置索引状态机并预热；`warm_start()` 幂等。进程环境变量（`DDRUN_DISABLE_EVERYTHING` / `DD_EXT_CFG_*` / 旧 `DDRUN_INDEX_*`）保留兜底给 `dd-run-cli --conformance` 与独立运行。
4. **通知桥**：不复用 `dd-ext` 全局 `NOTIFIER`（与既有通知器测试锁并发冲突）；filesearch 自持宿主通知出口，宿主按扩展 id 入有界队列（容量 64、相邻同键合并、超容丢最旧），`ExtClient::poll_notifications` 排空；覆盖图标补齐与索引状态机 `notify_page()` 两类异步通知。
5. **超时口径**：`ExtClient::open_builtin` 增加 `get_items_timeout`，文件搜索维持 2000ms（`TIMEOUT_GET_ITEMS`），其余内置维持 5s。
6. **宿主注入点**：`aggregator::apply_filesearch_host_config`（由 `filesearch_host_env` 构造 Everything 开关 + `ext_settings_with_index_scope` 映射）统一供聚合线程与 `inject_filesearch_index_on_pool` 调用。
7. **池与复热**：`inline_files` 复热按 `pool.inproc_specs` 的 in-process 规格重建；空闲回收跳过 in-process 客户端（无子进程可回收，且避免清空根页文件行）。
8. **旧残留兼容**：扫描层在 manifest 规则 8 之前静默跳过非内置来源的 `com.ddrun.filesearch` 残留清单（类似停用内置的非错误跳过）；`merge_builtins` 去重保留为第二道；`owned_sidecar_name_key` / `is_first_party_id` / i18n key `ext.name.filesearch` 保留为历史兼容。
9. **工具链清理**：删除 `crates/dd-dev` 与 `.cargo/config.toml` 的 `dev` 别名（`CONTRIBUTING.md` 改为直接 `cargo build -p dd-gui --bin dd-run`，并提示清理旧 `extensions.d` 副本）；`package.sh` / `portable_zip.ps1` / `release.yml` 改为单 exe（单成员便携 zip、无扩展签名门禁，保留第三方扩展签名 CLI）；`search_acceptance.py` 与 `search-acceptance` 套件退役（性能口径保留 `dd-ext --lib perf_` ignored 测试）；`win-preflight.ps1` 去掉 sidecar 硬性要求。

## 约束

- 零新增外部依赖；`Cargo.lock` 仅移除 `dd-ext-search` 与随工具链清理一并删除的 `dd-dev` 条目。
- 行为变化 → 同步 `CHANGELOG.md` 与相关现状文档；文档不写测试计数、体积、SHA、行数。
- `docs/testing.md` 由 `tests/suite.json` 重新生成，不手改。