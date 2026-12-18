//! Foreground + focus event hooks: after switching applications (or moving
//! focus to another control) force the locked layout and, in Chinese mode,
//! force Microsoft Pinyin back to its Chinese sub-mode.
use crate::win32::*;
use crate::{ENABLED, LAST_SHIFT, MODE};
use std::sync::atomic::{AtomicU32, Ordering};

static LAST_APPLY: AtomicU32 = AtomicU32::new(0);

unsafe fn enforce_now() {
    let now = GetTickCount();
    if crate::config::SKIP_FULLSCREEN.load(Ordering::Relaxed)
        && crate::ime::foreground_is_fullscreen()
    {
        return;
    }
    if now.wrapping_sub(LAST_SHIFT.load(Ordering::SeqCst)) <= 250 {
        return;
    }
    // Throttle: focus events can fire many times per second.
    if now.wrapping_sub(LAST_APPLY.load(Ordering::SeqCst)) < 150 {
        return;
    }
    LAST_APPLY.store(now, Ordering::SeqCst);

    let mode = MODE.load(Ordering::SeqCst);
    crate::ime::apply_layout(mode);
    if mode == 0 {
        crate::ime::ensure_chinese_ime();
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if !ENABLED.load(Ordering::SeqCst) {
            return;
        }
        let m = MODE.load(Ordering::SeqCst);
        crate::ime::apply_layout(m);
        if m == 0 {
            crate::ime::ensure_chinese_ime();
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        if !ENABLED.load(Ordering::SeqCst) {
            return;
        }
        let m = MODE.load(Ordering::SeqCst);
        crate::ime::apply_layout(m);
        if m == 0 {
            crate::ime::ensure_chinese_ime();
        }
    });
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_thread: u32,
    _time: u32,
) {
    if ENABLED.load(Ordering::SeqCst) {
        enforce_now();
    }
}

pub fn start() {
    unsafe {
        let fg = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            std::ptr::null_mut(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let focus = SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            std::ptr::null_mut(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        crate::log::line(&format!("evt fg=0x{:X} focus=0x{:X}", fg as usize, focus as usize));
    }
}
