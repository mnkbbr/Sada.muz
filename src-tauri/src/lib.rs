mod providers;
mod settings;
mod media_lib;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::io::Cursor;
use std::sync::Mutex;
use std::path::PathBuf;
use std::fs;
use yamuse::Client;
use settings::{Settings, load_settings_from_file, save_settings_to_file};
use tauri::Emitter;

enum AudioCommand {
    Play(Vec<u8>),
    Pause,
    Resume,
    Seek(f64),
    GetPosition(Sender<f64>),
    SetVolume(f32),
}

pub struct AppState {
    audio_tx: Sender<AudioCommand>,
    ym_client: Mutex<Option<Client>>,
    settings: Mutex<Settings>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct PlaylistData {
    name: String,
    tracks: Vec<serde_json::Value>,
}

fn spawn_audio_thread() -> Sender<AudioCommand> {
    let (tx, rx) = unbounded::<AudioCommand>();
    std::thread::spawn(move || {
        let sink = DeviceSinkBuilder::open_default_sink().expect("Нет аудио");
        let player = Player::connect_new(sink.mixer());
        loop {
            match rx.recv() {
                Ok(AudioCommand::Play(bytes)) => {
                    player.stop();
                    let cursor = Cursor::new(bytes);
                    if let Ok(source) = Decoder::new(cursor) {
                        player.append(source);
                        player.play();
                    } else {
                        println!("Rust: Не удалось декодировать аудио");
                    }
                }
                Ok(AudioCommand::SetVolume(vol)) => player.set_volume(vol),
                Ok(AudioCommand::Pause) => player.pause(),
                Ok(AudioCommand::Resume) => player.play(),
                Ok(AudioCommand::Seek(secs)) => {
                    let _ = player.try_seek(std::time::Duration::from_secs_f64(secs));
                }
                Ok(AudioCommand::GetPosition(reply_tx)) => {
                    let pos = player.get_pos().as_secs_f64();
                    let _ = reply_tx.send(pos);
                }
                Err(_) => break,
            }
        }
    });
    tx
}

// Вспомогательная функция для проверки, является ли файл аудио
fn is_audio_file(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    lower.ends_with(".mp3") || 
    lower.ends_with(".m4a") || 
    lower.ends_with(".opus") || 
    lower.ends_with(".webm") || 
    lower.ends_with(".ogg") || 
    lower.ends_with(".flac")
}

// --- КОМАНДЫ ---

#[tauri::command]
async fn search_audius(query: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let api_key = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.token_audius.clone()
    };
    if api_key.is_empty() {
        return Err("Audius API Key не установлен".to_string());
    }
    providers::audius::search_tracks(&query, &api_key).await
}

#[tauri::command]
async fn search_yandex(query: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    providers::yandex::search_tracks(&client, &query).await
}

#[tauri::command]
async fn play_audius_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let temp_prefix = format!("temp_audius_{}", safe_id);
    let perm_prefix = format!("perm_audius_{}", safe_id);

    if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if (filename.starts_with(&temp_prefix) || filename.starts_with(&perm_prefix)) 
                    && is_audio_file(filename) {
                    
                    if filename.starts_with("temp_") {
                        let new_filename = filename.replace("temp_", "perm_");
                        let new_path = cache_dir.join(&new_filename);
                        let _ = fs::rename(entry.path(), &new_path);
                        println!("Rust: Переименован в perm при воспроизведении: {}", new_filename);
                        let path = new_path.to_string_lossy().to_string();
                        return play_local_file(path, state);
                    }
                    
                    let path = entry.path().to_string_lossy().to_string();
                    return play_local_file(path, state);
                }
            }
        }
    }

    let api_key = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.token_audius.clone()
    };
    if api_key.is_empty() {
        return Err("Audius API Key не установлен".to_string());
    }

    let stream_url = providers::audius::get_stream_url(&track_id, &api_key).await?;
    let client = reqwest::Client::new();
    let bytes = client.get(&stream_url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await.map_err(|e| e.to_string())?
        .bytes().await.map_err(|e| e.to_string())?
        .to_vec();

    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "audius", &media_dir, true); // true = perm

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Audius трек (скачан)".to_string())
}

