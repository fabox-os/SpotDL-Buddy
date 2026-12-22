//! Reading and writing audio tags, laid out like the Python (mutagen) version.
use crate::lyrics::{is_lrc, parse_lrc, remove_lrc};
use crate::song::Song;
use anyhow::{Context, Result};
use base64::Engine;
use id3::frame::{Comment, ExtendedText, Lyrics, Picture, PictureType, Popularimeter, SynchronisedLyrics};
use id3::{Frame, TagLike};
use lofty::config::WriteOptions;
use lofty::file::AudioFile;
use std::path::Path;

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase()
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn some(v: &Option<String>) -> Option<&str> {
    v.as_deref().filter(|s| !s.is_empty())
}

pub fn embed(path: &Path, song: &Song, separator: &str, skip_art: bool) -> Result<()> {
    let cover = match some(&song.cover_url) {
        Some(url) if !skip_art => crate::net::bytes(url).map_err(|e| log::warn!("No cover art: {e}")).ok(),
        _ => None,
    };
    let album_artist = some(&song.album_artist).unwrap_or(&song.artist);
    let genre = song.genres.as_ref().and_then(|g| g.first()).filter(|g| !g.is_empty()).map(|g| title_case(g));
    match ext(path).as_str() {
        "mp3" | "wav" => embed_id3(path, song, separator, album_artist, genre, cover),
        "m4a" => embed_m4a(path, song, album_artist, genre, cover),
        _ => embed_vorbis(path, song, album_artist, genre, cover),
    }
}

fn embed_id3(
    path: &Path,
    song: &Song,
    separator: &str,
    album_artist: &str,
    genre: Option<String>,
    cover: Option<Vec<u8>>,
) -> Result<()> {
    let wav = ext(path) == "wav";
    let mut tag = id3::Tag::new();
    let pair = |a: Option<i64>, b: Option<i64>| match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}/{b}")),
        (Some(a), None) => Some(a.to_string()),
        _ => None,
    };
    let mut set = |id: &str, value: Option<&str>| {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            tag.set_text(id, v);
        }
    };
    set("TIT2", Some(&song.name));
    set("TPE1", Some(&song.artists.join(separator)));
    set("TPE2", Some(album_artist));
    set("TALB", some(&song.album_name));
    set("TCON", genre.as_deref());
    set("TDRC", some(&song.date));
    set(if wav { "TCOM" } else { "TENC" }, some(&song.publisher));
    set("TCOP", some(&song.copyright_text));
    set("TSRC", some(&song.isrc));
    set("TRCK", pair(song.track_number, song.tracks_count).as_deref());
    set("TPOS", pair(song.disc_number, song.disc_count).as_deref());
    set("TYER", song.year.map(|y| y.to_string()).as_deref());
    if !song.url.is_empty() {
        tag.add_frame(Frame::link("WOAS", song.url.clone()));
    }
    if let Some(url) = some(&song.download_url) {
        tag.add_frame(Comment { lang: "XXX".into(), description: String::new(), text: url.into() });
    }
    if let Some(p) = song.popularity.filter(|p| *p > 0) {
        if wav {
            tag.add_frame(ExtendedText { description: "Spotify Popularity".into(), value: p.to_string() });
        } else {
            tag.add_frame(Popularimeter { user: String::new(), rating: (p * 255 / 100).min(255) as u8, counter: 0 });
        }
    }
    if let Some(data) = cover {
        tag.add_frame(Picture {
            mime_type: "image/jpeg".into(),
            picture_type: PictureType::CoverFront,
            description: "Cover".into(),
            data,
        });
    }
    if let Some(lyrics) = some(&song.lyrics) {
        let synced = is_lrc(lyrics);
        let text = if synced { remove_lrc(lyrics) } else { lyrics.to_string() };
        tag.add_frame(Lyrics { lang: "XXX".into(), description: String::new(), text });
        if synced {
            tag.add_frame(SynchronisedLyrics {
                lang: "XXX".into(),
                timestamp_format: id3::frame::TimestampFormat::Ms,
                content_type: id3::frame::SynchronisedLyricsType::Lyrics,
                description: String::new(),
                content: parse_lrc(lyrics),
            });
        }
    }
    tag.write_to_path(path, id3::Version::Id3v23)?;
    Ok(())
}

