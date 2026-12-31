// 智能体上下文预算与漂移门禁。
//
// 存在理由：仓库里面向智能体的文本（根指令、契约、方案、记忆）曾以 MB 计，且
// 大量句子是「代码/类型/CI 已经能判定的东西」的复述——复述一旦漂移，比缺失更糟。
// 本工具把这些判断从散文搬进可执行规则：
//
//   R-ROOT-1  AGENTS.md 必须存在且 ≤ 3 KB（根指令只放自动化抓不到的内容）
//   R-ROOT-2  根入口集（AGENTS.md + README.md + CONTRIBUTING.md）≤ 36 KB
//   R-ROOT-3  根入口集不得含 > 12 行的 rust 代码围栏（代码在仓库里，不在散文里）
//   R-INDEX-1 docs/*.md（非 archive）必须登记在 docs/INDEX.md
//   R-INDEX-2 状态列取值必须是 INDEX §4.1 的五种之一
//   R-ARCH-1  已落地/已完成/已实施/已结项的文档不得留在 docs/ 根（须归档）
//   R-ARCH-2  AGENTS.md 不得链接归档（归档是记录，不是工作入口）
//   R-DRIFT-1 非归档、非 CHANGELOG 的文档不得写死测试计数（必然漂移）
//   R-DRIFT-2 README 的版本号必须等于 workspace Cargo.toml 的 version
//   R-DRIFT-3 非归档文档不得写死产物字节数（每次构建都变）
//   R-DUP-1   长段落不得在多份文档里逐字重复（事实唯一）
//   R-BUDGET-1 单文档 ≤ 60 KB，例外须在 ALLOW 登记理由
//   R-REF-1   「implementation.md §N」「INDEX.md §N」必须指向真实章节
//   R-REF-2   search-file.md 的 §N 必须能在本文或其归档里找到
//
// 用法：
//   node tools/agent-context.mjs audit [--json out.json]   打印清单（字节/行数/引用/探针分/会话命中）
//   node tools/agent-context.mjs check                     门禁（CI 用；违规 exit 1）
//   AGENT_ROOT=<dir> 可把校验指向一个夹具目录（供 tools/agent-context.test.mjs 使用）
import { readFileSync, writeFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = process.env.AGENT_ROOT
  ? resolve(process.env.AGENT_ROOT)
  : resolve(dirname(fileURLToPath(import.meta.url)), "..");
const KB = 1024;
const MODE = process.argv[2] === "check" ? "check" : "audit";
const jsonFlag = process.argv.indexOf("--json");
const JSON_OUT = jsonFlag > 0 ? process.argv[jsonFlag + 1] : null;

/** 单文档体积例外（理由 + 复核期限）。空表即“无例外”。 */
const ALLOW = new Map();
const BUDGET_KB = 60;
const ROOT_SET = ["AGENTS.md", "README.md", "CONTRIBUTING.md"];
const ROOT_SET_KB = 36;
const AGENTS_KB = 3;

/** 仓库内 .md 清单：不依赖 git（CI 与本机 PATH 都可能没有 git）。 */
const SKIP_DIRS = new Set([".git", "target", "node_modules", ".qoder", ".workbuddy", "dist", "screenshots", ".screenshots", "fuzz"]);
const tracked = [];
(function walk(dir) {
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    if (ent.isDirectory()) {
      if (!SKIP_DIRS.has(ent.name)) walk(join(dir, ent.name));
      continue;
    }
    if (!ent.name.endsWith(".md")) continue;
    const rel = relative(ROOT, join(dir, ent.name)).replaceAll("\\", "/");
    // QA 验收档案目录（`qa-<日期>/`，gitignore 忽略、非产品文档）允许写死
    // 测试计数与产物字节数，不参与文档漂移/体积门禁。
    if (rel.startsWith(".github/ISSUE_TEMPLATE/") || rel.startsWith("examples/") || rel.startsWith("qa-")) continue;
    tracked.push(rel);
  }
})(ROOT);
tracked.sort();
const read = (rel) => readFileSync(join(ROOT, rel), "utf8");
const bytesOf = (rel) => statSync(join(ROOT, rel)).size;
const eolLines = (txt) => txt.replace(/\n$/, "").split("\n").length;

