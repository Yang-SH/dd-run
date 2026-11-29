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

test("P2-4 documentation records canonical goldens and the all-green fourth CI run", () => {
  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  const implementationSection = implementation.slice(
    implementation.indexOf("### P2-4 三类快照测试"),
    implementation.indexOf("### P2-3 N13/N15"),
  );
  assert.match(implementationSection, /c0aaa0d/);
  assert.match(implementationSection, /已随 `216f131` 推送/);
  assert.match(implementationSection, /`34a3107`/);
  assert.match(implementationSection, /`46226703221`/);
  assert.match(implementationSection, /10\/10/);
  assert.doesNotMatch(implementationSection, /尚未推送/);

  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const checklistSection = checklist.slice(
    checklist.indexOf("### 3.15 P2-4"),
    checklist.indexOf("### 3.16 P2-3"),
  );
  assert.match(checklistSection, /c0aaa0d/);
  assert.match(checklistSection, /已随 `216f131` 推送/);
  assert.match(checklistSection, /`34a3107`/);
  assert.match(checklistSection, /`46226703221`/);
  assert.match(checklistSection, /10\/10/);
  assert.doesNotMatch(checklistSection, /尚未推送/);

  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  assert.match(checklist, /\*\*版本\*\*：v1\.63/);
  assert.match(index, /未完善事项清单-2026-10-25\.md`\]\([^)]*\) \| 生效中（v1\.63/);
});

test("quality suite gates the generated testing document", () => {
  const quality = suite.suites.find((entry) => entry.id === "quality");
  const docs = quality.commands.find((command) => command.id === "testing-docs");
  assert.ok(docs, "missing testing-docs quality command");
  assert.deepEqual(docs.args, ["tools/test-suite.mjs", "docs", "--check"]);
});
