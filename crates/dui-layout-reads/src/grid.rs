//! A descendant of another grid item cannot change a track whose size
//! and placement are already determined without its intrinsic contribution.
use super::{
    context::Context,
    elements::horizontal_axis,
    proof::Proof,
    style_values::{keyword_is_auto, style_value},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use sm::{GridTrack, LengthUnit, StyleProperty as P, StyleValue as V};
use std::collections::{BTreeMap, BTreeSet};

fn zero(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length { value: 0.0, .. } | V::Number { value: 0.0 })
    )
}

pub(super) fn fixed(track: &GridTrack) -> bool {
    let GridTrack::Length(length) = track else {
        return false;
    };
    length.terms().iter().all(|term| {
        matches!(term.unit, LengthUnit::Px | LengthUnit::Rem)
            && term.value.is_finite()
            && term.value >= 0.0
    })
}

fn independent_track(track: &GridTrack) -> bool {
    fixed(track)
        || matches!(track, GridTrack::MinMax(pair)
            if fixed(&pair.min) && matches!(&*pair.max, GridTrack::Fraction(f) if f.fr.is_finite() && f.fr > 0.0))
}

fn stretch(value: Option<&V>) -> bool {
    value.is_none()
        || matches!(value, Some(V::Keyword {value}) if matches!(value.as_str(), "normal" | "stretch"))
}

fn positive_px(value: Option<&V>) -> bool {
    matches!(value, Some(V::Length {unit: LengthUnit::Px, value}) if value.is_finite() && *value > 0.0)
}

pub(super) fn percentage(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length {
            unit: LengthUnit::Percent,
            ..
        })
    )
}

/// The column span of an item that names no line. The cascade preserves the two original
/// longhands alongside the composed span, so a definite line still pins placement.
pub(super) fn auto_placed_span(item: &sm::Element, columns: usize) -> Option<usize> {
    let span = match style_value(item, P::GridColumnSpan) {
        None => 1,
        Some(V::Number { value })
            if value.fract() == 0.0 && *value >= 1.0 && *value <= columns as f64 =>
        {
            *value as usize
        }
        _ => return None,
    };
    [P::GridColumnStart, P::GridColumnEnd]
        .into_iter()
        .all(|p| {
            let line = style_value(item, p);
            keyword_is_auto(line)
                || line.and_then(dui_css::value::numeric_grid_span) == Some(span as f64)
        })
        .then_some(span)
}

/// How a container fills its rows: a grid, full lines of a wrapping row, or a flex column.
struct RowFlow {
    grid: bool,
    wrapping_row: bool,
    columns: usize,
}

