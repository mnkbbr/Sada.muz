use std::process::Command;

use serde_json::Value;

use super::{configure_ffmpeg, ffmpeg_status, format_duration, hide_console, unique_suffix, ytdlp_path};

// Поиск через yt-dlp (ytsearch)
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
        "--flat-playlist",
        "--no-warnings",
        &format!("ytsearch5:{}", query),
    ]);
    hide_console(&mut cmd);

    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить yt-dlp: {}", e))?;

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

            let artist = json["channel"]
                .as_str()
                .or_else(|| json["uploader"].as_str())
                .unwrap_or("Unknown")
                .to_string();

            // В flat-выдаче yt-dlp обычно отдаёт url, а не webpage_url.
            let url = json["webpage_url"]
                .as_str()
                .or_else(|| json["url"].as_str())
                .unwrap_or("")
                .to_string();

            let duration_str = if let Some(duration_string) = json["duration_string"].as_str() {
                duration_string.to_string()
            } else if let Some(duration) = json["duration"].as_f64() {
                format_duration(duration.max(0.0) as u64)
            } else {
                "0:00".to_string()
            };

            let cover_url = json["thumbnail"].as_str().unwrap_or("").to_string();

            results.push(serde_json::json!({
                "title": title,
                "artist": artist,
                "cover_url": cover_url,
                "stream_url": url,
                "duration": duration_str,
                "source": "youtube"
            }));
        }
    }

    Ok(results)
}

// Скачивание аудио через yt-dlp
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
        "sadamuz_yt_{}_{}.mp3",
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
        "-f",
        "bestaudio/best",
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