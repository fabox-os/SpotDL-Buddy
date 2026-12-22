// Downloads, operations, settings, tools and log.
import SwiftUI

struct DownloadsView: View {
    @EnvironmentObject var model: Model

    var body: some View {
        VStack(alignment: .leading) {
            HStack {
                Text(model.tf("{}/{} complete", model.queue.filter(\.done).count, model.queue.count))
                Button(model.t("Cancel pending")) { model.send("cancel") }
                Button(model.t("Clear")) { model.send("clear") }.disabled(model.busy > 0)
            }
            if model.queue.isEmpty {
                Text(model.t("No downloads are queued. Search for a song to begin."))
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 10) {
                    ForEach(model.queue) { item in
                        HStack(alignment: .top, spacing: 12) {
                            Cover(url: item.cover, width: 54, height: 54)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(item.title).bold()
                                Text(item.album).foregroundColor(.muted)
                                Text(item.message).foregroundColor(item.failed ? .red : .white)
                                ProgressView(value: item.progress).frame(maxWidth: 420)
                                if let path = item.path {
                                    Button(model.t("Open folder")) {
                                        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
                                    }
                                }
                            }
                        }
                        Divider()
                    }
                }
            }
        }
    }
}

struct OperationsView: View {
    @EnvironmentObject var model: Model
    @State private var operation = "download"
    @State private var lines = ""
    @State private var saveFile = ""

    private var explanation: String {
        switch operation {
        case "download": return "Download the songs and embed metadata."
        case "save": return "Save the songs' metadata to a .spotdl file."
        case "sync": return "Keep a folder in step with a playlist. Give a query + sync file the first time, later just the .spotdl file."
        case "meta": return "Update the metadata of audio files or folders."
        default: return "Print the download URL of each song (see Log)."
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(model.t("Run any operation on one or more queries (one per line)."))
            Picker(model.t("Operation"), selection: $operation) {
                ForEach(["download", "save", "sync", "meta", "url"], id: \.self) { Text(model.t($0)).tag($0) }
            }
            .frame(maxWidth: 320)
            Text(model.t(explanation)).foregroundColor(.muted)
            TextEditor(text: $lines).font(.system(size: 13, design: .monospaced)).frame(height: 110)
            HStack {
                Button(model.t("Add files…")) { pick(directories: false) }
                Button(model.t("Add folder…")) { pick(directories: true) }
            }
            if operation == "save" || operation == "sync" {
                HStack {
                    Text(model.t("Save file"))
                    TextField("list.spotdl", text: $saveFile).frame(maxWidth: 360)
                    Button(model.t("Choose…")) {
                        let panel = NSSavePanel()
                        panel.nameFieldStringValue = "list.spotdl"
                        if panel.runModal() == .OK, let url = panel.url { saveFile = url.path }
                    }
                }
            }
            Button(model.t("Run")) {
                let query = lines.split(whereSeparator: \.isNewline)
                    .map { $0.trimmingCharacters(in: .whitespaces) }
                    .filter { !$0.isEmpty }
                model.operation(operation, query: query, saveFile: saveFile)
            }
            .keyboardShortcut(.return, modifiers: .command)
        }
    }

    private func pick(directories: Bool) {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = directories
        panel.canChooseFiles = !directories
        panel.allowsMultipleSelection = !directories
        if panel.runModal() == .OK {
            lines += panel.urls.map { "\n" + $0.path }.joined()
        }
    }
}

enum Field {
    case text, secret, optional, flag, number, optionalNumber, list
    case choice([String])
    case optionalChoice([String])
    case ordered([String])
}

private let bitrates = ["auto", "disable", "8k", "16k", "24k", "32k", "40k", "48k", "64k", "80k", "96k", "112k",
                        "128k", "160k", "192k", "224k", "256k", "320k", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]

