# dd-run 扩展签名立项与选型（O14 / F12）

> **状态**：已落地（P0-2 与 P1-2 已销项；三平台 CI 候选、provenance 与真钥验签通过） ｜ **版本**：v1.13 ｜ **三批次与密钥仪式已实施**——批次一验签分支（`63750f1`）、批次二签发 CLI 与 `package.sh` 钩子、批次三设置页告警 + `manifest-schema` §11 + `audit` S-12；CI 自动签发已实证，**v0.2.1 真实发行包内 `.sig` 经 `--verify-ext-sig` 真公钥校验 exit 0**；2026-11-25 首方 sidecar 用户 Deny 优先已修复并以 54 组合矩阵销项 ｜ **最后更新**：2026-11-29 ｜ **输入**：《O9–O14 优化方向规划》O14 节 · 修复实施方案 **F12 纲要** · `dd-host/src/trust.rs`（S-05 / R-12 / D2 源码级核对）· security-audit §4.4.2「明确不做①」
> **定位**：本文是 **F12 的立项载体**；动机、边界取证、选型决策表与验收框架保留，三批次与 P0-2 Deny 优先级均已收口。
> **立项判据**（沿用 future-features-plan §1 硬判据）：**可行**（零冻结契约改动 / 有既有代码惯例可复用 / 依赖克制 / 可通过单测与真机走查验收）× **无冲突**（不与协议 v1.0 冻结、README 非目标、在途项、已证伪项冲突）。逐项核查见 §2。

---

## 1. 结论总表（30 秒版）

| 项 | 一句话 |
|---|---|
| 目标 | 同时关闭两处已声明边界：① trust 台账「**用户同意 + 变更检测 ≠ 防篡改**」定性（trust.rs 模块文档自记）；② 非 Windows `assess` fail-open（**D2 缺口声明**，原 `trust.rs` 287–291 行的 `assess` 分支——O14 落地后该缺口已收口） |
| 推荐方案 | 宿主**内置发行方 ed25519 公钥** + 清单旁挂 **`.sig` detached 签名**（签名对象 = 清单字节 + 清单/exe 双 SHA256 锚）+ 三态降级（验签通过 → 免同意；失败 → `Pending`+告警；无签名 → 现行同意流） |
| 协议影响 | 清单 schema v1.0 **零字段改动**（`.sig` 在清单之外）；`.sig` 不触碰 NDJSON 方法面与协商——按 protocol.md §13 预期**连 MINOR 递增都不需要**，登记性质为「扫描层分发契约」（manifest-schema.md 新节 + 设计文档 §8.2 注记）；v1.0 冻结不破坏 |
| 依赖增量 | `ed25519-dalek`（纯 Rust，连带 curve25519-dalek / signature trait，约 2–4 crate、零 C 依赖）——D1 选型定案后进 Cargo.lock |
| 改动量 | 大（trust/scan 判定链 + 打包链签名步骤 + 文档），**独立里程碑**；与 O6“二选一”是立项时历史建议，两者现已双双落地 |
| 决策点 | D1 算法 / D2 载体 / D3 签名对象 / D4 信任模型 / D5 降级路径（§4，各含推荐） |

**一句话**：签名用于发行方背书与变更检测，并关闭非 Windows 验签缺口；它不构成完整防篡改边界——删除 `.sig` 会回落 Absent，验签后按路径重开仍有 TOCTOU。本方案刻意做到**清单字节零改动**，契约增量仅为「`.sig` 文件的发现与校验规则」。

---

## 2. 冲突面核查矩阵

