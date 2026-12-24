//! `shrinkOrder: last-first`: the items of a row or a column that does not have room for all of
//! them take what they want one after the other, as in a Compose `Row` or `Column`.
//!
//! In a first layout no item shrinks, so it tells what each one wants. A box whose items do not
//! fit then gives them their sizes. Those before the first that lacks room keep theirs.

use super::{
    native_sizes::{append, own},
    output::BoxNode,
};
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use std::collections::BTreeSet;

const EQUAL: f64 = 1e-3;
const ORDER: &str = "last-first";

fn keyword(element: &sm::Element, property: P) -> Option<&str> {
    match own(element, property)? {
        sm::StyleValue::Keyword { value } => Some(value),
        _ => None,
    }
}

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn px(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

/// Whether the node serves the items of its one line in order.
pub(super) fn applies(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if is_ordered(element))
}

fn is_ordered(element: &sm::Element) -> bool {
    let wraps = keyword(element, P::Wrap).is_some_and(|wrap| wrap != "nowrap");
    keyword(element, P::ShrinkOrder) == Some(ORDER) && !wraps
}

fn is_out_of_flow(element: &sm::Element) -> bool {
    matches!(keyword(element, P::Position), Some("absolute" | "fixed"))
}

/// An item that takes a share of what the others leave.
fn grows(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element)
        if matches!(own(element, P::Grow), Some(sm::StyleValue::Number { value }) if *value > 0.0))
}

/// No item of such a box shrinks on its own.
pub(super) fn keep_sizes(node: &mut sm::Node) {
    let ordered = applies(node);
    for child in node.children_mut() {
        if ordered {
            append(child, vec![(P::Shrink, number(0.0))]);
        }
        keep_sizes(child);
    }
}

/// Gives the items of the outermost boxes without room for all of them the sizes they get, and
/// tells whether there were any. `laid` is the layout of the tree as it is, and `served` has the
/// boxes that are done: one whose items cannot get as small as they should stays too full.
pub(super) fn give_way(node: &mut sm::Node, laid: &BoxNode, served: &mut BTreeSet<String>) -> bool {
    if let sm::Node::Element(element) = node
        && is_ordered(element)
        && !served.contains(&element.id)
        && squeeze(element, laid)
    {
        served.insert(element.id.clone());
        return true;
    }
    let mut changed = false;
    for child in node.children_mut() {
        if let Some(laid) = laid.children.iter().find(|laid| laid.id == child.id()) {
            changed |= give_way(child, laid, served);
        }
    }
    changed
}

/// A row or a column, with the names of its sides in the order of its items.
struct Line {
    across: bool,
    /// The items run from the right or from the bottom.
    reversed: bool,
    before: P,
    after: P,
    least: P,
    most: P,
}

impl Line {
    fn of(element: &sm::Element, items: &[(usize, &BoxNode)]) -> Option<Self> {
        let ((_, first), (_, last)) = (items.first()?, items.last()?);
        let direction = keyword(element, P::Direction).unwrap_or("row");
        let across = !direction.starts_with("column");
        let (start, end, least, most) = if across {
            (P::MarginStart, P::MarginEnd, P::MinWidth, P::MaxWidth)
        } else {
            (P::MarginTop, P::MarginBottom, P::MinHeight, P::MaxHeight)
        };
        let turned = direction.ends_with("reverse");
        let (before, after) = if turned { (end, start) } else { (start, end) };
        let reversed = if across {
            last.x < first.x
        } else {
            last.y < first.y
        };
        Some(Self {
            across,
            reversed,
            before,
            after,
            least,
            most,
        })
    }

    fn size(&self, node: &BoxNode) -> f64 {
        if self.across { node.width } else { node.height }
    }

    /// Whether the line can be scrolled along, which gives its items all the room they want.
    fn scrolls(&self, element: &sm::Element) -> bool {
        let axis = if self.across {
            P::OverflowX
        } else {
            P::OverflowY
        };
        matches!(keyword(element, axis), Some("scroll" | "auto"))
    }

    /// The size of the box that its items have.
    fn room(&self, node: &BoxNode) -> f64 {
        let (border, padding) = (node.border, node.padding);
        let edges = if self.across {
            border.left + border.right + padding.left + padding.right
        } else {
            border.top + border.bottom + padding.top + padding.bottom
        };
        self.size(node) - edges
    }

