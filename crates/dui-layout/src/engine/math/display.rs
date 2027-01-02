//! Which elements the display values of formulas lay out (MathML Core §4.1).

use super::super::style_values::keyword;
use crate::style::ComputedStyle;
use dui_core::source_model::{self as sm, StyleProperty as P};

pub(super) fn is_math(display: &str) -> bool {
    matches!(display, "math" | "block math")
}

/// The elements inside `math` that are laid out as parts of the formula (MathML Core
/// appendix A). `a` is one too, but it is also an element of HTML.
pub(in crate::engine) fn formula_tag(tag: &str) -> bool {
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

/// `math` and `block math` are `inline` and `block` for an element of another language, and
/// the table display of a part of a table. An element with an unknown name belongs to the
/// formula when it is directly in one.
pub(in crate::engine) fn settle(style: &mut ComputedStyle, tag: &str, parent: &ComputedStyle) {
    let Some(display) = keyword(&style.values, P::Display).filter(|display| is_math(display))
    else {
        return;
    };
    let own_line = display == "block math";
    let used = match tag {
        "mtable" if own_line => "table",
        "mtable" => "inline-table",
        "mtr" => "table-row",
        "mtd" => "table-cell",
        "math" => return,
        _ if formula_tag(tag) || in_formula(parent) => return,
        _ if own_line => "block",
        _ => "inline",
    };
    let value = used.to_owned();
    style
        .values
        .insert(P::Display, sm::StyleValue::Keyword { value });
}

fn in_formula(parent: &ComputedStyle) -> bool {
    parent.inherited_display.as_deref().is_some_and(is_math)
}
