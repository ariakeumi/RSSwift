use crate::ui::context_menus::PaneMenuEvent;
use crate::ui::i18n;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use panda_core::{ArticleCursor, ArticleSummary, Scope};
use std::{collections::HashMap, sync::Arc};

pub(in crate::ui) struct ArticleList {
    _subscriptions: Vec<Subscription>,
    pub(in crate::ui) search_input: Entity<InputState>,
    pub(in crate::ui) articles: Arc<Vec<ArticleSummary>>,
    pub(in crate::ui) has_more: bool,
    // A restored read row may lie beyond the loaded page. It must not move the
    // server cursor past unread articles that have not been fetched yet.
    pub(in crate::ui) page_cursor: Option<ArticleCursor>,
    pub(in crate::ui) scroll: UniformListScrollHandle,
    pub(super) elastic_scroll: crate::ui::elastic_scroll::ElasticScroll,
    pub(in crate::ui) scope: Scope,
    pub(in crate::ui) search: String,
    pub(in crate::ui) search_open: bool,
    pub(in crate::ui) sidebar_collapsed: bool,
    pub(in crate::ui) sidebar_available: bool,
    pub(in crate::ui) column_width: f32,
    pub(in crate::ui) window_fullscreen: bool,
    pub(in crate::ui) search_revision: u64,
    pub(in crate::ui) snapshot_revision: u64,
    pub(in crate::ui) is_loading: bool,
    pub(in crate::ui) is_loading_more: bool,
    pub(in crate::ui) pending_navigation: Option<(isize, bool, usize)>,
    pub(in crate::ui) navigation_history: super::navigation::ArticleHistory,
    pub(in crate::ui) read_retention: super::visibility::ReadArticleRetention,
    pub(super) row_motion: super::motion::ListMotion,
    pub(super) scroll_motion: Option<super::motion::ScrollMotion>,
    pub(in crate::ui) language: crate::app::preferences::Language,
    pub(in crate::ui) target_language: String,
    pub(in crate::ui) font_family: String,
    pub(in crate::ui) font_size: f32,
    pub(in crate::ui) selected_article: Option<i64>,
    pub(in crate::ui) feed_titles: HashMap<i64, String>,
    pub(in crate::ui) feed_sites: HashMap<i64, String>,
    pub(in crate::ui) icons_dir: std::path::PathBuf,
}

#[derive(Clone, Debug)]
pub(in crate::ui) enum ArticleListEvent {
    SearchChanged,
    SearchClosed,
    SelectArticle(i64),
    MarkAllRead,
    ToggleSidebar,
    LoadMoreArticles,
}

impl EventEmitter<ArticleListEvent> for ArticleList {}
impl EventEmitter<PaneMenuEvent> for ArticleList {}

impl ArticleList {
    pub(in crate::ui) fn select_article(
        &mut self,
        id: i64,
        read_mark_pending: impl Fn(i64) -> bool,
    ) {
        let before = self.articles.clone();
        if let Some(current) = self
            .articles
            .iter()
            .find(|row| Some(row.id) == self.selected_article)
        {
            self.navigation_history.remember(current);
        }
        self.selected_article = Some(id);
        self.navigation_history.record(id);
        let restored = self.restore_selected_article();
        self.read_retention.hide_read_articles(
            &mut self.articles,
            &self.scope,
            Some(id),
            read_mark_pending,
        );
        self.retarget_rows(&before);
        if restored {
            self.reveal_article(id);
        }
    }

    fn restore_selected_article(&mut self) -> bool {
        if !self.scope.is_unread() || self.navigation_history.current() != self.selected_article {
            return false;
        }
        self.selected_article
            .and_then(|id| self.navigation_history.summary(id))
            .is_some_and(|summary| {
                super::visibility::restore_article(&mut self.articles, summary).is_some()
            })
    }

    pub(in crate::ui) fn remember_article(&mut self, summary: &ArticleSummary) {
        self.navigation_history.remember(summary);
        let before = self.articles.clone();
        if self.restore_selected_article() {
            self.retarget_rows(&before);
            self.reveal_article(summary.id);
        }
    }

    pub(in crate::ui) fn replace_articles(&mut self, articles: Vec<ArticleSummary>) {
        let before = self.articles.clone();
        // Save optimistic marks and title changes before a snapshot omits the
        // historical read selection. Search/scope changes clear this history.
        if self.navigation_history.current() == self.selected_article {
            if let Some(summary) = self
                .articles
                .iter()
                .find(|row| Some(row.id) == self.selected_article)
            {
                self.navigation_history.remember(summary);
            }
        }
        self.articles = Arc::new(articles);
        if self.scope.is_unread() {
            self.read_retention
                .restore_articles(&mut self.articles, &before);
        }
        self.restore_selected_article();
        if !before.is_empty() {
            self.retarget_rows(&before);
        }
    }

    pub(in crate::ui) fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = !self.search_open;
        if self.search_open {
            self.search_input
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        } else {
            // A hidden search must not keep filtering newly selected feeds.
            if !self.search.is_empty() {
                self.search.clear();
                self.navigation_history.clear();
                self.read_retention.clear();
                self.reset_navigation_motion();
                self.search_revision = self.search_revision.wrapping_add(1);
                self.search_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                cx.emit(ArticleListEvent::SearchChanged);
            }
            cx.emit(ArticleListEvent::SearchClosed);
        }
        cx.notify();
    }

    pub(in crate::ui) fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        language: crate::app::preferences::Language,
        icons_dir: std::path::PathBuf,
    ) -> Self {
        let search_placeholder = i18n::text(language, "Search title, author and body");
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(search_placeholder));
        let search_for_events = search_input.clone();
        let _subscriptions =
            vec![
                cx.subscribe_in(&search_input, window, move |this, _, event, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.search = search_for_events.read(cx).value().to_string();
                        this.navigation_history.clear();
                        this.read_retention.clear();
                        this.reset_navigation_motion();
                        this.search_revision = this.search_revision.wrapping_add(1);
                        cx.emit(ArticleListEvent::SearchChanged);
                    }
                }),
            ];
        Self {
            search_input,
            articles: Arc::new(Vec::new()),
            has_more: false,
            page_cursor: None,
            scroll: UniformListScrollHandle::new(),
            elastic_scroll: Default::default(),
            scope: if cfg!(target_os = "macos") {
                Scope::Unread
            } else {
                Scope::All
            },
            search: String::new(),
            search_open: false,
            sidebar_collapsed: false,
            sidebar_available: true,
            column_width: if cfg!(target_os = "macos") {
                320.
            } else {
                340.
            },
            window_fullscreen: false,
            search_revision: 0,
            snapshot_revision: 0,
            is_loading: true,
            is_loading_more: false,
            pending_navigation: None,
            navigation_history: Default::default(),
            read_retention: Default::default(),
            row_motion: Default::default(),
            scroll_motion: None,
            language,
            target_language: "en".to_owned(),
            font_family: String::new(),
            font_size: 15.,
            selected_article: None,
            feed_titles: HashMap::new(),
            feed_sites: HashMap::new(),
            icons_dir,
            _subscriptions,
        }
    }
}
