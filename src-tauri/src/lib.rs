mod providers;
mod secrets;
mod settings;
mod media_lib;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, DeviceSinkBuilder, Player, Source};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use yamuse::Client;
use settings::{Settings, load_settings_from_file, save_settings_to_file};
use tauri::{Emitter, Manager};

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
    play_seq: AtomicU64,
}

fn is_latest_request(state: &AppState, request_id: u64) -> bool {
    state.play_seq.load(Ordering::SeqCst) == request_id
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct PlaylistData {
    name: String,
    #[serde(default)]
    tracks: Vec<serde_json::Value>,
    #[serde(default)]
    cover: Option<String>,
}

#[derive(serde::Serialize)]
struct ProviderError {
    provider: String,
    message: String,
}

#[derive(serde::Serialize)]
struct SearchResponse {
    tracks: Vec<serde_json::Value>,
    errors: Vec<ProviderError>,
}

fn provider_error(provider: &str, message: impl Into<String>) -> ProviderError {
    ProviderError {
        provider: provider.to_string(),
        message: message.into(),
    }
}

fn spawn_audio_thread(app_handle: tauri::AppHandle) -> Sender<AudioCommand> {
    let (tx, rx) = unbounded::<AudioCommand>();
    std::thread::spawn(move || {
        let sink = match DeviceSinkBuilder::open_default_sink() {
            Ok(sink) => sink,
            Err(err) => {
                eprintln!("Rust: аудиоустройство недоступно: {}", err);
                let _ = app_handle.emit("audio-init-error", err.to_string());
                return;
            }
        };
        let player = Player::connect_new(sink.mixer());
        
        let mut is_currently_playing = false;

        loop {
            if is_currently_playing && player.empty() {
                is_currently_playing = false;
                let _ = app_handle.emit("track-ended", ());
            }

            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(AudioCommand::Play(bytes)) => {
                    player.stop();
                    let cursor = Cursor::new(bytes);
                    if let Ok(source) = Decoder::new(cursor) {
                        player.append(source);
                        player.play();
                        is_currently_playing = true;
                    } else {
                        let _ = app_handle.emit("playback-error", "Не удалось декодировать аудио");
                        is_currently_playing = false;
                    }
                }
                Ok(AudioCommand::Pause) => player.pause(),
                Ok(AudioCommand::Resume) => player.play(),
                Ok(AudioCommand::Seek(secs)) => {
                    let _ = player.try_seek(std::time::Duration::from_secs_f64(secs));
                }
                Ok(AudioCommand::GetPosition(reply_tx)) => {
                    let pos = player.get_pos().as_secs_f64();
                    let _ = reply_tx.send(pos);
                }
                Ok(AudioCommand::SetVolume(vol)) => player.set_volume(vol),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    tx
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
async fn play_audius_track(track_id: String, title: String, is_permanent: bool, request_id: u64, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let _ = &title;
    if track_id.trim().is_empty() {
        return Err("Не удалось определить ссылку на трек".to_string());
    }
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    state.play_seq.fetch_max(request_id, Ordering::SeqCst);

    if let Some(path) = media_lib::find_cached_track(&media_dir, "audius", &track_id, is_permanent) {
        if !is_latest_request(&state, request_id) {
            return Ok("Отменено".to_string());
        }
        return play_local_file(path.to_string_lossy().to_string(), state).await;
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

    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }

    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "audius", &media_dir, is_permanent);

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Audius трек (скачан)".to_string())
}

#[tauri::command]
async fn play_yandex_track(track_id: String, title: String, is_permanent: bool, request_id: u64, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let _ = &title;
    if track_id.trim().is_empty() {
        return Err("Не удалось определить ссылку на трек".to_string());
    }
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    let lossless = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.yandex_lossless
    };
    let cache_id = format!(
        "{}#{}",
        track_id,
        if lossless { "flac" } else { "mp3" }
    );

    state.play_seq.fetch_max(request_id, Ordering::SeqCst);

    if let Some(path) = media_lib::find_cached_track(&media_dir, "yandex", &cache_id, is_permanent) {
        if !is_latest_request(&state, request_id) {
            return Ok("Отменено".to_string());
        }
        return play_local_file(path.to_string_lossy().to_string(), state).await;
    }

    let lossless = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.yandex_lossless
    };

    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    let bytes = providers::yandex::get_track_bytes(&client, &track_id, lossless).await?;

    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }

    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &cache_id, "yandex", &media_dir, is_permanent);
    
    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Яндекс трек (скачан)".to_string())
}

