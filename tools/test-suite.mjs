#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, rmdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { StringDecoder } from "node:string_decoder";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const DEFAULT_SUITE = join(ROOT, "tests", "suite.json");
const PLATFORMS = new Set(["windows", "linux", "macos"]);
const KINDS = new Set(["command", "workflow", "manual"]);
const STATUSES = new Set(["PASS", "FAIL", "BLOCKED", "INVALID", "NOT_APPLICABLE", "OBSERVED", "MANUAL"]);
const RUN_MARKER_ENV = "DDRUN_TEST_SUITE_RUN_ID";

class ConfigError extends Error {
  constructor(message) {
    super(message);
    this.name = "ConfigError";
  }
}

function fail(message) {
  throw new ConfigError(message);
}

function isStringArray(value) {
  return Array.isArray(value) && value.every((entry) => typeof entry === "string");
}

export function loadSuite(filePath = DEFAULT_SUITE) {
  let suite;
  try {
    suite = JSON.parse(readFileSync(filePath, "utf8"));
  } catch (error) {
    fail(`cannot load suite ${filePath}: ${error instanceof Error ? error.message : String(error)}`);
  }
  return validateSuite(suite);
}

export function validateSuite(suite) {
  if (suite?.schemaVersion !== 1) fail("unsupported suite schemaVersion");
  if (!isStringArray(suite.platforms) || suite.platforms.length === 0) fail("suite platforms must be a non-empty string array");
  for (const platform of suite.platforms) {
    if (!PLATFORMS.has(platform)) fail(`unknown platform ${platform}`);
  }
  const declaredPlatforms = new Set(suite.platforms);
  if (!Array.isArray(suite.suites) || suite.suites.length === 0) fail("suite list must be a non-empty array");

  const suiteIds = new Set();
  for (const entry of suite.suites) {
    if (!entry || typeof entry.id !== "string" || entry.id.length === 0) fail("suite id must be a non-empty string");
    if (suiteIds.has(entry.id)) fail(`duplicate suite id ${entry.id}`);
    suiteIds.add(entry.id);
    if (!KINDS.has(entry.kind)) fail(`unknown suite kind ${entry.kind}`);
    if (typeof entry.required !== "boolean") fail(`suite ${entry.id} must declare required`);
    if (!isStringArray(entry.platforms) || entry.platforms.length === 0) fail(`suite ${entry.id} platforms must be a non-empty string array`);
    for (const platform of entry.platforms) {
      if (!PLATFORMS.has(platform)) fail(`suite ${entry.id} has unknown platform ${platform}`);
      if (!declaredPlatforms.has(platform)) fail(`suite ${entry.id} platform ${platform} is not declared in suite platforms`);
    }
    if (entry.sideEffects !== undefined && typeof entry.sideEffects !== "boolean") fail(`suite ${entry.id} sideEffects must be boolean`);
    for (const key of ["requirementRefs", "qualityRefs", "legacyRefs"]) {
      if (entry[key] !== undefined && !isStringArray(entry[key])) fail(`suite ${entry.id} ${key} must be a string array`);
    }
    if (entry.toolchain !== undefined) {
      if (!entry.toolchain || typeof entry.toolchain !== "object" || Array.isArray(entry.toolchain)) fail(`suite ${entry.id} toolchain must be an object`);
      for (const [platform, toolchain] of Object.entries(entry.toolchain)) {
        if (!PLATFORMS.has(platform) || typeof toolchain !== "string" || toolchain.length === 0) fail(`suite ${entry.id} has invalid toolchain ${platform}`);
        if (!entry.platforms.includes(platform)) fail(`suite ${entry.id} toolchain platform ${platform} is not declared by the suite`);
      }
    }
    if (entry.exitCodeMap !== undefined) {
      for (const [code, status] of Object.entries(entry.exitCodeMap)) {
        if (!/^\d+$/.test(code) || !STATUSES.has(status)) fail(`suite ${entry.id} has invalid exitCodeMap ${code}=${status}`);
        if (code !== "0" && status === "PASS") fail(`suite ${entry.id} has non-zero exitCodeMap ${code}=PASS`);
      }
    }
    if (entry.kind === "command") {
      if (!Array.isArray(entry.commands) || entry.commands.length === 0) fail(`command suite ${entry.id} must declare commands`);
      const commandIds = new Set();
      for (const command of entry.commands) {
        if (!command || typeof command.id !== "string" || command.id.length === 0) fail(`suite ${entry.id} command id must be a non-empty string`);
        if (commandIds.has(command.id)) fail(`duplicate command id ${entry.id}/${command.id}`);
        commandIds.add(command.id);
        if (typeof command.program !== "string" || command.program.length === 0) fail(`command ${entry.id}/${command.id} program must be a non-empty string`);
        if (!isStringArray(command.args)) fail(`command ${entry.id}/${command.id} args must be a string array`);
        if (command.cwd !== undefined && (typeof command.cwd !== "string" || command.cwd.length === 0)) fail(`command ${entry.id}/${command.id} cwd must be a non-empty string`);
        if (command.platforms !== undefined) {
          if (!isStringArray(command.platforms) || command.platforms.length === 0) fail(`command ${entry.id}/${command.id} platforms must be a non-empty string array`);
          for (const platform of command.platforms) {
            if (!PLATFORMS.has(platform)) fail(`command ${entry.id}/${command.id} has unknown platform ${platform}`);
            if (!entry.platforms.includes(platform)) fail(`command ${entry.id}/${command.id} platform ${platform} is not declared by the suite`);
          }
        }
        if (command.env !== undefined) {
          if (!command.env || typeof command.env !== "object" || Array.isArray(command.env)) fail(`command ${entry.id}/${command.id} env must be an object`);
          for (const [key, value] of Object.entries(command.env)) {
            if (typeof value !== "string") fail(`command ${entry.id}/${command.id} env ${key} must be a string`);
          }
        }
        if (command.exitCodeMap !== undefined) {
          for (const [code, status] of Object.entries(command.exitCodeMap)) {
            if (!/^\d+$/.test(code) || !STATUSES.has(status)) fail(`command ${entry.id}/${command.id} has invalid exitCodeMap ${code}=${status}`);
            if (code !== "0" && status === "PASS") fail(`command ${entry.id}/${command.id} has non-zero exitCodeMap ${code}=PASS`);
          }
        }
      }
    } else if (typeof entry.ref !== "string" || entry.ref.length === 0) {
      fail(`${entry.kind} suite ${entry.id} must declare ref`);
    }
    if (entry.selectors !== undefined && !isStringArray(entry.selectors)) {
      fail(`${entry.kind} ${entry.id} selectors must be a string array`);
    }
  }

  if (!suite.views || typeof suite.views !== "object" || Array.isArray(suite.views) || Object.keys(suite.views).length === 0) fail("views must be a non-empty object");
  for (const [name, view] of Object.entries(suite.views)) {
    if (!view || typeof view !== "object" || Array.isArray(view)) fail(`view ${name} must be an object`);
    if (view.extends !== undefined && !isStringArray(view.extends)) fail(`view ${name} extends must be a string array`);
    if (view.suites !== undefined && !isStringArray(view.suites)) fail(`view ${name} suites must be a string array`);
    for (const parent of view.extends ?? []) {
      if (!suite.views[parent]) fail(`view ${name} extends unknown view ${parent}`);
    }
    for (const id of view.suites ?? []) {
      if (!suiteIds.has(id)) fail(`view ${name} references unknown suite ${id}`);
    }
  }

  const visiting = new Set();
  const visited = new Set();
  function visit(name) {
    if (visiting.has(name)) fail(`view inheritance cycle at ${name}`);
    if (visited.has(name)) return;
    visiting.add(name);
    for (const parent of suite.views[name].extends ?? []) visit(parent);
    visiting.delete(name);
    visited.add(name);
  }
  for (const name of Object.keys(suite.views)) visit(name);
  return suite;
}

