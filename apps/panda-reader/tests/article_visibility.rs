#[path = "../src/ui/article_list/visibility.rs"]
mod visibility;

use panda_core::{ArticleSummary, Scope};
use std::sync::Arc;
use visibility::hide_read_articles;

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
fn read_article_stays_until_selection_moves_then_disappears_in_every_unread_scope() {
    for scope in [
        Scope::Unread,
        Scope::UnreadFeed(1),
        Scope::UnreadFolder("News".into()),
    ] {
        let mut articles = Arc::new(vec![article(1, true), article(2, false), article(3, false)]);
        hide_read_articles(&mut articles, &scope, Some(1), |_| false);
        assert_eq!(ids(&articles), vec![1, 2, 3]);
        hide_read_articles(&mut articles, &scope, Some(2), |_| false);
        assert_eq!(ids(&articles), vec![2, 3]);
        Arc::make_mut(&mut articles)[0].is_read = true;
        hide_read_articles(&mut articles, &scope, Some(2), |_| false);
        assert_eq!(ids(&articles), vec![2, 3]);
        hide_read_articles(&mut articles, &scope, Some(3), |_| false);
        assert_eq!(ids(&articles), vec![3]);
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
        let mut articles = Arc::new(vec![article(1, true), article(2, false)]);
        hide_read_articles(&mut articles, &scope, Some(2), |_| false);
        assert_eq!(ids(&articles), vec![1, 2]);
    }
}

#[test]
fn disabled_auto_mark_or_marking_unread_keeps_the_previous_article() {
    let mut articles = Arc::new(vec![article(1, false), article(2, false)]);
    hide_read_articles(&mut articles, &Scope::Unread, Some(2), |_| false);
    assert_eq!(ids(&articles), vec![1, 2]);
}

#[test]
fn pending_read_mark_waits_for_success_and_failure_restores_the_row() {
    let mut articles = Arc::new(vec![article(1, true), article(2, false)]);
    hide_read_articles(&mut articles, &Scope::Unread, Some(2), |id| id == 1);
    assert_eq!(ids(&articles), vec![1, 2]);
    // A failed write restores unread before pending status is cleared.
    Arc::make_mut(&mut articles)[0].is_read = false;
    hide_read_articles(&mut articles, &Scope::Unread, Some(2), |_| false);
    assert_eq!(ids(&articles), vec![1, 2]);
    // A successful write removes a row after the user has moved away.
    Arc::make_mut(&mut articles)[0].is_read = true;
    hide_read_articles(&mut articles, &Scope::Unread, Some(2), |_| false);
    assert_eq!(ids(&articles), vec![2]);
}
