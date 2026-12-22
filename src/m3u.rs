//! M3U playlist generation.
use crate::config::Settings;
use crate::formatter::{create_file_name, sanitize_string};
use crate::song::Song;
use anyhow::Result;
use std::path::{Component, PathBuf};

pub fn content(settings: &Settings, songs: &[&Song]) -> Result<String> {
    let mut text = String::from("#EXTM3U\n");
    let name = |song: &Song, ext: &str| {
        create_file_name(song, &settings.output, ext, settings.restrict.as_deref(), None)
    };
    for song in songs {
        let header = sanitize_string(&format!(
            "{},{} - {}",
            song.duration.unwrap_or(0),
            song.album_artist.as_deref().unwrap_or(&song.artist),
            song.name
        ));
        text.push_str(&format!("#EXTINF:{header}\n"));
        let mut file = None;
        for ext in settings.detect_formats.iter().flatten() {
            let candidate = name(song, ext)?;
            if candidate.exists() {
                file = Some(candidate);
                break;
            }
        }
        let file = match file {
            Some(f) => f,
            None => name(song, &settings.format)?,
        };
        text.push_str(&format!("{}\n", file.display()));
    }
    Ok(text)
}

fn write(settings: &Settings, file_name: &str, songs: &[&Song]) -> Result<()> {
    let path: PathBuf = PathBuf::from(file_name)
        .components()
        .map(|c| match c {
            Component::Normal(p) => sanitize_string(&p.to_string_lossy()).into(),
            other => other.as_os_str().to_os_string(),
        })
        .collect::<PathBuf>();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content(settings, songs)?)?;
    Ok(())
}

pub fn generate(settings: &Settings, songs: &[Song], file_name: &str) -> Result<()> {
    let mut file_name = if file_name.is_empty() { "{list[0]}.m3u8".to_string() } else { file_name.to_string() };
    if file_name.ends_with('/') || file_name.ends_with('\\') {
        let list = if file_name.contains("{list}") { "{list}" } else { "{list[0]}" };
        file_name = format!("{}/{list}.m3u8", file_name.trim_end_matches(['/', '\\']));
    }
    if !file_name.ends_with(".m3u") && !file_name.ends_with(".m3u8") {
        file_name.push_str(".m3u8");
    }

    // lists in order of first appearance
    let mut lists: Vec<(&str, Vec<&Song>)> = Vec::new();
    for song in songs {
        let Some(name) = song.list_name.as_deref() else { continue };
        match lists.iter_mut().find(|l| l.0 == name) {
            Some(l) => l.1.push(song),
            None => lists.push((name, vec![song])),
        }
    }
    if lists.is_empty() && file_name.contains("{list") {
        log::warn!("M3U file name contains '{{list}}' but no lists were provided. Specify a filename.");
        return Ok(());
    }
    if file_name.contains("{list}") {
        for (name, list) in &lists {
            write(settings, &file_name.replace("{list}", &sanitize_string(name)), list)?;
        }
        return Ok(());
    }
    for (i, (name, _)) in lists.iter().enumerate() {
        file_name = file_name.replace(&format!("{{list[{i}]}}"), &sanitize_string(name));
    }
    write(settings, &file_name, &songs.iter().collect::<Vec<_>>())
}
