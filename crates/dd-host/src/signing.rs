//! 发行方扩展签名（**O14/F12 批次一**，2026-10-11；批次二签发工具链见 CLI
//! `--gen-sign-key` / `--sign-ext` / `--verify-ext-sig`）。
//!
//! 完整选型与三态语义见 [`docs/extension-signing-plan.md`](../../../docs/extension-signing-plan.md)
//! §4–§5。要点：
//!
//! - **目标**：闭合 trust 台账「非防篡改」定性与 R-12 升级重钉的静默信任窗口——
//!   信任锚从「应用分发包本身」升级为「发行方私钥」。
//! - **签名对象（D3 捆绑锚）**：`清单字节 SHA256` + `entry.command 目标 exe SHA256`
//!   的域分隔捆绑串（见 [`bundle_message`]）——单签名同时锚定清单与二进制，
//!   exe 单独替换无法通过验签；锚结构与 R-12 双哈希同构，判定链平滑扩展。
//! - **载体（D2-A）**：清单旁挂 `<清单文件名>.sig`（detached，minisign 风格文本），
//!   **清单字节零改动**（schema v1.0 不动）。
//! - **三态降级（D5）**：`Valid` → 免同意 `AutoTrusted`；`Invalid` → fail-closed
//!   `Pending` + 告警位（比现状严）；`Absent` → 落入既有判定（不比现状差）。
//!
//! ## 发布状态（批次一落地；真钥已轮换 2026-10-11）
//!
//! - 验签机器全量就位（解析 / 捆绑 / ed25519 验签 / 三态整合 + 单测）；
//! - [`PUBLISHER_PUBLIC_KEY_HEX`] 已轮换为**发行方真钥公钥**（密钥仪式
//!   2026-10-11：`--gen-sign-key` 离线生成、种子入 Release 工作流 secret
//!   `DDRUN_SIGN_KEY`，CI 经「Materialize signing key」步落地为临时文件供
//!   package.sh 签名钩子消费；种子本体离线保管、永不离机入库）。批次一
//!   占位钥（种子即弃）遗留的 `.sig` 兼容面为零（占位期无任何有效 `.sig`）；
//! - 非 Windows：哈希走纯 Rust `sha2`（O6 首批收口 D2 缺口）——验签三态在
//!   全平台同语义；ed25519 验签本身跨平台。

use crate::manifest::LoadedExtension;
use crate::trust::sha256_file;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use std::path::{Path, PathBuf};

/// 发行方公钥（Ed25519 公钥，32 字节小写 hex）。
///
/// **真钥（2026-10-11 密钥仪式轮换）**：私钥种子仅存于 Release 工作流 secret
/// `DDRUN_SIGN_KEY` 与发行方离线保管，永不入库；轮换 = 更新本常量 + 重签
/// 随包扩展并发版（换钥即换发行方身份，全体用户的信任根）。
pub const PUBLISHER_PUBLIC_KEY_HEX: &str =
    "cd4a4f95c529a4899ff6e078c027d2852ddb55f1eea05dd5fcb168fe41dfbe67";

/// 签名检查三态（O14 选型稿 §4-D5）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigCheck {
    /// `.sig` 存在且验签通过、双哈希一致 → 免同意 `AutoTrusted`。
    Valid,
    /// `.sig` 存在但不可用（解析失败 / 验签失败 / 双哈希不符）→ fail-closed
    /// `Pending` + 告警位。携带机器可读原因（日志用，非契约文案）。
    Invalid(&'static str),
    /// `.sig` 不存在（或非 Windows 哈希设施缺失）→ 落入既有判定，零变化。
    Absent,
}

/// 清单旁挂签名文件路径：同目录、清单文件名追加 `.sig`
/// （`com.ddrun.filesearch.json` → `com.ddrun.filesearch.json.sig`）。
pub fn sig_path_for(manifest_path: &Path) -> PathBuf {
    let mut name = manifest_path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".sig");
    manifest_path.with_file_name(name)
}