export function resolveView(suite, viewId, platform) {
  if (!PLATFORMS.has(platform)) fail(`unknown platform ${platform}`);
  if (!suite.views?.[viewId]) fail(`unknown view ${viewId}`);
  const resolved = [];
  const seen = new Set();
  function add(id) {
    if (seen.has(id)) return;
    const entry = suite.suites.find((candidate) => candidate.id === id);
    if (!entry) fail(`unknown suite ${id}`);
    seen.add(id);
    resolved.push(id);
  }
  function expand(name) {
    const view = suite.views[name];
    for (const parent of view.extends ?? []) expand(parent);
    for (const id of view.suites ?? []) add(id);
  }
  expand(viewId);
  if (resolved.length === 0) fail(`view ${viewId} is empty`);
  return resolved;
}

export function discoverNodeTests(toolsDir) {
  return readdirSync(toolsDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".test.mjs"))
    .map((entry) => entry.name)
    .sort();
}

export function buildDryRun(suite, viewId, platform, baseEnv = {}) {
  const ids = resolveView(suite, viewId, platform);
  const nodeTests = discoverNodeTests(join(ROOT, "tools")).map((name) => `tools/${name}`);
  const suites = ids.map((id) => {
    const entry = suite.suites.find((candidate) => candidate.id === id);
    if (!entry.platforms.includes(platform)) {
      return { id, kind: entry.kind, required: entry.required, applicable: false, reason: "platform not declared", legacyRefs: entry.legacyRefs, commands: [] };
    }
    if (entry.kind !== "command") {
      return {
        id,
        kind: entry.kind,
        required: entry.required,
        applicable: true,
        ref: entry.ref,
        selectors: entry.selectors,
        legacyRefs: entry.legacyRefs ?? entry.selectors,
        requirementRefs: entry.requirementRefs,
        qualityRefs: entry.qualityRefs,
        commands: [],
      };
    }
    const commands = entry.commands
      .filter((command) => !command.platforms || command.platforms.includes(platform))
      .map((command) => {
        const env = { ...baseEnv, ...command.env };
        const toolchain = entry.toolchain?.[platform];
        if (toolchain) env.RUSTUP_TOOLCHAIN = toolchain;
        const args = entry.id === "node-tools"
          ? command.args.flatMap((arg) => arg === "tools/*.test.mjs" ? nodeTests : [arg])
          : [...command.args];
        return {
          id: command.id,
          program: command.program,
          args,
          cwd: command.cwd === undefined ? ROOT : resolve(ROOT, command.cwd),
          env,
          exitCodeMap: { ...entry.exitCodeMap, ...command.exitCodeMap },
        };
      });
    return {
      id,
      kind: entry.kind,
      required: entry.required,
      applicable: commands.length > 0,
      reason: commands.length > 0 ? undefined : "no command for platform",
      legacyRefs: entry.legacyRefs,
      commands,
    };
  });
  return { view: viewId, platform, suites };
}

export function classifyExit(result, command) {
  if (result.error || result.status === null || result.status === undefined) return "INVALID";
  return command.exitCodeMap?.[String(result.status)] ?? "INVALID";
}

export function aggregateStatuses(results) {
  const counts = {};
  for (const result of results) counts[result.status] = (counts[result.status] ?? 0) + 1;
  if (results.length === 0) return { status: "INVALID", exitCode: 1, counts };
  const required = results.filter((result) => result.required);
  const invalid = required.find((result) => !["PASS", "NOT_APPLICABLE"].includes(result.status));
  if (invalid) {
    const status = ["FAIL", "BLOCKED", "MANUAL"].includes(invalid.status) ? invalid.status : "INVALID";
    return { status, exitCode: 1, counts };
  }
  if (required.length === 0) return { status: "OBSERVED", exitCode: 0, counts };
  return { status: "PASS", exitCode: 0, counts };
}

export function snapshotMode(value) {
  if (value === undefined || value === null) return "compare";
  const normalized = String(value).trim().toLowerCase();
  if (["0", "false", "no", "off"].includes(normalized)) return "compare";
  if (["1", "true", "yes", "on"].includes(normalized)) return "update";
  return "invalid";
}

