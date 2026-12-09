# `dd-ext-search` 测试进程 0xc0000005：取证结论与门禁处置

- 状态：**已定位到崩溃点、根因未证实；门禁已按「隔离该二进制」收口**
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
- **单跑不复现**：`cargo test -p dd-ext --bin dd-ext-search`（默认线程/串行）、直接跑构建出的 exe
  （4/6 线程、全量/6 条/152 条对照）连续 9 次以上全绿；
- **本地不复现**：本机 msvc 全仓、gnu 单包、gnu 全仓串行三种组合都没出过这个 AV；
- **不是测试用例失败**：进程级 AV，没有任何断言输出。

## 6. 门禁处置：Windows 上把该二进制拆出来单跑

`tests/suite.json` 的 `rust-workspace` 在 Windows 上改为三条命令（Linux/macOS 不变）：

1. `cargo test --workspace --no-fail-fast --exclude dd-ext`
2. `cargo test -p dd-ext --lib --no-fail-fast`
3. `cargo test -p dd-ext --bin dd-ext-search --no-fail-fast`

覆盖不降：`dd-ext` 只有 `src/bin/search.rs` 带测试（68 条），其余 bin 是 0 条；拆开后 lib 与 search bin 的
用例一条不少，唯一的差别是 search 的测试进程不再与整仓其它测试二进制共享同一次 `cargo test` 调用现场。

同时清理掉这几轮留下的诊断脚手架：`search.rs` 的 VEH 探针与 `module_map_text`、`dd-ext/Cargo.toml` 里
4 个临时 `windows-sys` feature、CI 的 `RUST_TEST_THREADS` 环境与 `Diagnose dd-ext-search AV (toggle matrix)` 步。

## 7. 遗留与复现路径

- 崩溃本身登记为**已知问题**：根因在 `shell32` 的模块卸载时序，触发条件与「整仓测试套件同时跑很多测试
  二进制」这一现场相关，尚未构造出最小复现；
- 若再次出现（拆开跑也崩），按本文第 2 节重建 VEH 探针即可拿到同类现场：探针写
  `target/test-results/_av-probe.txt`，产物由 `Upload runner artifacts` 带出，符号化命令见第 2 节；
- 下一层要问的问题：`SHGetFileInfoW` 的 `SHGFI_USEFILEATTRIBUTES` 路径是否会加载/卸载 `imageres.dll`
  一类资源模块；若确认，可考虑在 worker 里改用「文件夹图标只取一次并缓存」的策略绕开重复的 Shell 调用
  （与 2026-12-07 定的「按属性口径」有冲突，需先定方案）。
