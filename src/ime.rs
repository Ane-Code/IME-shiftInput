//! Input-layout switching, same approach as Rpeng666/IME-Controller:
//! ActivateKeyboardLayout + WM_INPUTLANGCHANGEREQUEST to the foreground window.
use crate::win32::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static HKL_CN: AtomicUsize = AtomicUsize::new(0);
static HKL_EN: AtomicUsize = AtomicUsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn init_layouts() {
    let cn = unsafe { LoadKeyboardLayoutW(wide(crate::config::layout_cn()).as_ptr(), KLF_ACTIVATE) };
    let en = unsafe { LoadKeyboardLayoutW(wide(crate::config::layout_en()).as_ptr(), KLF_ACTIVATE) };
    HKL_CN.store(cn as usize, Ordering::SeqCst);
    HKL_EN.store(en as usize, Ordering::SeqCst);
    crate::log::line(&format!(
        "layouts cn=0x{:X} en=0x{:X}",
        cn as usize, en as usize
    ));
}

/// True when the foreground window is the desktop / taskbar / shell surface.
/// Shift must never switch the layout there.
pub fn foreground_is_shell() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut buf = [0_u16; 128];
        let n = GetClassNameW(fg, buf.as_mut_ptr(), 128);
        if n <= 0 {
            return false;
        }
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame"
                | "TaskSwitcherWnd"
                | "ForegroundStaging"
        )
    }
}

/// True when the foreground window covers the whole primary screen.
/// Used to leave fullscreen videos/games alone.
pub fn foreground_is_fullscreen() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        let w = GetSystemMetrics(0);
        let h = GetSystemMetrics(1);
        r.left <= 0 && r.top <= 0 && (r.right - r.left) >= w && (r.bottom - r.top) >= h
    }
}

pub fn apply_layout(mode: i32) {
    let target = if mode == 0 {
        HKL_CN.load(Ordering::SeqCst)
    } else {
        HKL_EN.load(Ordering::SeqCst)
    };
    if target == 0 {
        return;
    }
    // 已经处于目标布局时不再发消息：反复给前台窗口发
    // WM_INPUTLANGCHANGEREQUEST 会让新版 WinUI 记事本崩溃。
    if current_mode() == Some(mode) {
        return;
    }
    unsafe {
        ActivateKeyboardLayout(
            target as HKL,
            KLF_ACTIVATE | KLF_SETFORPROCESS | KLF_REORDER,
        );
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return;
        }
        if foreground_is_shell() {
            // 桌面/任务栏：只给前台窗口发消息不会生效，必须广播
            PostMessageW(HWND_BROADCAST, WM_INPUTLANGCHANGEREQUEST, 0, target as LPARAM);
        } else {
            PostMessageW(fg, WM_INPUTLANGCHANGEREQUEST, 0, target as LPARAM);
        }
    }
    crate::log::line(&format!("apply mode={} target=0x{:X}", mode, target));
}

fn ime_ctl(ime: HWND, cmd: usize, val: usize) -> isize {
    let mut r: usize = 0;
    unsafe {
        SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            cmd as WPARAM,
            val as LPARAM,
            SMTO_ABORTIFHUNG,
            300,
            &mut r,
        );
    }
    r as isize
}

/// Keep Microsoft Pinyin in its Chinese (native) sub-mode.
///
/// Microsoft Pinyin keeps the IME "open" and flips IME_CMODE_NATIVE when the
/// user (or an application) switches to English, so the conversion mode, not
/// the open status, is what must be forced.
pub fn ensure_chinese_ime() {
    if foreground_is_shell() {
        return;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return;
        }
        let ime = ImmGetDefaultIMEWnd(fg);
        if ime.is_null() {
            return;
        }
        let open = ime_ctl(ime, IMC_GETOPENSTATUS, 0);
        if open == 0 {
            // IME is closed in this window (e.g. WinUI Notepad): do not force
            // it open, that makes those apps throw a C++ exception.
            return;
        }
        let mode = ime_ctl(ime, IMC_GETCONVERSIONMODE, 0) as u32;
        if mode & IME_CMODE_NATIVE == 0 {
            ime_ctl(ime, IMC_SETCONVERSIONMODE, (mode | IME_CMODE_NATIVE) as usize);
            crate::log::line(&format!("ime: forced native (was 0x{:X})", mode));
        }
    }
}

/// Returns Some(0) for Chinese (0804), Some(1) for English (0409).
pub fn current_mode() -> Option<i32> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return None;
        }
        let tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        if tid == 0 {
            return None;
        }
        let hkl = GetKeyboardLayout(tid);
        let lang = (hkl as usize & 0xFFFF) as u16;
        match lang {
            0x0804 => Some(0),
            0x0409 => Some(1),
            _ => None,
        }
    }
}
