//! Where a grid gap decoration is drawn along its gap (CSS Gaps 1 §3), from the cells
//! `dui-layout` exports ([`dui_layout::GapCell`]), as Chrome 161 draws it:
//!
//! - visibility: `all` and `normal` keep every cell, `around` the cells with an item on
//!   either side of the gap and `between` those with items on both sides. An item that
//!   spans the gap counts on both sides.
//! - break: `none` joins consecutive kept cells into one segment through the crossing gaps,
//!   spanned cells included, so the items drawn later cover it; `normal` joins them too but
//!   ends a segment before a spanned cell; `intersection` draws every kept cell that is not
//!   spanned as its own segment.
//! - insets: the container edges and isolated interior ends are caps. Other interior
//!   ends are junctions. Only position determines the percentage basis, so even an
//!   isolated cap inside the grid uses the crossing gap. Positive insets shorten a
//!   segment. `overlap-join` reaches the far edge of the crossing rule at junctions.

use super::style_values::{Values, keyword};
use crate::{LengthValue, RValue};
use dui_layout::{GapAxis, GapCell};

pub(super) const VALUE: &str =
    "gap decoration break, visibility or inset value is not a CSS Gaps 1 value";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Break {
    None,
    Normal,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Visibility {
    All,
    Around,
    Between,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Inset {
    Px(f32),
    Fraction(f32),
    OverlapJoin,
}

/// The break, visibility and insets of one axis's decorations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    breaks: Break,
    visibility: Visibility,
    /// Cap start, cap end, junction start, junction end.
    insets: [Inset; 4],
}

impl Plan {
    /// One line along the whole gap.
    pub(super) const WHOLE: Self = Self {
        breaks: Break::None,
        visibility: Visibility::All,
        insets: [Inset::Px(0.0); 4],
    };

    /// The plan of the `prefix` (`column` or `row`) decorations, or why it is not drawn.
    pub(super) fn of(values: &Values, prefix: &str) -> Result<Self, &'static str> {
        let name = |part: &str| format!("{prefix}Divider{part}");
        let breaks = match keyword(values, &name("Break")) {
            None | Some("normal") => Break::Normal,
            Some("none") => Break::None,
            Some("intersection") => Break::Intersection,
            Some(_) => return Err(VALUE),
        };
        let visibility = match keyword(values, &name("Visibility")) {
            None | Some("all" | "normal") => Visibility::All,
            Some("around") => Visibility::Around,
            Some("between") => Visibility::Between,
            Some(_) => return Err(VALUE),
        };
        let inset = |part: &str| match values.get(&name(part)) {
            None => Ok(Inset::Px(0.0)),
            Some(RValue::Keyword(keyword)) if keyword == "overlap-join" => Ok(Inset::OverlapJoin),
            Some(value) => match crate::as_length(value) {
                Some(LengthValue::Px(px)) => Ok(Inset::Px(px)),
                Some(LengthValue::Fraction(fraction)) => Ok(Inset::Fraction(fraction)),
                None => Err(VALUE),
            },
        };
        let mut insets = [
            inset("InsetCapStart")?,
            inset("InsetCapEnd")?,
            inset("InsetJunctionStart")?,
            inset("InsetJunctionEnd")?,
        ];
        // Layout exports tracks in physical order, including for right-to-left grids.
        if prefix == "row" && keyword(values, "writingDirection") == Some("rtl") {
            insets.swap(0, 1);
            insets.swap(2, 3);
        }
        Ok(Self {
            breaks,
            visibility,
            insets,
        })
    }

    // CSS Gaps §3.3 classifies an end before insetting. Chrome uses segment
    // visibility even if the rule style is hidden or its width is zero.
    pub(super) fn touches(&self, cells: &[GapCell], gap: usize) -> bool {
        cells
            .get(gap..gap + 2)
            .is_some_and(|pair| pair.iter().any(|cell| !cell.spanned && self.kept(cell)))
    }

    fn kept(&self, cell: &GapCell) -> bool {
        let (before, after) = (cell.before || cell.spanned, cell.after || cell.spanned);
        match self.visibility {
            Visibility::All => true,
            Visibility::Around => before || after,
            Visibility::Between => before && after,
        }
    }
}

