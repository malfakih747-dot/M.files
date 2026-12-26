use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct FileItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub extension: String,
    pub category: FileCategory,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileCategory {
    All,
    Images,
    Videos,
    Audio,
    Documents,
    Archives,
    Apks,
    Other,
}

impl FileCategory {
    pub fn from_extension(ext: &str) -> Self {
        match ext {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" => Self::Images,
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "3gp" => Self::Videos,
            "mp3" | "wav" | "ogg" | "flac" | "aac" | "m4a" | "opus" => Self::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "json"
            | "xml" | "csv" | "rs" | "py" | "html" | "css" | "js" | "log" | "toml" | "yaml" => {
                Self::Documents
            }
            "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" => Self::Archives,
            "apk" | "apks" | "xapk" => Self::Apks,
            _ => Self::Other,
        }
    }

    pub fn icon(self, is_dir: bool) -> &'static str {
        if is_dir {
            return "📁";
        }
        match self {
            Self::Images => "🖼",
            Self::Videos => "🎬",
            Self::Audio => "🎵",
            Self::Documents => "📄",
            Self::Archives => "📦",
            Self::Apks => "🤖",
            Self::All | Self::Other => "📃",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SortBy {
    Name,
    Size,
    Date,
    Type,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ViewMode {
    List,
    Grid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipboardAction {
    Copy,
    Cut,
}

#[derive(Clone, Debug)]
pub struct Clipboard {
    pub paths: Vec<PathBuf>,
    pub action: ClipboardAction,
}

#[derive(Clone, Debug)]
pub struct StorageInfo {
    pub total: u64,
    pub used: u64,
    pub available: u64,
}

#[derive(Clone, Debug)]
pub struct TabState {
    pub id: usize,
    pub current_dir: PathBuf,
    pub back_stack: Vec<PathBuf>,
    pub forward_stack: Vec<PathBuf>,
    pub items: Vec<FileItem>,
    pub selected: HashSet<PathBuf>,
    pub search_query: String,
    pub deep_search: bool,
    pub category_filter: FileCategory,
}

impl TabState {
    pub fn new(id: usize, dir: PathBuf) -> Self {
        Self {
            id,
            current_dir: dir,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            items: Vec::new(),
            selected: HashSet::new(),
            search_query: String::new(),
            deep_search: false,
            category_filter: FileCategory::All,
        }
    }

    pub fn title(&self) -> String {
        self.current_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/".to_string())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrashEntry {
    pub id: String,
    pub original_path: PathBuf,
    pub trashed_path: PathBuf,
    pub name: String,
    pub deleted_at: String,
}

#[derive(Clone, Debug)]
pub struct FileProperties {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub item_count: Option<usize>,
    pub modified: String,
    pub permissions: String,
    pub sha256: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AnalyzerEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub show_hidden: bool,
    pub view_mode: ViewMode,
    pub sort_by: SortBy,
    pub ascending: bool,
    pub ui_scale: f32,
    pub bookmarks: Vec<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            show_hidden: false,
            view_mode: ViewMode::List,
            sort_by: SortBy::Name,
            ascending: true,
            ui_scale: 1.15,
            bookmarks: Vec::new(),
        }
    }
}