| 提案面 | 冻结协议 v1.0 | README 非目标 | 既有在途项 | 已证伪项 | 编号空间 | 结论 |
|---|---|---|---|---|---|---|
| 旁挂 `.sig` + 宿主校验 | 清单 schema/字节不动；`.sig` 发现规则走 v1.1 候选登记 | 不改（是「签名信任」不是「扩展商店」，无分发/搜索/评分面） | **承接 F12**（修复实施方案预留「单独立项」）；与 **R-12 钉扎**衔接而非替代（§4-D5） | 无冲突 | O14（规划文档）+ F12（修复方案）双编号衔接；security-audit 附录 **S-xx 续位**入账 | ✅ |
| 内置公钥 | 不涉及 | 不改 | 复用 `include_str!`/编译期常量惯例（首次引入，无先例冲突） | 无冲突 | 同上 | ✅ |
| 第三方作者签名 | 不涉及 | **不做**（需公钥分发渠道 = 商店雏形） | — | — | — | ❌ 本期不做（§7） |

---

## 3. 现状边界（源码级取证，2026-10-11 核对）

1. **非防篡改定性**：`trust.rs` 模块文档自记——「本模块实现的是『用户同意 + 变更检测』，**不是防篡改**。能写 `extensions.d` 的攻击者同样能写 `trust.json`。真正意义上的防篡改需要扩展签名（宿主内置公钥 + 作者签名）」。security-audit §4.4.2「明确不做①」同口径。
2. **非 Windows fail-open**：`trust.rs` `assess` 首行 `if !hash_available() { Trust::AutoTrusted }`（注释「D2 缺口声明：非 Windows 不做门禁」）——无哈希能力平台全部自动信任。签名验签若为**纯 Rust 跨平台实现**（D1-A），此缺口顺带收口；若选 Windows CNG（D1-B）则依旧保留。
3. **R-12 静默重钉窗口**：首方 sidecar 首跑钉扎后，**升级**（宿主版本变化）时静默重钉。签名存在且验签通过时，发行方私钥锚可关闭该窗口；删除 `.sig` 会回落 Absent，仍保留升级重钉风险。
4. **既有可复用惯例**：CNG 流式哈希（64 KiB/块，`sha256_file`/`sha256_bytes`）已是 trust.rs 既有设施；`assess` 短路判定表结构可直接扩展一行「签名分支」；`LoadedExtension` 已携带清单路径（`path`）与解析后 exe 路径（`command`），验签输入可由磁盘直接重读，CNG 流式哈希设施现成。

---

## 4. 选型决策表（D1–D5，各含推荐；评审可改判）

### D1 — 签名算法与实现

| 选项 | 说明 | 依赖 | 跨平台 | 评析 |
|---|---|---|---|---|
| **A. ed25519-dalek（推荐）** | 纯 Rust Ed25519 | 约 2–4 crate（curve25519-dalek / signature），零 C | ✅ 验签全平台可用 | 同时消解 D2 非 Windows 缺口；Windows CNG 不支持 Ed25519，故 CNG 复用先例在此不成立 |
| B. CNG ECDSA P-256 | 沿用 trust.rs 的 BCrypt 惯例 | 零新增（windows-sys 已在 lock） | ❌ 非 Windows 仍 fail-open | lock 零增量最优，但把 D2 缺口原样带进签名体系，与「关闭 fail-open」目标自相矛盾 |
| C. minisign/signify 外部工具链 | 签发用官方工具，运行时仍需自实现验签 | 同 A | ✅ | 签发端省事但运行时依赖量相同，且引入第二套格式规范；不推荐 |

**推荐 A**。代价是 Cargo.lock 首次引入密码学 crate（约 +1 MiB 编译产物，发行包体积影响需实测记录——O5-a 后体积纪律在案）。

> 事实核查（2026-10-11）：**Windows CNG 无 Ed25519 原生支持**——BCrypt 算法清单无 EdDSA 标识，`BCRYPT_ECDSA_ALGORITHM` 仅覆盖 NIST 曲线（P-256/384/521），Microsoft Q&A 明确「Ed25519/curve25519 接口不在 CNG 中」；2025 年 CNG 的 PQC 增补（ML-DSA/ML-KEM/SLH-DSA）亦不含 Ed25519。故「沿用 CNG 惯例做签名」必然退到 ECDSA P-256 并保留非 Windows 缺口，D1-B 的评析据此成立。