/// The runs of cells a decoration is drawn over, as first and last cell indices.
fn runs(cells: &[GapCell], plan: &Plan) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        if !plan.kept(cell) || (plan.breaks != Break::None && cell.spanned) {
            continue;
        }
        match out.last_mut() {
            Some(run) if run.1 + 1 == index && plan.breaks != Break::Intersection => run.1 = index,
            Some(_) | None => out.push((index, index)),
        }
    }
    out
}

/// An edge has no percentage basis. Inside the grid, an endpoint touches up to
/// three neighbours: the continuation and the two sides of the crossing gap.
fn inset(value: Inset, gap: f32, junction: bool, width: f32) -> f32 {
    match value {
        Inset::Px(px) => px,
        Inset::Fraction(fraction) => fraction * gap,
        Inset::OverlapJoin if junction => -(gap + width) / 2.0,
        Inset::OverlapJoin => 0.0,
    }
}

/// The drawn stretches of a gap of `length`, from its start, with the crossing divider
/// `crossing_width` wide. A gap without cells, between the columns of a multi-column
/// container, is drawn whole.
pub(super) fn segments(
    cells: &[GapCell],
    length: f32,
    plan: &Plan,
    crossing_width: f32,
    crosses: impl Fn(usize) -> bool,
) -> Vec<(f32, f32)> {
    if cells.is_empty() {
        return vec![(0.0, length)];
    }
    let [cap_start, cap_end, junction_start, junction_end] = plan.insets;
    let endpoint = |boundary: usize, adjacent: usize, cap: Inset, junction: Inset| {
        if boundary == 0 || boundary == cells.len() {
            return inset(cap, 0.0, false, crossing_width);
        }
        let gap = (cells[boundary].start - cells[boundary - 1].end) as f32;
        let neighbour = &cells[adjacent];
        let joined = (!neighbour.spanned && plan.kept(neighbour)) || crosses(boundary - 1);
        inset(
            if joined { junction } else { cap },
            gap,
            joined,
            crossing_width,
        )
    };
    runs(cells, plan)
        .into_iter()
        .filter_map(|(first, end)| {
            let start_inset = endpoint(first, first.saturating_sub(1), cap_start, junction_start);
            let end_inset = endpoint(end + 1, end + 1, cap_end, junction_end);
            let start = cells[first].start as f32 + start_inset;
            let stop = cells[end].end as f32 - end_inset;
            (stop > start).then_some((start, stop))
        })
        .collect()
}

