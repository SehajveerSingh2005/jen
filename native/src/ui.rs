//! Appearance controls for the preview and the desktop overlay.
use crate::{
    bridge::{Bridge, Event, Voice},
    glyph,
    hotkey::Shortcut,
    orb::{CellShape, GlyphState, Orb, Palette},
    settings,
    sounds::{self, Cue},
};
use rune::{
    AppHandle, Color, Cx, Drag, El, LineCap, OverlayHandle, Phase, Pixels, Shape, TextEdit,
    Transition, Tx, Vec2, canvas, col, el, row, spacer, text, text_input,
    tok::{Family, TextStyle},
};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const HERO_PHRASES: [&str; 6] = [
    "hey.",
    "open something.",
    "find something.",
    "play something.",
    "type something.",
    "or just ask.",
];
const HERO_TYPE: f64 = 0.09;
const HERO_ERASE: f64 = 0.04;
const HERO_HOLD: f64 = 2.0;
const HERO_LAST_HOLD: f64 = 2.8;
const HERO_PAUSE: f64 = 0.25;

#[derive(Clone, Copy, PartialEq)]
enum HeroMode {
    Typing,
    Holding,
    Erasing,
    Pausing,
}

pub(crate) struct Hero {
    phrase: usize,
    typed: usize,
    mode: HeroMode,
    timer: f64,
    last: Option<f64>,
}

impl Default for Hero {
    fn default() -> Self {
        Self {
            phrase: 0,
            typed: HERO_PHRASES[0].len(),
            mode: HeroMode::Holding,
            timer: 0.0,
            last: None,
        }
    }
}

impl Hero {
    fn text(&self) -> &str {
        &HERO_PHRASES[self.phrase][..self.typed]
    }

