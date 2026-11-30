import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import {
  aggregateStatuses,
  buildDryRun,
  classifyExit,
  collectGitMetadata,
  collectPosixDescendants,
  discoverNodeTests,
  executeCommand,
  loadSuite,
  resolveView,
  runSuite,
  signalPosixProcesses,
  snapshotMode,
  validateSuite,
  withSuiteLock,
  writeArtifacts,
} from "./test-suite.mjs";

const root = join(fileURLToPath(new URL("..", import.meta.url)));
const suitePath = join(root, "tests", "suite.json");
const runnerUrl = pathToFileURL(join(root, "tools", "test-suite.mjs")).href;
const hostPlatform = process.platform === "win32" ? "windows" : process.platform === "darwin" ? "macos" : "linux";

function runIsolatedRunner(source, timeoutMs = 5000) {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-isolated-"));
  const outputPath = join(dir, "output.log");
  const fd = openSync(outputPath, "w");
  try {
    const result = spawnSync(process.execPath, ["--input-type=module", "-e", source], {
      cwd: root,
      encoding: "utf8",
      timeout: timeoutMs,
      stdio: ["ignore", fd, fd],
    });
    return { ...result, stdout: readFileSync(outputPath, "utf8") };
  } finally {
    closeSync(fd);
    rmSync(dir, { recursive: true, force: true });
  }
}

function pidAlive(pid) {
  try {
    process.kill(pid, 0);
  } catch {
    return false;
  }
  if (process.platform !== "win32") {
    const state = spawnSync("ps", ["-p", String(pid), "-o", "stat="], { encoding: "utf8" });
    if (state.status === 0 && state.stdout.trim().startsWith("Z")) return false;
  }
  return true;
}

function killPid(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return;
  try {
    process.kill(pid, "SIGKILL");
  } catch {
    // Already exited.
  }
}

async function waitForPidExit(pid) {
  for (let attempt = 0; attempt < 20 && pidAlive(pid); attempt += 1) {
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  return !pidAlive(pid);
}

function fixtureSuite() {
  return {
    schemaVersion: 1,
    platforms: ["windows", "linux", "macos"],
    suites: [
      {
        id: "rust-workspace",
        kind: "command",
        required: true,
        platforms: ["windows", "linux", "macos"],
        toolchain: {
          windows: "1.98.0-x86_64-pc-windows-gnu",
          linux: "stable",
          macos: "stable",
        },
        commands: [
          {
            id: "test",
            program: "cargo",
            args: ["test", "--workspace", "--no-fail-fast"],
            env: { CARGO_INCREMENTAL: "0" },
            exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
          },
        ],
      },
      {
        id: "node-tools",
        kind: "command",
        required: true,
        platforms: ["windows", "linux", "macos"],
        commands: [
          {
            id: "test",
            program: "node",
            args: ["--test", "tools/*.test.mjs"],
            exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "INVALID" },
          },
        ],
      },
    ],
    views: {
      core: { suites: ["rust-workspace", "node-tools"] },
      "pr-common": { extends: ["core"], suites: [] },
      "pr-windows": { extends: ["pr-common"], suites: ["node-tools"] },
    },
  };
}

