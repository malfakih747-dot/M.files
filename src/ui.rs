use crate::app::FileManagerApp;
use crate::archive;
use crate::config;
use crate::fs_ops;
use crate::models::{Clipboard, ClipboardAction, FileCategory, SortBy, ViewMode};
use eframe::egui;
use std::fs;
use std::path::PathBuf;

pub fn render_sidebar(ctx: &egui::Context, app: &mut FileManagerApp) {
    if !app.show_sidebar {
        return;
    }

    egui::SidePanel::left("bookmarks_sidebar")
        .resizable(false)
        .default_width(210.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("القائمة");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✖").clicked() {
                        app.show_sidebar = false;
                    }
                });
            });
            ui.separator();

            // Storage Usage Bar
            if let Some(info) = app.storage_info.clone() {
                let ratio = if info.total > 0 {
                    info.used as f32 / info.total as f32
                } else {
                    0.0
                };
                ui.label(egui::RichText::new("💾 مساحة التخزين").strong());
                ui.add(
                    egui::ProgressBar::new(ratio).text(format!(
                        "{} / {}",
                        fs_ops::format_size(info.used),
                        fs_ops::format_size(info.total)
                    )),
                );
                ui.label(
                    egui::RichText::new(format!("المتاح: {}", fs_ops::format_size(info.available)))
                        .small()
                        .weak(),
                );
                ui.separator();
            }

            // Bookmarks
            ui.label(egui::RichText::new("⭐ المفضلة").strong());
            let bookmarks = app.config.bookmarks.clone();
            for bm in bookmarks {
                let label = bm
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| bm.to_string_lossy().to_string());
                if ui.selectable_label(app.current_tab().current_dir == bm, format!("📁 {}", label)).clicked() {
                    app.navigate_to(bm);
                    app.show_sidebar = false;
                }
            }

            ui.separator();
            ui.label(egui::RichText::new("🛠 الأدوات الذكية").strong());
            if ui.button("📊 محلل التخزين").clicked() {
                app.run_analyzer();
                app.show_sidebar = false;
            }
            if ui.button("🧬 كاشف الملفات المكررة").clicked() {
                app.run_duplicate_scan();
                app.show_sidebar = false;
            }
            if ui.button(format!("🗑 سلة المحذوفات ({})", app.trash_entries.len())).clicked() {
                app.show_trash = true;
                app.show_sidebar = false;
            }
            if ui.button("⚙ الإعدادات").clicked() {
                app.show_settings = true;
                app.show_sidebar = false;
            }
        });
}

