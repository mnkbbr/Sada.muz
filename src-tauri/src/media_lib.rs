use walkdir::WalkDir;
use std::{fs::{self, create_dir_all}, path::PathBuf};
use crate::settings::{load_settings_from_file, save_settings_to_file};
use crate::AppState;
use sha2::{Sha256, Digest};
use std::process::Command;

#[tauri::command]
pub fn set_media_lib(path: PathBuf, state: tauri::State<'_, AppState>) -> Result<(), String> {
    create_dir_all(&path).map_err(|er| format!("cannot create this dir: {}", er))?;
    let mut cfg = state.settings.lock().map_err(|e| e.to_string())?;
    cfg.media_lib_dir = path;
    save_settings_to_file(&cfg)?;
    Ok(())
}
pub fn get_media_lib() -> PathBuf {
    let cfg = load_settings_from_file();
    cfg.media_lib_dir
}
// return true if file already in media lib
fn self_move_check(path : &PathBuf) -> bool {
    let ml = load_settings_from_file().media_lib_dir;
    match (fs::canonicalize(path), fs::canonicalize(&ml)) {
        (Ok(p), Ok(l)) => p.starts_with(l),
        _ => false,
    }
}
fn create_unique_file(path :&PathBuf, dir :&PathBuf ) -> Result<PathBuf, String> {
    if !path.is_file() { return Err("Выбран не файл".to_string())};
    let ext = path.extension().ok_or("Странное имя файла")?;
    let file_stem = path.file_stem().ok_or("У файла нет расширения")?;
    
    let mut counter = 1;

    loop {
        let mut new_file_name = file_stem.to_os_string();
        new_file_name.push( format!("({}).", counter.to_string()));
        new_file_name.push(ext);

        let new_file = dir.join(&new_file_name);

        if !new_file.exists() {
            return Ok(new_file);
        }

        counter += 1;
    }
}
fn valid_extension(path : &PathBuf) -> bool {
    path.extension().and_then(|st| st.to_str()).map(|ex| match ex.to_lowercase().as_str() {
            "mp3" | "flac" | "wav" | "wave" | "ogg" | "oga" => true,
            _ => false,
        }).unwrap_or(false)
}

fn valid_file_check(path:&PathBuf) -> Result<(), String>{
    if !path.is_file() {
        return Err("Выбран не файл".to_string());
    }
    if !valid_extension(&path) {
        return Err("Файл не подходящего разрешения".to_string());
    }
    if self_move_check(&path) { return Err("Файл уже в медиа библиотеке".to_string())};
    Ok(())
}

pub fn file_move_ml(path : PathBuf) -> Result<(), String> {
    valid_file_check(&path)?;

    let ml = load_settings_from_file().media_lib_dir;
    fs::create_dir_all(&ml).map_err(|er| return format!("Не удалось создать media lib: {}" , er))?;

    let mut new_file = ml
    .join(&path.file_name().unwrap());

    if new_file.exists() {
        new_file = create_unique_file(&path, &ml)?;
    };

    fs::rename(path,new_file).map_err(|er| return format!("Не получилось скопировать файл: {}", er))?;
    Ok(())
}

pub fn file_copy_ml(path : PathBuf) -> Result<(), String> {
    valid_file_check(&path)?;

    let ml = load_settings_from_file().media_lib_dir;
    fs::create_dir_all(&ml).map_err(|er| return format!("Не удалось создать media lib: {}" , er))?;


    let mut new_file = ml
    .join(&path.file_name().unwrap());

    if new_file.exists() {
        new_file = create_unique_file(&path, &ml)?;
    };

    fs::copy(path,new_file).map_err(|er| return format!("Не получилось скопировать файл: {}", er))?;
    Ok(())
}

//maybe remake +er_struct +dir_skip +optimize_sett.json-(quick_cpy-quick_move) 
#[tauri::command]
pub fn copy_dir_to_ml(path : PathBuf) -> Result<Vec<(PathBuf,String)>, String> {
    let mut unsuitable_file:Vec<(PathBuf, String)> = Vec::new();
    
    for result in WalkDir::new(path) {
    let entry = result.map_err(|er| format!("Не получилось открыть директорию: {}", er))?;
    if entry.path().is_file() {
        if let Err(msg) = file_copy_ml(entry.path().to_path_buf()) {
            unsuitable_file.push((entry.path().to_path_buf(),msg));
        }
    }
}

Ok(unsuitable_file)

}


