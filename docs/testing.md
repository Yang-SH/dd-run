# 测试集使用指南

> 状态：生效中 ｜ 版本：v1.2 ｜ 最后更新：2026-11-30
> 关联：[CONTRIBUTING.md](../CONTRIBUTING.md) · [INDEX.md](./INDEX.md) · [suite.json](../tests/suite.json)

<!-- BEGIN GENERATED TEST SUITE -->

## 快速开始

```bash
node tools/test-suite.mjs validate
node tools/test-suite.mjs list
node tools/test-suite.mjs dry-run pr-windows --platform windows
node tools/test-suite.mjs run quality --platform windows
node tools/test-suite.mjs run core --platform windows
node tools/test-suite.mjs run cli-integration --platform windows
node tools/test-suite.mjs run deps --platform linux
node tools/test-suite.mjs run visual --platform windows
node tools/test-suite.mjs docs --check
```

Linux/macOS 将 `--platform` 替换为 `linux` 或 `macos`。带副作用的验收必须显式传入 `--accept-side-effects`。
`run` 的命令套件平台必须与宿主一致；跨平台规划使用 `dry-run`。
CI 的 dependencies 与 snapshot job 分别通过 `deps` 与 `visual` 套件执行；`visual` 的 `UPDATE_SNAPSHOTS` 由 CI job 显式提供。
锁目录存在即视为占用；runner 不自动删除未知、残缺或 owner 已非活跃的锁，确认无运行实例后可人工清理。

## 状态与退出码

| 状态 | 含义 | 退出码 |
|---|---|---|
| `PASS` | 实际执行且全部判据通过 | 0 |
| `FAIL` | 实际执行但功能、性能或产物判据失败 | 1 |
| `BLOCKED` | 前置、平台或环境不满足 | 1 |
| `INVALID` | 配置、证据或执行方法无效 | 1 |
| `NOT_APPLICABLE` | 注册表明确声明的平台不适用 | 0 |
| `OBSERVED` | 观察项，不计入通过数 | 0 |
| `MANUAL` | 待人工执行，不计入通过数 | 1 |

runner 自身配置错误（含未知或重复参数）退出码为 `2`。显式选中的套件出现 `FAIL/BLOCKED/INVALID/MANUAL` 时均为 `1`。
`workflow` 套件在本地 runner 返回 `BLOCKED`；`manual` 套件返回 `MANUAL`，两者都不会自动执行。
命令超时记为 `FAIL`；`SIGINT`/`SIGTERM` 取消记为 `BLOCKED`，停止后续套件、清理子进程并释放锁。
POSIX 运行期持续追踪后代，并通过继承的运行标记识别 reparent 后的 `detached` 后代；进程表不可用时会显式记录未验证清理。stdout/stderr 按 UTF-8 流式解码后写入产物。

## 套件

| ID | 类型 | required | 平台 | 副作用 | 需求/质量引用 |
|---|---|---|---|---|---|
| `quality` | command | 是 | windows/linux/macos | 否 | — |
| `deps` | command | 是 | linux | 否 | — |
| `rust-workspace` | command | 是 | windows/linux/macos | 否 | ci:workspace-test |
| `node-tools` | command | 是 | windows/linux/macos | 否 | ci:node-tool-tests |
| `cli-integration` | command | 是 | windows/linux/macos | 否 | — |
| `visual` | command | 是 | windows | 否 | altrun:P2-4 |
| `search-acceptance` | command | 否 | windows | 是 | search:A-33-05, search:A-33-06, search:A-33-07, search:A-33-10 |
| `gui-acceptance` | manual | 否 | windows | 是 | walkthrough:A19, stability:V-14 |
| `bench` | workflow | 否 | linux | 否 | — |
| `fuzz` | workflow | 否 | linux | 否 | — |
| `release` | workflow | 否 | windows/linux/macos | 是 | — |

## 视图

| 视图 | 继承 | 套件 |
|---|---|---|
| `core` | — | rust-workspace, node-tools |
| `integration` | — | cli-integration |
| `acceptance` | — | search-acceptance, gui-acceptance |
| `pr-common` | — | quality, rust-workspace, node-tools, cli-integration |
| `pr-windows` | pr-common | visual |
| `pr-linux` | pr-common | deps |
| `pr-macos` | pr-common | — |
| `full` | — | quality, deps, rust-workspace, node-tools, cli-integration, visual |

## 产物与复现

每次运行写入 `target/test-results/<run-id>/`：

- `summary.json`：选择、请求平台、真实 `hostPlatform`、套件 `suites`、命令 `results`、同源 Git 溯源（commit/tree/dirty）、CI 声明 `ciCommit` 与一致性 `provenanceMatches`（无 CI 声明时为 `null`）、退出码和原始输出。
- `junit.xml`：命令级 JUnit，不伪装成逐测试函数解析。
- `*.stdout.log` / `*.stderr.log`：子进程原始日志。
- `SHA256SUMS`：除自身外目录内全部产物的 SHA256 校验清单。

注册表源为 `tests/suite.json`；本文件由 `node tools/test-suite.mjs docs --write` 生成，CI 使用 `docs --check` 检查漂移。
自定义 `--artifacts-dir` 必须为空；非空时按配置错误退出 `2`，不删除或覆盖旧文件。

<!-- END GENERATED TEST SUITE -->
