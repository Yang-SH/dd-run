# dd-run 文档索引

> **状态**：生效中 ｜ **版本**：v2.5 ｜ **最后更新**：2026-12-30
> **用途**：**活跃文档**的唯一导航。这里只放"现在仍要照着做/验收"的东西；已落地方案、时点报告与历史台账见 §4 归档，不再占用上下文。
> **纪律**：文档里不写测试计数、发版字节数、行数与 SHA（`node tools/agent-context.mjs check` 拒绝）；这类事实以 CI 产物、Release 与 `CHANGELOG.md` 为准。

---

## 1. 按目的选路径

| 目的 | 路径 |
|---|---|
| **写扩展** | [`extensions.md`](./extensions.md) → [`protocol.md`](./protocol.md)（冻结契约）→ [`manifest-schema.md`](./manifest-schema.md)（冻结契约） |
| **改宿主/协议** | [`protocol.md`](./protocol.md) §13 演进规则 + `crates/dd-protocol/tests/` 契约测试（文档与代码的一致性由测试锁） |
| **了解当前实现** | [`implementation.md`](./implementation.md)（范围 · 验收映射 · ADR · 风险）→ [`user-feature-importance-overview.md`](./user-feature-importance-overview.md) |
| **跑测试** | [`testing.md`](./testing.md)（由 `tests/suite.json` 生成，勿手改） |
| **文件搜索** | [`search.md`](./search.md)（用户）→ [`search-file.md`](./search-file.md)（技术口径） |
| **平台抽象模型** | [`../cmdpal-platform-agnostic-design.md`](../cmdpal-platform-agnostic-design.md)（A1–A12 定义源） |

## 2. 活跃文档清单

### A. 规范契约（冻结，硬契约）

| 文档 | 状态 | 读者 | 职责 |
|---|---|---|---|
| [`protocol.md`](./protocol.md) | 已冻结 | 宿主与扩展作者 | JSON-RPC over NDJSON 成帧、方法总览、生命周期、8 种执行结果、错误码、超时；方法名与代码常量由 `dd-protocol/tests/consistency.rs` 对齐 |
| [`manifest-schema.md`](./manifest-schema.md) | 已冻结 | 扩展作者 | 清单字段、扫描目录、路径展开、校验规则、内置注册、分发签名；字段与 `dd-host` 反序列化由测试对齐 |

### B. 设计与实施

| 文档 | 状态 | 读者 | 职责 |
|---|---|---|---|
| [`implementation.md`](./implementation.md) | 生效中 | 维护者 | 目标与范围、A1–A12 验收映射、ADR-1~4、风险表。里程碑过程已迁至归档 |
| [`user-feature-importance-overview.md`](./user-feature-importance-overview.md) | 生效中 | 用户与维护者 | 用户可见功能按重要性排序；含停用能力与恢复条件 |

### C. 开发指南与用户文档

| 文档 | 状态 | 读者 | 职责 |
|---|---|---|---|
| [`extensions.md`](./extensions.md) | 生效中 | 扩展作者 | 从零写扩展：三条铁律、Windows 陷阱、方法实现顺序、`host/*`、自检 |
| [`testing.md`](./testing.md) | 生效中 | 贡献者 | 统一测试集：套件/视图/退出码/产物；**由 `tests/suite.json` 生成** |
| [`search.md`](./search.md) | 生效中 | 最终用户 | 文件搜索准备、进入方式、目录浏览、索引范围、排障 |

### D. 仓库入口

| 文档 | 状态 | 说明 |
|---|---|---|
| [`../README.md`](../README.md) · [`../README.zh-CN.md`](../README.zh-CN.md) | 生效中 | 项目入口（版本号与 `Cargo.toml` 由 `tools/agent-context.mjs` 校验） |
| [`../CONTRIBUTING.md`](../CONTRIBUTING.md) | 生效中 | 环境、测试入口、仓库纪律 |
| [`../CHANGELOG.md`](../CHANGELOG.md) | 生效中 | 版本变更（Keep a Changelog，只追加） |
| [`../AGENTS.md`](../AGENTS.md) | 生效中 | 给编码智能体的根指令（≤ 3 KB，只放自动化抓不到的内容） |
| [`./agent-context/ABLATION-PREREGISTRATION.md`](./agent-context/ABLATION-PREREGISTRATION.md) · [`./agent-context/AUDIT-2026-12-14.md`](./agent-context/AUDIT-2026-12-14.md) | 生效中 | 上下文审计：预注册、评估报告、可复跑 harness |

