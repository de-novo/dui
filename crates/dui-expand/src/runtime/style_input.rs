//! Style objects as the CSS declarations they stand for.

use super::value::{RuntimeObject, RuntimeValue};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A logical corner shape in a style object names no physical corner without a proven
/// writing mode.
pub(crate) const LOGICAL_CORNER_WRITING_MODE: &str =
    "a logical corner shape names a physical corner only in a proven writing mode";

pub(crate) const NO_NEUTRAL_TYPED_REPRESENTATION: &str =
    "CSS value has no neutral typed representation for this property";

pub(crate) fn runtime_style_css_key(key: &str) -> String {
    key.chars()
        .flat_map(|character| {
            if character.is_ascii_uppercase() {
                vec!['-', character.to_ascii_lowercase()]
            } else {
                vec![character]
            }
        })
        .collect()
}

/// Style-object keys whose numbers the model takes directly, and custom properties, whose
/// numbers stay as written.
pub(crate) fn runtime_number_typed_key(key: &str) -> bool {
    matches!(
        key,
        "width" | "height" | "aspectRatio" | "opacity" | "tabSize"
    ) || key.starts_with("--")
}

/// The declaration text a number in a runtime style object stands for: the bare number when
/// the property grammar takes one (unitless properties and `0`), otherwise a `px` length.
/// `None` when the grammar proves neither, so the value stays unresolved.
pub(crate) fn runtime_number_css(css_property: &str, number: f64) -> Option<String> {
    if !number.is_finite() {
        return None;
    }
    let bare = format!("{number}");
    if matches!(
        dui_css::grammar::validate_value(css_property, &bare),
        dui_css::grammar::GrammarVerdict::Valid
    ) {
        return Some(bare);
    }
    let length = format!("{bare}px");
    match dui_css::grammar::validate_value(css_property, &length) {
        dui_css::grammar::GrammarVerdict::Valid => Some(length),
        dui_css::grammar::GrammarVerdict::Invalid | dui_css::grammar::GrammarVerdict::Unknown => {
            None
        }
    }
}

pub(crate) fn runtime_background_input(
    object: &RuntimeObject,
) -> Option<dui_css::cascade::BackgroundInput<'_>> {
    let mut input = dui_css::cascade::BackgroundInput::default();
    let mut runtime_decides_importance = false;
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        if !dui_css::cascade::background_input_property(&css_key) {
            continue;
        }
        let raw_value = raw.trim();
        let (_value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        if importance == Some(true) {
            runtime_decides_importance = true;
            continue;
        }
        input.push(&css_key, raw_value);
    }
    (input.present() && !runtime_decides_importance).then_some(input)
}

/// The inline declarations of one model value that is composed from several CSS properties.
pub(crate) struct ComposedInline {
    /// The declarations as one CSS declaration list.
    pub(crate) text: String,
    /// Why the list does not tell what is declared.
    pub(crate) unknown: Option<&'static str>,
}

pub(crate) const UNKNOWN_INLINE_INPUT: &str =
    "a style object value that composes with others is not known";

