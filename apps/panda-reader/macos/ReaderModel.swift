import AppKit
import Observation

@MainActor
@Observable
final class ReaderModel {
    struct Query: Equatable {
        var source: LibrarySource
        var scope: Scope
        var unreadOnly: Bool
        var search: String
        var filteredScope: FilteredScope { scope.filtered(unreadOnly: unreadOnly) }
        var isUnreadScope: Bool { scope == .unread || (scope.isSubscription && unreadOnly) }
    }

    var preferences = Preferences()
    var providers: [String: ProviderSettings] = [:]
    var translator: [String: String] = [:]
    var directory = ""
    var version = ""
    var ready = false
    var settingsPane: SettingsPane = .general
    var settingsRequest = 0
    var searchVisible = false
    var confirmReadAll = false
    var paletteVisible = false
    var error: String?
    var status: String?
    var startupError: String?
    var loadingList = false
    var loadingArticle = false
    var articleAction: String?
    var checkingUpdates = false
    var update: UpdateInfo?

    var scope: Scope = .unread
    var unreadOnly = true
    var search = ""
    var feeds: [Feed] = []
    var articles: [ArticleSummary] = []
    var selectedID: Int64?
    var article: Article?
    var showsTranslation = false
    var findVisible = false
    var findQuery = ""
    var findBackwards = false
    var findRequest = 0
    var selectedQuote = ""
    var imagePreview: PreviewImage?
    var darkAppearance = false
    var cursor: ArticleCursor?
    var addFeedVisible = false
    var feedToEdit: Feed?
    var removeFeed: Feed?

    private var refreshStatus: [LibrarySource: String] = [:]
    private var snapshotToken = UUID()
    private var hasLoadedFeeds = false
    private var activeQuery: Query?
    private var visited: [ArticleSummary] = []
    private var history: [Int64] = []
    private var historyIndex = -1
    private var articleTask: Task<Void, Never>?
    private var preferencesTask: Task<Void, Never>?
    private var titleTask: Task<Void, Never>?
    @ObservationIgnored private var saveProgressTask: Task<Void, Never>?
    @ObservationIgnored private var readingProgress: Double?
    @ObservationIgnored private var progressDeadline = ContinuousClock.now
    @ObservationIgnored private var feedIcons: [Feed.IconSource: NSImage] = [:]
    @ObservationIgnored private var feedIconTasks: [Feed.IconSource: Task<NSImage?, Never>] = [:]
    private var mutations: [String: (UUID, Task<Void, Error>)] = [:]

    var source: LibrarySource { preferences.librarySource }
    var refreshing: Bool { refreshStatus[source] != nil }
    var listStatus: String? { refreshStatus[source] ?? status }
    var query: Query { Query(source: source, scope: scope, unreadOnly: unreadOnly, search: search) }
    var canGoBack: Bool { historyIndex > 0 }
    var canGoForward: Bool { historyIndex + 1 < history.count }
    var selected: ArticleSummary? {
        articles.first(where: { $0.id == selectedID }) ?? article?.summary
    }
    var unreadCount: Int { feeds.reduce(0) { $0 + $1.unread } }

    func feedIcon(for source: Feed.IconSource) async -> NSImage? {
        struct Reply: Decodable, Sendable { let path: String? }

        if let image = feedIcons[source] { return image }
        if let task = feedIconTasks[source] { return await task.value }

        let task = Task { () -> NSImage? in
            let reply: Reply? = try? await Backend.call(
                "feed_icon", ["site_url": source.siteURL, "feed_url": source.feedURL]
            )
            guard let path = reply?.path else { return nil }
            return NSImage(contentsOfFile: path)
        }
        feedIconTasks[source] = task
        let image = await task.value
        feedIcons[source] = image
        feedIconTasks[source] = nil
        return image
    }

    func text(_ key: String) -> String {
        guard preferences.language != "english" else { return key }
        return Backend.localized(key, language: preferences.language)
    }

    func localizedError(_ message: String) -> String {
        guard preferences.language != "english" else { return message }
        return Backend.localized(message, language: preferences.language, isError: true)
    }

    func title(for scope: Scope) -> String {
        switch scope {
        case .all: text("All Articles")
        case .unread: text("Unread")
        case .starred: text("Starred")
        case .later: text("Read Later")
        case .feed(let id): feeds.first(where: { $0.id == id })?.title ?? text("Subscriptions")
        case .folder(let name): name
        }
    }

