import AppKit
import SwiftUI

struct ReaderShortcut: Identifiable {
    let id: String
    let title: String
    let defaultKey: String

    func rawKey(in preferences: Preferences) -> String {
        preferences.keyboardShortcuts[id] ?? defaultKey
    }

    func key(in preferences: Preferences) -> ShortcutKey? {
        guard let key = ShortcutKey(rawKey(in: preferences)) else { return nil }
        // Imported GPUI preferences can override an unmodified Vim default.
        if id.hasPrefix("vim_"), preferences.keyboardShortcuts[id] == nil,
           Self.application.contains(where: { preferences.keyboardShortcuts[$0.id] != nil && $0.key(in: preferences) == key }) {
            return nil
        }
        return key
    }

    static func subscription(_ index: Int) -> Self {
        Self(id: "select_subscription_\(index)", title: "Switch to subscription \(index)", defaultKey: "secondary-\(index)")
    }

    static let subscriptions = (1...9).map(subscription)

    static let vim: [(binding: Self, action: ReaderAction)] = [
        (.next, "j"), (.previous, "k"), (.nextUnread, "shift-j"), (.previousUnread, "shift-k"),
        (.read, "u"), (.star, "s"), (.saveLater, "l"), (.original, "o"), (.markAll, "shift-a"),
        (.refresh, "r"), (.keyboard, "shift-/"),
    ].map { (action: ReaderAction, key) in
        let id = action == .keyboard ? "vim_show_help" : "vim_\(action.id)"
        return (Self(id: id, title: action.title, defaultKey: key), action)
    }

    private static let application = ReaderAction.allCases.map(\.binding) + subscriptions
    static let editable = application + vim.map(\.binding)
    static let fullScreen = "ctrl-cmd-f"

    // System shortcuts and fixed Readers shortcuts.
    private static let reserved: [(key: String, title: String)] = [
        ("cmd-q", "Quit"), ("cmd-w", "Close Window"), ("cmd-m", "Minimize"),
        ("cmd-h", "Hide Readers"), ("cmd-alt-h", "Hide Others"), (fullScreen, "Enter Full Screen"),
        ("cmd-z", "Undo"), ("cmd-shift-z", "Redo"), ("cmd-x", "Cut"),
        ("cmd-c", "Copy"), ("cmd-v", "Paste"), ("cmd-alt-shift-v", "Paste and Match Style"),
        ("cmd-a", "Select All"), ("cmd-left", "Back"), ("cmd-right", "Forward"),
    ]

    func conflict(for key: ShortcutKey, in preferences: Preferences) -> String? {
        if let reserved = Self.reserved.first(where: { ShortcutKey($0.key) == key }) {
            return reserved.title
        }
        let includeVim = preferences.vimNavigation || id.hasPrefix("vim_")
        return Self.editable.first {
            $0.id != id && (includeVim || !$0.id.hasPrefix("vim_")) && $0.key(in: preferences) == key
        }?.title
    }
}

extension ReaderAction {
    var binding: ReaderShortcut {
        ReaderShortcut(id: id, title: title, defaultKey: defaultKey)
    }
}

struct ShortcutKey: Equatable {
    let key: KeyEquivalent
    let modifiers: EventModifiers

    private static let modifierNames: [(name: String, flag: EventModifiers, symbol: String)] = [
        ("ctrl", .control, "⌃"), ("alt", .option, "⌥"), ("shift", .shift, "⇧"), ("cmd", .command, "⌘"),
    ]

    private static let namedKeys: [(name: String, key: KeyEquivalent, symbol: String)] = [
        ("escape", .escape, "⎋"), ("enter", .return, "↩"), ("tab", .tab, "⇥"), ("space", .space, "␣"),
        ("up", .upArrow, "↑"), ("down", .downArrow, "↓"), ("left", .leftArrow, "←"), ("right", .rightArrow, "→"),
        ("backspace", .delete, "⌫"), ("delete", .deleteForward, "⌦"),
        ("home", .home, "↖"), ("end", .end, "↘"), ("pageup", .pageUp, "⇞"), ("pagedown", .pageDown, "⇟"),
    ] + (1...20).map { number in
        let scalar = UnicodeScalar(Int(NSF1FunctionKey) + number - 1)!
        return ("f\(number)", KeyEquivalent(Character(scalar)), "F\(number)")
    }

