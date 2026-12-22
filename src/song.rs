//! Song and search result types. The JSON layout matches the `.spotdl` files of the Python version.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

fn lenient_int<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

fn null_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub artists: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub artist: String,
    pub genres: Option<Vec<String>>,
    #[serde(deserialize_with = "lenient_int")]
    pub disc_number: Option<i64>,
    #[serde(deserialize_with = "lenient_int")]
    pub disc_count: Option<i64>,
    pub album_name: Option<String>,
    pub album_artist: Option<String>,
    #[serde(deserialize_with = "lenient_int")]
    pub duration: Option<i64>,
    #[serde(deserialize_with = "lenient_int")]
    pub year: Option<i64>,
    pub date: Option<String>,
    #[serde(deserialize_with = "lenient_int")]
    pub track_number: Option<i64>,
    #[serde(deserialize_with = "lenient_int")]
    pub tracks_count: Option<i64>,
    pub song_id: Option<String>,
    pub explicit: Option<bool>,
    pub publisher: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    pub isrc: Option<String>,
    pub cover_url: Option<String>,
    pub copyright_text: Option<String>,
    pub download_url: Option<String>,
    pub lyrics: Option<String>,
    #[serde(deserialize_with = "lenient_int")]
    pub popularity: Option<i64>,
    pub album_id: Option<String>,
    pub list_name: Option<String>,
    pub list_url: Option<String>,
    #[serde(deserialize_with = "lenient_int")]
    pub list_position: Option<i64>,
    #[serde(deserialize_with = "lenient_int")]
    pub list_length: Option<i64>,
    pub artist_id: Option<String>,
    pub album_type: Option<String>,
}

impl Song {
    pub fn display_name(&self) -> String {
        format!("{} - {}", self.artist, self.name)
    }

    /// Stable identity: the Spotify URL, or the source URL for songs that have none.
    pub fn id(&self) -> &str {
        if self.url.is_empty() {
            self.download_url.as_deref().unwrap_or_default()
        } else {
            &self.url
        }
    }

    /// Fill every value missing in `self` from `other`.
    pub fn merged_with(&self, other: &Song) -> Song {
        let mut mine = serde_json::to_value(self).unwrap_or_default();
        let theirs = serde_json::to_value(other).unwrap_or_default();
        if let (Value::Object(m), Value::Object(t)) = (&mut mine, theirs) {
            for (k, v) in t {
                let missing = match m.get(&k) {
                    None | Some(Value::Null) => true,
                    Some(Value::String(s)) => s.is_empty(),
                    Some(Value::Array(a)) => a.is_empty() && k == "artists",
                    _ => false,
                };
                if missing && !v.is_null() {
                    m.insert(k, v);
                }
            }
        }
        serde_json::from_value(mine).unwrap_or_else(|_| self.clone())
    }
}

/// A search result returned by an audio provider.
#[derive(Debug, Clone, Default)]
pub struct SearchResult {
    pub source: String,
    pub url: String,
    pub verified: bool,
    pub name: String,
    pub duration: f64,
    pub author: String,
    pub result_id: String,
    pub isrc_search: bool,
    pub artists: Vec<String>,
    pub views: Option<u64>,
    pub explicit: Option<bool>,
    pub album: Option<String>,
    pub cover_url: Option<String>,
}
