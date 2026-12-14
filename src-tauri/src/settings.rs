use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};


#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub token_yandex: String,
    pub token_audius: String,
    pub filter_yandex: bool,
    pub filter_soundcloud: bool,
    pub filter_audius: bool,
    pub media_lib_dir: PathBuf,
    pub filter_youtube: bool,
    pub yandex_lossless: bool,
    pub eq_enabled: bool,
    #[serde(default = "default_eq_bands")]
    pub eq_bands: [f32; 5],
    pub normalization: bool,
    pub discord_presence: bool,
    #[serde(default = "default_volume")]
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: bool,
}

fn default_volume() -> f32 {
    0.7
}

fn default_eq_bands() -> [f32; 5] {
    [0.0; 5]
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            token_yandex: String::new(),
            token_audius: String::new(),
            filter_yandex: true,
            filter_soundcloud: true,
            filter_audius: true,
            filter_youtube: true,
            yandex_lossless: false,
            eq_enabled: false,
            eq_bands: [0.0; 5],
            normalization: false,
            discord_presence: true,
            volume: 0.7,
            shuffle: false,
            repeat: false,
            media_lib_dir: (dirs::audio_dir().unwrap_or(PathBuf::from("."))),
        }
    }
}


fn get_settings_path() -> Result<PathBuf, String>{
    let mut path = dirs::config_dir().unwrap_or(PathBuf::from("."));
    path.push("sadamuz");

    fs::create_dir_all(&path).map_err(|msg| format!("cannot create config dir: {}", msg ))?;
    
    Ok(path.join("settings.json"))
}

pub fn save_settings_to_file(s: &Settings) -> Result<(), String> {
    let path = get_settings_path()?;

    let mut stored = s.clone();
    stored.token_yandex = crate::secrets::protect(&s.token_yandex)?;
    stored.token_audius = crate::secrets::protect(&s.token_audius)?;

    let json = serde_json::to_string_pretty(&stored).map_err(|er| er.to_string())?;
    let temp_path = path.with_extension("json.tmp");
    let backup_path = path.with_extension("json.bak");
    fs::write(&temp_path, json).map_err(|er| er.to_string())?;

    if path.exists() {
        let _ = fs::copy(&path, &backup_path);
        fs::remove_file(&path).map_err(|er| er.to_string())?;
    }

    if let Err(error) = fs::rename(&temp_path, &path) {
        if backup_path.exists() {
            let _ = fs::copy(&backup_path, &path);
        }
        return Err(error.to_string());
    }

    Ok(())
}

pub fn load_settings_from_file() -> Settings {
    let Ok(path) = get_settings_path() else { return Settings::default(); };

    let Some(json) = fs::read_to_string(&path).ok() else {
        return Settings::default();
    };

    let mut settings: Settings = match serde_json::from_str(&json) {
        Ok(settings) => settings,
        Err(error) => {
            let backup = path.with_file_name(format!(
                "settings.corrupt-{}.json",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            ));
            let _ = fs::copy(&path, &backup);
            eprintln!(
                "Rust: settings.json повреждён ({}), копия сохранена в {}",
                error,
                backup.display()
            );
            Settings::default()
        }
    };

    match crate::secrets::unprotect(&settings.token_yandex) {
        Ok(token) => settings.token_yandex = token,
        Err(error) => {
            eprintln!("Rust: не удалось расшифровать токен Яндекса: {}", error);
            settings.token_yandex.clear();
        }
    }
    match crate::secrets::unprotect(&settings.token_audius) {
        Ok(token) => settings.token_audius = token,
        Err(error) => {
            eprintln!("Rust: не удалось расшифровать токен Audius: {}", error);
            settings.token_audius.clear();
        }
    }

    settings
}