const TESTING_DOC_START = "<!-- BEGIN GENERATED TEST SUITE -->";
const TESTING_DOC_END = "<!-- END GENERATED TEST SUITE -->";

export function renderGeneratedBlock(suite) {
  const lines = [
    TESTING_DOC_START,
    "",
    "## 快速开始",
    "",
    "```bash",
    "node tools/test-suite.mjs validate",
    "node tools/test-suite.mjs list",
    "node tools/test-suite.mjs dry-run pr-windows --platform windows",
    "node tools/test-suite.mjs run quality --platform windows",
    "node tools/test-suite.mjs run core --platform windows",
    "node tools/test-suite.mjs run cli-integration --platform windows",
    "node tools/test-suite.mjs run deps --platform linux",
    "node tools/test-suite.mjs run visual --platform windows",
    "node tools/test-suite.mjs docs --check",
    "```",
    "",
    "Linux/macOS 将 `--platform` 替换为 `linux` 或 `macos`。带副作用的验收必须显式传入 `--accept-side-effects`。",
    "`run` 的命令套件平台必须与宿主一致；跨平台规划使用 `dry-run`。",
    "CI 的 dependencies 与 snapshot job 分别通过 `deps` 与 `visual` 套件执行；`visual` 的 `UPDATE_SNAPSHOTS` 由 CI job 显式提供。",
    "锁目录存在即视为占用；runner 不自动删除未知、残缺或 owner 已非活跃的锁，确认无运行实例后可人工清理。",
    "",
    "## 状态与退出码",
    "",
    "| 状态 | 含义 | 退出码 |",
    "|---|---|---|",
    "| `PASS` | 实际执行且全部判据通过 | 0 |",
    "| `FAIL` | 实际执行但功能、性能或产物判据失败 | 1 |",
    "| `BLOCKED` | 前置、平台或环境不满足 | 1 |",
    "| `INVALID` | 配置、证据或执行方法无效 | 1 |",
    "| `NOT_APPLICABLE` | 注册表明确声明的平台不适用 | 0 |",
    "| `OBSERVED` | 观察项，不计入通过数 | 0 |",
    "| `MANUAL` | 待人工执行，不计入通过数 | 1 |",
    "",
    "runner 自身配置错误（含未知或重复参数）退出码为 `2`。显式选中的套件出现 `FAIL/BLOCKED/INVALID/MANUAL` 时均为 `1`。",
    "`workflow` 套件在本地 runner 返回 `BLOCKED`；`manual` 套件返回 `MANUAL`，两者都不会自动执行。",
    "命令超时记为 `FAIL`；`SIGINT`/`SIGTERM` 取消记为 `BLOCKED`，停止后续套件、清理子进程并释放锁。",
    "POSIX 运行期持续追踪后代，并通过继承的运行标记识别 reparent 后的 `detached` 后代；进程表不可用时会显式记录未验证清理。stdout/stderr 按 UTF-8 流式解码后写入产物。",
    "",
    "## 套件",
    "",
    "| ID | 类型 | required | 平台 | 副作用 | 需求/质量引用 |",
    "|---|---|---|---|---|---|",
  ];
  for (const entry of suite.suites) {
    const refs = [...(entry.requirementRefs ?? []), ...(entry.qualityRefs ?? [])].join(", ") || "—";
    lines.push(`| \`${entry.id}\` | ${entry.kind} | ${entry.required ? "是" : "否"} | ${entry.platforms.join("/")} | ${entry.sideEffects ? "是" : "否"} | ${refs} |`);
  }
  lines.push(
    "",
    "## 视图",
    "",
    "| 视图 | 继承 | 套件 |",
    "|---|---|---|",
  );
  for (const [name, view] of Object.entries(suite.views)) {
    lines.push(`| \`${name}\` | ${(view.extends ?? []).join(", ") || "—"} | ${(view.suites ?? []).join(", ") || "—"} |`);
  }
  lines.push(
    "",
    "## 产物与复现",
    "",
    "每次运行写入 `target/test-results/<run-id>/`：",
    "",
    "- `summary.json`：选择、请求平台、真实 `hostPlatform`、套件 `suites`、命令 `results`、同源 Git 溯源（commit/tree/dirty）、CI 声明 `ciCommit` 与一致性 `provenanceMatches`（无 CI 声明时为 `null`）、退出码和原始输出。",
    "- `junit.xml`：命令级 JUnit，不伪装成逐测试函数解析。",
    "- `*.stdout.log` / `*.stderr.log`：子进程原始日志。",
    "- `SHA256SUMS`：除自身外目录内全部产物的 SHA256 校验清单。",
    "",
    "注册表源为 `tests/suite.json`；本文件由 `node tools/test-suite.mjs docs --write` 生成，CI 使用 `docs --check` 检查漂移。",
    "自定义 `--artifacts-dir` 必须为空；非空时按配置错误退出 `2`，不删除或覆盖旧文件。",
    "",
    TESTING_DOC_END,
  );
  return lines.join("\n");
}

function renderTestingDoc(suite) {
  return [
    "# 测试集使用指南",
    "",
    "> 状态：生效中 ｜ 版本：v1.2 ｜ 最后更新：2026-11-30",
    "> 关联：[CONTRIBUTING.md](../CONTRIBUTING.md) · [INDEX.md](./INDEX.md) · [suite.json](../tests/suite.json)",
    "",
    renderGeneratedBlock(suite),
    "",
  ].join("\n");
}

export function checkTestingDoc(filePath, suite) {
  if (!existsSync(filePath)) return false;
  const actual = readFileSync(filePath, "utf8").replace(/\r\n/g, "\n");
  const expected = renderTestingDoc(suite).replace(/\r\n/g, "\n");
  return actual === expected;
}

export function writeTestingDoc(filePath, suite) {
  mkdirSync(dirname(filePath), { recursive: true });
  writeFileSync(filePath, renderTestingDoc(suite));
}

function processAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === "EPERM";
  }
}

export async function withSuiteLock(lockDir, operation, options = {}) {
  mkdirSync(dirname(lockDir), { recursive: true });
  try {
    mkdirSync(lockDir);
  } catch (error) {
    if (error?.code !== "EEXIST") throw error;
    let owner;
    try {
      if (lstatSync(lockDir).isDirectory()) {
        owner = JSON.parse(readFileSync(join(lockDir, "owner.json"), "utf8"));
      }
    } catch {
      owner = undefined;
    }
    const detail = owner && processAlive(owner.pid)
      ? `pid ${owner.pid}`
      : "owner metadata missing, invalid, or inactive";
    throw new Error(`suite lock is not available: ${lockDir} (${detail})`);
  }

  const owner = { pid: process.pid, runId: randomUUID(), startedAt: new Date().toISOString() };
  const ownerPath = join(lockDir, "owner.json");
  try {
    (options.writeOwner ?? writeFileSync)(ownerPath, JSON.stringify(owner, null, 2));
  } catch (error) {
    try {
      rmSync(ownerPath, { force: true });
      rmdirSync(lockDir);
    } catch {
      // Foreign content makes the lock unverifiable, so leave it in place.
    }
    throw error;
  }
  try {
    return await operation();
  } finally {
    try {
      const current = JSON.parse(readFileSync(join(lockDir, "owner.json"), "utf8"));
      if (current.runId === owner.runId) rmSync(lockDir, { recursive: true, force: true });
    } catch {
      // An unverifiable lock is left in place rather than risking deletion of another owner's directory.
    }
  }
}

export function parseLinuxProcStat(stat) {
  const pidMatch = stat.match(/^\s*(\d+)\s+\(/);
  const close = stat.lastIndexOf(")");
  if (!pidMatch || close === -1) return null;
  const fields = stat.slice(close + 2).trim().split(/\s+/);
  if (fields.length < 20) return null;
  return { pid: Number(pidMatch[1]), ppid: Number(fields[1]), started: fields[19] };
}

function readLinuxProcessTable() {
  const table = new Map();
  try {
    for (const entry of readdirSync("/proc", { withFileTypes: true })) {
      if (!entry.isDirectory() || !/^\d+$/.test(entry.name)) continue;
      try {
        const processInfo = parseLinuxProcStat(readFileSync(`/proc/${entry.name}/stat`, "utf8"));
        if (processInfo) table.set(processInfo.pid, processInfo);
      } catch {
        // The process exited between enumeration and reading.
      }
    }
    return table.size === 0 ? null : table;
  } catch {
    return null;
  }
}

export function readPosixProcessTable({ allowPsFallback = true } = {}) {
  if (process.platform === "linux") {
    const linuxTable = readLinuxProcessTable();
    if (linuxTable) return linuxTable;
    if (!allowPsFallback) return null;
  }
  const result = spawnSync("ps", ["-A", "-o", "pid=,ppid=,lstart="], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 2000,
  });
  if (result.error || result.status !== 0) return null;
  const table = new Map();
  for (const line of result.stdout.split(/\r?\n/)) {
    const match = line.match(/^\s*(\d+)\s+(\d+)\s+(.+)$/);
    if (!match) continue;
    const pid = Number(match[1]);
    table.set(pid, { pid, ppid: Number(match[2]), started: match[3].trim() });
  }
  return table.size === 0 ? null : table;
}

function readMarkedPosixProcesses(table, runId) {
  if (!table || !runId) return [];
  const needle = `${RUN_MARKER_ENV}=${runId}`;
  const marked = [];
  if (process.platform === "linux") {
    const marker = Buffer.from(`${needle}\0`);
    for (const processInfo of table.values()) {
      try {
        if (readFileSync(`/proc/${processInfo.pid}/environ`).includes(marker)) marked.push(processInfo);
      } catch {
        // The process exited or its environment is not readable.
      }
    }
  } else if (process.platform === "darwin") {
    const result = spawnSync("ps", ["-Aww", "-E", "-o", "pid=,ppid=,lstart=,command="], {
      encoding: "utf8",
      windowsHide: true,
      timeout: 2000,
    });
    if (!result.error && result.status === 0) {
      for (const line of result.stdout.split(/\r?\n/)) {
        const match = line.match(/^\s*(\d+)\s+(\d+)\s+(.+)$/);
        if (!match || !match[3].includes(needle)) continue;
        const processInfo = table.get(Number(match[1]));
        if (processInfo) marked.push(processInfo);
      }
    }
  }
  return marked;
}

export function collectPosixDescendants(rootPids, table) {
  const roots = new Set(rootPids);
  const visited = new Set(roots);
  const descendants = [];
  const queue = [...roots];
  for (let index = 0; index < queue.length; index += 1) {
    for (const processInfo of table.values()) {
      if (processInfo.ppid !== queue[index] || visited.has(processInfo.pid)) continue;
      visited.add(processInfo.pid);
      descendants.push(processInfo);
      queue.push(processInfo.pid);
    }
  }
  return descendants;
}

export function signalPosixProcesses(processes, signal, table, kill = (pid, sign) => process.kill(pid, sign)) {
  for (const processInfo of processes) {
    const current = table?.get(processInfo.pid);
    // A reused PID with a different start time is no longer the tracked process.
    if (!current || current.started !== processInfo.started) continue;
    try {
      kill(processInfo.pid, signal);
    } catch {
      // The process already exited.
    }
  }
}

function mergeTrackedPosixDescendants(table, child, rootProcess, tracked) {
  if (!table) return;
  const roots = [];
  if (child.exitCode === null && child.signalCode === null
    && (!rootProcess || table.get(child.pid)?.started === rootProcess.started)) {
    roots.push(child.pid);
  }
  for (const processInfo of tracked.values()) {
    if (table.get(processInfo.pid)?.started === processInfo.started) roots.push(processInfo.pid);
  }
  for (const processInfo of collectPosixDescendants(roots, table)) {
    tracked.set(processInfo.pid, processInfo);
  }
}

