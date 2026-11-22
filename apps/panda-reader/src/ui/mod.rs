//! Desktop presentation. Feature modules own their state; the window coordinates operations.

mod article_list;
mod article_view;
mod chrome;
mod commands;
mod components;
mod context_menus;
mod date;
mod elastic_scroll;
mod feed_editor;
pub(crate) mod i18n;
#[cfg(target_os = "macos")]
pub(crate) mod menus;
mod quote_poster;
mod settings;
mod sidebar;
mod status;
mod subscriptions;
mod sync_status;
pub(crate) mod theme;
mod window;

pub use commands::bind_keys;
pub use window::ReaderWindow;
