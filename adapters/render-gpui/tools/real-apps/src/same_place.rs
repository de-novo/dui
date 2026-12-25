//! Whether the same letters, or the same drawing, stand at the same pixels in two pictures.

use crate::{ink, picture::Picture};

/// How far the letters are looked for around their place, in pixels.
const REACH: isize = 3;
/// How much of the ink may differ in the letters of the same font: antialiasing. Of 963 texts of
/// 58 real screens 903 have less than 0.1; the labels in another font begin at 0.2.
pub const OTHER: f64 = 0.15;
/// A box with less ink than this many full pixels says little.
const LEAST: f64 = 4.0;

/// How what stands in a box of Chrome's picture stands in that of dui.
pub struct Found {
    /// How far it is from the place in Chrome, right and down.
    pub moved: (isize, isize),
    /// The ink that differs there, as a share of Chrome's.
    pub apart: f64,
}

/// The pixels of the picture that hold the box, with one more on each side.
fn cells(picture: &Picture, [x, y, width, height]: [f64; 4]) -> [isize; 4] {
    let end = |at: f64, most: usize| (at.ceil() + 1.0).clamp(0.0, most as f64) as isize;
    [
        (x.floor() - 1.0).max(0.0) as isize,
        (y.floor() - 1.0).max(0.0) as isize,
        end(x + width, picture.width),
        end(y + height, picture.height),
    ]
}

/// Looks for the letters or the drawing in a box of Chrome's picture, in dui's picture around the
/// same place. `None` when there is hardly any ink.
pub fn same_place(dui: &Picture, chrome: &Picture, rect: [f64; 4]) -> Option<Found> {
    let [left, top, right, bottom] = cells(chrome, rect);
    let at = |picture: &Picture, x: isize, y: isize| {
        let inside = x >= 0 && y >= 0 && x < picture.width as isize && y < picture.height as isize;
        inside.then(|| picture.pixels[y as usize * picture.width + x as usize])
    };
    let places: Vec<_> = (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .collect();
    let own: Vec<_> = places
        .iter()
        .filter_map(|&(x, y)| at(chrome, x, y))
        .collect();
    let whole = ink::ink(&own);
    if whole < LEAST {
        return None;
    }
    let apart = |(right, down): (isize, isize)| {
        let sum: u32 = places
            .iter()
            .filter_map(|&(x, y)| Some((at(chrome, x, y)?, at(dui, x + right, y + down)?)))
            .map(|(a, b)| ink::apart(a, b))
            .sum();
        f64::from(sum) / 765.0 / whole
    };
    let here = apart((0, 0));
    let mut best = Found {
        moved: (0, 0),
        apart: here,
    };
    for down in -REACH..=REACH {
        for right in -REACH..=REACH {
            let there = apart((right, down));
            // What is in place differs by antialiasing only, which another place may hide a little.
            if there < best.apart && there < here * 0.75 {
                best = Found {
                    moved: (right, down),
                    apart: there,
                };
            }
        }
    }
    Some(best)
}
