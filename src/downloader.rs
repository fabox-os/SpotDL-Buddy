//! The download pipeline: search, fetch, convert, tag.
use crate::config::{errors_path, Settings};
use crate::formatter::create_file_name;
use crate::search::{gather_known_songs, par_map, reinit_song};
use crate::song::Song;
use crate::spotify::Spotify;
use anyhow::{anyhow, bail, Context, Result};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Default)]
pub struct Item {
    pub url: String,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<String>,
    pub progress: u8,
    pub message: String,
    pub path: Option<String>,
    pub done: bool,
    pub failed: bool,
}

/// Download queue state shared with the UIs.
#[derive(Default)]
pub struct Progress {
    pub items: Mutex<Vec<Item>>,
    pub cancel: AtomicBool,
}

impl Progress {
    fn add(&self, song: &Song) -> usize {
        let mut items = self.items.lock().unwrap();
        let item = Item {
            url: song.url.clone(),
            name: song.name.clone(),
            artist: song.artist.clone(),
            album: song.album_name.clone().unwrap_or_default(),
            cover: song.cover_url.clone(),
            message: "Processing".into(),
            ..Default::default()
        };
        items.push(item);
        items.len() - 1
    }

    fn update(&self, id: usize, progress: u8, message: &str) {
        if let Some(i) = self.items.lock().unwrap().get_mut(id) {
            i.progress = progress.min(100);
            i.message = message.into();
        }
    }

    fn finish(&self, id: usize, message: &str, path: Option<&Path>, failed: bool) {
        self.update(id, 100, message);
        if let Some(i) = self.items.lock().unwrap().get_mut(id) {
            i.done = true;
            i.failed = failed;
            i.path = path.map(|p| p.to_string_lossy().into_owned());
        }
    }
}

pub struct Downloader {
    pub settings: Settings,
    pub spotify: Arc<Spotify>,
    pub progress: Arc<Progress>,
    ffmpeg: PathBuf,
    known: Mutex<HashMap<String, Vec<PathBuf>>>,
    errors: Mutex<Vec<String>>,
}

/// `search_and_download` result.
pub type Downloaded = (Song, Option<PathBuf>);

fn stamp() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn move_file(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_err() {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)?;
    }
    Ok(())
}

fn append(path: &str, lines: &[String]) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    if !lines.is_empty() {
        writeln!(file, "{}", stamp() / 1000)?;
    }
    for line in lines {
        writeln!(file, "{line}")?;
    }
    Ok(())
}

impl Downloader {
    pub fn new(settings: Settings, spotify: Arc<Spotify>) -> Result<Downloader> {
        if settings.audio_providers.is_empty() {
            bail!("No audio providers specified. Please specify at least one.");
        }
        crate::net::set_proxy(settings.proxy.as_deref())?;
        let ffmpeg = crate::ffmpeg::resolve(&settings.ffmpeg)?;
        let mut known: HashMap<String, Vec<PathBuf>> = HashMap::new();
        if settings.scan_for_songs {
            log::info!("Scanning for known songs, this might take a while...");
            let formats = settings.detect_formats.clone().unwrap_or_else(|| vec![settings.format.clone()]);
            for format in formats {
                for (url, paths) in gather_known_songs(&spotify, &settings.output, &format) {
                    known.entry(url).or_default().extend(paths);
                }
            }
        }
        Ok(Downloader {
            settings,
            spotify,
            progress: Arc::default(),
            ffmpeg,
            known: Mutex::new(known),
            errors: Mutex::default(),
        })
    }

    /// Download link from the first provider that finds the song.
    pub fn search(&self, song: &Song) -> Result<String> {
        for provider in &self.settings.audio_providers {
            match crate::providers::search(&self.settings, provider, song) {
                Ok(Some(url)) => return Ok(url),
                Ok(None) => log::debug!("{provider} failed to find {}", song.display_name()),
                Err(e) => log::warn!("{provider}: {e}"),
            }
        }
        Err(anyhow!("No results found for song: {}", song.display_name()))
    }

