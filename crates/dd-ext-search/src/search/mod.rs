//! 文件搜索 sidecar 的业务实现（1-E：由原 `main.rs` 纯搬移拆分）。

use chrono::{DateTime, Local, Utc};
use dd_ext::{i18n::tr, shell_icon, Effect, ExtensionSpec};
use dd_protocol::messages::{GetItemsParams, GetItemsResult, InvokeParams};
use dd_protocol::methods::{
    METHOD_HOST_OPEN_URL, METHOD_HOST_SET_CLIPBOARD, METHOD_HOST_SHOW_STATUS,
};
use dd_protocol::model::{CommandItem, CommandRef, CommandResult, Details, Icon, IconKind};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

pub(crate) const EXT_ID: &str = "com.ddrun.filesearch";
pub(crate) const PAGE_ID: &str = "files.results";
pub(crate) const RESULT_LIMIT: usize = 30;
/// availability 探测缓存 TTL：窗口内跳过重复探测。
pub(crate) const AVAIL_TTL: Duration = Duration::from_secs(3);
/// 单次 es.exe 查询超时（宿主 `get_items` 超时仅 2000ms，需留足余量）。
pub(crate) const ES_TIMEOUT: Duration = Duration::from_millis(1200);

mod es_fallback;
mod everything;
mod icons;
mod invoke;
mod items;
mod paths;

pub(crate) use dd_ext::file_url::path_to_file_url;
pub(crate) use es_fallback::*;
pub(crate) use everything::*;
pub(crate) use icons::*;
pub(crate) use invoke::*;
pub(crate) use items::*;
pub(crate) use paths::*;
