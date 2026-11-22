//! Global actions and key bindings for Reader.

use super::catalog::{self, CommandKind};
use crate::app::preferences::Preferences;
use gpui_kit::{
    Action, App, DummyKeyboardMapper, KeyBinding, KeyBindingContextPredicate, KeyBindingMetaIndex,
    Keystroke, Unbind, actions,
};
use std::collections::BTreeMap;

actions!(
    panda_reader,
    [
        Quit,
        TogglePalette,
        RefreshFeeds,
        ForceRefreshArticle,
        AddFeed,
        OpenSettings,
        FocusSearch,
        ToggleSidebar,
        NextArticle,
        PreviousArticle,
        NextUnread,
        PreviousUnread,
        ToggleRead,
        ToggleStar,
        ToggleLater,
        OpenOriginal,
        MarkAllRead,
        ShowKeyboardShortcuts,
        PaletteMoveUp,
        PaletteMoveDown,
        PaletteConfirm,
        PaletteDismiss,
        LoadMoreArticles,
        // Vim-only (gated in handlers)
        VimNextArticle,
        VimPreviousArticle,
        VimNextUnread,
        VimPreviousUnread,
        VimToggleRead,
        VimToggleStar,
        VimToggleLater,
        VimOpenOriginal,
        VimMarkAllRead,
        VimRefresh,
        VimShowHelp,
    ]
);

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = panda_reader, no_json)]
pub struct RunCommand(pub CommandKind);

#[derive(Clone, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = panda_reader, no_json)]
pub struct SelectSubscription(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutGroup {
    Application,
    Vim,
    Palette,
    Window,
    Editing,
}

impl ShortcutGroup {
    pub fn title(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Vim => "Vim navigation",
            Self::Palette => "Command Palette",
            Self::Window => "Window",
            Self::Editing => "Edit",
        }
    }
}

pub struct Shortcut {
    pub id: String,
    pub title: &'static str,
    pub default: &'static str,
    pub group: ShortcutGroup,
    pub command: Option<CommandKind>,
    pub action: Box<dyn Action>,
}

impl Shortcut {
    pub fn effective<'a>(&self, overrides: &'a BTreeMap<String, String>) -> &'a str {
        overrides
            .get(&self.id)
            .map(String::as_str)
            .unwrap_or(self.default)
    }

    pub fn active(&self, preferences: &Preferences) -> bool {
        self.group != ShortcutGroup::Vim
            || (preferences.vim_navigation && !self.shadowed_by_custom_shortcut(preferences))
    }

    pub fn shadowed_by_custom_shortcut(&self, preferences: &Preferences) -> bool {
        if self.group != ShortcutGroup::Vim || preferences.keyboard_shortcuts.contains_key(&self.id)
        {
            return false;
        }
        let Ok(key) = normalize_shortcut(self.default) else {
            return false;
        };
        // Explicit application bindings take precedence over Vim defaults.
        // Keep the default intact so clearing the custom key restores it.
        shortcut_catalog().into_iter().any(|other| {
            other.group == ShortcutGroup::Application
                && preferences
                    .keyboard_shortcuts
                    .get(&other.id)
                    .is_some_and(|raw| {
                        !raw.is_empty() && normalize_shortcut(raw).ok().as_deref() == Some(&key)
                    })
        })
    }

    fn context(&self) -> Option<&'static str> {
        match self.group {
            ShortcutGroup::Vim => Some("Reader"),
            ShortcutGroup::Palette => Some("Palette"),
            _ => None,
        }
    }
}

pub fn action_for_command(kind: CommandKind) -> Box<dyn Action> {
    match kind {
        CommandKind::TogglePalette => Box::new(TogglePalette),
        CommandKind::Refresh => Box::new(RefreshFeeds),
        CommandKind::ForceRefreshArticle => Box::new(ForceRefreshArticle),
        CommandKind::AddFeed => Box::new(AddFeed),
        CommandKind::OpenSettings => Box::new(OpenSettings),
        CommandKind::FocusSearch => Box::new(FocusSearch),
        CommandKind::ToggleSidebar => Box::new(ToggleSidebar),
        CommandKind::NextArticle => Box::new(NextArticle),
        CommandKind::PreviousArticle => Box::new(PreviousArticle),
        CommandKind::ShowKeyboardShortcuts => Box::new(ShowKeyboardShortcuts),
        _ => Box::new(RunCommand(kind)),
    }
}

