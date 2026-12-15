import AppKit
import SwiftUI

enum SettingsPane: String, CaseIterable, Identifiable {
    case general = "General"
    case appearance = "Appearance"
    case reading = "Reading"
    case subscriptions = "Subscriptions"
    case translation = "Translation"
    case plugins = "Plugins"
    case backups = "Backups"
    case keyboard = "Keyboard"
    case advanced = "Advanced"
    case about = "About"

    var id: Self { self }

    var icon: String {
        switch self {
        case .general: "gearshape"
        case .appearance: "circle.lefthalf.filled"
        case .reading: "text.book.closed"
        case .subscriptions: "dot.radiowaves.up.forward"
        case .translation: "translate"
        case .plugins: "puzzlepiece.extension"
        case .backups: "externaldrive"
        case .keyboard: "keyboard"
        case .advanced: "slider.horizontal.3"
        case .about: "info.circle"
        }
    }
}

struct ReaderSettings: View {
    @Bindable var model: ReaderModel
    @State private var columns: NavigationSplitViewVisibility = .all

    var body: some View {
        NavigationSplitView(columnVisibility: $columns) {
            List(SettingsPane.allCases, selection: Binding<SettingsPane?>(
                get: { model.settingsPane }, set: { if let pane = $0 { model.settingsPane = pane } }
            )) { pane in
                Label {
                    Text(model.text(pane.rawValue))
                        .font(.system(size: 15))
                } icon: {
                    Image(systemName: pane.icon)
                }
                .tag(pane)
            }
            .listStyle(.sidebar)
            .navigationSplitViewColumnWidth(176)
            .toolbar(removing: .sidebarToggle)
        } detail: {
            pane
                .navigationTitle(model.text(model.settingsPane.rawValue))
        }
        .frame(minWidth: 710, idealWidth: 760, minHeight: 520, idealHeight: 580)
        .alert(model.text("Readers"), isPresented: Binding(
            get: { model.error != nil },
            set: { if !$0 { model.error = nil } }
        )) {
            Button(model.text("OK"), role: .cancel) {}
        } message: { Text(model.localizedError(model.error ?? "")) }
    }

    @ViewBuilder private var pane: some View {
        switch model.settingsPane {
        case .general: GeneralSettings(model: model)
        case .appearance: AppearanceSettings(model: model)
        case .reading: ReadingSettings(model: model)
        case .subscriptions: SubscriptionSettings(model: model)
        case .translation: TranslationSettings(model: model)
        case .plugins: PluginSettings(model: model)
        case .backups: BackupSettings(model: model)
        case .keyboard: KeyboardSettings(model: model)
        case .advanced: NetworkSettings(model: model)
        case .about: AboutSettings(model: model)
        }
    }
}

extension ReaderModel {
    func setting<Value: Encodable & Sendable>(
        _ key: String, _ path: WritableKeyPath<Preferences, Value>, reloadArticle: Bool = false
    ) -> Binding<Value> {
        Binding(
            get: { self.preferences[keyPath: path] },
            set: { self.setPreference(key, path, $0, reloadArticle: reloadArticle) }
        )
    }
}

private let languages = [
    ("english", "English"), ("zh_cn", "简体中文"), ("zh_tw", "繁體中文"),
    ("japanese", "日本語"), ("french", "Français"), ("german", "Deutsch"),
]

private struct GeneralSettings: View {
    let model: ReaderModel

    var body: some View {
        Form {
            Section {
                Picker(model.text("Language"), selection: model.setting("language", \.language)) {
                    ForEach(languages, id: \.0) { key, title in Text(title).tag(key) }
                }
                Toggle(model.text("Automatically check for updates"),
                       isOn: model.setting("check_for_updates", \.checkForUpdates))
                TextField(model.text("Copy Link Template"), text: model.setting("share_template", \.shareTemplate))
            }
            Section(model.text("Library Source")) {
                Picker(model.text("Library Source"), selection: Binding(
                    get: { model.source }, set: { model.switchLibrary(to: $0) }
                )) {
                    ForEach(LibrarySource.allCases, id: \.self) { Text(model.text($0.title)).tag($0) }
                }
            }
            ProviderForm(model: model, source: .miniflux)
            ProviderForm(model: model, source: .freshRSS)
        }
        .formStyle(.grouped)
    }
}

private struct ProviderForm: View {
    let model: ReaderModel
    let source: LibrarySource
    @State private var endpoint = ""
    @State private var username = ""
    @State private var secret = ""
    @State private var pending = false
    @State private var status: String?
    @State private var confirm = false

