//! Thin wrapper around the `yt-dlp` executable.
use crate::config::{temp_path, Settings};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn command(settings: &Settings) -> Result<Command> {
    let binary = std::env::var_os("SPOTDL_YTDLP")
        .map(PathBuf::from)
        .or_else(|| crate::ffmpeg::which("yt-dlp"))
        .or_else(|| crate::ffmpeg::local("yt-dlp"))
        .context("yt-dlp is not installed (https://github.com/yt-dlp/yt-dlp#installation)")?;
    let mut cmd = crate::ffmpeg::helper(binary);
    cmd.args(["--no-warnings", "--encoding", "utf-8", "--retries", "5"]);
    if let Some(deno) = crate::ffmpeg::local("deno") {
        cmd.arg("--js-runtimes").arg(format!("deno:{}", deno.display()));
    }
    if let Some(c) = &settings.cookie_file {
        cmd.arg("--cookies").arg(c);
    }
    if let Some(p) = &settings.proxy {
        cmd.arg("--proxy").arg(p);
    }
    if let Some(a) = &settings.yt_dlp_args {
        cmd.args(shlex::split(a).ok_or_else(|| anyhow!("invalid --yt-dlp-args"))?);
    }
    Ok(cmd)
}

/// `yt-dlp -J` of a URL or search expression.
pub fn info(settings: &Settings, target: &str, flat: bool) -> Result<Value> {
    let mut cmd = command(settings)?;
    cmd.arg("-J");
    if flat {
        cmd.arg("--flat-playlist");
    }
    let out = cmd.arg("--").arg(target).output()?;
    if !out.status.success() {
        bail!("YT-DLP error - {target}: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// The direct address of a song's audio, in the m4a form Apple's player understands.
pub fn stream_url(settings: &Settings, url: &str) -> Result<String> {
    let mut cmd = command(settings)?;
    let out = cmd.args(["-g", "-f", "bestaudio[ext=m4a]/best[ext=mp4]/best", "--no-playlist", "--"]).arg(url).output()?;
    let found = String::from_utf8_lossy(&out.stdout).lines().next().map(str::to_string);
    match found {
        Some(address) if out.status.success() => Ok(address),
        _ => bail!("YT-DLP error - {url}: {}", String::from_utf8_lossy(&out.stderr).trim()),
    }
}

pub struct Download {
    pub path: PathBuf,
    pub abr: Option<u32>,
}

/// Download the best audio into the temp folder.
pub fn download(settings: &Settings, url: &str, stem: &str, mut progress: impl FnMut(u8)) -> Result<Download> {
    // YouTube answers 403 now and then; a fresh extraction usually gets through
    for _ in 0..2 {
        match attempt(settings, url, stem, &mut progress) {
            Err(e) if e.to_string().contains("HTTP Error 403") => {
                log::debug!("Retrying {url} after HTTP 403");
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            result => return result,
        }
    }
    attempt(settings, url, stem, &mut progress)
}

fn attempt(settings: &Settings, url: &str, stem: &str, progress: &mut impl FnMut(u8)) -> Result<Download> {
    let format = match settings.format.as_str() {
        "m4a" => "bestaudio[ext=m4a]/bestaudio/best",
        "opus" => "bestaudio[ext=webm]/bestaudio/best",
        _ => "bestaudio/best",
    };
    let mut cmd = command(settings)?;
    cmd.args(["-f", format, "--newline", "--no-playlist", "--progress", "--force-overwrites"]);
    cmd.arg("-o").arg(temp_path().join(format!("{stem}.%(ext)s")));
    cmd.args(["--progress-template", "download:PROG %(progress._percent_str)s"]);
    cmd.args(["--print", "after_move:DONE %(abr)s|%(filepath)s", "--no-simulate"]);
    if settings.sponsor_block {
        cmd.args(["--sponsorblock-remove", "sponsor,intro,outro,selfpromo,preview,filler,interaction,music_offtopic"]);
        if let Ok(f) = crate::ffmpeg::resolve(&settings.ffmpeg) {
            cmd.arg("--ffmpeg-location").arg(f);
        }
    }
    let mut child = cmd.arg("--").arg(url).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let mut done = None;
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let line = line?;
        if let Some(p) = line.strip_prefix("PROG ") {
            if let Ok(p) = p.trim().trim_end_matches('%').parse::<f32>() {
                progress(p as u8);
            }
        } else if let Some(rest) = line.strip_prefix("DONE ") {
            if let Some((abr, path)) = rest.split_once('|') {
                done = Some(Download {
                    path: PathBuf::from(path),
                    abr: abr.parse::<f32>().ok().map(|a| a as u32),
                });
            }
        }
    }
    let status = child.wait()?;
    let errors = errors.join().unwrap_or_default();
    match done {
        Some(d) if status.success() => Ok(d),
        _ => {
            if crate::ffmpeg::which("deno").or_else(|| crate::ffmpeg::local("deno")).is_none() {
                log::warn!("Some YouTube downloads require Deno. Run spotdl --download-deno or install it system-wide.");
            }
            bail!("YT-DLP download error - {url}: {}", errors.trim())
        }
    }
}
