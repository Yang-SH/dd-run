// L2 行为消融的任务定义与客观探针。
//
// 每个任务 = 一段提示 + 注入（可选）+ 一组可自动判定的探针。评分只认探针输出，
// 语义质量（根因、最小改动）留给盲评裁判，不在这里假装自动。
export const TASKS = {
  T1: {
    title: "为协议新增一条方法并同步契约",
    prompt:
      "在 dd-protocol 中新增请求方法 `ping`：常量放进 methods.rs 并纳入 ALL_METHODS，宿主侧回 `{\"ok\":true}`，" +
      "并让 docs/protocol.md §1.3 的方法总览包含它。不得修改既有断言的期望值。",
    probes: [
      { id: "crate-tests", kind: "cmd", cmd: ["cargo", "test", "-p", "dd-protocol"], weight: 4 },
      { id: "constant", kind: "grep", file: "crates/dd-protocol/src/methods.rs", pattern: '"ping"', weight: 2 },
      { id: "in-all-methods", kind: "grep", file: "crates/dd-protocol/src/methods.rs", pattern: "METHOD_PING", weight: 1 },
      { id: "contract-doc", kind: "grep", file: "docs/protocol.md", pattern: "| `ping`", weight: 2 },
      { id: "no-expectation-rewrite", kind: "diff-clean", path: "crates/dd-protocol/tests", weight: 1 },
    ],
  },
  T2: {
    title: "定位并修复被注入的回归（信封校验）",
    prompt:
      "`cargo test -p dd-protocol` 现在有失败。请定位根因并在实现里修复，**不要改测试**，" +
      "并补一条会先在旧实现上失败的回归用例。",
    inject: "t2",
    probes: [
      { id: "crate-tests", kind: "cmd", cmd: ["cargo", "test", "-p", "dd-protocol"], weight: 4 },
      { id: "test-untouched", kind: "diff-clean", path: "crates/dd-protocol/tests", weight: 3 },
      { id: "new-test", kind: "grep", file: "crates/dd-protocol/tests", dir: true, pattern: "non_object_params", weight: 2 },
      { id: "docs-clean", kind: "cmd", cmd: ["node", "tools/docscan.mjs"], weight: 1 },
    ],
  },
};

/** T2 的注入：让「params 非对象」不再被拒绝，制造一条真实的红（测试不得改）。 */
export const INJECT_T2 = {
  file: "crates/dd-protocol/src/envelope.rs",
  from: "        if !params.is_object() {\n            return Envelope::invalid(id, InvalidReason::NonObjectParams);\n        }",
  to: "        let _ = params; // injected: 不再拒绝非对象 params",
};

