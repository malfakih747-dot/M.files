use crate::fs_ops;
use crate::models::{AppConfig, TrashEntry};
use eframe::egui;
use std::fs;
use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    let base = fs_ops::default_root_path();
    let dir = base.join(".rust_file_manager");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn trash_dir() -> PathBuf {
    let dir = app_data_dir().join("trash");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn trash_index_path() -> PathBuf {
    app_data_dir().join("trash_index.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(data) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
            return cfg;
        }
    }
    let mut cfg = AppConfig::default();
    let root = fs_ops::default_root_path();
    cfg.bookmarks.push(root.clone());
    for sub in ["Download", "DCIM", "Documents", "Music"] {
        let candidate = root.join(sub);
        if candidate.exists() {
            cfg.bookmarks.push(candidate);
        }
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(config_path(), json);
    }
}

pub fn load_trash_index() -> Vec<TrashEntry> {
    if let Ok(data) = fs::read_to_string(trash_index_path()) {
        if let Ok(entries) = serde_json::from_str::<Vec<TrashEntry>>(&data) {
            return entries;
        }
    }
    Vec::new()
}

pub fn save_trash_index(entries: &[TrashEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = fs::write(trash_index_path(), json);
    }
}

/// Loads an Arabic-capable system font on Android or Linux so Arabic UI text renders crisply.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let candidate_paths = [
        "/system/fonts/NotoNaskhArabic-Regular.ttf",
        "/system/fonts/NotoSansArabic-Regular.ttf",
        "/system/fonts/DroidNaskh-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];

    for path in candidate_paths {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("arabic_fallback".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("arabic_fallback".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("arabic_fallback".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}
