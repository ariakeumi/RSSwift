//! Native toolbar layout and full-screen presentation, preserving GPUI's delegate.
use std::cell::RefCell;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, ProtocolType, define_class, ffi, msg_send, sel,
};
use objc2_app_kit::{
    NSApplicationPresentationOptions, NSColor, NSTitlebarSeparatorStyle, NSToolbar,
    NSVisualEffectBlendingMode, NSVisualEffectView, NSWindow, NSWindowDelegate,
    NSWindowTitleVisibility, NSWindowToolbarStyle,
};
use objc2_foundation::{NSNotification, NSString};

struct DelegateIvars {
    original: Weak<ProtocolObject<dyn NSWindowDelegate>>,
    window: Weak<NSWindow>,
    backdrop: RefCell<Option<WindowedBackdrop>>,
}

struct WindowedBackdrop {
    background: Retained<NSColor>,
    views: Vec<Weak<NSVisualEffectView>>,
}

impl DelegateIvars {
    fn forwarding_delegate(
        &self,
        selector: Sel,
    ) -> Option<Retained<ProtocolObject<dyn NSWindowDelegate>>> {
        // GPUI uses the window itself as its delegate. Exposing inherited
        // responder methods such as validRequestorForSendType:returnType:
        // can send AppKit's Services lookup straight back to the same window.
        let protocol = <dyn NSWindowDelegate>::protocol()?;
        // SAFETY: The protocol and selector are valid runtime handles. This
        // queries the optional instance methods declared by NSWindowDelegate.
        let callback =
            unsafe { ffi::protocol_getMethodDescription(protocol, selector, Bool::NO, Bool::YES) };
        callback.name?;
        self.original
            .load()
            .filter(|original| original.respondsToSelector(selector))
    }

    fn suspend_backdrop(&self) {
        let Some(window) = self.window.load() else {
            return;
        };
        let mut saved = self.backdrop.borrow_mut();
        if saved.is_some() {
            return;
        }
        // GPUI places its behind-window blur directly under the content view.
        // During native full-screen transitions it can sample the window's own
        // snapshot, duplicating sidebar text and traffic lights through the tint.
        // Stop sampling before entry and keep it off until exit has completed.
        let views: Vec<_> = window
            .contentView()
            .into_iter()
            .flat_map(|content| content.subviews().to_vec())
            .filter_map(|view| view.downcast::<NSVisualEffectView>().ok())
            .filter(|view| {
                view.blendingMode() == NSVisualEffectBlendingMode::BehindWindow && !view.isHidden()
            })
            .collect();
        if views.is_empty() {
            return;
        }
        *saved = Some(WindowedBackdrop {
            background: window.backgroundColor(),
            views: views.iter().map(Weak::from_retained).collect(),
        });
        window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        for view in views {
            view.setHidden(true);
        }
    }

    fn restore_backdrop(&self) {
        let Some(saved) = self.backdrop.borrow_mut().take() else {
            return;
        };
        if let Some(window) = self.window.load() {
            window.setBackgroundColor(Some(&saved.background));
        }
        for view in saved.views.into_iter().filter_map(|view| view.load()) {
            view.setHidden(false);
        }
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; AppKit state is main-thread-only.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = DelegateIvars]
    struct PandaReaderWindowDelegate;

