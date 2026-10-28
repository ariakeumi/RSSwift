use panda_core::{ArticleSummary, Scope};
use std::sync::Arc;

/// Keep the current article visible until selection moves away from it.
/// Wait for pending read marks so failed writes can still restore their rows.
pub(crate) fn hide_read_articles(
    articles: &mut Arc<Vec<ArticleSummary>>,
    scope: &Scope,
    selected_article: Option<i64>,
    read_mark_pending: impl Fn(i64) -> bool,
) {
    if !scope.is_unread() {
        return;
    }
    let visible = |article: &ArticleSummary| {
        !article.is_read || Some(article.id) == selected_article || read_mark_pending(article.id)
    };
    if articles.iter().any(|article| !visible(article)) {
        Arc::make_mut(articles).retain(visible);
    }
}
