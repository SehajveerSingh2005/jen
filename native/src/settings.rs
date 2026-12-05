//! Small versioned settings file shared across native launches.
use crate::hotkey::Shortcut;
use crate::orb::Appearance;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub appearance: Appearance,
    pub voice_output: bool,
    pub online_speech: bool,
    pub wake_enabled: bool,
    pub wake_sensitivity: u8,
    pub wake_peak: f32,
    pub wake_frame: f32,
    pub wake_frames: u8,
    pub audio_feedback: bool,
    pub animate: bool,
    pub end_silence: f32,
    pub followup_enabled: bool,
    pub followup_seconds: f32,
    pub shortcut: Shortcut,
    /// Launch with the dashboard hidden, available from the tray icon.
    pub start_in_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            appearance: Appearance::default(),
            voice_output: true,
            online_speech: false,
            wake_enabled: true,
            wake_sensitivity: 0,
            wake_peak: 0.5,
            wake_frame: 0.3,
            wake_frames: 2,
            audio_feedback: true,
            animate: true,
            end_silence: 2.8,
            followup_enabled: false,
            followup_seconds: 6.0,
            shortcut: Shortcut::CtrlShiftR,
            start_in_tray: true,
        }
    }
}

pub fn path() -> PathBuf {
    if let Some(path) = std::env::var_os("JEN_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Jen").join("native").join("settings.json")
}

pub fn load() -> Settings {
    load_from(&path())
}

fn load_from(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let _ = save_to(settings, &path());
}

fn save_to(settings: &Settings, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(settings)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orb::Palette;

    fn temp_path(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        std::env::temp_dir().join(format!("jen-settings-{name}-{stamp}.json"))
    }

    #[test]
    fn settings_round_trip_preserves_voice_and_appearance() -> std::io::Result<()> {
        let path = temp_path("round-trip");
        let settings = Settings {
            online_speech: true,
            wake_enabled: false,
            wake_sensitivity: 2,
            animate: false,
            shortcut: Shortcut::CtrlAltJ,
            start_in_tray: false,
            appearance: Appearance {
                palette: Palette::Mint,
                diameter: 240.0,
                ..Appearance::default()
            },
            ..Settings::default()
        };
        save_to(&settings, &path)?;
        let loaded = load_from(&path);
        assert!(loaded.online_speech && !loaded.wake_enabled && !loaded.animate);
        assert_eq!(loaded.wake_sensitivity, 2);
        assert_eq!(loaded.shortcut, Shortcut::CtrlAltJ);
        assert!(!loaded.start_in_tray);
        assert_eq!(loaded.appearance.palette, Palette::Mint);
        assert_eq!(loaded.appearance.diameter, 240.0);
        let _ = std::fs::remove_file(path);
        Ok(())
    }

    #[test]
    fn partial_or_corrupt_files_fall_back_to_defaults() -> std::io::Result<()> {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"online_speech": true}"#)?;
        let loaded = load_from(&path);
        assert!(loaded.online_speech);
        assert_eq!(loaded.appearance, Appearance::default());
        std::fs::write(&path, "{not json")?;
        assert!(!load_from(&path).online_speech);
        let _ = std::fs::remove_file(path);
        Ok(())
    }
}