// ── 索引与状态 ──────────────────────────────────────────────
const INDEX = "docs/INDEX.md";
const indexText = existsSync(join(ROOT, INDEX)) ? read(INDEX) : "";
const indexed = new Set();
for (const m of indexText.matchAll(/\]\(([^)\s]+\.md)(?:#[^)]*)?\)/g)) {
  const p = resolve(ROOT, "docs", m[1]);
  indexed.add(relative(ROOT, p).replaceAll("\\", "/"));
}
const STATUS_OK = ["生效中", "已冻结", "已落地", "历史归档", "规划中"];
const STATUS_CLOSED = ["已落地", "已完成", "已实施", "已结项", "历史归档"];
/** INDEX 表格行 → { path, status }（状态列 = 第 2 列）。 */
const indexStatus = new Map();
for (const line of indexText.split("\n")) {
  if (!line.startsWith("| [")) continue;
  const m = line.match(/\]\(([^)\s]+\.md)/);
  if (!m) continue;
  const p = relative(ROOT, resolve(ROOT, "docs", m[1])).replaceAll("\\", "/");
  const cells = line.split("|").map((c) => c.trim());
  const status = (cells[2] || "").replace(/\*\*/g, "");
  if (status) indexStatus.set(p, status);
}

// ── 会话记忆（本地、未入库）：只作为「是否被真正打开」的证据 ──
const memoryDir = join(ROOT, ".workbuddy", "memory");
let memory = "";
if (existsSync(memoryDir)) {
  memory = readdirSync(memoryDir)
    .filter((f) => f.endsWith(".md"))
    .map((f) => readFileSync(join(memoryDir, f), "utf8"))
    .join("\n");
}
const sessionHits = (name) => (memory ? memory.split(name).length - 1 : 0);

// ── 声明探针 ────────────────────────────────────────────────
const wsVersion = (() => {
  const m = read("Cargo.toml").match(/^version\s*=\s*"([^"]+)"/m);
  if (m) return m[1];
  const w = read("Cargo.toml").match(/\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"/);
  return w ? w[1] : null;
})();