### D2 — 签名载体

| 选项 | 说明 | 评析 |
|---|---|---|
| **A. 旁挂 `<清单文件名>.sig`（推荐）** | 清单字节零改动；宿主扫描时同目录探测同名 `.sig` | schema v1.0 完全不动；F12 纲要既定方向（minisign 风格 detached）；代价 = `.sig` 的命名/位置/缺失语义需成文（§5） |
| B. 清单内嵌 `signature` 字段 | 签名自包含 | schema bump 至 1.1 + 全量内置/示例清单改写 + 解析迁移；`frozen` 字段先例表明内嵌字段可行，但迁移成本高于 A 且无对应收益 |

### D3 — 签名对象（关键设计）

**签名 = `清单字节 SHA256` + `entry.command 目标 exe SHA256` 的捆绑**（写进 `.sig` 的 trusted-comment 区，minisign 惯例），私钥对「捆绑串」签名。理由：

- 只签清单字节不够——exe 可单独替换；
- 捆绑双锚与 R-12 既有「清单+exe 双哈希」锚点**同构**，trust.rs 判定链可平滑扩展；
- exe 在打包后不可变（清单位于 `extensions.d/`，相对路径解析既有 §7 规则 8）——捆绑在签发时刻闭包。

### D4 — 信任模型与密钥保管

- **发行方公钥编译期内置**（`include_str!` 于 dd-host，随宿主分发——宿主本身即信任根，与「护栏非沙箱」定位一致）；
- 私钥：Release 工作流 GitHub Actions secret 签发 + 本地 `package.sh` 经环境变量兜底（真机验证路径）；**私钥泄露处置（轮换）另记运维文档，不在本期**；
- **第三方作者公钥导入：本期不做**（§7）——签名体系本期只覆盖首方分发物。

### D5 — 判定链整合与降级路径（三态）

`.sig` 存在性三态，插入 `assess` 判定表**最前**（短路）：

| 状态 | 判定 | 与现状对比 |
|---|---|---|
| `.sig` 存在且验签通过、双哈希一致 | 默认 `AutoTrusted`（**免同意**）；用户 Deny 同哈希 `Blocked`、变哈希 `Pending` | 发行方背书免同意，但不覆盖用户明确拒绝；Deny 优先已于 P0-2 修复 |
| `.sig` 存在但验签失败 / 双哈希不符 | `Pending` + 设置页告警（复用 `sidecar_tampered` 告警位先例） | **比现状严**（fail-closed）：现状篡改仅同版才有告警 |
| `.sig` 不存在 | 走现行 `assess` 全表（用户同意流），**零变化** | 不比现状差（O14 规划既定降级路径） |

P0-2 补齐后，首方 sidecar 的 Valid 分支先查台账再免同意；Invalid 仍 fail-closed 为 `Pending`，Absent 仍走原钉扎链。

---

## 5. 分发格式（草案，实现批次定稿）

```
dist/
  dd-run-<ver>.exe                 ← 公钥编译期内置
  extensions.d/
    com.ddrun.filesearch.json      ← 清单（字节不变，schema 1.0）
    com.ddrun.filesearch.json.sig  ← 新增：detached 签名（文本格式）
    dd-ext-search.exe              ← sidecar（被 D3 捆绑锚覆盖）
```

`.sig` 文本格式（minisign 风格草案）：算法标识行 + untrusted comment + base64 签名 + trusted-comment（内嵌双 SHA256 十六进制锚）。签名动作挂 `tools/package.sh` 尾部（本地 `DDRUN_SIGN_KEY` 环境变量）与 release.yml（Actions secret），双路径同一实现（脚本化，不引外部二进制）。

