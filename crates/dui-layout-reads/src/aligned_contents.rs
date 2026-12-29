//! Which boxes move because a box around them aligns contents of unknown size.
//!
//! In block flow a later box does not move an earlier one. That ends where a box further out
//! centers its contents, aligns them to its end or spreads them: their size decides where they
//! start, so everything in them moves.

use super::{ancestry::Place, context::Context, elements::horizontal_axis};
use crate::{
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

    /// The outermost box around `unknown` whose contents start somewhere else when `unknown` has
    /// another size. Everything in that box moves.
    pub(super) fn outermost_shift(&self, unknown: &str) -> Option<Place> {
        if let Some(known) = self.shifts.borrow().get(unknown) {
            return *known;
        }
        let place = self.find_outermost_shift(unknown);
        self.shifts.borrow_mut().insert(unknown.to_owned(), place);
        place
    }

    fn find_outermost_shift(&self, unknown: &str) -> Option<Place> {
        let mut resized = Resized {
            inline: true,
            block: true,
        };
        let mut found = None;
        let mut item = unknown;
        let mut container = self.parent_of(item);
        while let Some(id) = container {
            container = self.parent_of(id);
            // `display: contents` makes no box. Its children are items of the box around it.
            if self.style_keyword(id, P::Display) == Some("contents") {
                continue;
            }
            if item != unknown {
                resized.inline &= self.width_follows_contents(item, id);
                resized.block &= self.height_follows_contents(item, id);
            }
            if !resized.inline && !resized.block {
                break;
            }
            let positioned = !self.in_flow(item);
            if self.moves(id, item, resized) {
                // A positioned box moves with everything in it, and nothing beside it does.
                let moved = if positioned { item } else { id };
                found = self.ancestry().place(moved);
            }
            if positioned {
                break;
            }
            item = id;
        }
        found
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
            "table-cell" => resized.block && self.cell_contents_move(container),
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
            }
            _ => false,
        }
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

    /// The size of a block or table that only moves with the contents of a box around it. Its
    /// width comes from outside or from its own style, and its height from its own style or
    /// contents. The caller knows that the place of the block is not proven.
    pub(super) fn moved_block_size(&mut self, id: &str) -> Option<Value> {
        if self.local_proof(id).proof != Proof::Proven {
            return None;
        }
        let node = *self.boxes.get(id)?;
        let zoom = self.effective_zoom(id)?;
        let (width, height) = (node.width / zoom, node.height / zoom);
        let height_style = self.style_of(id, P::Height);
        let own_height = keyword_is_auto(height_style)
            || matches!(
                height_style,
                Some(V::Length {
                    unit: LengthUnit::Px,
                    ..
                })
            );
        let has_other_limits = [P::MinHeight, P::MaxHeight, P::AspectRatio]
            .into_iter()
            .any(|property| self.style_of(id, property).is_some());
        // Whole pixels round to the same size at every place.
        if !finite(node)
            || width.fract() != 0.0
            || height.fract() != 0.0
            || !own_height
            || has_other_limits
            || !matches!(
                self.display_value(id),
                Some("block" | "flow-root" | "table")
            )
            || self.may_scroll(id)
            || !horizontal_axis(&self.elements, id)
        {
            return None;
        }
        // A table is as wide as its contents only where it has no width of its own.
        let own_width =
            is_length(self.style_of(id, P::Width)) && !is_percentage(self.style_of(id, P::Width));
        let mut item = id.to_owned();
        while let Some(parent) = self.parent_of(&item).map(str::to_owned) {
            if !self.in_flow(&item)
                || self.display_value(&parent) == Some("contents")
                || !own_width && self.width_follows_contents(&item, &parent)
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