test("loadSuite classifies missing and malformed files as configuration errors", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-load-"));
  const malformed = join(dir, "malformed.json");
  writeFileSync(malformed, "{not-json");
  try {
    for (const filePath of [join(dir, "missing.json"), malformed]) {
      assert.throws(() => loadSuite(filePath), (error) =>
        error?.name === "ConfigError" && /cannot load suite/i.test(error.message));
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Windows CLI integration selects the repository GNU toolchain", () => {
  const plan = buildDryRun(loadSuite(suitePath), "pr-windows", "windows", {});
  const integration = plan.suites.find((entry) => entry.id === "cli-integration");
  assert.equal(integration.commands[0].env.RUSTUP_TOOLCHAIN, "1.98.0-x86_64-pc-windows-gnu");
});

test("the repository suite validates and exposes platform PR views", () => {
  const suite = loadSuite(suitePath);
  validateSuite(suite);
  for (const name of ["core", "integration", "pr-common", "pr-windows", "pr-linux", "pr-macos"]) {
    assert.ok(suite.views[name], `missing view ${name}`);
  }
});

test("CI routes quality and core through the unified runner on all platforms", () => {
  const workflow = readFileSync(join(root, ".github", "workflows", "ci.yml"), "utf8").replace(/\r\n/g, "\n");
  for (const platform of ["windows", "linux", "macos"]) {
    assert.match(workflow, new RegExp(`node tools/test-suite\\.mjs run quality --platform ${platform}`));
    assert.match(workflow, new RegExp(`node tools/test-suite\\.mjs run core --platform ${platform}`));
  }
  assert.doesNotMatch(workflow, /node --test/);
  for (const legacy of [
    "Build (workspace, all targets)",
    "Test (workspace)",
    "Clippy (-D warnings)",
    "Format check",
    "Docs consistency (docscan)",
    "Node tool tests",
  ]) {
    assert.equal(workflow.includes(legacy), false, `legacy CI step remains: ${legacy}`);
  }
  assert.equal((workflow.match(/name: Surface test failures as annotations/g) ?? []).length, 2);
  assert.match(workflow, /find target\/test-results[\s\S]*panicked at/);
});

test("CI routes dependency and visual gates through the unified runner", () => {
  const workflow = readFileSync(join(root, ".github", "workflows", "ci.yml"), "utf8").replace(/\r\n/g, "\n");
  assert.match(workflow, /node tools\/test-suite\.mjs run deps --platform linux/);
  assert.match(workflow, /node tools\/test-suite\.mjs run visual --platform windows/);
  for (const legacy of [
    "run: cargo audit",
    "run: cargo machete",
    "run: cargo deny check licenses bans",
    "run: cargo test -p dd-gui --lib snapshot -- --ignored",
  ]) {
    assert.equal(workflow.includes(legacy), false, `legacy CI command remains: ${legacy}`);
  }

  const suite = loadSuite(suitePath);
  const visual = buildDryRun(suite, "pr-windows", "windows", { UPDATE_SNAPSHOTS: "1" })
    .suites.find((entry) => entry.id === "visual");
  assert.equal(visual.commands[0].env.UPDATE_SNAPSHOTS, "1");
  const deps = buildDryRun(suite, "pr-linux", "linux", {})
    .suites.find((entry) => entry.id === "deps");
  assert.deepEqual(deps.commands.map((command) => command.args), [
    ["audit"],
    ["machete"],
    ["deny", "check", "licenses", "bans"],
  ]);
});

test("CI uploads runner artifacts even after failure", () => {
  const workflow = readFileSync(join(root, ".github", "workflows", "ci.yml"), "utf8").replace(/\r\n/g, "\n");
  const uploads = workflow.match(/actions\/upload-artifact[\s\S]*?target\/test-results\//g) ?? [];
  assert.ok(uploads.length >= 3, `expected three platform artifact uploads, got ${uploads.length}`);
  assert.ok((workflow.match(/if: always\(\)/g) ?? []).length >= 3);
});

test("suite platforms must be declared by the registry", () => {
  const suite = fixtureSuite();
  suite.platforms = ["windows"];
  assert.throws(() => validateSuite(suite), /not declared in suite platforms/i);
});

test("toolchain platforms must be declared by their suite", () => {
  const suite = fixtureSuite();
  suite.suites[0].platforms = ["windows"];
  assert.throws(() => validateSuite(suite), /toolchain platform linux is not declared/i);
});

test("command platforms must be declared by their suite", () => {
  const suite = fixtureSuite();
  suite.suites[0].platforms = ["windows"];
  delete suite.suites[0].toolchain;
  suite.suites[0].commands[0].platforms = ["linux"];
  assert.throws(() => validateSuite(suite), /command rust-workspace\/test platform linux is not declared/i);
});

test("command cwd must be a non-empty string", () => {
  const suite = fixtureSuite();
  suite.suites[0].commands[0].cwd = "";
  assert.throws(() => validateSuite(suite), /cwd must be a non-empty string/i);
});

test("duplicate suite IDs are rejected", () => {
  const suite = fixtureSuite();
  suite.suites.push(structuredClone(suite.suites[0]));
  assert.throws(() => validateSuite(suite), /duplicate suite id/i);
});

test("unknown view references are rejected", () => {
  const suite = fixtureSuite();
  suite.views.core.suites.push("missing");
  assert.throws(() => validateSuite(suite), /unknown suite/i);
});

test("workflow selectors must be string arrays", () => {
  for (const selectors of ["bench", { name: "bench" }, ["bench", 1]]) {
    const suite = fixtureSuite();
    suite.suites.push({
      id: "workflow",
      kind: "workflow",
      required: false,
      platforms: ["linux"],
      ref: ".github/workflows/ci.yml",
      selectors,
    });
    assert.throws(() => validateSuite(suite), /workflow workflow selectors must be a string array/i);
  }
  const suite = fixtureSuite();
  suite.suites.push({
    id: "workflow",
    kind: "workflow",
    required: false,
    platforms: ["linux"],
    ref: ".github/workflows/ci.yml",
    selectors: ["bench"],
  });
  assert.doesNotThrow(() => validateSuite(suite));
});

test("non-zero exit codes cannot map to PASS", () => {
  const suiteLevel = fixtureSuite();
  suiteLevel.suites[0].exitCodeMap = { 0: "PASS", 1: "PASS" };
  assert.throws(() => validateSuite(suiteLevel), /non-zero.*PASS/i);

  const commandLevel = fixtureSuite();
  commandLevel.suites[0].exitCodeMap = { 0: "PASS", 1: "FAIL" };
  commandLevel.suites[0].commands[0].exitCodeMap = { 0: "PASS", 2: "PASS" };
  assert.throws(() => validateSuite(commandLevel), /non-zero.*PASS/i);

  const valid = fixtureSuite();
  valid.suites[0].exitCodeMap = { 0: "PASS", 1: "FAIL", 101: "FAIL" };
  assert.doesNotThrow(() => validateSuite(valid));
});

test("cyclic view inheritance is rejected", () => {
  const suite = fixtureSuite();
  suite.views.core.extends = ["pr-common"];
  assert.throws(() => validateSuite(suite), /cycle/i);
});

test("empty resolved views are rejected", () => {
  const suite = fixtureSuite();
  suite.views.empty = { suites: [] };
  validateSuite(suite);
  assert.throws(() => resolveView(suite, "empty", "windows"), /empty/i);
});

test("views deduplicate suites while preserving declaration order", () => {
  const suite = fixtureSuite();
  assert.deepEqual(resolveView(suite, "pr-windows", "windows"), [
    "rust-workspace",
    "node-tools",
  ]);
});

test("dry-run keeps argv and environment structured instead of shell text", () => {
  const suite = fixtureSuite();
  const plan = buildDryRun(suite, "core", "windows", { HOME: "fixture-home" });
  const rust = plan.suites.find((entry) => entry.id === "rust-workspace");
  assert.equal(rust.commands[0].program, "cargo");
  assert.deepEqual(rust.commands[0].args, ["test", "--workspace", "--no-fail-fast"]);
  assert.equal(rust.commands[0].env.RUSTUP_TOOLCHAIN, "1.98.0-x86_64-pc-windows-gnu");
  assert.equal(rust.commands[0].env.CARGO_INCREMENTAL, "0");
  assert.equal(rust.commands[0].env.HOME, "fixture-home");
  assert.equal("commandLine" in rust.commands[0], false);
});

test("dry-run resolves relative command cwd against the repository root", () => {
  const suite = fixtureSuite();
  suite.suites[0].commands[0].cwd = "target";
  const plan = buildDryRun(suite, "core", "windows");
  assert.equal(plan.suites.find((entry) => entry.id === "rust-workspace").commands[0].cwd, join(root, "target"));
});

test("runSuite resolves relative command cwd against ROOT from an external caller", () => {
  const fixtureDir = mkdtempSync(join(root, "target", "ddrun-suite-cwd-"));
  const externalDir = mkdtempSync(join(tmpdir(), "ddrun-suite-caller-"));
  const platform = process.platform === "win32" ? "windows" : process.platform === "darwin" ? "macos" : "linux";
  try {
    const result = spawnSync(process.execPath, ["--input-type=module", "-e", `
      const { runSuite } = await import(${JSON.stringify(runnerUrl)});
      const suite = {
        schemaVersion: 1,
        platforms: [${JSON.stringify(platform)}],
        suites: [{
          id: "fixture", kind: "command", required: true, platforms: [${JSON.stringify(platform)}], exitCodeMap: { 0: "PASS", 1: "FAIL" },
          commands: [{ id: "cwd", program: process.execPath, args: ["-e", "console.log(process.cwd())"], cwd: ${JSON.stringify(relative(root, fixtureDir))} }],
        }],
        views: { fixture: { suites: ["fixture"] } },
      };
      const outcome = await runSuite(suite, "fixture", ${JSON.stringify(platform)}, { timeoutMs: 5000 });
      console.log(JSON.stringify({ status: outcome.status, stdout: outcome.results[0]?.stdout, error: outcome.results[0]?.error }));
    `], { cwd: externalDir, encoding: "utf8", timeout: 10000 });
    assert.equal(result.status, 0, result.error?.message ?? result.stderr);
    const outcome = JSON.parse(result.stdout.trim());
    assert.equal(outcome.status, "PASS");
    assert.equal(outcome.stdout.trim(), fixtureDir);
  } finally {
    rmSync(fixtureDir, { recursive: true, force: true });
    rmSync(externalDir, { recursive: true, force: true });
  }
});

test("node test discovery is sorted and ignores non-test files", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-discovery-"));
  try {
    writeFileSync(join(dir, "b.test.mjs"), "");
    writeFileSync(join(dir, "a.test.mjs"), "");
    writeFileSync(join(dir, "helper.mjs"), "");
    assert.deepEqual(discoverNodeTests(dir), ["a.test.mjs", "b.test.mjs"]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("snapshot mode rejects empty or unknown values", () => {
  assert.equal(snapshotMode(undefined), "compare");
  assert.equal(snapshotMode("0"), "compare");
  assert.equal(snapshotMode("false"), "compare");
  assert.equal(snapshotMode("1"), "update");
  assert.equal(snapshotMode(""), "invalid");
  assert.equal(snapshotMode("force"), "invalid");
});

test("exit classification uses each command contract and treats signals as invalid", () => {
  const command = { exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" } };
  assert.equal(classifyExit({ status: 0 }, command), "PASS");
  assert.equal(classifyExit({ status: 2 }, command), "BLOCKED");
  assert.equal(classifyExit({ status: null, signal: "SIGTERM" }, command), "INVALID");
  assert.equal(classifyExit({ status: null, error: new Error("spawn failed") }, command), "INVALID");
});

test("repository Cargo commands classify exit 101 as a test failure", () => {
  const suite = loadSuite(suitePath);
  const plan = buildDryRun(suite, "full", "linux");
  const cargoCommands = plan.suites.flatMap((entry) => entry.commands).filter((command) => command.program === "cargo");
  assert.ok(cargoCommands.length >= 4);
  for (const command of cargoCommands) {
    assert.equal(classifyExit({ status: 101 }, command), "FAIL", `${command.id} exit 101`);
  }
  const node = plan.suites.find((entry) => entry.id === "node-tools").commands[0];
  assert.equal(classifyExit({ status: 2 }, node), "INVALID");
});

test("aggregation only passes required PASS or declared not-applicable results", () => {
  assert.deepEqual(aggregateStatuses([
    { id: "a", required: true, status: "PASS" },
    { id: "b", required: true, status: "NOT_APPLICABLE" },
    { id: "c", required: false, status: "OBSERVED" },
  ]), { status: "PASS", exitCode: 0, counts: { PASS: 1, NOT_APPLICABLE: 1, OBSERVED: 1 } });
  assert.equal(aggregateStatuses([{ id: "a", required: true, status: "BLOCKED" }]).exitCode, 1);
  assert.equal(aggregateStatuses([]).status, "INVALID");
});

test("repository node view expands the current test files", () => {
  const suite = loadSuite(suitePath);
  const plan = buildDryRun(suite, "core", "windows");
  const node = plan.suites.find((entry) => entry.id === "node-tools");
  assert.ok(node.commands[0].args.includes("tools/test-suite.test.mjs"));
  assert.equal(node.commands[0].args.includes("tools/*.test.mjs"), false);
});

test("runSuite expands Node test globs before executing the command", async () => {
  const suite = fixtureSuite();
  suite.suites = [{
    id: "node-tools",
    kind: "command",
    required: true,
    platforms: ["windows"],
    exitCodeMap: { 0: "PASS", 1: "FAIL" },
    commands: [{
      id: "test",
      program: process.execPath,
      args: ["-e", "console.log(JSON.stringify(process.argv.slice(1)))", "tools/*.test.mjs"],
    }],
  }];
  suite.views = { node: { suites: ["node-tools"] } };
  validateSuite(suite);
  const result = await runSuite(suite, "node-tools", "windows", { timeoutMs: 5000 });
  assert.equal(result.status, "PASS");
  const args = JSON.parse(result.results[0].stdout);
  assert.ok(args.includes("tools/test-suite.test.mjs"));
  assert.ok(args.includes("tools/cli-integration.test.mjs"));
  assert.equal(args.includes("tools/*.test.mjs"), false);
});

test("platform views keep required differences explicit", () => {
  const suite = loadSuite(suitePath);
  assert.ok(resolveView(suite, "pr-windows", "windows").includes("visual"));
  assert.equal(resolveView(suite, "pr-windows", "windows").includes("deps"), false);
  assert.ok(resolveView(suite, "pr-linux", "linux").includes("deps"));
  assert.equal(resolveView(suite, "pr-linux", "linux").includes("visual"), false);
  assert.equal(resolveView(suite, "pr-macos", "macos").includes("deps"), false);
  const full = buildDryRun(suite, "full", "windows");
  const deps = full.suites.find((entry) => entry.id === "deps");
  assert.equal(deps.applicable, false);
  assert.equal(deps.reason, "platform not declared");
});

test("dry-run includes legacy CI references for parity review", () => {
  const suite = loadSuite(suitePath);
  const plan = buildDryRun(suite, "pr-windows", "windows");
  const rust = plan.suites.find((entry) => entry.id === "rust-workspace");
  const node = plan.suites.find((entry) => entry.id === "node-tools");
  const visual = plan.suites.find((entry) => entry.id === "visual");
  const cli = plan.suites.find((entry) => entry.id === "cli-integration");
  assert.ok(rust.legacyRefs.includes("Test (workspace)"));
  assert.ok(node.legacyRefs.includes("Node tool tests"));
  assert.ok(visual.legacyRefs.includes("Snapshot tests (golden comparison)"));
  assert.ok(cli.legacyRefs.includes("Conformance smoke (search sidecar, assembled)"));
});

test("Linux proc stat parsing uses field 22 as the process identity", async () => {
  const { parseLinuxProcStat } = await import("./test-suite.mjs");
  assert.equal(typeof parseLinuxProcStat, "function");
  const fields = Array.from({ length: 20 }, (_, index) => String(index + 3));
  fields[0] = "S";
  fields[1] = "1";
  fields[19] = "123456";
  assert.deepEqual(parseLinuxProcStat(`42 (node with ) paren) ${fields.join(" ")}`), { pid: 42, ppid: 1, started: "123456" });
});

test("POSIX descendant collection follows the full parent tree", () => {
  const table = new Map([
    [100, { pid: 100, ppid: 1, started: "root" }],
    [101, { pid: 101, ppid: 100, started: "child" }],
    [102, { pid: 102, ppid: 100, started: "detached-child" }],
    [103, { pid: 103, ppid: 102, started: "grandchild" }],
    [200, { pid: 200, ppid: 1, started: "unrelated" }],
  ]);
  assert.deepEqual(collectPosixDescendants([100], table).map((entry) => entry.pid), [101, 102, 103]);
  assert.deepEqual(collectPosixDescendants([100, 102], table).map((entry) => entry.pid), [101, 103]);
});

test("POSIX cleanup does not signal a reused PID", () => {
  const tracked = { pid: 101, ppid: 100, started: "old-start" };
  const calls = [];
  signalPosixProcesses([tracked], "SIGKILL", new Map([
    [101, { ...tracked, started: "new-start" }],
  ]), (...args) => calls.push(args));
  assert.deepEqual(calls, []);
  signalPosixProcesses([tracked], "SIGKILL", new Map([[101, tracked]]), (...args) => calls.push(args));
  assert.deepEqual(calls, [[101, "SIGKILL"]]);
});

test("executeCommand runs argv without a shell and maps success", async () => {
  const result = await executeCommand({
    id: "ok",
    program: process.execPath,
    args: ["-e", "process.stdout.write('runner-ok')"],
    env: {},
    exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
  }, { timeoutMs: 5000 });
  assert.equal(result.status, "PASS");
  assert.equal(result.stdout, "runner-ok");
  assert.equal(result.timedOut, false);
});

test("executeCommand streams output through callbacks", async () => {
  const stdout = [];
  const stderr = [];
  const result = await executeCommand({
    id: "stream",
    program: process.execPath,
    args: ["-e", "process.stdout.write('out');process.stderr.write('err')"],
    env: {},
    exitCodeMap: { 0: "PASS", 1: "FAIL" },
  }, {
    timeoutMs: 5000,
    onStdout: (chunk) => stdout.push(chunk.toString()),
    onStderr: (chunk) => stderr.push(chunk.toString()),
  });
  assert.equal(result.status, "PASS");
  assert.equal(stdout.join(""), "out");
  assert.equal(stderr.join(""), "err");
});

test("executeCommand preserves UTF-8 characters split across stdout and stderr chunks", async () => {
  const script = `
    const bytes = Buffer.from("中", "utf8");
    process.stdout.write(bytes.subarray(0, 2));
    process.stderr.write(bytes.subarray(0, 2));
    setTimeout(() => {
      process.stdout.write(bytes.subarray(2));
      process.stderr.write(bytes.subarray(2));
    }, 50);
  `;
  const result = await executeCommand({
    id: "utf8",
    program: process.execPath,
    args: ["-e", script],
    env: {},
    exitCodeMap: { 0: "PASS" },
  }, { timeoutMs: 5000 });
  assert.equal(result.status, "PASS");
  assert.equal(result.stdout, "中");
  assert.equal(result.stderr, "中");
});

test("executeCommand maps nonzero exit and spawn errors", async () => {
  const command = {
    id: "exit",
    program: process.execPath,
    args: ["-e", "process.exit(1)"],
    env: {},
    exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
  };
  assert.equal((await executeCommand(command, { timeoutMs: 5000 })).status, "FAIL");
  const missing = join(tmpdir(), `ddrun-missing-${process.pid}-${Date.now()}`, "missing.exe");
  assert.equal((await executeCommand({ ...command, program: missing }, { timeoutMs: 5000 })).status, "INVALID");
});

test("executeCommand times out and records cleanup", async () => {
  const started = Date.now();
  const result = await executeCommand({
    id: "timeout",
    program: process.execPath,
    args: ["-e", "setInterval(() => {}, 1000)"],
    env: {},
    exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
  }, { timeoutMs: 300 });
  assert.equal(result.timedOut, true);
  assert.equal(result.status, "FAIL");
  assert.ok(Date.now() - started < 5000);
});

test("executeCommand reports unverified cleanup when the POSIX process table is unavailable", { skip: process.platform === "win32" }, async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-no-proctable-"));
  const pidFile = join(dir, "child.pid");
  const childScript = `
    require("node:fs").writeFileSync(process.env.CHILD_PID_FILE, String(process.pid));
    process.on("SIGTERM", () => {});
    setInterval(() => {}, 1000);
  `;
  try {
    const result = await executeCommand({
      id: "no-proctable",
      program: process.execPath,
      args: ["-e", childScript],
      exitCodeMap: { 0: "PASS", 1: "FAIL" },
    }, { timeoutMs: 300, env: { CHILD_PID_FILE: pidFile }, readPosixProcessTable: () => null });
    assert.equal(result.status, "FAIL");
    assert.equal(result.timedOut, true);
    assert.match(result.cleanupError, /process table unavailable/i);
    assert.equal(await waitForPidExit(Number(readFileSync(pidFile, "utf8"))), true);
  } finally {
    if (existsSync(pidFile)) killPid(Number(readFileSync(pidFile, "utf8")));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("executeCommand timeout returns even when an escaped descendant holds stdio", { skip: process.platform === "win32" }, async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-timeout-escape-"));
  const parentPidFile = join(dir, "parent.pid");
  const escapedPidFile = join(dir, "escaped.pid");
  const parentScript = `
    const fs = require("node:fs");
    const { spawn } = require("node:child_process");
    fs.writeFileSync(process.env.PARENT_PID_FILE, String(process.pid));
    const escaped = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { detached: true, stdio: "inherit" });
    fs.writeFileSync(process.env.ESCAPED_PID_FILE, String(escaped.pid));
    setInterval(() => {}, 1000);
  `;
  try {
    const result = runIsolatedRunner(`
      const { executeCommand } = await import(${JSON.stringify(runnerUrl)});
      const outcome = await executeCommand({
        id: "escape",
        program: process.execPath,
        args: ["-e", ${JSON.stringify(parentScript)}],
        exitCodeMap: { 0: "PASS", 1: "FAIL" },
      }, { timeoutMs: 300, env: { ...process.env, PARENT_PID_FILE: ${JSON.stringify(parentPidFile)}, ESCAPED_PID_FILE: ${JSON.stringify(escapedPidFile)} } });
      console.log(JSON.stringify({ status: outcome.status, timedOut: outcome.timedOut, cancelled: outcome.cancelled }));
    `);
    assert.equal(result.status, 0, result.error?.message ?? result.stdout);
    const outcome = JSON.parse(result.stdout.trim());
    assert.equal(outcome.status, "FAIL");
    assert.equal(outcome.timedOut, true);
    assert.equal(outcome.cancelled, false);
    const parentPid = Number(readFileSync(parentPidFile, "utf8"));
    const escapedPid = Number(readFileSync(escapedPidFile, "utf8"));
    assert.equal(await waitForPidExit(parentPid), true, "timed-out parent is still alive");
    assert.equal(await waitForPidExit(escapedPid), true, "detached descendant survived timeout cleanup");
  } finally {
    for (const file of [parentPidFile, escapedPidFile]) {
      if (existsSync(file)) killPid(Number(readFileSync(file, "utf8")));
    }
    rmSync(dir, { recursive: true, force: true });
  }
});

test("executeCommand cleans a detached descendant after the root exits", { skip: process.platform === "win32" }, async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-orphan-escape-"));
  const parentPidFile = join(dir, "parent.pid");
  const escapedPidFile = join(dir, "escaped.pid");
  const parentScript = `
    const fs = require("node:fs");
    const { spawn } = require("node:child_process");
    fs.writeFileSync(process.env.PARENT_PID_FILE, String(process.pid));
    const escaped = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { detached: true, stdio: "inherit" });
    fs.writeFileSync(process.env.ESCAPED_PID_FILE, String(escaped.pid));
    process.exit(0);
  `;
  try {
    const result = runIsolatedRunner(`
      const { executeCommand, readPosixProcessTable } = await import(${JSON.stringify(runnerUrl)});
      let reads = 0;
      const outcome = await executeCommand({
        id: "orphan-escape",
        program: process.execPath,
        args: ["-e", ${JSON.stringify(parentScript)}],
        exitCodeMap: { 0: "PASS", 1: "FAIL" },
      }, { timeoutMs: 1200, trackingIntervalMs: 25, readPosixProcessTable: () => ++reads === 1 ? null : readPosixProcessTable(false), env: { ...process.env, PARENT_PID_FILE: ${JSON.stringify(parentPidFile)}, ESCAPED_PID_FILE: ${JSON.stringify(escapedPidFile)} } });
      console.log(JSON.stringify({ status: outcome.status, timedOut: outcome.timedOut }));
    `);
    assert.equal(result.status, 0, result.error?.message ?? result.stdout);
    const outcome = JSON.parse(result.stdout.trim());
    assert.equal(outcome.status, "FAIL");
    assert.equal(outcome.timedOut, true);
    assert.equal(await waitForPidExit(Number(readFileSync(escapedPidFile, "utf8"))), true, "detached descendant survived after root exit");
  } finally {
    for (const file of [parentPidFile, escapedPidFile]) {
      if (existsSync(file)) killPid(Number(readFileSync(file, "utf8")));
    }
    rmSync(dir, { recursive: true, force: true });
  }
});

test("executeCommand cancellation kills a detached descendant", { skip: process.platform === "win32" }, async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-cancel-escape-"));
  const parentPidFile = join(dir, "parent.pid");
  const escapedPidFile = join(dir, "escaped.pid");
  const parentScript = `
    const fs = require("node:fs");
    const { spawn } = require("node:child_process");
    fs.writeFileSync(process.env.PARENT_PID_FILE, String(process.pid));
    const escaped = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { detached: true, stdio: "inherit" });
    fs.writeFileSync(process.env.ESCAPED_PID_FILE, String(escaped.pid));
    setInterval(() => {}, 1000);
  `;
  try {
    const result = runIsolatedRunner(`
      const { executeCommand } = await import(${JSON.stringify(runnerUrl)});
      const pending = executeCommand({
        id: "cancel-escape",
        program: process.execPath,
        args: ["-e", ${JSON.stringify(parentScript)}],
        exitCodeMap: { 0: "PASS", 1: "FAIL" },
      }, { timeoutMs: 60000, env: { ...process.env, PARENT_PID_FILE: ${JSON.stringify(parentPidFile)}, ESCAPED_PID_FILE: ${JSON.stringify(escapedPidFile)} } });
      import fs from "node:fs";
      const started = Date.now();
      const timer = setInterval(() => {
        if (fs.existsSync(${JSON.stringify(parentPidFile)}) && fs.existsSync(${JSON.stringify(escapedPidFile)})) {
          clearInterval(timer);
          process.listeners("SIGTERM").at(-1)();
        } else if (Date.now() - started > 2000) {
          clearInterval(timer);
          process.kill(process.pid, "SIGKILL");
        }
      }, 10);
      const outcome = await pending;
      console.log(JSON.stringify({ status: outcome.status, cancelled: outcome.cancelled }));
    `);
    assert.equal(result.status, 0, result.error?.message ?? result.stdout);
    const outcome = JSON.parse(result.stdout.trim());
    assert.equal(outcome.status, "BLOCKED");
    assert.equal(outcome.cancelled, true);
    const parentPid = Number(readFileSync(parentPidFile, "utf8"));
    const escapedPid = Number(readFileSync(escapedPidFile, "utf8"));
    assert.equal(await waitForPidExit(parentPid), true, "cancelled parent is still alive");
    assert.equal(await waitForPidExit(escapedPid), true, "detached descendant survived cancellation cleanup");
  } finally {
    for (const file of [parentPidFile, escapedPidFile]) {
      if (existsSync(file)) killPid(Number(readFileSync(file, "utf8")));
    }
    rmSync(dir, { recursive: true, force: true });
  }
});

test("executeCommand handles SIGINT and SIGTERM and restores signal listeners", async () => {
  for (const signal of ["SIGINT", "SIGTERM"]) {
    const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-signal-"));
    const pidFile = join(dir, "child.pid");
    const childScript = `require("node:fs").writeFileSync(process.env.CHILD_PID_FILE, String(process.pid)); setInterval(() => {}, 1000);`;
    try {
      const result = runIsolatedRunner(`
        const { executeCommand } = await import(${JSON.stringify(runnerUrl)});
        const before = process.listenerCount(${JSON.stringify(signal)});
        const pending = executeCommand({
          id: "signal",
          program: process.execPath,
          args: ["-e", ${JSON.stringify(childScript)}],
          exitCodeMap: { 0: "PASS", 1: "FAIL" },
        }, { timeoutMs: 60000, env: { ...process.env, CHILD_PID_FILE: ${JSON.stringify(pidFile)} } });
        import fs from "node:fs";
        const started = Date.now();
        const timer = setInterval(() => {
          if (fs.existsSync(${JSON.stringify(pidFile)}) || Date.now() - started > 2000) {
            clearInterval(timer);
            const handler = process.listeners(${JSON.stringify(signal)}).at(-1);
            handler();
          }
        }, 10);
        const outcome = await pending;
        console.log(JSON.stringify({ status: outcome.status, signal: outcome.signal, timedOut: outcome.timedOut, cancelled: outcome.cancelled, before, after: process.listenerCount(${JSON.stringify(signal)}), stderr: outcome.stderr }));
      `);
      assert.equal(result.status, 0, result.error?.message ?? result.stdout);
      const outcome = JSON.parse(result.stdout.trim());
      assert.equal(outcome.status, "BLOCKED");
      assert.equal(outcome.signal, signal);
      assert.equal(outcome.timedOut, false);
      assert.equal(outcome.cancelled, true);
      assert.equal(outcome.before, 0);
      assert.equal(outcome.after, 0);
      const childPid = Number(readFileSync(pidFile, "utf8"));
      assert.equal(await waitForPidExit(childPid), true);
    } finally {
      if (existsSync(pidFile)) killPid(Number(readFileSync(pidFile, "utf8")));
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("runSuite stops after a command is cancelled by a signal", { skip: process.platform === "win32" }, () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-cancel-"));
  const pidFile = join(dir, "child.pid");
  const marker = join(dir, "second-ran");
  const firstScript = `require("node:fs").writeFileSync(process.env.CHILD_PID_FILE, String(process.pid)); process.kill(process.ppid, "SIGTERM"); setInterval(() => {}, 1000);`;
  try {
    const result = runIsolatedRunner(`
      const { runSuite } = await import(${JSON.stringify(runnerUrl)});
      const suite = {
        schemaVersion: 1,
        platforms: ["linux"],
        suites: [{
          id: "fixture", kind: "command", required: true, platforms: ["linux"], exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
          commands: [
            { id: "first", program: process.execPath, args: ["-e", ${JSON.stringify(firstScript)}], env: { CHILD_PID_FILE: ${JSON.stringify(pidFile)} } },
            { id: "second", program: process.execPath, args: ["-e", "require('node:fs').writeFileSync(process.env.MARKER, 'ran')"], env: { MARKER: ${JSON.stringify(marker)} } },
          ],
        }],
        views: { fixture: { suites: ["fixture"] } },
      };
      const outcome = await runSuite(suite, "fixture", "linux", { timeoutMs: 60000 });
      console.log(JSON.stringify({ status: outcome.status, results: outcome.results.map((entry) => ({ id: entry.commandId, cancelled: entry.cancelled })) }));
    `);
    assert.equal(result.status, 0, result.error?.message ?? result.stdout);
    const outcome = JSON.parse(result.stdout.trim());
    assert.equal(outcome.status, "BLOCKED");
    assert.deepEqual(outcome.results, [{ id: "first", cancelled: true }]);
    assert.equal(existsSync(marker), false);
  } finally {
    if (existsSync(pidFile)) killPid(Number(readFileSync(pidFile, "utf8")));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("suite lock is exclusive and released after completion", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-"));
  const lockDir = join(dir, "lock");
  try {
    const value = await withSuiteLock(lockDir, async () => {
      assert.equal(existsSync(lockDir), true);
      await assert.rejects(withSuiteLock(lockDir, async () => "second"), /locked|available/i);
      return "first";
    });
    assert.equal(value, "first");
    assert.equal(existsSync(lockDir), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("suite lock never deletes an unknown existing directory", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-unknown-"));
  const lockDir = join(dir, "lock");
  mkdirSync(lockDir);
  writeFileSync(join(lockDir, "sentinel"), "keep");
  let ran = false;
  try {
    await assert.rejects(withSuiteLock(lockDir, async () => { ran = true; }), /not available/i);
    assert.equal(ran, false);
    assert.equal(readFileSync(join(lockDir, "sentinel"), "utf8"), "keep");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("suite lock preserves missing, malformed, and dead owner directories", async () => {
  for (const owner of [undefined, "not-json", JSON.stringify({ pid: 2147483647, runId: "dead" })]) {
    const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-stale-"));
    const lockDir = join(dir, "lock");
    mkdirSync(lockDir);
    writeFileSync(join(lockDir, "sentinel"), "keep");
    if (owner !== undefined) writeFileSync(join(lockDir, "owner.json"), owner);
    let ran = false;
    try {
      await assert.rejects(withSuiteLock(lockDir, async () => { ran = true; }), /not available/i);
      assert.equal(ran, false);
      assert.equal(readFileSync(join(lockDir, "sentinel"), "utf8"), "keep");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("concurrent suite lock acquisition has exactly one winner", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-concurrent-"));
  const lockDir = join(dir, "lock");
  try {
    const results = await Promise.allSettled([
      withSuiteLock(lockDir, async () => new Promise((resolve) => setTimeout(resolve, 50))),
      withSuiteLock(lockDir, async () => "second"),
    ]);
    assert.equal(results.filter((result) => result.status === "fulfilled").length, 1);
    assert.equal(results.filter((result) => result.status === "rejected").length, 1);
    assert.equal(existsSync(lockDir), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("suite lock cleanup never removes a directory it cannot verify as its own", async () => {
  for (const replacement of ["not-json", JSON.stringify({ pid: process.pid, runId: "other" })]) {
    const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-owner-"));
    const lockDir = join(dir, "lock");
    try {
      await withSuiteLock(lockDir, async () => writeFileSync(join(lockDir, "owner.json"), replacement));
      assert.equal(readFileSync(join(lockDir, "owner.json"), "utf8"), replacement);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("suite lock removes its empty directory when owner writing fails", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-write-"));
  const lockDir = join(dir, "lock");
  let ran = false;
  try {
    await assert.rejects(withSuiteLock(lockDir, async () => { ran = true; }, {
      writeOwner: () => { throw new Error("disk full"); },
    }), /disk full/);
    assert.equal(ran, false);
    assert.equal(existsSync(lockDir), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("suite lock write failure cleanup preserves foreign files", async () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-lock-write-foreign-"));
  const lockDir = join(dir, "lock");
  try {
    await assert.rejects(withSuiteLock(lockDir, async () => "unexpected", {
      writeOwner: () => {
        writeFileSync(join(lockDir, "foreign"), "keep");
        throw new Error("disk full");
      },
    }), /disk full/);
    assert.equal(readFileSync(join(lockDir, "foreign"), "utf8"), "keep");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("runSuite requires explicit opt-in for side effects", async () => {
  const suite = fixtureSuite();
  suite.suites = [{
    id: "fixture",
    kind: "command",
    required: true,
    sideEffects: true,
    platforms: ["windows"],
    commands: [{ id: "run", program: process.execPath, args: ["-e", "0"], exitCodeMap: { 0: "PASS" } }],
  }];
  suite.views = { fixture: { suites: ["fixture"] } };
  validateSuite(suite);
  await assert.rejects(runSuite(suite, "fixture", "windows", { timeoutMs: 5000 }), /side.?effects/i);
});

test("runSuite returns structured command results", async () => {
  const suite = fixtureSuite();
  suite.suites = [{
    id: "fixture",
    kind: "command",
    required: true,
    platforms: ["windows"],
    exitCodeMap: { 0: "PASS", 1: "FAIL" },
    commands: [{ id: "run", program: process.execPath, args: ["-e", "process.stdout.write('fixture')"] }],
  }];
  suite.views = { fixture: { suites: ["fixture"] } };
  validateSuite(suite);
  const result = await runSuite(suite, "fixture", "windows", { timeoutMs: 5000 });
  assert.equal(result.status, "PASS");
  assert.equal(result.results[0].stdout, "fixture");
});

test("explicitly selected optional suites preserve failing command statuses", async () => {
  for (const [status, code] of [["FAIL", 1], ["BLOCKED", 2], ["INVALID", 3]]) {
    const suite = fixtureSuite();
    suite.suites = [{
      id: "optional",
      kind: "command",
      required: false,
      platforms: ["windows"],
      exitCodeMap: { 0: "PASS", 1: "FAIL", 2: "BLOCKED" },
      commands: [{ id: "run", program: process.execPath, args: ["-e", `process.exit(${code})`] }],
    }];
    suite.views = { optional: { suites: ["optional"] } };
    validateSuite(suite);
    const result = await runSuite(suite, "optional", "windows", { timeoutMs: 5000 });
    assert.equal(result.status, status);
    assert.equal(result.exitCode, 1);
    assert.equal(result.results[0].status, status);
  }
});

test("explicitly selected optional suites pass only when their commands pass", async () => {
  const suite = fixtureSuite();
  suite.suites = [{
    id: "optional",
    kind: "command",
    required: false,
    platforms: ["windows"],
    exitCodeMap: { 0: "PASS", 1: "FAIL" },
    commands: [{ id: "run", program: process.execPath, args: ["-e", "0"] }],
  }];
  suite.views = { optional: { suites: ["optional"] } };
  validateSuite(suite);
  const result = await runSuite(suite, "optional", "windows", { timeoutMs: 5000 });
  assert.equal(result.status, "PASS");
  assert.equal(result.exitCode, 0);
});

test("writeArtifacts emits parseable summary JSON and command-level JUnit", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-artifacts-"));
  try {
    writeFileSync(join(dir, "fixture.stdout.log"), "ok");
    writeFileSync(join(dir, "SHA256SUMS"), "stale\n");
    const paths = writeArtifacts(dir, [
      { id: "fixture/run", suiteId: "fixture", commandId: "run", status: "PASS", exitCode: 0, stdout: "ok", stderr: "", timedOut: false },
    ], { view: "fixture", platform: "windows", commit: "fixture" });
    const summary = JSON.parse(readFileSync(paths.summaryPath, "utf8"));
    assert.equal(summary.status, "PASS");
    assert.equal(summary.results.length, 1);
    assert.match(readFileSync(paths.junitPath, "utf8"), /<testcase/);
    assert.equal(paths.sha256Path, join(dir, "SHA256SUMS"));
    const checksums = readFileSync(paths.sha256Path, "utf8").trimEnd().split("\n");
    assert.deepEqual(checksums.map((line) => line.slice(66)), ["fixture.stdout.log", "junit.xml", "summary.json"]);
    for (const line of checksums) {
      const [expected, name] = line.split("  ");
      const actual = createHash("sha256").update(readFileSync(join(dir, name))).digest("hex");
      assert.equal(actual, expected, name);
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("JUnit suite time is the sum of command durations", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-junit-time-"));
  try {
    const paths = writeArtifacts(dir, [
      { id: "fixture/a", suiteId: "fixture", commandId: "a", status: "PASS", exitCode: 0, durationMs: 1250 },
      { id: "fixture/b", suiteId: "fixture", commandId: "b", status: "PASS", exitCode: 0, durationMs: 750 },
    ]);
    const junit = readFileSync(paths.junitPath, "utf8");
    assert.match(junit, /<testsuite[^>]*tests="2"[^>]*time="2"/);
    assert.match(junit, /name="a" time="1.25"/);
    assert.match(junit, /name="b" time="0.75"/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("JUnit replaces XML-forbidden control characters in command output", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-junit-xml-"));
  try {
    const paths = writeArtifacts(dir, [
      { id: "fixture/run", suiteId: "fixture", commandId: "run", status: "FAIL", exitCode: 1, stderr: "bad\u0001\u001b[31mlog" },
    ]);
    const junit = readFileSync(paths.junitPath, "utf8");
    assert.equal(junit.includes("\u0001"), false);
    assert.equal(junit.includes("\u001b"), false);
    assert.match(junit, /bad\uFFFD\uFFFD\[31mlog/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("JUnit replaces XML-forbidden noncharacters", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-junit-nonchar-"));
  try {
    const paths = writeArtifacts(dir, [
      { id: "fixture/run", suiteId: "fixture", commandId: "run", status: "FAIL", exitCode: 1, stdout: "bad\uFFFE\uFFFF" },
    ]);
    const junit = readFileSync(paths.junitPath, "utf8");
    assert.equal(junit.includes("\uFFFE"), false);
    assert.equal(junit.includes("\uFFFF"), false);
    assert.match(junit, /bad\uFFFD\uFFFD/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Git metadata fails explicitly outside a repository instead of claiming clean", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-no-git-"));
  try {
    const metadata = collectGitMetadata(dir);
    assert.equal(metadata.commit, null);
    assert.equal(metadata.tree, null);
    assert.equal(metadata.dirty, null);
    assert.equal(typeof metadata.error, "string");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI artifacts identify the exact commit, tree, and dirty state", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-provenance-"));
  const git = (...args) => {
    const result = spawnSync("git", ["--no-optional-locks", ...args], { cwd: root, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"),
      "run",
      "bench",
      "--platform",
      "linux",
      "--artifacts-dir",
      dir,
      "--lock-dir",
      join(dir, "lock"),
    ], { encoding: "utf8" });
    assert.equal(result.status, 1, result.stderr);
    const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
    assert.equal(summary.commit, git("rev-parse", "HEAD"));
    assert.equal(summary.tree, git("rev-parse", "HEAD^{tree}"));
    assert.equal(summary.dirty, git("status", "--porcelain=v1", "--untracked-files=normal").length > 0);
    assert.equal(summary.hostPlatform, hostPlatform);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CI commit variables are recorded separately from actual Git provenance", () => {
  const git = (...args) => {
    const result = spawnSync("git", ["--no-optional-locks", ...args], { cwd: root, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const commit = git("rev-parse", "HEAD");
  const tree = git("rev-parse", "HEAD^{tree}");
  const dirty = git("status", "--porcelain=v1", "--untracked-files=normal").length > 0;
  for (const fixture of [
    { variables: {}, ciCommit: null, matches: null },
    { variables: { GITHUB_SHA: "ci-github", GIT_COMMIT: "ignored" }, ciCommit: "ci-github", matches: false },
    { variables: { GIT_COMMIT: "ci-git" }, ciCommit: "ci-git", matches: false },
    { variables: { GITHUB_SHA: commit }, ciCommit: commit, matches: true },
  ]) {
    const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-ci-provenance-"));
    const env = { ...process.env };
    delete env.GITHUB_SHA;
    delete env.GIT_COMMIT;
    Object.assign(env, fixture.variables);
    try {
      const result = spawnSync(process.execPath, [
        join(root, "tools", "test-suite.mjs"), "run", "bench", "--platform", "linux",
        "--artifacts-dir", dir, "--lock-dir", join(dir, "lock"),
      ], { encoding: "utf8", env });
      assert.equal(result.status, 1, result.stderr);
      const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
      assert.equal(summary.commit, commit);
      assert.equal(summary.tree, tree);
      assert.equal(summary.dirty, dirty);
      assert.equal(summary.ciCommit, fixture.ciCommit);
      assert.equal(summary.provenanceMatches, fixture.matches);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("CLI rejects command suites for a platform other than the host", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-platform-"));
  const platform = process.platform === "win32" ? "linux" : "windows";
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"),
      "run",
      "node-tools",
      "--platform",
      platform,
      "--artifacts-dir",
      dir,
      "--lock-dir",
      join(dir, "lock"),
    ], { encoding: "utf8", env: { ...process.env, PATH: dir } });
    assert.equal(result.status, 2, result.stdout);
    assert.match(result.stderr, /does not match host platform/i);
    assert.equal(existsSync(join(dir, "summary.json")), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI run treats workflow suites as blocked with exit code 1", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-cli-"));
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"),
      "run",
      "bench",
      "--platform",
      "linux",
      "--artifacts-dir",
      dir,
      "--lock-dir",
      join(dir, "lock"),
    ], { encoding: "utf8" });
    assert.equal(result.status, 1, result.stderr);
    const summary = JSON.parse(result.stdout);
    assert.equal(summary.status, "BLOCKED");
    assert.equal(JSON.parse(readFileSync(summary.artifacts.summaryPath, "utf8")).status, "BLOCKED");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI run treats manual suites as manual with exit code 1", () => {
  assert.equal(aggregateStatuses([{ id: "manual", required: true, status: "MANUAL" }]).status, "MANUAL");
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-manual-"));
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools/test-suite.mjs"),
      "run",
      "gui-acceptance",
      "--platform",
      "windows",
      "--accept-side-effects",
      "--artifacts-dir",
      dir,
      "--lock-dir",
      join(dir, "lock"),
    ], { encoding: "utf8" });
    assert.equal(result.status, 1, result.stderr);
    const summary = JSON.parse(result.stdout);
    assert.equal(summary.status, "MANUAL");
    assert.equal(JSON.parse(readFileSync(summary.artifacts.summaryPath, "utf8")).status, "MANUAL");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI artifacts retain suite-level blocked and not-applicable statuses", () => {
  for (const fixture of [
    { selection: "bench", platform: "linux", status: "BLOCKED", exitCode: 1 },
    { selection: "visual", platform: "linux", status: "NOT_APPLICABLE", exitCode: 0 },
  ]) {
    const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-status-"));
    try {
      const result = spawnSync(process.execPath, [
        join(root, "tools", "test-suite.mjs"), "run", fixture.selection, "--platform", fixture.platform,
        "--artifacts-dir", dir, "--lock-dir", join(dir, "lock"),
      ], { encoding: "utf8" });
      assert.equal(result.status, fixture.exitCode, result.stderr);
      const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
      assert.deepEqual(summary.suites, [{ id: fixture.selection, required: true, status: fixture.status }]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("CLI acceptance view is not applicable outside Windows without side-effect opt-in", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-acceptance-platform-"));
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools/test-suite.mjs"), "run", "acceptance", "--platform", "linux",
      "--artifacts-dir", dir, "--lock-dir", join(dir, "lock"),
    ], { encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    const summary = JSON.parse(result.stdout);
    assert.equal(summary.status, "PASS");
    const artifact = JSON.parse(readFileSync(summary.artifacts.summaryPath, "utf8"));
    assert.deepEqual(artifact.suites, [
      { id: "search-acceptance", required: true, status: "NOT_APPLICABLE" },
      { id: "gui-acceptance", required: true, status: "NOT_APPLICABLE" },
    ]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI run rejects side effects before execution with configuration exit code", () => {
  const result = spawnSync(process.execPath, [
    join(root, "tools", "test-suite.mjs"),
    "run",
    "release",
    "--platform",
    hostPlatform,
  ], { encoding: "utf8" });
  assert.equal(result.status, 2, result.stderr);
  assert.match(result.stderr, /side.?effects/i);
});

test("CLI rejects a lock directory that equals or contains artifacts as a configuration error", () => {
  for (const kind of ["same", "lock-parent"]) {
    const dir = mkdtempSync(join(tmpdir(), `ddrun-suite-overlap-${kind}-`));
    const artifactsDir = kind === "same" ? join(dir, "same") : join(dir, "lock", "artifacts");
    const lockDir = kind === "same" ? artifactsDir : join(dir, "lock");
    try {
      const result = spawnSync(process.execPath, [
        join(root, "tools/test-suite.mjs"), "run", "bench", "--platform", "linux",
        "--artifacts-dir", artifactsDir, "--lock-dir", lockDir,
      ], { encoding: "utf8" });
      assert.equal(result.status, 2, `${kind}\n${result.stdout}\n${result.stderr}`);
      assert.match(result.stderr, /overlap|contain/i);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("CLI rejects a nonempty artifacts directory without changing old files", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-artifacts-reuse-"));
  const summaryPath = join(dir, "summary.json");
  const staleLog = join(dir, "stale.stdout.log");
  writeFileSync(summaryPath, "old-summary");
  writeFileSync(staleLog, "old-log");
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"), "run", "bench", "--platform", "linux",
      "--artifacts-dir", dir, "--lock-dir", join(dir, "lock"),
    ], { encoding: "utf8" });
    assert.equal(result.status, 2, result.stdout);
    assert.match(result.stderr, /artifacts directory must be empty/i);
    assert.equal(readFileSync(summaryPath, "utf8"), "old-summary");
    assert.equal(readFileSync(staleLog, "utf8"), "old-log");
    assert.equal(existsSync(join(dir, "junit.xml")), false);
    assert.equal(existsSync(join(dir, "SHA256SUMS")), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI runtime output failures are invalid with exit code 1", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-suite-cli-runtime-"));
  const file = join(dir, "not-a-directory");
  writeFileSync(file, "x");
  try {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"),
      "run",
      "node-tools",
      "--platform",
      hostPlatform,
      "--artifacts-dir",
      file,
    ], { encoding: "utf8" });
    assert.equal(result.status, 1, result.stderr);
    assert.equal(JSON.parse(result.stdout).status, "INVALID");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI rejects duplicate options as configuration errors", () => {
  for (const args of [
    ["dry-run", "pr-windows", "--platform", "windows", "--platform", "linux"],
    ["run", "bench", "--platform", "linux", "--platform", "macos"],
    ["run", "bench", "--platform", "linux", "--accept-side-effects", "--accept-side-effects"],
    ["docs", "--check", "--check"],
  ]) {
    const result = spawnSync(process.execPath, [join(root, "tools", "test-suite.mjs"), ...args], { encoding: "utf8" });
    assert.equal(result.status, 2, `${args.join(" ")}\n${result.stdout}\n${result.stderr}`);
    assert.match(result.stderr, /duplicate/i);
  }
});

test("list and validate reject extra arguments", () => {
  for (const args of [["list", "extra"], ["validate", "--platform", "windows"]]) {
    const result = spawnSync(process.execPath, [join(root, "tools", "test-suite.mjs"), ...args], { encoding: "utf8" });
    assert.equal(result.status, 2, result.stdout);
    assert.match(result.stderr, /does not accept arguments/i);
  }
  for (const command of ["list", "validate"]) {
    const result = spawnSync(process.execPath, [join(root, "tools", "test-suite.mjs"), command], { encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
  }
});

test("CLI rejects explicitly empty artifacts and lock paths", () => {
  for (const flag of ["--artifacts-dir", "--lock-dir"]) {
    const result = spawnSync(process.execPath, [
      join(root, "tools", "test-suite.mjs"), "run", "bench", "--platform", "linux", flag, "",
    ], { encoding: "utf8" });
    assert.equal(result.status, 2, result.stdout);
    assert.match(result.stderr, /requires a non-empty value/i);
  }
});

test("CLI dry-run rejects unknown platforms with configuration exit code", () => {
  const result = spawnSync(process.execPath, [
    join(root, "tools", "test-suite.mjs"),
    "dry-run",
    "pr-windows",
    "--platform",
    "plan9",
  ], { encoding: "utf8" });
  assert.equal(result.status, 2, result.stderr);
  assert.match(result.stderr, /unknown platform/i);
});
