# 宿主 exe 代码签名信任链评估（O16）

> **状态**：已结项（2026-12-13：资格核对后决定不提交 SignPath 申请、不接入，宿主 exe 保持未签名；§5 方案与 §5.7 正文保留备查） ｜ **版本**：v1.4 ｜ **最后更新**：2026-12-13
> **关联**：[altrun-对照优化方案-2026-11-21.md](./altrun-对照优化方案-2026-11-21.md)（§5.2 提案） · [altrun-对照优化实施计划-2026-11-22.md](./altrun-对照优化实施计划-2026-11-22.md)（批次 D-4） · [extension-signing-plan.md](./extension-signing-plan.md)（扩展 `.sig` 链路——与本文并行不悖） · [INDEX.md](./INDEX.md)

---

## 1. 结论先行

| 维度 | SignPath.io（OSS 计划） | Azure Trusted Signing |
| --- | --- | --- |
| 成本 | **免费**（SignPath Foundation 签发的开源证书；OSS 计划需申请审核） | 门槛：需 Azure 订单（曾为 $9.99/月 Basic + 证书费；政策随时间变动，**签约前以 Azure 官方页实测为准**） |
| 门槛 | 开源项目申请 + GitHub App 连接 + 组织验证（个人账号可申请 OSS 计划；审核周期数天~数周） | Azure 租户 + Identity Validation（组织/个人法定身份核验，材料较重） |
| 集成面 | SignPath.io：CI 经 `SignPath` CLI / GitHub App——`release.yml` 在 zip 产出处加一步签名（exe 先签再打包，或签 zip 内主 exe）；`tools/package.sh` 本地产出不经签名（仅 CI 发版链签名） | Trusted Signing：`Azure Trusted Signing` GitHub Action 或 `signtool` + ACS 集成；`release.yml` 同点接入；需要 Azure 资源与连接串（secret 管理） |
| SmartScreen 声誉 | Authenticode 签名即消除「未知发布者」警示；SmartScreen 下载声誉仍需安装量积累（两方案同——**声誉属文件/发布者历史，不属证书品牌**） | 同左 |
| 维护面 | 第三方 SaaS（账号 + GitHub App 权限）；OSS 计划年度复核 | Azure 资源生命周期（region 不可迁移、identity 续期） |
| 风险 | OSS 审核不通过（备选：自购 OV 证书 + 硬件令牌/云 HSM，年费数百美元级） | 政策变动（曾对个体开发者收紧）；依赖 Azure 可用性 |

**评估建议（供拍板，不替决策）**：**优先申请 SignPath OSS 计划**（零成本、流程轻、与 GitHub Actions 集成成熟；dd-run 已满足开源前提——MIT + 公开仓库）；Azure Trusted Signing 作为备选（若 OSS 审核被拒或需要更快的企业级通道）。现有信任链（扩展 ed25519 `.sig` + GitHub attestation）**零改动、两者并行**。

## 2. 评估范围与现状（实测取证）

- **现有信任面**（本评估不触碰）：扩展信任 = 清单旁挂 ed25519 `.sig`（发行方公钥 + 内容哈希锚，extension-signing-plan v1.4 已落地发版链）；构建来源 = GitHub attestation（build provenance，release.yml 随 SHA256SUMS 附着）。**均不解决宿主 exe 的 SmartScreen「未知发布者」拦截**——这正是本评估的对象。
- **集成点**（实测）：`release.yml` 构建 → `tools/portable_zip.ps1` 打包 → softprops action 附着资产（约 :165–170）。签名插入点 = **打包前对 `dist/dd-run-<ver>.exe` 签名**（ Authenticode 内嵌于 exe，zip 原样携带；SHA256SUMS 在签名后生成——哈希随产物自动一致，无新链路）。
- **对照基线**：ALTRun（zhugecaomao/ALTRun）经 SignPath Foundation 免费签名（README:221「Code signing policy」节）——同类 OSS 启动器先例成立。

## 3. 两候选集成草案（采纳后展开为实施方案）

### 3.1 SignPath OSS（建议首选）

