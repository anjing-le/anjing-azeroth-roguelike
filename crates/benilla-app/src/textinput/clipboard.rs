//! The host OS pasteboard, the one place benilla talks to the platform clipboard. One handle is
//! held for the whole run because on X11 the owning connection is the clipboard: arboard drops the
//! selection with its last handle. A Wayland window goes through `smithay-clipboard`'s standard
//! `wl_data_device` on our own `wl_display`, since arboard here speaks only X11.

use std::ffi::c_void;

use bevy::prelude::*;
use bevy::window::RawHandleWrapper;

/// One platform pasteboard; a trait object so the Wayland half stays inside one `cfg` block.
trait Pasteboard {
    /// The pasteboard's text; `Ok(None)` when it holds no text, `Err` for a real failure.
    fn read_text(&mut self) -> Result<Option<String>, String>;

    fn write_text(&mut self, text: &str) -> Result<(), String>;

    /// The backend's name for log lines.
    fn name(&self) -> &'static str;
}

// Only desktop targets use arboard.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
impl Pasteboard for arboard::Clipboard {
    fn read_text(&mut self) -> Result<Option<String>, String> {
        // `ContentNotAvailable` is arboard's empty clipboard, not a failure.
        match self.get_text() {
            Ok(text) if text.is_empty() => Ok(None),
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn write_text(&mut self, text: &str) -> Result<(), String> {
        self.set_text(text.to_string()).map_err(|e| e.to_string())
    }

    fn name(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            "arboard/NSPasteboard"
        } else if cfg!(windows) {
            "arboard/win32"
        } else {
            "arboard/x11"
        }
    }
}

/// Both native shells return a newly allocated UTF-8 string, or null for
/// a clipboard without text. The ECS calls this on explicit copy/paste only.
#[cfg(any(target_os = "android", target_os = "ios"))]
struct MobilePasteboard;

#[cfg(any(target_os = "android", target_os = "ios"))]
impl Pasteboard for MobilePasteboard {
    fn read_text(&mut self) -> Result<Option<String>, String> {
        unsafe extern "C" {
            fn azs_paste() -> *mut libc::c_char;
        }
        // SAFETY: the app shell transfers a strdup allocation to this call.
        let ptr = unsafe { azs_paste() };
        if ptr.is_null() {
            return Ok(None);
        }
        let text = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_owned();
        unsafe { libc::free(ptr.cast()) };
        let text = text.into_string().map_err(|e| e.to_string())?;
        Ok((!text.is_empty()).then_some(text))
    }

    fn write_text(&mut self, text: &str) -> Result<(), String> {
        unsafe extern "C" {
            fn azs_copy(text: *const libc::c_char) -> bool;
        }
        let text = std::ffi::CString::new(text).map_err(|e| e.to_string())?;
        // SAFETY: both shells copy the text before returning.
        if unsafe { azs_copy(text.as_ptr()) } {
            Ok(())
        } else {
            Err("System clipboard unavailable".into())
        }
    }

    fn name(&self) -> &'static str {
        if cfg!(target_os = "ios") {
            "UIPasteboard"
        } else {
            "ClipboardManager"
        }
    }
}

/// The Wayland half; the gate must match `smithay-clipboard`'s target in `Cargo.toml`.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "android", target_os = "ios"))
))]
mod wl {
    use super::Pasteboard;

    impl Pasteboard for smithay_clipboard::Clipboard {
        fn read_text(&mut self) -> Result<Option<String>, String> {
            match self.load() {
                Ok(text) if text.is_empty() => Ok(None),
                Ok(text) => Ok(Some(text)),
                // Nothing offered for this seat: an empty clipboard.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        }

        fn write_text(&mut self, text: &str) -> Result<(), String> {
            // `store` hands the text to the clipboard thread, which serves it while we hold the
            // seat.
            self.store(text.to_string());
            Ok(())
        }

        fn name(&self) -> &'static str {
            "smithay/wl_data_device"
        }
    }
}

/// The primary window's `wl_display`, or `None` off Wayland, which selects [`arboard`]. Read from
/// the window handle, not `WAYLAND_DISPLAY`, because `smithay-clipboard` needs winit's own
/// connection.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "android", target_os = "ios"))
))]
pub(crate) fn wayland_display(handle: Option<&RawHandleWrapper>) -> Option<*mut c_void> {
    match handle?.get_display_handle() {
        raw_window_handle::RawDisplayHandle::Wayland(wl) => Some(wl.display.as_ptr()),
        _ => None,
    }
}

