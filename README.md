# SpotDL Buddy

A Rust port of spotDL.

A native desktop app (egui) and command line tool. It does not run a web server.

```bash
cargo run --release
```

The binary is `target/release/spotdl`. Without arguments it opens the window; with arguments it works like the
Python command line (`spotdl download <query>`, `save`, `sync`, `meta`, `url`).

## Linux launcher

`./install-linux.sh` adds SpotDL Buddy, with its icon, to the application menu.

## macOS

The Mac app has a native SwiftUI window (`macos/Sources`) on the same Rust code, which it calls through
`src/bridge.rs`. It must be built on a Mac (macOS 13 or newer), with Rust and the Xcode command line tools:

```bash
./macos/build.sh
```

The result is `dist/SpotDL Buddy.app`. Install `yt-dlp` and FFmpeg first, for example `brew install yt-dlp ffmpeg deno`.

## Windows

`SpotDL Buddy.exe` opens the window; `spotdl-buddy-cli.exe` is the command line (and opens the window too when started without
arguments). Before downloading, install yt-dlp and FFmpeg, for example:

```powershell
winget install yt-dlp.yt-dlp Gyan.FFmpeg DenoLand.Deno
```

To build the package on Linux (needs the `x86_64-pc-windows-gnu` Rust target and MinGW-w64):

```bash
./package-windows.sh
```

## Languages

The window is in English, European Portuguese, Spanish, French, Dutch, Norwegian (Bokmål), Simplified Chinese,
Japanese, Korean or Russian. It follows the system language (English for any other), or the one picked under
Settings → Language, which is saved to `config.json` at once. `--language <code>` overrides it for one run.
Command line output and log messages stay in English.

Chinese, Japanese and Korean need a system font, such as `fonts-noto-cjk` on Linux.

## Requirements

- A recent `yt-dlp` (2026.10.21 or newer). Older versions get HTTP 403 from YouTube.
  Set `SPOTDL_YTDLP` to use a copy that is not on `PATH`.
- FFmpeg (`--download-ffmpeg` installs one). The play button also needs `ffplay`, which comes with a system FFmpeg.
- Deno is recommended for YouTube (`--download-deno`).

## Differences from the Python version

- No `web` operation and no `--profile`.
- Without an API key, Spotify data comes from the web player's private queries, as in the Python version. Spotify can
  change them at any time; the app then falls back to the public embed pages (less metadata) and YouTube Music search.
  The query ids are in `src/webplayer.rs`.
- Without an API key there is no ISRC or genre, an artist link covers only the releases on the artist's overview page,
  and `playlist:` searches and your own library need `--use-official-api` (with `--user-auth` for the library).
- `--user-auth` receives Spotify's sign-in answer on `127.0.0.1:9900`, only while signing in.

The bundled Lato font is under the SIL Open Font License (`assets/LICENSE-Lato.txt`).

## License

SpotDL Buddy is released under the GNU GPL v3.0 (`LICENSE`). It is a port of
[spotDL](https://github.com/spotDL/spotify-downloader), which is MIT licensed (`LICENSE-spotDL.txt`).
Download only music you have the right to download.
