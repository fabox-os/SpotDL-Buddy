<p align="center">
  <img src="assets/icon.png" alt="SpotDL Buddy icon" width="160">
</p>

<h1 align="center">SpotDL Buddy</h1>

<p align="center">
  Your music's new best friend. A Rust port of <a href="https://github.com/spotDL/spotify-downloader">spotDL</a>
  with a native desktop window and a command line.
</p>

Paste a Spotify link or search for a song. SpotDL Buddy reads its details from Spotify, finds the audio on YouTube,
and saves it with cover art, tags and lyrics. No audio is downloaded from Spotify, and no web server is run.

<p align="center">
  <a href="https://github.com/fabox-os/SpotDL-Buddy/actions/workflows/ci.yml"><img src="https://github.com/fabox-os/SpotDL-Buddy/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/fabox-os/SpotDL-Buddy/releases/latest"><img src="https://img.shields.io/github/v/release/fabox-os/SpotDL-Buddy?label=release&color=orange" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <a href="https://rustup.rs"><img src="https://img.shields.io/badge/rust-1.90%2B-b7410e?logo=rust" alt="Rust 1.90 or newer"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-555" alt="Platforms: Linux, macOS, Windows"></a>
  <a href="#languages"><img src="https://img.shields.io/badge/languages-10-34406b" alt="10 languages"></a>
</p>

<p align="center">
  <a href="https://www.opensourcealternatives.to"><img src="https://www.opensourcealternatives.to/badge-osa.svg" alt="As seen on Open Source Alternatives"></a>
</p>

<p align="center">
  <a href="https://fabox-os.github.io/SpotDL-Buddy/">Website</a> •
  <a href="https://github.com/fabox-os/SpotDL-Buddy/releases/latest">Download</a> •
  <a href="#features">Features</a> •
  <a href="#platforms">Platforms</a> •
  <a href="#build-and-run">Build from source</a> •
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="assets/screenshot.png" alt="SpotDL Buddy searching for songs, with 71 results listed" width="800">
</p>

## Features

- Songs, albums, playlists and artists from Spotify links, or plain text search with Spotify and YouTube results
- No Spotify API key needed (your own can be used with `--use-official-api`)
- MP3, FLAC, OGG, Opus, M4A and WAV, with metadata, cover art and lyrics
- Play a song before downloading it, and keep favourites
- `download`, `save`, `sync`, `meta` and `url` operations, `.spotdl` files and M3U playlists
- Ten languages: English, Português, Español, Français, Nederlands, Norsk, 中文, 日本語, 한국어 and Русский

## Platforms

| Platform | Window | State |
|---|---|---|
| Linux | egui | Works |
| Windows (64-bit) | egui | Builds and starts on Windows in CI; downloading not yet tried there |
| macOS 13+ (Apple silicon and Intel) | SwiftUI | Builds and starts in CI; features not yet tried by hand |

Downloads are on the [releases page](https://github.com/fabox-os/SpotDL-Buddy/releases/latest):
`.deb`, `.rpm` and `.AppImage` for Linux, a `.zip` for Windows and a `.dmg` for macOS. The programs are not signed,
so Windows and macOS warn before the first start (on macOS: **System Settings → Privacy & Security → Open Anyway**).
yt-dlp and FFmpeg still need to be installed, as listed below.

## Requirements

- [Rust](https://rustup.rs) 1.90 or newer
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), 2026.10.21 or newer (older versions get "403 Forbidden" from YouTube).
  Set `SPOTDL_YTDLP` to use a copy that is not on `PATH`.
- FFmpeg (`--download-ffmpeg` installs one). The play button on Linux and Windows also needs `ffplay`,
  which comes with a system FFmpeg.
- [Deno](https://deno.com) is recommended for YouTube (`--download-deno`).
- For Chinese, Japanese and Korean on Linux, a font such as `fonts-noto-cjk`.

## Build and run

### Linux

```bash
git clone https://github.com/fabox-os/SpotDL-Buddy
cd SpotDL-Buddy
cargo run --release
```

`./install-linux.sh` adds SpotDL Buddy, with its icon, to the application menu. Songs downloaded from the menu entry
go to your Music folder.

### Windows

Install the helpers on the Windows computer:

```powershell
winget install yt-dlp.yt-dlp Gyan.FFmpeg DenoLand.Deno
```

The package is built on Linux (needs the `x86_64-pc-windows-gnu` Rust target and MinGW-w64):

```bash
./package-windows.sh
```

It writes a zip to `dist/` with `SpotDL Buddy.exe` (the window) and `spotdl-buddy-cli.exe` (the command line).

### macOS

The Mac app has its own SwiftUI window (`macos/Sources`) on the same Rust code, which it calls through
`src/bridge.rs`. On a Mac with the Xcode command line tools:

```bash
brew install yt-dlp ffmpeg deno
./macos/build.sh
```

The result is `dist/SpotDL Buddy.app`.

## Command line

Without arguments the window opens. The command is still called `spotdl`:

```bash
cargo run --release -- download "https://open.spotify.com/album/4LH4d3cOWNNsVw41Gqt2kv"
cargo run --release -- save "rick astley - never gonna give you up" --save-file song.spotdl
cargo run --release -- --help
```

The built program is `target/release/spotdl`.

## Languages

The window follows the system language (English for any other), or the one picked under **Settings → Language**.
`--language <code>` overrides it for one run. Portuguese is European, Norwegian is Bokmål and Chinese is Simplified.
Command line output and log messages are in English.

## Differences from spotDL

- No `web` operation and no `--profile`.
- Without an API key, Spotify data comes from the web player's private queries. Spotify can change them at any time;
  the app then falls back to the public embed pages (less detail) and YouTube Music search.
  The query ids are in `src/webplayer.rs`.
- Without an API key there is no ISRC or genre, an artist link covers only the releases on the artist's main page,
  and `playlist:` searches and your own library need `--use-official-api` (with `--user-auth` for the library).
- `--user-auth` receives Spotify's sign-in answer on `127.0.0.1:9900`, only while signing in.

## License and credits

SpotDL Buddy is released under the [GNU GPL v3.0](LICENSE). It is a port of
[spotDL](https://github.com/spotDL/spotify-downloader), which is MIT licensed; its notice is below.
The bundled Lato font is under the [SIL Open Font License](assets/LICENSE-Lato.txt).

SpotDL Buddy is not affiliated with Spotify or YouTube. Download only music you have the right to download.

<details>
<summary>spotDL license (MIT)</summary>

```text
MIT License

Copyright (c) 2021 spotDL Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>
