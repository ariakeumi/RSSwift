import AppKit
import SwiftUI

struct ReaderWindow: View {
    @Bindable var model: ReaderModel
    @State private var columns: NavigationSplitViewVisibility = .all
    @Environment(\.openSettings) private var openSettings
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        NavigationSplitView(columnVisibility: $columns) {
            ReaderSidebar(model: model)
                .navigationSplitViewColumnWidth(min: 188, ideal: 226, max: 310)
        } content: {
            ArticleList(model: model)
                .navigationTitle(model.title(for: model.scope))
                .navigationSplitViewColumnWidth(min: 272, ideal: 335, max: 460)
        } detail: {
            detail
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(nsColor: ReadingPalette.pageBackground))
                .navigationSplitViewColumnWidth(min: 320, ideal: 680)
        }
        .navigationSplitViewStyle(.balanced)
        .searchable(
            text: $model.search, isPresented: $model.searchVisible,
            placement: .toolbar, prompt: Text(model.text("Search articles"))
        )
        .toolbar { toolbar }
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        .onChange(of: model.settingsRequest) { openSettings() }
        .onChange(of: model.preferences.sidebarCollapsed) {
            columns = model.preferences.sidebarCollapsed ? .doubleColumn : .all
        }
        .onChange(of: colorScheme, initial: true) { model.darkAppearance = colorScheme == .dark }
        .sheet(item: $model.imagePreview) { ImagePreview(model: model, preview: $0) }
        .sheet(isPresented: $model.paletteVisible) { CommandPalette(model: model) }
        .background {
            WindowKeyMonitor(handle: handleWindowKey).frame(width: 0, height: 0).accessibilityHidden(true)
        }
        .task(id: model.query) {
            let query = model.query
            if !query.search.isEmpty {
                do { try await Task.sleep(for: .milliseconds(225)) } catch { return }
            }
            await model.reload(query)
        }
        .onChange(of: model.ready) {
            if model.ready {
                columns = model.preferences.sidebarCollapsed ? .doubleColumn : .all
                Task { await model.reload(model.query) }
            }
        }
        .onChange(of: columns) {
            let collapsed = columns == .doubleColumn
            if model.ready && columns != .detailOnly && collapsed != model.preferences.sidebarCollapsed {
                model.setPreference("sidebar_collapsed", \.sidebarCollapsed, collapsed)
            }
        }
        .sheet(isPresented: $model.addFeedVisible) {
            FeedForm(model: model, feed: nil)
        }
        .sheet(item: $model.feedToEdit) { feed in
            FeedForm(model: model, feed: feed)
        }
        .alert(model.text("Remove Subscription"), isPresented: Binding(
            get: { model.removeFeed != nil },
            set: { if !$0 { model.removeFeed = nil } }
        ), presenting: model.removeFeed) { feed in
            Button(model.text("Remove"), role: .destructive) {
                let source = model.source
                Task {
                    do {
                        try await Backend.perform("remove_feed", in: source, ["id": feed.id])
                        if source == model.source {
                            if model.scope == .feed(feed.id) { model.selectScope(.unread) }
                            if model.article?.summary.feedId == feed.id { model.closeArticle() }
                            await model.reload(model.query)
                        }
                    } catch { model.error = error.localizedDescription }
                }
            }
            Button(model.text("Cancel"), role: .cancel) {}
        } message: { feed in
            Text(feed.title)
        }
        .alert(model.text("Mark All as Read"), isPresented: $model.confirmReadAll) {
            Button(model.text("Mark All as Read"), role: .destructive) { Task { await model.markAllRead() } }
            Button(model.text("Cancel"), role: .cancel) {}
        } message: {
            Text(model.title(for: model.scope))
        }
        .alert(model.text("Readers"), isPresented: Binding(
            get: { model.error != nil }, set: { if !$0 { model.error = nil } }
        )) {
            Button(model.text("OK"), role: .cancel) {}
        } message: {
            Text(model.error ?? "")
        }
    }

    private func handleWindowKey(_ event: NSEvent) -> Bool {
        guard let key = ShortcutKey(event) else { return false }
        if key == ShortcutKey(ReaderShortcut.fullScreen) {
            if !event.isARepeat { event.window?.toggleFullScreen(nil) }
            return true
        }
        guard !model.searchVisible, !model.findVisible, !model.paletteVisible,
              (event.window?.firstResponder as? NSTextView)?.isEditable != true else { return false }
        if key.isPlain {
            for action in ReaderAction.allCases where action.binding.key(in: model.preferences) == key {
                guard action.enabled(model) else { continue }
                action.run(model)
                return true
            }
            if model.ready, let index = ReaderShortcut.subscriptions.firstIndex(where: { $0.key(in: model.preferences) == key }) {
                model.selectFeed(at: index)
                return true
            }
        }
        guard model.preferences.vimNavigation else { return false }
        for (binding, action) in ReaderShortcut.vim where binding.key(in: model.preferences) == key {
            guard action.enabled(model) else { continue }
            action.run(model)
            return true
        }
        return false
    }

    @ViewBuilder private var detail: some View {
        if let error = model.startupError {
            ContentUnavailableView {
                Label(model.text("Could not start Readers"), systemImage: "exclamationmark.triangle")
            } description: {
                Text(error)
            } actions: {
                Button(model.text("Try Again")) { Task { await model.start() } }
            }
        } else if let article = model.article {
            ArticleDetail(model: model, article: article)
                .id(article.summary.id)
        } else if model.loadingArticle || !model.ready {
            ProgressView().controlSize(.regular)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if model.source != .local && model.providers[model.source.rawValue] == nil {
            ContentUnavailableView {
                Label(model.source.title, systemImage: "link")
            } description: {
                Text(model.text("Connect a provider in Settings."))
            } actions: {
                SettingsLink {
                    Text(model.text("Settings"))
                }
                .buttonStyle(.glassProminent)
            }
        } else {
            ContentUnavailableView {
                Label(model.text("No Article Selected"), systemImage: "doc.text")
            } description: {
                Text(model.text("Select an article to start reading."))
            } actions: {
                if model.feeds.isEmpty {
                    Button {
                        model.addFeedVisible = true
                    } label: {
                        Label(model.text("Add Subscription"), systemImage: "plus")
                    }
                    .buttonStyle(.glassProminent)
                }
            }
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .navigation) {
            Button {
                model.addFeedVisible = true
            } label: {
                Label(model.text("Add Subscription"), systemImage: "plus")
            }
            .help(model.text("Add Subscription"))
            .disabled(!model.ready)
            Button {
                Task { await model.refresh(force: NSEvent.modifierFlags.contains(.shift)) }
            } label: {
                if model.refreshing {
                    ProgressView().controlSize(.small)
                } else {
                    Label(model.text("Refresh Feeds"), systemImage: "arrow.clockwise")
                }
            }
            .help(model.text("Refresh Feeds"))
            .disabled(!model.ready || model.refreshing)
        }
        ToolbarItemGroup(placement: .primaryAction) {
            if let summary = model.selected {
                Button {
                    Task { await model.mark(summary, field: .read, value: !summary.isRead) }
                } label: {
                    Label(model.text(summary.isRead ? "Mark as Unread" : "Mark as Read"),
                          systemImage: summary.isRead ? "circle" : "circle.inset.filled")
                }
                .help(model.text(summary.isRead ? "Mark as Unread" : "Mark as Read"))
                Button {
                    Task { await model.mark(summary, field: .starred, value: !summary.isStarred) }
                } label: {
                    Label(model.text(summary.isStarred ? "Unstar" : "Star"),
                          systemImage: summary.isStarred ? "star.fill" : "star")
                }
                .help(model.text(summary.isStarred ? "Unstar" : "Star"))
                let hasFullText = model.article?.extracted == true
                let extractTitle = model.text(hasFullText ? "Re-extract Full Text" : "Extract Full Text")
                Button {
                    model.extractSelected()
                } label: {
                    Label(extractTitle, systemImage: hasFullText ? "text.page.fill" : "text.page")
                }
                .help(extractTitle)
                .disabled(model.article?.link == nil || model.articleAction != nil)
                if let url = model.article?.link ?? summary.link {
                    ShareLink(item: url) {
                        Label(model.text("Share"), systemImage: "square.and.arrow.up")
                    }
                    .help(model.text("Share"))
                    Button {
                        NSWorkspace.shared.open(url)
                    } label: {
                        Label(model.text("Open in Browser"), systemImage: "safari")
                    }
                    .help(model.text("Open in Browser"))
                }
            }
            Menu {
                if let summary = model.selected {
                    if summary.link != nil {
                        ArticleActions(model: model, summary: summary, isListContextMenu: false)
                        Divider()
                    }
                    Button(model.text(model.showsTranslation ? "Show Original" : "Translate")) {
                        model.toggleTranslation()
                    }
                    .disabled(model.article == nil || model.articleAction != nil)
                    Button(model.text("Find in Article")) { model.findVisible = true }
                        .disabled(model.article == nil)
                    Divider()
                }
                Button(model.text("Mark All as Read")) { model.confirmReadAll = true }
                    .disabled(model.articles.isEmpty)
                Divider()
                SettingsLink { Text(model.text("Settings")) }
            } label: {
                Label(model.text("More"), systemImage: "ellipsis")
            }
            .help(model.text("More"))
        }
    }
}

