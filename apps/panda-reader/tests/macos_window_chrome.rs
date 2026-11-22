//! Exercise the real native adapter on AppKit's main thread without opening a window.
#[cfg(target_os = "macos")]
#[path = "../src/app/macos/window_chrome.rs"]
mod window_chrome;

#[cfg(target_os = "macos")]
mod native {
    use std::cell::Cell;

    use objc2::rc::{Retained, Weak, autoreleasepool};
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationPresentationOptions as Options, NSBackingStoreType, NSColor,
        NSVisualEffectBlendingMode, NSVisualEffectView, NSWindow, NSWindowDelegate,
        NSWindowStyleMask, NSWindowToolbarStyle,
    };
    use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};

    use super::window_chrome::WindowChrome;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = Cell<usize>]
        struct RecordingDelegate;

        unsafe impl NSObjectProtocol for RecordingDelegate {}

        unsafe impl NSWindowDelegate for RecordingDelegate {
            #[unsafe(method(windowWillEnterFullScreen:))]
            fn will_enter(&self, _notification: &NSNotification) {
                self.ivars().set(self.ivars().get() + 10);
            }

            #[unsafe(method(windowWillExitFullScreen:))]
            fn will_exit(&self, _notification: &NSNotification) {
                self.ivars().set(self.ivars().get() + 100);
            }

            #[unsafe(method(windowDidExitFullScreen:))]
            fn did_exit(&self, _notification: &NSNotification) {
                self.ivars().set(self.ivars().get() + 1000);
            }

            #[unsafe(method(windowDidFailToEnterFullScreen:))]
            fn failed_to_enter(&self, _window: &NSWindow) {
                self.ivars().set(self.ivars().get() + 10000);
            }

            #[unsafe(method(windowDidFailToExitFullScreen:))]
            fn failed_to_exit(&self, _window: &NSWindow) {
                self.ivars().set(self.ivars().get() + 100000);
            }

            #[unsafe(method(windowDidResize:))]
            fn did_resize(&self, _notification: &NSNotification) {
                self.ivars().set(self.ivars().get() + 1);
            }

            #[unsafe(method(windowShouldClose:))]
            fn should_close(&self, _window: &NSWindow) -> bool {
                false
            }

            #[unsafe(method(window:willUseFullScreenPresentationOptions:))]
            fn fullscreen_options(&self, _window: &NSWindow, options: Options) -> Options {
                options | Options::DisableCursorLocationAssistance
            }
        }
    );

    pub(super) fn run() {
        let weak_proxy = autoreleasepool(|_| check_native_adapter());
        assert!(
            weak_proxy.load().is_none(),
            "release the delegate adapter after draining AppKit's autorelease pool"
        );
        println!(
            "macOS window chrome: presentation, backdrop lifecycle, forwarding, Services lookup, and teardown passed"
        );
    }

    fn check_native_adapter() -> Weak<ProtocolObject<dyn NSWindowDelegate>> {
        let main_thread = MainThreadMarker::new().expect("AppKit must run on the main thread");
        let _app = NSApplication::sharedApplication(main_thread);
        // SAFETY: This is the documented initializer with valid geometry/styles.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main_thread),
                NSRect::new(NSPoint::new(0., 0.), NSSize::new(1320., 820.)),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: Rust's Retained owns the window's release.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitlebarAppearsTransparent(true);
        let background = NSColor::colorWithSRGBRed_green_blue_alpha(0.1, 0.2, 0.3, 0.0001);
        window.setBackgroundColor(Some(&background));
        let content = window.contentView().unwrap();
        let blur = NSVisualEffectView::initWithFrame(
            NSVisualEffectView::alloc(main_thread),
            content.bounds(),
        );
        blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        content.addSubview(&blur);
        let hidden_blur = NSVisualEffectView::initWithFrame(
            NSVisualEffectView::alloc(main_thread),
            content.bounds(),
        );
        hidden_blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        hidden_blur.setHidden(true);
        content.addSubview(&hidden_blur);
        let within_window = NSVisualEffectView::initWithFrame(
            NSVisualEffectView::alloc(main_thread),
            content.bounds(),
        );
        within_window.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
        content.addSubview(&within_window);
        let this = RecordingDelegate::alloc(main_thread).set_ivars(Cell::new(0));
        // SAFETY: NSObject's init initializes our superclass.
        let original: Retained<RecordingDelegate> = unsafe { msg_send![super(this), init] };
        window.setDelegate(Some(ProtocolObject::from_ref(&*original)));

        let chrome = WindowChrome::install(&window, main_thread);
        let delegate = window.delegate().unwrap();
        let weak_proxy = Weak::from_retained(&delegate);
        assert_eq!(window.toolbarStyle(), NSWindowToolbarStyle::Unified);
        assert!(window.toolbar().unwrap().isVisible());
        assert!(delegate.respondsToSelector(sel!(windowDidResize:)));
        assert!(delegate.respondsToSelector(sel!(windowShouldClose:)));
        assert!(!delegate.respondsToSelector(sel!(pandaUnknownDelegateMethod)));

        let proposed = Options::FullScreen | Options::AutoHideDock | Options::AutoHideMenuBar;
        let actual = delegate.window_willUseFullScreenPresentationOptions(&window, proposed);
        assert_eq!(
            actual,
            proposed | Options::DisableCursorLocationAssistance | Options::AutoHideToolbar,
            "hide the alignment toolbar while preserving the original delegate's options",
        );

        // SAFETY: The notification contains this live native window.
        let notification = unsafe {
            NSNotification::notificationWithName_object(
                &NSString::from_str("NSWindowDidResizeNotification"),
                Some(&window),
            )
        };
        let before = original.ivars().get();
        // Send as AppKit does. objc2's static debug check rejects selectors
        // implemented through Objective-C fast forwarding.
        let send_resize: unsafe extern "C-unwind" fn(
            *const AnyObject,
            objc2::runtime::Sel,
            &NSNotification,
        ) = unsafe { std::mem::transmute(objc2::ffi::objc_msgSend as *const ()) };
        unsafe {
            send_resize(
                Retained::as_ptr(&delegate).cast(),
                sel!(windowDidResize:),
                &notification,
            );
        }
        assert_eq!(original.ivars().get(), before + 1);
        let should_close: unsafe extern "C-unwind" fn(
            *const AnyObject,
            objc2::runtime::Sel,
            &NSWindow,
        ) -> objc2::runtime::Bool =
            unsafe { std::mem::transmute(objc2::ffi::objc_msgSend as *const ()) };
        let close = unsafe {
            should_close(
                Retained::as_ptr(&delegate).cast(),
                sel!(windowShouldClose:),
                &window,
            )
        };
        assert!(!close.as_bool(), "forward return values too");

        let before = original.ivars().get();
        // Repeated transitions must restore the original translucent background,
        // not accidentally save the temporary full-screen surface on exit.
        for _ in 0..2 {
            delegate.windowWillEnterFullScreen(&notification);
            assert!(blur.isHidden(), "stop sampling before the entry snapshot");
            assert_eq!(window.backgroundColor(), NSColor::windowBackgroundColor());
            assert!(
                !within_window.isHidden(),
                "leave within-window effects alone"
            );
            delegate.windowWillExitFullScreen(&notification);
            assert!(blur.isHidden(), "keep sampling off throughout exit");
            delegate.windowDidExitFullScreen(&notification);
            assert!(!blur.isHidden());
            assert!(hidden_blur.isHidden(), "preserve an already hidden effect");
            assert_eq!(window.backgroundColor(), background);
        }
        assert_eq!(original.ivars().get(), before + 2 * 1110);

        let before = original.ivars().get();
        delegate.windowWillEnterFullScreen(&notification);
        delegate.windowDidFailToEnterFullScreen(&window);
        assert!(!blur.isHidden(), "failed entry must restore windowed blur");
        assert_eq!(window.backgroundColor(), background);
        assert_eq!(original.ivars().get(), before + 10010);

        // A failed exit leaves the window full-screen: continue suppressing the
        // backdrop and forward the failure to GPUI without restoring it early.
        delegate.windowWillEnterFullScreen(&notification);
        delegate.windowWillExitFullScreen(&notification);
        let before = original.ivars().get();
        let send_failed_exit: unsafe extern "C-unwind" fn(
            *const AnyObject,
            objc2::runtime::Sel,
            &NSWindow,
        ) = unsafe { std::mem::transmute(objc2::ffi::objc_msgSend as *const ()) };
        unsafe {
            send_failed_exit(
                Retained::as_ptr(&delegate).cast(),
                sel!(windowDidFailToExitFullScreen:),
                &window,
            );
        }
        assert_eq!(original.ivars().get(), before + 100000);
        assert!(blur.isHidden());
        assert_eq!(window.backgroundColor(), NSColor::windowBackgroundColor());

        // Teardown during a transition must restore the native surface too.
        drop(delegate);
        drop(chrome);
        assert!(!blur.isHidden());
        assert_eq!(window.backgroundColor(), background);
        let restored = window.delegate().unwrap();
        assert_eq!(
            Retained::as_ptr(&restored).cast::<AnyObject>(),
            Retained::as_ptr(&original).cast::<AnyObject>(),
            "restore GPUI's delegate on teardown",
        );

        check_services_requestor(&window, main_thread);
        weak_proxy
    }

    fn check_services_requestor(window: &NSWindow, main_thread: MainThreadMarker) {
        // SAFETY: GPUI sets the window itself as its delegate. Recreate that
        // arrangement using AppKit's Objective-C setter.
        unsafe {
            let _: () = msg_send![window, setDelegate: window];
        }
        let requestor = sel!(validRequestorForSendType:returnType:);
        assert!(window.respondsToSelector(requestor));

        let _chrome = WindowChrome::install(window, main_thread);
        let delegate = window.delegate().unwrap();
        assert!(
            !delegate.respondsToSelector(requestor),
            "advertising the window's Services method sends the request back to the same window",
        );
        // SAFETY: NSObject defines this selector with an optional object return.
        let forwarding_target: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*delegate, forwardingTargetForSelector: requestor] };
        assert!(forwarding_target.is_none());

        let send_type = NSString::from_str("li.baka.reader.test-unhandled-service");
        assert!(
            window
                .validRequestorForSendType_returnType(Some(&send_type), None)
                .is_none(),
            "AppKit's Services lookup must return without recursing",
        );
    }
}

#[cfg(target_os = "macos")]
fn main() {
    native::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
