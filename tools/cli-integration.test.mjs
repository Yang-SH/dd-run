import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { integrationSteps, resolveDebugDir, resolveTargetDir } from "./cli-integration.mjs";
import { loadSuite, resolveView } from "./test-suite.mjs";

const root = join(fileURLToPath(new URL("..", import.meta.url)));

test("Windows CLI integration builds and checks the search sidecar", () => {
  assert.deepEqual(integrationSteps("windows"), ["build-search", "search-conformance"]);
});

test("Unix CLI integration preserves the existing platform coverage", () => {
  assert.deepEqual(integrationSteps("linux"), [
    "calc-conformance",
    "build-sample",
    "roundtrip",
    "scaffold-new",
    "scaffold-conformance",
  ]);
  assert.deepEqual(integrationSteps("macos"), ["calc-conformance", "build-sample", "roundtrip"]);
});

test("target directory honors CARGO_TARGET_DIR and defaults to target", () => {
  assert.equal(resolveTargetDir(root, {}), join(root, "target"));
  assert.equal(resolveTargetDir(root, { CARGO_TARGET_DIR: "out" }), resolve(root, "out"));
  assert.equal(resolveTargetDir(root, { CARGO_TARGET_DIR: resolve(root, "absolute") }), resolve(root, "absolute"));
});

test("debug directory honors CARGO_BUILD_TARGET and CARGO_TARGET_DIR", () => {
  assert.equal(resolveDebugDir(root, {}), join(root, "target", "debug"));
  assert.equal(resolveDebugDir(root, { CARGO_BUILD_TARGET: "x86_64-pc-windows-gnu" }), join(root, "target", "x86_64-pc-windows-gnu", "debug"));
  assert.equal(resolveDebugDir(root, { CARGO_TARGET_DIR: "out", CARGO_BUILD_TARGET: "aarch64-apple-darwin" }), resolve(root, "out", "aarch64-apple-darwin", "debug"));
  assert.equal(resolveDebugDir(root, { CARGO_TARGET_DIR: resolve(root, "absolute"), CARGO_BUILD_TARGET: "x86_64-unknown-linux-gnu" }), join(root, "absolute", "x86_64-unknown-linux-gnu", "debug"));
});

test("registry routes CLI integration through one cross-platform command", () => {
  const suite = loadSuite(join(root, "tests", "suite.json"));
  const entry = suite.suites.find((candidate) => candidate.id === "cli-integration");
  assert.equal(entry.kind, "command");
  assert.deepEqual(entry.commands[0].args, ["tools/cli-integration.mjs"]);
  assert.equal(suite.suites.some((candidate) => candidate.id === "search-smoke"), false);
  assert.equal(resolveView(suite, "pr-windows", "windows").includes("search-smoke"), false);
});

test("CI runs integration before Unix failure annotations", () => {
  const workflow = readFileSync(join(root, ".github/workflows/ci.yml"), "utf8").replace(/\r?\n/g, "\n");
  for (const platform of ["linux", "macos"]) {
    const jobStart = workflow.indexOf(`\n  check-${platform}:\n`);
    assert.notEqual(jobStart, -1, `missing ${platform} job`);
    const rest = workflow.slice(jobStart + 1);
    const nextJob = rest.search(/\n  [A-Za-z0-9_-]+:\n/);
    const job = rest.slice(0, nextJob === -1 ? undefined : nextJob);
    const integration = job.indexOf(`node tools/test-suite.mjs run cli-integration --platform ${platform}`);
    const annotations = job.indexOf("name: Surface test failures as annotations");
    assert.ok(integration !== -1 && annotations !== -1, `${platform} steps missing`);
    assert.ok(integration < annotations, `${platform} annotations run before integration`);
  }
});

test("CI routes all platforms through the unified CLI integration command", () => {
  const workflow = readFileSync(join(root, ".github", "workflows", "ci.yml"), "utf8").replace(/\r\n/g, "\n");
  assert.doesNotMatch(workflow, /Conformance smoke \(search sidecar, assembled\)/);
  assert.doesNotMatch(workflow, /Conformance smoke \(calc, in-process\)/);
  assert.doesNotMatch(workflow, /Roundtrip smoke \(spawn, sample extension\)/);
  assert.doesNotMatch(workflow, /Scaffold end-to-end \(--ext-new/);
  for (const platform of ["windows", "linux", "macos"]) {
    assert.match(workflow, new RegExp(`node tools/test-suite\\.mjs run cli-integration --platform ${platform}`));
  }
  assert.match(workflow, /node tools\/test-suite\.mjs run core --platform windows/);
  assert.doesNotMatch(workflow, /node --test/);
});
