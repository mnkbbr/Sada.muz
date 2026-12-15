mod providers;
mod secrets;
mod settings;
mod media_lib;
mod audio_fx;
mod media_keys;
mod smtc;
mod discord;

use audio_fx::{AudioFx, EqSource, TapSource};
use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, DeviceSinkBuilder, Player, Source};
use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use yamuse::Client;
use settings::{Settings, load_settings_from_file, save_settings_to_file};
use tauri::{Emitter, Manager};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;

#[derive(Clone)]
enum StoredSource {
    #[allow(dead_code)]
    Bytes(Arc<[u8]>),
    File(PathBuf),
}

enum InputSource {
    Bytes(Cursor<Arc<[u8]>>),
    File(BufReader<File>),
}

impl Read for InputSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Bytes(input) => input.read(buf),
            Self::File(input) => input.read(buf),
        }
    }
}

impl Seek for InputSource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        match self {
            Self::Bytes(input) => input.seek(pos),
            Self::File(input) => input.seek(pos),
        }
    }
}

enum AudioCommand {
    Play(StoredSource),
    Pause,
    Resume,
    Seek(f64),
    GetPosition(Sender<f64>),
    SetVolume(f32),
    SetFx(AudioFx),
}

pub struct AppState {
    audio_tx: Sender<AudioCommand>,
    ym_client: Mutex<Option<Client>>,
    settings: Mutex<Settings>,
    play_seq: AtomicU64,
    spectrum: Arc<Mutex<VecDeque<f32>>>,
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
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
    #[serde(default)]
    local_hidden: Vec<String>,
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

type BufferedDecoder = Decoder<InputSource>;

fn create_decoder(source: StoredSource) -> Option<BufferedDecoder> {
    let input = match source {
        StoredSource::Bytes(bytes) => InputSource::Bytes(Cursor::new(bytes)),
        StoredSource::File(path) => {
            let file = File::open(path).ok()?;
            InputSource::File(BufReader::new(file))
        }
    };
    Decoder::new(input).ok()
}

fn append_with_fx(
    player: &Player,
    decoder: BufferedDecoder,
    fx: &AudioFx,
    spectrum: Arc<Mutex<VecDeque<f32>>>,
) {
    let agc = AudioFx::agc_settings();
    match (fx.eq_enabled, fx.normalization) {
        (false, false) => player.append(TapSource::new(decoder, spectrum)),
        (true, false) => player.append(TapSource::new(
            EqSource::new(decoder, fx.eq_bands),
            spectrum,
        )),
        (false, true) => player.append(TapSource::new(
            decoder.automatic_gain_control(agc),
            spectrum,
        )),
        (true, true) => player.append(TapSource::new(
            EqSource::new(decoder, fx.eq_bands).automatic_gain_control(agc),
            spectrum,
        )),
    }
}

fn spawn_audio_thread(
    app_handle: tauri::AppHandle,
    spectrum: Arc<Mutex<VecDeque<f32>>>,
) -> Sender<AudioCommand> {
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
        let mut is_paused = false;
        let mut fx = AudioFx::default();
        let mut current_source: Option<StoredSource> = None;
        let mut position_offset = Duration::ZERO;

        loop {
            if is_currently_playing && player.empty() {
                is_currently_playing = false;
                if let Ok(mut buffer) = spectrum.lock() {
                    buffer.clear();
                }
                let _ = app_handle.emit("track-ended", ());
            }

            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(AudioCommand::Play(source)) => {
                    player.stop();

                    current_source = Some(source.clone());
                    position_offset = Duration::ZERO;
                    is_paused = false;

                    match create_decoder(source) {
                        Some(decoder) => {
                            if let Ok(mut buffer) = spectrum.lock() {
                                buffer.clear();
                            }
                            append_with_fx(&player, decoder, &fx, spectrum.clone());
                            player.play();
                            is_currently_playing = true;
                        }
                        None => {
                            let _ = app_handle.emit("playback-error", "Не удалось декодировать аудио");
                            is_currently_playing = false;
                        }
                    }
                }
                Ok(AudioCommand::Pause) => {
                    player.pause();
                    is_paused = true;
                    if let Ok(mut buffer) = spectrum.lock() {
                        buffer.clear();
                    }
                }
                Ok(AudioCommand::Resume) => {
                    player.play();
                    is_paused = false;
                }
                Ok(AudioCommand::Seek(secs)) => {
                    let target = Duration::from_secs_f64(secs.max(0.0));
                    let mut seek_applied = false;

                    if player.try_seek(target).is_ok() {
                        position_offset = Duration::ZERO;
                        seek_applied = true;
                    } else if let Some(source) = current_source.clone() {
                        // MP3/некоторые контейнеры у Symphonia умеют только seek вперёд.
                        // Пересобираем декодер с начала и перематываем вперёд до цели.
                        if let Some(mut decoder) = create_decoder(source) {
                            if target.is_zero() || decoder.try_seek(target).is_ok() {
                                player.stop();
                                append_with_fx(&player, decoder, &fx, spectrum.clone());
                                position_offset = target;

                                if is_paused {
                                    player.pause();
                                } else {
                                    player.play();
                                }
                                is_currently_playing = true;
                                seek_applied = true;
                            }
                        }
                    }

                    if !seek_applied {
                        let _ = app_handle.emit("seek-error", secs);
                    }
                }
                Ok(AudioCommand::GetPosition(reply_tx)) => {
                    let pos = position_offset.as_secs_f64() + player.get_pos().as_secs_f64();
                    let _ = reply_tx.send(pos);
                }
                Ok(AudioCommand::SetVolume(vol)) => player.set_volume(vol),
                Ok(AudioCommand::SetFx(new_fx)) => {
                    if new_fx == fx {
                        continue;
                    }

                    let mut applied = player.empty();

                    if !applied {
                        if let Some(source) = current_source.clone() {
                            let target = position_offset + player.get_pos();
                            if let Some(mut decoder) = create_decoder(source) {
                                if target.is_zero() || decoder.try_seek(target).is_ok() {
                                    player.stop();
                                    append_with_fx(&player, decoder, &new_fx, spectrum.clone());
                                    position_offset = target;

                                    if is_paused {
                                        player.pause();
                                    } else {
                                        player.play();
                                    }
                                    applied = true;
                                }
                            }
                        }
                    }

                    if applied {
                        fx = new_fx;
                    }
                }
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
        return play_local_file(path.to_string_lossy().to_string(), Some(request_id), state).await;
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
    let mut response = client.get(&stream_url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await.map_err(|e| e.to_string())?
        .error_for_status().map_err(|e| e.to_string())?;

    let temp_path = std::env::temp_dir().join(format!(
        "sadamuz_audius_{}_{}.mp3",
        std::process::id(),
        providers::unique_suffix()
    ));
    let mut file = tokio::fs::File::create(&temp_path)
        .await
        .map_err(|e| format!("Ошибка создания temp-файла: {}", e))?;
    while let Some(chunk) = response.chunk().await.map_err(|e| format!("Ошибка чтения ответа: {}", e))? {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Ошибка записи temp-файла: {}", e))?;
    }
    file.flush().await.map_err(|e| format!("Ошибка записи temp-файла: {}", e))?;

    if !is_latest_request(&state, request_id) {
        let _ = std::fs::remove_file(&temp_path);
        return Ok("Отменено".to_string());
    }

    let cached_path = media_lib::save_file_to_cache(&temp_path, &track_id, "audius", &media_dir, is_permanent).ok();
    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }
    let source = cached_path
        .map(|path| StoredSource::File(PathBuf::from(path)))
        .unwrap_or_else(|| StoredSource::File(temp_path));
    state.audio_tx.send(AudioCommand::Play(source)).map_err(|e| e.to_string())?;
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
        return play_local_file(path.to_string_lossy().to_string(), Some(request_id), state).await;
    }

    let lossless = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.yandex_lossless
    };