private struct ReaderSidebar: View {
    private let rowHeight: CGFloat = 40
    @Bindable var model: ReaderModel

    var body: some View {
        List(selection: Binding<Scope?>(
            get: { model.scope }, set: { if let scope = $0 { model.selectScope(scope) } }
        )) {
            Section {
                shortcut(.unread, tint: .systemBlue, count: model.unreadCount)
                shortcut(.all, tint: .systemOrange)
                shortcut(.starred, tint: .systemYellow)
            }
            Section {
                ForEach(model.sidebarGroups(unreadOnly: model.query.isUnreadScope), id: \.0) { name, feeds in
                    if let name {
                        let expanded = !model.preferences.collapsedFolders.contains(name)
                        folderRow(name, count: feeds.reduce(0) { $0 + $1.unread }, expanded: expanded)
                        if expanded {
                            ForEach(feeds) { feed in feedRow(feed) }
                        }
                    } else {
                        ForEach(feeds) { feed in feedRow(feed) }
                    }
                }
            } header: {
                Text(model.text("Subscriptions"))
                    .foregroundStyle(Color(nsColor: ReadingPalette.sidebarMuted))
            }
        }
        .listStyle(.sidebar)
        .onKeyPress(keys: [.leftArrow, .rightArrow]) { press in
            guard press.modifiers.isEmpty, case .folder(let name) = model.scope else { return .ignored }
            let collapsed = press.key == .leftArrow
            guard model.preferences.collapsedFolders.contains(name) != collapsed else { return .ignored }
            model.setFolder(name, expanded: !collapsed)
            return .handled
        }
        .accessibilityIdentifier("ReaderSidebar")
    }

