use serde::{Deserialize, Serialize};
use reqwest::Client;

#[derive(Debug, Serialize, Deserialize)]
pub struct AudiusTrack {
    pub id: String,
    pub title: String,
    pub user: AudiusUser,
    pub artwork: Option<AudiusArtwork>,
    // Ссылка на стрим мы получим отдельным запросом
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AudiusUser {
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AudiusArtwork {
    #[serde(rename = "150x150")]
    pub small: String,
    #[serde(rename = "480x480")]
    pub medium: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct AudiusSearchResponse {
    data: Vec<AudiusTrack>,
}

// Функция для поиска. Возвращает список треков в формате, который поймет твой фронтенд.
pub async fn search_tracks(query: &str) -> Result<Vec<serde_json::Value>, String> {
    let client = Client::new();
    let api_key = "YOUR_AUDIUS_API_KEY"; // ЗАМЕНИ НА СВОЙ КЛЮЧ

    let url = format!(
        "https://api.audius.co/v1/tracks/search?query={}&app_name=SadaMuz&api_key={}",
        query, api_key
    );

    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    
    if !resp.status().is_success() {
        return Err(format!("Audius API error: {}", resp.status()));
    }

    let search_resp: AudiusSearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    
    let mut results = Vec::new();
    for track in search_resp.data {
        // Формируем объект, который ждет твой main.js (title, artist, cover_url, stream_url)
        // stream_url мы пока оставим как id трека, а получать будем отдельно
        results.push(serde_json::json!({
            "title": track.title,
            "artist": track.user.name,
            "cover_url": track.artwork.map(|a| a.medium).unwrap_or_default(),
            "stream_url": track.id, // Временно кладем ID, чтобы потом запросить стрим
            "source": "audius"
        }));
    }

    Ok(results)
}

// Функция для получения прямой ссылки на аудиопоток по ID трека
pub async fn get_stream_url(track_id: &str) -> Result<String, String> {
    let client = Client::new();
    let api_key = "0x884192b280742ba53a6740214fe3ff8b3180e966"; // ЗАМЕНИ НА СВОЙ КЛЮЧ

    let url = format!(
        "https://api.audius.co/v1/tracks/{}/stream?app_name=SadaMuz&api_key={}",
        track_id, api_key
    );

    // Audius возвращает редирект на прямой файл, поэтому мы просто следуем за ним
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    
    if !resp.status().is_success() {
        return Err(format!("Audius stream error: {}", resp.status()));
    }

    // Финальный URL после всех редиректов
    Ok(resp.url().to_string())
}