// The bridge to the Rust library and the state of the window.
import AVFoundation
import SwiftUI

typealias JSON = [String: Any]

struct CoreError: LocalizedError {
    let errorDescription: String?
}

enum Core {
    /// One request to the Rust core. Blocks, so it runs off the main thread.
    static func call(_ request: JSON) async throws -> Any {
        let data = try JSONSerialization.data(withJSONObject: request)
        let text = String(decoding: data, as: UTF8.self)
        return try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                guard let answer = text.withCString({ spotdl_call($0) }) else {
                    continuation.resume(throwing: CoreError(errorDescription: "no answer"))
                    return
                }
                let reply = Data(String(cString: answer).utf8)
                spotdl_free(answer)
                let object = (try? JSONSerialization.jsonObject(with: reply)) as? JSON
                if let message = object?["error"] as? String {
                    continuation.resume(throwing: CoreError(errorDescription: message))
                } else {
                    continuation.resume(returning: object?["ok"] ?? NSNull())
                }
            }
        }
    }
}

/// A song as the core describes it; it is handed back unchanged.
struct Song: Identifiable {
    let raw: JSON

    private func string(_ key: String) -> String { raw[key] as? String ?? "" }
    var id: String { string("url").isEmpty ? string("download_url") : string("url") }
    var name: String { string("name") }
    var artists: String { (raw["artists"] as? [String] ?? []).joined(separator: ", ") }
    var album: String { string("album_name") }
    var cover: URL? { URL(string: string("cover_url")) }
    var link: URL? { URL(string: id) }
    var explicit: Bool { raw["explicit"] as? Bool ?? false }
    var fromYouTube: Bool { string("url").isEmpty }
}

struct QueueItem: Identifiable {
    let id: Int
    let raw: JSON

    var title: String { "\(raw["name"] as? String ?? "") - \(raw["artist"] as? String ?? "")" }
    var album: String { raw["album"] as? String ?? "" }
    var cover: URL? { URL(string: raw["cover"] as? String ?? "") }
    var message: String { raw["message"] as? String ?? "" }
    var progress: Double { (raw["progress"] as? Double ?? 0) / 100 }
    var done: Bool { raw["done"] as? Bool ?? false }
    var failed: Bool { raw["failed"] as? Bool ?? false }
    var path: String? { raw["path"] as? String }
}

enum Page: CaseIterable {
    case search, downloads, operations, settings, tools, log
}

@MainActor
final class Model: ObservableObject {
    @Published var page = Page.search
    @Published var query = ""
    @Published var results: [Song] = []
    @Published var favourites: [Song] = []
    @Published var queue: [QueueItem] = []
    @Published var log: [String] = []
    @Published var status = ""
    @Published var busy = 0
    @Published var playing: String?
    @Published var settings: JSON = [:]
    @Published var texts: [String: String] = [:]
    @Published var languages: [(code: String, name: String)] = []

    private var player: AVPlayer?
    private var ended: NSObjectProtocol?

    /// Translated text; English when there is no translation.
    func t(_ english: String) -> String { texts[english] ?? english }

    /// Translate, then put the arguments where the {} are.
    func tf(_ english: String, _ arguments: Any...) -> String {
        var parts = t(english).components(separatedBy: "{}")
        var out = parts.removeFirst()
        for (index, part) in parts.enumerated() {
            if index < arguments.count { out += "\(arguments[index])" }
            out += part
        }
        return out
    }

    private func adopt(_ reply: Any) {
        guard let reply = reply as? JSON else { return }
        settings = reply["settings"] as? JSON ?? settings
        texts = reply["texts"] as? [String: String] ?? texts
        languages = (reply["languages"] as? [JSON] ?? []).map {
            (code: $0["code"] as? String ?? "", name: $0["name"] as? String ?? "")
        }
    }

    private func songs(_ value: Any) -> [Song] {
        (value as? [JSON] ?? []).map { Song(raw: $0) }
    }

