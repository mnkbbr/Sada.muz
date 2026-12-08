mod providers;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::io::Cursor;
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use yamuse::Client;

enum AudioCommand {
    Play(Vec<u8>),
    Pause,
    Resume,
    Seek(f64),
    GetPosition(Sender<f64>),
    SetVolume(f32), // Громкость от 0.0 до 1.0
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct Settings {
    token_yandex: String,
    token_soundcloud: String,
    token_audius: String,
    filter_yandex: bool,
    filter_soundcloud: bool,
    filter_audius: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            token_yandex: String::new(),
            token_soundcloud: String::new(),
            token_audius: String::new(),
            filter_yandex: true,
            filter_soundcloud: true,
            filter_audius: true,
        }
    }
}

struct AppState {
    audio_tx: Sender<AudioCommand>,
    ym_client: Mutex<Option<Client>>,
    settings: Mutex<Settings>,
}

fn get_settings_path() -> PathBuf {
    let mut path = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    path.push("sadamuz");
    fs::create_dir_all(&path).ok();
    path.push("settings.json");
    path
}

fn load_settings_from_file() -> Settings {
    let path = get_settings_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(settings) = serde_json::from_str(&content) {
                return settings;
            }
        }
    }
    Settings::default()
}

fn save_settings_to_file(settings: &Settings) -> Result<(), String> {
    let path = get_settings_path();
    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, content).map_err(|e| e.to_string())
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
                Ok(AudioCommand::SetVolume(vol)) => {
                    player.set_volume(vol);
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
                Err(_) => break,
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
async fn play_audius_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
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

    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Audius трек".to_string())
}

#[tauri::command]
async fn play_yandex_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    let bytes = providers::yandex::get_track_bytes(&client, &track_id).await?;
    
    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет Яндекс трек".to_string())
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
async fn search_soundcloud(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::soundcloud::search_tracks(&query).await
}

#[tauri::command]
async fn play_soundcloud_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let bytes = providers::soundcloud::get_track_bytes(&track_id).await?;
    
    state.audio_tx.send(AudioCommand::Play(bytes)).map_err(|e| e.to_string())?;
    Ok("Играет SoundCloud трек".to_string())
}

#[tauri::command]
fn set_volume(volume: f32, state: tauri::State<AppState>) -> Result<(), String> {
    state.audio_tx.send(AudioCommand::SetVolume(volume)).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let current_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("C:\\bin;{}", current_path));

    let audio_tx = spawn_audio_thread();

    let settings = load_settings_from_file();
    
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
            seek_audio, get_current_position,
            search_audius, play_audius_track,
            load_settings, save_settings,
            set_volume,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}