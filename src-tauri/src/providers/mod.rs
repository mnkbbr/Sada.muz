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

/// Проверяет, что конкретный путь/команда ffmpeg реально запускается.
fn ffmpeg_probe(path: &std::path::Path) -> bool {
    let mut command = std::process::Command::new(path);
    command.arg("-version");
    hide_console(&mut command);
    command
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Путь к рабочему ffmpeg: env → рядом с .exe → C:\bin → PATH.
///
/// Важно: неправильный/битый файл рядом с .exe больше не выбирается только
/// потому, что он существует — каждый кандидат проверяется запуском.
pub fn ffmpeg_path() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(path) = std::env::var("SADAMUZ_FFMPEG") {
        if !path.trim().is_empty() {
            candidates.push(PathBuf::from(path));
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("ffmpeg.exe"));
        }
    }

    candidates.push(PathBuf::from(r"C:\bin\ffmpeg.exe"));

    for candidate in &candidates {
        if candidate.is_file() && ffmpeg_probe(candidate) {
            return candidate.clone();
        }
    }

    if ffmpeg_probe(std::path::Path::new("ffmpeg")) {
        return PathBuf::from("ffmpeg");
    }

    // Ничего не работает — возвращаем первого существующего кандидата,
    // чтобы сообщение об ошибке показало, что именно проверялось.
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Проверяет, что ffmpeg реально запускается, и возвращает путь.
pub fn ffmpeg_status() -> (PathBuf, bool) {
    let path = ffmpeg_path();
    let ok = ffmpeg_probe(&path);
    (path, ok)
}

/// Добавляет yt-dlp точный путь к ffmpeg и его каталог в PATH дочернего процесса.
pub fn configure_ffmpeg(command: &mut std::process::Command) {
    let (path, ok) = ffmpeg_status();
    if !ok {
        return;
    }

    if path.is_file() {
        command.arg("--ffmpeg-location").arg(&path);
    }

    let mut directories: Vec<PathBuf> = Vec::new();
    if path.is_file() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                directories.push(parent.to_path_buf());
            }
        }
    }

    #[cfg(windows)]
    {
        let fallback = PathBuf::from(r"C:\bin");
        if fallback.is_dir() {
            directories.push(fallback);
        }
    }

    if directories.is_empty() {
        return;
    }

    let existing = std::env::var_os("PATH").unwrap_or_default();
    if let Ok(joined) = std::env::join_paths(
        directories
            .into_iter()
            .chain(std::env::split_paths(&existing)),
    ) {
        command.env("PATH", joined);
    }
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