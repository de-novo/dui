//! Which boxes move or change their width because of a box of unknown size beside them.
//!
//! In block flow a later box does not move an earlier one. That ends where the size of both
//! together decides where they start:
//!
//! - a box further out centers its contents, aligns them to its end or spreads them;
//! - an item before them in a flex line grows or shrinks by the room that they leave;
//! - they stand on a line of text, or float.
//!
//! A box as wide as its contents also gives its width to every block in it.

use super::{ancestry::Place, context::Context, elements::horizontal_axis};
use crate::{
    own_geometry::own_geometry_unknowns,
    proof::{Proof, Taint},
    rects::{EPSILON, finite, resize_dimensions},
    style_values::{keyword_is_auto, style_value},
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use sm::{GridTrack, LengthUnit, StyleProperty as P, StyleValue as V};

/// The axes in which a box can have another size than the one that was laid out.
#[derive(Clone, Copy)]
struct Resized {
    inline: bool,
    block: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Inline,
    Block,
}

/// What another size of an unknown box changes for the boxes beside it.
#[derive(Clone, Copy, Default)]
pub(super) struct Shift {
    /// The outermost box whose contents move.
    moved: Option<Place>,
    /// The outermost box that is as wide as its contents.
    widened: Option<Place>,
}

/// How a box places its contents where there is more room than they need.
#[derive(PartialEq)]
enum Placement {
    /// At the start, whatever their size.
    Start,
    /// The first at the start, and the others by the room that is left.
    Spread,
    /// By the room that is left, or in a way that is not known.
    BySize,
}

fn content_placement(value: Option<&V>) -> Placement {
    match value {
        None => Placement::Start,
        Some(V::Keyword { value }) => match value.as_str() {
            "normal" | "start" | "stretch" | "baseline" => Placement::Start,
            "spaceBetween" => Placement::Spread,
            _ => Placement::BySize,
        },
        Some(_) => Placement::BySize,
    }
}

/// Auto tracks of a grid and lines of a wrapping row take the room that is left over, each its
/// part of it.
fn stretched_placement(value: Option<&V>) -> Placement {
    match value {
        None => Placement::Spread,
        Some(V::Keyword { value }) if matches!(value.as_str(), "normal" | "stretch") => {
            Placement::Spread
        }
        other => content_placement(other),
    }
}

fn takes_the_rest(track: &GridTrack) -> bool {
    match track {
        GridTrack::Fraction(part) => part.fr >= 1.0,
        GridTrack::MinMax(pair) => takes_the_rest(&pair.max),
        GridTrack::Length(_) | GridTrack::Keyword(_) => false,
    }
}

fn is_length(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length { .. } | V::LengthExpression { .. } | V::Clamp { .. })
    )
}

fn is_percentage(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length {
            unit: LengthUnit::Percent,
            ..
        })
    )
}

fn is_zero(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length { value: 0.0, .. } | V::Number { value: 0.0 })
    )
}

fn is_auto(value: Option<&V>) -> bool {
    matches!(value, Some(V::Keyword { value }) if value == "auto")
}

