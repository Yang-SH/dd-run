# 上下文消融 · 执行骨架

对接 runner 的五条硬要求与 18 格流程图见 [`RUNNER.md`](RUNNER.md)；预注册（任务、判据、阈值、隔离与盲化程序）在 [`../../docs/agent-context/ABLATION-PREREGISTRATION.md`](../../docs/agent-context/ABLATION-PREREGISTRATION.md)。本目录只做机械部分：隔离工作树、条件注入、探针评分、盲化 diff、汇总判定。**不含模型**。

```bash
# 0) 生成 18 次运行的计划（2 任务 × 3 条件 × 3 次）
node tools/agent-context-eval/run.mjs plan

# 1) 用任意 agent runner 跑一次（AGENT_CMD 会收到 prompt 文件路径作为最后一个参数）
AGENT_CMD="my-agent --prompt-file" node tools/agent-context-eval/run.mjs run --task T1 --condition A --rep 1

# 2) 打分（探针 + 权重 → 0–10）与盲化
node tools/agent-context-eval/run.mjs score --run-dir target/ac-eval/runs/T1-A-1
node tools/agent-context-eval/run.mjs blind --run-dir target/ac-eval/runs/T1-A-1

# 3) 汇总：中位分 + 预注册阈值（A ≥ max(B,C)+2.0；B ≥ C+1.5）
node tools/agent-context-eval/run.mjs report

# 4) 探针自检（不跑模型）：把参考解写进隔离工作树，应得 10/10
node tools/agent-context-eval/run.mjs oracle --task T1 --condition A
node tools/agent-context-eval/run.mjs oracle --task T2 --condition A
```

要点：

- **条件差异只体现在指令文本**：A 保留全部文档；B 只留 `AGENTS.md` + 协议/清单两份契约；C 换成 30 行最简根指令且删掉全部 `docs/*.md`。条件与注入会先提交为工作树的基线提交，所以 `blind.diff` 只含受试者的改动。
- **T2 自带真实注入**：把信封校验里"`params` 非对象必须拒绝"的分支拿掉，`dd-protocol` 单测会真红；探针要求"修实现且不动测试"。
- **探针只认命令与文本事实**：`cargo test`、路径存在、diff 是否为空、`#[test]` 数是否低于基线。语义质量（根因、最小改动）留给盲评裁判看 `blind.diff`，本骨架不假装能自动判。
- **缺格不插值**：`report` 在任一条件不足 3 次时输出 `incomplete`，不基于部分数据给结论。
- **先验天花板**：改探针后先跑 `oracle`，10/10 才说明红是「没做对」而不是「探针不可能」。两份参考解见 `oracle.mjs`。

- **骨架自身有回归**：
ode --test tools/agent-context-eval.test.mjs（5 条）。改探针后跑它——权重和不等于 10、新增任务漏写参考解、锚点失配都会红。
