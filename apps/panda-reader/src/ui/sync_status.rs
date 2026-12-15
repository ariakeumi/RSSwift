use super::i18n::{self, Language};
use crate::services::SyncProgress;

pub(super) fn progress_label(language: Language, progress: &SyncProgress) -> String {
    match progress {
        SyncProgress::Starting => i18n::text(language, "Syncing…").into(),
        SyncProgress::Connecting => i18n::text(language, "Connecting…").into(),
        SyncProgress::RequestingRefresh => i18n::text(language, "Requesting refresh…").into(),
        SyncProgress::FetchingFeeds => i18n::text(language, "Fetching subscriptions…").into(),
        SyncProgress::UploadingChanges => i18n::text(language, "Uploading reading state…").into(),
        SyncProgress::ReconcilingReadingState => {
            i18n::text(language, "Checking unread and starred articles…").into()
        }
        SyncProgress::FetchingArticles { received: 0 } => {
            i18n::text(language, "Downloading articles…").into()
        }
        SyncProgress::FetchingArticles { received } => {
            i18n::format(language, "Downloading articles · {}", received)
        }
        SyncProgress::SavingArticles { received } => {
            i18n::format(language, "Saving articles · {}", received)
        }
        SyncProgress::RefreshingFeeds { completed, total } => i18n::format(
            language,
            "Refreshing feeds · {}",
            format!("{completed}/{total}"),
        ),
        SyncProgress::Finishing => i18n::text(language, "Finishing sync…").into(),
    }
}
