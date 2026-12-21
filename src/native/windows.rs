use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, DestroyIcon, GetSystemMetrics, HICON, ICON_BIG, ICON_SMALL, IsIconic,
    IsWindowVisible, IsZoomed, PostMessageW, SM_CXICON, SM_CXSMICON, SW_HIDE, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, SW_SHOW, SendMessageW, SetForegroundWindow, SetWindowDisplayAffinity,
    ShowWindow, ShowWindowAsync, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_CLOSE, WM_SETICON,
};

static OWNED: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];

/// Set when another launch of the app asked this copy to come forward.
static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

use super::rgba;
use crate::settings::AppIcon;

pub fn application() -> gpui::Application {
    gpui_platform::application()
}

pub fn init(_cx: &mut gpui::App) {}

/// How messages to the user name the operating system.
pub const OS_NAME: &str = "Windows";

pub fn hwnd(window: &gpui::Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

fn handle(hwnd: isize) -> HWND {
    HWND(hwnd as *mut _)
}

pub fn close(hwnd: isize) {
    unsafe {
        let _ = PostMessageW(Some(handle(hwnd)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn minimize(hwnd: isize) {
    unsafe {
        let _ = ShowWindowAsync(handle(hwnd), SW_MINIMIZE);
    }
}

pub fn toggle_maximize(hwnd: isize) {
    unsafe {
        let zoomed = IsZoomed(handle(hwnd)).as_bool();
        let _ = ShowWindowAsync(handle(hwnd), if zoomed { SW_RESTORE } else { SW_MAXIMIZE });
    }
}

/// Keeps a window above all others (or lets it sink back to normal) without activating it.
pub fn set_topmost(hwnd: isize, on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    unsafe {
        let _ = SetWindowPos(
            handle(hwnd),
            Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Cuts the window to the given rectangles (left, top, right, bottom, in the window's own pixels).
/// Everything outside them is not part of the window: see-through, and clicks go to what is
/// behind. An empty list gives the window its whole rectangle back.
pub fn set_window_shape(hwnd: isize, rects: &[(i32, i32, i32, i32)]) {
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
    };
    unsafe {
        if rects.is_empty() {
            let _ = SetWindowRgn(handle(hwnd), None, true);
            return;
        }
        let whole = CreateRectRgn(0, 0, 0, 0);
        for &(left, top, right, bottom) in rects {
            let piece = CreateRectRgn(left, top, right, bottom);
            let _ = CombineRgn(Some(whole), Some(whole), Some(piece), RGN_OR);
            let _ = DeleteObject(piece.into());
        }
        // The window owns the region once it is set; only a refused one is ours to free.
        if SetWindowRgn(handle(hwnd), Some(whole), true) == 0 {
            let _ = DeleteObject(whole.into());
        }
    }
}

pub fn visible(hwnd: isize) -> bool {
    unsafe { IsWindowVisible(handle(hwnd)).as_bool() && !IsIconic(handle(hwnd)).as_bool() }
}

pub fn hide(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(handle(hwnd), SW_HIDE);
    }
}

pub fn show(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(handle(hwnd), SW_SHOW);
        let _ = ShowWindow(handle(hwnd), SW_RESTORE);
        let _ = SetForegroundWindow(handle(hwnd));
    }
}

pub fn protect(hwnd: isize, on: bool) -> bool {
    unsafe {
        SetWindowDisplayAffinity(
            handle(hwnd),
            if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE },
        )
        .is_ok()
    }
}

pub fn warn(en: &str, ru: &str) {
    let text = windows::core::HSTRING::from(crate::i18n::pick(en, ru));
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW};
        let _ = MessageBoxW(None, &text, windows::core::w!("Asaph"), MB_ICONWARNING);
    }
}

/// Sets the window's icon and points pinned and other shortcuts at the same picture.
pub fn set_icon(hwnd: isize, icon: AppIcon) {
    super::shortcuts::sync(icon);
    let metric = |index| unsafe { GetSystemMetrics(index) }.clamp(16, 256) as u32;
    let sizes = [
        (0, ICON_SMALL, metric(SM_CXSMICON)),
        (1, ICON_BIG, metric(SM_CXICON)),
    ];
    for (slot, kind, size) in sizes {
        let Some((pixels, width, height)) = rgba(icon, size) else {
            continue;
        };
        let bgra: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect();
        let mask = vec![0u8; (width.div_ceil(16) * 2 * height) as usize];
        unsafe {
            if let Ok(icon) = CreateIcon(
                None,
                width as i32,
                height as i32,
                1,
                32,
                mask.as_ptr(),
                bgra.as_ptr(),
            ) {
                SendMessageW(
                    handle(hwnd),
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
                let old = OWNED[slot].swap(icon.0 as isize, Ordering::SeqCst);
                if old != 0 {
                    let _ = DestroyIcon(HICON(old as *mut _));
                }
            }
        }
    }
}

/// Lets only one copy of the app run per user session. Returns false when a copy is already
/// running: that copy is asked to show its window (it may be hidden in the tray, where the
/// taskbar does not show it) and the caller should exit instead of opening a second one.
pub fn claim_instance() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    use windows::core::w;
    let wake = unsafe {
        // The mutex lives as long as the process; Windows frees it when the process ends.
        if CreateMutexW(None, false, w!("Local\\Asaph.Instance")).is_err() {
            return true;
        }
        let running = GetLastError() == ERROR_ALREADY_EXISTS;
        // Creating an event that already exists opens the running copy's one.
        let Ok(wake) = CreateEventW(None, false, false, w!("Local\\Asaph.Show")) else {
            return true;
        };
        if running {
            // This launch was just started by the user, so it may hand the right to come to the
            // front to the copy that is already running.
            let _ = AllowSetForegroundWindow(u32::MAX);
            let _ = SetEvent(wake);
            return false;
        }
        wake.0 as isize
    };
    let _ = std::thread::Builder::new()
        .name("instance-wake".into())
        .spawn(move || {
            let wake = HANDLE(wake as *mut _);
            while unsafe { WaitForSingleObject(wake, INFINITE) } == WAIT_OBJECT_0 {
                SHOW_REQUESTED.store(true, Ordering::SeqCst);
            }
        });
    true
}

/// True once after another launch of the app asked this copy to show its window.
pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::SeqCst)
}

/// Armed when the app starts quitting: if the normal exit stalls, the process is ended anyway so
/// no copy stays behind in the background.
pub fn exit_watchdog() {
    use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    let _ = std::thread::Builder::new()
        .name("exit-watchdog".into())
        .spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(3));
            unsafe {
                let _ = TerminateProcess(GetCurrentProcess(), 0);
            }
        });
}
