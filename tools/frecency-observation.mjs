#!/usr/bin/env node
import { readFileSync } from "node:fs";
import { defaultObservationPath } from "./frecency-observation-path.mjs";

const args = process.argv.slice(2);
let jsonOutput = false;
let minDays = 7;
let threshold = 0.8;
let file;
const seenOptions = new Set();

function fail(message) {
  console.error(message);
  process.exit(2);
}

for (let index = 0; index < args.length; index += 1) {
  const arg = args[index];
  if (arg === "--json") {
    if (seenOptions.has(arg)) fail(`重复选项 ${arg}`);
    seenOptions.add(arg);
    jsonOutput = true;
    continue;
  }
  if (arg === "--min-days" || arg === "--threshold") {
    if (seenOptions.has(arg)) fail(`重复选项 ${arg}`);
    seenOptions.add(arg);
    const value = args[index + 1];
    if (value === undefined || value.startsWith("--")) fail(`${arg} 缺少值`);
    index += 1;
    if (arg === "--min-days") {
      if (!/^\d+$/.test(value)) fail("--min-days 必须是正整数");
      minDays = Number(value);
      if (!Number.isSafeInteger(minDays) || minDays <= 0) {
        fail("--min-days 必须是正整数");
      }
    } else {
      if (!/^(?:\d+(?:\.\d*)?|\.\d+)$/.test(value)) {
        fail("--threshold 必须是 0 到 1 之间的数字");
      }
      threshold = Number(value);
      if (!Number.isFinite(threshold) || threshold < 0 || threshold > 1) {
        fail("--threshold 必须是 0 到 1 之间的数字");
      }
    }
    continue;
  }
  if (arg.startsWith("-")) fail(`未知选项 ${arg}`);
  if (arg === "") fail("观测文件路径不能为空");
  if (file !== undefined) fail("只能指定一个观测文件");
  file = arg;
}

const defaultPath = defaultObservationPath(process.platform, process.env);
if (file === undefined) file = defaultPath;

let text;
try {
  text = readFileSync(file, "utf8");
} catch (error) {
  console.error(`无法读取观测文件 ${file}: ${error.message}`);
  process.exit(2);
}

const dailySamples = new Map();
const top5Composition = new Map();
let validSamples = 0;
let invalidLines = 0;
let hits = 0;
let firstDay = "";
let lastDay = "";

function isRealDate(value) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    return false;
  }
  const [year, month, day] = value.split("-").map(Number);
  if (month < 1 || month > 12 || day < 1) return false;
  const leapYear = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  const daysInMonth = [31, leapYear ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  return day <= daysInMonth[month - 1];
}

function isObservationRecord(record) {
  return (
    record !== null &&
    typeof record === "object" &&
    !Array.isArray(record) &&
    Number.isSafeInteger(record.ts) &&
    record.ts >= 0 &&
    isRealDate(record.day) &&
    Array.isArray(record.top5) &&
    record.top5.every((key) => typeof key === "string") &&
    typeof record.selected === "string" &&
    Number.isSafeInteger(record.selected_rank) &&
    record.selected_rank >= 1 &&
    Number.isSafeInteger(record.visible_count) &&
    record.visible_count >= 1 &&
    typeof record.hit === "boolean"
  );
}

for (const [index, line] of text.split(/\r?\n/).entries()) {
  if (!line.trim()) continue;
  try {
    const record = JSON.parse(line);
    if (!isObservationRecord(record)) {
      throw new Error("字段形态不符合观测契约");
    }
    validSamples += 1;
    if (record.hit) hits += 1;
    dailySamples.set(record.day, (dailySamples.get(record.day) || 0) + 1);
    for (const key of record.top5) {
      top5Composition.set(key, (top5Composition.get(key) || 0) + 1);
    }
    if (!firstDay || record.day < firstDay) firstDay = record.day;
    if (!lastDay || record.day > lastDay) lastDay = record.day;
  } catch (error) {
    invalidLines += 1;
    console.error(`忽略第 ${index + 1} 行：${error.message}`);
  }
}

const days = [...dailySamples.keys()].sort();
const observedDays = days.length;
let longestConsecutiveDays = 0;
let currentStreak = 0;
let previousDayMs = null;
for (const day of days) {
  const dayMs = Date.parse(`${day}T00:00:00Z`);
  currentStreak = previousDayMs !== null && dayMs - previousDayMs === 86_400_000
    ? currentStreak + 1
    : 1;
  longestConsecutiveDays = Math.max(longestConsecutiveDays, currentStreak);
  previousDayMs = dayMs;
}
const hitRate = validSamples === 0 ? 0 : hits / validSamples;
const complete = longestConsecutiveDays >= minDays;
const conclusion = !complete
  ? "pending"
  : hitRate >= threshold
    ? "enable"
    : "do_not_enable";
const summary = {
  file,
  valid_samples: validSamples,
  invalid_lines: invalidLines,
  first_day: firstDay || null,
  last_day: lastDay || null,
  observed_days: observedDays,
  longest_consecutive_days: longestConsecutiveDays,
  min_days: minDays,
  daily_samples: Object.fromEntries(
    days.map((day) => [day, dailySamples.get(day)]),
  ),
  top5_composition: Object.fromEntries(
    [...top5Composition.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])),
  ),
  hits,
  hit_rate: hitRate,
  threshold,
  min_days_complete: complete,
  conclusion,
};

if (jsonOutput) {
  console.log(JSON.stringify(summary, null, 2));
} else {
  const lines = [
    "frecency 观测汇总",
    `文件: ${file}`,
    `有效样本: ${validSamples}（坏行 ${invalidLines}）`,
    `观测日期: ${firstDay || "-"} ~ ${lastDay || "-"}（${observedDays} 天，最长连续 ${longestConsecutiveDays} 天）`,
    "逐日样本量:",
    ...days.map((day) => `  ${day}: ${dailySamples.get(day)}`),
    `Top5 命中: ${hits}/${validSamples} = ${(hitRate * 100).toFixed(1)}%`,
    "Top5 构成:",
    ...[...top5Composition.entries()]
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
      .map(([key, count]) => `  ${key}: ${count}`),
  ];
  if (complete) {
    lines.push(
      conclusion === "enable"
        ? `结论: 已达到 ≥${(threshold * 100).toFixed(0)}%，建议启用 frecency。`
        : `结论: 未达到 ≥${(threshold * 100).toFixed(0)}%，形成“不启用”的量化结论。`,
    );
  } else {
    lines.push(`结论: 观测未满 ${minDays} 天，暂不下结论。`);
  }
  console.log(lines.join("\n"));
}