pub fn render_top_bar(ctx: &egui::Context, app: &mut FileManagerApp) {
    egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
        ui.add_space(4.0);

        // Row 1: Navigation + Quick Actions
        ui.horizontal(|ui| {
            if ui.button("☰").on_hover_text("القائمة والأدوات").clicked() {
                app.show_sidebar = !app.show_sidebar;
            }
            if ui.button("⬅").on_hover_text("رجوع").clicked() {
                app.go_back();
            }
            if ui.button("➡").on_hover_text("للأمام").clicked() {
                app.go_forward();
            }
            if ui.button("🏠").on_hover_text("الرئيسية").clicked() {
                app.navigate_to(fs_ops::default_root_path());
            }
            if ui.button("🔄").on_hover_text("تحديث").clicked() {
                app.refresh_active_tab();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let curr_dir = app.current_tab().current_dir.clone();
                let is_bookmarked = app.config.bookmarks.contains(&curr_dir);
                if ui.button(if is_bookmarked { "★" } else { "☆" }).on_hover_text("تثبيت في المفضلة").clicked() {
                    app.toggle_bookmark(curr_dir);
                }

                let view_icon = match app.config.view_mode {
                    ViewMode::List => "▦",
                    ViewMode::Grid => "☰",
                };
                if ui.button(view_icon).on_hover_text("تبديل العرض (قائمة/شبكة)").clicked() {
                    app.config.view_mode = match app.config.view_mode {
                        ViewMode::List => ViewMode::Grid,
                        ViewMode::Grid => ViewMode::List,
                    };
                    config::save_config(&app.config);
                }

                if ui.button("📄+").on_hover_text("ملف جديد").clicked() {
                    app.new_file_name.clear();
                    app.show_new_file_modal = true;
                }
                if ui.button("📁+").on_hover_text("مجلد جديد").clicked() {
                    app.new_folder_name.clear();
                    app.show_new_folder_modal = true;
                }
            });
        });

        // Row 2: Multi-Tab Bar
        ui.horizontal_wrapped(|ui| {
            let mut switch_to = None;
            let mut close_idx = None;
            for (idx, tab) in app.tabs.iter().enumerate() {
                let selected = idx == app.active_tab;
                if ui.selectable_label(selected, format!("📑 {}", tab.title())).clicked() {
                    switch_to = Some(idx);
                }
                if app.tabs.len() > 1 && ui.small_button("×").clicked() {
                    close_idx = Some(idx);
                }
            }
            if ui.small_button("➕").on_hover_text("تبويب جديد").clicked() {
                let dir = app.current_tab().current_dir.clone();
                app.add_new_tab(dir);
            }
            if let Some(idx) = switch_to {
                app.active_tab = idx;
                app.refresh_active_tab();
            }
            if let Some(idx) = close_idx {
                app.close_tab(idx);
            }
        });

        // Row 3: Clickable Breadcrumbs
        let mut jump_to: Option<PathBuf> = None;
        let curr = app.current_tab().current_dir.clone();
        egui::ScrollArea::horizontal().id_source("breadcrumbs").show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut acc = PathBuf::new();
                for comp in curr.components() {
                    acc.push(comp.as_os_str());
                    let label = comp.as_os_str().to_string_lossy().to_string();
                    let shown = if label == "/" { "/".to_string() } else { format!("{} ›", label) };
                    if ui.add(egui::Button::new(egui::RichText::new(shown).small()).frame(false)).clicked() {
                        jump_to = Some(acc.clone());
                    }
                }
            });
        });
        if let Some(target) = jump_to {
            app.navigate_to(target);
        }

        // Row 4: Search + Deep Search + Category Filters + Sort
        let mut needs_refresh = false;
        ui.horizontal(|ui| {
            let tab = app.current_tab_mut();
            let search = ui.add(
                egui::TextEdit::singleline(&mut tab.search_query)
                    .hint_text("🔍 بحث...")
                    .desired_width(140.0),
            );
            if search.changed() {
                needs_refresh = true;
            }
            if ui.checkbox(&mut tab.deep_search, "عميق").changed() {
                needs_refresh = true;
            }

            if ui.selectable_label(app.config.sort_by == SortBy::Name, "الاسم").clicked() {
                toggle_sort(app, SortBy::Name);
            }
            if ui.selectable_label(app.config.sort_by == SortBy::Size, "الحجم").clicked() {
                toggle_sort(app, SortBy::Size);
            }
            if ui.selectable_label(app.config.sort_by == SortBy::Date, "التاريخ").clicked() {
                toggle_sort(app, SortBy::Date);
            }
            if ui.selectable_label(app.config.sort_by == SortBy::Type, "النوع").clicked() {
                toggle_sort(app, SortBy::Type);
            }
        });

        // Category Filter Chips
        egui::ScrollArea::horizontal().id_source("cat_chips").show(ui, |ui| {
            ui.horizontal(|ui| {
                let categories = [
                    (FileCategory::All, "الكل"),
                    (FileCategory::Images, "🖼 صور"),
                    (FileCategory::Videos, "🎬 فيديو"),
                    (FileCategory::Audio, "🎵 صوت"),
                    (FileCategory::Documents, "📄 مستندات"),
                    (FileCategory::Archives, "📦 أرشيف"),
                    (FileCategory::Apks, "🤖 APK"),
                ];
                let current_cat = app.current_tab().category_filter;
                for (cat, label) in categories {
                    if ui.selectable_label(current_cat == cat, label).clicked() {
                        app.current_tab_mut().category_filter = cat;
                        needs_refresh = true;
                    }
                }
            });
        });

        if needs_refresh {
            app.refresh_active_tab();
        }
        ui.add_space(2.0);
    });
}

fn toggle_sort(app: &mut FileManagerApp, target: SortBy) {
    if app.config.sort_by == target {
        app.config.ascending = !app.config.ascending;
    } else {
        app.config.sort_by = target;
        app.config.ascending = true;
    }
    config::save_config(&app.config);
    app.refresh_active_tab();
}

