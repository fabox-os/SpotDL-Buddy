//! Spotify metadata the way the original command line gets it without an API key: the queries of the
//! web player, made with the anonymous token of a public embed page.
//!
//! The API is private. When Spotify changes a query the ids below stop working and callers fall back
//! to the public pages.
use crate::net;
use crate::song::Song;
use crate::spotify::SongList;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ENDPOINT: &str = "https://api-partner.spotify.com/pathfinder/v2/query";

// ids of the persisted queries, as found in the web player in December 2026
const GET_TRACK: (&str, &str) = ("getTrack", "e7b1bf4e95cb3d733d48b442f93006e9712fd504e8b88d7a82e6e3bac9306a6b");
const GET_ALBUM: (&str, &str) = ("getAlbum", "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f");
const PLAYLIST: (&str, &str) = ("fetchPlaylist", "5c94045b048151be305a86df3e5c339309cbe07082e2f7975dbf14b055b06e6b");
const ARTIST: (&str, &str) = ("queryArtistOverview", "eafb1620d783ece118e72fbfede2b0064483e029d3c1aafafa1c2de0e25a89e7");
const SEARCH_TRACKS: (&str, &str) =
    ("assistedCurationSearch", "f78953bf9207d73493c27284103f5aeb6e728876d5793851bf79bc706127ff70");
/// First page of every album looked up, so its tracks don't ask for it again.
static ALBUMS: Mutex<BTreeMap<String, Value>> = Mutex::new(BTreeMap::new());

/// Kept between queries so they share connections; rebuilt if the proxy changes.
static AGENT: Mutex<Option<(Option<String>, ureq::Agent)>> = Mutex::new(None);

fn agent() -> ureq::Agent {
    let mut cached = AGENT.lock().unwrap();
    let proxy = net::proxy();
    match cached.as_ref() {
        Some((used, agent)) if *used == proxy => agent.clone(),
        _ => cached.insert((proxy, net::agent())).1.clone(),
    }
}

static TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// The anonymous token every public embed page carries, kept for half an hour.
fn token() -> Result<String> {
    let mut cached = TOKEN.lock().unwrap();
    if let Some((token, since)) = cached.as_ref() {
        if since.elapsed() < Duration::from_secs(1800) {
            return Ok(token.clone());
        }
    }
    let html = net::text("https://open.spotify.com/embed/track/4cOdK2wGLETKBW3PvgPWqT")?;
    let start = "<script id=\"__NEXT_DATA__\" type=\"application/json\">";
    let body = html.split(start).nth(1).and_then(|r| r.split("</script>").next());
    let data: Value = serde_json::from_str(body.context("unexpected Spotify embed page")?)?;
    let token = data["props"]["pageProps"]["state"]["settings"]["session"]["accessToken"]
        .as_str()
        .context("the embed page has no token")?
        .to_string();
    *cached = Some((token.clone(), Instant::now()));
    Ok(token)
}

fn query((operation, hash): (&str, &str), variables: Value) -> Result<Value> {
    let body = json!({
        "operationName": operation,
        "variables": variables,
        "extensions": {"persistedQuery": {"version": 1, "sha256Hash": hash}},
    });
    let authorization = format!("Bearer {}", token()?);
    let mut attempts = 0;
    let mut reply: Value = loop {
        let response = agent()
            .post(ENDPOINT)
            .set("User-Agent", net::UA)
            .set("Authorization", &authorization)
            .set("App-Platform", "WebPlayer")
            .set("Accept", "application/json")
            .send_json(&body);
        match response {
            Ok(r) => break r.into_json()?,
            // asked to slow down: wait as told, within reason
            Err(ureq::Error::Status(429, r)) if attempts < 3 => {
                attempts += 1;
                let wait = r.header("Retry-After").and_then(|w| w.parse().ok()).unwrap_or(2u64);
                std::thread::sleep(Duration::from_secs(wait.clamp(1, 10)));
            }
            Err(ureq::Error::Status(code, r)) => {
                let text = r.into_string().unwrap_or_default();
                bail!("Spotify {operation}: HTTP {code} {}", text.chars().take(300).collect::<String>());
            }
            Err(e) => return Err(e.into()),
        }
    };
    if reply["data"].is_null() {
        return Err(anyhow!("Spotify {operation}: {}", reply["errors"][0]["message"]));
    }
    Ok(reply["data"].take())
}

fn s(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn id_in(uri: &Value) -> Option<String> {
    s(uri).map(|u| crate::spotify::id_of(&u))
}

fn check(id: &str) -> Result<()> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!("Invalid Spotify id: {id}");
    }
    Ok(())
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v["items"].as_array().into_iter().flatten()
}

fn artist_names(list: &Value) -> Vec<String> {
    items(list).filter_map(|a| s(&a["profile"]["name"])).collect()
}

