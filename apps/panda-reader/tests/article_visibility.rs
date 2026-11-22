#[path = "../src/ui/article_list/visibility.rs"]
mod visibility;

use panda_core::{ArticleSummary, Scope};
use std::sync::Arc;
use visibility::ReadArticleRetention;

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

fn ids(articles: &[ArticleSummary]) -> Vec<i64> {
    articles.iter().map(|article| article.id).collect()
}

#[test]
fn unread_scopes_keep_the_three_most_recently_read_articles() {
    for scope in [
        Scope::Unread,
        Scope::UnreadFeed(1),
        Scope::UnreadFolder("News".into()),
    ] {
        // Reading order deliberately differs from list/date order.
        let mut articles = Arc::new((1..=6).map(|id| article(id, false)).collect::<Vec<_>>());
        let mut retention = ReadArticleRetention::default();
        for (id, retained) in [
            (4, vec![4]),
            (2, vec![2, 4]),
            (1, vec![1, 2, 4]),
            (5, vec![1, 2, 5]),
        ] {
            Arc::make_mut(&mut articles)
                .iter_mut()
                .find(|row| row.id == id)
                .unwrap()
                .is_read = true;
            retention.hide_read_articles(&mut articles, &scope, Some(id), |_| false);
            assert_eq!(
                articles
                    .iter()
                    .filter(|row| row.is_read)
                    .map(|row| row.id)
                    .collect::<Vec<_>>(),
                retained
            );
        }
        assert_eq!(ids(&articles), [1, 2, 3, 5, 6]);
        retention.hide_read_articles(&mut articles, &scope, Some(6), |_| false);
        assert_eq!(ids(&articles), [1, 2, 3, 5, 6]);
    }
}

#[test]
fn switching_in_all_and_saved_views_keeps_read_articles() {
    for scope in [
        Scope::All,
        Scope::Starred,
        Scope::Later,
        Scope::Feed(1),
        Scope::Folder("News".into()),
    ] {
        let mut articles = Arc::new((1..=5).map(|id| article(id, true)).collect::<Vec<_>>());
        ReadArticleRetention::default()
            .hide_read_articles(&mut articles, &scope, Some(2), |_| false);
        assert_eq!(ids(&articles), [1, 2, 3, 4, 5]);
    }
}

#[test]
fn disabled_auto_mark_or_marking_unread_keeps_the_previous_article() {
    let mut articles = Arc::new(vec![article(1, false), article(2, false)]);
    ReadArticleRetention::default().hide_read_articles(
        &mut articles,
        &Scope::Unread,
        Some(2),
        |_| false,
    );
    assert_eq!(ids(&articles), vec![1, 2]);
}

#[test]
fn pending_read_mark_waits_for_success_and_failure_restores_the_row() {
    let mut articles = Arc::new((1..=5).map(|id| article(id, true)).collect::<Vec<_>>());
    let mut retention = ReadArticleRetention::default();
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(5), |id| id == 1);
    assert_eq!(ids(&articles), [1, 3, 4, 5]);
    // A failed write restores unread before pending status is cleared.
    Arc::make_mut(&mut articles)[0].is_read = false;
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(5), |_| false);
    assert_eq!(ids(&articles), [1, 3, 4, 5]);
    // A successful write outside the recent three can now be hidden.
    let mut articles = Arc::new((1..=5).map(|id| article(id, true)).collect::<Vec<_>>());
    let mut retention = ReadArticleRetention::default();
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(5), |id| id == 1);
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(5), |_| false);
    assert_eq!(ids(&articles), [3, 4, 5]);
}

#[test]
fn historical_read_selection_returns_in_date_order_without_duplicates() {
    let mut newer = article(10, false);
    newer.published_at = Some("2026-10-30T12:00:00Z".into());
    let mut older = article(50, false);
    older.published_at = Some("2026-10-29T12:00:00Z".into());
    let mut selected = article(20, true);
    selected.published_at = newer.published_at.clone();
    let mut articles = Arc::new(vec![newer, older, article(5, false)]);
    let mut retention = ReadArticleRetention::default();
    assert_eq!(
        visibility::restore_article(&mut articles, &selected),
        Some(0)
    );
    assert_eq!(ids(&articles), [20, 10, 50, 5]);
    assert!(articles[0].is_read);
    assert_eq!(visibility::restore_article(&mut articles, &selected), None);
    assert_eq!(articles.len(), 4);
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(20), |_| false);
    assert_eq!(ids(&articles), [20, 10, 50, 5]);
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(10), |_| false);
    assert_eq!(ids(&articles), [20, 10, 50, 5]);
}

#[test]
fn revisiting_a_read_article_keeps_it_in_the_recent_three() {
    let mut articles = Arc::new((1..=5).map(|id| article(id, id <= 3)).collect::<Vec<_>>());
    let mut retention = ReadArticleRetention::default();
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(3), |_| false);
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(1), |_| false);
    Arc::make_mut(&mut articles)[3].is_read = true;
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(4), |_| false);
    assert_eq!(ids(&articles), [1, 3, 4, 5]);
}

#[test]
fn unread_snapshot_restores_recent_rows_with_current_titles_and_no_duplicates() {
    let mut articles = Arc::new(
        (1..=4)
            .rev()
            .map(|id| article(id, id > 1))
            .collect::<Vec<_>>(),
    );
    let mut retention = ReadArticleRetention::default();
    retention.hide_read_articles(&mut articles, &Scope::Unread, Some(2), |_| false);
    Arc::make_mut(&mut articles)[0].title = "Translated title".into();
    let mut refreshed = Arc::new(vec![article(5, false), article(1, false)]);
    retention.restore_articles(&mut refreshed, &articles);
    assert_eq!(ids(&refreshed), [5, 4, 3, 2, 1]);
    assert_eq!(refreshed[1].title, "Translated title");
    retention.restore_articles(&mut refreshed, &articles);
    assert_eq!(refreshed.len(), 5);

    // Marking a retained row unread removes it from retention, so a subsequent
    // snapshot cannot resurrect it as read or keep it after a search change.
    Arc::make_mut(&mut refreshed)[1].is_read = false;
    retention.hide_read_articles(&mut refreshed, &Scope::Unread, Some(2), |_| false);
    let mut next = Arc::new(vec![
        article(5, false),
        article(4, false),
        article(1, false),
    ]);
    retention.restore_articles(&mut next, &refreshed);
    assert!(!next.iter().find(|row| row.id == 4).unwrap().is_read);
    retention.clear();
    let mut changed_search = Arc::new(vec![article(9, false)]);
    retention.restore_articles(&mut changed_search, &next);
    assert_eq!(ids(&changed_search), [9]);
}
