use anyhow::{bail, Result};
use clap::Parser;
use spotdl::config::{self, Settings, AUDIO_PROVIDERS, BITRATES, FORMATS, LOG_LEVELS, LYRICS_PROVIDERS};
use spotdl::spotify::Spotify;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn choices(list: &'static [&'static str]) -> clap::builder::PossibleValuesParser {
    clap::builder::PossibleValuesParser::new(list)
}

/// Download your Spotify playlists and songs along with album art and metadata
#[derive(Parser, serde::Serialize)]
#[command(name = "spotdl", version, after_help = "Operations: download (default), save, sync, meta, url, gui.\nWithout arguments the graphical interface is opened.")]
struct Cli {
    /// [OPERATION] QUERY...: Spotify/YouTube URLs, search terms, album:/playlist:/artist: searches,
    /// saved, all-user-playlists, all-saved-playlists, all-user-followed-artists,
    /// all-user-saved-albums, "YouTubeURL|SpotifyURL", .spotdl files, or paths for meta
    #[serde(skip)]
    args: Vec<String>,

    #[arg(long = "audio", num_args = 0.., value_parser = choices(&AUDIO_PROVIDERS), help_heading = "Main")]
    audio_providers: Option<Vec<String>>,
    #[arg(long = "lyrics", num_args = 0.., value_parser = choices(&LYRICS_PROVIDERS), help_heading = "Main")]
    lyrics_providers: Option<Vec<String>>,
    #[arg(long = "genius-access-token", help_heading = "Main")]
    genius_token: Option<String>,
    /// Use the config file
    #[arg(long, help_heading = "Main")]
    #[serde(skip)]
    config: bool,
    #[arg(long, help_heading = "Main")]
    search_query: Option<String>,
    #[arg(long, help_heading = "Main")]
    #[serde(skip)]
    dont_filter_results: bool,
    #[arg(long, value_parser = choices(&["album", "single", "compilation"]), help_heading = "Main")]
    album_type: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Main")]
    only_verified_results: Option<bool>,

    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Spotify")]
    user_auth: Option<bool>,
    #[arg(long, help_heading = "Spotify")]
    client_id: Option<String>,
    #[arg(long, help_heading = "Spotify")]
    client_secret: Option<String>,
    #[arg(long, help_heading = "Spotify")]
    auth_token: Option<String>,
    #[arg(long, help_heading = "Spotify")]
    cache_path: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Spotify")]
    no_cache: Option<bool>,
    #[arg(long, help_heading = "Spotify")]
    max_retries: Option<u32>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Spotify")]
    headless: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Spotify")]
    use_cache_file: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Spotify")]
    use_official_api: Option<bool>,

    #[arg(long, help_heading = "FFmpeg")]
    ffmpeg: Option<String>,
    #[arg(long, help_heading = "FFmpeg")]
    threads: Option<usize>,
    #[arg(long, value_parser = choices(&BITRATES), ignore_case = true, help_heading = "FFmpeg")]
    bitrate: Option<String>,
    #[arg(long, allow_hyphen_values = true, help_heading = "FFmpeg")]
    ffmpeg_args: Option<String>,

    #[arg(long, value_parser = choices(&FORMATS), help_heading = "Output")]
    format: Option<String>,
    #[arg(long, allow_hyphen_values = true, help_heading = "Output")]
    save_file: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    preload: Option<bool>,
    #[arg(long, help_heading = "Output")]
    output: Option<String>,
    #[arg(long, num_args = 0..=1, default_missing_value = "{list[0]}.m3u8", help_heading = "Output")]
    m3u: Option<String>,
    #[arg(long, help_heading = "Output")]
    cookie_file: Option<String>,
    #[arg(long, value_parser = choices(&["force", "skip", "metadata"]), help_heading = "Output")]
    overwrite: Option<String>,
    #[arg(long, num_args = 0..=1, default_missing_value = "strict", value_parser = choices(&["strict", "ascii", "none"]), help_heading = "Output")]
    restrict: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    print_errors: Option<bool>,
    #[arg(long, help_heading = "Output")]
    save_errors: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    sponsor_block: Option<bool>,
    #[arg(long, help_heading = "Output")]
    archive: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    playlist_numbering: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    playlist_retain_track_cover: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    scan_for_songs: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    fetch_albums: Option<bool>,
    #[arg(long, help_heading = "Output")]
    id3_separator: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    ytm_data: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    add_unavailable: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    generate_lrc: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    force_update_metadata: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    sync_without_deleting: Option<bool>,
    #[arg(long, help_heading = "Output")]
    max_filename_length: Option<usize>,
    #[arg(long, allow_hyphen_values = true, help_heading = "Output")]
    yt_dlp_args: Option<String>,
    #[arg(long, num_args = 0.., value_parser = choices(&FORMATS), help_heading = "Output")]
    detect_formats: Option<Vec<String>>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    redownload: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    skip_album_art: Option<bool>,
    #[arg(long, num_args = 0.., help_heading = "Output")]
    ignore_albums: Option<Vec<String>>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    skip_explicit: Option<bool>,
    #[arg(long, help_heading = "Output")]
    proxy: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    create_skip_file: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    respect_skip_file: Option<bool>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Output")]
    sync_remove_lrc: Option<bool>,