> **安装目录增量更新的口径（2026-12-07 实例）**：手工替换 `extensions.d/` 下的清单或 exe 时**必须**同时处理同名 `.sig`。签名锚的是签发当时的一对哈希，文件变了签名没变 → `SigCheck::Invalid` **fail-closed** 判 `Pending`，日志 `双哈希与 trusted comment 不符（清单或 exe 已变更）`，设置页 `set.ext.sig_warn` 同时亮起，`com.ddrun.filesearch` 不再拉起。两条正确路径：① 用 CI 签名产物整体覆盖（含 `.sig`）；② 若本机无发行方私钥（本地重编的常态），删掉 `.sig` 即可回落到 R-12 首跑钉扎——判定链此时等价于「从未签过」，宿主会自动钉住当次双哈希与版本。`tools/package.sh` 每次 `rm -rf dist` 后重建，不会产生此问题；踩坑都出在绕过打包脚本、直接拷文件进安装目录的场景（本次即 `.sig` 停在 2026-10-11、exe/清单停在 2026-12-06）。

---

## 6. 验收判据（框架级；实施批次细化为单测 + 真机走查双口径）

1. 合法签名的首方扩展（filesearch sidecar）**免确认拉起**（此前 R-12 首跑需待批准）；
2. 清单或 exe **篡改任一字节** → `Pending` + 设置页告警，面板不拉起（先红后绿可复现）；
3. 删除 `.sig` → 现行同意流逐条回归（S-05 既有 12 条验收判据零变化）；
4. Valid 签名在无用户 Deny 时免同意；若台账损坏/删除，原 Deny 会丢失并回到免同意，因此不能宣称“不改变判定结果”；
5. 非 Windows：验签路径编译并单测通过（D2 缺口收口项）；真机腿随 O6；
6. 升级重钉窗口闭合：带旧 `.sig` 的新版 sidecar 被拒（签名与内置公钥/捆绑锚不符）；
7. 用户 Deny 优先：Valid 签名下同哈希 `Blocked`、变哈希 `Pending`，且不静默重钉覆盖拒绝；
8. 验签后执行绑定同一文件对象尚未实现，路径重开 TOCTOU 作为残余风险单列；P1-2 已把公开发布收敛到最终 draft/publish job，私钥仅 Windows/publish；run `45788821936` 的 `59c5b83` 三平台候选全 success，四项 attestation、三件哈希、Windows `.sig` 真钥验签、zip 白名单、conformance 与 GUI 冒烟通过，publish job skipped 且未公开 Release。

## 7. 明确不做（防错漏 / 防冲突）

- **第三方作者签名生态 / 扩展商店 / 公钥分发渠道**：README 非目标，本期签名体系仅覆盖首方分发物；
- **证书链 / PKI / 吊销列表（CRL）**：单发行方模型下无意义；吊销由 trust.json `Deny`（既有）承担；
- **私钥轮换与保管的完整运维方案**：另记运维文档，本期仅约定 secret 通道；
- **非 Windows 打包链签名**：验签跨平台可用（D1-A），签发仍仅 Windows/CI；
- **协议方法面改动**：`.sig` 全程不触碰 NDJSON 方法面与 `initialize` 协商。

## 8. 批次一落地记录（2026-10-11，`63750f1`）