    let client = {
        let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
    };
    let temp_path = providers::yandex::get_track_file(&client, &track_id, lossless).await?;

    if !is_latest_request(&state, request_id) {
        let _ = std::fs::remove_file(&temp_path);
        return Ok("Отменено".to_string());
    }

    let cached_path = media_lib::save_file_to_cache(&temp_path, &cache_id, "yandex", &media_dir, is_permanent).ok();
    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }
    let source = cached_path
        .map(|path| StoredSource::File(PathBuf::from(path)))
        .unwrap_or_else(|| StoredSource::File(temp_path));
    state.audio_tx.send(AudioCommand::Play(source)).map_err(|e| e.to_string())?;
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
        return play_local_file(path.to_string_lossy().to_string(), Some(request_id), state).await;
    }

    let temp_path = providers::soundcloud::get_track_file(&track_id).await?;

    if !is_latest_request(&state, request_id) {
        let _ = std::fs::remove_file(&temp_path);
        return Ok("Отменено".to_string());
    }

    let cached_path = media_lib::save_file_to_cache(&temp_path, &track_id, "soundcloud", &media_dir, is_permanent).ok();
    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }
    let source = cached_path
        .map(|path| StoredSource::File(PathBuf::from(path)))
        .unwrap_or_else(|| StoredSource::File(temp_path));
    state.audio_tx.send(AudioCommand::Play(source)).map_err(|e| e.to_string())?;
    Ok("Играет SoundCloud трек (скачан)".to_string())
}

