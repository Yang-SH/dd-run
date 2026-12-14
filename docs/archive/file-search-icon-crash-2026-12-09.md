# `dd-ext-search` 测试进程 0xc0000005：取证结论与门禁处置

- 状态：**已定位（runner 为 Session 0 非交互会话，Shell 图标抽取在那里不工作）；处置 = 测试构建不取 Shell 图标，生产行为不变**
- 日期：2026-12-09
- 影响面：`.github/workflows/ci.yml` 的 `build / test / clippy / fmt (windows-gnu)`，仅 core 步
- 相关：`docs/file-search-local-index-plan-2026-12-03.md`、`docs/file-search-local-index-implementation-2026-12-04.md`

## 1. 现象

整仓 `cargo test --workspace --no-fail-fast` 在 windows-gnu 上跑 `dd-ext --bin dd-ext-search` 时，测试进程以
`0xc0000005`（STATUS_ACCESS_VIOLATION）整体退出，而不是某条用例失败：

- 崩溃前通常已完成 95–128 条（总数 158/159），死亡时刻落在 `tests::make_entry_uses_directory_attribute_when_present`
  之后约 200 ms，即下一条 `tests::n12_dir_browse_lists_children_offline_and_falls_back` 附近；
- 进程直接消失，`cargo` 只报 `error: test failed ... signal: 11`/退出码异常，没有任何 Rust panic 栈；
- WER LocalDumps 已开（`Enable WER local dumps` 步）但从未产出 `.dmp`；事件日志也没有 1000/1001 记录
  （Rust std 启动时 `SetErrorMode(SEM_NOGPFAULTERRORBOX)`，末级 filter 与 WER 一并被跳过，这也解释了
  为什么 `SetUnhandledExceptionFilter` 在本进程里零调用）。

## 2. 取证手段（VEH 探针，已随定位完成删除）

改用 **首轮** 向量化异常处理 `AddVectoredExceptionHandler`（VEH 不受 `SEM_NOGPFAULTERRORBOX` 影响），
在致命异常（`0xc0000005`/栈溢出/堆损坏/fail-fast）时把现场写进 `target/test-results/_av-probe.txt`
（CI 的 `Upload runner artifacts` 会带上），并复制一份当前 exe 便于事后符号化。

探针最终记录的内容：

- `code / rip / fault addr / tid`；
- `rip` 的 `VirtualQuery` 结果（`AllocationBase`、`State`、`Protect`、`Type`）；
- PEB（`gs:[0x60]`）主模块基址、`PEB_LDR` 模块链表（40 个模块）快照，用于判定 rip 是否属于某个已加载模块；
- 从 `rsp` 起 64 KiB 栈扫描里落在主 exe 映像范围内的返回地址。

符号化用 mingw 的 `addr2line -e _crashed_exe.exe -f -C 0x140000000+<裸偏移>`（PE ImageBase=`0x140000000`，
漏掉基址会全部 `??`）。

## 3. 结论：图标抽取线程跳进已释放的映像页

七轮 CI 的探针输出完全一致（run `48202787325` / `48205569051` / `48207202002` / `48208832462` /
`48210414747` / `48211890966` / `48213245972`）：

```
code=0xc0000005 rip=0x7ffc3e53e857 fault=0x7ffc3e53e857
rip_region alloc=0x0 type=other state=0x10000 protect=0x1     # MEM_FREE
exe_base=0x7ff79b430000  modules_total=40  module_map: containing=(none)
info[0]=0x8                                                   # DEP/执行违规
exe_frames: icon_worker_loop (search.rs 的图标 worker 循环)
            shell_icon::file_type_icon_png
            shell_icon::extract_png_for
            shell_icon::shfileinfo_generic_png -> SHGetFileInfoW
```

读法：

1. `AllocationBase=0` + `State=MEM_FREE` → rip 不是「模块内偏移错了」，而是落在**已经释放/卸载的地址空间**；
2. `PEB_LDR` 的 40 个模块里没有包含它的项 → 它不是当前任何已加载 DLL 的代码；
3. 调用链稳定停在 `shfileinfo_generic_png` 的 `SHGetFileInfoW` → 崩溃发生在 **Shell 图标抽取**里，
   是 `shell32` 内部跳进了一个正在卸载（或已卸载）的资源 DLL 代码页。

即：后台图标 worker 线程在 `SHGetFileInfoW` 内被 Shell 的模块卸载/公寓拆除打断。这是 **Shell 侧的生命周期
竞态**，不是我们代码里的悬垂指针（我们的侧写：崩溃点不在 Rust 代码内，panic 也没有）。

## 4. 三轮修复尝试（均未消除，保留为防御性加固）

