//! The style of a field's placeholder: the declarations with the condition
//! `highlight: placeholder` (CSS Pseudo-Elements 4 §4.2) over the style of the field.
//!
//! Chrome 161 draws a placeholder without a colour of its own in #757575, and never sizes the
//! field by it (measured).

use super::{
    context::SharedPaintContext,
    paint_units::ElementUnits,
    style_values::{Values, color_value, number},
    text_selection::declarations_for,
};
use crate::{RenderEnv, computed_style::compute_style_in};
use serde_json::{Value, json};
use std::collections::BTreeMap;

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
    pub values: &'a Values,
    pub color: u32,
    pub opacity: f32,
}

/// The styles of the placeholders of a page, by the id of their field. A field without a
/// style for its placeholder is not listed.
pub(super) fn collect(
    context: &SharedPaintContext,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> BTreeMap<String, Values> {
    let mut found = BTreeMap::new();
    for (id, node) in &context.nodes {
        let own = declarations_for(node, "placeholder", env);
        if own.is_empty() {
            continue;
        }
        let mut values = context.styles.get(id).cloned().unwrap_or_default();
        let units = (context.units.get(id)).map_or(ElementUnits::Unknown, ElementUnits::Layout);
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
        found.insert(id.clone(), values);
    }
    found
}

impl SharedPaintContext {
    /// How the placeholder of the field `id`, whose own style is `field`, is drawn.
    pub(super) fn placeholder<'a>(&'a self, id: &str, field: &'a Values) -> Look<'a> {
        let Some(values) = self.placeholders.get(id) else {
            return Look {
                values: field,
                color: COLOR,
                opacity: 1.0,
            };
        };
        Look {
            values,
            color: color_value(values, "color").unwrap_or(COLOR),
            opacity: number(values, "opacity").map_or(1.0, |part| part.clamp(0.0, 1.0) as f32),
        }
    }
}