    func showSettings(_ pane: SettingsPane) {
        settingsPane = pane
        settingsRequest += 1
    }

    func start() async {
        guard !ready else { return }
        do {
            try await loadSettings()
            startupError = nil
            ready = true
            if preferences.checkForUpdates { Task { await checkUpdates() } }
            if source == .local || providers[source.rawValue] != nil {
                Task { await refresh() }
            }
        } catch {
            startupError = error.localizedDescription
        }
    }

    func finishSavingSettings() async {
        await preferencesTask?.value
    }

    func loadSettings() async throws {
        let settings: Startup = try await Backend.call("startup")
        if ready && source != settings.preferences.librarySource {
            resetLibrary()
        }
        preferences = settings.preferences
        providers = settings.providers
        translator = settings.translator
        directory = settings.directory
        version = settings.version
    }

    func setPreference<Value: Encodable & Sendable>(
        _ key: String, _ path: WritableKeyPath<Preferences, Value>, _ value: Value,
        reloadArticle: Bool = false
    ) {
        preferences[keyPath: path] = value
        persistPreferences([key: value], reloadArticle: reloadArticle)
    }

    func setArticleBodyFontSize(_ size: Double) {
        preferences.articleBodyFontSize = size
        persistPreferences([
            "reader_font_size": preferences.readerFontSize,
            "reader_title_font_size": preferences.articleTitleFontSize,
        ])
    }

    func persistPreferences(
        _ patch: [String: any Encodable & Sendable], reloadArticle: Bool = false
    ) {
        let previous = preferencesTask
        preferencesTask = Task {
            await previous?.value
            do {
                let _: Preferences = try await Backend.call("save_preferences", ["patch": Patch(values: patch)])
                if reloadArticle, let selectedID { open(selectedID, recordHistory: false, markOnOpen: false) }
                if patch["auto_translate_titles"] != nil || patch["only_translate_future_titles"] != nil {
                    await reload(query)
                }
            } catch {
                self.error = error.localizedDescription
                try? await loadSettings()
            }
        }
    }

    func switchLibrary(to source: LibrarySource) {
        guard self.source != source else { return }
        resetLibrary()
        setPreference("library_source", \.librarySource, source)
        if source != .local && providers[source.rawValue] != nil {
            Task { await refresh() }
        }
    }

    private func resetLibrary() {
        closeArticle()
        feeds = []
        hasLoadedFeeds = false
        articles = []
        visited = []
        history = []
        historyIndex = -1
        cursor = nil
        scope = .unread
        unreadOnly = true
        search = ""
        status = nil
    }

    func selectScope(_ scope: Scope) {
        if !scope.isSubscription { unreadOnly = scope == .unread }
        self.scope = scope
    }

    func selectFeed(at index: Int) {
        guard let feed = visibleSubscriptions(unreadOnly: query.isUnreadScope)[safe: index] else { return }
        selectScope(.feed(feed.id))
    }

    private func visibleSubscriptions(unreadOnly: Bool) -> [Feed] {
        sidebarGroups(unreadOnly: unreadOnly).flatMap { name, feeds in
            name.map { preferences.collapsedFolders.contains($0) } == true ? [] : feeds
        }
    }

    func moveSubscription(_ offset: Int) {
        let visible = visibleSubscriptions(unreadOnly: query.isUnreadScope)
        if case .feed(let id) = scope, let index = visible.firstIndex(where: { $0.id == id }) {
            selectFeed(at: index + offset)
        } else if !visible.isEmpty {
            selectFeed(at: offset > 0 ? 0 : visible.count - 1)
        }
    }

    func sidebarGroups(unreadOnly: Bool) -> [(String?, [Feed])] {
        let visibleFeeds = unreadOnly ? feeds.filter { $0.unread > 0 } : feeds
        let grouped = Dictionary(grouping: visibleFeeds, by: \.folder)
        let names = grouped.keys.compactMap { $0 }.sorted { first, second in
            let left = preferences.folderOrder.firstIndex(of: first) ?? Int.max
            let right = preferences.folderOrder.firstIndex(of: second) ?? Int.max
            if left != right { return left < right }
            return first.localizedStandardCompare(second) == .orderedAscending
        }
        let folders = names.map { (Optional($0), grouped[$0] ?? []) }
        return folders + [(nil, grouped[nil] ?? [])]
    }

    func setFolder(_ name: String, expanded: Bool) {
        var folders = preferences.collapsedFolders.filter { $0 != name }
        if !expanded { folders.append(name) }
        setPreference("collapsed_folders", \.collapsedFolders, folders)
    }

