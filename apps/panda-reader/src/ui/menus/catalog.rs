//! macOS application menu definitions; all actions reuse the reader's command path.
use crate::app::preferences::Language;
use crate::ui::commands::{CommandKind, keymap};
use crate::ui::i18n;
use gpui_kit::component::input;
use gpui_kit::*;
use panda_core::Scope;

actions!(
    panda_reader,
    [
        HideApplication,
        HideOtherApplications,
        ShowAllApplications,
        OpenMainWindow,
        CloseWindow,
        MinimizeWindow,
        ZoomWindow,
        ToggleFullScreen
    ]
);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = panda_reader, no_json)]
pub(crate) enum MenuAction {
    ImportOpml,
    ExportOpml,
    CheckForUpdates,
    BackupSettings,
    ShareArticle,
    Help,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MenuState {
    pub language: Language,
    pub scope: Scope,
    pub reader_active: bool,
    pub has_article: bool,
    pub has_url: bool,
    pub read: bool,
    pub starred: bool,
    pub later: bool,
    pub sidebar_collapsed: bool,
    pub sidebar_available: bool,
    pub hide_images: bool,
    pub showing_translation: bool,
    pub is_extracting: bool,
    pub syncing: bool,
    pub local: bool,
    pub has_feeds: bool,
    pub modal: bool,
    pub checking_updates: bool,
    pub fullscreen: bool,
}

impl MenuState {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            scope: Scope::All,
            reader_active: false,
            has_article: false,
            has_url: false,
            read: false,
            starred: false,
            later: false,
            sidebar_collapsed: false,
            sidebar_available: true,
            hide_images: false,
            showing_translation: false,
            is_extracting: false,
            syncing: false,
            local: true,
            has_feeds: false,
            modal: false,
            checking_updates: false,
            fullscreen: false,
        }
    }
}

fn command(language: Language, title: &'static str, kind: CommandKind) -> MenuItem {
    let title = i18n::text(language, title);
    // The same action types as the keymap let AppKit display their actual shortcuts.
    match kind {
        CommandKind::OpenSettings => MenuItem::action(title, keymap::OpenSettings),
        CommandKind::AddFeed => MenuItem::action(title, keymap::AddFeed),
        CommandKind::Refresh => MenuItem::action(title, keymap::RefreshFeeds),
        CommandKind::ForceRefreshArticle => MenuItem::action(title, keymap::ForceRefreshArticle),
        CommandKind::FocusSearch => MenuItem::action(title, keymap::FocusSearch),
        CommandKind::ToggleSidebar => MenuItem::action(title, keymap::ToggleSidebar),
        CommandKind::NextArticle => MenuItem::action(title, keymap::NextArticle),
        CommandKind::PreviousArticle => MenuItem::action(title, keymap::PreviousArticle),
        CommandKind::TogglePalette => MenuItem::action(title, keymap::TogglePalette),
        CommandKind::ShowKeyboardShortcuts => {
            MenuItem::action(title, keymap::ShowKeyboardShortcuts)
        }
        _ => MenuItem::action(title, keymap::RunCommand(kind)),
    }
}

