use std::collections::HashMap;
use std::path::PathBuf;

use tokio::io::AsyncWriteExt;

use yamuse::download::Downloader;
use yamuse::models::Track;
use yamuse::Client;

fn track_to_json(track: &Track) -> serde_json::Value {
    let id_str = track
        .id
        .as_ref()
        .map(|id| id.to_string())
        .unwrap_or_default();

    let duration_ms = track.duration_ms.unwrap_or(0);
    let duration_str = super::format_duration((duration_ms / 1000).max(0) as u64);

    let mut cover_url = String::new();
    if let Some(cover_uri) = &track.cover_uri {
        let formatted_cover = cover_uri.replace("%%", "400x400");
        cover_url = if formatted_cover.starts_with("http://")
            || formatted_cover.starts_with("https://")
        {
            formatted_cover
        } else {
            format!("https://{}", formatted_cover)
        };
    }

    serde_json::json!({
        "title": track.title.as_deref().unwrap_or("Unknown"),
        "artist": track.artists_name(),
        "cover_url": cover_url,
        "stream_url": id_str,
        "duration": duration_str,
        "source": "yandex"
    })
}

pub async fn search_tracks(client: &Client, query: &str) -> Result<Vec<serde_json::Value>, String> {
    let results = client
        .search(query, Default::default())
        .await
        .map_err(|e| format!("Ошибка поиска yamuse: {}", e))?;

    Ok(results.track_results().iter().map(track_to_json).collect())
}

/// Ссылка на плейлист Яндекс.Музыки в одном из поддерживаемых видов.
#[derive(Debug, PartialEq)]
pub enum PlaylistRef {
    Kind { uid: Option<i64>, kind: i64 },
    Uuid(String),
}

/// Разбирает ссылку на плейлист Яндекс.Музыки.
///
/// Поддерживаются:
/// - `https://music.yandex.ru/users/<uid>/playlists/<kind>`
/// - `https://music.yandex.ru/playlists/<kind>` (плейлист текущего пользователя)
/// - `https://music.yandex.ru/playlists/<uuid>`
/// - `uid:kind`
pub fn parse_playlist_url(url: &str) -> Result<PlaylistRef, String> {
    let clean = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .trim()
        .trim_end_matches('/');

    if !clean.contains('/') {
        if let Some((uid, kind)) = clean.split_once(':') {
            let uid = uid
                .trim()
                .parse::<i64>()
                .map_err(|_| "Неверный ID владельца плейлиста".to_string())?;
            let kind = kind
                .trim()
                .parse::<i64>()
                .map_err(|_| "Неверный ID плейлиста".to_string())?;
            return Ok(PlaylistRef::Kind {
                uid: Some(uid),
                kind,
            });
        }
    }

    let parts: Vec<&str> = clean.split('/').filter(|part| !part.is_empty()).collect();
    let mut uid = None;
    let mut uid_present = false;
    let mut playlist_part = None;

    for (index, part) in parts.iter().enumerate() {
        if *part == "users" {
            if let Some(value) = parts.get(index + 1) {
                uid_present = true;
                uid = value.parse::<i64>().ok();
            }
        }
        if *part == "playlists" {
            playlist_part = parts.get(index + 1).copied();
        }
    }

    let playlist_part = playlist_part.ok_or("В ссылке не найден ID плейлиста")?;

    if let Ok(kind) = playlist_part.parse::<i64>() {
        if uid_present && uid.is_none() {
            return Err("В ссылке не числовой ID пользователя".to_string());
        }
        return Ok(PlaylistRef::Kind { uid, kind });
    }

    if playlist_part.len() >= 16 {
        return Ok(PlaylistRef::Uuid(playlist_part.to_string()));
    }

    Err("Не удалось разобрать ссылку на плейлист".to_string())
}

pub async fn get_playlist_tracks(
    client: &Client,
    url: &str,
) -> Result<Vec<serde_json::Value>, String> {
    let playlist = match parse_playlist_url(url)? {
        PlaylistRef::Kind { uid, kind } => client
            .user_playlist(kind, uid)
            .await
            .map_err(|e| format!("Не удалось получить плейлист: {}", e))?,
        PlaylistRef::Uuid(uuid) => client
            .playlist_by_uuid(&uuid)
            .await
            .map_err(|e| format!("Не удалось получить плейлист: {}", e))?,
    };

    let inline = playlist.full_tracks();
    let mut tracks: Vec<Track> = Vec::new();

    if !inline.is_empty() && inline.len() == playlist.tracks.len() {
        tracks = inline.into_iter().cloned().collect();
    } else {
        let ids: Vec<String> = playlist
            .tracks
            .iter()
            .filter_map(|short| short.id.as_ref().map(|id| id.to_string()))
            .collect();

        if !ids.is_empty() {
            if let Ok(fetched) = client.tracks(ids.iter()).await {
                let by_id: HashMap<String, Track> = fetched
                    .into_iter()
                    .filter_map(|track| {
                        let id = track.id.as_ref().map(|id| id.to_string())?;
                        Some((id, track))
                    })
                    .collect();
                tracks = ids
                    .iter()
                    .filter_map(|id| by_id.get(id).cloned())
                    .collect();
            }
        }

        if tracks.is_empty() {
            tracks = inline.into_iter().cloned().collect();
        }
    }

    if tracks.is_empty() {
        return Err("Плейлист пуст или недоступен".to_string());
    }

    Ok(tracks.iter().map(track_to_json).collect())
}

