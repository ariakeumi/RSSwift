#[path = "../src/ui/article_list/motion.rs"]
mod motion;
#[path = "../src/ui/article_list/navigation.rs"]
mod navigation;
#[allow(dead_code)]
#[path = "../src/ui/article_list/visibility.rs"]
mod visibility;

use navigation::{ArticleHistory, article_to_open, subscription_is_exhausted};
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
    let mut retention = visibility::ReadArticleRetention::default();
    let mut selected = Some(1);
    for expected in [2, 3] {
        let next = article_to_open(&articles, &Scope::Unread, selected, 1, false);
        assert_eq!(next, Some(expected));
        selected = next;
        retention.hide_read_articles(&mut articles, &Scope::Unread, selected, |_| false);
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
fn previous_reopens_read_articles_after_unread_rows_disappear() {
    for scope in unread_scopes() {
        let mut articles = Arc::new(vec![
            article(20, false),
            article(30, false),
            article(10, false),
            article(50, false),
            article(40, false),
        ]);
        let mut retention = visibility::ReadArticleRetention::default();
        let mut history = ArticleHistory::default();
        let mut selected = None;
        for expected in [20, 30, 10, 50, 40] {
            if let Some(current) = articles.iter().find(|row| Some(row.id) == selected) {
                history.remember(current);
            }
            selected = article_to_open(&articles, &scope, selected, 1, false);
            assert_eq!(selected, Some(expected));
            history.record(expected);
            retention.hide_read_articles(&mut articles, &scope, selected, |_| false);
            Arc::make_mut(&mut articles)
                .iter_mut()
                .find(|row| row.id == expected)
                .unwrap()
                .is_read = true;
            history.remember(articles.iter().find(|row| row.id == expected).unwrap());
            retention.hide_read_articles(&mut articles, &scope, selected, |_| false);
        }
        assert_eq!(articles.len(), 3);
        // Previous unread still stops; Previous article can revisit removed rows.
        assert_eq!(article_to_open(&articles, &scope, selected, -1, true), None);
        for expected in [50, 10, 30, 20] {
            selected = history.previous(selected);
            assert_eq!(selected, Some(expected));
            // Opening a historical article must not add a duplicate or loop.
            history.record(expected);
            let summary = history.summary(expected).unwrap();
            assert!(summary.is_read);
            visibility::restore_article(&mut articles, summary);
            retention.hide_read_articles(&mut articles, &scope, selected, |_| false);
            assert!(articles.iter().any(|row| row.id == expected && row.is_read));
        }
        assert_eq!(history.previous(selected), None);
        // Forward navigation replays the read history before resuming the queue.
        Arc::make_mut(&mut articles).push(article(60, false));
        for expected in [30, 10, 50, 40, 60] {
            selected = history.article_to_open(&articles, &scope, selected, 1, false);
            assert_eq!(selected, Some(expected));
            history.record(expected);
        }
    }
}

#[test]
fn next_after_previous_returns_to_the_read_article_and_restores_its_row() {
    for scope in unread_scopes() {
        let mut history = ArticleHistory::default();
        for id in [1, 2] {
            history.record(id);
            history.remember(&article(id, true));
        }
        let mut articles = Arc::new(vec![article(2, true), article(3, false)]);
        let mut retention = visibility::ReadArticleRetention::default();
        let mut selected = Some(2);
        for expected in [1, 2, 1, 2] {
            let delta = if expected == 1 { -1 } else { 1 };
            selected = history.article_to_open(&articles, &scope, selected, delta, false);
            assert_eq!(selected, Some(expected));
            history.record(expected);
            visibility::restore_article(&mut articles, history.summary(expected).unwrap());
            retention.hide_read_articles(&mut articles, &scope, selected, |_| false);
            assert_eq!(articles.iter().filter(|row| row.id == expected).count(), 1);
            assert!(
                articles
                    .iter()
                    .find(|row| row.id == expected)
                    .unwrap()
                    .is_read
            );
        }
        assert_eq!(
            history.article_to_open(&articles, &scope, selected, 1, false),
            Some(3)
        );
    }
}

#[test]
fn forward_history_works_without_unread_rows_or_a_loaded_snapshot() {
    for scope in unread_scopes() {
        let mut history = ArticleHistory::default();
        history.record(1);
        history.record(2);
        assert_eq!(
            history.article_to_open(&[], &scope, Some(2), -1, false),
            Some(1)
        );
        history.record(1);
        assert_eq!(
            history.article_to_open(&[], &scope, Some(1), 1, false),
            Some(2)
        );
        history.record(2);
        assert_eq!(
            history.article_to_open(&[], &scope, Some(2), 1, false),
            None
        );
    }
}

#[test]
fn unread_commands_bypass_history_and_new_selections_replace_the_forward_branch() {
    let mut history = ArticleHistory::default();
    history.record(1);
    history.record(2);
    assert_eq!(history.previous(Some(2)), Some(1));
    history.record(1);
    let articles = vec![article(1, true), article(3, false)];
    assert_eq!(
        history.article_to_open(&articles, &Scope::Unread, Some(1), 1, true),
        Some(3)
    );
    assert_eq!(
        history.article_to_open(&articles, &Scope::Unread, Some(1), -1, true),
        None
    );
    assert_eq!(
        history.article_to_open(&articles, &Scope::All, Some(1), 1, false),
        Some(3)
    );
    assert_eq!(history.current(), Some(1));
    // Following an explicit unread command or clicking another article starts
    // a new branch, so forward navigation must not reopen the abandoned article.
    history.record(3);
    assert_eq!(history.previous(Some(3)), Some(1));
    history.record(1);
    assert_eq!(history.next(Some(1)), Some(3));
    assert_eq!(history.next(Some(3)), None);
    assert_eq!(history.next(Some(99)), None);
}

#[test]
fn reading_history_handles_reopens_new_branches_and_list_changes() {
    let mut history = ArticleHistory::default();
    assert_eq!(history.previous(None), None);
    history.record(1);
    history.remember(&article(1, false));
    history.remember(&article(1, true));
    assert!(history.summary(1).unwrap().is_read);
    history.record(1);
    assert_eq!(history.previous(Some(1)), None);
    history.record(2);
    history.record(3);
    assert_eq!(history.previous(Some(99)), None);
    assert_eq!(history.previous(Some(3)), Some(2));
    history.record(2);
    history.record(4);
    assert_eq!(history.previous(Some(4)), Some(2));
    assert_eq!(history.previous(Some(2)), Some(1));
    history.clear();
    assert!(history.summary(1).is_none());
    assert_eq!(history.current(), None);
    history.record(5);
    assert_eq!(history.previous(Some(5)), None);
}

#[test]
fn list_motion_fades_restored_rows_and_keeps_repeated_navigation_continuous() {
    use std::time::Instant;
    let now = Instant::now();
    let before = vec![article(10, false), article(20, false)];
    let after = vec![article(30, true), article(10, false), article(20, false)];
    let mut motion = motion::ListMotion::default();
    motion.retarget(&before, &after, now);
    assert_eq!(motion.sample(30, now), (-0.12, 0.));
    assert_eq!(motion.sample(10, now), (-1., 1.));
    let halfway = now + motion::DURATION / 2;
    let (offset, opacity) = motion.sample(30, halfway);
    assert!(offset > -0.12 && offset < 0.);
    assert!(opacity > 0. && opacity < 1.);
    let position = 1. + motion.sample(10, halfway).0;
    let next = vec![
        article(40, true),
        article(30, true),
        article(10, false),
        article(20, false),
    ];
    motion.retarget(&after, &next, halfway);
    assert!((2. + motion.sample(10, halfway).0 - position).abs() < 0.0001);
    assert_eq!(motion.sample(30, halfway).1, opacity);
    let end = halfway + motion::DURATION;
    assert!(!motion.finish(end, false));
    assert_eq!(motion.sample(40, end), (0., 1.));
    motion.retarget(&next, &after, end);
    assert!(!motion.finish(end, true));
    assert_eq!(motion.sample(10, end), (0., 1.));
}

#[test]
fn automatic_scroll_settles_respects_reduced_motion_and_yields_to_user_input() {
    use std::time::Instant;
    let now = Instant::now();
    let mut scroll = motion::ScrollMotion::new(-500., -100., now);
    let (offset, active) = scroll
        .advance(-500., now + motion::DURATION / 2, false)
        .unwrap();
    assert!(offset > -500. && offset < -100. && active);
    assert!(
        scroll
            .advance(offset - 20., now + motion::DURATION / 2, false)
            .is_none()
    );
    let mut scroll = motion::ScrollMotion::new(-500., -100., now);
    assert_eq!(
        scroll.advance(-500., now + motion::DURATION, false),
        Some((-100., false))
    );
    let mut scroll = motion::ScrollMotion::new(-500., -100., now);
    assert_eq!(scroll.advance(-500., now, true), Some((-100., false)));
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
