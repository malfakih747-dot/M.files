use crate::archive;
use crate::config;
use crate::fs_ops;
use crate::models::{
    AnalyzerEntry, AppConfig, Clipboard, DuplicateGroup, FileProperties, StorageInfo, TabState,
    TrashEntry,
};
use crate::ui;
use eframe::egui;
use std::path::PathBuf;

pub struct FileManagerApp {
    pub config: AppConfig,
    pub tabs: Vec<TabState>,
    pub active_tab: usize,
    pub next_tab_id: usize,
    pub clipboard: Option<Clipboard>,
    pub status_message: String,
    pub storage_info: Option<StorageInfo>,
    pub trash_entries: Vec<TrashEntry>,

    // Modals & tools state
    pub show_sidebar: bool,
    pub show_new_folder_modal: bool,
    pub new_folder_name: String,
    pub show_new_file_modal: bool,
    pub new_file_name: String,
    pub rename_target: Option<PathBuf>,
    pub rename_input: String,
    pub delete_targets: Option<Vec<PathBuf>>,
    pub compress_targets: Option<Vec<PathBuf>>,
    pub compress_name: String,

    // Built-in Text/Code Editor
    pub editor_file: Option<PathBuf>,
    pub editor_content: String,
    pub editor_dirty: bool,

    // Properties & ZIP inspector
    pub properties_modal: Option<FileProperties>,
    pub zip_inspect_modal: Option<(PathBuf, Vec<(String, u64)>)>,

    // Storage Analyzer, Duplicate Finder, Trash & Settings modals
    pub show_analyzer: bool,
    pub analyzer_results: Vec<AnalyzerEntry>,
    pub show_duplicates: bool,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub show_trash: bool,
    pub show_settings: bool,
}

impl FileManagerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        config::configure_fonts(&cc.egui_ctx);
        let cfg = config::load_config();
        let root = fs_ops::default_root_path();
        let storage_info = fs_ops::get_storage_info(&root);
        let trash_entries = config::load_trash_index();

        let mut app = Self {
            config: cfg,
            tabs: vec![TabState::new(1, root)],
            active_tab: 0,
            next_tab_id: 2,
            clipboard: None,
            status_message: "جاهز".to_string(),
            storage_info,
            trash_entries,
            show_sidebar: false,
            show_new_folder_modal: false,
            new_folder_name: String::new(),
            show_new_file_modal: false,
            new_file_name: String::new(),
            rename_target: None,
            rename_input: String::new(),
            delete_targets: None,
            compress_targets: None,
            compress_name: String::new(),
            editor_file: None,
            editor_content: String::new(),
            editor_dirty: false,
            properties_modal: None,
            zip_inspect_modal: None,
            show_analyzer: false,
            analyzer_results: Vec::new(),
            show_duplicates: false,
            duplicate_groups: Vec::new(),
            show_trash: false,
            show_settings: false,
        };
        app.refresh_active_tab();
        app
    }

    pub fn current_tab(&self) -> &TabState {
        &self.tabs[self.active_tab]
    }

    pub fn current_tab_mut(&mut self) -> &mut TabState {
        &mut self.tabs[self.active_tab]
    }

    pub fn refresh_active_tab(&mut self) {
        let sort_by = self.config.sort_by;
        let ascending = self.config.ascending;
        let show_hidden = self.config.show_hidden;

        let tab = &mut self.tabs[self.active_tab];
        match fs_ops::read_directory(
            &tab.current_dir,
            sort_by,
            ascending,
            &tab.search_query,
            tab.deep_search,
            show_hidden,
            tab.category_filter,
        ) {
            Ok(items) => {
                tab.items = items;
                self.storage_info = fs_ops::get_storage_info(&tab.current_dir);
            }
            Err(err) => {
                self.status_message = err;
            }
        }
    }

    pub fn navigate_to(&mut self, path: PathBuf) {
        let tab = &mut self.tabs[self.active_tab];
        if tab.current_dir != path {
            let prev = tab.current_dir.clone();
            tab.back_stack.push(prev);
            tab.forward_stack.clear();
            tab.current_dir = path;
            tab.selected.clear();
            tab.search_query.clear();
            tab.deep_search = false;
        }
        self.refresh_active_tab();
    }

    pub fn go_back(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        if let Some(prev) = tab.back_stack.pop() {
            let curr = tab.current_dir.clone();
            tab.forward_stack.push(curr);
            tab.current_dir = prev;
            tab.selected.clear();
            self.refresh_active_tab();
        } else if let Some(parent) = tab.current_dir.parent().map(|p| p.to_path_buf()) {
            let curr = tab.current_dir.clone();
            tab.forward_stack.push(curr);
            tab.current_dir = parent;
            tab.selected.clear();
            self.refresh_active_tab();
        }
    }

    pub fn go_forward(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        if let Some(next) = tab.forward_stack.pop() {
            let curr = tab.current_dir.clone();
            tab.back_stack.push(curr);
            tab.current_dir = next;
            tab.selected.clear();
            self.refresh_active_tab();
        }
    }

    pub fn add_new_tab(&mut self, dir: PathBuf) {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(TabState::new(id, dir));
        self.active_tab = self.tabs.len() - 1;
        self.refresh_active_tab();
    }

    pub fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.refresh_active_tab();
    }

    pub fn toggle_bookmark(&mut self, path: PathBuf) {
        if let Some(pos) = self.config.bookmarks.iter().position(|p| p == &path) {
            self.config.bookmarks.remove(pos);
            self.status_message = "تمت الإزالة من المفضلة".to_string();
        } else {
            self.config.bookmarks.push(path);
            self.status_message = "تمت الإضافة إلى المفضلة".to_string();
        }
        config::save_config(&self.config);
    }

    pub fn run_analyzer(&mut self) {
        let dir = self.current_tab().current_dir.clone();
        self.analyzer_results = fs_ops::analyze_directory(&dir);
        self.show_analyzer = true;
    }

    pub fn run_duplicate_scan(&mut self) {
        let dir = self.current_tab().current_dir.clone();
        self.duplicate_groups = fs_ops::find_duplicates(&dir);
        self.show_duplicates = true;
    }

    pub fn open_zip_inspector(&mut self, path: PathBuf) {
        match archive::inspect_zip(&path) {
            Ok(entries) => self.zip_inspect_modal = Some((path, entries)),
            Err(e) => self.status_message = e,
        }
    }
}

impl eframe::App for FileManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_zoom_factor(self.config.ui_scale.clamp(0.85, 1.6));
        if self.config.dark_mode {
            ctx.set_visuals(egui::Visuals::dark());
        } else {
            ctx.set_visuals(egui::Visuals::light());
        }

        ui::render_sidebar(ctx, self);
        ui::render_top_bar(ctx, self);
        ui::render_main_area(ctx, self);
        ui::render_bottom_bar(ctx, self);
        ui::render_modals(ctx, self);
    }
}