fn cover(sources: &Value) -> Option<String> {
    sources.as_array()?.iter().max_by_key(|i| i["width"].as_u64().unwrap_or(0)).and_then(|i| s(&i["url"]))
}

/// The album fields every track of it shares.
fn set_album(song: &mut Song, album: &Value) {
    song.album_name = s(&album["name"]).or(song.album_name.take());
    song.album_id = id_in(&album["uri"]).or(song.album_id.take());
    song.album_artist = artist_names(&album["artists"]).into_iter().next().or(song.album_artist.take());
    song.album_type = s(&album["type"]).map(|t| t.to_lowercase());
    song.date = s(&album["date"]["isoString"]).map(|d| d.chars().take(10).collect());
    song.year = song.date.as_deref().and_then(|d| d.get(..4)?.parse().ok()).or_else(|| album["date"]["year"].as_i64());
    song.cover_url = cover(&album["coverArt"]["sources"]).or(song.cover_url.take());
    song.publisher = s(&album["label"]);
    song.copyright_text = s(&album["copyright"]["items"][0]["text"]);
    let tracks = if album["tracksV2"].is_null() { &album["tracks"] } else { &album["tracksV2"] };
    song.tracks_count = tracks["totalCount"].as_i64();
    song.disc_count = album["discs"]["totalCount"].as_i64();
}

/// A song from any of the track shapes the queries return.
fn basic_song(t: &Value) -> Option<Song> {
    let name = s(&t["name"])?;
    let id = id_in(&t["uri"]).or_else(|| s(&t["id"]))?;
    let mut artists = artist_names(&t["artists"]);
    if artists.is_empty() {
        artists = artist_names(&t["firstArtist"]);
        artists.extend(artist_names(&t["otherArtists"]));
    }
    let duration = t["duration"]["totalMilliseconds"].as_i64().or_else(|| t["trackDuration"]["totalMilliseconds"].as_i64());
    let first = if t["artists"].is_null() { &t["firstArtist"] } else { &t["artists"] };
    Some(Song {
        name,
        artist: artists.first().cloned().unwrap_or_default(),
        artist_id: id_in(&first["items"][0]["uri"]),
        artists,
        duration: duration.map(|d| d / 1000),
        track_number: t["trackNumber"].as_i64(),
        disc_number: t["discNumber"].as_i64(),
        explicit: s(&t["contentRating"]["label"]).map(|l| l == "EXPLICIT"),
        url: format!("https://open.spotify.com/track/{id}"),
        song_id: Some(id),
        popularity: None,
        ..Default::default()
    })
}

pub fn track(id: &str) -> Result<Song> {
    check(id)?;
    let data = query(GET_TRACK, json!({"uri": format!("spotify:track:{id}")}))?;
    let t = &data["trackUnion"];
    let mut song = basic_song(t).context("Track no longer exists")?;
    let album = &t["albumOfTrack"];
    set_album(&mut song, album);
    // the album query has what the track query leaves out: label, disc count, album artist
    if let Some(album_id) = song.album_id.clone() {
        match album_page(&album_id, 0) {
            Ok(data) => set_album(&mut song, &data["albumUnion"]),
            Err(e) => log::debug!("{e}"),
        }
    }
    Ok(song)
}

fn album_variables(id: &str, offset: usize) -> Value {
    json!({"uri": format!("spotify:album:{id}"), "locale": "", "offset": offset, "limit": 50})
}

fn album_page(id: &str, offset: usize) -> Result<Value> {
    if offset == 0 {
        if let Some(data) = ALBUMS.lock().unwrap().get(id) {
            return Ok(data.clone());
        }
    }
    let data = query(GET_ALBUM, album_variables(id, offset))?;
    if offset == 0 {
        ALBUMS.lock().unwrap().insert(id.to_string(), data.clone());
    }
    Ok(data)
}

pub fn album(id: &str, url: &str) -> Result<SongList> {
    check(id)?;
    let mut list = SongList { url: url.into(), ..Default::default() };
    let mut offset = 0;
    loop {
        let data = album_page(id, offset)?;
        let a = &data["albumUnion"];
        let tracks = if a["tracksV2"].is_null() { &a["tracks"] } else { &a["tracksV2"] };
        list.name = s(&a["name"]).context("Album not found")?;
        list.author_name = artist_names(&a["artists"]).into_iter().next().unwrap_or_default();
        list.cover_url = cover(&a["coverArt"]["sources"]).unwrap_or_default();
        let mut count = 0;
        for item in items(tracks) {
            count += 1;
            if let Some(mut song) = basic_song(&item["track"]) {
                set_album(&mut song, a);
                song.list_position = Some(list.songs.len() as i64 + 1);
                list.songs.push(song);
            }
        }
        offset += count;
        if count == 0 || offset >= tracks["totalCount"].as_u64().unwrap_or(0) as usize {
            return Ok(list);
        }
    }
}