    private func updateFeeds(_ updatedFeeds: [Feed]) {
        if hasLoadedFeeds && !preferences.collapsedFolders.isEmpty {
            let previousIDs = Set(feeds.map(\.id))
            let foldersWithNewFeeds = Set(updatedFeeds.compactMap { feed in
                previousIDs.contains(feed.id) ? nil : feed.folder
            }.filter { !$0.isEmpty })
            let collapsed = preferences.collapsedFolders.filter { !foldersWithNewFeeds.contains($0) }
            if collapsed != preferences.collapsedFolders {
                setPreference("collapsed_folders", \.collapsedFolders, collapsed)
            }
        }
        feeds = updatedFeeds
        hasLoadedFeeds = true
    }

    func reload(_ current: Query, nextPage: Bool = false, automaticTitles: Bool = true) async {
        guard ready, current == query else { return }
        let page = nextPage ? cursor : nil
        if nextPage && (loadingList || page == nil) { return }
        let token = UUID()
        snapshotToken = token
        if current != activeQuery {
            visited = []
            articles = []
            cursor = nil
            titleTask?.cancel()
            activeQuery = current
        }
        loadingList = true
        defer { if snapshotToken == token { loadingList = false } }
        var arguments: [String: any Encodable & Sendable] = [
            "scope": current.filteredScope, "search": current.search, "limit": 60,
        ]
        if let page {
            arguments["after"] = Patch(values: [
                "id": page.id, "published_at": page.publishedAt as String?,
            ])
        }
        do {
            let snapshot: Snapshot = try await Backend.call("snapshot", in: current.source, arguments)
            guard snapshotToken == token, current == query, !Task.isCancelled else { return }
            if !nextPage {
                updateFeeds(snapshot.feeds)
                var firstPage = snapshot.articles
                if current.isUnreadScope {
                    let existing = Set(firstPage.map(\.id))
                    firstPage += visited.filter { !existing.contains($0.id) }
                    firstPage.sort { ($0.publishedAt ?? "", $0.id) > ($1.publishedAt ?? "", $1.id) }
                }
                articles = firstPage
            } else {
                let existing = Set(articles.map(\.id))
                articles += snapshot.articles.filter { !existing.contains($0.id) }
            }
            if snapshot.hasMore, let last = snapshot.articles.last {
                cursor = ArticleCursor(id: last.id, publishedAt: last.publishedAt)
            } else {
                cursor = nil
            }
            if automaticTitles { translateTitles(in: snapshot.articles, query: current) }
        } catch {
            if snapshotToken == token && current == query && !Task.isCancelled {
                self.error = error.localizedDescription
            }
        }
    }

    func refreshPeriodically() async {
        while true {
            do {
                try await Task.sleep(for: .seconds(15 * 60))
                try Task.checkCancellation()
            } catch { return }
            if source == .local || providers[source.rawValue] != nil {
                await refresh(inBackground: true)
            }
        }
    }

    func refresh(force: Bool = false, feed: Feed? = nil, inBackground: Bool = false) async {
        guard ready, !refreshing else { return }
        let workspace = source
        refreshStatus[workspace] = text("Syncing…")
        status = nil
        let updates = Task {
            while !Task.isCancelled {
                do {
                    try await Task.sleep(for: .milliseconds(350))
                    let progress: RefreshProgress = try await Backend.call("refresh_progress", in: workspace)
                    if !Task.isCancelled, let label = progress.label { refreshStatus[workspace] = label }
                } catch { return }
            }
        }
        defer {
            updates.cancel()
            refreshStatus[workspace] = nil
        }
        var arguments: [String: any Encodable & Sendable] = ["force": force]
        if let feed { arguments["id"] = feed.id }
        do {
            let result: RefreshResult = try await Backend.call("refresh", in: workspace, arguments)
            if let lastRefreshAt = result.lastRefreshAt { preferences.lastRefreshAt = lastRefreshAt }
            guard source == workspace else { return }
            status = result.count == 0 ? nil : text("Refresh complete") + " · " + result.count.formatted()
            await reload(query)
        } catch {
            guard source == workspace else { return }
            if inBackground {
                status = localizedError(error.localizedDescription)
            } else {
                self.error = error.localizedDescription
            }
        }
    }

