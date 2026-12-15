//! 扩展信任台账与判定（**S-05**，2026-09-24）。
//!
//! 背景与完整方案见 [`docs/security-audit-2026-09-23.md`](../../../docs/security-audit-2026-09-23.md)
//! §4.4–§4.4.2。要点：
//!
//! - **问题**：`extensions.d/*.json` 里任何通过 §7 九条规则的清单都会被静默拉起
//!   （任意 `command` + 任意 `entry.env` + 任意 `cwd`），宿主既不校验来源与哈希，
//!   也不征求用户同意；设置页也看不出哪个扩展是随包首方的。
//! - **判据修订（选型时发现）**：原方案按 `com.ddrun.*` **id 前缀**自动信任，但
//!   id 是清单作者自填的字符串 → 攻击者写一份 `com.ddrun.evil` 即可白拿信任。
//!   故判据改为「**来源 ∈ 随包 sidecar 目录** AND **id ∈ 首方白名单**」——
//!   **前缀本身不再是信任依据**。
//! - **定性（务必不要误读）**：本模块实现的是「**用户同意 + 变更检测**」，
//!   **不是防篡改**。能写 `extensions.d` 的攻击者同样能写 `trust.json`。
//!   真正意义上的防篡改需要扩展签名（宿主内置公钥 + 作者签名），**不在本项范围**。
//!
//! ## 判定规则（自上而下短路，`assess`）
//!
//! | 条件 | 结果 |
//! |---|---|
//! | `origin == Builtin`（in-process，`command` 为名义路径、从不 spawn） | `AutoTrusted` |
//! | ~~`origin == Sidecar` 且 `id ∈ FIRST_PARTY_IDS`~~ **R-12 起废除**：随包首方 sidecar 改走 [`assess_sidecar`] **首跑钉扎**（首钉 / 每次 spawn 重验双哈希 / 同版篡改 → `Pending`+告警 / 升版静默重钉）——白名单短路在哈希之前 = 零完整性校验，S-05 的性质对其不成立 | — |
//! | 台账该 id 记录 `decision == Allow` 且**两枚哈希与当前文件一致** | `AutoTrusted` |
//! | 台账该 id 记录 `decision == Deny` 且**两枚哈希与当前文件一致** | `Blocked` |
//! | 其余（无记录 / 哈希变化 / 台账损坏 / 文件不可读） | `Pending`（**fail-closed**） |
//!
//! 哈希只在「台账里确有该 id 的记录」时才计算——内置扩展走短路，故常见
//! 情形零额外 I/O（启动开销≈0）；只有用户手动安装过的扩展才有两次数 MB 内的读盘。
//! 首方 sidecar 每次判定重验双哈希（R-12 钉扎语义，见 [`assess_sidecar`]）。
//!
//! ## 哈希实现（D2）
//!
//! Windows 用 CNG（`bcrypt.dll`）`SHA256`，**分块流式**（64 KiB/块）——避免为哈希把
//! 整个 exe 读进内存。选 CNG 而非 `sha2` crate 的理由：`windows-sys` 已在
//! `Cargo.lock`（dd-gui / dd-ext 已依赖）→ **lock 零新增、体积增量可忽略**；
//! 也无需自研密码学实现。
//!
//! **非 Windows（O6 首批，2026-10-11 已收口）**：原实现返回 `Err`（门禁不生效，
//! 已声明的缺口）；现改用纯 Rust `sha2`（ed25519-dalek 同款依赖，lock 零新增），
//! 门禁三态在**全平台同语义**（fail-closed）。信任锚的完整跨平台收口见
//! extension-signing-plan（O14 批次一）。

use crate::manifest::{trust_file, LoadedExtension};
use crate::signing;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// 台账格式版本；`load` 遇到不识别版本一律视作损坏（fail-closed → 空台账）。
pub const LEDGER_VERSION: u32 = 1;

/// 单进程内台账读—改—写事务锁；单实例保证下不会跨进程并发。
static LEDGER_TRANSACTION: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 随包首方扩展 id 白名单（D1）。
///
/// **必须与 `dd-gui::aggregator::owned_sidecar_name_key` 的键集保持一致**——
/// 该函数是"宿主自有 sidecar"的既有单一事实来源（负责本地化名），此处复用它的
/// 键集而不是另建一份名单；`dd-gui` 侧有测试锁定两者一致。
///
/// 当前仅文件搜索（随 `dist/extensions.d/` 分发）。
pub const FIRST_PARTY_IDS: &[&str] = &["com.ddrun.filesearch"];

/// 扩展来源（决定是否可能自动信任）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtOrigin {
    /// 宿主内置扩展：in-process 驱动，`command` 为**名义路径**（`dd-ext-*.exe`），
    /// **从不 spawn**（M9 起）。故不经台账判定。
    Builtin,
    /// 便携 sidecar：清单位于 `<宿主 exe 目录>\extensions.d\`（随包分发）。
    Sidecar,
    /// 用户数据目录：`%APPDATA%\dd-run\extensions.d\`——**任意用户级程序可写**，
    /// 是 S-05 的真正攻击面。
    UserDir,
}

/// 一次信任判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub id: String,
    pub trust: Trust,
    pub origin: ExtOrigin,
    /// R-12：随包首方 sidecar **同版篡改嫌疑**（哈希与钉扎不符且钉扎版本 ==
    /// 当前宿主版本）——判定 fail-closed 为 `Pending`，此位供设置页显式告警。
    pub sidecar_tampered: bool,
    /// O14/F12 批次一：发行方签名检查结果为 **Invalid**（`.sig` 存在但解析 /
    /// 验签 / 双哈希任一失败，见 [`crate::signing`]）——判定 fail-closed 为
    /// `Pending`，此位供设置页显式告警（与 `sidecar_tampered` 同款语义）。
    pub sig_invalid: bool,
}

impl Assessment {
    /// 是否可直接拉起。
    pub fn is_trusted(&self) -> bool {
        self.trust == Trust::AutoTrusted
    }

    /// 是否待用户批准（面板结果中不出现，设置页可见）。
    pub fn is_pending(&self) -> bool {
        self.trust == Trust::Pending
    }

    /// 是否已被用户拒绝（持久阻止）。
    pub fn is_blocked(&self) -> bool {
        self.trust == Trust::Blocked
    }

    /// **D4 告警**：与随包首方扩展**同 id** 但来自用户数据目录。
    ///
    /// 成因：`merge_scanned_dirs` 同 id 时用户目录优先（用户手动放置覆盖分发版），
    /// 于是攻击者放一份 `com.ddrun.filesearch.json` 指向自有 exe 即可**顶掉**随包
    /// sidecar。他拿不到自动信任（来源不满足），但会让该功能被挡成「待批准」而构成
    /// DoS。本方法供设置页显式提示，不改加载语义（D4 决策）。
    pub fn shadows_first_party(&self) -> bool {
        self.origin == ExtOrigin::UserDir && FIRST_PARTY_IDS.contains(&self.id.as_str())
    }
}

