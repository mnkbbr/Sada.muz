//! Discord Rich Presence через локальный IPC.

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

const DEFAULT_APP_ID: &str = "1581875117498306592";

static CLIENT: OnceLock<Mutex<Option<DiscordIpcClient>>> = OnceLock::new();

fn app_id() -> String {
    std::env::var("SADA_MUZ_DISCORD_APP_ID")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_APP_ID.to_string())
}

fn trim(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

pub fn update(
    title: &str,
    artist: &str,
    playing: bool,
    position: f64,
    _duration: f64,
) -> Result<(), String> {
    let state = CLIENT.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = state.lock() else {
        return Err("Discord: не удалось захватить клиент".to_string());
    };

    if guard.is_none() {
        let mut client = DiscordIpcClient::new(app_id());
        client
            .connect()
            .map_err(|e| format!("Discord не запущен: {}", e))?;
        *guard = Some(client);
    }

    let client = guard.as_mut().ok_or("Discord: клиент не создан")?;

    if title.trim().is_empty() {
        client
            .clear_activity()
            .map_err(|e| format!("Discord: не удалось очистить статус: {}", e))?;
        return Ok(());
    }

    let details = trim(title, 120);
    let artist = trim(artist, 120);

    let activity = if playing {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let start = now_ms - (position.max(0.0) * 1000.0) as i64;

        Activity::new()
            .details(details)
            .state(artist)
            .timestamps(Timestamps::new().start(start))
    } else {
        Activity::new().details(details).state(artist)
    };

    if client.set_activity(activity).is_err() {
        *guard = None;
        return Err("Discord: соединение потеряно".to_string());
    }

    Ok(())
}
