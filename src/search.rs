//! Turning queries into songs.
use crate::config::Settings;
use crate::song::Song;
use crate::spotify::{SongList, Spotify};
use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Run `f` over `items` on up to `threads` threads, keeping the order.
pub fn par_map<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let out: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, 64).min(items.len().max(1)) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(i) else { break };
                let result = f(item);
                *out[i].lock().unwrap() = Some(result);
            });
        }
    });
    out.into_iter().filter_map(|m| m.into_inner().unwrap()).collect()
}

fn is_media_link(s: &str) -> bool {
    ["watch?v=", "youtu.be/", "soundcloud.com/", "bandcamp.com/"].iter().any(|p| s.contains(p))
}

/// Song list of a YouTube (Music) playlist or album, via yt-dlp.
fn ytm_list(settings: &Settings, url: &str) -> Result<SongList> {
    let info = crate::ytdlp::info(settings, url, true)?;
    let title = info["title"].as_str().unwrap_or_default();
    let is_album = url.contains("?list=OLAK5uy_");
    let name = title.strip_prefix("Album - ").unwrap_or(title).to_string();
    let songs: Vec<Song> = info["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e["id"].as_str()?;
            let title = e["title"].as_str()?;
            if title == "[Deleted video]" || title == "[Private video]" {
                return None;
            }
            let channel = e["channel"].as_str().or(e["uploader"].as_str()).unwrap_or_default();
            let artist = channel.trim_end_matches(" - Topic").to_string();
            Some(Song {
                name: title.to_string(),
                artists: if artist.is_empty() { Vec::new() } else { vec![artist.clone()] },
                artist,
                album_name: is_album.then(|| name.clone()),
                duration: e["duration"].as_f64().map(|d| d as i64),
                download_url: Some(format!("https://music.youtube.com/watch?v={id}")),
                ..Default::default()
            })
        })
        .collect();
    Ok(SongList { name, url: url.into(), songs, ..Default::default() })
}

fn apply_list(settings: &Settings, list: SongList, is_playlist: bool, songs: &mut Vec<Song>) {
    log::info!("Found {} songs in {}", list.songs.len(), list.name);
    let length = list.songs.len() as i64;
    for mut song in list.songs {
        song.list_name = Some(list.name.clone());
        song.list_url = Some(list.url.clone());
        song.list_length = Some(length);
        if settings.playlist_numbering || settings.playlist_retain_track_cover {
            song.track_number = song.list_position;
            song.tracks_count = Some(length);
            song.album_name = Some(list.name.clone());
            song.disc_number = Some(1);
            song.disc_count = Some(1);
            if is_playlist {
                song.album_artist = Some(list.author_name.clone());
                if settings.playlist_numbering && !list.cover_url.is_empty() {
                    song.cover_url = Some(list.cover_url.clone());
                }
            }
        }
        songs.push(song);
    }
}

