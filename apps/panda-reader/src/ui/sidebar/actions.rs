use crate::app::preferences::LibrarySource;
use crate::services::favicon::{
    FAVICON_RETRY_DELAY, feed_host, feed_site_url, fetch_favicon, local_favicon_path,
};
use crate::ui::window::ReaderWindow;
use gpui_kit::*;
use panda_core::Feed;

impl ReaderWindow {
    pub(in crate::ui) fn cycle_subscription(
        &mut self,
        backwards: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sidebar = self.sidebar.read(cx);
        let scope = super::rows::cycle_subscription_scope(
            &sidebar.feeds,
            &sidebar.folder_order,
            &sidebar.collapsed_folders,
            &sidebar.selected_scope,
            backwards,
        );
        if let Some(scope) = scope {
            self.select_scope(scope, cx);
            self.focus_handle.focus(window, cx);
        }
    }

    pub(in crate::ui) fn select_subscription(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.reader_shortcuts_allowed(window, cx) {
            return;
        }
        let sidebar = self.sidebar.read(cx);
        let id = super::rows::sidebar_feed_at(
            &sidebar.feeds,
            &sidebar.folder_order,
            &sidebar.collapsed_folders,
            sidebar.selected_scope.is_unread(),
            index,
        );
        if let Some(id) = id {
            self.select_scope(panda_core::Scope::Feed(id), cx);
            self.focus_handle.focus(window, cx);
        }
    }

    pub(in crate::ui) fn unread_total(&self, cx: &App) -> i64 {
        self.sidebar
            .read(cx)
            .feeds
            .iter()
            .map(|feed| feed.unread)
            .sum()
    }

    pub(in crate::ui) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if cfg!(target_os = "macos") && !self.list.read(cx).sidebar_available {
            self.set_flash(self.t("Widen the window to show the sidebar"), cx);
            return;
        }
        self.preferences.sidebar_collapsed = !self.preferences.sidebar_collapsed;
        self.save_preferences();
        cx.notify();
    }

    pub(in crate::ui) fn toggle_folder_collapsed(&mut self, folder: &str, cx: &mut Context<Self>) {
        if let Some(index) = self
            .preferences
            .collapsed_folders
            .iter()
            .position(|name| name == folder)
        {
            self.preferences.collapsed_folders.remove(index);
        } else {
            self.preferences.collapsed_folders.push(folder.to_owned());
        }
        self.save_preferences();
        cx.notify();
    }

    pub(in crate::ui) fn set_sidebar_feeds(
        &mut self,
        source: LibrarySource,
        feeds: Vec<Feed>,
        cx: &mut Context<Self>,
    ) {
        let sidebar = self.sidebar.read(cx);
        if sidebar.feeds_source == Some(source)
            && super::rows::expand_folders_with_new_feeds(
                &mut self.preferences.collapsed_folders,
                &sidebar.feeds,
                &feeds,
            )
        {
            self.save_preferences();
        }
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.feeds = feeds;
            sidebar.feeds_source = Some(source);
            sidebar.collapsed_folders = self.preferences.collapsed_folders.clone();
            cx.notify();
        });
    }

    pub(in crate::ui) fn sync_folder_order(&mut self, folder_names: &[String]) {
        let mut order = self
            .preferences
            .folder_order
            .iter()
            .filter(|name| folder_names.iter().any(|n| n == *name))
            .cloned()
            .collect::<Vec<_>>();
        for name in folder_names {
            if !order.iter().any(|existing| existing == name) {
                order.push(name.clone());
            }
        }
        if order != self.preferences.folder_order {
            self.preferences.folder_order = order;
            self.save_preferences();
        }
    }

    pub(in crate::ui) fn sync_folder_order_from_feeds(&mut self, cx: &App) {
        let mut names = self
            .sidebar
            .read(cx)
            .feeds
            .iter()
            .filter_map(|feed| feed.folder.clone())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        self.sync_folder_order(&names);
    }

    pub(in crate::ui) fn reorder_folder_before(
        &mut self,
        dragged: &str,
        target: &str,
        cx: &mut Context<Self>,
    ) {
        if dragged == target || dragged.is_empty() || target.is_empty() {
            return;
        }
        self.sync_folder_order_from_feeds(cx);
        let order = &mut self.preferences.folder_order;
        let Some(from) = order.iter().position(|name| name == dragged) else {
            return;
        };
        order.remove(from);
        let Some(to) = order.iter().position(|name| name == target) else {
            order.push(dragged.to_owned());
            self.save_preferences();
            cx.notify();
            return;
        };
        order.insert(to, dragged.to_owned());
        self.save_preferences();
        cx.notify();
    }

    pub(in crate::ui) fn move_folder(
        &mut self,
        folder: &str,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let order = &mut self.preferences.folder_order;
        let Some(index) = order.iter().position(|name| name == folder) else {
            return;
        };
        let next = index as isize + delta;
        if next < 0 || next >= order.len() as isize {
            return;
        }
        order.swap(index, next as usize);
        self.save_preferences();
        cx.notify();
    }

    pub(in crate::ui) fn ensure_favicons(&mut self, cx: &mut Context<Self>) {
        let (feeds, icons_dir) = {
            let sidebar = self.sidebar.read(cx);
            (sidebar.feeds.clone(), sidebar.icons_dir.clone())
        };
        for feed in &feeds {
            let Some(host) = feed_host(feed.site_url.as_deref(), &feed.feed_url) else {
                continue;
            };
            // `.invalid` is reserved for examples and fixtures; never spend a request on it.
            if host == "invalid" || host.ends_with(".invalid") {
                continue;
            }
            if local_favicon_path(&icons_dir, &host).is_some() {
                continue;
            }
            if !self.sidebar.update(cx, |sidebar, _| {
                let now = std::time::Instant::now();
                if sidebar
                    .favicon_requested
                    .get(&host)
                    .is_some_and(|last| now.duration_since(*last) < FAVICON_RETRY_DELAY)
                {
                    return false;
                }
                sidebar.favicon_requested.insert(host.clone(), now);
                true
            }) {
                continue;
            }
            let Some(site_url) = feed_site_url(feed.site_url.as_deref(), &feed.feed_url) else {
                continue;
            };
            let icon_dir = icons_dir.clone();
            let weak = cx.entity().downgrade();
            let http_client = cx.http_client();
            cx.spawn(async move |_, cx| {
                let result = fetch_favicon(http_client, &host, site_url.as_str(), &icon_dir).await;
                if let Err(error) = result {
                    eprintln!("could not fetch feed icon for {host}: {error}");
                }
                let _ = weak.update(cx, |this, cx| {
                    this.sidebar.update(cx, |_, cx| cx.notify());
                    this.list.update(cx, |_, cx| cx.notify());
                    cx.notify();
                });
            })
            .detach();
        }
    }
}