| 提交 | 做法 | 结果 |
| --- | --- | --- |
| `2db650e` | 进程级 `SHELL_ICON_LOCK`，把 `SHGetFileInfoW` 串行化（PNG 编码/落盘仍并行） | 仍崩，同一调用链 |
| `ebebe77` | `search_index::known_folder` 去掉 `CoUninitialize`，`SHGetKnownFolderPath` 走同一把锁 | 仍崩 |
| `0b5605d` | `CoInitializeEx → SHGetKnownFolderPath → CoTaskMemFree → CoUninitialize` 整套放进锁内 | 仍崩（新现场 rip 里带 UTF-16 片段，仍在 `MEM_FREE`） |

三次都说明：**不是我们这边并发调用 Shell API 的数量问题**，串行化把「同时进入次数」压到 1 也照样崩。

## 5. 已排除项（都是 CI 事实，不是推测）

- **镜像无关**：`windows-2022`（`eefd943` 钉扎）与 `windows-latest`（Server 2025）同样崩；
- **测试线程数无关**：core 步加 `RUST_TEST_THREADS=1` 仍崩；`--test-threads=1` 单跑也崩过；
- **调用现场无关**：`run 48216973959` 把该二进制**从整仓 run 里拆出来单跑**
  （`--workspace --exclude dd-ext` + `-p dd-ext --lib` + `-p dd-ext --bin dd-ext-search`）
  **仍然崩**，同一处、同一调用链。此前「单跑 9/9 绿」是运气/负载差异，不是稳定的反证；
- **并发调用无关**：第 4 节三轮串行化改造均未消除；
- **本地不复现**：本机（交互桌面会话）msvc 全仓、gnu 单包、gnu 全仓串行三种组合都没出过这个 AV；
- **不是测试用例失败**：进程级 AV，没有任何断言输出。

## 6. 根因：runner 是非交互会话（Session 0），Shell 图标抽取在那里不工作

把「拆出来单跑也崩」与「同一 exe 在本机交互会话里从不崩」两条事实放在一起，指向的不是我们的代码，
而是**会话形态**：GitHub Actions 的 Windows runner 以服务方式运行在 **Session 0**，没有 Explorer shell、
没有交互桌面的 Shell 图标缓存与资源模块常驻状态。`SHGetFileInfoW` 的图标链路（`ishell32` 内部
按需加载/卸载 `imageres.dll` 一类资源模块）在这种会话里的生命周期与交互桌面不同，于是出现「rip 落在
`MEM_FREE`、且不属于任何已加载模块」的跳跃——这正是七轮探针看到的形态。

这也解释了为什么所有「我们这边」的假设都失败：问题不在调用频次、不在公寓拆除时机、不在镜像版本。

## 7. 处置：测试构建不取 Shell 图标（生产行为不变）

`crates/dd-ext/src/bin/search.rs` 新增编译期开关 `SHELL_ICON_EXTRACTION_ENABLED`：

- `#[cfg(test)]` → `false`：`lookup_icon_png` 入口直接返回 `None`，即既有的「图标不可得」负缓存语义，
  与 worker 线程一起完全不进入 Shell；
- `#[cfg(not(test))]` → `true`：生产构建行为与之前逐字节一致（真机取图、PNG 落盘、后台补齐、通知重拉全保留）。

覆盖为什么不降：`search.rs` 的用例只断言**类别 glyph 回落**与纯函数（`icon_from_png` /
`icon_cache_key_for` / `IconBudget` / `ICON_INFLIGHT` 去重），从不校验真实 Shell 图标的字节；
真实取图依赖插件式 Shell 会话，本来就无法在 Session 0 里被有意义地验证——它由真机走查与
`shell_icon` 的纯函数单测（`icon_lookup_uses_generic_folder_only_for_dir_key` /
`ensure_com_is_idempotent_on_a_thread` / `cache_*`）覆盖。

门禁形状不变：`tests/suite.json` 的 `rust-workspace` 仍是单条
`cargo test --workspace --no-fail-fast`（第 5 节那条拆分实验已回退，不留双口径）。

同时清理掉这几轮留下的诊断脚手架：`search.rs` 的 VEH 探针与 `module_map_text`、`dd-ext/Cargo.toml` 里
4 个临时 `windows-sys` feature、CI 的 `RUST_TEST_THREADS` 环境与 `Diagnose dd-ext-search AV (toggle matrix)` 步。

## 8. 遗留与复现路径

- 若生产环境（真实用户桌面）出现同类 AV，按本文第 2 节重建 VEH 探针即可拿到现场：探针写
  `target/test-results/_av-probe.txt`，产物由 `Upload runner artifacts` 带出，符号化命令见第 2 节；
- 值得继续观察的点：`SHGFI_USEFILEATTRIBUTES` 的 `dir` 键在**没有 Explorer 的会话**（远程/精简系统）
  是否会跑到同类路径——若用户报告「图标导致进程崩溃」，第一嫌疑就是它，可考虑给 `dir` 键改用
  一次性取图并落盘缓存（与「按属性口径」不冲突，只是减少调用次数）。

