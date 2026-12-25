//! Every drawing and picture of a screen beside the same one in Chrome: whether the same shapes
//! stand at the same pixels. An icon is a few hundred pixels, so one that is a little lower or
//! heavier hardly shows in the share of differing pixels.

use crate::{
    compare::{Element, in_drawing, round},
    ink,
    picture::Picture,
    same_place::{OTHER, same_place},
};
use serde_json::{Value, json};

fn is_drawing(one: &Element) -> bool {
    matches!(one.tag.as_str(), "svg" | "img" | "canvas" | "video") && !in_drawing(&one.xpath)
}

/// The drawings that are off, of all of which Chrome's picture shows some ink.
pub fn compare(elements: &[Element], (dui, chrome): (&Picture, &Picture)) -> Value {
    let (mut drawn, mut moved, mut other, mut wrong) = (0, 0, 0, Vec::new());
    for one in elements.iter().filter(|one| one.seen && is_drawing(one)) {
        let Some(found) = same_place(dui, chrome, one.rect) else {
            continue;
        };
        drawn += 1;
        let (is_other, is_moved) = (found.apart > OTHER, found.moved != (0, 0));
        other += usize::from(is_other);
        moved += usize::from(is_moved && !is_other);
        if is_other || is_moved {
            let verdict = if is_other { "other" } else { "moved" };
            wrong.push(json!({ "drawing": verdict, "tag": one.tag, "class": one.class, "xpath": one.xpath,
                "chrome": round(one.rect), "moved": [found.moved.0, found.moved.1], "apart": ink::percent(found.apart) }));
        }
    }
    json!({ "drawn": drawn, "moved": moved, "other": other, "equal": wrong.is_empty(), "wrong": wrong })
}

#[cfg(test)]
mod tests;
