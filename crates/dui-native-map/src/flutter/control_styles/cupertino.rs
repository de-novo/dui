//! Flutter 3.50.4, cupertino/button.dart:296,461-510,535-539 and
//! cupertino/constants.dart:49. The filled button alone reads the contrasting
//! foreground. A small button reads the small action style, even if the
//! ordinary action style was also supplied.
use super::{F, Pick, Styles, absent, argument, flutter_path};
use crate::foundation::color::rgba_bytes;
use serde_json::json;
use std::collections::BTreeMap;

const BUTTON: &str = "cupertino.CupertinoButton";
const THEME: &str = "cupertino.CupertinoThemeData";
const TEXT: &str = "cupertino.CupertinoTextThemeData";

fn role(path: &str) -> Option<&str> {
    let (owner, name) = path.rsplit_once('.')?;
    match (owner, name) {
        (BUTTON, "sizeStyle" | "foregroundColor" | "color" | "disabledColor")
        | (
            THEME
            | "cupertino.NoDefaultCupertinoThemeData"
            | "material.MaterialBasedCupertinoThemeData",
            "primaryColor" | "primaryContrastingColor" | "brightness",
        )
        | (THEME | "cupertino.NoDefaultCupertinoThemeData", "textTheme")
        | (TEXT, "actionSmallTextStyle" | "actionTextStyle") => Some(name),
        _ => None,
    }
}

fn bundle(path: &str) -> Option<(&'static str, u8)> {
    match path {
        "cupertino.CupertinoApp.theme" | "material.ThemeData.cupertinoOverrideTheme" => {
            Some((THEME, 0))
        }
        "cupertino.InheritedCupertinoTheme.theme" | "cupertino.CupertinoTheme.data" => {
            Some((THEME, 1))
        }
        "cupertino.CupertinoThemeData.textTheme"
        | "cupertino.NoDefaultCupertinoThemeData.textTheme" => Some((TEXT, 2)),
        _ => None,
    }
}

fn unpack(pick: Pick, facts: &[F], result: &mut Vec<Pick>) {
    let Some((class, _)) = bundle(&pick.path) else {
        result.push(pick);
        return;
    };
    let arg = pick.argument(facts);
    if absent(arg) {
        return;
    }
    if !arg.at("value").is_object() || arg.has("unit") || arg.has("problem") {
        result.push(pick.invalid("Invalid Cupertino button theme"));
        return;
    }
    for (name, item) in arg.at("value").pairs() {
        let child = pick.child(name, format!("{class}.{name}"));
        if !argument(item) || name.contains(['.', '/']) || role(&child.path).is_none() {
            result.push(
                Pick::new(pick.index, &pick.path)
                    .invalid("Unsupported Cupertino button theme member"),
            );
        } else if !absent(item) {
            unpack(child, facts, result);
        }
    }
}

fn size(value: &str) -> Option<&str> {
    let class = value.strip_prefix("cupertino.").unwrap_or(value);
    match class.strip_prefix("CupertinoButtonSize.").unwrap_or(class) {
        name @ ("small" | "medium" | "large") => Some(name),
        _ => None,
    }
}

// withOpacity changes the alpha only. Leave unresolved and malformed colors
// to the caller rather than coercing them into valid channels.
fn background(mut pick: Pick, facts: &[F], alpha: u8) -> Pick {
    let arg = pick.argument(facts);
    if !arg.has("problem")
        && !arg.has("unit")
        && let Some(mut bytes) = rgba_bytes(arg.at("value").items(), F::number)
    {
        bytes[3] = alpha;
        pick.path = format!("{BUTTON}.color");
        pick.replacement = Some(json!({"value":bytes}));
        pick
    } else {
        pick.invalid("The button fill needs a resolved RGBA color")
    }
}

