use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use rodio::Decoder;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::BufReader;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use std::{
    fs::{self, create_dir_all},
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
use crate::settings::save_settings_to_file;
use crate::AppState;

#[tauri::command]
pub fn set_media_lib(path: PathBuf, state: tauri::State<'_, AppState>) -> Result<(), String> {
    create_dir_all(&path).map_err(|er| format!("cannot create this dir: {}", er))?;
    let mut cfg = state.settings.lock().map_err(|e| e.to_string())?;
    cfg.media_lib_dir = path;
    save_settings_to_file(&cfg)?;
    Ok(())
}

fn self_move_check(path: &PathBuf, media_lib: &Path) -> bool {
    match (fs::canonicalize(path), fs::canonicalize(media_lib)) {
        (Ok(p), Ok(l)) => p.starts_with(l),
        _ => false,
    }
}

fn create_unique_file(path: &PathBuf, dir: &PathBuf) -> Result<PathBuf, String> {
    if !path.is_file() { return Err("Выбран не файл".to_string()) };
    let ext = path.extension().ok_or("Странное имя файла")?;
    let file_stem = path.file_stem().ok_or("У файла нет расширения")?;
    
    let mut counter = 1;

    loop {
        let mut new_file_name = file_stem.to_os_string();
        new_file_name.push(format!("({}).", counter.to_string()));
        new_file_name.push(ext);

        let new_file = dir.join(&new_file_name);

        if !new_file.exists() {
            return Ok(new_file);
        }

        counter += 1;
    }
}

fn is_supported_audio_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "wave" | "ogg" | "oga" | "m4a"
    )
}

fn valid_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(is_supported_audio_ext)
        .unwrap_or(false)
}

fn valid_file_check(path: &PathBuf, media_lib: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("Выбран не файл".to_string());
    }
    if !valid_extension(&path) {
        return Err("Файл не подходящего расширения".to_string());
    }
    if self_move_check(&path, media_lib) { return Err("Файл уже в медиа библиотеке".to_string()) };
    Ok(())
}

pub fn file_copy_ml(path: PathBuf, media_lib: &Path) -> Result<(), String> {
    valid_file_check(&path, media_lib)?;

    fs::create_dir_all(media_lib).map_err(|er| format!("Не удалось создать media lib: {}", er))?;

    let mut new_file = media_lib.join(&path.file_name().unwrap());

    if new_file.exists() {
        new_file = create_unique_file(&path, &media_lib.to_path_buf())?;
    };

    fs::copy(path, new_file).map_err(|er| format!("Не получилось скопировать файл: {}", er))?;
    Ok(())
}

fn copy_dir_blocking(path: PathBuf, media_lib: PathBuf) -> Result<Vec<(PathBuf, String)>, String> {
    let mut unsuitable_file: Vec<(PathBuf, String)> = Vec::new();
    
    for result in WalkDir::new(path) {
        let entry = result.map_err(|er| format!("Не получилось открыть директорию: {}", er))?;
        if entry.path().is_file() {
            if let Err(msg) = file_copy_ml(entry.path().to_path_buf(), &media_lib) {
                unsuitable_file.push((entry.path().to_path_buf(), msg));
            }
        }
    }

    Ok(unsuitable_file)
}

#[tauri::command]
pub async fn copy_dir_to_ml(path: PathBuf, state: tauri::State<'_, AppState>) -> Result<Vec<(PathBuf, String)>, String> {
    let media_lib = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.clone()
    };
    tokio::task::spawn_blocking(move || copy_dir_blocking(path, media_lib))
        .await
        .map_err(|e| e.to_string())?
}

fn folder_cover(file_path: &Path) -> Option<String> {
    let directory = file_path.parent()?;
    let candidates = [
        ("cover.jpg", "image/jpeg"),
        ("folder.jpg", "image/jpeg"),
        ("front.jpg", "image/jpeg"),
        ("artwork.jpg", "image/jpeg"),
        ("cover.png", "image/png"),
        ("folder.png", "image/png"),
    ];

    for (name, mime) in candidates {
        let candidate = directory.join(name);
        let Ok(metadata) = fs::metadata(&candidate) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 200 * 1024 {
            continue;
        }
        if let Ok(data) = fs::read(&candidate) {
            return Some(format!("data:{};base64,{}", mime, BASE64.encode(data)));
        }
    }

    None
}

