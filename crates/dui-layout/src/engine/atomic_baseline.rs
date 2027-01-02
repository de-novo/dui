//! The baseline an atomic inline box aligns by in its line (CSS 2.1 §10.8.1, CSS Inline 3
//! §baseline-source, CSS Box Alignment 3 §9.1).

use super::{
    inline::items::InlineItem,
    inline_align,
    output::{BoxNode, CellEnd, LayoutFacts, NodeLayoutFacts, TextLineFragment},
    style_values::keyword,
};
use crate::{
    controls::InputKind,
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// Which baseline of the box is aligned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rule {
    /// The baseline of the first line box in normal flow.
    First,
    /// The baseline of the last line box in normal flow.
    Last,
    /// The first baseline of a flex or grid container or a table, or the bottom of its first
    /// item when that has no text.
    Items,
    /// The same of its last item.
    LastItems,
    /// The bottom margin edge.
    MarginEdge,
}

impl Rule {
    /// `auto` aligns an inline-block by its last baseline and every other box by its first.
    /// CSS Box Alignment 3 §9.1 keeps the bottom margin edge of an inline-block that scrolls
    /// for legacy reasons, and CSS Containment 2 §containment-layout hides every baseline.
    pub fn of(
        tag: &str,
        style: &ComputedStyle,
        display: &str,
        layout_contained: bool,
    ) -> Option<Self> {
        if !super::inline::display::atomic_inline_display(display) {
            return None;
        }
        if layout_contained {
            return Some(Self::MarginEdge);
        }
        let source = keyword(&style.values, sm::StyleProperty::BaselineSource).unwrap_or("auto");
        if display != "inline-block" {
            return Some(if source == "last" {
                Self::LastItems
            } else {
                Self::Items
            });
        }
        Some(match source {
            "first" => Self::First,
            "last" => Self::Last,
            // The contents of a button are a box of their own inside it, so its text
            // keeps the baseline when the button clips.
            _ if scrolls(
                keyword(&style.values, sm::StyleProperty::OverflowX),
                keyword(&style.values, sm::StyleProperty::OverflowY),
            ) && !tag.eq_ignore_ascii_case("button") =>
            {
                Self::MarginEdge
            }
            _ => Self::Last,
        })
    }
}

fn scrolls(x: Option<&str>, y: Option<&str>) -> bool {
    [x, y]
        .into_iter()
        .any(|axis| !matches!(axis, None | Some("visible" | "clip")))
}

/// The mark every laid-out line leaves in its box: a fragment with no text and no source,
/// on the line's baseline. Lines of atomic boxes only have no other trace in the box tree.
pub(super) fn line_mark(
    line: usize,
    baseline: f64,
    y: f64,
    height: f64,
    style: &TextStyle,
) -> TextLineFragment {
    TextLineFragment {
        line,
        text: String::new(),
        node_id: None,
        list_marker: false,
        right_to_left: false,
        marker_symbol: None,
        turn: None,
        squeeze: None,
        glyphs: Vec::new(),
        x: 0.0,
        y,
        width: 0.0,
        height,
        baseline,
        style: style.clone(),
    }
}

pub(super) fn is_line_mark(fragment: &TextLineFragment) -> bool {
    fragment.text.is_empty() && fragment.node_id.is_none()
}

/// Take the marks out of a finished tree.
pub(super) fn remove_line_marks(node: &mut BoxNode) {
    node.text_lines.retain(|line| !is_line_mark(line));
    node.children.iter_mut().for_each(remove_line_marks);
}

pub(super) fn in_flow<'a>(child: &BoxNode, facts: &'a LayoutFacts) -> Option<&'a NodeLayoutFacts> {
    facts.get(&child.id).filter(|fact| {
        fact.float.is_none()
            && !matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
            && fact.display.as_deref() != Some("none")
    })
}

/// The first baseline of a flex or grid item (CSS Flexbox 1 §8.5).
pub(super) fn of_box(node: &BoxNode, facts: &LayoutFacts) -> Option<f64> {
    if facts.get(&node.id).is_some_and(has_items) {
        item_baseline(node, facts, false)
    } else {
        line_baseline(node, facts, false)
    }
}

fn has_items(fact: &NodeLayoutFacts) -> bool {
    matches!(
        fact.display.as_deref(),
        Some("flex" | "inline-flex" | "grid" | "inline-grid")
    )
}

