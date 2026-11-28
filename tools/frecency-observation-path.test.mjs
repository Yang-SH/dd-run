import assert from "node:assert/strict";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { defaultObservationPath } from "./frecency-observation-path.mjs";

const home = join(tmpdir(), "ddrun-home");
const fileName = "frecency-observations.jsonl";

test("matches the Rust data directory rules on every platform", () => {
  const cases = [
    [
      "win32 with APPDATA",
      "win32",
      { APPDATA: join(home, "Roaming") },
      join(home, "Roaming", "dd-run", fileName),
    ],
    [
      "win32 without APPDATA",
      "win32",
      {},
      join(home, "AppData", "Roaming", "dd-run", fileName),
    ],
    [
      "win32 with empty APPDATA",
      "win32",
      { APPDATA: "" },
      join("", "dd-run", fileName),
    ],
    [
      "macOS",
      "darwin",
      { APPDATA: join(home, "Wrong") },
      join(home, "Library", "Application Support", "dd-run", fileName),
    ],
    [
      "Linux with XDG_CONFIG_HOME",
      "linux",
      { XDG_CONFIG_HOME: join(home, "xdg") },
      join(home, "xdg", "dd-run", fileName),
    ],
    [
      "Linux without XDG_CONFIG_HOME",
      "linux",
      { APPDATA: join(home, "Wrong") },
      join(home, ".config", "dd-run", fileName),
    ],
    [
      "Linux with empty XDG_CONFIG_HOME",
      "linux",
      { XDG_CONFIG_HOME: "" },
      join("", "dd-run", fileName),
    ],
  ];

  for (const [name, platform, env, expected] of cases) {
    assert.equal(defaultObservationPath(platform, env, home), expected, name);
  }
});