/// 捆绑消息（D3）：域分隔串防跨锚重放——哈希只是 hex 文本，无域前缀时
/// 「把 exe 哈希当清单哈希」的错位签名也能过验。
pub fn bundle_message(manifest_sha_hex: &str, exe_sha_hex: &str) -> Vec<u8> {
    format!("dd-run-ext-sig-v1\nmanifest={manifest_sha_hex}\nexe={exe_sha_hex}\n").into_bytes()
}

/// 标准 base64 编码（仅 `.sig` 载荷使用；手写实现避免为 88 字符引入 base64
/// crate，O3 依赖克制口径）。**签发与验签共用本函数对**——格式单一来源。
fn encode_base64(b: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let mut buf = [0u8; 3];
        buf[..chunk.len()].copy_from_slice(chunk);
        out.push(TABLE[(buf[0] >> 2) as usize] as char);
        out.push(TABLE[((buf[0] & 0x03) << 4 | buf[1] >> 4) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((buf[1] & 0x0F) << 2 | buf[2] >> 6) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(buf[2] & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// 解析 `.sig` 文本（选型稿 §5）：
///
/// ```text
/// untrusted comment: dd-run extension signature v1
/// <base64(64 字节 Ed25519 签名)>
/// trusted comment: manifest=<hex64> exe=<hex64>
/// ```
///
/// trusted-comment 中的双哈希与实际计算值**逐字节比对**——即使签名本身可验，
/// 锚不符仍判 `Invalid`（防 trusted-comment 被调包后签名与旧锚组合的重放）。
fn parse_sig(text: &str) -> Result<(Signature, String, String), &'static str> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() != 3 || !lines[0].starts_with("untrusted comment:") {
        return Err("格式不符（应为 3 行：untrusted / 签名 / trusted）");
    }
    let sig_b64 = lines[1].trim();
    if sig_b64.len() != 88 {
        // 64 字节 Ed25519 签名的标准 base64 长度（86 数据字符 + 2 个 `=` 填充）
        return Err("签名字段长度不符（应为 88 字符 base64）");
    }
    let sig_bytes = base64_decode_64(sig_b64).ok_or("签名字段 base64 解码失败")?;
    let sig = Signature::from_slice(&sig_bytes).map_err(|_| "签名长度非法")?;
    let trusted = lines[2]
        .strip_prefix("trusted comment: manifest=")
        .ok_or("trusted comment 缺失或前缀不符")?;
    let (m, x) = trusted
        .split_once(" exe=")
        .ok_or("trusted comment 缺 exe 锚")?;
    if m.len() != 64
        || x.len() != 64
        || !m.bytes().all(|b| b.is_ascii_hexdigit())
        || !x.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("trusted comment 双哈希格式不符");
    }
    Ok((sig, m.to_ascii_lowercase(), x.to_ascii_lowercase()))
}

/// 标准 base64 解码（64 字节定长）。与 [`encode_base64`] 严格互逆。
fn base64_decode_64(s: &str) -> Option<[u8; 64]> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let s = s.trim_end_matches('=');
    if s.len() != 86 {
        return None;
    }
    let mut out = [0u8; 64];
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    let mut oi = 0;
    for ch in s.bytes() {
        let v = TABLE.iter().position(|&t| t == ch)? as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out[oi] = ((buf >> bits) & 0xFF) as u8;
            oi += 1;
        }
    }
    (oi == 64).then_some(out)
}

/// 通用 hex（64 字符）→ Ed25519 公钥。内置钥与 CLI `--verify-ext-sig` 共用。
pub fn verifying_key_from_hex(hex: &str) -> Option<VerifyingKey> {
    if hex.len() != 64 {
        return None;
    }
    let mut key = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let hi = (chunk[0] as char).to_digit(16)? as u8;
        let lo = (chunk[1] as char).to_digit(16)? as u8;
        key[i] = (hi << 4) | lo;
    }
    VerifyingKey::from_bytes(&key).ok()
}

