# Changelog

All notable changes to SpotDL Buddy are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [4.6.0] - Unreleased

First version of SpotDL Buddy, ported to Rust from spotDL 4.6.0.

### Added

- Native egui window for Linux and Windows with search, downloads, operations, settings, tools and log pages
- Command line with the `download`, `save`, `sync`, `meta` and `url` operations
- Search that lists Spotify matches and YouTube songs and videos together
- Play button and favourites
- Ten interface languages, detected from the system or chosen in Settings
- App icon, a Linux launcher installer and a Windows packaging script
- SwiftUI front end for macOS (not yet compiled on a Mac)

### Changed

- Renamed from spotDL to SpotDL Buddy; settings, favourites and `.spotdl` files keep their names
- Spotify data without an API key comes from the web player, falling back to the public pages

### Removed

- The `web` operation and `--profile`
