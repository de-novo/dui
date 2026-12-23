//! The gradient that `symbolColorRenderingMode: gradient` makes of a color.
//!
//! The system chooses it: blue gets lighter at the top and green darker at the bottom, over
//! the height that the symbol inks (measured on macOS 26). So it is read off a square that
//! AppKit draws and laid over the pictures AppKit leaves flat.

use super::sf;

/// The height of the square the gradient is read from.
const SIDE: u32 = 128;

/// The colors of a gradient from top to bottom, 0 to 255, and the opacity of the ink.
pub(super) struct Ramp {
    colors: Vec<[f32; 3]>,
    opacity: f32,
}

/// AppKit's gradient of a color.
pub(super) fn ramp(ink: u32) -> Ramp {
    let [red, green, blue, alpha] = ink.to_be_bytes();
    let middle = SIDE as usize / 2;
    let square = sf::shaded_square(ink | 0xff, SIDE).unwrap_or_default();
    let mut colors: Vec<[f32; 3]> = square
        .as_chunks::<4>()
        .0
        .iter()
        .skip(middle)
        .step_by(SIDE as usize)
        .filter(|pixel| pixel[3] == 255)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]].map(f32::from))
        .collect();
    if colors.is_empty() {
        colors.push([red, green, blue].map(f32::from));
    }
    Ramp {
        colors,
        opacity: f32::from(alpha) / 255.0,
    }
}

impl Ramp {
    /// The premultiplied color at a place from 0 at the top to 1 at the bottom.
    pub(super) fn over(&self, coverage: u8, place: f32) -> [f32; 4] {
        let last = self.colors.len() - 1;
        let at = place.clamp(0.0, 1.0) * last as f32;
        let above = at.floor() as usize;
        let share = at - above as f32;
        let (from, to) = (self.colors[above], self.colors[(above + 1).min(last)]);
        let cover = f32::from(coverage) / 255.0 * self.opacity;
        let mixed = |index: usize| (from[index] + (to[index] - from[index]) * share) * cover;
        [mixed(0), mixed(1), mixed(2), cover * 255.0]
    }
}

/// Gives every inked pixel the color of its place in the height that has ink.
pub(super) fn fill(bytes: &mut [u8], columns: usize, color: impl Fn([u8; 4], f32) -> [f32; 4]) {
    let pixels = bytes.as_chunks_mut::<4>().0;
    let inked = |row: &[[u8; 4]]| row.iter().any(|pixel| pixel[3] > 127);
    let mut rows = pixels.chunks(columns).enumerate();
    let Some((top, _)) = rows.find(|(_, row)| inked(row)) else {
        return;
    };
    let bottom = rows
        .filter(|(_, row)| inked(row))
        .last()
        .map_or(top, |(index, _)| index);
    let height = (bottom - top).max(1) as f32;
    for (index, row) in pixels.chunks_mut(columns).enumerate() {
        let place = (index as f32 - top as f32) / height;
        for pixel in row {
            *pixel = color(*pixel, place).map(|channel| channel.round().clamp(0.0, 255.0) as u8);
        }
    }
}