function signalPosixRoot(child, rootProcess, table, signal) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  if (!table) {
    child.kill(signal);
    return;
  }
  const current = table.get(child.pid);
  if (!rootProcess || current?.started !== rootProcess.started) return;
  try {
    process.kill(-child.pid, signal);
  } catch {
    child.kill(signal);
  }
}

async function terminateChild(child, rootProcess, tracked, options = {}) {
  if (!child.pid) return;
  if (process.platform === "win32") {
    await new Promise((resolve) => {
      let settled = false;
      const finish = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      const killer = spawn("taskkill", ["/PID", String(child.pid), "/T", "/F"], {
        stdio: "ignore",
        windowsHide: true,
        shell: false,
      });
      const force = setTimeout(() => {
        child.kill();
        finish();
      }, 3000);
      killer.once("error", () => {
        clearTimeout(force);
        child.kill();
        finish();
      });
      killer.once("close", (code) => {
        clearTimeout(force);
        if (code !== 0) child.kill();
        finish();
      });
    });
    return;
  }
  const readProcessTable = options.readPosixProcessTable ?? readPosixProcessTable;
  const initialTable = readProcessTable();
  const initialRoot = initialTable?.get(child.pid);
  if (!rootProcess && child.exitCode === null && child.signalCode === null) rootProcess = initialRoot;
  mergeTrackedPosixDescendants(initialTable, child, rootProcess, tracked);
  for (const processInfo of readMarkedPosixProcesses(initialTable, options.runId)) tracked.set(processInfo.pid, processInfo);
  signalPosixProcesses([...tracked.values()].reverse(), "SIGTERM", initialTable);
  signalPosixRoot(child, rootProcess, initialTable, "SIGTERM");
  await new Promise((resolve) => setTimeout(resolve, 200));
  const finalTable = readProcessTable();
  mergeTrackedPosixDescendants(finalTable, child, rootProcess, tracked);
  for (const processInfo of readMarkedPosixProcesses(finalTable, options.runId)) tracked.set(processInfo.pid, processInfo);
  signalPosixProcesses([...tracked.values()].reverse(), "SIGKILL", finalTable);
  signalPosixRoot(child, rootProcess, finalTable, "SIGKILL");
  if (options.trackingError || !initialTable || !finalTable) {
    throw new Error("POSIX process table unavailable; descendant cleanup unverified");
  }
  if ((child.exitCode !== null || child.signalCode !== null) && tracked.size === 0) {
    throw new Error("POSIX root exited before descendant tracking; cleanup unverified");
  }
}

export async function executeCommand(command, options = {}) {
  const timeoutMs = options.timeoutMs ?? 900_000;
  const startedAt = new Date().toISOString();
  const started = Date.now();
  const runId = randomUUID();
  const baseEnv = options.env ?? process.env;
  const childEnv = process.platform === "win32" ? baseEnv : { ...baseEnv, [RUN_MARKER_ENV]: runId };
  let child;
  try {
    child = spawn(command.program, command.args, {
      cwd: options.cwd ?? ROOT,
      env: childEnv,
      stdio: ["ignore", "pipe", "pipe"],
      shell: false,
      windowsHide: true,
      detached: process.platform !== "win32",
    });
  } catch (error) {
    return {
      id: command.id,
      program: command.program,
      args: command.args,
      status: "INVALID",
      exitCode: null,
      signal: null,
      timedOut: false,
      stdout: "",
      stderr: "",
      error: error instanceof Error ? error.message : String(error),
      startedAt,
      finishedAt: new Date().toISOString(),
      durationMs: Date.now() - started,
    };
  }

  // 早置信号守卫（2026-12-06 macOS 门禁偶发修复）：紧接 spawn 的
  // `readProcessTable()` 在 macOS 上是同步 `spawnSync("ps")`，慢 runner 上可达
  // 数十毫秒；被测命令若在这段窗口内给本进程发 SIGTERM（`runSuite stops after a
  // command is cancelled by a signal` 就是这种夹具），此时还没有监听器，默认动作
  // 直接终止进程（外层看到 `status: null`），取消/清理逻辑完全没机会执行。
  // 这里先挂一个只记账的守卫，正式监听器装好后把信号补投递一次。
  let earlySignal = null;
  const earlySignalGuard = (signal) => {
    earlySignal ??= signal;
  };
  const releaseEarlySignalGuard = () => {
    process.removeListener("SIGINT", earlySignalGuard);
    process.removeListener("SIGTERM", earlySignalGuard);
  };
  process.on("SIGINT", earlySignalGuard);
  process.on("SIGTERM", earlySignalGuard);

  // Track descendants while the root is alive so reparenting cannot hide them.
  const readProcessTable = options.readPosixProcessTable ?? readPosixProcessTable;
  let rootProcess = null;
  const trackedPosixProcesses = new Map();
  let trackingTimer;
  let posixTrackingError = false;
  if (process.platform !== "win32") {
    const initialTable = readProcessTable();
    rootProcess = initialTable?.get(child.pid) ?? null;
    posixTrackingError = initialTable === null;
    mergeTrackedPosixDescendants(initialTable, child, rootProcess, trackedPosixProcesses);
    if (process.platform === "linux") {
      const intervalMs = Number.isInteger(options.trackingIntervalMs) && options.trackingIntervalMs > 0
        ? options.trackingIntervalMs : 500;
      trackingTimer = setInterval(() => {
        const table = readProcessTable(false);
        if (!table) posixTrackingError = true;
        mergeTrackedPosixDescendants(table, child, rootProcess, trackedPosixProcesses);
      }, intervalMs);
      trackingTimer.unref?.();
    }
  }

  let stdout = "";
  let stderr = "";
  const stdoutDecoder = new StringDecoder("utf8");
  const stderrDecoder = new StringDecoder("utf8");
  child.stdout.on("data", (chunk) => {
    stdout += stdoutDecoder.write(chunk);
    options.onStdout?.(chunk);
  });
  child.stderr.on("data", (chunk) => {
    stderr += stderrDecoder.write(chunk);
    options.onStderr?.(chunk);
  });

  let timedOut = false;
  let cancelledBy;
  let cleanupError;
  let settled = false;
  let finish;
  const completion = new Promise((resolve) => { finish = resolve; });
  const signalHandlers = new Map();
  const restoreSignalHandlers = () => {
    for (const [signal, handler] of signalHandlers) process.removeListener(signal, handler);
    signalHandlers.clear();
    releaseEarlySignalGuard();
  };
  const complete = (value) => {
    if (settled) return;
    settled = true;
    stdout += stdoutDecoder.end();
    stderr += stderrDecoder.end();
    clearTimeout(timer);
    clearInterval(trackingTimer);
    restoreSignalHandlers();
    finish(value);
  };
  const cleanupAndComplete = async (signal) => {
    clearInterval(trackingTimer);
    try {
      await terminateChild(child, rootProcess, trackedPosixProcesses, {
        readPosixProcessTable: readProcessTable,
        runId,
        trackingError: posixTrackingError,
      });
    } catch (error) {
      cleanupError = error instanceof Error ? error.message : String(error);
      child.kill();
    } finally {
      child.stdout?.destroy();
      child.stderr?.destroy();
      child.kill();
      child.unref?.();
      complete({ status: null, signal, error: cleanupError });
    }
  };
  const onSignal = (signal) => {
    if (settled || timedOut || cancelledBy) return;
    cancelledBy = signal;
    void cleanupAndComplete(signal);
  };
  for (const signal of ["SIGINT", "SIGTERM"]) {
    const handler = () => onSignal(signal);
    process.on(signal, handler);
    signalHandlers.set(signal, handler);
  }
  // 正式监听器已就位：卸掉早置守卫，并把守卫期间收到的信号补投递。
  releaseEarlySignalGuard();
  if (earlySignal) onSignal(earlySignal);
  const timer = setTimeout(() => {
    if (settled || timedOut || cancelledBy) return;
    timedOut = true;
    void cleanupAndComplete("SIGTERM");
  }, timeoutMs);

  child.once("error", (error) => {
    if (!timedOut && !cancelledBy) complete({ status: null, signal: null, error });
  });
  child.once("close", (status, signal) => {
    if (!timedOut && !cancelledBy) complete({ status, signal });
  });

  const outcome = await completion;
  const status = timedOut ? "FAIL" : cancelledBy ? "BLOCKED" : cleanupError ? "BLOCKED" : classifyExit(outcome, command);
  return {
    id: command.id,
    program: command.program,
    args: command.args,
    status,
    exitCode: outcome.status,
    signal: outcome.signal,
    timedOut,
    cancelled: Boolean(cancelledBy),
    stdout,
    stderr,
    error: outcome.error instanceof Error ? outcome.error.message : outcome.error,
    cleanupError,
    startedAt,
    finishedAt: new Date().toISOString(),
    durationMs: Date.now() - started,
  };
}