/// Reads the inline inputs of `property`. `None` when the object has none.
pub(crate) fn composed_inline(
    property: sm::StyleProperty,
    fields: &[(&String, &RuntimeValue)],
    ordered: bool,
    inline_css: Option<&str>,
) -> Option<ComposedInline> {
    let input = |name: &str| dui_css::properties::composition_input(name) == Some(property);
    let mut unknown = None;
    let mut present = false;
    let mut declarations = Vec::new();
    for (key, value) in fields {
        let name = runtime_style_css_key(key);
        if !input(&name) {
            continue;
        }
        let raw = match value {
            RuntimeValue::Undefined | RuntimeValue::Null => continue,
            RuntimeValue::String(raw) => raw.trim().to_owned(),
            // A runtime passes the number through, except where CSS needs a length.
            RuntimeValue::Number(number) if number.is_finite() && name == "border" => {
                format!("{number}px")
            }
            RuntimeValue::Number(number) if number.is_finite() => number.to_string(),
            _ => {
                unknown = Some(UNKNOWN_INLINE_INPUT);
                continue;
            }
        };
        present = true;
        let (value, importance) = dui_css::syntax::split_declaration_importance(&raw);
        if importance == Some(true) {
            // The runtime decides what an `!important` suffix means in a style object.
            unknown = Some(dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON);
        }
        if !dui_css::legacy::invalid_declaration(&name, value) {
            declarations.push((name, raw));
        }
    }
    if !present {
        return None;
    }
    // The style text of an executed element also keeps the order and the importance.
    if let Some(css) = inline_css {
        let text = dui_css::split_declarations(css)
            .iter()
            .filter_map(|piece| {
                let (name, raw) = piece.split_once(':')?;
                let name = dui_css::supports::declaration_property_name(name.trim())?;
                let value = dui_css::syntax::split_declaration_importance(raw.trim()).0;
                (input(&name) && !dui_css::legacy::invalid_declaration(&name, value))
                    .then(|| format!("{name}: {};", raw.trim()))
            })
            .collect::<Vec<_>>();
        if !text.is_empty() {
            return Some(ComposedInline {
                text: text.join(" "),
                unknown: None,
            });
        }
    }
    if unknown.is_none()
        && !ordered
        && declarations.len() > 1
        && declarations.iter().any(|(name, _)| {
            matches!(
                name.as_str(),
                "border" | "border-image" | "-webkit-mask-box-image"
            )
        })
    {
        unknown = Some(dui_css::border_image::UNORDERED_SHORTHAND);
    }
    Some(ComposedInline {
        text: declarations
            .iter()
            .map(|(name, raw)| format!("{name}: {raw};"))
            .collect::<Vec<_>>()
            .join(" "),
        unknown,
    })
}

pub(crate) fn runtime_mask_input(object: &RuntimeObject) -> Option<dui_css::mask::MaskInput<'_>> {
    let mut input = dui_css::mask::MaskInput::default();
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        if !dui_css::mask::input_property(&css_key) {
            continue;
        }
        let raw_value = raw.trim();
        if dui_css::syntax::split_declaration_importance(raw_value).1 == Some(true) {
            // The runtime decides what an `!important` suffix means in a style object.
            return None;
        }
        input.push(&css_key, raw_value);
    }
    // Object keys are stored sorted, so two mask keys may have been written in either
    // order. Order matters only where two keys give one longhand different values, such
    // as a shorthand that resets a longhand written before it.
    let mut longhands: BTreeMap<&str, String> = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        let mut own = dui_css::mask::MaskInput::default();
        if !own.push(&css_key, raw.trim()) {
            continue;
        }
        for longhand in dui_css::mask::inputs() {
            let Some(value) = own.declared(longhand) else {
                continue;
            };
            if longhand == "mask-position"
                && dui_css::mask::POSITION_AXES
                    .iter()
                    .any(|axis| longhands.contains_key(*axis))
                || dui_css::mask::POSITION_AXES.contains(&longhand)
                    && longhands.contains_key("mask-position")
            {
                conflicts.insert(key.as_str());
            }
            match longhands.get(longhand) {
                Some(earlier) if earlier != value => {
                    conflicts.insert(key.as_str());
                }
                Some(_) => {}
                None => {
                    longhands.insert(longhand, value.to_owned());
                }
            }
        }
    }
    if !conflicts.is_empty() {
        let keys: Vec<String> = object
            .fields
            .keys()
            .map(|key| runtime_style_css_key(key))
            .filter(|key| dui_css::mask::input_property(key))
            .collect();
        input.fail(format!(
            "{}: declaration order in the style object is unknown",
            keys.join(", ")
        ));
    }
    input.present().then_some(input)
}

/// Negative keys in a left-to-right object merge. Only keys excluded by every open
/// spread input remain impossible; an explicit merged field always wins over them.
pub(crate) fn merged_excluded_keys<'a>(
    objects: impl Iterator<Item = &'a Rc<RuntimeObject>>,
    fields: &BTreeMap<String, RuntimeValue>,
    closed: bool,
) -> BTreeSet<String> {
    if closed {
        return BTreeSet::new();
    }
    let open: Vec<_> = objects.filter(|object| !object.closed).collect();
    let Some((first, rest)) = open.split_first() else {
        return BTreeSet::new();
    };
    let mut excluded = first.excluded_keys.clone();
    for object in rest {
        excluded = excluded
            .intersection(&object.excluded_keys)
            .cloned()
            .collect();
    }
    for key in fields.keys() {
        excluded.remove(key);
    }
    excluded
}