fn embed_m4a(path: &Path, song: &Song, album_artist: &str, genre: Option<String>, cover: Option<Vec<u8>>) -> Result<()> {
    use mp4ameta::{AdvisoryRating, Data, FreeformIdent, Img, Tag};
    let mut tag = Tag::read_from_path(path).context("Unable to load file.")?;
    tag.set_title(song.name.clone());
    tag.set_artists(song.artists.clone());
    tag.set_album_artist(album_artist);
    if let Some(v) = some(&song.date) {
        tag.set_year(v);
    }
    if let Some(v) = some(&song.publisher) {
        tag.set_encoder(v);
    }
    if let Some(v) = some(&song.album_name) {
        tag.set_album(v);
    }
    if let Some(v) = genre {
        tag.set_genre(v);
    }
    if let Some(v) = some(&song.copyright_text) {
        tag.set_copyright(v);
    }
    if let Some(v) = some(&song.download_url) {
        tag.set_comment(v);
    }
    if let Some(n) = song.track_number {
        tag.set_track(n as u16, song.tracks_count.unwrap_or(0) as u16);
    }
    if let Some(n) = song.disc_number {
        tag.set_disc(n as u16, song.disc_count.unwrap_or(0) as u16);
    }
    tag.set_advisory_rating(if song.explicit == Some(true) { AdvisoryRating::Explicit } else { AdvisoryRating::Clean });
    tag.set_data(FreeformIdent::new("spotdl", "WOAS"), Data::Utf8(song.url.clone()));
    if let Some(v) = some(&song.isrc) {
        tag.set_data(FreeformIdent::new("spotdl", "ISRC"), Data::Utf8(v.into()));
    }
    if let Some(data) = cover {
        tag.set_artwork(Img::jpeg(data));
    }
    if let Some(v) = some(&song.lyrics) {
        tag.set_lyrics(v);
    }
    tag.write_to_path(path)?;
    Ok(())
}

/// FLAC block / OGG picture comment.
fn flac_picture(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut put = |b: &[u8]| {
        out.extend((b.len() as u32).to_be_bytes());
        out.extend(b);
    };
    put(b"image/jpeg");
    put(b"Cover");
    let mut head = 3u32.to_be_bytes().to_vec();
    head.append(&mut out);
    head.extend([0u8; 16]);
    head.extend((data.len() as u32).to_be_bytes());
    head.extend(data);
    head
}

fn embed_vorbis(path: &Path, song: &Song, album_artist: &str, genre: Option<String>, cover: Option<Vec<u8>>) -> Result<()> {
    use lofty::ogg::{OggPictureStorage, VorbisComments};

    let num = |n: Option<i64>| n.map(|n| n.to_string());
    let mut comments = VorbisComments::default();
    let fields = [
        ("TITLE", Some(song.name.clone())),
        ("ALBUMARTIST", Some(album_artist.to_string())),
        ("DATE", song.date.clone()),
        ("ENCODEDBY", song.publisher.clone()),
        ("ALBUM", song.album_name.clone()),
        ("GENRE", genre),
        ("COPYRIGHT", song.copyright_text.clone()),
        ("COMMENT", song.download_url.clone()),
        ("DISCNUMBER", num(song.disc_number)),
        ("DISCTOTAL", num(song.disc_count)),
        ("TRACKTOTAL", num(song.tracks_count)),
        ("TRACKNUMBER", num(song.track_number)),
        ("WOAS", Some(song.url.clone())),
        ("ISRC", song.isrc.clone()),
        ("LYRICS", song.lyrics.clone()),
    ];
    for artist in &song.artists {
        comments.push("ARTIST".to_string(), artist.clone());
    }
    for (key, value) in fields {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            comments.push(key.to_string(), v);
        }
    }

    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let options = lofty::config::ParseOptions::new();
    match ext(path).as_str() {
        "flac" => {
            let mut flac = lofty::flac::FlacFile::read_from(&mut file, options).context("Unable to load file.")?;
            if let Some(data) = cover {
                let picture = lofty::picture::Picture::new_unchecked(
                    lofty::picture::PictureType::CoverFront,
                    Some(lofty::picture::MimeType::Jpeg),
                    Some("Cover".into()),
                    data,
                );
                while !flac.pictures().is_empty() {
                    flac.remove_picture(0);
                }
                flac.insert_picture(picture, None)?;
            }
            flac.set_vorbis_comments(comments);
            flac.save_to_path(path, WriteOptions::default())?;
        }
        _ => {
            if let Some(data) = cover {
                let encoded = base64::engine::general_purpose::STANDARD.encode(flac_picture(&data));
                comments.push("METADATA_BLOCK_PICTURE".to_string(), encoded);
            }
            use lofty::tag::TagExt;
            comments.save_to_path(path, WriteOptions::default())?;
        }
    }
    Ok(())
}

pub struct FileMeta {
    pub song: Song,
    pub has_art: bool,
}

