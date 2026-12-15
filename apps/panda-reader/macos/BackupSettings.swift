import AppKit
import SwiftUI
import UniformTypeIdentifiers

private struct CloudBackup: Codable, Identifiable, Sendable {
    let archiveName: String
    let createdAt: String
    let mode: String
    let encryptedBytes: UInt64
    let sha256: String
    var id: String { archiveName }

    func encode(to encoder: any Encoder) throws {
        try Patch(values: [
            "archive_name": archiveName, "created_at": createdAt, "mode": mode,
            "encrypted_bytes": encryptedBytes, "sha256": sha256,
        ]).encode(to: encoder)
    }
}

struct BackupSettings: View {
    let model: ReaderModel
    @State private var mode = "config"
    @State private var password = ""
    @State private var encryptLocal = false
    @State private var pendingImport: URL?
    @State private var pendingRestore: CloudBackup?
    @State private var pendingDelete: CloudBackup?
    @State private var busy = false
    @State private var status: String?
    @State private var targets: [CloudTarget] = []
    @State private var selectedTarget: Int?
    @State private var targetDraft: TargetDraft?
    @State private var history: [CloudBackup] = []

    var body: some View {
        Form {
            Section(model.text("Backup Options")) {
                Picker(model.text("Backup Mode"), selection: $mode) {
                    Text(model.text("Configuration Only")).tag("config")
                    Text(model.text("Full Library")).tag("full")
                }
                SecureField(model.text("Backup Password"), text: $password)
            }
            Section(model.text("Local Backups")) {
                Toggle(model.text("Encrypt Local Backup"), isOn: $encryptLocal)
                HStack {
                    Button(model.text("Export Backup…")) { Task { await chooseExport() } }
                        .disabled(encryptLocal && password.count < 8)
                    Button(model.text("Import Backup…")) { Task { await chooseImport() } }
                }
            }
            Section(model.text("Cloud Backups")) {
                Picker(model.text("Cloud Target"), selection: $selectedTarget) {
                    Text(model.text("None")).tag(nil as Int?)
                    ForEach(targets.indices, id: \.self) { index in
                        Text(targets[index].name).tag(Optional(index))
                    }
                }
                HStack {
                    Button(model.text("Add Target…")) { targetDraft = TargetDraft(index: nil, value: CloudTarget()) }
                    if let index = selectedTarget, targets.indices.contains(index) {
                        Button(model.text("Edit Target…")) { targetDraft = TargetDraft(index: index, value: targets[index]) }
                        Button(model.text("Upload Backup")) { Task { await upload(index) } }
                            .disabled(password.count < 8)
                        Button(model.text("Refresh History")) { Task { await loadHistory(index) } }
                    }
                }
                ForEach(history) { backup in
                    LabeledContent {
                        Button(model.text("Restore")) { pendingRestore = backup }
                            .disabled(password.count < 8)
                        Button(role: .destructive) { pendingDelete = backup } label: {
                            Image(systemName: "trash")
                        }
                        .help(model.text("Delete Backup"))
                    } label: {
                        Text(backup.archiveName).lineLimit(1)
                        Text(backup.createdAt)
                    }
                }
            }
            if busy || status != nil {
                Section {
                    if busy { ProgressView().controlSize(.small) }
                    if let status { Text(status).foregroundStyle(.secondary) }
                }
            }
        }
        .formStyle(.grouped)
        .disabled(busy)
        .task { await loadTargets() }
        .onChange(of: selectedTarget) { history = [] }
        .sheet(item: $targetDraft) { draft in
            CloudTargetForm(model: model, draft: draft) { results in
                targets = results
                selectedTarget = draft.index.flatMap { results.indices.contains($0) ? $0 : nil }
                history = []
            }
        }
        .alert(model.text("Confirm Readers backup restore"), isPresented: Binding(
            get: { pendingImport != nil || pendingRestore != nil },
            set: { if !$0 { pendingImport = nil; pendingRestore = nil } }
        )) {
            Button(model.text("Restore"), role: .destructive) {
                if let path = pendingImport {
                    Task { await restore("import_backup", ["path": path.path, "password": password]) }
                } else if let item = pendingRestore, let index = selectedTarget {
                    Task { await restore("download_backup", ["index": index, "item": item, "password": password]) }
                }
            }
            Button(model.text("Cancel"), role: .cancel) {}
        } message: {
            Text(model.text("Configuration-only backups merge Local subscriptions. Full backups replace the library after restart."))
        }
        .confirmationDialog(model.text("Delete Backup"), isPresented: Binding(
            get: { pendingDelete != nil }, set: { if !$0 { pendingDelete = nil } }
        ), presenting: pendingDelete) { item in
            Button(model.text("Delete"), role: .destructive) {
                if let index = selectedTarget { Task { await delete(item, index: index) } }
            }
        } message: { Text($0.archiveName) }
    }