pub(crate) fn build(state: &MenuState) -> Vec<Menu> {
    let language = state.language;
    let t = |text| i18n::text(language, text);
    let item = |title, kind| command(language, title, kind);
    let article = state.reader_active && state.has_article;
    let url = article && state.has_url;
    let mut menus = vec![
        Menu::new("RSSwift").items([
            item("About RSSwift", CommandKind::OpenAbout),
            MenuItem::action(t("Check for updates…"), MenuAction::CheckForUpdates)
                .disabled(state.checking_updates),
            MenuItem::separator(),
            item("Settings…", CommandKind::OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(t("Services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(t("Hide RSSwift"), HideApplication),
            MenuItem::action(t("Hide Others"), HideOtherApplications),
            MenuItem::action(t("Show All"), ShowAllApplications),
            MenuItem::separator(),
            MenuItem::action(t("Quit RSSwift"), keymap::Quit),
        ]),
        Menu::new(t("File")).items([
            item("Add feed…", CommandKind::AddFeed).disabled(state.modal),
            MenuItem::separator(),
            MenuItem::action(t("Import OPML…"), MenuAction::ImportOpml)
                .disabled(!state.local || state.modal),
            MenuItem::action(t("Export OPML…"), MenuAction::ExportOpml)
                .disabled(!state.has_feeds || state.modal),
            MenuItem::action(t("Backups…"), MenuAction::BackupSettings).disabled(state.modal),
            MenuItem::separator(),
            MenuItem::action(t("Close Window"), CloseWindow),
        ]),
        Menu::new(t("Edit")).items([
            MenuItem::os_action(t("Undo"), input::Undo, OsAction::Undo),
            MenuItem::os_action(t("Redo"), input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(t("Cut"), input::Cut, OsAction::Cut),
            MenuItem::os_action(t("Copy"), input::Copy, OsAction::Copy),
            MenuItem::os_action(t("Paste"), input::Paste, OsAction::Paste),
            MenuItem::os_action(t("Select All"), input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            item("Find…", CommandKind::FocusSearch).disabled(state.modal),
        ]),
        Menu::new(t("View")).items([
            item("All Articles", CommandKind::GoAll)
                .checked(state.scope == Scope::All)
                .disabled(state.modal),
            item("Unread", CommandKind::GoUnread)
                .checked(state.scope.is_unread())
                .disabled(state.modal),
            item("Starred", CommandKind::GoStarred)
                .checked(state.scope == Scope::Starred)
                .disabled(state.modal),
            item("Read Later", CommandKind::GoLater)
                .checked(state.scope == Scope::Later)
                .disabled(state.modal),
            MenuItem::separator(),
            item(
                if state.sidebar_collapsed {
                    "Show Sidebar"
                } else {
                    "Hide Sidebar"
                },
                CommandKind::ToggleSidebar,
            )
            .disabled(!state.reader_active || !state.sidebar_available),
            item("Hide images", CommandKind::ToggleHideImages)
                .checked(state.hide_images)
                .disabled(!state.reader_active),
            MenuItem::separator(),
            item("Appearance…", CommandKind::OpenAppearance).disabled(state.modal),
            item("Reading Settings…", CommandKind::OpenReading).disabled(state.modal),
            item("Command Palette", CommandKind::TogglePalette).disabled(state.modal),
            MenuItem::separator(),
            MenuItem::action(
                t(if state.fullscreen {
                    "Exit Full Screen"
                } else {
                    "Enter Full Screen"
                }),
                ToggleFullScreen,
            ),
        ]),
        Menu::new(t("Article")).items([
            item("Previous article", CommandKind::PreviousArticle).disabled(!state.reader_active),
            item("Next article", CommandKind::NextArticle).disabled(!state.reader_active),
            item("Previous unread", CommandKind::PreviousUnread).disabled(!state.reader_active),
            item("Next unread", CommandKind::NextUnread).disabled(!state.reader_active),
            MenuItem::separator(),
            item(
                if state.read {
                    "Mark as unread"
                } else {
                    "Mark as read"
                },
                CommandKind::ToggleRead,
            )
            .disabled(!article),
            item("Star", CommandKind::ToggleStar)
                .checked(state.starred)
                .disabled(!article),
            item("Read Later", CommandKind::ToggleLater)
                .checked(state.later)
                .disabled(!article),
            MenuItem::separator(),
            item("Extract full text", CommandKind::ExtractFullText)
                .disabled(!url || state.is_extracting),
            item("Re-fetch current article", CommandKind::ForceRefreshArticle)
                .disabled(!url || state.is_extracting),
            item("Translate", CommandKind::Translate)
                .checked(state.showing_translation)
                .disabled(!article),
            MenuItem::separator(),
            item("Open original", CommandKind::OpenOriginal).disabled(!url),
            item("Copy link", CommandKind::CopyLink).disabled(!url),
            item("Copy title", CommandKind::CopyTitle).disabled(!article),
            MenuItem::action(t("Share link"), MenuAction::ShareArticle).disabled(!url),
        ]),
        Menu::new(t("Subscriptions")).items([
            item("Refresh feeds", CommandKind::Refresh).disabled(state.syncing || state.modal),
            item("Mark all as read", CommandKind::MarkAllRead)
                .disabled(!state.reader_active || !state.has_feeds),
            item("Load more articles", CommandKind::LoadMoreArticles)
                .disabled(!state.reader_active),
            MenuItem::separator(),
            item("Manage Subscriptions…", CommandKind::OpenSettings).disabled(state.modal),
        ]),
        Menu::new(t("Window")).items([
            MenuItem::action(t("Minimize"), MinimizeWindow),
            MenuItem::action(t("Zoom"), ZoomWindow),
            MenuItem::separator(),
            MenuItem::action(t("RSSwift Window"), OpenMainWindow),
        ]),
        Menu::new(t("Help")).items([
            MenuItem::action(t("RSSwift Help"), MenuAction::Help),
            item("Keyboard shortcuts", CommandKind::ShowKeyboardShortcuts),
        ]),
    ];
    // GPUI's AppKit delegate validates action availability when opening a menu,
    // which overrides NSMenuItem's initial enabled flag. An unavailable action
    // must therefore have no registered handler, rather than just disabled=true.
    for menu in &mut menus {
        for item in &mut menu.items {
            if let MenuItem::Action {
                disabled: true,
                action,
                ..
            } = item
            {
                *action = Box::new(NoAction);
            }
        }
    }
    menus
}