pub async fn get_track_file(
    client: &Client,
    track_id: &str,
    lossless: bool,
) -> Result<PathBuf, String> {
    println!(
        "Rust (yandex): Пытаюсь скачать трек ID: {} (lossless={})",
        track_id, lossless
    );

    let id: i64 = track_id.parse().map_err(|_| "Неверный ID трека")?;

    if !lossless {
        let infos = client
            .track_download_info(id)
            .await
            .map_err(|e| format!("Ошибка получения ссылки: {}", e))?;

        let best = infos
            .iter()
            .filter(|info| info.preview != Some(true) && info.codec.as_deref() == Some("mp3"))
            .max_by_key(|info| info.bitrate_in_kbps.unwrap_or(0))
            .or_else(|| {
                infos
                    .iter()
                    .filter(|info| info.preview != Some(true))
                    .max_by_key(|info| info.bitrate_in_kbps.unwrap_or(0))
            })
            .ok_or("Нет доступных вариантов загрузки трека")?;

        let url = best
            .direct_link(client.transport())
            .await
            .map_err(|e| format!("Ошибка получения прямой ссылки: {}", e))?;

        let temp_path = std::env::temp_dir().join(format!(
            "sadamuz_track_{}_{}.mp3",
            id,
            super::unique_suffix()
        ));
        let mut response = reqwest::Client::new()
            .get(&url)
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .map_err(|e| format!("Ошибка скачивания: {}", e))?
            .error_for_status()
            .map_err(|e| format!("Ошибка скачивания: {}", e))?;

        let mut file = tokio::fs::File::create(&temp_path)
            .await
            .map_err(|e| format!("Ошибка создания temp-файла: {}", e))?;
        while let Some(chunk) = response.chunk().await.map_err(|e| format!("Ошибка чтения ответа: {}", e))? {
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Ошибка записи temp-файла: {}", e))?;
        }
        file.flush().await.map_err(|e| format!("Ошибка записи temp-файла: {}", e))?;
        return Ok(temp_path);
    }

    let info = client
        .track_lossless_info(id, "lossless")
        .await
        .map_err(|e| format!("Ошибка получения FLAC ссылки: {}", e))?;

    let temp_path = std::env::temp_dir().join(format!(
        "sadamuz_track_{}_{}.flac",
        id,
        super::unique_suffix()
    ));
    let temp_path_str = temp_path.to_str().ok_or("Ошибка пути к временному файлу")?;

    if let Err(error) = Downloader::new(client.transport(), info.links())
        .maybe_encraw_key(info.key.clone())
        .to_file(temp_path_str)
        .await
    {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("Ошибка скачивания: {}", error));
    }

    Ok(temp_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_user_playlist_url() {
        let parsed =
            parse_playlist_url("https://music.yandex.ru/users/12345/playlists/678?utm_source=x")
                .unwrap();
        assert_eq!(
            parsed,
            PlaylistRef::Kind {
                uid: Some(12345),
                kind: 678
            }
        );
    }

    #[test]
    fn parses_short_playlist_url() {
        let parsed = parse_playlist_url("https://music.yandex.ru/playlists/678").unwrap();
        assert_eq!(parsed, PlaylistRef::Kind { uid: None, kind: 678 });
    }

    #[test]
    fn parses_uid_kind_pair() {
        let parsed = parse_playlist_url("12345:678").unwrap();
        assert_eq!(
            parsed,
            PlaylistRef::Kind {
                uid: Some(12345),
                kind: 678
            }
        );
    }

    #[test]
    fn parses_uuid_playlist_url() {
        let parsed =
            parse_playlist_url("https://music.yandex.ru/playlists/3f7a1b2c-4d5e-6f70-8192-a3b4c5d6e7f8")
                .unwrap();
        assert_eq!(
            parsed,
            PlaylistRef::Uuid("3f7a1b2c-4d5e-6f70-8192-a3b4c5d6e7f8".to_string())
        );
    }

    #[test]
    fn rejects_url_without_playlist() {
        assert!(parse_playlist_url("https://music.yandex.ru/album/1").is_err());
    }

    #[test]
    fn rejects_non_numeric_user_id() {
        assert!(
            parse_playlist_url("https://music.yandex.ru/users/some-login/playlists/678").is_err()
        );
    }
}
