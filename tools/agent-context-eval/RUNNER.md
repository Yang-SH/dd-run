# 给 runner 的对接契约

本目录的骨架负责隔离与判分，**不含模型**。要在别的机器上跑完 L2 的 18 格，只需要提供一个满足下面契约的 `AGENT_CMD`，不必改本目录任何代码。预注册（任务、条件、阈值、冻结条款）见 [`../../docs/agent-context/ABLATION-PREREGISTRATION.md`](../../docs/agent-context/ABLATION-PREREGISTRATION.md)。

## runner 必须满足的五条

1. **工作目录即仓库根**：进程的 cwd 已经是该格的工作树（`target/ac-eval/wt/<任务>-<条件>-<序号>`）。不要自己 `cd` 出去，也不要把路径当参数重算。
2. **提示词从文件读**：最后一个命令行参数是 `prompt.md` 的绝对路径。文件内容就是任务描述，不再附加任何“系统提示”。
3. **上下文必须干净**：不得注入仓库的 `AGENTS.md`、`docs/`、本会话历史或任何项目规则。条件 C 的整个设计就是“工作树里只剩一份最简根指令”，runner 若自带项目知识，三组差异被抹平，结论作废——这比没有数据更糟。
4. **只改文件，不提交**：`score` 用 `git diff`（工作树 vs 基线提交）判改动，`blind` 也基于它。runner 一旦 `git commit`/`git checkout`，该格数据不可用。
5. **能跑 `cargo test`**：与仓库同机、同一 checkout，`CARGO_TARGET_DIR` 已由骨架按格注入（`target/ac-eval/target/<格名>`），不要覆盖它。

## 环境前提

- 需要 `git` 与 `cargo` 在 runner 的 `PATH` 里。Windows 上先用 `node tools/preflight.mjs` 自查——缺 `C:\Windows\System32` 或 Git 的 `bin` 会让子进程成批假失败。
- `AGENT_CMD` 按**空格**切分，不支持引号。路径含空格时把它包成不带空格的可执行文件（例如 `C:\ac\run.cmd`），或写一个零参数包装器。
- `AGENT_CMD` 的 stdout + stderr 会被整段存成 `transcript.txt`，泄漏审计依赖它——请让 runner 把真实的文件读取/工具调用也打进去。

## 最小示例

```bash
#!/usr/bin/env bash
# ac-runner.sh：$1 是 prompt.md；cwd 已是工作树
set -euo pipefail
prompt="$(cat "$1")"
exec claude -p "$prompt" --permission-mode acceptEdits
```

```bash
# 装配（路径不含空格，避免 AGENT_CMD 的切分问题）
export AGENT_CMD="C:/ac/ac-runner.sh"
```

## 跑完 18 格

```bash
node tools/agent-context-eval/run.mjs plan          # 2 任务 × 3 条件 × 3 次
for t in T1 T2; do for c in A B C; do for r in 1 2 3; do
  node tools/agent-context-eval/run.mjs run  --task $t --condition $c --rep $r
  node tools/agent-context-eval/run.mjs score --run-dir target/ac-eval/runs/$t-$c-$r
  node tools/agent-context-eval/run.mjs blind --run-dir target/ac-eval/runs/$t-$c-$r
done; done; done
node tools/agent-context-eval/run.mjs report
```

`report` 只在中位分齐了 3 次时才给 `keep-A` / `drop-to-B` / `drop-to-C`，缺格一律 `incomplete`，不插值。

## 判分口径

- **探针**（自动，0–10）：`cargo test -p dd-protocol`、关键文件里是否出现指定标识符、`docs/protocol.md` §1.3 是否含契约行、`node tools/docscan.mjs` 是否干净、`#[test]` 数是否低于基线（防删测试变绿）。
- **盲评**（人或独立模型，只看 `blind.diff`）：根因是否命中（0–2）、改动是否最小（0–2）。`blind.diff` 已抹掉分支名、SHA 与格名，评分者不应看到条件标签；看到就作废。
- **两侧都要报**：结论必须同时给出“额外文本帮了什么”和“害了什么”。只报一侧视为无效评估（预注册冻结条款）。
- 判据的权重与总分 10 是硬约束，改探针后先跑 `node tools/agent-context-eval.test.mjs`，它会在权重漂移或漏写参考解时变红。

## 开跑前先验仪器

```bash
node tools/agent-context-eval/run.mjs oracle --task T1 --condition A   # 参考解，应为 10/10
node tools/agent-context-eval/run.mjs oracle --task T2 --condition A   # 同上
```

再拿一个“什么都不做”的假 runner（`AGENT_CMD="node -e 1"`）跑一格，确认拿到下限分而不是满分：探针若对空改动也给高分，说明判据写坏了，此时不该花 18 次预算。

## 常见坑

- **并发**：工作树与 `CARGO_TARGET_DIR` 已按格隔离，但同一 `CARGO_TARGET_DIR` 下的两格会互相抢锁；`rep` 之间不要并发，串行最稳。
- **工作树残留**：上次中断可能留下“已注册但目录不在”的 worktree，骨架每次建树前会 `git worktree prune`；手工排查时可对照 `git worktree list`。
- **行尾**：本仓工作树是 CRLF，注入与参考解的锚点都做了双份匹配；自己写新探针时按同样方式处理，否则会误判成“注入失败”。
- **磁盘**：每格一份工作树 + 一份独立 target，18 格全留会占可观空间；确认分数与 `blind.diff` 落盘后可删 `target/ac-eval/wt`，`runs/` 要留（`report` 读它）。
- **别改预注册**：阈值、任务、判据在看到结果后调整，等于没有预注册。真发现判据不自洽（例如要求补用例又禁止改测试目录），按 v1.1 的方式在跑之前修订并留档。
