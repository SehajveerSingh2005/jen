//! Liquid light sampled on a fixed matrix. No text, screen capture or fluid solver.
use crate::orb::Orb;

fn smooth(a: f32, b: f32, value: f32) -> f32 {
    let q = ((value - a) / (b - a)).clamp(0.0, 1.0);
    q * q * (3.0 - 2.0 * q)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn hash(x: f32, y: f32, z: f32) -> f32 {
    // Double precision preserves the fractional hash used in the selected mockup.
    let v = (f64::from(x) * 127.1 + f64::from(y) * 311.7 + f64::from(z) * 74.7).sin() * 43758.5453;
    (v - v.floor()) as f32
}
fn noise(x: f32, y: f32, z: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let iz = z.floor();
    let u = smooth(0.0, 1.0, x - ix);
    let v = smooth(0.0, 1.0, y - iy);
    let w = smooth(0.0, 1.0, z - iz);
    let plane = |z| {
        mix(
            mix(hash(ix, iy, z), hash(ix + 1.0, iy, z), u),
            mix(hash(ix, iy + 1.0, z), hash(ix + 1.0, iy + 1.0, z), u),
            v,
        )
    };
    mix(plane(iz), plane(iz + 1.0), w)
}

/// Presence-derived entrance/exit geometry for the ink surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    /// Backing-face scale, from a small pool to the full disc.
    pub face: f32,
    /// Backing-face opacity.
    pub face_alpha: f32,
    /// Radial scatter of a fully unarrived cell, as a fraction of the diameter.
    pub reach: f32,
    /// Upward lift of a fully unarrived cell, as a fraction of the diameter.
    pub lift: f32,
}

/// Map the orb's linear presence to eased entrance/exit geometry. Generated
/// purely from state so snapshots and every frame remain deterministic.
pub fn reveal(orb: &Orb) -> Reveal {
    let p = if orb.animate {
        orb.presence.clamp(0.0, 1.0)
    } else {
        orb.presence_target.clamp(0.0, 1.0)
    };
    // The particles arrive first; the dark pool spreads under them late, so
    // the entrance reads as ink condensing rather than a disc fading in.
    Reveal {
        face: 0.30 + 0.70 * smooth(0.10, 0.86, p),
        face_alpha: smooth(0.22, 0.90, p),
        reach: 0.14 * (1.0 - p).powf(1.2),
        lift: 0.06 * (1.0 - p).powf(1.2),
    }
}

/// Staggered arrival of one matrix cell. Outer cells surface first, then the
/// field fills inward; reversing presence evaporates the core first while the
/// rim lingers. `x` and `y` are the cell's target coordinates in `-1..=1`.
pub fn cell_arrival(column: usize, row: usize, x: f32, y: f32, p: f32) -> f32 {
    let grain = hash(column as f32, row as f32, 3.0);
    let radius = x.hypot(y).clamp(0.0, 1.0);
    let delay = 0.55 * grain + 0.35 * (1.0 - radius);
    let start = delay * 0.45;
    smooth(0.0, 1.0, ((p - start) / 0.55).clamp(0.0, 1.0))
}

/// Unit direction a cell drifts along while it condenses or evaporates:
/// radially outward from the core, twisted into a slow liquid spiral.
pub fn cell_drift(column: usize, row: usize, x: f32, y: f32) -> [f32; 2] {
    let radius = x.hypot(y);
    let angle = if radius > 0.0001 {
        y.atan2(x)
    } else {
        hash(column as f32, row as f32, 9.1) * std::f32::consts::TAU
    };
    let spin = 0.55 + (hash(column as f32, row as f32, 17.0) - 0.5) * 0.9;
    let (sin, cos) = spin.sin_cos();
    [
        angle.cos() * cos - angle.sin() * sin,
        angle.cos() * sin + angle.sin() * cos,
    ]
}

/// Deterministic off-axis scatter in `-spread..=spread`, breaking the cloud out
/// of a perfect ring while it condenses.
pub fn cell_jitter(column: usize, row: usize, spread: f32) -> [f32; 2] {
    [
        (hash(column as f32, row as f32, 21.0) - 0.5) * 2.0 * spread,
        (hash(column as f32, row as f32, 22.0) - 0.5) * 2.0 * spread,
    ]
}

