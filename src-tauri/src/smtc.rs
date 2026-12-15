//! Windows System Media Transport Controls (SMTC) — системный оверлей
//! «сейчас играет» и аппаратные медиа-клавиши.

use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
mod platform {
    use std::sync::{Mutex, OnceLock};

    use tauri::Emitter;
    use windows::core::{factory, HSTRING};
    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

    struct SendControls(SystemMediaTransportControls);
    unsafe impl Send for SendControls {}

    static CONTROLS: OnceLock<Mutex<Option<SendControls>>> = OnceLock::new();

    fn emit_button(app: &tauri::AppHandle, button: SystemMediaTransportControlsButton) {
        let action = if button == SystemMediaTransportControlsButton::Play {
            "play"
        } else if button == SystemMediaTransportControlsButton::Pause {
            "pause"
        } else if button == SystemMediaTransportControlsButton::Next {
            "next"
        } else if button == SystemMediaTransportControlsButton::Previous {
            "prev"
        } else if button == SystemMediaTransportControlsButton::Stop {
            "stop"
        } else {
            return;
        };

        let _ = app.emit("media-key", action);
    }

    pub fn init(window: &tauri::WebviewWindow, app: tauri::AppHandle) -> Result<(), String> {
        let hwnd = window.hwnd().map_err(|e| format!("Нет HWND: {}", e))?;

        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }

        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
                .map_err(|e| format!("SMTC interop: {}", e))?;

        let controls: SystemMediaTransportControls = unsafe {
            interop
                .GetForWindow(hwnd)
                .map_err(|e| format!("SMTC GetForWindow: {}", e))?
        };

        let handler = TypedEventHandler::new(
            move |_sender: windows::core::Ref<'_, SystemMediaTransportControls>,
                  args: windows::core::Ref<'_, SystemMediaTransportControlsButtonPressedEventArgs>| {
                if let Some(args) = args.as_ref() {
                    if let Ok(button) = args.Button() {
                        emit_button(&app, button);
                    }
                }
                Ok(())
            },
        );

        controls
            .ButtonPressed(&handler)
            .map_err(|e| format!("SMTC ButtonPressed: {}", e))?;

        controls.SetIsEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsPlayEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsPauseEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsNextEnabled(true).map_err(|e| e.to_string())?;
        controls
            .SetIsPreviousEnabled(true)
            .map_err(|e| e.to_string())?;
        controls.SetIsStopEnabled(true).map_err(|e| e.to_string())?;

        let slot = CONTROLS.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(SendControls(controls));
        }

        Ok(())
    }

    pub fn update(
        title: &str,
        artist: &str,
        playing: bool,
        position: f64,
        duration: f64,
    ) -> Result<(), String> {
        let Some(slot) = CONTROLS.get() else {
            return Ok(());
        };
        let Ok(guard) = slot.lock() else {
            return Ok(());
        };
        let Some(controls) = guard.as_ref() else {
            return Ok(());
        };
        let controls = &controls.0;

        let status = if !playing && title.is_empty() && artist.is_empty() {
            MediaPlaybackStatus::Stopped
        } else if playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        };
        controls
            .SetPlaybackStatus(status)
            .map_err(|e| e.to_string())?;

        if let Ok(updater) = controls.DisplayUpdater() {
            let _ = updater.SetType(MediaPlaybackType::Music);
            if let Ok(properties) = updater.MusicProperties() {
                let _ = properties.SetTitle(&HSTRING::from(title));
                let _ = properties.SetArtist(&HSTRING::from(artist));
            }
            let _ = updater.Update();
        }

        if let Ok(timeline) = SystemMediaTransportControlsTimelineProperties::new() {
            let to_ticks = |seconds: f64| TimeSpan {
                Duration: (seconds.max(0.0) * 10_000_000.0) as i64,
            };

            let _ = timeline.SetStartTime(to_ticks(0.0));
            let _ = timeline.SetEndTime(to_ticks(duration));
            let _ = timeline.SetPosition(to_ticks(position.min(duration.max(0.0))));
            let _ = controls.UpdateTimelineProperties(&timeline);
        }

        Ok(())
    }
}

static LAST_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

pub fn set_error(error: &str) {
    let slot = LAST_ERROR.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(error.to_string());
    }
}

pub fn last_error() -> Option<String> {
    LAST_ERROR
        .get()
        .and_then(|slot| slot.lock().ok())
        .and_then(|guard| guard.clone())
}

#[cfg(windows)]
pub use platform::{init, update};

#[cfg(not(windows))]
pub fn init(_window: &tauri::WebviewWindow, _app: tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn update(
    _title: &str,
    _artist: &str,
    _playing: bool,
    _position: f64,
    _duration: f64,
) -> Result<(), String> {
    Ok(())
}