    init?(_ raw: String) {
        let raw = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let parts = raw.components(separatedBy: "-")
        // A literal hyphen is the final key in bindings such as "cmd--".
        let isHyphen = raw == "-" || raw.hasSuffix("--")
        let modifiers = parts.dropLast(isHyphen ? 2 : 1)
        let name = isHyphen ? "-" : parts[parts.count - 1]
        var flags: EventModifiers = []
        for modifier in modifiers {
            switch modifier {
            case "secondary", "cmd", "command", "super", "win", "platform": flags.insert(.command)
            case "shift": flags.insert(.shift)
            case "alt", "option": flags.insert(.option)
            case "ctrl", "control": flags.insert(.control)
            default: return nil
            }
        }
        let aliases = ["esc": "escape", "return": "enter", "deleteforward": "delete"]
        let keyName = aliases[name] ?? name
        if let named = Self.namedKeys.first(where: { $0.name == keyName }) {
            key = named.key
        } else if keyName.count == 1, let character = keyName.first {
            key = KeyEquivalent(character)
        } else {
            return nil
        }
        self.modifiers = flags
    }

    init?(_ event: NSEvent) {
        // Strip layout modifiers before resolving the key so ⇧/ and ⌥E
        // keep the same base keys when saved and installed in the menu.
        guard let input = event.characters(byApplyingModifiers: []) ?? event.charactersIgnoringModifiers,
              input.count == 1, let character = input.lowercased().first else { return nil }
        let eventKey: KeyEquivalent
        switch character {
        case "\u{03}": eventKey = .return
        case "\u{08}", "\u{7F}": eventKey = .delete
        default: eventKey = KeyEquivalent(character)
        }
        guard Self.namedKeys.contains(where: { $0.key == eventKey }) ||
            character.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) && $0.properties.generalCategory != .privateUse })
        else { return nil }
        key = eventKey
        var flags: EventModifiers = []
        if event.modifierFlags.contains(.control) { flags.insert(.control) }
        if event.modifierFlags.contains(.option) { flags.insert(.option) }
        if event.modifierFlags.contains(.shift) { flags.insert(.shift) }
        if event.modifierFlags.contains(.command) { flags.insert(.command) }
        modifiers = flags
    }

    var isPlain: Bool { modifiers.intersection([.command, .control, .option]).isEmpty }

    var menuShortcut: KeyboardShortcut? {
        // The reader window handles plain keys so text fields can still receive them.
        isPlain ? nil : KeyboardShortcut(key, modifiers: modifiers)
    }

    var rawValue: String {
        let name = Self.namedKeys.first { $0.key == key }?.name ?? String(key.character)
        let modifiers = Self.modifierNames.filter { modifiers.contains($0.flag) }.map(\.name)
        return (modifiers + [name]).joined(separator: "-")
    }

    var display: String {
        let symbol = Self.namedKeys.first { $0.key == key }?.symbol ?? key.character.uppercased()
        return Self.modifierNames.filter { modifiers.contains($0.flag) }.map(\.symbol).joined() + symbol
    }
}

struct WindowKeyMonitor: NSViewRepresentable {
    let handle: (NSEvent) -> Bool

    func makeNSView(context: Context) -> MonitorView {
        let view = MonitorView()
        view.handle = handle
        return view
    }

    func updateNSView(_ view: MonitorView, context: Context) {
        view.handle = handle
    }

    final class MonitorView: NSView {
        var handle: ((NSEvent) -> Bool)?
        private var monitor: Any?

        override func viewWillMove(toWindow newWindow: NSWindow?) {
            super.viewWillMove(toWindow: newWindow)
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            guard let newWindow else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self, weak newWindow] event in
                guard let newWindow, newWindow.attachedSheet == nil, let eventWindow = event.window,
                      eventWindow === newWindow || eventWindow.attachedSheet === newWindow,
                      self?.handle?(event) == true else { return event }
                return nil
            }
        }
    }
}
