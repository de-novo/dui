//! Isolated endpoints, with tracks numbered in physical order as in dui-layout.
use super::*;

fn tracks(occupied: &[bool], gap: f64) -> Vec<GapCell> {
    occupied
        .iter()
        .enumerate()
        .map(|(i, &full)| {
            let start = i as f64 * (30.0 + gap);
            GapCell {
                start,
                end: start + 30.0,
                before: full,
                after: full,
                spanned: false,
            }
        })
        .collect()
}

fn sparse() -> Plan {
    Plan {
        breaks: Break::Intersection,
        visibility: Visibility::Between,
        insets: [
            Inset::Fraction(0.3),
            Inset::Fraction(0.6),
            Inset::Px(2.0),
            Inset::Px(4.0),
        ],
    }
}

#[test]
fn both_axes_and_ends_resolve_percentages_against_the_crossing_gap() {
    for axis in ["row", "column"] {
        for rtl in [false, true] {
            for (gap, amount) in [(10.0, 3.0), (20.0, 6.0), (30.0, 9.0)] {
                let cells = tracks(&[false, true, false], gap);
                let mut values = Values::new();
                values.insert(
                    "writingDirection".into(),
                    RValue::Keyword(if rtl { "rtl" } else { "ltr" }.into()),
                );
                values.insert(
                    format!("{axis}DividerVisibility"),
                    RValue::Keyword("between".into()),
                );
                for end in ["Start", "End"] {
                    let mut one = values.clone();
                    one.insert(
                        format!("{axis}DividerInsetCap{end}"),
                        RValue::Length(LengthValue::Fraction(0.3)),
                    );
                    let plan = Plan::of(&one, axis).expect("divider plan");
                    let start = (30.0 + gap) as f32;
                    let left = (end == "Start") != (rtl && axis == "row");
                    let expected = if left {
                        (start + amount, start + 30.0)
                    } else {
                        (start, start + 30.0 - amount)
                    };
                    assert_eq!(
                        segments(&cells, 90.0 + 2.0 * gap as f32, &plan, 4.0, |_| false),
                        [expected],
                        "{axis} {end} rtl={rtl} gap={gap}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_neighbour_on_either_side_of_the_crossing_gap_joins_only_that_end() {
    let cells = tracks(&[false, true, false], 20.0);
    let plan = sparse();
    for side in [1, 2] {
        let mut crossing = tracks(&[true, false, false], 10.0);
        crossing[side].before = true;
        let at = |other: &[GapCell], boundary| {
            segments(&cells, 130.0, &plan, 4.0, |i| {
                i == boundary && plan.touches(other, 1)
            })
        };
        // A single item cannot produce a rule with between visibility.
        assert_eq!(at(&crossing, 0), [(56.0, 68.0)]);
        crossing[side].after = true;
        assert_eq!(at(&crossing, 0), [(52.0, 68.0)]);
        assert_eq!(at(&crossing, 1), [(56.0, 76.0)]);
        crossing[side].spanned = true;
        assert_eq!(at(&crossing, 1), [(56.0, 68.0)]);
    }
}

#[test]
fn collinear_segments_join_but_a_span_or_empty_track_separates_them() {
    let plan = sparse();
    let mut cells = tracks(&[true, true, true], 20.0);
    let draw = |cells: &[GapCell]| segments(cells, 130.0, &plan, 4.0, |_| false);
    assert_eq!(draw(&cells), [(0.0, 26.0), (52.0, 76.0), (102.0, 130.0)]);
    cells[1].spanned = true;
    assert_eq!(draw(&cells), [(0.0, 18.0), (106.0, 130.0)]);
    assert_eq!(
        draw(&tracks(&[true, false, true], 20.0)),
        [(0.0, 18.0), (106.0, 130.0)]
    );
}

#[test]
fn absolute_caps_apply_at_edges_and_inside_but_overlap_join_needs_a_junction() {
    let cells = tracks(&[true, false, true], 20.0);
    let mut plan = sparse();
    plan.insets = [
        Inset::Px(6.0),
        Inset::Px(-3.0),
        Inset::Px(0.0),
        Inset::Px(0.0),
    ];
    assert_eq!(
        segments(&cells, 130.0, &plan, 4.0, |_| false),
        [(6.0, 33.0), (106.0, 133.0)]
    );
    plan.insets = [Inset::OverlapJoin; 4];
    assert_eq!(
        segments(&cells, 130.0, &plan, 4.0, |_| false),
        [(0.0, 30.0), (100.0, 130.0)]
    );
    assert_eq!(
        segments(&cells, 130.0, &plan, 4.0, |_| true),
        [(0.0, 42.0), (88.0, 130.0)]
    );
}

#[test]
fn segment_visibility_precedes_rule_style_and_width() {
    let cells = tracks(&[false, true, false], 20.0);
    let crossing = tracks(&[true, false], 30.0);
    for (property, value) in [
        ("rowDividerStyle", RValue::Keyword("hidden".into())),
        ("rowDividerStyle", RValue::Keyword("none".into())),
        ("rowDividerWidth", RValue::Length(LengthValue::Px(0.0))),
    ] {
        let mut values = Values::new();
        values.insert(property.into(), value);
        values.insert(
            "rowDividerVisibility".into(),
            RValue::Keyword("between".into()),
        );
        let other = Plan::of(&values, "row").expect("crossing plan");
        assert_eq!(
            segments(&cells, 130.0, &sparse(), 0.0, |i| i == 0
                && other.touches(&crossing, 0)),
            [(52.0, 68.0)]
        );
    }
}
