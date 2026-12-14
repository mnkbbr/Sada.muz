//! Глобальные медиа-клавиши Windows через низкоуровневый keyboard hook.
//!
//! `RegisterHotKey` (который использует global-hotkey) часто не срабатывает
//! для VK_MEDIA_*. `WH_KEYBOARD_LL` видит эти клавиши до маршрутизации в
//! System Media Transport Controls и работает без фокуса окна.

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::OnceLock;

    use crossbeam_channel::{unbounded, Sender};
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

    static MEDIA_TX: OnceLock<Sender<&'static str>> = OnceLock::new();
    static MEDIA_ACTIVE: AtomicBool = AtomicBool::new(false);

    pub fn set_active(active: bool) {
        MEDIA_ACTIVE.store(active, Ordering::Relaxed);
    }

    unsafe extern "system" fn keyboard_hook(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code == HC_ACTION as i32 {
            if !MEDIA_ACTIVE.load(Ordering::Relaxed) {
                return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
            }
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
                    if let Some(tx) = MEDIA_TX.get() {
                        let _ = tx.try_send(action);
                    }
                    return 1;
                }
            }
        }

        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn(app_handle: tauri::AppHandle) {
        let (tx, rx) = unbounded();
        let _ = MEDIA_TX.set(tx);

        std::thread::spawn(move || {
            while let Ok(action) = rx.recv() {
                let _ = app_handle.emit("media-key", action);
            }
        });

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
    pub fn set_active(_active: bool) {}
}

pub fn spawn(app_handle: tauri::AppHandle) {
    platform::spawn(app_handle);
}

pub fn set_active(active: bool) {
    platform::set_active(active);
}