pub fn shortcut_catalog() -> Vec<Shortcut> {
    let mut shortcuts = Vec::new();
    // Stable IDs survive changes to labels, translation and catalog ordering.
    for item in catalog::catalog() {
        let (id, default) = match item.kind {
            CommandKind::TogglePalette => ("toggle_palette", "secondary-k"),
            CommandKind::NextSubscription => ("next_subscription", "ctrl-tab"),
            CommandKind::PreviousSubscription => ("previous_subscription", "ctrl-shift-tab"),
            CommandKind::NextArticle => ("next_article", "secondary-]"),
            CommandKind::PreviousArticle => ("previous_article", "secondary-["),
            CommandKind::NextUnread => ("next_unread", ""),
            CommandKind::PreviousUnread => ("previous_unread", ""),
            CommandKind::GoAll => ("go_all", ""),
            CommandKind::GoUnread => ("go_unread", ""),
            CommandKind::GoStarred => ("go_starred", ""),
            CommandKind::GoLater => ("go_later", ""),
            CommandKind::ToggleRead => ("toggle_read", ""),
            CommandKind::MarkUnread => ("mark_unread", ""),
            CommandKind::ToggleStar => ("toggle_star", ""),
            CommandKind::ToggleLater => ("toggle_later", ""),
            CommandKind::ExtractFullText => ("extract_full_text", ""),
            CommandKind::Translate => ("translate", ""),
            CommandKind::ToggleHideImages => ("toggle_hide_images", ""),
            CommandKind::ToggleTranslationLayout => ("toggle_translation_layout", ""),
            CommandKind::OpenOriginal => ("open_original", ""),
            CommandKind::CopyLink => ("copy_link", ""),
            CommandKind::CopyTitle => ("copy_title", ""),
            CommandKind::Refresh => ("refresh", "secondary-r"),
            CommandKind::ForceRefreshArticle => ("force_refresh_article", "secondary-shift-r"),
            CommandKind::AddFeed => ("add_feed", "secondary-n"),
            CommandKind::MarkAllRead => ("mark_all_read", ""),
            CommandKind::LoadMoreArticles => ("load_more_articles", ""),
            CommandKind::ToggleSidebar => ("toggle_sidebar", "secondary-b"),
            CommandKind::OpenSettings => ("open_settings", "secondary-,"),
            CommandKind::OpenAppearance => ("open_appearance", ""),
            CommandKind::OpenReading => ("open_reading", ""),
            CommandKind::OpenAbout => ("open_about", ""),
            CommandKind::FocusSearch => ("focus_search", "secondary-f"),
            CommandKind::ShowKeyboardShortcuts => ("show_keyboard_shortcuts", "secondary-/"),
        };
        shortcuts.push(Shortcut {
            id: id.into(),
            title: item.title,
            default,
            group: ShortcutGroup::Application,
            command: Some(item.kind),
            action: action_for_command(item.kind),
        });
    }
    macro_rules! shortcut {
        ($id:literal, $title:literal, $keys:literal, $group:ident, $action:expr, $command:expr) => {
            shortcuts.push(Shortcut {
                id: $id.into(),
                title: $title,
                default: $keys,
                group: ShortcutGroup::$group,
                command: $command,
                action: Box::new($action),
            });
        };
    }
    shortcut!("quit", "Quit", "secondary-q", Application, Quit, None);
    for (index, (title, default)) in [
        ("Switch to subscription 1", "secondary-1"),
        ("Switch to subscription 2", "secondary-2"),
        ("Switch to subscription 3", "secondary-3"),
        ("Switch to subscription 4", "secondary-4"),
        ("Switch to subscription 5", "secondary-5"),
        ("Switch to subscription 6", "secondary-6"),
        ("Switch to subscription 7", "secondary-7"),
        ("Switch to subscription 8", "secondary-8"),
        ("Switch to subscription 9", "secondary-9"),
    ]
    .into_iter()
    .enumerate()
    {
        shortcuts.push(Shortcut {
            id: format!("select_subscription_{}", index + 1),
            title,
            default,
            group: ShortcutGroup::Application,
            command: None,
            action: Box::new(SelectSubscription(index)),
        });
    }
    shortcut!(
        "vim_next_article",
        "Next article",
        "j",
        Vim,
        VimNextArticle,
        Some(CommandKind::NextArticle)
    );
    shortcut!(
        "vim_previous_article",
        "Previous article",
        "k",
        Vim,
        VimPreviousArticle,
        Some(CommandKind::PreviousArticle)
    );
    shortcut!(
        "vim_next_unread",
        "Next unread",
        "shift-j",
        Vim,
        VimNextUnread,
        Some(CommandKind::NextUnread)
    );
    shortcut!(
        "vim_previous_unread",
        "Previous unread",
        "shift-k",
        Vim,
        VimPreviousUnread,
        Some(CommandKind::PreviousUnread)
    );
    shortcut!(
        "vim_toggle_read",
        "Toggle read",
        "u",
        Vim,
        VimToggleRead,
        Some(CommandKind::ToggleRead)
    );
    shortcut!(
        "vim_toggle_star",
        "Toggle star",
        "s",
        Vim,
        VimToggleStar,
        Some(CommandKind::ToggleStar)
    );
    shortcut!(
        "vim_toggle_later",
        "Toggle Read Later",
        "l",
        Vim,
        VimToggleLater,
        Some(CommandKind::ToggleLater)
    );
    shortcut!(
        "vim_refresh",
        "Refresh feeds",
        "r",
        Vim,
        VimRefresh,
        Some(CommandKind::Refresh)
    );
    shortcut!(
        "vim_open_original",
        "Open original",
        "o",
        Vim,
        VimOpenOriginal,
        Some(CommandKind::OpenOriginal)
    );
    shortcut!(
        "vim_mark_all_read",
        "Mark all as read",
        "shift-x",
        Vim,
        VimMarkAllRead,
        Some(CommandKind::MarkAllRead)
    );
    shortcut!(
        "vim_show_help",
        "Keyboard shortcuts",
        "shift-/",
        Vim,
        VimShowHelp,
        Some(CommandKind::ShowKeyboardShortcuts)
    );
    shortcut!(
        "palette_dismiss",
        "Close Command Palette",
        "escape",
        Palette,
        PaletteDismiss,
        None
    );
    shortcut!(
        "palette_up",
        "Previous command",
        "up",
        Palette,
        PaletteMoveUp,
        None
    );
    shortcut!(
        "palette_down",
        "Next command",
        "down",
        Palette,
        PaletteMoveDown,
        None
    );
    shortcut!(
        "palette_up_alternate",
        "Previous command (alternate)",
        "ctrl-p",
        Palette,
        PaletteMoveUp,
        None
    );
    shortcut!(
        "palette_down_alternate",
        "Next command (alternate)",
        "ctrl-n",
        Palette,
        PaletteMoveDown,
        None
    );
    shortcut!(
        "palette_confirm",
        "Run selected command",
        "enter",
        Palette,
        PaletteConfirm,
        None
    );
    #[cfg(target_os = "macos")]
    {
        use crate::ui::menus::{
            CloseWindow, HideApplication, HideOtherApplications, MinimizeWindow, OpenMainWindow,
            ToggleFullScreen,
        };
        shortcut!(
            "hide",
            "Hide Readers",
            "cmd-h",
            Window,
            HideApplication,
            None
        );
        shortcut!(
            "hide_others",
            "Hide Others",
            "alt-cmd-h",
            Window,
            HideOtherApplications,
            None
        );
        shortcut!(
            "close_window",
            "Close Window",
            "cmd-w",
            Window,
            CloseWindow,
            None
        );
        shortcut!(
            "minimize",
            "Minimize",
            "cmd-m",
            Window,
            MinimizeWindow,
            None
        );
        shortcut!(
            "fullscreen",
            "Enter Full Screen",
            "ctrl-cmd-f",
            Window,
            ToggleFullScreen,
            None
        );
        shortcut!(
            "open_window",
            "Readers Window",
            "cmd-0",
            Window,
            OpenMainWindow,
            None
        );
    }
    shortcut!(
        "undo",
        "Undo",
        "secondary-z",
        Editing,
        gpui_kit::component::input::Undo,
        None
    );
    shortcut!(
        "redo",
        "Redo",
        "secondary-shift-z",
        Editing,
        gpui_kit::component::input::Redo,
        None
    );
    shortcut!(
        "cut",
        "Cut",
        "secondary-x",
        Editing,
        gpui_kit::component::input::Cut,
        None
    );
    shortcut!(
        "copy",
        "Copy",
        "secondary-c",
        Editing,
        gpui_kit::component::input::Copy,
        None
    );
    shortcut!(
        "paste",
        "Paste",
        "secondary-v",
        Editing,
        gpui_kit::component::input::Paste,
        None
    );
    shortcut!(
        "select_all",
        "Select All",
        "secondary-a",
        Editing,
        gpui_kit::component::input::SelectAll,
        None
    );
    shortcuts
}

