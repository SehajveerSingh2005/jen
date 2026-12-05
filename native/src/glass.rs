//! Native Windows acrylic backdrop for the dashboard.
//!
//! The window must be born with `no_redirection_bitmap` (see `WindowOptions`) so
//! DirectComposition owns its pixels; changing that style later is unreliable.
//! Rune's overlay path uses the same route. This module asks DWM for transient
//! acrylic and extends the frame into the client area. `JEN_WINDOW_BLUR=0`
//! disables the experiment at startup and leaves the solid panel.
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static DARK: AtomicI32 = AtomicI32::new(-1);

/// Whether the acrylic experiment was requested for this launch.
pub fn requested() -> bool {
    !std::env::var("JEN_WINDOW_BLUR")
        .ok()
        .is_some_and(|value| matches!(value.as_str(), "0" | "false" | "off"))
}

/// Whether DWM accepted the acrylic backdrop.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Keep the acrylic tint in step with the panel's light/dark theme.
pub fn set_dark(dark: bool) {
    #[cfg(windows)]
    {
        let hwnd = WINDOW.load(Ordering::Relaxed);
        if hwnd == 0 {
            return;
        }
        let value = i32::from(dark);
        if DARK.swap(value, Ordering::Relaxed) == value {
            return;
        }
        // SAFETY: the handle was captured from this app's live window.
        unsafe {
            use windows_sys::Win32::Graphics::Dwm::{
                DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
            };
            let _ = DwmSetWindowAttribute(
                hwnd as *mut core::ffi::c_void,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &value as *const _ as *const core::ffi::c_void,
                4,
            );
        }
    }
}

/// Takes the native caption style off a window whose titlebar Rune draws itself.
///
/// Rune's custom frame gives the caption's band to the client area but keeps the
/// standard window styles for resize edges, snap and the window menu. With
/// `WS_CAPTION` still set, DWM can composite its system caption buttons into the
/// extended glass frame, underneath Rune's own buttons: the duplicate controls
/// seen through the acrylic. Removing the style leaves DWM's rounded corners,
/// shadow and backdrop alone.
#[cfg(windows)]
unsafe fn drop_native_caption(hwnd: *mut core::ffi::c_void) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, IsZoomed, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
        WS_CAPTION,
    };

    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    if style & WS_CAPTION != WS_CAPTION {
        return;
    }

    let mut before = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut before) } == 0 {
        return;
    }

    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, (style & !WS_CAPTION) as isize);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }

    // A style change can hand the caption band back to the client. Keep the
    // content the size the caller asked for by taking that growth off the frame.
    let mut after = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut after) } == 0 {
        return;
    }
    let grown = (after.bottom - after.top) - (before.bottom - before.top);
    if grown == 0 || unsafe { IsZoomed(hwnd) } != 0 {
        return;
    }
    let mut outer = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetWindowRect(hwnd, &mut outer) } == 0 {
        return;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            outer.left,
            outer.top,
            outer.right - outer.left,
            outer.bottom - outer.top - grown,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Apply DWM corners, border removal and the acrylic backdrop.
#[cfg(windows)]
pub fn apply(window: &rune::WindowHandle) {
    use rune::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };

    ACTIVE.store(false, Ordering::Relaxed);
    WINDOW.store(0, Ordering::Relaxed);
    DARK.store(-1, Ordering::Relaxed);

    let _ = window.with_raw_handle(|handle| {
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as *mut core::ffi::c_void;
        // SAFETY: this is the live HWND that Rune just created, on the UI
        // thread that owns it.
        unsafe {
            let no_border = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                &no_border as *const _ as *const core::ffi::c_void,
                4,
            );
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &round as *const _ as *const core::ffi::c_void,
                4,
            );
            // Rune replaces the native titlebar and draws its own caption buttons.
            // Remove WS_CAPTION so DWM cannot paint a native caption into the acrylic
            // backdrop underneath them; WS_THICKFRAME keeps resize edges, snap, the
            // window menu and DWM's rounded corners.
            drop_native_caption(hwnd);

            if !requested() {
                WINDOW.store(win.hwnd.get(), Ordering::Relaxed);
                return;
            }

            let dark = 1_i32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark as *const _ as *const core::ffi::c_void,
                4,
            );

            let backdrop = DWMSBT_TRANSIENTWINDOW;
            let backdrop_ok = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                &backdrop as *const _ as *const core::ffi::c_void,
                4,
            ) >= 0;

            #[repr(C)]
            struct Margins {
                left: i32,
                right: i32,
                top: i32,
                bottom: i32,
            }
            let margins = Margins {
                left: -1,
                right: -1,
                top: -1,
                bottom: -1,
            };
            let extended = DwmExtendFrameIntoClientArea(hwnd, &margins as *const _ as *const _);

            WINDOW.store(win.hwnd.get(), Ordering::Relaxed);
            if backdrop_ok && extended >= 0 {
                ACTIVE.store(true, Ordering::Relaxed);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn apply(_: &rune::WindowHandle) {}
