#![allow(dead_code)]

#[path = "../src/ui/commands/catalog.rs"]
mod catalog;
#[path = "../src/ui/i18n.rs"]
mod i18n;
#[path = "../src/ui/commands/keymap.rs"]
mod keymap;
#[path = "../src/app/preferences.rs"]
mod preferences;

mod app {
    pub(crate) use crate::preferences;
}
#[cfg(target_os = "macos")]
mod ui {
    pub(crate) use crate::i18n;
    pub(crate) mod commands {
        pub(crate) use crate::catalog::CommandKind;
        pub(crate) use crate::keymap;
    }
    pub(crate) mod menus {
        pub(crate) use crate::menus::{
            CloseWindow, HideApplication, HideOtherApplications, MinimizeWindow, OpenMainWindow,
            ToggleFullScreen,
        };
    }
}
#[cfg(target_os = "macos")]
#[path = "../src/ui/menus/catalog.rs"]
mod menus;

use gpui_kit::{KeyBinding, KeyContext, Keymap, Keystroke};
use keymap::*;
use preferences::Preferences;

fn resolved(preferences: &Preferences, chord: &str, contexts: &[&str]) -> Vec<KeyBinding> {
    Keymap::new(configured_bindings(preferences))
        .bindings_for_input(
            &[Keystroke::parse(chord).unwrap()],
            &contexts
                .iter()
                .map(|context| KeyContext::parse(context).unwrap())
                .collect::<Vec<_>>(),
        )
        .0
        .into_vec()
}

#[test]
fn mark_unread_can_be_bound_independently_and_disabled() {
    let mut preferences = Preferences {
        vim_navigation: true,
        ..Preferences::default()
    };
    let shortcut = shortcut_catalog()
        .into_iter()
        .find(|shortcut| shortcut.id == "mark_unread")
        .unwrap();
    assert_eq!(shortcut.title, "Mark as unread");
    assert_eq!(shortcut.command, Some(catalog::CommandKind::MarkUnread));
    assert_eq!(shortcut.effective(&preferences.keyboard_shortcuts), "");

    preferences
        .keyboard_shortcuts
        .insert("mark_unread".into(), "u".into());
    let bindings = resolved(&preferences, "u", &["Reader"]);
    assert_eq!(bindings.len(), 1);
    assert!(
        bindings[0]
            .action()
            .partial_eq(&RunCommand(catalog::CommandKind::MarkUnread))
    );
    assert!(resolved(&preferences, "u", &["Reader", "Input"]).is_empty());
    assert_eq!(
        conflicting_shortcut("toggle_read", "u", &preferences)
            .unwrap()
            .id,
        "mark_unread"
    );

    preferences
        .keyboard_shortcuts
        .insert("mark_unread".into(), String::new());
    let bindings = resolved(&preferences, "u", &["Reader"]);
    assert_eq!(bindings.len(), 1);
    assert!(bindings[0].action().as_any().is::<VimToggleRead>());
}

#[test]
fn subscription_cycle_shortcuts_resolve_and_can_be_customized() {
    let mut preferences = Preferences::default();
    for (id, chord, kind) in [
        (
            "next_subscription",
            "ctrl-tab",
            catalog::CommandKind::NextSubscription,
        ),
        (
            "previous_subscription",
            "ctrl-shift-tab",
            catalog::CommandKind::PreviousSubscription,
        ),
    ] {
        let bindings = resolved(&preferences, chord, &["Reader"]);
        assert_eq!(bindings.len(), 1);
        assert!(bindings[0].action().partial_eq(&RunCommand(kind)));
        assert_eq!(
            conflicting_shortcut("next_article", chord, &preferences)
                .unwrap()
                .id,
            id
        );
        preferences
            .keyboard_shortcuts
            .insert(id.into(), "alt-tab".into());
        assert!(resolved(&preferences, chord, &["Reader"]).is_empty());
        assert!(
            resolved(&preferences, "alt-tab", &["Reader"])[0]
                .action()
                .partial_eq(&RunCommand(kind))
        );
        preferences
            .keyboard_shortcuts
            .insert(id.into(), String::new());
        assert!(resolved(&preferences, "alt-tab", &["Reader"]).is_empty());
    }
}

