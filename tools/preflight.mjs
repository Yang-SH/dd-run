// 构建前置自检：把"文档里写过的环境坑"变成一次可执行检查，而不是一段说明文字。
//
// 语义（重要）：只有"确定会挡住一切"的情况才算失败（找不到 cargo）。
// 其余（PATH 缺 System32 / Git bash、工具链不是 gnu、缺完整 mingw）只报 WARN：
// 它们只让**某类用例**假失败，而是否跑到那类用例取决于你选哪个套件——预检不该替 CI 判死。
//
// 用法：node tools/preflight.mjs（exit 0 = 可以开工；1 = cargo 都没有；2 = 非 Windows 跳过细分检查）
import { execFileSync } from "node:child_process";
import { findGccDir } from "./preflight-mingw.mjs";

const isWindows = process.platform === "win32";
const fails = [];
const warns = [];
const notes = [];

const cargoWorks = (args) => {
  try {
    execFileSync(process.env.CARGO || "cargo", args, { stdio: "pipe" });
    return true;
  } catch {
    return false;
  }
};

if (!cargoWorks(["--version"])) fails.push("找不到 cargo（本机通常在 %USERPROFILE%\\cargo\\bin，记得加进 PATH）");

if (isWindows) {
  const parts = (process.env.PATH || "").split(";").filter(Boolean).map((p) => p.toLowerCase().replace(/[\\/]+$/, ""));
  const hasSystem32 = parts.some((p) => p.endsWith("\\windows\\system32"));
  const hasGitBash = parts.some((p) => p.includes("\\git\\") && (p.endsWith("\\bin") || p.endsWith("\\usr\\bin")));
  if (!hasSystem32) warns.push("PATH 缺 C:\\Windows\\System32：`cmd /C ping` 那类超时用例会假失败");
  if (!hasGitBash) warns.push("PATH 缺 Git 的 bin / usr\\bin：依赖 bash 的用例（package.sh 行为矩阵、CLI 产物溯源）会成批假失败");

  // 工具链：RUSTUP_TOOLCHAIN（CI 用）或 +stable-…-gnu（本地约定）任一可用即可
  const pinned = process.env.RUSTUP_TOOLCHAIN || "";
  const gnuOk = pinned
    ? cargoWorks(["--version"]) && pinned.includes("windows-gnu")
    : cargoWorks(["+stable-x86_64-pc-windows-gnu", "--version"]);
  if (!gnuOk) warns.push("未解析到 windows-gnu 工具链：本机无 VS 链接器，`cargo build` 会缺链接器（装 stable-x86_64-pc-windows-gnu 或设 RUSTUP_TOOLCHAIN）");

  // mingw：按 PATH 查 gcc（安装位置不固定），历史默认目录兜底。见 preflight-mingw.mjs。
  const gccDir = findGccDir(process.env.PATH || "");
  notes.push(`mingw64=${gccDir ? "found" : "absent"}${gccDir ? `（${gccDir}）` : ""}`);
  if (!gccDir) notes.push("（只在 tools/package.sh / 真机构建时需要，日常 cargo build 走 rust-mingw self-contained）");
} else {
  notes.push("非 Windows：跳过 PATH/工具链细分检查");
}

console.log(`preflight: platform=${process.platform} ${notes.join(" ")}`);
for (const w of warns) console.log(`  WARN ${w}`);
for (const f of fails) console.log(`  FAIL ${f}`);
if (!fails.length && !warns.length) console.log("  OK");
process.exitCode = fails.length ? 1 : 0;
