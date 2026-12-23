//! O12（2026-10-11）拆分自 `settings.rs`：搜索引擎表（SearchEngine / 预设与
//! 默认引擎）。搬运单位 = 完整定义块，函数体一字不改。
//!
//! 2026-12-08（search settings v1.4）：本文件同时承载本地索引扫描范围
//! `IndexScope` 与自定义索引根校验（`parse_index_roots`）。纯逻辑、无 IO、
//! 不依赖 egui——盘类型与目录存在性由 sidecar 判定，宿主只做语法校验。

/// 搜索引擎配置（2026-09-05 新增设置项：可配置搜索引擎）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SearchEngine {
    /// 展示名（如 `Google`；也用于扩展侧命令 id 的 slug）。
    pub name: String,
    /// 搜索 URL 模板，含 `{q}` 占位符——dd-ext-websearch 将其替换为
    /// RFC 3986 编码后的关键词。
    pub template: String,
}

impl SearchEngine {
    /// 校验并构造：name 非空、template 含 `{q}` 且以 `http(s)://` 开头。
    pub fn new(name: &str, template: &str) -> Option<Self> {
        let name = name.trim();
        let template = template.trim();
        if name.is_empty()
            || !template.contains("{q}")
            || !(template.starts_with("http://") || template.starts_with("https://"))
        {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            template: template.to_string(),
        })
    }
}

/// 常用预设引擎（设置页下拉可添加项；与 `dd-ext-websearch` 内置默认表保持一致——
/// 两侧各自定义，扩展侧为环境变量缺失时的回落值）。
pub fn preset_search_engines() -> Vec<SearchEngine> {
    [
        ("Google", "https://www.google.com/search?q={q}"),
        ("Bing", "https://www.bing.com/search?q={q}"),
        ("Baidu", "https://www.baidu.com/s?wd={q}"),
        ("DuckDuckGo", "https://duckduckgo.com/?q={q}"),
        ("GitHub", "https://github.com/search?q={q}"),
    ]
    .iter()
    .map(|(n, t)| SearchEngine::new(n, t).expect("预设引擎模板合法"))
    .collect()
}

/// 默认启用的引擎（2026-09-12 用户决策：默认**只开 Google**，其余预设仍可在
/// 设置页「搜索」栏手动添加）。与 [`preset_search_engines`]（可添加目录）解耦。
pub fn default_search_engines() -> Vec<SearchEngine> {
    let presets = preset_search_engines();
    vec![presets[0].clone()]
}

/// 本地索引扫描范围（2026-12-08 搜索设置 v1.4）。
///
/// 只决定内置文件索引扫哪里；与 Everything 开关（`DDRUN_DISABLE_EVERYTHING`）
/// 正交——开关决定走不走 Everything，范围只在回落本地索引时生效。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndexScope {
    /// 桌面 / 文档 / 下载（默认；旧配置缺字段的回落值）。
    #[default]
    Default,
    /// `%USERPROFILE%`（含 AppData，构建可能较慢）。
    Home,
    /// `GetLogicalDrives` 枚举到的本地固定盘（不含网络盘 / 可移动盘 / 光驱）。
    AllFixed,
    /// 用户录入的绝对路径（见 [`parse_index_roots`]）。
    Custom,
}

impl IndexScope {
    /// 下拉顺序（也是设置页展示顺序）。
    pub const ALL: [Self; 4] = [Self::Default, Self::Home, Self::AllFixed, Self::Custom];

    /// 持久化 / 注入 sidecar 的字符串值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Home => "home",
            Self::AllFixed => "all_fixed",
            Self::Custom => "custom",
        }
    }

    /// 解析持久化值：trim + 大小写不敏感；未知值 → `None`（调用方回落默认）。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "home" => Some(Self::Home),
            "all_fixed" => Some(Self::AllFixed),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// 设置页文案键。
    pub fn name_key(self) -> &'static str {
        match self {
            Self::Default => "set.search.index.scope.default",
            Self::Home => "set.search.index.scope.home",
            Self::AllFixed => "set.search.index.scope.all_fixed",
            Self::Custom => "set.search.index.scope.custom",
        }
    }
}

/// 自定义索引根上限（与 `Settings.index_roots` 的 clamp / sidecar 侧上限一致）。
pub const MAX_INDEX_ROOTS: usize = 16;

/// 自定义索引根的输入校验错误（设置页只做语法校验，不做 IO——映射盘 /
/// 休眠盘上 `exists()` 可能长挂）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexRootsError {
    /// 没有任何非空项。
    Empty,
    /// 含相对路径（不支持 `%VAR%`，也不支持裸目录名）。
    NotAbsolute,
    /// 含网络路径（UNC）。
    Unc,
    /// 超过 [`MAX_INDEX_ROOTS`] 项。
    TooMany,
}

impl IndexRootsError {
    /// 设置页文案键。
    pub fn text_key(self) -> &'static str {
        match self {
            Self::Empty => "set.search.index.roots_err.empty",
            Self::NotAbsolute => "set.search.index.roots_err.not_absolute",
            Self::Unc => "set.search.index.roots_err.unc",
            Self::TooMany => "set.search.index.roots_err.too_many",
        }
    }
}

/// 解析 `;` 分隔的自定义索引根：trim、去空、拒绝 UNC / 相对路径、
/// 大小写与斜杠不敏感去重（`C:\Work` / `C:\Work\` / `C:/Work` 视为同一项，
/// 避免「UI 项数」与 sidecar 实际根数不一致），最多 [`MAX_INDEX_ROOTS`] 项。
///
/// 路径中的 `;` 不支持（与 sidecar 既有分隔口径一致）。保留首次出现顺序供
/// 设置页回显；sidecar 侧会再按 `root_key` 排序后扫描。
pub fn parse_index_roots(raw: &str) -> Result<Vec<String>, IndexRootsError> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if part.starts_with("\\\\") || part.starts_with("//") {
            return Err(IndexRootsError::Unc);
        }
        if !std::path::Path::new(part).is_absolute() {
            return Err(IndexRootsError::NotAbsolute);
        }
        let key = part
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        if seen.insert(key) {
            out.push(part.to_string());
        }
        if out.len() > MAX_INDEX_ROOTS {
            return Err(IndexRootsError::TooMany);
        }
    }
    if out.is_empty() {
        Err(IndexRootsError::Empty)
    } else {
        Ok(out)
    }
}