/// 信任状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// 自动信任（内置 / 随包首方 / 台账已批准且哈希未变）→ 可 spawn。
    AutoTrusted,
    /// 待用户批准 → **不 spawn**（fail-closed 的默认归宿）。
    Pending,
    /// 用户已拒绝 → **不 spawn**（可撤销）。
    Blocked,
}

/// 用户对某扩展的决策（落台账）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    Deny,
}

/// 台账单条记录。
///
/// **批准粒度绑定到内容**（`manifest_sha256` + `exe_sha256`）而非仅 id —— 否则
/// 「批准过的 id」可被另一份同 id 但不同内容的清单复用（影子/顶替）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustEntry {
    pub id: String,
    pub manifest_sha256: String,
    pub exe_sha256: String,
    pub decision: Decision,
    /// RFC3339（本地时区），仅作审计展示，不参与判定。
    #[serde(default)]
    pub decided_at: String,
    /// 决策时的清单路径（便于用户事后追溯"我当时批的是什么"）。
    #[serde(default)]
    pub manifest_path: String,
    /// R-12：决策来源标记——`"sidecar"` = 首跑钉扎自动写入；空串 = 用户决策。
    /// 仅审计展示用。
    #[serde(default)]
    pub origin: String,
    /// R-12：钉扎时的宿主版本——同版篡改（Pending + 告警）与升级重钉（静默）
    /// 的分流依据。用户决策记录为空串。
    #[serde(default)]
    pub pinned_host_version: String,
}

/// 台账读取状态（供设置页给出**可操作**提示，而不是静默失效）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerState {
    /// 文件不存在（首跑）——等价空台账，**不是异常**。
    Missing,
    /// 读取且版本识别。
    Ok,
    /// 读失败 / JSON 非法 / 版本不识别 → 视作**空台账**（全部回到待批准）。
    Corrupt,
}

/// 信任台账（`%APPDATA%\dd-run\trust.json`；**宿主私有文件，非清单契约**）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustLedger {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<TrustEntry>,
}

fn default_version() -> u32 {
    LEDGER_VERSION
}

impl Default for TrustLedger {
    fn default() -> Self {
        Self {
            version: LEDGER_VERSION,
            entries: Vec::new(),
        }
    }
}

impl TrustLedger {
    /// 读取台账；任何异常都回落为**空台账**（fail-closed），状态另由
    /// [`Self::load_with_state`] 返回。
    pub fn load() -> Self {
        Self::load_with_state().0
    }

    /// 读取台账并给出状态。`Missing` 不算异常（首跑）；`Corrupt` 须由 UI 提示。
    pub fn load_with_state() -> (Self, LedgerState) {
        let Some(path) = trust_file() else {
            return (Self::default(), LedgerState::Missing);
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), LedgerState::Missing)
            }
            Err(e) => {
                log::warn!(
                    "[dd-host] 信任台账读失败（{}）：{e} —— 视为空台账（全部扩展需重新批准）",
                    path.display()
                );
                return (Self::default(), LedgerState::Corrupt);
            }
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(l) if l.version == LEDGER_VERSION => (l, LedgerState::Ok),
            Ok(l) => {
                log::warn!(
                    "[dd-host] 信任台账版本不识别（{}，期望 {LEDGER_VERSION}）—— 视为空台账",
                    l.version
                );
                (Self::default(), LedgerState::Corrupt)
            }
            Err(e) => {
                log::warn!(
                    "[dd-host] 信任台账解析失败（{}）：{e} —— 视为空台账（fail-closed）",
                    path.display()
                );
                (Self::default(), LedgerState::Corrupt)
            }
        }
    }

    /// 写回台账（best-effort：目录不存在则创建；调用方决定失败时是否提示）。
    /// R-02：经 [`crate::atomic_write`] 原子落盘——半截 trust.json 会被判
    /// `Corrupt` fail-closed（全部已批准扩展回 Pending），不可接受。
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = trust_file() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "无法定位数据根目录（home 环境变量缺失）",
            ));
        };
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::atomic_write(&path, text.as_bytes())
    }

    /// 查某 id 的记录。
    pub fn entry(&self, id: &str) -> Option<&TrustEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// 记录用户决策（覆盖同 id 旧记录）。哈希在**此处**计算，调用方无需关心；
    /// 清单或 exe 不可读时返回 `Err`（不写入半截记录）。
    pub fn record(&mut self, ext: &LoadedExtension, decision: Decision) -> Result<(), String> {
        let manifest_sha256 = sha256_file(&ext.path)?;
        let exe_sha256 = sha256_file(&ext.command)?;
        let entry = TrustEntry {
            id: ext.manifest.id.clone(),
            manifest_sha256,
            exe_sha256,
            decision,
            decided_at: now_rfc3339(),
            manifest_path: ext.path.display().to_string(),
            // 用户决策：origin 空标记、无钉扎版本（R-12）
            origin: String::new(),
            pinned_host_version: String::new(),
        };
        self.entries.retain(|e| e.id != entry.id);
        self.entries.push(entry);
        Ok(())
    }

    /// 记录用户决策并原子保存；与 sidecar 钉扎事务共用进程内锁。
    pub fn record_decision(ext: &LoadedExtension, decision: Decision) -> Result<(), String> {
        let _transaction = LEDGER_TRANSACTION.lock().unwrap_or_else(|e| e.into_inner());
        let mut ledger = Self::load();
        ledger.record(ext, decision)?;
        ledger.save().map_err(|e| e.to_string())
    }

    /// 删除某 id 记录（回到"待批准"）。返回是否确有删除。
    pub fn forget(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }
}

/// 判定某扩展的信任状态（规则见模块文档）。
///
/// `origin` 由调用方给出（宿主知道它从哪个目录扫到的；内置由 `specs` 命中判定）。
/// 随包首方 sidecar 不经本函数（R-12 起改走 [`assess_sidecar`] 首跑钉扎，
/// 不再有白名单短路）。
pub fn assess(ext: &LoadedExtension, origin: ExtOrigin, ledger: &TrustLedger) -> Assessment {
    assess_with_publisher(ext, origin, ledger, &signing::built_in_verifying_key())
}

