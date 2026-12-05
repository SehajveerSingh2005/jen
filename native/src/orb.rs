//! Deterministic visual state and voice envelope, independent of Rune and audio capture.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualStyle {
    #[default]
    LiquidInk,
    Ascii,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellShape {
    #[default]
    Square,
    Round,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum GlyphState {
    #[default]
    Idle,
    Listening,
    Thinking,
    Speaking,
    Error,
}

impl GlyphState {
    pub const ALL: [Self; 5] = [
        Self::Idle,
        Self::Listening,
        Self::Thinking,
        Self::Speaking,
        Self::Error,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Resting",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Speaking => "Speaking",
            Self::Error => "Attention",
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Charset {
    #[default]
    Classic,
    Dense,
    Binary,
}
impl Charset {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Dense => "Dense",
            Self::Binary => "Binary",
        }
    }
    fn ramp(self) -> &'static [u8] {
        match self {
            Self::Classic => b" .:-=+*#%@",
            Self::Dense => {
                b" .'`^\",:;Il!i><~+_-?][}{1)(|\\/*tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$"
            }
            Self::Binary => b"01",
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Palette {
    #[default]
    Ice,
    Amber,
    Mint,
    Lilac,
    Graphite,
}
impl Palette {
    pub const ALL: [Self; 5] = [
        Self::Ice,
        Self::Amber,
        Self::Mint,
        Self::Lilac,
        Self::Graphite,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ice => "Ice",
            Self::Amber => "Amber",
            Self::Mint => "Mint",
            Self::Lilac => "Lilac",
            Self::Graphite => "Graphite",
        }
    }
    pub const fn rgb(self, dark: bool) -> u32 {
        match (self, dark) {
            (Self::Ice, true) => 0xa3d6ff,
            (Self::Ice, false) => 0x195b91,
            (Self::Amber, true) => 0xffc775,
            (Self::Amber, false) => 0x975700,
            (Self::Mint, true) => 0x93f0ca,
            (Self::Mint, false) => 0x0b7652,
            (Self::Lilac, true) => 0xc9b6ff,
            (Self::Lilac, false) => 0x5a3dc2,
            (Self::Graphite, true) => 0xeceff3,
            (Self::Graphite, false) => 0x1a1d23,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub style: VisualStyle,
    pub cells: u8,
    pub cell_shape: CellShape,
    pub charset: Charset,
    pub palette: Palette,
    pub char_size: f32,
    pub diameter: f32,
    pub speed: f32,
    pub glow: f32,
    pub dark: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            style: VisualStyle::LiquidInk,
            cells: 28,
            cell_shape: CellShape::Square,
            charset: Charset::Classic,
            palette: Palette::Graphite,
            char_size: 7.0,
            diameter: 140.0,
            speed: 1.0,
            glow: 0.5,
            dark: true,
        }
    }
}
impl Appearance {
    pub fn normalized(self) -> Self {
        Self {
            style: VisualStyle::LiquidInk,
            cells: self.cells.clamp(20, 36),
            char_size: finite(self.char_size, 7.0, 7.0, 14.0).round(),
            diameter: finite(self.diameter, 230.0, 80.0, 280.0),
            speed: finite(self.speed, 1.0, 0.3, 2.0),
            glow: finite(self.glow, 0.5, 0.0, 1.0),
            ..self
        }
    }
}
fn finite(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Orb {
    pub phase: GlyphState,
    pub time: f64,
    /// Integrated flow time avoids a phase jump when the state's speed changes.
    pub flow_time: f64,
    pub visible: bool,
    pub animate: bool,
    /// Entry/exit presence in `0..=1`. Rendering derives the condense and
    /// evaporate motion from this, so the overlay never pops on or off.
    pub presence: f32,
    pub presence_target: f32,
    pub appearance: Appearance,
    /// Real microphone/TTS adapters can supply this when simulation is off.
    pub level: f32,
    pub simulate: bool,
    pub smoothed_level: f32,
    pub(crate) clock: Option<f64>,
    pub(crate) weights: [f32; 5],
}
impl Default for Orb {
    fn default() -> Self {
        Self {
            phase: GlyphState::Idle,
            time: 0.0,
            flow_time: 2.8,
            visible: true,
            animate: true,
            presence: 1.0,
            presence_target: 1.0,
            appearance: Appearance::default(),
            level: 0.48,
            simulate: true,
            smoothed_level: 0.0,
            clock: None,
            weights: [1.0, 0.0, 0.0, 0.0, 0.0],
        }
    }
}
impl Orb {
    /// How long the ink takes to condense after the overlay becomes visible.
    pub const ENTER_SECONDS: f64 = 0.62;
    /// How long the ink takes to evaporate before the overlay is hidden.
    pub const EXIT_SECONDS: f64 = 0.46;

    /// Transfer controls without resetting a surface's clock, visibility or transition.
    pub fn apply_controls(&mut self, source: &Self) {
        self.phase = source.phase;
        self.appearance = source.appearance.normalized();
        self.level = finite(source.level, 0.0, 0.0, 1.0);
        self.simulate = source.simulate;
        self.animate = source.animate;
    }
    /// Begin (or resume) the condense entrance. A surface that was fully hidden
    /// starts from nothing; one caught mid-exit keeps its current presence.
    pub fn enter(&mut self) {
        if !self.visible {
            // A hidden surface may not have polled since its last exit; start the
            // entrance from a fresh clock instead of inheriting that elapsed time.
            self.presence = 0.0;
            self.clock = None;
        }
        self.visible = true;
        self.presence_target = 1.0;
        if !self.animate {
            self.presence = 1.0;
        }
    }
    /// Start evaporating. The surface stays visible so frames keep arriving
    /// until the caller hides it after [`Self::EXIT_SECONDS`].
    pub fn dismiss(&mut self) {
        self.presence_target = 0.0;
        if !self.animate {
            self.presence = 0.0;
        }
    }
    /// Snap back to an unwatched state after the platform window has been hidden.
    pub fn snap_hidden(&mut self) {
        self.visible = false;
        self.presence = 0.0;
        self.presence_target = 0.0;
        self.clock = None;
    }
    pub fn transitioning(&self) -> bool {
        self.animate && (self.presence - self.presence_target).abs() > 0.0001
    }
    pub fn fps(&self) -> f64 {
        if self.transitioning() {
            60.0
        } else if self.phase == GlyphState::Idle {
            12.0
        } else {
            30.0
        }
    }
    pub fn advance(&mut self, clock: f64) -> bool {
        if !self.visible || !self.animate {
            self.clock = None;
            return false;
        }
        let previous = self.clock.unwrap_or(clock);
        if self.clock.is_some() && clock - previous < 1.0 / self.fps() - 0.0001 {
            return false;
        }
        self.clock = Some(clock);
        let dt = (clock - previous).clamp(0.0, 0.2) as f32;
        if self.presence != self.presence_target {
            let seconds = if self.presence_target > self.presence {
                Self::ENTER_SECONDS
            } else {
                Self::EXIT_SECONDS
            };
            let step = (f64::from(dt) / seconds) as f32;
            let delta = self.presence_target - self.presence;
            self.presence = if delta.abs() <= step {
                self.presence_target
            } else {
                self.presence + step.copysign(delta)
            };
        }
        self.time += f64::from(dt * self.appearance.speed);
        let blend = 1.0 - (-dt / 0.13).exp();
        for (i, weight) in self.weights.iter_mut().enumerate() {
            let target = f32::from(i == self.phase as usize);
            *weight += (target - *weight) * blend;
        }
        let target = self.input_level();
        self.smoothed_level += (target - self.smoothed_level) * (1.0 - (-dt / 0.065).exp());
        self.flow_time += f64::from(dt * self.appearance.speed * self.flow_rate());
        true
    }
    pub fn flow_rate(&self) -> f32 {
        let w = self.weights();
        let level = self.visual_level();
        w[0] * 0.28
            + w[1] * (2.4 + level * 0.8)
            + w[2] * 0.9
            + w[3] * (3.0 + level * 1.2)
            + w[4] * 0.45
    }
    pub fn visual_level(&self) -> f32 {
        if self.animate {
            self.smoothed_level
        } else {
            self.input_level()
        }
    }
    pub fn input_level(&self) -> f32 {
        if !matches!(self.phase, GlyphState::Listening | GlyphState::Speaking) {
            return 0.0;
        }
        if self.simulate {
            speech_envelope(self.time as f32)
        } else {
            finite(self.level, 0.0, 0.0, 1.0)
        }
    }
    pub(crate) fn weights(&self) -> [f32; 5] {
        if self.animate {
            self.weights
        } else {
            let mut w = [0.0; 5];
            w[self.phase as usize] = 1.0;
            w
        }
    }
}

pub fn speech_envelope(t: f32) -> f32 {
    let phrase = (f32::sin(t * 0.7) + 1.0) * 0.5;
    let syllable = f32::sin(t * 6.2).max(0.0) * 0.7 + f32::sin(t * 9.1 + 1.0).max(0.0) * 0.3;
    (phrase * syllable).clamp(0.0, 1.0)
}

pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub cell_width: f32,
    pub line_height: f32,
}
impl Grid {
    pub fn new(diameter: f32, cell_width: f32, line_height: f32) -> Self {
        // Odd counts keep an actual character at the exact centre at every size.
        let odd = |count: f32| ((count.floor() as usize).clamp(3, 101) / 2) * 2 + 1;
        Self {
            columns: odd(diameter / cell_width),
            rows: odd(diameter / line_height),
            cell_width,
            line_height,
        }
    }
}

pub struct Frame {
    pub characters: String,
    /// Quantized per-character opacity; including line breaks so offsets match UTF-8 bytes.
    pub opacity: Vec<u8>,
}

fn noise(x: u32, y: u32, tick: u32) -> u32 {
    let v = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ tick.wrapping_mul(83_492_791);
    v ^ (v >> 13)
}

pub fn sample(orb: &Orb, grid: &Grid) -> Frame {
    let settings = orb.appearance.normalized();
    let ramp = settings.charset.ramp();
    let t = orb.time as f32;
    let w = orb.weights();
    let level = if orb.animate {
        orb.smoothed_level
    } else {
        orb.input_level()
    };
    let breath = 1.0 + w[0] * (t * 1.1).sin() * 0.016 + w[3] * level * (t * 4.0).sin() * 0.012;
    let radius = settings.diameter * 0.48 * breath;
    let mut frame = Frame {
        characters: String::with_capacity((grid.columns + 1) * grid.rows),
        opacity: Vec::with_capacity((grid.columns + 1) * grid.rows),
    };
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let x = (column as f32 - (grid.columns - 1) as f32 * 0.5) * grid.cell_width / radius;
            let y = (row as f32 - (grid.rows - 1) as f32 * 0.5) * grid.line_height / radius;
            let rr = x * x + y * y;
            let (character, opacity) = if rr >= 1.0 {
                (b' ', 0)
            } else {
                let z = (1.0 - rr).sqrt();
                let rad = rr.sqrt();
                let a = x.atan2(z) + t * 0.14;
                let b = y.asin();
                let band = (b * 22.0 + a * 6.0 + (a * 8.0 + t * 0.5).sin() * 0.75).sin();
                let grain = (a * 17.0 - b * 9.0).sin() * (b * 19.0 + a * 6.0).cos() * 0.06;
                let light = (-x * 0.38 - y * 0.38 + z * 0.72).max(0.0);
                let scan = (y * 7.0 - t * 2.8).sin().max(0.0).powi(10);
                let wave = w[0] * (t * 1.1).sin() * 0.025
                    + w[1] * (rad * 23.0 + t * 3.2).sin() * (0.025 + level * 0.22)
                    + w[3] * (rad * 23.0 - t * 4.8).sin() * (0.025 + level * 0.28)
                    + w[2] * scan * 0.27
                    + w[4] * (y * 12.0).sin() * 0.08;
                let value = ((0.09 + light * 0.63 + band * 0.10 + grain + wave) * z.powf(0.32))
                    .clamp(0.0, 0.999);
                let hash = noise(column as u32, row as u32, (t * 4.0) as u32);
                let mut index = (value * ramp.len() as f32) as usize;
                if settings.charset == Charset::Binary {
                    index = (hash & 1) as usize;
                } else if w[2] * scan > 0.48 {
                    index = (hash as usize % (ramp.len() - 1)) + 1;
                }
                let alpha = ((0.10 + value * 0.90) * (z * 3.5).min(1.0)).clamp(0.0, 1.0);
                (ramp[index], (alpha * 15.0).round() as u8)
            };
            frame.characters.push(character as char);
            frame.opacity.push(opacity);
        }
        if row + 1 < grid.rows {
            frame.characters.push('\n');
            frame.opacity.push(0);
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary_surface_contains_only_bits_and_spacing() {
        let orb = Orb {
            appearance: Appearance {
                charset: Charset::Binary,
                ..Appearance::default()
            },
            ..Orb::default()
        };
        assert!(
            sample(&orb, &Grid::new(230.0, 4.2, 7.14))
                .characters
                .bytes()
                .all(|c| matches!(c, b'0' | b'1' | b' ' | b'\n'))
        );
    }
    #[test]
    fn dense_surface_has_letters_while_classic_is_punctuation() {
        let mut orb = Orb::default();
        let grid = Grid::new(230.0, 4.2, 7.14);
        let classic = sample(&orb, &grid).characters;
        orb.appearance.charset = Charset::Dense;
        assert!(
            !classic.bytes().any(|c| c.is_ascii_alphabetic())
                && sample(&orb, &grid)
                    .characters
                    .bytes()
                    .any(|c| c.is_ascii_alphabetic())
        );
    }
    #[test]
    fn every_grid_has_an_exact_center_cell() {
        assert!((7..=14).all(|size| {
            let g = Grid::new(230.0, size as f32 * 0.6, size as f32 * 1.02);
            g.rows % 2 == 1 && g.columns % 2 == 1
        }));
    }
    #[test]
    fn opacity_offsets_cover_the_complete_text_buffer() {
        let f = sample(&Orb::default(), &Grid::new(230.0, 4.2, 7.14));
        assert_eq!(f.characters.len(), f.opacity.len());
    }
    #[test]
    fn control_updates_keep_the_overlay_clock_and_visibility() {
        let mut overlay = Orb {
            time: 23.0,
            visible: false,
            ..Orb::default()
        };
        let source = Orb {
            phase: GlyphState::Speaking,
            appearance: Appearance {
                charset: Charset::Binary,
                ..Appearance::default()
            },
            ..Orb::default()
        };
        overlay.apply_controls(&source);
        assert_eq!(
            (
                overlay.time,
                overlay.visible,
                overlay.phase,
                overlay.appearance.charset
            ),
            (23.0, false, GlyphState::Speaking, Charset::Binary)
        );
    }
    #[test]
    fn entry_condenses_and_exit_evaporates_without_a_pop() {
        let mut orb = Orb {
            visible: false,
            presence: 0.0,
            presence_target: 0.0,
            ..Orb::default()
        };
        orb.enter();
        assert!(orb.visible && orb.presence == 0.0 && orb.transitioning());
        assert_eq!(orb.fps(), 60.0);
        let mut clock = 0.0;
        orb.advance(clock);
        while orb.transitioning() {
            clock += 1.0 / 60.0;
            orb.advance(clock);
            assert!(clock < 2.0, "entry did not settle");
        }
        assert_eq!(orb.presence, 1.0);
        orb.dismiss();
        assert!(orb.visible && orb.transitioning());
        while orb.transitioning() {
            clock += 1.0 / 60.0;
            orb.advance(clock);
            assert!(clock < 4.0, "exit did not settle");
        }
        assert_eq!(orb.presence, 0.0);
        assert!(orb.visible, "the caller hides the surface after the exit");
        orb.snap_hidden();
        assert!(!orb.visible && orb.presence == 0.0);
    }
    #[test]
    fn reentering_mid_exit_reverses_from_the_current_presence() {
        let mut orb = Orb {
            visible: true,
            presence: 0.4,
            presence_target: 0.0,
            ..Orb::default()
        };
        orb.enter();
        assert_eq!((orb.presence, orb.presence_target), (0.4, 1.0));
    }
    #[test]
    fn re_showing_after_a_hidden_gap_does_not_skip_the_entrance() {
        let mut orb = Orb {
            visible: false,
            ..Orb::default()
        };
        orb.advance(10.0);
        orb.enter();
        assert!(orb.clock.is_none());
        orb.advance(500.0);
        assert_eq!(
            orb.presence, 0.0,
            "the first visible frame starts the clock"
        );
        orb.advance(500.0 + 1.0 / 60.0);
        assert!(orb.presence > 0.0 && orb.presence < 0.1);
    }
    #[test]
    fn transition_state_is_not_copied_between_surfaces() {
        let mut overlay = Orb {
            presence: 0.35,
            presence_target: 0.0,
            visible: true,
            ..Orb::default()
        };
        overlay.apply_controls(&Orb::default());
        assert_eq!((overlay.presence, overlay.presence_target), (0.35, 0.0));
    }
    #[test]
    fn manual_voice_level_changes_listening_ripples() {
        let mut orb = Orb {
            phase: GlyphState::Listening,
            animate: false,
            simulate: false,
            level: 0.0,
            ..Orb::default()
        };
        let grid = Grid::new(230.0, 4.2, 7.14);
        let quiet = sample(&orb, &grid).characters;
        orb.level = 1.0;
        assert_ne!(quiet, sample(&orb, &grid).characters);
    }
    #[test]
    fn invalid_sizes_are_bounded_before_sampling() {
        let a = Appearance {
            diameter: f32::INFINITY,
            char_size: f32::NAN,
            speed: -5.0,
            glow: 9.0,
            ..Appearance::default()
        }
        .normalized();
        assert_eq!(
            (a.diameter, a.char_size, a.speed, a.glow),
            (230.0, 7.0, 0.3, 1.0)
        );
    }
    #[test]
    fn appearance_is_liquid_ink_and_allows_small_orbs() {
        let a = Appearance {
            style: VisualStyle::Ascii,
            diameter: 10.0,
            ..Appearance::default()
        }
        .normalized();
        assert_eq!(a.style, VisualStyle::LiquidInk);
        assert_eq!(a.diameter, 80.0);
    }
}