#[tauri::command]
async fn import_soundcloud_playlist(app_handle: tauri::AppHandle, url: String) -> Result<Vec<serde_json::Value>, String> {
    tokio::task::spawn_blocking(move || {
        providers::soundcloud::get_playlist_tracks_blocking(&url, |count, track| {
            let _ = app_handle.emit("sc-import-progress", serde_json::json!({
                "count": count,
                "track": track
            }));
        })
    })
    .await
    .map_err(|e| e.to_string())?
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
        return play_local_file(path.to_string_lossy().to_string(), Some(request_id), state).await;
    }

    let temp_path = providers::youtube::get_track_file(&track_id).await?;

    if !is_latest_request(&state, request_id) {
        let _ = std::fs::remove_file(&temp_path);
        return Ok("Отменено".to_string());
    }

    let cached_path = media_lib::save_file_to_cache(&temp_path, &track_id, "youtube", &media_dir, is_permanent).ok();
    if !is_latest_request(&state, request_id) {
        return Ok("Отменено".to_string());
    }
    let source = cached_path
        .map(|path| StoredSource::File(PathBuf::from(path)))
        .unwrap_or_else(|| StoredSource::File(temp_path));
    state.audio_tx.send(AudioCommand::Play(source)).map_err(|e| e.to_string())?;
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
    if !position.is_finite() || position < 0.0 {
        return Err("Некорректная позиция".to_string());
    }
    let position = position.min(60.0 * 60.0 * 24.0 * 365.0);
    state.audio_tx.send(AudioCommand::Seek(position)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_current_position(state: tauri::State<AppState>) -> Result<f64, String> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    state.audio_tx.send(AudioCommand::GetPosition(tx)).map_err(|e| e.to_string())?;
    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
        Ok(pos) => Ok(pos),
        Err(_) => Err("Аудиопоток занят".to_string()),
    }
}

