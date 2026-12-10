pub mod audius;
pub mod yandex;
pub mod soundcloud;
pub mod youtube;

use std::path::Path;

/// Путь к yt-dlp: переменная окружения, затем C:\bin\yt-dlp.exe, затем PATH.
pub fn ytdlp_path() -> String {
    if let Ok(path) = std::env::var("SADAMUZ_YTDLP") {
        if !path.trim().is_empty() {
            return path;
        }
    }

    let bundled = Path::new(r"C:\bin\yt-dlp.exe");
    if bundled.is_file() {
        return bundled.to_string_lossy().to_string();
    }

    "yt-dlp".to_string()
}

pub fn format_duration(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            (seconds % 3600) / 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

pub fn unique_suffix() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_short_and_long_durations() {
        assert_eq!(format_duration(5), "0:05");
        assert_eq!(format_duration(65), "1:05");
        assert_eq!(format_duration(3723), "1:02:03");
    }
}