/// The axis whose decorations cross those of `axis`.
pub(super) fn crossing(axis: GapAxis) -> GapAxis {
    match axis {
        GapAxis::Column => GapAxis::Row,
        GapAxis::Row => GapAxis::Column,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome 160 scene: three 60px columns with 16px gaps; four 26px rows with 10px gaps;
    /// items A | B B, C | D | E, F F | -, and an empty last row.
    fn column_gap(second: bool) -> Vec<GapCell> {
        let flags: [(bool, bool, bool); 4] = if second {
            [
                (true, true, true),
                (true, true, false),
                (true, false, false),
                (false, false, false),
            ]
        } else {
            [
                (true, true, false),
                (true, true, false),
                (true, true, true),
                (false, false, false),
            ]
        };
        flags
            .iter()
            .enumerate()
            .map(|(index, &(before, after, spanned))| GapCell {
                start: index as f64 * 36.0,
                end: index as f64 * 36.0 + 26.0,
                before,
                after,
                spanned,
            })
            .collect()
    }

    fn plan(pairs: &[(&str, RValue)]) -> Plan {
        let mut values = Values::new();
        for (name, value) in pairs {
            values.insert(format!("columnDivider{name}"), value.clone());
        }
        Plan::of(&values, "column").expect("plan")
    }

    fn word(value: &str) -> RValue {
        RValue::Keyword(value.into())
    }

    fn length(px: f32) -> RValue {
        RValue::Length(LengthValue::Px(px))
    }

    #[test]
    fn breaks_follow_chrome() {
        let (first, second) = (column_gap(false), column_gap(true));
        let at = |pairs: &[(&str, RValue)], cells: &[GapCell]| {
            segments(cells, 134.0, &plan(pairs), 4.0, |_| true)
        };
        // Chrome draws 0-62 and 108-134 beside the first gap, 36-134 beside the second.
        assert_eq!(at(&[], &first), [(0.0, 62.0), (108.0, 134.0)]);
        assert_eq!(at(&[], &second), [(36.0, 134.0)]);
        // `none` runs the whole gap; the spanning items cover it.
        assert_eq!(at(&[("Break", word("none"))], &first), [(0.0, 134.0)]);
        let cut = [("Break", word("intersection"))];
        assert_eq!(
            at(&cut, &first),
            [(0.0, 26.0), (36.0, 62.0), (108.0, 134.0)]
        );
    }

    #[test]
    fn visibility_follows_chrome() {
        let (first, second) = (column_gap(false), column_gap(true));
        let at = |pairs: &[(&str, RValue)], cells: &[GapCell]| {
            segments(cells, 134.0, &plan(pairs), 4.0, |_| true)
        };
        let around = [("Visibility", word("around"))];
        assert_eq!(at(&around, &first), [(0.0, 62.0)]);
        assert_eq!(at(&around, &second), [(36.0, 98.0)]);
        let between = [("Visibility", word("between"))];
        assert_eq!(at(&between, &second), [(36.0, 62.0)]);
        // With `none` a spanned cell is kept: Chrome draws to the end of the third row.
        let none = [("Break", word("none")), ("Visibility", word("between"))];
        assert_eq!(at(&none, &first), [(0.0, 98.0)]);
        assert_eq!(at(&none, &second), [(0.0, 62.0)]);
        let normal = [("Visibility", word("normal"))];
        assert_eq!(at(&normal, &first), at(&[], &first));
    }

    #[test]
    fn insets_follow_chrome() {
        let first = column_gap(false);
        let cut = ("Break", word("intersection"));
        let at = |pairs: &[(&str, RValue)]| segments(&first, 134.0, &plan(pairs), 4.0, |_| true);
        // Caps: lengths move the outer ends; a percentage has no crossing gap there.
        let caps = [
            ("InsetCapStart", length(6.0)),
            ("InsetCapEnd", length(-6.0)),
        ];
        assert_eq!(at(&caps), [(6.0, 62.0), (108.0, 140.0)]);
        let percent = RValue::Length(LengthValue::Fraction(0.5));
        assert_eq!(at(&[("InsetCapStart", percent.clone())]), at(&[]));
        // Junctions: a percentage of the 10px crossing gap; overlap-join to the far edge of
        // the 4px crossing rule.
        assert_eq!(
            at(&[cut.clone(), ("InsetJunctionStart", percent)]),
            [(0.0, 26.0), (41.0, 62.0), (113.0, 134.0)]
        );
        assert_eq!(
            at(&[cut, ("InsetJunctionEnd", word("overlap-join"))]),
            [(0.0, 33.0), (36.0, 69.0), (108.0, 134.0)]
        );
        // A segment that ends before a spanning item ends at a junction.
        assert_eq!(
            at(&[
                ("InsetJunctionEnd", length(3.0)),
                ("InsetJunctionStart", length(6.0))
            ]),
            [(0.0, 59.0), (114.0, 134.0)]
        );
    }

    #[test]
    fn a_gap_without_cells_is_drawn_whole_and_unknown_values_are_refused() {
        assert_eq!(
            segments(&[], 50.0, &plan(&[]), 4.0, |_| false),
            [(0.0, 50.0)]
        );
        let mut values = Values::new();
        values.insert("rowDividerBreak".into(), word("spanning-item"));
        assert_eq!(Plan::of(&values, "row"), Err(VALUE));
        assert_eq!(crossing(GapAxis::Row), GapAxis::Column);
    }
}

#[cfg(test)]
mod caps;
