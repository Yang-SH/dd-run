//! 宿主逻辑层。
//!
//! 契约来源：
//! - [`docs/manifest-schema.md`](../../docs/manifest-schema.md)（清单扫描，见 [`manifest`]）
//! - [`docs/protocol.md`](../../docs/protocol.md)（子进程通信，见 [`process`]）
//!
//! S-05 扩展信任分级（宿主私有台账，**非**协议/清单契约）见 [`trust`]。

pub mod builtin;
pub mod cache;
/// C3：三边界错误类型（清单/信任/spawn → `LoadError`）。
pub mod error;
pub mod manifest;
pub mod process;
pub mod signing;
pub mod trust;

/// 生产写入器：整文件写入（`std::fs::write`）。
fn atomic_writer(tmp: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(tmp, bytes)
}

/// 原子写盘（R-02）：同目录写 `.tmp` 临时文件后 `rename` 覆盖目标。
///
/// 写盘中途崩溃/断电只丢 `.tmp`，目标文件要么保持完整旧内容、要么已整体
/// 换成完整新内容，不会出现半截文件（trust.json 半截 → `LedgerState::Corrupt`
/// fail-closed，全部已批准扩展回 Pending）。`std::fs::rename` 在 Windows 走
/// `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`，可直接覆盖既有目标。失败时尽力
/// 删除 `.tmp` 残留。刻意不做 fsync：调用方（UI 线程高频落盘）优先低延迟，
/// 崩溃窗口从「整个写入时长」缩到「一次 rename」。
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_with(path, bytes, atomic_writer)
}

/// [`atomic_write`] 的可注入形态（A4）：`writer` 负责把 `bytes` 落到传入的
/// `.tmp` 路径。测试传恒 `Err` 的桩注入写盘失败——不再依赖 OS 权限语义
/// （root 容器无视 `chmod`、`share_mode(0)` 仅 Windows 可用），注入分支
/// （`share_mode` / `chmod`）已删，root/非 root 行为一致。
pub fn atomic_write_with(
    path: &std::path::Path,
    bytes: &[u8],
    writer: impl Fn(&std::path::Path, &[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp_name = path
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    match writer(&tmp, bytes) {
        Ok(()) => match std::fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(e)
            }
        },
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// 持久化变体（加固①）：`tmp` 落盘后 `sync_all` 再 rename（FlushFileBuffers 语义由
/// [`std::fs::File::sync_all`] 承载）。仅低频且关键的显式保存链使用（设置保存 /
/// 备份导出）；高频路径保持 [`atomic_write`] 快速分层，与之互不冲突。
pub fn atomic_write_durable(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_with(path, bytes, durable_writer)
}

/// 生产 durable 写入器：显式句柄写入 + `sync_all`（确保落盘后再 rename）。
fn durable_writer(tmp: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut f = std::fs::File::create(tmp)?;
    f.write_all(bytes)?;
    f.sync_all()
}

#[cfg(test)]
mod tests;
