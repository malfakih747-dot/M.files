#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([420.0, 780.0])
            .with_title("Rust File Manager"),
        ..Default::default()
    };

    eframe::run_native(
        "Rust File Manager",
        options,
        Box::new(|cc| Ok(Box::new(rust_file_manager::app::FileManagerApp::new(cc)))),
    )
}

#[cfg(target_os = "android")]
fn main() {}