/// The baseline of the first or last line of a block container, down the page.
fn line_baseline(node: &BoxNode, facts: &LayoutFacts, last: bool) -> Option<f64> {
    let own = node.text_lines.iter().filter(|line| is_line_mark(line));
    let own = if last {
        own.max_by_key(|line| line.line)
    } else {
        own.min_by_key(|line| line.line)
    };
    if let Some(line) = own {
        return Some(node.y + line.baseline);
    }
    let of_child = |child: &BoxNode| {
        let fact = in_flow(child, facts)?;
        // The boxes in a line are part of that line. Chrome skips tables here.
        if fact.inline_item.is_some()
            || fact.layout_contained
            || fact.display.as_deref() == Some("table")
        {
            return None;
        }
        if last && scrolls(fact.overflow_x.as_deref(), fact.overflow_y.as_deref()) {
            return Some(child.y + child.height + fact.margin.bottom);
        }
        if has_items(fact) {
            // Chrome takes the first baseline of a flex or grid container in either case.
            return item_baseline(child, facts, false);
        }
        line_baseline(child, facts, last)
    };
    if last {
        node.children.iter().rev().find_map(of_child)
    } else {
        node.children.iter().find_map(of_child)
    }
}

fn cell_end(child: &BoxNode, facts: &LayoutFacts) -> Option<CellEnd> {
    in_flow(child, facts)?.cell_end
}

fn holds_cells(node: &BoxNode, facts: &LayoutFacts) -> bool {
    (node.children.iter()).any(|child| cell_end(child, facts).is_some())
}

/// CSS 2.2 §17.5.3: the first line of the cells aligned on the baseline of the row or, without
/// one, the bottom of the lowest content box. Without a cell aligned there, the text of the
/// other cells does not count.
fn row_baseline(row: &BoxNode, facts: &LayoutFacts) -> Option<f64> {
    let cells = || (row.children.iter()).filter_map(|cell| Some((cell, cell_end(cell, facts)?)));
    let line = cells()
        .filter(|(_, end)| end.on_baseline)
        .find_map(|(cell, _)| line_baseline(cell, facts, false));
    let aligned = cells().any(|(_, end)| end.on_baseline);
    line.or_else(|| {
        cells()
            .filter(|(_, end)| end.on_baseline == aligned)
            .map(|(cell, end)| cell.y + cell.height - end.below)
            .reduce(f64::max)
    })
}

/// CSS Flexbox 1 §8.5 and CSS Grid 2 §10.6: the baseline of the first or last item, or the
/// bottom of that item when it has none.
fn item_baseline(node: &BoxNode, facts: &LayoutFacts, last: bool) -> Option<f64> {
    if node.text_lines.iter().any(is_line_mark) {
        return line_baseline(node, facts, last);
    }
    // The row of these cells has no box of its own.
    if holds_cells(node, facts) {
        return row_baseline(node, facts);
    }
    let of_child = |child: &BoxNode| {
        let fact = in_flow(child, facts)?;
        let baseline = if fact.layout_contained {
            None
        } else if has_items(fact) {
            item_baseline(child, facts, last)
        } else if holds_cells(child, facts) {
            row_baseline(child, facts)
        } else if matches!(
            fact.display.as_deref(),
            Some("table-row-group" | "table-header-group" | "table-footer-group")
        ) {
            item_baseline(child, facts, last)
        } else {
            // The last baseline of a table is the first one of its last row.
            let row = fact.display.as_deref() == Some("table-row");
            line_baseline(child, facts, last && !row)
        };
        Some(baseline.unwrap_or(child.y + child.height))
    };
    if last {
        node.children.iter().rev().find_map(of_child)
    } else {
        node.children.iter().find_map(of_child)
    }
}

/// The baseline of a replaced box or a form control (CSS 2.1 §10.8.1). HTML leaves the one of
/// controls to the platform; these are Chrome's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Replaced {
    #[default]
    MarginEdge,
    /// A check box, a radio button or a slider stands on its border box.
    BorderEdge,
    /// This far above the bottom of the border box: the last line of an open list and the
    /// color of a color control stand there.
    AboveEdge(f64),
    /// The baseline of one line of text in the middle of the control: the line's ascent and
    /// descent, and how much larger the top padding and border are than the bottom ones.
    Text {
        ascent: f64,
        descent: f64,
        inset: f64,
    },
}

