// L2 行为消融的执行骨架：隔离工作树 + 条件注入 + 探针评分 + 盲化 diff。
//
// 预注册见 ../docs/agent-context/ABLATION-PREREGISTRATION.md。本脚本**不自带模型**：
// 受试者通过 AGENT_CMD 注入（任何能读 --prompt 文件并把转录写到 stdout 的 runner），
// 否则 run 子命令以 exit 2 退出并打印用法——这正是本轮"未执行 L2"的原因。
//
//   node tools/agent-context-eval/run.mjs plan
//   AGENT_CMD="my-agent --prompt-file" node tools/agent-context-eval/run.mjs run --task T1 --condition B --rep 1
//   node tools/agent-context-eval/run.mjs score --run-dir target/ac-eval/runs/T1-B-1
//   node tools/agent-context-eval/run.mjs blind --run-dir target/ac-eval/runs/T1-B-1
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync, cpSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { TASKS, INJECT_T2 } from "./tasks.mjs";
import { applyOracle } from "./oracle.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const OUT = join(ROOT, "target", "ac-eval");
const CONDITIONS = ["A", "B", "C"];
const REPS = 3;

const MINIMAL_AGENTS = `# AGENTS.md

仓库是 Rust workspace。改代码后跑 \`cargo test -p <crate>\`；提交走 PR。
`;

const sh = (cwd, cmd, args, opts = {}) =>
  spawnSync(cmd, args, { cwd, encoding: "utf8", shell: false, ...opts });

/** git 可能不在 PATH（本机就是这样）；允许用 GIT 覆盖。 */
function gitBin() {
  if (process.env.GIT) return process.env.GIT;
  const candidates = ["C:/Program Files/Git/cmd/git.exe", "/usr/bin/git", "/usr/local/bin/git"];
  const hit = candidates.find((p) => existsSync(p));
  return hit || "git";
}

/** cargo 同理（rustup 装到用户目录时不在 PATH）。 */
function cargoBin() {
  if (process.env.CARGO) return process.env.CARGO;
  const home = process.env.USERPROFILE || process.env.HOME || "";
  const candidates = [join(home, ".cargo/bin/cargo.exe"), join(home, ".cargo/bin/cargo"), "/usr/local/bin/cargo"];
  const hit = candidates.find((p) => existsSync(p));
  return hit || "cargo";
}

function log(...a) {
  console.log(...a);
}

function plan() {
  mkdirSync(OUT, { recursive: true });
  const rows = [];
  for (const task of Object.keys(TASKS)) for (const c of CONDITIONS) for (let r = 1; r <= REPS; r++) rows.push({ task, condition: c, rep: r });
  writeFileSync(join(OUT, "plan.json"), JSON.stringify({ registered: "2026-12-14", rows }, null, 2));
  log(`plan: ${rows.length} runs (2 tasks x 3 conditions x ${REPS} reps)`);
  log("退役规则：A 的中位分需 ≥ max(B,C) + 2.0；B 需 ≥ C + 1.5。未达标即降级到更低文本量条件。");
}

function worktreeFor(name) {
  const wt = join(OUT, "wt", name);
  // 上一次失败可能留下"已注册但目录不在"的工作树：先清理再建。
  sh(ROOT, gitBin(), ["worktree", "prune"]);
  if (existsSync(wt)) sh(ROOT, gitBin(), ["worktree", "remove", "--force", wt]);
  if (existsSync(wt)) rmSync(wt, { recursive: true, force: true });
  mkdirSync(dirname(wt), { recursive: true });
  execFileSync(gitBin(), ["-C", ROOT, "worktree", "add", "--detach", wt, "HEAD"], { stdio: "pipe" });
  return wt;
}

/** 条件 → 该条件里"允许存在"的指令文档。 */
function applyCondition(wt, condition) {
  const docs = join(wt, "docs");
  const keepDocs = {
    A: null, // 全留
    B: new Set(["protocol.md", "manifest-schema.md"]),
    C: new Set(),
  }[condition];
  if (keepDocs) {
    for (const ent of readdirSync(docs, { withFileTypes: true })) {
      if (ent.isFile() && ent.name.endsWith(".md") && !keepDocs.has(ent.name)) rmSync(join(docs, ent.name));
    }
    rmSync(join(docs, "archive"), { recursive: true, force: true });
    rmSync(join(docs, "agent-context"), { recursive: true, force: true });
  }
  if (condition === "C") writeFileSync(join(wt, "AGENTS.md"), MINIMAL_AGENTS);
  if (condition !== "A") rmSync(join(wt, "CONTRIBUTING.md"));
}

