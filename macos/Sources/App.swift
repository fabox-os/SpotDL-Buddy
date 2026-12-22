import SwiftUI

@main
struct SpotDLApp: App {
    @StateObject private var model = Model()

    init() {
        // apps opened from the Finder see neither Homebrew's programs nor a usable folder
        let path = ProcessInfo.processInfo.environment["PATH"] ?? "/usr/bin:/bin"
        setenv("PATH", "/opt/homebrew/bin:/usr/local/bin:\(path)", 1)
        if let music = FileManager.default.urls(for: .musicDirectory, in: .userDomainMask).first {
            FileManager.default.changeCurrentDirectoryPath(music.path)
        }
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(model)
                .frame(minWidth: 885, minHeight: 620)
                .preferredColorScheme(.dark)
                .task { await model.start() }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1062, height: 833)
    }
}