export async function runSuite(suite, suiteId, platform, options = {}) {
  const entry = suite.suites.find((candidate) => candidate.id === suiteId);
  if (!entry) fail(`unknown suite ${suiteId}`);
  if (!entry.platforms.includes(platform)) {
    return { suiteId, status: "NOT_APPLICABLE", exitCode: 0, results: [], reason: "platform not declared" };
  }
  if (entry.sideEffects && !options.acceptSideEffects) fail(`suite ${suiteId} has side effects; explicit opt-in is required`);
  const startedAt = new Date().toISOString();
  if (entry.kind !== "command") {
    const status = entry.kind === "manual" ? "MANUAL" : "BLOCKED";
    return {
      suiteId,
      status,
      exitCode: 1,
      reason: `${entry.kind} suite ${suiteId} requires its workflow or manual procedure`,
      startedAt,
      finishedAt: new Date().toISOString(),
      results: [{ id: `${suiteId}/${entry.kind}`, suiteId, commandId: entry.kind, status, exitCode: null, stdout: "", stderr: "", timedOut: false, reason: `${entry.kind} execution is not available in the local runner` }],
    };
  }
  const commands = entry.commands.filter((command) => !command.platforms || command.platforms.includes(platform));
  if (commands.length === 0) {
    return { suiteId, status: "BLOCKED", exitCode: 1, results: [], reason: "no command for platform" };
  }
  const results = [];
  const nodeTests = entry.id === "node-tools"
    ? discoverNodeTests(join(ROOT, "tools")).map((name) => `tools/${name}`)
    : [];
  for (const command of commands) {
    const env = { ...options.baseEnv ?? process.env, ...command.env };
    const toolchain = entry.toolchain?.[platform];
    if (toolchain) env.RUSTUP_TOOLCHAIN = toolchain;
    const result = await executeCommand({
      ...command,
      args: entry.id === "node-tools"
        ? command.args.flatMap((arg) => arg === "tools/*.test.mjs" ? nodeTests : [arg])
        : command.args,
      exitCodeMap: { ...entry.exitCodeMap, ...command.exitCodeMap },
    }, {
      cwd: command.cwd === undefined ? ROOT : resolve(ROOT, command.cwd),
      env,
      timeoutMs: options.timeoutMs ?? 900_000,
      onStdout: options.onStdout,
      onStderr: options.onStderr,
    });
    results.push({ ...result, suiteId, commandId: command.id });
    if (result.cancelled) break;
  }
  const summary = aggregateStatuses(results.map((result) => ({ id: result.id, required: true, status: result.status })));
  return { suiteId, status: summary.status, exitCode: summary.exitCode, results, startedAt, finishedAt: new Date().toISOString() };
}

function deriveStatus(results) {
  if (results.length === 0) return "INVALID";
  if (results.some((result) => result.status === "INVALID")) return "INVALID";
  if (results.some((result) => result.status === "BLOCKED")) return "BLOCKED";
  if (results.some((result) => result.status === "FAIL")) return "FAIL";
  if (results.some((result) => result.status === "MANUAL")) return "MANUAL";
  return "PASS";
}

