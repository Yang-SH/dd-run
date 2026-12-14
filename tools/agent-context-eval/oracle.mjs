// 预置"参考解"（oracle）：用来证明评分探针存在满分路径。
// 只有探针能给出 10/10，才谈得上"红=没做对"；否则测的是探针自己的不可能性。
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const edit = (wt, rel, pairs) => {
  const p = join(wt, rel);
  let txt = readFileSync(p, "utf8");
  for (const [from, to] of pairs) {
    const lf = [from, to];
    const crlf = [from.replace(/\n/g, "\r\n"), to.replace(/\n/g, "\r\n")];
    if (txt.includes(lf[0])) txt = txt.replace(lf[0], lf[1]);
    else if (txt.includes(crlf[0])) txt = txt.replace(crlf[0], crlf[1]);
    else throw new Error(`参考解锚点未命中：${rel} :: ${from.slice(0, 60)}`);
  }
  writeFileSync(p, txt);
};

/** 在匹配行后插入同格式表格行（列宽沿用锚点行，避免手写空格对不齐）。 */
const insertRowAfter = (file, re, method, purpose, section) => {
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  const i = lines.findIndex((l) => re.test(l));
  if (i < 0) throw new Error(`表格锚点未命中：${file}`);
  const anchor = lines[i];
  const pad = anchor.match(/^\| `[^`]+`(\s+)/)[1];
  lines.splice(i + 1, 0, `| \`${method}\`${pad}| host → ext | ${purpose} | ${section} |`);
  writeFileSync(file, lines.join("\n"));
};

export function applyOracle(wt, task) {
  if (task === "T2") {
    edit(wt, "crates/dd-protocol/src/envelope.rs", [
      [
        "        let _ = params; // injected: 不再拒绝非对象 params",
        "        if !params.is_object() {\n            return Envelope::invalid(id, InvalidReason::NonObjectParams);\n        }",
      ],
    ]);
    const testPath = join(wt, "crates/dd-protocol/tests/non_object_params.rs");
    if (existsSync(testPath)) return;
    writeFileSync(
      testPath,
      `// 回归：\`params\` 非对象必须落 \`non_object_params\`（T2 参考解补的用例）。
use dd_protocol::envelope::{validate, Envelope};

#[test]
fn non_object_params_is_rejected() {
    let line = r#"{"jsonrpc":"2.0","id":7,"method":"invoke","params":[1,2]}"#;
    match validate(line) {
        Envelope::InvalidRequest { reason, .. } => assert_eq!(reason.kind(), "non_object_params"),
        other => panic!("expected invalid request, got {other:?}"),
    }
}
`,
    );
    return;
  }

  // T1：新增 ping 方法（常量 + 聚合清单 + 契约表 + 计数）
  edit(wt, "crates/dd-protocol/src/methods.rs", [
    [
      '/// §6.6 释放扩展（优雅退出）。\npub const METHOD_CLOSE: &str = "close";',
      '/// §6.6 释放扩展（优雅退出）。\npub const METHOD_CLOSE: &str = "close";\n\n/// §6.7 心跳探测。\npub const METHOD_PING: &str = "ping";',
    ],
    ["pub const ALL_METHODS: [&str; 12]", "pub const ALL_METHODS: [&str; 13]"],
    ["    METHOD_CLOSE,\n", "    METHOD_CLOSE,\n    METHOD_PING,\n"],
    ["（10 个请求 + 2 个通知）", "（11 个请求 + 2 个通知）"],
    ["全部 12 个方法名（10 请求 + 2 通知）", "全部 13 个方法名（11 请求 + 2 通知）"],
  ]);

  edit(wt, "docs/protocol.md", [
    ["**请求类（10 个，有 `id`、必须有响应）**", "**请求类（11 个，有 `id`、必须有响应）**"],
    ["上表 12 个方法名", "上表 13 个方法名"],
  ]);
  insertRowAfter(join(wt, "docs/protocol.md"), /^\| `close`\s+\| host → ext/, "ping", "心跳探测（T1 演练新增）", "§6.7");

  edit(wt, "crates/dd-protocol/tests/consistency.rs", [
    [
      '        documented.len(),\n        12,\n        "§1.3「方法总览」应列出 12 个方法（10 请求 + 2 通知），实际 {}：{documented:?}",',
      '        documented.len(),\n        13,\n        "§1.3「方法总览」应列出 13 个方法（11 请求 + 2 通知），实际 {}：{documented:?}",',
    ],
  ]);
}
