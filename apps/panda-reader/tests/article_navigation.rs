#[path = "../src/ui/article_list/navigation.rs"]
mod navigation;
#[path = "../src/ui/article_list/visibility.rs"]
mod visibility;

use navigation::{article_to_open, subscription_is_exhausted};
use panda_core::{ArticleSummary, Scope};
use std::sync::Arc;

fn article(id: i64, is_read: bool) -> ArticleSummary {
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
        is_read,
        is_starred: false,
        read_later: false,
        auto_translated_title: None,
        auto_translated_title_lang: None,
        auto_translated_title_source_hash: None,
    }
}

fn unread_scopes() -> [Scope; 3] {
    [
        Scope::Unread,
        Scope::UnreadFeed(1),
        Scope::UnreadFolder("News".into()),
    ]
}

#[test]
fn next_in_unread_views_takes_the_first_unread_in_display_order() {
    // IDs deliberately differ from display order. The selected article is in
    // the middle, and a newer unread article has arrived above it.
    let articles = vec![article(20, false), article(30, true), article(10, false)];
    for scope in unread_scopes() {
        for unread_only in [false, true] {
            assert_eq!(
                article_to_open(&articles, &scope, Some(30), 1, unread_only),
                Some(20)
            );
        }
    }
}

#[test]
fn next_skips_retained_read_rows_and_the_current_unread_article() {
    for scope in unread_scopes() {
        let articles = vec![article(1, true), article(2, true), article(3, false)];
        assert_eq!(
            article_to_open(&articles, &scope, Some(1), 1, false),
            Some(3)
        );
        // Auto-mark-on-open can be disabled or still waiting for article loading.
        let articles = vec![article(1, false), article(2, false)];
        assert_eq!(
            article_to_open(&articles, &scope, Some(1), 1, false),
            Some(2)
        );
        assert_eq!(
            article_to_open(&articles[..1], &scope, Some(1), 1, false),
            None
        );
    }
}

#[test]
fn next_starts_at_the_top_without_a_selection_or_after_snapshot_removes_it() {
    let articles = vec![article(1, true), article(2, false), article(3, false)];
    for current in [None, Some(99)] {
        for scope in unread_scopes() {
            assert_eq!(
                article_to_open(&articles, &scope, current, 1, false),
                Some(2)
            );
        }
    }
}

#[test]
fn unread_queue_continues_after_read_rows_are_pruned_and_pages_are_appended() {
    let mut articles = Arc::new(vec![article(1, true), article(2, false), article(3, false)]);
    let mut selected = Some(1);
    for expected in [2, 3] {
        let next = article_to_open(&articles, &Scope::Unread, selected, 1, false);
        assert_eq!(next, Some(expected));
        selected = next;
        visibility::hide_read_articles(&mut articles, &Scope::Unread, selected, |_| false);
        Arc::make_mut(&mut articles)
            .iter_mut()
            .find(|row| row.id == expected)
            .unwrap()
            .is_read = true;
    }
    assert_eq!(
        article_to_open(&articles, &Scope::Unread, selected, 1, false),
        None
    );
    Arc::make_mut(&mut articles).extend([article(4, false), article(5, false)]);
    assert_eq!(
        article_to_open(&articles, &Scope::Unread, selected, 1, false),
        Some(4)
    );
}

#[test]
fn all_and_saved_views_keep_sequential_navigation_in_both_directions() {
    let articles = vec![article(10, false), article(20, true), article(30, false)];
    for scope in [
        Scope::All,
        Scope::Starred,
        Scope::Later,
        Scope::Feed(1),
        Scope::Folder("News".into()),
    ] {
        assert_eq!(
            article_to_open(&articles, &scope, Some(20), 1, false),
            Some(30)
        );
        assert_eq!(
            article_to_open(&articles, &scope, Some(20), -1, false),
            Some(10)
        );
        assert_eq!(
            article_to_open(&articles, &scope, Some(10), 1, true),
            Some(30)
        );
        assert_eq!(
            article_to_open(&articles, &scope, Some(30), -1, true),
            Some(10)
        );
        assert_eq!(article_to_open(&articles, &scope, None, 1, false), Some(10));
        assert_eq!(
            article_to_open(&articles, &scope, None, -1, false),
            Some(30)
        );
        assert_eq!(article_to_open(&articles, &scope, Some(30), 1, false), None);
        assert_eq!(
            article_to_open(&articles, &scope, Some(10), -1, false),
            None
        );
    }
}

#[test]
fn previous_in_unread_views_still_moves_back_and_empty_lists_stop() {
    let articles = vec![article(1, false), article(2, true), article(3, true)];
    for scope in unread_scopes() {
        assert_eq!(
            article_to_open(&articles, &scope, Some(3), -1, false),
            Some(2)
        );
        assert_eq!(
            article_to_open(&articles, &scope, Some(3), -1, true),
            Some(1)
        );
        assert_eq!(article_to_open(&[], &scope, None, 1, false), None);
        assert_eq!(article_to_open(&articles, &scope, Some(1), 0, false), None);
    }
}

#[test]
fn empty_subscription_can_advance_but_reaching_the_last_normal_article_cannot() {
    assert!(subscription_is_exhausted(&[], &Scope::Feed(1), false));
    let articles = vec![article(1, true)];
    assert_eq!(
        article_to_open(&articles, &Scope::Feed(1), Some(1), 1, false),
        None
    );
    assert!(!subscription_is_exhausted(
        &articles,
        &Scope::Feed(1),
        false
    ));
    for scope in [
        Scope::All,
        Scope::Unread,
        Scope::Starred,
        Scope::Later,
        Scope::UnreadFolder("News".into()),
    ] {
        assert!(!subscription_is_exhausted(&[], &scope, false));
    }
}

#[test]
fn unread_subscription_advances_after_the_retained_current_article_is_read() {
    let read = vec![article(1, true)];
    assert!(subscription_is_exhausted(
        &read,
        &Scope::UnreadFeed(1),
        false
    ));
    assert!(subscription_is_exhausted(&[], &Scope::UnreadFeed(1), false));
    assert!(subscription_is_exhausted(&read, &Scope::Feed(1), true));
    let unread = vec![article(1, false)];
    // With mark-on-open disabled, the current unread article is still pending.
    assert!(!subscription_is_exhausted(
        &unread,
        &Scope::UnreadFeed(1),
        false
    ));
    let mixed = vec![article(1, true), article(2, false)];
    assert!(!subscription_is_exhausted(
        &mixed,
        &Scope::UnreadFeed(1),
        false
    ));
}
