use crate::ui::chrome::{SETTINGS_SIDEBAR_WIDTH, settings_sidebar_color};
use crate::ui::components::{BundledIcon, bundled_icon, sidebar_font};
use crate::ui::window::ReaderWindow;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, scroll::Scrollbar, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::selectors::SettingsPage;
use super::state::Settings;

impl Settings {
    pub(in crate::ui) fn render_settings(
        &self,
        owner: &ReaderWindow,
        cx: &mut Context<ReaderWindow>,
    ) -> impl IntoElement {
        let page = match self.page {
            SettingsPage::General => self.render_general_settings(owner, cx).into_any_element(),
            SettingsPage::Subscriptions => self
                .render_subscriptions_settings(owner, cx)
                .into_any_element(),
            SettingsPage::Developer => self.render_developer_settings(owner, cx).into_any_element(),
            SettingsPage::Appearance => self
                .render_appearance_settings(owner, cx)
                .into_any_element(),
            SettingsPage::Reading => self.render_reading_settings(owner, cx).into_any_element(),
            SettingsPage::Keyboard => self.render_keyboard_settings(owner, cx).into_any_element(),
            SettingsPage::Translation => self
                .render_translation_settings(owner, cx)
                .into_any_element(),
            SettingsPage::Plugins => self.render_plugins_settings(owner, cx).into_any_element(),
            SettingsPage::Backup => self.render_backup_settings(owner, cx).into_any_element(),
            SettingsPage::About => self.render_about_settings(owner, cx).into_any_element(),
        };
        let scroll_id = match self.page {
            SettingsPage::General => "settings-scroll-general",
            SettingsPage::Subscriptions => "settings-scroll-subscriptions",
            SettingsPage::Developer => "settings-scroll-developer",
            SettingsPage::Appearance => "settings-scroll-appearance",
            SettingsPage::Reading => "settings-scroll-reading",
            SettingsPage::Keyboard => "settings-scroll-keyboard",
            SettingsPage::Translation => "settings-scroll-translation",
            SettingsPage::Plugins => "settings-scroll-plugins",
            SettingsPage::Backup => "settings-scroll-backup",
            SettingsPage::About => "settings-scroll-about",
        };
        let build_label = if cfg!(debug_assertions) {
            owner.t("Development build").to_owned()
        } else {
            format!("v{}", env!("CARGO_PKG_VERSION"))
        };
        h_flex()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .child(
                v_flex()
                    .w(px(if cfg!(target_os = "macos") {
                        SETTINGS_SIDEBAR_WIDTH
                    } else {
                        220.
                    }))
                    .flex_shrink_0()
                    .h_full()
                    .font(sidebar_font())
                    .bg(if cfg!(target_os = "macos") {
                        settings_sidebar_color()
                    } else {
                        cx.theme().sidebar
                    })
                    .when(cfg!(target_os = "macos"), |sidebar| {
                        sidebar.text_color(rgb(0xe6e7e7)).pt_4()
                    })
                    .border_r_1()
                    .border_color(cx.theme().sidebar_border)
                    .when(!cfg!(target_os = "macos"), |sidebar| {
                        sidebar.child(
                            h_flex()
                                .id("settings-back")
                                .items_center()
                                .gap_2()
                                .mx_3()
                                .mt_3()
                                .mb_5()
                                .px_3()
                                .py_2()
                                .rounded(cx.theme().radius)
                                .cursor_pointer()
                                .hover(|style| style.bg(cx.theme().sidebar_accent))
                                .child(IconName::ArrowLeft)
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .child(owner.t("Back to RSSwift")),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_settings(window, cx);
                                })),
                        )
                    })
                    .when(!cfg!(target_os = "macos"), |sidebar| {
                        sidebar.child(
                            div()
                                .px_5()
                                .pb_2()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(owner.t("SETTINGS")),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_0p5()
                            .px_2()
                            .child(self.settings_nav_row(
                                owner,
                                "settings-general",
                                "General",
                                bundled_icon(BundledIcon::Settings),
                                SettingsPage::General,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-subscriptions",
                                "Subscriptions",
                                Icon::new(IconName::BookOpen),
                                SettingsPage::Subscriptions,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-reading",
                                "Reading",
                                Icon::new(IconName::BookOpen),
                                SettingsPage::Reading,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-keyboard",
                                "Keyboard shortcuts",
                                Icon::new(IconName::Settings),
                                SettingsPage::Keyboard,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-translation",
                                "Translation",
                                Icon::new(IconName::Globe),
                                SettingsPage::Translation,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-appearance",
                                "Appearance",
                                bundled_icon(BundledIcon::Appearance),
                                SettingsPage::Appearance,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-plugins",
                                "Plugins",
                                bundled_icon(BundledIcon::Plugins),
                                SettingsPage::Plugins,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-backup",
                                "Backup",
                                Icon::new(IconName::Settings),
                                SettingsPage::Backup,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-developer",
                                "Developer",
                                Icon::new(IconName::Settings),
                                SettingsPage::Developer,
                                cx,
                            ))
                            .child(self.settings_nav_row(
                                owner,
                                "settings-about",
                                "About",
                                bundled_icon(BundledIcon::About),
                                SettingsPage::About,
                                cx,
                            )),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .px_5()
                            .py_4()
                            .text_xs()
                            .text_color(if cfg!(target_os = "macos") {
                                rgb(0xa8abad).into()
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(format!("RSSwift · {build_label}")),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .id(scroll_id)
                            .relative()
                            .flex_1()
                            .w_full()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.settings_scroll)
                            // Put the absolute scrollbar before page content so it does not
                            // extend the scroll bounds and create a blank tail at the bottom.
                            .child(
                                Scrollbar::vertical(&self.settings_scroll)
                                    .id(format!("{scroll_id}-bar")),
                            )
                            .child(
                                v_flex().w_full().items_center().child(
                                    div()
                                        .w(px(640.))
                                        .max_w_full()
                                        .px_5()
                                        .pt_5()
                                        .pb_8()
                                        .child(page),
                                ),
                            ),
                    ),
            )
            .when(self.theme_picker_open, |view| {
                view.child(self.render_theme_picker(owner, cx))
            })
    }

    pub(in crate::ui) fn settings_nav_row(
        &self,
        owner: &ReaderWindow,
        id: &'static str,
        label: &'static str,
        icon: Icon,
        page: SettingsPage,
        cx: &mut Context<ReaderWindow>,
    ) -> impl IntoElement {
        let selected = self.page == page;
        h_flex()
            .id(id)
            .w_full()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .when(cfg!(target_os = "macos"), |row| {
                row.h(px(46.)).gap_3().px_3()
            })
            .bg(if cfg!(target_os = "macos") {
                if selected {
                    rgb(0x606567).into()
                } else {
                    settings_sidebar_color()
                }
            } else if selected {
                cx.theme().sidebar_accent
            } else {
                cx.theme().sidebar
            })
            .hover(|style| {
                style.bg(if cfg!(target_os = "macos") {
                    rgb(0x5b6062).into()
                } else {
                    cx.theme().sidebar_accent
                })
            })
            .child(if cfg!(target_os = "macos") {
                icon.size(px(24.))
            } else {
                icon.small()
            })
            .child(
                div()
                    .text_size(px(if cfg!(target_os = "macos") { 15. } else { 13. }))
                    .when(cfg!(target_os = "macos"), |label| label.font_semibold())
                    .child(owner.t(label)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings.select_page(page);
                this.settings.theme_picker_open = false;
                if page == SettingsPage::Plugins {
                    this.settings.refresh_plugin_list(cx);
                }
                cx.notify();
            }))
    }

    pub(in crate::ui) fn settings_heading(
        &self,
        owner: &ReaderWindow,
        title: &'static str,
    ) -> impl IntoElement {
        div()
            .when(cfg!(target_os = "macos"), |heading| {
                heading.h_0().overflow_hidden()
            })
            .when(!cfg!(target_os = "macos"), |heading| heading.pb_5())
            .text_xl()
            .font_semibold()
            .child(owner.t(title))
    }
}
