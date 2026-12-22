pub mod config;
pub mod downloader;
pub mod ffmpeg;
pub mod formatter;
#[cfg(feature = "gui")]
pub mod gui;
pub mod bridge;
mod webplayer;
pub mod i18n;
pub mod logger;
pub mod lyrics;
pub mod m3u;
pub mod matching;
pub mod metadata;
pub mod net;
pub mod ops;
pub mod providers;
pub mod search;
pub mod song;
#[cfg(feature = "gui")]
mod theme;
pub mod spotify;
pub mod ytdlp;

/// Human readable result of an update check against the upstream releases.
pub fn ops_update_message() -> anyhow::Result<String> {
    let release = net::json("https://api.github.com/repos/fabox-os/SpotDL-Buddy/releases/latest")?;
    let latest = release["tag_name"].as_str().ok_or_else(|| anyhow::anyhow!("Couldn't check for updates"))?;
    let current = env!("CARGO_PKG_VERSION");
    Ok(if latest.trim_start_matches('v') == current {
        "No updates available.".into()
    } else {
        format!("New version available: {latest} (this is {current}).")
    })
}
