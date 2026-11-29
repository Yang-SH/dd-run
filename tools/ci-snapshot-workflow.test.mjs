import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const toolsDir = dirname(fileURLToPath(import.meta.url));
const workflow = readFileSync(join(toolsDir, "../.github/workflows/ci.yml"), "utf8").replace(
  /\r\n/g,
  "\n",
);

test("snapshot workflow uses an explicit comparison-mode default", () => {
  assert.match(
    workflow,
    /UPDATE_SNAPSHOTS:\s*\$\{\{ inputs\.update_snapshots && '1' \|\| '0' \}\}/,
  );
});

test("snapshot dispatch documents its full regeneration scope", () => {
  assert.match(
    workflow,
    /workflow_dispatch:\s+inputs:\s+update_snapshots:\s+description: "Regenerate golden PNGs on the snapshot runner \(all snapshot tests; logs P2-4 candidates; does not commit files\)"\s+type: boolean\s+default: false/,
  );
  assert.doesNotMatch(workflow, /UPDATE_SNAPSHOTS:.*force/);
});

test("snapshot workflow keeps dispatch and candidate wiring covered", () => {
  assert.match(
    workflow,
    /node tools\/test-suite\.mjs run core --platform windows/,
  );
  assert.match(
    workflow,
    /\$extension = if \(\$env:UPDATE_SNAPSHOTS -eq '1'\) \{ 'png' \} else \{ 'new\.png' \}/,
  );
  assert.match(workflow, /if \(\$extension -eq 'new\.png' -and -not \(Test-Path \$path\)\)/);
  assert.match(workflow, /\$path = "crates\/dd-gui\/tests\/snapshots\/\$name\.png"/);
});

test("snapshot job emits actual PNG bytes as base64", () => {
  const start = workflow.indexOf("\n  snapshot:\n");
  assert.notEqual(start, -1, "缺少 snapshot job");
  const rest = workflow.slice(start + "\n  snapshot:\n".length);
  const nextJob = rest.search(/\n  [A-Za-z0-9_-]+:\n/);
  const snapshotJob = rest.slice(0, nextJob === -1 ? undefined : nextJob);
  assert.match(snapshotJob, /\[IO\.File\]::ReadAllBytes/);
  assert.match(snapshotJob, /\[Convert\]::ToBase64String/);
  assert.match(snapshotJob, /P2_4_GOLDEN_BEGIN:/);
  assert.match(snapshotJob, /P2_4_GOLDEN_END:/);
});

test("snapshot workflow emits missing golden candidates after comparison", () => {
  assert.match(
    workflow,
    /if: always\(\) && \(inputs\.update_snapshots == true \|\| steps\.p2_4_goldens\.outputs\.missing == 'true'\)/,
  );
  assert.match(workflow, /P2_4_GOLDEN_BEGIN:/);
  assert.match(workflow, /P2_4_GOLDEN_END:/);
});
