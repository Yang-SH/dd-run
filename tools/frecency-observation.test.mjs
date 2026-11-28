import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { defaultObservationPath } from "./frecency-observation-path.mjs";

const script = fileURLToPath(new URL("./frecency-observation.mjs", import.meta.url));

function runWith(lines, extraArgs = []) {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-frecency-test-"));
  const file = join(dir, "frecency-observations.jsonl");
  writeFileSync(file, lines.join("\n"), "utf8");
  try {
    const result = spawnSync(process.execPath, [script, file, "--json", ...extraArgs], {
      encoding: "utf8",
    });
    return { result, summary: result.status === 0 ? JSON.parse(result.stdout) : null };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function record(day, top5, selectedRank, hit) {
  return JSON.stringify({
    ts: 0,
    day,
    top5,
    selected: top5[selectedRank - 1] || "ext\u001fmiss",
    selected_rank: selectedRank,
    visible_count: 8,
    hit,
  });
}

test("aggregates daily samples, Top5 composition, hits, and malformed lines", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const { result, summary } = runWith([
    record("2026-11-27", top5, 1, true),
    record("2026-11-27", top5, 6, false),
    "{not-json",
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.valid_samples, 2);
  assert.equal(summary.invalid_lines, 1);
  assert.deepEqual(summary.daily_samples, { "2026-11-27": 2 });
  assert.equal(summary.hits, 1);
  assert.equal(summary.hit_rate, 0.5);
  assert.equal(summary.top5_composition["ext\u001fa"], 2);
  assert.equal(summary.observed_days, 1);
  assert.equal(summary.min_days_complete, false);
  assert.equal(summary.conclusion, "pending");
});

test("marks seven-day observation complete and does not enable below the threshold", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const days = [
    "2026-11-27",
    "2026-11-28",
    "2026-11-29",
    "2026-11-30",
    "2026-12-01",
    "2026-12-02",
    "2026-12-03",
  ];
  const lines = days.flatMap((day, index) => [
    record(day, top5, 1, true),
    ...(index < 2 ? [record(day, top5, 6, false)] : []),
  ]);
  const { result, summary } = runWith(lines);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.observed_days, 7);
  assert.equal(summary.min_days_complete, true);
  assert.equal(summary.hit_rate, 7 / 9);
  assert.equal(summary.conclusion, "do_not_enable");
});

test("supports an explicit threshold for the enable conclusion", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const days = [
    "2026-11-27",
    "2026-11-28",
    "2026-11-29",
    "2026-11-30",
    "2026-12-01",
    "2026-12-02",
    "2026-12-03",
  ];
  const lines = days.flatMap((day) => [
    record(day, top5, 1, true),
    record(day, top5, 2, true),
    record(day, top5, 6, false),
  ]);
  const { result, summary } = runWith(lines, ["--threshold", "0.6"]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.hit_rate, 2 / 3);
  assert.equal(summary.conclusion, "enable");
});

test("does not treat seven non-consecutive dates as a completed week", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const days = [
    "2026-11-27",
    "2026-11-28",
    "2026-11-29",
    "2026-11-30",
    "2026-12-02",
    "2026-12-03",
    "2026-12-04",
  ];
  const { result, summary } = runWith(days.map((day) => record(day, top5, 1, true)));
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.observed_days, 7);
  assert.equal(summary.longest_consecutive_days, 4);
  assert.equal(summary.min_days_complete, false);
  assert.equal(summary.conclusion, "pending");
});

test("rejects records missing each required Rust serde field", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const valid = JSON.parse(record("2026-11-27", top5, 1, true));
  const requiredFields = [
    "ts",
    "day",
    "top5",
    "selected",
    "selected_rank",
    "visible_count",
    "hit",
  ];
  const missingFieldLines = requiredFields.map((field) => {
    const incomplete = { ...valid };
    delete incomplete[field];
    return JSON.stringify(incomplete);
  });
  const { result, summary } = runWith([
    record("2026-11-27", top5, 1, true),
    ...missingFieldLines,
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.valid_samples, 1);
  assert.equal(summary.invalid_lines, requiredFields.length);
});

