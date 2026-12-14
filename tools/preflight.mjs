// 构建前置自检：把"文档里写过的环境坑"变成一次可执行检查，而不是一段说明文字。
//
// 覆盖（只在 Windows 上真正判定，其它平台直接放行）：
//  ① PATH 含 System32——缺它时 `cmd.exe /C ping` 用例假失败；
//  ② Path 含 Git 的 bin / usr\bin——缺它时 Node 侧依赖 bash 的用例成批假失败；
//  ③ `cargo +<toolchain>` 可用——否则先告诉我该装什么。
// 用法：node tools/preflight.mjs（exit 0 通过，1 失败，2 环境不适用）
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";

const isWindows = process.platform === "win32";
const problems = [];
const notes = [];

if (isWindows) {
  const pathParts = (process.env.PATH || "").split(";").filter(Boolean);
  const lower = pathParts.map((p) => p.toLowerCase());
  if (!lower.some((p) => p.endsWith("\\windows\\system32"))) {
    problems.push("PATH 缺 C:\\Windows\\System32（cmd.exe 子用例会假失败）");
  }
  const hasGitBash = lower.some((p) => p.includes("\\git\\") && (p.endsWith("\\bin") || p.endsWith("\\usr\\bin")));
  if (!hasGitBash) problems.push("PATH 缺 Git 的 bin / usr\\bin（Node 侧 bash 用例会成批假失败）");
  notes.push(`system32=${lower.some((p) => p.endsWith("\\windows\\system32"))} gitBash=${hasGitBash}`);
}

/** 用 cargo 探测工具链是否装好；cargo 本身缺失也算失败。 */
function cargoWorks(toolchain) {
  const args = ["--version"];
  try {
    execFileSync(process.env.CARGO || "cargo", toolchain ? [`+${toolchain}`, ...args] : args, { stdio: "pipe" });
    return true;
  } catch {
    return false;
  }
}

if (!cargoWorks(null)) problems.push("找不到 cargo（不在 PATH；本机通常在 %USERPROFILE%\\cargo\\bin）");
if (isWindows && !cargoWorks("stable-x86_64-pc-windows-gnu")) {
  problems.push("未安装 stable-x86_64-pc-windows-gnu：rustup toolchain install stable-x86_64-pc-windows-gnu");
}

const mingw = ["C:\\ProgramData\\mingw64\\bin", "C:\\mingw64\\bin"].filter((p) => existsSync(join(p, "gcc.exe")));
if (isWindows && mingw.length === 0) {
  notes.push("未发现 mingw-w64（只在出包/真机构建时需要；日常 cargo build 走 rust-mingw self-contained）");
}

console.log(`preflight: platform=${process.platform} ${notes.join(" ")}`);
for (const p of problems) console.log(`  FAIL ${p}`);
if (problems.length === 0) console.log("  OK");
process.exitCode = problems.length ? 1 : 0;
