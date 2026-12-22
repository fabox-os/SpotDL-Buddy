//! The `download`, `save`, `sync`, `meta` and `url` operations.
use crate::config::{Settings, FORMATS};
use crate::downloader::Downloader;
use crate::formatter::create_file_name;
use crate::search::{get_simple_songs, par_map, parse_query, reinit_song};
use crate::song::Song;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const OPERATIONS: [&str; 6] = ["download", "save", "sync", "meta", "url", "gui"];

pub fn run(operation: &str, dl: &mut Downloader, query: &[String]) -> Result<()> {
    if let Some(f) = &dl.settings.save_file {
        if !f.ends_with(".spotdl") && f != "-" {
            bail!("Save file has to end with .spotdl");
        }
    }
    if query.is_empty() {
        bail!("No query given");
    }
    match operation {
        "download" => download(dl, query),
        "save" => save(dl, query),
        "sync" => sync(dl, query),
        "meta" => meta(dl, query),
        "url" => url(dl, query),
        other => bail!("Unknown operation: {other}"),
    }
}

fn download(dl: &Downloader, query: &[String]) -> Result<()> {
    let songs = get_simple_songs(&dl.settings, &dl.spotify, query)?;
    dl.download_multiple(songs)?;
    Ok(())
}

fn save(dl: &Downloader, query: &[String]) -> Result<()> {
    let s = &dl.settings;
    let path = s.save_file.clone().context("Save file is not specified (--save-file)")?;
    let songs = parse_query(s, &dl.spotify, query)?;
    let data: Vec<Song> = par_map(&songs, s.threads, |song| {
        let mut out = song.clone();
        if !out.url.is_empty() {
            out.download_url = None;
        }
        if s.preload {
            match dl.search(song) {
                Ok(u) => {
                    log::info!("Found url for {}: {u}", song.display_name());
                    out.download_url = Some(u);
                }
                Err(e) => {
                    log::error!("{e}");
                    return None;
                }
            }
        }
        out.lyrics = crate::lyrics::search(s, song);
        Some(out)
    })
    .into_iter()
    .flatten()
    .collect();

    let text = serde_json::to_string_pretty(&data)?;
    if path == "-" {
        println!("{text}");
    } else {
        std::fs::write(&path, text)?;
        log::info!("Saved {} songs to {path}", data.len());
    }
    if let Some(m3u) = &s.m3u {
        crate::m3u::generate(s, &songs, m3u)?;
    }
    Ok(())
}

fn url(dl: &Downloader, query: &[String]) -> Result<()> {
    let songs = parse_query(&dl.settings, &dl.spotify, query)?;
    par_map(&songs, dl.settings.threads, |song| match dl.search(song) {
        Ok(u) => {
            println!("{u}");
            log::info!("{}: {u}", song.display_name());
        }
        Err(e) => log::error!("{} generated an exception: {e}", song.display_name()),
    });
    Ok(())
}

fn file_name(s: &Settings, song: &Song) -> Result<PathBuf> {
    create_file_name(song, &s.output, &s.format, s.restrict.as_deref(), s.max_filename_length)
}

fn write_sync_file(path: &str, query: &Value, songs: &[Song]) -> Result<()> {
    let data = json!({"type": "sync", "query": query, "songs": songs});
    std::fs::write(path, serde_json::to_string_pretty(&data)?)?;
    Ok(())
}

fn rename_or_remove_lrc(from: &Path, to: Option<&Path>) {
    let lrc = from.with_extension("lrc");
    if lrc.exists() {
        let result = match to {
            Some(t) => std::fs::rename(&lrc, t.with_extension("lrc")),
            None => std::fs::remove_file(&lrc),
        };
        if let Err(e) = result {
            log::debug!("Could not update {}: {e}", lrc.display());
        }
    }
}