1. github.com 申请 SignPath OSS 计划（开源项目信息 + GitHub 组织/个人验证）→ 获 SignPath 项目与签名证书（Foundation 签发）。
2. 连接 GitHub App（SignPath App 安装到仓库）+ 仓库 secret 配置 API token。
3. `release.yml` 打包步骤前插入：`SignPath CLI`（或 HTTP API）对 `dist/dd-run-<ver>.exe` 提交签名请求（策略 = 「release 制品」），产物写回同路径。
4. 本地 `tools/package.sh` 产出**不签名**（签名仅发版链——本地构建无证书私钥，与现行「本地构建不签 `.sig`」同口径）。
5. 风险与回退：审核拒绝 → 转 Azure 备选或维持现状（现有信任面不变，非阻塞项）。

### 3.2 Azure Trusted Signing（备选）

1. Azure 订阅创建 Trusted Signing 账户 + Identity Validation（法定身份材料）。
2. `release.yml` 用 `Azure/trusted-signing-action`（或 signtool + ACS 凭证）签名 exe；凭证经 OIDC/secret。
3. 成本与政策以签约时 Azure 官方页实测为准（个体开发者档曾收紧——记风险）。

## 4. 决策清单（维护者拍板项）

- [x] 是否申请 SignPath OSS 计划（建议：是）
- [x] 被拒后的备选顺序（建议：Azure Trusted Signing → 维持现状重评）
- [x] 签名产物口径（建议：仅发版链 exe；zip/其它资产不签）

### 4.1 决策记录（2026-12-09，维护者）

- **采纳 SignPath OSS 计划为首选**，按本文 §2 建议顺序执行：申请 OSS 计划 → 通过后按 §3.1 接入发版链；被拒则转 §3.2 Azure Trusted Signing，再被拒则维持现状、按需重评（「暂不采纳」降为兜底，不再是并列选项）。
- **签名产物口径：仅发版链 `dist/dd-run-<ver>.exe`**；zip 与其它资产不签，本地构建不签（与现行「本地构建不出 `.sig`」同口径）。
- **本次只入档决策，不产生代码/流程改动**：账号申请、证书与私钥保管、`release.yml` 插入点、双钥过渡期、吊销与发布链回滚，均另立任务执行；在签名真正上线前，现有 `.sig` + attestation 链路不变，信任面与分发方式零变化。
- 遗留待明确（接入时逐项定）：校验者信任锚（SignPath 证书链 + 时间戳要求）、私钥零落地路径（签名在 SignPath 侧完成，本机与 CI 均不持有私钥）、吊销/密钥轮换的发布链回滚步骤。
- **接入待办登记（2026-12-12）**：上述 6 项已补登为 [未完善事项清单](./未完善事项清单-2026-10-25.md) **P2-13**（申请、`release.yml` 插入点、私钥零落地、时间戳/信任锚、双钥过渡、吊销/轮换/回滚），不再只记本文正文；**执行方案见 §5**（申请材料、插入点、验签门、双钥过渡、吊销/回滚、验收判据），申请通过即可照单执行。

## 5. P2-13 接入执行方案（前置包，2026-12-12）

> 状态：**方案就绪，等待 SignPath OSS 申请结果**；未通过前零代码、零流程改动。以下 6 小节与清单 P2-13 的 6 个子项一一对应，申请通过即可照单执行。

### 5.1 申请材料（提交时逐项填）

| 项 | 取值 |
| --- | --- |
| 仓库 | `Yang-SH/dd-run`（公开，MIT） |
| 项目类型 | Windows 桌面启动器（Rust/egui），无遥测、无账号体系、无捆绑安装 |
| 发布证据 | tag `v0.4.0`–`v0.4.4` 四次连续 Release，三平台产物 + `SHA256SUMS` + build provenance 全 success（release run `48938819992`） |
| 构建可复现性 | 构建全流程在 GitHub Actions 公开可查；`tools/package.sh` 与 `tools/portable_zip.ps1` 为产物单一来源 |
| 待签产物 | 仅 `dist/dd-run-<ver>.exe`；zip、sidecar 与其它资产不签 |
| GitHub App 范围 | 仅安装到本仓库（least privilege），不授予组织级权限 |

