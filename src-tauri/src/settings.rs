use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings{
    pub media_lib_dir: PathBuf

}
impl Default for Settings {
    fn default() -> Self {
        Self { media_lib_dir: (dirs::audio_dir().unwrap_or(PathBuf::from("."))) }
    }
}

fn settings_path() -> Result<PathBuf, String>{
    let mut path = dirs::config_dir().unwrap_or(PathBuf::from("."));
    path.push("sadamuz");

    fs::create_dir_all(&path).map_err(|msg| format!("cannot create config dir: {}", msg ))?;
    
    Ok(path.join("settings.json"))
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    let path = settings_path()?;
    let json = serde_json::to_string_pretty(s).map_err(|er| er.to_string())?;
    fs::write(path, json).map_err(|er| er.to_string())
}

pub fn load_settings() -> Settings {
    let Ok(path) = settings_path() else { return Settings::default(); };

    fs::read_to_string(path)
    .ok()
    .and_then(|json| serde_json::from_str(&json).ok())
    .unwrap_or_default()
}