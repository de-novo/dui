//! Expands any declaration to the longhands it sets.

use super::background::expand_background;
use super::border::{
    expand_border, expand_border_axis, expand_border_image, expand_mask_box_image, expand_outline,
};
use super::expansion::Expansion;
use super::flex::{expand_flex, expand_flex_flow, expand_place};
use super::font::{expand_font, expand_font_variant, font_targets};
use super::list_style::parse_list_style;
use super::targets::shorthand_targets;
use super::text_decoration::parse_text_decoration;
use super::text_wrap::expand_text_wrap;
use super::words::fixed_shape_var_shorthand;
use super::{box_sides, grid};
use crate::cascade::container::names::container_shorthand_parts;
use crate::cascade::unresolved::unresolved_declaration;
use crate::css_text::{css_wide_keyword, css_words};
use crate::legacy::LegacyValue;
use dui_core::source_model as m;

const SUBSTITUTION_REQUIRED: &str =
    "CSS custom property substitution is required before shorthand decomposition";

pub fn expand_declaration(
    name: &str,
    value: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let (name, legacy) = crate::legacy::standard_declaration(name, value);
    let value = match &legacy {
        LegacyValue::Standard(value) => value.as_ref(),
        LegacyValue::Unsupported(reason) => {
            return unresolved_declaration(name, value, reason, important, from);
        }
        LegacyValue::Invalid => {
            return unresolved_declaration(
                name,
                value,
                "Invalid value for a legacy CSS property",
                important,
                from,
            );
        }
    };
    // An empty value never matches a standard property's grammar, so the declaration is
    // invalid at parse time (CSS Syntax 3 §5.4.6, CSS Cascade 4 §3). Keep the evidence
    // as unresolved with the declaration text, never as an empty value.
    if !name.starts_with("--") && value.trim().is_empty() {
        let text = if from.text.trim().is_empty() {
            format!("{name}:")
        } else {
            from.text.clone()
        };
        return unresolved_declaration(
            name,
            &text,
            "Empty CSS declaration value is invalid",
            important,
            from,
        );
    }
    let expansion = whole_shorthand(name, value).unwrap_or_else(|| expand(name, value));
    expansion.finish(name, important, from)
}

/// Expands a shorthand whose value gives every longhand the same evidence: a CSS-wide keyword,
/// or a custom property that may hold any number of parts.
fn whole_shorthand<'v>(name: &str, value: &'v str) -> Option<Expansion<'v>> {
    let targets: Vec<&str> = if name == "font" {
        font_targets().collect()
    } else {
        shorthand_targets(name)?
    };
    let mut expansion = Expansion::new(value);
    if let Some(keyword) = css_wide_keyword(value) {
        expansion.set_all(targets.into_iter().map(|property| (property, keyword)));
        return Some(expansion);
    }
    if !value.contains("var(") || fixed_shape_var_shorthand(name, value) {
        return None;
    }
    // CSS Backgrounds 3 §4.4: whatever the variable holds, `border` resets the border
    // image. A lone `var()` can still become a CSS-wide keyword, which would not.
    let resets_border_image = name == "border" && css_words(value).len() > 1;
    // `font` resets `font-size-adjust` in the same way.
    let resets_size_adjust = name == "font" && css_words(value).len() > 1;
    for property in targets {
        if resets_border_image && let Some(initial) = crate::border_image::initial(property) {
            expansion.reset(property, initial);
        } else if resets_size_adjust && property == "font-size-adjust" {
            expansion.reset(property, "none");
        } else {
            expansion.set_unresolved(property, SUBSTITUTION_REQUIRED);
        }
    }
    Some(expansion)
}

