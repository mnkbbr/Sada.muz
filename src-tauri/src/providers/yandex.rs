use yamuse::Client;
use yamuse::download::Downloader;

pub async fn search_tracks(client: &Client, query: &str) -> Result<Vec<serde_json::Value>, String> {
    let results = client.search(query, Default::default()).await
        .map_err(|e| format!("Ошибка поиска yamuse: {}", e))?;

    let mut tracks = Vec::new();
    for track in results.track_results() {
        let id_str = track.id.as_ref().map(|i| i.to_string()).unwrap_or_default();
        
        // 1. Форматируем длительность
        let duration_ms = track.duration_ms.unwrap_or(0);
        let duration_secs = duration_ms / 1000;
        let duration_str = format!("{}:{:02}", duration_secs / 60, duration_secs % 60);

        // 2. Достаем обложку
        let mut cover_url = String::new();
        if let Some(cover_uri) = &track.cover_uri {
            // cover_uri приходит как avatars.yandex.net/get-music-content/...
            // Меняем %% на 400x400 и добавляем https://
            let formatted_cover = cover_uri.replace("%%", "400x400");
            cover_url = format!("https://{}", formatted_cover);
        }

        tracks.push(serde_json::json!({
            "title": track.title.as_deref().unwrap_or("Unknown"),
            "artist": track.artists_name(),
            "cover_url": cover_url,
            "stream_url": id_str,
            "duration": duration_str, // <-- строка М:СС
            "source": "yandex"
        }));
    }
    Ok(tracks)
}

pub async fn get_track_bytes(client: &Client, track_id: &str) -> Result<Vec<u8>, String> {
    println!("Rust (yandex): Пытаюсь скачать трек ID: {}", track_id);
    
    let id: i64 = track_id.parse().map_err(|_| "Неверный ID трека")?;

    let info = client.track_lossless_info(id, "lossless").await
        .map_err(|e| format!("Ошибка получения FLAC ссылки: {}", e))?;

    let temp_path = std::env::temp_dir().join(format!("sadamuz_track_{}.flac", id));
    let temp_path_str = temp_path.to_str().ok_or("Ошибка пути к временному файлу")?;
    
    Downloader::new(client.transport(), info.links())
        .maybe_encraw_key(info.key.clone())
        .to_file(temp_path_str)
        .await
        .map_err(|e| format!("Ошибка скачивания: {}", e))?;

    let bytes = std::fs::read(&temp_path).map_err(|e| format!("Ошибка чтения файла: {}", e))?;
    let _ = std::fs::remove_file(&temp_path);

    println!("Rust (yandex): Скачано {} байт. Первые байты: {:?}", 
    bytes.len(), String::from_utf8_lossy(&bytes[..50.min(bytes.len())]));
    Ok(bytes)
}