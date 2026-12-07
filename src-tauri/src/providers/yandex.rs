use yamuse::Client;
use yamuse::download::Downloader;

// Вспомогательная функция для поиска
pub async fn search_tracks(client: &Client, query: &str) -> Result<Vec<serde_json::Value>, String> {
    let results = client.search(query, Default::default()).await
        .map_err(|e| format!("Ошибка поиска yamuse: {}", e))?;

    let mut tracks = Vec::new();
    for track in results.track_results() {
        let id_str = track.id.as_ref().map(|i| i.to_string()).unwrap_or_default();
        
        tracks.push(serde_json::json!({
            "title": track.title.as_deref().unwrap_or("Unknown"),
            "artist": track.artists_name(),
            "cover_url": "",
            "stream_url": id_str,
            "source": "yandex"
        }));
    }
    Ok(tracks)
}

// Вспомогательная функция для скачивания и получения байтов
pub async fn get_track_bytes(client: &Client, track_id: &str) -> Result<Vec<u8>, String> {
    println!("Rust (yandex): Пытаюсь скачать трек ID: {}", track_id);
    
    let id: i64 = track_id.parse().map_err(|_| "Неверный ID трека")?;

    // Получаем lossless-информацию (FLAC)
    let info = client.track_lossless_info(id, "lossless").await
        .map_err(|e| format!("Ошибка получения FLAC ссылки: {}", e))?;

    // Создаём временный файл в системной папке Temp
    let temp_path = std::env::temp_dir().join(format!("sadamuz_track_{}.flac", id));
    let temp_path_str = temp_path.to_str().ok_or("Ошибка пути к временному файлу")?;
    
    // Скачиваем в файл
    Downloader::new(client.transport(), info.links())
        .maybe_encraw_key(info.key.clone())
        .to_file(temp_path_str)
        .await
        .map_err(|e| format!("Ошибка скачивания: {}", e))?;

    // Читаем файл в память
    let bytes = std::fs::read(&temp_path).map_err(|e| format!("Ошибка чтения файла: {}", e))?;
    
    // Удаляем временный файл
    let _ = std::fs::remove_file(&temp_path);

    // В конце get_track_bytes, перед Ok(bytes):
    println!("Rust (yandex): Скачано {} байт. Первые байты: {:?}", 
    bytes.len(), String::from_utf8_lossy(&bytes[..50.min(bytes.len())]));
    Ok(bytes)
}