    fn hold(&self) -> f64 {
        if self.phrase + 1 == HERO_PHRASES.len() {
            HERO_LAST_HOLD
        } else {
            HERO_HOLD
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Advances the typing loop. `dt` is clamped so a hidden window resumes
    /// where it left off instead of fast-forwarding through the whole loop.
    fn advance(&mut self, now: f64, active: bool, tx: &mut Tx) -> bool {
        if !active {
            let changed = self.phrase != 0 || self.typed != HERO_PHRASES[0].len();
            self.reset();
            return changed;
        }
        let dt = self.last.map_or(0.0, |last| (now - last).clamp(0.0, 0.1));
        self.last = Some(now);
        self.timer += dt;
        let mut changed = false;
        loop {
            match self.mode {
                HeroMode::Typing => {
                    if self.timer < HERO_TYPE {
                        break;
                    }
                    self.timer -= HERO_TYPE;
                    if self.typed < HERO_PHRASES[self.phrase].len() {
                        self.typed += 1;
                        changed = true;
                    } else {
                        self.mode = HeroMode::Holding;
                        self.timer = 0.0;
                    }
                }
                HeroMode::Holding => {
                    let hold = self.hold();
                    if self.timer < hold {
                        break;
                    }
                    self.timer -= hold;
                    self.mode = HeroMode::Erasing;
                }
                HeroMode::Erasing => {
                    if self.timer < HERO_ERASE {
                        break;
                    }
                    self.timer -= HERO_ERASE;
                    if self.typed > 0 {
                        self.typed -= 1;
                        changed = true;
                    } else {
                        self.mode = HeroMode::Pausing;
                        self.timer = 0.0;
                    }
                }
                HeroMode::Pausing => {
                    if self.timer < HERO_PAUSE {
                        break;
                    }
                    self.timer -= HERO_PAUSE;
                    self.phrase = (self.phrase + 1) % HERO_PHRASES.len();
                    self.mode = HeroMode::Typing;
                    self.timer = 0.0;
                    self.typed = 0;
                }
            }
        }
        let wait = match self.mode {
            HeroMode::Typing => HERO_TYPE - self.timer,
            HeroMode::Holding => self.hold() - self.timer,
            HeroMode::Erasing => HERO_ERASE - self.timer,
            HeroMode::Pausing => HERO_PAUSE - self.timer,
        };
        tx.wake_after(Duration::from_secs_f64(wait.max(0.016)));
        changed
    }
}

fn hero_active(state: &State) -> bool {
    state.animate_preference
        && state.orb.visible
        && !state.appearance_page
        && state.messages.is_empty()
        && !state.input.focused
        && state.input.text.is_empty()
}

#[derive(Clone, Default)]
pub struct SetupStatus {
    pub text: String,
    pub percent: f32,
    pub failed: bool,
}

#[derive(Default)]
pub struct State {
    pub orb: Orb,
    pub overlay: Option<OverlayHandle<Orb>>,
    pub(crate) drag_backup: Option<Orb>,
    pub bright_backdrop: bool,
    pub appearance_page: bool,
    pub bridge: Option<Arc<Bridge>>,
    pub handle: Option<AppHandle<State>>,
    pub input: TextEdit,
    pub(crate) hero: Hero,
    pub messages: Vec<(String, String)>,
    pub setup: Option<SetupStatus>,
    pub detail: String,
    pub active_request: Option<u64>,
    pub next_request: u64,
    pub voice_output: bool,
    pub online_speech: bool,
    pub wake_enabled: bool,
    pub wake_preference: bool,
    pub wake_pending: bool,
    pub wake_generation: u64,
    pub wake_sensitivity: u8,
    pub wake_peak: f32,
    pub wake_frame: f32,
    pub wake_frames: u8,
    pub wake_score: f32,
    pub wake_rms: f32,
    pub hud_active: bool,
    pub hud_dismissing: bool,
    pub hud_epoch: u64,
    pub audio_feedback: bool,
    pub animate_preference: bool,
    pub shortcut: Shortcut,
    pub start_in_tray: bool,
    pub end_silence: f32,
    pub followup_enabled: bool,
    pub followup_seconds: f32,
    pub followup_depth: u8,
    pub active_followup: bool,
    pub last_turn_voice: bool,
}
impl State {
    const MAX_FOLLOWUPS: u8 = 2;

    fn cue(&self, cue: Cue) {
        if self.audio_feedback {
            sounds::play(cue);
        }
    }
    fn show_hud(&mut self) {
        self.hud_active = true;
        self.hud_dismissing = false;
        self.hud_epoch += 1;
        self.orb.simulate = false;
        self.orb.level = 0.0;
        if let Some(overlay) = &self.overlay {
            // Only the overlay condenses; the dashboard preview stays settled.
            overlay.update(|orb, _| orb.enter());
            overlay.show();
        }
        self.cue(Cue::Wake);
    }
    fn hide_hud_now(&mut self) {
        self.hud_active = false;
        self.hud_dismissing = false;
        self.hud_epoch += 1;
        if let Some(overlay) = &self.overlay {
            overlay.update(|orb, _| orb.snap_hidden());
            overlay.hide();
        }
    }
    /// Evaporate the overlay, then hide its window once the exit has played.
    fn dismiss_hud(&mut self) {
        if !self.hud_active || self.hud_dismissing {
            return;
        }
        if !self.orb.animate || self.overlay.is_none() {
            self.hide_hud_now();
            return;
        }
        self.hud_dismissing = true;
        self.hud_epoch += 1;
        if let Some(overlay) = &self.overlay {
            overlay.update(|orb, _| orb.dismiss());
        }
        let Some(handle) = self.handle.clone() else {
            self.hide_hud_now();
            return;
        };
        let epoch = self.hud_epoch;
        std::thread::spawn(move || {
            // The overlay's poll steps presence at 60 fps; keep the window one
            // frame longer than the transition, then hide it from the UI thread.
            std::thread::sleep(std::time::Duration::from_secs_f64(Orb::EXIT_SECONDS + 0.08));
            handle.update(move |state, _| state.finish_dismiss_if_current(epoch));
        });
    }
    fn finish_dismiss_if_current(&mut self, epoch: u64) {
        if self.hud_epoch == epoch && self.hud_dismissing {
            self.hide_hud_now();
        }
    }
    fn finish_hud(&self) {
        if !self.hud_active || self.hud_dismissing {
            return;
        }
        if let Some(handle) = self.handle.clone() {
            let epoch = self.hud_epoch;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1600));
                handle.update(move |state, _| {
                    state.finish_hud_if_current(epoch);
                });
            });
        }
    }
    fn finish_hud_if_current(&mut self, epoch: u64) {
        if self.hud_epoch == epoch && !self.busy() {
            self.dismiss_hud();
        }
    }
    pub fn activate_voice(&mut self) {
        if self.busy() {
            self.cancel();
        }
        self.submit(true);
    }
    fn set_level(&mut self, level: f32) {
        self.orb.simulate = false;
        self.orb.level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    fn publish(&self) {
        if let Some(overlay) = &self.overlay {
            let controls = self.orb;
            let side = controls.appearance.diameter + 56.0;
            overlay.resize((side, side));
            overlay.update(move |orb, _| orb.apply_controls(&controls));
        }
    }
    fn persist(&self) {
        // Tests and snapshots have no live handle; never write their defaults
        // into the user's settings. The dashboard always has one.
        if self.handle.is_none() {
            return;
        }
        settings::save(&settings::Settings {
            version: settings::VERSION,
            appearance: self.orb.appearance.normalized(),
            voice_output: self.voice_output,
            online_speech: self.online_speech,
            wake_enabled: self.wake_preference,
            wake_sensitivity: self.wake_sensitivity,
            wake_peak: self.wake_peak,
            wake_frame: self.wake_frame,
            wake_frames: self.wake_frames,
            audio_feedback: self.audio_feedback,
            animate: self.animate_preference,
            end_silence: self.end_silence,
            followup_enabled: self.followup_enabled,
            followup_seconds: self.followup_seconds,
            shortcut: self.shortcut,
            start_in_tray: self.start_in_tray,
        });
    }
    fn retry_setup(&mut self) {
        let (Some(bridge), Some(handle)) = (self.bridge.clone(), self.handle.clone()) else {
            return;
        };
        self.setup = Some(SetupStatus {
            text: "Retrying local setup…".into(),
            percent: 0.0,
            failed: false,
        });
        self.detail = "Retrying local setup…".into();
        let online = self.online_speech;
        let speak = self.voice_output;
        bridge.stop_main();
        bridge.warm(
            Arc::new(move |event| handle.update(move |state, _| state.receive(event))),
            online,
            speak,
        );
    }
    fn message(&mut self, who: &str, message: String) {
        self.messages.push((who.into(), message));
        if self.messages.len() > 30 {
            self.messages.remove(0);
        }
    }
    pub fn receive(&mut self, event: Event) {
        if event.kind.starts_with("wake_") {
            if !self.wake_enabled || event.generation != self.wake_generation {
                return;
            }
            match event.kind.as_str() {
                "wake_ready" if !self.busy() => self.detail = event.text,
                "wake_score" => {
                    self.wake_score = event.score;
                    self.wake_rms = event.rms;
                }
                "wake_level" if self.wake_pending => self.set_level(event.level),
                "wake_detected" if self.active_request.is_none() => {
                    self.show_hud();
                    if self.voice_output
                        && let (Some(bridge), Some(handle)) = (&self.bridge, self.handle.clone())
                    {
                        bridge.submit(
                            0,
                            String::new(),
                            false,
                            Voice {
                                speak: false,
                                online: self.online_speech,
                                prepare_only: true,
                                pause_seconds: self.end_silence,
                                listen_timeout: 6.0,
                                followup: false,
                            },
                            Arc::new(move |event| handle.update(move |s, _| s.receive(event))),
                        );
                    }
                    self.wake_pending = true;
                    self.orb.phase = GlyphState::Listening;
                    self.detail = event.text;
                }
                "wake_transcribing" if self.wake_pending => {
                    self.orb.phase = GlyphState::Thinking;
                    self.detail = event.text;
                }
                "wake_transcript" if self.wake_pending => {
                    self.wake_pending = false;
                    self.start_request_with(event.text, false, true, false, 0);
                }
                "wake_empty" if self.wake_pending => {
                    self.wake_pending = false;
                    self.orb.phase = GlyphState::Idle;
                    self.message("Jen", event.text);
                    self.cue(Cue::Error);
                    self.finish_hud();
                    self.arm_wake();
                }
                "wake_error" => {
                    self.wake_pending = false;
                    self.wake_enabled = false;
                    if let Some(bridge) = &self.bridge {
                        bridge.stop_wake();
                    }
                    self.orb.phase = GlyphState::Error;
                    self.detail = event.text.clone();
                    self.message("Jen", event.text);
                    self.cue(Cue::Error);
                    self.finish_hud();
                }
                _ => {}
            }
            self.publish();
            return;
        }
        if event.id != 0 && self.active_request != Some(event.id) {
            return;
        }
        if event.kind == "setup" {
            let first = self.setup.is_none();
            if first && !self.orb.visible {
                // A tray launch should still show the first-run download.
                if let Some(handle) = &self.handle {
                    handle.open();
                }
            }
            let failed = event.phase == "error";
            self.setup = Some(SetupStatus {
                text: event.text.clone(),
                percent: event.percent.clamp(0.0, 100.0),
                failed,
            });
            self.detail = event.text;
            self.publish();
            return;
        }
        if event.kind == "warmup" {
            let ready = event.text.starts_with("Ready");
            if ready {
                self.setup = None;
            }
            if self.active_request.is_none()
                && !self.wake_pending
                && (!ready || self.orb.phase == GlyphState::Thinking)
            {
                self.orb.phase = GlyphState::Idle;
                self.detail = event.text;
            }
            self.publish();
            return;
        }
        if event.kind == "ui" {
            // A tool that types or sends keys hides the dashboard first so the
            // action lands in the user's previous app, not Jen's own input.
            if event.text == "hide"
                && let Some(handle) = &self.handle
            {
                handle.hide();
            }
            return;
        }
        match event.kind.as_str() {
            "ready" => {}
            "level" => self.set_level(event.level),
            "transcript" => self.message("You", event.text),
            "reply" => {
                self.message("Jen", event.text);
                self.detail = match event.route.as_str() {
                    "shortcut" => "Instant command · no LLM".into(),
                    "lookup" => "Live lookup · local AI".into(),
                    _ => "Local response".into(),
                };
                if !event.ok {
                    self.orb.phase = GlyphState::Error;
                }
            }
            "state" => {
                self.set_level(0.0);
                // The model warmup runs under id 0 and reports "thinking" while it loads.
                // That is background preparation, not a user turn: keep the orb at rest.
                let startup = event.id == 0 && self.active_request.is_none();
                let idle = matches!(event.phase.as_str(), "" | "idle");
                let next_followup = idle
                    && self.active_request.is_some()
                    && self.last_turn_voice
                    && self.followup_enabled
                    && self.followup_depth < Self::MAX_FOLLOWUPS;
                if next_followup {
                    // The backend says "ready" just before `done` schedules the
                    // follow-up. Hold listening here so there is no idle flash
                    // between TTS ending and the microphone reopening.
                    self.orb.phase = GlyphState::Listening;
                    self.detail = "Listening for a follow-up…".into();
                } else {
                    self.orb.phase = if startup {
                        GlyphState::Idle
                    } else {
                        match event.phase.as_str() {
                            "listening" => GlyphState::Listening,
                            "thinking" => GlyphState::Thinking,
                            "speaking" => GlyphState::Speaking,
                            "error" => GlyphState::Error,
                            _ => GlyphState::Idle,
                        }
                    };
                    self.detail = event.text;
                }
            }
            "notice" => {
                self.detail = event.text.clone();
                self.message("Jen", event.text);
            }
            "followup_empty" => {
                self.active_request = None;
                self.active_followup = false;
                self.followup_depth = 0;
                self.orb.phase = GlyphState::Idle;
                self.detail = event.text;
                self.finish_hud();
                self.arm_wake();
            }
            "error" => {
                self.orb.phase = GlyphState::Error;
                self.active_request = None;
                self.active_followup = false;
                self.followup_depth = 0;
                self.detail = event.text.clone();
                self.message("Jen", event.text);
                self.cue(Cue::Error);
                self.finish_hud();
                self.arm_wake();
            }
            "done" => {
                let depth = self.followup_depth;
                let voice_turn = self.last_turn_voice;
                self.active_request = None;
                self.active_followup = false;
                self.cue(if event.ok { Cue::Success } else { Cue::Error });
                if event.ok && voice_turn && self.followup_enabled && depth < Self::MAX_FOLLOWUPS {
                    self.orb.phase = GlyphState::Listening;
                    self.detail = "Listening for a follow-up…".into();
                    self.schedule_followup(depth + 1);
                } else {
                    self.followup_depth = 0;
                    self.last_turn_voice = false;
                    self.finish_hud();
                    self.arm_wake();
                }
            }
            _ => {}
        }
        self.publish();
    }
    pub fn submit(&mut self, listen: bool) {
        if self.busy() {
            return;
        }
        let text = self.input.text.trim().to_owned();
        self.start_request(text, listen);
        if !listen && self.active_request.is_some() {
            self.input = TextEdit::default();
        }
    }
    fn send_text(&mut self, text: &str) {
        if self.busy() {
            return;
        }
        self.start_request(text.to_owned(), false);
    }
    fn start_request(&mut self, text: String, listen: bool) {
        self.start_request_with(text, listen, listen, false, 0);
    }
    fn start_request_with(
        &mut self,
        text: String,
        listen: bool,
        voice_turn: bool,
        followup: bool,
        depth: u8,
    ) {
        if self.busy() {
            return;
        }
        if !listen && text.is_empty() {
            return;
        }
        let (Some(bridge), Some(handle)) = (self.bridge.clone(), self.handle.clone()) else {
            self.detail = "Assistant is unavailable in this preview.".into();
            return;
        };
        self.next_request += 1;
        if listen && !followup {
            self.show_hud();
        }
        let id = self.next_request;
        bridge.pause_wake();
        self.active_request = Some(id);
        self.active_followup = followup;
        self.followup_depth = depth;
        self.last_turn_voice = voice_turn;
        self.orb.phase = if followup {
            GlyphState::Listening
        } else {
            GlyphState::Thinking
        };
        self.detail = if followup {
            "Listening for a follow-up…"
        } else if listen {
            "Starting local microphone…"
        } else {
            "Working locally…"
        }
        .into();
        if !listen {
            self.message("You", text.clone());
        }
        self.publish();
        bridge.submit(
            id,
            text,
            listen,
            Voice {
                speak: self.voice_output,
                online: self.online_speech,
                prepare_only: false,
                pause_seconds: self.end_silence,
                listen_timeout: if followup { self.followup_seconds } else { 6.0 },
                followup,
            },
            Arc::new(move |event| {
                handle.update(move |state, _| state.receive(event));
            }),
        );
    }
    fn start_followup_if_current(&mut self, epoch: u64, depth: u8) {
        if self.hud_epoch != epoch || self.busy() {
            return;
        }
        if !self.hud_active {
            self.arm_wake();
            return;
        }
        if !self.followup_enabled || depth > Self::MAX_FOLLOWUPS {
            self.finish_hud();
            self.arm_wake();
            return;
        }
        self.start_request_with(String::new(), true, true, true, depth);
    }
    fn schedule_followup(&mut self, depth: u8) {
        if !self.followup_enabled || depth > Self::MAX_FOLLOWUPS {
            self.finish_hud();
            self.arm_wake();
            return;
        }
        let Some(handle) = self.handle.clone() else {
            self.finish_hud();
            self.arm_wake();
            return;
        };
        let epoch = self.hud_epoch;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
            handle.update(move |state, _| state.start_followup_if_current(epoch, depth));
        });
    }
    pub fn cancel(&mut self) {
        if let Some(bridge) = &self.bridge {
            bridge.stop_main();
        }
        self.active_request = None;
        self.active_followup = false;
        self.followup_depth = 0;
        self.last_turn_voice = false;
        self.wake_pending = false;
        self.orb.phase = GlyphState::Idle;
        if self.hud_active {
            self.dismiss_hud();
        } else {
            self.hide_hud_now();
        }
        self.detail = "Stopped remaining work. Send a request to continue.".into();
        self.publish();
        self.arm_wake();
    }
    fn busy(&self) -> bool {
        self.active_request.is_some() || self.wake_pending
    }
    pub fn arm_wake(&mut self) {
        if !self.wake_enabled || self.busy() {
            return;
        }
        let (Some(bridge), Some(handle)) = (self.bridge.clone(), self.handle.clone()) else {
            return;
        };
        self.detail = if self.wake_enabled {
            "Hey Jen is listening locally".into()
        } else {
            "Hey Jen is off".into()
        };
        let peak = self.wake_peak.max(self.wake_frame + 0.05).clamp(0.2, 0.95);
        let frame = self.wake_frame.min(peak - 0.05).clamp(0.1, 0.8);
        self.wake_generation = bridge.arm_wake(
            crate::bridge::WakeConfig {
                online: self.online_speech,
                peak,
                frame,
                frames: self.wake_frames.clamp(1, 5),
                pause: self.end_silence,
            },
            Arc::new(move |event| {
                handle.update(move |state, _| state.receive(event));
            }),
        );
    }
    fn set_wake(&mut self, enabled: bool) {
        self.wake_enabled = enabled;
        self.wake_preference = enabled;
        if enabled {
            self.arm_wake();
        } else {
            if let Some(bridge) = &self.bridge {
                bridge.stop_wake();
            }
            if self.wake_pending {
                self.cancel();
            } else if !self.busy() {
                self.detail = "Hey Jen is off".into();
            }
        }
    }
    fn set_online(&mut self, online: bool) {
        if self.busy() {
            return;
        }
        self.online_speech = online;
        self.arm_wake();
    }
}

