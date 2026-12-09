use std::process::{Command, Stdio};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use tauri::Emitter;

pub async fn search_tracks(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let output = Command::new("C:\\bin\\yt-dlp.exe")
        .args(&[
            "--dump-json",
            "--no-warnings",
            "--flat-playlist",
            &format!("scsearch5:{}", query)
        ])
        .output()
        .map_err(|e| format!("Не удалось запустить yt-dlp. Убедись, что он в PATH. Ошибка: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp search error: {}", err));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() { continue; }
        
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            let title = json["title"].as_str().unwrap_or("Unknown").to_string();
            let artist = json["uploader"].as_str().unwrap_or("Unknown").to_string();
            let url = json["webpage_url"].as_str().unwrap_or("").to_string();
            
            let duration_secs = json["duration"].as_f64().unwrap_or(0.0) as u64;
            let duration_str = format!("{}:{:02}", duration_secs / 60, duration_secs % 60);

            // === ПОИСК ОБЛОЖКИ ===
            let mut cover_url = String::new();
            
            // 1. Пробуем поле thumbnail
            if let Some(thumb) = json["thumbnail"].as_str() {
                cover_url = thumb.to_string();
            } 
            // 2. Если нет, ищем в массиве thumbnails (берем последний, самый большой)
            else if let Some(thumbnails) = json["thumbnails"].as_array() {
                if let Some(last) = thumbnails.last() {
                    if let Some(url) = last["url"].as_str() {
                        cover_url = url.to_string();
                    }
                }
            }
            // 3. Если нет, пробуем artwork_url (иногда встречается)
            else if let Some(art) = json["artwork_url"].as_str() {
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

// Импорт плейлиста по ссылке
pub async fn get_playlist_tracks<F>(url: &str, mut on_track: F) -> Result<Vec<serde_json::Value>, String> 
where 
    F: FnMut(usize, serde_json::Value)
{
    let mut child = Command::new("C:\\bin\\yt-dlp.exe")
        .args(&[
            "--dump-json",
            "--ignore-errors",
            "--no-warnings",
            url
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null()) 
        .spawn()
        .map_err(|e| format!("Не удалось запустить yt-dlp: {}", e))?;

    let stdout = child.stdout.take().ok_or("Не удалось получить stdout")?;
    let reader = BufReader::new(stdout);
    let mut results = Vec::new();
    let mut count = 0;

    for line in reader.lines() {
        if let Ok(line_str) = line {
            if line_str.trim().is_empty() { continue; }
            
            if let Ok(json) = serde_json::from_str::<Value>(&line_str) {
                count += 1;

                let webpage_url = json["webpage_url"].as_str()
                    .or_else(|| json["url"].as_str())
                    .unwrap_or("").to_string();
                
                if webpage_url.is_empty() { continue; }

                let title = json["title"].as_str()
                    .unwrap_or("Без названия")
                    .to_string();

                let artist = json["uploader"].as_str()
                    .or_else(|| json["channel"].as_str())
                    .or_else(|| json["creator"].as_str())
                    .unwrap_or("Неизвестный исполнитель")
                    .to_string();

                // Берем обложку
                let cover_url = json["thumbnail"].as_str()
                    .or_else(|| json["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()))
                    .unwrap_or("").to_string();

                // Берем длительность
                let duration_str = if let Some(secs) = json["duration"].as_f64() {
                    format!("{}:{:02}", secs as u64 / 60, secs as u64 % 60)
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
    }

    let _ = child.wait();
    Ok(results)
}

pub async fn get_track_bytes(url: &str) -> Result<Vec<u8>, String> {
    let temp_dir = std::env::temp_dir();
    let temp_path = temp_dir.join(format!("sadamuz_sc_{}.mp3", std::process::id()));
    let temp_path_str = temp_path.to_str().ok_or("Ошибка пути")?;

    let output = Command::new("C:\\bin\\yt-dlp.exe")
        .args(&[
            "-x",
            "--audio-format", "mp3",
            "-o", temp_path_str,
            "--no-playlist",
            "--no-part",
            "--file-access-retries", "10", 
            "--retries", "10",            
            url
        ])
        .output()
        .map_err(|e| format!("Ошибка запуска yt-dlp: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp download error: {}", err));
    }

    std::thread::sleep(std::time::Duration::from_millis(300));

    let bytes = std::fs::read(&temp_path).map_err(|e| format!("Ошибка чтения файла: {}", e))?;
    let _ = std::fs::remove_file(&temp_path);

    Ok(bytes)
}