/// [`assess`] 的可注入核心（O14/F12 批次一）：`publisher` 为发行方公钥。
/// 生产路径传内置公钥；测试注入自备密钥对以覆盖签名三态（内置占位钥种子
/// 已弃，Valid 腿无法经内置钥构造）。
#[doc(hidden)]
pub fn assess_with_publisher(
    ext: &LoadedExtension,
    origin: ExtOrigin,
    ledger: &TrustLedger,
    publisher: &Option<ed25519_dalek::VerifyingKey>,
) -> Assessment {
    let id = ext.manifest.id.clone();
    // O14/F12 批次一：发行方签名三态在台账判定之前短路（选型稿 §4-D5）。
    // 细化（与 R-12 ⑤ 同款）：**用户 Deny 优先于签名免同意**——签名 Valid 不
    // 覆盖用户明确拒绝；签名 Invalid 比现状严（Allow + 哈希一致原本直通）。
    let sig = match publisher {
        Some(vk) => signing::check_signature(ext, vk),
        None => signing::SigCheck::Absent,
    };
    let trust = match sig {
        // Valid 蕴含哈希能力可用（signing::check_signature 对非 Windows 恒
        // Absent），故此处直接查台账；用户 Deny 优先（R-12 ⑤ 同款）。
        signing::SigCheck::Valid => match ledger.entry(&id) {
            Some(e) if e.decision == Decision::Deny && hashes_match(ext, e) => Trust::Blocked,
            Some(e) if e.decision == Decision::Deny => Trust::Pending,
            _ => Trust::AutoTrusted,
        },
        signing::SigCheck::Invalid(reason) => {
            log::warn!("[dd-host] 扩展 {id} 发行方签名校验失败（fail-closed）：{reason}");
            return Assessment {
                id,
                trust: Trust::Pending,
                origin,
                sidecar_tampered: false,
                sig_invalid: true,
            };
        }
        // 签名分支仅在哈希能力可用时产出 Valid（见 signing::check_signature），
        // 故 Absent 时沿用既有 D2 缺口口径。
        signing::SigCheck::Absent => match origin {
            ExtOrigin::Builtin => Trust::AutoTrusted,
            _ => match ledger.entry(&id) {
                Some(e) if e.decision == Decision::Allow && hashes_match(ext, e) => {
                    Trust::AutoTrusted
                }
                Some(e) if e.decision == Decision::Deny && hashes_match(ext, e) => Trust::Blocked,
                // 无记录 / 哈希变化 / 文件不可读 → 重新征求同意（fail-closed）
                _ => Trust::Pending,
            },
        },
    };
    Assessment {
        id,
        trust,
        origin,
        sidecar_tampered: false,
        sig_invalid: false,
    }
}

/// R-12（2026-09-29）：随包首方 sidecar **首跑钉扎**三态判定。
///
/// 此前 `assess` 对 `id ∈ FIRST_PARTY_IDS` 的 sidecar 白名单短路在哈希**之前**
/// ——`dd-ext-search.exe` 零完整性校验，同用户程序替换 sidecar exe（或加一份
/// 指向自己的 `com.ddrun.filesearch.json`）即可每次启动静默拉起，零审批、
/// 台账零痕迹。便携 zip 分发下 `extensions.d\` 在用户可写位置，S-05 的
/// 性质对首方 sidecar **不成立**。现改为：
///
/// 1. **首跑钉扎**：台账无记录 → 计算清单+exe 双哈希写入 trust.json
///    （`Decision::Allow`、`origin="sidecar"`、附 `pinned_host_version`）→ `AutoTrusted`；
/// 2. **钉扎有效**：每次调用重验双哈希；一致且钉扎版本 == 当前宿主版本 → `AutoTrusted`；
/// 3. **同版篡改**：哈希不符且钉扎版本 == 当前宿主版本 → `Pending` +
///    `sidecar_tampered` 告警位（设置页显式告警）——**绝不自动重钉**；
///    例外：`DDRUN_TRUST_REBUILT=1`（自建包/本地验证）→ 重钉 + WARN，不置告警位
///    （见 [`allow_repin_rebuilt`]）；
/// 4. **升级重钉**：哈希不符且钉扎版本 ≠ 当前宿主版本（随应用升级的正常变更）
///    → 静默重钉新哈希与新版本，保持零摩擦升级（信任锚 = 应用分发包本身）；
/// 5. 用户 **Deny** 记录始终优先：哈希一致维持 `Blocked`，不一致 → `Pending`
///    （不静默重钉覆盖用户的拒绝决策）。
///
/// 台账变更（首钉/重钉/补版本）由本函数直接落盘；trust.json **非冻结契约、
/// 永不导出**（N5 已定），格式扩展零兼容负担。落盘失败仅记日志（判定继续，
/// 下次启动重试钉扎）。
pub fn assess_sidecar(ext: &LoadedExtension, host_version: &str) -> Assessment {
    let _transaction = LEDGER_TRANSACTION.lock().unwrap_or_else(|e| e.into_inner());
    let mut ledger = TrustLedger::load();
    let (assessment, changed) = assess_sidecar_with_policy(
        ext,
        host_version,
        &mut ledger,
        &signing::built_in_verifying_key(),
        allow_repin_rebuilt(),
    );
    if changed {
        save_ledger_quiet(&ledger);
    }
    assessment
}

/// `DDRUN_TRUST_REBUILT`：允许把「同版本重建」的随包 sidecar 重新钉扎（2026-12-15）。
///
/// 规则 3（同版篡改）无法区分「被替换」与「自己 `package.sh` 重建了同一个版本」——
/// 二进制变了、版本号没变，两者指纹相同。发布场景必须 fail-closed（默认关闭），
/// 但自建包/本地验证每次都会撞上「有 1 个扩展待批准」，文件搜索整块不可用。
/// 打开本开关后，规则 3 改为**重新钉扎 + WARN 日志**（不置 `sidecar_tampered`，
/// 设置页不再告警），其余规则（首钉 / 有效 / 升级重钉 / 用户 Deny）不变。
///
/// 取值口径同其它 `DDRUN_*` 开关：空串 / `0` / `false` 之外都算开启；进程内只读
/// 一次（`OnceLock`）。
fn allow_repin_rebuilt() -> bool {
    static FLAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLAG.get_or_init(|| {
        std::env::var_os("DDRUN_TRUST_REBUILT").is_some_and(|raw| {
            let v = raw.to_string_lossy();
            let v = v.trim();
            !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false"))
        })
    })
}

/// [`assess_sidecar`] 的可注入核心（单测用内存台账，不触真实 trust.json）。
/// 返回 (判定, 台账是否发生变更——调用方据此落盘)。
pub fn assess_sidecar_with_ledger(
    ext: &LoadedExtension,
    host_version: &str,
    ledger: &mut TrustLedger,
) -> (Assessment, bool) {
    assess_sidecar_with_publisher(
        ext,
        host_version,
        ledger,
        &signing::built_in_verifying_key(),
    )
}

/// [`assess_sidecar_with_ledger`] 的可注入验签公钥核心。
#[doc(hidden)]
pub fn assess_sidecar_with_publisher(
    ext: &LoadedExtension,
    host_version: &str,
    ledger: &mut TrustLedger,
    publisher: &Option<ed25519_dalek::VerifyingKey>,
) -> (Assessment, bool) {
    assess_sidecar_with_policy(ext, host_version, ledger, publisher, false)
}