### 5.2 接入步骤（通过后按序执行）

1. **SignPath 侧建配置**：organization / project / signing policy（artifact 类型 = exe），token 走仓库 secret；沿用 `release.yml` 现有「secret 内容 → `RUNNER_TEMP` 临时文件 → 环境变量重指」的 materialize 模式，不新增明文通道。
2. **插入点**：Windows job 的 `bash tools/package.sh` 之后、`pwsh tools/portable_zip.ps1` 之前——**先签 exe 再打包**，zip 原样携带 Authenticode 签名。
3. **失败即失败**：签名步失败则 job 失败，禁止继续产出正式资产；无 tag 的候选构建走同一逻辑，只出候选、不发布。
4. **验签门**：签名后 `Get-AuthenticodeSignature` 断言 `Status=Valid` 且签名主体与 policy 一致，再打包、生成 `SHA256SUMS`、attestation——顺序不变，哈希随产物自动一致。
5. **发布说明**：正式 Release 标注「Windows exe 已 Authenticode 签名（SignPath OSS）」；验签门的任一断言失败不得发布。

### 5.3 私钥零落地与信任锚

- 私钥只在 SignPath 侧：本机与 CI 均不持有，仓库新增 secret 仅 API token 一类。
- 校验者信任锚 = SignPath Foundation 证书链 + RFC3161 时间戳；**时间戳失败视为签名失败**（否则证书过期后签名不可判有效）。
- 现有扩展 ed25519 `.sig`（清单旁挂）与 Authenticode（宿主 exe）职责分离，不构成双钥冲突，互不改动。

### 5.4 双钥过渡

- 宿主签名只对新版本生效，**不追溯重签历史 Release**；旧版本保留原哈希与 attestation 记录。
- 首个签名版本发布后的 2 个版本内，release notes 同时给出「已签名 / 未签名」标记，避免用户与下游包管理器误判。

### 5.5 吊销 / 密钥轮换 / 发布链回滚

| 场景 | 动作 |
| --- | --- |
| 证书吊销 | SignPath 侧撤销后，发布页标注受影响版本与替代版本；因时间戳存在，已分发副本仍可判定签名时刻有效 |
| 密钥或证书轮换 | 更新 signing policy，下一版本起用新证书；旧版本不重签，各版本 `SHA256SUMS` 独立 |
| 发布链回滚 | `release.yml` 增 `SIGNING_ENABLED` 开关；**缺 secret 时 fail-closed**（不静默跳过），回滚 = 关开关只出候选、不公开 |

### 5.6 验收（P2-13 完成判据）

1. 一次正式 Release 的 Windows exe：`Get-AuthenticodeSignature` = Valid，主体与 policy 一致；
2. zip 内 exe 与独立 exe 签名一致；`SHA256SUMS` 与实际产物逐件一致；
3. `gh attestation verify` 通过；
4. 未签名的候选不出现在 Release 资产中；
5. 上述证据（run id、验签输出、产物哈希）入档。

### 5.7 申请提交与正文草稿（2026-12-13）

> **结论：不提交（2026-12-13 维护者拍板）。** 实际打开 `https://signpath.org/apply` 核对必填项后发现 **Reputation 为必填**，要求「提供链接或信息，证明项目被广泛使用或受信任」（示例：媒体报道、博客、包管理器收录、下载量）。本仓实测 **0 star / 0 fork / 0 watcher**、10 个 Release 累计下载约 **89 次**（单版本 1–40 次）、无外部报道与包管理器收录，无真实证据可填；不愿编造，故不提交，P2-13 按「资格不满足」结项（清单 §3.20）。申请正文草稿与登记表保留，供日后出现外部采用证据时直接复用。

**申请正文草稿（英文，逐字段照填；提交前按当期表单措辞微调）**：

