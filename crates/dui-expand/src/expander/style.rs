//! Style objects written on elements, evaluated and applied as inline declarations.

use super::state::Expander;
use crate::cascade;
use crate::inputs::declared_fields;
use crate::runtime::style_input::{
    LOGICAL_CORNER_WRITING_MODE, NO_NEUTRAL_TYPED_REPRESENTATION, composed_inline,
    runtime_background_input, runtime_mask_input, runtime_number_css, runtime_number_typed_key,
    runtime_style_css_key,
};
use crate::runtime::value::{RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

impl<'a> Expander<'a> {
    pub(crate) fn rewrite_declarations(
        &mut self,
        declarations: &[sm::StyleDeclaration],
        scope: &Scope,
    ) -> Vec<sm::StyleDeclaration> {
        declarations
            .iter()
            .filter_map(|declaration| {
                let mut declaration = declaration.clone();
                if let Some(when) = &mut declaration.when
                    && let Some(expr) = &when.expr
                {
                    let rewritten = self.rewrite_expr(expr, scope);
                    when.expr = Some(rewritten);
                }
                if let Some(when) = &mut declaration.when
                    && let (Some(sm::Expr::Literal { value }), Some(equals)) =
                        (&when.expr, &when.equals)
                {
                    if value != equals {
                        return None;
                    }
                    when.expr = None;
                    when.equals = None;
                    if when.min_width.is_none()
                        && when.max_width.is_none()
                        && when.interaction.is_none()
                        && when.color_scheme.is_none()
                        && when.highlight.is_none()
                    {
                        declaration.when = None;
                    }
                }
                Some(declaration)
            })
            .collect()
    }

    pub(crate) fn object_entries(value: &RuntimeValue) -> Option<Vec<(String, RuntimeValue)>> {
        match value {
            RuntimeValue::Object(object) => Some(
                object
                    .fields
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
            _ => None,
        }
    }

    pub(crate) fn object_can_carry_key(object: &RuntimeObject, key: &str) -> bool {
        object.fields.contains_key(key) || (!object.closed && !object.excluded_keys.contains(key))
    }

    pub(crate) fn note_open_object_class_keys(
        object: &RuntimeObject,
        class_values: &mut BTreeMap<String, crate::runtime::value::ClassText>,
    ) {
        let key = "className";
        if !object.fields.contains_key(key) && Self::object_can_carry_key(object, key) {
            class_values.insert(key.to_owned(), crate::runtime::value::ClassText::unknown());
        }
    }

    pub(crate) fn complete_scalar_style(object: &RuntimeObject) -> bool {
        object.closed
            && object.fields.values().all(|value| {
                matches!(
                    value,
                    RuntimeValue::Undefined
                        | RuntimeValue::Null
                        | RuntimeValue::String(_)
                        | RuntimeValue::Number(_)
                )
            })
    }

    pub(crate) fn apply_runtime_style_object(
        &self,
        style: &mut Vec<sm::StyleDeclaration>,
        unresolved: &mut Vec<sm::UnresolvedStyle>,
        unmodeled: &mut Vec<sm::UnmodeledStyle>,
        object: &RuntimeObject,
        inline_css: Option<&str>,
        location: &sm::Location,
    ) {
        let (fields, ordered) = declared_fields(object, inline_css, style, unresolved);
        let mut composed: Vec<_> = [
            sm::StyleProperty::Transform,
            sm::StyleProperty::BorderImage,
            sm::StyleProperty::MaskBorder,
        ]
        .into_iter()
        .filter_map(|property| {
            composed_inline(property, &fields, ordered, inline_css)
                .map(|inline| (property, Some(inline)))
        })
        .collect();
        // Without an order, a logical corner can be the last one for any physical corner.
        let logical_corner_wins = !ordered
            && fields.iter().any(|(key, value)| {
                let key = runtime_style_css_key(key);
                matches!(value, RuntimeValue::String(_))
                    && (dui_css::simple::logical_corner_shape(&key).is_some()
                        || dui_css::simple_shorthand::targets(&key).is_some_and(|targets| {
                            targets
                                .iter()
                                .any(|name| dui_css::simple::logical_corner_shape(name).is_some())
                        }))
            });
        let background_input = runtime_background_input(object);
        let mut background_values = background_input
            .as_ref()
            .map(|input| dui_css::cascade::compose_background(input));
        let mask_input = runtime_mask_input(object);
        let mut mask_value = mask_input.as_ref().map(dui_css::mask::compose);
        let complete_scalar_object = Self::complete_scalar_style(object);
        if complete_scalar_object {
            // A number the grammar proves neither as a bare number nor as a length keeps its
            // record of the extraction.
            let unproven: Vec<String> = fields
                .iter()
                .filter_map(|(key, value)| match value {
                    RuntimeValue::Number(number)
                        if !runtime_number_typed_key(key)
                            && runtime_number_css(&runtime_style_css_key(key), *number)
                                .is_none() =>
                    {
                        Some(key.to_string())
                    }
                    _ => None,
                })
                .collect();
            unresolved.retain(|item| {
                item.syntax != sm::StyleSyntax::Inline
                    || unproven.iter().any(|key| {
                        let text = item.text.trim_start();
                        text.starts_with(&format!("{key}:"))
                            || text.starts_with(&format!("{}:", runtime_style_css_key(key)))
                    })
            });
        }
        for (key, value) in fields {
            let css_key = runtime_style_css_key(key);
            let converted;
            let value = match value {
                RuntimeValue::Number(number) if !runtime_number_typed_key(key) => {
                    match runtime_number_css(&css_key, *number) {
                        Some(text) => {
                            converted = RuntimeValue::String(text);
                            &converted
                        }
                        // The unresolved record of the extraction stays.
                        None => continue,
                    }
                }
                _ => value,
            };
            if matches!(
                value,
                RuntimeValue::Undefined
                    | RuntimeValue::Null
                    | RuntimeValue::String(_)
                    | RuntimeValue::Number(_)
            ) {
                unresolved.retain(|item| {
                    !(item.syntax == sm::StyleSyntax::Inline
                        && (item.text.trim_start().starts_with(&format!("{}:", key))
                            || item.text.trim_start().starts_with(&format!("{}:", css_key))))
                });
            }
            if matches!(value, RuntimeValue::Undefined | RuntimeValue::Null) {
                continue;
            }
            let mut parsed = Vec::new();
            let mut parsed_importance = Some(false);
            let mut parsed_text = None;
            let composed_property = dui_css::properties::composition_input(&css_key)
                .filter(|property| composed.iter().any(|(composed, _)| composed == property));
            if let Some((property, inline)) = composed
                .iter_mut()
                .find(|(property, _)| Some(*property) == composed_property)
                && let Some(inline) = inline.take()
            {
                // The cascade pass composes the declarations with the rule winners.
                if inline.text.is_empty() && inline.unknown.is_none() {
                    style.retain(|declaration| {
                        declaration.property != *property
                            || declaration.from.syntax != sm::StyleSyntax::Inline
                            || declaration.when.is_some()
                    });
                } else {
                    let reason = inline
                        .unknown
                        .unwrap_or(dui_css::syntax::INLINE_COMPOSITION_REASON);
                    let value = sm::StyleValue::Unresolved {
                        text: inline.text.clone(),
                        reason: reason.into(),
                        refinement: None,
                    };
                    let importance =
                        (reason != dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON).then_some(false);
                    self.write_inline(style, *property, value, importance, inline.text, location);
                }
            }
            match (key.as_str(), value) {
                _ if composed_property.is_some() && css_key != "border" => {}
                ("width", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Width,
                    sm::StyleValue::Length {
                        value: *value,
                        unit: sm::LengthUnit::Px,
                    },
                )),
                ("height", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Height,
                    sm::StyleValue::Length {
                        value: *value,
                        unit: sm::LengthUnit::Px,
                    },
                )),
                ("aspectRatio", RuntimeValue::Number(value))
                    if value.is_finite() && *value > 0.0 =>
                {
                    parsed.push((
                        sm::StyleProperty::AspectRatio,
                        sm::StyleValue::Number { value: *value },
                    ));
                }
                ("opacity", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Opacity,
                    sm::StyleValue::Number { value: *value },
                )),
                ("tabSize", RuntimeValue::Number(value)) if value.is_finite() && *value >= 0.0 => {
                    parsed.push((
                        sm::StyleProperty::TabSize,
                        sm::StyleValue::Number { value: *value },
                    ));
                }
                (_, RuntimeValue::String(raw)) if !key.starts_with("--") => {
                    let raw_value = raw.trim();
                    let (value_without_importance, importance) =
                        dui_css::syntax::split_declaration_importance(raw_value);
                    // A style object is script data handed to a UI runtime, not CSS
                    // text: a trailing `!important` is not declaration syntax here, so
                    // the runtime decides what (if anything) it applies.
                    let runtime_decides = importance == Some(true);
                    parsed_importance = if runtime_decides { None } else { importance };
                    let raw = if runtime_decides {
                        value_without_importance.to_owned()
                    } else {
                        raw_value.to_owned()
                    };
                    let text = format!("{css_key}: {raw_value};");
                    let from = sm::StyleSource {
                        syntax: sm::StyleSyntax::Inline,
                        text: text.clone(),
                        location: location.clone(),
                    };
                    parsed_text = Some(text.clone());
                    let declaration = dui_css::expand_declaration(&css_key, &raw, false, from);
                    let mut recorded = false;
                    let shared_background = background_input.is_some()
                        && dui_css::cascade::background_input_property(&css_key);
                    let shared_mask =
                        mask_input.is_some() && dui_css::mask::input_property(&css_key);
                    for longhand in declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                    {
                        let properties = if runtime_decides {
                            dui_css::properties::affected(&longhand.css_property)
                        } else {
                            let projected = dui_css::properties::projected(
                                &longhand.css_property,
                                &longhand.value,
                            );
                            // `projected` lists both inline sides for a physical inline margin
                            // or padding; in horizontal-tb ltr the longhand names one of them.
                            let inline_side = matches!(
                                longhand.css_property.as_str(),
                                "margin-left" | "margin-right" | "padding-left" | "padding-right"
                            );
                            match cascade::horizontal_ltr_target(&longhand.css_property) {
                                Some(property) if inline_side && projected.contains(&property) => {
                                    vec![property]
                                }
                                Some(_) | None => projected,
                            }
                        };
                        // A logical corner names a physical one only in a proven writing
                        // mode, which a style object does not give.
                        let logical_corner =
                            dui_css::simple::logical_corner_shape(&longhand.css_property).is_some();
                        if dui_css::motion::CSS_PROPERTIES.contains(&longhand.css_property.as_str())
                        {
                            dui_css::motion::record_inline(
                                unmodeled,
                                unresolved,
                                &longhand.css_property,
                                &text,
                                location,
                            );
                            recorded = true;
                            continue;
                        }
                        for property in properties {
                            if Some(property) == composed_property {
                                recorded = true;
                                continue;
                            }
                            if logical_corner_wins
                                && dui_css::simple::physical_corner_shape(&longhand.css_property)
                            {
                                recorded = true;
                                continue;
                            }
                            if logical_corner && !runtime_decides {
                                parsed.push((
                                    property,
                                    sm::StyleValue::Unresolved {
                                        text: raw.clone(),
                                        reason: LOGICAL_CORNER_WRITING_MODE.into(),
                                        refinement: None,
                                    },
                                ));
                                continue;
                            }
                            if shared_background
                                && dui_css::cascade::background_composed_model_property(property)
                                || shared_mask && property == sm::StyleProperty::MaskLayers
                            {
                                continue;
                            }
                            let value = if runtime_decides {
                                sm::StyleValue::Unresolved {
                                    text: raw_value.to_owned(),
                                    reason: dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON.into(),
                                    refinement: None,
                                }
                            } else if let Some(radius) = dui_css::corner_radius::inline_value(
                                &longhand.css_property,
                                property,
                                &longhand.value,
                            ) {
                                radius
                            } else if sm::accepts_style_value(property, &longhand.value)
                                || cascade::border_width_keyword_value(property, &longhand.value)
                                || cascade::outline_width_keyword_value(property, &longhand.value)
                            {
                                longhand.value.clone()
                            } else {
                                sm::StyleValue::Unresolved {
                                    text: raw.clone(),
                                    reason: NO_NEUTRAL_TYPED_REPRESENTATION.into(),
                                    refinement: None,
                                }
                            };
                            parsed.push((property, value));
                        }
                    }
                    if shared_background && let Some(values) = background_values.take() {
                        parsed.extend(values);
                    }
                    if shared_mask && let Some(value) = mask_value.take() {
                        parsed.push((sm::StyleProperty::MaskLayers, value));
                    }
                    if parsed.is_empty()
                        && !recorded
                        && !css_key.is_empty()
                        && !shared_background
                        && !shared_mask
                    {
                        let effect = dui_css::property_effects::classify(&css_key);
                        if !unmodeled.iter().any(|entry| entry.css_property == css_key) {
                            unmodeled.push(sm::UnmodeledStyle {
                                substituted_value: None,
                                css_property: css_key.clone(),
                                syntax: sm::StyleSyntax::Inline,
                                text: text.clone(),
                                affects_paint: effect.affects_paint,
                                affects_layout: effect.affects_layout,
                                location: location.clone(),
                            });
                        }
                        if effect.degrades() {
                            unresolved.push(sm::UnresolvedStyle {
                                css_property: Some(css_key.clone()),
                                syntax: sm::StyleSyntax::Inline,
                                text,
                                reason: format!("unmodeled property {css_key}"),
                                location: location.clone(),
                            });
                        }
                    }
                }
                _ => {}
            }
            for (property, value) in parsed {
                let text = parsed_text.clone().unwrap_or_else(|| key.clone());
                self.write_inline(style, property, value, parsed_importance, text, location);
            }
        }
    }

    /// Writes one inline value over what the element already has for the property.
    pub(crate) fn write_inline(
        &self,
        style: &mut Vec<sm::StyleDeclaration>,
        property: sm::StyleProperty,
        value: sm::StyleValue,
        importance: Option<bool>,
        text: String,
        location: &sm::Location,
    ) {
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text,
            location: location.clone(),
        };
        let pending = matches!(
            &value,
            sm::StyleValue::Unresolved { reason, .. }
                if reason == dui_css::syntax::INLINE_COMPOSITION_REASON
        );
        if let Some(existing) = style
            .iter_mut()
            .find(|declaration| declaration.property == property)
        {
            // The executed tree may carry the same inline declaration
            // twice: the host-proven source entry and the live style
            // object. Retain its source only on an exact match. A
            // dynamic source expression still uses the runtime origin.
            let same_inline = self.executed_document
                && existing.from.syntax == sm::StyleSyntax::Inline
                && existing.from.text == from.text
                && (pending || existing.value == value && existing.important == importance)
                && existing.when.is_none()
                && existing.cascade.is_none();
            if pending {
                existing.when = None;
            }
            existing.value = value;
            existing.important = importance;
            existing.cascade = None;
            if !same_inline {
                existing.from = from;
            }
            return;
        }
        style.push(sm::StyleDeclaration {
            important: importance,
            property,
            value,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from,
        });
    }
}