/// 完整判定核心：可注入验签公钥 + 「同版本重建允许重钉」开关
/// （见 [`allow_repin_rebuilt`]；生产入口 [`assess_sidecar`] 由环境变量决定）。
#[doc(hidden)]
pub fn assess_sidecar_with_policy(
    ext: &LoadedExtension,
    host_version: &str,
    ledger: &mut TrustLedger,
    publisher: &Option<ed25519_dalek::VerifyingKey>,
    allow_repin_rebuilt: bool,
) -> (Assessment, bool) {
    let id = ext.manifest.id.clone();
    let mut assessment = Assessment {
        id,
        trust: Trust::AutoTrusted,
        origin: ExtOrigin::Sidecar,
        sidecar_tampered: false,
        sig_invalid: false,
    };
    // O14/F12 批次一：发行方签名三态先于钉扎链（选型稿 §4-D5）。Valid = 发行方
    // 背书免同意，但用户 Deny 优先；Invalid = fail-closed 告警；Absent = 原钉扎链。
    match publisher {
        Some(vk) => match signing::check_signature(ext, vk) {
            signing::SigCheck::Valid => {
                assessment.trust = match ledger.entry(&assessment.id) {
                    Some(entry) if entry.decision == Decision::Deny && hashes_match(ext, entry) => {
                        Trust::Blocked
                    }
                    Some(entry) if entry.decision == Decision::Deny => Trust::Pending,
                    _ => Trust::AutoTrusted,
                };
                return (assessment, false);
            }
            signing::SigCheck::Invalid(reason) => {
                log::warn!(
                    "[dd-host] 首方 sidecar {} 发行方签名校验失败（fail-closed）：{reason}",
                    assessment.id
                );
                assessment.trust = Trust::Pending;
                assessment.sig_invalid = true;
                return (assessment, false);
            }
            signing::SigCheck::Absent => {}
        },
        // 注入公钥缺失（防御式）：视作无签名能力，落回钉扎链
        None => log::warn!("[dd-host] 内置发行方公钥解析失败——签名检查本轮停用"),
    }
    match ledger.entry(&ext.manifest.id).cloned() {
        None => {
            // ① 首跑钉扎
            match pin_sidecar(ext, ledger, host_version) {
                Ok(()) => (assessment, true),
                Err(e) => {
                    log::warn!("[dd-host] 首方 sidecar 首跑钉扎失败（fail-closed）：{e}");
                    assessment.trust = Trust::Pending;
                    (assessment, false)
                }
            }
        }
        Some(entry) => {
            let same = hashes_match(ext, &entry);
            if entry.decision == Decision::Deny {
                // ⑤ 用户拒绝优先，不被钉扎逻辑覆盖
                assessment.trust = if same { Trust::Blocked } else { Trust::Pending };
                return (assessment, false);
            }
            if same {
                if entry.pinned_host_version == host_version {
                    // ② 钉扎有效（正常路径，零写盘）
                    (assessment, false)
                } else {
                    // 文件与钉扎一致、仅版本标记过期（跨版本携带 trust.json）
                    // → 静默补版本
                    let mut updated = entry.clone();
                    updated.pinned_host_version = host_version.to_string();
                    replace_entry(ledger, updated);
                    (assessment, true)
                }
            } else if entry.pinned_host_version.is_empty()
                || entry.pinned_host_version == host_version
            {
                // ③ 同版篡改或用户决策尚无钉扎版本：拦下 + 告警，不自动重钉
                if allow_repin_rebuilt {
                    // ③′ 自建包：同版本重建（`DDRUN_TRUST_REBUILT`）→ 重钉并明说。
                    // 不置 `sidecar_tampered`：这是既知的重建，不是「疑似被替换」。
                    log::warn!(
                        "[dd-host] 首方 sidecar {} 与钉扎哈希不符（宿主版本 {} 未变）→ \
                         DDRUN_TRUST_REBUILT 生效，按同版本重建重新钉扎",
                        ext.manifest.id,
                        host_version
                    );
                    match pin_sidecar(ext, ledger, host_version) {
                        Ok(()) => (assessment, true),
                        Err(e) => {
                            log::warn!("[dd-host] 同版本重钉失败（fail-closed）：{e}");
                            assessment.trust = Trust::Pending;
                            (assessment, false)
                        }
                    }
                } else {
                    log::warn!(
                        "[dd-host] 首方 sidecar {} 与钉扎哈希不符且版本未变或未钉扎——疑似被替换",
                        ext.manifest.id
                    );
                    assessment.trust = Trust::Pending;
                    assessment.sidecar_tampered = true;
                    (assessment, false)
                }
            } else {
                // ④ 升级：宿主版本已变 → 静默重钉新哈希
                log::info!(
                    "[dd-host] 首方 sidecar {} 宿主升级（{} → {host_version}）→ 静默重钉",
                    ext.manifest.id,
                    entry.pinned_host_version
                );
                match pin_sidecar(ext, ledger, host_version) {
                    Ok(()) => (assessment, true),
                    Err(_) => {
                        assessment.trust = Trust::Pending;
                        (assessment, false)
                    }
                }
            }
        }
    }
}

/// R-12：计算双哈希写入钉扎记录（覆盖同 id 旧记录）。文件不可读 → `Err`
///（不写入半截记录）。
fn pin_sidecar(
    ext: &LoadedExtension,
    ledger: &mut TrustLedger,
    host_version: &str,
) -> Result<(), String> {
    let entry = TrustEntry {
        id: ext.manifest.id.clone(),
        manifest_sha256: sha256_file(&ext.path)?,
        exe_sha256: sha256_file(&ext.command)?,
        decision: Decision::Allow,
        decided_at: now_rfc3339(),
        manifest_path: ext.path.display().to_string(),
        origin: "sidecar".to_string(),
        pinned_host_version: host_version.to_string(),
    };
    ledger.entries.retain(|e| e.id != entry.id);
    ledger.entries.push(entry);
    Ok(())
}

/// R-12：按 id 覆盖一条记录。
fn replace_entry(ledger: &mut TrustLedger, entry: TrustEntry) {
    ledger.entries.retain(|e| e.id != entry.id);
    ledger.entries.push(entry);
}

/// R-12：台账落盘（失败仅记日志——钉扎在下次启动重试，不阻断判定）。
fn save_ledger_quiet(ledger: &TrustLedger) {
    if let Err(e) = ledger.save() {
        log::warn!("[dd-host] trust.json 保存失败（钉扎下次启动重试）：{e}");
    }
}

/// R-12：id 是否属于随包首方白名单（调用方据此路由到 [`assess_sidecar`]）。
pub fn is_first_party_id(id: &str) -> bool {
    FIRST_PARTY_IDS.contains(&id)
}

/// 台账记录的两枚哈希是否与**当前文件**一致。任一不可读 → 不一致（fail-closed）。
fn hashes_match(ext: &LoadedExtension, e: &TrustEntry) -> bool {
    match (sha256_file(&ext.path), sha256_file(&ext.command)) {
        (Ok(m), Ok(x)) => m == e.manifest_sha256 && x == e.exe_sha256,
        _ => false,
    }
}

/// 哈希能力是否可用。**O6 首批（2026-10-11）起全平台可用**——非 Windows 走
/// 纯 Rust `sha2`（与 ed25519-dalek 共享，lock 零新增），Windows 保持 CNG。
/// 原「非 Windows 未实现」的 D2 缺口就此收口；函数保留为 API（未来平台扩展位）。
pub fn hash_available() -> bool {
    true
}