    pub fn download_multiple(&self, mut songs: Vec<Song>) -> Result<Vec<Downloaded>> {
        let s = &self.settings;
        if s.fetch_albums {
            let albums: BTreeSet<String> = songs.iter().filter_map(|s| s.album_id.clone()).collect();
            log::info!("Fetching {} albums", albums.len());
            for id in albums {
                songs.extend(self.spotify.album(&format!("https://open.spotify.com/album/{id}"))?.songs);
            }
            let mut seen = std::collections::HashSet::new();
            songs.retain(|s| s.url.is_empty() || seen.insert(s.url.clone()));
        }
        let mut archive: BTreeSet<String> = BTreeSet::new();
        if let Some(path) = &s.archive {
            if let Ok(text) = std::fs::read_to_string(path) {
                archive = text.lines().map(|l| l.trim().to_string()).collect();
            }
            songs.retain(|s| !archive.contains(s.id()));
        }

        let results = par_map(&songs, s.threads, |song| self.download_song(song.clone()));
        let errors = std::mem::take(&mut *self.errors.lock().unwrap());

        if s.print_errors {
            errors.iter().for_each(|e| log::error!("{e}"));
        }
        if let Some(path) = &s.save_errors {
            append(path, &errors)?;
            log::info!("Saved errors to {path}");
        }
        if let Some(path) = &s.archive {
            for (song, file) in &results {
                if (file.is_some() || s.add_unavailable) && !song.id().is_empty() {
                    archive.insert(song.id().to_string());
                }
            }
            std::fs::write(path, archive.iter().map(|u| format!("{u}\n")).collect::<String>())?;
            log::info!("Saved archive with {} urls to {path}", archive.len());
        }
        if let Some(m3u) = &s.m3u {
            let list: Vec<Song> = results
                .iter()
                .filter(|(_, p)| p.is_some() || s.add_unavailable)
                .map(|(s, _)| s.clone())
                .collect();
            crate::m3u::generate(s, &list, m3u)?;
        }
        if let Some(path) = &s.save_file {
            let data: Vec<&Song> = results.iter().map(|r| &r.0).collect();
            std::fs::write(path, serde_json::to_string_pretty(&data)?)?;
            log::info!("Saved results to {path}");
        }
        Ok(results)
    }

