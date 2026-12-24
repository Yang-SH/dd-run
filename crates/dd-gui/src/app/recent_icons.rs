//! N11 补缺：最近文件条目图标解析（Shell 文件类型图标 → PNG 落盘缓存 → 宿主回填）。
//!
//! 背景：`aggregator::recent_file_item` 固定 `icon: None`（零 COM、不解析 lnk 目标），
//! 渲染层对它画 20×20 圆角方框占位——最近文件整组没有真实图标。这里复用文件搜索
//! 既有管线 `dd_ext::shell_icon::file_type_icon_png`（真实 `.lnk` 路径交给
//! `SHGetFileInfoW`，Windows 解析出快捷方式目标类型图标 + 快捷方式箭头），缓存键
//! 沿用 `dd-ext-search` 的 `path:<小写完整路径>` 口径，共享
//! `%APPDATA%\dd-run\cache\file-icons-v2\` 落盘 PNG。
//!
//! 为什么后台：本机实测冷缓存 10 条 Recent 约 730ms（首条含 DLL 冷加载 414ms，
//! 其余 26–60ms/条），同步放在 UI 线程会顶住首屏。故拆成两段：
//! - 命中会话/磁盘缓存 → `icon_for` 同步返回 `IconKind::Path`（热缓存首帧即带图）；
//! - 未命中 → 投递单常驻工作线程，本帧返回 `None`（既有占位），结果经
//!   [`PaletteApp::poll_recent_icons`] 原地回填 Root 列表项。
//!
//! 失败一律零退化：线程创建失败 / 抽取失败 / 非 UTF-8 路径 → 记负缓存（本会话
//! 不再重试）+ 保持占位框，不弹错。测试构建（`cfg(test)`）`new()` 不接真实 Shell、
//! 不读真实 `%APPDATA%` 缓存（避免 CI 非交互会话 `SHGetFileInfoW` 崩溃与开发机
//! 状态漂移）；状态机由注入假抽取器与临时缓存目录的单测覆盖。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

#[cfg(not(test))]
use dd_ext::shell_icon::{cache_dir, file_type_icon_png, FILE_ICON_CACHE_SUB};
use dd_ext::shell_icon::{cached_png, FILE_ICON_CACHE_PREFIX, FILE_ICON_SIZE};
use dd_protocol::model::{Icon, IconKind};
use eframe::egui;

use crate::app::PaletteApp;

/// 最近文件图标抽取函数（`(缓存键, lnk 真实路径) → PNG 路径`；可注入，单测不触
/// 真实 Shell）。生产实现 = `dd_ext::shell_icon::file_type_icon_png`。
type Extractor = Box<dyn Fn(&str, &Path) -> Option<PathBuf> + Send + 'static>;

/// 缓存键：与 `dd-ext-search::icon_cache_key_for` 的 `.lnk` 档逐字一致
/// （`path:<小写完整路径>`），同一捷径在文件搜索里已缓存过时可直接复用。
pub(crate) fn recent_icon_cache_key(path: &str) -> String {
    format!("path:{}", path.to_ascii_lowercase())
}

/// PNG 路径 → 条目图标；非 UTF-8 路径返回 `None`（不做 lossy 改写，避免指向
/// 一个不存在的文件被宿主记入 `icon_failed`）。
fn icon_from_png(png: &Path) -> Option<Icon> {
    let value = png.to_str()?.to_string();
    Some(Icon {
        kind: IconKind::Path,
        value,
    })
}

/// 工作线程请求（UI → 工作线程）。
struct Job {
    key: String,
    path: String,
}

/// 工作线程结果（工作线程 → UI）。
struct Outcome {
    key: String,
    path: String,
    png: Option<PathBuf>,
}

/// 最近文件条目标图解析器（会话缓存 + 在途去重 + 单常驻工作线程）。
pub(crate) struct RecentIconResolver {
    /// 缓存键 → PNG（`Some` = 已有图；`None` = 已知失败，本会话不再重试）。
    cache: HashMap<String, Option<PathBuf>>,
    /// 已投递工作线程、结果未回的缓存键（流式聚合多次 rebuild 不重复派单）。
    inflight: HashSet<String>,
    /// 请求发送端；`None` = 线程创建失败或工作线程已退出（降级占位）。
    tx: Option<Sender<Job>>,
    /// 结果接收端（`poll` 抽干）。
    rx: Receiver<Outcome>,
    /// 磁盘缓存目录（同步窥视已有 PNG；`None` = 跳过磁盘窥视）。
    cache_sub_dir: Option<PathBuf>,
}

impl RecentIconResolver {
    /// 生产构造：单常驻线程消费请求（形态同 `clipboard_worker`），线程创建失败
    /// 仅 `log::error!` 并降级为占位（不阻塞面板）。
    pub(crate) fn new() -> Self {
        #[cfg(not(test))]
        let (cache_sub_dir, extract): (Option<PathBuf>, Extractor) = (
            cache_dir(FILE_ICON_CACHE_SUB),
            Box::new(|key, path| file_type_icon_png(key, path, FILE_ICON_SIZE)),
        );
        // 测试构建不触真实 Shell / 真实 APPDATA（见模块文档）；行为由单测注入。
        #[cfg(test)]
        let (cache_sub_dir, extract): (Option<PathBuf>, Extractor) = (None, Box::new(|_, _| None));
        Self::spawn(cache_sub_dir, extract)
    }