//Достает треки из папки
#[tauri::command]
pub fn get_local_tracks(state: tauri::State<'_, crate::AppState>) -> Result<Vec<serde_json::Value>, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    let media_dir = settings.media_lib_dir.to_string_lossy().to_string();
    
    let mut tracks = Vec::new();
    let path = std::path::Path::new(&media_dir);
    
    if !path.exists() { return Ok(tracks); }

    fn visit_dirs(dir: &std::path::Path, tracks: &mut Vec<serde_json::Value>) -> std::io::Result<()> {
        if dir.is_dir() {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                
                // Игнорируем скрытые папки (в том числе .sadamuz_cache)
                if path.is_dir() {
                    if let Some(folder_name) = path.file_name().and_then(|n| n.to_str()) {
                        if folder_name.starts_with('.') {
                            continue; // Пропускаем скрытые папки
                        }
                    }
                    visit_dirs(&path, tracks)?;
                } else {
                    // Берем только аудиофайлы
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        let ext = ext.to_lowercase();
                        if ext == "mp3" || ext == "m4a" || ext == "opus" || ext == "webm" || ext == "ogg" || ext == "flac" {
                            let title = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                            tracks.push(serde_json::json!({
                                "title": title,
                                "artist": "Unknown",
                                "file_path": path.to_string_lossy().to_string(),
                                "duration": "0:00",
                                "cover_url": ""
                            }));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    visit_dirs(path, &mut tracks).map_err(|e| e.to_string())?;
    Ok(tracks)
}

// Кэширование трека
pub async fn cache_track(url: &str, title: &str, artist: &str, source: &str, media_lib_dir: &str) -> Result<String, String> {
    // 1. Генерируем уникальное имя файла на основе URL (чтобы не было коллизий)
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    let short_hash = &hash[0..16]; // Берем первые 16 символов

    // Очищаем название от недопустимых символов для Windows
    let safe_title = title.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let file_name = format!("{}_{}.mp3", safe_title, short_hash);
    
    let mut file_path = PathBuf::from(media_lib_dir);
    file_path.push(&file_name);

    // 2. Проверяем, есть ли уже этот файл в кэше
    if file_path.exists() {
        println!("Трек уже в кэше: {:?}", file_path);
        return Ok(file_path.to_string_lossy().to_string());
    }

    // 3. Если нет, скачиваем через yt-dlp (в зависимости от источника)
    let output = if source == "local" {
        // Если это локальный файл, просто копируем его
        std::fs::copy(url, &file_path).map_err(|e| e.to_string())?;
        return Ok(file_path.to_string_lossy().to_string());
    } else {
        // Для стриминга (SoundCloud, YouTube и т.д.)
        Command::new("C:\\bin\\yt-dlp.exe")
            .args(&[
                "-x",
                "--audio-format", "mp3",
                "-o", &file_path.to_string_lossy(),
                "--no-playlist",
                "--no-part",
                url
            ])
            .output()
            .map_err(|e| format!("Ошибка запуска yt-dlp: {}", e))?
    };

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Ошибка скачивания: {}", err));
    }

    Ok(file_path.to_string_lossy().to_string())
}

// Создает путь к скрытой папке кэша
fn get_cache_dir(media_lib_dir: &str) -> PathBuf {
    let mut path = PathBuf::from(media_lib_dir);
    path.push(".sadamuz_cache");
    let _ = fs::create_dir_all(&path); // Создаем, если нет
    path
}

pub fn save_bytes_to_cache(bytes: Vec<u8>, title: &str, source: &str, media_lib_dir: &str, is_permanent: bool) -> Result<String, String> {
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash = format!("{:x}", hasher.finalize());
    let short_hash = &hash[0..16];

    let safe_title = title.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    
    // Определяем префикс: perm (постоянный) или temp (временный)
    let prefix = if is_permanent { "perm" } else { "temp" };
    let file_name = format!("{}_{}_{}.mp3", prefix, source, safe_title); // Хэш можно оставить или убрать, для тестов оставим
    
    let cache_dir = get_cache_dir(media_lib_dir);
    let mut file_path = cache_dir.clone();
    file_path.push(&file_name);

    if !file_path.exists() {
        fs::write(&file_path, bytes).map_err(|e| format!("Ошибка записи файла: {}", e))?;
    }

    Ok(file_path.to_string_lossy().to_string())
}

// Функция очистки временных файлов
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

#[tauri::command]
pub fn make_cache_permanent(track_id: &str, source: &str, state: tauri::State<'_, crate::AppState>) -> Result<(), String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    let media_dir = settings.media_lib_dir.to_string_lossy().to_string();
    
    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    
    // Очищаем track_id так же, как это делает yt-dlp при сохранении
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let temp_prefix = format!("temp_{}_{}", source, safe_id);

    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if filename.starts_with(&temp_prefix) {
                    let new_filename = filename.replace("temp_", "perm_");
                    let new_path = cache_dir.join(&new_filename);
                    std::fs::rename(entry.path(), &new_path)
                        .map_err(|e| format!("Ошибка переименования: {}", e))?;
                    println!("Rust: Кэш переведен в постоянный: {}", new_filename);
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

// Добавь в media_lib.rs

// Функция для переименования файла из temp в perm по названию трека
pub fn make_cache_permanent_by_title(title: &str, source: &str, media_lib_dir: &str) -> Result<(), String> {
    let cache_dir = get_cache_dir(media_lib_dir);
    
    // Очищаем название так же, как при сохранении
    let safe_title = title.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let temp_prefix = format!("temp_{}_{}", source, safe_title);

    if let Ok(entries) = fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if filename.starts_with(&temp_prefix) {
                    let new_filename = filename.replace("temp_", "perm_");
                    let new_path = cache_dir.join(&new_filename);
                    std::fs::rename(entry.path(), &new_path)
                        .map_err(|e| format!("Ошибка переименования: {}", e))?;
                    println!("Rust: Кэш переведен в постоянный по названию: {}", new_filename);
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}


// Превращает постоянный кэш обратно в временный
#[tauri::command]
pub fn revert_cache_to_temp(track_id: &str, source: &str, state: tauri::State<'_, crate::AppState>) -> Result<(), String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    let media_dir = settings.media_lib_dir.to_string_lossy().to_string();
    let cache_dir = std::path::Path::new(&media_dir).join(".sadamuz_cache");
    
    let safe_id = track_id.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
    let perm_prefix = format!("perm_{}_{}", source, safe_id);

    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            if let Some(filename) = entry.file_name().to_str() {
                if filename.starts_with(&perm_prefix) {
                    let new_filename = filename.replace("perm_", "temp_");
                    let new_path = cache_dir.join(&new_filename);
                    std::fs::rename(entry.path(), &new_path)
                        .map_err(|e| format!("Ошибка переименования: {}", e))?;
                    println!("Rust: Кэш возвращен в temp: {}", new_filename);
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}