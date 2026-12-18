//! Simple `key = value` config file (ime-shift.ini) stored next to the exe.
//! No external crates; unknown keys and `#` / `;` comments are ignored.
//! A default file is written on first run so the user can edit it.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::OnceLock;

static LAYOUT_CN: OnceLock<String> = OnceLock::new();
static LAYOUT_EN: OnceLock<String> = OnceLock::new();
static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// 1 = ENG, 0 = CN
pub static DEFAULT_MODE: AtomicI32 = AtomicI32::new(1);
pub static TAP_MAX_MS: AtomicU32 = AtomicU32::new(1500);
pub static DEBOUNCE_MS: AtomicU32 = AtomicU32::new(250);
pub static POLL_MS: AtomicU32 = AtomicU32::new(150);
pub static SKIP_FULLSCREEN: AtomicBool = AtomicBool::new(true);
pub static LOG_ON: AtomicBool = AtomicBool::new(true);

const DEFAULT_INI: &str = "\
# ime-shift config (key = value; # or ; starts a comment)
# default locked mode at every start: eng | cn
mode = eng
# hold Shift longer than this -> not treated as a tap (ms)
tap_max_ms = 1500
# ignore Shift taps that come closer than this (ms)
debounce_ms = 250
# layout-drift check interval (ms)
poll_ms = 150
# keyboard layout ids (KLID)
layout_cn = 00000804
layout_en = 00000409
# 1 = do not touch the layout while a fullscreen window is in front
skip_fullscreen = 1
# 1 = write ime-shift.log next to the exe
log = 1
";

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> &'static PathBuf {
    CONFIG_PATH.get_or_init(|| exe_dir().join("ime-shift.ini"))
}

pub fn log_path() -> &'static PathBuf {
    LOG_PATH.get_or_init(|| exe_dir().join("ime-shift.log"))
}

pub fn load() {
    let path = config_path().clone();
    if !path.exists() {
        let _ = std::fs::write(&path, DEFAULT_INI);
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();
        match key.as_str() {
            "mode" => DEFAULT_MODE.store(
                if val.eq_ignore_ascii_case("cn") { 0 } else { 1 },
                Ordering::SeqCst,
            ),
            "tap_max_ms" => {
                if let Ok(n) = val.parse::<u32>() {
                    if n >= 100 {
                        TAP_MAX_MS.store(n, Ordering::SeqCst);
                    }
                }
            }
            "debounce_ms" => {
                if let Ok(n) = val.parse::<u32>() {
                    DEBOUNCE_MS.store(n, Ordering::SeqCst);
                }
            }
            "poll_ms" => {
                if let Ok(n) = val.parse::<u32>() {
                    if n >= 50 {
                        POLL_MS.store(n, Ordering::SeqCst);
                    }
                }
            }
            "layout_cn" => {
                let _ = LAYOUT_CN.set(val.to_string());
            }
            "layout_en" => {
                let _ = LAYOUT_EN.set(val.to_string());
            }
            "skip_fullscreen" => {
                SKIP_FULLSCREEN.store(!(val == "0" || val.eq_ignore_ascii_case("false")), Ordering::SeqCst)
            }
            "log" => LOG_ON.store(
                !(val == "0" || val.eq_ignore_ascii_case("false")),
                Ordering::SeqCst,
            ),
            _ => {}
        }
    }
}

pub fn layout_cn() -> &'static str {
    LAYOUT_CN.get().map(String::as_str).unwrap_or("00000804")
}

pub fn layout_en() -> &'static str {
    LAYOUT_EN.get().map(String::as_str).unwrap_or("00000409")
}
