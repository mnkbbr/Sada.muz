use std::process::Command;
use serde_json::Value;

pub async fn search_tracks(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let output = Command::new("C:\\bin\\yt-dlp.exe")
        .args(&[
            "--dump-json",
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

            results.push(serde_json::json!({
                "title": title,
                "artist": artist,
                "cover_url": "",
                "stream_url": url,
                "duration": duration_str, // <-- строка М:СС
                "source": "soundcloud"
            }));
        }
    }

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