#[tauri::command]
async fn search_soundcloud(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::soundcloud::search_tracks(&query).await
}

#[tauri::command]
async fn play_soundcloud_track(track_id: String, title: String, is_permanent: bool, request_id: u64, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let _ = &title;
    if track_id.trim().is_empty() {
        return Err("Не удалось определить ссылку на трек".to_string());
    }
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    state.play_seq.fetch_max(request_id, Ordering::SeqCst);

    if let Some(path) = media_lib::find_cached_track(&media_dir, "soundcloud", &track_id, is_permanent) {
        if !is_latest_request(&state, request_id) {
            return Ok("Отменено".to_string());
        }
        return play_local_file(path.to_string_lossy().to_string(), state).await;
    }

    let bytes = providers::soundcloud::get_track_bytes(&track_id).await?;

    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }

    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "soundcloud", &media_dir, is_permanent);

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
async fn import_yandex_playlist(url: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    providers::yandex::get_playlist_tracks(&client, &url).await
}

#[tauri::command]
async fn search_youtube(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::youtube::search_tracks(&query).await
}

#[tauri::command]
async fn play_youtube_track(track_id: String, title: String, is_permanent: bool, request_id: u64, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let _ = &title;
    if track_id.trim().is_empty() {
        return Err("Не удалось определить ссылку на трек".to_string());
    }
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    state.play_seq.fetch_max(request_id, Ordering::SeqCst);

    if let Some(path) = media_lib::find_cached_track(&media_dir, "youtube", &track_id, is_permanent) {
        if !is_latest_request(&state, request_id) {
            return Ok("Отменено".to_string());
        }
        return play_local_file(path.to_string_lossy().to_string(), state).await;
    }

    let bytes = providers::youtube::get_track_bytes(&track_id).await?;

    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }

    let _ = media_lib::save_bytes_to_cache(bytes.clone(), &track_id, "youtube", &media_dir, is_permanent);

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

    {
        let mut settings_guard = state.settings.lock().map_err(|e| e.to_string())?;
        *settings_guard = new_settings.clone();
    }

    let mut client_guard = state.ym_client.lock().map_err(|e| e.to_string())?;
    if new_settings.token_yandex.trim().is_empty() {
        *client_guard = None;
    } else {
        match Client::builder().token(new_settings.token_yandex.clone()).build() {
            Ok(client) => *client_guard = Some(client),
            Err(err) => {
                *client_guard = None;
                return Err(format!("Не удалось создать клиент Яндекса: {}", err));
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn play_local_file(path: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let bytes = tokio::task::spawn_blocking(move || std::fs::read(&path))
        .await
        .map_err(|e| format!("Ошибка чтения файла: {}", e))?
        .map_err(|e| format!("Ошибка чтения файла: {}", e))?;

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет локальный файл".to_string())
}

#[tauri::command]
async fn get_local_duration(path: String) -> Result<f64, String> {
    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&path)
            .map_err(|e| format!("Ошибка открытия файла: {}", e))?;
        let decoder = Decoder::new(std::io::BufReader::new(file))
            .map_err(|e| format!("Ошибка декодирования: {}", e))?;
        Ok::<f64, String>(decoder.total_duration().map(|d| d.as_secs_f64()).unwrap_or(0.0))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn make_cache_permanent(track_id: String, source: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };
    media_lib::promote_cache(&media_dir, &source, &track_id)
}

#[tauri::command]
fn revert_cache_to_temp(track_id: String, source: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };
    media_lib::demote_cache(&media_dir, &source, &track_id)
}

#[tauri::command]
async fn search_all(query: String, state: tauri::State<'_, AppState>) -> Result<SearchResponse, String> {
    let (use_yandex, use_audius, use_soundcloud, use_youtube) = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        (
            settings.filter_yandex,
            settings.filter_audius,
            settings.filter_soundcloud,
            settings.filter_youtube,
        )
    };

    let yandex_fut = async {
        if !use_yandex {
            return (Vec::new(), None::<ProviderError>);
        }

        let client = match state.ym_client.lock() {
            Ok(guard) => guard.as_ref().cloned(),
            Err(_) => None,
        };

        let Some(client) = client else {
            return (
                Vec::new(),
                Some(provider_error("yandex", "Токен Яндекса не установлен")),
            );
        };

        match providers::yandex::search_tracks(&client, &query).await {
            Ok(tracks) => (tracks, None),
            Err(message) => (Vec::new(), Some(provider_error("yandex", message))),
        }
    };

    let audius_fut = async {
        if !use_audius {
            return (Vec::new(), None::<ProviderError>);
        }

        let api_key = match state.settings.lock() {
            Ok(settings) => settings.token_audius.clone(),
            Err(_) => String::new(),
        };

        if api_key.is_empty() {
            return (
                Vec::new(),
                Some(provider_error("audius", "Audius API Key не установлен")),
            );
        }

        match providers::audius::search_tracks(&query, &api_key).await {
            Ok(tracks) => (tracks, None),
            Err(message) => (Vec::new(), Some(provider_error("audius", message))),
        }
    };

    let soundcloud_fut = async {
        if !use_soundcloud {
            return (Vec::new(), None::<ProviderError>);
        }

        match providers::soundcloud::search_tracks(&query).await {
            Ok(tracks) => (tracks, None),
            Err(message) => (Vec::new(), Some(provider_error("soundcloud", message))),
        }
    };

    let youtube_fut = async {
        if !use_youtube {
            return (Vec::new(), None::<ProviderError>);
        }

        match providers::youtube::search_tracks(&query).await {
            Ok(tracks) => (tracks, None),
            Err(message) => (Vec::new(), Some(provider_error("youtube", message))),
        }
    };

    let results = tokio::join!(yandex_fut, audius_fut, soundcloud_fut, youtube_fut);
    let mut tracks = Vec::new();
    let mut errors = Vec::new();

    for (mut chunk, error) in [results.0, results.1, results.2, results.3] {
        tracks.append(&mut chunk);
        if let Some(error) = error {
            errors.push(error);
        }
    }

    Ok(SearchResponse { tracks, errors })
}

