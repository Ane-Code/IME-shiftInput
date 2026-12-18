//! Keyboard detection: WH_KEYBOARD_LL hook plus a GetAsyncKeyState polling
//! fallback, so a lone Shift tap is caught even if the hook misses it.
use crate::win32::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

static SHIFT_DOWN: AtomicBool = AtomicBool::new(false);
static SHIFT_DOWN_AT: AtomicU32 = AtomicU32::new(0);
static KEYS_DURING: AtomicI32 = AtomicI32::new(0);
static HOOK_SEEN: AtomicU32 = AtomicU32::new(0);

fn is_shift(vk: u32) -> bool {
    vk == VK_SHIFT as u32 || vk == VK_LSHIFT || vk == VK_RSHIFT
}

unsafe extern "system" fn keyboard_proc(n_code: i32, w_param: usize, l_param: LPARAM) -> LRESULT {
    if n_code == HC_ACTION && l_param != 0 {
        let k = &*(l_param as *const KBDLLHOOKSTRUCT);
        let down = w_param == WM_KEYDOWN || w_param == WM_SYSKEYDOWN;
        if is_shift(k.vkCode) {
            HOOK_SEEN.store(GetTickCount(), Ordering::SeqCst);
            if down {
                if !SHIFT_DOWN.load(Ordering::SeqCst) {
                    SHIFT_DOWN.store(true, Ordering::SeqCst);
                    SHIFT_DOWN_AT.store(GetTickCount(), Ordering::SeqCst);
                    KEYS_DURING.store(0, Ordering::SeqCst);
                }
            } else if SHIFT_DOWN.swap(false, Ordering::SeqCst) {
                let ms = GetTickCount().wrapping_sub(SHIFT_DOWN_AT.load(Ordering::SeqCst));
                let keys = KEYS_DURING.load(Ordering::SeqCst);
                if keys == 0 && ms <= crate::config::TAP_MAX_MS.load(Ordering::Relaxed) {
                    crate::tray::post_tap(ms, 0);
                } else {
                    crate::log::line(&format!("hook shift combo keys={} ms={}", keys, ms));
                }
            }
        } else if down && SHIFT_DOWN.load(Ordering::SeqCst) {
            KEYS_DURING.fetch_add(1, Ordering::SeqCst);
        }
    }
    CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
}

pub fn start() {
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0) };
    crate::log::line(&format!("hook=0x{:X}", hook as usize));
    std::thread::spawn(poll_thread);
}

fn poll_thread() {
    let mut down = false;
    let mut other = 0_i32;
    let mut down_at = 0_u32;
    loop {
        let now = (unsafe { GetAsyncKeyState(VK_SHIFT) } as u16 & 0x8000) != 0;
        if now && !down {
            down = true;
            down_at = unsafe { GetTickCount() };
            other = 0;
        } else if now && down {
            let mut ks = [0_u8; 256];
            if unsafe { GetKeyboardState(ks.as_mut_ptr()) } != 0 {
                for (vk, state) in ks.iter().enumerate() {
                    if vk < 8 || is_shift(vk as u32) {
                        continue;
                    }
                    if *state & 0x80 != 0 {
                        other += 1;
                        break;
                    }
                }
            }
        } else if !now && down {
            down = false;
            let ms = unsafe { GetTickCount() }.wrapping_sub(down_at);
            // If the hook saw this press, it already handled it (tap or combo).
            let hook_seen = unsafe { GetTickCount() }.wrapping_sub(HOOK_SEEN.load(Ordering::SeqCst)) < 300;
            if other == 0
                && ms <= crate::config::TAP_MAX_MS.load(Ordering::Relaxed)
                && !hook_seen
            {
                crate::tray::post_tap(ms, 1);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}