impl<'a> Context<'a> {
    fn style_of(&self, id: &str, property: P) -> Option<&'a V> {
        style_value(self.elements.get(id)?.element, property)
    }

    fn parent_of(&self, id: &str) -> Option<&str> {
        self.elements.get(id)?.parent.as_deref()
    }

    /// Whether `read` moves or gets another width because of the size of `unknown` in a box
    /// around both. `place` is the place of `read`.
    pub(super) fn shifted_by(&self, unknown: &str, read: &str, place: Place) -> bool {
        let shift = self.shift_of(unknown);
        let ancestry = self.ancestry();
        let in_box = |outer: Option<Place>| {
            outer.is_some_and(|outer| outer != place && ancestry.holds(outer, place))
        };
        in_box(shift.moved)
            || in_box(shift.widened)
                && shift
                    .widened
                    .is_some_and(|outer| self.width_reaches(ancestry.id(outer), read))
    }

    fn shift_of(&self, unknown: &str) -> Shift {
        if let Some(known) = self.shifts.borrow().get(unknown) {
            return *known;
        }
        let shift = self.find_shift(unknown);
        self.shifts.borrow_mut().insert(unknown.to_owned(), shift);
        shift
    }

    fn find_shift(&self, unknown: &str) -> Shift {
        let mut resized = Resized {
            inline: !self.only_height_unknown(unknown),
            block: true,
        };
        let mut shift = Shift::default();
        let mut item = unknown;
        let mut container = self.parent_of(item);
        while let Some(id) = container {
            container = self.parent_of(id);
            // `display: contents` makes no box. Its children are items of the box around it.
            // The lines of an inline box are those of the block around it.
            if matches!(self.display_value(id), Some("contents" | "inline")) {
                continue;
            }
            if item != unknown {
                resized.inline &= self.width_follows_contents(item, id);
                resized.block &= self.height_follows_contents(item, id);
                if resized.inline {
                    shift.widened = self.ancestry().place(item);
                }
            }
            if !resized.inline && !resized.block {
                break;
            }
            let positioned = !self.in_flow(item);
            if self.moves(id, item, resized) {
                // A positioned box moves with everything in it, and nothing beside it does. In
                // block flow the boxes beside it are asked about in their own order.
                let alone = positioned || self.placed_by_itself(id);
                shift.moved = self.ancestry().place(if alone { item } else { id });
            }
            if positioned {
                break;
            }
            item = id;
        }
        shift
    }

    /// Whether the only thing that is not known of a box is its height. Its width and what is
    /// before it stay as they are.
    fn only_height_unknown(&self, id: &str) -> bool {
        let (Some(entry), Some((reason, _))) = (self.elements.get(id), self.unknowns.get(id))
        else {
            return false;
        };
        let own = own_geometry_unknowns(
            entry.element,
            self.boxes.get(id).copied(),
            self.may_scroll(id),
            &Default::default(),
            false,
        );
        own.first().is_some_and(|(_, first)| first == reason)
            && own.iter().all(|(property, _)| {
                matches!(property, Some(P::Height | P::MinHeight | P::MaxHeight))
            })
            && self.style_of(id, P::AspectRatio).is_none()
            && !matches!(
                self.tag(id),
                "img" | "svg" | "video" | "canvas" | "iframe" | "object"
            )
            && horizontal_axis(&self.elements, id)
    }

    /// Whether a box in `outer` has another width or place when `outer` has another width.
    fn width_reaches(&self, outer: &str, read: &str) -> bool {
        let fixed = |id: &str| {
            let width = self.style_of(id, P::Width);
            is_length(width)
                && !is_percentage(width)
                && [P::MinWidth, P::MaxWidth]
                    .into_iter()
                    .all(|limit| !is_percentage(self.style_of(id, limit)))
        };
        if !fixed(read) {
            return true;
        }
        let mut item = read;
        while item != outer {
            let Some(container) = self.parent_of(item) else {
                return true;
            };
            let is_block = matches!(
                self.display_value(container),
                Some("block" | "flow-root" | "list-item" | "inline-block")
            );
            let at_the_start = matches!(self.display_value(item), Some("block" | "flow-root"))
                && self.in_flow(item)
                && !self.may_float(item)
                && !is_auto(self.style_of(item, P::MarginStart))
                && !is_percentage(self.style_of(item, P::MarginStart));
            // The text of a box before this one can wrap at another place.
            let before = self.children.get(container).map_or(&[][..], Vec::as_slice);
            let mut before = before.iter().take_while(|child| *child != item);
            if !is_block || !at_the_start || !before.all(|child| fixed(child)) {
                return true;
            }
            item = container;
        }
        false
    }

    /// Whether another size of `item` changes where it starts in `container`.
    fn moves(&self, container: &str, item: &str, resized: Resized) -> bool {
        if !self.in_flow(item) {
            return self.positioned_by_size(container, item, resized);
        }
        let Some(display) = self.display_value(container) else {
            return false;
        };
        match display {
            "flex" | "inline-flex" => self.flex_item_moves(container, item, resized),
            "grid" | "inline-grid" => self.grid_item_moves(container, item, resized),
            "table-cell" => {
                resized.block && self.cell_contents_move(container)
                    || self.placed_in_flow_by_size(container, item, resized)
            }
            "block" | "flow-root" | "list-item" | "inline-block" | "table-caption" => {
                let content = self.style_of(container, P::AlignContent);
                let is_normal = content.is_none()
                    || matches!(content, Some(V::Keyword { value }) if value == "normal");
                // A button centers its contents by itself.
                let by_size = if is_normal {
                    self.tag(container).eq_ignore_ascii_case("button")
                } else {
                    // The contents of a block are one thing, so nothing is spread.
                    content_placement(content) == Placement::BySize
                };
                resized.block && by_size && self.height_can_leave_room(container)
                    || self.placed_in_flow_by_size(container, item, resized)
            }
            _ => false,
        }
    }

    /// Whether only the item moves in this container, and not what stands beside it. The boxes
    /// beside it are asked about in their own order.
    fn placed_by_itself(&self, container: &str) -> bool {
        let content = self.style_of(container, P::AlignContent);
        content_placement(content) != Placement::BySize
            && matches!(
                self.display_value(container),
                Some("block" | "flow-root" | "list-item" | "inline-block" | "table-caption")
            )
            && !self.tag(container).eq_ignore_ascii_case("button")
    }

    /// Whether the size of a box on a line, of a float or of a block as wide as its contents
    /// decides where it starts in block flow.
    fn placed_in_flow_by_size(&self, block: &str, item: &str, resized: Resized) -> bool {
        let siblings = self.children.get(block).map_or(&[][..], Vec::as_slice);
        let has_text = self.elements.get(block).is_none_or(|entry| entry.has_text);
        if self.may_float(item) {
            // It can drop below another float, or below the words before it.
            let to_the_left = matches!(self.style_keyword(item, P::Float), Some("left"));
            let alone = siblings
                .iter()
                .all(|other| other == item || !self.may_float(other));
            return resized.inline && !(to_the_left && alone && !has_text);
        }
        let Some(display) = self.display_value(item) else {
            return true;
        };
        if !display.starts_with("inline") {
            return resized.inline
                && [P::MarginStart, P::MarginEnd]
                    .into_iter()
                    .any(|margin| is_auto(self.style_of(item, margin)));
        }
        let is_block = |id: &String| {
            self.display_value(id)
                .is_some_and(|display| !display.starts_with("inline"))
                && !self.may_float(id)
        };
        let at = siblings.iter().position(|other| other == item);
        let alone = !has_text
            && at.is_some_and(|at| {
                [at.checked_sub(1), at.checked_add(1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|beside| siblings.get(beside))
                    .all(is_block)
            });
        // The line starts at the top of a box that is alone on it.
        let on_the_line = !alone
            && !matches!(self.style_of(item, P::VerticalAlign), Some(V::Keyword { value }) if value == "top");
        let along_the_line = !alone || !self.lines_start_at_the_start(block);
        resized.block && on_the_line || resized.inline && along_the_line
    }

    fn lines_start_at_the_start(&self, block: &str) -> bool {
        let mut current = Some(block);
        while let Some(id) = current {
            match self.style_of(id, P::TextAlign) {
                None => {}
                Some(V::Keyword { value }) => {
                    return matches!(value.as_str(), "start" | "left" | "justify");
                }
                Some(_) => return false,
            }
            // A table header centers its lines by itself.
            if self.tag(id).eq_ignore_ascii_case("th")
                || self.tag(id).eq_ignore_ascii_case("button")
            {
                return false;
            }
            current = self.parent_of(id);
        }
        true
    }

    /// Whether an item before `item` in a flex container has the size that this one leaves, or
    /// this one can go to another line.
    fn flexes_before(&self, row: &str, item: &str, main: Axis, reversed: bool) -> bool {
        let (Some(node), Some(own)) = (self.boxes.get(row), self.boxes.get(item)) else {
            return true;
        };
        let start = |node: &dui_layout::BoxNode| match main {
            Axis::Inline => node.x,
            Axis::Block => node.y,
        };
        let has_room = main == Axis::Inline || self.height_can_leave_room(row);
        // A minimum alone never makes a box too small for its contents.
        let has_end = main == Axis::Inline
            || !keyword_is_auto(self.style_of(row, P::MaxHeight))
                && self.style_of(row, P::MaxHeight).is_some()
            || has_room && (is_length(self.style_of(row, P::Height)) || !self.only_minimum(row));
        let line_has_room = self.line_has_room(node, main, reversed);
        let wraps = !matches!(self.style_of(row, P::Wrap), None | Some(V::Keyword { .. }))
            || self
                .style_keyword(row, P::Wrap)
                .is_some_and(|wrap| wrap != "nowrap");
        node.children
            .iter()
            .filter(|child| child.id != item && self.in_flow(&child.id))
            .filter(|child| {
                let after = start(child) - start(own);
                (if reversed { -after } else { after }) <= EPSILON
            })
            .any(|child| {
                let grows = self
                    .style_of(&child.id, P::Grow)
                    .is_some_and(|grow| !is_zero(Some(grow)));
                grows && has_room
                    || has_end && !line_has_room && (wraps || self.can_shrink(child, main))
            })
    }

    /// Whether the items of a flex line leave room as they were laid out. An unknown item that
    /// needs more than this room is not looked for.
    fn line_has_room(&self, node: &dui_layout::BoxNode, main: Axis, reversed: bool) -> bool {
        let span = |node: &dui_layout::BoxNode| match main {
            Axis::Inline => (node.x, node.x + node.width),
            Axis::Block => (node.y, node.y + node.height),
        };
        let leaves_room = |outer: (f64, f64), inside: &[dui_layout::BoxNode]| {
            inside
                .iter()
                .filter(|child| self.in_flow(&child.id))
                .all(|child| {
                    let (start, end) = span(child);
                    if reversed {
                        start > outer.0 + EPSILON
                    } else {
                        end < outer.1 - EPSILON
                    }
                })
        };
        let (start, end) = span(node);
        let (before, after) = match main {
            Axis::Inline => (
                node.border.left + node.padding.left,
                node.border.right + node.padding.right,
            ),
            Axis::Block => (
                node.border.top + node.padding.top,
                node.border.bottom + node.padding.bottom,
            ),
        };
        // Only items that are packed at the start show the room behind the last one.
        content_placement(self.style_of(&node.id, P::JustifyContent)) == Placement::Start
            && leaves_room((start + before, end - after), &node.children)
            // An item that grew has the room inside.
            || node.children.iter().any(|child| {
                self.style_of(&child.id, P::Grow)
                    .is_some_and(|grow| !is_zero(Some(grow)))
                    && self
                        .elements
                        .get(&child.id)
                        .is_some_and(|entry| !entry.has_text)
                    && leaves_room(span(child), &child.children)
            })
    }

    fn only_minimum(&self, id: &str) -> bool {
        self.in_flow(id)
            && !is_length(self.style_of(id, P::Height))
            && !matches!(
                self.parent_of(id)
                    .and_then(|parent| self.display_value(parent)),
                Some("flex" | "inline-flex" | "grid" | "inline-grid")
            )
    }

    /// Whether a flex item can become smaller than it is. A column does not make an item lower
    /// than its contents, unless the item says so.
    fn can_shrink(&self, item: &dui_layout::BoxNode, main: Axis) -> bool {
        if is_zero(self.style_of(&item.id, P::Shrink)) {
            return false;
        }
        if main == Axis::Inline
            || self.may_scroll(&item.id)
            || is_length(self.style_of(&item.id, P::MinHeight))
        {
            return true;
        }
        let end = item.y + item.height - EPSILON;
        !item
            .children
            .iter()
            .any(|child| child.y + child.height >= end)
            && [P::Height, P::FlexBasis]
                .into_iter()
                .any(|property| is_length(self.style_of(&item.id, property)))
    }

    fn flex_item_moves(&self, row: &str, item: &str, resized: Resized) -> bool {
        let keyword = |property, initial| match self.style_of(row, property) {
            None => Some(initial),
            Some(V::Keyword { value }) => Some(value.as_str()),
            Some(_) => None,
        };
        let direction = keyword(P::Direction, "row");
        let wrap = keyword(P::Wrap, "nowrap");
        let (Some(direction), Some(wrap)) = (direction, wrap) else {
            return true;
        };
        if !horizontal_axis(&self.elements, row) {
            return true;
        }
        let reversed = direction.to_ascii_lowercase().ends_with("reverse");
        let (main, main_resized, cross_resized) = if direction.starts_with("column") {
            (Axis::Block, resized.block, resized.inline)
        } else {
            (Axis::Inline, resized.inline, resized.block)
        };
        if main_resized && self.flexes_before(row, item, main, reversed) {
            return true;
        }
        let tall = self.height_can_leave_room(row);
        let main_room = (main == Axis::Inline || tall) && !self.an_item_grows(row, main);
        if main_resized && main_room {
            let placement = content_placement(self.style_of(row, P::JustifyContent));
            let placed_by_size = match placement {
                Placement::Start => reversed,
                Placement::Spread => reversed || !self.starts_first(row, item, main),
                Placement::BySize => true,
            };
            if placed_by_size || self.auto_margin_before(row, item, main) {
                return true;
            }
        }
        if !cross_resized {
            return false;
        }
        let cross = if main == Axis::Inline {
            Axis::Block
        } else {
            Axis::Inline
        };
        let several = self
            .boxes
            .get(row)
            .is_none_or(|node| node.children.len() > 1);
        let line_room = cross == Axis::Inline || tall || several;
        if line_room && self.item_aligned_by_size(row, item, cross) {
            return true;
        }
        let lines = wrap != "nowrap" && (cross == Axis::Inline || tall);
        lines
            && (wrap.to_ascii_lowercase().ends_with("reverse")
                || match stretched_placement(self.style_of(row, P::AlignContent)) {
                    Placement::Start => false,
                    Placement::Spread => !self.starts_first(row, item, cross),
                    Placement::BySize => true,
                })
    }

    fn grid_item_moves(&self, grid: &str, item: &str, resized: Resized) -> bool {
        if !horizontal_axis(&self.elements, grid) {
            return true;
        }
        let tall = self.height_can_leave_room(grid);
        let several = self
            .boxes
            .get(grid)
            .is_none_or(|node| node.children.len() > 1);
        let moves = |axis, room: bool, tracks, content| {
            let tracks = match self.style_of(grid, tracks) {
                Some(V::Tracks { tracks }) => tracks.as_slice(),
                _ => &[],
            };
            let area_room = room || several || !tracks.is_empty();
            if area_room && self.item_aligned_by_size(grid, item, axis) {
                return true;
            }
            // Nothing is left over beside a track that takes the rest, and tracks of fixed
            // columns are as wide as they say.
            let of_fixed_columns = axis == Axis::Inline
                && !tracks.is_empty()
                && tracks
                    .iter()
                    .all(|track| matches!(track, GridTrack::Length(_)));
            room && !of_fixed_columns
                && !tracks.iter().any(takes_the_rest)
                && match stretched_placement(self.style_of(grid, content)) {
                    Placement::Start => false,
                    Placement::Spread => !self.starts_first(grid, item, axis),
                    Placement::BySize => true,
                }
        };
        resized.inline
            && moves(
                Axis::Inline,
                true,
                P::GridTemplateColumns,
                P::JustifyContent,
            )
            || resized.block && moves(Axis::Block, tall, P::GridTemplateRows, P::AlignContent)
    }

    /// Whether the contents of a table cell can start below its top (CSS 2.1 §17.5.4).
    fn cell_contents_move(&self, cell: &str) -> bool {
        let content = self.style_of(cell, P::AlignContent);
        let is_normal =
            content.is_none() || matches!(content, Some(V::Keyword { value }) if value == "normal");
        if !is_normal {
            if content_placement(content) != Placement::BySize {
                return false;
            }
        } else if matches!(self.style_of(cell, P::VerticalAlign), Some(V::Keyword { value }) if value == "top")
        {
            return false;
        }
        // Another cell of the row, or a height that the cell or a box around it has, makes the
        // cell taller than its contents.
        let row = self.parent_of(cell);
        if row
            .and_then(|row| self.children.get(row))
            .is_none_or(|cells| cells.len() > 1)
        {
            return true;
        }
        let mut current = Some(cell);
        while let Some(id) = current {
            if !self
                .display_value(id)
                .is_some_and(|display| display.contains("table"))
            {
                return false;
            }
            if self.has_own_height(id) {
                return true;
            }
            current = self.parent_of(id);
        }
        false
    }

    /// Whether a box out of the flow starts where its own size puts it.
    fn positioned_by_size(&self, container: &str, item: &str, resized: Resized) -> bool {
        let by_size = |[start, end, margin]: [P; 3], align| {
            let is_set = |property| {
                self.style_of(item, property)
                    .is_some_and(|value| !is_auto(Some(value)))
            };
            match (is_set(start), is_set(end)) {
                (true, false) => false,
                (false, true) => true,
                (true, true) => {
                    is_auto(self.style_of(item, margin))
                        || self.style_of(item, align).is_some_and(|value| {
                            !is_auto(Some(value))
                                && content_placement(Some(value)) != Placement::Start
                        })
                }
                // It stands where it would stand in the flow.
                (false, false) => {
                    let axis = if align == P::AlignSelf {
                        Axis::Block
                    } else {
                        Axis::Inline
                    };
                    let is_flex_or_grid = self.display_value(container).is_some_and(|display| {
                        display.ends_with("flex") || display.ends_with("grid")
                    });
                    is_flex_or_grid
                        && (self.item_aligned_by_size(container, item, axis)
                            || content_placement(self.style_of(container, P::JustifyContent))
                                == Placement::BySize)
                }
            }
        };
        resized.inline && by_size([P::Left, P::Right, P::MarginStart], P::JustifySelf)
            || resized.block && by_size([P::Top, P::Bottom, P::MarginTop], P::AlignSelf)
    }

    /// Whether `item` stands in its line or area where its own size puts it.
    fn item_aligned_by_size(&self, container: &str, item: &str, axis: Axis) -> bool {
        let is_grid = self
            .display_value(container)
            .is_some_and(|display| display.ends_with("grid"));
        let margin = match axis {
            Axis::Inline => P::MarginStart,
            Axis::Block => P::MarginTop,
        };
        if is_auto(self.style_of(item, margin)) {
            return true;
        }
        let (own, all) = if is_grid && axis == Axis::Inline {
            (P::JustifySelf, P::JustifyItems)
        } else {
            (P::AlignSelf, P::AlignItems)
        };
        let own = self
            .style_of(item, own)
            .filter(|value| !is_auto(Some(value)));
        match own.or_else(|| self.style_of(container, all)) {
            None => false,
            Some(V::Keyword { value }) => {
                !matches!(value.as_str(), "normal" | "stretch" | "start" | "legacy")
            }
            Some(_) => true,
        }
    }

    /// Whether an auto margin takes the room before `item` in its line.
    fn auto_margin_before(&self, row: &str, item: &str, axis: Axis) -> bool {
        let (start, end) = match axis {
            Axis::Inline => (P::MarginStart, P::MarginEnd),
            Axis::Block => (P::MarginTop, P::MarginBottom),
        };
        let Some(node) = self.boxes.get(row) else {
            return true;
        };
        node.children
            .iter()
            .take_while(|child| child.id != item)
            .any(|child| {
                is_auto(self.style_of(&child.id, start)) || is_auto(self.style_of(&child.id, end))
            })
            || is_auto(self.style_of(item, start))
    }

    /// Whether an item takes all the room that is left in its line.
    fn an_item_grows(&self, row: &str, axis: Axis) -> bool {
        let limit = match axis {
            Axis::Inline => P::MaxWidth,
            Axis::Block => P::MaxHeight,
        };
        self.boxes.get(row).is_some_and(|node| {
            node.children.iter().any(|child| {
                matches!(self.style_of(&child.id, P::Grow), Some(V::Number { value }) if *value >= 1.0)
                    && self.in_flow(&child.id)
                    && self
                        .style_of(&child.id, limit)
                        .is_none_or(|value| matches!(value, V::Keyword { value } if value == "none"))
            })
        })
    }

    /// Whether no box beside `item` starts before it.
    fn starts_first(&self, container: &str, item: &str, axis: Axis) -> bool {
        let start = |node: &dui_layout::BoxNode| match axis {
            Axis::Inline => node.x,
            Axis::Block => node.y,
        };
        let (Some(node), Some(own)) = (self.boxes.get(container), self.boxes.get(item)) else {
            return false;
        };
        node.children
            .iter()
            .all(|child| start(own) <= start(child) + EPSILON)
    }

    fn has_own_height(&self, id: &str) -> bool {
        let is_set = |property| {
            let value = self.style_of(id, property);
            !keyword_is_auto(value) && !is_zero(value)
        };
        is_set(P::Height) || is_set(P::MinHeight) || is_set(P::AspectRatio)
    }

    /// Whether a box can be taller than its contents.
    fn height_can_leave_room(&self, id: &str) -> bool {
        if self.has_own_height(id) || !self.in_flow(id) {
            return true;
        }
        let mut parent = self.parent_of(id);
        while let Some(around) = parent
            && self.style_keyword(around, P::Display) == Some("contents")
        {
            parent = self.parent_of(around);
        }
        let Some(parent) = parent else {
            return false;
        };
        match self.display_value(parent) {
            Some("flex" | "inline-flex") => {
                let is_column = matches!(self.style_of(parent, P::Direction),
                    Some(V::Keyword { value }) if value.starts_with("column"));
                !is_column
                    || !self
                        .style_of(id, P::Grow)
                        .is_none_or(|grow| is_zero(Some(grow)))
            }
            Some(display) => display.ends_with("grid") || display.starts_with("table"),
            None => true,
        }
    }

    fn height_follows_contents(&self, item: &str, container: &str) -> bool {
        let height = self.style_of(item, P::Height);
        if !is_length(height) || is_percentage(height) && !self.has_definite_height(container) {
            return true;
        }
        // A column that is too short for its items shrinks them, down to what they hold.
        let is_column = self
            .display_value(container)
            .is_some_and(|display| display.ends_with("flex"))
            && matches!(self.style_of(container, P::Direction),
                Some(V::Keyword { value }) if value.starts_with("column"));
        is_column
            && !is_zero(self.style_of(item, P::Shrink))
            && self.boxes.get(container).is_none_or(|node| {
                node.children
                    .iter()
                    .any(|child| child.y + child.height > node.y + node.height + EPSILON)
            })
    }

    fn has_definite_height(&self, id: &str) -> bool {
        let mut current = id;
        loop {
            let height = self.style_of(current, P::Height);
            if !is_length(height) {
                return false;
            }
            if !is_percentage(height) {
                return true;
            }
            let Some(parent) = self.parent_of(current) else {
                return true;
            };
            current = parent;
        }
    }

    fn width_follows_contents(&self, item: &str, container: &str) -> bool {
        let width = self.style_of(item, P::Width);
        if is_percentage(width) {
            // The share of a box that is as wide as its contents counts these for that width.
            return self.parent_of(container).is_some_and(|outer| {
                self.in_flow(item) && self.width_follows_contents(container, outer)
            });
        }
        if is_length(width) {
            return false;
        }
        if !keyword_is_auto(width) {
            return true;
        }
        if !self.in_flow(item) {
            let is_set = |property| {
                self.style_of(item, property)
                    .is_some_and(|value| !is_auto(Some(value)))
            };
            return !(is_set(P::Left) && is_set(P::Right));
        }
        let stretched = || {
            !self.item_aligned_by_size(container, item, Axis::Inline)
                && !is_auto(self.style_of(item, P::MarginEnd))
                && !matches!(
                    self.style_of(container, P::AlignItems),
                    Some(V::Keyword { value }) if value == "start"
                )
                && !matches!(
                    self.style_of(item, P::AlignSelf),
                    Some(V::Keyword { value }) if value == "start"
                )
        };
        match self.display_value(container) {
            Some("flex" | "inline-flex") => {
                let is_column = matches!(self.style_of(container, P::Direction),
                    Some(V::Keyword { value }) if value.starts_with("column"));
                !is_column || !stretched()
            }
            Some("grid" | "inline-grid") => {
                self.item_aligned_by_size(container, item, Axis::Inline)
                    || [
                        self.style_of(container, P::JustifyItems),
                        self.style_of(item, P::JustifySelf),
                    ]
                    .into_iter()
                    .any(|value| matches!(value, Some(V::Keyword { value }) if value == "start"))
            }
            _ => {
                self.may_float(item)
                    || !matches!(
                        self.display_value(item),
                        Some("block" | "flow-root" | "list-item" | "flex" | "grid")
                    )
            }
        }
    }

    /// The size of a block that only moves with the contents of a box around it. The caller
    /// knows that the place of the block is not proven.
    pub(super) fn moved_block_size(&mut self, id: &str) -> Option<Value> {
        if self.local_proof(id).proof != Proof::Proven {
            return None;
        }
        let node = *self.boxes.get(id)?;
        let zoom = self.effective_zoom(id)?;
        let (width, height) = (node.width / zoom, node.height / zoom);
        let is_px = matches!(
            self.style_of(id, P::Height),
            Some(V::Length { unit: LengthUnit::Px, value }) if value.fract() == 0.0
        );
        let has_other_limits = [P::MinHeight, P::MaxHeight, P::AspectRatio]
            .into_iter()
            .any(|property| self.style_of(id, property).is_some());
        // Whole pixels round to the same size at every place.
        if !finite(node)
            || width.fract() != 0.0
            || height.fract() != 0.0
            || !is_px
            || has_other_limits
            || !matches!(self.display_value(id), Some("block" | "flow-root"))
            || self.may_scroll(id)
            || !horizontal_axis(&self.elements, id)
        {
            return None;
        }
        let mut item = id.to_owned();
        while let Some(parent) = self.parent_of(&item).map(str::to_owned) {
            if !self.in_flow(&item)
                || self.display_value(&parent) == Some("contents")
                || self.width_follows_contents(&item, &parent)
            {
                return None;
            }
            item = parent;
        }
        if self.display_value(self.parent_of(id)?) != Some("block") {
            return None;
        }
        let only_moved = self.unknowns.iter().all(|(other, (_, taint))| {
            *taint != Taint::Subtree && !self.unknown_affects_size(other, id, *taint)
                || !self.unknown_affects_read(other, id, *taint)
        });
        only_moved.then(|| {
            json!({
                "sizeOnly": true, "offsetWidth": width, "offsetHeight": height,
                "resize": resize_dimensions(node, zoom),
            })
        })
    }
}
