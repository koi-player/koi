//! Full screen for the player, made by hand on Windows.
//!
//! winit's own full screen (`ViewportCommand::Fullscreen`) makes the window
//! a borderless one exactly the monitor's size. Windows hands a window like
//! that to the display directly ("independent flip", a kind of exclusive
//! full screen), and the switch into that mode froze the app for about six
//! seconds inside mpv's and the glass's GL calls and then crashed it, during
//! playback (docs/13 L-0028).
//!
//! So on Windows the window is made full screen the classic way instead:
//! its frame taken off and its size set to the monitor's — **one pixel
//! taller**, which keeps it out of that mode (the window no longer matches
//! the monitor exactly). Its style and place are kept and put back on the
//! way out. Elsewhere winit's own full screen is used.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use eframe::egui;

/// The window's handle, as a number; 0 until [`remember_window`].
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);

/// Notes the app's window, for [`set`]. Call once a frame (it is cheap).
pub(crate) fn remember_window(frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    if WINDOW.load(Ordering::Relaxed) != 0 {
        return;
    }
    if let Ok(handle) = frame.window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        WINDOW.store(win32.hwnd.get(), Ordering::Relaxed);
    }
}

/// Whether the player has the window full screen.
pub(crate) fn is_on(ctx: &egui::Context) -> bool {
    if cfg!(windows) {
        ON.load(Ordering::Relaxed)
    } else {
        ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
    }
}

/// Puts the window into full screen, or back.
pub(crate) fn set(ctx: &egui::Context, on: bool) {
    if on == is_on(ctx) {
        return;
    }
    #[cfg(windows)]
    {
        let window = WINDOW.load(Ordering::Relaxed);
        if window == 0 {
            tracing::warn!("player: no window handle for full screen");
            return;
        }
        if os::set(window, on) {
            ON.store(on, Ordering::Relaxed);
        }
        ctx.request_repaint();
    }
    #[cfg(not(windows))]
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
}

/// The window's style and place before full screen.
#[cfg(windows)]
static SAVED: Mutex<Option<os::Saved>> = Mutex::new(None);

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "player FFI: Win32 calls on the app's own window, which have no safe wrapper in our dependency set"
)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "Win32's own types: a struct's size as the u32 its size field is, a style bit set as the isize the window-long calls take"
)]
mod os {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement, HWND_TOP, SWP_FRAMECHANGED, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPlacement,
        SetWindowPos, WINDOWPLACEMENT, WS_OVERLAPPEDWINDOW,
    };

    use super::SAVED;

    pub(super) struct Saved {
        style: isize,
        placement: WINDOWPLACEMENT,
    }

    // SAFETY: plain numbers and rectangles, no pointers.
    unsafe impl Send for Saved {}

    /// Returns whether the window changed.
    pub(super) fn set(window: isize, on: bool) -> bool {
        let hwnd = window as HWND;
        let mut saved = SAVED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if on {
            // SAFETY: `hwnd` is this app's live top-level window, called on
            // the thread that owns it. Every struct passed is a live,
            // correctly sized local with its size field set, and no call
            // keeps a pointer to it.
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
                placement.length = size_of::<WINDOWPLACEMENT>() as u32;
                let mut monitor: MONITORINFO = std::mem::zeroed();
                monitor.cbSize = size_of::<MONITORINFO>() as u32;
                if GetWindowPlacement(hwnd, &raw mut placement) == 0
                    || GetMonitorInfoW(
                        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                        &raw mut monitor,
                    ) == 0
                {
                    tracing::warn!("player: couldn't read the window or its monitor");
                    return false;
                }
                *saved = Some(Saved { style, placement });
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW as isize));
                let r = monitor.rcMonitor;
                // One pixel taller than the monitor: see the module doc.
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top + 1,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            }
            true
        } else {
            let Some(was) = saved.take() else {
                return false;
            };
            // SAFETY: as above; `was.placement` is the struct
            // `GetWindowPlacement` filled in.
            unsafe {
                SetWindowLongPtrW(hwnd, GWL_STYLE, was.style);
                SetWindowPlacement(hwnd, &raw const was.placement);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            }
            true
        }
    }
}
