//! Settings, config file and paths. Compatible with the Python `config.json`.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub const DEFAULT_CLIENT_ID: &str = "5f573c9620494bae87890c0f08a60293";
const DEFAULT_CLIENT_SECRET: &str = "212476d9b0f3472eaa762d90b19b0ba8";
const DEFAULT_GENIUS: &str = "alXXDbPZtK1m2RrZ8I4k2Hn8Ahsd0Gh_o076HYvcdlBvmc0ULL1H8Z8xRlew5qaG";

pub const AUDIO_PROVIDERS: [&str; 5] = ["youtube", "youtube-music", "soundcloud", "bandcamp", "piped"];
pub const LYRICS_PROVIDERS: [&str; 4] = ["genius", "musixmatch", "azlyrics", "synced"];
pub const FORMATS: [&str; 6] = ["mp3", "flac", "ogg", "opus", "m4a", "wav"];
pub const BITRATES: [&str; 28] = [
    "auto", "disable", "8k", "16k", "24k", "32k", "40k", "48k", "64k", "80k", "96k", "112k", "128k",
    "160k", "192k", "224k", "256k", "320k", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
];
pub const LOG_LEVELS: [&str; 7] = ["CRITICAL", "FATAL", "ERROR", "WARNING", "INFO", "MATCH", "DEBUG"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // spotify
    pub client_id: String,
    pub client_secret: String,
    pub auth_token: Option<String>,
    pub user_auth: bool,
    pub headless: bool,
    pub cache_path: String,
    pub no_cache: bool,
    pub max_retries: u32,
    pub use_cache_file: bool,
    pub use_official_api: bool,
    // downloader
    pub audio_providers: Vec<String>,
    pub lyrics_providers: Vec<String>,
    pub genius_token: String,
    pub playlist_numbering: bool,
    pub playlist_retain_track_cover: bool,
    pub scan_for_songs: bool,
    pub m3u: Option<String>,
    pub output: String,
    pub overwrite: String,
    pub search_query: Option<String>,
    pub ffmpeg: String,
    pub bitrate: Option<String>,
    pub ffmpeg_args: Option<String>,
    pub format: String,
    pub save_file: Option<String>,
    pub filter_results: bool,
    pub album_type: Option<String>,
    pub threads: usize,
    pub cookie_file: Option<String>,
    pub restrict: Option<String>,
    pub print_errors: bool,
    pub sponsor_block: bool,
    pub preload: bool,
    pub archive: Option<String>,
    pub load_config: bool,
    pub log_level: String,
    pub simple_tui: bool,
    pub fetch_albums: bool,
    pub id3_separator: String,
    pub ytm_data: bool,
    pub add_unavailable: bool,
    pub generate_lrc: bool,
    pub force_update_metadata: bool,
    pub only_verified_results: bool,
    pub sync_without_deleting: bool,
    pub max_filename_length: Option<usize>,
    pub yt_dlp_args: Option<String>,
    pub detect_formats: Option<Vec<String>>,
    pub save_errors: Option<String>,
    pub ignore_albums: Option<Vec<String>>,
    pub proxy: Option<String>,
    pub skip_explicit: bool,
    pub log_format: Option<String>,
    pub redownload: bool,
    pub skip_album_art: bool,
    pub create_skip_file: bool,
    pub respect_skip_file: bool,
    pub sync_remove_lrc: bool,
    /// Interface language of the window: "auto" or one of `i18n::LANGUAGES`.
    pub language: String,
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            client_id: DEFAULT_CLIENT_ID.into(),
            client_secret: DEFAULT_CLIENT_SECRET.into(),
            auth_token: None,
            user_auth: false,
            headless: false,
            cache_path: spotdl_path().join(".spotipy").to_string_lossy().into(),
            no_cache: false,
            max_retries: 3,
            use_cache_file: false,
            use_official_api: false,
            audio_providers: strings(&["youtube-music"]),
            lyrics_providers: strings(&["genius", "azlyrics", "musixmatch"]),
            genius_token: DEFAULT_GENIUS.into(),
            playlist_numbering: false,
            playlist_retain_track_cover: false,
            scan_for_songs: false,
            m3u: None,
            output: "{artists} - {title}.{output-ext}".into(),
            overwrite: "skip".into(),
            search_query: None,
            ffmpeg: "ffmpeg".into(),
            bitrate: Some("128k".into()),
            ffmpeg_args: None,
            format: "mp3".into(),
            save_file: None,
            filter_results: true,
            album_type: None,
            threads: 4,
            cookie_file: None,
            restrict: None,
            print_errors: false,
            sponsor_block: false,
            preload: false,
            archive: None,
            load_config: true,
            log_level: "INFO".into(),
            simple_tui: false,
            fetch_albums: false,
            id3_separator: "/".into(),
            ytm_data: false,
            add_unavailable: false,
            generate_lrc: false,
            force_update_metadata: false,
            only_verified_results: false,
            sync_without_deleting: false,
            max_filename_length: None,
            yt_dlp_args: None,
            detect_formats: None,
            save_errors: None,
            ignore_albums: None,
            proxy: None,
            skip_explicit: false,
            log_format: None,
            redownload: false,
            skip_album_art: false,
            create_skip_file: false,
            respect_skip_file: false,
            sync_remove_lrc: false,
            language: "auto".into(),
        }
    }
}