    private func folderRow(_ name: String, count: Int, expanded: Bool) -> some View {
        let scope = Scope.folder(name)
        return sidebarRow(scope) {
            HStack(spacing: 6) {
                Button {
                    model.setFolder(name, expanded: !expanded)
                } label: {
                    Image(systemName: expanded ? "chevron.down" : "chevron.forward")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(sidebarSecondaryColor(for: scope))
                        .frame(width: 14, height: 22)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(Text(name))
                .accessibilityValue(Text(model.text(expanded ? "Expanded" : "Collapsed")))
                sidebarTitle(name, count: count, scope: scope)
            }
        }
        .contextMenu {
            Button(model.text("Open Folder")) { model.selectScope(scope) }
            if model.source == .local {
                Button(model.text("Move Up")) { moveFolder(name, by: -1) }
                Button(model.text("Move Down")) { moveFolder(name, by: 1) }
            }
        }
    }

    private func moveFolder(_ name: String, by offset: Int) {
        var names = model.sidebarGroups(unreadOnly: false).compactMap(\.0)
        guard let index = names.firstIndex(of: name), names.indices.contains(index + offset) else { return }
        names.swapAt(index, index + offset)
        model.setPreference("folder_order", \.folderOrder, names)
    }

    private func shortcut(_ scope: Scope, tint: NSColor, count: Int = 0) -> some View {
        let title = scope == .all ? model.text("All") : model.title(for: scope)
        return sidebarLabel(title, count: count, scope: scope) {
            Image(systemName: scope.icon)
                .symbolRenderingMode(.monochrome)
                .imageScale(.medium)
                .foregroundStyle(Color(nsColor: tint))
                .accessibilityHidden(true)
        }
    }

    private func feedRow(_ feed: Feed) -> some View {
        let scope = Scope.feed(feed.id)
        let titleSize = max(10, model.preferences.uiFontSize.clampedFont - 1)
        return sidebarRow(scope) {
            HStack(spacing: 6) {
                FeedIcon(model: model, source: feed.iconSource, size: titleSize + 5, showsError: feed.lastError != nil)
                sidebarTitle(feed.title, count: feed.unread, scope: scope, titleSize: titleSize)
            }
        }
        .contextMenu {
            Button(model.text("Refresh Feed")) { Task { await model.refresh(feed: feed) } }
            Button(model.text("Edit Subscription")) { model.feedToEdit = feed }
            if let url = webURL(feed.siteUrl) {
                Link(model.text("Open Website"), destination: url)
            }
            Divider()
            Button(model.text("Remove Subscription"), role: .destructive) { model.removeFeed = feed }
        }
        .help(feed.lastError ?? feed.feedUrl)
    }

    private func sidebarLabel<Icon: View>(
        _ title: String, count: Int, scope: Scope, @ViewBuilder icon: () -> Icon
    ) -> some View {
        sidebarRow(scope) {
            Label {
                sidebarTitle(title, count: count, scope: scope)
            } icon: { icon() }
            .font(.system(size: model.preferences.uiFontSize.clampedFont))
        }
    }

    private func sidebarRow<Content: View>(_ scope: Scope, @ViewBuilder content: () -> Content) -> some View {
        content()
            .frame(maxWidth: .infinity, minHeight: rowHeight)
            .background {
                if model.scope == scope {
                    RoundedRectangle(cornerRadius: 6)
                        .fill(Color(nsColor: ReadingPalette.sidebarSelection))
                        // The native selection extends past the row's content insets.
                        .padding(.horizontal, -7)
                }
            }
            .listRowInsets(.vertical, 0)
            .tag(scope)
    }

    private func sidebarSecondaryColor(for scope: Scope) -> Color {
        Color(nsColor: model.scope == scope ? ReadingPalette.selectedSidebarMuted : ReadingPalette.sidebarMuted)
    }

    private func sidebarTitle(_ title: String, count: Int, scope: Scope, titleSize: Double? = nil) -> some View {
        let size = titleSize ?? model.preferences.uiFontSize.clampedFont
        return HStack(spacing: 6) {
            Text(title)
                .font(.system(size: size))
                .foregroundStyle(Color(nsColor: ReadingPalette.sidebarTitle))
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if count > 0 {
                Text(count, format: .number)
                    .font(.system(size: size - 1, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(sidebarSecondaryColor(for: scope))
                    .fixedSize()
            }
        }
    }
}

private struct FeedIcon: View {
    let model: ReaderModel
    let source: Feed.IconSource?
    let size: CGFloat
    var showsError = false
    @State private var image: NSImage?

    var body: some View {
        Group {
            if let image {
                Image(nsImage: image)
                    .renderingMode(.original)
                    .resizable()
                    .scaledToFit()
            } else {
                Image(systemName: "star.fill")
                    .font(.system(size: size * 0.65))
                    .foregroundStyle(Color(nsColor: ReadingPalette.feedPlaceholderForeground))
                    .frame(width: size, height: size)
                    .background(
                        Color(nsColor: ReadingPalette.feedPlaceholderBackground),
                        in: RoundedRectangle(cornerRadius: size * 0.14)
                    )
            }
        }
        .frame(width: size, height: size)
        .overlay(alignment: .bottomTrailing) {
            if showsError {
                Image(systemName: "exclamationmark.circle.fill")
                    .font(.system(size: 9))
                    .symbolRenderingMode(.palette)
                    .foregroundStyle(.white, .red)
            }
        }
        .accessibilityHidden(true)
        .task(id: source) {
            image = nil
            guard let source else { return }
            let loaded = await model.feedIcon(for: source)
            guard !Task.isCancelled else { return }
            image = loaded
        }
    }
}

private struct ArticleList: View {
    @Bindable var model: ReaderModel
    @Environment(\.colorSchemeContrast) private var colorSchemeContrast

    var body: some View {
        GeometryReader { geometry in
            list
                .overlay(alignment: .top) {
                    // List already scrolls behind the toolbar and insets its first row.
                    ToolbarFade(background: ReadingPalette.listBackground, height: geometry.safeAreaInsets.top)
                        .offset(y: -geometry.safeAreaInsets.top)
                }
        }
        .accessibilityIdentifier("ArticleList")
    }

    private var list: some View {
        let feedsByID = Dictionary(uniqueKeysWithValues: model.feeds.map { ($0.id, $0.iconSource) })
        return Group {
            if model.articles.isEmpty {
                if model.loadingList {
                    ProgressView().controlSize(.small)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ContentUnavailableView {
                        Label(model.text(model.search.isEmpty ? "No Articles" : "No Search Results"),
                              systemImage: model.search.isEmpty ? "tray" : "magnifyingglass")
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            } else {
                ScrollViewReader { proxy in
                    List(selection: Binding(
                        get: { model.selectedID },
                        set: { selection in if let selection { model.open(selection) } }
                    )) {
                        ForEach(model.articles) { summary in
                            let isSelected = model.selectedID == summary.id
                            row(summary, feed: feedsByID[summary.feedId], isSelected: isSelected)
                                .tag(summary.id)
                                .id(summary.id)
                                .listRowSeparator(.hidden)
                                .listRowBackground(
                                    RoundedRectangle(cornerRadius: 8)
                                        .fill(isSelected ? Color(nsColor: ReadingPalette.selectedRow) : .clear)
                                        .padding(.horizontal, 10)
                                )
                                .contextMenu {
                                    ArticleActions(model: model, summary: summary, isListContextMenu: true)
                                }
                        }
                        if model.cursor != nil {
                            Button {
                                Task { await model.reload(model.query, nextPage: true) }
                            } label: {
                                if model.loadingList {
                                    ProgressView().controlSize(.small)
                                } else {
                                    Text(model.text("Load More"))
                                }
                            }
                            .buttonStyle(.plain)
                            .frame(maxWidth: .infinity)
                            .padding(9)
                            .listRowSeparator(.hidden)
                            .onAppear { Task { await model.reload(model.query, nextPage: true) } }
                        }
                    }
                    .listStyle(.inset)
                    .scrollContentBackground(.hidden)
                    .onChange(of: model.selectedID) {
                        if let selected = model.selectedID { proxy.scrollTo(selected) }
                    }
                }
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let status = model.listStatus {
                Text(status)
                    .font(.caption)
                    .foregroundStyle(Color(nsColor: ReadingPalette.listMuted))
                    .frame(maxWidth: .infinity)
                    .padding(7)
                    .background(Color(nsColor: ReadingPalette.listBackground))
            }
        }
        .background(Color(nsColor: ReadingPalette.listBackground))
    }

    private func row(_ summary: ArticleSummary, feed: Feed.IconSource?, isSelected: Bool) -> some View {
        let title = Color(nsColor: ReadingPalette.listTitle)
        let muted = Color(nsColor: isSelected ? ReadingPalette.selectedListMuted : ReadingPalette.listMuted)
        let secondary = colorSchemeContrast == .increased ? title : muted
        let accent = Color(nsColor: ReadingPalette.listAccent)
        let snippet = summary.snippet.split(whereSeparator: \.isNewline).joined(separator: " ")
        return HStack(alignment: .top, spacing: 7) {
            FeedIcon(model: model, source: feed, size: 22)
                .padding(.top, 13)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(summary.feedTitle)
                        .lineLimit(1)
                    Spacer(minLength: 4)
                    if let date = summary.date {
                        Text(date, format: .dateTime.month(.abbreviated).day())
                            .foregroundStyle(title)
                            .fixedSize()
                    }
                    if summary.isStarred {
                        Image(systemName: "star.fill").foregroundStyle(accent)
                    }
                    if summary.readLater {
                        Image(systemName: "bookmark.fill").foregroundStyle(accent)
                    }
                }
                .font(.caption)
                .foregroundStyle(secondary)
                Text(summary.displayTitle(language: model.preferences.translationCode))
                    .font(articleFont.weight(summary.isRead ? .medium : .semibold))
                    .foregroundStyle(summary.isRead ? secondary : title)
                    .lineLimit(2)
                if !snippet.isEmpty {
                    Text(snippet)
                        .font(articleFont)
                        .foregroundStyle(secondary)
                        .lineLimit(1)
                }
            }
        }
        .padding(.vertical, 7)
        .accessibilityElement(children: .combine)
        .accessibilityValue(Text(summary.isRead ? "" : model.text("Unread")))
    }

    private var articleFont: Font {
        let size = model.preferences.articleListFontSize.clampedFont
        let family = model.preferences.articleListFontFamily
        return family.isEmpty ? .system(size: size) : .custom(family, size: size)
    }
}

private struct ToolbarFade: View {
    let background: NSColor
    let height: CGFloat

    var body: some View {
        LinearGradient(colors: [Color(nsColor: background), .clear], startPoint: .top, endPoint: .bottom)
            .frame(height: height)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

private struct ArticleDetail: View {
    @Bindable var model: ReaderModel
    let article: Article
    @FocusState private var findFocused: Bool
    @Environment(\.openURL) private var openURL

    var body: some View {
        GeometryReader { geometry in
            page
                .overlay(alignment: .top) {
                    ToolbarFade(background: ReadingPalette.pageBackground, height: geometry.safeAreaInsets.top)
                }
                .ignoresSafeArea(.container, edges: .top)
        }
    }

    private var page: some View {
        ArticlePage(
            article: article, preferences: model.preferences, translated: model.showsTranslation,
            findQuery: model.findQuery, findBackwards: model.findBackwards, findRequest: model.findRequest,
            openLink: { openURL($0) },
            progress: { model.setReadingProgress($0, for: article.summary.id) },
            quote: { model.selectedQuote = $0 },
            previewImage: { url in Task { await model.previewArticleImage(url) } }
        )
        .overlay(alignment: .bottomTrailing) {
            VStack(alignment: .trailing, spacing: 10) {
                if let action = model.articleAction {
                    HStack(spacing: 9) {
                        ProgressView().controlSize(.small)
                        Text(action)
                    }
                    .padding(.horizontal, 15)
                    .padding(.vertical, 10)
                    .glassEffect(.regular, in: .capsule)
                }
                if model.findVisible {
                    GlassEffectContainer(spacing: 10) {
                        HStack(spacing: 9) {
                            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                            TextField(model.text("Find in Article"), text: $model.findQuery)
                                .textFieldStyle(.plain)
                                .frame(width: 180)
                                .focused($findFocused)
                                .onSubmit { find(backwards: false) }
                                .onChange(of: model.findQuery) { find(backwards: false) }
                            Button { find(backwards: true) } label: { Image(systemName: "chevron.up") }
                                .help(model.text("Previous Match"))
                            Button { find(backwards: false) } label: { Image(systemName: "chevron.down") }
                                .help(model.text("Next Match"))
                            Button { model.findVisible = false } label: { Image(systemName: "xmark") }
                                .help(model.text("Done"))
                        }
                        .buttonStyle(.borderless)
                        .padding(12)
                        .glassEffect(.regular, in: .rect(cornerRadius: 16))
                    }
                    .onAppear { findFocused = true }
                    .onExitCommand { model.findVisible = false }
                }
            }
            .padding(18)
        }
    }

    private func find(backwards: Bool) {
        model.findBackwards = backwards
        model.findRequest += 1
    }
}

private struct ArticleActions: View {
    let model: ReaderModel
    let summary: ArticleSummary
    let isListContextMenu: Bool

    var body: some View {
        if isListContextMenu {
            Button(model.text(summary.isRead ? "Mark as Unread" : "Mark as Read")) {
                Task { await model.mark(summary, field: .read, value: !summary.isRead) }
            }
            Button(model.text(summary.isStarred ? "Unstar" : "Star")) {
                Task { await model.mark(summary, field: .starred, value: !summary.isStarred) }
            }
            Button(model.text(summary.readLater ? "Remove from Read Later" : "Read Later")) {
                Task { await model.mark(summary, field: .later, value: !summary.readLater) }
            }
            Button(model.text("Translate Title")) { Task { await model.translateTitle(summary) } }
        }
        if let url = summary.link {
            if isListContextMenu {
                Divider()
                Link(model.text("Open Original"), destination: url)
            }
            Button(model.text("Copy Link")) { model.copyLink(for: summary) }
            if isListContextMenu {
                ShareLink(item: url) { Text(model.text("Share")) }
            }
        }
    }
}

private extension Double {
    var clampedFont: Double { min(max(self, 10), 30) }
}
