//! Every text of a screen beside the same text in Chrome: whether its box has the place and the
//! width, and whether the same letters stand at the same pixels.
//!
//! The share of differing pixels is no judge of text. A whole axis in another font is a few
//! pixels in ten thousand, and the rule of that count forgives a shift by one pixel, which a
//! person sees. So a screen is only equal when each of its texts is.

use crate::{
    compare::{Text, in_drawing, of_field, rect_of, round, union},
    ink,
    model::Paths,
    picture::Picture,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How far a side or the middle of a box may be off, in pixels.
const FAR: f64 = 1.0;
/// How far the letters are looked for around their place, in pixels.
const REACH: isize = 3;
/// How much of the ink may differ in the letters of the same font: antialiasing.
const OTHER: f64 = 0.35;
/// A text with less ink than this many full pixels says little.
const LEAST: f64 = 2.0;

/// How the letters of a text stand in dui's picture.
struct Letters {
    /// How far they are from the place in Chrome, right and down.
    moved: (isize, isize),
    /// The ink that differs there, as a share of Chrome's.
    apart: f64,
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

fn letters(dui: &Picture, chrome: &Picture, rect: [f64; 4]) -> Option<Letters> {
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
    let mut best = Letters {
        moved: (0, 0),
        apart: here,
    };
    for down in -REACH..=REACH {
        for right in -REACH..=REACH {
            let there = apart((right, down));
            // Letters in place differ by antialiasing only, which another place may hide a little.
            if there < best.apart && there < here * 0.75 {
                best = Letters {
                    moved: (right, down),
                    apart: there,
                };
            }
        }
    }
    Some(best)
}

/// What is wrong with the box that dui gives a text, if anything.
fn box_verdict(chrome: [f64; 4], dui: [f64; 4]) -> Option<&'static str> {
    let middle = |rect: [f64; 4]| rect[1] + rect[3] / 2.0;
    if (chrome[2] - dui[2]).abs() > FAR {
        Some("width")
    } else if (chrome[0] - dui[0]).abs() > FAR || (middle(chrome) - middle(dui)).abs() > FAR {
        Some("place")
    } else {
        None
    }
}

/// The boxes of texts by the path of their element.
fn by_path<'a>(texts: impl Iterator<Item = (&'a str, [f64; 4])>) -> BTreeMap<&'a str, [f64; 4]> {
    let mut found: BTreeMap<&str, [f64; 4]> = BTreeMap::new();
    for (path, rect) in texts {
        let all = found.entry(path).or_insert(rect);
        *all = union(*all, rect);
    }
    found
}

/// The texts of the page that are off. `boxes` is about the texts whose place the report of dui
/// has, `letters` about all of which Chrome's picture shows some ink.
pub fn compare(
    texts: &[Text],
    report: &Value,
    paths: &Paths,
    (dui, chrome): (&Picture, &Picture),
) -> Value {
    let shown = |text: &&Text| text.seen && text.rect[2] > 0.0 && !text.text.trim().is_empty();
    let own = report["texts"].as_array().into_iter().flatten();
    let own = by_path(own.filter_map(|line| {
        let path = paths.of.get(line["node"].as_str()?)?;
        let blank = line["text"].as_str()?.trim().is_empty();
        (!blank).then(|| (path.as_str(), rect_of(line)))
    }));
    let listed = texts.iter().filter(shown);
    let listed = listed.filter(|text| !in_drawing(&text.xpath) && !of_field(&text.xpath));
    let page = by_path(listed.map(|text| (text.xpath.as_str(), text.rect)));
    let mut wrong = Vec::new();
    for (path, rect) in &page {
        let place = own.get(path);
        let verdict = place.map_or(Some("missing"), |place| box_verdict(*rect, *place));
        if let Some(verdict) = verdict {
            wrong.push(json!({ "box": verdict, "xpath": path, "chrome": round(*rect), "dui": place.map(|place| round(*place)) }));
        }
    }
    let boxes = wrong.len();
    let (mut drawn, mut moved, mut other) = (0, 0, 0);
    for text in texts.iter().filter(shown) {
        let Some(found) = letters(dui, chrome, text.rect) else {
            continue;
        };
        drawn += 1;
        let (is_other, is_moved) = (found.apart > OTHER, found.moved != (0, 0));
        other += usize::from(is_other);
        moved += usize::from(is_moved && !is_other);
        if is_other || is_moved {
            let words: String = text.text.trim().chars().take(60).collect();
            let verdict = if is_other { "other" } else { "moved" };
            wrong.push(json!({ "letters": verdict, "text": words, "xpath": text.xpath, "chrome": round(text.rect),
                "font": text.font, "moved": [found.moved.0, found.moved.1], "apart": ink::percent(found.apart) }));
        }
    }
    json!({ "texts": page.len(), "boxes": boxes, "drawn": drawn, "moved": moved, "other": other,
        "equal": wrong.is_empty(), "wrong": wrong })
}

#[cfg(test)]
mod tests;
