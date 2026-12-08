use walkdir::WalkDir;
use std::{fs::{self, create_dir_all}, path::PathBuf};
use crate::settings::{load_settings_from_file, save_settings_to_file};


#[tauri::command]
pub fn set_media_lib(path : PathBuf) -> Result<(), String> {
    create_dir_all(&path).map_err(|er| return format!("cannot create this dir: {}", er.to_string()))?;
    let mut cfg = load_settings_from_file();
    cfg.media_lib_dir = path;
    save_settings_to_file(&cfg)  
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