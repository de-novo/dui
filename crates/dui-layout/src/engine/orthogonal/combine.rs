//! Text combined upright into one cell of a vertical line (CSS Writing Modes 4 §9.1,
//! `text-combine-upright`).
//!
//! The text of a combined inline box is set horizontally in a cell one em long down the
//! line. As Chrome draws it, the text fits across the line in 1.1em: narrower text is
//! centred; wider text takes the font's half-, third- or quarter-width forms for two, three
//! or four characters (`hwid`, `twid`, `qwid`) when they fit, and is otherwise squeezed to
//! fit (§9.1.1).

use super::{advance::UprightAdvances, transpose::Facts, turn::Frame};
use crate::{BoxNode, TextLineFragment, measure::TextStyle};
use dui_core::source_model as sm;

use sm::StyleProperty as P;

/// The width combined text fits in, in ems: measured in Chrome, where Arial "12" at 16px
/// is squeezed to 17.6px and "123" at 20px to 22px.
const FIT: f64 = 1.1;

/// `combinedUprightText: digits N`, which Chrome does not draw.
pub(super) const DIGITS: &str =
    "combinedUprightText: `digits` is drawn as `none`, as Chrome draws it";
/// A combined box that is not an inline box of text alone.
pub(super) const NOT_TEXT: &str =
    "combinedUprightText: only an inline box holding text alone is combined; this box is not";

/// What the `combinedUprightText` of an element asks, given what its parent's asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Combine {
    None,
    All,
    Digits,
}

impl Combine {
    pub(super) fn of(element: &sm::Element, inherited: Combine) -> Combine {
        Combine::from_keyword(super::transpose::keyword(element, P::CombinedUprightText))
            .unwrap_or(inherited)
    }

    /// The value of a keyword; `None` for none given or one that inherits.
    pub(super) fn from_keyword(keyword: Option<&str>) -> Option<Combine> {
        match keyword? {
            "none" => Some(Combine::None),
            "all" => Some(Combine::All),
            other if other.starts_with("digits") => Some(Combine::Digits),
            _ => None,
        }
    }
}

/// Whether `element`, combined, holds only text and is an inline box.
pub(super) fn combinable(element: &sm::Element) -> bool {
    super::transpose::keyword(element, P::Display).is_none_or(|display| display == "inline")
        && crate::engine::element_style::default_display(&element.tag) == "inline"
        && element
            .children
            .iter()
            .all(|child| matches!(child, sm::Node::Text(_)))
}

/// Makes the combined `element` of the logical layout an inline-block one em long, on one
/// line, so the line leaves its cell.
pub(super) fn reserve_cell(element: &mut sm::Element) {
    let keyword = |value: &str| sm::StyleValue::Keyword {
        value: value.to_owned(),
    };
    let em = sm::StyleValue::Length {
        value: 1.0,
        unit: sm::LengthUnit::Em,
    };
    for (property, value) in [
        (P::Display, keyword("inline-block")),
        (P::Width, em),
        (P::WhiteSpace, keyword("nowrap")),
    ] {
        element.style.push(
            crate::engine::atomic_inline::probe::inline_layout_declaration(
                property,
                value,
                &element.location,
            ),
        );
    }
}

/// Gives each combined box in `node` the height an inline box has across the line: the
/// rounded ascent and descent of its font about its baseline, with its edges. The line laid
/// it out as a box of a whole line.
pub(super) fn fit_cells(node: &mut BoxNode, facts: &Facts, measurer: &mut UprightAdvances<'_>) {
    if facts.combined.contains(&node.id) {
        fit_cell(node, measurer);
    }
    for child in &mut node.children {
        fit_cells(child, facts, measurer);
    }
}

fn fit_cell(node: &mut BoxNode, measurer: &mut UprightAdvances<'_>) {
    let Some(first) = node.text_lines.first() else {
        return;
    };
    let (ascent, descent) = measurer.rounded_metrics(&first.style);
    let above = first.baseline - ascent - node.padding.top - node.border.top;
    let edges = node.padding.top + node.border.top + node.padding.bottom + node.border.bottom;
    node.y += above;
    node.height = ascent + descent + edges;
    for line in &mut node.text_lines {
        line.y -= above;
        line.baseline -= above;
    }
}

/// The text of the combined box `logical` as one upright fragment of its turned box, which
/// `frame` turns and whose length down the line is `length`.
pub(super) fn cell(
    logical: &BoxNode,
    (frame, length): (Frame, f64),
    measurer: &mut UprightAdvances<'_>,
) -> Vec<TextLineFragment> {
    let Some(first) = logical.text_lines.iter().find(|line| !line.text.is_empty()) else {
        return Vec::new();
    };
    let text: String = logical
        .text_lines
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    let mut out = first.clone();
    let fit = FIT * first.style.font.size;
    let (style, width, squeeze) = fitted(&text, &first.style, fit, measurer);
    let (ascent, descent) = measurer.rounded_metrics(&style);
    // The text is centred on the middle of the line's text across it, and the middle of
    // the font's ascent and descent on the middle of the cell. Fragments are placed in
    // their box, which is the cell.
    out.x = frame.x_of(super::place::central(first, (ascent, descent))) - width / 2.0;
    out.y = 0.0;
    out.width = width;
    out.height = length;
    out.baseline = (length - ascent - descent) / 2.0 + ascent;
    out.text = text;
    out.style = style;
    out.turn = None;
    out.squeeze = squeeze;
    vec![out]
}

/// The style, width and squeeze `text` is drawn with to fit across `fit`.
fn fitted(
    text: &str,
    style: &TextStyle,
    fit: f64,
    measurer: &mut UprightAdvances<'_>,
) -> (TextStyle, f64, Option<f64>) {
    let natural = measurer.sideways(text, style);
    if natural <= fit {
        return (style.clone(), natural, None);
    }
    let form = match text.chars().count() {
        2 => Some("hwid"),
        3 => Some("twid"),
        4 => Some("qwid"),
        _ => None,
    };
    if let Some(tag) = form {
        let mut narrow = style.clone();
        narrow.font.features.push(sm::FontFeatureSetting {
            tag: tag.to_owned(),
            value: 1,
        });
        let width = measurer.sideways(text, &narrow);
        // A font without the forms sets the text as before.
        if width <= fit + 0.01 {
            return (narrow, width, None);
        }
    }
    (style.clone(), fit, Some(fit / natural))
}
