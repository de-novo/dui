//! Gap decorations of grid containers (CSS Gaps 1), drawn on the gaps `dui-layout`
//! exports ([`dui_layout::GapSegment`]).
//!
//! A decoration is a line of the divider width centred on its gap's centreline, painted
//! just above the container's border and below its items. Row decorations are painted
//! over column ones unless `dividerOverlap` is `column-over-row`. Line styles are drawn as
//! for borders: dashed and dotted are fitted from end to end, and `double` narrower than
//! three device pixels is solid.
//!
//! Only what every Gaps 1 draft agrees on is drawn:
//!
//! - grid containers, and the column rules of multi-column containers (flex gaps need
//!   their line geometry from layout);
//! - `break: none`, one line along the whole gap (the drafts differ on where `normal` and
//!   `intersection` stop at spanning items);
//! - `visibility: all` (they differ on `normal`, `around` and `between` beside empty areas);
//! - in a multi-column container every column rule runs the height of its row of columns
//!   and layout exports only the gaps between columns that both have content
//!   (Multi-column 1 §4), so `break` and `visibility` change nothing there;
//! - zero insets (they rename the inset properties and change their percentage bases);
//! - `solid`, `dashed`, `dotted` and `double` in grid containers (no draft says which
//!   side's shading a three-dimensional decoration takes). A multi-column rule is shaded as
//!   a left border, with `inset` drawn as `ridge` and `outset` as `groove`, as Chrome 160
//!   draws `column-rule-style`.
//!
//! Anything else is reported with its reason and not drawn.

use super::{Values, color_value, keyword, line_pattern, line_style, with_opacity};
use crate::{RValue, hsla};
use dui_layout::{BoxNode, GapAxis, GapSegment};
use gpui::{Bounds, Corners, Window, point, px, size};

pub(super) const NOT_GRID: &str = "gap decorations are drawn only in grid containers and between the columns of multi-column containers; flex gaps and the row gaps of wrapped columns need their line geometry from layout";
pub(super) const BREAK: &str = "the CSS Gaps 1 drafts differ on where `normal` and `intersection` break a gap decoration at spanning items";
pub(super) const VISIBILITY: &str = "the CSS Gaps 1 drafts differ on which gap decoration segments `normal`, `around` and `between` hide";
pub(super) const INSET: &str =
    "the CSS Gaps 1 drafts rename the gap decoration insets and change their percentage bases";
pub(super) const SHADED: &str =
    "no CSS Gaps 1 draft says which side's shading a three-dimensional gap decoration takes";
pub(super) const VALUE: &str = "gap decoration value is not a pixel length or a color";

/// The CSS initial divider width, `medium`.
const MEDIUM: f32 = 3.0;

fn prefix(axis: GapAxis) -> &'static str {
    match axis {
        GapAxis::Column => "column",
        GapAxis::Row => "row",
    }
}

fn axis_of(property: &str) -> Option<GapAxis> {
    if property.starts_with("columnDivider") {
        Some(GapAxis::Column)
    } else if property.starts_with("rowDivider") {
        Some(GapAxis::Row)
    } else {
        None
    }
}

/// Whether a divider property is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    if property == "dividerOverlap" {
        return Some(
            [GapAxis::Column, GapAxis::Row]
                .into_iter()
                .try_for_each(|axis| drawable(values, axis).map(|_| ())),
        );
    }
    let axis = axis_of(property)?;
    Some(drawable(values, axis).map(|_| ()))
}

/// The style a divider is drawn in, `None` when it draws nothing, or why it is not drawn.
fn drawable(values: &Values, axis: GapAxis) -> Result<Option<&str>, &'static str> {
    let name = |part: &str| format!("{}Divider{part}", prefix(axis));
    let style = match keyword(values, &name("Style")) {
        None | Some("none" | "hidden") => return Ok(None),
        Some(style) => style,
    };
    let columns = axis == GapAxis::Column && multicol(values);
    if !columns && !matches!(keyword(values, "display"), Some("grid" | "inline-grid")) {
        return Err(NOT_GRID);
    }
    if columns {
        return color_and_width(values, axis).map(|()| Some(column_rule_style(style)));
    }
    if !matches!(style, "solid" | "dashed" | "dotted" | "double") {
        return Err(SHADED);
    }
    if keyword(values, &name("Break")) != Some("none") {
        return Err(BREAK);
    }
    if keyword(values, &name("Visibility")) != Some("all") {
        return Err(VISIBILITY);
    }
    let zero = |part: &str| match values.get(&name(part)) {
        None => true,
        Some(value @ RValue::Length(_)) => crate::px_length_value(value) == Some(0.0),
        Some(_) => false,
    };
    if ![
        "InsetCapStart",
        "InsetCapEnd",
        "InsetJunctionStart",
        "InsetJunctionEnd",
    ]
    .into_iter()
    .all(zero)
    {
        return Err(INSET);
    }
    color_and_width(values, axis).map(|()| Some(style))
}

