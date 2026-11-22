use crate::app::preferences::{Language, LibrarySource};
use crate::ui::context_menus::PaneMenuEvent;
use gpui_kit::base::VirtualListScrollHandle;
use gpui_kit::*;
use panda_core::Feed;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

pub(in crate::ui) struct Sidebar {
    pub(in crate::ui) feeds: Vec<Feed>,
    pub(in crate::ui) scroll: VirtualListScrollHandle,
    pub(super) elastic_scroll: crate::ui::elastic_scroll::ElasticScroll,
    pub(in crate::ui) pending_remove_feed: Option<i64>,
    pub(in crate::ui) favicon_requested: HashMap<String, std::time::Instant>,
    pub(in crate::ui) icons_dir: PathBuf,
    pub(in crate::ui) is_refreshing: bool,
    pub(in crate::ui) sync_workspace: Option<String>,
    pub(in crate::ui) sync_progress: Option<crate::services::SyncProgress>,
    pub(in crate::ui) sync_failed: bool,
    pub(in crate::ui) selected_scope: panda_core::Scope,
    pub(in crate::ui) language: Language,
    pub(in crate::ui) library_source: LibrarySource,
    pub(in crate::ui) folder_order: Vec<String>,
    pub(in crate::ui) last_refresh_at: Option<String>,
    pub(in crate::ui) collapsed_folders: Vec<String>,
    pub(in crate::ui) folder_icons: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub(in crate::ui) enum SidebarEvent {
    SelectScope(panda_core::Scope),
    Refresh { force: bool },
}

impl EventEmitter<SidebarEvent> for Sidebar {}
impl EventEmitter<PaneMenuEvent> for Sidebar {}

impl Sidebar {
    pub(in crate::ui) fn new(icons_dir: PathBuf, language: Language) -> Self {
        Self {
            feeds: Vec::new(),
            scroll: VirtualListScrollHandle::new(),
            elastic_scroll: Default::default(),
            pending_remove_feed: None,
            favicon_requested: HashMap::new(),
            icons_dir,
            is_refreshing: false,
            sync_workspace: None,
            sync_progress: None,
            sync_failed: false,
            selected_scope: panda_core::Scope::All,
            language,
            library_source: LibrarySource::Local,
            folder_order: Vec::new(),
            last_refresh_at: None,
            collapsed_folders: Vec::new(),
            folder_icons: BTreeMap::new(),
        }
    }

    pub(in crate::ui) fn sync_status_label(&self) -> Option<String> {
        if self.sync_workspace.as_deref() != Some(self.library_source.workspace()) {
            return None;
        }
        if self.sync_failed {
            return Some(crate::ui::i18n::text(self.language, "Sync failed").into());
        }
        self.sync_progress
            .as_ref()
            .filter(|_| self.is_refreshing)
            .map(|progress| crate::ui::sync_status::progress_label(self.language, progress))
    }
}