    pub fn download_song(&self, song: Song) -> Downloaded {
        let id = self.progress.add(&song);
        if self.progress.cancel.load(Ordering::SeqCst) {
            self.progress.finish(id, "Cancelled", None, true);
            return (song, None);
        }
        let mut song = song;
        // a panic must only fail this song, not the whole batch
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run(&mut song, id)))
            .unwrap_or_else(|_| Err(anyhow!("internal error while downloading")));
        match outcome {
            Ok(path) => (song, path),
            Err(e) => {
                log::error!("{}: {e:#}", song.display_name());
                self.errors.lock().unwrap().push(format!("{} - {e:#}", song.url));
                self.progress.finish(id, &format!("Error: {e:#}"), None, true);
                (song, None)
            }
        }
    }

    fn run(&self, song: &mut Song, id: usize) -> Result<Option<PathBuf>> {
        let s = &self.settings;
        let has_name = !song.name.is_empty() && (!song.artists.is_empty() || !song.artist.is_empty());
        if !has_name && song.url.is_empty() && song.song_id.is_none() {
            bail!("Song is missing required fields");
        }
        // YouTube-only songs have no Spotify entry to refresh from
        let has_spotify = !song.url.is_empty() || song.song_id.is_some();
        let incomplete = song.genres.is_none()
            || song.disc_count.is_none()
            || song.tracks_count.is_none()
            || song.track_number.is_none()
            || song.album_id.is_none()
            || song.album_artist.is_none();
        if (song.name.is_empty() && !song.url.is_empty()) || (has_spotify && (s.fetch_albums || incomplete)) {
            *song = reinit_song(&self.spotify, song).context("Error occurred while reinitializing song")?;
            let mut items = self.progress.items.lock().unwrap();
            items[id].name = song.name.clone();
            items[id].artist = song.artist.clone();
            items[id].album = song.album_name.clone().unwrap_or_default();
            items[id].cover = song.cover_url.clone();
        }
        if song.artists.is_empty() && !song.artist.is_empty() {
            song.artists = vec![song.artist.clone()];
        }

        let output = create_file_name(song, &s.output, &s.format, s.restrict.as_deref(), s.max_filename_length)?;
        if song.explicit == Some(true) && s.skip_explicit {
            log::info!("Skipping explicit song: {}", song.display_name());
            self.progress.finish(id, "Skipped (explicit)", None, false);
            return Ok(None);
        }

        let absolute = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        let mut duplicates: Vec<PathBuf> = self.known.lock().unwrap().get(&song.url).cloned().unwrap_or_default();
        duplicates.retain(|p| !song.url.is_empty() && absolute(p) != absolute(&output) && p.exists());
        let exists = output.exists() || !duplicates.is_empty();
        if !s.scan_for_songs {
            for ext in s.detect_formats.clone().unwrap_or_else(|| vec![s.format.clone()]) {
                let other = output.with_extension(ext);
                if other != output && other.exists() {
                    duplicates.push(other);
                }
            }
        }
        let exists = exists || !duplicates.is_empty();

        let skip_file = PathBuf::from(format!("{}.skip", output.display()));
        if s.respect_skip_file && skip_file.exists() {
            log::info!("Skipping {} (skip file found)", song.display_name());
            self.progress.finish(id, "Skipped (skip file)", output.exists().then_some(&output), false);
            return Ok(output.exists().then_some(output));
        }
        if exists && s.overwrite == "skip" {
            log::info!("Skipping {} (file already exists)", song.display_name());
            self.progress.finish(id, "Skipped (exists)", Some(&output), false);
            return Ok(Some(output));
        }
        if exists && s.overwrite == "force" {
            for dup in &duplicates {
                log::info!("Removing duplicate file: {}", dup.display());
                let _ = std::fs::remove_file(dup);
            }
        }

        self.progress.update(id, 0, "Getting lyrics");
        if let Some(lyrics) = crate::lyrics::search(s, song) {
            song.lyrics = Some(lyrics);
        }

        if exists && s.overwrite == "metadata" {
            let newest = duplicates
                .iter()
                .max_by_key(|p| {
                    let time = p.metadata().and_then(|m| m.modified()).ok();
                    (p.extension() == output.extension(), time)
                })
                .cloned();
            for dup in &duplicates {
                if Some(dup) != newest.as_ref() {
                    let _ = std::fs::remove_file(dup);
                }
            }
            if let Some(dup) = &newest {
                if dup.extension() != output.extension() {
                    log::info!("Could not move duplicate file {}: different extension", dup.display());
                    self.progress.finish(id, "Skipped (different format)", None, false);
                    return Ok(None);
                }
                if let Some(parent) = output.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                move_file(dup, &output)?;
            }
            crate::metadata::embed(&output, song, &s.id3_separator, s.skip_album_art)?;
            log::info!("Updated metadata for {}", song.display_name());
            self.progress.finish(id, "Metadata updated", Some(&output), false);
            return Ok(Some(output));
        }

        if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let url = match song.download_url.clone() {
            Some(u) => u,
            None => {
                self.progress.update(id, 0, "Searching");
                self.search(song)?
            }
        };

        self.progress.update(id, 0, "Downloading");
        log::debug!("Downloading {} using {url}", song.display_name());
        let stem = format!("{}-{id}-%(id)s", stamp());
        let download = crate::ytdlp::download(s, &url, &stem, |p| self.progress.update(id, p / 2, "Downloading"))?;
        let temp = download.path;

        let bitrate = s.bitrate.as_deref();
        let same_ext = temp.extension() == output.extension();
        if matches!(bitrate, None | Some("auto") | Some("disable")) && same_ext {
            move_file(&temp, &output)?;
        } else {
            let bitrate = match bitrate {
                None | Some("auto") => Some(download.abr.map_or("128k".into(), |a| format!("{a}k"))),
                Some("disable") => None,
                Some(b) => Some(b.to_string()),
            };
            let args = crate::ffmpeg::build_args(&temp, &output, &s.format, bitrate.as_deref(), s.ffmpeg_args.as_deref());
            let converted = crate::ffmpeg::convert(&self.ffmpeg, &args, |p| {
                self.progress.update(id, 50 + (u16::from(p) * 45 / 100) as u8, "Converting")
            });
            let _ = std::fs::remove_file(&temp);
            if let Err(e) = converted {
                let log_file = errors_path().join(format!("ffmpeg_error_{}.txt", stamp()));
                std::fs::write(&log_file, format!("{e}"))?;
                let _ = std::fs::remove_file(&output);
                bail!("Failed to convert, you can find the error here: {}", log_file.display());
            }
        }
        if s.create_skip_file {
            std::fs::write(&skip_file, "")?;
        }
        if song.download_url.is_none() {
            song.download_url = Some(url.clone());
        }

        self.progress.update(id, 95, "Embedding metadata");
        crate::metadata::embed(&output, song, &s.id3_separator, s.skip_album_art)
            .context("Failed to embed metadata to the song")?;
        if s.generate_lrc {
            crate::lyrics::generate_lrc(song, &output)?;
        }
        self.known.lock().unwrap().entry(song.url.clone()).or_default().push(output.clone());
        log::info!("Downloaded \"{}\": {url}", song.display_name());
        self.progress.finish(id, "Done", Some(&output), false);
        Ok(Some(output))
    }
}
