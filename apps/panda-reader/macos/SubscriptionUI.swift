import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct FeedForm: View {
    let model: ReaderModel
    let feed: Feed?
    @Environment(\.dismiss) private var dismiss
    @State private var url = ""
    @State private var title = ""
    @State private var folder = ""
    @State private var translateTitles = false
    @State private var extract = true
    @State private var translate = false
    @State private var saving = false
    @State private var error: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 15) {
            Text(model.text(feed == nil ? "Add Subscription" : "Edit Subscription"))
                .font(.title2.bold())
            Form {
                TextField(model.text("Feed URL"), text: $url, prompt: Text("https://example.org/feed.xml"))
                    .disabled(feed != nil && model.source != .local)
                if feed != nil {
                    TextField(model.text("Title"), text: $title)
                    TextField(model.text("Folder"), text: $folder)
                    Toggle(model.text("Automatically translate titles"), isOn: $translateTitles)
                    Toggle(model.text("Automatically extract full text"), isOn: $extract)
                    Toggle(model.text("Automatically translate article body"), isOn: $translate)
                }
            }
            .formStyle(.columns)
            if let error { Text(model.localizedError(error)).foregroundStyle(.red).textSelection(.enabled) }
            HStack {
                Spacer()
                if saving { ProgressView().controlSize(.small) }
                Button(model.text("Cancel"), role: .cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(model.text(feed == nil ? "Add" : "Save")) { Task { await save() } }
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(saving || url.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(24)
        .frame(width: 490)
        .onAppear {
            if let feed {
                url = feed.feedUrl
                title = feed.title
                folder = feed.folder ?? ""
                translateTitles = feed.autoTranslateTitles
                extract = feed.autoExtractFullText ?? model.preferences.autoExtractFullText
                translate = feed.autoTranslate
            }
        }
    }

    private func save() async {
        let source = model.source
        saving = true
        defer { saving = false }
        error = nil
        do {
            if let feed {
                let folder = folder.trimmingCharacters(in: .whitespacesAndNewlines)
                try await Backend.perform("edit_feed", in: source, [
                    "id": feed.id, "title": title,
                    "folder": (folder.isEmpty ? nil : folder) as String?,
                    "feed_url": url, "auto_translate_titles": translateTitles,
                ])
                if extract != (feed.autoExtractFullText ?? model.preferences.autoExtractFullText) {
                    try await saveReading("auto_extract_full_text", enabled: extract, feed: feed, source: source)
                }
                if translate != feed.autoTranslate {
                    try await saveReading("auto_translate", enabled: translate, feed: feed, source: source)
                }
            } else {
                try await Backend.perform("add_feed", in: source, ["url": url])
            }
            if model.source == source { await model.reload(model.query) }
            dismiss()
        } catch {
            self.error = error.localizedDescription
        }
    }

    private func saveReading(_ setting: String, enabled: Bool, feed: Feed, source: LibrarySource) async throws {
        try await Backend.perform("feed_reading_setting", in: source, [
            "id": feed.id, "setting": setting, "enabled": enabled,
        ])
    }
}

struct OPMLActions: View {
    let model: ReaderModel

    var body: some View {
        Button(model.text("Import OPML…")) { Task { await importOPML() } }
            .disabled(!model.ready)
        Button(model.text("Export OPML…")) { Task { await exportOPML() } }
            .disabled(!model.ready)
    }

    private func importOPML() async {
        let source = model.source
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.init(filenameExtension: "opml") ?? .xml, .xml]
        guard await panel.begin() == .OK, let url = panel.url else { return }
        do {
            let count: Int = try await Backend.call("import_opml", in: source, ["path": url.path])
            if source == model.source {
                model.status = model.text("Imported subscriptions") + " · " + count.formatted()
                await model.reload(model.query)
            }
        } catch { model.error = error.localizedDescription }
    }

    private func exportOPML() async {
        let source = model.source
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.init(filenameExtension: "opml") ?? .xml]
        panel.nameFieldStringValue = "RSSwift.opml"
        guard await panel.begin() == .OK, let url = panel.url else { return }
        do {
            try await Backend.perform("export_opml", in: source, ["path": url.path])
        } catch { model.error = error.localizedDescription }
    }
}

struct SubscriptionSettings: View {
    let model: ReaderModel
    @State private var search = ""
    @State private var edit: Feed?
    @State private var add = false
    @State private var remove: Feed?

    var body: some View {
        Form {
            Section {
                Picker(model.text("Library Source"), selection: Binding(
                    get: { model.source }, set: { model.switchLibrary(to: $0) }
                )) {
                    ForEach(LibrarySource.allCases, id: \.self) { Text(model.text($0.title)).tag($0) }
                }
                TextField(model.text("Search subscriptions"), text: $search)
                HStack {
                    Button(model.text("Add Subscription")) { add = true }
                    OPMLActions(model: model)
                }
            }
            Section(model.text("Subscriptions")) {
                ForEach(filtered) { feed in
                    LabeledContent {
                        Button(model.text("Edit")) { edit = feed }
                        Button(role: .destructive) { remove = feed } label: {
                            Image(systemName: "trash")
                        }
                        .help(model.text("Remove Subscription"))
                    } label: {
                        Text(feed.title)
                        Text(feed.folder ?? feed.feedUrl).lineLimit(1)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .sheet(isPresented: $add) { FeedForm(model: model, feed: nil) }
        .sheet(item: $edit) { FeedForm(model: model, feed: $0) }
        .alert(model.text("Remove Subscription"), isPresented: Binding(
            get: { remove != nil }, set: { if !$0 { remove = nil } }
        ), presenting: remove) { feed in
            Button(model.text("Remove"), role: .destructive) {
                let source = model.source
                Task {
                    do {
                        try await Backend.perform("remove_feed", in: source, ["id": feed.id])
                        if model.source == source {
                            if model.scope == .feed(feed.id) { model.selectScope(.unread) }
                            if model.article?.summary.feedId == feed.id { model.closeArticle() }
                            await model.reload(model.query)
                        }
                    } catch { model.error = error.localizedDescription }
                }
            }
            Button(model.text("Cancel"), role: .cancel) {}
        } message: { Text($0.title) }
    }

    private var filtered: [Feed] {
        model.feeds.filter {
            search.isEmpty || $0.title.localizedStandardContains(search) || $0.feedUrl.localizedStandardContains(search)
        }
    }
}
