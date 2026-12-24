//! dd-ext-apps —— 内置「应用启动」扩展（`com.ddrun.apps`，⚙️ 平台相关）。
//!
//! 功能（M4 A10 核对点：Apps 枚举真实应用）：
//! - 顶层命令 = 枚举的本地应用列表（进程内缓存 + **30 s 窗口门控重枚举**，
//!   N15：新装应用免重启；窗口期满唤起即全量重枚举）；
//! - **Windows**（对齐 PowerToys CmdPal「All Apps」的行为）：
//!   - 主源：`shell:AppsFolder`（`FOLDERID_AppsFolder`）Shell 枚举——拿到的是
//!     **应用本体**（UWP/打包应用 + 桌面应用），显示名与应用图标均由 Shell 解析，
//!     无 PATH exe 噪音、无「快捷方式」字样；
//!   - 兜底：`%APPDATA%` / `%ProgramData%` 的「开始菜单」根递归 `*.lnk` / `*.url`
//!     （含 `Programs` 子树与「固定到开始」的根级项）；`.lnk` 经
//!     `IShellLinkW::GetPath` 解析目标，**仅收录目标为 `.exe` 的项**（过滤
//!     帮助文档/安装器等非应用链接），图标与副标题取目标 exe；`.url` 协议
//!     快捷方式（Steam `steam://rungameid/...` 等）仅收录**已安装**游戏
//!     （据 `steamapps/appmanifest_<appid>.acf` 判定，过滤已购未装项），
//!     图标取自 `.url` 的 `IconFile` .ico（未安装项无 ico，过滤即规避无图标）；
//!   - 图标：`IShellItemImageFactory::GetImage(48, SIIGBF_ICONONLY)`（UWP 与
//!     .lnk 目标应用统一走此链路；.lnk 回退 `SHGetFileInfoW` 32px），alpha 按
//!     per-pixel / AND 掩码正确生成（参考 ueli 的高质量图标显示）；
//! - invoke：AppsFolder 项 → `explorer shell:AppsFolder\<parsing>`；`.lnk` / `.url` →
//!   [`crate::win_launch::shell_open`]（`ShellExecuteW(open)`，**不经 cmd.exe**——
//!   S-01 加固，见 `docs/security-audit-2026-09-23.md` §3.1）→ `Dismiss`。
//!   ⚠️ 启动路径**禁止**改回 `cmd /C start`：那是跨层引号错配型命令注入的入口，
//!   回归护栏见 `crate::win_launch::tests::launch_path_does_not_use_cmd`。
//!
//! `frozen=false`：应用列表随安装/卸载变化，属 fresh——宿主不落 frozen 桩、
//! 每次冷启动 warm 拉取（与 [`docs/m4-record.md`](../../docs/m4-record.md) P4 语义一致）。
//!
//! 平台策略（P4 决策：Windows 优先）：macOS（`/Applications`）与 Linux
//! （`.desktop` + PATH）为**编译恒成立占位**，待对应平台轮实现。
//! 参考实现：[`docs/m4-record.md`](../../docs/m4-record.md) P4 决策。

#[cfg(windows)]
use crate::Effect;
use crate::{i18n::tr, ExtensionSpec};
use dd_protocol::messages::InvokeParams;
use dd_protocol::model::{CommandItem, CommandResult};
#[cfg(windows)]
use dd_protocol::model::{CommandRef, Icon, IconKind};

/// 稳定版「UTF-16 LE 字节 → String」解码。
/// `String::from_utf16le_lossy` 在稳定工具链上仍受 `str_from_utf16_endian`
/// feature gate 限制，这里手写等价实现（LE 字节 → u16 → 稳定的
/// `String::from_utf16_lossy`），避免引入 nightly 依赖。
#[cfg(windows)]
fn from_utf16le_lossy(bytes: &[u8]) -> String {
    let mut v = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        v.push(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
        i += 2;
    }
    String::from_utf16_lossy(&v)
}

/// N2（2026-10-04）：宿主注入的**用户屏蔽名单**（内存通道；websearch 引擎表
/// `set_configured_engines_json` 同款先例——in-process 内置对 `entry.env`
/// 不敏感）。值为逗号分隔的显示名片段；`None` = 未配置/已清空。
static CONFIGURED_BLOCKLIST: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// 宿主聚合线程调用：注入/清除用户屏蔽名单（每次重聚合全量覆写）。
pub fn set_configured_blocklist(text: Option<String>) {
    *CONFIGURED_BLOCKLIST
        .write()
        .unwrap_or_else(|e| e.into_inner()) = text;
}

