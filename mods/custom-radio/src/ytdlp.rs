//! YouTube / `yt-dlp` playlist & video resolver for Custom Radio stations.
//!
//! Uses `yt-dlp.exe` asynchronously on a background thread (never blocking the game or UI):
//! 1. `yt-dlp --flat-playlist -J --no-warnings <url>` extracts the track list (title, uploader/channel, duration, URL).
//! 2. On demand for the active track, `yt-dlp -f "bestaudio[ext=m4a]/bestaudio" -g --no-warnings <track_url>` resolves
//!    a direct audio stream URL fed to our WASAPI decoder (`ffmpeg` or Windows Media Foundation).

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::util::Json;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct YtTrack {
    pub title: String,
    pub artist: String,
    pub page_url: String,
    pub duration_ms: u64,
}

/// Resolves a YouTube video or playlist URL into a list of tracks via `yt-dlp --flat-playlist -J`.
pub fn fetch_playlist(ytdlp: &Path, url: &str) -> Result<Vec<YtTrack>, String> {
    let out = Command::new(ytdlp)
        .creation_flags(CREATE_NO_WINDOW)
        .args(["--flat-playlist", "-J", "--no-warnings", "--playlist-end", "150", url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to run yt-dlp: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("yt-dlp error: {}", err.lines().next().unwrap_or("unknown")));
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let root = Json::parse(&text).ok_or("yt-dlp returned invalid JSON")?;

    let mut tracks = Vec::new();
    if let Some(entries) = root.get("entries").and_then(Json::as_arr) {
        for e in entries {
            if let Some(t) = parse_entry(e) {
                tracks.push(t);
            }
        }
    } else if let Some(t) = parse_entry(&root) {
        tracks.push(t);
    }

    if tracks.is_empty() {
        return Err("yt-dlp found 0 playable entries".into());
    }
    Ok(tracks)
}

fn parse_entry(v: &Json) -> Option<YtTrack> {
    let title = v.get("title").and_then(Json::as_str)?.trim();
    if title.is_empty() || title == "[Deleted video]" || title == "[Private video]" {
        return None;
    }
    let artist = v
        .get("artist")
        .or_else(|| v.get("channel"))
        .or_else(|| v.get("uploader"))
        .and_then(Json::as_str)
        .unwrap_or("YouTube")
        .trim()
        .to_string();

    let page_url = if let Some(u) = v.get("webpage_url").or_else(|| v.get("url")).and_then(Json::as_str) {
        if u.starts_with("http://") || u.starts_with("https://") {
            u.to_string()
        } else {
            format!("https://www.youtube.com/watch?v={u}")
        }
    } else if let Some(id) = v.get("id").and_then(Json::as_str) {
        format!("https://www.youtube.com/watch?v={id}")
    } else {
        return None;
    };

    let dur_ms = v.get("duration").and_then(Json::as_f64).map(|s| (s.max(0.0) * 1000.0) as u64).unwrap_or(0);

    // If title looks like "Artist - Song", split nicely when uploader is generic.
    let (final_artist, final_title) = if let Some((a, s)) = title.split_once(" - ") {
        (a.trim().to_string(), s.trim().to_string())
    } else {
        (artist, title.to_string())
    };

    Some(YtTrack { title: final_title, artist: final_artist, page_url, duration_ms: dur_ms })
}

/// Resolves a single YouTube video URL to a direct playable audio stream URL.
pub fn resolve_audio_stream_url(ytdlp: &Path, page_url: &str) -> Result<String, String> {
    let out = Command::new(ytdlp)
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-f", "bestaudio[ext=m4a]/bestaudio", "-g", "--no-warnings", "--no-playlist", page_url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to run yt-dlp -g: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("yt-dlp -g error: {}", err.lines().next().unwrap_or("unknown")));
    }

    let stream_url = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("http://") || l.starts_with("https://"))
        .ok_or("yt-dlp -g returned no stream URL")?
        .to_string();
    Ok(stream_url)
}