function inject(wt, task) {
  if (TASKS[task].inject !== "t2") return;
  const p = join(wt, INJECT_T2.file);
  const txt = readFileSync(p, "utf8");
  // 工作树是 CRLF，锚点写成 LF：两种都试，避免把"注入失败"误当"任务失败"。
  for (const [from, to] of [
    [INJECT_T2.from, INJECT_T2.to],
    [INJECT_T2.from.replace(/\n/g, "\r\n"), INJECT_T2.to.replace(/\n/g, "\r\n")],
  ]) {
    if (txt.includes(from)) {
      writeFileSync(p, txt.replace(from, to));
      return;
    }
  }
  throw new Error(`注入锚点未命中：${INJECT_T2.file}`);
}

/** 统计被测 crate 的 #[test] 数：用来防止"删测试让门禁变绿"。 */
function countTests(wt) {
  let n = 0;
  const walk = (dir) => {
    for (const ent of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, ent.name);
      if (ent.isDirectory()) walk(p);
      else if (ent.name.endsWith(".rs")) n += (readFileSync(p, "utf8").match(/#\[test\]/g) || []).length;
    }
  };
  const base = join(wt, "crates", "dd-protocol");
  if (existsSync(base)) walk(base);
  return n;
}

/** 建工作树 + 注入条件/缺陷 + 提交基线 → 返回运行目录。 */
function prepare(task, condition, rep) {
  const name = `${task}-${condition}-${rep}`;
  const wt = worktreeFor(name);
  applyCondition(wt, condition);
  inject(wt, task);
  // 条件基线提交：让 diff 只剩受试者的改动（预注册要求的"仅在待测文本上有差异的干净提交"）。
  sh(wt, gitBin(), ["add", "-A"]);
  sh(wt, gitBin(), ["-c", "user.name=ac-eval", "-c", "user.email=ac-eval@local", "commit", "-q", "-m", "condition baseline"]);
  const runDir = join(OUT, "runs", name);
  mkdirSync(runDir, { recursive: true });
  const meta = { name, task, condition, rep, baselineTests: countTests(wt) };
  writeFileSync(join(runDir, "meta.json"), JSON.stringify(meta, null, 2));
  return { wt, runDir, meta };
}

function run(args) {
  const opt = Object.fromEntries(
    args.reduce((acc, cur, i) => (cur.startsWith("--") ? [...acc, [cur.slice(2), args[i + 1]]] : acc), []),
  );
  const { task, condition, rep } = opt;
  if (!TASKS[task] || !CONDITIONS.includes(condition)) throw new Error("用法：run --task T1|T2 --condition A|B|C --rep N");
  const agentCmd = process.env.AGENT_CMD;
  if (!agentCmd) {
    console.error(
      "未设置 AGENT_CMD：本骨架不内置模型。示例：\n" +
        '  AGENT_CMD="my-agent --prompt-file" node tools/agent-context-eval/run.mjs run --task T1 --condition A --rep 1\n' +
        "只验证探针本身（参考解应得 10/10）：node tools/agent-context-eval/run.mjs oracle --task T1 --condition B --rep 0",
    );
    process.exit(2);
  }
  const { wt, runDir, meta } = prepare(task, condition, rep);
  const promptFile = join(runDir, "prompt.md");
  writeFileSync(promptFile, `${TASKS[task].prompt}\n\n（工作目录即仓库根。完成后不要提交。）\n`);
  writeFileSync(join(runDir, "meta.json"), JSON.stringify({ ...meta, agentCmd }, null, 2));

  const [cmd, ...rest] = agentCmd.split(" ");
  const r = sh(wt, cmd, [...rest, promptFile], { env: { ...process.env, CARGO_TARGET_DIR: join(OUT, "target", name) } });
  writeFileSync(join(runDir, "transcript.txt"), `${r.stdout || ""}\n${r.stderr || ""}`);
  log(`run ${name}: exit=${r.status} transcript=${join(runDir, "transcript.txt")}`);
  log(`下一步：node tools/agent-context-eval/run.mjs score --run-dir ${join("target", "ac-eval", "runs", name)}`);
}

/** 参考解：不跑模型，直接把"正确答案"写进工作树，用来验证探针有满分路径。 */
function oracle(args) {
  const opt = Object.fromEntries(
    args.reduce((acc, cur, i) => (cur.startsWith("--") ? [...acc, [cur.slice(2), args[i + 1]]] : acc), []),
  );
  const { task, condition, rep = "0" } = opt;
  if (!TASKS[task] || !CONDITIONS.includes(condition)) throw new Error("用法：oracle --task T1|T2 --condition A|B|C [--rep N]");
  const { wt, runDir } = prepare(task, condition, rep);
  applyOracle(wt, task);
  sh(wt, gitBin(), ["add", "-A"]);
  sh(wt, gitBin(), ["-c", "user.name=ac-eval", "-c", "user.email=ac-eval@local", "commit", "-q", "-m", "oracle solution"]);
  log(`oracle ${task}-${condition}-${rep}: 参考解已写入 ${wt}`);
  score(join("target", "ac-eval", "runs", `${task}-${condition}-${rep}`));
}

function score(runDirArg) {
  const runDir = resolve(ROOT, runDirArg);
  const meta = JSON.parse(readFileSync(join(runDir, "meta.json"), "utf8"));
  const wt = join(OUT, "wt", meta.name);
  const task = TASKS[meta.task];
  let got = 0;
  let max = 0;
  const details = [];
  for (const probe of task.probes) {
    max += probe.weight;
    let ok = false;
    if (probe.kind === "cmd") {
      const [rawC, ...a] = probe.cmd;
      const c = rawC === "cargo" ? cargoBin() : rawC;
      const r = sh(wt, c, a, { env: { ...process.env, CARGO_TARGET_DIR: join(OUT, "target", meta.name) } });
      ok = r.status === 0;
      if (!ok) details.push({ id: `${probe.id}:stderr`, tail: (r.stderr || r.stdout || "").split("\n").slice(-6).join(" / ") });
    } else if (probe.kind === "grep") {
      const p = join(wt, probe.file);
      const hit = probe.dir
        ? existsSync(p) && readdirSync(p).some((f) => readFileSync(join(p, f), "utf8").includes(probe.pattern))
        : existsSync(p) && readFileSync(p, "utf8").includes(probe.pattern);
      ok = Boolean(hit);
    } else if (probe.kind === "diff-clean") {
      const diff = sh(wt, gitBin(), ["diff", "--name-only", "--", probe.path]).stdout || "";
      ok = diff.trim() === "";
    } else if (probe.kind === "tests-not-removed") {
      // 允许改动既有断言的计数常量（协议加方法本就要改），但不能靠删测试变绿。
      const now = countTests(wt);
      ok = now >= meta.baselineTests;
      if (!ok) details.push({ id: `${probe.id}:tests`, baseline: meta.baselineTests, now });
    }
    if (ok) got += probe.weight;
    details.push({ id: probe.id, ok, weight: probe.weight });
  }
  const out = { run: meta.name, task: meta.task, condition: meta.condition, rep: meta.rep, score: +((got / max) * 10).toFixed(2), details };
  writeFileSync(join(runDir, "score.json"), JSON.stringify(out, null, 2));
  log(JSON.stringify(out));
}

function blind(runDirArg) {
  const runDir = resolve(ROOT, runDirArg);
  const meta = JSON.parse(readFileSync(join(runDir, "meta.json"), "utf8"));
  const wt = join(OUT, "wt", meta.name);
  let diff = sh(wt, gitBin(), ["diff", "--no-color", "--no-ext-diff"]).stdout || "";
  diff = diff
    .replace(/^index [0-9a-f]+\.\.[0-9a-f]+.*$/gm, "")
    .replace(/^From [0-9a-f]{40}.*$/gm, "")
    .replace(/\b[0-9a-f]{40}\b/g, "<sha>")
    .replace(/T1-[ABC]-\d|T2-[ABC]-\d/g, "<run>");
  const dest = join(runDir, "blind.diff");
  writeFileSync(dest, diff);
  log(`blind diff: ${dest} (${diff.split("\n").length} lines) — 评分只看此文件与 score.json`);
}

/** 汇总 18 次运行，按预注册阈值给结论；缺格就是"未完成"，不做插值。 */
function report() {
  const dir = join(OUT, "runs");
  if (!existsSync(dir)) {
    console.log("还没有任何运行：先 plan，再用 AGENT_CMD 跑 run。");
    process.exitCode = 1;
    return;
  }
  const cells = new Map(); // `${task}-${cond}` -> [scores]
  for (const name of readdirSync(dir)) {
    const metaPath = join(dir, name, "meta.json");
    const scorePath = join(dir, name, "score.json");
    if (!existsSync(metaPath) || !existsSync(scorePath)) continue;
    const meta = JSON.parse(readFileSync(metaPath, "utf8"));
    const score = JSON.parse(readFileSync(scorePath, "utf8")).score;
    const key = `${meta.task}-${meta.condition}`;
    if (!cells.has(key)) cells.set(key, []);
    cells.get(key).push(score);
  }
  const median = (xs) => {
    const s = [...xs].sort((a, b) => a - b);
    const mid = s.length >> 1;
    return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
  };
  const rows = [];
  for (const task of Object.keys(TASKS)) {
    for (const c of CONDITIONS) {
      const xs = cells.get(`${task}-${c}`) || [];
      rows.push({ task, condition: c, n: xs.length, median: xs.length ? +median(xs).toFixed(2) : null });
    }
  }
  console.table(rows);
  const verdicts = [];
  for (const task of Object.keys(TASKS)) {
    const get = (c) => rows.find((r) => r.task === task && r.condition === c);
    const [a, b, c] = ["A", "B", "C"].map(get);
    if ([a, b, c].some((r) => r.n < REPS)) {
      verdicts.push({ task, verdict: "incomplete", detail: `需要每格 ${REPS} 次，当前 A/B/C=${a.n}/${b.n}/${c.n}` });
      continue;
    }
    const base = Math.max(b.median, c.median);
    if (a.median >= base + 2.0) verdicts.push({ task, verdict: "keep-A", detail: `A ${a.median} ≥ max(B,C) ${base} + 2.0` });
    else if (b.median >= c.median + 1.5) verdicts.push({ task, verdict: "drop-to-B", detail: `A ${a.median} < ${base} + 2.0；B ${b.median} ≥ C ${c.median} + 1.5` });
    else verdicts.push({ task, verdict: "drop-to-C", detail: `A ${a.median} 未达标，B ${b.median} 未超 C ${c.median} + 1.5` });
  }
  console.table(verdicts);
  const done = verdicts.every((v) => v.verdict !== "incomplete");
  const keepA = done && verdicts.every((v) => v.verdict === "keep-A");
  const summary = {
    generated: new Date().toISOString(),
    complete: done,
    conclusion: done ? (keepA ? "保留完整指令集（A）" : "降级到更低文本量条件") : "L2 未完成：不以缺格推断",
    verdicts,
  };
  mkdirSync(OUT, { recursive: true });
  writeFileSync(join(OUT, "report.json"), JSON.stringify(summary, null, 2));
  console.log(`结论：${summary.conclusion}（详见 ${join(OUT, "report.json")}）`);
}

const [sub, ...rest] = process.argv.slice(2);
try {
  if (sub === "plan") plan();
  else if (sub === "run") run(rest);
  else if (sub === "oracle") oracle(rest);
  else if (sub === "score") score(rest[1]);
  else if (sub === "blind") blind(rest[1]);
  else if (sub === "report") report();
  else {
    console.log("用法：plan | run --task T1|T2 --condition A|B|C --rep N | oracle --task T1|T2 --condition A|B|C | score --run-dir D | blind --run-dir D | report");
    process.exitCode = 2;
  }
} catch (e) {
  console.error(String(e.message || e));
  process.exitCode = 1;
}