    func open(_ id: Int64, recordHistory: Bool = true, markOnOpen: Bool = true) {
        let workspace = source
        if id != selectedID {
            closeArticle()
            selectedID = id
            showsTranslation = false
        } else {
            articleTask?.cancel()
        }
        if recordHistory && history[safe: historyIndex] != id {
            history = Array(history.prefix(historyIndex + 1))
            history.append(id)
            historyIndex = history.count - 1
        }
        loadingArticle = article == nil
        articleAction = nil
        articleTask = Task {
            defer {
                if !Task.isCancelled && selectedID == id && source == workspace {
                    loadingArticle = false
                    articleAction = nil
                }
            }
            do {
                var loaded = try await fetchArticle(id, in: workspace, translated: showsTranslation)
                guard !Task.isCancelled, selectedID == id, source == workspace else { return }
                article = loaded
                loadingArticle = false
                if markOnOpen && preferences.markReadOnOpen && !loaded.summary.isRead {
                    await mark(loaded.summary, field: .read, value: true)
                } else if query.isUnreadScope {
                    remember(loaded.summary)
                }
                guard !Task.isCancelled, markOnOpen, selectedID == id, source == workspace else { return }
                let feed = feeds.first { $0.id == loaded.summary.feedId }
                if !loaded.extracted && (feed?.autoExtractFullText ?? preferences.autoExtractFullText) && loaded.link != nil {
                    articleAction = text("Extracting full text…")
                    do {
                        try await Backend.perform("extract", in: workspace, ["id": id, "force": false])
                        guard !Task.isCancelled, selectedID == id, source == workspace else { return }
                        loaded = try await fetchArticle(id, in: workspace, translated: showsTranslation)
                        if !Task.isCancelled, selectedID == id, source == workspace { article = loaded }
                    } catch {
                        // Keep the feed's content readable if automatic extraction fails.
                    }
                }
                if feed?.autoTranslate == true && !Task.isCancelled && selectedID == id && source == workspace {
                    await translate(loaded, in: workspace)
                }
            } catch {
                if !Task.isCancelled, selectedID == id, source == workspace {
                    self.error = error.localizedDescription
                }
            }
        }
    }

    private func fetchArticle(_ id: Int64, in source: LibrarySource, translated: Bool) async throws -> Article {
        try await Backend.call("article", in: source, ["id": id, "translated": translated])
    }

    func closeArticle() {
        let prior = selectedID
        let workspace = source
        flushReadingProgress()
        articleTask?.cancel()
        if let prior {
            Task { try? await Backend.perform("cancel_article_work", in: workspace, ["id": prior]) }
        }
        selectedID = nil
        article = nil
        loadingArticle = false
        articleAction = nil
        findVisible = false
        findQuery = ""
        selectedQuote = ""
    }

    func setReadingProgress(_ progress: Double, for id: Int64) {
        guard preferences.rememberReadingPosition, selectedID == id else { return }
        readingProgress = progress
        progressDeadline = .now + .milliseconds(600)
        guard saveProgressTask == nil else { return }
        saveProgressTask = Task { [weak self] in
            while let deadline = self?.progressDeadline, deadline > .now {
                do { try await Task.sleep(until: deadline) } catch { return }
            }
            self?.flushReadingProgress()
        }
    }

    private func flushReadingProgress() {
        saveProgressTask?.cancel()
        saveProgressTask = nil
        guard let id = selectedID, let progress = readingProgress else { return }
        readingProgress = nil
        let workspace = source
        Task {
            try? await Backend.perform("reading_progress", in: workspace, ["id": id, "progress": progress])
        }
    }

    func moveHistory(_ offset: Int) {
        let destination = historyIndex + offset
        guard let id = history[safe: destination] else { return }
        historyIndex = destination
        open(id, recordHistory: false)
    }

    func moveArticle(_ offset: Int, unread: Bool = false) async {
        let initial = query
        while initial == query {
            let position = selectedID.flatMap { id in articles.firstIndex { $0.id == id } }
            let start = position.map { $0 + offset } ?? (offset > 0 ? 0 : articles.count - 1)
            let candidates = offset > 0
                ? Array(articles.dropFirst(max(0, start)))
                : Array(articles.prefix(max(0, start + 1)).reversed())
            if let summary = candidates.first(where: { !unread || !$0.isRead }) {
                open(summary.id)
                return
            }
            guard offset > 0, cursor != nil, !loadingList else { break }
            let priorCount = articles.count
            await reload(query, nextPage: true)
            if articles.count == priorCount { break }
        }
        if offset > 0, initial == query, case .feed(let id) = scope {
            let visible = visibleSubscriptions(unreadOnly: false)
            guard let index = visible.firstIndex(where: { $0.id == id }) else { return }
            for feed in visible.dropFirst(index + 1) where !unreadOnly || feed.unread > 0 {
                selectScope(.feed(feed.id))
                let destination = query
                await reload(destination)
                guard destination == query else { return }
                if let first = articles.first(where: { !unread || !$0.isRead }) {
                    open(first.id)
                    return
                }
            }
        }
    }

