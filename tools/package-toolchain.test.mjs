import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const toolsDir = dirname(fileURLToPath(import.meta.url));
const packageScript = readFileSync(join(toolsDir, "package.sh"), "utf8");
const selection = packageScript
  .split(/\r?\n/)
  .filter((line) => /^(TOOLCHAIN_NAME|TOOLCHAIN|SELF_CONTAINED)=/.test(line))
  .join("\n");

function selectedToolchain(env) {
  const result = spawnSync(
    "bash",
    [
      "-c",
      `${selection}\nprintf '%s\\n%s\\n' "$TOOLCHAIN" "$SELF_CONTAINED"`,
    ],
    {
      encoding: "utf8",
      env: {
        HOME: "/home/ddrun-test",
        RUSTUP_HOME: "/rustup",
        ...env,
      },
    },
  );
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split("\n");
}

test("honors RUSTUP_TOOLCHAIN and derives the self-contained path", () => {
  const [toolchain, selfContained] = selectedToolchain({
    RUSTUP_TOOLCHAIN: "1.98.0-x86_64-pc-windows-gnu",
  });
  assert.equal(toolchain, "+1.98.0-x86_64-pc-windows-gnu");
  assert.equal(
    selfContained,
    "/rustup/toolchains/1.98.0-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained",
  );
});

test("defaults to stable windows-gnu when RUSTUP_TOOLCHAIN is unset", () => {
  const [toolchain, selfContained] = selectedToolchain({});
  assert.equal(toolchain, "+stable-x86_64-pc-windows-gnu");
  assert.equal(
    selfContained,
    "/rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained",
  );
});

test("does not inherit RUSTUP_TOOLCHAIN when the caller omits it", () => {
  const previous = process.env.RUSTUP_TOOLCHAIN;
  process.env.RUSTUP_TOOLCHAIN = "1.98.0-x86_64-pc-windows-gnu";
  try {
    const [toolchain, selfContained] = selectedToolchain({});
    assert.equal(toolchain, "+stable-x86_64-pc-windows-gnu");
    assert.equal(
      selfContained,
      "/rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained",
    );
  } finally {
    if (previous === undefined) {
      delete process.env.RUSTUP_TOOLCHAIN;
    } else {
      process.env.RUSTUP_TOOLCHAIN = previous;
    }
  }
});