fn expand<'v>(name: &str, value: &'v str) -> Expansion<'v> {
    let mut expansion = Expansion::new(value);
    let into = &mut expansion;
    if let Some(sides) = super::targets::scroll_axis(name) {
        box_sides::axes(name, *sides, into);
        return expansion;
    }
    match name {
        "padding" | "margin" | "inset" => box_sides::sides(name, into),
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block" | "inset-inline"
        | "inset-block" => box_sides::logical_sides(name, into),
        "gap" | "grid-gap" => box_sides::axes(name, ["row-gap", "column-gap"], into),
        "overflow" => box_sides::axes(name, ["overflow-x", "overflow-y"], into),
        "border-width" | "border-style" | "border-color" => box_sides::border_sides(name, into),
        "border" => expand_border(name, &["top", "right", "bottom", "left"], into),
        "border-top" => expand_border(name, &["top"], into),
        "border-right" => expand_border(name, &["right"], into),
        "border-bottom" => expand_border(name, &["bottom"], into),
        "border-left" => expand_border(name, &["left"], into),
        "border-inline-start" => expand_border(name, &["inline-start"], into),
        "border-inline-end" => expand_border(name, &["inline-end"], into),
        "border-block-start" => expand_border(name, &["block-start"], into),
        "border-block-end" => expand_border(name, &["block-end"], into),
        "border-inline" => expand_border(name, &["inline-start", "inline-end"], into),
        "border-block" => expand_border(name, &["block-start", "block-end"], into),
        "border-inline-width"
        | "border-block-width"
        | "border-inline-style"
        | "border-block-style"
        | "border-inline-color"
        | "border-block-color" => expand_border_axis(name, into),
        "outline" => expand_outline(name, into),
        "border-image" => expand_border_image(name, into),
        "-webkit-mask-box-image" => expand_mask_box_image(name, into),
        "background" => expand_background(name, into),
        "mask" => match crate::mask::shorthand_longhands(value) {
            Some(parts) => into.set_all(parts),
            None => into.fail_shorthand(name),
        },
        "grid-template" => grid::template(name, into),
        "grid" => grid::grid(name, into),
        "grid-column" | "grid-row" => grid::line_pair(name, into),
        "grid-area" => grid::area(name, into),
        "columns" => grid::columns(name, into),
        "flex" => expand_flex(name, into),
        "flex-flow" => expand_flex_flow(name, into),
        "place-items" => expand_place(name, ["align-items", "justify-items"], into),
        "place-self" => expand_place(name, ["align-self", "justify-self"], into),
        "place-content" => expand_place(name, ["align-content", "justify-content"], into),
        "font-variant" => expand_font_variant(name, into),
        "font" => expand_font(into),
        "font-synthesis" => {
            // The cascade also needs the retired switch so that a request to disable
            // synthesis can be reported, even though it has no simple style.
            let Some(parts) = crate::simple_shorthand::font_synthesis(&css_words(value)) else {
                into.fail_shorthand(name);
                return expansion;
            };
            for (property, part) in parts {
                if let Some(value) = part {
                    into.set(property, &value);
                }
            }
        }
        "text-wrap" => expand_text_wrap(name, into),
        "text-decoration" => match parse_text_decoration(value) {
            Some(parts) => into.set_all(parts),
            None => into.fail_shorthand(name),
        },
        "list-style" => match parse_list_style(value) {
            Some(parts) => into.set_all(parts),
            None => into.fail_shorthand(name),
        },
        "container" => expand_container(name, into),
        "marker" => {
            into.set_all(
                ["marker-start", "marker-mid", "marker-end"]
                    .map(|property| (property, value.trim())),
            );
        }
        "page-break-inside" | "-webkit-column-break-inside" => expand_legacy_break_inside(into),
        // Two model longhands share this one CSS declaration. Keep the declaration
        // atomically as cascade evidence; expansion projects it into each axis only
        // after the winning declaration and custom properties are known.
        "transform-origin" => into.set_unresolved(
            "transform-origin",
            if value.contains("var(") && css_wide_keyword(value).is_none() {
                SUBSTITUTION_REQUIRED
            } else {
                "CSS multi-model property requires cascade-time axis projection"
            },
        ),
        "-webkit-appearance" => into.set("appearance", value),
        _ if crate::simple_shorthand::targets(name).is_some() => expand_simple(name, into),
        _ => into.set(name, value),
    }
    expansion
}

/// CSS Containment 3 §4.3: `<'container-name'> [ / <'container-type'> ]?` where the
/// omitted longhand resets to its initial value like every shorthand expansion.
fn expand_container(name: &str, expansion: &mut Expansion<'_>) {
    let Some((names, type_)) = container_shorthand_parts(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    let names = if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(" ")
    };
    expansion.set("container-name", &names);
    expansion.set("container-type", &type_);
}

/// CSS Fragmentation 3 §3.4: `page-break-inside` is a legacy shorthand of
/// `break-inside` that accepts only `auto | avoid`; engines parse
/// `-webkit-column-break-inside` with the same grammar. Any other value is not a
/// `break-inside` value of this declaration, so it never becomes one.
fn expand_legacy_break_inside(expansion: &mut Expansion<'_>) {
    let keyword = expansion.value.trim().to_ascii_lowercase();
    if matches!(keyword.as_str(), "auto" | "avoid") {
        expansion.set("break-inside", &keyword);
    } else {
        expansion.set_unresolved(
            "break-inside",
            "A legacy break-inside shorthand accepts only auto | avoid",
        );
    }
}

fn expand_simple(name: &str, expansion: &mut Expansion<'_>) {
    let Some(parts) = crate::simple_shorthand::expand(name, expansion.value) else {
        return expansion.fail(crate::simple_shorthand::targets(name).unwrap_or_default());
    };
    for (property, part) in parts {
        if let Some(part) = part {
            expansion.set(property, &part);
        } else if let Some(facts) = crate::property_values::facts(property) {
            expansion.reset(property, &facts.initial);
        }
    }
}
