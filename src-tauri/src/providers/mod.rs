pub mod audius;
pub mod yandex;
pub mod soundcloud;
pub mod youtube;

use std::path::PathBuf;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub fn hide_console(command: &mut std::process::Command) {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console(_command: &mut std::process::Command) {}

pub fn ytdlp_path() -> PathBuf {
    if let Ok(path) = std::env::var("SADAMUZ_YTDLP") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let sidecar = exe_dir.join("yt-dlp.exe");
            if sidecar.is_file() {
                return sidecar;
            }
        }
    }

    let dev_path = PathBuf::from(r"C:\bin\yt-dlp.exe");
    if dev_path.is_file() {
        return dev_path;
    }

    PathBuf::from("yt-dlp")
}

/// Путь к ffmpeg: сначала рядом с .exe (sidecar), потом env, потом C:\bin, потом PATH.
pub fn ffmpeg_path() -> PathBuf {
    if let Ok(path) = std::env::var("SADAMUZ_FFMPEG") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let sidecar = exe_dir.join("ffmpeg.exe");
            if sidecar.is_file() {
                return sidecar;
            }
        }
    }

    let dev_path = PathBuf::from(r"C:\bin\ffmpeg.exe");
    if dev_path.is_file() {
        return dev_path;
    }

    PathBuf::from("ffmpeg")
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