    #[arg(long, value_parser = choices(&LOG_LEVELS), help_heading = "Misc")]
    log_level: Option<String>,
    #[arg(long, num_args = 0, default_missing_value = "true", help_heading = "Misc")]
    simple_tui: Option<bool>,
    /// Language of the window: auto, en, pt, es, fr, nl, no, zh, ja, ko or ru
    #[arg(long, value_parser = ["auto", "en", "pt", "es", "fr", "nl", "no", "zh", "ja", "ko", "ru"], help_heading = "Misc")]
    language: Option<String>,
    #[arg(long, help_heading = "Misc")]
    log_format: Option<String>,

    #[arg(long, help_heading = "Other")]
    #[serde(skip)]
    download_ffmpeg: bool,
    #[arg(long, help_heading = "Other")]
    #[serde(skip)]
    download_deno: bool,
    #[arg(long, help_heading = "Other")]
    #[serde(skip)]
    generate_config: bool,
    #[arg(long, help_heading = "Other")]
    #[serde(skip)]
    check_for_updates: bool,
}

fn confirm(question: &str) -> bool {
    println!("{question} (y/N): ");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    line.trim().eq_ignore_ascii_case("y")
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    if cli.generate_config {
        if config::config_file().exists() && !confirm("Config file already exists. Overwrite?") {
            return Ok(());
        }
        config::write_config(&Settings::default())?;
        println!("Config file generated at {}", config::config_file().display());
        return Ok(());
    }
    if !config::config_file().exists() {
        config::write_config(&Settings::default())?;
    }
    if cli.check_for_updates {
        println!("{}", spotdl::ops_update_message()?);
        return Ok(());
    }
    if cli.download_ffmpeg {
        if spotdl::ffmpeg::resolve("ffmpeg").is_ok() && !confirm("FFmpeg is already installed. Do you want to overwrite it?") {
            return Ok(());
        }
        println!("FFmpeg successfully downloaded to {}", spotdl::ffmpeg::download_ffmpeg()?.display());
        return Ok(());
    }
    if cli.download_deno {
        let installed = spotdl::ffmpeg::which("deno").or_else(|| spotdl::ffmpeg::local("deno")).is_some();
        if installed && !confirm("Deno is already installed. Do you want to download it anyway?") {
            return Ok(());
        }
        println!("Deno successfully downloaded to {}", spotdl::ffmpeg::download_deno()?.display());
        return Ok(());
    }

    let mut overrides = match serde_json::to_value(&cli)? {
        serde_json::Value::Object(m) => m,
        _ => Default::default(),
    };
    if cli.dont_filter_results {
        overrides.insert("filter_results".into(), false.into());
    }
    let settings = config::load(&overrides, cli.config)?;
    spotdl::logger::init(&settings.log_level);
    spotdl::net::set_proxy(settings.proxy.as_deref())?;

    let mut args = cli.args.clone();
    let operation = match args.first().map(String::as_str) {
        Some(op) if spotdl::ops::OPERATIONS.contains(&op) => args.remove(0),
        None => "gui".to_string(),
        _ => "download".to_string(),
    };

    if operation == "gui" {
        #[cfg(feature = "gui")]
        return spotdl::gui::run(settings);
        #[cfg(not(feature = "gui"))]
        bail!("This build has no window");
    }
    let spotify = Arc::new(Spotify::new(&settings));
    if args.is_empty() {
        bail!("No query given");
    }
    if args.iter().any(|q| q == "saved") && !settings.user_auth && settings.auth_token.is_none() {
        bail!("You must be logged in to use the saved query. Log in by adding the --user-auth flag");
    }
    let mut downloader = spotdl::downloader::Downloader::new(settings.clone(), spotify.clone())?;
    let cache = spotify.clone();
    ctrlc::set_handler(move || {
        cache.save_cache();
        std::process::exit(130);
    })?;

    // live progress on the terminal
    let progress = downloader.progress.clone();
    let done = Arc::new(AtomicBool::new(false));
    let simple = settings.simple_tui;
    let reporter = {
        let done = done.clone();
        std::thread::spawn(move || {
            let mut seen = std::collections::HashMap::new();
            while !done.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let items = progress.items.lock().unwrap().clone();
                for (i, item) in items.iter().enumerate() {
                    // report each stage once, and every quarter in the full view
                    let key = (item.message.clone(), if simple { 0 } else { item.progress / 25 });
                    if seen.get(&i) != Some(&key) {
                        let complete = items.iter().filter(|i| i.done).count();
                        eprintln!("[{complete}/{}] {:>3}% {} - {}: {}", items.len(), item.progress, item.artist, item.name, item.message);
                        seen.insert(i, key);
                    }
                }
            }
        })
    };
    let result = spotdl::ops::run(&operation, &mut downloader, &args);
    done.store(true, Ordering::SeqCst);
    let _ = reporter.join();
    spotify.save_cache();
    if let (Err(e), Some(path)) = (&result, &settings.save_errors) {
        std::fs::write(path, format!("{e:#}\n"))?;
    }
    result
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