    private func chooseExport() async {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.init(filenameExtension: "pdbk") ?? .data]
        panel.nameFieldStringValue = "Readers-\(mode).pdbk"
        guard await panel.begin() == .OK, let url = panel.url else { return }
        busy = true
        defer { busy = false }
        do {
            try await Backend.perform("export_backup", [
                "path": url.path, "mode": mode, "password": encryptLocal ? password : "",
            ])
            status = model.text("Backup exported")
            password = ""
        } catch { model.error = error.localizedDescription }
    }

    private func chooseImport() async {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = ["pdbk", "prbackup", "age"].compactMap { UTType(filenameExtension: $0) }
        guard await panel.begin() == .OK else { return }
        pendingImport = panel.url
    }

    private func restore(_ operation: String, _ args: [String: any Encodable & Sendable]) async {
        busy = true
        defer { busy = false }
        do {
            await model.finishSavingSettings()
            let result: RestoreResult = try await Backend.call(operation, args)
            password = ""
            if result.restart {
                status = model.text("Full backup validated and staged. Restart Readers to complete the restore.")
            } else {
                status = model.text("Configuration restored") + " · " + (result.count ?? 0).formatted()
                try await model.loadSettings()
                await model.reload(model.query)
            }
        } catch { model.error = error.localizedDescription }
    }

    private func loadTargets() async {
        do { targets = try await Backend.call("cloud_targets") }
        catch { model.error = error.localizedDescription }
    }

    private func loadHistory(_ index: Int) async {
        busy = true
        defer { busy = false }
        do { history = try await Backend.call("cloud_history", ["index": index]) }
        catch { model.error = error.localizedDescription }
    }

    private func upload(_ index: Int) async {
        busy = true
        defer { busy = false }
        do {
            let result: CloudBackup = try await Backend.call("upload_backup", [
                "index": index, "mode": mode, "password": password,
            ])
            history.insert(result, at: 0)
            status = model.text("Backup uploaded")
            password = ""
        } catch { model.error = error.localizedDescription }
    }

    private func delete(_ item: CloudBackup, index: Int) async {
        do {
            try await Backend.perform("delete_cloud_backup", ["index": index, "item": item])
            history.removeAll { $0.id == item.id }
        } catch { model.error = error.localizedDescription }
    }
}

private struct CloudTarget: Codable, Sendable {
    var kind = "web_dav"
    var endpoint: String?
    var username: String?
    var password: String?
    var directory: String?
    var region: String?
    var bucket: String?
    var prefix: String?
    var accessKey: String?
    var secretKey: String?
    var sessionToken: String?
    var pathStyle: Bool?
    var allowInsecureHttp: Bool?

    var name: String {
        if kind == "s3" { return bucket ?? "S3" }
        return endpoint ?? "WebDAV"
    }

