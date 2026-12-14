// preflight 的 mingw 探测：安装位置不固定（实测 `G:\mingw64\bin` 完全可用），
// 因此按 PATH 找 `gcc.exe`，而不是写死 C 盘两个默认目录——写死会把合法安装
// 报成 `mingw64=absent`，让人误判"本机打不了包"。
// 历史默认目录留作兜底：PATH 未含但装在默认位置时仍报 found。
import { existsSync } from "node:fs";
import { join } from "node:path";

/** 历史默认安装目录（PATH 未含时的兜底）。 */
export const LEGACY_MINGW_BIN = ["C:\\ProgramData\\mingw64\\bin", "C:\\mingw64\\bin"];

/**
 * 找到含 `gcc.exe` 的 bin 目录；找不到返回空串。
 * @param {string} pathValue Windows 风格 PATH（`;` 分隔）
 * @param {(p: string) => boolean} [exists] 注入以便单测
 */
export function findGccDir(pathValue, exists = existsSync) {
  const clean = (d) => {
    const t = d.trim().replace(/^"(.*)"$/, "$1");
    // 去尾部反斜杠；长度 ≤ 3 的（如 `G:\`）保留，免得退化成 `G:`
    return t.length > 3 ? t.replace(/[\\/]+$/, "") : t;
  };
  const dirs = (pathValue || "").split(";").map(clean).filter(Boolean);
  for (const dir of dirs) {
    if (exists(join(dir, "gcc.exe"))) return dir;
  }
  for (const dir of LEGACY_MINGW_BIN) {
    if (exists(join(dir, "gcc.exe"))) return dir;
  }
  return "";
}