function xmlEscape(value) {
  return String(value ?? "")
    .replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/g, "\uFFFD")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

export function writeArtifacts(artifactsDir, results, metadata = {}) {
  mkdirSync(artifactsDir, { recursive: true });
  const status = metadata.status ?? deriveStatus(results);
  const exitCode = metadata.exitCode ?? (status === "PASS" ? 0 : 1);
  const counts = {};
  for (const result of results) counts[result.status] = (counts[result.status] ?? 0) + 1;
  const summary = {
    schemaVersion: 1,
    generatedAt: new Date().toISOString(),
    ...metadata,
    status,
    exitCode,
    counts,
    results,
  };
  const summaryPath = join(artifactsDir, "summary.json");
  const junitPath = join(artifactsDir, "junit.xml");
  writeFileSync(summaryPath, `${JSON.stringify(summary, null, 2)}\n`);
  const cases = results.map((result) => {
    const time = (result.durationMs ?? 0) / 1000;
    const classname = `dd-run.${xmlEscape(result.suiteId ?? "suite")}`;
    const name = xmlEscape(result.commandId ?? result.id ?? "command");
    if (["FAIL", "INVALID"].includes(result.status)) {
      return `    <testcase classname="${classname}" name="${name}" time="${time}"><failure message="${xmlEscape(result.error ?? result.cleanupError ?? result.status)}">${xmlEscape(result.stderr || result.stdout)}</failure></testcase>`;
    }
    if (["BLOCKED", "MANUAL", "OBSERVED", "NOT_APPLICABLE"].includes(result.status)) {
      return `    <testcase classname="${classname}" name="${name}" time="${time}"><skipped message="${xmlEscape(result.reason ?? result.status)}"/></testcase>`;
    }
    return `    <testcase classname="${classname}" name="${name}" time="${time}"/>`;
  }).join("\n");
  const failures = results.filter((result) => ["FAIL", "INVALID"].includes(result.status)).length;
  const skipped = results.filter((result) => ["BLOCKED", "MANUAL", "OBSERVED", "NOT_APPLICABLE"].includes(result.status)).length;
  const totalSeconds = results.reduce((total, result) => total + (result.durationMs ?? 0), 0) / 1000;
  writeFileSync(junitPath, `<?xml version="1.0" encoding="UTF-8"?>\n<testsuite name="dd-run" tests="${results.length}" failures="${failures}" skipped="${skipped}" time="${totalSeconds}">\n${cases}\n  </testsuite>\n`);
  const sha256Path = join(artifactsDir, "SHA256SUMS");
  const artifactNames = readdirSync(artifactsDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name !== "SHA256SUMS")
    .map((entry) => entry.name)
    .sort();
  const checksums = artifactNames.map((name) =>
    `${createHash("sha256").update(readFileSync(join(artifactsDir, name))).digest("hex")}  ${name}\n`);
  writeFileSync(sha256Path, checksums.join(""));
  return { summaryPath, junitPath, sha256Path };
}

export function collectGitMetadata(cwd = ROOT) {
  const run = (...args) => spawnSync("git", ["--no-optional-locks", ...args], { cwd, encoding: "utf8" });
  const commit = run("rev-parse", "HEAD");
  if (commit.error || commit.status !== 0) {
    return { commit: null, tree: null, dirty: null, error: commit.error?.message ?? commit.stderr?.trim() ?? "git metadata unavailable" };
  }
  const tree = run("rev-parse", "HEAD^{tree}");
  const status = run("status", "--porcelain=v1", "--untracked-files=normal");
  if (tree.error || tree.status !== 0 || status.error || status.status !== 0) {
    return { commit: commit.stdout.trim(), tree: null, dirty: null, error: "incomplete git metadata" };
  }
  return { commit: commit.stdout.trim(), tree: tree.stdout.trim(), dirty: status.stdout.length > 0 };
}

function lockContainsArtifacts(lockDir, artifactsDir) {
  const value = relative(lockDir, artifactsDir);
  return value === "" || (!isAbsolute(value) && value !== ".." && !value.startsWith(`..${sep}`));
}

function prepareArtifactsDir(artifactsDir) {
  try {
    if (!lstatSync(artifactsDir).isDirectory()) throw new Error(`artifacts path is not a directory: ${artifactsDir}`);
    if (readdirSync(artifactsDir).length > 0) fail(`artifacts directory must be empty: ${artifactsDir}`);
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
    mkdirSync(artifactsDir, { recursive: true });
  }
}

function currentPlatform() {
  if (process.platform === "win32") return "windows";
  if (process.platform === "darwin") return "macos";
  return "linux";
}