pub fn poll(state: &mut State, time: f64, tx: &mut Tx) -> bool {
    let orb = glyph::poll(&mut state.orb, time, tx);
    let active = hero_active(state);
    let hero = state.hero.advance(time, active, tx);
    orb | hero
}

fn mono(size: f32, weight: f32, tracking: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .family(Family::SystemMono)
        .tracking(tracking)
}

fn rgba(rgb: u32, alpha: f32) -> Color {
    glyph::rgb(rgb).alpha(alpha)
}

fn logo() -> &'static Pixels {
    static LOGO: OnceLock<Pixels> = OnceLock::new();
    LOGO.get_or_init(|| {
        let pixels = Pixels::new();
        pixels.set(128, 128, include_bytes!("../assets/logo.rgba").to_vec());
        pixels
    })
}

#[derive(Clone, Copy)]
struct Panel {
    dark: bool,
    glass: Color,
    line: Color,
    line_soft: Color,
    text: Color,
    dim: Color,
    faint: Color,
    surface: Color,
    input: Color,
    bubble: Color,
    accent: Color,
    danger: Color,
}

fn panel(state: &State) -> Panel {
    let dark = state.orb.appearance.dark;
    let blur = crate::glass::active();
    let accent = glyph::rgb(state.orb.appearance.palette.rgb(dark));
    if dark {
        Panel {
            dark,
            glass: if blur {
                rgba(0x080a0c, 0.62)
            } else {
                glyph::rgb(0x0a0c0f)
            },
            line: rgba(0xffffff, if blur { 0.06 } else { 0.08 }),
            line_soft: rgba(0xffffff, if blur { 0.035 } else { 0.045 }),
            text: glyph::rgb(0xf4f7f8),
            dim: glyph::rgb(0x9aa4a9),
            faint: glyph::rgb(0x5f6a70),
            surface: rgba(0xffffff, if blur { 0.06 } else { 0.045 }),
            input: rgba(0xffffff, if blur { 0.055 } else { 0.04 }),
            bubble: rgba(0xffffff, if blur { 0.08 } else { 0.065 }),
            accent,
            danger: glyph::rgb(0xff8f78),
        }
    } else {
        Panel {
            dark,
            glass: if blur {
                rgba(0xf4f6f5, 0.58)
            } else {
                glyph::rgb(0xf4f6f5)
            },
            line: rgba(0x000000, if blur { 0.06 } else { 0.08 }),
            line_soft: rgba(0x000000, if blur { 0.03 } else { 0.04 }),
            text: glyph::rgb(0x111819),
            dim: glyph::rgb(0x5d6a6d),
            faint: glyph::rgb(0x8b9799),
            surface: rgba(0x000000, if blur { 0.045 } else { 0.035 }),
            input: rgba(0x000000, if blur { 0.04 } else { 0.03 }),
            bubble: rgba(0x000000, if blur { 0.065 } else { 0.055 }),
            accent,
            danger: glyph::rgb(0xb83c00),
        }
    }
}

fn status_color(state: &State, panel: Panel) -> Color {
    glyph::state_color(&state.orb, panel.dark)
}

fn page_transition() -> Transition {
    // The page unfolds from the top-right, where the Chat/Customize control sits,
    // instead of sliding across the window.
    Transition::scale_anchor(0.97, Vec2::new(1.0, 0.0))
}

fn phase_word(phase: GlyphState) -> &'static str {
    match phase {
        GlyphState::Idle => "ready",
        GlyphState::Listening => "listening",
        GlyphState::Thinking => "thinking",
        GlyphState::Speaking => "speaking",
        GlyphState::Error => "attention",
    }
}

fn nav_pill(
    key: &'static str,
    label: &'static str,
    panel: Panel,
    action: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(28.0)
        .px(12.0)
        .center()
        .radius(14.0)
        .fill(panel.surface)
        .border(1.0, panel.line_soft)
        .hover(panel.surface)
        .child(
            text(label)
                .font(TextStyle::new(11.0, 500.0))
                .color(panel.dim),
        )
        .on_press(move |state: &mut State| action(state))
}

