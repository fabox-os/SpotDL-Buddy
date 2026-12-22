// The frame of the window and the search page.
import SwiftUI

struct RootView: View {
    @EnvironmentObject var model: Model

    var body: some View {
        ZStack(alignment: .top) {
            LinearGradient(colors: [.backgroundTop, .backgroundBottom], startPoint: .top, endPoint: .bottom)
            Waves()
            HStack {
                Spacer()
                Mascot().padding(.top, 80).padding(.trailing, 30)
            }
            VStack(alignment: .leading, spacing: 0) {
                header
                navigation.padding(.top, 14)
                VStack(alignment: .leading, spacing: 4) {
                    Text(model.t(titles.0)).font(.system(size: 27, weight: .bold))
                    Text(model.t(titles.1)).font(.system(size: 16)).foregroundColor(.muted)
                }
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .padding(.leading, 28)
                .padding(.trailing, 280)
                .padding(.top, 22)
                content.padding(.top, 20)
            }
            .padding(.horizontal, 24)
            .padding(.bottom, 20)
        }
        .foregroundColor(.white)
        .ignoresSafeArea()
    }

    private var header: some View {
        HStack(spacing: 10) {
            HStack(spacing: 2) {
                ForEach(Array([6, 15, 24, 16, 5].enumerated()), id: \.offset) { bar in
                    Capsule().fill(Color.accent).frame(width: 4, height: CGFloat(bar.element))
                }
            }
            Text("SpotDL Buddy").font(.system(size: 24, weight: .bold))
        }
        // room for the close, minimise and zoom buttons of the system
        .padding(.leading, 68)
        .padding(.top, 10)
        .frame(height: 40)
    }

    private var navigation: some View {
        HStack(spacing: 11) {
            ForEach(Page.allCases, id: \.self) { page in
                Button { model.page = page } label: {
                    Label(model.t(entry(page).0), systemImage: entry(page).1)
                        .font(.system(size: 14))
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                        .padding(.horizontal, 16)
                        .frame(height: 37)
                }
                .buttonStyle(Pill(primary: model.page == page))
            }
        }
    }

    private func entry(_ page: Page) -> (String, String) {
        switch page {
        case .search: return ("Search", "magnifyingglass")
        case .downloads: return ("Downloads", "arrow.down.to.line")
        case .operations: return ("Operations", "arrow.triangle.2.circlepath")
        case .settings: return ("Settings", "gearshape")
        case .tools: return ("Tools", "wrench.and.screwdriver")
        case .log: return ("Log", "doc.text")
        }
    }

    private var titles: (String, String) {
        switch model.page {
        case .search: return ("Find and download your music", "Search for songs, albums, or artists and download them with SpotDL Buddy.")
        case .downloads: return ("Your downloads", "Follow the progress of every song in the queue.")
        case .operations: return ("Run an operation", "Download, save, sync, update metadata or print links.")
        case .settings: return ("Settings", "Choose how songs are found, converted and named.")
        case .tools: return ("Tools", "Install helpers, check for updates and create a config file.")
        case .log: return ("Log", "What SpotDL Buddy has been doing.")
        }
    }

    @ViewBuilder private var content: some View {
        if model.page == .search {
            SearchView()
        } else {
            VStack(alignment: .leading, spacing: 8) {
                Group {
                    switch model.page {
                    case .downloads: DownloadsView()
                    case .operations: OperationsView()
                    case .settings: SettingsView()
                    case .tools: ToolsView()
                    default: LogView()
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .padding(14)
                .modifier(Panel())
                Text(model.status).font(.system(size: 13)).foregroundColor(.muted).lineLimit(1)
            }
        }
    }
}

struct SearchView: View {
    @EnvironmentObject var model: Model
    @State private var selected: String?

    private var showingFavourites: Bool {
        model.results.isEmpty && model.query.isEmpty && !model.favourites.isEmpty
    }

    var body: some View {
        let songs = showingFavourites ? model.favourites : model.results
        VStack(alignment: .leading, spacing: 16) {
            field.padding(.horizontal, 30).padding(.trailing, 240)
            HStack {
                if model.busy > 0 { ProgressView().controlSize(.small) }
                Text(model.status.isEmpty && showingFavourites ? model.tf("{} favourites", songs.count) : model.status)
                    .font(.system(size: 17, weight: .bold))
                    .lineLimit(1)
                Spacer()
                if songs.count > 1 {
                    Button { model.download(songs) } label: {
                        Label(model.tf("Download all ({})", songs.count), systemImage: "arrow.down.to.line")
                            .font(.system(size: 14, weight: .bold))
                            .padding(.horizontal, 22)
                            .frame(height: 34)
                    }
                    .buttonStyle(Pill(primary: true))
                }
            }
            .frame(height: 34)
            if !songs.isEmpty {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(Array(songs.enumerated()), id: \.offset) { pair in
                            SongRow(song: pair.element, selected: selected == pair.element.id)
                                .onTapGesture(count: 2) { model.play(pair.element) }
                                .onTapGesture { selected = pair.element.id }
                            Divider().overlay(Color.edge).padding(.horizontal, 12)
                        }
                    }
                }
                .modifier(Panel())
            } else {
                Spacer()
            }
        }
    }