impl Settings {
    /// Overlay a JSON object; null values are ignored.
    pub fn overlay(&self, over: &serde_json::Map<String, Value>) -> Result<Settings> {
        let mut base = serde_json::to_value(self)?;
        let obj = base.as_object_mut().context("settings")?;
        for (k, v) in over {
            if v.is_null() || !obj.contains_key(k) {
                continue;
            }
            let v = match (k.as_str(), v) {
                ("restrict", Value::Bool(true)) => Value::from("strict"),
                ("restrict", Value::Bool(false)) => continue,
                ("bitrate", Value::Number(n)) => Value::from(n.to_string()),
                _ => v.clone(),
            };
            obj.insert(k.clone(), v);
        }
        serde_json::from_value(base).context("invalid value in settings")
    }
}

pub fn spotdl_path() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| ".".into());
    let old = home.join(".spotdl");
    let path = if cfg!(target_os = "linux") {
        let xdg = home.join(".config").join("spotdl");
        if xdg.exists() || !old.exists() {
            xdg
        } else {
            old
        }
    } else {
        old
    };
    let _ = std::fs::create_dir_all(&path);
    path
}

pub fn config_file() -> PathBuf {
    spotdl_path().join("config.json")
}

pub fn favourites_file() -> PathBuf {
    spotdl_path().join("favorites.spotdl")
}

pub fn temp_path() -> PathBuf {
    let p = spotdl_path().join("temp");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn errors_path() -> PathBuf {
    let p = spotdl_path().join("errors");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn write_config(settings: &Settings) -> Result<()> {
    std::fs::write(config_file(), serde_json::to_string_pretty(settings)?)?;
    Ok(())
}

/// Store just the language in config.json, leaving everything else as it is.
pub fn save_language(language: &str) -> Result<()> {
    let path = config_file();
    let mut file = if path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&path)?).context("invalid config.json")?
    } else {
        serde_json::to_value(Settings::default())?
    };
    file.as_object_mut().context("invalid config.json")?.insert("language".into(), language.into());
    std::fs::write(path, serde_json::to_string_pretty(&file)?)?;
    Ok(())
}

/// Priority: command line > config file (if enabled) > defaults.
pub fn load(cli: &serde_json::Map<String, Value>, force_config: bool) -> Result<Settings> {
    let defaults = Settings::default();
    let mut settings = defaults.clone();
    let path = config_file();
    if path.exists() {
        let file: serde_json::Map<String, Value> =
            serde_json::from_str(&std::fs::read_to_string(&path)?).context("invalid config.json")?;
        if force_config || file.get("load_config").and_then(Value::as_bool).unwrap_or(false) {
            settings = defaults.overlay(&file)?;
        }
        // the language is remembered even when the rest of the file is not loaded
        if let Some(language) = file.get("language").and_then(Value::as_str) {
            settings.language = language.into();
        }
    } else if force_config {
        anyhow::bail!("Config file not found. Run `spotdl --generate-config` to create it.");
    }
    settings.overlay(cli)
}