pub struct InkMotion {
    flow: f32,
    weights: [f32; 5],
    level: f32,
    time: f32,
}
impl InkMotion {
    pub fn new(orb: &Orb) -> Self {
        Self {
            flow: orb.flow_time as f32,
            weights: orb.weights(),
            level: orb.visual_level(),
            time: orb.time as f32,
        }
    }
    /// Cell coordinates span -1..1; the sampled field is fixed, while entry/exit
    /// displaces the cells that read it.
    pub fn luminance(&self, x: f32, y: f32) -> f32 {
        let w = self.weights;
        let t = self.flow;
        let radius = x.hypot(y);
        if radius >= 1.0 {
            return 0.0;
        }
        // The whole fluid is advected, not just highlighted: listening and
        // speaking displace the sample field along a travelling radial wave.
        // Thinking is a slow contraction and release towards the centre, not a
        // body rotation — rotating the whole field read as an abrupt spin when
        // the state changed. There is no additive "ripple" layer on top.
        let dir = if radius > 1e-4 {
            (x / radius, y / radius)
        } else {
            (0.0, 0.0)
        };
        let inward = (radius * 18.0 + self.time * 5.5).sin();
        let outward = (radius * 18.0 - self.time * 6.5).sin();
        let ripple = w[1] * inward * (0.025 + self.level * 0.22)
            + w[3] * outward * (0.025 + self.level * 0.24);
        // A small, slow breathing of the thinking field plus a centre-weighted
        // shimmer. No angular motion means state changes never look like the
        // orb is being spun by a handle.
        let pulse = w[2] * (0.024 + 0.012 * (self.time * 1.6).sin());
        let focus = w[2] * (1.0 - radius).powi(2) * (self.time * 2.4).sin() * 0.012;
        let breathe = w[4] * (self.time * 1.5).sin() * 0.012;
        let x = x * (1.0 + pulse + focus + breathe) + dir.0 * ripple;
        let y = y * (1.0 + pulse + focus + breathe) + dir.1 * ripple;
        let x = x + (t * 0.9).sin() * 0.12;
        let y = y + (t * 0.73 + 0.5).cos() * 0.12;
        let warp = 2.2;
        let qx = noise(x * 1.6 + 3.7, y * 1.6 - 1.2, t * 0.3);
        let qy = noise(x * 1.6 - 8.1, y * 1.6 + 6.4, t * 0.3 + 8.0);
        let px = x * 2.3 + warp * (qx - 0.5);
        let py = y * 2.3 + warp * (qy - 0.5);
        let field = 0.72 * noise(px + 1.1, py + 4.8, t * 0.42)
            + 0.28 * noise(px * 2.1 - 3.0, py * 2.1 + 7.0, t * 0.55 + 13.0);
        let energy = w[0] * 0.85
            + w[1] * (1.10 + self.level * 0.30)
            + w[2] * 1.20
            + w[3] * (1.18 + self.level * 0.45)
            + w[4] * 0.9;
        let edge = ((1.0 - radius) * 9.0).clamp(0.0, 1.0);
        let light = (smooth(0.38, 0.64, field) * energy * 1.6 * edge).clamp(0.0, 1.0);
        // Values are sRGB luminance, converted by the renderer before painting.
        (22.0 + 233.0 * light.powf(0.64)) / 255.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orb::GlyphState;

    fn frame(orb: &Orb) -> Vec<f32> {
        let motion = InkMotion::new(orb);
        (0..28)
            .flat_map(|y| (0..28).map(move |x| (x, y)))
            .map(|(x, y)| {
                motion.luminance((x as f32 + 0.5) / 14.0 - 1.0, (y as f32 + 0.5) / 14.0 - 1.0)
            })
            .collect()
    }
    #[test]
    fn every_state_remains_bounded_and_visible() {
        for phase in GlyphState::ALL {
            let pixels = frame(&Orb {
                phase,
                animate: false,
                ..Orb::default()
            });
            assert!(
                pixels
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            );
            assert!(pixels.iter().filter(|v| **v > 0.7).count() > 20);
        }
    }
    #[test]
    fn presence_drives_a_full_condense_and_evaporate_cycle() {
        let orb = |presence| Orb {
            presence,
            ..Orb::default()
        };
        let hidden = reveal(&orb(0.0));
        let shown = reveal(&orb(1.0));
        assert_eq!(
            (hidden.face_alpha, shown.face_alpha, shown.reach, shown.lift),
            (0.0, 1.0, 0.0, 0.0)
        );
        assert!(hidden.face < shown.face && hidden.reach > 0.0 && hidden.lift > 0.0);
        let sample = |p: f32| {
            let mut orb = orb(p);
            orb.animate = false;
            reveal(&orb)
        };
        assert_eq!(sample(1.0).face_alpha, 1.0);
    }
    #[test]
    fn cell_arrival_staggers_and_completes_with_presence() {
        let columns = 28;
        let radius = 0.9;
        let p = 0.5;
        let arrivals: Vec<_> = (0..columns)
            .map(|i| {
                let x = (i as f32 / columns as f32) * 2.0 - 1.0;
                cell_arrival(i, i % 7, x, radius, p)
            })
            .collect();
        assert!(arrivals.iter().all(|q| (0.0..=1.0).contains(q)));
        assert!(
            arrivals.iter().any(|q| *q < 0.55) && arrivals.iter().any(|q| *q > 0.8),
            "cells should not arrive in lockstep: {arrivals:?}"
        );
        assert!((0..columns).all(|i| {
            let x = (i as f32 / columns as f32) * 2.0 - 1.0;
            cell_arrival(i, i % 7, x, radius, 0.0) == 0.0
                && cell_arrival(i, i % 7, x, radius, 1.0) == 1.0
        }));
    }
    #[test]
    fn listening_thinking_and_speaking_draw_different_liquid() {
        let frame = |phase| {
            frame(&Orb {
                phase,
                animate: false,
                simulate: false,
                level: 0.5,
                time: 1.0,
                ..Orb::default()
            })
        };
        let listening = frame(GlyphState::Listening);
        let thinking = frame(GlyphState::Thinking);
        let speaking = frame(GlyphState::Speaking);
        assert_ne!(listening, thinking);
        assert_ne!(thinking, speaking);
        assert_ne!(listening, speaking);
    }
    #[test]
    fn voice_changes_the_liquid_without_moving_the_matrix() {
        let mut orb = Orb {
            phase: GlyphState::Speaking,
            animate: false,
            simulate: false,
            time: 1.5,
            level: 0.0,
            ..Orb::default()
        };
        let quiet = frame(&orb);
        orb.level = 1.0;
        assert!(
            quiet
                .iter()
                .zip(frame(&orb))
                .filter(|(a, b)| (*a - *b).abs() > 0.1)
                .count()
                > 50
        );
    }
    #[test]
    fn thinking_and_speaking_move_faster_than_idle() {
        let resting = Orb {
            animate: false,
            ..Orb::default()
        }
        .flow_rate();
        for phase in [
            GlyphState::Thinking,
            GlyphState::Speaking,
            GlyphState::Listening,
        ] {
            assert!(
                Orb {
                    phase,
                    animate: false,
                    ..Orb::default()
                }
                .flow_rate()
                    > resting * 2.0
            );
        }
    }
    #[test]
    fn hidden_views_freeze_the_liquid_clock() {
        let mut orb = Orb {
            visible: false,
            ..Orb::default()
        };
        let before = orb.flow_time;
        orb.advance(100.0);
        assert_eq!(orb.flow_time, before);
    }
    #[test]
    fn state_ripples_advect_the_fluid_with_a_frozen_flow_clock() {
        let mut orb = Orb {
            phase: GlyphState::Listening,
            animate: false,
            simulate: false,
            level: 0.8,
            time: 1.0,
            flow_time: 520.0,
            ..Orb::default()
        };
        let before = frame(&orb);
        orb.time = 1.35;
        let after = frame(&orb);
        let changed = before
            .iter()
            .zip(after)
            .filter(|(a, b)| (*a - *b).abs() > 0.05)
            .count();
        assert!(
            changed > 40,
            "state wave did not move the fluid: {changed} cells changed"
        );
        assert_eq!(orb.flow_time, 520.0);
    }
    #[test]
    fn active_states_sustain_more_visible_change_than_resting() {
        let activity = |phase: GlyphState| {
            let mut orb = Orb {
                phase,
                simulate: false,
                level: 0.5,
                smoothed_level: 0.5,
                ..Orb::default()
            };
            orb.weights = [0.0; 5];
            orb.weights[phase as usize] = 1.0;
            orb.advance(0.0);
            let mut previous = frame(&orb);
            let mut change = 0.0;
            for i in 1..=90 {
                if orb.advance(i as f64 / 30.0) {
                    let current = frame(&orb);
                    change += previous
                        .iter()
                        .zip(&current)
                        .map(|(a, b)| (a - b).abs())
                        .sum::<f32>();
                    previous = current;
                }
            }
            change
        };
        let idle = activity(GlyphState::Idle);
        assert!(activity(GlyphState::Listening) > idle * 2.0);
        assert!(activity(GlyphState::Speaking) > idle * 2.0);
    }
}