/// Other platforms do not need a Wayland display.
#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "android", target_os = "ios"))
)))]
pub(crate) fn wayland_display(_handle: Option<&RawHandleWrapper>) -> Option<*mut c_void> {
    None
}

/// Build the Wayland backend for `display`.
///
/// # Safety
/// `display` must be a live `wl_display` that outlives the returned backend; the window handle's
/// `Arc` keeps the connection alive until app teardown drops the backend.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "android", target_os = "ios"))
))]
fn open_wayland(display: *mut c_void) -> Box<dyn Pasteboard> {
    // SAFETY: `display` is winit's own live `wl_display`, per the doc comment.
    Box::new(unsafe { smithay_clipboard::Clipboard::new(display) })
}

#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "android", target_os = "ios"))
)))]
fn open_wayland(_display: *mut c_void) -> Box<dyn Pasteboard> {
    unreachable!("wayland_display() only yields Some on Wayland-capable platforms")
}

/// The session's display-server variables, appended to the clipboard log lines, since a Linux
/// paste failure depends on them.
fn session_note() -> String {
    if !cfg!(unix)
        || cfg!(any(
            target_os = "macos",
            target_os = "android",
            target_os = "ios"
        ))
    {
        return String::new();
    }
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| "unset".to_string());
    format!(
        " [XDG_SESSION_TYPE={}, WAYLAND_DISPLAY={}, DISPLAY={}]",
        var("XDG_SESSION_TYPE"),
        var("WAYLAND_DISPLAY"),
        var("DISPLAY"),
    )
}

/// The process-wide handle on the OS pasteboard, a `NonSend` resource held for the whole run.
#[derive(Default)]
pub(crate) struct HostClipboard {
    backend: Option<Box<dyn Pasteboard>>,
    /// Opening is attempted once; a failure is not retried on every keystroke.
    opened: bool,
}

impl HostClipboard {
    /// Resolve the backend on first use, once the window gives the Wayland pointer.
    fn ensure(&mut self, wl_display: Option<*mut c_void>) {
        if self.opened {
            return;
        }
        self.opened = true;
        self.backend = match wl_display {
            Some(display) => Some(open_wayland(display)),
            #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
            None => match arboard::Clipboard::new() {
                Ok(clipboard) => Some(Box::new(clipboard)),
                Err(e) => {
                    warn!("clipboard: unavailable — {e}{}", session_note());
                    None
                }
            },
            #[cfg(any(target_os = "android", target_os = "ios"))]
            None => Some(Box::new(MobilePasteboard)),
            // No pasteboard backend on web: `wayland_display` always answers `None` here (wasm32
            // isn't in its `unix`-and-friends cfg), and the browser's own clipboard is an async,
            // gesture-gated API (`navigator.clipboard`) this synchronous seam can't call into —
            // the copy/cut/paste chords silently no-op rather than fail loudly.
            #[cfg(target_arch = "wasm32")]
            None => None,
        };
        if let Some(backend) = &self.backend {
            info!("clipboard: {}{}", backend.name(), session_note());
        }
    }

    /// The pasteboard's text, or `None` if it is empty, non-text or unavailable.
    pub(crate) fn read(&mut self, wl_display: Option<*mut c_void>) -> Option<String> {
        self.ensure(wl_display);
        let backend = self.backend.as_mut()?;
        match backend.read_text() {
            Ok(text) => text,
            Err(e) => {
                warn!(
                    "clipboard: read failed via {} — {e}{}",
                    backend.name(),
                    session_note()
                );
                None
            }
        }
    }

    /// Put `text` on the pasteboard.
    pub(crate) fn write(&mut self, wl_display: Option<*mut c_void>, text: &str) {
        self.ensure(wl_display);
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        if let Err(e) = backend.write_text(text) {
            warn!(
                "clipboard: write failed via {} — {e}{}",
                backend.name(),
                session_note()
            );
        }
    }
}
