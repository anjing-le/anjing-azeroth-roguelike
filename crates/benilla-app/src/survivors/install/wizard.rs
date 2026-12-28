//! Pre-install UI. Its brass rules, inset frames and button are Bevy primitives.
//! No MPQ, web page, network service or game font is needed to draw this screen.
#[cfg(any(target_os = "android", target_os = "ios"))]
#[path = "mobile.rs"]
mod mobile;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) use mobile::open;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[path = "desktop.rs"]
mod desktop;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(super) use desktop::open;
