use crate::config;
use crate::models::{
    AnalyzerEntry, DuplicateGroup, FileCategory, FileItem, FileProperties, SortBy, StorageInfo,
    TrashEntry,
};
use chrono::{DateTime, Local};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

pub fn default_root_path() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        PathBuf::from("/storage/emulated/0")
    }
    #[cfg(not(target_os = "android"))]
    {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

pub fn read_directory(
    dir: &Path,
    sort_by: SortBy,
    ascending: bool,
    search_query: &str,
    deep_search: bool,
    show_hidden: bool,
    category_filter: FileCategory,
) -> Result<Vec<FileItem>, String> {
    let mut items = Vec::new();
    let query = search_query.trim().to_lowercase();

    if deep_search && !query.is_empty() {
        for entry in WalkDir::new(dir).max_depth(6).into_iter().flatten() {
            if entry.path() == dir {
                continue;
            }
            if let Some(item) = build_file_item(entry.path(), show_hidden, &query, category_filter)
            {
                items.push(item);
                if items.len() >= 500 {
                    break;
                }
            }
        }
    } else {
        let entries = fs::read_dir(dir).map_err(|e| format!("تعذر فتح المجلد: {}", e))?;
        for entry in entries.flatten() {
            if let Some(item) =
                build_file_item(&entry.path(), show_hidden, &query, category_filter)
            {
                items.push(item);
            }
        }
    }

    sort_items(&mut items, sort_by, ascending);
    Ok(items)
}

fn build_file_item(
    path: &Path,
    show_hidden: bool,
    query: &str,
    category_filter: FileCategory,
) -> Option<FileItem> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let is_hidden = name.starts_with('.');
    if is_hidden && !show_hidden {
        return None;
    }
    if !query.is_empty() && !name.to_lowercase().contains(query) {
        return None;
    }

    let metadata = fs::metadata(path).ok();
    let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);
    let size = if is_dir {
        0
    } else {
        metadata.as_ref().map(|m| m.len()).unwrap_or(0)
    };
    let modified = metadata.and_then(|m| m.modified().ok());
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let category = FileCategory::from_extension(&extension);

    if category_filter != FileCategory::All && !is_dir && category != category_filter {
        return None;
    }

    Some(FileItem {
        name,
        path: path.to_path_buf(),
        is_dir,
        is_hidden,
        size,
        modified,
        extension,
        category,
    })
}

pub fn sort_items(items: &mut [FileItem], sort_by: SortBy, ascending: bool) {
    items.sort_by(|a, b| {
        if a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        let ord = match sort_by {
            SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Date => a.modified.cmp(&b.modified),
            SortBy::Type => a
                .extension
                .cmp(&b.extension)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        };
        if ascending {
            ord
        } else {
            ord.reverse()
        }
    });
}

pub fn create_folder(parent: &Path, name: &str) -> Result<(), String> {
    let target = parent.join(name.trim());
    fs::create_dir(&target).map_err(|e| format!("فشل إنشاء المجلد: {}", e))
}

pub fn create_empty_file(parent: &Path, name: &str) -> Result<(), String> {
    let target = parent.join(name.trim());
    File::create(&target)
        .map(|_| ())
        .map_err(|e| format!("فشل إنشاء الملف: {}", e))
}

pub fn rename_item(old_path: &Path, new_name: &str) -> Result<(), String> {
    let parent = old_path.parent().ok_or("مسار غير صالح")?;
    let new_path = parent.join(new_name.trim());
    fs::rename(old_path, new_path).map_err(|e| format!("فشل إعادة التسمية: {}", e))
}

pub fn delete_permanently(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| format!("فشل حذف المجلد نهائياً: {}", e))
    } else {
        fs::remove_file(path).map_err(|e| format!("فشل حذف الملف نهائياً: {}", e))
    }
}

pub fn move_to_trash(path: &Path) -> Result<TrashEntry, String> {
    let name = path
        .file_name()
        .ok_or("اسم غير صالح")?
        .to_string_lossy()
        .to_string();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let id = format!("{}_{}", ts, name);
    let trashed_path = config::trash_dir().join(&id);

    if fs::rename(path, &trashed_path).is_err() {
        paste_single(path, &config::trash_dir(), false)?;
        let copied = config::trash_dir().join(&name);
        let _ = fs::rename(&copied, &trashed_path);
        delete_permanently(path)?;
    }

    let entry = TrashEntry {
        id,
        original_path: path.to_path_buf(),
        trashed_path,
        name,
        deleted_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
    };
    Ok(entry)
}

pub fn restore_from_trash(entry: &TrashEntry) -> Result<(), String> {
    if let Some(parent) = entry.original_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::rename(&entry.trashed_path, &entry.original_path)
        .map_err(|e| format!("تعذر استعادة العنصر: {}", e))
}

pub fn paste_items(sources: &[PathBuf], dest_dir: &Path, is_cut: bool) -> Result<usize, String> {
    let mut done = 0usize;
    for src in sources {
        paste_single(src, dest_dir, is_cut)?;
        done += 1;
    }
    Ok(done)
}