test("default case stays isolated from a parent BASH_ENV", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-toolchain-env-"));
  const bashEnv = join(dir, "bash-env");
  writeFileSync(bashEnv, "export RUSTUP_TOOLCHAIN=1.98.0-x86_64-pc-windows-gnu\n");
  try {
    const env = {
      ...process.env,
      BASH_ENV: bashEnv.replaceAll("\\", "/"),
      RUSTUP_TOOLCHAIN: "1.98.0-x86_64-pc-windows-gnu",
    };
    delete env.NODE_TEST_CONTEXT;
    const result = spawnSync(
      process.execPath,
      [
        "--test",
        "--test-name-pattern=defaults to stable windows-gnu when RUSTUP_TOOLCHAIN is unset",
        fileURLToPath(import.meta.url),
      ],
      {
        encoding: "utf8",
        env,
      },
    );
    assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
    assert.match(result.stdout, /defaults to stable windows-gnu/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

function packageFunction(name) {
  const match = packageScript.match(new RegExp(`${name}\\(\\) \\{[\\s\\S]*?^\\}`, "m"));
  assert.ok(match, `package.sh 缺少 ${name}()`);
  return match[0];
}

function runBash(script, { cwd, env = {} } = {}) {
  return spawnSync("bash", ["-c", script], {
    cwd,
    encoding: "utf8",
    env: {
      PATH: process.env.PATH,
      HOME: cwd,
      TMPDIR: cwd,
      TEMP: cwd,
      TMP: cwd,
      ...env,
    },
  });
}

test("package output is cleaned before a new build", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-package-clean-"));
  const dist = join(dir, "dist");
  const stale = join(dist, "stale.sig");
  mkdirSync(dist, { recursive: true });
  writeFileSync(stale, "stale", { flag: "w" });
  try {
    const result = runBash(`${packageFunction("clean_package_output")}\nclean_package_output`, {
      cwd: dir,
    });
    assert.equal(result.status, 0, result.stderr);
    assert.throws(() => readFileSync(stale, "utf8"), { code: "ENOENT" });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("release workflow uploads and attests each platform candidate", () => {
  const workflow = readFileSync(join(toolsDir, "../.github/workflows/release.yml"), "utf8").replace(/\r\n/g, "\n");
  for (const job of ["release", "release-linux", "release-macos"]) {
    const start = workflow.indexOf(`  ${job}:`);
    assert.notEqual(start, -1, `缺少 ${job} job`);
    const rest = workflow.slice(start + `  ${job}:`.length);
    const nextJob = rest.search(/\n  [A-Za-z0-9_-]+:\n/);
    const body = rest.slice(0, nextJob === -1 ? undefined : nextJob);
    assert.match(body, /actions\/attest-build-provenance@/);
    assert.match(body, /actions\/upload-artifact@/);
    assert.doesNotMatch(body, /Attach to GitHub Release/, `${job} 不应直接公开 Release`);
    assert.match(body, /contents: read/);
  }
  assert.match(workflow, /candidate-sums:/);
  assert.match(workflow, /github\.event_name == 'workflow_dispatch'/);
  assert.doesNotMatch(packageScript, /dd-ext-search/);
});

test("tag release is drafted and published only after all platforms succeed", () => {
  const workflow = readFileSync(join(toolsDir, "../.github/workflows/release.yml"), "utf8").replace(/\r\n/g, "\n");
  const start = workflow.indexOf("  publish:");
  assert.notEqual(start, -1, "缺少统一 publish job");
  const rest = workflow.slice(start + "  publish:".length);
  const nextJob = rest.search(/\n  [A-Za-z0-9_-]+:\n/);
  const body = rest.slice(0, nextJob === -1 ? undefined : nextJob);
  assert.match(body, /needs: \[release, release-linux, release-macos\]/);
  assert.match(body, /github\.event_name == 'push'/);
  assert.match(body, /gh attestation verify/);
  assert.match(body, /draft: true/);
  assert.match(body, /gh release edit .*--draft=false/);
  assert.doesNotMatch(workflow, /DDRUN_SIGN_KEY/, "随包 sidecar 退役后发布不再要求扩展签名密钥");
});

test("candidate summary verifies upstream attestations before hashing", () => {
  const workflow = readFileSync(join(toolsDir, "../.github/workflows/release.yml"), "utf8").replace(/\r\n/g, "\n");
  const start = workflow.indexOf("  candidate-sums:");
  const rest = workflow.slice(start + "  candidate-sums:".length);
  const nextJob = rest.search(/\n  [A-Za-z0-9_-]+:\n/);
  const body = rest.slice(0, nextJob === -1 ? undefined : nextJob);
  assert.match(body, /^\s+gh attestation verify /m);
  assert.match(body, /sha256sum -c SHA256SUMS\.txt/);
});

test("portable zip ships only the host exe and rejects leftover sidecar directories", () => {
  const script = readFileSync(join(toolsDir, "portable_zip.ps1"), "utf8");
  assert.doesNotMatch(script, /dd-ext-search/);
  assert.doesNotMatch(script, /com\.ddrun\.filesearch\.json/);
  assert.match(script, /extensions\.d/);
  assert.match(script, /Entries\.Count -ne 1/);
});

test("release notes and packaging texts match the current builtin set", () => {
  const root = join(toolsDir, "..");
  const builtins = readFileSync(join(root, "crates/dd-ext/src/builtins/mod.rs"), "utf8");
  const builtinCount = (builtins.match(/^\s+\w+::spec\(\),$/gm) || []).length;
  assert.equal(builtinCount, 5);
  assert.match(builtins, /#\[cfg\(windows\)\][\s\S]*?builtin_specs[\s\S]*?filesearch::spec\(\)|filesearch::spec\(\)/, "Windows 内置表追加文件搜索");
  assert.match(packageScript, /6 个已启用内置扩展/);
  const workflow = readFileSync(join(root, ".github/workflows/release.yml"), "utf8");
  assert.match(workflow, /6 个已启用内置扩展/);
  assert.match(packageScript, /文件搜索.*内置/);
});
