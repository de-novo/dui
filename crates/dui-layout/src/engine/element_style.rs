//! The computed style of an element and the display its tag gives it.

use super::{initial_letter, math, ruby, style_values::keyword};
use crate::style::{ComputedStyle, LayoutEnvironment, compute_style};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(super) fn compute_element_style(
    element: &sm::Element,
    parent: &ComputedStyle,
    env: LayoutEnvironment,
) -> ComputedStyle {
    let mut style = compute_style(&element.style, parent, env);
    crate::style::record_element_display(&mut style, default_display(&element.tag));
    initial_letter::float(element, &mut style);
    let block_rtl = style.font_state.block_rtl;
    for property in [sm::StyleProperty::Float, sm::StyleProperty::Clear] {
        let physical = match keyword(&style.values, property) {
            Some("inline-start") => Some(if block_rtl { "right" } else { "left" }),
            Some("inline-end") => Some(if block_rtl { "left" } else { "right" }),
            _ => None,
        };
        if let Some(physical) = physical {
            style.values.insert(
                property,
                sm::StyleValue::Keyword {
                    value: physical.to_owned(),
                },
            );
        }
    }
    // An inline box or a box without its own box is no block container.
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag));
    if matches!(display, "inline" | "contents" | "none") || display.starts_with("ruby") {
        style.font_state.block_rtl_below = block_rtl;
    }
    super::quarter_turns::turn_drawing(&mut style);
    ruby::take_role(&mut style, &element.tag);
    math::depth::settle(&mut style, parent);
    style
}

pub(super) fn inherited_only(style: &ComputedStyle) -> ComputedStyle {
    ComputedStyle {
        values: style
            .values
            .iter()
            .filter(|(property, _)| {
                crate::style::inherited(**property) || **property == sm::StyleProperty::Display
            })
            .map(|(property, value)| (*property, value.clone()))
            .collect(),
        font_size_evidence: style.font_size_evidence,
        unresolved: style.unresolved.clone(),
        unresolved_values: BTreeMap::new(),
        inherited_display: style.inherited_display.clone(),
        font_state: style.font_state,
        ruby: None,
    }
}

fn is_inline_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "br"
            | "big"
            | "cite"
            | "code"
            | "data"
            | "del"
            | "dfn"
            | "em"
            | "font"
            | "acronym"
            | "i"
            | "ins"
            | "kbd"
            | "label"
            | "map"
            | "mark"
            | "nobr"
            | "output"
            | "picture"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "small"
            | "span"
            | "strike"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "tt"
            | "u"
            | "var"
            | "wbr"
            | sm::GENERATED_BEFORE_TAG
            | sm::GENERATED_AFTER_TAG
            | sm::GENERATED_FIRST_LETTER_TAG
    ) || (tag.contains('-') && !tag.contains(':'))
}

/// Default display used when no declaration supplies it.
pub fn default_display(tag: &str) -> &'static str {
    // The `::first-line` style element generates no box; readers apply it to the line.
    if tag == sm::GENERATED_FIRST_LINE_TAG {
        return "none";
    }
    if is_inline_tag(tag) || matches!(tag, "circle" | "path" | "text") {
        "inline"
    } else if matches!(
        tag,
        "input"
            | "select"
            | "textarea"
            | "button"
            | "img"
            | "svg"
            | "canvas"
            | "video"
            | "audio"
            | "iframe"
            | "object"
            | "embed"
            | "progress"
            | "meter"
    ) {
        "inline-block"
    } else {
        match tag {
            "table" => "table",
            "thead" => "table-header-group",
            "tbody" => "table-row-group",
            "tfoot" => "table-footer-group",
            "tr" => "table-row",
            "td" | "th" => "table-cell",
            "caption" => "table-caption",
            "col" => "table-column",
            "colgroup" => "table-column-group",
            "math" => "math",
            _ if formula_tag(tag) => "block math",
            _ => "block",
        }
    }
}

/// The elements inside `math` that are laid out as parts of the formula (MathML Core
/// appendix A). `a` is one too, but it is also an element of HTML.
fn formula_tag(tag: &str) -> bool {
    matches!(
        tag,
        "maction"
            | "merror"
            | "mfrac"
            | "mi"
            | "mmultiscripts"
            | "mn"
            | "mo"
            | "mover"
            | "mpadded"
            | "mphantom"
            | "mprescripts"
            | "mroot"
            | "mrow"
            | "ms"
            | "mspace"
            | "msqrt"
            | "mstyle"
            | "msub"
            | "msubsup"
            | "msup"
            | "mtext"
            | "munder"
            | "munderover"
            | "semantics"
    )
}

/// The block-level `display` that stands for an inline-level one (CSS Display 3 §2.7).
pub(super) fn block_form(display: &str) -> Option<&'static str> {
    match display {
        "inline" | "inline-block" => Some("block"),
        "inline-flex" => Some("flex"),
        "inline-grid" => Some("grid"),
        "inline-table" => Some("table"),
        _ => None,
    }
}

/// An absolutely positioned or fixed box is block-level whatever its `display` says (CSS 2.1
/// §9.7), so both of its insets can stretch it. Replaced elements and controls keep the
/// sizing path of their own.
pub(super) fn blockify_out_of_flow(element: &sm::Element, style: &mut ComputedStyle) {
    if !matches!(
        keyword(&style.values, sm::StyleProperty::Position),
        Some("absolute" | "fixed")
    ) || replaced_element_tag(&element.tag)
    {
        return;
    }
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag));
    let Some(block) = block_form(display) else {
        return;
    };
    style.values.insert(
        sm::StyleProperty::Display,
        sm::StyleValue::Keyword {
            value: block.to_owned(),
        },
    );
}

pub(super) fn replaced_element_tag(tag: &str) -> bool {
    matches!(
        tag,
        "img"
            | "svg"
            | "video"
            | "audio"
            | "canvas"
            | "iframe"
            | "object"
            | "embed"
            | "input"
            | "textarea"
            | "select"
    )
}
