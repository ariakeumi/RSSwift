use panda_core::{ArticleSummary, Scope};
use std::collections::HashMap;

/// Read rows disappear after leaving the retention window. Keep their summaries so
/// article commands can retrace the current list's reading history in both directions.
#[derive(Default)]
pub(crate) struct ArticleHistory {
    opened: Vec<i64>,
    position: usize,
    summaries: HashMap<i64, ArticleSummary>,
}

impl ArticleHistory {
    pub(crate) fn record(&mut self, id: i64) {
        if self.current() != Some(id) {
            self.opened.truncate(self.position + 1);
            self.opened.push(id);
            self.position = self.opened.len() - 1;
        }
    }

    pub(crate) fn clear(&mut self) {
        self.opened.clear();
        self.position = 0;
        self.summaries.clear();
    }

    pub(crate) fn remember(&mut self, summary: &ArticleSummary) {
        self.summaries.insert(summary.id, summary.clone());
    }

    pub(crate) fn summary(&self, id: i64) -> Option<&ArticleSummary> {
        self.summaries.get(&id)
    }

    pub(crate) fn current(&self) -> Option<i64> {
        self.opened.get(self.position).copied()
    }

    pub(crate) fn previous(&mut self, current: Option<i64>) -> Option<i64> {
        if self.current() != current {
            return None;
        }
        self.position = self.position.checked_sub(1)?;
        self.current()
    }

    pub(crate) fn next(&mut self, current: Option<i64>) -> Option<i64> {
        if self.current() != current {
            return None;
        }
        let position = self.position.checked_add(1)?;
        let id = *self.opened.get(position)?;
        self.position = position;
        Some(id)
    }

    pub(crate) fn article_to_open(
        &mut self,
        articles: &[ArticleSummary],
        scope: &Scope,
        current: Option<i64>,
        delta: isize,
        unread_only: bool,
    ) -> Option<i64> {
        if !unread_only && scope.is_unread() {
            let historical = match delta {
                -1 => self.previous(current),
                1 => self.next(current),
                _ => None,
            };
            if historical.is_some() {
                return historical;
            }
        }
        article_to_open(articles, scope, current, delta, unread_only)
    }
}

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