fn choice(
    key: impl Into<String>,
    label: &'static str,
    selected: bool,
    panel: Panel,
    action: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .center()
        .radius(15.0)
        .fill(if selected {
            panel.accent.alpha(0.13)
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if selected {
                panel.accent.alpha(0.2)
            } else {
                Color::TRANSPARENT
            },
        )
        .hover(panel.surface)
        .child(
            text(label)
                .font(TextStyle::new(11.0, 500.0))
                .color(if selected { panel.text } else { panel.dim }),
        )
        .on_press(move |state: &mut State| {
            action(state);
            state.persist();
            state.publish();
        })
}

fn toggle(
    key: &'static str,
    label: &'static str,
    checked: bool,
    panel: Panel,
    action: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .gap(8.0)
        .center_y()
        .role("switch")
        .key(key)
        .label(label)
        .checked(checked)
        .focusable(true)
        .child(
            el().size(34.0, 20.0)
                .radius(10.0)
                .fill(if checked {
                    panel.accent.alpha(0.9)
                } else {
                    panel.surface
                })
                .border(
                    1.0,
                    if checked {
                        panel.accent.alpha(0.25)
                    } else {
                        panel.line_soft
                    },
                )
                .child(
                    el().size(14.0, 14.0)
                        .radius(7.0)
                        .absolute(if checked { 17.0 } else { 2.0 }, 2.0)
                        .fill(glyph::rgb(0xffffff))
                        .shadow(0.0, 3.0, Color::BLACK.alpha(0.25)),
                ),
        )
        .child(
            text(label)
                .font(TextStyle::new(11.0, 400.0))
                .color(if checked { panel.dim } else { panel.faint }),
        )
        .on_press(move |state: &mut State| {
            action(state);
            state.persist();
            state.publish();
        })
}

fn setting(label: &'static str, control: El, panel: Panel) -> El {
    row()
        .w_full()
        .min_h(38.0)
        .center_y()
        .gap(12.0)
        .child(
            text(label)
                .w(88.0)
                .font(TextStyle::new(11.5, 400.0))
                .color(panel.dim),
        )
        .child(control)
}

#[derive(Clone, Copy)]
enum Slider {
    Level,
    Speed,
    Glow,
    Diameter,
    Silence,
    WakePeak,
    WakeFrame,
    Followup,
}
impl Slider {
    fn id(self) -> &'static str {
        match self {
            Self::Level => "voice-level",
            Self::Speed => "speed",
            Self::Glow => "glow",
            Self::Diameter => "diameter",
            Self::Silence => "end-silence",
            Self::WakePeak => "wake-peak",
            Self::WakeFrame => "wake-frame",
            Self::Followup => "followup-wait",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Level => "Voice level",
            Self::Speed => "Animation speed",
            Self::Glow => "Glow",
            Self::Diameter => "Orb diameter",
            Self::Silence => "End silence",
            Self::WakePeak => "Wake peak",
            Self::WakeFrame => "Wake support",
            Self::Followup => "Follow-up wait",
        }
    }
    fn limits(self) -> (f32, f32, f32) {
        match self {
            Self::Level | Self::Glow => (0.0, 1.0, 0.01),
            Self::Speed => (0.3, 2.0, 0.1),
            Self::Diameter => (80.0, 280.0, 10.0),
            Self::Silence => (1.0, 5.0, 0.1),
            Self::WakePeak => (0.2, 0.95, 0.01),
            Self::WakeFrame => (0.1, 0.8, 0.01),
            Self::Followup => (4.0, 15.0, 1.0),
        }
    }
    fn get(self, state: &State) -> f32 {
        match self {
            Self::Level => {
                if state.orb.simulate {
                    state.orb.input_level()
                } else {
                    state.orb.level
                }
            }
            Self::Speed => state.orb.appearance.speed,
            Self::Glow => state.orb.appearance.glow,
            Self::Diameter => state.orb.appearance.diameter,
            Self::Silence => state.end_silence,
            Self::WakePeak => state.wake_peak,
            Self::WakeFrame => state.wake_frame,
            Self::Followup => state.followup_seconds,
        }
    }
    fn set(self, state: &mut State, value: f32) {
        let (min, max, step) = self.limits();
        let value = (min + ((value - min) / step).round() * step).clamp(min, max);
        match self {
            Self::Level => {
                state.orb.level = value;
                state.orb.simulate = false;
            }
            Self::Speed => state.orb.appearance.speed = value,
            Self::Glow => state.orb.appearance.glow = value,
            Self::Diameter => state.orb.appearance.diameter = value,
            Self::Silence => state.end_silence = value,
            Self::WakePeak => state.wake_peak = value,
            Self::WakeFrame => state.wake_frame = value,
            Self::Followup => state.followup_seconds = value,
        }
        state.publish();
    }
    fn display(self, value: f32) -> String {
        match self {
            Self::Diameter => format!("{value:.0} px"),
            Self::Speed => format!("{value:.1}×"),
            Self::Silence | Self::Followup => format!("{value:.1} s"),
            _ => format!("{value:.2}"),
        }
    }
    fn persisted(self) -> bool {
        !matches!(self, Self::Level)
    }
    fn applies_to_wake(self) -> bool {
        matches!(self, Self::WakePeak | Self::WakeFrame | Self::Silence)
    }
}

fn slider(kind: Slider, state: &State, panel: Panel) -> El {
    let value = kind.get(state);
    let (min, max, step) = kind.limits();
    let fraction = (value - min) / (max - min);
    let width = 190.0;
    let knob = 12.0;
    let travel = width - knob;
    let from_x = move |x: f32| min + ((x - knob * 0.5) / travel).clamp(0.0, 1.0) * (max - min);
    let control = el()
        .key(kind.id())
        .role("slider")
        .label(kind.label())
        .focusable(true)
        .range_value(f64::from(value), f64::from(min), f64::from(max))
        .range_step(f64::from(step))
        .a11y_value(kind.display(value))
        .size(width, 26.0)
        .on_step(move |state: &mut State, steps, _| {
            kind.set(state, kind.get(state) + steps as f32 * step);
            if kind.persisted() {
                state.persist();
            }
            if kind.applies_to_wake() && !state.busy() {
                state.arm_wake();
            }
        })
        .on_drag(
            move |state: &mut State, drag: &mut Drag, tx| match drag.phase {
                Phase::Down => {
                    state.drag_backup = Some(state.orb);
                    kind.set(state, from_x(drag.x));
                }
                Phase::Move => {
                    kind.set(state, from_x(drag.x));
                    tx.instant();
                }
                Phase::Up => {
                    if drag.cancelled() {
                        if let Some(backup) = state.drag_backup.take() {
                            state.orb.apply_controls(&backup);
                            state.publish();
                        }
                    } else {
                        state.drag_backup = None;
                        if kind.persisted() {
                            state.persist();
                        }
                        if kind.applies_to_wake() && !state.busy() {
                            state.arm_wake();
                        }
                    }
                }
            },
        )
        .child(
            el().size(width, 2.0)
                .radius(1.0)
                .absolute(0.0, 12.0)
                .fill(panel.surface)
                .a11y_hidden(),
        )
        .child(
            el().size(knob * 0.5 + fraction * travel, 2.0)
                .radius(1.0)
                .absolute(0.0, 12.0)
                .fill(glyph::color(&state.orb).alpha(0.85))
                .a11y_hidden(),
        )
        .child(
            el().size(knob, knob)
                .radius(knob * 0.5)
                .absolute(fraction * travel, 7.0)
                .fill(glyph::rgb(0xffffff))
                .border(1.0, panel.line)
                .shadow(0.0, 3.0, Color::BLACK.alpha(0.3))
                .a11y_hidden(),
        );
    row().gap(10.0).center_y().child(control).child(
        text(kind.display(value))
            .w(50.0)
            .font(mono(9.5, 400.0, 0.2))
            .color(panel.faint),
    )
}

fn hairline(panel: Panel) -> El {
    el().w_full().h(1.0).fill(panel.line_soft)
}

fn section(title: &'static str, panel: Panel, rows: Vec<El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(hairline(panel))
        .child(
            text(title)
                .font(TextStyle::new(11.0, 600.0).tracking(0.6))
                .color(panel.dim),
        )
        .children(rows)
}

