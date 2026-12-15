import AppKit
import SwiftUI

struct KeyboardSettings: View {
    let model: ReaderModel
    @State private var search = ""
    @State private var editing: ReaderShortcut?
    @State private var vimError: String?

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 12) {
                    TextField(model.text("Search commands"), text: $search)
                        .textFieldStyle(.roundedBorder)
                    Button(model.text("Restore defaults"), action: restoreDefaults)
                        .disabled(!ReaderShortcut.editable.contains { model.preferences.keyboardShortcuts[$0.id] != nil })
                }
                Text(model.text("Click a shortcut and press the new key combination. Changes take effect immediately."))
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            .padding()
            Divider()
            Form {
                Section {
                    Toggle(model.text("Vim navigation"), isOn: Binding(
                        get: { model.preferences.vimNavigation },
                        set: setVimNavigation
                    ))
                    .accessibilityLabel(model.text("Vim navigation"))
                    if let vimError { Text(vimError).font(.callout).foregroundStyle(.red) }
                }
                if visibleGroups.isEmpty {
                    ContentUnavailableView(model.text("No matching commands"), systemImage: "magnifyingglass")
                }
                ForEach(visibleGroups, id: \.title) { group in
                    Section(model.text(group.title)) {
                        ForEach(group.shortcuts) { binding in
                            LabeledContent {
                                Button { editing = binding } label: {
                                    let key = binding.key(in: model.preferences)
                                    Text(key?.display ?? model.text("Not assigned"))
                                        .font(key == nil ? .callout : .callout.monospaced())
                                        .foregroundStyle(key == nil ? .secondary : .primary)
                                        .padding(.horizontal, 8)
                                        .frame(minWidth: 64)
                                }
                                .accessibilityLabel(model.text(binding.title))
                                .accessibilityValue(value(for: binding))
                            } label: {
                                Text(model.text(binding.title))
                            }
                        }
                    }
                }
            }
            .formStyle(.grouped)
        }
        .sheet(item: $editing) { binding in
            ShortcutEditor(model: model, binding: binding)
        }
        .onChange(of: model.preferences.keyboardShortcuts) { vimError = nil }
    }

    private var visibleGroups: [(title: String, shortcuts: [ReaderShortcut])] {
        let query = search.trimmingCharacters(in: .whitespacesAndNewlines)
        let byGroup = Dictionary(grouping: ReaderAction.allCases, by: \.shortcutGroup)
        let groups = ["Application", "Navigate", "Article"].map { ($0, byGroup[$0, default: []].map(\.binding)) } +
            [("Subscriptions", ReaderShortcut.subscriptions), ("Vim navigation", ReaderShortcut.vim.map(\.binding))]
        return groups.compactMap { title, shortcuts in
            let matches = query.isEmpty ? shortcuts : shortcuts.filter { binding in
                [binding.title, model.text(binding.title), value(for: binding), binding.rawKey(in: model.preferences)]
                    .contains { $0.localizedStandardContains(query) }
            }
            return matches.isEmpty ? nil : (title, matches)
        }
    }

    private func value(for binding: ReaderShortcut) -> String {
        binding.key(in: model.preferences)?.display ?? model.text("Not assigned")
    }

    private func restoreDefaults() {
        var overrides = model.preferences.keyboardShortcuts
        for binding in ReaderShortcut.editable {
            overrides.removeValue(forKey: binding.id)
        }
        model.setPreference("keyboard_shortcuts", \.keyboardShortcuts, overrides)
    }

    private func setVimNavigation(_ enabled: Bool) {
        var proposed = model.preferences
        proposed.vimNavigation = enabled
        if enabled {
            for (binding, _) in ReaderShortcut.vim {
                if let key = binding.key(in: proposed), let conflict = binding.conflict(for: key, in: proposed) {
                    vimError = "\(key.display) · " + conflictMessage(model, conflict)
                    return
                }
            }
        }
        vimError = nil
        model.setPreference("vim_navigation", \.vimNavigation, enabled)
    }
}

private extension ReaderAction {
    var shortcutGroup: String {
        switch self {
        case .next, .previous, .nextUnread, .previousUnread, .all, .unread, .starred, .later, .more,
             .nextSubscription, .previousSubscription:
            "Navigate"
        case .read, .markUnread, .star, .saveLater, .markAll, .extract, .extractAgain, .translate,
             .hideImages, .translationLayout, .original, .copyLink, .copyTitle, .find, .quote:
            "Article"
        default:
            "Application"
        }
    }
}

private struct ShortcutEditor: View {
    let model: ReaderModel
    let binding: ReaderShortcut
    @Environment(\.dismiss) private var dismiss
    @State private var error: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(model.text(binding.title)).font(.headline)
                Text(model.text("Press shortcut…")).foregroundStyle(.secondary)
            }
            if let error {
                Label(error, systemImage: "exclamationmark.circle")
                    .font(.callout)
                    .foregroundStyle(.red)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            HStack {
                Button(model.text("Clear shortcut")) { save(nil) }
                    .disabled(binding.rawKey(in: model.preferences).isEmpty)
                Button(model.text("Reset")) { save(ShortcutKey(binding.defaultKey)) }
                    .disabled(model.preferences.keyboardShortcuts[binding.id] == nil)
                Spacer()
                Button(model.text("Cancel"), role: .cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
            }
        }
        .padding(20)
        .frame(width: 410)
        .background {
            WindowKeyMonitor(handle: capture)
                .frame(width: 0, height: 0)
                .accessibilityHidden(true)
        }
    }

    private func capture(_ event: NSEvent) -> Bool {
        guard !event.isARepeat else { return true }
        guard let key = ShortcutKey(event) else {
            error = model.text("Invalid shortcut.")
            return true
        }
        if key.key == .escape && key.modifiers.isEmpty {
            dismiss()
        } else {
            save(key)
        }
        return true
    }

    private func save(_ key: ShortcutKey?) {
        var proposed = model.preferences
        proposed.keyboardShortcuts[binding.id] = key == ShortcutKey(binding.defaultKey) ? nil : key?.rawValue ?? ""
        if let key = binding.key(in: proposed), let conflict = binding.conflict(for: key, in: proposed) {
            error = conflictMessage(model, conflict)
            return
        }
        if proposed.keyboardShortcuts != model.preferences.keyboardShortcuts {
            model.setPreference("keyboard_shortcuts", \.keyboardShortcuts, proposed.keyboardShortcuts)
        }
        dismiss()
    }
}

@MainActor private func conflictMessage(_ model: ReaderModel, _ command: String) -> String {
    model.text("Shortcut is already used by {}.").replacingOccurrences(of: "{}", with: model.text(command))
}
