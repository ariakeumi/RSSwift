//! Application operations backed by the store and provider crates.
//! The worker transports requests; feature modules execute them.

pub(crate) mod article_images;
mod articles;
mod command;
mod connections;
mod database;
mod diagnostics;
mod dispatch;
pub(crate) mod favicon;
mod feed_fetch;
mod subscriptions;
mod sync;
mod task_coordinator;
mod worker;

pub(crate) use articles::fetch::ArticleFetchNetwork;
#[cfg(target_os = "macos")]
pub(crate) use articles::{
    content::{TRANSLATION_MARKER_END, TRANSLATION_MARKER_START},
    fetch::fetch_reader_image,
};
pub use command::Command;
#[allow(unused_imports)]
pub(crate) use command::TitleTranslationInput;
#[allow(unused_imports)]
pub(crate) use command::TitleTranslationStatus;
#[allow(unused_imports)]
pub(crate) use diagnostics::{redact_diagnostic_message, write_sync_summary_log};
pub use sync::SyncProgress;
pub use worker::AppServices;
