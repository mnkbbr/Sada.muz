//! Discord Rich Presence через локальный IPC.

use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

const DEFAULT_APP_ID: &str = "1581875117498306592";

static CLIENT: OnceLock<Mutex<Option<DiscordIpcClient>>> = OnceLock::new();
static LAST_CONNECT_ATTEMPT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

fn connect_with_timeout(app_id: String) -> Result<DiscordIpcClient, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut client = DiscordIpcClient::new(app_id);
        let result = client.connect();
        let _ = tx.send((client, result));
    });

    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok((client, Ok(()))) => Ok(client),
        Ok((_, Err(error))) => Err(format!("Discord не запущен: {}", error)),
        Err(_) => Err("Discord IPC не ответил за 2 секунды".to_string()),
    }
}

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
        let now = Instant::now();
        let attempt_slot = LAST_CONNECT_ATTEMPT.get_or_init(|| Mutex::new(None));
        if let Ok(mut last) = attempt_slot.lock() {
            if let Some(last_time) = *last {
                if now.duration_since(last_time) < Duration::from_secs(30) {
                    return Err("Discord: повторная попытка подключения слишком скоро".to_string());
                }
            }
            *last = Some(now);
        }
        *guard = Some(connect_with_timeout(app_id())?);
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
