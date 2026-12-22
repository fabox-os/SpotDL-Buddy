//! ffmpeg / deno discovery, download and conversion.
use crate::config::spotdl_path;
use anyhow::{anyhow, bail, Result};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// A command for a helper program; on Windows it must not pop up a console window.
pub fn helper(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub fn which(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths).map(|d| d.join(exe(name))).find(|p| p.is_file())
}

pub fn local(name: &str) -> Option<PathBuf> {
    let p = spotdl_path().join(exe(name));
    p.is_file().then_some(p)
}

/// Resolve the configured ffmpeg to an existing executable.
pub fn resolve(ffmpeg: &str) -> Result<PathBuf> {
    let found = if ffmpeg == "ffmpeg" {
        which("ffmpeg").or_else(|| local("ffmpeg"))
    } else {
        Some(PathBuf::from(ffmpeg)).filter(|p| p.is_file())
    };
    found.ok_or_else(|| {
        anyhow!("FFmpeg is not installed. Run `spotdl --download-ffmpeg` or pass `--ffmpeg /path/to/ffmpeg`.")
    })
}

fn make_executable(_path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(_path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

pub fn download_ffmpeg() -> Result<PathBuf> {
    let os = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        o => o,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "x86" => "ia32",
        "aarch64" => "arm64",
        a => a,
    };
    let url = format!("https://github.com/eugeneware/ffmpeg-static/releases/download/b4.4/{os}-{arch}");
    let path = spotdl_path().join(exe("ffmpeg"));
    std::fs::write(&path, crate::net::bytes(&url)?)?;
    make_executable(&path)?;
    Ok(path)
}

pub fn download_deno() -> Result<PathBuf> {
    let os = match std::env::consts::OS {
        "windows" => "pc-windows-msvc",
        "macos" => "apple-darwin",
        "linux" => "unknown-linux-gnu",
        _ => bail!("Deno binary is not available for your system."),
    };
    let version = crate::net::text("https://dl.deno.land/release-latest.txt")?;
    let url = format!(
        "https://dl.deno.land/release/{}/deno-{}-{os}.zip",
        version.trim(),
        std::env::consts::ARCH
    );
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(crate::net::bytes(&url)?))?;
    let mut data = Vec::new();
    archive.by_name(&exe("deno"))?.read_to_end(&mut data)?;
    let path = spotdl_path().join(exe("deno"));
    std::fs::write(&path, data)?;
    make_executable(&path)?;
    Ok(path)
}

fn codec_args(format: &str) -> &'static [&'static str] {
    match format {
        "flac" => &["-codec:a", "flac", "-sample_fmt", "s16"],
        "ogg" => &["-codec:a", "libvorbis"],
        "opus" => &["-codec:a", "libopus"],
        "m4a" => &["-codec:a", "aac"],
        "wav" => &["-codec:a", "pcm_s16le"],
        _ => &["-codec:a", "libmp3lame"],
    }
}

fn clock(s: &str) -> Option<f64> {
    let s = s.split([',', ' ']).next()?;
    let mut total = 0.0;
    for part in s.split(':') {
        total = total * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(total)
}

pub fn build_args(
    input: &Path,
    output: &Path,
    format: &str,
    bitrate: Option<&str>,
    extra: Option<&str>,
) -> Vec<String> {
    let in_ext = input.extension().and_then(|e| e.to_str()).unwrap_or_default();
    let mut args: Vec<String> = vec!["-nostdin".into(), "-y".into(), "-i".into(), input.to_string_lossy().into()];
    args.extend(["-movflags", "+faststart", "-progress", "-", "-nostats"].map(String::from));
    let copyable = (format == "opus" && in_ext == "webm") || (format == "m4a" && in_ext == "m4a");
    if format == "opus" && in_ext != "webm" {
        args.extend(["-c:a", "libopus"].map(String::from));
    } else if copyable && bitrate.is_none() && extra.is_none() {
        args.extend(["-vn", "-c:a", "copy"].map(String::from));
    } else {
        args.extend(codec_args(format).iter().map(|s| s.to_string()));
    }
    if let Some(b) = bitrate {
        let flag = if b.chars().all(|c| c.is_ascii_digit()) { "-q:a" } else { "-b:a" };
        args.extend([flag.to_string(), b.to_string()]);
    }
    if let Some(e) = extra {
        args.extend(shlex::split(e).unwrap_or_default());
    }
    args.push(output.to_string_lossy().into());
    args
}

/// Run ffmpeg, reporting progress in percent. On failure returns the log.
pub fn convert(ffmpeg: &Path, args: &[String], mut progress: impl FnMut(u8)) -> Result<()> {
    let mut child = helper(ffmpeg).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let stderr = child.stderr.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let tx2 = tx.clone();
    let readers = [
        std::thread::spawn(move || {
            BufReader::new(stderr).split(b'\n').map_while(Result::ok).for_each(|l| {
                let _ = tx.send(String::from_utf8_lossy(&l).into_owned());
            })
        }),
        std::thread::spawn(move || {
            BufReader::new(stdout).lines().map_while(Result::ok).for_each(|l| {
                let _ = tx2.send(l);
            })
        }),
    ];
    let mut log = String::new();
    let mut total = None;
    for line in rx {
        if total.is_none() {
            total = line.trim().strip_prefix("Duration: ").and_then(clock);
        }
        if let (Some(t), Some(now)) = (total, line.strip_prefix("out_time=").and_then(clock)) {
            progress((now / t * 100.0).clamp(0.0, 100.0) as u8);
        } else {
            log.push_str(&line);
            log.push('\n');
        }
    }
    for r in readers {
        let _ = r.join();
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("ffmpeg exited with {status}\narguments: {args:?}\n{log}");
    }
    progress(100);
    Ok(())
}
