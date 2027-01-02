//! Writes the style object of an element over the declarations read from its source.

use super::state::Expander;
use crate::cascade;
use crate::inputs::declared_fields;
use crate::runtime::style_input::{
    ComposedInline, LOGICAL_CORNER_WRITING_MODE, NO_NEUTRAL_TYPED_REPRESENTATION, composed_inline,
    runtime_background_input, runtime_mask_input, runtime_number_css, runtime_number_typed_key,
    runtime_style_css_key,
};
use crate::runtime::value::{RuntimeObject, RuntimeValue};
use dui_core::source_model as sm;

type Declared = (sm::StyleProperty, sm::StyleValue);

/// The style lists of the element that is expanded.
pub(crate) struct ElementStyle<'e> {
    pub(crate) style: &'e mut Vec<sm::StyleDeclaration>,
    pub(crate) unresolved: &'e mut Vec<sm::UnresolvedStyle>,
    pub(crate) unmodeled: &'e mut Vec<sm::UnmodeledStyle>,
    pub(crate) location: &'e sm::Location,
}

/// What one key of a style object declares.
struct KeyDeclarations {
    values: Vec<Declared>,
    importance: Option<bool>,
    text: String,
}

/// One string value of a style object, read as a CSS declaration.
struct StringDeclaration<'v> {
    written: &'v str,
    value: &'v str,
    text: String,
    /// A style object is script data handed to a UI runtime, not CSS text: a trailing
    /// `!important` is not declaration syntax here, so the runtime decides what (if anything)
    /// it applies.
    runtime_decides: bool,
}

struct InlineWriter<'e> {
    executed_document: bool,
    target: ElementStyle<'e>,
    /// Properties composed from several keys. `None` once written.
    composed: Vec<(sm::StyleProperty, Option<ComposedInline>)>,
    /// The values all background keys give together. Empty once written.
    background: Option<Vec<Declared>>,
    /// The value all mask keys give together. Empty once written.
    mask: Option<Vec<Declared>>,
    logical_corner_wins: bool,
}

impl<'a> Expander<'a> {
    pub(crate) fn apply_runtime_style_object(
        &self,
        target: ElementStyle<'_>,
        object: &RuntimeObject,
        inline_css: Option<&str>,
    ) {
        let (fields, ordered) =
            declared_fields(object, inline_css, target.style, target.unresolved);
        let composed = [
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
        let mut writer = InlineWriter {
            executed_document: self.executed_document,
            target,
            composed,
            background: runtime_background_input(object)
                .map(|input| dui_css::cascade::compose_background(&input)),
            mask: runtime_mask_input(object).map(|input| {
                vec![(
                    sm::StyleProperty::MaskLayers,
                    dui_css::mask::compose(&input),
                )]
            }),
            // Without an order, a logical corner can be the last one for any physical corner.
            logical_corner_wins: !ordered && fields.iter().any(declares_logical_corner),
        };
        if Self::complete_scalar_style(object) {
            writer.drop_proven_records(&fields);
        }
        for (key, value) in fields {
            writer.write_key(key, value);
        }
    }
}

fn declares_logical_corner((key, value): &(&String, &RuntimeValue)) -> bool {
    let logical = |name: &str| dui_css::simple::logical_corner_shape(name).is_some();
    let key = runtime_style_css_key(key);
    matches!(value, RuntimeValue::String(_))
        && (logical(&key)
            || dui_css::simple_shorthand::targets(&key)
                .is_some_and(|targets| targets.iter().any(|name| logical(name))))
}

/// Whether the text of an inline record starts with the key, in either spelling.
fn records_key(text: &str, key: &str, css_key: &str) -> bool {
    let text = text.trim_start();
    text.starts_with(&format!("{key}:")) || text.starts_with(&format!("{css_key}:"))
}

impl InlineWriter<'_> {
    /// Drops what the extraction could not resolve, because the whole object is known. A number
    /// the grammar proves neither as a bare number nor as a length keeps its record.
    fn drop_proven_records(&mut self, fields: &[(&String, &RuntimeValue)]) {
        let unproven: Vec<(&str, String)> = fields
            .iter()
            .filter_map(|(key, value)| {
                let RuntimeValue::Number(number) = value else {
                    return None;
                };
                let css_key = runtime_style_css_key(key);
                (!runtime_number_typed_key(key) && runtime_number_css(&css_key, *number).is_none())
                    .then_some((key.as_str(), css_key))
            })
            .collect();
        self.target.unresolved.retain(|item| {
            item.syntax != sm::StyleSyntax::Inline
                || unproven
                    .iter()
                    .any(|(key, css_key)| records_key(&item.text, key, css_key))
        });
    }