fn process(settings: &Settings, spotify: &Spotify, request: &str, songs: &mut Vec<Song>) -> Result<()> {
    let request = Regex::new(r"/intl-\w+/")?.replace_all(request.trim(), "/").into_owned();
    let request = request.as_str();
    log::info!("Processing query: {request}");
    let mut lists: Vec<(SongList, bool)> = Vec::new();
    let spotify_url = request.contains("open.spotify.com");

    if is_media_link(request) && spotify_url && request.contains("track") && request.contains('|') {
        let (media, track) = request.split_once('|').unwrap();
        if !is_media_link(media) || !track.contains("spotify") {
            bail!("Incorrect format used, please use \"YouTubeURL|SpotifyURL\"");
        }
        songs.push(Song { url: track.into(), download_url: Some(media.into()), ..Default::default() });
    } else if request.contains("music.youtube.com/watch?v") {
        let info = crate::ytdlp::info(settings, request, false)?;
        let title = info["title"].as_str().context("Could not get metadata for YouTube Music link")?;
        let artist = info["artists"][0]
            .as_str()
            .or(info["channel"].as_str())
            .unwrap_or_default()
            .trim_end_matches(" - Topic")
            .to_string();
        let mut song = spotify.song_from_search(&format!("{artist} - {title}"))?;
        if settings.ytm_data {
            song.name = title.into();
            song.artist = artist.clone();
            song.artists = vec![artist];
            song.duration = info["duration"].as_f64().map(|d| d as i64);
        }
        song.download_url = Some(request.into());
        songs.push(song);
    } else if request.contains("youtube.com/playlist?list=") || request.contains("youtube.com/browse/VLPL") {
        let request = request
            .replace("https://www.youtube.com/", "https://music.youtube.com/")
            .replace("https://youtube.com/", "https://music.youtube.com/");
        match request.split_once('|') {
            None => lists.push((ytm_list(settings, &request)?, !request.contains("OLAK5uy_"))),
            Some((yt, sp)) => {
                let album = sp.contains("/album/") && yt.contains("?list=OLAK5uy_");
                let playlist = sp.contains("/playlist/") && (yt.contains("?list=PL") || yt.contains("browse/VLPL"));
                if !album && !playlist {
                    bail!("URLs are not of the same type, use \"YouTubeMusicURL|SpotifyURL\" for playlists or albums.");
                }
                let mut yt_list = ytm_list(settings, yt)?;
                let mut sp_list = if album { spotify.album(sp)? } else { spotify.playlist(sp)? };
                if yt_list.songs.len() != sp_list.songs.len() {
                    bail!(
                        "The YouTube Music ({}) and Spotify ({}) lists have different lengths.",
                        yt_list.songs.len(),
                        sp_list.songs.len()
                    );
                }
                if settings.ytm_data {
                    for (a, b) in yt_list.songs.iter_mut().zip(&sp_list.songs) {
                        a.url = b.url.clone();
                    }
                    lists.push((yt_list, playlist));
                } else {
                    for (a, b) in sp_list.songs.iter_mut().zip(&yt_list.songs) {
                        a.download_url = b.download_url.clone();
                    }
                    lists.push((sp_list, playlist));
                }
            }
        }
    } else if spotify_url && request.contains("/track/") {
        songs.push(spotify.track(request)?);
    } else if request.contains("https://spotify.link/") {
        let full = crate::net::get(request).call()?.get_url().to_string();
        if full.contains("spotify.link") {
            bail!("Could not resolve {request}");
        }
        return process(settings, spotify, &full, songs);
    } else if spotify_url && request.contains("/playlist/") {
        lists.push((spotify.playlist(request)?, true));
    } else if spotify_url && request.contains("/album/") {
        lists.push((spotify.album(request)?, false));
    } else if spotify_url && request.contains("/artist/") {
        lists.push((spotify.artist(request)?, false));
    } else if spotify_url && request.contains("/user/") {
        lists.extend(spotify.user_playlists(Some(request), false)?.into_iter().map(|l| (l, true)));
    } else if request.contains("album:") {
        lists.push((spotify.list_from_search("album", request)?, false));
    } else if request.contains("playlist:") {
        lists.push((spotify.list_from_search("playlist", request)?, true));
    } else if request.contains("artist:") {
        lists.push((spotify.list_from_search("artist", request)?, false));
    } else if request == "saved" {
        lists.push((spotify.saved()?, false));
    } else if request == "all-user-playlists" || request == "all-saved-playlists" {
        let saved = request == "all-saved-playlists";
        lists.extend(spotify.user_playlists(None, saved)?.into_iter().map(|l| (l, true)));
    } else if request == "all-user-followed-artists" {
        lists.extend(spotify.followed_artists()?.into_iter().map(|l| (l, false)));
    } else if request == "all-user-saved-albums" {
        lists.extend(spotify.saved_albums()?.into_iter().map(|l| (l, false)));
    } else if request.ends_with(".spotdl") {
        let data: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(request)?)?;
        let entries = if data.is_array() { data } else { data["songs"].clone() };
        songs.extend(serde_json::from_value::<Vec<Song>>(entries).context("invalid .spotdl file")?);
    } else {
        songs.push(spotify.song_from_search(request)?);
    }

    for (list, is_playlist) in lists {
        apply_list(settings, list, is_playlist, songs);
    }
    Ok(())
}