    private var field: some View {
        HStack(spacing: 14) {
            Image(systemName: "magnifyingglass").font(.system(size: 18)).padding(.leading, 22)
            TextField(model.t("Song name, Spotify or YouTube link, album:…"), text: $model.query)
                .textFieldStyle(.plain)
                .font(.system(size: 17))
                .onSubmit { model.search() }
            if !model.query.isEmpty {
                Button { model.clearSearch() } label: { Image(systemName: "xmark") }
                    .buttonStyle(.plain)
                    .help(model.t("Clear"))
            }
            Button { model.search() } label: {
                Text(model.t("Search"))
                    .font(.system(size: 16, weight: .bold))
                    .padding(.horizontal, 28)
                    .frame(height: 44)
            }
            .buttonStyle(Pill(primary: true, radius: 22))
        }
        .background(Capsule().fill(Color(34, 32, 68)))
        .overlay(Capsule().stroke(Color.accentDeep, lineWidth: 1))
    }
}

struct Cover: View {
    let url: URL?
    let width: CGFloat
    let height: CGFloat

    var body: some View {
        AsyncImage(url: url) { image in
            image.resizable().scaledToFill()
        } placeholder: {
            ZStack {
                Color.control
                Image(systemName: "opticaldisc").foregroundColor(.muted)
            }
        }
        .frame(width: width, height: height)
        .clipShape(RoundedRectangle(cornerRadius: 8))
    }
}

struct SongRow: View {
    @EnvironmentObject var model: Model
    let song: Song
    let selected: Bool
    @State private var hovered = false

    var body: some View {
        HStack(spacing: 14) {
            Cover(url: song.cover, width: 96, height: 45)
            Button { model.play(song) } label: {
                Image(systemName: model.playing == song.id ? "stop.fill" : "play.fill").frame(width: 32, height: 32)
            }
            .buttonStyle(Pill(radius: 16))
            VStack(alignment: .leading, spacing: 4) {
                Text(song.name + (song.explicit ? "  [E]" : "") + (song.fromYouTube ? "  · YouTube" : ""))
                    .font(.system(size: 15, weight: .bold))
                HStack(spacing: 14) {
                    Label(song.artists, systemImage: "person")
                    if !song.album.isEmpty { Label(song.album, systemImage: "opticaldisc") }
                }
                .font(.system(size: 12))
                .foregroundColor(.muted)
            }
            .lineLimit(1)
            Spacer()
            Button { model.toggleFavourite(song) } label: {
                Image(systemName: model.isFavourite(song) ? "heart.fill" : "heart")
                    .foregroundColor(model.isFavourite(song) ? .accentEdge : .white)
                    .frame(width: 35, height: 30)
            }
            .buttonStyle(Pill())
            .help(model.t("Favourite"))
            Button { model.download([song]) } label: {
                Image(systemName: "arrow.down.to.line").frame(width: 44, height: 30)
            }
            .buttonStyle(Pill(primary: true))
            .help(model.t("Download"))
        }
        .padding(.horizontal, 14)
        .frame(height: 53)
        .background(selected || hovered ? Color.chosen : Color.clear)
        .contentShape(Rectangle())
        .onHover { hovered = $0 }
        .contextMenu {
            Button(model.t("Open link")) { if let link = song.link { NSWorkspace.shared.open(link) } }
            Button(model.t("Copy link")) {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(song.id, forType: .string)
            }
        }
    }
}