pub(super) fn select(node: &F) -> Option<Styles> {
    let facts = node.at("facts").items();
    let mut styles = Styles::default();
    let mut expanded = vec![];
    let mut nearby = None;
    let mut found = false;
    for (index, fact) in facts.iter().enumerate() {
        let pick = Pick::new(index, fact.string("path").unwrap_or_default());
        let Some(path) = flutter_path(fact).filter(|p| role(p).is_some() || bundle(p).is_some())
        else {
            styles.facts.push(pick);
            continue;
        };
        found = true;
        if fact.has("state") {
            // An already resolved state belongs to that declaration alone.
            styles.facts.push(pick);
            continue;
        }
        if let Some((_, priority)) = bundle(path)
            && priority < 2
            && !absent(fact)
            && nearby.is_none_or(|(old, _)| priority >= old)
        {
            nearby = Some((priority, index));
        }
        unpack(pick, facts, &mut expanded);
    }
    if !found {
        return None;
    }
    let mut choices = BTreeMap::new();
    expanded.sort_by_key(|p| std::cmp::Reverse(p.keys.len()));
    for item in expanded {
        let path = facts[item.index].string("path").unwrap_or_default();
        if bundle(path).is_some_and(|(_, rank)| rank < 2)
            && nearby.is_none_or(|(_, i)| i != item.index)
        {
            continue;
        }
        if let Some(name) = role(&item.path).filter(|_| item.problem.is_none()) {
            if !absent(item.argument(facts)) {
                choices.insert(name.to_owned(), item);
            }
        } else {
            styles.facts.push(item)
        }
    }
    let given = |key: &str| {
        node.at("given")
            .items()
            .iter()
            .any(|v| v.text() == Some(key))
    };
    let mut selected = node.string("sizeStyle").and_then(size);
    let mut invalid_size = given("sizeStyle") && selected.is_none();
    if let Some(p) = choices.remove("sizeStyle").filter(|_| !given("sizeStyle")) {
        let arg = p.argument(facts);
        selected = arg
            .string("value")
            .and_then(size)
            .filter(|_| !arg.has("unit") && !arg.has("problem"));
        if let Some(name) = selected {
            styles.arguments.insert(
                "sizeStyle".into(),
                json!(format!("CupertinoButtonSize.{name}")),
            );
        } else {
            styles.facts.push(p.invalid("Invalid CupertinoButtonSize"));
            invalid_size = true;
        }
    }
    let small = selected == Some("small");
    let name = if small {
        "actionSmallTextStyle"
    } else {
        "actionTextStyle"
    };
    if !invalid_size && let Some(mut p) = choices.remove(name) {
        let arg = p.argument(facts);
        if !arg.at("value").is_object() || arg.has("unit") || arg.has("problem") {
            styles
                .facts
                .push(p.invalid("Invalid Cupertino action text style"));
        } else if arg
            .at("value")
            .pairs()
            .iter()
            .any(|(key, _)| key != "color")
        {
            // Keep the SDK objects in the original order. TextStyle.copyWith
            // replaces the color without changing the rest of the style.
            p.path = "widgets.Text.style".into();
            p.without = Some("color");
            styles.facts.push(p);
        }
    }
    let enabled = given("onPressed") || given("onLongPress");
    let filled = node.string("type") == Some("cupertino.CupertinoButton.filled");
    let tinted = node.string("type") == Some("cupertino.CupertinoButton.tinted");
    let primary = choices.remove("primaryColor");
    let foreground = choices.remove("foregroundColor").or_else(|| {
        if filled {
            choices.remove("primaryContrastingColor")
        } else if enabled {
            primary.clone()
        } else {
            None
        }
    });
    if let Some(mut p) = foreground {
        p.path = format!("{BUTTON}.foregroundColor");
        styles.facts.push(p);
    }
    let own = choices.remove("color");
    let custom = own.is_some();
    if !enabled && (custom || filled || tinted) {
        if let Some(mut p) = choices.remove("disabledColor") {
            p.path = format!("{BUTTON}.color");
            styles.facts.push(p);
        }
    } else if let Some(p) = own.or(if filled || tinted { primary } else { None }) {
        let fill = if tinted {
            let brightness = choices
                .get("brightness")
                .map(|c| c.argument(facts))
                .filter(|v| !v.has("unit") && !v.has("problem"))
                .and_then(|v| v.string("value"));
            match brightness {
                Some("light" | "Brightness.light") => {
                    background(p, facts, (0.12_f64 * 255.).round() as u8)
                }
                Some("dark" | "Brightness.dark") => {
                    background(p, facts, (0.26_f64 * 255.).round() as u8)
                }
                _ => p.invalid("A tinted Cupertino button needs its resolved brightness"),
            }
        } else if custom {
            p
        } else {
            background(p, facts, 255)
        };
        styles.facts.push(fill);
    }
    Some(styles)
}