pub fn render_main_area(ctx: &egui::Context, app: &mut FileManagerApp) {
    egui::CentralPanel::default().show(ctx, |ui| {
        // Multi-selection batch toolbar
        let selected_count = app.current_tab().selected.len();
        if selected_count > 0 {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("محدد: {}", selected_count)).strong());
                    if ui.button("📋 نسخ").clicked() {
                        let paths: Vec<PathBuf> = app.current_tab().selected.iter().cloned().collect();
                        app.clipboard = Some(Clipboard {
                            paths,
                            action: ClipboardAction::Copy,
                        });
                        app.current_tab_mut().selected.clear();
                        app.status_message = "تم النسخ إلى الحافظة".to_string();
                    }
                    if ui.button("✂ قص").clicked() {
                        let paths: Vec<PathBuf> = app.current_tab().selected.iter().cloned().collect();
                        app.clipboard = Some(Clipboard {
                            paths,
                            action: ClipboardAction::Cut,
                        });
                        app.current_tab_mut().selected.clear();
                        app.status_message = "تم القص إلى الحافظة".to_string();
                    }
                    if ui.button("📦 ضغط ZIP").clicked() {
                        let paths: Vec<PathBuf> = app.current_tab().selected.iter().cloned().collect();
                        app.compress_name = "archive.zip".to_string();
                        app.compress_targets = Some(paths);
                    }
                    if ui.button("🗑 حذف").clicked() {
                        let paths: Vec<PathBuf> = app.current_tab().selected.iter().cloned().collect();
                        app.delete_targets = Some(paths);
                    }
                    if ui.button("تحديد الكل").clicked() {
                        let tab = app.current_tab_mut();
                        let all: Vec<PathBuf> = tab.items.iter().map(|i| i.path.clone()).collect();
                        tab.selected.extend(all);
                    }
                    if ui.button("إلغاء").clicked() {
                        app.current_tab_mut().selected.clear();
                    }
                });
            });
            ui.add_space(4.0);
        }

        if app.current_tab().items.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label("المجلد فارغ أو لا توجد ملفات مطابقة.");
            });
            return;
        }

        let items_snapshot = app.current_tab().items.clone();
        let view_mode = app.config.view_mode;

        let mut next_dir: Option<PathBuf> = None;
        let mut open_editor: Option<PathBuf> = None;
        let mut inspect_zip: Option<PathBuf> = None;
        let mut extract_zip_target: Option<PathBuf> = None;
        let mut open_props: Option<PathBuf> = None;

        egui::ScrollArea::vertical().show(ui, |ui| match view_mode {
            ViewMode::List => {
                for item in items_snapshot {
                    let is_selected = app.current_tab().selected.contains(&item.path);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            let mut checked = is_selected;
                            if ui.checkbox(&mut checked, "").changed() {
                                let sel = &mut app.current_tab_mut().selected;
                                if checked {
                                    sel.insert(item.path.clone());
                                } else {
                                    sel.remove(&item.path);
                                }
                            }

                            let icon = item.category.icon(item.is_dir);
                            let title = format!("{} {}", icon, item.name);
                            if ui.add(egui::Button::new(title).frame(false)).clicked() {
                                if item.is_dir {
                                    next_dir = Some(item.path.clone());
                                } else if item.extension == "zip" {
                                    inspect_zip = Some(item.path.clone());
                                } else {
                                    open_editor = Some(item.path.clone());
                                }
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.menu_button("⋮", |ui| {
                                    if ui.button("ℹ خصائص").clicked() {
                                        open_props = Some(item.path.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("📋 نسخ").clicked() {
                                        app.clipboard = Some(Clipboard {
                                            paths: vec![item.path.clone()],
                                            action: ClipboardAction::Copy,
                                        });
                                        app.status_message = format!("تم نسخ: {}", item.name);
                                        ui.close_menu();
                                    }
                                    if ui.button("✂ قص").clicked() {
                                        app.clipboard = Some(Clipboard {
                                            paths: vec![item.path.clone()],
                                            action: ClipboardAction::Cut,
                                        });
                                        app.status_message = format!("تم قص: {}", item.name);
                                        ui.close_menu();
                                    }
                                    if ui.button("✏ إعادة تسمية").clicked() {
                                        app.rename_input = item.name.clone();
                                        app.rename_target = Some(item.path.clone());
                                        ui.close_menu();
                                    }
                                    if item.extension == "zip" {
                                        if ui.button("📂 فك الضغط هنا").clicked() {
                                            extract_zip_target = Some(item.path.clone());
                                            ui.close_menu();
                                        }
                                    } else if ui.button("📦 ضغط كـ ZIP").clicked() {
                                        app.compress_name = format!("{}.zip", item.name);
                                        app.compress_targets = Some(vec![item.path.clone()]);
                                        ui.close_menu();
                                    }
                                    if ui.button("🗑 حذف").clicked() {
                                        app.delete_targets = Some(vec![item.path.clone()]);
                                        ui.close_menu();
                                    }
                                });

                                if !item.is_dir {
                                    ui.label(
                                        egui::RichText::new(fs_ops::format_size(item.size))
                                            .small()
                                            .weak(),
                                    );
                                }
                            });
                        });
                    });
                    ui.add_space(2.0);
                }
            }
            ViewMode::Grid => {
                let cols = ((ui.available_width() / 130.0).floor() as usize).max(2);
                egui::Grid::new("file_grid")
                    .num_columns(cols)
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for (idx, item) in items_snapshot.iter().enumerate() {
                            ui.group(|ui| {
                                ui.set_min_size(egui::vec2(115.0, 75.0));
                                ui.vertical_centered(|ui| {
                                    let icon = item.category.icon(item.is_dir);
                                    if ui.add(egui::Button::new(egui::RichText::new(icon).size(24.0)).frame(false)).clicked() {
                                        if item.is_dir {
                                            next_dir = Some(item.path.clone());
                                        } else if item.extension == "zip" {
                                            inspect_zip = Some(item.path.clone());
                                        } else {
                                            open_editor = Some(item.path.clone());
                                        }
                                    }
                                    let short_name: String = item.name.chars().take(14).collect();
                                    ui.label(egui::RichText::new(short_name).small());
                                    if !item.is_dir {
                                        ui.label(egui::RichText::new(fs_ops::format_size(item.size)).small().weak());
                                    }
                                });
                            });
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            }
        });

        if let Some(dir) = next_dir {
            app.navigate_to(dir);
        }
        if let Some(zip_path) = inspect_zip {
            app.open_zip_inspector(zip_path);
        }
        if let Some(zip_path) = extract_zip_target {
            let dest = app.current_tab().current_dir.clone();
            match archive::extract_zip(&zip_path, &dest) {
                Ok(n) => {
                    app.status_message = format!("تم فك ضغط {} ملف بنجاح", n);
                    app.refresh_active_tab();
                }
                Err(e) => app.status_message = e,
            }
        }
        if let Some(path) = open_props {
            match fs_ops::compute_properties(&path, false) {
                Ok(props) => app.properties_modal = Some(props),
                Err(e) => app.status_message = e,
            }
        }
        if let Some(path) = open_editor {
            match fs::read_to_string(&path) {
                Ok(text) => {
                    app.editor_file = Some(path);
                    app.editor_content = text;
                    app.editor_dirty = false;
                }
                Err(_) => {
                    match fs_ops::compute_properties(&path, false) {
                        Ok(props) => app.properties_modal = Some(props),
                        Err(e) => app.status_message = e,
                    }
                }
            }
        }
    });
}