#[test]
fn subscription_number_shortcuts_can_be_rebound_disabled_and_detect_conflicts() {
    let mut preferences = Preferences::default();
    for number in 1..=9 {
        let bindings = resolved(&preferences, &format!("secondary-{number}"), &["Reader"]);
        assert_eq!(bindings.len(), 1);
        assert!(
            bindings[0]
                .action()
                .partial_eq(&SelectSubscription(number - 1))
        );
    }
    assert_eq!(
        conflicting_shortcut("next_article", "secondary-1", &preferences)
            .unwrap()
            .id,
        "select_subscription_1"
    );
    preferences
        .keyboard_shortcuts
        .insert("select_subscription_1".into(), "alt-1".into());
    assert!(resolved(&preferences, "secondary-1", &["Reader"]).is_empty());
    assert!(
        resolved(&preferences, "alt-1", &["Reader"])[0]
            .action()
            .partial_eq(&SelectSubscription(0))
    );
    preferences
        .keyboard_shortcuts
        .insert("select_subscription_1".into(), "".into());
    assert!(resolved(&preferences, "alt-1", &["Reader"]).is_empty());
    assert!(resolved(&preferences, "secondary-1", &["Reader"]).is_empty());
    #[cfg(target_os = "macos")]
    assert!(
        resolved(&preferences, "cmd-0", &["Reader"])[0]
            .action()
            .as_any()
            .is::<menus::OpenMainWindow>()
    );
}

#[test]
fn every_application_command_is_editable_and_shortcut_ids_are_unique() {
    let shortcuts = shortcut_catalog();
    let mut ids = std::collections::HashSet::new();
    for shortcut in &shortcuts {
        assert!(ids.insert(&shortcut.id), "duplicate ID {}", shortcut.id);
        assert!(
            normalize_shortcut(shortcut.default).is_ok(),
            "{}",
            shortcut.id
        );
    }
    for command in catalog::catalog() {
        assert!(
            shortcuts
                .iter()
                .any(|shortcut| shortcut.command == Some(command.kind)),
            "{:?}",
            command.kind
        );
    }
    for vim in [false, true] {
        let preferences = Preferences {
            vim_navigation: vim,
            ..Preferences::default()
        };
        for shortcut in &shortcuts {
            assert!(
                conflicting_shortcut(&shortcut.id, shortcut.default, &preferences).is_none(),
                "default conflict: {}",
                shortcut.id
            );
        }
    }
}

#[test]
fn edits_replace_old_keys_clear_disables_and_reset_restores_defaults() {
    let mut preferences = Preferences::default();
    preferences
        .keyboard_shortcuts
        .insert("next_article".into(), "alt-j".into());
    assert!(resolved(&preferences, "secondary-]", &["Reader"]).is_empty());
    assert!(
        resolved(&preferences, "alt-j", &["Reader"])[0]
            .action()
            .as_any()
            .is::<NextArticle>()
    );
    preferences
        .keyboard_shortcuts
        .insert("next_article".into(), String::new());
    assert!(resolved(&preferences, "alt-j", &["Reader"]).is_empty());
    assert!(resolved(&preferences, "secondary-]", &["Reader"]).is_empty());
    preferences.keyboard_shortcuts.remove("next_article");
    assert!(
        resolved(&preferences, "secondary-]", &["Reader"])[0]
            .action()
            .as_any()
            .is::<NextArticle>()
    );
}