#[tauri::command]
fn set_volume(volume: f32, state: tauri::State<AppState>) -> Result<(), String> {
    if !volume.is_finite() {
        return Err("Некорректная громкость".to_string());
    }
    let volume = volume.clamp(0.0, 1.0);
    state.audio_tx.send(AudioCommand::SetVolume(volume)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_settings(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let has_token_yandex = !settings.token_yandex.is_empty();
    let has_token_audius = !settings.token_audius.is_empty();
    let mut value = serde_json::to_value(&settings).map_err(|e| e.to_string())?;
    value["token_yandex"] = serde_json::json!("");
    value["token_audius"] = serde_json::json!("");
    value["has_token_yandex"] = serde_json::json!(has_token_yandex);
    value["has_token_audius"] = serde_json::json!(has_token_audius);
    Ok(value)
}

#[tauri::command]
fn save_settings(
    mut new_settings: Settings,
    token_yandex: Option<String>,
    token_audius: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let replace_yandex = token_yandex.is_some();
    let replace_audius = token_audius.is_some();

    if let Some(token) = token_yandex {
        new_settings.token_yandex = token;
    }
    if let Some(token) = token_audius {
        new_settings.token_audius = token;
    }

    if !replace_yandex || !replace_audius {
        let existing = state.settings.lock().map_err(|e| e.to_string())?.clone();
        if !replace_yandex {
            new_settings.token_yandex = existing.token_yandex;
        }
        if !replace_audius {
            new_settings.token_audius = existing.token_audius;
        }
    }

    if new_settings.eq_bands.iter().any(|band| !band.is_finite()) {
        return Err("Некорректные значения эквалайзера".to_string());
    }

    let new_client = if new_settings.token_yandex.trim().is_empty() {
        None
    } else {
        Some(
            Client::builder()
                .token(new_settings.token_yandex.clone())
                .build()
                .map_err(|err| format!("Не удалось создать клиент Яндекса: {}", err))?,
        )
    };

    save_settings_to_file(&new_settings)?;

    {
        let mut settings_guard = state.settings.lock().map_err(|e| e.to_string())?;
        *settings_guard = new_settings.clone();
    }

    let mut client_guard = state.ym_client.lock().map_err(|e| e.to_string())?;
    *client_guard = new_client;
    drop(client_guard);

    let _ = state
        .audio_tx
        .send(AudioCommand::SetFx(AudioFx::from(&new_settings)));

    Ok(())
}

fn is_allowed_media_path(path: &str, state: &AppState) -> bool {
    let media_dir = match state.settings.lock() {
        Ok(settings) => settings.media_lib_dir.clone(),
        Err(_) => return false,
    };
    let Ok(base) = std::fs::canonicalize(media_dir) else {
        return false;
    };
    let Ok(candidate) = std::fs::canonicalize(path) else {
        return false;
    };
    candidate.starts_with(&base)
}

#[tauri::command]
async fn play_local_file(
    path: String,
    request_id: Option<u64>,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    if !is_allowed_media_path(&path, &state) {
        return Err("Файл находится вне медиатеки".to_string());
    }

    let source_path = std::path::PathBuf::from(&path);

    if let Some(request_id) = request_id {
        if !is_latest_request(&state, request_id) {
            return Ok("Отменено".to_string());
        }
    }

    state.audio_tx.send(AudioCommand::Play(StoredSource::File(source_path))).map_err(|e| e.to_string())?;
    Ok("Играет локальный файл".to_string())
}

#[tauri::command]
async fn get_local_duration(path: String, state: tauri::State<'_, AppState>) -> Result<f64, String> {
    if !is_allowed_media_path(&path, &state) {
        return Err("Файл находится вне медиатеки".to_string());
    }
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
fn update_smtc(
    app: tauri::AppHandle,
    title: String,
    artist: String,
    playing: bool,
    position: f64,
    duration: f64,
) -> Result<(), String> {
    app.run_on_main_thread(move || {
        let _ = smtc::update(&title, &artist, playing, position, duration);
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn smtc_error() -> Option<String> {
    smtc::last_error()
}

#[tauri::command]
fn set_media_active(active: bool) -> Result<(), String> {
    media_keys::set_active(active);
    Ok(())
}

#[tauri::command]
fn set_audio_fx(
    eq_enabled: bool,
    eq_bands: Vec<f32>,
    normalization: bool,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if eq_bands.len() != 5 {
        return Err("Ожидается 5 полос эквалайзера".to_string());
    }

    let mut bands = [0.0f32; 5];
    for (index, value) in eq_bands.iter().enumerate() {
        if !value.is_finite() {
            return Err("Некорректное значение эквалайзера".to_string());
        }
        bands[index] = value.clamp(-12.0, 12.0);
    }

    let _ = state.audio_tx.send(AudioCommand::SetFx(AudioFx {
        eq_enabled: eq_enabled && !normalization,
        eq_bands: bands,
        normalization,
    }));

    Ok(())
}

#[tauri::command]
async fn get_spectrum(state: tauri::State<'_, AppState>) -> Result<Vec<f32>, String> {
    let spectrum = state.spectrum.clone();
    tokio::task::spawn_blocking(move || compute_spectrum(&spectrum))
        .await
        .map_err(|e| e.to_string())?
}

fn compute_spectrum(spectrum: &Arc<Mutex<VecDeque<f32>>>) -> Result<Vec<f32>, String> {
    const FFT_SIZE: usize = 2048;
    const BANDS: usize = 32;

    let samples: Vec<f32> = {
        let buffer = spectrum.lock().map_err(|e| e.to_string())?;
        buffer.iter().copied().collect()
    };

    if samples.is_empty() {
        return Ok(vec![0.0; BANDS]);
    }

    let mut input = vec![Complex32::new(0.0, 0.0); FFT_SIZE];
    let start = samples.len().saturating_sub(FFT_SIZE);
    for (index, sample) in samples[start..].iter().enumerate() {
        let window = 0.5
            - 0.5
                * ((2.0 * std::f32::consts::PI * index as f32 / (FFT_SIZE - 1) as f32).cos());
        input[index] = Complex32::new(sample * window, 0.0);
    }

    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    fft.process(&mut input);

    let mut bands = vec![0.0f32; BANDS];
    for index in 1..FFT_SIZE / 2 {
        let magnitude = input[index].norm();
        let band = ((index as f32 / (FFT_SIZE / 2) as f32) * BANDS as f32).floor() as usize;
        if band < BANDS {
            bands[band] = bands[band].max(magnitude);
        }
    }

    let maximum = bands.iter().copied().fold(0.0f32, f32::max).max(1e-6);
    for value in &mut bands {
        *value = (*value / maximum).sqrt().min(1.0);
    }

    Ok(bands)
}

#[tauri::command]
async fn update_discord(
    title: String,
    artist: String,
    playing: bool,
    position: f64,
    duration: f64,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        discord::update(&title, &artist, playing, position, duration)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_lyrics(
    track_id: String,
    source: String,
    path: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    if source == "yandex" {
        let client = {
            let guard = state.ym_client.lock().map_err(|e| e.to_string())?;
            guard.as_ref().ok_or("Токен Яндекса не установлен")?.clone()
        };

        let lyrics = client
            .track_lyrics(&track_id, yamuse::types::LyricsFormat::Lrc)
            .await
            .map_err(|e| format!("Не удалось получить текст: {}", e))?;

        return lyrics
            .text(client.transport())
            .await
            .map_err(|e| format!("Не удалось загрузить текст: {}", e));
    }

    if let Some(path) = path {
        if !is_allowed_media_path(&path, &state) {
            return Err("Текст вне медиатеки недоступен".to_string());
        }
        let lrc_path = std::path::Path::new(&path).with_extension("lrc");
        if lrc_path.is_file() {
            return std::fs::read_to_string(lrc_path)
                .map_err(|e| format!("Не удалось прочитать .lrc: {}", e));
        }
    }

    Err("Текст доступен для Яндекс.Музыки и локальных .lrc".to_string())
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
async fn save_playlists(playlists: Vec<PlaylistData>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || save_playlists_blocking(playlists))
        .await
        .map_err(|e| e.to_string())?
}

fn save_playlists_blocking(playlists: Vec<PlaylistData>) -> Result<(), String> {
    let path = playlists_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Не удалось создать каталог настроек: {}", e))?;
    }

    let json = serde_json::to_string_pretty(&playlists).map_err(|e| e.to_string())?;
    let temp_path = path.with_extension("json.tmp");
    let backup_path = path.with_extension("json.bak");
    std::fs::write(&temp_path, json).map_err(|e| e.to_string())?;

    if path.exists() {
        let _ = std::fs::copy(&path, &backup_path);
    }

    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }

    if let Err(error) = std::fs::rename(&temp_path, &path) {
        if backup_path.exists() {
            let _ = std::fs::copy(&backup_path, &path);
        }
        return Err(error.to_string());
    }

    Ok(())
}

#[tauri::command]
async fn load_playlists() -> Result<Vec<PlaylistData>, String> {
    tokio::task::spawn_blocking(load_playlists_blocking)
        .await
        .map_err(|e| e.to_string())?
}

fn load_playlists_blocking() -> Result<Vec<PlaylistData>, String> {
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
        media_lib::migrate_cache(&media_dir);
        media_lib::enforce_cache_limit(&media_dir);
    }

    let ym_client = if !settings.token_yandex.is_empty() {
        Client::builder().token(settings.token_yandex.clone()).build().ok()
    } else {
        None
    };

    let spectrum: Arc<Mutex<VecDeque<f32>>> =
        Arc::new(Mutex::new(VecDeque::with_capacity(4096)));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let audio_tx = spawn_audio_thread(app_handle.clone(), spectrum.clone());
            let initial_fx = AudioFx::from(&settings);
            let _ = audio_tx.send(AudioCommand::SetFx(initial_fx));
            media_keys::spawn(app_handle);
            
            app.manage(AppState {
                audio_tx,
                ym_client: Mutex::new(ym_client),
                settings: Mutex::new(settings),
                play_seq: AtomicU64::new(0),
                spectrum,
            });

            if let Some(window) = app.get_webview_window("main") {
                if let Err(err) = smtc::init(&window, app.handle().clone()) {
                    eprintln!("Rust: SMTC недоступен: {}", err);
                    smtc::set_error(&err);
                }

                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_clone.hide();
                    }
                });
            }

            let show = MenuItem::with_id(app, "show", "Показать", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;

            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.unminimize();
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }

            tray.build(app)?;
            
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
            get_lyrics, update_smtc,
            update_discord, get_spectrum, set_audio_fx, set_media_active, smtc_error,
            make_cache_permanent, revert_cache_to_temp,
            play_youtube_track, search_youtube,
            import_soundcloud_playlist,
            import_yandex_playlist,
            save_playlists, load_playlists,
            media_lib::clear_all_cache,
            media_lib::cache_info,
            media_lib::cache_files,
            media_lib::delete_cache_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}