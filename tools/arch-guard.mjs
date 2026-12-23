// 架构守卫（阶段 2，零依赖 Node）：并入 quality 套件，只读扫描，不改代码。
//
// 规则：
//   ① crates/dd-gui/src/{ui,platform}/ 禁止 `impl PaletteApp`（1-C 未完成前以告警提示，
//      清零后改为 error 拦截）；
//   ② crates/dd-gui/src/lib.rs 禁止新增 `#![recursion_limit ...]` 提升（error）；
//   ③ 生产代码单文件 > 1500 行或单函数 > 120 行给出告警清单（先告警不拦截，清零后转拦截）。
//
// 用法：node tools/arch-guard.mjs [--strict]
//   --strict：把 ① 的 PaletteApp 违规也作为失败（1-C 清理完成后切换）。

import { readFileSync, readdirSync, existsSync } from "node:fs";
import { dirname, join, resolve, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const STRICT = process.argv.includes("--strict");
const errors = [];
const warnings = [];

function walk(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, ent.name);
    if (ent.isDirectory()) walk(p, out);
    else if (ent.name.endsWith(".rs")) out.push(p);
  }
  return out;
}

const rel = (p) => relative(ROOT, p).replaceAll("\\", "/");

// ── ① ui/、platform/ 禁止 impl PaletteApp ───────────────────────────────
const forbiddenImpls = [];
for (const dir of ["crates/dd-gui/src/ui", "crates/dd-gui/src/platform"]) {
  for (const file of walk(join(ROOT, dir))) {
    const lines = readFileSync(file, "utf8").split(/\r?\n/);
    for (let i = 0; i < lines.length; i++) {
      if (/^\s*impl\s+PaletteApp\b/.test(lines[i])) {
        forbiddenImpls.push(`${rel(file)}:${i + 1}`);
      }
    }
  }
}
if (forbiddenImpls.length > 0) {
  const msg = `ui/ 与 platform/ 内禁止 impl PaletteApp（待 1-C 迁移 ${forbiddenImpls.length} 处：${forbiddenImpls.slice(0, 6).join(", ")}${forbiddenImpls.length > 6 ? " …" : ""}）`;
  if (STRICT) errors.push(msg);
  else warnings.push(msg);
}

// ── ② lib.rs 禁止 recursion_limit 提升 ────────────────────────────────
const libPath = join(ROOT, "crates/dd-gui/src/lib.rs");
if (existsSync(libPath)) {
  const text = readFileSync(libPath, "utf8");
  const m = text.match(/#!\[recursion_limit\s*=\s*"(\d+)"\]/);
  if (m) {
    errors.push(`crates/dd-gui/src/lib.rs 存在 #![recursion_limit = "${m[1]}"]；持久化已 serde 化，不应再提升递归上限`);
  }
}

// ── ③ 生产代码规模告警 ──────────────────────────────────────────────────
const LONG_FILE = 1500;
const LONG_FN = 120;
const longFiles = [];
const longFns = [];

function analyzeRust(file) {
  const base = rel(file);
  if (base.endsWith("/tests.rs") || base.startsWith("crates/dd-ext-sample/")) return;
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  // 跳过 #[cfg(test)] mod xxx { ... } 块（简单括号配平）
  const isTestBlockStart = (i) =>
    /^\s*#\[cfg\(test\)\]\s*$/.test(lines[i] ?? "") && /^\s*mod\s+\w+\s*\{\s*$/.test(lines[i + 1] ?? "");
  const skip = new Array(lines.length).fill(false);
  for (let i = 0; i < lines.length; i++) {
    if (!isTestBlockStart(i)) continue;
    let depth = 0;
    let started = false;
    for (let j = i + 1; j < lines.length; j++) {
      skip[j] = true;
      for (const ch of lines[j]) {
        if (ch === "{") { depth++; started = true; }
        else if (ch === "}") depth--;
      }
      if (started && depth <= 0) { i = j; break; }
    }
  }
  const prodLines = lines.filter((_, i) => !skip[i]);
  if (prodLines.length > LONG_FILE) longFiles.push(`${base} (${prodLines.length} 行)`);

  for (let i = 0; i < lines.length; i++) {
    if (skip[i]) continue;
    const m = lines[i].match(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([A-Za-z0-9_]+)/);
    if (!m) continue;
    // 仅函数声明行（含 `fn ` 且非宏调用），从行首缩进判断；用花括号配平找函数体结束
    let depth = 0;
    let started = false;
    let end = i;
    for (let j = i; j < lines.length; j++) {
      const code = lines[j].replace(/\/\/.*$/, "");
      for (const ch of code) {
        if (ch === "{") { depth++; started = true; }
        else if (ch === "}") depth--;
      }
      if (started && depth <= 0) { end = j; break; }
    }
    const len = end - i + 1;
    if (len > LONG_FN) longFns.push(`${base}:${i + 1} ${m[1]} (${len} 行)`);
  }
}

for (const crate of ["dd-gui", "dd-host", "dd-ext", "dd-ext-search", "dd-protocol", "dd-run-cli"]) {
  for (const file of walk(join(ROOT, "crates", crate, "src"))) analyzeRust(file);
}

longFiles.sort();
longFns.sort((a, b) => Number(b.match(/\((\d+)/)[1]) - Number(a.match(/\((\d+)/)[1]));
if (longFiles.length) warnings.push(`生产文件 > ${LONG_FILE} 行：${longFiles.join("、")}`);
if (longFns.length) warnings.push(`生产函数 > ${LONG_FN} 行（${longFns.length} 个）：${longFns.slice(0, 12).join("、")}${longFns.length > 12 ? " …" : ""}`);

for (const w of warnings) console.log(`WARN  ${w}`);
for (const e of errors) console.log(`ERROR ${e}`);
console.log(`arch-guard: errors=${errors.length} warnings=${warnings.length}`);
process.exit(errors.length > 0 ? 1 : 0);