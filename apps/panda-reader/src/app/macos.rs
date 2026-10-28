//! AppKit integration that GPUI's cross-platform window options do not expose.
use super::{preferences::Language, window_chrome::*};
use crate::ui::i18n;
use gpui_kit::{Window, point, px};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSView, NSWindowButton, NSWindowCollectionBehavior};
use objc2_foundation::NSString;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(crate) fn configure_window(window: &mut Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI returns its live AppKit content view, and window creation runs
    // on the main thread. The view and its window outlive this borrowed reference.
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    let Some(native) = view.window() else { return };
    let mut behavior = native.collectionBehavior();
    behavior.remove(
        NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::FullScreenNone
            | NSWindowCollectionBehavior::FullScreenDisallowsTiling,
    );
    behavior.insert(
        NSWindowCollectionBehavior::Managed
            | NSWindowCollectionBehavior::FullScreenPrimary
            | NSWindowCollectionBehavior::FullScreenAllowsTiling,
    );
    native.setCollectionBehavior(behavior);
    native.setMovable(true);
    // Use the OS's current button dimensions/spacing, centered in our 52pt bar.
    // GPUI restores these frames after native full-screen transitions.
    if let Some(close) = native.standardWindowButton(NSWindowButton::CloseButton) {
        let button_height = close.frame().size.height as f32;
        let top = (MAC_TOOLBAR_HEIGHT - button_height).max(0.) / 2.;
        window.set_traffic_light_position(point(px(MAC_TRAFFIC_LIGHT_LEADING), px(top)));
    }
}

pub(crate) fn register_system_menus(language: Language) {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    let Some(main) = app.mainMenu() else { return };
    let window_title = NSString::from_str(i18n::text(language, "Window"));
    if let Some(menu) = main
        .itemWithTitle(&window_title)
        .and_then(|item| item.submenu())
    {
        // GPUI only recognizes the literal English title "Window". Register the
        // localized menu too, so AppKit supplies Move & Resize / Full Screen Tile
        // and the system Fn-Control window-management shortcuts.
        app.setWindowsMenu(Some(&menu));
        for (title, selector) in [
            ("Minimize", sel!(performMiniaturize:)),
            ("Zoom", sel!(performZoom:)),
        ] {
            let title = NSString::from_str(i18n::text(language, title));
            if let Some(item) = menu.itemWithTitle(&title) {
                // SAFETY: These are documented NSWindow responder-chain actions.
                // A nil target lets AppKit choose and validate the key window.
                unsafe {
                    item.setTarget(None);
                    item.setAction(Some(selector));
                }
            }
        }
    }
    let help_title = NSString::from_str(i18n::text(language, "Help"));
    if let Some(menu) = main
        .itemWithTitle(&help_title)
        .and_then(|item| item.submenu())
    {
        app.setHelpMenu(Some(&menu));
    }
}
