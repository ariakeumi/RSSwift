# Application source

`main.rs` calls `app::run()`. The source has three module boundaries:

- `app`: startup, data paths, saved preferences, and legacy configuration migration. Configuration types do not depend on GPUI.
- `ui`: window composition, feature state, rendering, and interaction. Theme palettes and UI translations belong here.
- `services`: background execution and application operations. These coordinate the existing store, provider, and translation crates.

macOS uses a Reeder-style three-column layout: `app/window_chrome.rs` owns shared window/column geometry, `ui/chrome.rs` draws window chrome, and `ui/article_list/macos.rs` owns article cards, search, and scope filters. Narrow tiled windows collapse the sidebar without changing its saved preference. The Reeder palette and system-font defaults apply to new macOS profiles; saved appearance preferences remain selectable. Other platforms retain their existing reading layout.

The macOS window uses GPUI's `Blurred` background. Both the Base Root and reader root stay transparent; the sidebar applies one translucent theme tint, with clear unselected rows. Article-list, reader, and settings surfaces keep their opaque backgrounds. This uses the system's traditional window blur, rather than Liquid Glass.

`app/macos.rs` configures native full-screen/tiling eligibility, aligns system traffic lights to the toolbar, and registers localized Window/Help menus with AppKit. This registration lets macOS supply its own Move & Resize, Full Screen Tile, and Fn-Control shortcuts. `ui/menus` defines the native macOS menu bar and its action routing. It reuses the reader commands and editing actions, updates checks/availability from the active window, and follows the selected interface language. The application keeps its services alive when a window closes and recreates the reader when reopened from the Dock or Window menu.

The window owns the sidebar, article list, article view, settings, feed editor, status, and command palette. Each feature constructs its own controls, retains its subscriptions, and renders its state. Feature `actions.rs` files implement window methods when an operation coordinates multiple panels or updates state after a service reply.

`ui/article_view` displays articles. `services/articles/content.rs` prepares their HTML off the UI thread; `cache.rs` caches the result. Neither content preparation nor its cache depends on GPUI.

The service dispatcher routes typed commands to feature modules. Worker lifecycle and task execution belong in `services/worker.rs`; store and provider operations belong in the corresponding service module.

The desktop binary has its test harness disabled because of UI macro expansion on Windows. Integration tests under `tests/` load the configuration and service modules directly, including their unit tests, without compiling the window as a test harness. Run them with `cargo test -p panda-reader`. On this machine, set the local `CARGO_TARGET_DIR` documented in the repository's `AGENTS.md` before any build or test.

`ui/settings/keyboard.rs` owns the shortcut editor and key recording. `ui/commands/keymap.rs` defines stable shortcut IDs, defaults, conflict checks, and the bindings shared by menus and the command palette. Command+1–9 (Ctrl+1–9 on other platforms) selects the first nine visible subscription sites in sidebar order, skipping folder headings and hidden feeds while preserving the unread filter. When a subscription list is empty (including an exhausted unread queue), Next article continues through subsequent visible subscriptions and opens the first matching article, stopping at the end. Loading and pagination finish before switching subscriptions; search and unread filters are preserved. Overrides are saved in preferences; an empty value disables a shortcut. Rebinding replaces only application-managed bindings and preserves component input behavior.