    func encode(to encoder: any Encoder) throws {
        var values: [String: any Encodable & Sendable] = [
            "kind": kind, "allow_insecure_http": allowInsecureHttp ?? false,
        ]
        if kind == "s3" {
            values["endpoint"] = endpoint.flatMap { $0.isEmpty ? nil : $0 }
            values["region"] = region ?? ""
            values["bucket"] = bucket ?? ""
            values["prefix"] = prefix ?? "Readers"
            values["access_key"] = accessKey ?? ""
            values["secret_key"] = secretKey ?? ""
            values["session_token"] = sessionToken.flatMap { $0.isEmpty ? nil : $0 }
            values["path_style"] = pathStyle ?? false
        } else {
            values["endpoint"] = endpoint ?? ""
            values["username"] = username ?? ""
            values["password"] = password ?? ""
            values["directory"] = directory ?? "Readers"
        }
        try Patch(values: values).encode(to: encoder)
    }
}

private struct TargetDraft: Identifiable {
    var index: Int?
    var value: CloudTarget
    var id: Int { index ?? -1 }
}

private struct CloudTargetForm: View {
    let model: ReaderModel
    let draft: TargetDraft
    let changed: ([CloudTarget]) -> Void
    @State private var target = CloudTarget()
    @State private var busy = false
    @State private var status: String?
    @State private var confirm = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(model.text("Cloud Target")).font(.title2.bold())
            Form {
                Picker(model.text("Storage"), selection: $target.kind) {
                    Text("WebDAV").tag("web_dav")
                    Text("S3").tag("s3")
                }
                TextField(model.text("Endpoint"), text: field(\.endpoint))
                if target.kind == "s3" {
                    TextField(model.text("Region"), text: field(\.region))
                    TextField(model.text("Bucket"), text: field(\.bucket))
                    TextField(model.text("Prefix"), text: field(\.prefix))
                    SecureField(model.text("Access Key"), text: field(\.accessKey))
                    SecureField(model.text("Secret Key"), text: field(\.secretKey))
                    SecureField(model.text("Session Token"), text: field(\.sessionToken))
                    Toggle(model.text("Path-style addressing"), isOn: flag(\.pathStyle))
                } else {
                    TextField(model.text("Username"), text: field(\.username))
                    SecureField(model.text("Password"), text: field(\.password))
                    TextField(model.text("Directory"), text: field(\.directory))
                }
                Toggle(model.text("Allow insecure HTTP"), isOn: flag(\.allowInsecureHttp))
            }
            .formStyle(.columns)
            if let status { Text(model.localizedError(status)).foregroundStyle(.secondary) }
            HStack {
                if draft.index != nil {
                    Button(model.text("Remove"), role: .destructive) { confirm = true }
                }
                Spacer()
                if busy { ProgressView().controlSize(.small) }
                Button(model.text("Test Connection")) { Task { await test() } }
                Button(model.text("Cancel"), role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button(model.text("Save")) { Task { await save() } }
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(24)
        .frame(width: 520)
        .disabled(busy)
        .onAppear { target = draft.value }
        .confirmationDialog(model.text("Remove Cloud Target"), isPresented: $confirm) {
            Button(model.text("Remove"), role: .destructive) {
                if let index = draft.index { Task { await mutate("remove_cloud_target", ["index": index]) } }
            }
        }
    }

    private func field(_ key: WritableKeyPath<CloudTarget, String?>) -> Binding<String> {
        Binding(get: { target[keyPath: key] ?? "" }, set: { target[keyPath: key] = $0 })
    }

    private func flag(_ key: WritableKeyPath<CloudTarget, Bool?>) -> Binding<Bool> {
        Binding(get: { target[keyPath: key] ?? false }, set: { target[keyPath: key] = $0 })
    }

    private func test() async {
        busy = true
        defer { busy = false }
        do {
            try await Backend.perform("test_cloud_target", ["target": target])
            status = model.text("Connection successful")
        } catch { status = error.localizedDescription }
    }

    private func save() async {
        await mutate("save_cloud_target", ["target": target, "index": draft.index as Int?])
    }

    private func mutate(_ operation: String, _ args: [String: any Encodable & Sendable]) async {
        busy = true
        defer { busy = false }
        do {
            let results: [CloudTarget] = try await Backend.call(operation, args)
            changed(results)
            dismiss()
        } catch { status = error.localizedDescription }
    }
}