async function main(argv) {
  const [command, ...rest] = argv;
  const suite = loadSuite();
  if (command === "list") {
    if (rest.length > 0) fail("list does not accept arguments");
    console.log(JSON.stringify({ suites: suite.suites.map(({ id, kind, required, platforms }) => ({ id, kind, required, platforms })), views: Object.keys(suite.views) }, null, 2));
    return;
  }
  if (command === "validate") {
    if (rest.length > 0) fail("validate does not accept arguments");
    console.log(`suite valid: ${suite.suites.length} suites, ${Object.keys(suite.views).length} views`);
    return;
  }
  if (command === "dry-run") {
    const [viewId, ...flags] = rest;
    let platform = currentPlatform();
    let platformSeen = false;
    for (let index = 0; index < flags.length; index += 1) {
      if (flags[index] !== "--platform" || index + 1 >= flags.length) fail("dry-run only accepts --platform <platform>");
      if (platformSeen) fail("dry-run does not accept duplicate --platform");
      platformSeen = true;
      platform = flags[index + 1];
      index += 1;
    }
    if (!suite.platforms.includes(platform)) fail(`unknown platform ${platform}`);
    console.log(JSON.stringify(buildDryRun(suite, viewId, platform), null, 2));
    return;
  }
  if (command === "docs") {
    if (new Set(rest).size !== rest.length) fail("docs does not accept duplicate options");
    const flags = new Set(rest);
    if (flags.size !== 1 || (!flags.has("--check") && !flags.has("--write"))) fail("docs requires exactly one of --check or --write");
    const filePath = join(ROOT, "docs", "testing.md");
    if (flags.has("--write")) {
      writeTestingDoc(filePath, suite);
      console.log(`wrote ${filePath}`);
      return;
    }
    if (!checkTestingDoc(filePath, suite)) {
      console.error("docs/testing.md is missing or stale; run node tools/test-suite.mjs docs --write");
      process.exitCode = 1;
      return;
    }
    console.log("docs/testing.md is up to date");
    return;
  }
  if (command === "run") {
    const [selection, ...flags] = rest;
    let platform = currentPlatform();
    let timeoutMs = 900_000;
    let acceptSideEffects = false;
    let artifactsDir;
    let lockDir;
    const seenFlags = new Set();
    for (let index = 0; index < flags.length; index += 1) {
      const flag = flags[index];
      if (seenFlags.has(flag)) fail(`duplicate run option ${flag}`);
      seenFlags.add(flag);
      if (flag === "--accept-side-effects") {
        acceptSideEffects = true;
      } else if (flag === "--platform" || flag === "--timeout-ms" || flag === "--artifacts-dir" || flag === "--lock-dir") {
        if (index + 1 >= flags.length) fail(`${flag} requires a value`);
        const value = flags[++index];
        if ((flag === "--artifacts-dir" || flag === "--lock-dir") && value.length === 0) fail(`${flag} requires a non-empty value`);
        if (flag === "--platform") platform = value;
        if (flag === "--timeout-ms") timeoutMs = Number(value);
        if (flag === "--artifacts-dir") artifactsDir = resolve(ROOT, value);
        if (flag === "--lock-dir") lockDir = resolve(ROOT, value);
      } else {
        fail(`unknown run option ${flag}`);
      }
    }
    if (!selection) fail("run requires a suite or view");
    if (!suite.platforms.includes(platform)) fail(`unknown platform ${platform}`);
    if (!Number.isInteger(timeoutMs) || timeoutMs <= 0) fail("--timeout-ms must be a positive integer");
    const ids = suite.views[selection]
      ? resolveView(suite, selection, platform)
      : suite.suites.some((entry) => entry.id === selection) ? [selection] : fail(`unknown suite or view ${selection}`);
    const hostPlatform = currentPlatform();
    const mismatchedSuite = ids.map((id) => suite.suites.find((entry) => entry.id === id)).find((entry) =>
      entry.kind === "command"
      && entry.platforms.includes(platform)
      && entry.commands.some((command) => !command.platforms || command.platforms.includes(platform))
      && platform !== hostPlatform);
    if (mismatchedSuite) fail(`suite ${mismatchedSuite.id} platform ${platform} does not match host platform ${hostPlatform}`);
    if (!acceptSideEffects) {
      const sideEffectSuite = ids.map((id) => suite.suites.find((entry) => entry.id === id)).find((entry) =>
        entry.sideEffects && entry.platforms.includes(platform));
      if (sideEffectSuite) fail(`suite ${sideEffectSuite.id} has side effects; pass --accept-side-effects to continue`);
    }
    const outputDir = artifactsDir ?? join(ROOT, "target", "test-results", `${Date.now()}-${process.pid}`);
    const lockPath = lockDir ?? join(ROOT, "target", "test-results", ".suite-lock");
    if (lockContainsArtifacts(lockPath, outputDir)) fail("lock directory must not equal or contain the artifacts directory");
    prepareArtifactsDir(outputDir);
    try {
      await withSuiteLock(lockPath, async () => {
        const suiteResults = [];
        const commandResults = [];
        for (const id of ids) {
          const result = await runSuite(suite, id, platform, {
            timeoutMs,
            acceptSideEffects,
            onStdout: (chunk) => process.stdout.write(chunk),
            onStderr: (chunk) => process.stderr.write(chunk),
          });
          suiteResults.push({ id, required: true, status: result.status });
          commandResults.push(...result.results);
          for (const commandResult of result.results) {
            const safeId = `${id}-${commandResult.commandId}`.replace(/[^a-zA-Z0-9_.-]+/g, "_");
            if (commandResult.stdout) writeFileSync(join(outputDir, `${safeId}.stdout.log`), commandResult.stdout);
            if (commandResult.stderr) writeFileSync(join(outputDir, `${safeId}.stderr.log`), commandResult.stderr);
          }
          if (result.results.some((commandResult) => commandResult.cancelled)) break;
        }
        const summary = aggregateStatuses(suiteResults);
        const git = collectGitMetadata();
        const ciCommit = process.env.GITHUB_SHA ?? process.env.GIT_COMMIT ?? null;
        const artifacts = writeArtifacts(outputDir, commandResults, {
          selection,
          platform,
          hostPlatform,
          suites: suiteResults,
          ...git,
          ciCommit,
          provenanceMatches: (git.commit === null || ciCommit === null) ? null : ciCommit === git.commit,
          status: summary.status,
          exitCode: summary.exitCode,
        });
        console.log(JSON.stringify({ ...summary, selection, platform, artifacts }, null, 2));
        process.exitCode = summary.exitCode;
      });
    } catch (error) {
      if (!/suite lock is not available/i.test(error instanceof Error ? error.message : String(error))) throw error;
      console.log(JSON.stringify({ status: "BLOCKED", exitCode: 1, reason: error.message, selection, platform }, null, 2));
      process.exitCode = 1;
    }
    return;
  }
  fail(`unknown command ${command ?? "(missing)"}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    await main(process.argv.slice(2));
  } catch (error) {
    if (error instanceof ConfigError) {
      console.error(error.message);
      process.exitCode = 2;
    } else {
      console.error(error instanceof Error ? error.message : String(error));
      console.log(JSON.stringify({ status: "INVALID", exitCode: 1, reason: error instanceof Error ? error.message : String(error) }, null, 2));
      process.exitCode = 1;
    }
  }
}