## 3. 文档格式规约

新增文档时只遵守这四条（其余交给工具）：

1. **元信息块**：H1 后紧跟 `> **状态**：<五取值之一> ｜ **版本**：vX.Y ｜ **最后更新**：YYYY-MM-DD`；状态仅限 `生效中` / `已冻结` / `已落地` / `历史归档` / `规划中`。
2. **事实唯一**：同一事实只在一处详述，别处链接引用。正文里不写会漂移的快照数字。
3. **落地即归档**：状态改为 `已落地/已完成/已实施/已结项` 的文档必须在 `docs/archive/`（`R-ARCH-1` 会拒绝留在 `docs/` 根）。
4. **改动后收口**：`node tools/docscan.mjs` + `node tools/agent-context.mjs check` + `node tools/test-suite.mjs docs --check`。

> 格式规约的历史长文（含行数口径、emoji 白名单等）已随审计归档；可机器判定的部分已变成 `tools/agent-context.mjs` 的规则。

## 4. 归档（`docs/archive/`）

归档 = 记录，不是指令。内容保持撰写时点原样（不重排、不修数），引用它们时以代码与 CHANGELOG 为准。

### 4.1 已落地方案（决策留痕）

- 对照与优化：[`altrun-对照优化方案-2026-11-21.md`](./archive/altrun-对照优化方案-2026-11-21.md) · [`altrun-对照优化实施计划-2026-11-22.md`](./archive/altrun-对照优化实施计划-2026-11-22.md) · [`dd-run-对照ALTRun优化分析-2026-11-22.md`](./archive/dd-run-对照ALTRun优化分析-2026-11-22.md) · [`optimization-plan.md`](./archive/optimization-plan.md) · [`o9-o14-optimization-plan.md`](./archive/o9-o14-optimization-plan.md) · [`dd-run-改进分析.md`](./archive/dd-run-改进分析.md)
- 界面与字体：[`fluent2-ui-audit-2026-12-05.md`](./archive/fluent2-ui-audit-2026-12-05.md) · [`fluent2-ui-remediation-plan.md`](./archive/fluent2-ui-remediation-plan.md) · [`fluent2-a08-a09-accesskit-review.md`](./archive/fluent2-a08-a09-accesskit-review.md) · [`icons-typography-plan.md`](./archive/icons-typography-plan.md) · [`settings-keys-typography-plan.md`](./archive/settings-keys-typography-plan.md) · [`settings-personalization-plan.md`](./archive/settings-personalization-plan.md) · [`ui-walkthrough-2026-12-06.md`](./archive/ui-walkthrough-2026-12-06.md) · [`ui-ux-polish-plan-2026-12-20.md`](./archive/ui-ux-polish-plan-2026-12-20.md)（对标 Wox / Flow Launcher / uTools 的 UI/UX 打磨落地：首屏去重、过渡动效、中文排版、搜索框清除；交互效果预览 `archive/ui-ux-polish-preview-2026-12-20.html`） · [`settings-palette-plan-2026-12-25.md`](./archive/settings-palette-plan-2026-12-25.md)（设置页与启动面板配色优化方案 v3.2：Brand Wash、L0–L3 字阶、彩色徽章、卡头补齐与四页排列优化）
- 文件搜索：[`file-search-local-index-plan-2026-12-03.md`](./archive/file-search-local-index-plan-2026-12-03.md) · [`file-search-local-index-implementation-2026-12-04.md`](./archive/file-search-local-index-implementation-2026-12-04.md) · [`file-search-everything-switch-plan-2026-12-07.md`](./archive/file-search-everything-switch-plan-2026-12-07.md) · [`file-search-index-scope-plan-2026-12-08.md`](./archive/file-search-index-scope-plan-2026-12-08.md) · [`search-file-ctrl-f-icons-plan.md`](./archive/search-file-ctrl-f-icons-plan.md) · [`file-search-icon-crash-2026-12-09.md`](./archive/file-search-icon-crash-2026-12-09.md) · [`search-ranking-plan-2026-12-26.md`](./archive/search-ranking-plan-2026-12-26.md)（搜索排序优化方案：稳定使用身份键、有界频次/近因加成、确定性平局与来源序、文件评分语法剥离与去截断；协议与设置零改动）
- 加固与结构：[`stability-usability-security-plan.md`](./archive/stability-usability-security-plan.md) · [`security-audit-2026-09-23.md`](./archive/security-audit-2026-09-23.md) · [`dd-run-修复实施方案.md`](./archive/dd-run-修复实施方案.md) · [`dd-run-代码严审报告.md`](./archive/dd-run-代码严审报告.md) · [`refactor-layering-plan.md`](./archive/refactor-layering-plan.md) · [`refactor-structure-2026-10-21.md`](./archive/refactor-structure-2026-10-21.md) · [`memory-optimization-plan.md`](./archive/memory-optimization-plan.md) · [`apps-filtering-plan.md`](./archive/apps-filtering-plan.md) · [`code-audit-remediation-plan-2026-12-29.md`](./archive/code-audit-remediation-plan-2026-12-29.md)（2026-12-29 代码审计修复方案 v1.1：in-process 超时映射、embedded/死代码/薄壳 bin 清理、示例扩展快速退出）
- 功能与分发：[`future-features-plan.md`](./archive/future-features-plan.md) · [`hotkey-alt-space-default-2026-11-23.md`](./archive/hotkey-alt-space-default-2026-11-23.md) · [`extension-signing-plan.md`](./archive/extension-signing-plan.md) · [`code-signing-evaluation-2026-11-22.md`](./archive/code-signing-evaluation-2026-11-22.md)
- 排期与台账（自述 0 条开放任务）：[`后续开发路线图-2026-10-27.md`](./archive/后续开发路线图-2026-10-27.md) · [`实施计划-2026-10-28.md`](./archive/实施计划-2026-10-28.md) · [`未完善事项清单-2026-10-25.md`](./archive/未完善事项清单-2026-10-25.md)

