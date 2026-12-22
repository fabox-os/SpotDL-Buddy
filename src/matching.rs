//! Scoring of search results against a song (port of spotdl/utils/matching.py).
use crate::formatter::{create_search_query, create_song_title, ratio, ratio_seq, slugify};
use crate::song::{SearchResult, Song};
use regex::Regex;

const FORBIDDEN_WORDS: [&str; 15] = [
    "bassboosted", "remix", "remastered", "remaster", "reverb", "bassboost", "live", "acoustic",
    "8daudio", "concert", "acapella", "slowed", "instrumental", "cover", "karaoke",
];
const ARTIST_JOIN_WORDS: [&str; 9] = ["feat", "ft", "featuring", "with", "mit", "x", "and", "und", "vs"];

fn split(s: &str) -> Vec<String> {
    s.split('-').map(str::to_string).collect()
}

fn fill_string(strings: &[String], main: &str, check: &str) -> String {
    let mut out = main.to_string();
    let mut test = out.replace('-', "");
    let simple_check = check.replace('-', "");
    for s in strings {
        let slug = slugify(s).replace('-', "");
        if simple_check.contains(&slug) && !test.contains(&slug) {
            out.push('-');
            out.push_str(&slug);
            test.push_str(&slug);
        }
    }
    out
}

fn create_clean_string(words: &[String], string: &str) -> String {
    let string = slugify(string).replace('-', "");
    let mut out: Vec<String> = words
        .iter()
        .map(|w| slugify(w).replace('-', ""))
        .filter(|w| !string.contains(w.as_str()))
        .collect();
    out.sort();
    out.join("-")
}

fn contains_words(words: &str, string: &str) -> bool {
    !words.is_empty() && format!("-{string}-").contains(&format!("-{words}-"))
}

pub fn based_sort(mut strings: Vec<String>, mut based_on: Vec<String>) -> (Vec<String>, Vec<String>) {
    strings.sort();
    based_on.sort();
    let index = |v: &String| based_on.iter().rposition(|b| b == v).map_or(-1, |i| i as i64);
    // stable descending sort
    strings.sort_by_key(|s| std::cmp::Reverse(index(s)));
    based_on.reverse();
    (strings, based_on)
}

fn check_common_word(song: &Song, result: &SearchResult) -> bool {
    let to_check = slugify(&result.name).replace('-', "");
    slugify(&song.name).split('-').any(|w| !w.is_empty() && to_check.contains(w))
}

fn forbidden_count(song: &Song, result: &SearchResult) -> usize {
    let name = slugify(&song.name).replace('-', "");
    let check = slugify(&result.name).replace('-', "");
    FORBIDDEN_WORDS.iter().filter(|w| check.contains(**w) && !name.contains(**w)).count()
}

fn match_strings(song: &Song, result: &SearchResult, query: Option<&str>) -> (String, String) {
    let song_name = slugify(&song.name);
    let title = slugify(&match query {
        Some(q) => create_search_query(song, q, true),
        None => create_song_title(&song.name, &song.artists),
    });
    let mut s1 = slugify(&result.name);
    let mut s2 = if result.verified { song_name } else { title };
    s1 = fill_string(&song.artists, &s1, &s2);
    s2 = fill_string(&song.artists, &s2, &s1);
    let (a, b) = based_sort(split(&s1), split(&s2));
    (a.join("-"), b.join("-"))
}

fn slugs(v: &[String]) -> Vec<String> {
    v.iter().map(|s| slugify(s)).collect()
}

fn main_artist_match(song: &Song, result: &SearchResult) -> f64 {
    if result.artists.is_empty() || song.artists.is_empty() {
        return 0.0;
    }
    let (song_artists, result_artists) = (slugs(&song.artists), slugs(&result.artists));
    let (_, sorted_result) = based_sort(song_artists.clone(), result_artists);
    let mut song_artists = song_artists;
    song_artists.sort();
    let song_main = slugify(&song.artists[0]);
    let result_main = sorted_result[0].clone();

    if song.artists.len() > 1 && result.artists.len() == 1 {
        let mut leftover = format!("-{result_main}-");
        let mut by_len = song_artists.clone();
        by_len.sort_by_key(|a| std::cmp::Reverse(a.len()));
        for artist in by_len.iter().filter(|a| !a.is_empty()) {
            leftover = leftover.replacen(&format!("-{artist}-"), "-", 1);
        }
        let extra = leftover.split('-').any(|w| !w.is_empty() && !ARTIST_JOIN_WORDS.contains(&w));
        if contains_words(&song_main, &result_main) && !extra {
            return 100.0;
        }
        let spelling = ratio(&song_main.replace('-', ""), &result_main.replace('-', ""));
        return if spelling >= 85.0 { spelling } else { 0.0 };
    }

    let mut score = ratio(&song_main, &result_main);
    if score < 50.0 && song_artists.len() > 1 {
        for a in song_artists.iter().take(2) {
            for b in sorted_result.iter().take(2) {
                score = score.max(ratio(a, b));
            }
        }
    }
    score
}