impl Replaced {
    pub fn of(
        element: &sm::Element,
        style: &TextStyle,
        (top, bottom): (f64, f64),
        zoom: f64,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        let inset = top - bottom;
        match (element.tag.as_str(), super::controls::kind_of(element)) {
            ("select", _) if crate::controls::list_lines(element).is_some() => {
                return Self::AboveEdge(3.0);
            }
            ("select", _) => {}
            // The bottom of the content box, which holds nothing.
            ("button", _) => return Self::AboveEdge(bottom),
            (_, Some(InputKind::Checkbox | InputKind::Radio | InputKind::Range)) => {
                return Self::BorderEdge;
            }
            (_, Some(InputKind::Color)) => return Self::AboveEdge(bottom + 4.0 * zoom),
            (_, Some(InputKind::Image | InputKind::Hidden) | None) => return Self::MarginEdge,
            (
                _,
                Some(
                    InputKind::Text
                    | InputKind::Search
                    | InputKind::Number
                    | InputKind::DateTime(_)
                    | InputKind::File
                    | InputKind::Button,
                ),
            ) => {}
        }
        let natural = TextStyle {
            line_height: None,
            ..style.clone()
        };
        let (ascent, descent) = inline_align::first_font_extent(&natural, measurer);
        Self::Text {
            ascent: ascent.round(),
            descent: descent.round(),
            inset,
        }
    }

    /// Why the baseline is not proven: it is that of a text whose font the measurer is
    /// responsible for and cannot read. A measurer on its documented fallback has no reason.
    pub fn unproven(self, style: &TextStyle, measurer: &mut dyn TextMeasurer) -> Option<String> {
        match self {
            Self::MarginEdge | Self::BorderEdge | Self::AboveEdge(_) => None,
            Self::Text { .. } => measurer
                .first_available_font_metrics_unknown_reason(style)
                .map(|reason| format!("controlBaseline: {reason}")),
        }
    }

    /// How far a border box of this height reaches below its baseline.
    pub fn below(self, height: f64, margin_bottom: f64) -> f64 {
        match self {
            Self::MarginEdge => -margin_bottom,
            Self::BorderEdge => 0.0,
            Self::AboveEdge(above) => above,
            Self::Text {
                ascent,
                descent,
                inset,
            } => (height - inset + descent - ascent) / 2.0,
        }
    }
}

/// Set the item's content ascent and descent by the baseline its rule picks from the
/// laid-out subtree. Without a subtree the text measured in the line stays centred in the
/// box, which carries the reason its contents are not laid out.
pub(super) fn apply(item: &mut InlineItem) {
    if item.replaced.is_some() {
        return;
    }
    let mut from_top = None;
    let laid_out_height = item.border_box_height.or(item
        .intrinsic
        .map(|(_, height)| height + item.vertical_extras));
    if let Some(subtree) = item.subtree.as_mut()
        && let (Some(rule), Some(root)) = (subtree.baseline, subtree.root.as_deref_mut())
    {
        let baseline = match rule {
            Rule::MarginEdge => None,
            Rule::First => line_baseline(root, &subtree.facts, false),
            Rule::Last => line_baseline(root, &subtree.facts, true),
            Rule::Items => item_baseline(root, &subtree.facts, false),
            Rule::LastItems => item_baseline(root, &subtree.facts, true),
        };
        remove_line_marks(root);
        let height = item.border_box_height.unwrap_or(root.height);
        // CSS 2.1 §10.8.1: a box with no in-flow line box has its baseline on the bottom
        // margin edge.
        let edge = height + item.margin_bottom;
        from_top = Some((baseline.map_or(edge, |baseline| baseline - root.y), height));
    } else if let Some(height) = laid_out_height
        && item.tag.as_deref() == Some("textarea")
    {
        // The text of a text area starts at its top. The area scrolls, so it stands on its
        // bottom margin edge.
        let edge = height + item.margin_bottom;
        item.text_lift = edge - item.vertical_start - item.inline_content_ascent;
        from_top = Some((edge, height));
    } else if let Some(height) = laid_out_height {
        let content = item.inline_content_ascent + item.inline_content_descent;
        let free = height - item.vertical_start - item.vertical_end - content;
        from_top = Some((
            item.vertical_start + free / 2.0 + item.inline_content_ascent,
            height,
        ));
    }
    if let Some((from_top, height)) = from_top {
        item.inline_content_ascent = from_top - item.vertical_start;
        item.inline_content_descent = height - from_top - item.vertical_end;
    }
}