#[tauri::command]
async fn play_yandex_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let temp_prefix = format!("temp_yandex_{}", safe_id);
    let perm_prefix = format!("perm_yandex_{}", safe_id);

    if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if (filename.starts_with(&temp_prefix) || filename.starts_with(&perm_prefix)) 
                    && is_audio_file(filename) {
                    
                    if filename.starts_with("temp_") {
                        let new_filename = filename.replace("temp_", "perm_");
                        let new_path = cache_dir.join(&new_filename);
                        let _ = fs::rename(entry.path(), &new_path);
                        println!("Rust: Переименован в perm при воспроизведении: {}", new_filename);
                        let path = new_path.to_string_lossy().to_string();
                        return play_local_file(path, state);
                    }
                    
                    let path = entry.path().to_string_lossy().to_string();
                    return play_local_file(path, state);
                }
            }
        }
    }

    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    let bytes = providers::yandex::get_track_bytes(&client, &track_id).await?;
    
    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "yandex", &media_dir, true); // true = perm
    
    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Яндекс трек (скачан)".to_string())
}

#[tauri::command]
async fn search_soundcloud(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::soundcloud::search_tracks(&query).await
}

#[tauri::command]
async fn play_soundcloud_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let temp_prefix = format!("temp_soundcloud_{}", safe_id);
    let perm_prefix = format!("perm_soundcloud_{}", safe_id);

    if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if (filename.starts_with(&temp_prefix) || filename.starts_with(&perm_prefix)) 
                    && is_audio_file(filename) {
                    
                    if filename.starts_with("temp_") {
                        let new_filename = filename.replace("temp_", "perm_");
                        let new_path = cache_dir.join(&new_filename);
                        let _ = fs::rename(entry.path(), &new_path);
                        println!("Rust: Переименован в perm при воспроизведении: {}", new_filename);
                        let path = new_path.to_string_lossy().to_string();
                        return play_local_file(path, state);
                    }
                    
                    let path = entry.path().to_string_lossy().to_string();
                    return play_local_file(path, state);
                }
            }
        }
    }

    let bytes = providers::soundcloud::get_track_bytes(&track_id).await?;
    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "soundcloud", &media_dir, true); // true = perm

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет SoundCloud трек (скачан)".to_string())
}

#[tauri::command]
async fn import_soundcloud_playlist(app_handle: tauri::AppHandle, url: String) -> Result<Vec<serde_json::Value>, String> {
    providers::soundcloud::get_playlist_tracks(&url, |count, track| {
        let _ = app_handle.emit("sc-import-progress", serde_json::json!({
            "count": count,
            "track": track
        }));
    }).await
}

#[tauri::command]
async fn search_youtube(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::youtube::search_tracks(&query).await
}

#[tauri::command]
async fn play_youtube_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric(), "_");
    let temp_prefix = format!("temp_youtube_{}", safe_id);
    let perm_prefix = format!("perm_youtube_{}", safe_id);

    if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if (filename.starts_with(&temp_prefix) || filename.starts_with(&perm_prefix)) 
                    && is_audio_file(filename) {
                    
                    if filename.starts_with("temp_") {
                        let new_filename = filename.replace("temp_", "perm_");
                        let new_path = cache_dir.join(&new_filename);
                        let _ = fs::rename(entry.path(), &new_path);
                        println!("Rust: Переименован в perm при воспроизведении: {}", new_filename);
                        let path = new_path.to_string_lossy().to_string();
                        return play_local_file(path, state);
                    }
                    
                    let path = entry.path().to_string_lossy().to_string();
                    return play_local_file(path, state);
                }
            }
        }
    }

    let bytes = providers::youtube::get_track_bytes(&track_id).await?;
    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "youtube", &media_dir, true); // true = perm

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет YouTube трек (скачан)".to_string())
}