    var body: some View {
        Section(source.title) {
            TextField(model.text("Endpoint"), text: $endpoint, prompt: Text(
                source == .miniflux ? "https://miniflux.example.com" : "https://freshrss.example.com/api/greader.php"
            ))
            if source == .freshRSS { TextField(model.text("Username"), text: $username) }
            SecureField(model.text(source == .miniflux ? "API Token" : "API Password"), text: $secret)
            HStack {
                Button(model.text("Connect")) { Task { await connect() } }
                    .disabled(pending || endpoint.isEmpty || secret.isEmpty || (source == .freshRSS && username.isEmpty))
                if model.providers[source.rawValue] != nil {
                    Button(model.text("Disconnect"), role: .destructive) { confirm = true }
                        .disabled(pending)
                }
                if pending { ProgressView().controlSize(.small) }
                if let status { Text(status).foregroundStyle(.secondary) }
            }
        }
        .onAppear(perform: fill)
        .confirmationDialog(model.text("Disconnect"), isPresented: $confirm) {
            Button(model.text("Disconnect"), role: .destructive) {
                Task {
                    pending = true
                    defer { pending = false }
                    do {
                        try await Backend.perform("disconnect", in: source)
                        await model.finishSavingSettings()
                        try await model.loadSettings()
                        fill()
                        status = nil
                        if source == model.source { await model.reload(model.query) }
                    } catch { model.error = error.localizedDescription }
                }
            }
        } message: { Text(source.title) }
    }

    private func fill() {
        let saved = model.providers[source.rawValue]
        endpoint = saved?.endpoint ?? ""
        username = saved?.username ?? ""
        secret = saved?.secret ?? ""
    }

    private func connect() async {
        pending = true
        defer { pending = false }
        do {
            let name: String = try await Backend.call("connect", in: source, [
                "endpoint": endpoint, "username": username, "secret": secret,
            ])
            await model.finishSavingSettings()
            try await model.loadSettings()
            status = name
            if model.source == source {
                await model.refresh()
            } else {
                model.switchLibrary(to: source)
            }
        } catch { model.error = error.localizedDescription }
    }
}

private struct AppearanceSettings: View {
    let model: ReaderModel

    var body: some View {
        Form {
            Section(model.text("Appearance")) {
                Picker(model.text("Theme"), selection: Binding(
                    get: { ["light", "dark"].contains(model.preferences.theme) ? model.preferences.theme : "reeder" },
                    set: { model.setPreference("theme", \.theme, $0) }
                )) {
                    Text(model.text("System")).tag("reeder")
                    Text(model.text("Light")).tag("light")
                    Text(model.text("Dark")).tag("dark")
                }
                NumberSetting(title: model.text("Interface Font Size"),
                              value: model.setting("ui_font_size", \.uiFontSize), range: 11...22)
            }
            Section(model.text("Article List")) {
                TextField(model.text("Font Family"), text: model.setting("article_list_font_family", \.articleListFontFamily),
                          prompt: Text(model.text("System")))
                NumberSetting(title: model.text("Font Size"),
                              value: model.setting("article_list_font_size", \.articleListFontSize), range: 11...25)
            }
        }
        .formStyle(.grouped)
    }
}

private struct ReadingSettings: View {
    let model: ReaderModel

    var body: some View {
        Form {
            Section(model.text("Reading")) {
                Toggle(model.text("Mark as read when opened"),
                       isOn: model.setting("mark_read_on_open", \.markReadOnOpen))
                Toggle(model.text("Remember reading position"),
                       isOn: model.setting("remember_reading_position", \.rememberReadingPosition))
                Toggle(model.text("Hide Images"), isOn: model.setting("hide_images", \.hideImages, reloadArticle: true))
                Toggle(model.text("Indent paragraphs"),
                       isOn: model.setting("paragraph_indent", \.paragraphIndent, reloadArticle: true))
                Toggle(model.text("Automatically extract full text"),
                       isOn: model.setting("auto_extract_full_text", \.autoExtractFullText))
                Picker(model.text("Content Extractor"),
                       selection: model.setting("content_extractor", \.contentExtractor)) {
                    Text("Readability").tag("dom_smoothie")
                    Text("Defuddle").tag("decruft")
                    Text("Trafilatura").tag("trafilatura")
                    Text(model.text("Heuristic")).tag("heuristic")
                }
            }
            Section(model.text("Typography")) {
                Picker(model.text("Font Family"), selection: model.setting("reader_font_family", \.readerFontFamily)) {
                    Text(model.text("Sans Serif")).tag("sans")
                    Text(model.text("Serif")).tag("serif")
                }
                NumberSetting(title: model.text("Title font size"),
                              value: model.setting("reader_title_font_size", \.articleTitleFontSize),
                              range: Preferences.articleTitleSizeRange)
                NumberSetting(title: model.text("Body font size"),
                              value: Binding(get: { model.preferences.articleBodyFontSize },
                                             set: { model.setArticleBodyFontSize($0) }),
                              range: Preferences.articleBodySizeRange)
                NumberSetting(title: model.text("Line Height"),
                              value: model.setting("reader_line_height", \.readerLineHeight), range: 1.15...2.5, step: 0.05)
                NumberSetting(title: model.text("Content Width"),
                              value: model.setting("reader_content_width", \.readerContentWidth), range: 440...1050, step: 20)
                NumberSetting(title: model.text("Paragraph Spacing"),
                              value: model.setting("reader_paragraph_spacing", \.readerParagraphSpacing), range: 0.25...3, step: 0.05)
            }
        }
        .formStyle(.grouped)
    }
}

