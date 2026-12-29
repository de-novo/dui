//! The system colors that the table names, and the colors that are like one of them.
use super::*;
use crate::paint::hex_byte;
use std::{cell::RefCell, rc::Rc};

/// Every token with the property of `NSColor` that it is.
const SYSTEM: [(&str, &str); 19] = [
    ("label", "labelColor"),
    ("controlText", "controlTextColor"),
    ("disabledControlText", "disabledControlTextColor"),
    ("headerText", "headerTextColor"),
    ("onAccent", "alternateSelectedControlTextColor"),
    ("accentInk", "alternateSelectedControlTextColor"),
    ("window", "windowBackgroundColor"),
    ("textBackground", "textBackgroundColor"),
    ("selectedText", "selectedTextBackgroundColor"),
    (
        "unemphasizedSelectedText",
        "unemphasizedSelectedTextBackgroundColor",
    ),
    ("selectedContent", "selectedContentBackgroundColor"),
    (
        "unemphasizedSelectedContent",
        "unemphasizedSelectedContentBackgroundColor",
    ),
    ("separator", "separatorColor"),
    ("link", "linkColor"),
    ("secondaryLabel", "secondaryLabelColor"),
    ("tertiaryLabel", "tertiaryLabelColor"),
    ("quaternaryLabel", "quaternaryLabelColor"),
    ("text", "textColor"),
    ("placeholderText", "placeholderTextColor"),
];

pub(super) fn system_colors(f: &Facts) -> Read<F> {
    let mut colors = obj! {};
    for (token, name) in SYSTEM {
        let own =
            facts::colors_of(f.colors.at(name)).map_err(|error| format!("{name}: {error}"))?;
        colors.put(
            token,
            obj! { light: &own[0], dark: &own[1], source: "colors" },
        );
    }
    Ok(colors)
}

/// A token of its own for a color that an application can replace, with the value of the usual one.
pub(super) fn like(f: &Facts, token: &str, usual: &str) -> Read<String> {
    let key = usual.trim_start_matches('$');
    let entry = match f.token(key) {
        Some(own) => own,
        None => {
            let (_, name) = SYSTEM
                .iter()
                .find(|(own, _)| *own == key)
                .ok_or_else(|| format!("{token} is like {usual}, which the table does not name"))?;
            let own = obj! { _: f.colors.at(name), source: "colors" };
            facts::colors_of(&own)?;
            Rc::new(RefCell::new(own))
        }
    };
    f.share(token, entry)?;
    Ok(format!("${token}"))
}

/// The pictures of an alert, whose ground differs from that of a window.
const ALERTS: [&str; 2] = ["alert-dialog", "alert-dialog-stacked"];

/// The fill of a button lets its ground through: as much of black in the light, or of white in the
/// dark, as gives what the pictures show over the window and in an alert.
fn through(f: &Facts, token: &str, window: &Pair) -> Read<()> {
    let own = f.token(token).ok_or_else(|| format!("no token {token}"))?;
    for (i, (scheme, gray)) in SCHEMES.into_iter().zip(["#000000", "#ffffff"]).enumerate() {
        let red = |color: &str| f64::from(channels(color)[0]);
        let shown = own.borrow().s(scheme)?.to_owned();
        let base = red(&window[i]);
        let share = (red(&shown) - base) / (red(gray) - base);
        let color = format!("{gray}{}", hex_byte(share));
        let mut seen = vec![(shown, window[i].clone())];
        let scene = format!("{scheme}-inactive");
        for id in ALERTS {
            let read = |name: &str| {
                let found = f.probe_in(id, name, &scene)?;
                let color = found.text().map(str::to_owned);
                color.ok_or_else(|| format!("{id} has no color of {name} in {scene}"))
            };
            seen.push((read("action")?, read("fill")?));
        }
        for (seen, under) in seen {
            if !near(over(channels(&color), channels(&under)), channels(&seen)) {
                return Err(format!(
                    "{token} is not {color} over {under}, which shows {seen}"
                ));
            }
        }
        own.borrow_mut().put(scheme, F::Text(color));
    }
    Ok(())
}
/// All tokens of the table, once the builders have read every color.
pub(super) fn finished(f: &Facts, mut colors: F) -> Read<F> {
    let window = facts::colors_of(colors.at("window"))?;
    for token in ["buttonFill", "defaultFillInactive"] {
        through(f, token, &window)?;
    }
    for (token, entry) in f.tokens() {
        colors.put(&token, entry.borrow().clone());
    }
    Ok(written::sorted(colors))
}