- **依赖实测**：`ed25519-dalek 2.2`（default-features=false，仅 std/fast）——Cargo.lock 实测 +23 条目，其中实际进入依赖图 **15 包**（`sha2` 为 Ed25519 算法内必需不可裁剪；pkcs8/rand_core/getrandom/der/spki/const-oid/base64ct/wasi 共 8 条为 resolver 保留孤儿，不在 `cargo tree` 图内）；核对批次追加减硬化：验签用 `verify_strict`（额外拒绝弱公钥与非规范 R，发行方单源签发零兼容负担）发行包体积实测**已随批次二完成**（2026-10-11，worktree 隔离构建）：pre-O14 基线（`64871c9`）宿主单件 **8,678,400 B** vs 当前（含签名）**8,778,752 B** → 区间 **+100,352 B ≈ +1.16%**（核对修正：实测区间 `64871c9..2884765` 经 git log 验证**只含 O14 改动**——批次一验签 + 批次二签发侧 + 批次三告警，O9/F4/O11/O12 均在基线之前，故 +100 KB 可完整归因于扩展签名本身）；sidecar 两轮构建恒 **832,512 B**（对照组：dd-ext 不含签名代码 ✓）；分发冒烟 conformance ✓ / GUI 6s 存活（冷启动 985 ms、6 内置 warm）；
- **新增 `dd-host::signing`**：`.sig` 文本格式定稿（untrusted 行 + 88 字符 base64 签名 + trusted 行内嵌双 SHA256 hex 锚；手写 base64 编解码，防为 88 字符引入 base64 crate）；捆绑消息带域分隔前缀 `dd-run-ext-sig-v1`（防哈希错位重放）；
- **三态整合**：签名分支先于台账/钉扎链短路；`Assessment` 新增 `sig_invalid` 告警位（设置页展示随批次三接线）；**D5 用户 Deny 优先于签名免同意**——普通扩展与首方 sidecar 两路径均已实现，P0-2 于 2026-11-25 以 54 组合矩阵销项；
- **占位公钥**：`PUBLISHER_PUBLIC_KEY_HEX` 由 openssl 现场生成、种子即弃——当前任何 `.sig` 均判 Invalid（预期 fail-closed 姿态），批次二轮换真钥；
- **非 Windows 口径修正**：ed25519 验签已跨平台就绪，但捆绑锚的 SHA-256 仍 Windows-only（trust.rs 既有缺口）→ `check_signature` 在非 Windows 恒 `Absent`、现行 fail-open 不变。**D1-A 对 D2 的收口状态更新（2026-10-11 O6 首批）**：非 Windows 哈希已改走纯 Rust `sha2`（依赖图内，lock 零新增），D2 缺口正式收口、验签三态全平台同语义；
- **测试**：新增 12 条（signing 单测 6 + trust 三态整合 6），先红后绿实证（恒 Absent 桩下 3 条签名依赖腿 FAILED → 恢复 623/0）；批次一覆盖验收框架 §6 之 1/2/3/4/6 的单测腿（判 5 非 Windows 腿与端到端内置钥腿随批次二/三）；
- **批次二进度（2026-10-11 更新）**：签发工具链已全部就绪——`dd-run-cli --gen-sign-key`（种子写文件 + 公钥打印）/ `--sign-ext` / `--verify-ext-sig`（离线校验，密钥仪式预演）；`package.sh` §6.5 签名钩子（`DDRUN_SIGN_KEY` 未设置自动跳过，构建照常）；release.yml job env 注入 `secrets.DDRUN_SIGN_KEY`。sign_ext ↔ parse_sig 互逆单测 + E2E 实测（gen→sign→verify 通过 / 篡改拒绝 / 换钥拒绝）全过。**密钥仪式执行记录（2026-10-11，①②③全部完成）**：① 发行方真钥离线生成（种子离线保管，未入库/未入日志）；② 种子入仓库 secret `DDRUN_SIGN_KEY`；③ `PUBLISHER_PUBLIC_KEY_HEX` 轮换真公钥 `cd4a4f95…be67`（signing.rs 常量与注释同步，625 tests / clippy `-D warnings` / fmt 全绿；`--verify-ext-sig` 实测新公钥解析正常、缺 `.sig` 报 Absent）。**随仪式修正两处**：release.yml 补「Materialize signing key」步（secret 内容 → RUNNER_TEMP 临时文件，修「按原配置 CI 静默跳签」缺口）；package.sh dev 工具拷贝改先构建（原直接拷 target 残留，dist/dev 曾是批次二前旧版、缺签名子命令）。**余端到端发版腿**：推 tag / dispatch 验证 CI 自动签发 + 真包 `--verify-ext-sig` + 发行包体积实测；**批次三**：manifest-schema.md「分发签名」节 + protocol.md 登记 + 设计文档 §8.2 注记 + security-audit S-xx 续位 + 设置页 `sig_invalid` 告警展示。**批次三实施修正（同日）**：`.sig` 经核实不触碰任何协议承载物——protocol.md 与设计文档 §8.2 均**零改动**（登记面收敛为 manifest-schema.md §11「分发签名」+ 审计 v1.9 S-12 入账）；设置页告警行已沿 R-12 `set.ext.tamper_warn` 先例落地（i18n 键 `set.ext.sig_warn`）。