/// Chrome 160 shades a multi-column rule as the left border of the column after it, and
/// draws `inset` and `outset` as the halves of `ridge` and `groove`.
fn column_rule_style(style: &str) -> &str {
    match style {
        "inset" => "ridge",
        "outset" => "groove",
        other => other,
    }
}

/// Whether the divider's width is a pixel length and its color a color.
fn color_and_width(values: &Values, axis: GapAxis) -> Result<(), &'static str> {
    let name = |part: &str| format!("{}Divider{part}", prefix(axis));
    let width_ok = match values.get(&name("Width")) {
        None => true,
        Some(value) => crate::px_length_value(value).is_some(),
    };
    let color_ok = match values.get(&name("Color")) {
        None | Some(RValue::Color(_)) => true,
        Some(RValue::Keyword(keyword)) => keyword.eq_ignore_ascii_case("currentcolor"),
        Some(_) => false,
    };
    if !(width_ok && color_ok) {
        return Err(VALUE);
    }
    Ok(())
}

/// Whether the box is a multi-column container: a column count or width that is not `auto`.
fn multicol(values: &Values) -> bool {
    let set = |name: &str| match values.get(name) {
        None => false,
        Some(RValue::Keyword(keyword)) => keyword != "auto",
        Some(_) => true,
    };
    set("columnCount") || set("columnWidth")
}