    /// Run a job, showing its outcome in the status line.
    private func run(_ label: String, _ job: @escaping () async throws -> String) {
        busy += 1
        status = "\(label)…"
        Task {
            do {
                status = try await job()
            } catch {
                status = tf("{} failed: {}", label, error.localizedDescription)
            }
            busy -= 1
        }
    }

    func start() async {
        do {
            let reply = try await Core.call(["cmd": "start"])
            adopt(reply)
            favourites = songs((reply as? JSON)?["favourites"] ?? [])
        } catch {
            status = error.localizedDescription
        }
        // follow downloads and the log
        while !Task.isCancelled {
            if let reply = try? await Core.call(["cmd": "status"]) as? JSON {
                queue = (reply["items"] as? [JSON] ?? []).enumerated().map { QueueItem(id: $0.offset, raw: $0.element) }
                log = reply["log"] as? [String] ?? []
            }
            try? await Task.sleep(nanoseconds: 500_000_000)
        }
    }

    func search() {
        let wanted = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if wanted.isEmpty { return }
        results = []
        run(t("Search")) {
            self.results = self.songs(try await Core.call(["cmd": "search", "query": wanted]))
            return self.tf("{} songs found", self.results.count)
        }
    }

    func clearSearch() {
        query = ""
        results = []
        status = ""
    }

    func download(_ wanted: [Song]) {
        run(t("Download")) {
            let reply = try await Core.call(["cmd": "download", "songs": wanted.map(\.raw)]) as? JSON
            return self.tf("Downloaded {} of {}", reply?["done"] ?? 0, reply?["total"] ?? 0)
        }
    }

    func operation(_ operation: String, query: [String], saveFile: String) {
        page = operation == "download" || operation == "sync" ? .downloads : .log
        let label = t(operation)
        run(label) {
            _ = try await Core.call(["cmd": "operation", "operation": operation, "query": query, "save_file": saveFile])
            return self.tf("{} finished", label)
        }
    }

    func send(_ command: String) {
        Task { _ = try? await Core.call(["cmd": command]) }
    }

    func isFavourite(_ song: Song) -> Bool { favourites.contains { $0.id == song.id } }

    func toggleFavourite(_ song: Song) {
        Task {
            do {
                favourites = songs(try await Core.call(["cmd": "favourite", "song": song.raw]))
            } catch {
                status = tf("Could not save favourites: {}", error.localizedDescription)
            }
        }
    }

    func stop() {
        player?.pause()
        player = nil
        playing = nil
        if let ended { NotificationCenter.default.removeObserver(ended) }
    }

    /// Play a song, or stop it if it is the one playing.
    func play(_ song: Song) {
        let same = playing == song.id
        stop()
        if same { return }
        playing = song.id
        run(t("Play")) {
            let address = try await Core.call(["cmd": "stream", "song": song.raw]) as? String ?? ""
            guard self.playing == song.id, let url = URL(string: address) else { return "" }
            let item = AVPlayerItem(url: url)
            self.ended = NotificationCenter.default.addObserver(
                forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main
            ) { [weak self] _ in Task { @MainActor in self?.stop() } }
            self.player = AVPlayer(playerItem: item)
            self.player?.play()
            return self.tf("Playing {}", "\(song.artists) - \(song.name)")
        }
    }

    func apply(save: Bool) {
        let wanted = settings
        Task {
            do {
                adopt(try await Core.call(["cmd": "settings", "settings": wanted, "save": save]))
                status = t("Settings applied")
            } catch {
                status = tf("Could not save: {}", error.localizedDescription)
            }
        }
    }

    func resetSettings() {
        Task {
            if let defaults = try? await Core.call(["cmd": "defaults"]) as? JSON { settings = defaults }
        }
    }

    func tool(_ name: String, label: String) {
        run(label) { try await Core.call(["cmd": "tool", "name": name]) as? String ?? "" }
    }
}
