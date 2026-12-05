//! Windows activation hotkey owned by a dedicated message thread.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shortcut {
    #[default]
    CtrlShiftR,
    CtrlAltJ,
    CtrlShiftSpace,
}

impl Shortcut {
    pub const ALL: [Self; 3] = [Self::CtrlShiftR, Self::CtrlAltJ, Self::CtrlShiftSpace];

    pub const fn label(self) -> &'static str {
        match self {
            Self::CtrlShiftR => "Ctrl + Shift + R",
            Self::CtrlAltJ => "Ctrl + Alt + J",
            Self::CtrlShiftSpace => "Ctrl + Shift + Space",
        }
    }

    #[cfg(windows)]
    fn registration(self) -> (u32, u32) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT};
        match self {
            Self::CtrlShiftR => (MOD_CONTROL | MOD_SHIFT, 0x52),
            Self::CtrlAltJ => (MOD_CONTROL | MOD_ALT, 0x4a),
            Self::CtrlShiftSpace => (MOD_CONTROL | MOD_SHIFT, 0x20),
        }
    }
}

#[cfg(windows)]
static THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static REBIND: std::sync::Mutex<Option<std::sync::mpsc::Sender<Shortcut>>> =
    std::sync::Mutex::new(None);

/// Change the global shortcut; the listener thread re-registers at once.
#[cfg(windows)]
pub fn set_shortcut(shortcut: Shortcut) {
    if let Ok(sender) = REBIND.lock()
        && let Some(sender) = &*sender
    {
        let _ = sender.send(shortcut);
    }
    let thread = THREAD.load(std::sync::atomic::Ordering::SeqCst);
    if thread != 0 {
        // SAFETY: posts a wake to the message loop this module owns.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                thread,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1,
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn set_shortcut(_: Shortcut) {}

#[cfg(windows)]
pub struct Hotkey {
    thread: u32,
}
#[cfg(windows)]
impl Hotkey {
    pub fn register(shortcut: Shortcut, activate: impl Fn() + Send + 'static) -> io::Result<Self> {
        use std::sync::atomic::Ordering;
        use windows_sys::Win32::{
            System::Threading::GetCurrentThreadId,
            UI::{
                Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey},
                WindowsAndMessaging::{GetMessageW, MSG, WM_APP, WM_HOTKEY},
            },
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        if let Ok(mut rebind) = REBIND.lock() {
            *rebind = Some(sender.clone());
        }
        let (ready, ready_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut mods, mut vk) = shortcut.registration();
            // SAFETY: the null window registers against this thread's queue.
            // The MSG is initialized, and the registration is removed on exit.
            unsafe {
                if RegisterHotKey(std::ptr::null_mut(), 1, mods | MOD_NOREPEAT, vk) == 0 {
                    let _ = ready.send(Err(io::Error::last_os_error()));
                    return;
                }
                let thread = GetCurrentThreadId();
                THREAD.store(thread, Ordering::SeqCst);
                let _ = ready.send(Ok(thread));
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                    if message.message == WM_HOTKEY && message.wParam == 1 {
                        activate();
                    } else if message.message == WM_APP + 1 {
                        let mut next = None;
                        while let Ok(shortcut) = receiver.try_recv() {
                            next = Some(shortcut);
                        }
                        if let Some(shortcut) = next {
                            let (new_mods, new_vk) = shortcut.registration();
                            UnregisterHotKey(std::ptr::null_mut(), 1);
                            if RegisterHotKey(
                                std::ptr::null_mut(),
                                1,
                                new_mods | MOD_NOREPEAT,
                                new_vk,
                            ) != 0
                            {
                                mods = new_mods;
                                vk = new_vk;
                            } else {
                                // Keep the previous shortcut if the new one is taken.
                                let _ = RegisterHotKey(
                                    std::ptr::null_mut(),
                                    1,
                                    mods | MOD_NOREPEAT,
                                    vk,
                                );
                            }
                        }
                    }
                }
                UnregisterHotKey(std::ptr::null_mut(), 1);
                THREAD.store(0, Ordering::SeqCst);
            }
        });
        let thread = ready_rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .map_err(|_| io::Error::other("Hotkey registration timed out"))??;
        Ok(Self { thread })
    }
}
#[cfg(windows)]
impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: posts a quit request to the message thread owned above.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                self.thread,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
pub struct Hotkey;
#[cfg(not(windows))]
impl Hotkey {
    pub fn register(_: Shortcut, _: impl Fn() + Send + 'static) -> io::Result<Self> {
        Err(io::Error::other("Windows hotkeys unavailable"))
    }
}
