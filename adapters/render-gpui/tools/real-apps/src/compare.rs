//! One screen as dui draws it against the same screen in Chrome.

use crate::{colors, drawings, ink, model::Paths, picture::Picture, words};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};

/// How far a box may be off, in pixels.
const FAR: f64 = 4.0;
const COLOR: u8 = 24;

#[derive(Deserialize)]
pub struct Element {
    pub xpath: String,
    pub tag: String,
    pub class: String,
    pub rect: [f64; 4],
    pub seen: bool,
    css: Value,
}

#[derive(Deserialize)]
pub struct Text {
    pub xpath: String,
    pub text: String,
    pub rect: [f64; 4],
    pub lines: usize,
    pub seen: bool,
    pub font: String,
}

fn json_file(path: &str) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default()
}

pub fn rect_of(value: &Value) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|side| number(&value[side]))
}

fn off(a: [f64; 4], b: [f64; 4], sides: std::ops::Range<usize>) -> f64 {
    sides
        .map(|side| (a[side] - b[side]).abs())
        .fold(0.0, f64::max)
}

pub fn round(rect: [f64; 4]) -> [f64; 4] {
    rect.map(|value| (value * 10.0).round() / 10.0)
}

fn parent(xpath: &str) -> &str {
    xpath.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// Whether an element is a part of a drawing. The report of dui has the drawing as one box, so
/// only its picture tells whether the parts are right.
pub fn in_drawing(xpath: &str) -> bool {
    xpath
        .split_once("/svg[")
        .is_some_and(|(_, rest)| rest.contains('/'))
}

/// Whether the text is that of a field, which the report does not list. The ink of its line and
/// the picture are compared.
pub fn of_field(xpath: &str) -> bool {
    let tag = xpath
        .rsplit('/')
        .next()
        .and_then(|step| step.split('[').next());
    matches!(tag, Some("input" | "textarea" | "select"))
}

fn in_view(rect: [f64; 4], width: f64, height: f64) -> bool {
    rect[0] < width && rect[1] < height && rect[0] + rect[2] > 0.0 && rect[1] + rect[3] > 0.0
}

/// Letters and digits only, in one case: a text transform or a space is not another text.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{200b}')
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [
        x,
        y,
        (a[0] + a[2]).max(b[0] + b[2]) - x,
        (a[1] + a[3]).max(b[1] + b[3]) - y,
    ]
}

/// The boxes that are off, and of these the ones where it begins: an element whose size is off
/// while that of every child is right, or whose place is off while its parent's is right.
fn boxes(
    chrome: &[Element],
    dui: &BTreeMap<String, [f64; 4]>,
    open: &Paths,
    (width, height): (f64, f64),
) -> Value {
    let known: BTreeMap<&str, ([f64; 4], [f64; 4])> = chrome
        .iter()
        .filter_map(|one| Some((one.xpath.as_str(), (one.rect, *dui.get(&one.xpath)?))))
        .collect();
    let mut child_off: BTreeMap<&str, bool> = BTreeMap::new();
    for (path, (a, b)) in &known {
        *child_off.entry(parent(path)).or_default() |= off(*a, *b, 2..4) > FAR;
    }
    let (mut compared, mut far, mut far_seen, mut seen, mut missing) = (0, 0, 0, 0, Vec::new());
    let mut starts = Vec::new();
    for one in chrome.iter().filter(|one| !in_drawing(&one.xpath)) {
        let view = one.seen && in_view(one.rect, width, height);
        seen += usize::from(view);
        let Some((a, b)) = known.get(one.xpath.as_str()) else {
            if view {
                missing.push(json!({ "xpath": one.xpath, "tag": one.tag, "class": one.class, "chrome": round(one.rect) }));
            }
            continue;
        };
        compared += 1;
        if off(*a, *b, 0..4) <= FAR {
            continue;
        }
        far += 1;
        far_seen += usize::from(view);
        let size = off(*a, *b, 2..4) > FAR;
        let above = known
            .get(parent(&one.xpath))
            .is_none_or(|(a, b)| off(*a, *b, 0..2) <= FAR);
        let begins = if size {
            !child_off
                .get(one.xpath.as_str())
                .copied()
                .unwrap_or_default()
        } else {
            above
        };
        if begins && one.rect[2] * one.rect[3] > 0.0 {
            starts.push(json!({
                "kind": if size { "size" } else { "place" }, "seen": view, "xpath": one.xpath, "tag": one.tag, "class": one.class,
                "chrome": round(*a), "dui": round(*b), "css": one.css, "open": open.open.get(&one.xpath),
            }));
        }
    }
    json!({ "elements": chrome.len(), "compared": compared, "far": far, "seen": seen, "farSeen": far_seen, "missingSeen": missing.len(), "missing": missing, "starts": starts })
}

