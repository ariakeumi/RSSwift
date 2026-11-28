//! Shared column geometry and the macOS reading window's quiet toolbar chrome.
use super::components::{BundledIcon, bundled_icon};
use super::settings::SettingsPage;
use super::window::ReaderWindow;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

pub(super) const SIDEBAR_WIDTH: f32 = crate::app::window_chrome::SIDEBAR_WIDTH;
pub(super) const TOOLBAR_HEIGHT: f32 = crate::app::window_chrome::MAC_TOOLBAR_HEIGHT;
pub(super) const SETTINGS_SIDEBAR_WIDTH: f32 = SIDEBAR_WIDTH;
pub(super) fn settings_sidebar_color() -> Hsla {
    rgb(0x474c4e).into()
}

impl ReaderWindow {
    pub(super) fn render_macos_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            // A strong theme tint keeps text readable over the native backdrop.
            // Apply it once so clear child rows share the same material.
            .bg(cx.theme().sidebar.opacity(0.75))
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                h_flex()
                    .h(px(TOOLBAR_HEIGHT))
                    .flex_shrink_0()
                    .items_center()
                    .justify_end()
                    .px_3()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag)
                            .on_mouse_down(MouseButton::Left, crate::ui::chrome::drag_titlebar),
                    )
                    .child(
                        Button::new("mac-refresh")
                            .ghost()
                            .with_size(gpui_kit::component::Size::Medium)
                            .icon(bundled_icon(BundledIcon::Refresh))
                            .loading(self.sidebar.read(cx).is_refreshing)
                            .tooltip(self.t("Refresh feeds (Shift-click to force refresh)"))
                            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                this.refresh_with_force(event.modifiers().shift, cx);
                            })),
                    )
                    .child(
                        Button::new("mac-add-feed")
                            .ghost()
                            .with_size(gpui_kit::component::Size::Medium)
                            .icon(bundled_icon(BundledIcon::Plus))
                            .tooltip(self.t("Add feed"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.settings.open = true;
                                this.settings.select_page(SettingsPage::General);
                                this.settings
                                    .add_input
                                    .read(cx)
                                    .focus_handle(cx)
                                    .focus(window, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.sidebar.clone()))
    }
}

impl ReaderWindow {
    pub(super) fn render_macos_settings_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = match self.settings.page {
            SettingsPage::General => "General",
            SettingsPage::Subscriptions => "Subscriptions",
            SettingsPage::Reading => "Reading",
            SettingsPage::Keyboard => "Keyboard shortcuts",
            SettingsPage::Appearance => "Appearance",
            SettingsPage::Translation => "Translation",
            SettingsPage::Plugins => "Plugins",
            SettingsPage::Backup => "Backup",
            SettingsPage::Developer => "Developer",
            SettingsPage::About => "About",
        };
        h_flex()
            .h(px(TOOLBAR_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .child(
                h_flex()
                    .w(px(SETTINGS_SIDEBAR_WIDTH))
                    .h_full()
                    .flex_shrink_0()
                    .items_center()
                    .pl(px(if window.is_fullscreen() {
                        16.
                    } else {
                        crate::app::window_chrome::MAC_TRAFFIC_LIGHT_RESERVED
                    }))
                    .gap_2()
                    .bg(settings_sidebar_color())
                    .border_r_1()
                    .border_color(cx.theme().sidebar_border)
                    .text_color(rgb(0xe6e7e7))
                    .child(
                        Button::new("mac-settings-close")
                            .with_size(gpui_kit::component::Size::Medium)
                            .ghost()
                            .icon(bundled_icon(BundledIcon::Close).text_color(rgb(0xe6e7e7)))
                            .tooltip(self.t("Back to Readers"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_settings(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .text_sm()
                            .font_semibold()
                            .child(self.t("Settings"))
                            .window_control_area(WindowControlArea::Drag)
                            .on_mouse_down(MouseButton::Left, crate::ui::chrome::drag_titlebar),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .bg(cx.theme().background)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .font_semibold()
                    .child(self.t(title))
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(MouseButton::Left, crate::ui::chrome::drag_titlebar),
            )
    }
}

/// Respect macOS's title-bar double-click preference while retaining custom drag.
pub(super) fn drag_titlebar(event: &MouseDownEvent, window: &mut Window, _: &mut App) {
    if cfg!(target_os = "macos") && event.click_count == 2 {
        window.titlebar_double_click();
    } else {
        window.start_window_move();
    }
}
