//! 本地索引扫描范围（2026-12-22 1-B：宿主设置与搜索 sidecar 共享枚举）。
//!
//! 只决定内置文件索引扫哪里；与 Everything 开关正交。字符串值
//! `default` / `home` / `all_fixed` / `custom` 为持久化与注入 sidecar 的
//! 稳定口径；sidecar 侧「未下发」用 `Option<IndexScope>::None` 表示，
//! 不进入共享枚举。

/// 本地索引扫描范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndexScope {
    /// 桌面 / 文档 / 下载（默认；旧配置缺字段的回落值）。
    #[default]
    Default,
    /// `%USERPROFILE%`（含 AppData，构建可能较慢）。
    Home,
    /// `GetLogicalDrives` 枚举到的本地固定盘（不含网络盘 / 可移动盘 / 光驱）。
    AllFixed,
    /// 用户录入的绝对路径（见宿主 `parse_index_roots`）。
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