impl Context<'_> {
    // Fixed-minimum tracks do not consult intrinsic contributions. Follow only
    // stretched block and column children that fill their parent's content box.
    // No assumption about vertical flex shrink, sibling heights or coordinates.
    pub(super) fn grid_client_width(&self, id: &str) -> Option<serde_json::Value> {
        let mut key = id;
        let target = self.boxes.get(id)?;
        if !super::own_geometry::zero_border_edges(self.elements.get(id)?.element, target)
            || [target.padding.left, target.padding.right]
                .iter()
                .any(|v| *v != 0.)
            || self.display(id) != Some("block")
        {
            return None;
        }
        loop {
            let entry = self.elements.get(key)?;
            let node = *self.boxes.get(key)?;
            if !self.stretched_border_box(key, entry.element, node)? {
                return None;
            }
            let parent = entry.parent.as_deref()?;
            if self.box_parents.get(key)?.as_str() != parent {
                return None;
            }
            let owner = self.elements.get(parent)?.element;
            match self.display(parent)? {
                "grid" => {
                    if !keyword_is_auto(style_value(entry.element, P::JustifySelf))
                        || !keyword_is_auto(style_value(entry.element, P::Width))
                        || !self.independent_track_items(parent, owner)
                        || self.foreign_unknown_sizes(parent, id)
                    {
                        return None;
                    }
                    return self.grid_item_client_size(id, target);
                }
                "flex"
                    if self.style_keyword(parent, P::Direction) == Some("column")
                        && matches!(self.style_keyword(parent, P::Wrap), None | Some("nowrap"))
                        && stretch(style_value(owner, P::AlignItems)) => {}
                "block" => (),
                _ => return None,
            }
            let b = self.boxes.get(parent)?;
            if (node.width
                - (b.width - b.border.left - b.border.right - b.padding.left - b.padding.right))
                .abs()
                > super::rects::EPSILON
            {
                return None;
            }
            key = parent;
        }
    }

    /// A block or flex box without scroll indicators whose auto or full width takes the whole
    /// inline size its parent offers.
    fn stretched_border_box(&self, key: &str, el: &sm::Element, node: &BoxNode) -> Option<bool> {
        let field = |p| style_value(el, p);
        Some(
            self.flow_box_with_auto_ratio(key)
                && !self.may_scroll(key)
                && self.effective_zoom(key)? == 1.
                && self.fact(key)?.scrollbar_inline_unknowns.is_empty()
                && node.scrollbar.left == 0.
                && node.scrollbar.right == 0.
                && super::rects::finite(node)
                && node.width > 0.
                && matches!(self.display(key), Some("block" | "flex"))
                && matches!(field(P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
                && [P::MarginStart, P::MarginEnd]
                    .into_iter()
                    .all(|p| zero(field(p)))
                && keyword_is_auto(field(P::MinWidth))
                && field(P::MaxWidth).is_none()
                && keyword_is_auto(field(P::AlignSelf))
                && (keyword_is_auto(field(P::Width))
                    || matches!(
                        field(P::Width),
                        Some(V::Length {
                            unit: LengthUnit::Percent,
                            value: 100.
                        })
                    )),
        )
    }

    /// The columns of the grid are fixed without its items, and every item only spans columns
    /// it names itself.
    fn independent_track_items(&self, id: &str, owner: &sm::Element) -> bool {
        let style = |p| style_value(owner, p);
        if !self.independent_flow_width(id)
            || !stretch(style(P::JustifyItems))
            || self.may_scroll(id)
            || owner.children.len() < 2
            || [
                P::GridAutoFlow,
                P::GridAutoColumns,
                P::GridTemplateAreas,
                P::GridColumnMinimum,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
        {
            return false;
        }
        let Some(V::Tracks { tracks }) = style(P::GridTemplateColumns) else {
            return false;
        };
        !tracks.is_empty()
            && tracks.iter().all(independent_track)
            && owner.children.iter().all(|child| {
                let sm::Node::Element(item) = child else {
                    return false;
                };
                self.grid_flow_box(&item.id)
                    && self
                        .box_parents
                        .get(&item.id)
                        .is_some_and(|parent| parent == id)
                    && auto_placed_span(item, tracks.len()).is_some()
            })
    }

    /// An unknown outside the grid can reach the inline size that the read asks for.
    fn foreign_unknown_sizes(&self, grid: &str, id: &str) -> bool {
        self.unknowns.iter().any(|(other, (_, taint))| {
            *taint != super::proof::Taint::InlineContainment
                && !self.ancestor_or_self(grid, other)
                && self.unknown_affects_read_axis(
                    other,
                    id,
                    *taint,
                    super::proof::DependencyAxis::InlineSize,
                )
        })
    }

    fn grid_item_client_size(&self, id: &str, target: &BoxNode) -> Option<serde_json::Value> {
        let mut answer = serde_json::json!({
            "sizeOnly": true,
            "clientWidth": self.unscaled_rounded_size(id, target.width)?,
        });
        let fact = self.fact(id)?;
        if fact.capped_column_minimum
            && fact.scrollbar_block_unknowns.is_empty()
            && target.height > 0.
            && target.padding.top == 0.
            && target.padding.bottom == 0.
            && target.scrollbar.top == 0.
            && target.scrollbar.bottom == 0.
        {
            answer["clientHeight"] = self.unscaled_rounded_size(id, target.height)?.into();
            answer["resize"] = super::rects::resize_dimensions(target, 1.);
        }
        Some(answer)
    }

    fn grid_flow_box(&self, id: &str) -> bool {
        self.flow_box_with_auto_ratio(id)
            && style_value(self.elements[id].element, P::AspectRatio).is_none()
    }

    fn flow_box_with_auto_ratio(&self, id: &str) -> bool {
        self.local_proofs
            .get(id)
            .is_some_and(|p| p.proof == Proof::Proven)
            && self.in_flow(id)
            && !self.may_float(id)
            && horizontal_axis(&self.elements, id)
            && matches!(
                self.style_keyword(id, P::WritingDirection),
                None | Some("ltr")
            )
            && self.elements.get(id).is_some_and(|entry| {
                !entry.inside_svg
                    && entry.element.style.iter().all(|s| s.when.is_none())
                    && keyword_is_auto(style_value(entry.element, P::AspectRatio))
                    && [P::ColumnCount, P::ColumnWidth]
                        .into_iter()
                        .all(|p| style_value(entry.element, p).is_none())
            })
    }

    // Follow the source of available width. A zero flex basis is definite
    // only once the row itself has a definite inline size.
    pub(super) fn independent_flow_width(&self, start: &str) -> bool {
        let mut id = start;
        loop {
            if !self.grid_flow_box(id) {
                return false;
            }
            let entry = &self.elements[id];
            let style = |p| style_value(entry.element, p);
            let pixels = positive_px(style(P::Width));
            if !pixels
                && !keyword_is_auto(style(P::Width))
                && !matches!(style(P::Width), Some(V::Length {unit: LengthUnit::Percent, value}) if *value > 0.0)
            {
                return false;
            }
            let Some(parent) = entry.parent.as_deref() else {
                return entry.element.tag == "html" || pixels;
            };
            if self.box_parents.get(id).map(String::as_str) != Some(parent) {
                return false;
            }
            match self.display(parent) {
                Some("block" | "flow-root") => {
                    if pixels {
                        return true;
                    }
                }
                // A previously proven grid supplies a definite area to
                // a stretched item, including a percentage-sized child.
                Some("grid") => return self.independent_grids.contains(parent),
                Some("flex") => {
                    let container = self.elements[parent].element;
                    if !stretch(style_value(container, P::AlignItems))
                        || !keyword_is_auto(style(P::AlignSelf))
                        || !matches!(self.style_keyword(parent, P::Wrap), None | Some("nowrap"))
                    {
                        return false;
                    }
                    if matches!(
                        self.style_keyword(parent, P::Direction),
                        None | Some("row" | "row-reverse")
                    ) {
                        if !zero(style(P::MinWidth))
                            || !(zero(style(P::FlexBasis))
                                || (pixels && keyword_is_auto(style(P::FlexBasis))))
                        {
                            return false;
                        }
                    } else if (id == start && self.display(start) == Some("grid"))
                        || keyword_is_auto(style(P::Width))
                            && [P::MarginStart, P::MarginEnd]
                                .into_iter()
                                .any(|p| style(p).is_some() && keyword_is_auto(style(p)))
                    {
                        return false;
                    }
                }
                _ => return false,
            }
            id = parent;
        }
    }

    // CSS Grid §11.5–11.7. With definite available space, fixed minima
    // and fixed or flexible maxima, column sizes do not consult content.
    // Keep clipping local so overflow cannot change an ancestor scrollbar.
    pub(super) fn independent_grid(&self, id: &str) -> bool {
        if self.display(id) != Some("grid")
            || self.overflow_values(id) != ("hidden", "hidden")
            || !self.independent_flow_width(id)
        {
            return false;
        }
        let entry = &self.elements[id];
        let grid = |p| style_value(entry.element, p);
        let Some(V::Tracks { tracks }) = grid(P::GridTemplateColumns) else {
            return false;
        };
        if tracks.is_empty()
            || !tracks.iter().all(independent_track)
            || !positive_px(grid(P::Height))
            || ![P::AlignContent, P::AlignItems, P::JustifyItems]
                .into_iter()
                .all(|p| stretch(grid(p)))
            || [
                P::GridAutoFlow,
                P::GridAutoRows,
                P::GridAutoColumns,
                P::GridColumnMinimum,
                P::GridTemplateAreas,
            ]
            .into_iter()
            .any(|p| grid(p).is_some())
            || entry.has_text
        {
            return false;
        }
        let implicit = match grid(P::GridTemplateRows) {
            None => true,
            Some(V::Tracks { tracks }) if tracks.len() == 1 && independent_track(&tracks[0]) => {
                false
            }
            _ => return false,
        };
        // Either ordinary row-major placement that fits a single row,
        // or every item explicitly pinned to a cell in that row.
        let mut visible = 0;
        let mut pinned = 0;
        for child in &entry.element.children {
            let sm::Node::Element(item) = child else {
                return false;
            };
            if self
                .local_proofs
                .get(&item.id)
                .is_some_and(|p| p.proof == Proof::Hidden)
            {
                continue;
            }
            let style = |p| style_value(item, p);
            if !matches!(
                self.display(&item.id),
                Some("block" | "flow-root" | "flex" | "grid")
            ) || !self.grid_flow_box(&item.id)
                || self.box_parents.get(&item.id).map(String::as_str) != Some(id)
                || [
                    P::GridColumnSpan,
                    P::GridRowSpan,
                    P::GridColumnEnd,
                    P::GridRowEnd,
                    P::Order,
                ]
                .into_iter()
                .any(|p| style(p).is_some())
                || !keyword_is_auto(style(P::AlignSelf))
                || !keyword_is_auto(style(P::JustifySelf))
                || !zero(style(P::MinWidth))
            {
                return false;
            }
            // A single auto row stretches to the definite available height
            // only when no content-based minimum or baseline can enlarge it.
            if implicit
                && (!zero(style(P::MinHeight))
                    || !(keyword_is_auto(style(P::Height))
                        || matches!(
                            style(P::Height),
                            Some(V::Length {
                                unit: LengthUnit::Percent,
                                value: 100.0
                            })
                        )))
            {
                return false;
            }
            match (style(P::GridColumnStart), style(P::GridRowStart)) {
                (None, None) => {}
                (Some(V::Number { value: col }), Some(V::Number { value: 1.0 }))
                    if col.fract() == 0.0 && *col >= 1.0 && *col <= tracks.len() as f64 =>
                {
                    pinned += 1
                }
                _ => return false,
            }
            visible += 1;
        }
        visible >= 2 && (pinned == visible || (pinned == 0 && visible <= tracks.len()))
    }
}

impl Context<'_> {
    // A definite height, a scrollport or a flex item that can shrink below
    // its contents can turn a later contribution into negative free space.
    // Require an auto-height path back to the root. A viewport minimum on
    // the outer stack can add space, but cannot shrink earlier items.
    fn content_height_path(&self, id: &str, wrapping_row: bool) -> bool {
        for key in self.chain(id) {
            let entry = &self.elements[&key];
            let style = |p| style_value(entry.element, p);
            if !self.grid_flow_box(&key)
                || !keyword_is_auto(style(P::Height))
                || style(P::MaxHeight).is_some()
                || self.overflow_values(&key) != ("visible", "visible")
                || !matches!(self.display(&key), Some("block" | "flex" | "grid"))
                || (key != id && self.display(&key) == Some("grid"))
            {
                return false;
            }
            if self.display(&key) == Some("flex")
                && (!(wrapping_row && key == id
                    || matches!(self.style_keyword(&key, P::Wrap), None | Some("nowrap")))
                    || !matches!(
                        self.style_keyword(&key, P::JustifyContent),
                        None | Some("normal" | "start" | "flex-start")
                    )
                    || !matches!(
                        self.style_keyword(&key, P::Direction),
                        None | Some("column" | "row")
                    ))
            {
                return false;
            }
            let Some(parent) = entry.parent.as_deref() else {
                return entry.element.tag == "html";
            };
            if self.display(parent) == Some("flex")
                && self.style_keyword(parent, P::Direction) == Some("column")
                && (!keyword_is_auto(style(P::MinHeight))
                    || !(keyword_is_auto(style(P::FlexBasis))
                        || matches!(
                            style(P::FlexBasis),
                            Some(V::Length {
                                unit: LengthUnit::Percent,
                                value: 0.0
                            })
                        )))
            {
                return false;
            }
        }
        false
    }

    // CSS Flexbox §9.3 collects lines before distributing free space. A
    // 100% outer hypothetical width consumes the entire positive line.
    // Refuse a cap, negative margin or different basis that could let a
    // second item fit, even if the current boxes happen to be on two lines.
    fn full_line_item(&self, item: &sm::Element) -> bool {
        let field = |p| style_value(item, p);
        let full = |p| {
            matches!(
                field(p),
                Some(V::Length {
                    value: 100.0,
                    unit: LengthUnit::Percent,
                })
            )
        };
        full(P::Width)
            && (field(P::MaxWidth).is_none() || full(P::MaxWidth))
            && [P::MarginStart, P::MarginEnd]
                .into_iter()
                .all(|p| field(p).is_none() || zero(field(p)))
    }

    fn wrapping_row(&self, id: &str) -> bool {
        let element = self.elements[id].element;
        self.display(id) == Some("flex")
            && self.style_keyword(id, P::Wrap) == Some("wrap")
            && matches!(self.style_keyword(id, P::Direction), None | Some("row"))
            && keyword_is_auto(style_value(element, P::MinHeight))
            && matches!(
                self.style_keyword(id, P::AlignContent),
                None | Some("normal" | "stretch" | "start" | "flex-start")
            )
            && stretch(style_value(element, P::AlignItems))
            && self.boxes.get(id).is_some_and(|b| {
                let width =
                    b.width - b.border.left - b.border.right - b.padding.left - b.padding.right;
                width.is_finite() && width > 0.0
            })
    }

    // CSS Grid §8.5 and §11. With independent columns and auto rows,
    // row-major, non-spanning items contribute only to their own row.
    // A regular flex column and full-width wrapping items have one item per row.
    fn flow_rows_for(&self, id: &str) -> Option<Vec<(String, usize)>> {
        let flow = self.row_flow(id)?;
        let mut rows = Vec::new();
        let (mut row, mut col) = (0, 0);
        for child in &self.elements[id].element.children {
            if flow.wrapping_row && self.no_anonymous_item(id, child) {
                continue;
            }
            let sm::Node::Element(item) = child else {
                return None;
            };
            if self
                .local_proofs
                .get(&item.id)
                .is_some_and(|p| p.proof == Proof::Hidden)
            {
                continue;
            }
            if !self.contributes_to_own_row(id, item, &flow) {
                return None;
            }
            let span = auto_placed_span(item, flow.columns)?;
            if !flow.grid && style_value(item, P::GridColumnSpan).is_some() {
                return None;
            }
            if col + span > flow.columns {
                row += 1;
                col = 0;
            }
            rows.push((item.id.clone(), row));
            col += span;
        }
        Some(rows)
    }

    /// How the box fills its rows, when its columns and its height do not depend on them.
    fn row_flow(&self, id: &str) -> Option<RowFlow> {
        let entry = &self.elements[id];
        let grid = self.display(id) == Some("grid");
        let wrapping_row = self.wrapping_row(id);
        if !(grid
            || wrapping_row
            || self.display(id) == Some("flex")
                && self.style_keyword(id, P::Direction) == Some("column"))
            || entry.has_text
            || entry.element.children.len() < 2
            || !self.content_height_path(id, wrapping_row)
            || [P::Gap, P::RowGap]
                .into_iter()
                .any(|p| percentage(style_value(entry.element, p)))
        {
            return None;
        }
        let columns = if grid {
            self.independent_columns(entry.element, entry.parent.as_deref()?)?
        } else if self.independent_flow_width(id) {
            1
        } else {
            return None;
        };
        Some(RowFlow {
            grid,
            wrapping_row,
            columns,
        })
    }

    /// The column count of a grid that stretches across a size-independent flex column.
    fn independent_columns(&self, grid: &sm::Element, parent: &str) -> Option<usize> {
        let style = |p| style_value(grid, p);
        if self.display(parent) != Some("flex")
            || self.style_keyword(parent, P::Direction) != Some("column")
            || !self.independent_flow_width(parent)
            || !stretch(style_value(self.elements[parent].element, P::AlignItems))
            || !keyword_is_auto(style(P::AlignSelf))
            || !keyword_is_auto(style(P::Width))
            || !keyword_is_auto(style(P::MinHeight))
            || !keyword_is_auto(style(P::FlexBasis))
            || !matches!(style(P::Grow), None | Some(V::Number { value: 0.0 }))
            || [P::MarginStart, P::MarginEnd]
                .into_iter()
                .any(|p| style(p).is_some() && keyword_is_auto(style(p)))
            || [
                P::GridAutoFlow,
                P::GridAutoColumns,
                P::GridAutoRows,
                P::GridTemplateRows,
                P::GridTemplateAreas,
                P::GridColumnMinimum,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
            || !stretch(style(P::JustifyContent))
            || !stretch(style(P::AlignContent))
            || !stretch(style(P::AlignItems))
        {
            return None;
        }
        match style(P::GridTemplateColumns) {
            None => Some(1),
            Some(V::Tracks { tracks })
                if !tracks.is_empty() && tracks.iter().all(independent_track) =>
            {
                Some(tracks.len())
            }
            _ => None,
        }
    }

    /// A whitespace-only text sequence between flex items does not form an anonymous item.
    /// Never discard non-breaking spaces.
    pub(super) fn no_anonymous_item(&self, id: &str, child: &sm::Node) -> bool {
        let sm::Node::Text(text) = child else {
            return false;
        };
        matches!(
            self.style_keyword(id, P::WhiteSpace),
            None | Some("normal" | "nowrap")
        ) && super::elements::literal_text(&text.parts)
            .is_some_and(|s| s.bytes().all(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t')))
    }

    /// The item lies in the flow of its container and sizes no row but its own.
    fn contributes_to_own_row(&self, id: &str, item: &sm::Element, flow: &RowFlow) -> bool {
        let field = |p| style_value(item, p);
        self.grid_flow_box(&item.id)
            && (!flow.wrapping_row || self.full_line_item(item))
            && self.box_parents.get(&item.id).map(String::as_str) == Some(id)
            && [P::Order, P::GridRowStart, P::GridRowEnd, P::GridRowSpan]
                .into_iter()
                .all(|p| field(p).is_none())
            && keyword_is_auto(field(P::AlignSelf))
            && matches!(self.display(&item.id), Some("block" | "flex" | "grid"))
            && (flow.grid
                || matches!(field(P::Grow), None | Some(V::Number { value: 0.0 }))
                    && keyword_is_auto(field(P::FlexBasis))
                    && ![P::Height, P::MinHeight, P::MaxHeight]
                        .into_iter()
                        .any(|p| percentage(field(p)))
                    && ![P::MarginTop, P::MarginBottom]
                        .into_iter()
                        .any(|p| field(p).is_some() && keyword_is_auto(field(p))))
    }

    pub(super) fn ordered_flow_rows(&self) -> BTreeMap<String, usize> {
        // Only a common ancestor of an unknown and a read can split their
        // paths. Stop at a visited prefix on large, deeply nested pages.
        let mut visited = BTreeSet::new();
        let mut rows = BTreeMap::new();
        for id in self.unknowns.keys() {
            let mut child = id;
            while let Some(parent) = self.elements[child].parent.as_ref() {
                if !visited.insert(parent) {
                    break;
                }
                if let Some(items) = self.flow_rows_for(parent) {
                    rows.extend(items);
                }
                child = parent;
            }
        }
        rows
    }

    // The ordered row proof also establishes definite, content-independent
    // tracks when explicit columns are present. A clipped stretching column
    // then supplies a definite width to the full-width block. Inline-size
    // containment changes neither that width nor the resulting block height.
    // Only cut the dependency across items, never inside the container.
    pub(super) fn independent_panel_width(
        &self,
        grid: &str,
        panel: &str,
        child: &str,
        sibling: &str,
    ) -> bool {
        let item = self.elements[panel].element;
        let container = self.elements[child].element;
        let parent = self.elements[grid].element;
        self.flow_rows.contains_key(panel)
            && self.flow_rows.contains_key(sibling)
            && self.display(grid) == Some("grid")
            && style_value(parent, P::GridTemplateColumns).is_some()
            && stretch(style_value(parent, P::JustifyItems))
            && self.display(panel) == Some("flex")
            && self.style_keyword(panel, P::Direction) == Some("column")
            && matches!(self.style_keyword(panel, P::Wrap), None | Some("nowrap"))
            && self.overflow_values(panel) == ("hidden", "hidden")
            && [P::Width, P::MinWidth, P::MaxWidth, P::JustifySelf]
                .into_iter()
                .all(|p| keyword_is_auto(style_value(item, p)))
            && [P::MarginStart, P::MarginEnd]
                .into_iter()
                .all(|p| style_value(item, p).is_none_or(|v| zero(Some(v))))
            && self.box_parents.get(child).is_some_and(|p| p == panel)
            && self.in_flow(child)
            && self.display(child) == Some("block")
            && horizontal_axis(&self.elements, child)
            && self.style_keyword(child, P::BoxSizing) == Some("border-box")
            && matches!(
                style_value(container, P::Width),
                Some(V::Length {
                    unit: LengthUnit::Percent,
                    value: 100.0
                })
            )
            && keyword_is_auto(style_value(container, P::MinWidth))
            && matches!(
                style_value(container, P::MaxWidth),
                None | Some(V::Length {
                    unit: LengthUnit::Rem | LengthUnit::Px,
                    ..
                })
            )
            && style_value(container, P::AspectRatio).is_none()
            && container.style.iter().all(|s| s.when.is_none())
    }

    pub(super) fn later_flow_row(&self, parent: &str, later: &str, earlier: &str) -> bool {
        let (Some(a), Some(b)) = (self.flow_rows.get(earlier), self.flow_rows.get(later)) else {
            return false;
        };
        if b <= a {
            return false;
        }
        // An implicit auto column still consults intrinsic contributions.
        // A clipped, stretching item with an automatic minimum contributes
        // no content minimum and cannot force the column wider.
        if self.display(parent) == Some("grid")
            && style_value(self.elements[parent].element, P::GridTemplateColumns).is_none()
        {
            let item = self.elements[later].element;
            return self.overflow_values(later) == ("hidden", "hidden")
                && stretch(style_value(self.elements[parent].element, P::JustifyItems))
                && [P::Width, P::MinWidth, P::JustifySelf]
                    .into_iter()
                    .all(|p| keyword_is_auto(style_value(item, p)));
        }
        true
    }
}

impl Context<'_> {
    /// CSS Flexbox §4.5 and §9.2–9.4. A clipped column with a definite
    /// zero basis and no content minimum gets its width from the outer
    /// row. A stretched block whose only child is a fixed-height flex row
    /// contributes that height to the column, even if a control overflows
    /// the row. Its descendants still affect reads *inside* the block.
    pub(super) fn fixed_row_in_column(&self, column: &str, item: &str, unknown: &str) -> bool {
        if self.display(column) != Some("flex")
            || self.style_keyword(column, P::Direction) != Some("column")
            || self.overflow_values(column) != ("hidden", "hidden")
            || self.display(item) != Some("block")
            || self.may_scroll(item)
        {
            return false;
        }
        let panel = self.elements[column].element;
        let block = self.elements[item].element;
        let [sm::Node::Element(row)] = block.children.as_slice() else {
            return false;
        };
        let Some(outer) = self.box_parents.get(column) else {
            return false;
        };
        let nowrap = |key| matches!(self.style_keyword(key, P::Wrap), None | Some("nowrap"));
        let auto = |el, p| keyword_is_auto(style_value(el, p));
        self.display(outer) == Some("flex")
            && matches!(
                self.style_keyword(outer, P::Direction),
                None | Some("row" | "row-reverse")
            )
            && self.elements[column].parent.as_ref() == Some(outer)
            && self.box_parents.get(item).is_some_and(|id| id == column)
            && self.box_parents.get(&row.id).is_some_and(|id| id == item)
            && self.display(&row.id) == Some("flex")
            && unknown != row.id
            && self.ancestor_or_self(&row.id, unknown)
            && [column, item, &row.id]
                .into_iter()
                .all(|id| self.grid_flow_box(id))
            && [column, outer].into_iter().all(|id| {
                nowrap(id) && stretch(style_value(self.elements[id].element, P::AlignItems))
            })
            && [panel, block].into_iter().all(|el| {
                auto(el, P::AlignSelf)
                    && auto(el, P::Width)
                    && auto(el, P::MinWidth)
                    && style_value(el, P::MaxWidth).is_none()
            })
            && zero(style_value(panel, P::FlexBasis))
            && auto(block, P::Height)
            && auto(block, P::FlexBasis)
            && matches!(style_value(row, P::Height), Some(V::Length {
                unit: LengthUnit::Px | LengthUnit::Rem, value
            }) if *value > 0. && value.is_finite())
            && auto(row, P::MinHeight)
            && style_value(row, P::MaxHeight).is_none()
            && self.independent_flow_width(outer)
    }
}
