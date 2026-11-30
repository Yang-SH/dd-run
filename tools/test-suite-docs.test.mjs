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
  assert.match(implementationSection, /Ctrl\+3–8/);
  assert.match(implementationSection, /无法进入真实 IME 组词态/);
  assert.match(implementationSection, /GitHub 受控目标隐藏态触发已通过/);
  assert.match(implementationSection, /单屏离屏位置 clamp/);
  assert.match(implementationSection, /副屏拖拽/);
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
  assert.match(checklistSection, /Ctrl\+3–8/);
  assert.match(checklistSection, /无法进入真实 IME 组词态/);
  assert.match(checklistSection, /GitHub 受控目标隐藏态触发已通过/);
  assert.match(checklistSection, /单屏离屏位置 clamp/);
  assert.match(checklistSection, /副屏拖拽/);
  assert.doesNotMatch(checklistSection, /尚未推送/);

  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  assert.match(checklist, /\*\*版本\*\*：v1\.70/);
  assert.match(index, /未完善事项清单-2026-10-25\.md`\]\([^)]*\) \| 生效中（v1\.70/);
});

test("P2-2 documentation records the interrupted observation and reused PID", () => {
  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  assert.match(checklist, /PID `8176` 已被 `WorkBuddy\.exe` 复用/);
  assert.match(checklist, /连续七日时钟中断/);
  assert.match(implementation, /PID `8176` 已被 `WorkBuddy\.exe` 复用/);
  assert.match(implementation, /连续七日时钟中断/);
});

test("disabled System/Bookmarks and N15 are removed from current acceptance debt", () => {
  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const currentTasks = checklist.slice(
    checklist.indexOf("### 1.1 当前剩余任务总表"),
    checklist.indexOf("### 1.2 安全执行约束"),
  );
  assert.doesNotMatch(currentTasks, /N7\/N9/);
  assert.doesNotMatch(currentTasks, /N7[^\n]*N9[^\n]*待 VM/);
  const disabledDebt = checklist.slice(
    checklist.indexOf("### 3.17 System/Bookmarks 停用收口"),
    checklist.indexOf("## 4. 三、执行中方案余批"),
  );
  assert.match(disabledDebt, /N7\/N9[^\n]*不适用/);
  assert.match(currentTasks, /P2-8[^\n]*5 个已启用内置/);
  assert.doesNotMatch(currentTasks, /\*\*P2-3/);
  const conclusion = checklist.slice(0, checklist.indexOf("### 1.1 当前剩余任务总表"));
  assert.doesNotMatch(conclusion, /N3 Chrome[^\n]*条件保留/);
  assert.match(conclusion, /15 条执行任务登记：P0 0 条、P1 9 条、P2 6 条/);
  assert.match(conclusion, /P2-3[^\n]*N15[^\n]*闭环/);
  assert.match(checklist, /\*\*版本\*\*：v1\.70/);

  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  assert.match(index, /未完善事项清单-2026-10-25\.md`\]\([^)]*\) \| 生效中（v1\.70/);

  const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
  assert.match(changelog, /System 专用往返用例已移除/);

  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  const disabledSection = implementation.slice(
    implementation.indexOf("### 系统/书签停用与当前工作副本基线"),
    implementation.indexOf("### P2-4 三类快照测试"),
  );
  assert.match(disabledSection, /810 passed \/ 0 failed \/ 13 ignored/);
  assert.match(disabledSection, /120 passed \/ 5 skipped/);

  const proposal = readFileSync(
    join(root, "docs/altrun-对照优化方案-2026-11-21.md"),
    "utf8",
  );
  const n7 = proposal.slice(proposal.indexOf("### 4.2 N7"), proposal.indexOf("### 4.3 N8"));
  const n9 = proposal.slice(proposal.indexOf("### 4.4 N9"), proposal.indexOf("### 4.5 N10"));
  assert.match(n7, /产品已停用，本条不再执行/);
  assert.match(n9, /产品已停用，本条不再执行/);
  const n15 = proposal.slice(proposal.indexOf("### 4.10 N15"), proposal.indexOf("### 4.11 N16"));
  assert.match(n15, /^- \[x\] 真机/m);
  assert.match(n15, /12\.005 ms/);
  assert.match(n15, /Shell 变更通知/);

  const plan = readFileSync(
    join(root, "docs/altrun-对照优化实施计划-2026-11-22.md"),
    "utf8",
  );
  assert.match(plan, /^- \[x\] 真机（P2-12，2026-11-27 已取证）.*恢复文件后日志/m);
  assert.match(plan, /^- \[x\] 真机（P2-4，2026-11-29 已通过）.*GitHub/m);
});

test("quality suite gates the generated testing document", () => {
  const quality = suite.suites.find((entry) => entry.id === "quality");
  const docs = quality.commands.find((command) => command.id === "testing-docs");
  assert.ok(docs, "missing testing-docs quality command");
  assert.deepEqual(docs.args, ["tools/test-suite.mjs", "docs", "--check"]);
});
