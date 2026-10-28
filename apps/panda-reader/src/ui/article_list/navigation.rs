use panda_core::{ArticleSummary, Scope};

/// The selected read article may still be displayed after the unread queue ends.
pub(crate) fn subscription_is_exhausted(
    articles: &[ArticleSummary],
    scope: &Scope,
    unread_only: bool,
) -> bool {
    matches!(scope, Scope::Feed(_) | Scope::UnreadFeed(_))
        && if scope.is_unread() || unread_only {
            articles.iter().all(|article| article.is_read)
        } else {
            articles.is_empty()
        }
}

/// Unread views are a queue: forward navigation consumes the first remaining
/// unread row, even when the current article sits farther down the list.
pub(crate) fn article_to_open(
    articles: &[ArticleSummary],
    scope: &Scope,
    current: Option<i64>,
    delta: isize,
    unread_only: bool,
) -> Option<i64> {
    if delta == 0 {
        return None;
    }
    if delta > 0 && scope.is_unread() {
        return articles
            .iter()
            .find(|article| !article.is_read && Some(article.id) != current)
            .map(|article| article.id);
    }

    let current_index = current.and_then(|id| articles.iter().position(|row| row.id == id));
    if unread_only {
        let candidates = if delta > 0 {
            &articles[current_index.map_or(0, |index| index + 1)..]
        } else {
            &articles[..current_index.unwrap_or(articles.len())]
        };
        if delta > 0 {
            candidates.iter().find(|article| !article.is_read)
        } else {
            candidates.iter().rev().find(|article| !article.is_read)
        }
        .map(|article| article.id)
    } else {
        let index = match current_index {
            Some(index) => index.checked_add_signed(delta)?,
            None if delta > 0 => 0,
            None => articles.len().checked_sub(1)?,
        };
        articles.get(index).map(|article| article.id)
    }
}
