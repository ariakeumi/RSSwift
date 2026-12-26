import AppKit
import SwiftUI

struct ReadersApp: App {
    @NSApplicationDelegateAdaptor(ReaderAppDelegate.self) private var delegate
    @State private var model = ReaderModel()

    var body: some Scene {
        Window("RSSwift", id: "reader") {
            ReaderWindow(model: model)
                .frame(minWidth: 720, minHeight: 440)
                .windowFullScreenBehavior(.enabled)
                .preferredColorScheme(colorScheme)
                .task { await model.start() }
                .task(id: model.ready) {
                    if model.ready { await model.refreshPeriodically() }
                }
        }
        .defaultSize(width: 1250, height: 780)
        .windowToolbarStyle(.unified)
        .commands { ReaderCommands(model: model) }

        Settings {
            ReaderSettings(model: model)
                .preferredColorScheme(colorScheme)
        }
        .commandsRemoved()
    }

    private var colorScheme: ColorScheme? {
        switch model.preferences.theme {
        case "light": .light
        case "dark": .dark
        default: nil
        }
    }
}

final class ReaderAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

@_cdecl("readers_native_run")
@MainActor
public func readersMain() {
    ReadersApp.main()
}