/// Read back what `embed` wrote. `None` if the file has no tags.
pub fn read(path: &Path, separator: &str) -> Result<Option<FileMeta>> {
    let mut song = Song::default();
    let has_art;
    let split = |s: &str| -> Vec<String> { s.split(separator).map(str::to_string).collect() };
    match ext(path).as_str() {
        "mp3" | "wav" => {
            let Ok(tag) = id3::Tag::read_from_path(path) else { return Ok(None) };
            let text = |id: &str| tag.get(id).and_then(|f| f.content().text()).map(str::to_string);
            song.name = text("TIT2").unwrap_or_default();
            song.artists = text("TPE1").map(|a| split(&a.replace('\0', separator))).unwrap_or_default();
            song.album_name = text("TALB");
            song.album_artist = text("TPE2");
            song.genres = text("TCON").map(|g| vec![g]);
            song.date = tag.date_recorded().map(|d| d.to_string()).or_else(|| text("TDRC"));
            song.year = song.date.as_deref().or(text("TYER").as_deref()).and_then(|d| d.get(..4)?.parse().ok());
            let pair = |id: &str| {
                let v = text(id).unwrap_or_default();
                let mut it = v.split('/').map(|p| p.parse::<i64>().ok());
                (it.next().flatten(), it.next().flatten())
            };
            (song.track_number, song.tracks_count) = pair("TRCK");
            (song.disc_number, song.disc_count) = pair("TPOS");
            song.publisher = text("TENC");
            song.copyright_text = text("TCOP");
            song.isrc = text("TSRC");
            song.url = tag.get("WOAS").and_then(|f| f.content().link()).unwrap_or_default().to_string();
            song.download_url = tag.comments().next().map(|c| c.text.clone());
            song.lyrics = tag.lyrics().next().map(|l| l.text.clone());
            has_art = tag.pictures().next().is_some();
        }
        "m4a" => {
            use mp4ameta::{FreeformIdent, Tag};
            let tag = Tag::read_from_path(path)?;
            let free = |name| tag.strings_of(&FreeformIdent::new("spotdl", name)).next().map(str::to_string);
            song.name = tag.title().unwrap_or_default().into();
            song.artists = tag.artists().map(str::to_string).collect();
            song.album_name = tag.album().map(str::to_string);
            song.album_artist = tag.album_artist().map(str::to_string);
            song.genres = tag.genre().map(|g| vec![g.to_string()]);
            song.date = tag.year().map(str::to_string);
            song.year = song.date.as_deref().and_then(|d| d.get(..4)?.parse().ok());
            song.track_number = tag.track_number().map(i64::from);
            song.tracks_count = tag.total_tracks().map(i64::from);
            song.disc_number = tag.disc_number().map(i64::from);
            song.disc_count = tag.total_discs().map(i64::from);
            song.publisher = tag.encoder().map(str::to_string);
            song.copyright_text = tag.copyright().map(str::to_string);
            song.download_url = tag.comment().map(str::to_string);
            song.lyrics = tag.lyrics().map(str::to_string);
            song.url = free("WOAS").unwrap_or_default();
            song.isrc = free("ISRC");
            has_art = tag.artwork().is_some();
        }
        _ => {
            use lofty::ogg::VorbisComments;
            let mut file = std::fs::File::open(path)?;
            let options = lofty::config::ParseOptions::new();
            let (comments, pictures): (VorbisComments, bool) = match ext(path).as_str() {
                "flac" => {
                    let f = lofty::flac::FlacFile::read_from(&mut file, options)?;
                    (f.vorbis_comments().cloned().unwrap_or_default(), !f.pictures().is_empty())
                }
                "opus" => (lofty::ogg::OpusFile::read_from(&mut file, options)?.vorbis_comments().clone(), false),
                _ => (lofty::ogg::VorbisFile::read_from(&mut file, options)?.vorbis_comments().clone(), false),
            };
            let get = |k: &str| comments.get(k).map(str::to_string);
            let int = |k: &str| get(k).and_then(|v| v.parse().ok());
            song.name = get("TITLE").unwrap_or_default();
            song.artists = comments.get_all("ARTIST").map(str::to_string).collect();
            song.album_name = get("ALBUM");
            song.album_artist = get("ALBUMARTIST");
            song.genres = get("GENRE").map(|g| vec![g]);
            song.date = get("DATE");
            song.year = song.date.as_deref().and_then(|d| d.get(..4)?.parse().ok());
            song.track_number = int("TRACKNUMBER");
            song.tracks_count = int("TRACKTOTAL");
            song.disc_number = int("DISCNUMBER");
            song.disc_count = int("DISCTOTAL");
            song.publisher = get("ENCODEDBY");
            song.copyright_text = get("COPYRIGHT");
            song.download_url = get("COMMENT");
            song.lyrics = get("LYRICS");
            song.url = get("WOAS").unwrap_or_default();
            song.isrc = get("ISRC");
            use lofty::ogg::OggPictureStorage;
            has_art = pictures || !comments.pictures().is_empty() || get("METADATA_BLOCK_PICTURE").is_some();
        }
    }
    song.artist = song.artists.first().cloned().unwrap_or_default();
    if song.name.is_empty() && song.artists.is_empty() && song.url.is_empty() {
        return Ok(None);
    }
    Ok(Some(FileMeta { song, has_art }))
}