fn sync(dl: &mut Downloader, query: &[String]) -> Result<()> {
    let save_path = dl.settings.save_file.take();
    let m3u = dl.settings.m3u.take();

    if let Some(save_path) = &save_path {
        if query.iter().any(|q| q.ends_with(".spotdl")) {
            bail!("Cannot create a sync file with a .spotdl file in the query.");
        }
        let songs = parse_query(&dl.settings, &dl.spotify, query)?;
        write_sync_file(save_path, &json!(query), &songs)?;
        dl.download_multiple(songs.clone())?;
        if let Some(m3u) = &m3u {
            crate::m3u::generate(&dl.settings, &songs, m3u)?;
        }
        return Ok(());
    }

    if query.len() != 1 || !query[0].ends_with(".spotdl") {
        bail!("Either provide a query and a save path, or a single sync file in the query");
    }
    let data: Value = serde_json::from_str(&std::fs::read_to_string(&query[0])?)?;
    if data["type"] != "sync" || !data["songs"].is_array() {
        bail!("Sync file is not a valid sync file.");
    }
    let old: Vec<Song> = serde_json::from_value(data["songs"].clone())?;
    let old_query: Vec<String> = serde_json::from_value(data["query"].clone())?;
    let songs = parse_query(&dl.settings, &dl.spotify, &old_query)?;
    let s = &dl.settings;

    if !s.sync_without_deleting {
        // an empty refresh almost certainly means something failed: don't wipe the folder
        if songs.is_empty() && !old.is_empty() {
            bail!("The query returned no songs, refusing to delete {} files", old.len());
        }
        let mut deleted = 0;
        for entry in &old {
            let path = file_name(s, entry)?;
            match songs.iter().find(|n| !entry.id().is_empty() && n.id() == entry.id()) {
                Some(new) => {
                    let new_path = file_name(s, new)?;
                    if path == new_path || !path.exists() {
                        continue;
                    }
                    log::info!("Renaming '{}' to '{}'", path.display(), new_path.display());
                    let result = if new_path.exists() {
                        std::fs::remove_file(&path)
                    } else {
                        std::fs::rename(&path, &new_path)
                    };
                    if let Err(e) = result {
                        log::debug!("Could not rename {}: {e}", path.display());
                    }
                    if s.sync_remove_lrc {
                        rename_or_remove_lrc(&path, Some(&new_path));
                    }
                }
                None => {
                    if path.exists() {
                        log::info!("Deleting {}", path.display());
                        match std::fs::remove_file(&path) {
                            Ok(()) => deleted += 1,
                            Err(e) => log::debug!("Could not remove {}: {e}", path.display()),
                        }
                    }
                    if s.sync_remove_lrc {
                        rename_or_remove_lrc(&path, None);
                    }
                }
            }
        }
        if deleted == 0 {
            log::info!("Nothing to delete...");
        } else {
            log::info!("{deleted} old songs were deleted.");
        }
    }
    if let Some(m3u) = &m3u {
        crate::m3u::generate(&dl.settings, &songs, m3u)?;
    }
    write_sync_file(&query[0], &data["query"], &songs)?;
    dl.download_multiple(songs)?;
    Ok(())
}

fn meta(dl: &Downloader, query: &[String]) -> Result<()> {
    let s = &dl.settings;
    let mut paths = Vec::new();
    for q in query {
        let path = PathBuf::from(q);
        let supported = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| FORMATS.contains(&e));
        if path.is_dir() {
            paths.extend(std::fs::read_dir(&path)?.flatten().map(|e| e.path()).filter(|p| p.is_file() && supported(p)));
        } else if path.is_file() && supported(&path) {
            paths.push(path);
        } else {
            log::error!("Not an existing, supported audio file or directory: {q}");
        }
    }

    par_map(&paths, s.threads, |file| {
        if let Err(e) = meta_file(dl, file) {
            log::error!("{}: {e:#}", file.display());
        }
    });

    if s.redownload {
        let urls: Vec<String> = paths
            .iter()
            .filter_map(|f| crate::metadata::read(f, &s.id3_separator).ok().flatten())
            .map(|m| m.song.url)
            .filter(|u| !u.is_empty())
            .collect();
        if !urls.is_empty() {
            let songs = parse_query(s, &dl.spotify, &urls)?;
            dl.download_multiple(songs)?;
        }
    }
    Ok(())
}

fn meta_file(dl: &Downloader, file: &Path) -> Result<()> {
    let s = &dl.settings;
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
    let existing = crate::metadata::read(file, &s.id3_separator)?;
    let has_lyrics = |song: &Song| song.lyrics.as_deref().is_some_and(|l| !l.is_empty());

    if let Some(m) = &existing {
        if !s.force_update_metadata && !m.song.name.is_empty() && !m.song.artists.is_empty() && has_lyrics(&m.song) && m.has_art {
            log::info!("Song already has metadata: {name}");
            if s.generate_lrc && !file.with_extension("lrc").exists() {
                crate::lyrics::generate_lrc(&m.song, file)?;
            }
            return Ok(());
        }
    }
    let complete = existing
        .as_ref()
        .filter(|m| !s.force_update_metadata && !m.song.name.is_empty() && m.has_art && m.song.track_number.is_some() && !m.song.artists.is_empty());
    let mut song = match complete {
        Some(m) => reinit_song(&dl.spotify, &m.song)?,
        None => {
            let stem = file.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let found = dl.spotify.song_from_search(&stem).with_context(|| format!("Could not find metadata for {name}"))?;
            found
        }
    };
    match existing.as_ref().filter(|m| has_lyrics(&m.song)) {
        Some(m) => song.lyrics = m.song.lyrics.clone(),
        None => song.lyrics = crate::lyrics::search(s, &song),
    }
    crate::metadata::embed(file, &song, &s.id3_separator, s.skip_album_art)?;
    log::info!("Applied metadata to {name}");
    if s.generate_lrc && !file.with_extension("lrc").exists() {
        crate::lyrics::generate_lrc(&song, file)?;
    }
    Ok(())
}
