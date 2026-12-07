mod providers;
mod media_lib;
mod settings;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;


// Команды для аудио-потока
enum AudioCommand {
    Play(Vec<u8>),
    Pause,
    Resume,
}



// Состояние, которое можно хранить в Tauri (только канал, он Send)
struct AppState {
    audio_tx: Sender<AudioCommand>,
}

// Команда поиска (не трогаем)
// #[tauri::command]
// async fn search_audius(query: String, state: tauri::State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
//     let api_key = {
//         let settings = state.settings.lock().map_err(|e| e.to_string())?;
//         settings.token_audius.clone()
//     };
//     if api_key.is_empty() {
//         return Err("Audius API Key не установлен".to_string());
//     }
//     providers::audius::search_tracks(&query, &api_key).await
// }

// Команда воспроизведения (отправляет данные в поток)
//#[tauri::command]
// async fn play_audius_track(track_id: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
//     let api_key = {
//         let settings = state.settings.lock().map_err(|e| e.to_string())?;
//         settings.token_audius.clone()
//     };
//     if api_key.is_empty() {
//         return Err("Audius API Key не установлен".to_string());
//     }
    
//     let stream_url = providers::audius::get_stream_url(&track_id, &api_key).await?;
//     let client = reqwest::Client::new();
//     let bytes = client.get(&stream_url).send().await
//         .map_err(|e| e.to_string())?
//         .bytes().await
//         .map_err(|e| e.to_string())?
//         .to_vec();

//     // Отправляем байты в аудио-поток
//     state.audio_tx.send(AudioCommand::Play(bytes))
//         .map_err(|e| format!("Ошибка отправки в аудио-поток: {}", e))?;

//     Ok("Играет Audius трек".to_string())
// }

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

// Поток, который владеет rodio и слушает команды
fn spawn_audio_thread() -> Sender<AudioCommand> {
    let (tx, rx) = unbounded::<AudioCommand>();

    std::thread::spawn(move || {
        // Всё, что связано с rodio, живёт ТОЛЬКО в этом потоке
        let (_stream, stream_handle) = OutputStream::try_default()
            .expect("Не удалось открыть аудио-устройство");
        let sink = Sink::try_new(&stream_handle)
            .expect("Не удалось создать Sink");

        loop {
            match rx.recv() {
                Ok(AudioCommand::Play(bytes)) => {
                    sink.stop(); // Останавливаем предыдущий
                    let cursor = Cursor::new(bytes);
                    if let Ok(source) = Decoder::new(cursor) {
                        sink.append(source);
                        sink.play();
                    }
                }
                Ok(AudioCommand::Pause) => sink.pause(),
                Ok(AudioCommand::Resume) => sink.play(),
                Err(_) => break, // Канал закрыт, выходим
            }
        }
    });

    tx
}


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let audio_tx = spawn_audio_thread();

    tauri::Builder::default()
        .manage(AppState { audio_tx })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            media_lib::set_multi_lib,
            // search_audius,
            // play_audius_track,
            pause_audio,
            resume_audio,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}