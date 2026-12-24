//! The colors of glass: what it makes of the color behind it, of a tint and of the light along
//! its edge.
//!
//! macOS works these out in the color space of the screen, which is Display P3 on a Mac. In
//! that space, with `L` the luminance of a color:
//!
//! - The face takes `L` to `black + (white - black) * L` and keeps the rest of the color whole,
//!   so that vivid colors stay vivid. The fill lies over it.
//! - Glass with a side above 64 points adds a wide blur of what is around it, the bleed. Its
//!   share is `opacity * (1 - L)⁴` in a dark window and `opacity * L⁴` in a light one, `L` being
//!   that of the filled face.
//! - All of it times 0.97 is what shows.
//!
//! The windows recorded in `fixtures/native-glass/colors.json` follow this to 3 levels of 255.

use crate::gradient::from_display_p3;

/// A change of luminance and of what a color has beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    /// What white and black become.
    pub(super) white: f32,
    pub(super) black: f32,
    pub(super) saturation: f32,
}

impl Levels {
    fn of(self, color: [f32; 3]) -> [f32; 3] {
        let light = luminance(color);
        let moved = self.black + (self.white - self.black) * light;
        color.map(|part| moved + self.saturation * (part - light))
    }
}

/// The color glass makes of what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Face {
    pub(super) levels: Levels,
    /// The grey over it, and its opacity.
    pub(super) fill: f32,
    pub(super) opacity: f32,
    /// The brightness white is held at. The hold lets go within a point of the edge.
    pub(super) hold: f32,
}

/// The wide blur large glass adds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bleed {
    pub(super) levels: Levels,
    pub(super) opacity: f32,
    pub(super) dark: bool,
    /// The standard deviation of the blur, in points.
    pub(super) blur: f32,
    /// How far beyond the edge the edge shows, and how deep that goes.
    pub(super) amount: f32,
}

impl Bleed {
    /// The bleed of regular glass in an active window; none up to a side of 64 points.
    pub(super) fn of(short: f32, dark: bool) -> Option<Self> {
        let grown = ((short - 64.0) / 96.0).clamp(0.0, 1.0);
        let (white, black, saturation, most) = if dark {
            (0.5, 0.0, 1.0, 0.8)
        } else {
            (1.0, 0.9, 1.2, 0.5)
        };
        (grown > 0.0).then_some(Self {
            levels: Levels {
                white,
                black,
                saturation,
            },
            opacity: most * grown,
            dark,
            blur: (0.7 * short).min(160.0),
            amount: 0.35 * short,
        })
    }

    /// How much of the blur is worth reading, in points: 95 % of it.
    pub(super) fn reach(self) -> f32 {
        2.0 * self.blur
    }

    fn over(self, face: [f32; 3], around: [f32; 3]) -> [f32; 3] {
        let light = luminance(face).clamp(0.0, 1.0);
        let faint = if self.dark { 1.0 - light } else { light };
        let share = self.opacity * faint.powi(4);
        let bleed = self.levels.of(around);
        [0, 1, 2].map(|at| face[at] + (bleed[at] - face[at]) * share)
    }
}

impl Face {
    /// What shows `depth` points inside the edge, in sRGB, of a color in Display P3 and of the
    /// wide blur of what is around the glass.
    pub(super) fn over(
        self,
        color: [f32; 3],
        around: Option<(Bleed, [f32; 3])>,
        depth: f32,
    ) -> [f32; 3] {
        let hold = 1.0 + (self.hold - 1.0) * (2.0 * depth - 1.0).clamp(0.0, 1.0);
        let filled = self
            .levels
            .of(color)
            .map(|part| part + (self.fill - part) * self.opacity);
        let mixed = around.map_or(filled, |(bleed, around)| bleed.over(filled, around));
        from_display_p3(mixed.map(|part| (part * hold).clamp(0.0, 1.0)))
            .map(|part| part.clamp(0.0, 1.0))
    }
}

pub(super) fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// `color` with its lightness and saturation (HSL) times these, not held inside the range of
/// the screen before the channels are.
fn shaded(color: [f32; 3], lightness: f32, saturation: f32) -> [f32; 3] {
    let most = color.into_iter().fold(f32::MIN, f32::max);
    let least = color.into_iter().fold(f32::MAX, f32::min);
    let middle = (most + least) / 2.0;
    let room = |lightness: f32| 1.0 - (2.0 * lightness - 1.0).abs();
    let share = if room(middle) > 0.0 {
        saturation * room((middle * lightness).min(1.0)) / room(middle)
    } else {
        0.0
    };
    color.map(|part| (middle * lightness + (part - middle) * share).clamp(0.0, 1.0))
}

/// The color a tint has over glass with this luminance. The tint itself stands over light glass
/// in a light window and over dark glass, of luminance 0.15, in a dark one; toward the other
/// end it gets darker or lighter. A grey only gets a little lighter with the glass.
pub(super) fn tint(color: [f32; 3], glass: f32, dark: bool) -> [f32; 3] {
    const DARK_GLASS: f32 = 0.15;
    let [red, green, blue] = color;
    if red == green && green == blue {
        return color.map(|part| 0.95 * part + (0.1 - 0.05 * part) * glass);
    }
    let (from, to) = if dark {
        (color, shaded(color, 1.1417, 0.932))
    } else {
        (shaded(color, 0.6, 1.2), color)
    };
    let share = (glass - DARK_GLASS) / (1.0 - DARK_GLASS);
    [0, 1, 2].map(|at| (from[at] + (to[at] - from[at]) * share).clamp(0.0, 1.0))
}

/// What the light along the edge makes of the glass under it.
pub(super) fn highlight([red, green, blue]: [f32; 3], dark: bool) -> [f32; 3] {
    let (rows, offset) = if dark {
        (
            [
                [2.6492, -1.1803, -0.1189],
                [-0.3507, 1.8199, -0.1192],
                [-0.3509, -1.1799, 2.8809],
            ],
            0.15,
        )
    } else {
        (
            [
                [1.2024, -1.0014, -0.1010],
                [-0.2976, 0.4987, -0.1011],
                [-0.2977, -1.0012, 1.3989],
            ],
            0.9,
        )
    };
    rows.map(|[r, g, b]| (r * red + g * green + b * blue + offset).clamp(0.0, 1.0))
}
