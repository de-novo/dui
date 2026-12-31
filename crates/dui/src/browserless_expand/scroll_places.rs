//! Owns where a scroll container starts that the page itself scrolled while it opened.

use super::{evidence_props::SCROLL_STATE_PROPS, model_queries::literal_string};
use dui_core::source_model::{self as sm, StyleProperty as P};
use dui_layout::{BoxNode, BoxTree};
use std::collections::BTreeMap;

/// Both sides round the sizes that a range comes from to whole pixels, or one of them does.
const ROUNDING: f64 = 1.0;

/// Gives every element that the execution recorded a scroll place of the offset that layout and
/// renderer start it at. A recorded place holds only where `layout` can scroll as far as the
/// execution could. Everywhere else the offset is unresolved, on both axes.
pub(super) fn place_scrolled_elements(model: &mut sm::SourceModel, layout: Option<&BoxTree>) {
    let mut ranges = BTreeMap::new();
    if let Some(layout) = layout {
        collect_ranges(&layout.root, &mut ranges);
    }
    for component in &mut model.components {
        place(&mut component.root, &ranges);
    }
}

fn collect_ranges(node: &BoxNode, out: &mut BTreeMap<String, [f64; 2]>) {
    if let Some(range) = node.scroll_range {
        out.insert(node.id.clone(), [range.x, range.y]);
    }
    for child in &node.children {
        collect_ranges(child, out);
    }
}

fn place(node: &mut sm::Node, ranges: &BTreeMap<String, [f64; 2]>) {
    if let sm::Node::Element(element) = node
        && let Some(recorded) = Recorded::of(element)
    {
        let refusal = recorded.refusal(ranges.get(&element.id));
        let axes = [P::InitialScrollOffsetX, P::InitialScrollOffsetY];
        for (property, offset) in axes.into_iter().zip(recorded.place) {
            if offset == 0.0 {
                continue;
            }
            let text = format!("scrolled by the page to {offset}px");
            let value = match &refusal {
                None => sm::StyleValue::Length {
                    value: offset,
                    unit: sm::LengthUnit::Px,
                },
                Some(reason) => sm::StyleValue::Unresolved {
                    text: text.clone(),
                    reason: reason.clone(),
                    refinement: None,
                },
            };
            element.style.push(sm::StyleDeclaration {
                important: None,
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Inline,
                    text,
                    location: element.location.clone(),
                },
            });
        }
    }
    for child in node.children_mut() {
        place(child, ranges);
    }
}

/// Where the execution left a scroll container, and how far it could scroll. Horizontal first.
struct Recorded {
    place: [f64; 2],
    range: [f64; 2],
}

impl Recorded {
    fn of(element: &sm::Element) -> Option<Self> {
        let text = |name: &str| element.props.get(name).and_then(literal_string);
        if text("data-dui-layout-read") != Some("unknown") {
            return None;
        }
        let [left, top, max_left, max_top] =
            SCROLL_STATE_PROPS.map(|(_, name)| text(name)?.parse::<f64>().ok());
        Some(Self {
            place: [left?, top?],
            range: [max_left?, max_top?],
        })
    }

    /// Why the place does not hold in a layout that can scroll by `range`.
    fn refusal(&self, range: Option<&[f64; 2]>) -> Option<String> {
        if self.place.iter().any(|offset| *offset < 0.0) {
            // Text from right to left counts from its right end, and layout has no such place.
            return Some(
                "a scroll place before the start of the content is not supported".to_owned(),
            );
        }
        let Some(range) = range else {
            return Some("dui has no layout of this box as a scroll container".to_owned());
        };
        let differs = |axis: usize| (self.range[axis] - range[axis]).abs() >= ROUNDING;
        if differs(0) || differs(1) {
            let [[x, y], [own_x, own_y]] = [self.range, *range];
            return Some(format!(
                "the page could scroll by {x}px across and {y}px down, dui's layout by {own_x}px and {own_y}px"
            ));
        }
        self.place
            .iter()
            .any(|offset| offset.fract() != 0.0)
            .then(|| "a browser can round a scroll place between two pixels".to_owned())
    }
}

#[cfg(test)]
mod tests;
