//! Normalize SDK values before the existing alias and member converters.
//! Keep the source occurrence, its order, state and target on the original fact.
use super::F;

mod attributes;
mod controls;
mod font;
mod winui;

pub(super) fn prepare(fact: &mut F, id: &str, bundle: Option<&str>) {
    if matches!(id.split_once('.'), Some(("Qt/QtQuick" | "WinUI/Controls", name)) if !name.contains('.'))
        && crate::inputs::declarations::defining_rule(id).is_some()
    {
        controls::prepare(fact, id);
        return;
    }
    if let Some(key) = id.strip_prefix("WinUI/UIElement.")
        && winui::geometry::prepare(fact, key)
    {
        return;
    }
    let raw = fact.at("value");
    // Pango suppression leaves the break possible, with no mark. The model's
    // text grammar requires a nonempty string. Keep the gap on this member
    // alone, including for an already wrapped TextTag supplied by a reader.
    // https://docs.gtk.org/Pango/func.attr_insert_hyphens_new.html
    if id == "GTK/TextTag.insert-hyphens" && (raw == &F::Bool(false) || raw.text() == Some("false"))
    {
        fact.assign("value", None);
        fact.put(
            "problem",
            F::Text("The model cannot express an empty hyphenation character".into()),
        );
        return;
    }
    if bundle == Some("GTK/TextTag") {
        // Reader-supplied arguments already carry units and per-member failures.
        if !raw.pairs().is_empty()
            && raw
                .pairs()
                .iter()
                .all(|(_, v)| v.has("value") || v.has("problem"))
        {
            return;
        }
        let members = if id.ends_with(".attributes") {
            attributes::members(raw)
        } else {
            font::members(raw)
        };
        if let Some(members) = members {
            fact.put("value", members);
        } else {
            fact.assign("value", None);
            fact.put(
                "problem",
                F::Text(format!("Unsupported or incomplete Pango value for {id}")),
            );
        }
        return;
    }
    let value = match id {
        "Qt/Item.transformOrigin" => raw
            .text()
            .and_then(|s| s.strip_prefix("Item."))
            .filter(|s| {
                matches!(
                    *s,
                    "TopLeft"
                        | "Top"
                        | "TopRight"
                        | "Left"
                        | "Center"
                        | "Right"
                        | "BottomLeft"
                        | "Bottom"
                        | "BottomRight"
                )
            })
            .map(|s| F::Text(s.into())),
        _ => id
            .strip_prefix("WinUI/UIElement.")
            .and_then(|key| winui::normalize(key, raw)),
    };
    if let Some(value) = value {
        fact.put("value", value);
    }
}

fn insert(out: &mut F, key: &str, value: F) -> Option<()> {
    if out.has(key) || value == F::Null {
        return None;
    }
    out.put(key, F::object([("value", value)]));
    Some(())
}

#[cfg(test)]
mod tests;
