use super::{Settings, SettingsPage};
use crate::ui::commands::keymap::{self, ShortcutGroup};
use crate::ui::components::text_input;
use crate::ui::{i18n, window::ReaderWindow};
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::*;

impl Settings {
    pub(in crate::ui) fn render_keyboard_settings(
        &self,
        owner: &ReaderWindow,
        cx: &mut Context<ReaderWindow>,
    ) -> impl IntoElement {
        let mut page = v_flex()
            .child(self.settings_heading(owner, "Keyboard shortcuts"))
            .child(div().text_sm().text_color(cx.theme().muted_foreground)
                .child(owner.t("Click a shortcut and press the new key combination. Changes take effect immediately.")))
            .child(h_flex().items_center().justify_between().py_4()
                .child(div().text_sm().child(owner.t("Vim navigation")))
                .child(Switch::new("settings-vim-nav")
                    .checked(owner.preferences.vim_navigation)
                    .accessibility_label(owner.t("Vim navigation"))
                    .on_change(cx.listener(|this, checked, _, cx| this.change_vim_navigation(*checked, cx)))))
            .child(h_flex().items_center().gap_2().pb_3()
                .child(div().flex_1().min_w_0().child(text_input(&self.shortcut_search_input).cleanable(true)))
                .child(Button::new("shortcuts-reset-all").small().secondary()
                    .label(owner.t("Restore defaults"))
                    .disabled(owner.preferences.keyboard_shortcuts.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.preferences.keyboard_shortcuts.clear();
                        this.settings.recording_shortcut = None;
                        this.settings.shortcut_error = None;
                        this.apply_keyboard_shortcuts(cx);
                    })))
                .child(Button::new("shortcuts-cancel-recording").small().ghost()
                    .label(owner.t("Cancel"))
                    .disabled(self.recording_shortcut.is_none())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.recording_shortcut = None;
                        this.settings.shortcut_error = None;
                        cx.notify();
                    }))));
        if self.recording_shortcut.is_none()
            && let Some(error) = &self.shortcut_error
        {
            page = page.child(
                div()
                    .pb_3()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.clone()),
            );
        }
        let query = self
            .shortcut_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let shortcuts = keymap::shortcut_catalog()
            .into_iter()
            .filter_map(|shortcut| {
                let raw = if shortcut.shadowed_by_custom_shortcut(&owner.preferences) {
                    ""
                } else {
                    shortcut.effective(&owner.preferences.keyboard_shortcuts)
                };
                let unassigned = raw.is_empty();
                let label = if unassigned {
                    owner.t("Not assigned").to_owned()
                } else {
                    keymap::display_shortcut(raw)
                };
                (query.is_empty()
                    || [shortcut.title, owner.t(shortcut.title), raw, label.as_str()]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&query)))
                .then_some((shortcut, unassigned, label))
            })
            .collect::<Vec<_>>();
        if shortcuts.is_empty() {
            return page.child(
                div()
                    .py_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(owner.t("No matching commands")),
            );
        }
        for group in [
            ShortcutGroup::Application,
            ShortcutGroup::Vim,
            ShortcutGroup::Palette,
            ShortcutGroup::Window,
            ShortcutGroup::Editing,
        ] {
            if !shortcuts
                .iter()
                .any(|(shortcut, _, _)| shortcut.group == group)
            {
                continue;
            }
            page = page.child(
                div()
                    .pt_5()
                    .pb_2()
                    .font_semibold()
                    .child(owner.t(group.title())),
            );
            for (shortcut, unassigned, label) in shortcuts
                .iter()
                .filter(|(shortcut, _, _)| shortcut.group == group)
            {
                let id = shortcut.id.clone();
                let record_id = id.clone();
                let clear_id = id.clone();
                let reset_id = id.clone();
                let recording = self.recording_shortcut.as_ref() == Some(&id);
                let label = if recording {
                    owner.t("Press shortcut…").to_owned()
                } else {
                    label.clone()
                };
                page = page.child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .py_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .child(owner.t(shortcut.title)),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    Button::new(format!("shortcut-record-{id}"))
                                        .small()
                                        .secondary()
                                        .label(label)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.focus_handle.focus(window, cx);
                                            this.settings.recording_shortcut =
                                                Some(record_id.clone());
                                            this.settings.shortcut_error = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new(format!("shortcut-clear-{id}"))
                                        .small()
                                        .ghost()
                                        .label(owner.t("Clear shortcut"))
                                        .disabled(*unassigned)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_keyboard_shortcut(&clear_id, "", cx);
                                        })),
                                )
                                .child(
                                    Button::new(format!("shortcut-reset-{id}"))
                                        .small()
                                        .ghost()
                                        .label(owner.t("Reset"))
                                        .disabled(
                                            !owner.preferences.keyboard_shortcuts.contains_key(&id),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(shortcut) = keymap::shortcut_catalog()
                                                .into_iter()
                                                .find(|shortcut| shortcut.id == reset_id)
                                            {
                                                this.set_keyboard_shortcut(
                                                    &reset_id,
                                                    shortcut.default,
                                                    cx,
                                                );
                                            }
                                        })),
                                ),
                        ),
                );
                if recording && let Some(error) = &self.shortcut_error {
                    page = page.child(
                        div()
                            .pb_2()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(error.clone()),
                    );
                }
            }
        }
        page
    }
}