```text
Project name: dd-run
Repository: https://github.com/Yang-SH/dd-run
License: MIT (OSI-approved)
Project type: open-source Windows command palette / launcher, built with Rust + egui.
Telemetry: none. No accounts, no bundled installers, no ads, no paid tier.
Artifacts to sign: dist/dd-run-<version>.exe (the application host executable).
Not signed: portable zip container, the Everything search sidecar (dd-ext-search.exe),
and the extension manifest signatures (already covered by an ed25519 scheme).
Build: fully reproducible from public source via GitHub Actions; packaging is produced
only by tools/package.sh and tools/portable_zip.ps1.
Release evidence: v0.4.0-v0.4.4 (four consecutive releases) with three-platform artifacts,
SHA256SUMS and build provenance, e.g. release run 48938819992.
Why signing: Windows SmartScreen currently shows "unknown publisher" for the downloaded exe.
We understand Authenticode removes the unknown-publisher warning, while SmartScreen
reputation still depends on download history/volume.
Signing model: key never leaves SignPath; CI only holds an API token. Timestamping (RFC3161)
is required; a timestamp failure must fail the build.
```

**提交登记（提交后逐行回填，作为 P2-13 的结论证据）**：

| 日期 | 动作 | 结果 / 单号 | 证据 |
| --- | --- | --- | --- |
| 2026-12-13 | 正文草稿与材料表就绪（本节） | 已完成 | 本节 + §5.1 |
| 2026-12-13 | 打开申请页核对必填项与资格 | Reputation 为必填、要求外部采用证据；实测 0 star / 约 89 次下载 / 无收录 | `https://signpath.org/apply`（HubSpot 表单 `bf62807d-bb72-4e45-9bde-1f3a53ba2472`） |
| 2026-12-13 | 维护者决定不提交 | **结项：不接入、维持现状** | 本表 + 清单 §3.20 |
| — | 提交 OSS 计划申请 | 不适用（未提交） | — |
| — | 审批结论入档 | 不适用（无审批） | — |

**被拒时的动作**（按 §4.1 决策顺序，不在本节另立选项；本次为「资格不满足未提交」，不触发该分支）：转 Azure Trusted Signing 评估成本；再拒则维持现状（`.sig` + attestation 不变），并把「宿主 exe 无 Authenticode」作为已知限制写入 README 的下载说明。

## 6. 版本演进

| 版本 | 日期 | 变更 |
|---|---|---|
| v1.0 | 2026-11-22 | 首版：O16 评估记档（方案 §5.2 / 实施计划批次 D-4）——SignPath OSS vs Azure Trusted Signing 对照（成本/门槛/集成点/声誉/维护面/风险）+ 集成草案 + 决策清单；建议 = 优先 SignPath OSS（**不替维护者拍板**）；现有 `.sig`/attestation 链路零改动 |
| v1.1 | 2026-12-09 | §4 三项决策由维护者拍板并入档（§4.1）：首选 SignPath OSS、备选顺序 Azure → 现状重评、产物口径仅发版链 exe；本次不产生代码改动，接入与密钥/吊销/回滚另立任务 |
| v1.2 | 2026-12-12 | 新增 §5 `P2-13 接入执行方案（前置包）`：申请材料表、按 release 链真实顺序的插入点（`package.sh` → 签名 → `portable_zip.ps1` → `SHA256SUMS`/attestation）、私钥零落地与时间戳信任锚、双钥过渡、吊销/轮换/回滚（`SIGNING_ENABLED` fail-closed）与 5 条验收判据；§5 版本演进顺延为 §6。零代码改动 |
| v1.3 | 2026-12-13 | 新增 §5.7「申请提交与正文草稿」：可直接粘贴的英文申请正文（项目/许可证/待签产物边界/构建可复现/发布证据/签名模型）、提交登记表（截止 2026-12-31，逾期按不接入结项）与被拒后的既定动作；零代码、零流程改动 |
| v1.4 | 2026-12-13 | **P2-13 结项**：核对申请页必填项，Reputation 要求外部采用证据而本仓 0 star / 约 89 次下载 / 无报道与收录，维护者决定不提交；§5.7 标注结论、登记表回填三次动作与「不适用」行，正文草稿保留供复用；零代码、零流程改动 |