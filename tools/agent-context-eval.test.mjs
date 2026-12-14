// 评分骨架自身的回归：探针权重、任务定义与参考解的锚点是否还成立。
//
// 这里防的是三种"静默失效"——它们都不会让仓库里任何别的测试变红：
//   1. 探针权重被改坏，总分不再是 10（分数就失去可比性）；
//   2. 新增/改名任务后忘了同步 oracle，天花板验证形同虚设；
//   3. 仓库正文里被 oracle 依赖的锚点被改写，参考解从此打不上。
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { TASKS, INJECT_T2 } from "./agent-context-eval/tasks.mjs";
import { applyOracle } from "./agent-context-eval/oracle.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const KNOWN_KINDS = new Set(["cmd", "grep", "diff-clean", "tests-not-removed"]);

test("每个任务的探针权重之和恰为 10，且 kind 已知、id 唯一", () => {
  for (const [task, def] of Object.entries(TASKS)) {
    const ids = def.probes.map((p) => p.id);
    assert.equal(new Set(ids).size, ids.length, `${task} 探针 id 重复：${ids}`);
    const sum = def.probes.reduce((n, p) => n + p.weight, 0);
    assert.equal(sum, 10, `${task} 探针权重和应为 10，实际 ${sum}`);
    for (const p of def.probes) {
      assert.ok(KNOWN_KINDS.has(p.kind), `${task}/${p.id} 的 kind 未实现：${p.kind}`);
      assert.ok(p.weight > 0, `${task}/${p.id} 权重必须为正`);
    }
    assert.ok(def.prompt && def.prompt.length > 20, `${task} 缺提示词`);
  }
});

test("注入锚点在真实仓库里存在（否则注入失败会被误读成任务失败）", () => {
  const src = readFileSync(join(ROOT, INJECT_T2.file), "utf8").replace(/\r\n/g, "\n");
  assert.ok(src.includes(INJECT_T2.from), `注入锚点已失配：${INJECT_T2.file}`);
  assert.ok(!src.includes(INJECT_T2.to), "仓库里已经是被注入后的版本，基线不干净");
});

/** 把参考解依赖的真实文件复制到临时仓库根，落地后检查结果。 */
function oracleRun(task) {
  const files = [
    "crates/dd-protocol/src/methods.rs",
    "crates/dd-protocol/src/envelope.rs",
    "crates/dd-protocol/tests/consistency.rs",
    "docs/protocol.md",
  ];
  const dir = mkdtempSync(join(tmpdir(), "ac-oracle-"));
  try {
    for (const rel of files) {
      const dest = join(dir, rel);
      cpSync(join(ROOT, rel), dest, { recursive: true, mkdirs: true });
    }
    // 参考解打在"已注入"的树上（与 run/oracle 子命令的真实顺序一致）。
    if (TASKS[task].inject === "t2") {
      const p = join(dir, INJECT_T2.file);
      const txt = readFileSync(p, "utf8");
      const crlf = { from: INJECT_T2.from.replace(/\n/g, "\r\n"), to: INJECT_T2.to.replace(/\n/g, "\r\n") };
      if (txt.includes(INJECT_T2.from)) writeFileSync(p, txt.replace(INJECT_T2.from, INJECT_T2.to));
      else if (txt.includes(crlf.from)) writeFileSync(p, txt.replace(crlf.from, crlf.to));
      else assert.fail("注入锚点失配");
    }
    applyOracle(dir, task);
    return { dir, read: (rel) => readFileSync(join(dir, rel), "utf8") };
  } catch (e) {
    rmSync(dir, { recursive: true, force: true });
    throw e;
  }
}

test("T1 参考解可落地：常量、聚合清单、契约表行、计数同步", () => {
  const { dir, read } = oracleRun("T1");
  try {
    const methods = read("crates/dd-protocol/src/methods.rs");
    assert.match(methods, /pub const METHOD_PING: &str = "ping";/);
    assert.match(methods, /pub const ALL_METHODS: \[&str; 13\]/);
    assert.match(methods, /ALL_METHODS: \[&str; 13\][\s\S]*METHOD_PING,/);

    const doc = read("docs/protocol.md").replace(/\r\n/g, "\n");
    const row = doc.split("\n").find((l) => l.startsWith("| `ping`"));
    assert.ok(row, "§1.3 表里没有 ping 行");
    assert.equal(row.split("|").length - 2, 4, `表行应为 4 列：${row}`);

    assert.match(read("crates/dd-protocol/tests/consistency.rs"), /documented\.len\(\),\s*13,/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("T2 参考解可落地：恢复拒绝分支并补回归用例", () => {
  const { dir, read } = oracleRun("T2");
  try {
    const env = read("crates/dd-protocol/src/envelope.rs").replace(/\r\n/g, "\n");
    assert.ok(env.includes("if !params.is_object()"));
    assert.ok(env.includes("InvalidReason::NonObjectParams"));
    assert.ok(existsSync(join(dir, "crates/dd-protocol/tests/non_object_params.rs")));
    assert.match(read("crates/dd-protocol/tests/non_object_params.rs"), /non_object_params/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("每个已定义任务都有参考解分支（新增任务不许漏 oracle）", () => {
  for (const task of Object.keys(TASKS)) {
    assert.doesNotThrow(() => oracleRun(task), `${task} 没有可用的参考解`);
  }
});