fn paste_single(src: &Path, dest_dir: &Path, is_cut: bool) -> Result<(), String> {
    let file_name = src.file_name().ok_or("اسم غير صالح")?;
    let mut dest = dest_dir.join(file_name);

    // Avoid overwriting self when copying in the same directory
    if dest == src && !is_cut {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("copy");
        let ext = src.extension().and_then(|e| e.to_str());
        let new_name = match ext {
            Some(e) => format!("{}_copy.{}", stem, e),
            None => format!("{}_copy", stem),
        };
        dest = dest_dir.join(new_name);
    }

    if is_cut {
        if fs::rename(src, &dest).is_err() {
            copy_any(src, &dest, dest_dir)?;
            delete_permanently(src)?;
        }
    } else {
        copy_any(src, &dest, dest_dir)?;
    }
    Ok(())
}

fn copy_any(src: &Path, dest: &Path, dest_dir: &Path) -> Result<(), String> {
    if src.is_dir() {
        let mut options = fs_extra::dir::CopyOptions::new();
        options.overwrite = true;
        fs_extra::dir::copy(src, dest_dir, &options)
            .map(|_| ())
            .map_err(|e| format!("فشل نسخ المجلد: {}", e))
    } else {
        fs::copy(src, dest)
            .map(|_| ())
            .map_err(|e| format!("فشل نسخ الملف: {}", e))
    }
}

pub fn compute_properties(path: &Path, include_sha256: bool) -> Result<FileProperties, String> {
    let meta = fs::metadata(path).map_err(|e| format!("تعذر قراءة الخصائص: {}", e))?;
    let is_dir = meta.is_dir();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());

    let (size, item_count) = if is_dir {
        let mut total = 0u64;
        let mut count = 0usize;
        for entry in WalkDir::new(path).into_iter().flatten() {
            if entry.path() != path {
                count += 1;
                if let Ok(m) = entry.metadata() {
                    if m.is_file() {
                        total += m.len();
                    }
                }
            }
        }
        (total, Some(count))
    } else {
        (meta.len(), None)
    };

    let modified = meta
        .modified()
        .ok()
        .map(|st| {
            let dt: DateTime<Local> = st.into();
            dt.format("%Y-%m-%d %H:%M:%S").to_string()
        })
        .unwrap_or_else(|| "غير معروف".to_string());

    let permissions = format_permissions(&meta);
    let sha256 = if include_sha256 && !is_dir {
        compute_sha256(path).ok()
    } else {
        None
    };

    Ok(FileProperties {
        name,
        path: path.to_path_buf(),
        is_dir,
        size,
        item_count,
        modified,
        permissions,
        sha256,
    })
}

pub fn compute_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("تعذر فتح الملف: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("خطأ قراءة: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn analyze_directory(dir: &Path) -> Vec<AnalyzerEntry> {
    let mut results = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return results;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = path.is_dir();
        let size = if is_dir {
            WalkDir::new(&path)
                .into_iter()
                .flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        } else {
            entry.metadata().map(|m| m.len()).unwrap_or(0)
        };

        results.push(AnalyzerEntry {
            name,
            path,
            is_dir,
            size,
        });
    }

    results.sort_by(|a, b| b.size.cmp(&a.size));
    results
}

pub fn find_duplicates(dir: &Path) -> Vec<DuplicateGroup> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();

    for entry in WalkDir::new(dir).max_depth(5).into_iter().flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Ok(meta) = entry.metadata() {
                let len = meta.len();
                if len > 0 {
                    by_size.entry(len).or_default().push(path.to_path_buf());
                }
            }
        }
    }

    let mut by_hash: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        for path in paths {
            if let Ok(hash) = compute_sha256(&path) {
                by_hash.entry((size, hash)).or_default().push(path);
            }
        }
    }

    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|((size, hash), paths)| DuplicateGroup { hash, size, paths })
        .collect();

    groups.sort_by(|a, b| b.size.cmp(&a.size));
    groups
}

#[cfg(unix)]
pub fn get_storage_info(path: &Path) -> Option<StorageInfo> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) == 0 {
            let block_size = stat.f_frsize as u64;
            let total = (stat.f_blocks as u64).saturating_mul(block_size);
            let available = (stat.f_bavail as u64).saturating_mul(block_size);
            let used = total.saturating_sub(available);
            return Some(StorageInfo {
                total,
                used,
                available,
            });
        }
    }
    None
}

#[cfg(not(unix))]
pub fn get_storage_info(_path: &Path) -> Option<StorageInfo> {
    None
}

#[cfg(unix)]
fn format_permissions(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    let mode = meta.permissions().mode() & 0o777;
    format!("{:03o}", mode)
}

#[cfg(not(unix))]
fn format_permissions(meta: &fs::Metadata) -> String {
    if meta.permissions().readonly() {
        "Read-only".to_string()
    } else {
        "Read-Write".to_string()
    }
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    if unit_idx == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

pub fn format_time(time: Option<SystemTime>) -> String {
    match time {
        Some(st) => {
            let dt: DateTime<Local> = st.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        }
        None => "-".to_string(),
    }
}