fn dot_sphere(state: &State, panel: Panel, size: f32, dot: f32, gap: f32) -> El {
    const PATTERN: [u8; 25] = [
        0, 1, 1, 1, 0, 1, 1, 0, 1, 1, 1, 0, 1, 0, 1, 1, 1, 0, 1, 1, 0, 1, 1, 1, 0,
    ];
    let tone = status_color(state, panel);
    let mut grid = col().size(size, size).gap(gap).center();
    for row_index in 0..5 {
        let mut line = row().gap(gap).center_y();
        for column in 0..5 {
            let lit = PATTERN[row_index * 5 + column] == 1;
            line = line.child(el().size(dot, dot).radius(dot * 0.5).fill(if lit {
                tone
            } else {
                panel.faint.alpha(0.3)
            }));
        }
        grid = grid.child(line);
    }
    grid
}

fn mark(panel: Panel) -> El {
    el().size(30.0, 30.0)
        .radius(8.0)
        .pixels(logo())
        .role("img")
        .label("Jen")
        .shadow(
            0.0,
            12.0,
            Color::BLACK.alpha(if panel.dark { 0.3 } else { 0.12 }),
        )
}

fn orb_showcase(state: &State, diameter: f32) -> El {
    let panel = panel(state);
    let tone = status_color(state, panel);
    let mut orb = state.orb;
    orb.visible = true;
    orb.presence = 1.0;
    orb.presence_target = 1.0;
    orb.appearance.diameter = diameter;
    let side = diameter + 40.0;
    let glow = side * 0.9;
    el().size(side, side)
        .child(
            el().size(glow, glow)
                .absolute((side - glow) * 0.5, (side - glow) * 0.5)
                .radial_gradient(
                    [0.5, 0.5],
                    glow * 0.5,
                    [
                        (0.0, tone.alpha(0.15)),
                        (0.6, tone.alpha(0.04)),
                        (1.0, tone.alpha(0.0)),
                    ],
                ),
        )
        .child(
            col()
                .size(side, side)
                .absolute(0.0, 0.0)
                .center()
                .child(glyph::draw(&orb)),
        )
}

fn dot_field(state: &State, panel: Panel) -> El {
    // A static dot lattice behind the glass. It is deliberately not animated:
    // rebuilding a large vector field every frame made the dashboard jitter on
    // integrated GPUs, and the orb already supplies the motion.
    const WIDTH: f32 = 1000.0;
    const HEIGHT: f32 = 800.0;
    const GAP: f32 = 34.0;
    let accent = status_color(state, panel);
    let neutral = if panel.dark {
        glyph::rgb(0xffffff)
    } else {
        glyph::rgb(0x101719)
    };
    let mut shape = Shape::new();
    let columns = (WIDTH / GAP) as i32;
    let rows = (HEIGHT / GAP) as i32;
    for row in 0..rows {
        for column in 0..columns {
            if (column * 7 + row * 11) % 3 == 0 {
                continue;
            }
            let x = column as f32 * GAP + 16.0;
            let y = row as f32 * GAP + 16.0;
            let wave = (x * 0.012 + y * 0.017).sin() * 0.5 + 0.5;
            let alpha = if panel.dark {
                0.01 + wave * wave * 0.028
            } else {
                0.014 + wave * wave * 0.026
            };
            let color = if (column + row) % 19 == 0 {
                accent.alpha(alpha * 1.7)
            } else {
                neutral.alpha(alpha)
            };
            shape = shape.line(
                [x - 0.01, y],
                [x + 0.01, y],
                if (column + row) % 13 == 0 { 1.4 } else { 1.0 },
                LineCap::Round,
                color,
            );
        }
    }
    canvas(shape)
        .key("dot-field")
        .size(WIDTH, HEIGHT)
        .absolute(0.0, 0.0)
        .a11y_hidden()
}

fn status_text(state: &State, panel: Panel) -> El {
    if let Some(setup) = &state.setup {
        return text(if setup.failed {
            "setup failed"
        } else {
            "setting up"
        })
        .font(TextStyle::new(11.5, 500.0))
        .color(if setup.failed {
            panel.danger.alpha(0.9)
        } else {
            panel.dim
        });
    }
    let tone = status_color(state, panel);
    let active = state.busy() || state.orb.phase == GlyphState::Error;
    text(phase_word(state.orb.phase))
        .font(TextStyle::new(11.5, 500.0))
        .color(if active { tone.alpha(0.9) } else { panel.faint })
}

fn setup_view(setup: &SetupStatus, panel: Panel) -> El {
    let percent = setup.percent.clamp(0.0, 100.0);
    let tone = if setup.failed {
        panel.danger
    } else {
        panel.accent
    };
    col()
        .key("setup-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(14.0)
        .child(mark(panel))
        .child(
            text(if setup.failed {
                "setup hit a snag."
            } else {
                "setting up jen."
            })
            .font(TextStyle::new(54.0, 500.0).tracking(-1.6))
            .color(panel.text),
        )
        .child(
            text(setup.text.clone())
                .wrap()
                .max_w(460.0)
                .font(TextStyle::new(14.5, 400.0))
                .color(panel.dim),
        )
        .child(
            row().w(340.0).h(4.0).radius(2.0).fill(panel.surface).child(
                el().w(340.0 * percent / 100.0)
                    .h(4.0)
                    .radius(2.0)
                    .fill(tone),
            ),
        )
        .child(
            text(if setup.failed {
                "Check the connection, then try again.".to_string()
            } else {
                format!("{percent:.0}% · one-time download")
            })
            .font(mono(9.0, 500.0, 0.4))
            .color(if setup.failed {
                panel.danger
            } else {
                panel.faint
            }),
        )
        .child(
            text("The local model, speech models and runtime are fetched only when missing.")
                .wrap()
                .max_w(440.0)
                .font(mono(8.5, 400.0, 0.2))
                .color(panel.faint),
        )
        .children(setup.failed.then(|| {
            row().w_full().justify_center().child(choice(
                "setup-retry",
                "try again",
                true,
                panel,
                |state| state.retry_setup(),
            ))
        }))
}

fn panel_shell(state: &State, cx: &mut Cx<State>, body: El) -> El {
    let panel = panel(state);
    let blur = crate::glass::active();
    crate::glass::set_dark(panel.dark);
    cx.caption_color(panel.text.alpha(0.75));
    cx.focus_ring(2.0, 2.0, panel.accent.alpha(0.55));
    let insets = cx.chrome_insets();
    // Headless runs report no chrome, but the Windows caption buttons still
    // sit over the top-right of the view. Reserve their width in every build
    // so the custom titlebar controls never land underneath them.
    let trailing = if cfg!(target_os = "windows") {
        insets.trailing.max(138.0)
    } else {
        insets.trailing
    };
    let nav = if state.appearance_page {
        nav_pill("toggle-page", "chat", panel, |state| {
            state.appearance_page = false
        })
    } else {
        nav_pill("toggle-page", "settings", panel, |state| {
            state.appearance_page = true
        })
    };
    let header = row()
        .key("panel-header")
        .w_full()
        .h(64.0)
        .center_y()
        .gap(10.0)
        .window_drag()
        .child(el().w(22.0 + insets.leading))
        .child(mark(panel))
        .child(
            text("jen")
                .font(TextStyle::new(17.0, 600.0).tracking(1.2))
                .color(panel.text),
        )
        .child(
            text("/")
                .font(TextStyle::new(11.0, 400.0))
                .color(panel.faint.alpha(0.6)),
        )
        .child(status_text(state, panel))
        .child(spacer())
        .child(nav)
        .child(el().w(trailing + 16.0))
        .child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(1.0)
                .fill(panel.line_soft),
        );
    let shell = col()
        .key("panel")
        .w_full()
        .h_full()
        .fill(panel.glass)
        .child(dot_field(state, panel))
        .child(header)
        .child(body);
    col()
        .w_full()
        .h_full()
        .fill(if blur {
            Color::TRANSPARENT
        } else {
            panel.glass
        })
        .child(shell)
}

fn suggestion(key: &'static str, prompt: &'static str, panel: Panel) -> El {
    el().key(key)
        .role("button")
        .label(prompt)
        .focusable(true)
        .h(32.0)
        .px(13.0)
        .center()
        .radius(16.0)
        .fill(panel.surface)
        .border(1.0, panel.line_soft)
        .hover(panel.input)
        .child(
            text(prompt)
                .font(TextStyle::new(11.5, 400.0))
                .color(panel.dim),
        )
        .on_press(move |state: &mut State| state.send_text(prompt))
}