fn local_track_json(file_path: &Path) -> serde_json::Value {
    let mut title = file_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let mut artist = "Unknown".to_string();
    let mut album = String::new();
    let mut duration = "0:00".to_string();
    let mut cover_url = String::new();

    if let Ok(tagged) = lofty::read_from_path(file_path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(value) = tag.title() {
                let value = value.trim();
                if !value.is_empty() {
                    title = value.to_string();
                }
            }

            if let Some(value) = tag.artist() {
                let value = value.trim();
                if !value.is_empty() {
                    artist = value.to_string();
                }
            }

            if let Some(value) = tag.album() {
                album = value.trim().to_string();
            }

            if let Some(picture) = tag.pictures().first() {
                let data = picture.data();
                if !data.is_empty() && data.len() <= 200 * 1024 {
                    let mime = picture
                        .mime_type()
                        .map(|mime| mime.as_str().to_string())
                        .unwrap_or_else(|| "image/jpeg".to_string());
                    cover_url = format!("data:{};base64,{}", mime, BASE64.encode(data));
                }
            }
        }

        let seconds = tagged.properties().duration().as_secs();
        if seconds > 0 {
            duration = crate::providers::format_duration(seconds);
        }
    }

    if cover_url.is_empty() {
        if let Some(fallback) = folder_cover(file_path) {
            cover_url = fallback;
        }
    }

    serde_json::json!({
        "title": title,
        "artist": artist,
        "album": album,
        "file_path": file_path.to_string_lossy().to_string(),
        "duration": duration,
        "cover_url": cover_url
    })
}

struct CachedTrack {
    modified: Option<SystemTime>,
    size: u64,
    json: serde_json::Value,
}

static METADATA_CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedTrack>>> = OnceLock::new();

fn local_track_json_cached(file_path: &Path) -> serde_json::Value {
    let metadata = fs::metadata(file_path).ok();
    let modified = metadata.as_ref().and_then(|meta| meta.modified().ok());
    let size = metadata.as_ref().map(|meta| meta.len()).unwrap_or(0);

    let cache = METADATA_CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(cache) = cache.lock() {
        if let Some(entry) = cache.get(file_path) {
            if entry.modified == modified && entry.size == size {
                return entry.json.clone();
            }
        }
    }

    let json = local_track_json(file_path);

    if let Ok(mut cache) = cache.lock() {
        if cache.len() >= 2048 {
            cache.clear();
        }
        cache.insert(
            file_path.to_path_buf(),
            CachedTrack {
                modified,
                size,
                json: json.clone(),
            },
        );
    }

    json
}

fn collect_local_tracks(media_dir: &str) -> Result<Vec<serde_json::Value>, String> {
    let mut tracks = Vec::new();
    let path = Path::new(media_dir);
    if !path.exists() {
        return Ok(tracks);
    }

    for entry in WalkDir::new(path)
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !entry.file_name().to_string_lossy().starts_with('.'))
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }

        let file_path = entry.path();
        let Some(ext) = file_path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if !is_supported_audio_ext(ext) {
            continue;
        }

        tracks.push(local_track_json_cached(file_path));
    }

    tracks.sort_by(|a, b| {
        a["file_path"]
            .as_str()
            .unwrap_or("")
            .cmp(b["file_path"].as_str().unwrap_or(""))
    });
    Ok(tracks)
}

#[tauri::command]
pub async fn get_local_tracks(state: tauri::State<'_, crate::AppState>) -> Result<Vec<serde_json::Value>, String> {
    let media_dir = {
        let settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.media_lib_dir.to_string_lossy().to_string()
    };

    tokio::task::spawn_blocking(move || collect_local_tracks(&media_dir))
        .await
        .map_err(|e| e.to_string())?
}

// --- ЛОГИКА КЭШИРОВАНИЯ ---

fn get_cache_dir(media_lib_dir: &str) -> PathBuf {
    let mut path = PathBuf::from(media_lib_dir);
    path.push(".sadamuz_cache");
    let _ = fs::create_dir_all(&path);
    path
}

