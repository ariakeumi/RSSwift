import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct ImagePreview: View {
    let model: ReaderModel
    let preview: PreviewImage
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 14) {
            Text(preview.title).font(.headline)
            if let image = NSImage(data: preview.bytes) {
                Image(nsImage: image)
                    .resizable()
                    .scaledToFit()
                    .frame(maxWidth: 720, maxHeight: 540)
                HStack {
                    Button(model.text("Copy Image")) {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.writeObjects([image])
                    }
                    Button(model.text("Save Image…")) { Task { await save(image) } }
                    Spacer()
                    Button(model.text("Done")) { dismiss() }
                        .buttonStyle(.glass)
                        .keyboardShortcut(.defaultAction)
                }
            } else {
                ContentUnavailableView(model.text("Could not display image"), systemImage: "photo")
                Button(model.text("Done")) { dismiss() }
            }
        }
        .padding(20)
        .frame(minWidth: 470, idealWidth: 700, minHeight: 340, idealHeight: 555)
        .onExitCommand { dismiss() }
    }

    private func save(_ image: NSImage) async {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.png]
        panel.nameFieldStringValue = "RSSwift.png"
        guard await panel.begin() == .OK, let url = panel.url,
              let tiff = image.tiffRepresentation,
              let bitmap = NSBitmapImageRep(data: tiff),
              let png = bitmap.representation(using: .png, properties: [:]) else { return }
        do { try png.write(to: url, options: .atomic) }
        catch { model.error = error.localizedDescription }
    }
}
