//! Normalize SDK values before the existing alias and member converters.
//! Keep the source occurrence, its order, state and target on the original fact.
use super::F;

mod attributes;
mod font;
mod winui;

pub(super) fn prepare(fact: &mut F, id: &str, bundle: Option<&str>) {
    let raw = fact.at("value");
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
