//! Lyrics providers and LRC helpers.
use crate::config::Settings;
use crate::formatter::{ratio, slugify};
use crate::matching::based_sort;
use crate::net;
use crate::song::Song;
use anyhow::{anyhow, Result};
use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};
use std::path::Path;

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("static selector")
}

/// Text of an element, turning <br> into newlines and skipping excluded blocks.
fn block_text(el: ElementRef, out: &mut String) {
    for child in el.children() {
        match child.value() {
            Node::Text(t) => out.push_str(t),
            Node::Element(e) if e.name() == "br" => out.push('\n'),
            Node::Element(e) if e.attr("data-exclude-from-selection").is_some() => {}
            Node::Element(_) => {
                if let Some(e) = ElementRef::wrap(child) {
                    block_text(e, out)
                }
            }
            _ => {}
        }
    }
}

/// URL of the result whose title is closest to the song.
fn best<'a>(results: &'a [(String, String)], song: &Song) -> Option<&'a str> {
    let wanted = slugify(&format!("{} - {}", song.name, song.artists.join(", ")));
    let split = |s: &str| s.split('-').map(str::to_string).collect::<Vec<_>>();
    results
        .iter()
        .map(|(title, url)| {
            let (a, b) = based_sort(split(&slugify(title)), split(&wanted));
            (ratio(&a.join("-"), &b.join("-")), url.as_str())
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(score, _)| *score >= 55.0)
        .map(|(_, url)| url)
}

fn genius(token: &str, song: &Song) -> Result<Option<String>> {
    let auth = format!("Bearer {token}");
    let query = format!("{} - {}", song.name, song.artists.join(", "));
    let data: serde_json::Value = net::get("https://api.genius.com/search")
        .query("q", &query)
        .set("Authorization", &auth)
        .call()?
        .into_json()?;
    let hits: Vec<(String, String)> = data["response"]["hits"]
        .as_array()
        .ok_or_else(|| anyhow!("unknown Genius API error"))?
        .iter()
        .filter_map(|h| {
            Some((h["result"]["full_title"].as_str()?.to_string(), h["result"]["url"].as_str()?.to_string()))
        })
        .collect();
    let Some(url) = best(&hits, song) else { return Ok(None) };
    let page = Html::parse_document(&net::text(url)?);
    let mut parts = Vec::new();
    for container in page.select(&sel("div[class^=Lyrics__Container], div.lyrics")) {
        let mut s = String::new();
        block_text(container, &mut s);
        parts.push(s);
    }
    Ok(Some(parts.join("\n").trim().to_string()).filter(|s| !s.is_empty()))
}

fn azlyrics(song: &Song) -> Result<Option<String>> {
    // AZLyrics redirect-loops clients that claim to be a browser
    let get = |url: &str| net::agent().get(url);
    let js = get("https://www.azlyrics.com/geo.js").call()?.into_string()?;
    let code = Regex::new(r#"value",\s*"([^"]*)""#)?
        .captures(&js)
        .map(|c| c[1].to_string())
        .ok_or_else(|| anyhow!("no x code"))?;
    let q = format!("{} {}", song.name.trim(), song.artists.first().map(String::as_str).unwrap_or_default().trim());
    let html = get("https://www.azlyrics.com/search/").query("q", &q).query("x", &code).call()?.into_string()?;
    let doc = Html::parse_document(&html);
    let (a, span, b) = (sel("td a[href]"), sel("span"), sel("b"));
    let text = |el: ElementRef, s: &Selector| el.select(s).next().map(|e| e.text().collect::<String>().trim().to_string());
    let results: Vec<(String, String)> = doc
        .select(&a)
        .filter_map(|link| {
            let url = link.value().attr("href")?.to_string();
            Some((format!("{} - {}", text(link, &b)?, text(link, &span)?), url))
        })
        .collect();
    let Some(url) = best(&results, song) else { return Ok(None) };
    let page = Html::parse_document(&get(url).call()?.into_string()?);
    Ok(page
        .select(&sel("div:not([class]):not([id])"))
        .map(|d| d.text().collect::<String>())
        .max_by_key(String::len)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()))
}

