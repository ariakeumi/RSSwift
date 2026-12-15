import AppKit
import SwiftUI

enum ReaderAction: String, CaseIterable, Identifiable {
    case palette = "toggle_palette"
    case addFeed = "add_feed"
    case refresh
    case search = "focus_search"
    case sidebar = "toggle_sidebar"
    case next = "next_article"
    case previous = "previous_article"
    case nextUnread = "next_unread"
    case previousUnread = "previous_unread"
    case nextSubscription = "next_subscription"
    case previousSubscription = "previous_subscription"
    case all = "go_all"
    case unread = "go_unread"
    case starred = "go_starred"
    case later = "go_later"
    case read = "toggle_read"
    case markUnread = "mark_unread"
    case star = "toggle_star"
    case saveLater = "toggle_later"
    case markAll = "mark_all_read"
    case extract = "extract_full_text"
    case extractAgain = "force_refresh_article"
    case translate
    case hideImages = "toggle_hide_images"
    case translationLayout = "toggle_translation_layout"
    case original = "open_original"
    case copyLink = "copy_link"
    case copyTitle = "copy_title"
    case more = "load_more_articles"
    case find
    case quote = "quote_poster"
    case settings = "open_settings"
    case appearance = "open_appearance"
    case reading = "open_reading"
    case about = "open_about"
    case keyboard = "show_keyboard_shortcuts"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .palette: "Command Palette"
        case .addFeed: "Add Subscription"
        case .refresh: "Refresh Feeds"
        case .search: "Search Articles"
        case .sidebar: "Toggle Sidebar"
        case .next: "Next Article"
        case .previous: "Previous Article"
        case .nextUnread: "Next Unread"
        case .previousUnread: "Previous Unread"
        case .nextSubscription: "Next Subscription"
        case .previousSubscription: "Previous Subscription"
        case .all: "All Articles"
        case .unread: "Unread"
        case .starred: "Starred"
        case .later: "Read Later"
        case .read: "Toggle Read"
        case .markUnread: "Mark as Unread"
        case .star: "Toggle Star"
        case .saveLater: "Toggle Read Later"
        case .markAll: "Mark All as Read"
        case .extract: "Extract Full Text"
        case .extractAgain: "Force Extract Full Text"
        case .translate: "Translate"
        case .hideImages: "Hide Images"
        case .translationLayout: "Toggle Translation Layout"
        case .original: "Open Original"
        case .copyLink: "Copy Link"
        case .copyTitle: "Copy Title"
        case .more: "Load More"
        case .find: "Find in Article"
        case .quote: "Create Quote Poster"
        case .settings: "Settings"
        case .appearance: "Appearance"
        case .reading: "Reading"
        case .about: "About Readers"
        case .keyboard: "Keyboard Shortcuts"
        }
    }

    var defaultKey: String {
        switch self {
        case .palette: "secondary-k"
        case .addFeed: "secondary-n"
        case .refresh: "secondary-r"
        case .search: "secondary-f"
        case .sidebar: "secondary-b"
        case .next: "secondary-]"
        case .previous: "secondary-["
        case .nextSubscription: "ctrl-tab"
        case .previousSubscription: "ctrl-shift-tab"
        case .extractAgain: "secondary-shift-r"
        case .find: "secondary-option-f"
        case .settings: "secondary-,"
        case .keyboard: "secondary-/"
        default: ""
        }
    }

    @MainActor func enabled(_ model: ReaderModel) -> Bool {
        switch self {
        case .read, .markUnread, .star, .saveLater, .copyTitle: model.selected != nil
        case .translate: model.article != nil && model.articleAction == nil
        case .extract, .extractAgain: model.article?.link != nil && model.articleAction == nil
        case .original, .copyLink: model.selected?.link != nil
        case .find: model.article != nil
        case .quote: !model.selectedQuote.isEmpty
        case .refresh: model.ready && !model.refreshing
        case .markAll: !model.articles.isEmpty
        case .more: model.cursor != nil
        default: model.ready
        }
    }

    @MainActor func run(_ model: ReaderModel) {
        let selected = model.selected
        switch self {
        case .palette: model.paletteVisible.toggle()
        case .addFeed: model.addFeedVisible = true
        case .refresh: Task { await model.refresh() }
        case .search: model.searchVisible = true
        case .sidebar: model.setPreference("sidebar_collapsed", \.sidebarCollapsed, !model.preferences.sidebarCollapsed)
        case .next: Task { await model.moveArticle(1) }
        case .previous: Task { await model.moveArticle(-1) }
        case .nextUnread: Task { await model.moveArticle(1, unread: true) }
        case .previousUnread: Task { await model.moveArticle(-1, unread: true) }
        case .nextSubscription: model.moveSubscription(1)
        case .previousSubscription: model.moveSubscription(-1)
        case .all: model.selectScope(.all)
        case .unread: model.selectScope(.unread)
        case .starred: model.selectScope(.starred)
        case .later: model.selectScope(.later)
        case .read: if let selected { Task { await model.mark(selected, field: .read, value: !selected.isRead) } }
        case .markUnread: if let selected { Task { await model.mark(selected, field: .read, value: false) } }
        case .star: if let selected { Task { await model.mark(selected, field: .starred, value: !selected.isStarred) } }
        case .saveLater: if let selected { Task { await model.mark(selected, field: .later, value: !selected.readLater) } }
        case .markAll: model.confirmReadAll = true
        case .extract, .extractAgain: model.extractSelected()
        case .translate: model.toggleTranslation()
        case .hideImages:
            model.setPreference("hide_images", \.hideImages, !model.preferences.hideImages, reloadArticle: true)
        case .translationLayout:
            let value = model.preferences.translationLayout == "immersive" ? "replaced" : "immersive"
            model.setPreference("translation_layout", \.translationLayout, value, reloadArticle: true)
        case .original: if let url = selected?.link { NSWorkspace.shared.open(url) }
        case .copyLink: if let selected { model.copyLink(for: selected) }
        case .copyTitle:
            if let selected {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(selected.title, forType: .string)
            }
        case .more: Task { await model.reload(model.query, nextPage: true) }
        case .find: model.findVisible = true
        case .quote: Task { await model.createQuotePoster() }
        case .settings: model.showSettings(.general)
        case .appearance: model.showSettings(.appearance)
        case .reading: model.showSettings(.reading)
        case .about: model.showSettings(.about)
        case .keyboard: model.showSettings(.keyboard)
        }
    }
}