fn artists_match(song: &Song, result: &SearchResult) -> f64 {
    if song.artists.len() <= 1 || result.artists.is_empty() {
        return 0.0;
    }
    if result.artists.len() == 1 {
        let result_artist = slugify(&result.artists[0]);
        let result_name = slugify(&result.name);
        let feat = Regex::new(r"(?i)\s(?:[(\[]\s*(?:feat|ft|featuring|with)\b|(?:feat|ft|featuring)\b)").unwrap();
        let song_name = slugify(feat.split(&song.name).next().unwrap_or_default());

        let title_artists = if contains_words(&song_name, &result_name) {
            format!("-{result_name}-").replacen(&format!("-{song_name}-"), "-", 1)
        } else {
            let words: Vec<&str> = result_name.split('-').collect();
            let join = words.iter().position(|w| ARTIST_JOIN_WORDS.contains(w)).unwrap_or(words.len());
            words.get(join + 1..).map(|w| w.join("-")).unwrap_or_default()
        };
        let main = slugify(&song.artists[0]);
        let other = format!("-{result_artist}-").replacen(&format!("-{main}-"), "-", 1);
        let other_title = format!("-{title_artists}-").replacen(&format!("-{main}-"), "-", 1);

        let found = slugs(&song.artists[1..])
            .iter()
            .filter(|a| {
                if contains_words(&main, a) {
                    contains_words(a, &result_artist) || contains_words(a, &title_artists)
                } else {
                    contains_words(a, &other) || contains_words(a, &other_title)
                }
            })
            .count();
        return found as f64 / (song.artists.len() - 1) as f64 * 100.0;
    }

    let (a, b) = based_sort(slugs(&song.artists), slugs(&result.artists));
    let (a, b) = (&a[1..], &b[1..]);
    let total: f64 = (0..a.len().max(b.len()))
        .map(|i| match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => ratio(x, y),
            _ => 0.0,
        })
        .sum();
    total / a.len() as f64
}

fn fixup1(song: &Song, result: &SearchResult, mut score: f64) -> f64 {
    if result.verified || score > 50.0 {
        return score;
    }
    score = score.max(ratio(&slugify(&song.artist), &slugify(&result.artists.join(", "))));
    if score <= 70.0 {
        let name = slugify(&result.name).replace('-', "");
        let hits = song.artists.iter().filter(|a| name.contains(&slugify(a).replace('-', ""))).count();
        score = score.max(hits as f64 / song.artists.len().max(1) as f64 * 100.0);
    }
    if score <= 70.0 {
        let words = |v: &[String]| v.iter().flat_map(|a| split(&slugify(a))).collect::<Vec<_>>();
        score = score.max(ratio_seq(&words(&song.artists), &words(&result.artists)));
    }
    score
}

fn fixup2(song: &Song, result: &SearchResult, mut score: f64, query: Option<&str>) -> f64 {
    if score > 70.0 || !result.verified {
        return score;
    }
    let has_main = score / if song.artists.len() > 1 { 2.0 } else { 1.0 } > 50.0;
    let (_, match2) = match_strings(song, result, query);
    let match2 = match2.replace('-', "");
    for artist in song.artists.iter().skip(has_main as usize) {
        if match2.contains(&slugify(artist).replace('-', "")) {
            score += 5.0;
        }
    }
    if score <= 70.0 {
        let theirs = if result.artists.is_empty() { vec![result.author.clone()] } else { result.artists.clone() };
        let a = create_clean_string(&song.artists, &slugify(&song.name));
        let b = create_clean_string(&theirs, &slugify(&result.name));
        score = score.max(ratio(&a, &b));
    }
    score
}

fn fixup3(song: &Song, result: &SearchResult, mut score: f64) -> f64 {
    if score > 70.0 || result.artists.len() != 1 || song.artists.len() == 1 {
        return score;
    }
    let title = create_song_title(&song.name, std::slice::from_ref(&song.artist));
    let fix = ratio(&slugify(&result.name), &slugify(&title));
    if fix >= 80.0 {
        score = (score + fix) / 2.0;
    }
    score.min(100.0)
}

fn name_match(song: &Song, result: &SearchResult, query: Option<&str>) -> f64 {
    let (s1, s2) = match_strings(song, result, query);
    let (a, b) = based_sort(split(&slugify(&result.name)), split(&slugify(&song.name)));
    let mut score = ratio(&a.join("-"), &b.join("-"));
    if score <= 75.0 {
        score = score.max(ratio(&s1, &s2));
    }
    score
}

/// Score of a single result, `None` if it should be discarded.
pub fn score(song: &Song, result: &SearchResult, query: Option<&str>) -> Option<f64> {
    if !check_common_word(song, result) {
        return None;
    }
    let mut artists = main_artist_match(song, result) + artists_match(song, result);
    artists /= if song.artists.len() > 1 { 2.0 } else { 1.0 };
    artists = fixup1(song, result, artists);
    artists = fixup2(song, result, artists, query);
    artists = fixup3(song, result, artists);

    let name = name_match(song, result, query) - 15.0 * forbidden_count(song, result) as f64;
    let album = match (&result.album, &song.album_name) {
        (Some(r), Some(s)) if !r.is_empty() && !s.is_empty() => ratio(&slugify(s), &slugify(r)),
        _ => 0.0,
    };
    let time = (-0.1 * (song.duration.unwrap_or(0) as f64 - result.duration).abs()).exp() * 100.0;

    if name <= 60.0 || (artists < 70.0 && result.source != "slider.kz") {
        return None;
    }
    let mut avg = (artists + name) / 2.0;
    let has_album = result.album.as_deref().is_some_and(|a| !a.is_empty());
    if result.verified && !result.isrc_search && has_album && album <= 80.0 {
        avg = (avg + album) / 2.0;
    }
    if time < 25.0 || (time < 50.0 && avg < 75.0) {
        return None;
    }
    if (!result.isrc_search && avg <= 85.0) || result.source == "slider.kz" {
        avg = (avg + time) / 2.0;
        if matches!((result.explicit, song.explicit), (Some(a), Some(b)) if a != b) {
            avg -= 5.0;
        }
    }
    Some(avg.min(100.0))
}

/// Scored results, best first.
pub fn order_results(results: &[SearchResult], song: &Song, query: Option<&str>) -> Vec<(SearchResult, f64)> {
    let mut out: Vec<_> = results.iter().filter_map(|r| score(song, r, query).map(|s| (r.clone(), s))).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}