    /// The space from one item to the next.
    fn between(&self, one: &BoxNode, next: &BoxNode) -> f64 {
        let (one, next) = if self.reversed {
            (next, one)
        } else {
            (one, next)
        };
        if self.across {
            next.x - one.x - one.width
        } else {
            next.y - one.y - one.height
        }
    }
}

/// An item with its margins, and the space after them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Item {
    size: f64,
    after: f64,
}

/// Serves the items from `room`, one after the other.
fn serve(room: f64, items: &[Item]) -> Vec<Item> {
    let mut left = room.max(0.0);
    let mut take = |wanted: f64| {
        let given = wanted.min(left);
        left -= given;
        given
    };
    (items.iter())
        .map(|item| Item {
            size: take(item.size),
            after: take(item.after),
        })
        .collect()
}

fn length(element: &sm::Element, property: P) -> f64 {
    match own(element, property) {
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => *value,
        _ => 0.0,
    }
}

/// The items of the line in the order in which they are served, as their indices and what they
/// want. One that grows wants nothing: it gets what the others leave.
fn wanted(element: &sm::Element, laid: &BoxNode, line: &Line) -> Vec<(usize, Item)> {
    let margin = |child: &sm::Node, side: P| match child {
        sm::Node::Element(child) => length(child, side),
        _ => 0.0,
    };
    let placed = placed(element, laid);
    let nexts = placed.iter().skip(1).map(Some).chain([None]);
    (placed.iter().zip(nexts))
        .map(|((index, place), next)| {
            let child = &element.children[*index];
            let end = margin(child, line.after);
            let after = next.map_or(0.0, |(next, other)| {
                line.between(place, other) - end - margin(&element.children[*next], line.before)
            });
            let size = if grows(child) {
                0.0
            } else {
                margin(child, line.before) + line.size(place) + end
            };
            (*index, Item { size, after })
        })
        .collect()
}

/// The items that take part in the line, and their boxes.
fn placed<'a>(element: &sm::Element, laid: &'a BoxNode) -> Vec<(usize, &'a BoxNode)> {
    let in_flow =
        |child: &sm::Node| !matches!(child, sm::Node::Element(child) if is_out_of_flow(child));
    (element.children.iter().enumerate())
        .filter(|(_, child)| in_flow(child))
        .filter_map(|(index, child)| {
            let place = laid.children.iter().find(|laid| laid.id == child.id())?;
            Some((index, place))
        })
        .collect()
}

/// Gives the items of `element` their sizes where they do not fit.
fn squeeze(element: &mut sm::Element, laid: &BoxNode) -> bool {
    let Some(line) = Line::of(element, &placed(element, laid)) else {
        return false;
    };
    if line.scrolls(element) {
        return false;
    }
    let items = wanted(element, laid, &line);
    let room = line.room(laid);
    let taken: f64 = items.iter().map(|(_, item)| item.size + item.after).sum();
    if taken <= room + EQUAL {
        return false;
    }
    let wants: Vec<Item> = items.iter().map(|(_, item)| *item).collect();
    let mut less_space = 0.0;
    for ((index, wants), gets) in items.into_iter().zip(serve(room, &wants)) {
        let child = &mut element.children[index];
        if let sm::Node::Element(item) = &*child {
            let mut styles = Vec::new();
            if less_space > EQUAL {
                styles.push((line.before, px(length(item, line.before) - less_space)));
            }
            if wants.size - gets.size > EQUAL {
                let margins = length(item, line.before) + length(item, line.after);
                let size = px((gets.size - margins).max(0.0));
                styles.extend([(line.least, px(0.0)), (line.most, size)]);
            }
            append(child, styles);
        }
        less_space = wants.after - gets.after;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_space_after_an_item_is_part_of_the_room() {
        let items =
            [(60.0, 8.0), (30.0, 8.0), (20.0, 0.0)].map(|(size, after)| Item { size, after });
        let given =
            [(60.0, 8.0), (30.0, 2.0), (0.0, 0.0)].map(|(size, after)| Item { size, after });
        assert_eq!(serve(100.0, &items), given);
    }
}
