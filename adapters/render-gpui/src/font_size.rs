//! The size a `font-size` declaration gives an element, for text the painter styles itself, such
//! as the value of a field.

use crate::{LengthValue, RValue};
use serde_json::Value;

/// The resolved `value` of a `fontSize` declaration in pixels where they are known: a percentage
/// counts from the parent's size (CSS Fonts 4 §2.5), and a keyword is the size expansion
/// computed for it.
pub(crate) fn in_pixels(value: RValue, declaration: &Value, parent: f32) -> RValue {
    let pixels = |size: f32| RValue::Length(LengthValue::Px(size));
    if let RValue::Length(LengthValue::Fraction(part)) = value {
        return pixels(part * parent);
    }
    let computed = declaration["fontSizeEvidence"]["computedPx"].as_f64();
    match (&value, computed) {
        (RValue::Keyword(_), Some(size)) => pixels(size as f32),
        (_, Some(_) | None) => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderEnv, computed_style::compute_style};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn size(style: Value, parent: f32) -> Option<f32> {
        let inherited = BTreeMap::from([(
            "fontSize".to_owned(),
            RValue::Length(LengthValue::Px(parent)),
        )]);
        let node = json!({"tag": "input", "style": [style]});
        let env = RenderEnv::default();
        let style = compute_style(&node, &inherited, &BTreeMap::new(), &env);
        crate::px_length_value(style.values.get("fontSize")?)
    }

    #[test]
    fn a_percentage_counts_from_the_size_of_the_parent() {
        let percent = |value: f64| json!({"property": "fontSize", "value": {"kind": "length", "unit": "percent", "value": value}});
        assert_eq!(size(percent(100.0), 12.0), Some(12.0));
        assert_eq!(size(percent(150.0), 12.0), Some(18.0));
    }

    #[test]
    fn a_keyword_is_the_size_expansion_computed() {
        let small = json!({
            "property": "fontSize",
            "value": {"kind": "keyword", "value": "small"},
            "fontSizeEvidence": {"absolutelySized": false, "computedPx": 13.0, "specifiedPx": 13.0},
        });
        assert_eq!(size(small, 20.0), Some(13.0));
    }
}
