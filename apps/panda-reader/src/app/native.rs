//! macOS entry point and the in-process SwiftUI bridge.

#[path = "backup.rs"]
pub(crate) mod backup;
#[path = "native/bridge.rs"]
mod bridge;
#[path = "config.rs"]
mod config;
#[path = "../ui/i18n.rs"]
mod i18n;
#[path = "preferences.rs"]
pub(crate) mod preferences;
#[path = "quote_poster.rs"]
pub(crate) mod quote_poster;
#[path = "../ui/sync_status.rs"]
mod sync_status;

unsafe extern "C" {
    fn readers_native_run();
}

pub fn run() {
    // SwiftUI's App.main must run on the process main thread.
    unsafe { readers_native_run() };
}