/// The texts of the page per element, each with what dui paints for the same element.
fn texts(chrome: Vec<Text>, report: &Value, paths: &Paths, (width, height): (f64, f64)) -> Value {
    let mut own: BTreeMap<&str, (String, [f64; 4])> = BTreeMap::new();
    let mut lines: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
    for line in report["texts"].as_array().into_iter().flatten() {
        let Some(path) = line["node"].as_str().and_then(|id| paths.of.get(id)) else {
            continue;
        };
        let rect = rect_of(line);
        let text = line["text"].as_str().unwrap_or_default();
        own.entry(path)
            .and_modify(|(all, place)| {
                all.push_str(text);
                *place = union(*place, rect);
            })
            .or_insert_with(|| (text.to_owned(), rect));
        lines
            .entry(path)
            .or_default()
            .push((rect[1] / 3.0).round() as i64);
    }
    let mut page: BTreeMap<String, Text> = BTreeMap::new();
    let listed = |text: &Text| !in_drawing(&text.xpath) && !of_field(&text.xpath);
    for text in chrome.into_iter().filter(listed) {
        match page.get_mut(&text.xpath) {
            Some(all) => {
                all.text.push_str(&text.text);
                all.rect = union(all.rect, text.rect);
                all.lines = all.lines.max(text.lines);
                all.seen |= text.seen;
            }
            None => {
                page.insert(text.xpath.clone(), text);
            }
        }
    }
    let (mut seen, mut total) = (0, 0);
    let mut lists: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    let mut all: BTreeMap<&str, usize> = BTreeMap::new();
    for (path, text) in &page {
        total += 1;
        let view = text.seen && in_view(text.rect, width, height);
        seen += usize::from(view);
        let mut row = json!({ "xpath": path, "text": text.text.trim().chars().take(80).collect::<String>(), "chrome": round(text.rect), "lines": text.lines, "font": text.font });
        let verdict = match own.get(path.as_str()) {
            None => "missing",
            Some((other, place)) => {
                row["dui"] = json!(round(*place));
                let mut tops = lines.get(path.as_str()).cloned().unwrap_or_default();
                tops.sort_unstable();
                tops.dedup();
                row["duiLines"] = json!(tops.len());
                if plain(other) != plain(&text.text) {
                    row["duiText"] = json!(other.chars().take(80).collect::<String>());
                    "wrong"
                } else if tops.len() != text.lines {
                    "wrapped"
                } else if off(text.rect, *place, 0..1)
                    .max((text.rect[1] + text.rect[3] / 2.0 - place[1] - place[3] / 2.0).abs())
                    > FAR
                {
                    "moved"
                } else if off(text.rect, *place, 2..3) > FAR.max(text.rect[2] * 0.02) {
                    "width"
                } else {
                    continue;
                }
            }
        };
        *all.entry(verdict).or_default() += 1;
        if view {
            lists.entry(verdict).or_default().push(row);
        }
    }
    let counts: BTreeMap<_, _> = lists
        .iter()
        .map(|(verdict, rows)| (*verdict, rows.len()))
        .collect();
    json!({ "seen": seen, "inView": counts, "page": total, "inPage": all, "lists": lists })
}

/// The elements in which the differing pixels lie: each pixel counts for the smallest element
/// that is there in Chrome.
fn blame(chrome: &[Element], places: &[(usize, usize)], paths: &Paths) -> Vec<Value> {
    let mut order: Vec<&Element> = chrome.iter().filter(|one| one.seen).collect();
    order.sort_by(|a, b| (a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3])));
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for &(x, y) in places {
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let at = order.iter().position(|one| {
            let [left, top, width, height] = one.rect;
            x >= left && y >= top && x < left + width && y < top + height
        });
        if let Some(at) = at {
            *counts.entry(at).or_default() += 1;
        }
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    rows.truncate(25);
    rows.into_iter()
        .map(|(at, count)| {
            let one = order[at];
            json!({ "pixels": count, "xpath": one.xpath, "tag": one.tag, "class": one.class, "chrome": round(one.rect), "css": one.css, "open": paths.open.get(&one.xpath) })
        })
        .collect()
}

/// Compares `DUI.png`, its report and the model with `CHROME.png` and its facts.
pub fn compare(model: &str, dui: &str, chrome: &str) -> Result<Value, String> {
    let report = json_file(&format!("{dui}.json"))?;
    if let Some(error) = report["error"].as_str() {
        return Err(format!("not drawn: {error}"));
    }
    let paths = Paths::read(&json_file(model)?);
    let mut facts = json_file(&format!("{chrome}.json"))?;
    let painted = colors::compare(
        facts["elements"].as_array().map_or(&[], Vec::as_slice),
        &paths,
    );
    let elements: Vec<Element> =
        serde_json::from_value(facts["elements"].take()).map_err(|error| error.to_string())?;
    let words: Vec<Text> =
        serde_json::from_value(facts["texts"].take()).map_err(|error| error.to_string())?;
    let (own, other) = (
        Picture::read(dui)?,
        Picture::read(&format!("{chrome}.png"))?,
    );
    let places = own.differing(&other, COLOR)?;
    let each = words::compare(&words, &report, &paths, (&own, &other));
    let drawn = drawings::compare(&elements, (&own, &other));
    let size = (own.width as f64, own.height as f64);
    let known = report["boxes"].as_array().into_iter().flatten();
    let known = known
        .filter(|one| one["kind"] != "text")
        .filter_map(|one| Some((paths.of.get(one["id"].as_str()?)?.clone(), rect_of(one))))
        .collect();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    for one in report["unrenderable"].as_array().into_iter().flatten() {
        *refused
            .entry(format!(
                "{}: {}",
                one["property"].as_str().unwrap_or_default(),
                one["reason"].as_str().unwrap_or_default()
            ))
            .or_default() += 1;
    }
    let share = places.len() as f64 / own.pixels.len() as f64;
    Ok(json!({
        "pixels": places.len(), "share": (share * 1e4).round() / 1e2,
        "boxes": boxes(&elements, &known, &paths, size),
        "texts": texts(words, &report, &paths, size),
        "words": each,
        "drawings": drawn,
        "colors": painted,
        "ink": ink::compare(&report["texts"], &own, &other),
        "blame": blame(&elements, &places, &paths),
        "unrenderable": refused, "chrome": facts,
    }))
}