struct ReaderCommands: Commands {
    let model: ReaderModel

    var body: some Commands {
        CommandGroup(replacing: .newItem) { command(.addFeed) }
        CommandGroup(after: .newItem) {
            OPMLActions(model: model)
            command(.refresh)
        }
        CommandGroup(replacing: .appInfo) { command(.about) }
        CommandGroup(replacing: .appSettings) {
            SettingsLink { Text(model.text("Settings") + "…") }
                .keyboardShortcut(ReaderAction.settings.binding.key(in: model.preferences)?.menuShortcut)
        }
        CommandGroup(after: .toolbar) {
            command(.sidebar)
            command(.appearance)
            command(.reading)
        }
        CommandGroup(after: .textEditing) {
            command(.search)
            command(.find)
        }
        CommandMenu(model.text("Navigate")) {
            command(.palette)
            Divider()
            command(.all)
            command(.unread)
            command(.starred)
            command(.later)
            Divider()
            command(.nextSubscription)
            command(.previousSubscription)
            Menu(model.text("Switch to Subscription")) {
                ForEach(1...9, id: \.self) { index in
                    Button(index.formatted()) { model.selectFeed(at: index - 1) }
                        .keyboardShortcut(ReaderShortcut.subscriptions[index - 1].key(in: model.preferences)?.menuShortcut)
                }
            }
            Divider()
            command(.next)
            command(.previous)
            command(.nextUnread)
            command(.previousUnread)
            command(.more)
            Divider()
            Button(model.text("Back")) { model.moveHistory(-1) }
                .disabled(!model.canGoBack)
                .keyboardShortcut(.leftArrow, modifiers: .command)
            Button(model.text("Forward")) { model.moveHistory(1) }
                .disabled(!model.canGoForward)
                .keyboardShortcut(.rightArrow, modifiers: .command)
        }
        CommandMenu(model.text("Article")) {
            command(.read)
            command(.markUnread)
            command(.markAll)
            command(.star)
            command(.saveLater)
            Divider()
            command(.extract)
            command(.extractAgain)
            command(.translate)
            command(.translationLayout)
            command(.hideImages)
            Divider()
            command(.original)
            command(.copyLink)
            command(.copyTitle)
            command(.quote)
        }
        CommandGroup(replacing: .help) { command(.keyboard) }
    }

    private func command(_ action: ReaderAction) -> some View {
        Button(model.text(action.title)) { action.run(model) }
            .disabled(!action.enabled(model))
            .keyboardShortcut(action.binding.key(in: model.preferences)?.menuShortcut)
    }
}

struct CommandPalette: View {
    let model: ReaderModel
    @State private var search = ""
    @State private var selected: ReaderAction?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 10) {
            TextField(model.text("Search commands"), text: $search)
                .textFieldStyle(.roundedBorder)
                .onSubmit {
                    if let action = selected ?? actions.first { run(action) }
                }
            List(actions, selection: $selected) { action in
                Button(model.text(action.title)) { run(action) }
                    .buttonStyle(.plain)
                    .tag(action)
            }
        }
        .padding(16)
        .frame(width: 460, height: 380)
        .onChange(of: search) { selected = actions.first }
    }

    private var actions: [ReaderAction] {
        ReaderAction.allCases.filter { action in
            action != .palette && action.enabled(model) &&
            (search.isEmpty || model.text(action.title).localizedStandardContains(search))
        }
    }

    private func run(_ action: ReaderAction) {
        dismiss()
        action.run(model)
    }
}