    // SAFETY: NSObjectProtocol has no additional safety requirements.
    unsafe impl NSObjectProtocol for PandaReaderWindowDelegate {
        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, selector: Sel) -> bool {
            // SAFETY: This is NSObject's documented selector-query method.
            let own: bool = unsafe { msg_send![super(self), respondsToSelector: selector] };
            own || self.ivars().forwarding_delegate(selector).is_some()
        }
    }

    impl PandaReaderWindowDelegate {
        #[unsafe(method_id(forwardingTargetForSelector:))]
        fn forwarding_target(&self, selector: Sel) -> Option<Retained<AnyObject>> {
            self.ivars().forwarding_delegate(selector).map(|original| {
                // SAFETY: Every Objective-C protocol object is an AnyObject.
                unsafe { Retained::cast_unchecked(original) }
            })
        }
    }

    // SAFETY: NSWindowDelegate has no additional safety requirements.
    unsafe impl NSWindowDelegate for PandaReaderWindowDelegate {
        #[unsafe(method(windowWillEnterFullScreen:))]
        fn will_enter_fullscreen(&self, notification: &NSNotification) {
            self.ivars().suspend_backdrop();
            if let Some(original) = self.ivars().original.load()
                .filter(|original| original.respondsToSelector(sel!(windowWillEnterFullScreen:)))
            {
                original.windowWillEnterFullScreen(notification);
            }
        }

        #[unsafe(method(windowWillExitFullScreen:))]
        fn will_exit_fullscreen(&self, notification: &NSNotification) {
            self.ivars().suspend_backdrop();
            if let Some(original) = self.ivars().original.load()
                .filter(|original| original.respondsToSelector(sel!(windowWillExitFullScreen:)))
            {
                original.windowWillExitFullScreen(notification);
            }
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn did_exit_fullscreen(&self, notification: &NSNotification) {
            if let Some(original) = self.ivars().original.load()
                .filter(|original| original.respondsToSelector(sel!(windowDidExitFullScreen:)))
            {
                original.windowDidExitFullScreen(notification);
            }
            self.ivars().restore_backdrop();
        }

        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn failed_to_enter_fullscreen(&self, window: &NSWindow) {
            if let Some(original) = self.ivars().original.load()
                .filter(|original| original.respondsToSelector(sel!(windowDidFailToEnterFullScreen:)))
            {
                original.windowDidFailToEnterFullScreen(window);
            }
            self.ivars().restore_backdrop();
        }

        #[unsafe(method(window:willUseFullScreenPresentationOptions:))]
        fn fullscreen_options(
            &self,
            window: &NSWindow,
            proposed: NSApplicationPresentationOptions,
        ) -> NSApplicationPresentationOptions {
            let options = self.ivars().original.load()
                .filter(|original| original.respondsToSelector(
                    sel!(window:willUseFullScreenPresentationOptions:),
                ))
                .map_or(proposed, |original| {
                    original.window_willUseFullScreenPresentationOptions(window, proposed)
                });
            // Our controls are drawn in GPUI. The empty alignment toolbar must
            // detach and hide with the system menu bar, rather than reserve an
            // opaque strip above the full-screen content.
            options | NSApplicationPresentationOptions::AutoHideToolbar
        }
    }
);

/// Retain the weak NSWindow delegate for the lifetime of the reader view.
pub(crate) struct WindowChrome {
    window: Weak<NSWindow>,
    delegate: Retained<PandaReaderWindowDelegate>,
}

impl WindowChrome {
    pub(crate) fn install(window: &NSWindow, main_thread: MainThreadMarker) -> Self {
        let original = window
            .delegate()
            .map_or_else(Weak::default, |delegate| Weak::from_retained(&delegate));
        let this = PandaReaderWindowDelegate::alloc(main_thread).set_ivars(DelegateIvars {
            original,
            window: Weak::new(window),
            backdrop: RefCell::new(None),
        });
        // SAFETY: Initialize the NSObject superclass after installing our ivars.
        let delegate: Retained<PandaReaderWindowDelegate> = unsafe { msg_send![super(this), init] };
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

        let toolbar = NSToolbar::initWithIdentifier(
            NSToolbar::alloc(main_thread),
            &NSString::from_str("li.baka.reader.window-chrome"),
        );
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        window.setToolbar(Some(&toolbar));

        Self {
            window: Weak::new(window),
            delegate,
        }
    }
}

impl Drop for WindowChrome {
    fn drop(&mut self) {
        self.delegate.ivars().restore_backdrop();
        if let Some(window) = self.window.load() {
            let is_ours = window.delegate().is_some_and(|current| {
                Retained::as_ptr(&current).cast::<AnyObject>()
                    == Retained::as_ptr(&self.delegate).cast::<AnyObject>()
            });
            if is_ours {
                window.setDelegate(self.delegate.ivars().original.load().as_deref());
            }
        }
    }
}