fn cache_hash(source: &str, track_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    hasher.update(b"\0");
    hasher.update(track_id.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn cache_file_name(prefix: &str, source: &str, track_id: &str) -> String {
    let hash = cache_hash(source, track_id);
    let safe_source: String = source
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(32)
        .collect();
    let safe_source = if safe_source.is_empty() { "source" } else { &safe_source };
    let extension = if track_id.ends_with("#flac") { "flac" } else { "mp3" };
    format!("{}_{}_{}.{}", prefix, safe_source, &hash[..32], extension)
}

fn cache_file_path(media_lib_dir: &str, prefix: &str, source: &str, track_id: &str) -> PathBuf {
    get_cache_dir(media_lib_dir).join(cache_file_name(prefix, source, track_id))
}

fn is_valid_cache_file(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if metadata.len() == 0 {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    Decoder::new(BufReader::new(file)).is_ok()
}

pub fn find_cached_track(media_lib_dir: &str, source: &str, track_id: &str, is_permanent: bool) -> Option<PathBuf> {
    let temp_path = cache_file_path(media_lib_dir, "temp", source, track_id);
    let perm_path = cache_file_path(media_lib_dir, "perm", source, track_id);

    if is_permanent {
        if !is_valid_cache_file(&perm_path) && is_valid_cache_file(&temp_path) {
            let _ = fs::rename(&temp_path, &perm_path);
        }
        if is_valid_cache_file(&perm_path) {
            return Some(perm_path);
        }
    }

    if is_valid_cache_file(&temp_path) {
        return Some(temp_path);
    }
    if is_valid_cache_file(&perm_path) {
        return Some(perm_path);
    }
    None
}

#[allow(dead_code)]
pub fn save_bytes_to_cache(bytes: &[u8], track_id: &str, source: &str, media_lib_dir: &str, is_permanent: bool) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Провайдер вернул пустой ответ".to_string());
    }

    let prefix = if is_permanent { "perm" } else { "temp" };
    let final_path = cache_file_path(media_lib_dir, prefix, source, track_id);

    if is_valid_cache_file(&final_path) {
        return Ok(final_path.to_string_lossy().to_string());
    }

    let temp_path = final_path.with_extension(format!(
        "part-{}",
        crate::providers::unique_suffix()
    ));
    fs::write(&temp_path, bytes).map_err(|e| format!("Ошибка записи файла: {}", e))?;

    let valid_audio = std::fs::File::open(&temp_path)
        .ok()
        .map(|file| Decoder::new(BufReader::new(file)).is_ok())
        .unwrap_or(false);
    if !valid_audio {
        let _ = fs::remove_file(&temp_path);
        return Err("Провайдер вернул не аудио".to_string());
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }

    fs::rename(&temp_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&temp_path);
        format!("Ошибка сохранения файла: {}", e)
    })?;

    enforce_cache_limit(media_lib_dir);

    Ok(final_path.to_string_lossy().to_string())
}

pub fn save_file_to_cache(
    temp_path: &Path,
    track_id: &str,
    source: &str,
    media_lib_dir: &str,
    is_permanent: bool,
) -> Result<String, String> {
    let source_file = std::fs::File::open(temp_path)
        .map_err(|e| format!("Не удалось открыть temp-файл: {}", e))?;
    if Decoder::new(BufReader::new(source_file)).is_err() {
        return Err("Провайдер вернул не аудио".to_string());
    }

    let prefix = if is_permanent { "perm" } else { "temp" };
    let final_path = cache_file_path(media_lib_dir, prefix, source, track_id);

    if is_valid_cache_file(&final_path) {
        let _ = fs::remove_file(temp_path);
        return Ok(final_path.to_string_lossy().to_string());
    }

    let part_path = final_path.with_extension(format!(
        "part-{}",
        crate::providers::unique_suffix()
    ));

    if fs::rename(temp_path, &part_path).is_err() {
        fs::copy(temp_path, &part_path).map_err(|e| format!("Ошибка копирования в кэш: {}", e))?;
        let _ = fs::remove_file(temp_path);
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("Ошибка сохранения файла: {}", e)
    })?;

    enforce_cache_limit(media_lib_dir);
    Ok(final_path.to_string_lossy().to_string())
}

fn cache_ids(track_id: &str, source: &str) -> Vec<String> {
    if source == "yandex" {
        vec![format!("{}#mp3", track_id), format!("{}#flac", track_id)]
    } else {
        vec![track_id.to_string()]
    }
}

pub fn promote_cache(media_lib_dir: &str, source: &str, track_id: &str) -> Result<(), String> {
    let mut last_error = None;
    for id in cache_ids(track_id, source) {
        if let Err(error) = promote_cache_one(media_lib_dir, source, &id) {
            last_error = Some(error);
        }
    }
    last_error.map_or(Ok(()), Err)
}

fn promote_cache_one(media_lib_dir: &str, source: &str, track_id: &str) -> Result<(), String> {
    let temp_path = cache_file_path(media_lib_dir, "temp", source, track_id);
    let perm_path = cache_file_path(media_lib_dir, "perm", source, track_id);

    if is_valid_cache_file(&perm_path) {
        if temp_path.exists() {
            let _ = fs::remove_file(&temp_path);
        }
        return Ok(());
    }
    if !is_valid_cache_file(&temp_path) {
        return Ok(());
    }

    fs::rename(&temp_path, &perm_path)
        .map_err(|e| format!("Не удалось сделать кэш постоянным: {}", e))
}

