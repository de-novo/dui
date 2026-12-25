//! Prototype: the layout that the server made of a picture, used in place of an own one.

use crate::page_fonts::PageFonts;
use dui_layout::{FinishedLayout, LayoutInput};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Use,
    /// Lay out here as if the server had sent nothing.
    Off,
    /// Lay out here too and say where the two differ.
    Check,
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Use) };
}

pub fn set_mode(mode: Mode) {
    MODE.set(mode);
}

pub fn mode() -> Mode {
    MODE.get()
}

/// A model and the layout that may follow it on a line of its own.
pub fn parted(text: &str) -> (&str, Option<&str>) {
    text.split_once('\n').map_or((text, None), |(model, rest)| {
        if model.starts_with('{') && rest.starts_with("{\"input\":") {
            (model, Some(rest))
        } else {
            (text, None)
        }
    })
}

/// `sent` for this page, when it was made for the same size, fonts and theme.
pub(crate) fn fitting(
    sent: &FinishedLayout,
    input: &LayoutInput,
    fonts: &PageFonts,
) -> Result<FinishedLayout, String> {
    if sent.input != *input {
        return Err(format!("made for {:?}, not {input:?}", sent.input));
    }
    if let Some(family) = fonts.lacks() {
        return Err(format!("the font {family} did not load here"));
    }
    let mut own = sent.clone();
    let names = RefCell::new(BTreeMap::<String, String>::new());
    own.change_fonts(&mut |style| {
        let mut names = names.borrow_mut();
        let family = &mut style.font.family;
        if !names.contains_key(family) {
            names.insert(family.clone(), fonts.own_names(family));
        }
        family.clone_from(&names[family.as_str()]);
    });
    Ok(own)
}

/// Every field that differs, by name: how often, by how much at most, and an example.
pub fn differences(a: &FinishedLayout, b: &FinishedLayout) -> String {
    let mut out = BTreeMap::new();
    let value = |layout| serde_json::to_value(layout).unwrap_or_default();
    fields("", &value(a), &value(b), &mut out);
    let all = out.iter();
    all.map(|(name, (count, by, example))| format!("{name} x{count} by {by} ({example})"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn fields(path: &str, a: &Value, b: &Value, out: &mut BTreeMap<String, (usize, f64, String)>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let null = Value::Null;
            for key in x.keys().chain(y.keys().filter(|key| !x.contains_key(*key))) {
                let path = match key.as_str() {
                    "children" => ".box".to_owned(),
                    _ => format!("{path}.{key}"),
                };
                fields(
                    &path,
                    x.get(key).unwrap_or(&null),
                    y.get(key).unwrap_or(&null),
                    out,
                );
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (x, y) in x.iter().zip(y) {
                fields(path, x, y, out);
            }
        }
        _ if a == b => {}
        _ => {
            let by = a.as_f64().zip(b.as_f64());
            let by = by.map_or(f64::INFINITY, |(a, b)| (a - b).abs());
            let entry = out.entry(path.to_owned()).or_default();
            entry.0 += 1;
            if by > entry.1 {
                entry.1 = by;
                entry.2 = format!("{a} for {b}").chars().take(200).collect();
            }
        }
    }
}

pub(crate) fn say(line: &str) {
    #[cfg(target_family = "wasm")]
    web_sys::console::log_1(&line.into());
    #[cfg(not(target_family = "wasm"))]
    eprintln!("{line}");
}