fn playlists_path() -> PathBuf {
    let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    path.push("sadamuz");
    path.push("playlists.json");
    path
}

#[tauri::command]
fn save_playlists(playlists: Vec<PlaylistData>) -> Result<(), String> {
    let path = playlists_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Не удалось создать каталог настроек: {}", e))?;
    }

    let json = serde_json::to_string_pretty(&playlists).map_err(|e| e.to_string())?;
    let temp_path = path.with_extension("json.tmp");
    std::fs::write(&temp_path, json).map_err(|e| e.to_string())?;

    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&temp_path, &path).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_playlists() -> Result<Vec<PlaylistData>, String> {
    let path = playlists_path();

    if !path.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    match serde_json::from_str(&content) {
        Ok(playlists) => Ok(playlists),
        Err(err) => {
            let backup = path.with_file_name(format!(
                "playlists.corrupt-{}.json",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            ));
            let _ = std::fs::copy(&path, &backup);
            Err(format!(
                "Не удалось прочитать плейлисты (копия сохранена): {}",
                err
            ))
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut settings = load_settings_from_file();

    if settings.token_audius.trim().is_empty() {
        if let Ok(key) = std::env::var("SADA_MUZ_AUDIUS_KEY") {
            if !key.trim().is_empty() {
                settings.token_audius = key;
            }
        }
    }

    let media_dir = settings.media_lib_dir.to_string_lossy().to_string();
    if !media_dir.is_empty() && media_dir != "." {
        media_lib::clear_temp_cache(&media_dir);
        media_lib::migrate_cache(&media_dir);
        media_lib::enforce_cache_limit(&media_dir);
    }

    let ym_client = if !settings.token_yandex.is_empty() {
        Client::builder().token(settings.token_yandex.clone()).build().ok()
    } else {
        None
    };

    tauri::Builder::default()
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let audio_tx = spawn_audio_thread(app_handle);
            
            app.manage(AppState {
                audio_tx,
                ym_client: Mutex::new(ym_client),
                settings: Mutex::new(settings),
                play_seq: AtomicU64::new(0),
            });
            
            Ok(())
        })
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
            play_local_file, get_local_duration, search_all,
            make_cache_permanent, revert_cache_to_temp,
            play_youtube_track, search_youtube,
            import_soundcloud_playlist,
            import_yandex_playlist,
            save_playlists, load_playlists,
            media_lib::clear_all_cache,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}