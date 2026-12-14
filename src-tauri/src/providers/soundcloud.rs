use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use serde_json::Value;

use super::{configure_ffmpeg, ffmpeg_status, format_duration, hide_console, unique_suffix, ytdlp_path};

pub async fn search_tracks(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let query = query.to_string();
    tokio::task::spawn_blocking(move || search_tracks_blocking(&query))
        .await
        .map_err(|e| format!("Ошибка поиска: {}", e))?
}

fn search_tracks_blocking(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let mut cmd = Command::new(ytdlp_path());
    cmd.args([
        "--dump-json",
        "--no-warnings",
        "--flat-playlist",
        &format!("scsearch5:{}", query),
    ]);
    hide_console(&mut cmd);

    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить yt-dlp. Убедись, что он установлен. Ошибка: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp search error: {}", err));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }

        if let Ok(json) = serde_json::from_str::<Value>(line) {
            let title = json["title"].as_str().unwrap_or("Unknown").to_string();
            let artist = json["uploader"].as_str().unwrap_or("Unknown").to_string();

            let url = json["webpage_url"]
                .as_str()
                .or_else(|| json["url"].as_str())
                .unwrap_or("")
                .to_string();

            let duration_str = json["duration"]
                .as_f64()
                .map(|secs| format_duration(secs.max(0.0) as u64))
                .unwrap_or_else(|| "0:00".to_string());

            let mut cover_url = String::new();

            if let Some(thumb) = json["thumbnail"].as_str() {
                cover_url = thumb.to_string();
            } else if let Some(thumbnails) = json["thumbnails"].as_array() {
                if let Some(last) = thumbnails.last() {
                    if let Some(u) = last["url"].as_str() {
                        cover_url = u.to_string();
                    }
                }
            } else if let Some(art) = json["artwork_url"].as_str() {
                cover_url = art.to_string();
            }

            results.push(serde_json::json!({
                "title": title,
                "artist": artist,
                "cover_url": cover_url,
                "stream_url": url,
                "duration": duration_str,
                "source": "soundcloud"
            }));
        }
    }

    Ok(results)
}

pub fn get_playlist_tracks_blocking<F>(
    url: &str,
    mut on_track: F,
) -> Result<Vec<serde_json::Value>, String>
where
    F: FnMut(usize, serde_json::Value),
{
    let mut cmd = Command::new(ytdlp_path());
    if url.trim_start().starts_with('-') {
        return Err("Некорректная ссылка на плейлист".to_string());
    }
    cmd.args(["--dump-json", "--ignore-errors", "--no-warnings", "--", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide_console(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить yt-dlp: {}", e))?;

    let stdout = child.stdout.take().ok_or("Не удалось получить stdout")?;
    let reader = BufReader::new(stdout);
    let mut results = Vec::new();
    let mut count = 0;

    for line in reader.lines() {
        let Ok(line_str) = line else { continue };
        if line_str.trim().is_empty() {
            continue;
        }

        if let Ok(json) = serde_json::from_str::<Value>(&line_str) {
            count += 1;

            let webpage_url = json["webpage_url"]
                .as_str()
                .or_else(|| json["url"].as_str())
                .unwrap_or("")
                .to_string();

            if webpage_url.is_empty() {
                continue;
            }

            let title = json["title"].as_str().unwrap_or("Без названия").to_string();

            let artist = json["uploader"]
                .as_str()
                .or_else(|| json["channel"].as_str())
                .or_else(|| json["creator"].as_str())
                .unwrap_or("Неизвестный исполнитель")
                .to_string();

            let cover_url = json["thumbnail"]
                .as_str()
                .or_else(|| {
                    json["thumbnails"]
                        .as_array()
                        .and_then(|a| a.last())
                        .and_then(|t| t["url"].as_str())
                })
                .unwrap_or("")
                .to_string();

            let duration_str = if let Some(secs) = json["duration"].as_f64() {
                format_duration(secs.max(0.0) as u64)
            } else {
                json["duration_string"].as_str().unwrap_or("0:00").to_string()
            };

            let track_json = serde_json::json!({
                "title": title,
                "artist": artist,
                "cover_url": cover_url,
                "stream_url": webpage_url,
                "duration": duration_str,
                "source": "soundcloud"
            });

            on_track(count, track_json.clone());
            results.push(track_json);
        }
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    if results.is_empty() && !status.success() {
        return Err("yt-dlp не смог прочитать плейлист по этой ссылке".to_string());
    }

    Ok(results)
}

pub async fn get_track_bytes(url: &str) -> Result<Vec<u8>, String> {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || get_track_bytes_blocking(&url))
        .await
        .map_err(|e| format!("Ошибка загрузки: {}", e))?
}

fn get_track_bytes_blocking(url: &str) -> Result<Vec<u8>, String> {
    if url.trim_start().starts_with('-') {
        return Err("Некорректная ссылка на трек".to_string());
    }
    let temp_path = std::env::temp_dir().join(format!(
        "sadamuz_sc_{}_{}.mp3",
        std::process::id(),
        unique_suffix()
    ));
    let temp_path_str = temp_path.to_str().ok_or("Ошибка пути")?;

    let (ffmpeg, ffmpeg_ok) = ffmpeg_status();
    if !ffmpeg_ok {
        return Err(format!(
            "ffmpeg не найден или не запускается ({}). Положите ffmpeg.exe в C:\\bin или задайте SADAMUZ_FFMPEG.",
            ffmpeg.display()
        ));
    }

    let mut cmd = Command::new(ytdlp_path());
    configure_ffmpeg(&mut cmd);
    cmd.args([
        "-x",
        "--audio-format",
        "mp3",
        "--audio-quality",
        "0",
        "-o",
        temp_path_str,
        "--no-playlist",
        "--no-part",
        "--file-access-retries",
        "10",
        "--retries",
        "10",
        "--",
        url,
    ]);
    hide_console(&mut cmd);

    let output = cmd
        .output()
        .map_err(|e| format!("Ошибка запуска yt-dlp: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("yt-dlp download error: {}", err));
    }

    let bytes = std::fs::read(&temp_path).map_err(|e| format!("Ошибка чтения файла: {}", e))?;
    let _ = std::fs::remove_file(&temp_path);

    Ok(bytes)
}