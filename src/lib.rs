pub mod app;
pub mod archive;
pub mod config;
pub mod fs_ops;
pub mod models;
pub mod ui;

use app::FileManagerApp;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );

    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |builder| {
            builder.with_android_app(app);
        })),
        ..Default::default()
    };

    eframe::run_native(
        "Rust File Manager",
        options,
        Box::new(|cc| Ok(Box::new(FileManagerApp::new(cc)))),
    )
    .unwrap();
}