    fn write_key(&mut self, key: &str, value: &RuntimeValue) {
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
                    None => return,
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
            self.target.unresolved.retain(|item| {
                item.syntax != sm::StyleSyntax::Inline || !records_key(&item.text, key, &css_key)
            });
        }
        if matches!(value, RuntimeValue::Undefined | RuntimeValue::Null) {
            return;
        }
        let composed_property =
            dui_css::properties::composition_input(&css_key).filter(|property| {
                self.composed
                    .iter()
                    .any(|(composed, _)| composed == property)
            });
        if let Some(property) = composed_property {
            self.write_composed(property);
            if css_key != "border" {
                return;
            }
        }
        let declared = match value {
            RuntimeValue::Number(number) => KeyDeclarations {
                values: typed_number(key, *number).into_iter().collect(),
                importance: Some(false),
                text: key.to_owned(),
            },
            RuntimeValue::String(raw) if !key.starts_with("--") => {
                self.string_declarations(&css_key, raw, composed_property)
            }
            _ => return,
        };
        for (property, value) in declared.values {
            self.write(property, value, declared.importance, declared.text.clone());
        }
    }

    /// Writes a composed value at its first key. The cascade pass composes the declarations with
    /// the rule winners.
    fn write_composed(&mut self, property: sm::StyleProperty) {
        let Some(inline) = self
            .composed
            .iter_mut()
            .find(|(composed, _)| *composed == property)
            .and_then(|(_, inline)| inline.take())
        else {
            return;
        };
        if inline.text.is_empty() && inline.unknown.is_none() {
            self.target.style.retain(|declaration| {
                declaration.property != property
                    || declaration.from.syntax != sm::StyleSyntax::Inline
                    || declaration.when.is_some()
            });
            return;
        }
        let reason = inline
            .unknown
            .unwrap_or(dui_css::syntax::INLINE_COMPOSITION_REASON);
        let value = unresolved_value(&inline.text, reason);
        let importance =
            (reason != dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON).then_some(false);
        self.write(property, value, importance, inline.text);
    }

    fn string_declarations(
        &mut self,
        css_key: &str,
        raw: &str,
        composed_property: Option<sm::StyleProperty>,
    ) -> KeyDeclarations {
        let written = raw.trim();
        let (without_importance, importance) =
            dui_css::syntax::split_declaration_importance(written);
        let runtime_decides = importance == Some(true);
        let string = StringDeclaration {
            written,
            value: if runtime_decides {
                without_importance
            } else {
                written
            },
            text: format!("{css_key}: {written};"),
            runtime_decides,
        };
        let shared_background =
            self.background.is_some() && dui_css::cascade::background_input_property(css_key);
        let shared_mask = self.mask.is_some() && dui_css::mask::input_property(css_key);
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: string.text.clone(),
            location: self.target.location.clone(),
        };
        let declaration = dui_css::expand_declaration(css_key, string.value, false, from);
        let mut values = Vec::new();
        let mut recorded = false;
        for longhand in declaration
            .longhands
            .iter()
            .chain(&declaration.omitted_longhand_resets)
        {
            // A font shorthand also writes the split adjustment. Preserve the
            // original declaration for the same cascade pass as a direct value.
            if css_key == "font" && longhand.css_property == "font-size-adjust" && !runtime_decides
            {
                self.record_unmodeled(&longhand.css_property, &string);
                recorded = true;
                continue;
            }
            if css_key != longhand.css_property
                && dui_css::retired::is_retired(&longhand.css_property)
            {
                recorded = true;
                if !dui_css::retired::changes_nothing(&longhand.css_property, &string.text) {
                    self.record_unmodeled(&longhand.css_property, &string);
                }
                continue;
            }
            if dui_css::motion::CSS_PROPERTIES.contains(&longhand.css_property.as_str()) {
                dui_css::motion::record_inline(
                    self.target.unmodeled,
                    self.target.unresolved,
                    &longhand.css_property,
                    &string.text,
                    self.target.location,
                );
                recorded = true;
                continue;
            }
            for property in string.properties(longhand) {
                if Some(property) == composed_property
                    || self.logical_corner_wins
                        && dui_css::simple::physical_corner_shape(&longhand.css_property)
                {
                    recorded = true;
                    continue;
                }
                let names_logical_corner = !string.runtime_decides
                    && dui_css::simple::logical_corner_shape(&longhand.css_property).is_some();
                let written_together = shared_background
                    && dui_css::cascade::background_composed_model_property(property)
                    || shared_mask && property == sm::StyleProperty::MaskLayers;
                if names_logical_corner || !written_together {
                    values.push((property, string.model_value(property, longhand)));
                }
            }
        }
        for (shared, together) in [
            (shared_background, &mut self.background),
            (shared_mask, &mut self.mask),
        ] {
            if shared && let Some(together) = together {
                values.append(together);
            }
        }
        if values.is_empty() && !recorded && !shared_background && !shared_mask {
            self.record_unmodeled(css_key, &string);
        }
        KeyDeclarations {
            values,
            importance: if runtime_decides { None } else { importance },
            text: string.text,
        }
    }

    fn record_unmodeled(&mut self, css_key: &str, string: &StringDeclaration<'_>) {
        if css_key.is_empty() {
            return;
        }
        let effect = dui_css::retired::declaration_effect(css_key, &string.text);
        if !(self.target.unmodeled.iter()).any(|entry| entry.css_property == css_key) {
            self.target.unmodeled.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: css_key.to_owned(),
                syntax: sm::StyleSyntax::Inline,
                text: string.text.clone(),
                affects_paint: effect.affects_paint,
                affects_layout: effect.affects_layout,
                location: self.target.location.clone(),
            });
        }
        if effect.degrades() {
            self.target.unresolved.push(sm::UnresolvedStyle {
                css_property: Some(css_key.to_owned()),
                syntax: sm::StyleSyntax::Inline,
                text: string.text.clone(),
                reason: format!("unmodeled property {css_key}"),
                location: self.target.location.clone(),
            });
        }
    }

    /// Writes one inline value over what the element already has for the property.
    fn write(
        &mut self,
        property: sm::StyleProperty,
        value: sm::StyleValue,
        importance: Option<bool>,
        text: String,
    ) {
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text,
            location: self.target.location.clone(),
        };
        let pending = matches!(
            &value,
            sm::StyleValue::Unresolved { reason, .. }
                if reason == dui_css::syntax::INLINE_COMPOSITION_REASON
        );
        if let Some(existing) = self
            .target
            .style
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
        self.target.style.push(sm::StyleDeclaration {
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

impl StringDeclaration<'_> {
    fn properties(&self, longhand: &sm::BuiltCssLonghand) -> Vec<sm::StyleProperty> {
        let name = longhand.css_property.as_str();
        if self.runtime_decides {
            return dui_css::properties::affected(name);
        }
        let projected = dui_css::properties::projected(name, &longhand.value);
        // `projected` lists both inline sides for a physical inline margin or padding; in
        // horizontal-tb ltr the longhand names one of them.
        let inline_side = matches!(
            name,
            "margin-left" | "margin-right" | "padding-left" | "padding-right"
        );
        match cascade::horizontal_ltr_target(name) {
            Some(property) if inline_side && projected.contains(&property) => vec![property],
            Some(_) | None => projected,
        }
    }

    fn model_value(
        &self,
        property: sm::StyleProperty,
        longhand: &sm::BuiltCssLonghand,
    ) -> sm::StyleValue {
        let (name, value) = (longhand.css_property.as_str(), &longhand.value);
        if self.runtime_decides {
            return unresolved_value(self.written, dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON);
        }
        if name.starts_with("font-synthesis-")
            && let Some(keyword) = dui_css::css_wide::css_wide_keyword(self.value.trim())
        {
            use dui_css::css_wide::{Meaning, initial_value, meaning};
            match meaning(name, keyword) {
                Ok(Meaning::Initial(text)) => {
                    if let Some(initial) = initial_value(property, name, text) {
                        return initial;
                    }
                }
                Ok(Meaning::Inherit) => {
                    return sm::StyleValue::Keyword {
                        value: "inherit".into(),
                    };
                }
                Err(reason) => return unresolved_value(self.value, &reason),
            }
        }
        // A logical corner names a physical one only in a proven writing mode, which a style
        // object does not give.
        if dui_css::simple::logical_corner_shape(name).is_some() {
            return unresolved_value(self.value, LOGICAL_CORNER_WRITING_MODE);
        }
        if let Some(radius) = dui_css::corner_radius::inline_value(name, property, value) {
            radius
        } else if sm::accepts_style_value(property, value)
            || cascade::border_width_keyword_value(property, value)
            || cascade::outline_width_keyword_value(property, value)
        {
            value.clone()
        } else {
            unresolved_value(self.value, NO_NEUTRAL_TYPED_REPRESENTATION)
        }
    }
}

fn unresolved_value(text: &str, reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: text.to_owned(),
        reason: reason.to_owned(),
        refinement: None,
    }
}

/// The declaration of a number the model takes directly.
fn typed_number(key: &str, value: f64) -> Option<Declared> {
    let number = sm::StyleValue::Number { value };
    let pixels = sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    };
    match key {
        "width" => Some((sm::StyleProperty::Width, pixels)),
        "height" => Some((sm::StyleProperty::Height, pixels)),
        "aspectRatio" if value.is_finite() && value > 0.0 => {
            Some((sm::StyleProperty::AspectRatio, number))
        }
        "opacity" => Some((sm::StyleProperty::Opacity, number)),
        "tabSize" if value.is_finite() && value >= 0.0 => {
            Some((sm::StyleProperty::TabSize, number))
        }
        _ => None,
    }
}
