mod providers;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::io::Cursor;
use yamuse::Client;

enum AudioCommand {
    Play(Vec<u8>),
    Pause,
    Resume,
}

struct AppState {
    audio_tx: Sender<AudioCommand>,
    ym_client: Client,
}

fn spawn_audio_thread() -> Sender<AudioCommand> {
    let (tx, rx) = unbounded::<AudioCommand>();
    std::thread::spawn(move || {
        // Новый способ открыть аудио-устройство
        let sink = DeviceSinkBuilder::open_default_sink().expect("Нет аудио");
        // Player создается через mixer()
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
                Ok(AudioCommand::Pause) => player.pause(),
                Ok(AudioCommand::Resume) => player.play(),
                Err(_) => break,
            }
        }
    });
    tx
}

// --- КОМАНДЫ ---

#[tauri::command]
async fn search_audius(query: String) -> Result<Vec<serde_json::Value>, String> {
    providers::audius::search_tracks(&query).await
}

#[tauri::command]
async fn search_yandex(query: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    // Вызываем функцию из yandex.rs
    providers::yandex::search_tracks(&state.ym_client, &query).await
}

#[tauri::command]
async fn play_audius_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let stream_url = providers::audius::get_stream_url(&track_id).await?;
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
    // Вызываем функцию из yandex.rs
    let bytes = providers::yandex::get_track_bytes(&state.ym_client, &track_id).await?;
    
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let audio_tx = spawn_audio_thread();

    let ym_token = "y0__wgBEL7o6aYEGN74BiDFgPGWGimbscOWtCPzGpwD_rlmShyT9uFR".to_string(); // Токен на месте

    let ym_client = Client::builder()
        .token(ym_token)
        .build()
        .expect("Не удалось создать клиент yamuse");

    tauri::Builder::default()
        .manage(AppState { audio_tx, ym_client })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            search_audius, play_audius_track,
            search_yandex, play_yandex_track,
            pause_audio, resume_audio
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}