fn musixmatch(song: &Song) -> Result<Option<String>> {
    let name = song.name.to_lowercase();
    let artists: Vec<&str> =
        song.artists.iter().filter(|a| !name.contains(&a.to_lowercase())).map(String::as_str).collect();
    let query = urlencoding::encode(&format!("{} - {}", song.name, artists.join(", "))).into_owned();
    let mut results = Vec::new();
    for suffix in ["", "/tracks"] {
        let doc = Html::parse_document(&net::text(&format!("https://www.musixmatch.com/search/{query}{suffix}"))?);
        results = doc
            .select(&sel("a[href^='/lyrics/']"))
            .filter_map(|a| {
                Some((a.text().collect::<String>(), format!("https://www.musixmatch.com{}", a.value().attr("href")?)))
            })
            .collect();
        if !results.is_empty() {
            break;
        }
    }
    let Some(url) = best(&results, song) else { return Ok(None) };
    let page = Html::parse_document(&net::text(url)?);
    let lyrics: Vec<String> = page.select(&sel("p.mxm-lyrics__content")).map(|p| p.text().collect()).collect();
    Ok(Some(lyrics.join("\n")).filter(|s| !s.is_empty()))
}

/// Synced (LRC) lyrics from lrclib.net, plain ones as a fallback.
fn synced(title: &str, synced_only: bool) -> Result<Option<String>> {
    let data: serde_json::Value = net::get("https://lrclib.net/api/search").query("q", title).call()?.into_json()?;
    let pick = |key: &str| {
        data.as_array()
            .into_iter()
            .flatten()
            .find_map(|r| r[key].as_str().filter(|s| !s.is_empty()).map(str::to_string))
    };
    Ok(pick("syncedLyrics").or_else(|| if synced_only { None } else { pick("plainLyrics") }))
}

/// Ask every configured provider in order.
pub fn search(settings: &Settings, song: &Song) -> Option<String> {
    for provider in &settings.lyrics_providers {
        let found = match provider.as_str() {
            "genius" => genius(&settings.genius_token, song),
            "azlyrics" => azlyrics(song),
            "musixmatch" => musixmatch(song),
            "synced" => synced(&song.display_name(), false),
            other => Err(anyhow!("invalid lyrics provider: {other}")),
        };
        match found {
            Ok(Some(l)) => return Some(l),
            Ok(None) => log::debug!("{provider} failed to find lyrics for {}", song.display_name()),
            Err(e) => log::debug!("{provider}: {e}"),
        }
    }
    None
}

pub fn is_lrc(lyrics: &str) -> bool {
    let re = Regex::new(r"^\[\d{2}:\d{2}.\d{2,3}\]").unwrap();
    lyrics.lines().take(5).any(|l| re.is_match(l))
}

pub fn remove_lrc(lyrics: &str) -> String {
    Regex::new(r"\[.*?\]").unwrap().replace_all(lyrics, "").into_owned()
}

/// (milliseconds, text) pairs
pub fn parse_lrc(lyrics: &str) -> Vec<(u32, String)> {
    let re = Regex::new(r"^\[(\d+):(\d+)[.:](\d+)\](.*)$").unwrap();
    lyrics
        .lines()
        .filter_map(|l| {
            let c = re.captures(l)?;
            let frac: u32 = c[3].parse().ok()?;
            let ms = match c[3].len() {
                1 => frac * 100,
                2 => frac * 10,
                _ => frac,
            };
            let min: u32 = c[1].parse().ok()?;
            let sec: u32 = c[2].parse().ok()?;
            Some((min * 60_000 + sec * 1000 + ms, c[4].to_string()))
        })
        .collect()
}

pub fn generate_lrc(song: &Song, output: &Path) -> Result<()> {
    let data = match song.lyrics.as_deref().filter(|l| is_lrc(l)) {
        Some(l) => Some(l.to_string()),
        None => synced(&song.display_name(), true).unwrap_or_default(),
    };
    match data {
        Some(d) => std::fs::write(output.with_extension("lrc"), d)?,
        None => log::debug!("No lrc file found for {}", song.display_name()),
    }
    Ok(())
}
