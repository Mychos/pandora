extern crate gpui_kit as gpui;

pub mod auth;
pub mod boxes;
pub mod bridge;
pub mod codes;
pub mod drive;
pub mod entries;
pub mod find;
pub mod generator;
pub mod health;
pub mod settings;
pub mod share;
pub mod shared;
pub mod shell;
pub mod sync;
pub mod update;

use gpui::*;
use shared::theme;
use shell::views::App;

pub fn run(application: Application) {
    let application = application.with_assets(gpui_kit::assets::Assets);
    application.run(|cx| {
        theme::fonts(cx);
        gpui_kit::init(cx);
        #[cfg(target_os = "android")]
        let options = WindowOptions {
            titlebar: None,
            window_decorations: None,
            ..Default::default()
        };
        #[cfg(not(target_os = "android"))]
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1000.), px(700.)),
                cx,
            ))),
            window_min_size: Some(size(px(380.), px(520.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Pandora".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            app_owns_titlebar_drag: true,
            app_id: Some("pandora".into()),
            icon: image::load_from_memory(include_bytes!("../assets/icon.png"))
                .ok()
                .map(|img| std::sync::Arc::new(img.to_rgba8())),
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| App::boot(window, cx)))
            .detach_and_log_err(cx);
    });
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(activity: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("pandora")
            .with_max_level(log::LevelFilter::Info),
    );
    gpui_mobile::android::jni::install_panic_hook();
    pandora_core::shared::android::init(&activity);
    let Some(dir) = activity.internal_data_path() else {
        return;
    };
    pandora_core::vault::store::set_data_dir(dir);
    let _platform = gpui_mobile::android::jni::init_platform(&activity);
    if let Some(shared) = gpui_mobile::android::jni::shared_platform() {
        run(Application::with_platform(shared.into_rc()));
    } else {
        log::error!("GPUI platform unavailable");
    }
}