private let sections: [(String, [(String, String, Field)])] = [
    ("Output", [
        ("output", "Output template", .text),
        ("format", "Format", .choice(["mp3", "flac", "ogg", "opus", "m4a", "wav"])),
        ("bitrate", "Bitrate", .optionalChoice(bitrates)),
        ("overwrite", "Overwrite", .choice(["skip", "force", "metadata"])),
        ("restrict", "Restrict filenames", .optionalChoice(["strict", "ascii", "none"])),
        ("max_filename_length", "Max filename length", .optionalNumber),
        ("m3u", "M3U file", .optional),
        ("save_file", "Save file (.spotdl)", .optional),
        ("archive", "Archive file", .optional),
        ("save_errors", "Save errors to", .optional),
        ("detect_formats", "Detect formats", .list),
        ("id3_separator", "ID3 separator", .text),
    ]),
    ("Sources", [
        ("audio_providers", "Audio providers", .ordered(["youtube", "youtube-music", "soundcloud", "bandcamp", "piped"])),
        ("lyrics_providers", "Lyrics providers", .ordered(["genius", "musixmatch", "azlyrics", "synced"])),
        ("genius_token", "Genius token", .text),
        ("search_query", "Search query template", .optional),
        ("album_type", "Album type", .optionalChoice(["album", "single", "compilation"])),
        ("ignore_albums", "Ignore albums", .list),
    ]),
    ("Behaviour", [
        ("threads", "Threads", .number),
        ("filter_results", "Filter results", .flag),
        ("only_verified_results", "Only verified results", .flag),
        ("preload", "Preload URLs (save)", .flag),
        ("sponsor_block", "SponsorBlock", .flag),
        ("generate_lrc", "Generate .lrc files", .flag),
        ("skip_explicit", "Skip explicit songs", .flag),
        ("skip_album_art", "Skip album art", .flag),
        ("fetch_albums", "Fetch whole albums", .flag),
        ("playlist_numbering", "Playlist numbering", .flag),
        ("playlist_retain_track_cover", "Playlist numbering, keep track cover", .flag),
        ("scan_for_songs", "Scan for existing songs", .flag),
        ("ytm_data", "Use YouTube Music data", .flag),
        ("add_unavailable", "Add unavailable to m3u/archive", .flag),
        ("force_update_metadata", "Force metadata update", .flag),
        ("redownload", "Redownload (meta)", .flag),
        ("sync_without_deleting", "Sync without deleting", .flag),
        ("sync_remove_lrc", "Sync removes .lrc", .flag),
        ("create_skip_file", "Create .skip files", .flag),
        ("respect_skip_file", "Respect .skip files", .flag),
        ("print_errors", "Print errors at the end", .flag),
    ]),
    ("Spotify", [
        ("use_official_api", "Use official Web API", .flag),
        ("user_auth", "Log in (user auth)", .flag),
        ("headless", "Headless", .flag),
        ("no_cache", "No cache", .flag),
        ("use_cache_file", "Use cache file", .flag),
        ("client_id", "Client id", .text),
        ("client_secret", "Client secret", .secret),
        ("auth_token", "Auth token", .secret),
        ("cache_path", "Token cache path", .text),
        ("max_retries", "Max retries", .number),
    ]),
    ("Programs and network", [
        ("ffmpeg", "ffmpeg", .text),
        ("ffmpeg_args", "ffmpeg arguments", .optional),
        ("yt_dlp_args", "yt-dlp arguments", .optional),
        ("cookie_file", "Cookie file", .optional),
        ("proxy", "Proxy (http://ip:port)", .optional),
        ("log_level", "Log level", .choice(["CRITICAL", "FATAL", "ERROR", "WARNING", "INFO", "MATCH", "DEBUG"])),
    ]),
]

