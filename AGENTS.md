# AGENTS.md

> 给编码智能体的**根指令**。只放自动化抓不到的东西——能判定的规则都已经是门禁：
> `node tools/test-suite.mjs run quality --platform <p>`（build/fmt/clippy/docscan/agent-context）、
> `run core`、`run cli-integration`、`node tools/docscan.mjs`、`node tools/agent-context.mjs check`。
> 本文件预算 3 KB，超了 CI 会红（`R-ROOT-1`）。文档地图见 [`docs/INDEX.md`](docs/INDEX.md)。

## 环境（Windows 本机）

- **工具链**：`rust-toolchain.toml` 钉的频道在 Windows 上解析为 msvc 宿主，而本机没有 VS 链接器。
  一律用 `cargo +stable-x86_64-pc-windows-gnu <cmd>`；出包/真机构建还需完整 mingw-w64 的 `bin` 在 `PATH` 前（`tools/package.sh` 依赖）。
- **`PATH` 必须含 `C:\Windows\System32` 与 Git 的 `bin`/`usr/bin`**：缺前者会让超时用例假失败，缺后者会让 Node 侧 `bash` 用例成批假失败。`node tools/preflight.mjs` 会先替你查（WARN 不拦构建，只解释假失败）。
- **本地 UI 自动化/截图**：`DDRUN_STAY_VISIBLE=1` 启动宿主 → 面板常驻可见（不 cloak 到屏外、失焦不隐藏），默认关闭。
- **自建包**：同版本重建会被钉扎哈希判成「疑似被替换」→ `DDRUN_TRUST_REBUILT=1` 启动即重钉（默认 fail-closed）。
- **行尾按文件现状保留**（`i/lf w/crlf`）。批量改源码走字节级替换；改完用 `git ls-files --eol` 与 `git diff --numstat`（增删对称）确认没有整文件行尾翻转。
- **`gh` 在 `C:\Program Files\GitHub CLI\gh.exe`，且要求 Git 在 `PATH`**：否则 `gh pr create` 报 `unable to find git executable`。当前会话的 `PATH` 里 `C:\Program Files\Git\cmd` 要显式加。

## 验证

- **三关全绿 ≠ 出得了包**：debug 门禁不覆盖 release-only 编译错误。发版、体积、性能结论只能来自 `bash tools/package.sh` 的产物。
- **假绿两处**：`roundtrip` 的集成用例在找不到 `dd-ext-sample.exe` 时打印 SKIP 后 return（用 `-- --nocapture` 核）；`cargo test` 的 `Os error 231` 批次是环境限制，不是回归。
- 改行为 → 同步冻结契约（`docs/protocol.md` / `docs/manifest-schema.md`）与 `CHANGELOG.md`；契约一致性由 `crates/*/tests/doc_contract.rs` 与 `dd-protocol/tests/consistency.rs` 断言。

## 纪律

- `main` 有分支保护：**只走 PR**，不直推、不强推。
- **零新增依赖**（`Cargo.lock` 不动）；确需引入时在 PR 里写理由与体积影响。
- 文档只写"现在要照着做/验收"的内容：不写测试计数、体积、SHA、行数（`R-DRIFT-1` 拒绝）；方案落地即移入 `docs/archive/`（`R-ARCH-1` 拒绝留在 `docs/` 根）。