/// What a window shows for the text of its search field: a link or command, or else a search.
pub fn find(settings: &Settings, spotify: &Spotify, query: &str) -> Result<Vec<Song>> {
    let is_query = query.contains("://")
        || query.contains(':')
        || query.ends_with(".spotdl")
        || query == "saved"
        || query.starts_with("all-");
    if is_query {
        get_simple_songs(settings, spotify, &[query.to_string()])
    } else {
        spotify.search_everything(query)
    }
}

pub fn get_simple_songs(settings: &Settings, spotify: &Spotify, query: &[String]) -> Result<Vec<Song>> {
    let mut songs = Vec::new();
    for request in query {
        process(settings, spotify, request, &mut songs)?;
    }
    let found = songs.len();
    if let Some(ignore) = settings.ignore_albums.as_ref().filter(|i| !i.is_empty()) {
        songs.retain(|s| {
            let album = s.album_name.clone().unwrap_or_default().to_lowercase();
            ignore.iter().all(|k| !album.contains(&k.to_lowercase()))
        });
    }
    if let Some(kind) = &settings.album_type {
        songs.retain(|s| s.album_type.as_ref() == Some(kind));
    }
    if found != songs.len() {
        log::info!("Skipped {} songs (album filters)", found - songs.len());
    }
    Ok(songs)
}

/// Fill in missing metadata from Spotify.
pub fn reinit_song(spotify: &Spotify, song: &Song) -> Result<Song> {
    // without the API a second lookup returns what an album listing already gave, one song at a time
    let complete = !song.url.is_empty()
        && song.album_id.is_some()
        && song.album_artist.is_some()
        && song.date.is_some()
        && song.track_number.is_some()
        && song.tracks_count.is_some()
        && song.disc_count.is_some()
        && song.publisher.is_some()
        && song.cover_url.is_some();
    if !spotify.official && complete {
        return Ok(song.clone());
    }
    let fresh = if !song.url.is_empty() {
        spotify.track(&song.url)?
    } else if let Some(id) = song.song_id.as_deref().filter(|i| !i.is_empty()) {
        spotify.track(&format!("https://open.spotify.com/track/{id}"))?
    } else if !song.name.is_empty() && !song.artist.is_empty() {
        spotify.song_from_search(&format!("{} - {}", song.artist, song.name))?
    } else {
        bail!("Song object is missing required data to be reinitialized");
    };
    Ok(song.merged_with(&fresh))
}

pub fn parse_query(settings: &Settings, spotify: &Spotify, query: &[String]) -> Result<Vec<Song>> {
    let songs = get_simple_songs(settings, spotify, query)?;
    Ok(par_map(&songs, settings.threads, |song| {
        reinit_song(spotify, song)
            .map_err(|e| log::error!("{} generated an exception: {e}", song.display_name()))
            .ok()
    })
    .into_iter()
    .flatten()
    .collect())
}

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

/// Songs already present in the output directory, keyed by Spotify URL.
pub fn gather_known_songs(spotify: &Spotify, output: &str, format: &str) -> HashMap<String, Vec<PathBuf>> {
    let base = output.split('{').next().unwrap_or_default();
    let mut paths = Vec::new();
    walk(Path::new(if base.is_empty() { "." } else { base }), format, &mut paths);
    let mut known: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for path in paths {
        let meta = crate::metadata::read(&path, "/").ok().flatten();
        let url = match meta.map(|m| m.song.url).filter(|u| !u.is_empty()) {
            Some(u) => u,
            None => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                match spotify.search_tracks(&stem) {
                    Ok(r) if !r.is_empty() && !r[0].url.is_empty() => r[0].url.clone(),
                    _ => continue,
                }
            }
        };
        known.entry(url).or_default().push(path);
    }
    known
}