    func mark(_ summary: ArticleSummary, field: Mark, value: Bool) async {
        let workspace = source
        let id = summary.id
        let key = "\(workspace.rawValue):\(id):\(field.rawValue)"
        let token = UUID()
        let previous = mutations[key]?.1
        let task = Task {
            _ = await previous?.result
            try await Backend.perform("mark", in: workspace, ["id": id, "field": field.rawValue, "value": value])
        }
        mutations[key] = (token, task)
        updateMark(summary, field: field, value: value)
        do {
            try await task.value
        } catch {
            if workspace == source && mutations[key]?.0 == token {
                if let saved = try? await fetchArticle(id, in: workspace, translated: showsTranslation) {
                    updateMark(saved.summary, field: field, value: field.value(in: saved.summary))
                } else {
                    updateMark(summary, field: field, value: field.value(in: summary))
                }
                self.error = error.localizedDescription
            }
        }
        if mutations[key]?.0 == token {
            mutations[key] = nil
            if workspace == source { await reload(query) }
        }
    }

    private func updateMark(_ summary: ArticleSummary, field: Mark, value: Bool) {
        let id = summary.id
        var updated = articles.first(where: { $0.id == id }) ?? summary
        field.set(value, in: &updated)
        if let index = articles.firstIndex(where: { $0.id == id }) { articles[index] = updated }
        if var current = article, current.summary.id == id {
            field.set(value, in: &current.summary)
            article = current
        }
        if query.isUnreadScope && (field == .read || visited.contains(where: { $0.id == id })) { remember(updated) }
    }

    private func remember(_ summary: ArticleSummary) {
        visited.removeAll { $0.id == summary.id }
        if summary.isRead {
            visited.insert(summary, at: 0)
            visited = Array(visited.prefix(3))
        }
    }

    func markAllRead() async {
        let current = query
        do {
            let count: Int = try await Backend.call("mark_all_read", in: current.source, [
                "scope": current.filteredScope, "search": current.search,
            ])
            if current.source == source {
                if current == query, let selectedID,
                   let selected = articles.first(where: { $0.id == selectedID && !$0.isRead }) {
                    updateMark(selected, field: .read, value: true)
                }
                status = text("Mark All as Read") + " · " + count.formatted()
                await reload(query)
            }
        } catch { self.error = error.localizedDescription }
    }

    func extractSelected() {
        guard let article else { return }
        articleTask?.cancel()
        let workspace = source
        let id = article.summary.id
        articleAction = text("Extracting full text…")
        articleTask = Task {
            defer { if !Task.isCancelled && selectedID == id && source == workspace { articleAction = nil } }
            do {
                try await Backend.perform("extract", in: workspace, ["id": id, "force": true])
                let loaded = try await fetchArticle(id, in: workspace, translated: showsTranslation)
                if !Task.isCancelled, selectedID == id, source == workspace { self.article = loaded }
            } catch {
                if !Task.isCancelled, selectedID == id, source == workspace { self.error = error.localizedDescription }
            }
        }
    }

    func toggleTranslation() {
        guard let article else { return }
        if showsTranslation {
            showsTranslation = false
            open(article.summary.id, recordHistory: false, markOnOpen: false)
        } else {
            articleTask?.cancel()
            let workspace = source
            articleTask = Task { await translate(article, in: workspace) }
        }
    }

    private func translate(_ article: Article, in workspace: LibrarySource) async {
        let id = article.summary.id
        articleAction = text("Translating…")
        defer { if !Task.isCancelled && selectedID == id && source == workspace { articleAction = nil } }
        do {
            var translation: Article
            if article.translated && article.translatedLang == preferences.translationCode {
                translation = try await fetchArticle(id, in: workspace, translated: true)
                if translation.blocks == article.blocks {
                    translation = try await Backend.call("translate", in: workspace, ["id": id, "revision": article.revision])
                }
            } else {
                translation = try await Backend.call("translate", in: workspace, ["id": id, "revision": article.revision])
            }
            if !Task.isCancelled, selectedID == id, source == workspace {
                showsTranslation = true
                self.article = translation
            }
        } catch {
            if !Task.isCancelled, selectedID == id, source == workspace { self.error = error.localizedDescription }
        }
    }

