use panda_core::{ArticleSummary, Scope};
use std::{collections::HashSet, sync::Arc};

const RETAINED_READ_ARTICLES: usize = 3;

/// Recent read rows belong to the current scope/search, independently of the
/// navigation history, which can also revisit articles outside this window.
#[derive(Default)]
pub(crate) struct ReadArticleRetention {
    recent: Vec<ArticleSummary>,
}

impl ReadArticleRetention {
    pub(crate) fn clear(&mut self) {
        self.recent.clear();
    }

    /// Keep the three most recently read/visited articles, including selection.
    /// Pending writes may temporarily exceed the limit so failures can roll back.
    pub(crate) fn hide_read_articles(
        &mut self,
        articles: &mut Arc<Vec<ArticleSummary>>,
        scope: &Scope,
        selected_article: Option<i64>,
        read_mark_pending: impl Fn(i64) -> bool,
    ) {
        if !scope.is_unread() {
            return;
        }
        self.recent.retain(|summary| {
            articles
                .iter()
                .any(|row| row.id == summary.id && row.is_read)
        });
        for article in articles.iter().filter(|row| row.is_read) {
            if let Some(summary) = self.recent.iter_mut().find(|row| row.id == article.id) {
                *summary = article.clone();
            } else {
                self.recent.push(article.clone());
            }
        }
        if let Some(index) = self
            .recent
            .iter()
            .position(|row| Some(row.id) == selected_article)
        {
            let selected = self.recent.remove(index);
            self.recent.push(selected);
        }
        let retained: HashSet<_> = self
            .recent
            .iter()
            .rev()
            .take(RETAINED_READ_ARTICLES)
            .map(|row| row.id)
            .chain(
                self.recent
                    .iter()
                    .filter(|row| read_mark_pending(row.id))
                    .map(|row| row.id),
            )
            .collect();
        self.recent.retain(|row| retained.contains(&row.id));
        let visible = |article: &ArticleSummary| !article.is_read || retained.contains(&article.id);
        if articles.iter().any(|article| !visible(article)) {
            Arc::make_mut(articles).retain(visible);
        }
    }

    /// Unread snapshots omit retained rows. Merge them back in date/ID order,
    /// preserving the latest local marks and titles without changing pagination.
    pub(crate) fn restore_articles(
        &mut self,
        articles: &mut Arc<Vec<ArticleSummary>>,
        previous: &[ArticleSummary],
    ) {
        for summary in &mut self.recent {
            if let Some(latest) = previous.iter().find(|row| row.id == summary.id) {
                *summary = latest.clone();
            }
        }
        self.recent.retain(|row| row.is_read);
        for summary in &self.recent {
            restore_article(articles, summary);
        }
    }
}

/// Restore a historical selection using the store's date/ID order, without
/// changing its read state or inserting a second copy of an existing row.
pub(crate) fn restore_article(
    articles: &mut Arc<Vec<ArticleSummary>>,
    summary: &ArticleSummary,
) -> Option<usize> {
    if articles.iter().any(|row| row.id == summary.id) {
        return None;
    }
    let index = articles.partition_point(|row| {
        (row.published_at.as_deref().unwrap_or(""), row.id)
            > (summary.published_at.as_deref().unwrap_or(""), summary.id)
    });
    Arc::make_mut(articles).insert(index, summary.clone());
    Some(index)
}