## 9. 与既有文档关系 + 实施批次建议

- 本文 = **F12 的立项载体**（《O9–O14 规划》§7 衔接）；立项通过后修复实施方案 F12 节回写落地注记，security-audit 附录以 **S-xx 续位**将「扩展签名」编号入账（沿用 S-01–S-11 后续位）；
- 协议侧：manifest-schema.md 新增「分发签名」节（`.sig` 发现/校验/缺失语义）+ protocol.md **v1.1 候选流程**登记（清单字节零改动的说明随附）；cmdpal-platform-agnostic-design.md §8.2 协议注释同步；
- 建议批次：**批次一** trust.rs 签名分支 + ed25519-dalek 接入 + 单测（判定表三态先红后绿）；**批次二** package.sh / release.yml 签发链 + `.sig` 分发；**批次三** manifest-schema/protocol/design 文档 + security-audit 附录 + CHANGELOG。批次一/二可独立交付；
- 里程碑定位：与 **O6（跨平台）二选一**是立项时历史建议；两者现均已落地，O6 余真机腿、O14 已收口。

---

*依据：trust.rs / manifest.rs / package.sh 源码核对（HEAD `1f4756d`，2026-10-11）；D1–D5 已按批次实施，当前公钥、签发与验签链已落地。*

---

## 10. 版本演进

| 版本 | 日期 | 变更 |
|---|---|---|
| v1.5 | 2026-11-24 | 状态口径修订：立项稿“不含实现/待评审”改为三批次已收口，公钥与验签链已落地 |
| v1.6 | 2026-11-25 | P0-2 入账：首方 sidecar 的 Valid 签名分支先于用户 Deny；O14 改为“已落地、Deny 优先级待修”，补可注入验签公钥的回归要求 |
| v1.7 | 2026-11-25 | 安全与可实现性复核：三批次改称“已实施”；O6/O14 二选一标为历史建议；正式发布缺签名钥须失败 |
| v1.8 | 2026-11-25 | P0-2 销项：首方 sidecar Valid 分支先查用户 Deny；新增可注入公钥核心与 54 组合矩阵，全仓 788/0/7、Clippy 与双目标 check 通过 |
| v1.9 | 2026-11-25 | 审计口径修正：补空钉扎版本 fail-closed 回归；披露删签名回落、台账丢失 Deny 失效与验签后路径 TOCTOU；发布缺钥加固明确归 P1-2。全仓 790/0/7、Node 4/4 |
| v1.10 | 2026-11-26 | P1-2 发布链加固：正式发布缺钥失败、打包前清场、签发后默认内置公钥验签、SHA256SUMS 与三平台候选 artifact/attestation 落地；本地环境密钥与内置公钥不匹配，正式 CI 签名候选待验证 |
| v1.11 | 2026-11-26 | P1-2 审计修复：构建与公开发布解耦为 draft/publish，逐产物验 attestation；私钥最小作用域、zip 白名单、`.sig` 目录/symlink 归 Invalid、临时密钥清理与边界回归补齐 |
| v1.12 | 2026-11-26 | P1-2 闭环：run `45788821936` 三平台候选全 success，四项 attestation、三件哈希、Windows 真钥验签/conformance/GUI 冒烟通过；未公开 Release |
| v1.13 | 2026-11-29 | 章节引用修正：manifest-schema「分发签名」由重复 §9 调整为 §11，演进规则 §9 与内置注册 §10 保持唯一 |
| v1.14 | 2026-12-07 | 补安装目录增量更新口径：手工换清单/exe 须同步处理 `.sig`（否则 Invalid → Pending、随包扩展不拉起）；本机无发行方私钥时删 `.sig` 回落 R-12 首跑钉扎 |
