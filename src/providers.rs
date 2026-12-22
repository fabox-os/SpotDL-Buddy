//! Audio providers and the search strategy shared by all of them.
use crate::config::Settings;
use crate::formatter::{create_search_query, create_song_title, parse_duration};
use crate::matching::order_results;
use crate::song::{SearchResult, Song};
use anyhow::Result;
use serde_json::{json, Value};

/// Recursively collect every value stored under `key`.
pub(crate) fn find_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            for (k, v) in m {
                if k == key {
                    out.push(v);
                } else {
                    find_all(v, key, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| find_all(v, key, out)),
        _ => {}
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

const YTM_SONGS: &str = "EgWKAQIIAUICCAFqDBAOEAoQAxAEEAkQBQ%3D%3D";
const YTM_VIDEOS: &str = "EgWKAQIQAUICCAFqDBAOEAoQAxAEEAkQBQ%3D%3D";

fn parse_ytm_item(item: &Value, songs: bool, isrc: bool) -> Option<SearchResult> {
    let id = s(&item["playlistItemData"]["videoId"]);
    if id.is_empty() {
        return None;
    }
    let column = |i: usize| item["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"].as_array();
    let name = s(&column(0)?.first()?["text"]);
    let (mut artists, mut album, mut duration) = (Vec::new(), None, 0.0);
    let mut plain = Vec::new();
    for run in column(1)? {
        let text = s(&run["text"]);
        let mut pages = Vec::new();
        find_all(run, "pageType", &mut pages);
        match pages.first().and_then(|p| p.as_str()) {
            Some("MUSIC_PAGE_TYPE_ALBUM") => album = Some(text),
            Some("MUSIC_PAGE_TYPE_ARTIST") | Some("MUSIC_PAGE_TYPE_USER_CHANNEL") => artists.push(text),
            _ if text.contains(':') && parse_duration(&text) > 0.0 => duration = parse_duration(&text),
            _ => plain.push(text),
        }
    }
    if artists.is_empty() {
        // artists without a channel page are plain text runs before the first separator
        artists = plain.iter().take_while(|t| t.trim() != "•").filter(|t| !["&", ", ", " & "].contains(&t.as_str())).cloned().collect();
    }
    if artists.is_empty() {
        return None;
    }
    let mut badges = Vec::new();
    find_all(&item["badges"], "iconType", &mut badges);
    Some(SearchResult {
        source: "YouTubeMusic".into(),
        url: format!("https://{}.youtube.com/watch?v={id}", if songs { "music" } else { "www" }),
        verified: songs,
        name,
        result_id: id,
        author: artists[0].clone(),
        artists,
        duration,
        isrc_search: isrc,
        explicit: Some(badges.iter().any(|b| b.as_str() == Some("MUSIC_EXPLICIT_BADGE"))),
        album,
        cover_url: thumbnail(item),
        views: None,
    })
}

/// The largest thumbnail of an item; album art is requested at 544px.
fn thumbnail(item: &Value) -> Option<String> {
    let mut urls = Vec::new();
    find_all(&item["thumbnail"], "url", &mut urls);
    let url = urls.last()?.as_str()?;
    Some(match url.split_once("=w") {
        Some((base, _)) => format!("{base}=w544-h544-l90-rj"),
        None => url.to_string(),
    })
}

pub fn ytmusic_search(query: &str, songs: bool) -> Result<Vec<SearchResult>> {
    let isrc = regex::Regex::new(r"^[A-Z]{2}-?\w{3}-?\d{2}-?\d{5}$")?.is_match(query);
    let body = json!({
        "context": {"client": {"clientName": "WEB_REMIX", "clientVersion": "1.20240101.01.00", "hl": "de"}},
        "query": query,
        "params": if songs { YTM_SONGS } else { YTM_VIDEOS },
    });
    let mut last_error = None;
    for _ in 0..3 {
        let response = crate::net::agent()
            .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
            .set("User-Agent", crate::net::UA)
            .set("Origin", "https://music.youtube.com")
            .set("Cookie", "SOCS=CAI")
            .send_json(body.clone());
        match response.map_err(anyhow::Error::from).and_then(|r| Ok(r.into_json::<Value>()?)) {
            Ok(data) => {
                let mut items = Vec::new();
                find_all(&data, "musicResponsiveListItemRenderer", &mut items);
                let results: Vec<_> = items.iter().filter_map(|i| parse_ytm_item(i, songs, isrc)).collect();
                if !results.is_empty() {
                    return Ok(results);
                }
            }
            Err(e) => last_error = Some(e),
        }
    }
    match last_error {
        Some(e) => Err(e),
        None => Ok(Vec::new()),
    }
}

fn youtube_search(settings: &Settings, query: &str) -> Result<Vec<SearchResult>> {
    let info = crate::ytdlp::info(settings, &format!("ytsearch10:{query}"), true)?;
    Ok(info["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e["id"].as_str()?;
            Some(SearchResult {
                source: "YouTube".into(),
                url: format!("https://www.youtube.com/watch?v={id}"),
                name: s(&e["title"]),
                duration: e["duration"].as_f64().unwrap_or(0.0),
                author: s(&e["uploader"]),
                result_id: id.into(),
                views: e["view_count"].as_u64(),
                ..Default::default()
            })
        })
        .collect())
}

fn soundcloud_search(settings: &Settings, query: &str) -> Result<Vec<SearchResult>> {
    // second search with brackets and the leading artist removed
    let edited = regex::Regex::new(r"^(.+?)-|(\(\w+[\s\S]*\))")?.replace_all(query, "").to_string();
    let mut out: Vec<SearchResult> = Vec::new();
    for q in [query, edited.trim()] {
        let info = crate::ytdlp::info(settings, &format!("scsearch20:{q}"), false)?;
        for e in info["entries"].as_array().into_iter().flatten() {
            let url = s(&e["webpage_url"]);
            if url.is_empty() || out.iter().any(|r| r.url == url) || e["format_id"].as_str().is_some_and(|f| f.contains("preview")) {
                continue;
            }
            let author = s(&e["uploader"]);
            out.push(SearchResult {
                source: "soundcloud".into(),
                url,
                name: s(&e["title"]),
                duration: e["duration"].as_f64().unwrap_or(0.0),
                author: author.clone(),
                artists: vec![author],
                result_id: s(&e["id"]),
                views: e["view_count"].as_u64(),
                explicit: Some(false),
                ..Default::default()
            });
        }
    }
    Ok(out)
}

fn bandcamp_search(query: &str) -> Result<Vec<SearchResult>> {
    let data = crate::net::json(&format!(
        "https://bandcamp.com/api/fuzzysearch/2/app_autocomplete?q={}&param_with_locations=true",
        urlencoding::encode(query)
    ))?;
    let mut out = Vec::new();
    for item in data["results"].as_array().into_iter().flatten() {
        if item["type"] != "t" {
            continue;
        }
        let Ok(t) = crate::net::json(&format!(
            "https://bandcamp.com/api/mobile/25/tralbum_details?band_id={}&tralbum_id={}&tralbum_type=t",
            item["band_id"], item["id"]
        )) else {
            continue;
        };
        let (url, name, artist) = (s(&t["bandcamp_url"]), s(&t["title"]), s(&t["band"]["name"]));
        if url.is_empty() || name.is_empty() {
            continue;
        }
        out.push(SearchResult {
            source: "bandcamp".into(),
            url: url.clone(),
            name,
            duration: t["tracks"][0]["duration"].as_f64().unwrap_or(0.0),
            author: artist.clone(),
            artists: artist.split(", ").map(str::to_string).collect(),
            result_id: url,
            album: t["album_title"].as_str().map(str::to_string),
            ..Default::default()
        });
    }
    Ok(out)
}

fn piped_search(query: &str, filter: &str) -> Result<Vec<SearchResult>> {
    let data = crate::net::json(&format!(
        "https://api.piped.private.coffee/search?q={}&filter={filter}",
        urlencoding::encode(query)
    ))?;
    let songs = filter == "music_songs";
    Ok(data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "stream")
        .filter_map(|r| {
            let id = r["url"].as_str()?.split("v=").nth(1)?.split('&').next()?.to_string();
            let author = s(&r["uploaderName"]);
            Some(SearchResult {
                source: "piped".into(),
                url: format!("https://www.youtube.com/watch?v={id}"),
                verified: songs,
                name: s(&r["title"]),
                duration: r["duration"].as_f64()?,
                artists: if songs { vec![author.clone()] } else { Vec::new() },
                author,
                result_id: id,
                views: r["views"].as_u64(),
                ..Default::default()
            })
        })
        .collect())
}