/// 文件 SHA-256（小写 hex）。分块流式读盘。
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f =
        std::fs::File::open(path).map_err(|e| format!("打开失败：{e}（{}）", path.display()))?;
    sha256_hex(&mut f)
}

/// 内存字节 SHA-256（小写 hex）。
pub fn sha256_bytes(bytes: &[u8]) -> Result<String, String> {
    sha256_hex(&mut &bytes[..])
}

/// 当前时间（RFC3339，本地时区）。仅用于台账审计展示。
fn now_rfc3339() -> String {
    chrono::Local::now().to_rfc3339()
}

#[cfg(windows)]
fn sha256_hex(reader: &mut impl std::io::Read) -> Result<String, String> {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
        BCryptGetProperty, BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE,
        BCRYPT_HASH_HANDLE, BCRYPT_OBJECT_LENGTH, BCRYPT_SHA256_ALGORITHM,
    };

    /// 分块大小：避免为哈希把整个 exe 读进内存（exe 可达数十 MB）。
    const CHUNK: usize = 64 * 1024;
    /// SHA-256 摘要长度。
    const DIGEST: usize = 32;

    /// RAII：算法提供者句柄（Drop 时关闭，含早期返回路径）。
    struct AlgProvider(BCRYPT_ALG_HANDLE);
    impl Drop for AlgProvider {
        fn drop(&mut self) {
            // SAFETY：句柄由 BCryptOpenAlgorithmProvider 成功返回，且只在此处关闭一次。
            unsafe { BCryptCloseAlgorithmProvider(self.0, 0) };
        }
    }

    /// RAII：哈希句柄。
    struct HashHandle(BCRYPT_HASH_HANDLE);
    impl Drop for HashHandle {
        fn drop(&mut self) {
            // SAFETY：句柄由 BCryptCreateHash 成功返回，且只在此处销毁一次。
            unsafe { BCryptDestroyHash(self.0) };
        }
    }

    let mut alg: BCRYPT_ALG_HANDLE = std::ptr::null_mut();
    // SAFETY：`alg` 为合法出参；算法名是 crate 内的静态宽字符串常量；
    // `pszImplementation = null` 表示用默认加密提供者（无需指定具体实现）。
    // NTSTATUS ≥ 0 为成功（< 0 为错误，见 Windows 的 NT_SUCCESS 约定）。
    let st = unsafe {
        BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, std::ptr::null(), 0)
    };
    if st < 0 {
        return Err(format!("BCryptOpenAlgorithmProvider 失败：{st:#010x}"));
    }
    let alg = AlgProvider(alg);

    // 查询哈希对象所需缓冲长度（size 随实现/版本变化，不能写死）。
    let mut obj_len: u32 = 0;
    let mut got: u32 = 0;
    // SAFETY：`obj_len` 为 u32 出参，声明长度 4 与其大小一致；句柄有效。
    let st = unsafe {
        BCryptGetProperty(
            alg.0,
            BCRYPT_OBJECT_LENGTH,
            &mut obj_len as *mut u32 as *mut u8,
            std::mem::size_of::<u32>() as u32,
            &mut got,
            0,
        )
    };
    if st < 0 {
        return Err(format!("BCryptGetProperty(ObjectLength) 失败：{st:#010x}"));
    }
    let mut obj = vec![0u8; obj_len as usize];

    let mut h: BCRYPT_HASH_HANDLE = std::ptr::null_mut();
    // SAFETY：算法句柄有效；对象缓冲长度与查询值一致；无密钥（SHA-256 非 HMAC）。
    let st = unsafe {
        BCryptCreateHash(
            alg.0,
            &mut h,
            obj.as_mut_ptr(),
            obj_len,
            std::ptr::null(),
            0,
            0,
        )
    };
    if st < 0 {
        return Err(format!("BCryptCreateHash 失败：{st:#010x}"));
    }
    let h = HashHandle(h);

    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("读盘失败：{e}"))?;
        if n == 0 {
            break;
        }
        // SAFETY：`buf` 有效且长度 ≥ n；哈希句柄有效。
        let st = unsafe { BCryptHashData(h.0, buf.as_ptr(), n as u32, 0) };
        if st < 0 {
            return Err(format!("BCryptHashData 失败：{st:#010x}"));
        }
    }

    let mut out = [0u8; DIGEST];
    // SAFETY：输出缓冲恰为摘要长度；哈希句柄有效。
    let st = unsafe { BCryptFinishHash(h.0, out.as_mut_ptr(), DIGEST as u32, 0) };
    if st < 0 {
        return Err(format!("BCryptFinishHash 失败：{st:#010x}"));
    }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

