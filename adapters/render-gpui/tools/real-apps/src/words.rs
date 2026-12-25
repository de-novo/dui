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
/// How much of the ink may differ in the letters of the same font: antialiasing. Of 963 texts of
/// 58 real screens 903 have less than 0.1; the labels in another font begin at 0.2.
const OTHER: f64 = 0.15;
/// A text with less ink than this many full pixels says little.
const LEAST: f64 = 4.0;
/// How far the text of a field is from its edge, so that the border is not taken for letters.
const EDGE: f64 = 3.0;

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

/// What dui gives the texts of an element: their box, and whether a line of them is cut off.
struct Own {
    rect: [f64; 4],
    cut: bool,
}

/// What is wrong with the box that dui gives a text, if anything. Chrome's box is as high as the
/// font and that of dui as the line, so one lies within the other, and the letters tell whether
/// the height on the page is right. Chrome's box of a line that ends in an ellipsis
/// is as wide as the whole text.
fn box_verdict(chrome: [f64; 4], own: &Own) -> Option<&'static str> {
    let far = |side: usize| (chrome[side] - own.rect[side]).abs() > FAR;
    let above = chrome[1] - own.rect[1];
    let below = own.rect[1] + own.rect[3] - chrome[1] - chrome[3];
    let apart = above.min(below) < -FAR && above.max(below) > FAR;
    if far(2) && !(own.cut && own.rect[2] < chrome[2]) {
        Some("width")
    } else if far(0) || apart {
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
    let mut own: BTreeMap<&str, Own> = BTreeMap::new();
    for line in report["texts"].as_array().into_iter().flatten() {
        let node = line["node"].as_str().and_then(|node| paths.of.get(node));
        let words = line["text"].as_str().unwrap_or_default().trim_end();
        let (Some(path), false) = (node, words.is_empty()) else {
            continue;
        };
        let (rect, cut) = (rect_of(line), words.ends_with('…'));
        let all = own.entry(path).or_insert(Own { rect, cut });
        *all = Own {
            rect: union(all.rect, rect),
            cut: all.cut || cut,
        };
    }
    let listed = texts.iter().filter(shown);
    let listed = listed.filter(|text| !in_drawing(&text.xpath) && !of_field(&text.xpath));
    let page = by_path(listed.map(|text| (text.xpath.as_str(), text.rect)));
    let mut wrong = Vec::new();
    for (path, rect) in &page {
        let place = own.get(path);
        let verdict = place.map_or(Some("missing"), |place| box_verdict(*rect, place));
        if let Some(verdict) = verdict {
            wrong.push(json!({ "box": verdict, "xpath": path, "chrome": round(*rect), "dui": place.map(|place| round(place.rect)) }));
        }
    }
    let boxes = wrong.len();
    let (mut drawn, mut moved, mut other) = (0, 0, 0);
    for text in texts.iter().filter(shown) {
        let rect = match (of_field(&text.xpath), text.rect) {
            (true, [x, y, width, height]) => {
                [x + EDGE, y + EDGE, width - 2.0 * EDGE, height - 2.0 * EDGE]
            }
            (false, rect) => rect,
        };
        let Some(found) = letters(dui, chrome, rect) else {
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
