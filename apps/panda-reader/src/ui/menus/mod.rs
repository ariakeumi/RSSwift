//! AppKit menu bar integration. Window-local actions follow the focused reader.
mod catalog;

use crate::app::preferences::Language;
use crate::ui::{settings::SettingsPage, window::ReaderWindow};
pub(crate) use catalog::OpenMainWindow;
use catalog::*;
pub(in crate::ui) use catalog::{
    CloseWindow, HideApplication, HideOtherApplications, MenuAction, MenuState, MinimizeWindow,
    ToggleFullScreen,
};
use gpui_kit::*;

pub(crate) fn init(language: Language, cx: &mut App) {
    cx.on_action(|_: &HideApplication, cx| cx.hide());
    cx.on_action(|_: &HideOtherApplications, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApplications, cx| cx.unhide_other_apps());
    cx.set_menus(catalog::build(&MenuState::new(language)));
    crate::app::macos::register_system_menus(language);
}

impl ReaderWindow {
    pub(in crate::ui) fn sync_native_menus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let reader = self.reader.read(cx);
        let article = reader.article.as_ref();
        let summary = article.map(|article| &article.summary);
        let modal = self.editor.feed_id.is_some()
            || self.quote_poster.is_some()
            || self.settings.backup_password_prompt_open
            || reader.image_viewer_url.is_some();
        let layout = crate::app::window_chrome::mac_column_layout(
            window.viewport_size().width.as_f32(),
            self.preferences.sidebar_collapsed,
        );
        let state = MenuState {
            language: self.preferences.language,
            scope: self.list.read(cx).scope.clone(),
            reader_active: self.reader_shortcuts_allowed(window, cx) && !modal,
            has_article: article.is_some(),
            has_url: article.is_some_and(|article| article.url.is_some()),
            read: summary.is_some_and(|article| article.is_read),
            starred: summary.is_some_and(|article| article.is_starred),
            later: summary.is_some_and(|article| article.read_later),
            sidebar_collapsed: layout.sidebar_collapsed,
            sidebar_available: layout.sidebar_available,
            hide_images: self.preferences.hide_images,
            showing_translation: reader.showing_translation,
            is_extracting: reader.is_extracting,
            syncing: self.sidebar.read(cx).is_refreshing,
            local: self.preferences.library_source.provider().is_none(),
            has_feeds: !self.sidebar.read(cx).feeds.is_empty(),
            modal,
            checking_updates: matches!(self.update_status, crate::updater::UpdateStatus::Checking),
            fullscreen: window.is_fullscreen(),
        };
        if self.native_menu_state.as_ref() != Some(&state) {
            cx.set_menus(catalog::build(&state));
            crate::app::macos::register_system_menus(state.language);
            self.native_menu_state = Some(state);
        }
    }

    fn run_menu_action(
        &mut self,
        action: &MenuAction,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            MenuAction::ImportOpml => self.import_opml(cx),
            MenuAction::ExportOpml => self.export_opml(cx),
            MenuAction::CheckForUpdates => self.check_for_updates(cx),
            MenuAction::BackupSettings => {
                self.settings.open = true;
                self.settings.select_page(SettingsPage::Backup);
                self.settings.theme_picker_open = false;
                cx.notify();
            }
            MenuAction::ShareArticle => self.share_article(cx),
            MenuAction::Help => cx.open_url("https://yuhangch.github.io/panda-reader/"),
        }
    }

    pub(in crate::ui) fn native_menu_handlers(&self, view: Div, cx: &mut Context<Self>) -> Div {
        view.on_action(cx.listener(|this, action: &MenuAction, window, cx| {
            this.run_menu_action(action, window, cx)
        }))
        .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
        .on_action(cx.listener(|_, _: &MinimizeWindow, window, _| window.minimize_window()))
        .on_action(cx.listener(|_, _: &ZoomWindow, window, _| window.zoom_window()))
        .on_action(cx.listener(|_, _: &ToggleFullScreen, window, cx| {
            window.toggle_fullscreen();
            cx.notify();
        }))
    }
}
