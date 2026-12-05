//! PCM copies of the beta's original wake/success/error MP3 assets.
#[derive(Clone, Copy)]
pub enum Cue {
    Wake,
    Success,
    Error,
}

pub fn play(cue: Cue) {
    let bytes: &'static [u8] = match cue {
        Cue::Wake => include_bytes!("../assets/wake.wav"),
        Cue::Success => include_bytes!("../assets/success.wav"),
        Cue::Error => include_bytes!("../assets/error.wav"),
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        // SAFETY: SND_MEMORY treats the pointer as WAVE bytes. The embedded
        // buffer is static and remains valid for the entire asynchronous play.
        unsafe {
            PlaySoundW(
                bytes.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = bytes;
}