fn chat_hero(state: &State, panel: Panel) -> El {
    let active = hero_active(state);
    let hero = if active { state.hero.text() } else { "hey." };
    let mut line = row()
        .key("hero-line")
        .w_full()
        .h(90.0)
        .justify_center()
        .center_y()
        .gap(6.0)
        .child(
            text(hero)
                .font(TextStyle::new(72.0, 500.0).tracking(-2.2))
                .color(panel.text),
        );
    if active {
        line = line.child(
            el().w(3.0)
                .h(56.0)
                .radius(1.5)
                .fill(panel.accent.alpha(0.9)),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(16.0)
        .child(line)
        .child(
            text("I'm Jen. Ask, open, play, or say “Hey Jen”.")
                .wrap()
                .max_w(440.0)
                .font(TextStyle::new(15.0, 400.0))
                .color(panel.dim),
        )
        .child(
            row()
                .gap(8.0)
                .child(suggestion("suggest-notepad", "Open Notepad", panel))
                .child(suggestion("suggest-weather", "Weather in Tokyo", panel)),
        )
}

fn conversation(state: &State, panel: Panel) -> El {
    let mut list = col().w_full().max_w(640.0).pt(12.0).gap(20.0);
    for (index, (who, message)) in state.messages.iter().enumerate() {
        if who == "Jen" {
            list = list.child(
                row()
                    .key(format!("message-{index}"))
                    .w_full()
                    .items_start()
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text("jen")
                                    .font(TextStyle::new(10.0, 500.0))
                                    .color(panel.accent.alpha(0.8)),
                            )
                            .child(
                                text(message.clone())
                                    .wrap()
                                    .font(TextStyle::new(14.5, 400.0).lh(22.0))
                                    .color(panel.text)
                                    .selectable(true),
                            ),
                    ),
            );
        } else {
            list = list.child(
                row()
                    .key(format!("message-{index}"))
                    .w_full()
                    .justify_end()
                    .child(
                        col()
                            .max_w(430.0)
                            .padding(12.0)
                            .radius(18.0)
                            .fill(panel.bubble)
                            .child(
                                text(message.clone())
                                    .wrap()
                                    .font(TextStyle::new(14.0, 400.0).lh(21.0))
                                    .color(panel.text),
                            ),
                    ),
            );
        }
    }
    list
}

fn status_line(state: &State, panel: Panel) -> El {
    let error = state.orb.phase == GlyphState::Error;
    let detail = if state.detail.is_empty() {
        phase_word(state.orb.phase).to_string()
    } else {
        state.detail.clone()
    };
    row().w_full().h(18.0).justify_center().child(
        text(detail)
            .max_w(520.0)
            .truncate()
            .font(TextStyle::new(11.0, 400.0))
            .color(if error { panel.danger } else { panel.dim }),
    )
}

fn dock_item(
    key: &'static str,
    label: &'static str,
    value: &'static str,
    on: bool,
    tone: Color,
    panel: Panel,
    action: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("switch")
        .label(format!("{label}: {value}"))
        .checked(on)
        .focusable(true)
        .h(30.0)
        .px(11.0)
        .center()
        .radius(15.0)
        .fill(panel.surface)
        .border(1.0, panel.line_soft)
        .hover(panel.input)
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(
                    text(label)
                        .font(TextStyle::new(10.0, 400.0))
                        .color(panel.faint),
                )
                .child(
                    text(value)
                        .font(TextStyle::new(10.5, if on { 500.0 } else { 400.0 }))
                        .color(if on { tone } else { panel.faint }),
                ),
        )
        .on_press(move |state: &mut State| {
            action(state);
            state.persist();
            state.publish();
        })
}

fn composer(state: &State, panel: Panel) -> El {
    let busy = state.busy();
    let tone = status_color(state, panel);
    let level = if matches!(
        state.orb.phase,
        GlyphState::Listening | GlyphState::Speaking
    ) {
        state.orb.input_level().clamp(0.0, 1.0)
    } else {
        0.0
    };
    let talk = if busy {
        el().key("cancel-request")
            .role("button")
            .label("Stop")
            .focusable(true)
            .h(40.0)
            .px(13.0)
            .center()
            .radius(20.0)
            .fill(panel.danger.alpha(0.1))
            .border(1.0, panel.danger.alpha(0.24))
            .hover(panel.danger.alpha(0.16))
            .child(
                row()
                    .gap(7.0)
                    .center_y()
                    .child(el().size(7.0, 7.0).radius(2.0).fill(panel.danger))
                    .child(
                        text("stop")
                            .font(TextStyle::new(11.0, 500.0))
                            .color(panel.danger),
                    ),
            )
            .on_press(|state: &mut State| state.cancel())
    } else {
        el().key("listen-request")
            .role("button")
            .label("Talk to Jen")
            .focusable(true)
            .h(40.0)
            .px(13.0)
            .center()
            .radius(20.0)
            .fill(panel.accent.alpha(0.08))
            .border(1.0, panel.accent.alpha(0.16))
            .hover(panel.accent.alpha(0.13))
            .child(
                row()
                    .gap(7.0)
                    .center_y()
                    .child(
                        el().size(14.0, 14.0)
                            .center()
                            .scale(0.96 + 0.08 * level)
                            .child(dot_sphere(state, panel, 14.0, 1.6, 0.9)),
                    )
                    .child(
                        text("talk")
                            .font(TextStyle::new(11.0, 500.0))
                            .color(panel.dim),
                    ),
            )
            .on_press(|state: &mut State| state.submit(true))
    };
    let send = el()
        .key("send-request")
        .role("button")
        .label("Send")
        .focusable(true)
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .fill(panel.accent.alpha(if busy { 0.04 } else { 0.12 }))
        .border(1.0, panel.accent.alpha(if busy { 0.08 } else { 0.2 }))
        .shadow(0.0, 12.0, panel.accent.alpha(if busy { 0.0 } else { 0.14 }))
        .hover(panel.accent.alpha(0.18))
        .child(text("→").font(TextStyle::new(16.0, 500.0)).color(if busy {
            panel.faint.alpha(0.6)
        } else {
            panel.accent
        }))
        .on_press(|state: &mut State| state.submit(false))
        .disabled(busy);
    let field = text_input(&state.input, TextStyle::new(13.5, 400.0))
        .key("assistant-input")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .padding(8.0)
        .fill(Color::TRANSPARENT)
        .color(panel.text)
        .placeholder("ask, open, play…", panel.faint)
        .placeholder_font(TextStyle::new(13.5, 400.0))
        .caret(panel.accent, panel.accent.alpha(0.2))
        .label("Ask Jen")
        .on_edit(|state: &mut State| &mut state.input)
        .on_submit(|state: &mut State, _| state.submit(false));
    let dock = row()
        .gap(6.0)
        .center_y()
        .child(dock_item(
            "wake-enabled",
            "Wake word",
            if state.wake_enabled { "On" } else { "Off" },
            state.wake_enabled,
            tone,
            panel,
            |state| state.set_wake(!state.wake_enabled),
        ))
        .child(dock_item(
            "voice-output",
            "Spoken replies",
            if state.voice_output { "On" } else { "Off" },
            state.voice_output,
            tone,
            panel,
            |state| state.voice_output = !state.voice_output,
        ))
        .child(dock_item(
            "speech-mode",
            "Speech",
            if state.online_speech {
                "Online"
            } else {
                "Local"
            },
            state.online_speech,
            tone,
            panel,
            |state| state.set_online(!state.online_speech),
        ));
    let mut dock_col = col()
        .w_full()
        .max_w(640.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .h(52.0)
                .padding(6.0)
                .gap(6.0)
                .center_y()
                .radius(26.0)
                .fill(panel.input)
                .border(1.0, panel.line_soft)
                .child(talk)
                .child(field)
                .child(send),
        )
        .child(row().w_full().justify_center().child(dock));
    if state.online_speech {
        dock_col = dock_col.child(
            row().w_full().justify_center().child(
                text("online speech · audio goes to google")
                    .font(mono(8.5, 400.0, 0.3))
                    .color(panel.faint),
            ),
        );
    }
    dock_col
}