### 4.2 时点核查 / 验收报告

[`search-file-p2-acceptance-2026-09-15.md`](./archive/search-file-p2-acceptance-2026-09-15.md) · [`acceptance-leg-runbook-2026-12-09.md`](./archive/acceptance-leg-runbook-2026-12-09.md) · [`user-session-walkthrough-checklist.md`](./archive/user-session-walkthrough-checklist.md) · [`doc-audit-2026-09-29.md`](./archive/doc-audit-2026-09-29.md) · [`doc-audit-2026-09-13.md`](./archive/doc-audit-2026-09-13.md) · [`doc-code-diff-2026-09-13.md`](./archive/doc-code-diff-2026-09-13.md) · [`optimization-plan-review-2026-09-14.md`](./archive/optimization-plan-review-2026-09-14.md) · [`search-file-plan-review.md`](./archive/search-file-plan-review.md) · [`search-file-update.md`](./archive/search-file-update.md) · [`code-structure-review-2026-12-22.md`](./archive/code-structure-review-2026-12-22.md)（代码结构梳理：结构地图 + 问题记录 + 分阶段优化方案） · [`code-audit-2026-12-29.md`](./archive/code-audit-2026-12-29.md)（代码核对与问题记录 v1.1：必要/作用/错漏核对结论与问题清单）

### 4.3 研究底稿

[`ALTRun文件搜索技术报告.md`](./archive/ALTRun文件搜索技术报告.md) · [`cloak-launcher-2026-12-07.md`](./archive/cloak-launcher-2026-12-07.md) · [`search-file-history-2026-12-14.md`](./archive/search-file-history-2026-12-14.md)（文件搜索 §5/§7.1–7.5/§8/§9/§10.3–10.7 的历史计划与实测，从 `search-file.md` 迁出） · [`implementation-history-2026-12-14.md`](./archive/implementation-history-2026-12-14.md)（里程碑/沿革/测试台账，从 `implementation.md` 迁出）

### 4.4 里程碑记录

[`m0-record.md`](./archive/m0-record.md) · [`m0-verification-report.md`](./archive/m0-verification-report.md) · [`m1-record.md`](./archive/m1-record.md) · [`m2-record.md`](./archive/m2-record.md) · [`m2-verification-report.md`](./archive/m2-verification-report.md) · [`m3-record.md`](./archive/m3-record.md) · [`m4-record.md`](./archive/m4-record.md) · [`m9-inprocess-builtins.md`](./archive/m9-inprocess-builtins.md)

> 设计稿与交互演示（HTML）不入索引：`archive/cmdpal-ui-mockups.html` 等，版本以文件自身标题为准。

## 5. 开放项

**0 条执行任务登记**（2026-12-13 清零）。未验证面（平台真机、签名接入、frecency）已结项为"不测/不启用"，结论在归档的清单 §5 与对应报告。

## 6. 文档计数（自动核对）

活跃 Markdown（不含归档）：见 `node tools/agent-context.mjs audit` 的表头；归档体积不作为预算对象。
