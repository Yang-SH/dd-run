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
  assert.match(implementationSection, /N21 已随位置记忆移除而不适用/);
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
  assert.match(checklistSection, /N21 已随位置记忆移除而不适用/);
  assert.doesNotMatch(checklistSection, /尚未推送/);

  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  const version = checklist.match(/\*\*版本\*\*：(v[\d.]+)/)?.[1];
  assert.ok(version, "清单必须声明版本");
  assert.match(
    index,
    new RegExp(
      "未完善事项清单-2026-10-25\\.md`\\]\\([^)]*\\) \\| 生效中（" +
        version.replace(/\./g, "\\."),
    ),
  );
});

test("P2-2 closure records insufficient data and keeps diagnostics", () => {
  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  const currentTasks = checklist.slice(
    checklist.indexOf("### 1.1 当前剩余任务总表"),
    checklist.indexOf("### 1.2 安全执行约束"),
  );
  assert.doesNotMatch(currentTasks, /P2-2/);
  const section43 = checklist.slice(
    checklist.indexOf("### 4.3 P2-5.1 frecency"),
    checklist.indexOf("## 5. 四、"),
  );
  assert.match(section43, /2026-12-13 结项/);
  assert.match(section43, /数据不足、不启用 recency/);
  assert.match(section43, /12-12、12-13 均 0 条/);
  assert.match(section43, /usage\.json/);
  assert.match(section43, /保留为诊断能力/);
  assert.match(checklist, /observation-summary-20261209\.json/);
  assert.match(
    implementation,
    /\| P2-2 frecency 一周观测 \| ✅ 已结项（2026-12-13：数据不足、不启用 recency） \|/,
  );
  assert.match(implementation, /PID `15932`/);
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
  assert.doesNotMatch(currentTasks, /\| \*\*P2-8/);
  assert.match(checklist, /P2-8[^\n]*已随 v0\.4\.0 release 闭环/);
  assert.doesNotMatch(currentTasks, /\*\*P2-3/);
  const conclusion = checklist.slice(0, checklist.indexOf("### 1.1 当前剩余任务总表"));
  assert.doesNotMatch(conclusion, /N3 Chrome[^\n]*条件保留/);
  assert.match(conclusion, /0 条执行任务登记：P0 0 条、P1 0 条、P2 0 条/);
  assert.match(conclusion, /P2-13（SignPath 宿主签名接入）曾于 2026-12-12 从 §3\.18 的另立待办补登入表，2026-12-13 已按资格不满足结项/);
  assert.match(conclusion, /P2-3[^\n]*N15[^\n]*闭环/);
  const version = checklist.match(/\*\*版本\*\*：(v[\d.]+)/)?.[1];
  assert.ok(version, "清单必须声明版本");

  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  assert.match(
    index,
    new RegExp(
      "未完善事项清单-2026-10-25\\.md`\\]\\([^)]*\\) \\| 生效中（" +
        version.replace(/\./g, "\\."),
    ),
  );

  const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
  assert.match(changelog, /System 专用往返用例已移除/);

  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  const disabledSection = implementation.slice(
    implementation.indexOf("### 系统/书签停用与当前工作副本基线"),
    implementation.indexOf("### P2-4 三类快照测试"),
  );
  assert.match(disabledSection, /810 passed \/ 0 failed \/ 13 ignored/);
  assert.match(disabledSection, /124 passed \/ 5 skipped/);
  assert.match(disabledSection, /main `ecdbe94`/);
  assert.match(disabledSection, /46586291393/);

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

test("current baseline, release version and P2-2 status stay synchronized", () => {
  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  const roadmap = readFileSync(join(root, "docs/后续开发路线图-2026-10-27.md"), "utf8");
  const index = readFileSync(join(root, "docs/INDEX.md"), "utf8");
  const walkthrough = readFileSync(join(root, "docs/user-session-walkthrough-checklist.md"), "utf8");
  const implementationPlan = readFileSync(join(root, "docs/实施计划-2026-10-28.md"), "utf8");
  assert.match(checklist, /v0\.4\.4 已发布/);
  assert.match(checklist, /release run `48938819992`/);
  assert.match(implementation, /发布基线 = \*\*v0\.4\.4\*\*/);
  assert.match(implementation, /release run `48938819992`/);
  assert.match(roadmap, /Node \*\*124 passed \/ 5 skipped\*\*/);
  assert.match(roadmap, /run `46586291393`/);
  assert.doesNotMatch(
    [checklist, implementation, roadmap].join("\n"),
    /161dc0f[^\n]*46415748461|46415748461[^\n]*161dc0f/,
  );

  const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
  const cargoToml = readFileSync(join(root, "Cargo.toml"), "utf8");
  const cargoLock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const readme = readFileSync(join(root, "README.md"), "utf8");
  const readmeZh = readFileSync(join(root, "README.zh-CN.md"), "utf8");
  assert.match(cargoToml, /^version = "0\.4\.4"$/m);
  assert.match(changelog, /## \[0\.4\.0\] - 2026-12-01/);
  const firstRelease = changelog.match(/^## \[(\d+\.\d+\.\d+)\] - /m);
  assert.equal(firstRelease?.[1], "0.4.4", "0.4.4 必须是最新段落");
  assert.match(
    changelog,
    /## \[0\.4\.4\] - 2026-12-12[\s\S]{0,200}?状态：已发布[\s\S]{0,80}?tag `v0\.4\.4`[\s\S]{0,80}?48938819992/,
    "最新段必须标注已发布、tag 与 release run，避免候选与发布状态混淆",
  );
  assert.match(
    changelog,
    /## \[0\.4\.3\] - 2026-12-11[\s\S]{0,200}?状态：已发布[\s\S]{0,40}?tag `v0\.4\.3`/,
    "0.4.3 段必须显式标注已发布与 tag，避免与候选状态混淆",
  );
  assert.doesNotMatch(changelog, /本地候选（未发布）/, "发布后不应残留候选状态标注");
  assert.match(readme, /版本\*\*：v0\.4\.4/);
  assert.match(readmeZh, /版本\*\*：v0\.4\.4/);
  assert.match(readme, /published \*\*2026-12-12\*\*/);
  assert.match(readmeZh, /已于 \*\*2026-12-12\*\* 发布/);
  assert.match(readme, /9,826,816 B/);
  assert.match(readme, /4,962,271 B/);
  assert.match(checklist, /46587096238/);
  assert.match(implementation, /46587096238/);
  for (const pkg of ["dd-dev", "dd-ext", "dd-ext-sample", "dd-gui", "dd-host", "dd-run-cli"]) {
    assert.match(cargoLock, new RegExp(`name = "${pkg}"\\r?\\nversion = "0\\.4\\.4"`));
  }
  assert.doesNotMatch(cargoLock, /name = "dd-protocol"\r?\nversion = "0\.4\.4"/);
  const webbrowser = cargoLock.match(/name = "webbrowser"\r?\nversion = "(\d+)\.(\d+)\.(\d+)"/);
  assert.ok(webbrowser, "Cargo.lock 必须能解析出 webbrowser 版本");
  const [wbMajor, wbMinor, wbPatch] = webbrowser.slice(1, 4).map(Number);
  assert.ok(
    wbMajor === 1 && (wbMinor > 2 || (wbMinor === 2 && wbPatch >= 6)),
    `webbrowser 必须 ≥ 1.2.6（GHSA-j2mc-vg6q-w75p，High，影响 ≤1.2.5），实际 ${webbrowser[1]}`,
  );

  const v137 = roadmap.slice(roadmap.indexOf("| v1.37"), roadmap.indexOf("| v1.38"));
  assert.match(v137, /P2-2 观测中断待重启/);
  assert.doesNotMatch(v137, /2026-11-30 通过持久会话重新开始/);

  assert.match(index, /P2-2 真实 profile 采样停在 15 条/);
  assert.doesNotMatch(index, /P2-2 首日后观测进程退出且 PID 已复用/);
  assert.match(index, /当前开放项以清单 v1\.74 §1\.1 为准/);
  assert.match(index, /P2-5\/P2-6\/P2-8\/P2-11\/P2-12 已闭环/);
  assert.doesNotMatch(roadmap, /v1\.73 §1\.1/);
  assert.match(roadmap, /v1\.89 §1\.1/);
  assert.match(roadmap, /0 条执行任务登记（P0 0 \/ P1 0 \/ P2 0/);
  assert.match(roadmap, /P2-13 SignPath 接入已于 2026-12-13 结项/);
  assert.doesNotMatch(roadmap, /14 条执行任务登记/);
  assert.match(implementation, /清单 v1\.89/);
  assert.doesNotMatch(roadmap, /发布说明签名复验/);
  assert.match(walkthrough, /当前未闭环项以清单 v1\.74 §1\.1 为准/);
  assert.match(implementationPlan, /当前未闭环口径以清单 v1\.74 §1\.1 为准/);
  assert.match(implementationPlan, /14 条执行任务登记（P0 0 \/ P1 9 \/ P2 5）/);
  assert.doesNotMatch(implementationPlan, /P2-8 源码完成/);
  assert.match(roadmap, /2026-12-09 复核实际只覆盖 11-30 \/ 12-01 两天/);
  assert.doesNotMatch(roadmap, /已通过持久会话重启并继续积累连续 7 个自然日样本/);
});

test("closed P1-8 and P2-6 are not retained as current debt", () => {
  const proposal = readFileSync(
    join(root, "docs/altrun-对照优化方案-2026-11-21.md"),
    "utf8",
  );
  const n18 = proposal.slice(proposal.indexOf("### 4.13 N18"), proposal.indexOf("### 4.14 N19"));
  assert.match(n18, /^- \[x\] 真机（P1-8\/A20，2026-11-27 已闭环）/m);

  const plan = readFileSync(join(root, "docs/optimization-plan.md"), "utf8");
  assert.doesNotMatch(plan, /O7 余 A-33-08 跨环境矩阵与 P2-6 特殊失败分支补证/);
  assert.doesNotMatch(plan, /另保留“IPC 探活真但查询失败且 es 失败”特殊分支补证/);
  assert.match(plan, /P2-6 特殊失败分支已于 2026-11-27 闭环/);

  const search = readFileSync(join(root, "docs/search-file.md"), "utf8");
  assert.match(search, /P2-6“IPC 探活真但查询失败且 es 失败”特殊分支已于 2026-11-27 闭环/);
});

test("P2-1 documentation records bench sample and blocking closure", () => {
  const checklist = readFileSync(join(root, "docs/未完善事项清单-2026-10-25.md"), "utf8");
  const implementation = readFileSync(join(root, "docs/implementation.md"), "utf8");
  assert.match(checklist, /7 个 PR \/ 35 组/);
  assert.match(checklist, /p90 3\.3%/);
  assert.match(checklist, /46366280026/);
  assert.match(checklist, /### 3\.19 P2-1 bench 转阻塞 ✅ 已销项/);
  assert.match(checklist, /c0fa57d/);
  assert.match(checklist, /6 项必需状态检查|必需检查由 5 项增至 \*\*6 项\*\*/);
  assert.match(checklist, /revert/);
  assert.doesNotMatch(checklist, /\| \*\*P2-1 bench 转阻塞复评\*\*/);
  assert.match(implementation, /7 个 PR \/ 35 组/);
  assert.match(implementation, /p2-1-bench-summary-20261130\.json/);
});

test("quality suite gates the generated testing document", () => {
  const quality = suite.suites.find((entry) => entry.id === "quality");
  const docs = quality.commands.find((command) => command.id === "testing-docs");
  assert.ok(docs, "missing testing-docs quality command");
  assert.deepEqual(docs.args, ["tools/test-suite.mjs", "docs", "--check"]);
});
