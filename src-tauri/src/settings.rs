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
    stored.token_yandex = crate::secrets::protect(&s.token_yandex);
    stored.token_audius = crate::secrets::protect(&s.token_audius);

    let json = serde_json::to_string_pretty(&stored).map_err(|er| er.to_string())?;
    fs::write(path, json).map_err(|er| er.to_string())
}

pub fn load_settings_from_file() -> Settings {
    let Ok(path) = get_settings_path() else { return Settings::default(); };

    let mut settings: Settings = fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();

    settings.token_yandex = crate::secrets::unprotect(&settings.token_yandex);
    settings.token_audius = crate::secrets::unprotect(&settings.token_audius);

    settings
}