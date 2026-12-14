// agent-context 门禁的回归测试：每条规则都要"能红"才可信。
// 用临时夹具目录（AGENT_ROOT）跑真实子进程，避免把规则测成摆设。
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const SCRIPT = resolve(fileURLToPath(import.meta.url), "..", "agent-context.mjs");

function fixture(files) {
  const dir = mkdtempSync(join(tmpdir(), "ac-"));
  for (const [rel, body] of Object.entries(files)) {
    const p = join(dir, rel);
    mkdirSync(join(p, ".."), { recursive: true });
    writeFileSync(p, body);
  }
  return dir;
}

function run(dir) {
  try {
    const out = execFileSync(process.execPath, [SCRIPT, "check"], {
      env: { ...process.env, AGENT_ROOT: dir },
      encoding: "utf8",
    });
    return { code: 0, out };
  } catch (e) {
    return { code: e.status, out: `${e.stdout || ""}${e.stderr || ""}` };
  }
}

const BASE = {
  "AGENTS.md": "# AGENTS\n\n只放自动化抓不到的东西。\n",
  "README.md": "> **版本**：v0.4.4\n",
  "CONTRIBUTING.md": "# 贡献\n",
  "Cargo.toml": '[workspace.package]\nversion = "0.4.4"\n',
  "docs/INDEX.md": "# 索引\n\n| [`protocol.md`](./protocol.md) | 已冻结 | 契约 |\n",
  "docs/protocol.md": "# 协议\n",
};

test("合规夹具通过", () => {
  const dir = fixture(BASE);
  const r = run(dir);
  assert.equal(r.code, 0, r.out);
  rmSync(dir, { recursive: true, force: true });
});

test("R-ROOT-1：AGENTS.md 超过 3 KB 即失败", () => {
  const dir = fixture({ ...BASE, "AGENTS.md": "# AGENTS\n\n" + "x".repeat(4000) + "\n" });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-ROOT-1/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-DRIFT-1：写死测试计数即失败", () => {
  const dir = fixture({ ...BASE, "docs/protocol.md": "# 协议\n\n实跑 745 passed / 0 failed。\n" });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-DRIFT-1/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-INDEX-1：docs 下未登记文档即失败", () => {
  const dir = fixture({ ...BASE, "docs/orphan.md": "# 孤儿\n" });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-INDEX-1/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-ARCH-1：已落地方案留在 docs 根即失败", () => {
  const dir = fixture({
    ...BASE,
    "docs/INDEX.md": "# 索引\n\n| [`plan.md`](./plan.md) | 已落地 | 方案 |\n",
    "docs/plan.md": "# 方案\n",
  });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-ARCH-1/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-DRIFT-2：README 版本与 Cargo.toml 不一致即失败", () => {
  const dir = fixture({ ...BASE, "README.md": "> **版本**：v0.3.0\n" });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-DRIFT-2/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-BUDGET-1：单文档超预算即失败（归档不受限）", () => {
  const dir = fixture({
    ...BASE,
    "docs/INDEX.md": "# 索引\n\n| [`protocol.md`](./protocol.md) | 已冻结 | 契约 |\n| [`big.md`](./big.md) | 生效中 | 大文件 |\n",
    "docs/big.md": "# 大\n\n" + "y".repeat(70 * 1024) + "\n",
    "docs/archive/old.md": "# 旧\n\n" + "z".repeat(200 * 1024) + "\n",
  });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-BUDGET-1/);
  assert.doesNotMatch(r.out, /docs\/archive\/old\.md/);
  rmSync(dir, { recursive: true, force: true });
});

test("R-REF-2：search-file 的 §N 指向不存在的章节即失败（含归档目标）", () => {
  const dir = fixture({
    ...BASE,
    "docs/INDEX.md": "# 索引\n\n| [`protocol.md`](./protocol.md) | 已冻结 | 契约 |\n| [`search-file.md`](./search-file.md) | 生效中 | 文件搜索 |\n",
    "docs/search-file.md": "# 搜索\n\n## 1. 结论\n\n见 §1 与 [§9（归档）](./archive/history.md)。\n",
    "docs/archive/history.md": "# 历史\n\n## 9. 旧事\n\n### 9.1 细节\n",
  });
  const ok = run(dir);
  assert.equal(ok.code, 0, ok.out);

  const bad = fixture({
    ...BASE,
    "docs/INDEX.md": "# 索引\n\n| [`protocol.md`](./protocol.md) | 已冻结 | 契约 |\n| [`search-file.md`](./search-file.md) | 生效中 | 文件搜索 |\n",
    "docs/search-file.md": "# 搜索\n\n## 1. 结论\n\n见 §9.9。\n",
  });
  const r = run(bad);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-REF-2/);
  rmSync(dir, { recursive: true, force: true });
  rmSync(bad, { recursive: true, force: true });
});

test("R-ARCH-2：根指令不得把智能体送进归档", () => {
  const dir = fixture({
    ...BASE,
    "AGENTS.md": "# AGENTS\n\n先读 [旧方案](docs/archive/old.md)。\n",
    "docs/archive/old.md": "# 旧\n",
  });
  const r = run(dir);
  assert.equal(r.code, 1);
  assert.match(r.out, /R-ARCH-2/);
  rmSync(dir, { recursive: true, force: true });
});
