// Exercise the production confirmation flow without the desktop test harness.
#![allow(dead_code)]

#[path = "../src/app/preferences.rs"]
mod preferences;

mod app {
    pub(crate) use crate::preferences;
}

mod ui {
    pub mod window {
        use crate::preferences::{Language, LibrarySource};
        use gpui_kit::{AppContext as _, Context, Entity, IntoElement, Render, Window, div};
        use panda_core::Feed;

        pub struct Sidebar {
            pub feeds: Vec<Feed>,
        }

        pub struct Settings {
            pub library_source: LibrarySource,
            pub open: bool,
        }

        pub struct ReaderWindow {
            pub sidebar: Entity<Sidebar>,
            pub settings: Settings,
            pub removed: Vec<i64>,
        }

        impl ReaderWindow {
            pub fn new(cx: &mut Context<Self>) -> Self {
                Self {
                    sidebar: cx.new(|_| Sidebar {
                        feeds: vec![Feed {
                            id: 42,
                            title: "Example feed".into(),
                            feed_url: "https://example.com/feed".into(),
                            site_url: None,
                            folder: None,
                            unread: 3,
                            last_error: None,
                            auto_translate_titles: false,
                            auto_extract_full_text: None,
                            auto_translate: false,
                        }],
                    }),
                    settings: Settings {
                        library_source: LibrarySource::Local,
                        open: false,
                    },
                    removed: Vec::new(),
                }
            }

            pub(in crate::ui) fn t(&self, english: &'static str) -> &'static str {
                super::i18n::text(Language::ZhCn, english)
            }

            pub(in crate::ui) fn remove_feed(&mut self, id: i64, _: &mut Context<Self>) {
                self.removed.push(id);
            }
        }

        impl Render for ReaderWindow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }
    }

    mod i18n {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui/i18n.rs"));
    }

    mod removal {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/ui/subscriptions/removal.rs"
        ));
    }
    mod tests {
        use super::window::ReaderWindow;
        use crate::preferences::LibrarySource;
        use gpui_kit::TestAppContext;

        #[gpui::test]
        fn sidebar_removal_requires_confirmation_and_keeps_settings_closed(
            cx: &mut TestAppContext,
        ) {
            let (reader, cx) = cx.add_window_view(|_, cx| ReaderWindow::new(cx));
            reader.update_in(cx, |reader, window, cx| {
                reader.confirm_remove_feed(42, window, cx);
                assert!(!reader.settings.open);
                assert!(reader.removed.is_empty());
            });
            let (title, detail) = cx.pending_prompt().expect("removal confirmation");
            assert_eq!(title, "移除订阅");
            assert!(detail.contains("Example feed"));
            assert!(detail.contains("缓存文章"));
            cx.simulate_prompt_answer("取消");
            cx.run_until_parked();
            reader.read_with(cx, |reader, _| {
                assert!(reader.removed.is_empty());
                assert!(!reader.settings.open);
            });

            reader.update_in(cx, |reader, window, cx| {
                reader.confirm_remove_feed(42, window, cx);
            });
            cx.simulate_prompt_answer("确认移除");
            cx.run_until_parked();
            reader.read_with(cx, |reader, _| {
                assert_eq!(reader.removed, vec![42]);
                assert!(!reader.settings.open);
            });
        }

        #[gpui::test]
        fn confirmation_cannot_remove_a_feed_from_a_different_source(cx: &mut TestAppContext) {
            let (reader, cx) = cx.add_window_view(|_, cx| ReaderWindow::new(cx));
            reader.update_in(cx, |reader, window, cx| {
                reader.confirm_remove_feed(42, window, cx);
                // Another source can contain the same feed ID.
                reader.settings.library_source = LibrarySource::Miniflux;
            });
            cx.simulate_prompt_answer("确认移除");
            cx.run_until_parked();
            reader.read_with(cx, |reader, _| assert!(reader.removed.is_empty()));
        }
        #[gpui::test]
        fn missing_or_disappearing_feeds_are_not_removed(cx: &mut TestAppContext) {
            let (reader, cx) = cx.add_window_view(|_, cx| ReaderWindow::new(cx));
            reader.update_in(cx, |reader, window, cx| {
                reader.confirm_remove_feed(99, window, cx);
            });
            assert!(!cx.has_pending_prompt());
            reader.update_in(cx, |reader, window, cx| {
                reader.confirm_remove_feed(42, window, cx);
                reader
                    .sidebar
                    .update(cx, |sidebar, _| sidebar.feeds.clear());
            });
            cx.simulate_prompt_answer("确认移除");
            cx.run_until_parked();
            reader.read_with(cx, |reader, _| assert!(reader.removed.is_empty()));
        }
    }
}
