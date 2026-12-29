//! Solid parts of a control that are wrong. The number of pixels that differ is measured by the
//! whole control, so in a large one a small part, such as an icon that is not drawn, stays below
//! the limit of `near`. A square in which every pixel differs shows such a part. It is no edge
//! that stands a pixel further: that is a long area, but a thin one.
use super::json::{Json, obj};
use crate::image::Image;

/// The side in points from which a square that differs is a part of its own.
pub const SOLID_POINTS: f64 = 4.0;
/// The steps of 255 by which a channel of a fill may be off to one side: from the first number on
/// a fill is counted, from the second on it is a fault.
const COUNTED: i32 = 6;
const FAULT: i32 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Square {
    pub side: usize,
    pub x: usize,
    pub y: usize,
}

/// The largest square whose pixels are all set, in pixels.
pub fn largest_square(mark: &[u8], width: usize) -> Option<Square> {
    let mut sides = vec![0; mark.len()];
    let mut end: Option<usize> = None;
    for at in 0..mark.len() {
        if mark[at] == 0 {
            continue;
        }
        let is_inner = at >= width && !at.is_multiple_of(width);
        sides[at] = if is_inner {
            1 + sides[at - 1]
                .min(sides[at - width])
                .min(sides[at - width - 1])
        } else {
            1
        };
        if end.is_none_or(|end| sides[at] > sides[end]) {
            end = Some(at);
        }
    }
    end.map(|end| Square {
        side: sides[end],
        x: end % width + 1 - sides[end],
        y: end / width + 1 - sides[end],
    })
}

/// The side in points of the largest square that differs, by the marks of a comparison.
/// `is_left_out` says of a pixel that another rule judges it: that of a text, or one past the
/// end of the window.
pub fn solid_difference(
    mark: &[u8],
    width: usize,
    scale: usize,
    is_left_out: impl Fn(usize, usize) -> bool,
) -> f64 {
    let counted: Vec<u8> = mark
        .iter()
        .enumerate()
        .map(|(at, set)| u8::from(*set != 0 && !is_left_out(at % width, at / width)))
        .collect();
    largest_square(&counted, width).map_or(0.0, |square| square.side as f64 / scale as f64)
}

/// The largest square in which one channel of ours is more than `steps` off to the same side.
fn one_way_square(
    ours: &Image,
    theirs: &Image,
    steps: i32,
    is_left_out: impl Fn(usize, usize) -> bool,
) -> Option<Square> {
    let Image { width, height, .. } = *ours;
    let channel_of = |picture: &Image, at: usize| i32::from(picture.pixels[at]);
    let mut best: Option<Square> = None;
    for way in [1, -1] {
        for channel in 0..3 {
            let mark: Vec<u8> = (0..width * height)
                .map(|at| {
                    let own = channel_of(ours, at * ours.channels + channel);
                    let host = channel_of(theirs, at * theirs.channels + channel);
                    let is_off = way * (own - host) > steps;
                    u8::from(is_off && !is_left_out(at % width, at / width))
                })
                .collect();
            if let Some(square) = largest_square(&mark, width)
                && best.is_none_or(|best| square.side > best.side)
            {
                best = Some(square);
            }
        }
    }
    best
}

/// A fill that is off by less than the limit of the comparison, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaintFill {
    pub side: f64,
    pub x: f64,
    pub y: f64,
    /// The fewest steps by which all of it is off.
    pub over: i32,
    pub is_fault: bool,
}

impl FaintFill {
    pub fn json(&self) -> Json {
        obj! {
            "side" => self.side, "x" => self.x, "y" => self.y,
            "over" => self.over, "isFault" => self.is_fault,
        }
    }
}

/// The largest square of at least 4 x 4 points whose color is off to one side, by more than a
/// fault where there is one.
pub fn faint_fill(
    ours: &Image,
    theirs: &Image,
    scale: usize,
    is_left_out: impl Fn(usize, usize) -> bool,
) -> Option<FaintFill> {
    let points = |pixels: usize| pixels as f64 / scale as f64;
    let large = |over: i32| -> Option<FaintFill> {
        let square = one_way_square(ours, theirs, over, &is_left_out)?;
        (square.side as f64 >= SOLID_POINTS * scale as f64).then(|| FaintFill {
            side: points(square.side),
            x: points(square.x),
            y: points(square.y),
            over,
            is_fault: over == FAULT,
        })
    };
    let counted = large(COUNTED)?;
    Some(large(FAULT).unwrap_or(counted))
}
