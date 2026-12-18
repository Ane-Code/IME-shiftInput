#![windows_subsystem = "windows"]

mod autostart;
mod config;
mod events;
mod ime;
mod keyboard;
mod log;
mod tray;
mod win32;

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use win32::*;

/// 0 = Chinese (0804), 1 = English (0409)
pub static MODE: AtomicI32 = AtomicI32::new(0);
pub static LAST_SHIFT: AtomicU32 = AtomicU32::new(0);
/// Tray menu can pause the lock without killing the process.
pub static ENABLED: AtomicBool = AtomicBool::new(true);

/// Called by keyboard.rs on a lone Shift tap (press + release, no other key).
pub fn on_tap(src: &str, ms: u32) {
    if !ENABLED.load(Ordering::SeqCst) {
        return;
    }
    let now = unsafe { GetTickCount() };
    // The hook and the polling fallback both see the same key press; the second
    // one to arrive must not toggle the mode back.
    if now.wrapping_sub(LAST_SHIFT.load(Ordering::SeqCst))
        < config::DEBOUNCE_MS.load(Ordering::SeqCst)
    {
        return;
    }
    LAST_SHIFT.store(now, Ordering::SeqCst);
    let mode = 1 - MODE.load(Ordering::SeqCst);
    MODE.store(mode, Ordering::SeqCst);
    log::line(&format!("{} TAP {}ms -> mode={}", src, ms, mode));
    ime::apply_layout(mode);
    if mode == 0 {
        ime::ensure_chinese_ime();
    }
    tray::refresh();
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let m = MODE.load(Ordering::SeqCst);
        ime::apply_layout(m);
        if m == 0 {
            ime::ensure_chinese_ime();
        }
    });
}

/// Re-assert the currently locked mode (used after resuming from pause).
pub fn force_current() {
    let mode = MODE.load(Ordering::SeqCst);
    ime::apply_layout(mode);
    if mode == 0 {
        ime::ensure_chinese_ime();
    }
}

fn spawn_drift_poll() {
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(
            config::POLL_MS.load(Ordering::Relaxed) as u64,
        ));
        if !ENABLED.load(Ordering::SeqCst) {
            continue;
        }
        if config::SKIP_FULLSCREEN.load(Ordering::Relaxed) && ime::foreground_is_fullscreen() {
            continue;
        }
        let now = unsafe { GetTickCount() };
        if now.wrapping_sub(LAST_SHIFT.load(Ordering::SeqCst)) <= 300 {
            continue;
        }
        let mode = MODE.load(Ordering::SeqCst);
        if let Some(cur) = ime::current_mode() {
            if cur != mode {
                log::line(&format!("drift cur={} -> reapply {}", cur, mode));
                ime::apply_layout(mode);
            }
        }
        // 即便布局没变，应用也可能把微软拼音切到英文子模式
        if mode == 0 {
            ime::ensure_chinese_ime();
        }
    });
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Return the process integrity RID (0x1000 low, 0x2000 medium, 0x3000 high).
fn integrity_rid() -> Option<u32> {
    unsafe {
        let mut tok: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), 0x0008, &mut tok) == 0 {
            return None;
        }
        let mut buf = [0_u8; 256];
        let mut len = 0_u32;
        let ok = GetTokenInformation(
            tok,
            25, // TokenIntegrityLevel
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            buf.len() as u32,
            &mut len,
        );
        let rid = if ok != 0 {
            let sid = *(buf.as_ptr() as *const *mut core::ffi::c_void);
            let count = *GetSidSubAuthorityCount(sid) as u32;
            if count == 0 {
                None
            } else {
                Some(*GetSidSubAuthority(sid, count - 1))
            }
        } else {
            None
        };
        CloseHandle(tok);
        rid
    }
}

fn main() {
    log::init();
    config::load();
    log::line("=== start ===");
    log::line(&format!(
        "config: mode={} tap_max_ms={} debounce_ms={} poll_ms={} skip_fullscreen={} log={} ({})",
        if config::DEFAULT_MODE.load(Ordering::SeqCst) == 0 { "cn" } else { "eng" },
        config::TAP_MAX_MS.load(Ordering::Relaxed),
        config::DEBOUNCE_MS.load(Ordering::Relaxed),
        config::POLL_MS.load(Ordering::Relaxed),
        config::SKIP_FULLSCREEN.load(Ordering::Relaxed),
        config::LOG_ON.load(Ordering::Relaxed),
        config::config_path().display()
    ));

    // one instance only
    let mutex_name = wide("Local\\ime-shift-single-instance");
    let mutex = unsafe { CreateMutexW(std::ptr::null_mut(), 0, mutex_name.as_ptr()) };
    if std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
        log::line("already running, exit");
        return;
    }

    let rid = integrity_rid().unwrap_or(0);
    log::line(&format!("integrity=0x{:X}", rid));
    if rid != 0 && rid < 0x2000 {
        // A low-integrity process never receives low-level keyboard hook events,
        // so warn the user instead of silently doing nothing.
        let text = wide("ime-shift 正在低完整性级别运行，键盘钩子收不到按键。\n请把 exe 复制到普通文件夹（例如 D:\\Tools\\ime-shift\\）后再运行。");
        let caption = wide("ime-shift");
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x30);
        }
    }

    let mut mode = config::DEFAULT_MODE.load(Ordering::SeqCst);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--version" | "-v" => {
                log::line(&format!("version {}", env!("CARGO_PKG_VERSION")));
                return;
            }
            "--mode=cn" => mode = 0,
            "--mode=eng" => mode = 1,
            _ => {}
        }
    }
    ime::init_layouts();
    MODE.store(mode, Ordering::SeqCst);
    log::line(&format!("initial mode={} (config/--mode)", MODE.load(Ordering::SeqCst)));

    autostart::ensure_default();
    tray::start();
    keyboard::start();
    events::start();
    spawn_drift_poll();
    force_current();

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let _ = mutex;
}
