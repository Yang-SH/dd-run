import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export function integrationSteps(platform) {
  if (platform === "windows") return ["search-conformance"];
  if (platform === "linux") {
    return ["calc-conformance", "build-sample", "roundtrip", "scaffold-new", "scaffold-conformance"];
  }
  if (platform === "macos") return ["calc-conformance", "build-sample", "roundtrip"];
  throw new Error(`unsupported platform ${platform}`);
}

export function resolveTargetDir(root, env) {
  return resolve(root, env.CARGO_TARGET_DIR ?? "target");
}

export function resolveDebugDir(root, env) {
  const targetDir = resolveTargetDir(root, env);
  return env.CARGO_BUILD_TARGET
    ? join(targetDir, env.CARGO_BUILD_TARGET, "debug")
    : join(targetDir, "debug");
}

function currentPlatform() {
  if (process.platform === "win32") return "windows";
  if (process.platform === "darwin") return "macos";
  return "linux";
}

function runCargo(args, options = {}) {
  return new Promise((resolveResult) => {
    let child;
    try {
      child = spawn(process.env.CARGO || "cargo", args, {
        cwd: options.cwd ?? ROOT,
        env: options.env ?? process.env,
        stdio: "inherit",
        shell: false,
        windowsHide: true,
      });
    } catch (error) {
      resolveResult({ status: null, error });
      return;
    }
    child.once("error", (error) => resolveResult({ status: null, error }));
    child.once("close", (status) => resolveResult({ status }));
  });
}

async function runStep(name, args, options) {
  console.log(`[cli-integration] ${name}`);
  const result = await runCargo(args, options);
  if (result.error) {
    console.error(`[cli-integration] ${name}: ${result.error.message}`);
    return 2;
  }
  return result.status ?? 1;
}

export async function main() {
  const platform = currentPlatform();
  integrationSteps(platform);
  const tempDir = mkdtempSync(join(tmpdir(), "ddrun-cli-integration-"));
  try {
    if (platform === "windows") {
      // 2026-12-25：文件搜索已并入内置 in-process（Windows 的 `builtin_specs()`
      // 含 `com.ddrun.filesearch`），`--conformance --ext-id` 直接走 `serve_line`，
      // 不再需要构建/装配 sidecar 目录与清单。`DDRUN_DISABLE_LOCAL_INDEX=1` 保留
      // 为进程环境兜底，维持「无 Everything → 页面为空」的既有观察口径。
      return await runStep(
        "search-conformance",
        [
          "run", "-p", "dd-run-cli", "--",
          "--conformance",
          "--ext-id", "com.ddrun.filesearch",
        ],
        { env: { ...process.env, DDRUN_DISABLE_LOCAL_INDEX: "1" } },
      );
    }

    const calcStatus = await runStep("calc-conformance", [
      "run", "-p", "dd-run-cli", "--", "--conformance", "--ext-id", "com.ddrun.calc",
    ]);
    if (calcStatus !== 0) return calcStatus;
    const sampleBuildStatus = await runStep("build-sample", ["build", "-p", "dd-ext-sample"]);
    if (sampleBuildStatus !== 0) return sampleBuildStatus;
    const roundtripStatus = await runStep("roundtrip", ["run", "-p", "dd-run-cli", "--", "--roundtrip"]);
    if (roundtripStatus !== 0) return roundtripStatus;
    if (platform === "macos") return 0;
    const scaffoldDir = join(tempDir, "ext-demo");
    const scaffoldStatus = await runStep("scaffold-new", [
      "run", "-p", "dd-run-cli", "--", "--ext-new", "com.example.demo", "--extensions-dir", scaffoldDir,
    ]);
    if (scaffoldStatus !== 0) return scaffoldStatus;
    return await runStep("scaffold-conformance", [
      "run", "-p", "dd-run-cli", "--", "--conformance", "--ext-id", "com.example.demo", "--extensions-dir", scaffoldDir,
    ]);
  } catch (error) {
    console.error(`[cli-integration] ${error instanceof Error ? error.message : String(error)}`);
    return 2;
  } finally {
    rmSync(tempDir, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main();
}
