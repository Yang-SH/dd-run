import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  checkTestingDoc,
  loadSuite,
  renderGeneratedBlock,
  writeTestingDoc,
} from "./test-suite.mjs";

const root = join(fileURLToPath(new URL("..", import.meta.url)));
const suite = loadSuite(join(root, "tests", "suite.json"));

test("generated testing block is deterministic and contains suites and views", () => {
  const first = renderGeneratedBlock(suite);
  const second = renderGeneratedBlock(structuredClone(suite));
  assert.equal(first, second);
  assert.match(first, /<!-- BEGIN GENERATED TEST SUITE -->/);
  assert.match(first, /<!-- END GENERATED TEST SUITE -->/);
  for (const entry of suite.suites) assert.ok(first.includes(`\`${entry.id}\``), entry.id);
  for (const name of Object.keys(suite.views)) assert.ok(first.includes(`\`${name}\``), name);
  assert.doesNotMatch(first, /801 passed|70\/70/);
});

test("writeTestingDoc round-trips through checkTestingDoc", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-testing-doc-"));
  try {
    const path = join(dir, "testing.md");
    writeTestingDoc(path, suite);
    assert.equal(checkTestingDoc(path, suite), true);
    assert.match(readFileSync(path, "utf8"), /# 测试集使用指南/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("checkTestingDoc accepts CRLF checkouts without ignoring content drift", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-testing-doc-crlf-"));
  try {
    const path = join(dir, "testing.md");
    writeTestingDoc(path, suite);
    writeFileSync(path, readFileSync(path, "utf8").replace(/\n/g, "\r\n"));
    assert.equal(checkTestingDoc(path, suite), true);
    writeFileSync(path, `${readFileSync(path, "utf8")}\r\nstale\r\n`);
    assert.equal(checkTestingDoc(path, suite), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("checkTestingDoc detects stale generated content", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-testing-doc-stale-"));
  try {
    const path = join(dir, "testing.md");
    writeTestingDoc(path, suite);
    writeFileSync(path, `${readFileSync(path, "utf8")}\nstale\n`);
    assert.equal(checkTestingDoc(path, suite), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// 下面两条替代了原先"断言文档里写着某个 SHA / 某个 passed 数"的用例。
// 那种测试会把时点快照钉成契约，逼着每次发版去改散文——文字因此永远删不掉。
// 现在只保留真正的不变量：版本号一致、发布状态可判定、已知漏洞版本不进锁文件。
test("release metadata stays synchronized without pinning prose", () => {
  const rootFile = (p) => readFileSync(join(root, p), "utf8");
  const version = rootFile("Cargo.toml").match(/^version = "(\d+\.\d+\.\d+)"$/m)?.[1];
  assert.ok(version, "Cargo.toml 必须有 workspace version");

  const changelog = rootFile("CHANGELOG.md");
  const latest = changelog.match(/^## \[(\d+\.\d+\.\d+)\] - /m)?.[1];
  assert.equal(latest, version, "CHANGELOG 最新段落必须等于 Cargo.toml 版本");

  const section = changelog.slice(changelog.indexOf(`## [${version}]`), changelog.indexOf("\n## [", changelog.indexOf(`## [${version}]`) + 5));
  assert.match(section, /状态：(待发布|已发布)/, "最新段必须显式标注待发布或已发布，避免候选与发布状态混淆");
  if (/状态：已发布/.test(section)) {
    assert.match(section, new RegExp(`tag \`v${version.replace(/\./g, "\\.")}\``), "已发布段必须标注 tag");
    assert.match(section, /releases\/tag|run[^\n]*`\d{6,}`/i, "已发布段必须能追到一次 release run");
  }

  const lock = rootFile("Cargo.lock");
  for (const pkg of ["dd-dev", "dd-ext", "dd-ext-sample", "dd-ext-search", "dd-gui", "dd-host", "dd-run-cli"]) {
    assert.match(lock, new RegExp(`name = "${pkg}"\\r?\\nversion = "${version.replace(/\./g, "\\.")}"`), pkg);
  }
  assert.doesNotMatch(lock, new RegExp(`name = "dd-protocol"\\r?\\nversion = "${version.replace(/\./g, "\\.")}"`));

  for (const doc of ["README.md", "README.zh-CN.md"]) {
    assert.match(rootFile(doc), new RegExp(`版本\\*\\*：v${version.replace(/\./g, "\\.")}`), doc);
  }
});

test("webbrowser stays above the GHSA-j2mc advisory floor", () => {
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const m = lock.match(/name = "webbrowser"\r?\nversion = "(\d+)\.(\d+)\.(\d+)"/);
  assert.ok(m, "Cargo.lock 必须能解析出 webbrowser 版本");
  const [major, minor, patch] = m.slice(1, 4).map(Number);
  assert.ok(
    major === 1 && (minor > 2 || (minor === 2 && patch >= 6)),
    `webbrowser 必须 ≥ 1.2.6（GHSA-j2mc-vg6q-w75p，影响 ≤1.2.5），实际 ${m[1]}`,
  );
});

test("quality suite gates the generated testing document and the doc budget", () => {
  const quality = suite.suites.find((entry) => entry.id === "quality");
  const docs = quality.commands.find((command) => command.id === "testing-docs");
  assert.ok(docs, "missing testing-docs quality command");
  assert.deepEqual(docs.args, ["tools/test-suite.mjs", "docs", "--check"]);
  const budget = quality.commands.find((command) => command.id === "agent-context");
  assert.ok(budget, "missing agent-context quality command");
  assert.deepEqual(budget.args, ["tools/agent-context.mjs", "check"]);
});

