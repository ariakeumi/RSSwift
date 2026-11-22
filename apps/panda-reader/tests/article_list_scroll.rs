#![allow(dead_code)]

use gpui_kit::{
    Context, FocusHandle, IntoElement, KeyBinding, Render, TestAppContext, UniformListScrollHandle,
    Window, actions, div, point, prelude::*, px, uniform_list,
};
use panda_core::{ArticleSummary, Scope};
use std::{sync::Arc, time::Instant};

actions!(article_list_scroll_test, [NextUnread]);

#[path = "../src/ui"]
mod ui {
    pub mod article_list {
        #[path = "motion.rs"]
        pub mod motion;
        #[path = "navigation.rs"]
        pub mod navigation;
        #[path = "scroll.rs"]
        mod scroll;
        #[path = "visibility.rs"]
        pub mod visibility;

        use super::super::*;

        pub struct ArticleList {
            pub articles: Arc<Vec<ArticleSummary>>,
            pub selected_article: Option<i64>,
            pub scroll: UniformListScrollHandle,
            pub font_size: f32,
            pub viewport_height: f32,
            row_motion: motion::ListMotion,
            scroll_motion: Option<motion::ScrollMotion>,
            pub history: navigation::ArticleHistory,
            pub retention: visibility::ReadArticleRetention,
            pub focus: FocusHandle,
        }

        impl ArticleList {
            pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Self {
                    articles: Arc::new((1..=20).map(article).collect()),
                    selected_article: Some(1),
                    scroll: UniformListScrollHandle::new(),
                    font_size: 15.,
                    viewport_height: if cfg!(target_os = "macos") {
                        432.
                    } else {
                        240.
                    },
                    row_motion: Default::default(),
                    scroll_motion: None,
                    history: Default::default(),
                    retention: Default::default(),
                    focus,
                }
            }

            pub fn mark_selected_read(&mut self) {
                let before = self.articles.clone();
                Arc::make_mut(&mut self.articles)
                    .iter_mut()
                    .find(|row| Some(row.id) == self.selected_article)
                    .unwrap()
                    .is_read = true;
                self.retention.hide_read_articles(
                    &mut self.articles,
                    &Scope::Unread,
                    self.selected_article,
                    |_| false,
                );
                self.retarget_rows(&before);
            }

            pub fn settle_scroll(&mut self) {
                if let Some(mut motion) = self.scroll_motion.take() {
                    let scroll = &self.scroll.0.borrow().base_handle;
                    if let Some((offset, _)) = motion.advance(
                        scroll.offset().y.as_f32(),
                        Instant::now() + motion::DURATION,
                        false,
                    ) {
                        scroll.set_offset(point(px(0.), px(offset)));
                    }
                }
            }

            pub fn reset_scroll(&mut self) {
                self.reset_navigation_motion();
            }
        }

        impl Render for ArticleList {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.animate_navigation(window, cx);
                let height = self.row_height();
                div()
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &NextUnread, _, cx| {
                        let id = this
                            .history
                            .article_to_open(
                                &this.articles,
                                &Scope::Unread,
                                this.selected_article,
                                1,
                                true,
                            )
                            .unwrap();
                        this.selected_article = Some(id);
                        this.history.record(id);
                        this.reveal_article(id);
                        cx.notify();
                    }))
                    .child(
                        uniform_list("articles", self.articles.len(), move |range, _, _| {
                            range
                                .map(|_| div().h(px(height)).into_any_element())
                                .collect()
                        })
                        .track_scroll(&self.scroll)
                        .w(px(320.))
                        .h(px(self.viewport_height)),
                    )
            }
        }
    }
}

use ui::article_list::ArticleList;

fn article(id: i64) -> ArticleSummary {
    ArticleSummary {
        id,
        feed_id: 1,
        feed_title: "Feed".into(),
        feed_language: None,
        feed_auto_translate_titles: false,
        title_is_future: false,
        title: format!("Article {id}"),
        url: None,
        author: None,
        snippet: String::new(),
        published_at: None,
        is_read: false,
        is_starred: false,
        read_later: false,
        auto_translated_title: None,
        auto_translated_title_lang: None,
        auto_translated_title_source_hash: None,
    }
}

