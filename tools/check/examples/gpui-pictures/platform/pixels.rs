//! The pixels of pictures and the parts of them that a comparison reads: colors, and what of a
//! text is its ground and what its ink.
use super::json::Json;
use crate::image::Image;
use std::collections::HashMap;

pub type Color = [i32; 3];

/// A place in a picture. A side that a host did not record is no number, and such a place holds
/// no pixels. `source` is the place as the host recorded it, whose other fields a report keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Whether it ends at the ink of its text.
    pub tight: bool,
    pub source: Json,
}

impl Frame {
    pub fn of(source: &Json) -> Frame {
        let side = |name: &str| {
            let is_null = matches!(source[name], Json::Null);
            if is_null { 0.0 } else { source[name].number() }
        };
        Frame {
            x: side("x"),
            y: side("y"),
            width: side("width"),
            height: side("height"),
            tight: source["tight"].truthy(),
            source: if source.is_none() {
                Json::Obj(Vec::new())
            } else {
                source.clone()
            },
        }
    }

    pub fn json(&self) -> Json {
        let sides = [
            ("x", self.x),
            ("y", self.y),
            ("width", self.width),
            ("height", self.height),
        ];
        let mut found = self.source.clone();
        for (name, value) in sides {
            found.set(name, value);
        }
        found
    }

    /// The first and last whole pixels of it, `more` of them around it, that a picture of this
    /// size shows. No pixels where a side is unknown.
    pub fn shown(&self, more: f64, width: usize, height: usize) -> Rect {
        let sides = [self.x, self.y, self.width, self.height];
        if sides.iter().any(|side| side.is_nan()) {
            return Rect::default();
        }
        let left = (round(self.x) - more).max(0.0);
        let top = (round(self.y) - more).max(0.0);
        let right = (round(self.x + self.width) + more).min(width as f64);
        let bottom = (round(self.y + self.height) + more).min(height as f64);
        Rect {
            left: left as usize,
            top: top as usize,
            width: (right - left).max(0.0) as usize,
            height: (bottom - top).max(0.0) as usize,
        }
    }
}

/// A place of whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

/// The nearest whole number, and of two the higher one.
pub fn round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// The smallest and the largest number, or none where one of them is none.
pub fn least(values: impl IntoIterator<Item = f64>) -> f64 {
    let lower = |a: f64, b: f64| if b.is_nan() || b < a { b } else { a };
    values.into_iter().fold(
        f64::INFINITY,
        |a, b| if a.is_nan() { a } else { lower(a, b) },
    )
}
pub fn most(values: impl IntoIterator<Item = f64>) -> f64 {
    -least(values.into_iter().map(|value| -value))
}

pub fn minus(a: Color, b: Color) -> Color {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: Color, b: Color) -> i32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How far apart two colors are in the channel that differs most.
pub fn spread(a: Color, b: Color) -> i32 {
    let [red, green, blue] = minus(a, b).map(i32::abs);
    red.max(green).max(blue)
}

pub fn color_at(picture: &Image, x: usize, y: usize) -> Color {
    let at = (y * picture.width + x) * picture.channels;
    [0, 1, 2].map(|channel| i32::from(picture.pixels[at + channel]))
}

/// The colors of the pixels whose middle lies in a frame, row by row, as far as the picture
/// shows it.
pub fn rows_of(picture: &Image, frame: &Frame) -> Vec<Vec<Color>> {
    let rect = frame.shown(0.0, picture.width, picture.height);
    let row = |y: usize| -> Vec<Color> {
        let columns = rect.left..rect.left + rect.width;
        columns.map(|x| color_at(picture, x, y)).collect()
    };
    (rect.top..rect.top + rect.height).map(row).collect()
}

pub fn colors_in(picture: &Image, frame: &Frame) -> Vec<Color> {
    rows_of(picture, frame).concat()
}

/// The color that most of them are, and of two the one that is met first.
pub fn most_common(colors: &[Color]) -> Option<Color> {
    let mut counts: HashMap<Color, (usize, usize)> = HashMap::new();
    for (at, color) in colors.iter().enumerate() {
        counts.entry(*color).or_insert((0, at)).0 += 1;
    }
    let ranks = counts.into_iter().map(|(color, (count, first))| {
        // The most first, then the earliest.
        ((usize::MAX - count, first), color)
    });
    ranks.min_by_key(|(rank, _)| *rank).map(|(_, color)| color)
}

/// The color that is furthest from the ground, and of two the one that is met first.
pub fn furthest(colors: &[Color], ground: Color) -> Color {
    colors.iter().fold(ground, |best, &color| {
        if spread(color, ground) > spread(best, ground) {
            color
        } else {
            best
        }
    })
}

/// How many of the colors lie at least this part of the way from the ground to the ink.
pub fn inked(colors: &[Color], ground: Color, ink: Color, part: f64) -> usize {
    let way = minus(ink, ground);
    let least = f64::from(dot(way, way)) * part;
    let is_inked = |color: &&Color| f64::from(dot(minus(**color, ground), way)) >= least;
    colors.iter().filter(is_inked).count()
}
