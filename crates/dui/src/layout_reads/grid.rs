//! A descendant of another grid item cannot change a track whose size
//! and placement are already determined without its intrinsic contribution.
use super::{Context, Proof, horizontal_axis, keyword_is_auto, sm, style_value};
use sm::{GridTrack, LengthUnit, StyleProperty as P, StyleValue as V};

fn zero(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length { value: 0.0, .. } | V::Number { value: 0.0 })
    )
}

fn fixed(track: &GridTrack) -> bool {
    matches!(track, GridTrack::Length(sm::Length {
        value, unit: LengthUnit::Px | LengthUnit::Rem,
    }) if value.is_finite() && *value >= 0.0)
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

impl Context<'_> {
    fn grid_flow_box(&self, id: &str) -> bool {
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
                    && [P::AspectRatio, P::ColumnCount, P::ColumnWidth]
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
