use serde::{Deserialize, Serialize};
use reqwest::Client;

#[derive(Debug, Serialize, Deserialize)]
pub struct AudiusTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub user: AudiusUser,
    pub artwork: Option<AudiusArtwork>,
    #[serde(default)]
    pub duration: i64,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct AudiusUser {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct AudiusArtwork {
    #[serde(rename = "150x150", default)]
    pub small: String,
    #[serde(rename = "480x480", default)]
    pub medium: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct AudiusSearchResponse {
    data: Vec<AudiusTrack>,
}

pub async fn search_tracks(query: &str, api_key: &str) -> Result<Vec<serde_json::Value>, String> {
    let client = Client::new();
    let resp = client
        .get("https://api.audius.co/v1/tracks/search")
        .query(&[
            ("query", query),
            ("app_name", "SadaMuz"),
            ("api_key", api_key),
        ])
        .send()
        .await
        .map_err(|_| "Audius: ошибка запроса".to_string())?;
    
    if !resp.status().is_success() {
        return Err(format!("Audius API error: {}", resp.status()));
    }

    let search_resp: AudiusSearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    
    let mut results = Vec::new();
    for track in search_resp.data {
        let duration_str = super::format_duration(track.duration.max(0) as u64);
        
        results.push(serde_json::json!({
            "title": track.title,
            "artist": track.user.name,
            "cover_url": track.artwork.map(|a| a.medium).unwrap_or_default(),
            "stream_url": track.id,
            "duration": duration_str,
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

    let resp = client.get(&url).send().await.map_err(|_| "Audius: ошибка запроса".to_string())?;
    
    if !resp.status().is_success() {
        return Err(format!("Audius stream error: {}", resp.status()));
    }

    Ok(resp.url().to_string())
}