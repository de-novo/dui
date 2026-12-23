//! What one rule contributes to a property: the longhand value and its place in the cascade order.

use dui_core::source_model as sm;
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(super) fn layer_rank(table: &sm::BuiltCssCascade, layer: Option<&str>, important: bool) -> i64 {
    let count = table.layers.len() as i64;
    let position = layer
        .and_then(|name| table.layers.iter().position(|layer| layer.name == name))
        .map(|position| position as i64);
    if important {
        const BASE: i64 = 1_000_000;
        match position {
            Some(position) => BASE - (position + 1),
            None => BASE - (count + 1),
        }
    } else {
        match position {
            Some(position) => position + 1,
            None => count + 1,
        }
    }
}

pub(super) type Rank = (u8, i64, [u32; 3], u32);

#[derive(Clone)]
pub(super) struct Contribution<'a> {
    pub(super) value: Cow<'a, sm::StyleValue>,
    pub(super) from: &'a sm::StyleSource,
    pub(super) declaration_css_property: &'a str,
    pub(super) declaration_index: usize,
    pub(super) important: bool,
}

pub(super) fn shorthand_covers(shorthand: &str, css_property: &str) -> bool {
    if shorthand == css_property
        || dui_css::simple_shorthand::targets(shorthand)
            .is_some_and(|targets| targets.contains(&css_property))
    {
        return true;
    }
    match shorthand {
        "marker" => matches!(css_property, "marker-start" | "marker-mid" | "marker-end"),
        "border-image" => dui_css::border_image::longhand(css_property),
        "-webkit-mask-box-image" => dui_css::mask_border::longhand(css_property),
        // CSS Backgrounds 3 §4.4: `border` resets the border image too.
        "border" if dui_css::border_image::longhand(css_property) => true,
        // CSS Cascading 5 §3.1: `all` resets every property except custom
        // properties, `direction`, and `unicode-bidi`.
        "all" => {
            !css_property.starts_with("--") && !matches!(css_property, "direction" | "unicode-bidi")
        }
        "padding" => matches!(
            css_property,
            "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
        ),
        "padding-inline" => matches!(
            css_property,
            "padding-inline-start" | "padding-inline-end" | "padding-left" | "padding-right"
        ),
        "padding-block" => matches!(
            css_property,
            "padding-block-start" | "padding-block-end" | "padding-top" | "padding-bottom"
        ),
        "margin" => matches!(
            css_property,
            "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
        ),
        "margin-inline" => matches!(
            css_property,
            "margin-inline-start" | "margin-inline-end" | "margin-left" | "margin-right"
        ),
        "margin-block" => matches!(
            css_property,
            "margin-block-start" | "margin-block-end" | "margin-top" | "margin-bottom"
        ),
        "inset" => matches!(css_property, "top" | "right" | "bottom" | "left"),
        "place-items" => matches!(css_property, "align-items" | "justify-items"),
        "place-self" => matches!(css_property, "align-self" | "justify-self"),
        "place-content" => matches!(css_property, "align-content" | "justify-content"),
        "inset-inline" => matches!(
            css_property,
            "inset-inline-start" | "inset-inline-end" | "left" | "right"
        ),
        "inset-block" => matches!(
            css_property,
            "inset-block-start" | "inset-block-end" | "top" | "bottom"
        ),
        "mask" => dui_css::mask::LONGHANDS.contains(&css_property),
        "background" => matches!(
            css_property,
            "background-color"
                | "background-image"
                | "background-position"
                | "background-position-x"
                | "background-position-y"
                | "background-size"
                | "background-repeat"
                | "background-origin"
                | "background-clip"
                | "background-attachment"
        ),
        "border-inline" | "border-block" => {
            let logical = shorthand == "border-inline";
            css_property.starts_with(if logical {
                "border-inline-"
            } else {
                "border-block-"
            }) || (logical
                && matches!(
                    css_property,
                    "border-left-width"
                        | "border-left-color"
                        | "border-left-style"
                        | "border-right-width"
                        | "border-right-color"
                        | "border-right-style"
                ))
                || (!logical
                    && matches!(
                        css_property,
                        "border-top-width"
                            | "border-top-color"
                            | "border-top-style"
                            | "border-bottom-width"
                            | "border-bottom-color"
                            | "border-bottom-style"
                    ))
        }
        _ => false,
    }
}

pub(super) fn contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Option<Contribution<'a>> {
    let mut best: Option<Contribution<'a>> = None;
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        let direct = declaration
            .longhands
            .iter()
            .find(|longhand| css_properties.contains(&longhand.css_property))
            .or_else(|| {
                shorthand_alias.and_then(|alias| {
                    declaration
                        .longhands
                        .iter()
                        .find(|longhand| longhand.css_property == alias)
                })
            });
        let reset = declaration
            .omitted_longhand_resets
            .iter()
            .find(|longhand| css_properties.contains(&longhand.css_property));
        let selected = match (direct, reset) {
            (Some(longhand), _) => Some(Cow::Borrowed(&longhand.value)),
            (None, Some(longhand)) => Some(Cow::Borrowed(&longhand.value)),
            (None, None) => None,
        };
        // CSS's background shorthand participates in background-color even when the
        // shorthand cannot be decomposed locally. The opaque text remains unresolved:
        // it is evidence that the cascade participant exists, never a guessed color.
        let selected = selected.or_else(|| {
            if declaration.css_property == "background"
                && css_properties.contains("background-color")
            {
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == "background")
                    .map(|longhand| Cow::Borrowed(&longhand.value))
                    .or(Some(Cow::Owned(sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: "Cannot decompose CSS shorthand locally".into(),
                        refinement: None,
                    })))
            } else if css_properties
                .iter()
                .any(|property| shorthand_covers(&declaration.css_property, property))
                && declaration
                    .longhands
                    .iter()
                    .any(|longhand| longhand.css_property == declaration.css_property)
            {
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == declaration.css_property)
                    .map(|longhand| Cow::Borrowed(&longhand.value))
            } else {
                None
            }
        });
        if let Some(value) = selected {
            let candidate = Contribution {
                value,
                from: &declaration.from,
                declaration_css_property: declaration.css_property.as_str(),
                declaration_index,
                important: declaration.important,
            };
            if best
                .as_ref()
                .is_none_or(|old| candidate.declaration_index >= old.declaration_index)
            {
                best = Some(candidate);
            }
        }
    }
    best
}