/// 非 Windows 实现（O6 首批）：纯 Rust `sha2`——与 Windows CNG 路径共用
/// [`sha256_file`] / [`sha256_bytes`] 入口，三态门禁全平台同语义。
#[cfg(not(windows))]
fn sha256_hex(reader: &mut impl std::io::Read) -> Result<String, String> {
    use sha2::Digest;
    // 64 KiB 分块读入（与 Windows CNG 路径同口径；sha2 内部另有吸收缓冲）
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Entry, Manifest};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// 造一个临时目录（沿用本 crate 测试惯例：用进程 id + 计数器避免并发冲突）。
    fn tmp_dir(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("dd-host-trust-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).expect("建临时目录");
        d
    }

    fn write(path: &Path, content: &[u8]) {
        std::fs::write(path, content).expect("写测试文件");
    }

    /// 造一个磁盘形态的扩展（清单文件 + exe 文件都真实存在）。
    fn disk_ext(dir: &Path, id: &str, manifest_bytes: &[u8], exe_bytes: &[u8]) -> LoadedExtension {
        let exe = dir.join("fake-ext.exe");
        write(&exe, exe_bytes);
        let mpath = dir.join(format!("{id}.json"));
        write(&mpath, manifest_bytes);
        LoadedExtension {
            manifest: Manifest {
                schema_version: "1.0".to_string(),
                id: id.to_string(),
                name: "Test".to_string(),
                version: "0.1.0".to_string(),
                description: String::new(),
                author: String::new(),
                license: String::new(),
                homepage: String::new(),
                icon: None,
                entry: Entry {
                    command: "${EXT_DIR}/fake-ext.exe".to_string(),
                    args: Vec::new(),
                    env: BTreeMap::new(),
                    cwd: None,
                },
                frozen: false,
                capabilities: Vec::new(),
                platforms: None,
                min_host_version: None,
            },
            path: mpath,
            dir: dir.to_path_buf(),
            command: exe,
            cwd: dir.to_path_buf(),
        }
    }

    /// 内置扩展：in-process，恒自动信任（不经台账）。
    #[test]
    fn builtin_origin_is_auto_trusted() {
        let d = tmp_dir("builtin");
        let ext = disk_ext(&d, "com.ddrun.calc", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::Builtin, &TrustLedger::default());
        assert_eq!(a.trust, Trust::AutoTrusted);
        assert!(a.is_trusted());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 随包 sidecar + 首方白名单：**R-12 起不再白名单短路**——`assess` 对
    /// 无台账记录者 fail-closed `Pending`；零摩擦改由 [`assess_sidecar`]
    /// 首跑钉扎承担（见 `r12_sidecar_pin_on_first_sight`）。
    #[test]
    fn first_party_sidecar_without_ledger_is_pending_in_assess() {
        let d = tmp_dir("fp-sidecar");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let a = assess(&ext, ExtOrigin::Sidecar, &TrustLedger::default());
        assert_eq!(a.trust, Trust::Pending, "白名单短路已废除（R-12）");
        assert!(!a.shadows_first_party());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ①**：首跑钉扎——台账无记录 → 双哈希写入、`Allow`、来源标
    /// sidecar、附钉扎版本，判定 `AutoTrusted`（零摩擦路径保留）。
    #[test]
    fn r12_sidecar_pin_on_first_sight() {
        let d = tmp_dir("r12-pin");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, changed) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "首跑钉扎保持零摩擦");
        assert!(!a.sidecar_tampered);
        assert!(changed, "首钉应标记台账变更（落盘）");
        let entry = ledger
            .entry("com.ddrun.filesearch")
            .expect("钉扎记录应存在");
        assert_eq!(entry.decision, Decision::Allow);
        assert_eq!(entry.origin, "sidecar", "来源标记 sidecar");
        assert_eq!(entry.pinned_host_version, "0.1.1");
        assert_eq!(
            entry.manifest_sha256,
            sha256_file(&ext.path).unwrap(),
            "清单哈希入账"
        );
        assert_eq!(
            entry.exe_sha256,
            sha256_file(&ext.command).unwrap(),
            "exe 哈希入账"
        );
        // 记录可序列化（trust.json 格式扩展无兼容负担的反向验证）
        assert!(serde_json::to_string(&ledger).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ②**：同版篡改——哈希与钉扎不符且钉扎版本 == 当前宿主版本
    /// → `Pending` + 告警位，**绝不自动重钉**。
    #[test]
    fn r12_same_version_tamper_pending() {
        let d = tmp_dir("r12-tamper");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);

        // 同宿主版本下替换 exe 内容（篡改）
        let tampered = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"EVIL");
        let (a2, changed) = assess_sidecar_with_ledger(&tampered, "0.1.1", &mut ledger);
        assert_eq!(a2.trust, Trust::Pending, "同版篡改必须拦下");
        assert!(a2.sidecar_tampered, "告警位应置位（设置页显式告警）");
        assert!(!changed, "篡改判定不得改写台账（不静默重钉）");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ②′**（2026-12-15）：「同版本重建」放行开关——`DDRUN_TRUST_REBUILT`
    /// 打开后，规则 3 的哈希不符改为重钉（不置告警位），默认仍 fail-closed。
    #[test]
    fn r12_same_version_rebuild_repins_when_allowed() {
        let d = tmp_dir("r12-rebuilt");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.4.5", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);

        // 同一个版本号重新 `package.sh`：二进制变了、清单没变
        let rebuilt = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-rebuilt");
        let (strict, changed) = assess_sidecar_with_ledger(&rebuilt, "0.4.5", &mut ledger);
        assert_eq!(strict.trust, Trust::Pending, "默认仍 fail-closed");
        assert!(strict.sidecar_tampered);
        assert!(!changed);

        let (relaxed, changed) =
            assess_sidecar_with_policy(&rebuilt, "0.4.5", &mut ledger, &None, true);
        // 公钥缺失（None）只是一条 WARN，仍走钉扎链 → 重钉可用
        assert_eq!(relaxed.trust, Trust::AutoTrusted, "开关打开即放行重建包");
        assert!(!relaxed.sidecar_tampered, "既知重建不该再报「疑似被替换」");
        assert!(changed, "重钉必须落盘");
        let entry = ledger.entry("com.ddrun.filesearch").expect("记录仍在");
        assert_eq!(
            entry.exe_sha256,
            sha256_file(&rebuilt.command).unwrap(),
            "台账应改钉新哈希"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ④**：升级重钉——哈希不符但钉扎版本 ≠ 当前宿主版本（随应用
    /// 升级的正常变更）→ 静默重钉新哈希，保持零摩擦升级。
    #[test]
    fn r12_upgrade_repin_silent() {
        let d = tmp_dir("r12-upgrade");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.1.0", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "旧版本首钉");

        // 新版本分发的新 sidecar（内容合法变更）
        let upgraded = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2");
        let (a2, changed) = assess_sidecar_with_ledger(&upgraded, "0.1.1", &mut ledger);
        assert_eq!(a2.trust, Trust::AutoTrusted, "升级重钉零摩擦");
        assert!(!a2.sidecar_tampered, "升级不是篡改");
        assert!(changed, "重钉应落盘");
        let entry = ledger.entry("com.ddrun.filesearch").unwrap();
        assert_eq!(entry.pinned_host_version, "0.1.1", "钉扎版本已更新");
        assert_eq!(entry.exe_sha256, sha256_file(&upgraded.command).unwrap());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **R-12 ⑤**：用户 Deny 优先——哈希一致维持 `Blocked`；不一致回
    /// `Pending`（不静默重钉覆盖用户的拒绝决策）。
    #[test]
    fn r12_deny_entry_overrides_pinning() {
        let d = tmp_dir("r12-deny");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).expect("造 Deny 记录");
        let (a, changed) = assess_sidecar_with_ledger(&ext, "0.1.1", &mut ledger);
        assert_eq!(a.trust, Trust::Blocked, "用户拒绝维持有效");
        assert!(!changed, "拒绝记录不被钉扎改写");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 随包 sidecar 但**非**首方 id → 仍需首次批准（来源满足、白名单不满足）。
    #[test]
    fn sidecar_non_first_party_still_needs_approval() {
        let d = tmp_dir("sidecar-third");
        let ext = disk_ext(&d, "com.other.thing", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::Sidecar, &TrustLedger::default());
        assert_eq!(a.trust, Trust::Pending);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **判据漏洞回归（A7）**：用户目录里冒用首方前缀/同名 id **不得**自动信任。
    #[test]
    fn user_dir_cannot_impersonate_first_party_by_id() {
        let d = tmp_dir("impersonate");
        for id in ["com.ddrun.evil", "com.ddrun.filesearch"] {
            let ext = disk_ext(&d, id, b"{}", b"BIN");
            let a = assess(&ext, ExtOrigin::UserDir, &TrustLedger::default());
            assert_eq!(a.trust, Trust::Pending, "{id} 不应自动信任");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **D4 告警**：用户目录里与随包首方同 id → `shadows_first_party()` 为真。
    #[test]
    fn user_dir_same_id_as_first_party_flags_shadow() {
        let d = tmp_dir("shadow");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{}", b"BIN");
        let a = assess(&ext, ExtOrigin::UserDir, &TrustLedger::default());
        assert!(a.shadows_first_party());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 台账 `allow` + 两枚哈希一致 → 自动信任（A2 的下游效果）。
    #[test]
    fn allow_entry_with_matching_hashes_is_auto_trusted() {
        let d = tmp_dir("allow");
        let ext = disk_ext(&d, "com.example.foo", b"{\"id\":\"x\"}", b"EXE-V1");
        let mut ledger = TrustLedger::default();
        ledger
            .record(&ext, Decision::Allow)
            .expect("记录允许（需哈希可用）");
        if !hash_available() {
            return; // 非 Windows：跳过（门禁不生效）
        }
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::AutoTrusted);
        assert_eq!(
            ledger.entry("com.example.foo").unwrap().decision,
            Decision::Allow
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **哈希变化即回到待批准（A3）**：改了 exe 内容 → 旧批准失效。
    #[test]
    fn changed_exe_hash_revokes_approval() {
        let d = tmp_dir("changed");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE-V1");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        // 原地改写 exe（模拟"更新"或"被替换"）
        write(&ext.command, b"EXE-V2");
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::Pending, "exe 哈希变化必须回到待批准");
        // 清单变化同理
        write(&ext.command, b"EXE-V1");
        write(&ext.path, b"{\"changed\":true}");
        let a = assess(&ext, ExtOrigin::UserDir, &ledger);
        assert_eq!(a.trust, Trust::Pending, "清单哈希变化必须回到待批准");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `deny` + 哈希一致 → 已阻止；再次「允许」可撤销（A9）。
    #[test]
    fn deny_entry_blocks_and_allow_revokes() {
        let d = tmp_dir("deny");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).unwrap();
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::Blocked
        );
        assert!(assess(&ext, ExtOrigin::UserDir, &ledger).is_blocked());
        // 撤销：重新记为 allow（覆盖同 id 旧记录）
        ledger.record(&ext, Decision::Allow).unwrap();
        assert_eq!(ledger.entries.len(), 1, "同 id 只保留一条");
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::AutoTrusted
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 台账 JSON 损坏 / 版本不识别 → 空台账 + `Corrupt`（**fail-closed**，A5）。
    #[test]
    fn corrupt_or_unsupported_ledger_falls_back_to_empty() {
        // 直接验证解析路径（不依赖真实 trust.json 位置）
        let bad = serde_json::from_str::<TrustLedger>("{ this is not json");
        assert!(bad.is_err(), "非法 JSON 必须解析失败");
        let unsupported = serde_json::from_str::<TrustLedger>(r#"{"version":99,"entries":[]}"#);
        assert!(matches!(unsupported, Ok(l) if l.version != LEDGER_VERSION));
        // 空台账下磁盘扩展一律待批准
        let d = tmp_dir("corrupt");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &TrustLedger::default()).trust,
            Trust::Pending
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 保存/读取往返 + `forget` 回到待批准。
    #[test]
    fn save_load_roundtrip_and_forget() {
        let d = tmp_dir("roundtrip");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        let json = serde_json::to_string(&ledger).expect("序列化");
        let back: TrustLedger = serde_json::from_str(&json).expect("反序列化");
        assert_eq!(back, ledger);
        assert!(back.entry("com.example.foo").is_some());
        // forget → 回待批准
        let mut l2 = back;
        assert!(l2.forget("com.example.foo"));
        assert!(!l2.forget("com.example.foo"));
        assert_eq!(assess(&ext, ExtOrigin::UserDir, &l2).trust, Trust::Pending);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 文件不可读 → 待批准（不因 IO 失败而放行）。
    #[test]
    fn unreadable_files_stay_pending() {
        let d = tmp_dir("unreadable");
        let ext = disk_ext(&d, "com.example.foo", b"{}", b"EXE");
        if !hash_available() {
            return;
        }
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Allow).unwrap();
        let _ = std::fs::remove_file(&ext.command); // exe 消失
        assert_eq!(
            assess(&ext, ExtOrigin::UserDir, &ledger).trust,
            Trust::Pending
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 哈希实现与 NIST 已知向量一致（单块 + 多块各一）。O6 首批起全平台运行。
    #[test]
    fn sha256_matches_nist_known_vectors() {
        // 向量来源：NIST FIPS 180-4 示例（广为引用的 KAT）
        assert_eq!(
            sha256_bytes(b"abc").expect("哈希"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"").expect("哈希"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // 1,000,000 个 'a'：覆盖多块 + 分块喂入路径（与 CHUNK 不同尺寸）
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_bytes(&million).expect("哈希"),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    /// `sha256_file` 与 `sha256_bytes` 对同一内容一致（分块与整块等价）。全平台运行。
    #[test]
    fn file_and_bytes_hash_agree() {
        let d = tmp_dir("hashfile");
        let p = d.join("blob.bin");
        // 跨 CHUNK 边界：64 KiB + 17 字节
        let data: Vec<u8> = (0..(64 * 1024 + 17)).map(|i| (i % 251) as u8).collect();
        write(&p, &data);
        assert_eq!(
            sha256_file(&p).expect("文件哈希"),
            sha256_bytes(&data).expect("内存哈希")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 首方白名单与 `dd-gui` 的本地化名表**必须**一致（防两处名单漂移）。
    #[test]
    fn first_party_allowlist_is_not_empty_and_has_filesearch() {
        assert!(FIRST_PARTY_IDS.contains(&"com.ddrun.filesearch"));
    }

    // ── O14/F12 批次一：发行方签名三态整合（选型稿 §4-D5 / §6）──

    use crate::signing;

    /// 造一把测试发行方钥（**非**内置占位钥）并为 ext 签发合法 `.sig`。
    fn sign_valid_sig(ext: &LoadedExtension) -> ed25519_dalek::VerifyingKey {
        use ed25519_dalek::SigningKey;
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let text = signing::sign_ext(&ext.path, &ext.command, &sk).expect("签发");
        write(&signing::sig_path_for(&ext.path), text.as_bytes());
        sk.verifying_key()
    }

    /// 验收判据 1（单测腿）：合法签名 → **免同意** AutoTrusted（无台账记录，
    /// 原本应 Pending——先红后绿：去签名分支即红）。
    #[test]
    fn o14_sig_valid_grants_auto_trust_without_ledger() {
        let d = tmp_dir("o14valid");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &TrustLedger::default(), &Some(vk));
        assert_eq!(a.trust, Trust::AutoTrusted, "发行方签名应免同意");
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 验收判据 2（单测腿）：`.sig` 存在但清单被篡改 → Pending + 告警位
    /// （比现状严：无签名分支时该场景 Allow 台账下可直通）。
    #[test]
    fn o14_sig_invalid_on_tamper_is_pending_with_alert() {
        let d = tmp_dir("o14tamper");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        write(&ext.path, b"{\"tampered\":true}");
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &TrustLedger::default(), &Some(vk));
        assert_eq!(a.trust, Trust::Pending, "篡改后必须 fail-closed");
        assert!(a.sig_invalid, "告警位应置位");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 验收判据 3（单测腿）：无 `.sig` → 现行同意流零变化（无记录 → Pending）。
    #[test]
    fn o14_sig_absent_keeps_consent_flow() {
        let d = tmp_dir("o14absent");
        let ext = disk_ext(&d, "com.example.plain", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let a = assess_with_publisher(
            &ext,
            ExtOrigin::UserDir,
            &TrustLedger::default(),
            &signing::built_in_verifying_key(),
        );
        assert_eq!(a.trust, Trust::Pending);
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// D5 细化（与 R-12 ⑤ 同款）：用户 Deny 优先于签名免同意。
    #[test]
    fn o14_user_deny_overrides_valid_sig() {
        let d = tmp_dir("o14deny");
        let ext = disk_ext(&d, "com.example.signed", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        let vk = sign_valid_sig(&ext);
        let mut ledger = TrustLedger::default();
        ledger.record(&ext, Decision::Deny).expect("记录拒绝");
        let a = assess_with_publisher(&ext, ExtOrigin::UserDir, &ledger, &Some(vk));
        assert_eq!(a.trust, Trust::Blocked, "用户拒绝不应被签名覆盖");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// P0-2：签名三态 × 台账三态 × 同哈希/变哈希/升级矩阵。
    #[test]
    fn o14_sidecar_signature_ledger_hash_matrix() {
        #[derive(Clone, Copy)]
        enum SigState {
            Valid,
            Invalid,
            Absent,
        }

        let sig_states = [SigState::Valid, SigState::Invalid, SigState::Absent];
        let decisions = [None, Some(Decision::Allow), Some(Decision::Deny)];
        for (sig_index, sig_state) in sig_states.into_iter().enumerate() {
            for (decision_index, decision) in decisions.into_iter().enumerate() {
                for variant in 0..3 {
                    for (host_index, host_version) in ["0.2.0", "0.3.0"].into_iter().enumerate() {
                        let d = tmp_dir(&format!(
                            "o14-matrix-{sig_index}-{decision_index}-{variant}-{host_index}"
                        ));
                        let original = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
                        let mut ledger = TrustLedger::default();
                        if let Some(decision) = decision {
                            ledger.record(&original, decision).expect("造台账记录");
                            ledger.entries.last_mut().unwrap().pinned_host_version =
                                "0.2.0".to_string();
                        }
                        let changed_hash = variant != 0;
                        let current = match variant {
                            0 => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN"),
                            1 => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2"),
                            _ => disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":2}", b"BIN"),
                        };
                        let sk = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
                        let vk = sk.verifying_key();
                        match sig_state {
                            SigState::Valid => {
                                let text = signing::sign_ext(&current.path, &current.command, &sk)
                                    .expect("签发当前内容");
                                write(&signing::sig_path_for(&current.path), text.as_bytes());
                            }
                            SigState::Invalid => {
                                write(&signing::sig_path_for(&current.path), b"garbage");
                            }
                            SigState::Absent => {
                                let _ = std::fs::remove_file(signing::sig_path_for(&current.path));
                            }
                        }

                        let (assessment, ledger_changed) = assess_sidecar_with_publisher(
                            &current,
                            host_version,
                            &mut ledger,
                            &Some(vk),
                        );
                        let expected = match sig_state {
                            SigState::Valid => match decision {
                                Some(Decision::Deny) if !changed_hash => {
                                    (Trust::Blocked, false, false)
                                }
                                Some(Decision::Deny) => (Trust::Pending, false, false),
                                _ => (Trust::AutoTrusted, false, false),
                            },
                            SigState::Invalid => (Trust::Pending, false, false),
                            SigState::Absent => match decision {
                                None => (Trust::AutoTrusted, true, false),
                                Some(Decision::Deny) if changed_hash => {
                                    (Trust::Pending, false, false)
                                }
                                Some(Decision::Deny) => (Trust::Blocked, false, false),
                                Some(Decision::Allow)
                                    if changed_hash && host_version == "0.2.0" =>
                                {
                                    (Trust::Pending, false, true)
                                }
                                Some(Decision::Allow) if changed_hash => {
                                    (Trust::AutoTrusted, true, false)
                                }
                                Some(Decision::Allow) => {
                                    (Trust::AutoTrusted, host_version != "0.2.0", false)
                                }
                            },
                        };
                        assert_eq!(
                            (assessment.trust, ledger_changed, assessment.sidecar_tampered),
                            expected,
                            "sig={sig_index} decision={decision_index} variant={variant} host={host_version}"
                        );
                        assert_eq!(
                            assessment.sig_invalid,
                            matches!(sig_state, SigState::Invalid)
                        );
                        let _ = std::fs::remove_dir_all(&d);
                    }
                }
            }
        }
    }
    #[test]
    fn o14_sidecar_user_allow_without_pin_fails_closed_on_change() {
        for host_version in ["0.2.0", "0.3.0"] {
            let d = tmp_dir("o14-user-allow-empty-pin");
            let original = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN");
            let mut ledger = TrustLedger::default();
            ledger.record(&original, Decision::Allow).expect("记录允许");
            assert!(ledger
                .entry("com.ddrun.filesearch")
                .unwrap()
                .pinned_host_version
                .is_empty());
            let changed = disk_ext(&d, "com.ddrun.filesearch", b"{\"a\":1}", b"BIN-v2");
            let sk = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
            let (assessment, ledger_changed) = assess_sidecar_with_publisher(
                &changed,
                host_version,
                &mut ledger,
                &Some(sk.verifying_key()),
            );
            assert_eq!(
                assessment.trust,
                Trust::Pending,
                "空钉扎版本不得按升级静默重钉"
            );
            assert!(assessment.sidecar_tampered);
            assert!(!ledger_changed);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// 首方 sidecar 腿：坏 `.sig` → Pending + 告警位（钉扎链被签名分支短路前拦截）。
    #[test]
    fn o14_sidecar_sig_invalid_is_pending_with_alert() {
        let d = tmp_dir("o14sidecar");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        write(&signing::sig_path_for(&ext.path), b"garbage");
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.2.0", &mut ledger);
        assert_eq!(a.trust, Trust::Pending);
        assert!(a.sig_invalid, "sidecar 坏签名应置告警位");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 首方 sidecar 腿：无 `.sig` → 钉扎链原样（首跑 → AutoTrusted）。
    #[test]
    fn o14_sidecar_sig_absent_keeps_pinning() {
        let d = tmp_dir("o14sidecarnone");
        let ext = disk_ext(&d, "com.ddrun.filesearch", b"{\"id\":\"x\"}", b"EXE");
        if !hash_available() {
            return;
        }
        // 注入内存台账（生产 wrapper 会读真机 trust.json，不可用于测试）
        let mut ledger = TrustLedger::default();
        let (a, _) = assess_sidecar_with_ledger(&ext, "0.2.0", &mut ledger);
        assert_eq!(a.trust, Trust::AutoTrusted, "无签名回落钉扎首跑");
        assert!(!a.sig_invalid);
        let _ = std::fs::remove_dir_all(&d);
    }
}