#[test]
fn vim_and_custom_printable_keys_do_not_consume_text_input() {
    let mut preferences = Preferences {
        vim_navigation: true,
        ..Preferences::default()
    };
    assert!(
        resolved(&preferences, "j", &["Reader"])[0]
            .action()
            .as_any()
            .is::<VimNextArticle>()
    );
    assert!(resolved(&preferences, "j", &["Reader", "Input"]).is_empty());
    preferences
        .keyboard_shortcuts
        .insert("vim_next_article".into(), "g".into());
    assert!(resolved(&preferences, "j", &["Reader"]).is_empty());
    assert!(
        resolved(&preferences, "g", &["Reader"])[0]
            .action()
            .as_any()
            .is::<VimNextArticle>()
    );
    assert!(resolved(&preferences, "g", &["Reader", "Input"]).is_empty());
    preferences
        .keyboard_shortcuts
        .insert("toggle_star".into(), "t".into());
    assert!(resolved(&preferences, "t", &["Reader", "Input"]).is_empty());
    assert!(
        resolved(&preferences, "t", &["Reader"])[0]
            .action()
            .partial_eq(&RunCommand(catalog::CommandKind::ToggleStar))
    );
    // Command shortcuts such as Settings must remain available while typing.
    assert!(
        resolved(&preferences, "secondary-,", &["Reader", "Input"])[0]
            .action()
            .as_any()
            .is::<OpenSettings>()
    );
}

#[test]
fn canonical_keys_detect_conflicts_and_respect_disabled_vim_and_palette_contexts() {
    let mut preferences = Preferences::default();
    assert_eq!(
        normalize_shortcut("shift-secondary-r").unwrap(),
        normalize_shortcut("secondary-shift-r").unwrap()
    );
    assert_eq!(
        conflicting_shortcut("next_article", "shift-secondary-r", &preferences)
            .unwrap()
            .id,
        "force_refresh_article"
    );
    assert!(conflicting_shortcut("next_article", "k", &preferences).is_none());
    preferences.vim_navigation = true;
    // Application customizations can take over an unmodified Vim default.
    assert!(conflicting_shortcut("next_article", "k", &preferences).is_none());
    preferences
        .keyboard_shortcuts
        .insert("vim_previous_article".into(), "k".into());
    assert_eq!(
        conflicting_shortcut("next_article", "k", &preferences)
            .unwrap()
            .id,
        "vim_previous_article"
    );
    preferences
        .keyboard_shortcuts
        .insert("vim_previous_article".into(), String::new());
    assert!(conflicting_shortcut("next_article", "k", &preferences).is_none());
    assert!(normalize_shortcut("ctrl-k ctrl-j").is_err());
    assert!(normalize_shortcut("shift").is_err());
    assert!(
        resolved(&preferences, "down", &["Reader", "Palette", "Input"])[0]
            .action()
            .as_any()
            .is::<PaletteMoveDown>()
    );
}

#[test]
fn custom_next_article_takes_s_from_vim_and_clearing_it_restores_the_default() {
    let mut preferences = Preferences {
        vim_navigation: true,
        ..Preferences::default()
    };
    assert!(conflicting_shortcut("next_article", "s", &preferences).is_none());
    preferences
        .keyboard_shortcuts
        .insert("next_article".into(), "s".into());
    let bindings = resolved(&preferences, "s", &["Reader"]);
    assert_eq!(bindings.len(), 1);
    assert!(bindings[0].action().as_any().is::<NextArticle>());
    assert!(resolved(&preferences, "s", &["Reader", "Input"]).is_empty());
    assert_eq!(
        command_shortcuts(catalog::CommandKind::ToggleStar, &preferences),
        None
    );
    let vim_star = shortcut_catalog()
        .into_iter()
        .find(|shortcut| shortcut.id == "vim_toggle_star")
        .unwrap();
    assert!(vim_star.shadowed_by_custom_shortcut(&preferences));
    assert!(!vim_star.active(&preferences));

    preferences
        .keyboard_shortcuts
        .insert("next_article".into(), String::new());
    assert!(
        resolved(&preferences, "s", &["Reader"])[0]
            .action()
            .as_any()
            .is::<VimToggleStar>()
    );
    assert!(!vim_star.shadowed_by_custom_shortcut(&preferences));
    assert_eq!(
        command_shortcuts(catalog::CommandKind::ToggleStar, &preferences),
        Some(display_shortcut("s"))
    );
}

