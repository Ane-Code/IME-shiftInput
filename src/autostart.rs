//! HKCU\...\Run autostart registration plus a marker that remembers when the
//! user explicitly turned it off (so the app does not re-add it on next launch).
use crate::win32::*;

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_NAME: &str = "ime-shift";
const MARKER_SUBKEY: &str = "Software\\ime-shift";
const MARKER_VALUE: &str = "AutoStartDisabled";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn exe_command() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\"", exe.display())
}

pub fn current_value() -> Option<String> {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_SUBKEY).as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return None;
        }
        let name = wide(APP_NAME);
        let mut ty = 0u32;
        let mut len = 0u32;
        let rc = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            std::ptr::null_mut(),
            &mut len,
        );
        if rc != 0 || len == 0 {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u16; (len / 2) as usize + 1];
        let mut size = len;
        let rc = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(key);
        if rc != 0 {
            return None;
        }
        let text = String::from_utf16_lossy(&buf[..(size / 2) as usize]);
        Some(text.trim_end_matches('\0').to_string())
    }
}

pub fn is_enabled() -> bool {
    current_value().is_some()
}

fn read_marker() -> bool {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(MARKER_SUBKEY).as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        let mut ty = 0u32;
        let mut val = 0u32;
        let mut len = std::mem::size_of::<u32>() as u32;
        let rc = RegQueryValueExW(
            key,
            wide(MARKER_VALUE).as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            &mut val as *mut u32 as *mut u8,
            &mut len,
        );
        RegCloseKey(key);
        rc == 0 && val != 0
    }
}

fn write_marker(on: bool) {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let rc = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(MARKER_SUBKEY).as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_SET_VALUE,
            std::ptr::null_mut(),
            &mut key,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return;
        }
        let val: u32 = if on { 1 } else { 0 };
        RegSetValueExW(
            key,
            wide(MARKER_VALUE).as_ptr(),
            0,
            REG_DWORD,
            &val as *const u32 as *const u8,
            std::mem::size_of::<u32>() as u32,
        );
        RegCloseKey(key);
    }
}

pub fn user_disabled() -> bool {
    read_marker()
}

pub fn enable() {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_SUBKEY).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return;
        }
        let cmd = wide(&exe_command());
        RegSetValueExW(
            key,
            wide(APP_NAME).as_ptr(),
            0,
            REG_SZ,
            cmd.as_ptr() as *const u8,
            (cmd.len() * 2) as u32,
        );
        RegCloseKey(key);
    }
    write_marker(false);
}

pub fn disable() {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_SUBKEY).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) == 0
        {
            RegDeleteValueW(key, wide(APP_NAME).as_ptr());
            RegCloseKey(key);
        }
    }
    write_marker(true);
}

/// On startup: make sure the Run entry points at this exe, unless the user
/// explicitly disabled autostart from the tray menu.
pub fn ensure_default() {
    if user_disabled() {
        return;
    }
    let want = exe_command();
    if current_value().as_deref() != Some(want.as_str()) {
        enable();
    }
}
