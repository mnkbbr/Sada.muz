use serde::{Deserialize, Serialize};
use reqwest::Client;

#[derive(Debug, Serialize, Deserialize)]
pub struct AudiusTrack {
    pub id: String,
    pub title: String,
    pub user: AudiusUser,
    pub artwork: Option<AudiusArtwork>,
    pub duration: i64, // <-- добавил поле (секунды)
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

pub async fn search_tracks(query: &str, api_key: &str) -> Result<Vec<serde_json::Value>, String> {
    let client = Client::new();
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
        // Форматируем длительность (Audius отдает секунды)
        let duration_str = format!("{}:{:02}", track.duration / 60, track.duration % 60);
        
        results.push(serde_json::json!({
            "title": track.title,
            "artist": track.user.name,
            "cover_url": track.artwork.map(|a| a.medium).unwrap_or_default(),
            "stream_url": track.id,
            "duration": duration_str, // <-- строка М:СС
            "source": "audius"
        }));
    }

    Ok(results)
}

pub async fn get_stream_url(track_id: &str, api_key: &str) -> Result<String, String> {
    let client = Client::new();
    let url = format!(
        "https://api.audius.co/v1/tracks/{}/stream?app_name=SadaMuz&api_key={}",
        track_id, api_key
    );

    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    
    if !resp.status().is_success() {
        return Err(format!("Audius stream error: {}", resp.status()));
    }

    Ok(resp.url().to_string())
}