struct SettingsView: View {
    @EnvironmentObject var model: Model

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Button(model.t("Apply")) { model.apply(save: false) }
                Button(model.t("Apply and save to config.json")) { model.apply(save: true) }
                Button(model.t("Reset to defaults")) { model.resetSettings() }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    Picker(model.t("Language"), selection: language) {
                        Text(model.t("Automatic (system)")).tag("auto")
                        ForEach(model.languages, id: \.code) { Text($0.name).tag($0.code) }
                    }
                    .frame(maxWidth: 360)
                    Button(model.t("Choose output folder…")) {
                        let panel = NSOpenPanel()
                        panel.canChooseDirectories = true
                        panel.canChooseFiles = false
                        if panel.runModal() == .OK, let url = panel.url {
                            model.settings["output"] = url.path + "/{artists} - {title}.{output-ext}"
                        }
                    }
                    ForEach(sections, id: \.0) { section in
                        DisclosureGroup(model.t(section.0)) {
                            VStack(alignment: .leading, spacing: 6) {
                                ForEach(section.1, id: \.0) { row(key: $0.0, label: $0.1, field: $0.2) }
                            }
                            .padding(.leading, 14)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// The language is stored as soon as it is picked.
    private var language: Binding<String> {
        Binding(
            get: { model.settings["language"] as? String ?? "auto" },
            set: {
                model.settings["language"] = $0
                model.apply(save: true)
            })
    }

    private func string(_ key: String, emptyIsNull: Bool = false) -> Binding<String> {
        Binding(
            get: { model.settings[key] as? String ?? "" },
            set: { model.settings[key] = emptyIsNull && $0.isEmpty ? NSNull() as Any : $0 })
    }

    @ViewBuilder private func row(key: String, label: String, field: Field) -> some View {
        let title = model.t(label)
        switch field {
        case .flag:
            Toggle(title, isOn: Binding(
                get: { model.settings[key] as? Bool ?? false },
                set: { model.settings[key] = $0 }))
        case .text:
            LabeledContent(title) { TextField("", text: string(key)).frame(maxWidth: 380) }
        case .optional:
            LabeledContent(title) { TextField("", text: string(key, emptyIsNull: true)).frame(maxWidth: 380) }
        case .secret:
            LabeledContent(title) { SecureField("", text: string(key, emptyIsNull: key == "auth_token")).frame(maxWidth: 380) }
        case .number, .optionalNumber:
            LabeledContent(title) {
                TextField("", text: Binding(
                    get: { (model.settings[key] as? Int).map(String.init) ?? "" },
                    set: {
                        if let number = Int($0) {
                            model.settings[key] = number
                        } else if case .optionalNumber = field {
                            model.settings[key] = NSNull()
                        }
                    }))
                .frame(maxWidth: 90)
            }
        case .list:
            LabeledContent(title) {
                TextField(model.t("comma separated"), text: Binding(
                    get: { (model.settings[key] as? [String] ?? []).joined(separator: ",") },
                    set: {
                        let items = $0.split(separator: ",", omittingEmptySubsequences: false).map(String.init)
                        model.settings[key] = $0.isEmpty ? NSNull() as Any : items
                    }))
                .frame(maxWidth: 380)
            }
        case .choice(let choices):
            Picker(title, selection: string(key)) {
                ForEach(choices, id: \.self) { Text(model.t($0)).tag($0) }
            }
            .frame(maxWidth: 380)
        case .optionalChoice(let choices):
            Picker(title, selection: string(key, emptyIsNull: true)) {
                Text(model.t("(none)")).tag("")
                ForEach(choices, id: \.self) { Text($0).tag($0) }
            }
            .frame(maxWidth: 380)
        case .ordered(let choices):
            // the order of ticking is the order they are tried in
            LabeledContent(title) {
                HStack {
                    ForEach(choices, id: \.self) { choice in
                        let chosen = model.settings[key] as? [String] ?? []
                        let position = chosen.firstIndex(of: choice)
                        Toggle(position.map { chosen.count > 1 ? "\(choice) (\($0 + 1))" : choice } ?? choice, isOn: Binding(
                            get: { position != nil },
                            set: { on in
                                model.settings[key] = on ? chosen + [choice] : chosen.filter { $0 != choice }
                            }))
                    }
                }
            }
        }
    }
}

struct ToolsView: View {
    @EnvironmentObject var model: Model

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Button(model.t("Download FFmpeg")) { model.tool("ffmpeg", label: model.t("Downloading FFmpeg")) }
            Button(model.t("Download Deno")) { model.tool("deno", label: model.t("Downloading Deno")) }
            Button(model.t("Check for updates")) { model.tool("update", label: model.t("Checking for updates")) }
            Button(model.t("Generate default config.json (overwrites)")) {
                model.tool("config", label: model.t("Tools"))
            }
        }
    }
}

struct LogView: View {
    @EnvironmentObject var model: Model

    var body: some View {
        ScrollView {
            Text(model.log.joined(separator: "\n"))
                .font(.system(size: 12, design: .monospaced))
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