pub fn demote_cache(media_lib_dir: &str, source: &str, track_id: &str) -> Result<(), String> {
    let mut last_error = None;
    for id in cache_ids(track_id, source) {
        if let Err(error) = demote_cache_one(media_lib_dir, source, &id) {
            last_error = Some(error);
        }
    }
    last_error.map_or(Ok(()), Err)
}

fn demote_cache_one(media_lib_dir: &str, source: &str, track_id: &str) -> Result<(), String> {
    let temp_path = cache_file_path(media_lib_dir, "temp", source, track_id);
    let perm_path = cache_file_path(media_lib_dir, "perm", source, track_id);

    if is_valid_cache_file(&temp_path) || !is_valid_cache_file(&perm_path) {
        return Ok(());
    }

    fs::rename(&perm_path, &temp_path)
        .map_err(|e| format!("Не удалось вернуть кэш во временные: {}", e))
}

#[allow(dead_code)]
pub fn clear_temp_cache(media_lib_dir: &str) {
    let cache_dir = get_cache_dir(media_lib_dir);
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if filename.starts_with("temp_") {
                    let _ = fs::remove_file(entry.path());
                    println!("Rust: Удален временный файл кэша: {}", filename);
                }
            }
        }
    }
}

fn is_current_cache_name(name: &str) -> bool {
    let Some(stem) = name
        .strip_suffix(".mp3")
        .or_else(|| name.strip_suffix(".flac"))
    else {
        return false;
    };

    let parts: Vec<&str> = stem.split('_').collect();
    if parts.len() != 3 {
        return false;
    }

    let (prefix, source, hash) = (parts[0], parts[1], parts[2]);
    if prefix != "temp" && prefix != "perm" {
        return false;
    }
    if !matches!(source, "yandex" | "audius" | "soundcloud" | "youtube") {
        return false;
    }

    hash.len() == 32 && hash.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Удаляет кэш старого формата (по названию трека) и недописанные `.part`.
pub fn migrate_cache(media_lib_dir: &str) {
    let cache_dir = get_cache_dir(media_lib_dir);
    let Ok(entries) = fs::read_dir(&cache_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };

        if name.contains(".part") {
            let _ = fs::remove_file(entry.path());
            continue;
        }

        if (name.starts_with("temp_") || name.starts_with("perm_"))
            && !is_current_cache_name(&name)
        {
            let _ = fs::remove_file(entry.path());
            println!("Rust: Удалён устаревший файл кэша: {}", name);
        }
    }
}

/// Держит кэш в пределах лимита: сначала удаляет старые temp, затем perm.
pub fn enforce_cache_limit(media_lib_dir: &str) {
    const CACHE_LIMIT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

    let cache_dir = get_cache_dir(media_lib_dir);
    let Ok(entries) = fs::read_dir(&cache_dir) else {
        return;
    };

    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let mut total = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }

        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !is_current_cache_name(name) {
            continue;
        }

        let modified = metadata
            .modified()
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let is_temp = name.starts_with("temp_");
        total += metadata.len();
        if is_temp {
            files.push((path, metadata.len(), modified));
        }
    }

    if total <= CACHE_LIMIT_BYTES {
        return;
    }

    files.sort_by_key(|(_, _, modified)| *modified);

    for (path, size, _) in files {
        if total <= CACHE_LIMIT_BYTES {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
            println!("Rust: Кэш превышен, удалён {}", path.display());
        }
    }
}

pub fn is_audio_file(filename: &str) -> bool {
    Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(is_supported_audio_ext)
        .unwrap_or(false)
}

#[tauri::command]
pub async fn clear_all_cache(state: tauri::State<'_, crate::AppState>) -> Result<(), String> {
    let media_dir = cache_media_dir(&state)?;
    tokio::task::spawn_blocking(move || clear_all_cache_for_dir(&media_dir))
        .await
        .map_err(|e| e.to_string())?
}

fn clear_all_cache_for_dir(media_dir: &str) -> Result<(), String> {
    let cache_dir = get_cache_dir(media_dir);

    if let Ok(entries) = std::fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if (filename.starts_with("temp_") || filename.starts_with("perm_")) 
                    && is_audio_file(filename) {
                    let _ = std::fs::remove_file(entry.path());
                    println!("Rust: Удален файл кэша: {}", filename);
                }
            }
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct CacheInfo {
    total_bytes: u64,
    temp_bytes: u64,
    perm_bytes: u64,
    files: usize,
}

