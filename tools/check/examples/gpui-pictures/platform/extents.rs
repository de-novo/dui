//! How far what a text's frame shows reaches: the filled box behind the text, and the text's own
//! ink. The pixels in the frame of a text do not count, because the two sides rasterize glyphs
//! differently. But no rasterizer makes a box or a word wider, so those pixels count after all:
//!
//! - where one picture shows the box and the other what lies around it, or a box of another color;
//! - all that differ, when the ink of the text is wider in one picture than in the other.
use super::{
    Result,
    pixels::{Color, Frame, Rect, color_at, furthest, most_common, spread},
    shifts::signed,
};
use crate::image::{Image, marks};

/// The smallest difference from the ground that counts as ink or as a box.
const FAINTEST: u8 = 12;
/// How far apart two pixels of one flat color may be.
const FLAT: i32 = 3;
/// The ground around a frame that is tight around its ink, in pixels.
const AROUND: f64 = 3.0;
/// The least contrast of a text whose ends can be told.
const CLEAR: i32 = 40;
/// How much wider the ink of a word may be, in points: glyphs may stand on whole pixels in one
/// picture and between them in the other.
const WIDER: usize = 1;

/// A part of a picture as a picture of its own.
fn cut(picture: &Image, rect: Rect) -> Image {
    let rows = rect.top..rect.top + rect.height;
    let pixels = rows
        .flat_map(|y| {
            let start = (y * picture.width + rect.left) * picture.channels;
            let row = &picture.pixels[start..start + rect.width * picture.channels];
            row.chunks(picture.channels)
                .flat_map(|pixel| pixel[..3].iter().copied())
        })
        .collect();
    Image {
        width: rect.width,
        height: rect.height,
        channels: 3,
        pixels,
    }
}

/// The places on the edge of a part, and from there on those next to a place.
fn edge_of(part: &Image) -> Vec<usize> {
    let (width, count) = (part.width, part.width * part.height);
    let is_edge = |at: &usize| {
        let column = at % width;
        column == 0 || column == width - 1 || *at < width || *at >= count - width
    };
    (0..count).filter(is_edge).collect()
}
fn beside(at: usize, part: &Image) -> impl Iterator<Item = usize> {
    let (width, count) = (part.width, part.width * part.height);
    let column = at % width;
    [
        (column > 0).then(|| at - 1),
        (column < width - 1).then(|| at + 1),
        (at >= width).then(|| at - width),
        (at < count - width).then(|| at + width),
    ]
    .into_iter()
    .flatten()
}

/// The pixels of one color that hang together with the edge of a part: what lies around a box in
/// it. White letters on a box in a white window are not part of it.
fn outside_of(part: &Image, colors: &[Color], color: Color) -> Vec<bool> {
    let mut is_outside = vec![false; colors.len()];
    let is_one = |at: usize| spread(colors[at], color) <= FLAT;
    let mut open: Vec<usize> = edge_of(part).into_iter().filter(|at| is_one(*at)).collect();
    for at in &open {
        is_outside[*at] = true;
    }
    while let Some(at) = open.pop() {
        for next in beside(at, part) {
            if !is_outside[next] && is_one(next) {
                is_outside[next] = true;
                open.push(next);
            }
        }
    }
    is_outside
}

/// What a part of a picture shows: its `ground`, the color most of it has, and the pixels that
/// lie outside of the box of that color, if there is one.
struct Shown {
    part: Image,
    colors: Vec<Color>,
    ground: Color,
    is_outside: Vec<bool>,
}

impl Shown {
    fn of(part: Image) -> Option<Self> {
        let places = 0..part.width * part.height;
        let colors: Vec<Color> = places
            .map(|at| color_at(&part, at % part.width, at / part.width))
            .collect();
        let ground = most_common(&colors)?;
        let edge: Vec<Color> = edge_of(&part).into_iter().map(|at| colors[at]).collect();
        let around = most_common(&edge)?;
        let is_outside = if spread(around, ground) > i32::from(FAINTEST) {
            outside_of(&part, &colors, around)
        } else {
            vec![false; colors.len()]
        };
        Some(Shown {
            part,
            colors,
            ground,
            is_outside,
        })
    }

