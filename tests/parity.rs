//! Expectations taken from the Python test suite.
use serde_json::json;
use spotdl::formatter::{create_file_name, create_song_title, parse_duration, sanitize_string, slugify};
use spotdl::matching::{order_results, score};
use spotdl::song::{SearchResult, Song};
use std::path::Path;

fn song(v: serde_json::Value) -> Song {
    serde_json::from_value(v).unwrap()
}

#[test]
fn titles_and_sanitizing() {
    let artists = vec!["artist1".to_string(), "artist2".to_string()];
    assert_eq!(create_song_title("title", &artists), "artist1, artist2 - title");
    assert_eq!(create_song_title("title", &[]), "title");
    assert_eq!(sanitize_string("test/?\\*|<>"), "test");
    assert_eq!(sanitize_string("test\" and :"), "test' and -");
    assert_eq!(parse_duration("3:16"), 196.0);
    assert_eq!(parse_duration("25:59:59"), 93599.0);
    assert_eq!(parse_duration("likes"), 0.0);
    assert_eq!(slugify("Don't Stop, 1,000 A$AP"), "dont-stop-1000-a$ap");
}

#[test]
fn file_names() {
    let s = song(json!({
        "name": "Ropes", "artists": ["Dirty Palm", "Chandler Jewels"], "artist": "Dirty Palm",
        "isrc": "GB2LD2110301", "year": "2021", "duration": 188.0,
        "url": "u", "list_position": 5, "list_name": "test", "list_length": 11
    }));
    let name = |t: &str| create_file_name(&s, t, "mp3", None, None).unwrap();
    assert_eq!(name("test"), Path::new("test/Dirty Palm, Chandler Jewels - Ropes.mp3"));
    assert_eq!(name("{title} - {artist}"), Path::new("Ropes - Dirty Palm.mp3"));
    assert_eq!(name("{isrc}/"), Path::new("GB2LD2110301/Dirty Palm, Chandler Jewels - Ropes.mp3"));
    assert_eq!(name("{isrc}"), Path::new("GB2LD2110301.mp3"));
    assert_eq!(name("{isrc}.../...{title} - {artist}..."), Path::new("GB2LD2110301/Ropes - Dirty Palm....mp3"));
    assert_eq!(name("{list-position}/{list-length} {title} - {artist}"), Path::new("05/11 Ropes - Dirty Palm.mp3"));
}

#[test]
fn restricted_file_names() {
    let s = song(json!({"name": "Crazy - Nôze Remix - Extended Club Version", "artists": ["Ornette"], "artist": "Ornette"}));
    let name = |r| create_file_name(&s, "{artist} - {title}", "mp3", r, None).unwrap();
    assert_eq!(name(Some("strict")), Path::new("Ornette-Crazy-Noze_Remix-Extended_Club_Version.mp3"));
    assert_eq!(name(None), Path::new("Ornette - Crazy - Nôze Remix - Extended Club Version.mp3"));
}

fn pair(name: &str, artists: &[&str], result: &str, result_artists: &[&str]) -> (Song, SearchResult) {
    let s = song(json!({"name": name, "artists": artists, "artist": artists[0], "album_name": name, "duration": 107}));
    let r = SearchResult {
        source: "YouTubeMusic".into(),
        url: "u".into(),
        verified: true,
        name: result.into(),
        duration: 108.0,
        artists: result_artists.iter().map(|s| s.to_string()).collect(),
        author: result_artists[0].into(),
        ..Default::default()
    };
    (s, r)
}

#[test]
fn matching() {
    let (s, r) = pair("Wasted", &["LUCO", "Alice Gray"], "Wasted (feat. Alice Gray)", &["LUCO"]);
    assert!(score(&s, &r, None).unwrap() > 85.0);
    let (s, r) = pair("Wasted", &["LUCO", "Alice Gray"], "Wasted", &["LUCA"]);
    assert!(score(&s, &r, None).is_none(), "different artist must be rejected");
    let (s, r) = pair("Down", &["Jay Sean"], "Completely Different", &["Jay Sean"]);
    assert!(score(&s, &r, None).is_none());
    let (s, good) = pair("Down", &["Jay Sean"], "Down", &["Jay Sean"]);
    let (_, remix) = pair("Down", &["Jay Sean"], "Down (Remix)", &["Jay Sean"]);
    assert_eq!(order_results(&[remix, good], &s, None)[0].0.name, "Down");
}

#[test]
fn spotdl_files_round_trip() {
    let s = song(json!({"name": null, "artists": null, "url": "x", "year": "1987", "duration": 12.7}));
    assert_eq!((s.year, s.duration, s.name.as_str()), (Some(1987), Some(12), ""));
    let merged = s.merged_with(&song(json!({"name": "n", "year": 2000, "artists": ["a"]})));
    assert_eq!((merged.name.as_str(), merged.year, merged.artists.len()), ("n", Some(1987), 1));
}

#[test]
fn metadata_round_trip() {
    if spotdl::ffmpeg::which("ffmpeg").is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("spotdl-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let s = song(json!({
        "name": "Title", "artists": ["A", "B"], "artist": "A", "album_name": "Album", "album_artist": "A",
        "genres": ["indie pop"], "track_number": 3, "tracks_count": 9, "disc_number": 1, "disc_count": 2,
        "date": "2020-05-06", "year": 2020, "url": "https://open.spotify.com/track/abc", "isrc": "GBXXX0000001",
        "publisher": "Label", "download_url": "https://youtu.be/x", "lyrics": "[00:01.00]hello\n[00:02.50]world"
    }));
    for format in spotdl::config::FORMATS {
        let file = dir.join(format!("t.{format}"));
        let status = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=duration=1"])
            .arg(&file)
            .status()
            .unwrap();
        assert!(status.success(), "{format}");
        spotdl::metadata::embed(&file, &s, "/", true).unwrap_or_else(|e| panic!("{format}: {e:#}"));
        let got = spotdl::metadata::read(&file, "/").unwrap().expect(format).song;
        assert_eq!(got.name, "Title", "{format}");
        assert_eq!(got.artists, ["A", "B"], "{format}");
        assert_eq!(got.url, s.url, "{format}");
        assert_eq!(got.track_number, Some(3), "{format}");
        assert_eq!(got.album_name.as_deref(), Some("Album"), "{format}");
        assert!(got.lyrics.is_some(), "{format}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