#[derive(serde::Serialize)]
pub struct CacheFileInfo {
    name: String,
    size: u64,
    permanent: bool,
}

fn cache_media_dir(state: &tauri::State<'_, crate::AppState>) -> Result<String, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    Ok(settings.media_lib_dir.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cache_info(state: tauri::State<'_, crate::AppState>) -> Result<CacheInfo, String> {
    let media_dir = cache_media_dir(&state)?;
    tokio::task::spawn_blocking(move || cache_info_for_dir(&media_dir))
        .await
        .map_err(|e| e.to_string())?
}

fn cache_info_for_dir(media_dir: &str) -> Result<CacheInfo, String> {
    let cache_dir = get_cache_dir(media_dir);

    let mut info = CacheInfo {
        total_bytes: 0,
        temp_bytes: 0,
        perm_bytes: 0,
        files: 0,
    };

    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !is_audio_file(&name) {
                continue;
            }

            info.files += 1;
            info.total_bytes += metadata.len();
            if name.starts_with("perm_") {
                info.perm_bytes += metadata.len();
            } else {
                info.temp_bytes += metadata.len();
            }
        }
    }

    Ok(info)
}

#[tauri::command]
pub async fn cache_files(state: tauri::State<'_, crate::AppState>) -> Result<Vec<CacheFileInfo>, String> {
    let media_dir = cache_media_dir(&state)?;
    tokio::task::spawn_blocking(move || cache_files_for_dir(&media_dir))
        .await
        .map_err(|e| e.to_string())?
}

fn cache_files_for_dir(media_dir: &str) -> Result<Vec<CacheFileInfo>, String> {
    let cache_dir = get_cache_dir(media_dir);

    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !is_audio_file(&name) {
                continue;
            }

            files.push(CacheFileInfo {
                permanent: name.starts_with("perm_"),
                name,
                size: metadata.len(),
            });
        }
    }

    files.sort_by(|a, b| {
        (!a.permanent, &a.name).cmp(&(!b.permanent, &b.name))
    });

    Ok(files)
}

#[tauri::command]
pub async fn delete_cache_file(
    name: String,
    state: tauri::State<'_, crate::AppState>,
) -> Result<(), String> {
    let media_dir = cache_media_dir(&state)?;
    tokio::task::spawn_blocking(move || delete_cache_file_for_dir(&media_dir, &name))
        .await
        .map_err(|e| e.to_string())?
}

fn delete_cache_file_for_dir(media_dir: &str, name: &str) -> Result<(), String> {
    let cache_dir = get_cache_dir(media_dir);

    let safe_name = Path::new(name)
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("Некорректное имя файла кэша")?;
    if safe_name != name {
        return Err("Некорректное имя файла кэша".to_string());
    }

    let path = cache_dir.join(safe_name);
    if !path.is_file() {
        return Err("Файл кэша не найден".to_string());
    }

    fs::remove_file(path).map_err(|e| format!("Не удалось удалить файл: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_name_is_unique_per_track() {
        let first = cache_file_name("temp", "yandex", "123");
        let second = cache_file_name("temp", "yandex", "124");
        assert_ne!(first, second);
        assert!(first.ends_with(".mp3"));
    }

    #[test]
    fn cache_name_is_stable() {
        assert_eq!(
            cache_file_name("perm", "audius", "abc"),
            cache_file_name("perm", "audius", "abc")
        );
    }

    #[test]
    fn extension_filter_is_consistent() {
        assert!(is_supported_audio_ext("MP3"));
        assert!(is_supported_audio_ext("m4a"));
        assert!(is_supported_audio_ext("wav"));
        assert!(!is_supported_audio_ext("opus"));
        assert!(!is_supported_audio_ext("webm"));
        assert!(!is_supported_audio_ext("txt"));
    }

    #[test]
    fn recognises_current_and_old_cache_names() {
        assert!(is_current_cache_name(
            "temp_yandex_0123456789abcdef0123456789abcdef.mp3"
        ));
        assert!(is_current_cache_name(
            "perm_soundcloud_0123456789abcdef0123456789abcdef.mp3"
        ));
        assert!(!is_current_cache_name("temp_yandex_Song_Title.mp3"));
        assert!(!is_current_cache_name("temp_yandex_short.mp3"));
        assert!(!is_current_cache_name("other_yandex_0123456789abcdef0123456789abcdef.mp3"));
    }
}