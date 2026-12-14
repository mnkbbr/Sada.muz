//! Глобальные медиа-клавиши Windows через низкоуровневый keyboard hook.
//!
//! `RegisterHotKey` (который использует global-hotkey) часто не срабатывает
//! для VK_MEDIA_*. `WH_KEYBOARD_LL` видит эти клавиши до маршрутизации в
//! System Media Transport Controls и работает без фокуса окна.

#[cfg(windows)]
mod platform {
    use std::sync::{Mutex, OnceLock};

    use tauri::Emitter;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, HC_ACTION, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
        WM_SYSKEYDOWN,
    };

    static APP_HANDLE: OnceLock<Mutex<Option<tauri::AppHandle>>> = OnceLock::new();

    unsafe extern "system" fn keyboard_hook(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code == HC_ACTION as i32 {
            let message = wparam as u32;
            if message == WM_KEYDOWN as u32 || message == WM_SYSKEYDOWN as u32 {
                let keyboard = &*(lparam as *const KBDLLHOOKSTRUCT);
                let action = match keyboard.vkCode as u16 {
                    value if value == VK_MEDIA_PLAY_PAUSE => Some("play_pause"),
                    value if value == VK_MEDIA_NEXT_TRACK => Some("next"),
                    value if value == VK_MEDIA_PREV_TRACK => Some("prev"),
                    _ => None,
                };

                if let Some(action) = action {
                    if let Some(handle) = APP_HANDLE
                        .get()
                        .and_then(|slot| slot.lock().ok())
                        .and_then(|guard| guard.clone())
                    {
                        let _ = handle.emit("media-key", action);
                    }
                    return 1;
                }
            }
        }

        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn(app_handle: tauri::AppHandle) {
        let _ = APP_HANDLE.set(Mutex::new(Some(app_handle)));

        std::thread::spawn(|| unsafe {
            let mut hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard_hook),
                GetModuleHandleW(std::ptr::null()),
                0,
            );

            // На разных сборках Windows low-level hook принимает либо HMODULE,
            // либо NULL — пробуем второй вариант, если первый не сработал.
            if hook.is_null() {
                hook = SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(keyboard_hook),
                    std::ptr::null_mut(),
                    0,
                );
            }

            if hook.is_null() {
                eprintln!("Rust: не удалось установить хук медиа-клавиш");
                return;
            }

            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }

            UnhookWindowsHookEx(hook);
        });
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn spawn(_app_handle: tauri::AppHandle) {}
}

pub fn spawn(app_handle: tauri::AppHandle) {
    platform::spawn(app_handle);
}