pub fn render_bottom_bar(ctx: &egui::Context, app: &mut FileManagerApp) {
    egui::TopBottomPanel::bottom("bottom_panel").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} | العناصر: {}",
                    app.status_message,
                    app.current_tab().items.len()
                ))
                .small(),
            );

            if let Some(clip) = app.clipboard.clone() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(format!("📥 لصق ({})", clip.paths.len())).clicked() {
                        let is_cut = clip.action == ClipboardAction::Cut;
                        let dest = app.current_tab().current_dir.clone();
                        match fs_ops::paste_items(&clip.paths, &dest, is_cut) {
                            Ok(n) => {
                                app.status_message = format!("تمت معالجة {} عنصر بنجاح", n);
                                if is_cut {
                                    app.clipboard = None;
                                }
                                app.refresh_active_tab();
                            }
                            Err(e) => app.status_message = e,
                        }
                    }
                    if ui.button("✖").clicked() {
                        app.clipboard = None;
                    }
                });
            }
        });
    });
}

pub fn render_modals(ctx: &egui::Context, app: &mut FileManagerApp) {
    // 1. New Folder Modal
    if app.show_new_folder_modal {
        egui::Window::new("📁 إنشاء مجلد جديد").collapsible(false).show(ctx, |ui| {
            ui.text_edit_singleline(&mut app.new_folder_name);
            ui.horizontal(|ui| {
                if ui.button("إنشاء").clicked() && !app.new_folder_name.trim().is_empty() {
                    let dir = app.current_tab().current_dir.clone();
                    match fs_ops::create_folder(&dir, &app.new_folder_name) {
                        Ok(_) => {
                            app.status_message = "تم إنشاء المجلد".into();
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = e,
                    }
                    app.show_new_folder_modal = false;
                }
                if ui.button("إلغاء").clicked() {
                    app.show_new_folder_modal = false;
                }
            });
        });
    }

    // 2. New File Modal
    if app.show_new_file_modal {
        egui::Window::new("📄 إنشاء ملف جديد").collapsible(false).show(ctx, |ui| {
            ui.text_edit_singleline(&mut app.new_file_name);
            ui.horizontal(|ui| {
                if ui.button("إنشاء").clicked() && !app.new_file_name.trim().is_empty() {
                    let dir = app.current_tab().current_dir.clone();
                    match fs_ops::create_empty_file(&dir, &app.new_file_name) {
                        Ok(_) => {
                            app.status_message = "تم إنشاء الملف".into();
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = e,
                    }
                    app.show_new_file_modal = false;
                }
                if ui.button("إلغاء").clicked() {
                    app.show_new_file_modal = false;
                }
            });
        });
    }

    // 3. Rename Modal
    if let Some(target) = app.rename_target.clone() {
        egui::Window::new("✏ إعادة تسمية").collapsible(false).show(ctx, |ui| {
            ui.text_edit_singleline(&mut app.rename_input);
            ui.horizontal(|ui| {
                if ui.button("حفظ").clicked() && !app.rename_input.trim().is_empty() {
                    match fs_ops::rename_item(&target, &app.rename_input) {
                        Ok(_) => {
                            app.status_message = "تم تغيير الاسم".into();
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = e,
                    }
                    app.rename_target = None;
                }
                if ui.button("إلغاء").clicked() {
                    app.rename_target = None;
                }
            });
        });
    }

    // 4. Delete Confirmation Modal (Trash vs Permanent)
    if let Some(targets) = app.delete_targets.clone() {
        egui::Window::new("🗑 تأكيد الحذف").collapsible(false).show(ctx, |ui| {
            ui.label(format!("عدد العناصر المحددة للحذف: {}", targets.len()));
            ui.horizontal(|ui| {
                if ui.button("نقل إلى السلة").clicked() {
                    let mut moved = 0usize;
                    for p in &targets {
                        if let Ok(entry) = fs_ops::move_to_trash(p) {
                            app.trash_entries.push(entry);
                            moved += 1;
                        }
                    }
                    config::save_trash_index(&app.trash_entries);
                    app.current_tab_mut().selected.clear();
                    app.status_message = format!("تم نقل {} عنصر إلى سلة المحذوفات", moved);
                    app.refresh_active_tab();
                    app.delete_targets = None;
                }
                if ui.button("حذف نهائي").clicked() {
                    let mut removed = 0usize;
                    for p in &targets {
                        if fs_ops::delete_permanently(p).is_ok() {
                            removed += 1;
                        }
                    }
                    app.current_tab_mut().selected.clear();
                    app.status_message = format!("تم حذف {} عنصر نهائياً", removed);
                    app.refresh_active_tab();
                    app.delete_targets = None;
                }
                if ui.button("إلغاء").clicked() {
                    app.delete_targets = None;
                }
            });
        });
    }

    // 5. Compress to ZIP Modal
    if let Some(targets) = app.compress_targets.clone() {
        egui::Window::new("📦 ضغط إلى ملف ZIP").collapsible(false).show(ctx, |ui| {
            ui.label("اسم ملف الأرشيف:");
            ui.text_edit_singleline(&mut app.compress_name);
            ui.horizontal(|ui| {
                if ui.button("ضغط الآن").clicked() && !app.compress_name.trim().is_empty() {
                    let mut name = app.compress_name.trim().to_string();
                    if !name.ends_with(".zip") {
                        name.push_str(".zip");
                    }
                    let dest = app.current_tab().current_dir.join(name);
                    match archive::compress_to_zip(&targets, &dest) {
                        Ok(n) => {
                            app.status_message = format!("تم ضغط {} ملف بنجاح", n);
                            app.current_tab_mut().selected.clear();
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = e,
                    }
                    app.compress_targets = None;
                }
                if ui.button("إلغاء").clicked() {
                    app.compress_targets = None;
                }
            });
        });
    }

    // 6. Built-in Text / Code Editor Modal
    if let Some(path) = app.editor_file.clone() {
        let title = format!(
            "📝 محرر النصوص: {}{}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            if app.editor_dirty { " *" } else { "" }
        );
        egui::Window::new(title).default_size([340.0, 380.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut app.editor_content)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .desired_rows(14),
                );
                if edit.changed() {
                    app.editor_dirty = true;
                }
            });
            ui.horizontal(|ui| {
                if ui.button("💾 حفظ").clicked() {
                    match fs::write(&path, &app.editor_content) {
                        Ok(_) => {
                            app.editor_dirty = false;
                            app.status_message = "تم حفظ الملف".into();
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = format!("فشل الحفظ: {}", e),
                    }
                }
                if ui.button("إغلاق").clicked() {
                    app.editor_file = None;
                }
            });
        });
    }

    // 7. File Properties & SHA-256 Checksum Modal
    if let Some(mut props) = app.properties_modal.clone() {
        let mut close = false;
        egui::Window::new("ℹ خصائص الملف").collapsible(false).show(ctx, |ui| {
            ui.label(format!("الاسم: {}", props.name));
            ui.label(format!("المسار: {}", props.path.to_string_lossy()));
            ui.label(format!("الحجم: {} ({} بايت)", fs_ops::format_size(props.size), props.size));
            if let Some(count) = props.item_count {
                ui.label(format!("عدد العناصر بالداخل: {}", count));
            }
            ui.label(format!("آخر تعديل: {}", props.modified));
            ui.label(format!("الصلاحيات: {}", props.permissions));

            if !props.is_dir {
                if let Some(hash) = &props.sha256 {
                    ui.label("SHA-256:");
                    ui.monospace(hash);
                } else if ui.button("🔐 حساب SHA-256").clicked() {
                    if let Ok(h) = fs_ops::compute_sha256(&props.path) {
                        props.sha256 = Some(h);
                        app.properties_modal = Some(props.clone());
                    }
                }
            }
            if ui.button("إغلاق").clicked() {
                close = true;
            }
        });
        if close {
            app.properties_modal = None;
        }
    }

    // 8. ZIP Inspector Modal
    if let Some((zip_path, entries)) = app.zip_inspect_modal.clone() {
        let mut close = false;
        egui::Window::new("📦 محتويات الأرشيف").default_size([320.0, 320.0]).show(ctx, |ui| {
            ui.label(format!("الملف: {}", zip_path.file_name().unwrap_or_default().to_string_lossy()));
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for (name, size) in &entries {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(fs_ops::format_size(*size)).small().weak());
                        });
                    });
                }
            });
            ui.horizontal(|ui| {
                if ui.button("📂 فك الضغط هنا").clicked() {
                    let dest = app.current_tab().current_dir.clone();
                    match archive::extract_zip(&zip_path, &dest) {
                        Ok(n) => {
                            app.status_message = format!("تم استخراج {} ملف", n);
                            app.refresh_active_tab();
                        }
                        Err(e) => app.status_message = e,
                    }
                    close = true;
                }
                if ui.button("إغلاق").clicked() {
                    close = true;
                }
            });
        });
        if close {
            app.zip_inspect_modal = None;
        }
    }

    // 9. Storage Analyzer Modal
    if app.show_analyzer {
        let mut open = true;
        let total: u64 = app.analyzer_results.iter().map(|e| e.size).sum();
        let results = app.analyzer_results.clone();
        egui::Window::new("📊 محلل مساحة المجلد")
            .open(&mut open)
            .default_size([330.0, 340.0])
            .show(ctx, |ui| {
                ui.label(format!("الإجمالي في هذا المجلد: {}", fs_ops::format_size(total)));
                ui.separator();
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for entry in results {
                        let ratio = if total > 0 {
                            entry.size as f32 / total as f32
                        } else {
                            0.0
                        };
                        let icon = if entry.is_dir { "📁" } else { "📄" };
                        ui.label(format!("{} {} — {}", icon, entry.name, fs_ops::format_size(entry.size)));
                        ui.add(egui::ProgressBar::new(ratio).show_percentage());
                    }
                });
            });
        app.show_analyzer = open;
    }

    // 10. Duplicate Finder Modal
    if app.show_duplicates {
        let mut open = true;
        let groups = app.duplicate_groups.clone();
        let mut delete_one: Option<PathBuf> = None;
        egui::Window::new("🧬 كاشف الملفات المكررة")
            .open(&mut open)
            .default_size([340.0, 340.0])
            .show(ctx, |ui| {
                if groups.is_empty() {
                    ui.label("لم يتم العثور على ملفات مكررة في هذا المجلد.");
                } else {
                    egui::ScrollArea::vertical().max_height(270.0).show(ui, |ui| {
                        for grp in groups {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new(format!(
                                    "حجم النسخة: {} ({} نسخ)",
                                    fs_ops::format_size(grp.size),
                                    grp.paths.len()
                                )).strong());
                                for p in grp.paths {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(p.to_string_lossy()).small());
                                        if ui.small_button("🗑").clicked() {
                                            delete_one = Some(p);
                                        }
                                    });
                                }
                            });
                        }
                    });
                }
            });
        if let Some(p) = delete_one {
            if fs_ops::delete_permanently(&p).is_ok() {
                app.status_message = "تم حذف النسخة المكررة".into();
                app.run_duplicate_scan();
                app.refresh_active_tab();
            }
        }
        app.show_duplicates = open;
    }

    // 11. Trash / Recycle Bin Modal
    if app.show_trash {
        let mut open = true;
        let entries = app.trash_entries.clone();
        let mut restore_id: Option<String> = None;
        let mut purge_id: Option<String> = None;
        let mut empty_all = false;

        egui::Window::new("🗑 سلة المحذوفات")
            .open(&mut open)
            .default_size([330.0, 320.0])
            .show(ctx, |ui| {
                if entries.is_empty() {
                    ui.label("سلة المحذوفات فارغة.");
                } else {
                    if ui.button("🔥 إفراغ السلة بالكامل").clicked() {
                        empty_all = true;
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for entry in entries {
                            ui.group(|ui| {
                                ui.label(&entry.name);
                                ui.label(egui::RichText::new(&entry.deleted_at).small().weak());
                                ui.horizontal(|ui| {
                                    if ui.small_button("♻ استعادة").clicked() {
                                        restore_id = Some(entry.id.clone());
                                    }
                                    if ui.small_button("✖ حذف نهائي").clicked() {
                                        purge_id = Some(entry.id.clone());
                                    }
                                });
                            });
                        }
                    });
                }
            });

        if empty_all {
            for e in &app.trash_entries {
                let _ = fs_ops::delete_permanently(&e.trashed_path);
            }
            app.trash_entries.clear();
            config::save_trash_index(&app.trash_entries);
            app.status_message = "تم إفراغ سلة المحذوفات".into();
        } else if let Some(id) = restore_id {
            if let Some(pos) = app.trash_entries.iter().position(|e| e.id == id) {
                let entry = app.trash_entries[pos].clone();
                match fs_ops::restore_from_trash(&entry) {
                    Ok(_) => {
                        app.trash_entries.remove(pos);
                        config::save_trash_index(&app.trash_entries);
                        app.status_message = format!("تمت استعادة {}", entry.name);
                        app.refresh_active_tab();
                    }
                    Err(e) => app.status_message = e,
                }
            }
        } else if let Some(id) = purge_id {
            if let Some(pos) = app.trash_entries.iter().position(|e| e.id == id) {
                let entry = app.trash_entries.remove(pos);
                let _ = fs_ops::delete_permanently(&entry.trashed_path);
                config::save_trash_index(&app.trash_entries);
                app.status_message = "تم الحذف النهائي".into();
            }
        }
        app.show_trash = open;
    }

    // 12. Settings Modal
    if app.show_settings {
        let mut open = true;
        let mut changed = false;
        let mut hidden_changed = false;
        egui::Window::new("⚙ الإعدادات")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                if ui.checkbox(&mut app.config.dark_mode, "الوضع الليلي (Dark Mode)").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut app.config.show_hidden, "إظهار الملفات المخفية (.)").changed() {
                    changed = true;
                    hidden_changed = true;
                }
                ui.add_space(6.0);
                ui.label("حجم الواجهة (مناسب للشاشات اللمسية):");
                if ui.add(egui::Slider::new(&mut app.config.ui_scale, 0.9..=1.5)).changed() {
                    changed = true;
                }
            });
        if changed {
            config::save_config(&app.config);
        }
        if hidden_changed {
            app.refresh_active_tab();
        }
        app.show_settings = open;
    }
}