/// 读取当前注入的屏蔽名单原文（`sys::user_blocklist` 解析消费）。
#[cfg(windows)]
fn configured_blocklist_text() -> Option<String> {
    CONFIGURED_BLOCKLIST
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn spec() -> ExtensionSpec {
    ExtensionSpec {
        id: "com.ddrun.apps",
        display_name: tr("应用", "Apps"),
        description: tr(
            "枚举并启动本地应用（AppsFolder 应用本体 + 开始菜单 .lnk 兜底）",
            "Enumerate and launch local apps (AppsFolder apps + Start menu .lnk fallback)",
        ),
        // 应用列表随安装/卸载变化 → fresh（不落 frozen 桩，见模块文档）
        frozen: false,
        has_fallback: false,
        capabilities: &[],
        log_tag: "dd-ext-apps",
        pages: None, // 应用枚举为顶层命令，无子页（§6.3）
        top_level: sys::top_level_commands,
        fallback: None,
        invoke: sys::handle_invoke,
    }
}

/// N15 应用缓存重枚举窗口；宿主唤起门控与扩展侧共用。
pub const REENUM_MIN_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

/// 宿主每次用户唤起时要求「绕过 30 s 窗口做一次变更检查」的代际计数。
/// 检查仍走 Shell 脏标记 + 开始菜单签名，未变化时复用快照。
#[cfg(windows)]
static APP_REFRESH_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 宿主调用：请求下一次应用枚举绕过 30 s 窗口检查（非 Windows 为 no-op）。
pub fn request_reenumeration() {
    #[cfg(windows)]
    APP_REFRESH_GENERATION.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

/// 平台枚举与启动（按 OS 分实现）。
#[cfg(windows)]
#[path = "windows.rs"]
mod sys;
/// 非 Windows 实现（S3，2026-10-31）：macOS 扫描 `/Applications`（与
/// `~/Applications`，`.app` 包经 `open` 启动）；Linux 解析 `.desktop`
/// （`/usr/share/applications` + `~/.local/share/applications`，`Exec`
/// 去字段码后直连 argv）+ PATH 逐目录扫可执行位。图标统一回落 glyph
/// （跨平台图标抽取不属本腿，记档）；N2 用户屏蔽名单的注入通道
/// （`CONFIGURED_BLOCKLIST`）为 cfg(windows)，unix 暂不接（后续批次）。
/// 枚举结果进程级缓存（OnceLock，同 Windows `APP_CACHE` 口径）。
#[cfg(not(windows))]
#[path = "unix.rs"]
mod sys;

/// 抽取任意 exe 的真实图标并落盘为 PNG（窗口切换器用：窗口行显示所属进程图标）。
///
/// 与「应用」列表共用同一条抽取管线（`SHCreateItemFromParsingName` 48px →
/// `SHGetFileInfoW` 32px 回落 → 掩码 alpha → 零依赖 PNG），但**缓存目录独立**
/// （`window-icons` / 前缀 `win`）：聚合阶段是每扩展一个线程并行拉取，两个模块
/// 若写同一缓存文件，`store_png` 的非原子写会留下截断 PNG（宿主读到即负缓存
/// 整个会话）。独立目录的代价只是同一程序在「应用」「窗口」各存一份（各几 KB）。
///
/// # Safety
///
/// 内部只调 Shell / GDI，句柄在 `file_icon_png_into` 内释放；不接收裸句柄，
/// 故对外是安全函数。调用会做磁盘/注册表查询，属**阻塞**调用。
///
/// 注意文件名里的 `-48` 是**目标档位**，实际像素可能只有 32×32：聚合线程没有
/// STA 初始化时 `SHCreateItemFromParsingName` 会失败并回落到 `SHGetFileInfoW`
/// 32px 老链路（实测首次抽取产物即 32×32）。24 逻辑点图标格足够，宿主按格缩放。
#[cfg(windows)]
pub(crate) fn exe_icon_png(path: &std::path::Path) -> Option<std::path::PathBuf> {
    const WINDOW_ICON_CACHE_SUB: &str = "window-icons";
    const WINDOW_ICON_CACHE_PREFIX: &str = "win";
    unsafe { sys::file_icon_png_into(path, WINDOW_ICON_CACHE_SUB, WINDOW_ICON_CACHE_PREFIX) }
}

/// exe 的本地化显示名（版本资源 `FileDescription`；实测 `SystemSettings.exe`
/// → 「设置」，`ApplicationFrameHost.exe` → 「Application Frame Host」）。
///
/// 窗口切换器用它给 UWP 框架窗口行做副标题——这类窗口的进程名是通用宿主，
/// 显示出来没有信息量。`None` = 无版本资源 / 该项为空，调用方回落文件主干名。
/// 阻塞调用（读磁盘 + 解析版本资源），与图标同上在聚合后台线程执行。
#[cfg(windows)]
pub(crate) fn exe_display_name(path: &std::path::Path) -> Option<String> {
    unsafe { sys::version_file_description(path) }
}

/// 版本资源翻译项选择（纯函数，可单测）：**系统 UI 语言优先**，其次资源里
/// 的第一条；空表 → `None`（调用方据此直接回落）。
///
/// 只有 Windows 分支调用（Unix 上无版本资源可读），故仅 `cfg(windows)`——
/// 加 `cfg(test)` 会让 Unix 测试构建出现 dead_code。
#[cfg(windows)]
fn pick_translation(pairs: &[(u16, u16)], ui_lang: u16) -> Option<(u16, u16)> {
    let want = ui_lang & 0x03ff;
    pairs
        .iter()
        .copied()
        .find(|(lang, _)| lang & 0x03ff == want)
        .or_else(|| pairs.first().copied())
}
