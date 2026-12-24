# 贡献指南

> 语言：中文为主（与仓库文档一致）；提交信息用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/)（`feat:` / `fix:` / `docs:` / `ci:` / `refactor:` …，CHANGELOG 由提交历史归类）。

## 环境搭建

1. 安装 Rust（任意近期版本即可）——仓库根的 `rust-toolchain.toml` 会自动钉扎 **1.95.0**（即 `rust-version` MSRV），clone 后首次 `cargo` 命令触发自动安装，无需手动步骤。
2. Linux / macOS：clone 后 `cargo test` 开箱即用（CI 同款命令；§5.7 起 `config.toml` 不再钉扎 build.target，构建直接用宿主三元组）。
3. **Windows 本地日常构建**需要 gnu 宿主工具链覆盖（默认按 channel 解析出的 msvc 工具链无链接器——本机未装 VS Build Tools；与 CI Windows job 同款变量）：

   ```bash
   rustup toolchain install stable-x86_64-pc-windows-gnu
   RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu cargo build
   # 或等价的 cargo +stable-x86_64-pc-windows-gnu build
   ```

   **但 `rustup` 的 `rust-mingw` 组件不等于可链接的 mingw-w64**：它的 `self-contained` 目录只有 `as` / `dlltool` / `ld` / `gcc` 驱动，没有 `crt2.o`、`crtbegin.o`，也没有 `cc1`。表现是任何一次真实链接（含 `cargo build` 时的 build script）都报 `ld: cannot find crt2.o` / `cannot find -lkernel32`，`cc1: No such file or directory`。**本机出包或跑真机构建时**需再准备一份完整 mingw-w64，并把它的 `bin` 放在 `PATH` 前面：

   ```bash
   export PATH=/g/mingw64/bin:/c/Users/<你>/.cargo/bin:$PATH
   bash tools/package.sh          # 或 cargo +stable-x86_64-pc-windows-gnu build
   ```

   CI 的 Windows runner 预装 mingw-w64，因此这条只影响本地。

4. **要跑真机 / 手动走查**时用 `cargo dev`（`cargo +stable-x86_64-pc-windows-gnu dev`），它构建 `dd-run` + `dd-ext-search` 之后把 sidecar 与清单同步进 `target/<profile>/extensions.d/`：

   ```bash
   cargo dev              # 构建 + 同步（默认动作）
   cargo dev --no-build   # 只同步，不构建
   ```

   Cargo 没有构建后钩子，`build.rs` 只能看见上一轮产物，所以「构建完自动拷贝」被收进这个入口；纯 `cargo build` 不会动 `extensions.d`。sidecar 字节一变，信任台账里钉的哈希就失配，宿主首次拉起会判「待批准」——设置页「扩展」点一次允许即可（重新进入该栏会自动刷新判定）。


## 测试入口（与 CI 同一注册表）

统一入口为 `node tools/test-suite.mjs`，完整说明见 [`docs/testing.md`](docs/testing.md)。

```bash
node tools/test-suite.mjs validate
node tools/test-suite.mjs run quality --platform windows
node tools/test-suite.mjs run core --platform windows
node tools/test-suite.mjs run cli-integration --platform windows
node tools/test-suite.mjs docs --check
```

Linux/macOS 将 `--platform` 替换为 `linux` 或 `macos`。`quality` 覆盖 build、fmt、clippy 与文档生成检查；docscan 目前仅 Windows 执行。`core` 覆盖 Rust 与 Node；`cli-integration` 覆盖 conformance、roundtrip 和脚手架（脚手架仅 Linux）。

注意：上述门禁均为 debug profile——**「全绿」≠「出得了包」**，交付/发布/体积测量前实跑 `bash tools/package.sh`。

**Windows 上跑门禁别把 `PATH` 清空**：先跑 `node tools/preflight.mjs`——它会检查 `C:\Windows\System32` 与 Git 的 `bin`/`usr\bin` 是否在位。缺 System32 会让 `run_capture_timeouts_long_command`（`cmd /C ping`）假失败；缺 Git bash 会让 Node 侧的 `package-toolchain`、`cli 产物溯源` 成批假失败。这两类是环境问题，不是回归。

修改 `tests/suite.json` 或测试文档后，运行 `node tools/test-suite.mjs docs --write` 重新生成说明；CI 用 `--check` 严格比对。文档本身的门禁是 `node tools/docscan.mjs` 与 `node tools/agent-context.mjs check`。

## 仓库纪律

- **`Cargo.lock` 零新增**：不加新依赖；确需引入时在 PR 说明理由与体积影响。
- **行尾按文件现状保留**：仓库无 `.gitattributes`，不要批量转换行尾；修改现有文件时保持原样，新增文件先参照同类文件。`git diff` 出现整文件重写时先用 `git ls-files --eol` 判断是否为行尾翻转。
- **单测摆放**：单元测试放同级 `tests.rs`（生产文件内只写 `#[cfg(test)] mod tests;`，不在生产文件里内联测试函数）；同一模块按平台分臂的测试命名为 `tests_windows.rs` / `tests_unix.rs`（顶层用 `mod tests;` 挂载；嵌在 `#[cfg] mod sys` 内时写 `mod tests { include!("…/tests_*.rs"); }`）；集成测试留在 `crates/*/tests/`。
- **文档同步**：`docs/INDEX.md` 是全部文档的唯一导航；行为变更须同步对应契约文档（`docs/protocol.md` / `docs/manifest-schema.md`）与 `CHANGELOG.md`（只加新条目，历史条目不改）。
- **扩展开发**：见 `docs/extensions.md` 与 `examples/python-minimal/`；清单 schema 见 `docs/manifest-schema.md`，协议见 `docs/protocol.md`。

## 提交 / PR

- 提交信息：Conventional Commits，主题行一句话说清「做了什么、为什么」。
- PR 保证三关全绿；涉及发布产物（`tools/package.sh`、`release.yml`）的改动请说明对产物集合 / 体积的影响。
- 安全相关问题**不要**走公开 issue——见 [SECURITY.md](./SECURITY.md)。
