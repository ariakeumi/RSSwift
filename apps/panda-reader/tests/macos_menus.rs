// Test native menu state without compiling the desktop view as a test harness.
#![cfg(target_os = "macos")]
#![allow(dead_code)]

#[path = "../src/ui/commands/catalog.rs"]
pub(crate) mod command_catalog;
pub(crate) use command_catalog as catalog;
#[path = "../src/ui/i18n.rs"]
pub(crate) mod i18n;
#[path = "../src/ui/commands/keymap.rs"]
pub(crate) mod keymap;
#[path = "../src/app/preferences.rs"]
pub(crate) mod preferences;

mod app {
    pub(crate) use crate::preferences;
}
mod ui {
    pub(crate) use crate::i18n;
    pub(crate) mod menus {
        pub(crate) use crate::menus::{
            CloseWindow, HideApplication, HideOtherApplications, MinimizeWindow, OpenMainWindow,
            ToggleFullScreen,
        };
    }
    pub(crate) mod commands {
        pub(crate) use crate::command_catalog::CommandKind;
        pub(crate) use crate::keymap;
    }
}
#[path = "../src/ui/menus/catalog.rs"]
mod menus;

use gpui_kit::{Menu, MenuItem, OsAction};
use menus::MenuState;
use panda_core::Scope;
use preferences::Language;

fn find<'a>(menus: &'a [Menu], title: &str) -> &'a MenuItem {
    menus
        .iter()
        .flat_map(|menu| &menu.items)
        .find(|item| matches!(item, MenuItem::Action { name, .. } if name.as_ref() == title))
        .unwrap_or_else(|| panic!("missing menu item {title}"))
}

#[test]
fn article_commands_follow_selection_and_reading_state() {
    let mut state = MenuState::new(Language::English);
    state.reader_active = true;
    let empty = menus::build(&state);
    assert!(find(&empty, "Star").is_disabled());
    let MenuItem::Action { action, .. } = find(&empty, "Star") else {
        panic!()
    };
    assert!(
        action.as_any().is::<gpui_kit::NoAction>(),
        "AppKit validation must not re-enable an unavailable command"
    );
    assert!(find(&empty, "Copy link").is_disabled());

    state.has_article = true;
    state.starred = true;
    state.later = true;
    state.read = true;
    state.has_url = true;
    let selected = menus::build(&state);
    assert!(find(&selected, "Star").is_checked());
    assert!(!find(&selected, "Star").is_disabled());
    assert!(!find(&selected, "Mark as unread").is_disabled());
    assert!(!find(&selected, "Copy link").is_disabled());

    state.reader_active = false; // Settings, an input field, or an overlay is active.
    let blocked = menus::build(&state);
    assert!(find(&blocked, "Star").is_disabled());
    assert!(find(&blocked, "Next article").is_disabled());
}

#[test]
fn scope_sidebar_language_and_provider_are_reflected_in_menus() {
    let mut state = MenuState::new(Language::ZhCn);
    state.scope = Scope::Unread;
    state.sidebar_collapsed = true;
    state.reader_active = true;
    state.local = false;
    let localized = menus::build(&state);
    assert!(localized.iter().any(|menu| menu.name.as_ref() == "文件"));
    assert!(find(&localized, "未读").is_checked());
    assert!(!find(&localized, "全部文章").is_checked());
    assert!(!find(&localized, "显示侧栏").is_disabled());
    state.sidebar_available = false;
    let tiled = menus::build(&state);
    assert!(find(&tiled, "显示侧栏").is_disabled());
    assert!(find(&localized, "导入 OPML…").is_disabled());

    state.language = Language::English;
    state.local = true;
    let english = menus::build(&state);
    assert!(!find(&english, "Import OPML…").is_disabled());
    assert!(english.iter().any(|menu| menu.name.as_ref() == "Window"));
}

#[test]
fn standard_edit_commands_use_the_framework_and_native_selectors() {
    let state = MenuState {
        reader_active: true,
        has_article: true,
        ..MenuState::new(Language::English)
    };
    let menus = menus::build(&state);
    let MenuItem::Action {
        action, os_action, ..
    } = find(&menus, "Copy")
    else {
        panic!()
    };
    assert!(action.as_any().is::<gpui_kit::component::input::Copy>());
    assert!(*os_action == Some(OsAction::Copy));
    let MenuItem::Action {
        action, os_action, ..
    } = find(&menus, "Undo")
    else {
        panic!()
    };
    assert!(action.as_any().is::<gpui_kit::component::input::Undo>());
    assert!(*os_action == Some(OsAction::Undo));
    let MenuItem::Action { action, .. } = find(&menus, "Star") else {
        panic!()
    };
    assert_eq!(
        action.as_any().downcast_ref::<keymap::RunCommand>(),
        Some(&keymap::RunCommand(
            command_catalog::CommandKind::ToggleStar
        ))
    );
}
