//! Native launchers validate the very same MPQ chain as the engine. On
//! Android this also runs on the staging directory *before* a SAF import
//! is published. Never start a second winit event loop or a child process.
use super::super::verify;
use bevy::app::AppExit;
use std::ffi::{c_char, CStr};
use std::path::Path;

/// # Safety
/// The platform passes a live NUL-terminated UTF-8 path for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn azs_valid_data(path: *const c_char) -> bool {
    if path.is_null() {
        return false;
    }
    let Ok(path) = unsafe { CStr::from_ptr(path) }.to_str() else {
        return false;
    };
    std::panic::catch_unwind(|| verify(Path::new(path)).is_ok()).unwrap_or(false)
}

// Files disappeared between preflight and startup. Return to the native guide.
pub(in crate::survivors::install) fn open() -> AppExit {
    AppExit::error()
}
