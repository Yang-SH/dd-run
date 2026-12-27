// ─── 索引数据模型与扫描 ────────────────────────────────────────────

/// Windows 文件属性位（`FILE_ATTRIBUTE_*`）。
pub(crate) const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
pub(crate) const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
pub(crate) const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// 一条候选命中（区域受限索引的对外视图）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalHit {
    pub name: String,
    pub dir: String,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
}

/// 紧凑索引：名称长串 + 条目元数据 + 目录表。
#[derive(Debug)]
pub(crate) struct Index {
    /// 所有名称小写后以 `\n` 分隔。
    pub(crate) lower_names: String,
    /// 所有显示名称以 `\n` 分隔（与 lower 独立偏移）。
    pub(crate) display_names: String,
    /// 与名称区段一一对应，按 `lower_start` 升序。
    pub(crate) info: Vec<EntryInfo>,
    /// 父目录完整路径，按 `dir_id` 共享。
    pub(crate) dirs: Vec<Box<str>>,
    pub(crate) built_at: u64,
    pub(crate) scope_sig: u64,
    pub(crate) truncated: bool,
    pub(crate) max_entries: usize,
    /// 任一根本身不可读（不写缓存）。
    pub(crate) incomplete: bool,
    /// 不可读目录数（仅日志）。
    pub(crate) unreadable: u32,
    /// 成功打开过的根数量（运行期字段，不参与缓存）。
    pub(crate) roots_readable: usize,
}

/// 32 字节条目元数据。
///
/// 字段顺序按 8 字节对齐重排（`size` / `modified` 在前），保证
/// `size_of::<EntryInfo>() == 32`；缓存按字段逐项读写，不依赖结构体裸 cast。
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct EntryInfo {
    pub(crate) size: u64,
    pub(crate) modified: i64,
    pub(crate) lower_start: u32,
    pub(crate) name_start: u32,
    pub(crate) dir_id: u32,
    pub(crate) char_len: u16,
    pub(crate) flags: u8, // bit0 = 目录
    pub(crate) _pad: u8,
}

const _: () = assert!(std::mem::size_of::<EntryInfo>() == 32);

/// 构建结果：完成或取消；取消时半成品直接丢弃。
#[derive(Debug)]
pub(crate) enum BuildOutcome {
    Completed(Index),
    Cancelled,
}

impl Index {
    pub(crate) fn new(built_at: u64, scope_sig: u64, max_entries: usize) -> Self {
        Self {
            lower_names: String::new(),
            display_names: String::new(),
            info: Vec::new(),
            dirs: Vec::new(),
            built_at,
            scope_sig,
            truncated: false,
            max_entries,
            incomplete: false,
            unreadable: 0,
            roots_readable: 0,
        }
    }
}