fn assistant_view(state: &State, cx: &mut Cx<State>) -> El {
    let panel = panel(state);
    if let Some(setup) = &state.setup {
        return panel_shell(
            state,
            cx,
            setup_view(setup, panel)
                .instant_changes()
                .transition(page_transition()),
        );
    }
    let transcript = if state.messages.is_empty() {
        chat_hero(state, panel)
    } else {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(rune::ScrollSpec { stick_bottom: true })
            .child(
                row()
                    .w_full()
                    .justify_center()
                    .child(conversation(state, panel)),
            )
    };
    let active = state.busy() || state.orb.phase == GlyphState::Error || state.active_followup;
    let mut body = col()
        .key("assistant-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(28.0)
        .pt(8.0)
        .pb(16.0)
        .gap(8.0)
        .child(transcript);
    if active {
        body = body.child(status_line(state, panel));
    }
    body = body.child(
        row()
            .w_full()
            .justify_center()
            .child(composer(state, panel)),
    );
    panel_shell(
        state,
        cx,
        body.instant_changes().transition(page_transition()),
    )
}

fn appearance_controls(state: &State, panel: Panel) -> El {
    let mut densities = row().gap(6.0);
    for (cells, label) in [(20, "20"), (28, "28"), (36, "36")] {
        densities = densities.child(choice(
            format!("cells-{cells}"),
            label,
            state.orb.appearance.cells == cells,
            panel,
            move |state| state.orb.appearance.cells = cells,
        ));
    }
    let mut shapes = row().gap(6.0);
    for (shape, label) in [(CellShape::Square, "square"), (CellShape::Round, "round")] {
        shapes = shapes.child(choice(
            format!("cell-{label}"),
            label,
            state.orb.appearance.cell_shape == shape,
            panel,
            move |state| state.orb.appearance.cell_shape = shape,
        ));
    }
    let mut palettes = row().gap(6.0);
    for palette in Palette::ALL {
        palettes = palettes.child(choice(
            format!("palette-{}", palette.label()),
            palette.label(),
            state.orb.appearance.palette == palette,
            panel,
            move |state| state.orb.appearance.palette = palette,
        ));
    }
    let themes = row()
        .gap(6.0)
        .child(choice(
            "theme-dark",
            "dark",
            state.orb.appearance.dark,
            panel,
            |state| state.orb.appearance.dark = true,
        ))
        .child(choice(
            "theme-light",
            "light",
            !state.orb.appearance.dark,
            panel,
            |state| state.orb.appearance.dark = false,
        ));
    let frames = {
        let labels = ["1", "2", "3", "4"];
        let mut frames = row().gap(6.0);
        for count in 1_u8..=4 {
            frames = frames.child(choice(
                format!("wake-frames-{count}"),
                labels[count as usize - 1],
                state.wake_frames == count,
                panel,
                move |state| {
                    state.wake_frames = count;
                    state.arm_wake();
                },
            ));
        }
        frames
    };
    let sensitivity = row()
        .gap(6.0)
        .child(choice(
            "wake-balanced",
            "balanced",
            state.wake_sensitivity == 0,
            panel,
            |state| {
                state.wake_sensitivity = 0;
                state.wake_peak = 0.5;
                state.wake_frame = 0.3;
                state.wake_frames = 2;
                state.arm_wake();
            },
        ))
        .child(choice(
            "wake-sensitive",
            "sensitive",
            state.wake_sensitivity == 1,
            panel,
            |state| {
                state.wake_sensitivity = 1;
                state.wake_peak = 0.35;
                state.wake_frame = 0.2;
                state.wake_frames = 2;
                state.arm_wake();
            },
        ))
        .child(choice(
            "wake-strict",
            "strict",
            state.wake_sensitivity == 2,
            panel,
            |state| {
                state.wake_sensitivity = 2;
                state.wake_peak = 0.65;
                state.wake_frame = 0.45;
                state.wake_frames = 2;
                state.arm_wake();
            },
        ));
    let speech = row()
        .gap(6.0)
        .child(
            choice(
                "speech-local",
                "local",
                !state.online_speech,
                panel,
                |state| state.set_online(false),
            )
            .disabled(state.busy()),
        )
        .child(
            choice(
                "speech-online",
                "online",
                state.online_speech,
                panel,
                |state| state.set_online(true),
            )
            .disabled(state.busy()),
        );
    let mut orb_rows = vec![
        setting("density", densities, panel),
        setting("cells", shapes, panel),
    ];
    orb_rows.extend([
        setting("color", palettes, panel),
        setting("theme", themes, panel),
        setting("orb size", slider(Slider::Diameter, state, panel), panel),
        setting("speed", slider(Slider::Speed, state, panel), panel),
        setting("glow", slider(Slider::Glow, state, panel), panel),
    ]);
    let voice_rows = vec![
        setting("speech", speech, panel),
        setting("end silence", slider(Slider::Silence, state, panel), panel),
        setting(
            "follow-up",
            toggle(
                "followup-enabled",
                "listen after replies",
                state.followup_enabled,
                panel,
                |state| state.followup_enabled = !state.followup_enabled,
            ),
            panel,
        ),
        setting("wait", slider(Slider::Followup, state, panel), panel),
        setting(
            "sounds",
            toggle(
                "feedback",
                "original Jen cues",
                state.audio_feedback,
                panel,
                |state| state.audio_feedback = !state.audio_feedback,
            ),
            panel,
        ),
    ];
    let wake_rows = vec![
        setting(
            "wake",
            toggle(
                "wake-enabled",
                "hey jen",
                state.wake_enabled,
                panel,
                |state| state.set_wake(!state.wake_enabled),
            ),
            panel,
        ),
        setting("sensitivity", sensitivity, panel),
        setting("frames", frames, panel),
        setting("peak", slider(Slider::WakePeak, state, panel), panel),
        setting("support", slider(Slider::WakeFrame, state, panel), panel),
        text(format!(
            "score {:.4} · rms {:.0}",
            state.wake_score, state.wake_rms
        ))
        .font(mono(9.0, 400.0, 0.2))
        .color(panel.faint),
    ];
    let mut shortcut_rows = col().w_full().gap(4.0);
    for shortcut in Shortcut::ALL {
        shortcut_rows = shortcut_rows.child(
            choice(
                format!("shortcut-{}", shortcut.label()),
                shortcut.label(),
                state.shortcut == shortcut,
                panel,
                move |state| {
                    state.shortcut = shortcut;
                    crate::hotkey::set_shortcut(shortcut);
                },
            )
            .w_full(),
        );
    }
    let shortcuts = section(
        "Shortcuts",
        panel,
        vec![
            shortcut_rows,
            text("Global activation shortcut. Takes effect immediately.")
                .wrap()
                .font(mono(8.5, 400.0, 0.2))
                .color(panel.faint),
        ],
    );
    let startup = section(
        "Window",
        panel,
        vec![
            setting(
                "launch",
                toggle(
                    "start-in-tray",
                    "open chat on launch",
                    !state.start_in_tray,
                    panel,
                    |state| state.start_in_tray = !state.start_in_tray,
                ),
                panel,
            ),
            text(
                "Off starts Jen in the tray. Closing the chat returns Jen to the tray either way.",
            )
            .wrap()
            .font(mono(8.5, 400.0, 0.2))
            .color(panel.faint),
        ],
    );
    let preview_rows = vec![
        setting("level", slider(Slider::Level, state, panel), panel),
        setting(
            "simulate",
            toggle(
                "simulate",
                "simulate speech",
                state.orb.simulate,
                panel,
                |state| state.orb.simulate = !state.orb.simulate,
            ),
            panel,
        ),
        setting(
            "motion",
            toggle(
                "motion",
                "animate preview",
                state.orb.animate,
                panel,
                |state| {
                    state.orb.animate = !state.orb.animate;
                    state.animate_preference = state.orb.animate;
                },
            ),
            panel,
        ),
    ];
    col()
        .w_full()
        .gap(18.0)
        .child(startup)
        .child(section("Orb", panel, orb_rows))
        .child(section("Voice", panel, voice_rows))
        .child(section("Wake word", panel, wake_rows))
        .child(shortcuts)
        .child(section("Preview", panel, preview_rows))
}

fn settings_rail(state: &State, panel: Panel) -> El {
    let mut phases = col().w_full().gap(4.0);
    for phase in GlyphState::ALL {
        let selected = state.orb.phase == phase;
        let button = choice(
            format!("phase-{}", phase.label()),
            phase.label(),
            selected,
            panel,
            move |state| state.orb.phase = phase,
        )
        .w_full();
        phases = phases.child(if selected {
            button
        } else {
            button.fill(panel.surface).border(1.0, panel.line_soft)
        });
    }
    col()
        .w_full()
        .gap(4.0)
        .child(
            text("preview")
                .font(mono(8.5, 600.0, 1.2))
                .color(panel.faint),
        )
        .child(phases)
        .child(spacer())
        .child(
            text("desktop orb follows these settings")
                .wrap()
                .font(mono(8.0, 400.0, 0.2))
                .color(panel.faint),
        )
}

fn appearance_view(state: &State, cx: &mut Cx<State>) -> El {
    let panel = panel(state);
    let controls = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .child(appearance_controls(state, panel));
    let panel_column = col()
        .key("settings-page")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .child(
            text("settings")
                .font(TextStyle::new(32.0, 500.0).tracking(-0.6))
                .color(panel.text),
        )
        .child(
            text("the orb, voice, wake, shortcuts and startup.")
                .font(TextStyle::new(13.0, 400.0))
                .color(panel.dim),
        )
        .child(controls);
    let left = col()
        .w(210.0)
        .h_full()
        .padding(14.0)
        .gap(10.0)
        .child(orb_showcase(state, 140.0))
        .child(settings_rail(state, panel));
    let body = row()
        .key("appearance-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(left)
        .child(el().w(1.0).h_full().fill(panel.line_soft))
        .child(panel_column);
    panel_shell(
        state,
        cx,
        body.instant_changes().transition(page_transition()),
    )
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    if state.appearance_page {
        appearance_view(state, cx)
    } else {
        assistant_view(state, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_levels_drive_real_motion_and_stale_audio_is_ignored() -> Result<(), serde_json::Error>
    {
        let mut state = State {
            active_request: Some(3),
            ..State::default()
        };
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":3,"type":"level","level":0.8}"#,
        )?);
        assert!(!state.orb.simulate && state.orb.level == 0.8);
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":2,"type":"level","level":0.1}"#,
        )?);
        assert_eq!(state.orb.level, 0.8);
        Ok(())
    }
    #[test]
    fn old_hide_timer_cannot_dismiss_a_new_activation() {
        let mut state = State::default();
        assert!(!state.hud_active);
        state.show_hud();
        let old_epoch = state.hud_epoch;
        state.show_hud();
        state.finish_hud_if_current(old_epoch);
        assert!(state.hud_active);
        state.finish_hud_if_current(state.hud_epoch);
        assert!(!state.hud_active);
    }
    #[test]
    fn hud_transitions_leave_the_dashboard_preview_settled() {
        let mut state = State::default();
        state.show_hud();
        assert_eq!(state.orb.presence, 1.0);
        state.dismiss_hud();
        assert!(!state.hud_active && !state.hud_dismissing);
    }
    #[test]
    fn stale_wake_events_cannot_start_a_new_turn() -> Result<(), serde_json::Error> {
        let mut state = State {
            wake_enabled: true,
            wake_generation: 4,
            ..State::default()
        };
        state.receive(serde_json::from_str(
            r#"{"version":1,"type":"wake_detected","generation":3}"#,
        )?);
        assert!(!state.wake_pending);
        state.receive(serde_json::from_str(
            r#"{"version":1,"type":"wake_detected","generation":4}"#,
        )?);
        assert!(state.wake_pending);
        assert_eq!(state.orb.phase, GlyphState::Listening);
        state.set_wake(false);
        assert!(!state.wake_pending && !state.wake_enabled);
        Ok(())
    }
    #[test]
    fn wake_detection_stays_idle_until_the_phrase_is_detected() -> Result<(), serde_json::Error> {
        let mut state = State {
            wake_enabled: true,
            wake_generation: 5,
            ..State::default()
        };
        state.receive(serde_json::from_str(
            r#"{"version":1,"type":"wake_ready","generation":5}"#,
        )?);
        assert_eq!(state.orb.phase, GlyphState::Idle);
        assert!(!state.busy());
        Ok(())
    }
    #[test]
    fn real_events_drive_the_orb_and_stale_turns_are_ignored() -> Result<(), serde_json::Error> {
        let mut state = State {
            active_request: Some(7),
            ..State::default()
        };
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":7,"type":"state","phase":"listening","text":"Listening"}"#,
        )?);
        assert_eq!(state.orb.phase, GlyphState::Listening);
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":6,"type":"reply","text":"stale"}"#,
        )?);
        assert!(state.messages.is_empty());
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":7,"type":"reply","text":"Hello","ok":true}"#,
        )?);
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":7,"type":"state","phase":"speaking"}"#,
        )?);
        assert_eq!(state.orb.phase, GlyphState::Speaking);
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":7,"type":"done","ok":true}"#,
        )?);
        assert!(state.active_request.is_none());
        Ok(())
    }
    fn runtime() -> rune::Runtime<State> {
        rune::Runtime::new(
            State::default(),
            view,
            (640.0, 820.0),
            rune::Env::new(true, 1.0),
        )
    }
    #[test]
    fn hero_types_the_action_loop_and_resets_when_idle() {
        let mut hero = Hero::default();
        let mut tx = Tx::default();
        let mut now = 0.0;
        for _ in 0..50 {
            now += 0.1;
            hero.advance(now, true, &mut tx);
        }
        assert_eq!(hero.text(), "open something.");
        hero.advance(now + 0.1, false, &mut tx);
        assert_eq!(hero.text(), "hey.");
    }

    #[test]
    fn setup_progress_drives_the_setup_screen_until_warmup_is_ready() -> Result<(), &'static str> {
        let mut rt = runtime();
        rt.state.receive(
            serde_json::from_str(
                r#"{"version":1,"id":0,"type":"setup","phase":"download","text":"Downloading Qwen 3.5 4B…","percent":42}"#,
            )
            .map_err(|_| "setup event")?,
        );
        rt.frame(0.0);
        assert!(rt.presented("setup-page").is_some());
        assert_eq!(
            rt.state.setup.as_ref().map(|setup| setup.percent),
            Some(42.0)
        );
        rt.state.receive(
            serde_json::from_str(
                r#"{"version":1,"id":0,"type":"warmup","text":"Ready · local processing"}"#,
            )
            .map_err(|_| "warmup event")?,
        );
        assert!(rt.state.setup.is_none());
        Ok(())
    }

    #[test]
    fn idle_after_voice_holds_listening_for_followup() -> Result<(), serde_json::Error> {
        let mut state = State {
            active_request: Some(7),
            last_turn_voice: true,
            followup_enabled: true,
            ..State::default()
        };
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":7,"type":"state","phase":"idle","text":"Ready"}"#,
        )?);
        assert_eq!(state.orb.phase, GlyphState::Listening);
        let mut no_followup = State {
            active_request: Some(8),
            last_turn_voice: true,
            followup_enabled: false,
            ..State::default()
        };
        no_followup.receive(serde_json::from_str(
            r#"{"version":1,"id":8,"type":"state","phase":"idle","text":"Ready"}"#,
        )?);
        assert_eq!(no_followup.orb.phase, GlyphState::Idle);
        Ok(())
    }

    #[test]
    fn startup_warmup_state_stays_idle() -> Result<(), serde_json::Error> {
        let mut state = State::default();
        state.receive(serde_json::from_str(
            r#"{"version":1,"id":0,"type":"state","phase":"thinking","text":"Loading the local model on GPU…"}"#,
        )?);
        assert_eq!(state.orb.phase, GlyphState::Idle);
        Ok(())
    }

    #[test]
    fn panel_tabs_switch_pages() -> Result<(), &'static str> {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.presented("assistant-page").is_some());
        let (x, y) = rt.find("toggle-page").ok_or("Page toggle must exist")?;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.appearance_page);
        assert!(rt.presented("appearance-page").is_some());
        let (x, y) = rt.find("toggle-page").ok_or("Page toggle must exist")?;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.appearance_page);
        assert!(rt.presented("assistant-page").is_some());
        Ok(())
    }

    #[test]
    fn open_chat_toggle_is_in_settings() -> Result<(), &'static str> {
        let mut rt = rune::Runtime::new(
            State::default(),
            view,
            (640.0, 1600.0),
            rune::Env::new(true, 1.0),
        );
        rt.state.appearance_page = true;
        rt.state.start_in_tray = false;
        rt.frame(0.0);
        let (x, y) = rt
            .find("start-in-tray")
            .ok_or("Open chat on launch toggle must exist")?;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.start_in_tray);
        Ok(())
    }

    #[test]
    fn theme_selection_is_persisted() -> Result<(), &'static str> {
        let mut rt = runtime();
        rt.state.appearance_page = true;
        rt.frame(0.0);
        let (x, y) = rt.find("theme-light").ok_or("Light button must exist")?;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.orb.appearance.dark);
        Ok(())
    }
    #[test]
    fn manual_level_adjustment_turns_off_the_fake_voice() {
        let mut state = State::default();
        Slider::Level.set(&mut state, 0.72);
        assert!((state.orb.level - 0.72).abs() < 0.0001 && !state.orb.simulate);
    }
    #[test]
    fn cancelling_a_voice_slider_drag_restores_simulation() -> Result<(), &'static str> {
        let mut rt = rune::Runtime::new(
            State::default(),
            view,
            (640.0, 1200.0),
            rune::Env::new(true, 1.0),
        );
        rt.state.appearance_page = true;
        rt.frame(0.0);
        let (x, y) = rt.find("voice-level").ok_or("Voice slider must exist")?;
        rt.pointer_down(x, y);
        rt.frame(0.0);
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        });
        rt.frame(0.0);
        assert!(rt.state.orb.simulate && (rt.state.orb.level - 0.48).abs() < 0.0001);
        Ok(())
    }
}