/// One divider line: its rectangle across the gap and along it, in painted pixels.
#[derive(Debug, PartialEq)]
struct Rule {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// The line of width `width` centred on a gap.
fn rule(gap: &GapSegment, width: f32) -> Rule {
    let (x, y, w, h) = (
        gap.x as f32,
        gap.y as f32,
        gap.width as f32,
        gap.height as f32,
    );
    match gap.axis {
        GapAxis::Column => Rule {
            x: x + (w - width) / 2.0,
            y,
            width,
            height: h,
        },
        GapAxis::Row => Rule {
            x,
            y: y + (h - width) / 2.0,
            width: w,
            height: width,
        },
    }
}

/// Paints the gap decorations of a grid container. `values` are at the painted scale and
/// `scale` is the card zoom; the node's gaps are already projected.
pub(super) fn paint(
    node: &BoxNode,
    values: &Values,
    (opacity, scale): (f32, f32),
    window: &mut Window,
) {
    if node.gaps.is_empty() {
        return;
    }
    let order = if keyword(values, "dividerOverlap") == Some("column-over-row") {
        [GapAxis::Row, GapAxis::Column]
    } else {
        [GapAxis::Column, GapAxis::Row]
    };
    let device = window.scale_factor();
    for axis in order {
        let Ok(Some(style)) = drawable(values, axis) else {
            continue;
        };
        let prefix = prefix(axis);
        let width = values
            .get(&format!("{prefix}DividerWidth"))
            .and_then(crate::px_length_value)
            .unwrap_or(MEDIUM * scale);
        if width <= 0.0 {
            continue;
        }
        let color = color_value(values, &format!("{prefix}DividerColor"))
            .or_else(|| color_value(values, "color"))
            .unwrap_or(0x000000ff);
        for gap in node.gaps.iter().filter(|gap| gap.axis == axis) {
            let line = rule(gap, width);
            for (x, y, w, h, color) in pieces(&line, axis, (style, color), width * device) {
                let ink = with_opacity(hsla(color), opacity);
                let bounds = Bounds {
                    origin: point(px(x), px(y)),
                    size: size(px(w), px(h)),
                };
                let round = style == "dotted" && line_pattern::round_dots(width * device);
                let radius = if round { width / 2.0 } else { 0.0 };
                crate::transform::fill_rect(window, bounds, Corners::all(px(radius)), ink);
            }
        }
    }
}

/// The rectangles of one divider line in `style` and their colors; round dots are squares
/// to round fully. A three-dimensional line is shaded as the left or top border it is drawn
/// as.
fn pieces(
    line: &Rule,
    axis: GapAxis,
    (style, color): (&str, u32),
    device_width: f32,
) -> Vec<(f32, f32, f32, f32, u32)> {
    let (width, length) = match axis {
        GapAxis::Column => (line.width, line.height),
        GapAxis::Row => (line.height, line.width),
    };
    // Across the line from `from` to `to` (fractions of its width), along it from `start`.
    let place = |from: f32, to: f32, start: f32, end: f32, ink: u32| match axis {
        GapAxis::Column => (
            line.x + from * width,
            line.y + start,
            (to - from) * width,
            end - start,
            ink,
        ),
        GapAxis::Row => (
            line.x + start,
            line.y + from * width,
            end - start,
            (to - from) * width,
            ink,
        ),
    };
    let side = match axis {
        GapAxis::Column => 3,
        GapAxis::Row => 0,
    };
    match style {
        "dashed" => line_pattern::dashes(length, width, device_width)
            .into_iter()
            .map(|(start, end)| place(0.0, 1.0, start, end, color))
            .collect(),
        "dotted" => line_pattern::dot_spans(length, width, device_width)
            .into_iter()
            .map(|(start, end)| place(0.0, 1.0, start, end, color))
            .collect(),
        _ => line_style::bands(style, color, side, device_width)
            .into_iter()
            .map(|(from, to, ink)| place(from, to, 0.0, length, ink))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(extra: &[(&str, RValue)]) -> Values {
        let mut values = Values::new();
        values.insert("display".into(), RValue::Keyword("grid".into()));
        values.insert("columnDividerStyle".into(), RValue::Keyword("solid".into()));
        values.insert("columnDividerBreak".into(), RValue::Keyword("none".into()));
        values.insert(
            "columnDividerVisibility".into(),
            RValue::Keyword("all".into()),
        );
        for (name, value) in extra {
            values.insert((*name).into(), value.clone());
        }
        values
    }

    #[test]
    fn a_rule_is_centred_in_its_gap() {
        let gap = GapSegment {
            axis: GapAxis::Column,
            x: 40.0,
            y: 10.0,
            width: 10.0,
            height: 50.0,
        };
        assert_eq!(
            rule(&gap, 4.0),
            Rule {
                x: 43.0,
                y: 10.0,
                width: 4.0,
                height: 50.0
            }
        );
        let row = GapSegment {
            axis: GapAxis::Row,
            height: 10.0,
            ..gap
        };
        assert_eq!(rule(&row, 4.0).y, 13.0);
        // A rule wider than its gap overlaps the tracks; it takes no space.
        assert_eq!(rule(&gap, 20.0).x, 35.0);
    }

    #[test]
    fn only_the_settled_subset_is_drawn() {
        assert_eq!(support(&grid(&[]), "columnDividerStyle"), Some(Ok(())));
        assert_eq!(support(&grid(&[]), "gap"), None);
        let flex = grid(&[("display", RValue::Keyword("flex".into()))]);
        assert_eq!(support(&flex, "columnDividerColor"), Some(Err(NOT_GRID)));
        let normal = grid(&[("columnDividerBreak", RValue::Keyword("normal".into()))]);
        assert_eq!(support(&normal, "columnDividerStyle"), Some(Err(BREAK)));
        let mut unset = grid(&[]);
        unset.remove("columnDividerVisibility");
        assert_eq!(support(&unset, "columnDividerStyle"), Some(Err(VISIBILITY)));
        let groove = grid(&[("columnDividerStyle", RValue::Keyword("groove".into()))]);
        assert_eq!(support(&groove, "columnDividerStyle"), Some(Err(SHADED)));
        let inset = grid(&[(
            "columnDividerInsetCapStart",
            RValue::Length(crate::LengthValue::Px(4.0)),
        )]);
        assert_eq!(
            support(&inset, "columnDividerInsetCapStart"),
            Some(Err(INSET))
        );
        // A divider with no style draws nothing, exactly.
        let off = grid(&[("columnDividerStyle", RValue::Keyword("none".into()))]);
        assert_eq!(support(&off, "columnDividerWidth"), Some(Ok(())));
        assert_eq!(support(&flex, "dividerOverlap"), Some(Err(NOT_GRID)));
    }

    #[test]
    fn multi_column_rules_are_drawn_whatever_break_and_visibility_say() {
        let mut values = Values::new();
        values.insert("columnCount".into(), RValue::Number(2.0));
        values.insert("columnDividerStyle".into(), RValue::Keyword("solid".into()));
        values.insert(
            "columnDividerBreak".into(),
            RValue::Keyword("normal".into()),
        );
        assert_eq!(support(&values, "columnDividerStyle"), Some(Ok(())));
        assert_eq!(support(&values, "columnDividerBreak"), Some(Ok(())));
        // Rows of wrapped columns have no row rule geometry.
        values.insert("rowDividerStyle".into(), RValue::Keyword("solid".into()));
        assert_eq!(support(&values, "rowDividerStyle"), Some(Err(NOT_GRID)));
        // `columnCount: auto` alone is no multi-column container.
        let mut auto = Values::new();
        auto.insert("columnCount".into(), RValue::Keyword("auto".into()));
        auto.insert("columnDividerStyle".into(), RValue::Keyword("solid".into()));
        assert_eq!(support(&auto, "columnDividerStyle"), Some(Err(NOT_GRID)));
    }

    #[test]
    fn the_proof_cell_reports_no_divider_issue() {
        let model: serde_json::Value = serde_json::from_str(include_str!(
            "../../fixtures/cells/style.columnDividerStyle__solid.json"
        ))
        .expect("fixture");
        let report = crate::analyze_model(&model, &crate::RenderEnv::default());
        let issues: Vec<_> = report
            .unresolved
            .iter()
            .chain(&report.unrenderable)
            .filter(|issue| issue.property.contains("Divider"))
            .collect();
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn line_styles_follow_the_border_rules() {
        let line = Rule {
            x: 0.0,
            y: 0.0,
            width: 12.0,
            height: 200.0,
        };
        let solid = pieces(&line, GapAxis::Column, ("solid", 0x000000ff), 12.0);
        assert_eq!(solid, vec![(0.0, 0.0, 12.0, 200.0, 0x000000ff)]);
        let double = pieces(&line, GapAxis::Column, ("double", 0x000000ff), 12.0);
        assert_eq!(double.len(), 2);
        assert_eq!(double[0], (0.0, 0.0, 4.0, 200.0, 0x000000ff));
        assert_eq!(
            pieces(&line, GapAxis::Column, ("double", 0x000000ff), 2.0).len(),
            1
        );
        let dashes = pieces(&line, GapAxis::Column, ("dashed", 0x000000ff), 12.0);
        assert_eq!(dashes.first(), Some(&(0.0, 0.0, 12.0, 24.0, 0x000000ff)));
        assert_eq!(dashes.last().map(|d| d.1 + d.3), Some(200.0));
        let dots = pieces(&line, GapAxis::Column, ("dotted", 0x000000ff), 12.0);
        assert_eq!(dots.first(), Some(&(0.0, 0.0, 12.0, 12.0, 0x000000ff)));
        assert_eq!(dots.last().map(|d| d.1 + d.3), Some(200.0));
        // Regression: a thin divider had dashes of two widths. Chrome draws 6 and 4.4.
        let thin = Rule {
            width: 2.0,
            height: 100.0,
            ..line
        };
        let dashes = pieces(&thin, GapAxis::Column, ("dashed", 0x000000ff), 2.0);
        assert_eq!((dashes.len(), dashes[0].3), (10, 6.0));
    }

    #[test]
    fn a_multi_column_rule_is_shaded_as_a_left_border() {
        // Chrome 160, an 8px #8080ff `column-rule`: groove and outset are dark (#5656ab) on
        // the left half and #8080ff on the right; ridge and inset the other way round.
        let mut values = Values::new();
        values.insert("columnCount".into(), RValue::Number(2.0));
        let line = Rule {
            x: 0.0,
            y: 0.0,
            width: 8.0,
            height: 60.0,
        };
        let halves = |style: &str| {
            values_with(&values, style).map(|style| {
                pieces(&line, GapAxis::Column, (style, 0x8080ffff), 8.0)
                    .iter()
                    .map(|piece| (piece.0, piece.4))
                    .collect::<Vec<_>>()
            })
        };
        let dark = line_style::shades(0x8080ffff).0;
        assert_eq!(dark, 0x5656abff);
        let groove = Some(vec![(0.0, dark), (4.0, 0x8080ffff)]);
        let ridge = Some(vec![(0.0, 0x8080ffff), (4.0, dark)]);
        assert_eq!(halves("groove"), groove);
        assert_eq!(halves("outset"), groove);
        assert_eq!(halves("ridge"), ridge);
        assert_eq!(halves("inset"), ridge);
    }

    fn values_with(values: &Values, style: &str) -> Option<&'static str> {
        let mut values = values.clone();
        values.insert("columnDividerStyle".into(), RValue::Keyword(style.into()));
        drawable(&values, GapAxis::Column)
            .ok()
            .flatten()
            .map(|style| match style {
                "groove" => "groove",
                "ridge" => "ridge",
                _ => "other",
            })
    }
}