/** 返回 { ok, bad, unverifiable }：只把可判定的声明计入 ok/bad。 */
function probeDoc(rel) {
  const txt = read(rel);
  const ok = [];
  const bad = [];
  const unverifiable = [];

  // ① 版本声明（元信息块）：必须等于 workspace version
  const vline = txt.match(/^> .*版本[^0-9]*v?(\d+\.\d+\.\d+)/m);
  if (vline) (vline[1] === wsVersion ? ok : bad).push(`版本 v${vline[1]}`);

  // ② 反引号里的仓库路径：必须存在
  for (const m of new Set([...txt.matchAll(/`((?:crates|tools|docs|examples|\.github)\/[^`\s*{}$]+)`/g)].map((x) => x[1]))) {
    if (!existsSync(join(ROOT, m))) bad.push(`路径 ${m}`);
    else ok.push(`路径 ${m}`);
  }

  // ③ 测试计数：任何 `N passed` / `N/N 全绿` 都是时点快照，不可验证
  const counts = txt.match(/\b\d{2,4}\s*(?:passed|个测试通过)/g) || [];
  const ratios = txt.match(/\b\d{2,4}\/\d{1,3}(?:\/\d+)?\s*全绿/g) || [];
  for (const c of [...counts, ...ratios]) unverifiable.push(`测试计数 ${c.trim()}`);

  // ④ 发版字节数：只能对上 release 资产，仓库内不可判定
  for (const b of txt.match(/\b[\d,]{7,12}\s*B\b/g) || []) unverifiable.push(`字节数 ${b}`);

  return { ok, bad, unverifiable, p: ok.length + bad.length ? ok.length / (ok.length + bad.length) : null };
}

// ── 清单 ────────────────────────────────────────────────────
const rows = tracked.map((rel) => {
  const txt = read(rel);
  const probe = probeDoc(rel);
  const inbound = tracked.filter((q) => q !== rel).reduce((n, q) => {
    const t = read(q);
    const b = basename(rel);
    return n + (t.includes(`(${rel})`) || t.includes(`(./${b})`) || t.includes(`(../${rel})`) ? 1 : 0);
  }, 0);
  return {
    path: rel,
    kb: +(bytesOf(rel) / KB).toFixed(1),
    lines: eolLines(txt),
    inbound,
    sessions: sessionHits(basename(rel)),
    indexed: indexed.has(rel),
    status: indexStatus.get(rel) || null,
    p: probe.p,
    probes: { ok: probe.ok.length, bad: probe.bad, unverifiable: probe.unverifiable.length },
  };
});

if (MODE === "audit") {
  const isArchive = (r) => r.path.startsWith("docs/archive/");
  const total = rows.reduce((s, r) => s + r.kb, 0);
  const active = rows.filter((r) => !isArchive(r));
  const rootSet = ROOT_SET.filter((p) => existsSync(join(ROOT, p))).reduce((s, p) => s + bytesOf(p), 0);
  const out = [];
  out.push(`tracked md: ${rows.length}  total: ${total.toFixed(0)} KB  active(non-archive): ${active.reduce((s, r) => s + r.kb, 0).toFixed(0)} KB`);
  out.push(`root entry set: ${(rootSet / KB).toFixed(1)} KB (${ROOT_SET.join(" + ")})`);
  out.push("");
  out.push("KB\tlines\tin\tsess\tP\tidx\tstatus\tpath");
  for (const r of [...rows].sort((a, b) => b.kb - a.kb)) {
    out.push(
      [r.kb, r.lines, r.inbound, r.sessions, r.p === null ? "-" : r.p.toFixed(2), r.indexed ? "y" : "n", r.status || "-", r.path].join("\t"),
    );
  }
  const zero = rows.filter((r) => r.sessions === 0 && !isArchive(r) && r.inbound === 0);
  out.push("");
  out.push(`unopened & unreferenced (non-archive): ${zero.length}`);
  for (const r of zero) out.push(`  ${r.path}  (${r.kb} KB)`);
  console.log(out.join("\n"));
  if (JSON_OUT) writeFileSync(JSON_OUT, JSON.stringify({ wsVersion, rootSet, rows }, null, 2));
  process.exit(0);
}

// ── check 模式 ──────────────────────────────────────────────
const errors = [];
const warn = [];
const add = (code, msg) => errors.push(`${code}  ${msg}`);

// R-ROOT-1 / R-ROOT-2 / R-ROOT-3
if (!existsSync(join(ROOT, "AGENTS.md"))) add("R-ROOT-1", "缺少 AGENTS.md（根指令唯一入口）");
else if (bytesOf("AGENTS.md") > AGENTS_KB * KB) add("R-ROOT-1", `AGENTS.md ${(bytesOf("AGENTS.md") / KB).toFixed(1)} KB > ${AGENTS_KB} KB`);
const rootBytes = ROOT_SET.filter((p) => existsSync(join(ROOT, p))).reduce((s, p) => s + bytesOf(p), 0);
if (rootBytes > ROOT_SET_KB * KB) add("R-ROOT-2", `根入口集 ${(rootBytes / KB).toFixed(1)} KB > ${ROOT_SET_KB} KB`);
for (const p of ROOT_SET) {
  if (!existsSync(join(ROOT, p))) continue;
  const txt = read(p);
  let inRust = false;
  let n = 0;
  for (const line of txt.split("\n")) {
    if (/^```rust/.test(line)) { inRust = true; n = 0; continue; }
    if (inRust && /^```/.test(line)) {
      inRust = false;
      if (n > 12) add("R-ROOT-3", `${p} 含 ${n} 行 rust 围栏（代码应在源码里）`);
      continue;
    }
    if (inRust) n++;
  }
}

for (const r of rows) {
  const archived = r.path.startsWith("docs/archive/");
  // 审计报告本身要引用被删掉的数字（否则无法证明删了什么），与归档同等待遇。
  const record = archived || r.path.startsWith("docs/agent-context/");
  if (r.path === INDEX || record) continue;
  // R-INDEX-1
  if (r.path.startsWith("docs/") && !r.indexed) add("R-INDEX-1", `${r.path} 未登记在 ${INDEX}`);
  // R-INDEX-2（只校验 docs/ 下的状态列；根目录入口文档在 INDEX 里是说明列）
  if (r.status && r.path.startsWith("docs/")) {
    const base = r.status.split(/[（(]/)[0].trim();
    if (!STATUS_OK.includes(base)) add("R-INDEX-2", `${r.path} 状态「${r.status}」不在五取值内`);
  }
  // R-ARCH-1
  if (r.status && STATUS_CLOSED.some((s) => r.status.startsWith(s))) {
    add("R-ARCH-1", `${r.path} 状态「${r.status.split(/[（(]/)[0]}」却留在 docs/ 根`);
  }
  // R-DRIFT-1（CHANGELOG 是追加型发版史，不改写）
  if (r.path !== "CHANGELOG.md") {
    const txt = read(r.path);
    for (const m of txt.matchAll(/\b\d{2,4}\s*passed\b|\b\d{2,4}\/\d{1,3}(?:\/\d+)?\s*全绿/g)) {
      add("R-DRIFT-1", `${r.path} 写死测试计数「${m[0]}」`);
    }
    // R-DRIFT-3：产物字节数每次构建都变，只允许出现在 CHANGELOG / 归档里
    for (const m of txt.matchAll(/\b\d{1,3}(?:,\d{3}){2}\s*B\b|\b\d{7,9}\s*B\b/g)) {
      add("R-DRIFT-3", `${r.path} 写死产物字节数「${m[0]}」`);
    }
  }
  // R-BUDGET-1（CHANGELOG 不设上限：追加型，且从不进智能体上下文）
  if (r.path === "CHANGELOG.md") continue;
  const allow = ALLOW.get(r.path);
  const cap = allow ? allow.kb : BUDGET_KB;
  if (r.kb > cap) add("R-BUDGET-1", `${r.path} ${r.kb} KB > ${cap} KB`);
}

// R-DRIFT-2：README 版本 == workspace version
{
  const head = read("README.md").split("\n").slice(0, 12).join("\n");
  const m = head.match(/v?(\d+\.\d+\.\d+)/);
  if (!m) add("R-DRIFT-2", "README 前 12 行找不到版本号");
  else if (m[1] !== wsVersion) add("R-DRIFT-2", `README 写 v${m[1]}，Cargo.toml 是 ${wsVersion}`);
}

// R-DUP-1：长段落逐字重复
{
  const seen = new Map();
  for (const r of rows) {
    if (r.path.startsWith("docs/archive/") || r.path === "CHANGELOG.md") continue;
    for (const para of read(r.path).split(/\n\s*\n/)) {
      const t = para.trim();
      if (t.length < 200 || t.startsWith("|") || t.startsWith("```") || t.startsWith(">")) continue;
      const key = t.replace(/\s+/g, " ");
      if (seen.has(key)) add("R-DUP-1", `${r.path} 与 ${seen.get(key)} 逐字重复 ${t.length} 字符`);
      else seen.set(key, r.path);
    }
  }
}

// R-REF-1：跨文档的「§N」引用必须指向真实存在的章节（拆分/重排后最容易腐化的一类）
{
  const sections = (rel) => {
    if (!existsSync(join(ROOT, rel))) return new Set();
    return new Set([...read(rel).matchAll(/^## (\d+)(?:\.\d+)?\.? /gm)].map((m) => m[1]));
  };
  const implSec = sections("docs/implementation.md");
  const indexSec = sections(INDEX);
  for (const r of rows) {
    if (r.path.startsWith("docs/archive/") || r.path === "CHANGELOG.md") continue;
    const txt = read(r.path);
    for (const m of txt.matchAll(/implementation\.md`?\s*§(\d+)(?:\.(\d+))?/g)) {
      if (!implSec.has(m[1])) add("R-REF-1", `${r.path} 引用 implementation.md §${m[1]}，该章节不存在`);
    }
    for (const m of txt.matchAll(/INDEX\.md`?\s*§(\d+)/g)) {
      if (!indexSec.has(m[1])) add("R-REF-1", `${r.path} 引用 INDEX.md §${m[1]}，该章节不存在`);
    }
  }
}

// R-REF-2：文档内的「§N」引用必须能在本文（或它自己指向的归档）里找到对应标题。
// 只对 search-file.md 启用：它的 §N 全部是自引用；implementation.md 混引设计文档、
// 协议与归档记录，机器无法只凭 "§N" 判断目标，改用 R-REF-1 的显式命名形式。
{
  const headingsOf = (rel) => {
    if (!existsSync(join(ROOT, rel))) return new Set();
    const s = new Set();
    for (const m of read(rel).matchAll(/^#{2,4}\s*(\d+(?:\.\d+)?)[.、\s]/gm)) s.add(m[1]);
    return s;
  };
  for (const rel of ["docs/search-file.md"]) {
    if (!existsSync(join(ROOT, rel))) continue;
    const txt = read(rel);
    const known = headingsOf(rel);
    for (const m of txt.matchAll(/\]\((\.\/archive\/[^)#]+\.md)\)/g)) {
      for (const n of headingsOf("docs/" + m[1].replace(/^\.\//, ""))) known.add(n);
    }
    for (const m of txt.matchAll(/§(\d+(?:\.\d+)?)/g)) {
      if (!known.has(m[1])) add("R-REF-2", `${rel} 引用 §${m[1]}，本文与归档里都没有这一节`);
    }
  }
}

// R-ARCH-2：根指令不得把智能体送进历史档案（归档是记录，不是工作入口）。
{
  if (existsSync(join(ROOT, "AGENTS.md"))) {
    for (const m of read("AGENTS.md").matchAll(/\]\(([^)]*docs\/archive\/[^)]+)\)/g)) {
      add("R-ARCH-2", `AGENTS.md 链接了归档 ${m[1]}（应指向 docs/INDEX.md 的归档表）`);
    }
  }
}

console.log(
  `agent-context: root=${(rootBytes / KB).toFixed(1)}KB docs=${rows.length} ` +
    `errors=${errors.length} warns=${warn.length}`,
);
for (const e of errors) console.log(`  ${e}`);
for (const w of warn) console.log(`  ${w}`);
process.exitCode = errors.length ? 1 : 0;