    private struct TitleInput: Encodable, Sendable { let id: Int64; let title: String }

    private func translateTitles(in summaries: [ArticleSummary], query current: Query) {
        let items = summaries.filter {
            (preferences.autoTranslateTitles || $0.feedAutoTranslateTitles)
            && (!preferences.onlyTranslateFutureTitles || $0.titleIsFuture)
            && ($0.autoTranslatedTitleLang != preferences.translationCode || $0.autoTranslatedTitle == nil)
        }
        guard !items.isEmpty else { return }
        titleTask?.cancel()
        titleTask = Task {
            do {
                try await Backend.perform("translate_titles", in: current.source, [
                    "items": items.map { TitleInput(id: $0.id, title: $0.title) }, "force": false,
                ])
                if !Task.isCancelled, current == query {
                    await reload(current, automaticTitles: false)
                }
            } catch {
                // Title translation is opportunistic and follows the saved provider configuration.
            }
        }
    }

    func translateTitle(_ summary: ArticleSummary) async {
        let workspace = source
        do {
            try await Backend.perform("translate_titles", in: workspace, [
                "items": [TitleInput(id: summary.id, title: summary.title)], "force": true,
            ])
            if workspace == source { await reload(query, automaticTitles: false) }
        } catch { self.error = error.localizedDescription }
    }

    func copyLink(for article: ArticleSummary) {
        guard let url = article.link else { return }
        let text = preferences.shareTemplate
            .replacingOccurrences(of: "{title}", with: article.title)
            .replacingOccurrences(of: "{url}", with: url.absoluteString)
            .replacingOccurrences(of: "\\n", with: "\n")
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func createQuotePoster() async {
        guard let article, !selectedQuote.isEmpty else { return }
        let id = article.summary.id
        let workspace = source
        do {
            let png: Data = try await Backend.call("quote_poster", in: workspace, [
                "id": id, "quote": selectedQuote, "translated": showsTranslation, "dark": darkAppearance,
            ])
            if source == workspace && selectedID == id {
                imagePreview = PreviewImage(bytes: png, title: text("Quote Poster"))
            }
        } catch { self.error = error.localizedDescription }
    }

    func previewArticleImage(_ sourceURL: URL) async {
        guard let article else { return }
        let id = article.summary.id
        let workspace = source
        do {
            let image: ArticleImage = try await Backend.call("image", [
                "url": sourceURL.absoluteString, "referer": article.link?.absoluteString as String?,
            ])
            if workspace == source && selectedID == id {
                imagePreview = PreviewImage(bytes: image.bytes, title: text("Image"))
            }
        } catch { self.error = error.localizedDescription }
    }

    func checkUpdates() async {
        guard !checkingUpdates else { return }
        checkingUpdates = true
        defer { checkingUpdates = false }
        do { update = try await Backend.call("check_updates") }
        catch { update = UpdateInfo(status: "error", version: nil, message: error.localizedDescription, url: nil) }
    }

    func installUpdate(onQuit: Bool) async {
        do {
            try await Backend.perform("install_update", ["on_quit": onQuit])
            if onQuit {
                update = UpdateInfo(status: "scheduled", version: update?.version, message: nil, url: update?.url)
            } else {
                NSApplication.shared.terminate(nil)
            }
        } catch { self.error = error.localizedDescription }
    }
}

private struct RefreshResult: Decodable, Sendable {
    let count: Int
    let lastRefreshAt: String?
}

private struct RefreshProgress: Decodable, Sendable {
    let label: String?
}

struct ArticleImage: Decodable, Sendable {
    let bytes: Data
    let mime: String
}

struct PreviewImage: Identifiable {
    let id = UUID()
    let bytes: Data
    let title: String
}

// Encoding a patch at the call site keeps preference and wire keys explicit.
struct Patch: Encodable, Sendable {
    let values: [String: any Encodable & Sendable]

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: Key.self)
        for (name, value) in values {
            try container.encode(value, forKey: Key(stringValue: name))
        }
    }

    private struct Key: CodingKey {
        let stringValue: String
        let intValue: Int? = nil
        init(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { return nil }
    }
}

extension Collection {
    fileprivate subscript(safe index: Index) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}