    fn is_ground(&self, at: usize) -> bool {
        !self.is_outside[at] && spread(self.colors[at], self.ground) <= FLAT
    }

    /// How many columns lie between the first and the last ink of a text, or nothing for a text
    /// whose ends cannot be told: a faint one, and one that its frame cuts off.
    fn ink_width(&self) -> Option<i32> {
        let inside: Vec<Color> = (0..self.colors.len())
            .filter(|at| !self.is_outside[*at])
            .map(|at| self.colors[at])
            .collect();
        let ink = furthest(&inside, self.ground);
        if spread(ink, self.ground) < CLEAR {
            return None;
        }
        let is_ink = |at: usize| {
            let color = self.colors[at];
            !self.is_outside[at] && spread(color, ink) < spread(color, self.ground)
        };
        let width = self.part.width;
        let has_ink = |x: &usize| (0..self.part.height).any(|y| is_ink(y * width + x));
        let first = (0..width).find(has_ink)?;
        let last = (0..width).rfind(has_ink)?;
        (first > 0 && last < width - 1).then(|| (last - first + 1) as i32)
    }
}

/// What differs in the frame of a text although no rasterizer makes it: the `box` pixels, given
/// by their place in the picture, and by how many pixels our text is `wider`, 0 within a point.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Extents {
    pub edge: Vec<usize>,
    pub wider: i32,
}

pub fn extents_in(ours: &Image, theirs: &Image, frame: &Frame, scale: usize) -> Result<Extents> {
    let more = if frame.tight { AROUND } else { 0.0 };
    let (width, height) = (
        ours.width.min(theirs.width),
        ours.height.min(theirs.height),
    );
    let rect = frame.shown(more, width, height);
    if rect.width == 0 || rect.height == 0 {
        return Ok(Extents::default());
    }
    let (Some(own), Some(host)) = (Shown::of(cut(ours, rect)), Shown::of(cut(theirs, rect))) else {
        return Ok(Extents::default());
    };
    let is_other = spread(own.ground, host.ground) > i32::from(FAINTEST);
    let is_box = |at: usize| {
        (own.is_outside[at] && host.is_ground(at))
            || (host.is_outside[at] && own.is_ground(at))
            || (is_other && own.is_ground(at) && host.is_ground(at))
    };
    let mark = marks(&own.part, &host.part, FAINTEST)?;
    let edge = (0..mark.len())
        .filter(|at| mark[*at] != 0 && is_box(*at))
        .map(|at| {
            (rect.top + at / rect.width) * ours.width + rect.left + at % rect.width
        })
        .collect();
    let wider = match (own.ink_width(), host.ink_width()) {
        (Some(own), Some(host)) => own - host,
        (_, _) => 0,
    };
    let is_wider = wider.unsigned_abs() as usize > WIDER * scale;
    Ok(Extents {
        edge,
        wider: if is_wider { wider } else { 0 },
    })
}

/// A text whose ink is wider than the host's, or narrower.
#[derive(Clone, Debug, PartialEq)]
pub struct Resized {
    pub text: String,
    pub wider: i32,
}

/// Names the texts whose ink is wider or narrower than the host's, by the pixels.
pub fn report_wider(rows: &[(&str, &str, &[Resized])], host: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for (id, scene, resized) in rows {
        lines.extend(resized.iter().map(|Resized { text, wider }| {
            format!("{host} {id} ({scene}) \"{text}\": {} px wide", signed(*wider))
        }));
    }
    let count = format!("{} texts of another width, whose pixels count", lines.len());
    lines.push(count);
    lines
}