impl ReaderWindow {
    pub(in crate::ui) fn apply_keyboard_shortcuts(&mut self, cx: &mut Context<Self>) {
        keymap::rebind_keys(&self.preferences, cx);
        #[cfg(target_os = "macos")]
        {
            self.native_menu_state = None;
        }
        self.save_preferences();
        cx.notify();
    }

    fn change_vim_navigation(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let mut preferences = self.preferences.clone();
        preferences.vim_navigation = enabled;
        if enabled {
            for shortcut in keymap::shortcut_catalog().into_iter().filter(|shortcut| {
                shortcut.group == ShortcutGroup::Vim && shortcut.active(&preferences)
            }) {
                if let Some(conflict) = keymap::conflicting_shortcut(
                    &shortcut.id,
                    shortcut.effective(&preferences.keyboard_shortcuts),
                    &preferences,
                ) {
                    self.settings.shortcut_error = Some(i18n::format(
                        self.preferences.language,
                        "Shortcut is already used by {}.",
                        self.t(conflict.title),
                    ));
                    cx.notify();
                    return;
                }
            }
        }
        self.preferences.vim_navigation = enabled;
        self.settings.shortcut_error = None;
        self.apply_keyboard_shortcuts(cx);
    }

    fn set_keyboard_shortcut(&mut self, id: &str, raw: &str, cx: &mut Context<Self>) -> bool {
        let normalized = match keymap::normalize_shortcut(raw) {
            Ok(key) => key,
            Err(error) => {
                self.settings.shortcut_error = Some(self.t(error).to_owned());
                cx.notify();
                return false;
            }
        };
        if let Some(conflict) = keymap::conflicting_shortcut(id, &normalized, &self.preferences) {
            self.settings.shortcut_error = Some(i18n::format(
                self.preferences.language,
                "Shortcut is already used by {}.",
                self.t(conflict.title),
            ));
            cx.notify();
            return false;
        }
        if let Some(shortcut) = keymap::shortcut_catalog()
            .into_iter()
            .find(|shortcut| shortcut.id == id)
        {
            if keymap::normalize_shortcut(shortcut.default).ok().as_deref()
                == Some(normalized.as_str())
            {
                self.preferences.keyboard_shortcuts.remove(id);
            } else {
                self.preferences
                    .keyboard_shortcuts
                    .insert(id.to_owned(), normalized);
            }
            self.settings.recording_shortcut = None;
            self.settings.shortcut_error = None;
            self.apply_keyboard_shortcuts(cx);
            true
        } else {
            false
        }
    }

    pub(in crate::ui) fn capture_shortcut(
        &mut self,
        keystroke: &Keystroke,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.open || self.settings.page != SettingsPage::Keyboard {
            return;
        }
        let Some(id) = self.settings.recording_shortcut.clone() else {
            return;
        };
        // Intercept before action dispatch, including Quit and menu accelerators.
        cx.stop_propagation();
        self.set_keyboard_shortcut(&id, &keystroke.unparse(), cx);
    }
}
