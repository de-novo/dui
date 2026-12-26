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
        "mask" => dui_css::mask::inputs().any(|input| input == css_property),
        "mask-position" => dui_css::mask::POSITION_AXES.contains(&css_property),
        "perspective-origin" => matches!(
            css_property,
            "-webkit-perspective-origin-x" | "-webkit-perspective-origin-y"
        ),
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

/// The value a declaration gives one of `css_properties`, or the shorthand they are parts of.
/// Whether it gives one depends on the names it writes alone.
pub(super) fn declared_value<'a>(
    declaration: &'a sm::BuiltCssDeclaration,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Option<Cow<'a, sm::StyleValue>> {
    let written = |name: &str| {
        let mut longhands = declaration.longhands.iter();
        longhands.find(|longhand| longhand.css_property == name)
    };
    let direct = declaration
        .longhands
        .iter()
        .find(|longhand| css_properties.contains(&longhand.css_property))
        .or_else(|| shorthand_alias.and_then(written))
        .or_else(|| {
            declaration
                .omitted_longhand_resets
                .iter()
                .find(|longhand| css_properties.contains(&longhand.css_property))
        });
    if let Some(longhand) = direct {
        return Some(Cow::Borrowed(&longhand.value));
    }
    let own = written(&declaration.css_property);
    // CSS's background shorthand participates in background-color even when the
    // shorthand cannot be decomposed locally. The opaque text remains unresolved:
    // it is evidence that the cascade participant exists, never a guessed color.
    if declaration.css_property == "background" && css_properties.contains("background-color") {
        return own
            .map(|longhand| Cow::Borrowed(&longhand.value))
            .or_else(|| {
                Some(Cow::Owned(sm::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: "Cannot decompose CSS shorthand locally".into(),
                    refinement: None,
                }))
            });
    }
    own.filter(|_| {
        let mut wanted = css_properties.iter();
        wanted.any(|property| shorthand_covers(&declaration.css_property, property))
    })
    .map(|longhand| Cow::Borrowed(&longhand.value))
}

/// What the last declaration of `css_properties` in the rule contributes.
pub(super) fn contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Option<Contribution<'a>> {
    let mut declarations = rule.declarations.iter().enumerate().rev();
    declarations.find_map(|(declaration_index, declaration)| {
        let value = declared_value(declaration, css_properties, shorthand_alias)?;
        Some(Contribution {
            value,
            from: &declaration.from,
            declaration_css_property: declaration.css_property.as_str(),
            declaration_index,
            important: declaration.important,
        })
    })
}
