//! The `warcraft-survivors` launcher: the build stamp, handed to the survivors mode.

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use benilla_app::BuildId;

// The install guide sets BENILLA_HOME before local_state runs. Select the
// roaming default here so the guide and the game use the same folder.
#[cfg(all(windows, not(feature = "dev")))]
fn windows_paths() {
    use std::{env, path::PathBuf};

    let exe = env::current_exe().ok();
    let beside = exe.as_deref().and_then(|path| path.parent());
    if env::var_os("BENILLA_HOME").is_none()
        && !beside.is_some_and(|dir| dir.join("benilla-config").is_dir())
    {
        if let Some(root) = env::var_os("APPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            env::set_var(
                "BENILLA_HOME",
                root.join("Azeroth Survivors").join("benilla-config"),
            );
        }
    }
    if env::var_os("WOW_DATA").is_none() && env::var_os("WOW_DATA_DIR").is_none() {
        if let Some(data) = beside.map(|dir| dir.join("Data")).filter(|p| p.is_dir()) {
            env::set_var("WOW_DATA", data);
        }
    }
}

fn main() -> benilla_app::AppExit {
    #[cfg(all(windows, not(feature = "dev")))]
    windows_paths();
    benilla_app::run_survivors(BuildId {
        version: env!("CARGO_PKG_VERSION"),
        describe: env!("BENILLA_GIT_DESCRIBE"),
        sha: env!("BENILLA_GIT_SHA"),
        short: env!("BENILLA_GIT_SHORT"),
        date: env!("BENILLA_GIT_DATE"),
        profile: env!("BENILLA_PROFILE"),
        project_dir: env!("BENILLA_PROJECT_DIR"),
        ..Default::default()
    })
}
