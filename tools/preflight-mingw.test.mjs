// preflight 的 mingw 探测回归。
//
// 起源：2026-12-14 本地发版前 `preflight` 报 `mingw64=absent`，实则本机装在
// `G:\mingw64\bin` 且 `package.sh` 跑得通——旧实现把候选目录写死成 C 盘两处，
// 合法安装被判缺席。这里把"按 PATH 找、历史目录兜底"钉成不变量。
import assert from "node:assert/strict";
import test from "node:test";
import { findGccDir, LEGACY_MINGW_BIN } from "./preflight-mingw.mjs";

const norm = (p) => p.replace(/[\\/]+/g, "\\").replace(/\\+$/, "").toLowerCase();

/** 构造"这些目录里有 gcc.exe"的 exists 探针（与真实路径分隔符无关）。 */
function existsIn(...dirs) {
  const want = dirs.map((d) => norm(d) + "\\gcc.exe");
  return (p) => want.includes(norm(p));
}

test("PATH 上的 mingw 不在 C 盘也报 found（G:\\mingw64\\bin 回归）", () => {
  const path = "C:\\Windows\\System32;G:\\mingw64\\bin;C:\\Program Files\\Git\\cmd";
  assert.equal(findGccDir(path, existsIn("G:\\mingw64\\bin")), "G:\\mingw64\\bin");
});

test("PATH 没有 gcc 时回落到历史默认目录", () => {
  for (const dir of LEGACY_MINGW_BIN) {
    assert.equal(findGccDir("C:\\Windows\\System32", existsIn(dir)), dir);
  }
});

test("PATH 命中优先于历史默认目录", () => {
  const path = "G:\\mingw64\\bin";
  assert.equal(findGccDir(path, existsIn("G:\\mingw64\\bin", "C:\\mingw64\\bin")), "G:\\mingw64\\bin");
});

test("都没有时返回空串，不误报 found", () => {
  const path = "C:\\Windows\\System32;C:\\Program Files\\Git\\cmd";
  assert.equal(findGccDir(path, existsIn()), "");
  assert.equal(findGccDir("", existsIn()), "");
  assert.equal(findGccDir(undefined, existsIn()), "");
});

test("容忍带引号、空白段与尾部反斜杠的 PATH 段", () => {
  const path = ' "G:\\mingw64\\bin\\" ; ; C:\\Windows\\System32 ';
  assert.equal(findGccDir(path, existsIn("G:\\mingw64\\bin")), "G:\\mingw64\\bin");
});