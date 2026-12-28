//! The native launchers supply a writable documents directory before Bevy
//! starts. Never resolve files relative to an APK, .app or developer checkout.
#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android", target_os = "ios", test))]
mod font;

#[cfg(any(target_os = "android", target_os = "ios"))]
fn start(documents: &std::path::Path, data: &std::path::Path) -> benilla_app::AppExit {
    use std::env;
    env::set_var("WOW_DATA", data);
    env::set_var("BENILLA_HOME", documents.join("benilla-config"));
    if let Some(font) = font::discover(documents, data) {
        env::set_var("WOW_CJK_FONT", font);
    }
    benilla_app::run_survivors(benilla_app::BuildId {
        version: option_env!("AZS_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
        short: option_env!("AZS_COMMIT").unwrap_or(""),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        ..Default::default()
    })
}

#[cfg(target_os = "android")]
#[bevy::prelude::bevy_main]
fn main() {
    let Some(root) = bevy::android::ANDROID_APP
        .get()
        .and_then(|a| a.external_data_path())
    else {
        return;
    };
    if let Some(cache) = android::cache_dir() {
        std::env::set_var("AZS_CACHE_DIR", cache);
    }
    // InstallActivity already checked the selected chain off the UI thread.
    // The engine revalidates it before loading, including after process death.
    let data = root.join(if android::use_imported_data() {
        "Imported/Data"
    } else {
        "Data"
    });
    start(&root, &data);
}

/// # Safety
/// Called once on the main thread with the filesystem representation of
/// NSDocumentDirectory. winit owns UIApplicationMain for the lifetime of the game.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn azs_ios_main(documents: *const std::ffi::c_char) {
    use std::{ffi::CStr, path::Path};
    if documents.is_null() {
        return;
    }
    if let Ok(path) = unsafe { CStr::from_ptr(documents) }.to_str() {
        let root = Path::new(path);
        std::env::set_var("WGPU_BACKEND", "metal");
        start(root, &root.join("Data"));
    }
}
