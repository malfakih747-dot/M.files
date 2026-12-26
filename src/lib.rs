pub mod app;
pub mod archive;
pub mod config;
pub mod fs_ops;
pub mod models;
pub mod ui;

use app::FileManagerApp;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: eframe::android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    eframe::run_native(
        "Rust File Manager",
        options,
        Box::new(|cc| Ok(Box::new(FileManagerApp::new(cc)))),
    )
    .unwrap();
}
