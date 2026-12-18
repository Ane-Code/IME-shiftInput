use crate::win32::*;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::sync::OnceLock;

static LOG_PATH: OnceLock<std::path::PathBuf> = OnceLock::new();

pub fn init() {
    let _ = LOG_PATH.set(crate::config::log_path().clone());
    // Keep the log from growing forever: rotate once at startup when > 2 MiB.
    if let Some(path) = LOG_PATH.get() {
        if let Ok(md) = std::fs::metadata(path) {
            if md.len() > 2 * 1024 * 1024 {
                let old = path.with_extension("log.old");
                let _ = std::fs::rename(path, old);
            }
        }
    }
}

pub fn line(s: &str) {
    if !crate::config::LOG_ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(path) = LOG_PATH.get() else { return };
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    let text = format!(
        "[{:02}:{:02}:{:02}.{:03}] {}\r\n",
        st.wHour, st.wMinute, st.wSecond, st.wMilliseconds, s
    );
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(text.as_bytes());
    }
}
