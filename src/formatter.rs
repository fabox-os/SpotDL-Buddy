//! Templates, slugs, file names.
use crate::song::Song;
use anyhow::{anyhow, Result};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const VARS: [&str; 20] = [
    "{title}", "{artists}", "{artist}", "{album}", "{album-artist}", "{genre}", "{disc-number}",
    "{disc-count}", "{duration}", "{year}", "{original-date}", "{track-number}", "{tracks-count}",
    "{isrc}", "{track-id}", "{publisher}", "{list-length}", "{list-position}", "{list-name}", "{output-ext}",
];

macro_rules! re {
    ($pat:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($pat).unwrap())
    }};
}

/// Indel similarity in percent, identical to rapidfuzz's `fuzz.ratio`.
pub fn ratio_seq<T: PartialEq>(a: &[T], b: &[T]) -> f64 {
    let total = a.len() + b.len();
    if total == 0 {
        return 100.0;
    }
    let mut row = vec![0usize; b.len() + 1];
    for x in a {
        let mut diag = 0;
        for (j, y) in b.iter().enumerate() {
            let up = row[j + 1];
            row[j + 1] = if x == y { diag + 1 } else { up.max(row[j]) };
            diag = up;
        }
    }
    200.0 * row[b.len()] as f64 / total as f64
}

pub fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    ratio_seq(&a, &b)
}

fn ascii_slug(s: &str) -> String {
    let s = deunicode::deunicode_with_tofu(s, "");
    // python-slugify drops quotes and thousands separators before splitting
    let s = s.replace(['\'', '"'], "");
    let s = re!(r"(\d),(\d)").replace_all(&s, "$1$2");
    let s = s.to_lowercase();
    let s = re!(r"[^-a-z0-9!@$]+").replace_all(&s, "-");
    re!(r"-{2,}").replace_all(&s, "-").trim_matches('-').to_string()
}

fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3000}'..='\u{30ff}' | '\u{ff00}'..='\u{ff9f}' | '\u{4e00}'..='\u{9faf}' | '\u{3400}'..='\u{4dbf}')
    })
}

pub fn slugify(s: &str) -> String {
    if has_japanese(s) {
        ascii_slug(&kakasi::convert(s).romaji)
    } else {
        ascii_slug(s)
    }
}

pub fn create_song_title(name: &str, artists: &[String]) -> String {
    if artists.is_empty() {
        name.to_string()
    } else {
        format!("{} - {name}", artists.join(", "))
    }
}

pub fn sanitize_string(s: &str) -> String {
    let out: String = s.chars().filter(|c| !"/?\\*|<>".contains(*c) && *c != '\0').collect();
    re!(r"\s{2,}").replace_all(&out, " ").replace('"', "'").replace(':', "-")
}

pub fn format_query(song: &Song, template: &str, sanitize: bool, ext: Option<&str>, short: bool) -> String {
    let mut template = template.to_string();
    for (key, missing) in [
        ("{list-length}", song.list_length.is_none()),
        ("{list-position}", song.list_position.is_none()),
        ("{list-name}", song.list_name.is_none()),
    ] {
        if template.contains(key) && missing {
            log::warn!("Template contains {key}, but its value is empty.");
            template = template.replace(key, "").replace("//", "/");
        }
    }
    if template == "/.{output-ext}" || template == ".{output-ext}" {
        template = "{artists} - {title}.{output-ext}".into();
    }

    let main_artist = song.artists.first().cloned().unwrap_or_else(|| song.artist.clone());
    let artists_str = if short { main_artist.clone() } else { song.artists.join(", ") };
    let num = |v: Option<i64>| v.map(|n| n.to_string()).unwrap_or_default();
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    let width = num(song.list_length).len();

    let values = [
        ("{title}", song.name.clone()),
        ("{artists}", artists_str),
        ("{artist}", main_artist),
        ("{album}", text(&song.album_name)),
        ("{album-artist}", text(&song.album_artist)),
        ("{genre}", song.genres.as_ref().and_then(|g| g.first().cloned()).unwrap_or_default()),
        ("{disc-number}", num(song.disc_number)),
        ("{disc-count}", num(song.disc_count)),
        ("{duration}", num(song.duration)),
        ("{year}", num(song.year)),
        ("{original-date}", text(&song.date)),
        ("{track-number}", song.track_number.map(|n| format!("{n:02}")).unwrap_or_default()),
        ("{tracks-count}", num(song.tracks_count)),
        ("{isrc}", text(&song.isrc)),
        ("{track-id}", text(&song.song_id)),
        ("{publisher}", text(&song.publisher)),
        ("{output-ext}", ext.unwrap_or_default().to_string()),
        ("{list-name}", text(&song.list_name)),
        ("{list-position}", format!("{:0>width$}", num(song.list_position))),
        ("{list-length}", num(song.list_length)),
    ];
    for (key, value) in values {
        let value = if sanitize { sanitize_string(&value) } else { value };
        template = template.replace(key, &value);
    }
    template
}

