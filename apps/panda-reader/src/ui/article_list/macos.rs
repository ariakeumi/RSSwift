//! macOS article navigation, matching the proportions of the native reference.
use super::{ArticleList, ArticleListEvent, view::display_title};
use crate::services::favicon::local_favicon_path;
use crate::ui::{
    chrome::TOOLBAR_HEIGHT,
    components::{BundledIcon, bundled_icon, letter_avatar},
    i18n,
};
use gpui_kit::base::{Disableable as _, Selectable as _, StyledExt as _};
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::ContextMenuExt as _,
    scroll::Scrollbar,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use panda_core::Scope;

impl ArticleList {
    pub(super) fn render_macos(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.elastic_scroll
            .animate(window, cx, !self.is_loading && !self.articles.is_empty());
        let entity = cx.entity().downgrade();
        let language = self.language;
        let mut list = v_flex()
            .w(px(self.column_width))
            .flex_shrink_0()
            .h_full()
            .bg(cx.theme().colors.list)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .h(px(TOOLBAR_HEIGHT))
                    .flex_shrink_0()
                    .items_center()
                    .px_3()
                    .gap_2()
                    .when(self.sidebar_collapsed && !self.window_fullscreen, |row| {
                        row.child(
                            div()
                                .w(px(
                                    crate::app::window_chrome::MAC_TRAFFIC_LIGHT_RESERVED - 12.
                                ))
                                .h_full(),
                        )
                    })
                    .child(
                        Button::new("mac-toggle-sidebar")
                            .ghost()
                            .with_size(gpui_kit::component::Size::Medium)
                            .icon(bundled_icon(BundledIcon::PanelLeft))
                            .disabled(!self.sidebar_available)
                            .tooltip(i18n::text(
                                language,
                                if self.sidebar_available {
                                    "Toggle sidebar"
                                } else {
                                    "Widen the window to show the sidebar"
                                },
                            ))
                            .on_click(
                                cx.listener(|_, _, _, cx| cx.emit(ArticleListEvent::ToggleSidebar)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag)
                            .on_mouse_down(MouseButton::Left, crate::ui::chrome::drag_titlebar),
                    )
                    .child(
                        Button::new("mac-read-all")
                            .ghost()
                            .with_size(gpui_kit::component::Size::Medium)
                            .icon(IconName::CircleCheck)
                            .tooltip(i18n::text(language, "Mark all as read"))
                            .on_click(
                                cx.listener(|_, _, _, cx| cx.emit(ArticleListEvent::MarkAllRead)),
                            ),
                    )
                    .child(
                        Button::new("mac-search")
                            .ghost()
                            .with_size(gpui_kit::component::Size::Medium)
                            .icon(IconName::Search)
                            .tooltip(i18n::text(language, "Search title, author and body"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.search_open = !this.search_open || !this.search.is_empty();
                                if this.search_open {
                                    this.search_input
                                        .read(cx)
                                        .focus_handle(cx)
                                        .focus(window, cx);
                                } else {
                                    cx.emit(ArticleListEvent::SearchClosed);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .when(self.search_open || !self.search.is_empty(), |list| {
                list.child(
                    div()
                        .px_4()
                        .pb_3()
                        .child(crate::ui::components::text_input(&self.search_input)),
                )
            });
        if self.is_loading || self.articles.is_empty() {
            list = list.child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .px_6()
                    .text_color(cx.theme().muted_foreground)
                    .child(IconName::Inbox)
                    .child(div().text_sm().child(i18n::text(
                        language,
                        if self.is_loading {
                            "Loading articles…"
                        } else {
                            "No articles yet"
                        },
                    ))),
            );
        } else {
            let articles = self.articles.clone();
            let selected = self.selected_article;
            // Component themes cap list_active at 20% alpha. Reeder's selected
            // article is an opaque card, so restore the configured fill here.
            let selected_background = cx.theme().list_active.alpha(1.);
            let target = self.target_language.clone();
            let feed_sites = self.feed_sites.clone();
            let icons_dir = self.icons_dir.clone();
            let has_more = self.has_more;
            let list_font = crate::ui::components::article_list_font(&self.font_family);
            let font_size = self.font_size.clamp(12., 24.);
            let scale = font_size / 15.;
            let scroll = self.scroll.clone();
            let emitter = crate::ui::context_menus::pane_menu_emitter(entity.clone());
            let elastic_capture = crate::ui::elastic_scroll::capture(
                cx.entity().downgrade(),
                scroll.0.borrow().base_handle.clone(),
                |list| &mut list.elastic_scroll,
            );
            list = list.child(div().relative().flex_1().min_h_0().overflow_hidden()
                .child(div().relative().top(px(self.elastic_scroll.offset())).size_full().child(uniform_list("mac-article-list", articles.len(), move |range, window, cx| {
                    if has_more && range.end + 4 >= articles.len() {
                        let entity = entity.clone();
                        window.spawn(cx, async move |cx| { let _ = entity.update(cx, |_, cx| cx.emit(ArticleListEvent::LoadMoreArticles)); }).detach();
                    }
                    range.map(|index| {
                        let article = &articles[index];
                        let id = article.id;
                        let entity = entity.clone();
                        let emitter = emitter.clone();
                        let menu_article = article.clone();
                        let date = article.published_at.as_deref().and_then(|value| super::super::date::format_published_at(value, language, false)).unwrap_or_default();
                        let icon = feed_sites.get(&article.feed_id).and_then(|host| local_favicon_path(&icons_dir, host));
                        let avatar = div().size(px(22.)).rounded(px(4.)).bg(cx.theme().muted).flex().items_center().justify_center().text_xs().text_color(cx.theme().muted_foreground).child(letter_avatar(&article.feed_title));
                        let icon = match icon {
                            Some(path) => img(path).size(px(22.)).rounded(px(4.)).object_fit(ObjectFit::Cover).into_any_element(),
                            None => avatar.into_any_element(),
                        };
                        div().h(px(144. * scale)).px_2().py_1().child(
                            v_flex().font(list_font.clone()).id(("mac-article-row", id as u64)).size_full().px_2().py_2().gap_1().rounded(px(6.)).cursor_pointer()
                                .bg(if selected == Some(id) { selected_background } else { cx.theme().colors.list })
                                .when(selected != Some(id), |row| row.hover(|style| style.bg(cx.theme().list_hover)))
                                .on_click(move |_, _, cx| { let _ = entity.update(cx, |_, cx| cx.emit(ArticleListEvent::SelectArticle(id))); })
                                .context_menu(move |menu, window, cx| crate::ui::context_menus::article_context_menu(menu, window, cx, &menu_article, &emitter, language, false))
                                .child(h_flex().pl(px(30.)).items_center().justify_between().text_size(px(10. * scale)).line_height(px(14. * scale)).text_color(cx.theme().muted_foreground)
                                    .child(div().truncate().child(date.to_uppercase()))
                                    .when(article.is_starred, |row| row.child(bundled_icon(BundledIcon::StarFill).xsmall())))
                                .child(h_flex().items_start().gap_2().child(div().pt_1().flex_shrink_0().child(icon))
                                    .child(v_flex().flex_1().min_w_0().gap_1()
                                        .child(div().text_size(px(font_size)).line_height(px(19. * scale)).font_semibold()
                                            .text_color(if article.is_read { cx.theme().muted_foreground } else { cx.theme().foreground })
                                            .line_clamp(3).child(display_title(article, &target)))
                                        .child(div().text_size(px(14. * scale)).line_height(px(18. * scale)).text_color(cx.theme().muted_foreground).line_clamp(2).child(article.snippet.clone()))))
                        ).into_any_element()
                    }).collect::<Vec<_>>()
                }).size_full().track_scroll(&scroll)))
                .child(elastic_capture)
                .child(Scrollbar::vertical(&self.scroll)));
        }
        list.child(
            h_flex()
                .h(px(52.))
                .flex_shrink_0()
                .mx_2()
                .px_3()
                .gap_1()
                .items_center()
                .justify_between()
                .border_t_1()
                .border_color(cx.theme().border)
                .children(
                    [
                        (
                            "mac-scope-unread",
                            Scope::Unread,
                            BundledIcon::CircleFill,
                            "Unread",
                        ),
                        ("mac-scope-all", Scope::All, BundledIcon::ListFlat, "All"),
                        (
                            "mac-scope-starred",
                            Scope::Starred,
                            BundledIcon::Star,
                            "Starred",
                        ),
                    ]
                    .into_iter()
                    .map(|(id, scope, icon, label)| {
                        let selected = self.scope == scope
                            || (scope == Scope::Unread && self.scope.is_unread());
                        Button::new(id)
                            .ghost()
                            .small()
                            .icon(bundled_icon(icon))
                            .label(i18n::text(language, label))
                            .selected(selected)
                            .tooltip(i18n::text(language, label))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ArticleListEvent::SelectScope(scope.clone()))
                            }))
                    }),
                ),
        )
    }
}