pub fn playlist(id: &str, url: &str) -> Result<SongList> {
    check(id)?;
    let mut list = SongList { url: url.into(), ..Default::default() };
    let mut offset = 0;
    loop {
        let variables = json!({
            "uri": format!("spotify:playlist:{id}"), "offset": offset, "limit": 100,
            "enableWatchFeedEntrypoint": false,
        });
        let data = query(PLAYLIST, variables)?;
        let p = &data["playlistV2"];
        list.name = s(&p["name"]).context("Playlist not found")?;
        list.author_name = s(&p["ownerV2"]["data"]["name"]).unwrap_or_default();
        list.cover_url = cover(&p["images"]["items"][0]["sources"]).unwrap_or_default();
        let mut count = 0;
        for item in items(&p["content"]) {
            count += 1;
            let t = &item["itemV2"]["data"];
            if t["__typename"].as_str().is_some_and(|kind| kind != "Track") {
                continue; // episodes and local files
            }
            if let Some(mut song) = basic_song(t) {
                set_album(&mut song, &t["albumOfTrack"]);
                song.list_position = Some((offset + count) as i64);
                list.songs.push(song);
            }
        }
        offset += count;
        if count == 0 || offset >= p["content"]["totalCount"].as_u64().unwrap_or(0) as usize {
            return Ok(list);
        }
    }
}

/// Every song of an artist's releases, as far as the overview lists them.
pub fn artist(id: &str, url: &str) -> Result<SongList> {
    check(id)?;
    let data = query(ARTIST, json!({"uri": format!("spotify:artist:{id}"), "locale": ""}))?;
    let a = &data["artistUnion"];
    let name = s(&a["profile"]["name"]).context("Artist not found")?;
    let mut list = SongList { name, url: url.into(), ..Default::default() };
    let mut seen_albums = std::collections::HashSet::new();
    let mut seen_songs = std::collections::HashSet::new();
    let mut wanted = Vec::new();
    for group in ["albums", "singles", "compilations"] {
        let releases = &a["discography"][group];
        if releases["totalCount"].as_u64().unwrap_or(0) as usize > items(releases).count() {
            log::warn!("Only part of the artist's {group} is listed; use --use-official-api for all of them.");
        }
        for item in items(releases) {
            let release = &item["releases"]["items"][0];
            let Some(album_id) = id_in(&release["uri"]) else { continue };
            if seen_albums.insert(crate::formatter::slugify(release["name"].as_str().unwrap_or_default())) {
                wanted.push(album_id);
            }
        }
    }
    // the releases are fetched together and then read in order, so duplicates resolve as before
    for release in crate::search::par_map(&wanted, 8, |id| album(id, url)) {
        for song in release?.songs {
            if seen_songs.insert(crate::formatter::slugify(&song.name)) {
                list.songs.push(song);
            }
        }
    }
    Ok(list)
}

/// Every id of one kind in a search answer, in order; the answer holds nothing but URIs.
fn ids(value: &Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(id) = map.get("uri").and_then(Value::as_str).and_then(|u| u.strip_prefix(prefix)) {
                if !out.iter().any(|seen| seen == id) {
                    out.push(id.to_string());
                }
            }
            map.values().for_each(|v| ids(v, prefix, out));
        }
        Value::Array(all) => all.iter().for_each(|v| ids(v, prefix, out)),
        _ => {}
    }
}

fn search(term: &str, kind: &str, count: usize) -> Result<Vec<String>> {
    let data = query(SEARCH_TRACKS, json!({"term": term, "offset": 0, "limit": count, "numberOfTopResults": 5}))?;
    let mut found = Vec::new();
    ids(&data, &format!("spotify:{kind}:"), &mut found);
    found.truncate(count);
    Ok(found)
}

pub fn search_tracks(term: &str, count: usize) -> Result<Vec<Song>> {
    let found = search(term, "track", count)?;
    let songs = crate::search::par_map(&found, 8, |id| track(id).map_err(|e| log::debug!("{id}: {e}")).ok());
    Ok(songs.into_iter().flatten().collect())
}

/// `(name, id)` of the albums or artists matching a term.
pub fn search_names(kind: &str, term: &str) -> Result<Vec<(String, String)>> {
    if !matches!(kind, "album" | "artist") {
        bail!("'{kind}:' searches need the official API (--use-official-api)");
    }
    let found = search(term, kind, 10)?;
    let names = crate::search::par_map(&found, 5, |id| {
        let name = if kind == "album" {
            s(&album_page(id, 0).ok()?["albumUnion"]["name"])
        } else {
            let data = query(ARTIST, json!({"uri": format!("spotify:artist:{id}"), "locale": ""})).ok()?;
            s(&data["artistUnion"]["profile"]["name"])
        };
        Some((name?, id.clone()))
    });
    Ok(names.into_iter().flatten().collect())
}