pub fn normalize_shortcut(raw: &str) -> Result<String, &'static str> {
    if raw.trim().is_empty() {
        return Ok(String::new());
    }
    if raw.split_whitespace().count() != 1 {
        return Err("Press a single key combination.");
    }
    let key = Keystroke::parse(raw).map_err(|_| "Invalid shortcut.")?;
    if matches!(
        key.key.as_str(),
        "shift" | "control" | "alt" | "platform" | "function" | ""
    ) {
        return Err("Press a key together with the modifiers.");
    }
    Ok(key.unparse())
}

pub fn conflicting_shortcut(id: &str, raw: &str, preferences: &Preferences) -> Option<Shortcut> {
    if raw.is_empty() {
        return None;
    }
    let shortcuts = shortcut_catalog();
    let target = shortcuts.iter().find(|shortcut| shortcut.id == id)?;
    let key = normalize_shortcut(raw).ok()?;
    let mut proposed = preferences.clone();
    proposed
        .keyboard_shortcuts
        .insert(id.to_owned(), key.clone());
    if !target.active(&proposed) {
        return None;
    }
    let target_group = target.group;
    let target_palette = target_group == ShortcutGroup::Palette;
    let command = target.command;
    shortcuts.into_iter().find(|other| {
        other.id != id && other.active(&proposed)
            // Reader-only keys and palette-only keys never run together.
            && !((target_palette && matches!(other.group, ShortcutGroup::Vim | ShortcutGroup::Application))
                || (matches!(target_group, ShortcutGroup::Vim | ShortcutGroup::Application) && other.group == ShortcutGroup::Palette))
            && !(command.is_some() && command == other.command)
            && normalize_shortcut(other.effective(&preferences.keyboard_shortcuts)).ok().as_deref() == Some(key.as_str())
    })
}

