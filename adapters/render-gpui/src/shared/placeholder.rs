//! The style of a field's placeholder: the declarations with the condition
//! `highlight: placeholder` (CSS Pseudo-Elements 4 §4.2) over the style of the field.
//!
//! Chrome 161 draws a placeholder without a colour of its own in #757575, and never sizes the
//! field by it (measured).

use super::{
    context::SharedPaintContext,
    paint_units::ElementUnits,
    style_values::{Values, at_scale, color_value, number},
    text_selection::declarations_for,
};
use crate::{RenderEnv, computed_style::compute_style_in};
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap};

const COLOR: u32 = 0x757575ff;

/// The properties of a placeholder that are drawn.
const DRAWN: &[&str] = &[
    "color",
    "opacity",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "wordSpacing",
    "lineHeight",
    "textTransform",
];

const NOT_DRAWN: &str = "only the colour, opacity and font of a placeholder are drawn";

/// How the text of a field in place of a value is drawn.
pub(super) struct Look<'a> {
    pub values: Cow<'a, Values>,
    pub color: u32,
    pub opacity: f32,
}

/// The style of the placeholder of the field `node`, whose own computed style is `field`.
/// `None` for a field without a style for its placeholder.
pub(super) fn style(
    node: &Value,
    field: &Values,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: ElementUnits<'_>,
) -> Option<Values> {
    let own = declarations_for(node, "placeholder", env);
    if own.is_empty() {
        return None;
    }
    let mut values = field.clone();
    let style = compute_style_in(&json!({ "style": own }), &values, tokens, env, units);
    // The colour and the opacity of the field are not those of its placeholder.
    values.remove("color");
    values.remove("opacity");
    for property in &style.declared {
        if !DRAWN.contains(&property.as_str()) {
            crate::raster::report("placeholder", NOT_DRAWN);
        } else if let Some(value) = style.values.get(property) {
            values.insert(property.clone(), value.clone());
        }
    }
    Some(values)
}

impl SharedPaintContext {
    /// How the placeholder of the field `id` is drawn at `scale`. `field` is the own style of the
    /// field, already at that scale.
    pub(super) fn placeholder<'a>(&'a self, id: &str, field: &'a Values, scale: f32) -> Look<'a> {
        let Some(values) = self.placeholders.get(id) else {
            return Look {
                values: Cow::Borrowed(field),
                color: COLOR,
                opacity: 1.0,
            };
        };
        Look {
            values: at_scale(values, scale),
            color: color_value(values, "color").unwrap_or(COLOR),
            opacity: number(values, "opacity").map_or(1.0, |part| part.clamp(0.0, 1.0) as f32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RValue, shared::style_values::length_px_value, values::LengthValue};

    #[test]
    fn a_placeholder_gets_smaller_with_the_card() {
        let style = |size| {
            let size = RValue::Length(LengthValue::Px(size));
            Values::from([("fontSize".to_owned(), size)])
        };
        let mut context = SharedPaintContext::default();
        context.placeholders.insert("own".to_owned(), style(12.0));
        let field = style(8.0);
        let size = |id| length_px_value(&context.placeholder(id, &field, 0.5).values, "fontSize");
        assert_eq!(size("own"), Some(6.0), "a style of its own");
        assert_eq!(
            size("other"),
            Some(8.0),
            "the field is already at the scale"
        );
    }

    #[test]
    fn a_field_draws_its_placeholder_in_the_style_the_page_gives_it() {
        // `input::placeholder { color: red }`: Chrome 161 draws the words in red.
        let color = |color: &str| json!({"kind": "color", "value": color});
        let model = json!({"components": [{"root": {"kind": "element", "id": "field",
            "tag": "input", "children": [], "style": [
                {"property": "color", "value": color("#0000ff")},
                {"property": "color", "value": color("#ff0000"),
                    "when": {"highlight": "placeholder"}}]}}]});
        let env = RenderEnv::default();
        let context = crate::shared_paint_context(&model, &env).expect("context");
        let field = &context.styles["field"];
        assert_eq!(color_value(field, "color"), Some(0x0000ffff));
        assert_eq!(context.placeholder("field", field, 1.0).color, 0xff0000ff);
    }
}