pub fn create_search_query(song: &Song, template: &str, short: bool) -> String {
    let template = if VARS.iter().any(|v| template.contains(v)) {
        template.to_string()
    } else {
        format!("{{artist}} - {{title}}{template}")
    };
    format_query(song, &template, false, Some(""), short)
}

/// Trim trailing dots / leading dots of every path component.
fn create_path(s: &str) -> PathBuf {
    let re = re!(r"[^.*](.*)[^.*$]");
    Path::new(s)
        .components()
        .map(|c| {
            let part = c.as_os_str().to_string_lossy().to_string();
            match re.find(&part) {
                Some(m) if part != ".spotdl" && matches!(c, std::path::Component::Normal(_)) => m.as_str().to_string(),
                _ => part,
            }
        })
        .collect()
}

fn restrict_filename(path: PathBuf, strict: bool) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut out = if strict {
        // yt-dlp's sanitize_filename(restricted=True)
        let ascii = deunicode::deunicode_with_tofu(&name, "_");
        let ascii = ascii.replace(['?', '"'], "").replace(':', "_-");
        let ascii: String = ascii
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "-_.#".contains(c) { c } else { '_' })
            .collect();
        let ascii = re!(r"_{2,}").replace_all(&ascii, "_").to_string();
        let ascii = ascii.trim_matches('_').to_string();
        ascii.replace("_-_", "-")
    } else {
        name.chars().filter(char::is_ascii).collect()
    };
    if out.is_empty() {
        out = "_".into();
    }
    path.with_file_name(out)
}

fn smart_split(s: &str, max: usize) -> String {
    for sep in ["-", ",", " "] {
        let mut parts = s.split(sep);
        let mut out = parts.next().unwrap_or_default().to_string();
        for part in parts {
            if out.len() + sep.len() + part.len() > max {
                break;
            }
            out = format!("{out}{sep}{part}");
        }
        if out.len() <= max {
            return out;
        }
    }
    s.chars()
        .scan(0, |n, c| {
            *n += c.len_utf8();
            (*n <= max).then_some(c)
        })
        .collect()
}

pub fn create_file_name(
    song: &Song,
    template: &str,
    ext: &str,
    restrict: Option<&str>,
    max_len: Option<usize>,
) -> Result<PathBuf> {
    file_name_inner(song, template, ext, restrict, max_len, false)
}

fn file_name_inner(
    song: &Song,
    template: &str,
    ext: &str,
    restrict: Option<&str>,
    max_len: Option<usize>,
    short: bool,
) -> Result<PathBuf> {
    let mut template = template.to_string();
    if template.is_empty() {
        template = "{artists} - {title}.{output-ext}".into();
    } else if !VARS.iter().any(|v| template.contains(v)) {
        template.push_str("/{artists} - {title}.{output-ext}");
    }
    if template.ends_with('/') || template.ends_with('\\') {
        template.push_str("/{artists} - {title}.{output-ext}");
    }
    if !template.ends_with(".{output-ext}") {
        template.push_str(".{output-ext}");
    }

    let file = create_path(&format_query(song, &template, true, Some(ext), short));
    let limit = max_len.unwrap_or(255);
    let name_len = |p: &Path| p.file_name().map_or(0, |n| n.len());

    if name_len(&file) < limit {
        return Ok(match restrict {
            Some(r) if r != "none" => restrict_filename(file, r == "strict"),
            _ => file,
        });
    }
    if !short {
        return file_name_inner(song, &template, ext, restrict, Some(limit), true);
    }

    let fixed: usize = re!(r"\{[^{}]*\}").replace_all(&template, "").len();
    let half = (limit / 2).saturating_sub(fixed / 2).max(1);
    let mut temp = song.clone();
    if temp.artist.len() > half {
        temp.artist = smart_split(&temp.artist, half);
        temp.artists = vec![temp.artist.clone()];
    }
    if temp.name.len() > half {
        temp.name = smart_split(&temp.name, half);
    }
    let name_template = template.rsplit('/').next().unwrap_or(&template);
    let new_file = create_path(&format_query(&temp, name_template, true, Some(ext), true));
    if name_len(&new_file) > limit {
        let fallback = "{artist} - {title}.{output-ext}";
        if template == fallback {
            return Err(anyhow!("File name is still too long, increase the file name length limit."));
        }
        return file_name_inner(&temp, fallback, ext, restrict, Some(limit), true);
    }
    Ok(new_file)
}

/// "1:02:03" -> seconds
pub fn parse_duration(s: &str) -> f64 {
    s.split(':')
        .rev()
        .zip([1.0, 60.0, 3600.0])
        .map(|(p, m)| p.trim().parse::<f64>().map(|v| v * m))
        .sum::<std::result::Result<f64, _>>()
        .unwrap_or(0.0)
}
