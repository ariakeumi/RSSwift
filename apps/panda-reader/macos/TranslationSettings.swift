import SwiftUI

private let translationProviders = [
    ("azure", "Azure Translator"), ("volcengine", "Volcengine"),
    ("open_ai_compatible", "OpenAI-compatible"), ("anthropic", "Anthropic"), ("gemini", "Gemini"),
]

struct TranslationSettings: View {
    let model: ReaderModel
    @State private var fields: [String: String] = [:]
    @State private var usage: [TranslationUsage]?
    @State private var saving = false
    @State private var saved = false

    var body: some View {
        Form {
            Section(model.text("Translation")) {
                Picker(model.text("Target Language"),
                       selection: model.setting("translation_language", \.translationLanguage)) {
                    Text("English").tag("english")
                    Text("简体中文").tag("zh_cn")
                    Text("繁體中文").tag("zh_tw")
                    Text("日本語").tag("japanese")
                    Text("Français").tag("french")
                    Text("Deutsch").tag("german")
                }
                Picker(model.text("Translation Layout"),
                       selection: model.setting("translation_layout", \.translationLayout, reloadArticle: true)) {
                    Text(model.text("Immersive")).tag("immersive")
                    Text(model.text("Translation only")).tag("replaced")
                }
                Toggle(model.text("Automatically translate titles"),
                       isOn: model.setting("auto_translate_titles", \.autoTranslateTitles))
                Toggle(model.text("Only translate future titles"),
                       isOn: model.setting("only_translate_future_titles", \.onlyTranslateFutureTitles))
            }
            Section(model.text("Translation Provider")) {
                Picker(model.text("Provider"), selection: binding("provider")) {
                    ForEach(translationProviders, id: \.0) { id, title in Text(model.text(title)).tag(id) }
                }
                providerFields
                HStack {
                    Button(model.text("Save")) { Task { await save() } }
                        .disabled(saving)
                    if saving { ProgressView().controlSize(.small) }
                    if saved { Label(model.text("Saved"), systemImage: "checkmark").foregroundStyle(.secondary) }
                }
            }
            Section(model.text("Translation Usage")) {
                Button(model.text("Refresh Usage")) { Task { await loadUsage() } }
                ForEach(Array((usage ?? []).enumerated()), id: \.offset) { _, row in
                    LabeledContent(row.day + " · " + providerName(row.provider),
                                   value: row.requests.formatted() + " / " + row.characters.formatted())
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { fields = model.translator }
    }

    private func providerName(_ id: String) -> String {
        let tag = id == "openai-compatible" ? "open_ai_compatible" : id
        let title = translationProviders.first { $0.0 == tag }?.1 ?? id
        return model.text(title)
    }

    @ViewBuilder private var providerFields: some View {
        switch fields["provider"] ?? "azure" {
        case "azure":
            SecureField(model.text("API Key"), text: binding("azure_key"))
            TextField(model.text("Region"), text: binding("azure_region"))
        case "volcengine":
            SecureField(model.text("Access Key"), text: binding("volcengine_access_key"))
            SecureField(model.text("Secret Key"), text: binding("volcengine_secret_key"))
        case "anthropic":
            llmFields("anthropic")
        case "gemini":
            llmFields("gemini")
        default:
            llmFields("openai")
        }
    }

    @ViewBuilder private func llmFields(_ key: String) -> some View {
        TextField(model.text("Endpoint"), text: binding(key + "_url"))
        SecureField(model.text("API Key"), text: binding(key + "_key"))
        TextField(model.text("Model"), text: binding(key + "_model"))
    }

    private func binding(_ key: String) -> Binding<String> {
        Binding(
            get: { fields[key] ?? (key == "provider" ? "azure" : "") },
            set: { fields[key] = $0; saved = false }
        )
    }

    private func save() async {
        saving = true
        defer { saving = false }
        do {
            try await Backend.perform("save_translator", ["patch": fields])
            model.translator = fields
            saved = true
            await model.reload(model.query)
        } catch { model.error = error.localizedDescription }
    }

    private func loadUsage() async {
        do { usage = try await Backend.call("translation_usage") }
        catch { model.error = error.localizedDescription }
    }
}

struct PluginSettings: View {
    let model: ReaderModel
    @State private var plugins: [Plugin] = []
    @State private var community: [CommunityPlugin] = []
    @State private var address = ""
    @State private var busy = false
    @State private var pendingRemoval: Plugin?

    var body: some View {
        Form {
            Section(model.text("Installed Plugins")) {
                ForEach(plugins) { plugin in
                    LabeledContent {
                        Toggle(model.text("Enabled"), isOn: Binding(
                            get: { plugin.enabled },
                            set: { enabled in
                                Task { await change("set_plugin_enabled", ["id": plugin.id, "enabled": enabled]) }
                            }
                        ))
                        .labelsHidden()
                        if !plugin.bundled {
                            Button(role: .destructive) { pendingRemoval = plugin } label: {
                                Image(systemName: "trash")
                            }
                            .help(model.text("Remove Plugin"))
                        }
                    } label: {
                        Text(plugin.manifest.name)
                        Text(plugin.lastError.map(model.localizedError) ?? plugin.manifest.version)
                    }
                }
                HStack {
                    Button(model.text("Import Plugin…")) { Task { await pickPlugin() } }
                    Button(model.text("Reload Plugins")) { Task { await change("reload_plugins") } }
                }
                HStack {
                    TextField(model.text("Plugin ZIP URL"), text: $address)
                    Button(model.text("Install")) {
                        Task { await change("import_plugin", ["path": address]) }
                    }
                    .disabled(address.isEmpty)
                }
            }
            Section(model.text("Community Plugins")) {
                Button(model.text("Check Community Plugins")) { Task { await loadCommunity() } }
                ForEach(community) { plugin in
                    LabeledContent {
                        Button(model.text("Install")) { Task { await change("install_community_plugin", ["id": plugin.id]) } }
                    } label: {
                        Text(plugin.name)
                        Text(plugin.description ?? plugin.version)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .disabled(busy)
        .task { await change("plugins") }
        .confirmationDialog(model.text("Remove Plugin"), isPresented: Binding(
            get: { pendingRemoval != nil }, set: { if !$0 { pendingRemoval = nil } }
        ), presenting: pendingRemoval) { plugin in
            Button(model.text("Remove"), role: .destructive) {
                Task { await change("remove_plugin", ["id": plugin.id]) }
            }
        } message: { Text($0.manifest.name) }
    }

    private func change(_ operation: String, _ arguments: [String: any Encodable & Sendable] = [:]) async {
        busy = true
        defer { busy = false }
        do {
            plugins = try await Backend.call(operation, arguments)
            if operation != "plugins", let id = model.selectedID {
                model.open(id, recordHistory: false, markOnOpen: false)
            }
        } catch { model.error = error.localizedDescription }
    }

    private func loadCommunity() async {
        busy = true
        defer { busy = false }
        do { community = try await Backend.call("community_plugins") }
        catch { model.error = error.localizedDescription }
    }

    private func pickPlugin() async {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        guard await panel.begin() == .OK, let url = panel.url else { return }
        await change("import_plugin", ["path": url.path])
    }
}
