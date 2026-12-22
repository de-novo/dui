//! Font sizes, spacing and line heights. The shared layout computes them (`dui-layout`
//! resolves font-size keywords, the monospace default size, font-relative and
//! container-query units and spacing percentages) and the painter draws its text
//! fragments with the resulting sizes, letter spacing and word spacing. The legacy
//! style reader here does not know every unit, so its issues for these properties do not
//! describe the shared painter.

use super::Values;
use crate::RValue;
use serde_json::Value;

/// The font properties whose values the shared layout resolves.
const FONT_PROPERTIES: [&str; 5] = [
    "fontSize",
    "letterSpacing",
    "wordSpacing",
    "lineHeight",
    "lineSpacing",
];

/// Length units the shared layout resolves in these properties beyond the legacy reader's.
const LAYOUT_UNITS: [&str; 16] = [
    "ex", "ch", "cap", "ic", "lh", "rlh", "rex", "rch", "rcap", "ric", "cqw", "cqh", "cqi", "cqb",
    "cqmin", "cqmax",
];

const FONT_SIZE_KEYWORDS: [&str; 11] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
    "larger",
    "smaller",
    "math",
];

const IC_HEIGHT: &str =
    "the text measurer gives no vertical ideographic advance for fontSizeAdjustMetric: ic-height";

/// Whether one of these properties is drawn. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    match property {
        "fontSize" => match values.get(property) {
            Some(RValue::Keyword(keyword))
                if FONT_SIZE_KEYWORDS.contains(&keyword.to_ascii_lowercase().as_str()) =>
            {
                Some(Ok(()))
            }
            Some(RValue::Length(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        // dui-layout sizes and places a drop cap as a float; what it cannot place it
        // reports on the letter's box.
        "initialLetterSize" | "initialLetterSink" => Some(Ok(())),
        // dui-layout draws text at the adjusted used size (CSS Fonts 5 §2.6).
        "fontSizeAdjust" => match values.get(property) {
            Some(RValue::Number(_)) => Some(Ok(())),
            Some(RValue::Keyword(keyword)) if matches!(keyword.as_str(), "none" | "from-font") => {
                Some(Ok(()))
            }
            Some(_) | None => None,
        },
        "fontSizeAdjustMetric" => match values.get(property) {
            Some(RValue::Keyword(keyword)) if keyword == "ic-height" => Some(Err(IC_HEIGHT)),
            Some(RValue::Keyword(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        "letterSpacing" => match values.get(property) {
            Some(RValue::Length(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        _ => None,
    }
}

/// Whether a legacy-reader issue for `property` of `node` is a length the shared layout
/// resolves itself: a font-relative or container-query unit in a font property.
pub(crate) fn layout_resolves(node: &Value, property: &str) -> bool {
    if !FONT_PROPERTIES.contains(&property) {
        return false;
    }
    let winner = node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .find(|declaration| declaration.get("property").and_then(Value::as_str) == Some(property));
    let Some(value) = winner.and_then(|declaration| declaration.get("value")) else {
        return false;
    };
    value.get("kind").and_then(Value::as_str) == Some("length")
        && value
            .get("unit")
            .and_then(Value::as_str)
            .is_some_and(|unit| LAYOUT_UNITS.contains(&unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn layout_resolves_font_relative_units_in_font_properties_only() {
        let node = |property: &str, unit: &str| json!({"style": [{"property": property, "value": {"kind": "length", "value": 2, "unit": unit}}]});
        assert!(layout_resolves(&node("fontSize", "cqw"), "fontSize"));
        assert!(layout_resolves(&node("lineHeight", "lh"), "lineHeight"));
        assert!(!layout_resolves(&node("width", "lh"), "width"));
        assert!(!layout_resolves(&node("fontSize", "furlong"), "fontSize"));
        let mut values = Values::new();
        values.insert("fontSize".to_owned(), RValue::Keyword("x-large".to_owned()));
        assert_eq!(support(&values, "fontSize"), Some(Ok(())));
        values.insert("fontSize".to_owned(), RValue::Keyword("bogus".to_owned()));
        assert_eq!(support(&values, "fontSize"), None);
    }
}