private struct NumberSetting: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    var step = 1.0

    var body: some View {
        Stepper(value: $value, in: range, step: step) {
            LabeledContent(title, value: value.formatted(.number.precision(.fractionLength(0...2))))
        }
    }
}

private struct NetworkSettings: View {
    let model: ReaderModel
    @State private var mode = "system"
    @State private var proxy = ""
    @State private var ranges = ""
    @State private var saving = false

    var body: some View {
        Form {
            Section(model.text("Article Network")) {
                Picker(model.text("Connection"), selection: $mode) {
                    Text(model.text("System")).tag("system")
                    Text(model.text("Direct")).tag("direct")
                    Text(model.text("Explicit Proxy")).tag("explicit_proxy")
                    Text(model.text("Trusted Transparent Proxy")).tag("trusted_transparent")
                }
                if mode == "explicit_proxy" {
                    TextField(model.text("Proxy URL"), text: $proxy)
                }
                if mode == "trusted_transparent" || mode == "system" {
                    TextField(model.text("Trusted fake IP ranges"), text: $ranges, axis: .vertical)
                }
                Button(model.text("Save Network Settings")) { Task { await save() } }
                    .disabled(saving)
            }
            Section(model.text("Diagnostics")) {
                Toggle(model.text("Detailed sync logging"),
                       isOn: model.setting("detailed_sync_logging", \.detailedSyncLogging))
                Stepper(value: model.setting("sync_log_retention_days", \.syncLogRetentionDays), in: 1...365) {
                    LabeledContent(model.text("Log Retention (Days)"), value: model.preferences.syncLogRetentionDays.formatted())
                }
                Button(model.text("Open Data Folder")) {
                    NSWorkspace.shared.open(URL(fileURLWithPath: model.directory, isDirectory: true))
                }
                .disabled(model.directory.isEmpty)
            }
        }
        .formStyle(.grouped)
        .onAppear {
            mode = model.preferences.articleNetworkMode
            proxy = model.preferences.articleProxyUrl
            ranges = model.preferences.trustedProxyFakeIpRanges
        }
    }

    private func save() async {
        saving = true
        defer { saving = false }
        do {
            let result: Preferences = try await Backend.call("save_preferences", ["patch": Patch(values: [
                "article_network_mode": mode, "article_proxy_url": proxy, "trusted_proxy_fake_ip_ranges": ranges,
            ])])
            model.preferences.articleNetworkMode = result.articleNetworkMode
            model.preferences.articleProxyUrl = result.articleProxyUrl
            model.preferences.trustedProxyFakeIpRanges = result.trustedProxyFakeIpRanges
        } catch { model.error = error.localizedDescription }
    }
}

private struct AboutSettings: View {
    let model: ReaderModel

    var body: some View {
        Form {
            Section {
                HStack(spacing: 15) {
                    Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 58, height: 58)
                    VStack(alignment: .leading) {
                        Text("Readers").font(.title.bold())
                        Text(model.version).foregroundStyle(.secondary)
                    }
                    Spacer()
                }
                if let website = URL(string: "https://yuhangch.github.io/panda-reader/") {
                    Link(model.text("Website"), destination: website)
                }
            }
            Section(model.text("Updates")) {
                Button(model.text("Check for Updates")) { Task { await model.checkUpdates() } }
                    .disabled(model.checkingUpdates)
                if model.checkingUpdates {
                    ProgressView().controlSize(.small)
                } else if let update = model.update {
                    switch update.status {
                    case "ready":
                        HStack {
                            Text(update.version ?? "")
                            Button(model.text("Install Now")) { Task { await model.installUpdate(onQuit: false) } }
                            Button(model.text("Install on Next Launch")) { Task { await model.installUpdate(onQuit: true) } }
                        }
                    case "scheduled": Text(model.text("Update will install on next launch"))
                    case "current": Text(model.text("Readers is up to date"))
                    default:
                        if let message = update.message {
                            Text(model.localizedError(message)).foregroundStyle(.secondary)
                        }
                        if let url = webURL(update.url) { Link(model.text("Download Update"), destination: url) }
                    }
                }
            }
        }
        .formStyle(.grouped)
    }
}