fn results(settings: &Settings, provider: &str, query: &str, pass: usize) -> Result<Vec<SearchResult>> {
    match provider {
        "youtube-music" => ytmusic_search(query, pass == 0),
        "youtube" => youtube_search(settings, query),
        "soundcloud" => soundcloud_search(settings, query),
        "bandcamp" => bandcamp_search(query),
        "piped" => piped_search(query, if pass == 0 { "music_songs" } else { "music_videos" }),
        other => anyhow::bail!("Invalid audio provider: {other}"),
    }
}

fn views(settings: &Settings, r: &SearchResult) -> u64 {
    r.views.unwrap_or_else(|| {
        crate::ytdlp::info(settings, &r.url, false).ok().and_then(|i| i["view_count"].as_u64()).unwrap_or(0)
    })
}

/// Pick the best of the close matches, weighting by view count.
fn best_result(settings: &Settings, mut scored: Vec<(SearchResult, f64)>) -> (SearchResult, f64) {
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top = scored[0].1;
    scored.retain(|r| top - r.1 <= 8.0);
    if scored.len() == 1 || (top > 80.0 && scored[0].0.isrc_search) {
        return scored.swap_remove(0);
    }
    scored.truncate(5); // looking up views is slow
    let counts: Vec<u64> = scored.iter().map(|r| views(settings, &r.0)).collect();
    let (lo, hi) = (*counts.iter().min().unwrap(), *counts.iter().max().unwrap());
    if hi == 0 || hi == lo {
        return scored.swap_remove(0);
    }
    scored
        .into_iter()
        .zip(counts)
        .map(|((r, s), v)| (r, (s + (v - lo) as f64 / (hi - lo) as f64 * 15.0).min(100.0)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

/// Search one provider for the best match of `song`.
pub fn search(settings: &Settings, provider: &str, song: &Song) -> Result<Option<String>> {
    let custom = settings.search_query.as_deref();
    let query = match custom {
        Some(q) => create_search_query(song, q, true),
        None => create_song_title(&song.name, &song.artists).to_lowercase(),
    };
    log::debug!("[{provider}] Searching for {query}");
    let verified = |v: Vec<SearchResult>| -> Vec<SearchResult> {
        v.into_iter().filter(|r| !settings.only_verified_results || r.verified).collect()
    };
    let mut isrc_urls = Vec::new();
    if let (Some(isrc), None) = (song.isrc.as_deref().filter(|i| !i.is_empty()), custom) {
        if matches!(provider, "youtube-music" | "piped") {
            let found = verified(results(settings, provider, isrc, 0).unwrap_or_default());
            isrc_urls = found.iter().map(|r| r.url.clone()).collect();
            if found.len() == 1 && found[0].verified {
                return Ok(Some(found[0].url.clone()));
            }
            if let Some((r, s)) = order_results(&found, song, custom).first() {
                if *s > 80.0 {
                    return Ok(Some(r.url.clone()));
                }
            }
        }
    }

    let passes = if matches!(provider, "youtube-music" | "piped") { 2 } else { 1 };
    let mut all = Vec::new();
    for pass in 0..passes {
        let found = verified(results(settings, provider, &query, pass)?);
        if let Some(r) = found.iter().find(|r| isrc_urls.contains(&r.url)) {
            return Ok(Some(r.url.clone()));
        }
        let scored = if settings.filter_results {
            order_results(&found, song, custom)
        } else {
            found.into_iter().take(1).map(|r| (r, 100.0)).collect()
        };
        if !scored.is_empty() {
            let (best, score) = best_result(settings, scored.clone());
            log::debug!("[{provider}] Best result {} with score {score}", best.url);
            if score >= 80.0 && best.verified {
                return Ok(Some(best.url));
            }
            all.extend(scored);
        }
    }
    Ok((!all.is_empty()).then(|| best_result(settings, all).0.url))
}
