//! How heavy each line of text is: the sum of what stands out from its background, dui's beside
//! Chrome's. The share of differing pixels leaves the edges of glyphs out, so text that is a
//! little bolder everywhere does not show in it.

use crate::picture::Picture;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How far the ink of a line may be off, as a share of Chrome's.
const FAR: f64 = 0.05;
/// Lines with less ink than this many full pixels say little.
const LEAST: f64 = 4.0;

/// The pixels of `picture` in the columns and rows that hold a line, or `None` when a part of
/// the line is outside.
fn cut(picture: &Picture, [x, y, width, height]: [f64; 4]) -> Option<Vec<[u8; 3]>> {
    let (left, top) = (x.floor() - 1.0, y.floor());
    let (right, bottom) = ((x + width).ceil() + 1.0, (y + height).ceil());
    let inside = left >= 0.0
        && top >= 0.0
        && right <= picture.width as f64
        && bottom <= picture.height as f64
        && right > left
        && bottom > top;
    inside.then(|| {
        (top as usize..bottom as usize)
            .flat_map(|row| &picture.pixels[row * picture.width..][left as usize..right as usize])
            .copied()
            .collect()
    })
}

/// How far two colours are from each other, 765 for black and white.
pub fn apart(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|c| u32::from(a[c].abs_diff(b[c]))).sum()
}

/// The ink in full pixels of black on white. The most frequent colour is the background.
pub fn ink(pixels: &[[u8; 3]]) -> f64 {
    let mut counts: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for pixel in pixels {
        *counts.entry(*pixel).or_default() += 1;
    }
    let Some((back, _)) = counts.into_iter().max_by_key(|(_, count)| *count) else {
        return 0.0;
    };
    pixels
        .iter()
        .map(|pixel| f64::from(apart(*pixel, back)))
        .sum::<f64>()
        / 765.0
}

pub fn percent(share: f64) -> f64 {
    (share * 1e3).round() / 1e1
}

/// Compares the lines that dui painted (`texts` of its report) with the same places in Chrome's
/// picture.
pub fn compare(texts: &Value, dui: &Picture, chrome: &Picture) -> Value {
    let mut lines = Vec::new();
    for line in texts.as_array().into_iter().flatten() {
        let place = ["x", "y", "width", "height"].map(|side| line[side].as_f64());
        let [Some(x), Some(y), Some(width), Some(height)] = place else {
            continue;
        };
        let place = [x, y, width, height];
        let (Some(own), Some(other)) = (cut(dui, place), cut(chrome, place)) else {
            continue;
        };
        let (own, other) = (ink(&own), ink(&other));
        if other >= LEAST {
            lines.push((own / other - 1.0, line["text"].clone(), own, other));
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let median = lines.get(lines.len() / 2).map(|line| percent(line.0));
    let total = |pick: fn(&(f64, Value, f64, f64)) -> f64| lines.iter().map(pick).sum::<f64>();
    let whole = percent(total(|line| line.2) / total(|line| line.3).max(1.0) - 1.0);
    let mut far: Vec<_> = lines.iter().filter(|line| line.0.abs() > FAR).collect();
    far.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let rows: Vec<_> = far
        .iter()
        .map(|(apart, text, own, other)| {
            json!({"percent": percent(*apart), "text": text, "dui": own.round(), "chrome": other.round()})
        })
        .collect();
    json!({ "lines": lines.len(), "median": median, "whole": whole, "far": rows.len(), "list": rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white picture of 8 by 4 with a dark stroke.
    fn stroke(edge: u8) -> Picture {
        let mut pixels = vec![[255; 3]; 32];
        for row in 0..4 {
            pixels[row * 8 + 3] = [0; 3];
            pixels[row * 8 + 4] = [edge; 3];
        }
        Picture {
            width: 8,
            height: 4,
            pixels,
        }
    }

    #[test]
    fn a_line_with_darker_edges_is_heavier() {
        let texts = json!([
            {"text": "l", "x": 2.0, "y": 0.0, "width": 4.0, "height": 4.0},
            {"text": "outside", "x": 6.0, "y": 0.0, "width": 9.0, "height": 4.0},
        ]);
        let found = compare(&texts, &stroke(127), &stroke(191));
        assert_eq!(found["lines"], json!(1));
        assert_eq!(found["far"], json!(1));
        assert_eq!(found["median"], json!(20.1));
        let same = compare(&texts, &stroke(127), &stroke(127));
        assert_eq!(same["far"], json!(0));
    }
}