#[test]
fn explicitly_customized_vim_keys_and_other_application_keys_still_report_conflicts() {
    let mut preferences = Preferences {
        vim_navigation: true,
        ..Preferences::default()
    };
    preferences
        .keyboard_shortcuts
        .insert("vim_toggle_star".into(), "s".into());
    assert_eq!(
        conflicting_shortcut("next_article", "s", &preferences)
            .unwrap()
            .id,
        "vim_toggle_star"
    );
    preferences
        .keyboard_shortcuts
        .insert("vim_toggle_star".into(), String::new());
    preferences
        .keyboard_shortcuts
        .insert("previous_article".into(), "s".into());
    assert_eq!(
        conflicting_shortcut("next_article", "s", &preferences)
            .unwrap()
            .id,
        "previous_article"
    );
}

#[test]
fn editing_overrides_also_disable_framework_defaults_without_removing_unrelated_bindings() {
    let mut preferences = Preferences::default();
    preferences
        .keyboard_shortcuts
        .insert("copy".into(), "secondary-alt-c".into());
    let mut bindings = vec![
        KeyBinding::new(
            "secondary-c",
            gpui_kit::component::input::Copy,
            Some("Input"),
        ),
        KeyBinding::new(
            "secondary-v",
            gpui_kit::component::input::Paste,
            Some("Input"),
        ),
    ];
    bindings.extend(configured_bindings(&preferences));
    let keymap = Keymap::new(bindings);
    let contexts = [
        KeyContext::parse("Reader").unwrap(),
        KeyContext::parse("Input").unwrap(),
    ];
    assert!(
        keymap
            .bindings_for_input(&[Keystroke::parse("secondary-c").unwrap()], &contexts)
            .0
            .is_empty()
    );
    assert!(
        keymap
            .bindings_for_input(&[Keystroke::parse("secondary-alt-c").unwrap()], &contexts)
            .0[0]
            .action()
            .as_any()
            .is::<gpui_kit::component::input::Copy>()
    );
    assert!(
        keymap
            .bindings_for_input(&[Keystroke::parse("secondary-v").unwrap()], &contexts)
            .0[0]
            .action()
            .as_any()
            .is::<gpui_kit::component::input::Paste>()
    );
}

#[test]
fn settings_survive_restart_and_palette_hints_follow_actual_bindings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("preferences.json");
    let mut preferences = Preferences::default();
    preferences
        .keyboard_shortcuts
        .insert("next_article".into(), "alt-j".into());
    preferences
        .keyboard_shortcuts
        .insert("open_settings".into(), String::new());
    preferences.save(&path).unwrap();
    let restored = Preferences::load(&path);
    assert_eq!(restored.keyboard_shortcuts, preferences.keyboard_shortcuts);
    assert_eq!(
        command_shortcuts(catalog::CommandKind::NextArticle, &restored),
        Some(display_shortcut("alt-j"))
    );
    assert_eq!(
        command_shortcuts(catalog::CommandKind::OpenSettings, &restored),
        None
    );
    let legacy: Preferences = serde_json::from_str("{}").unwrap();
    assert!(legacy.keyboard_shortcuts.is_empty());
}

#[test]
fn palette_controls_and_hints_follow_custom_keys_and_clear_alternates() {
    let mut preferences = Preferences::default();
    preferences
        .keyboard_shortcuts
        .insert("palette_up".into(), "alt-up".into());
    preferences
        .keyboard_shortcuts
        .insert("palette_up_alternate".into(), String::new());
    assert!(resolved(&preferences, "up", &["Reader", "Palette", "Input"]).is_empty());
    assert!(resolved(&preferences, "ctrl-p", &["Reader", "Palette", "Input"]).is_empty());
    assert!(
        resolved(&preferences, "alt-up", &["Reader", "Palette", "Input"])[0]
            .action()
            .as_any()
            .is::<PaletteMoveUp>()
    );
    assert_eq!(
        action_shortcuts(&PaletteMoveUp, &preferences),
        Some(display_shortcut("alt-up"))
    );
}