/// 内置公钥解析（防御式：常量损坏 → `None`，调用方视作 `Absent` 并记日志）。
pub fn built_in_verifying_key() -> Option<VerifyingKey> {
    verifying_key_from_hex(PUBLISHER_PUBLIC_KEY_HEX)
}

/// 签发侧（批次二，签发链用）：清单 + exe 双哈希 → 捆绑签名 → `.sig` 文本
/// （与 [`parse_sig`] 严格互逆——签发与验签共用同一格式单一来源）。
/// 非 Windows 返回 Err（哈希设施未实现，与验签侧 `Absent` 口径一致）。
pub fn sign_ext(manifest_path: &Path, exe_path: &Path, sk: &SigningKey) -> Result<String, String> {
    let m_hex = crate::trust::sha256_file(manifest_path)?;
    let x_hex = sha256_file(exe_path)?;
    let sig = sk.sign(&bundle_message(&m_hex, &x_hex));
    Ok(format!(
        "untrusted comment: dd-run extension signature v1\n{}\ntrusted comment: manifest={m_hex} exe={x_hex}\n",
        encode_base64(&sig.to_bytes())
    ))
}

/// 三态签名检查（D5）。`Absent` = 无 `.sig` 或非 Windows（哈希设施缺失）；
/// 其余任何不合法情形一律 `Invalid`（fail-closed），不吞错误。
pub fn check_signature(ext: &LoadedExtension, vk: &VerifyingKey) -> SigCheck {
    check_signature_parts(&ext.path, &ext.command, vk)
}

/// check_signature 的路径核心（CLI --verify-ext-sig 离线校验复用——无需构造
/// 完整 LoadedExtension）。
pub fn check_signature_parts(manifest_path: &Path, exe_path: &Path, vk: &VerifyingKey) -> SigCheck {
    let sig_path = sig_path_for(manifest_path);
    let metadata = match std::fs::symlink_metadata(&sig_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return SigCheck::Absent,
        Ok(metadata) => metadata,
        Err(_) => return SigCheck::Invalid("sig 元数据读取失败"),
    };
    if !metadata.file_type().is_file() {
        return SigCheck::Invalid("sig 不是普通文件");
    }
    let text = match std::fs::read_to_string(&sig_path) {
        Ok(t) => t,
        Err(_) => return SigCheck::Invalid("sig 读取失败"),
    };
    let (sig, m_hex, x_hex) = match parse_sig(&text) {
        Ok(v) => v,
        Err(e) => return SigCheck::Invalid(e),
    };
    // 双哈希：清单读字节（清单小，直接读），exe 流式（可达数十 MB，复用既有设施）。
    let manifest_bytes = match std::fs::read(manifest_path) {
        Ok(b) => b,
        Err(_) => return SigCheck::Invalid("清单读取失败"),
    };
    let m_now = match crate::trust::sha256_bytes(&manifest_bytes) {
        Ok(h) => h,
        Err(_) => return SigCheck::Invalid("清单哈希失败"),
    };
    let x_now = match sha256_file(exe_path) {
        Ok(h) => h,
        Err(_) => return SigCheck::Invalid("exe 哈希失败"),
    };
    if m_now != m_hex || x_now != x_hex {
        return SigCheck::Invalid("双哈希与 trusted comment 不符（清单或 exe 已变更）");
    }
    // verify_strict：额外拒绝弱公钥与非规范 R——发行方单源签发，零兼容负担。
    match vk.verify_strict(&bundle_message(&m_now, &x_now), &sig) {
        Ok(()) => SigCheck::Valid,
        Err(_) => SigCheck::Invalid("ed25519 验签失败"),
    }
}

#[cfg(test)]
mod tests;
