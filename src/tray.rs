//! Tray icon + context menu. The icon switches between the 中 and EN bitmaps
//! and its tooltip always shows the current locked state.
use crate::win32::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const ICON_CN_BYTES: &[u8] = include_bytes!("../assets/cn.ico");
const ICON_EN_BYTES: &[u8] = include_bytes!("../assets/en.ico");

const WM_TRAY: u32 = WM_APP + 1;
const WM_TAP: u32 = WM_APP + 2;

const ID_TOGGLE: usize = 1;
const ID_AUTOSTART: usize = 2;
const ID_PAUSE: usize = 3;
const ID_EXIT: usize = 4;
const ID_EDIT_CONFIG: usize = 5;
const ID_OPEN_LOG: usize = 6;
const ID_ABOUT: usize = 7;

static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
static ICON_CN: AtomicUsize = AtomicUsize::new(0);
static ICON_EN: AtomicUsize = AtomicUsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (dst, ch) in buf.iter_mut().zip(text.encode_utf16()) {
        *dst = ch;
    }
}

fn load_ico(bytes: &[u8]) -> HICON {
    if bytes.len() < 6 {
        return std::ptr::null_mut();
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut best_off = 0usize;
    let mut best_size = 0u32;
    let mut best_w = 0u32;
    for i in 0..count {
        let base = 6 + i * 16;
        if base + 16 > bytes.len() {
            break;
        }
        let w = if bytes[base] == 0 {
            256
        } else {
            bytes[base] as u32
        };
        let size = u32::from_le_bytes([
            bytes[base + 8],
            bytes[base + 9],
            bytes[base + 10],
            bytes[base + 11],
        ]);
        let off = u32::from_le_bytes([
            bytes[base + 12],
            bytes[base + 13],
            bytes[base + 14],
            bytes[base + 15],
        ]) as usize;
        if w >= best_w {
            best_w = w;
            best_off = off;
            best_size = size;
        }
    }
    if best_size == 0 || best_off + best_size as usize > bytes.len() {
        return std::ptr::null_mut();
    }
    unsafe {
        CreateIconFromResourceEx(
            bytes.as_ptr().add(best_off) as *mut u8,
            best_size,
            1,
            0x0003_0000,
            0,
            0,
            0,
        )
    }
}

/// Called from the low-level keyboard hook (must return fast).
/// Posts WM_TAP to the tray window; the real work happens there.
pub fn post_tap(ms: u32, src: usize) {
    let hwnd = TRAY_HWND.load(Ordering::SeqCst) as HWND;
    if hwnd.is_null() {
        crate::on_tap(if src == 0 { "hook" } else { "poll" }, ms);
        return;
    }
    unsafe {
        PostMessageW(hwnd, WM_TAP, ms as usize, src as LPARAM);
    }
}

fn open_in_notepad(path: &std::path::Path) {
    let _ = std::process::Command::new("notepad.exe")
        .arg(path.to_string_lossy().to_string())
        .spawn();
}

fn show_about() {
    let text = format!(
        "ime-shift {}\n\n轻按 Shift：中文 / ENG 切换\n托盘左键：切换；右键：菜单\n\n配置文件：{}\n日志：{}",
        env!("CARGO_PKG_VERSION"),
        crate::config::config_path().display(),
        crate::config::log_path().display()
    );
    let w = wide(&text);
    let cap = wide("关于 ime-shift");
    unsafe {
        MessageBoxW(std::ptr::null_mut(), w.as_ptr(), cap.as_ptr(), 0x40);
    }
}

fn add_tray_icon(hwnd: HWND) {
    let mode = crate::MODE.load(Ordering::SeqCst);
    let cn = ICON_CN.load(Ordering::SeqCst) as HICON;
    let en = ICON_EN.load(Ordering::SeqCst) as HICON;
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = if mode == 0 { cn } else { en };
    fill_tip(&mut data.szTip, "ime-shift");
    if unsafe { Shell_NotifyIconW(NIM_ADD, &mut data) } == 0 {
        crate::log::line("tray: Shell_NotifyIcon failed");
    }
    refresh();
}

pub fn refresh() {
    let hwnd = TRAY_HWND.load(Ordering::SeqCst) as HWND;
    if hwnd.is_null() {
        return;
    }
    let mode = crate::MODE.load(Ordering::SeqCst);
    let enabled = crate::ENABLED.load(Ordering::SeqCst);
    let icon = if mode == 0 {
        ICON_CN.load(Ordering::SeqCst)
    } else {
        ICON_EN.load(Ordering::SeqCst)
    } as HICON;

    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_TIP;
    data.hIcon = icon;
    let tip = if !enabled {
        "ime-shift：已暂停".to_string()
    } else if mode == 0 {
        "ime-shift：中文（按 Shift 切换到 ENG）".to_string()
    } else {
        "ime-shift：ENG（按 Shift 切换到中文）".to_string()
    };
    fill_tip(&mut data.szTip, &tip);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &mut data);
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let mode = crate::MODE.load(Ordering::SeqCst);
    let toggle_text = if mode == 0 {
        "切换到 ENG"
    } else {
        "切换到 中文"
    };
    let t1 = wide(toggle_text);
    AppendMenuW(menu, MF_STRING, ID_TOGGLE, t1.as_ptr());

    let t2 = wide("开机自启");
    let auto = crate::autostart::is_enabled();
    let flags2 = MF_STRING | if auto { MF_CHECKED } else { 0 };
    AppendMenuW(menu, flags2, ID_AUTOSTART, t2.as_ptr());

    let t3 = wide("暂停锁定");
    let paused = !crate::ENABLED.load(Ordering::SeqCst);
    let flags3 = MF_STRING | if paused { MF_CHECKED } else { 0 };
    AppendMenuW(menu, flags3, ID_PAUSE, t3.as_ptr());

    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    let t5 = wide("编辑配置…");
    AppendMenuW(menu, MF_STRING, ID_EDIT_CONFIG, t5.as_ptr());
    let t6 = wide("打开日志");
    AppendMenuW(menu, MF_STRING, ID_OPEN_LOG, t6.as_ptr());
    let t7 = wide("关于");
    AppendMenuW(menu, MF_STRING, ID_ABOUT, t7.as_ptr());

    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    let t4 = wide("退出");
    AppendMenuW(menu, MF_STRING, ID_EXIT, t4.as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    match cmd as usize {
        ID_TOGGLE => crate::on_tap("menu", 0),
        ID_AUTOSTART => {
            if crate::autostart::is_enabled() {
                crate::autostart::disable();
            } else {
                crate::autostart::enable();
            }
            refresh();
        }
        ID_PAUSE => {
            let was = crate::ENABLED.load(Ordering::SeqCst);
            crate::ENABLED.store(!was, Ordering::SeqCst);
            if !was {
                crate::force_current();
            }
            refresh();
        }
        ID_EXIT => PostQuitMessage(0),
        ID_EDIT_CONFIG => open_in_notepad(crate::config::config_path()),
        ID_OPEN_LOG => open_in_notepad(crate::config::log_path()),
        ID_ABOUT => show_about(),
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        let event = (lparam as usize & 0xFFFF) as u32;
        if event == WM_LBUTTONUP {
            crate::on_tap("tray", 0);
        } else if event == WM_RBUTTONUP {
            show_menu(hwnd);
        }
        return 0;
    }
    if msg == WM_TAP {
        let src = if (lparam as usize) == 0 { "hook" } else { "poll" };
        crate::on_tap(src, wparam as u32);
        return 0;
    }
    let tc = TASKBAR_CREATED.load(Ordering::SeqCst);
    if tc != 0 && msg == tc {
        crate::log::line("explorer restarted -> re-add tray icon");
        add_tray_icon(hwnd);
        return 0;
    }
    if msg == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    }
    if msg == WM_DESTROY {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &mut data);
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn start() {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide("ImeShiftTrayWindow");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            crate::log::line("tray: create window failed");
            return;
        }
        TRAY_HWND.store(hwnd as usize, Ordering::SeqCst);

        let cn = load_ico(ICON_CN_BYTES);
        let en = load_ico(ICON_EN_BYTES);
        ICON_CN.store(cn as usize, Ordering::SeqCst);
        ICON_EN.store(en as usize, Ordering::SeqCst);

        TASKBAR_CREATED.store(
            RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            Ordering::SeqCst,
        );
        add_tray_icon(hwnd);
    }
}
