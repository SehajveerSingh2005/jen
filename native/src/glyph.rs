//! Native liquid matrix rendering, plus the earlier optional ASCII direction.
use crate::ink::{InkMotion, cell_arrival, cell_drift, cell_jitter, reveal};
use crate::orb::{CellShape, Grid, VisualStyle, sample};
pub use crate::orb::{GlyphState, Orb};
use rune::{
    Color, Cx, El, LineCap, Shape, Span, Tx, canvas, col, el, text,
    tok::{Family, TextStyle},
};
use std::time::Duration;

pub fn rgb(value: u32) -> Color {
    let channel =
        |shift: u32| rune::color::srgb_decode(((value >> shift) & 255_u32) as f32 / 255.0);
    Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

pub fn poll(orb: &mut Orb, clock: f64, tx: &mut Tx) -> bool {
    if !orb.visible || !orb.animate {
        return orb.advance(clock);
    }
    tx.wake_after(Duration::from_secs_f64(1.0 / orb.fps()));
    orb.advance(clock)
}

pub fn color(orb: &Orb) -> Color {
    if orb.phase == GlyphState::Error {
        rgb(0xff7a5c)
    } else {
        rgb(orb.appearance.palette.rgb(orb.appearance.dark))
    }
}

/// State accent blended through the same weights as the motion. The liquid
/// face is always dark, while the ASCII surface follows the UI theme.
pub fn state_color(orb: &Orb, dark_surface: bool) -> Color {
    // Idle and listening share the chosen palette (Graphite by default):
    // listening is expressed by the fluid's inward motion, not a hue swap.
    // Thinking, speaking and attention keep vivid, unmistakable accents.
    let idle = rgb(orb.appearance.palette.rgb(dark_surface));
    let colors = if dark_surface {
        [
            idle,
            idle,          // listening: the palette itself
            rgb(0x2dd4ff), // thinking: electric cyan
            rgb(0x5ef2c5), // speaking: vivid mint
            rgb(0xff7a5c), // attention: vivid coral
        ]
    } else {
        [idle, idle, rgb(0x0077b6), rgb(0x0a8f63), rgb(0xb83c00)]
    };
    let weights = orb.weights();
    let mut mixed = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    for (color, weight) in colors.iter().zip(weights) {
        mixed.r += color.r * weight;
        mixed.g += color.g * weight;
        mixed.b += color.b * weight;
    }
    mixed
}

pub fn draw(orb: &Orb) -> El {
    if orb.appearance.style == VisualStyle::LiquidInk {
        return draw_ink(orb);
    }
    let appearance = orb.appearance.normalized();
    let color = state_color(orb, appearance.dark);
    let side = appearance.diameter + 40.0;
    let presence = reveal(orb);
    let diameter = appearance.diameter * 1.10;
    let inset = (side - diameter) * 0.5;
    let font = TextStyle::new(appearance.char_size, 400.0)
        .family(Family::SystemMono)
        .lh(appearance.char_size * 1.02);
    let cell_width = rune::text::advance("M", font).max(1.0);
    let grid = Grid::new(appearance.diameter, cell_width, font.line_height);
    let frame = sample(orb, &grid);
    // Measure a stable line-box template rather than each changing ASCII frame.
    let template = std::iter::repeat_n("M", grid.rows)
        .collect::<Vec<_>>()
        .join("\n");
    let (_, height) = rune::text::measure(&template, &[], font, None);
    let width = grid.columns as f32 * cell_width;
    let mut spans = Vec::new();
    let mut start = 0;
    for end in 1..=frame.opacity.len() {
        if end == frame.opacity.len() || frame.opacity[end] != frame.opacity[start] {
            let alpha = (f32::from(frame.opacity[start]) / 15.0).powf(0.65);
            spans.push(Span::new(start, end).color(color.alpha(alpha)));
            start = end;
        }
    }
    let core = if appearance.dark {
        rgb(0x050b12)
    } else {
        rgb(0xe6edf4)
    };
    el().key("glyph")
        .size(side, side)
        .role("img")
        .label(format!(
            "Jen: {}, {} characters",
            orb.phase.label(),
            appearance.charset.label()
        ))
        // The character sphere condenses with a slight spiral rather than
        // fading flat; the liquid matrix below gets per-cell motion instead.
        .opacity(presence.face_alpha)
        .scale(0.62 + 0.38 * presence.face)
        .rotate((1.0 - presence.face) * -0.28)
        .child(
            el().key("smoked-glass")
                .size(diameter, diameter)
                .absolute(inset, inset)
                .radius(diameter * 0.5)
                // Keep detailed wallpapers out of the glyph field, then dissolve the
                // backing into the desktop rather than outlining a hard black disc.
                .radial_gradient(
                    [0.5, 0.5],
                    diameter * 0.5,
                    [
                        (0.0, core),
                        (0.72, core),
                        (0.85, core.alpha(0.99)),
                        (0.91, core.alpha(0.95)),
                        (0.96, core.alpha(0.65)),
                        (1.0, core.alpha(0.0)),
                    ],
                )
                .shadow(0.0, 12.0, color.alpha(appearance.glow * 0.08)),
        )
        .child(
            text(frame.characters)
                .key("ascii-surface")
                .font(font)
                .spans(spans)
                .absolute((side - width) * 0.5, (side - height) * 0.5)
                .color(color)
                .instant_changes(),
        )
}

fn draw_ink(orb: &Orb) -> El {
    let appearance = orb.appearance.normalized();
    let diameter = appearance.diameter;
    let side = diameter + 40.0;
    let center = side * 0.5;
    let count = usize::from(appearance.cells);
    let pitch = diameter * 0.88 / count as f32;
    let size = pitch * 0.69;
    let motion = InkMotion::new(orb);
    let presence = reveal(orb);
    let p = if orb.animate {
        orb.presence.clamp(0.0, 1.0)
    } else {
        orb.presence_target.clamp(0.0, 1.0)
    };
    let tint = state_color(orb, true);
    let mut shape = Shape::new();
    for row in 0..count {
        for column in 0..count {
            let x = (column as f32 + 0.5) / (count as f32 * 0.5) - 1.0;
            let y = (row as f32 + 0.5) / (count as f32 * 0.5) - 1.0;
            if x * x + y * y > 1.0 {
                continue;
            }
            let arrival = cell_arrival(column, row, x, y, p);
            let drift = (1.0 - arrival).powf(1.35);
            let [dx, dy] = cell_drift(column, row, x, y);
            let [jx, jy] = cell_jitter(column, row, diameter * 0.022 * drift);
            let light = rune::color::srgb_decode(motion.luminance(x, y));
            // A brief heat flash as each droplet lands keeps the condense
            // feeling like liquid catching light, not a UI tween.
            let heat = 1.0 + 0.35 * (arrival * (1.0 - arrival) * 4.0);
            let color = Color {
                r: tint.r * light * heat,
                g: tint.g * light * heat,
                b: tint.b * light * heat,
                a: arrival,
            };
            let reach = (diameter * presence.reach * drift).min(20.0 + diameter * 0.045);
            let lift = (diameter * presence.lift * drift).min(10.0 + diameter * 0.02);
            let px = center + x * diameter * 0.44 + dx * reach + jx;
            let py = center + y * diameter * 0.44 + dy * reach - lift + jy;
            let cell = size * (0.48 + 0.52 * arrival);
            shape = match appearance.cell_shape {
                CellShape::Square => shape.fill(
                    vec![
                        [px - cell * 0.5, py - cell * 0.5],
                        [px + cell * 0.5, py - cell * 0.5],
                        [px + cell * 0.5, py + cell * 0.5],
                        [px - cell * 0.5, py + cell * 0.5],
                    ],
                    color,
                ),
                CellShape::Round => shape.line(
                    [px - 0.001, py],
                    [px + 0.001, py],
                    cell,
                    LineCap::Round,
                    color,
                ),
            };
        }
    }
    let face = diameter * presence.face;
    let inset = (side - face) * 0.5;
    el().key("glyph")
        .size(side, side)
        .role("img")
        .label(format!("Jen: {}, Liquid ink", orb.phase.label()))
        .child(
            el().key("ink-face")
                .size(face, face)
                .absolute(inset, inset)
                .radius(face * 0.5)
                .fill(rgb(0x090a0b).alpha(presence.face_alpha))
                .border(1.0, rgb(0x454648).alpha(presence.face_alpha * 0.9))
                .shadow(8.0, 18.0, Color::BLACK.alpha(0.3 * presence.face_alpha))
                .shadow(
                    0.0,
                    10.0,
                    tint.alpha(appearance.glow * 0.1 * presence.face_alpha),
                ),
        )
        // One native drawing surface, rather than hundreds of UI widgets.
        .child(
            canvas(shape)
                .key("ink-matrix")
                .size(side, side)
                .absolute(0.0, 0.0)
                .a11y_hidden()
                .instant_changes(),
        )
}

pub fn overlay_view(state: &Orb, _: &mut Cx<Orb>) -> El {
    col().w_full().h_full().center().child(draw(state))
}

/// The Jen logo as a 32 × 32 RGBA icon for the Windows tray.
pub fn tray_pixels() -> Vec<u8> {
    const SOURCE: &[u8] = include_bytes!("../assets/logo.rgba");
    const SRC: usize = 128;
    const DST: usize = 32;
    let mut pixels = vec![0; DST * DST * 4];
    for y in 0..DST {
        for x in 0..DST {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let i = (((y * 4 + sy) * SRC) + (x * 4 + sx)) * 4;
                    let alpha = u32::from(SOURCE[i + 3]);
                    r += u32::from(SOURCE[i]) * alpha;
                    g += u32::from(SOURCE[i + 1]) * alpha;
                    b += u32::from(SOURCE[i + 2]) * alpha;
                    a += alpha;
                }
            }
            let out = (y * DST + x) * 4;
            if a == 0 {
                continue;
            }
            pixels[out] = (r / a) as u8;
            pixels[out + 1] = (g / a) as u8;
            pixels[out + 2] = (b / a) as u8;
            pixels[out + 3] = (a / 16) as u8;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_uses_the_jen_logo() {
        let pixels = tray_pixels();
        assert_eq!(pixels.len(), 32 * 32 * 4);
        assert!(pixels.chunks_exact(4).filter(|pixel| pixel[3] > 0).count() > 200);
    }

    #[test]
    fn listening_uses_the_palette_and_active_states_are_distinct() {
        let mut orb = Orb {
            animate: false,
            ..Orb::default()
        };
        let color = |orb: &mut Orb, phase| {
            orb.phase = phase;
            state_color(orb, true)
        };
        let idle = color(&mut orb, GlyphState::Idle);
        assert_eq!(idle, color(&mut orb, GlyphState::Listening));
        let thinking = color(&mut orb, GlyphState::Thinking);
        let speaking = color(&mut orb, GlyphState::Speaking);
        let attention = color(&mut orb, GlyphState::Error);
        assert_ne!(thinking, speaking);
        assert_ne!(speaking, attention);
        assert_ne!(thinking, attention);
        for accent in [thinking, speaking, attention] {
            assert_ne!(idle, accent);
        }
    }
}
