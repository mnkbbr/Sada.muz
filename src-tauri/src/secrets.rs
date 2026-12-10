//! Шифрование секретов в settings.json.
//!
//! На Windows используется DPAPI (`CryptProtectData`), привязанный к учётной
//! записи пользователя: скопированный файл настроек на другой машине токены
//! не раскроет. На других ОС значения сохраняются как есть.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

const PREFIX: &str = "dpapi:";

pub fn protect(value: &str) -> String {
    if value.is_empty() || value.starts_with(PREFIX) {
        return value.to_string();
    }

    match protect_bytes(value.as_bytes()) {
        Some(bytes) => format!("{}{}", PREFIX, BASE64.encode(bytes)),
        None => value.to_string(),
    }
}

pub fn unprotect(value: &str) -> String {
    let Some(encoded) = value.strip_prefix(PREFIX) else {
        return value.to_string();
    };

    let Ok(bytes) = BASE64.decode(encoded) else {
        return String::new();
    };

    match unprotect_bytes(&bytes) {
        Some(plain) => String::from_utf8_lossy(&plain).to_string(),
        None => String::new(),
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        size: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const DataBlob,
            description: *const u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            data_in: *const DataBlob,
            description: *mut *mut u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    fn run(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        let input = DataBlob {
            size: data.len() as u32,
            data: data.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            size: 0,
            data: std::ptr::null_mut(),
        };

        let ok = unsafe {
            if encrypt {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            }
        };

        if ok == 0 || output.data.is_null() {
            return None;
        }

        let bytes = unsafe { std::slice::from_raw_parts(output.data, output.size as usize) }.to_vec();
        unsafe {
            LocalFree(output.data as *mut c_void);
        }
        Some(bytes)
    }

    pub fn protect_bytes(data: &[u8]) -> Option<Vec<u8>> {
        run(data, true)
    }

    pub fn unprotect_bytes(data: &[u8]) -> Option<Vec<u8>> {
        run(data, false)
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn protect_bytes(_data: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub fn unprotect_bytes(_data: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

fn protect_bytes(data: &[u8]) -> Option<Vec<u8>> {
    platform::protect_bytes(data)
}

fn unprotect_bytes(data: &[u8]) -> Option<Vec<u8>> {
    platform::unprotect_bytes(data)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip() {
        let encrypted = protect("secret-token");
        assert!(encrypted.starts_with(PREFIX));
        assert_ne!(encrypted, "secret-token");
        assert_eq!(unprotect(&encrypted), "secret-token");
    }

    #[test]
    fn plain_values_survive() {
        assert_eq!(unprotect("plain"), "plain");
        assert_eq!(protect(""), "");
    }
}