fn assert_selected_visible(list: &ArticleList) {
    let scroll = list.scroll.0.borrow();
    let measured = scroll.last_item_size.unwrap();
    let height = measured.contents.height.as_f32() / list.articles.len() as f32;
    let index = list
        .articles
        .iter()
        .position(|row| Some(row.id) == list.selected_article)
        .unwrap();
    let top = index as f32 * height + scroll.base_handle.offset().y.as_f32();
    assert!(top >= -0.1, "selected article starts above viewport: {top}");
    assert!(
        top + height <= measured.item.height.as_f32() + 0.1,
        "selected article ends below viewport: {}",
        top + height
    );
}

#[gpui::test]
fn next_unread_keeps_an_already_visible_article_in_place(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new("j", NextUnread, None)]));
    let (list, cx) = cx.add_window_view(ArticleList::new);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_keystrokes("j");
    list.update(cx, |list, _| list.settle_scroll());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| {
        let list = list.read(cx);
        assert_eq!(list.selected_article, Some(2));
        assert_eq!(list.scroll.0.borrow().base_handle.offset().y, px(0.));
    });
}

#[gpui::test]
fn read_retention_retargets_a_scroll_after_the_selected_row_moves(cx: &mut TestAppContext) {
    let (list, cx) = cx.add_window_view(ArticleList::new);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let height = list.update(cx, |list, _| {
        for id in 1..=3 {
            list.selected_article = Some(id);
            list.mark_selected_read();
        }
        let height = list
            .scroll
            .0
            .borrow()
            .last_item_size
            .unwrap()
            .contents
            .height
            .as_f32()
            / 20.;
        list.scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(-10. * height)));
        height
    });
    cx.dispatch_action(NextUnread);
    list.update(cx, |list, _| {
        assert_eq!(list.selected_article, Some(4));
        // The service marks article 4 read while its upward scroll is running,
        // pruning article 1 and moving the target from index 3 to index 2.
        list.mark_selected_read();
        list.settle_scroll();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| {
        let list = list.read(cx);
        assert_eq!(list.articles.iter().filter(|row| row.is_read).count(), 3);
        assert_eq!(
            list.scroll.0.borrow().base_handle.offset().y,
            px(-2. * height)
        );
        assert_selected_visible(list);
    });
}

#[gpui::test]
fn pruning_the_last_page_clamps_the_offset_when_three_rows_remain(cx: &mut TestAppContext) {
    let (list, cx) = cx.add_window_view(|window, cx| {
        let mut list = ArticleList::new(window, cx);
        list.articles = Arc::new((1..=4).map(article).collect());
        for id in 1..=3 {
            list.selected_article = Some(id);
            list.mark_selected_read();
        }
        list
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.dispatch_action(NextUnread);
    list.update(cx, |list, _| list.settle_scroll());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    list.update(cx, |list, _| {
        list.mark_selected_read();
        list.settle_scroll();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| {
        let list = list.read(cx);
        assert_eq!(list.articles.len(), 3);
        assert_eq!(list.scroll.0.borrow().base_handle.offset().y, px(0.));
        assert_selected_visible(list);
    });
}

#[gpui::test]
fn repeated_next_unread_keeps_the_selection_visible_at_different_font_sizes(
    cx: &mut TestAppContext,
) {
    let (list, cx) = cx.add_window_view(ArticleList::new);
    for font_size in [12., 15., 24.] {
        list.update(cx, |list, _| {
            list.articles = Arc::new((1..=20).map(article).collect());
            list.selected_article = Some(1);
            list.font_size = font_size;
            list.history.clear();
            list.retention.clear();
            list.reset_scroll();
            list.scroll
                .0
                .borrow()
                .base_handle
                .set_offset(point(px(0.), px(0.)));
            list.mark_selected_read();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for id in 2..=12 {
            cx.dispatch_action(NextUnread);
            list.update(cx, |list, _| {
                assert_eq!(list.selected_article, Some(id));
                list.mark_selected_read();
                list.settle_scroll();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|_, cx| assert_selected_visible(list.read(cx)));
        }
    }
}
