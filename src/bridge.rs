//! The C interface the SwiftUI app on macOS is built on: one call taking and returning JSON.
use crate::config::{self, Settings};
use crate::downloader::{Downloader, Progress};
use crate::song::Song;
use crate::spotify::Spotify;
use crate::{i18n, logger};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

struct State {
    settings: Settings,
    spotify: Arc<Spotify>,
    progress: Arc<Progress>,
    favourites: Vec<Song>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> Result<&'static Mutex<State>> {
    if let Some(state) = STATE.get() {
        return Ok(state);
    }
    if !config::config_file().exists() {
        config::write_config(&Settings::default())?;
    }
    let settings = config::load(&Default::default(), false)?;
    logger::init(&settings.log_level);
    crate::net::set_proxy(settings.proxy.as_deref())?;
    let favourites = std::fs::read(config::favourites_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let spotify = Arc::new(Spotify::new(&settings));
    Ok(STATE.get_or_init(|| Mutex::new(State { settings, spotify, progress: Arc::default(), favourites })))
}

/// What a long job needs, copied out so the lock is not held while it runs.
fn job() -> Result<(Settings, Arc<Spotify>, Arc<Progress>)> {
    let s = state()?.lock().unwrap();
    Ok((s.settings.clone(), s.spotify.clone(), s.progress.clone()))
}

fn downloader(settings: Settings, spotify: Arc<Spotify>, progress: Arc<Progress>) -> Result<Downloader> {
    progress.cancel.store(false, Ordering::SeqCst);
    let mut dl = Downloader::new(settings, spotify)?;
    dl.progress = progress;
    Ok(dl)
}

/// Settings and the texts that go with their language.
fn snapshot(settings: &Settings) -> Value {
    let code = match settings.language.as_str() {
        i18n::AUTO => i18n::detect(),
        code => code,
    };
    i18n::set(code);
    json!({
        "settings": settings,
        "language": i18n::current(),
        "languages": i18n::LANGUAGES.iter().map(|l| json!({"code": l.0, "name": l.1})).collect::<Vec<_>>(),
        "texts": i18n::dictionary(),
    })
}

fn text(request: &Value, key: &str) -> Result<String> {
    request[key].as_str().map(str::to_string).with_context(|| format!("missing {key}"))
}

fn handle(request: &Value) -> Result<Value> {
    match text(request, "cmd")?.as_str() {
        "start" => {
            let s = state()?.lock().unwrap();
            let mut reply = snapshot(&s.settings);
            reply["favourites"] = json!(s.favourites);
            Ok(reply)
        }
        "search" => {
            let query = text(request, "query")?.trim().to_string();
            let (settings, spotify, _) = job()?;
            Ok(json!(crate::search::find(&settings, &spotify, &query)?))
        }
        "download" => {
            let songs: Vec<Song> = serde_json::from_value(request["songs"].clone())?;
            let (settings, spotify, progress) = job()?;
            let results = downloader(settings, spotify.clone(), progress)?.download_multiple(songs)?;
            spotify.save_cache();
            Ok(json!({"done": results.iter().filter(|r| r.1.is_some()).count(), "total": results.len()}))
        }
        "operation" => {
            let operation = text(request, "operation")?;
            let query: Vec<String> = serde_json::from_value(request["query"].clone())?;
            let (mut settings, spotify, progress) = job()?;
            if let Some(file) = request["save_file"].as_str().filter(|f| !f.is_empty()) {
                settings.save_file = Some(file.to_string());
            }
            let mut dl = downloader(settings, spotify.clone(), progress)?;
            crate::ops::run(&operation, &mut dl, &query)?;
            spotify.save_cache();
            Ok(Value::Null)
        }
        "status" => {
            let (_, _, progress) = job()?;
            let items: Vec<Value> = progress
                .items
                .lock()
                .unwrap()
                .iter()
                .map(|i| {
                    json!({"name": i.name, "artist": i.artist, "album": i.album, "cover": i.cover,
                        "message": i18n::progress(&i.message), "progress": i.progress,
                        "done": i.done, "failed": i.failed, "path": i.path})
                })
                .collect();
            Ok(json!({"items": items, "log": logger::lines()}))
        }
        "cancel" => {
            job()?.2.cancel.store(true, Ordering::SeqCst);
            Ok(Value::Null)
        }
        "clear" => {
            job()?.2.items.lock().unwrap().clear();
            Ok(Value::Null)
        }
        "settings" => {
            let settings: Settings = serde_json::from_value(request["settings"].clone()).context("invalid settings")?;
            let mut s = state()?.lock().unwrap();
            crate::net::set_proxy(settings.proxy.as_deref())?;
            logger::set_level(&settings.log_level);
            s.spotify = Arc::new(Spotify::new(&settings));
            s.settings = settings;
            if request["save"] == true {
                // saved settings are meant to be there again next time
                s.settings.load_config = true;
                config::write_config(&s.settings)?;
            }
            Ok(snapshot(&s.settings))
        }
        "defaults" => Ok(json!(Settings::default())),
        "favourite" => {
            let song: Song = serde_json::from_value(request["song"].clone())?;
            let mut s = state()?.lock().unwrap();
            match s.favourites.iter().position(|f| f.id() == song.id()) {
                Some(i) => drop(s.favourites.remove(i)),
                None => s.favourites.push(song),
            }
            std::fs::write(config::favourites_file(), serde_json::to_vec_pretty(&s.favourites)?)?;
            Ok(json!(s.favourites))
        }
        // the address AVPlayer plays
        "stream" => {
            let song: Song = serde_json::from_value(request["song"].clone())?;
            let (settings, spotify, progress) = job()?;
            let url = match &song.download_url {
                Some(url) => url.clone(),
                None => Downloader::new(settings.clone(), spotify).map(|mut dl| {
                    dl.progress = progress;
                    dl
                })?
                .search(&song)?,
            };
            Ok(json!(crate::ytdlp::stream_url(&settings, &url)?))
        }
        "tool" => match text(request, "name")?.as_str() {
            "ffmpeg" => Ok(json!(i18n::tf("FFmpeg downloaded to {}", &[&crate::ffmpeg::download_ffmpeg()?.display()]))),
            "deno" => Ok(json!(i18n::tf("Deno downloaded to {}", &[&crate::ffmpeg::download_deno()?.display()]))),
            "update" => {
                let message = crate::ops_update_message()?;
                Ok(json!(match message.strip_prefix("New version available: ") {
                    Some(version) => i18n::tf("New version available: {}", &[&version]),
                    None => i18n::t("No updates available.").to_string(),
                }))
            }
            "config" => {
                config::write_config(&Settings::default())?;
                Ok(json!(i18n::tf("Config file generated at {}", &[&config::config_file().display()])))
            }
            other => bail!("Unknown tool: {other}"),
        },
        other => bail!("Unknown command: {other}"),
    }
}

fn respond(request: *const c_char) -> Value {
    let outcome = std::panic::catch_unwind(|| -> Result<Value> {
        if request.is_null() {
            bail!("no request");
        }
        // SAFETY: the caller passes a NUL terminated string that lives for the whole call
        let request = unsafe { CStr::from_ptr(request) }.to_str()?;
        handle(&serde_json::from_str(request)?)
    });
    match outcome {
        Ok(Ok(value)) => json!({"ok": value}),
        Ok(Err(e)) => json!({"error": format!("{e:#}")}),
        Err(_) => json!({"error": "internal error"}),
    }
}

/// Run one request. The answer must be given back to `spotdl_free`.
///
/// # Safety
/// `request` must be null or a valid NUL terminated string.
#[no_mangle]
pub unsafe extern "C" fn spotdl_call(request: *const c_char) -> *mut c_char {
    // JSON escapes NUL characters, so the conversion cannot fail
    CString::new(respond(request).to_string()).unwrap_or_default().into_raw()
}

/// # Safety
/// `answer` must be null or a pointer from `spotdl_call` that has not been freed yet.
#[no_mangle]
pub unsafe extern "C" fn spotdl_free(answer: *mut c_char) {
    if !answer.is_null() {
        drop(CString::from_raw(answer));
    }
}