pub fn display_shortcut(raw: &str) -> String {
    Keystroke::parse(raw)
        .map(|key| key.to_string())
        .unwrap_or_default()
}

pub fn command_shortcuts(kind: CommandKind, preferences: &Preferences) -> Option<String> {
    let keys = shortcut_catalog()
        .into_iter()
        .filter(|shortcut| shortcut.command == Some(kind) && shortcut.active(preferences))
        .filter_map(|shortcut| {
            let raw = shortcut.effective(&preferences.keyboard_shortcuts);
            (!raw.is_empty()).then(|| display_shortcut(raw))
        })
        .collect::<Vec<_>>();
    (!keys.is_empty()).then(|| keys.join(" / "))
}

pub fn action_shortcuts(action: &dyn Action, preferences: &Preferences) -> Option<String> {
    let keys = shortcut_catalog()
        .into_iter()
        .filter(|shortcut| shortcut.action.partial_eq(action) && shortcut.active(preferences))
        .filter_map(|shortcut| {
            let raw = shortcut.effective(&preferences.keyboard_shortcuts);
            (!raw.is_empty()).then(|| display_shortcut(raw))
        })
        .collect::<Vec<_>>();
    (!keys.is_empty()).then(|| keys.join(" / "))
}

// Identify our own bindings so editing a shortcut can replace them while keeping
// GPUI's input, selection and other component keymaps intact.
const SHORTCUT_META: KeyBindingMetaIndex = KeyBindingMetaIndex(0x50414e44);

pub fn configured_bindings(preferences: &Preferences) -> Vec<KeyBinding> {
    let mut bindings = Vec::new();
    for shortcut in shortcut_catalog() {
        let context = shortcut
            .context()
            .map(|value| KeyBindingContextPredicate::parse(value).unwrap().into());
        // Disable framework defaults for editable actions (such as Copy/Undo) too.
        if !shortcut.default.is_empty() {
            bindings.push(
                KeyBinding::new(
                    shortcut.default,
                    Unbind(shortcut.action.name().into()),
                    shortcut.context(),
                )
                .with_meta(SHORTCUT_META),
            );
        }
        if !shortcut.active(preferences) {
            continue;
        }
        let raw = shortcut.effective(&preferences.keyboard_shortcuts);
        if raw.is_empty() || normalize_shortcut(raw).is_err() {
            continue;
        }
        if let Ok(binding) = KeyBinding::load(
            raw,
            shortcut.action.boxed_clone(),
            context,
            false,
            None,
            &DummyKeyboardMapper,
        ) {
            bindings.push(binding.with_meta(SHORTCUT_META));
            // Printable custom bindings must not consume text input.
            let plain_key = Keystroke::parse(raw).is_ok_and(|key| {
                !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt
            });
            if shortcut.group == ShortcutGroup::Vim
                || (plain_key
                    && shortcut.group != ShortcutGroup::Editing
                    && shortcut.group != ShortcutGroup::Palette)
            {
                bindings.push(
                    KeyBinding::new(raw, Unbind(shortcut.action.name().into()), Some("Input"))
                        .with_meta(SHORTCUT_META),
                );
            }
        }
    }
    bindings
}

pub fn rebind_keys(preferences: &Preferences, cx: &mut App) {
    let inherited = cx
        .key_bindings()
        .borrow()
        .bindings()
        .filter(|binding| binding.meta() != Some(SHORTCUT_META))
        .cloned()
        .collect::<Vec<_>>();
    cx.clear_key_bindings();
    cx.bind_keys(inherited);
    cx.bind_keys(configured_bindings(preferences));
}

pub fn bind_keys(preferences: &Preferences, cx: &mut App) {
    rebind_keys(preferences, cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
}