test("rejects records with invalid Rust field types", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const valid = JSON.parse(record("2026-11-27", top5, 1, true));
  const { result, summary } = runWith([
    record("2026-11-27", top5, 1, true),
    JSON.stringify({ ...valid, ts: "0" }),
    JSON.stringify({ ...valid, selected_rank: "1" }),
    JSON.stringify({ ...valid, visible_count: -1 }),
    JSON.stringify({ ...valid, hit: "true" }),
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.valid_samples, 1);
  assert.equal(summary.invalid_lines, 4);
});

test("rejects impossible calendar dates instead of normalizing them", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const days = [
    "2026-03-03",
    "2026-03-04",
    "2026-03-05",
    "2026-03-06",
    "2026-03-07",
    "2026-03-08",
  ];
  const { result, summary } = runWith([
    record("2026-02-30", top5, 1, true),
    ...days.map((day) => record(day, top5, 1, true)),
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(summary.valid_samples, 6);
  assert.equal(summary.invalid_lines, 1);
  assert.equal(summary.longest_consecutive_days, 6);
  assert.equal(summary.min_days_complete, false);
  assert.equal(summary.conclusion, "pending");
});

test("rejects malformed CLI arguments instead of ignoring them", () => {
  const top5 = ["ext\u001fa", "ext\u001fb", "ext\u001fc", "ext\u001fd", "ext\u001fe"];
  const valid = runWith([record("2026-11-27", top5, 1, true)], [
    "--min-days",
    "1",
    "--threshold",
    "1",
  ]);
  assert.equal(valid.result.status, 0, valid.result.stderr);
  assert.equal(valid.summary.min_days, 1);
  assert.equal(valid.summary.threshold, 1);
  assert.equal(valid.summary.min_days_complete, true);
  assert.equal(valid.summary.seven_days_complete, undefined);
  const cases = [
    ["unknown option", ["--bogus"]],
    ["unknown option with value", ["--bogus", "value"]],
    ["extra positional argument", ["extra.jsonl"]],
    ["duplicate json option", ["--json"]],
    ["duplicate threshold option", ["--threshold", "0.6", "--threshold", "0.7"]],
    ["duplicate min-days option", ["--min-days", "7", "--min-days", "8"]],
    ["missing threshold value", ["--threshold"]],
    ["missing min-days value", ["--min-days"]],
    ["empty threshold", ["--threshold", ""]],
    ["whitespace threshold", ["--threshold", " "]],
    ["malformed threshold", ["--threshold", "abc"]],
    ["out-of-range threshold", ["--threshold", "1.1"]],
    ["empty min-days", ["--min-days", ""]],
    ["malformed min-days", ["--min-days", "7.5"]],
    ["zero min-days", ["--min-days", "0"]],
  ];
  for (const [name, extraArgs] of cases) {
    const { result } = runWith([record("2026-11-27", top5, 1, true)], extraArgs);
    assert.equal(result.status, 2, `${name}: ${result.stderr}`);
  }
});

test("uses the default file only when no path is given and rejects an empty path", () => {
  const dir = mkdtempSync(join(tmpdir(), "ddrun-frecency-empty-path-"));
  const home = join(dir, "home");
  const env = {
    ...process.env,
    HOME: home,
    USERPROFILE: home,
    APPDATA: join(home, "Roaming"),
    XDG_CONFIG_HOME: join(home, "xdg"),
  };
  const defaultFile = defaultObservationPath(process.platform, env, home);
  try {
    mkdirSync(dirname(defaultFile), { recursive: true });
    writeFileSync(
      defaultFile,
      record("2026-11-27", ["ext\u001fa"], 1, true),
      "utf8",
    );
    const defaultResult = spawnSync(process.execPath, [script, "--json"], {
      encoding: "utf8",
      env,
    });
    assert.equal(defaultResult.status, 0, defaultResult.stderr);
    assert.equal(JSON.parse(defaultResult.stdout).valid_samples, 1);

    const emptyResult = spawnSync(process.execPath, [script, ""], {
      encoding: "utf8",
      env,
    });
    assert.equal(emptyResult.status, 2, emptyResult.stderr);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