    /// 启动工作线程并装配解析器；线程创建失败 → `tx = None`（`icon_for` 对
    /// 每个键记负缓存后回落占位）。
    fn spawn(cache_sub_dir: Option<PathBuf>, extract: Extractor) -> Self {
        let (tx, out_rx) = crate::app::worker::spawn_named(
            "dd-recent-icon",
            "最近文件图标",
            " —— 最近文件图标回落占位",
            move |job_rx, out_tx| run_worker_loop(job_rx, out_tx, extract),
        );
        Self {
            cache: HashMap::new(),
            inflight: HashSet::new(),
            tx,
            rx: out_rx,
            cache_sub_dir,
        }
    }

    /// 取该最近文件条目的图标；`None` = 暂无可用图标（未命中/抽取中/失败 →
    /// 保持既有占位框）。命中磁盘缓存时同步返回（轻量小文件读），不派单。
    pub(crate) fn icon_for(&mut self, path: &str) -> Option<Icon> {
        let key = recent_icon_cache_key(path);
        if let Some(cached) = self.cache.get(&key) {
            return cached.as_deref().and_then(icon_from_png);
        }
        if let Some(dir) = &self.cache_sub_dir {
            if let Some(png) = cached_png(dir, FILE_ICON_CACHE_PREFIX, &key, FILE_ICON_SIZE) {
                return match icon_from_png(&png) {
                    Some(icon) => {
                        self.cache.insert(key, Some(png));
                        Some(icon)
                    }
                    None => {
                        // 非 UTF-8 路径：视为失败入负缓存，不再派单。
                        self.cache.insert(key, None);
                        None
                    }
                };
            }
        }
        if !self.inflight.contains(&key) {
            let tx = self.tx.clone();
            match tx {
                Some(tx) => match tx.send(Job {
                    key: key.clone(),
                    path: path.to_string(),
                }) {
                    Ok(()) => {
                        self.inflight.insert(key);
                    }
                    Err(_) => {
                        // 工作线程已退出（panic/关闭）：置空发送端 + 负缓存。
                        self.tx = None;
                        self.cache.insert(key, None);
                    }
                },
                None => {
                    self.cache.insert(key, None);
                }
            }
        }
        None
    }

    /// 抽干后台结果：更新会话缓存/在途集，返回成功拿到 PNG 的 `(path, png)`
    /// 供调用方回填 Root 列表（`png` 已是可解码的 UTF-8 路径字符串）。
    pub(crate) fn poll(&mut self) -> Vec<(String, String)> {
        let mut ready = Vec::new();
        while let Ok(out) = self.rx.try_recv() {
            self.inflight.remove(&out.key);
            match out.png {
                Some(png) => match png.to_str() {
                    Some(value) => {
                        ready.push((out.path, value.to_string()));
                        self.cache.insert(out.key, Some(png));
                    }
                    None => {
                        self.cache.insert(out.key, None);
                    }
                },
                None => {
                    self.cache.insert(out.key, None);
                }
            }
        }
        ready
    }

    /// 是否仍有后台抽取在途（调用方据此决定是否预约下一次轮询）。
    pub(crate) fn has_inflight(&self) -> bool {
        !self.inflight.is_empty()
    }
}

/// 工作线程主循环（抽取函数可注入，单测用假提取）：逐条消费请求、抽取、
/// 回传 UI 线程；请求端全部 drop 后自然退出。
fn run_worker_loop(
    rx: Receiver<Job>,
    out_tx: Sender<Outcome>,
    extract: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    crate::app::worker::run_worker_loop(rx, out_tx, move |job| {
        let png = extract(&job.key, Path::new(&job.path));
        Outcome {
            key: job.key,
            path: job.path,
            png,
        }
    });
}

impl PaletteApp {
    /// 消费最近文件图标后台结果并原地回填 Root 列表；仍有在途任务时预约
    /// 30ms 后的下一次 `logic()` 轮询（同 `invoke_rx` / `inline_files` 节流口径），
    /// 任务清空即停止。挂在 `logic()` 的 `poll_aggregate()` 之后——`logic()` 每帧
    /// 先于 `ui()`，最后一条结果回填后当帧即可绘制（隐藏期也照常落地）。
    pub(crate) fn poll_recent_icons(&mut self, ctx: &egui::Context) {
        let ready = self.pool.recent_icons.poll();
        if !ready.is_empty() {
            let root_list = &mut self.view.stack.root_mut().list;
            for (path, png) in &ready {
                root_list.set_recent_icon(path, png);
            }
        }
        if self.pool.recent_icons.has_inflight() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

#[cfg(test)]
mod tests;
