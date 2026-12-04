#[tauri::command]
fn play_audio(url: String) {
    println!("Rust: Получена команда играть аудио по ссылке: {}", url);
    // Тут будет логика воспроизведения
}

#[tauri::command]
fn pause_audio() {
    println!("Rust: Пауза");
}

#[tauri::command]
fn play_local_file(path: String) {
    println!("Rust: Играем локальный файл: {}", path);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Регистрируем все наши команды
        .invoke_handler(tauri::generate_handler![
            play_audio, 
            pause_audio, 
            play_local_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}