#[tauri::command]
fn pause_audio(state: tauri::State<AppState>) -> Result<(), String> {
    state.audio_tx.send(AudioCommand::Pause).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn resume_audio(state: tauri::State<AppState>) -> Result<(), String> {
    state.audio_tx.send(AudioCommand::Resume).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn seek_audio(position: f64, state: tauri::State<AppState>) -> Result<(), String> {
    state.audio_tx.send(AudioCommand::Seek(position)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_current_position(state: tauri::State<AppState>) -> Result<f64, String> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    state.audio_tx.send(AudioCommand::GetPosition(tx)).map_err(|e| e.to_string())?;
    match rx.recv_timeout(std::time::Duration::from_millis(10)) {
        Ok(pos) => Ok(pos),
        Err(_) => Ok(0.0),
    }
}

#[tauri::command]
fn set_volume(volume: f32, state: tauri::State<AppState>) -> Result<(), String> {
    state.audio_tx.send(AudioCommand::SetVolume(volume)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_settings(state: tauri::State<'_, AppState>) -> Result<Settings, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    Ok(settings)
}

#[tauri::command]
fn save_settings(new_settings: Settings, state: tauri::State<'_, AppState>) -> Result<(), String> {
    save_settings_to_file(&new_settings)?;
    
    let mut settings_guard = state.settings.lock().map_err(|e| e.to_string())?;
    *settings_guard = new_settings.clone();
    
    if !new_settings.token_yandex.is_empty() {
        let mut client_guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        if let Ok(client) = Client::builder().token(new_settings.token_yandex.clone()).build() {
            *client_guard = Some(client);
        }
    }
    Ok(())
}

#[tauri::command]
fn play_local_file(path: String, state: tauri::State<AppState>) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Ошибка чтения файла: {}", e))?;
    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет локальный файл".to_string())
}

#[tauri::command]
async fn search_all(query: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let use_yandex = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.filter_yandex
    };
    let use_audius = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.filter_audius
    };
    let use_soundcloud = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.filter_soundcloud
    };
    let use_youtube = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.filter_youtube
    };

    let mut results = Vec::new();

    if use_yandex {
        let client = {
            let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
            guard.as_ref().cloned()
        };
        if let Some(client) = client {
            if let Ok(res) = providers::yandex::search_tracks(&client, &query).await {
                results.extend(res);
            }
        }
    }

    if use_audius {
        let api_key = {
            let settings = state.settings.lock().map_err(|e| e.to_string())?;
            settings.token_audius.clone()
        };
        if !api_key.is_empty() {
            if let Ok(res) = providers::audius::search_tracks(&query, &api_key).await {
                results.extend(res);
            }
        }
    }

    if use_soundcloud {
        if let Ok(res) = providers::soundcloud::search_tracks(&query).await {
            results.extend(res);
        }
    }

    if use_youtube {
        if let Ok(res) = providers::youtube::search_tracks(&query).await {
            results.extend(res);
        }
    }

    Ok(results)
}

#[tauri::command]
async fn cache_track(url: String, title: String, artist: String, source: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };
    
    if media_dir.is_empty() || media_dir == "." {
        return Err("Медиа-директория не настроена".to_string());
    }

    media_lib::cache_track(&url, &title, &artist, &source, &media_dir).await
}

#[tauri::command]
fn save_playlists(playlists: Vec<PlaylistData>) -> Result<(), String> {
    let mut path = dirs::config_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    path.push("sadamuz");
    let _ = std::fs::create_dir_all(&path);
    path.push("playlists.json");

    let json = serde_json::to_string_pretty(&playlists).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_playlists() -> Result<Vec<PlaylistData>, String> {
    let mut path = dirs::config_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    path.push("sadamuz");
    path.push("playlists.json");

    if !path.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let playlists: Vec<PlaylistData> = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    Ok(playlists)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let current_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("C:\\bin;{}", current_path));

    let settings = load_settings_from_file();
    
    // ОЧИСТКА ВРЕМЕННОГО КЭША ПРИ СТАРТЕ
    let media_dir = settings.media_lib_dir.to_string_lossy().to_string();
    if !media_dir.is_empty() && media_dir != "." {
        media_lib::clear_temp_cache(&media_dir);
    }

    let audio_tx = spawn_audio_thread();

    let ym_client = if !settings.token_yandex.is_empty() {
        Client::builder().token(settings.token_yandex.clone()).build().ok()
    } else {
        None
    };

    tauri::Builder::default()
        .manage(AppState {
            audio_tx,
            ym_client: Mutex::new(ym_client),
            settings: Mutex::new(settings),
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            search_yandex, play_yandex_track,
            search_soundcloud, play_soundcloud_track,
            pause_audio, resume_audio,
            seek_audio, get_current_position, set_volume,
            search_audius, play_audius_track,
            load_settings, save_settings,
            media_lib::set_media_lib,
            media_lib::copy_dir_to_ml,
            media_lib::get_local_tracks,
            play_local_file, search_all,
            play_youtube_track, search_youtube,
            import_soundcloud_playlist, cache_track,
            media_lib::make_cache_permanent,
            save_playlists, load_playlists,
            media_lib::revert_cache_to_temp,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}