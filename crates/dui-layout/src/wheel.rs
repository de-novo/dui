//! `wheelCurvature` with `wheelOffAxis`, `wheelCompactness` and `wheelPerspective`: the rows
//! of a wheel picker drawn as if they were wrapped around a cylinder and seen from in front
//! of it (Flutter `ListWheelScrollView`); and `lensMagnification`: the row under the picker's
//! lens enlarged.
//!
//! The rule, as Flutter's API reference documents it and its own pictures measure
//! (`date-picker+date-cupertino` in rules/controls/measured/flutter.v1.json):
//! - the cylinder's diameter is `wheelCurvature` times the viewport's size along the scroll
//!   axis (`diameterRatio`); its front touches the screen at the viewport's center line;
//! - the viewport shows the part of the cylinder whose front has the viewport's size, so a
//!   row at the viewport's edge turns by `asin(1 / ratio)`, a quarter turn when the cylinder
//!   is smaller, and the rows between turn in proportion to their distance from the center;
//! - `wheelCompactness` (`squeeze`) divides that turn: twice as compact, twice as many rows;
//! - the cylinder is seen in perspective, from `1 / wheelPerspective` px (`perspective`) in
//!   front of the viewport's center, or from in front of the point that lies `wheelOffAxis`
//!   times its size across the scroll axis before the center (`offAxisFraction`);
//! - a row turned past a quarter turn faces away and is not drawn.
//!
//! `lensMagnification` enlarges the row whose center is at the center of the viewport by
//! that factor, around the point the wheel is seen from (Flutter `magnification`): a picker
//! at rest has its chosen row there. A lens across two rows, and the lens of a wheel with no
//! rows under it, are reported.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

use dui_core::source_model as sm;

use crate::BoxNode;
use crate::transform::{IDENTITY, Matrix4, around, multiply, perspective, scaling, tilt};

/// Flutter's default `perspective`: the inverse of the viewer's distance in pixels.
const PERSPECTIVE: f64 = 0.003;
/// How far a row's center may be from the lens center and still count as under it.
const CENTERED: f64 = 0.5;

pub(crate) const LENS_ACROSS_ROWS: &str = "lensMagnification: the lens lies across two rows, \
     and only a row centered under it is drawn enlarged";
pub(crate) const LENS_WITHOUT_ROWS: &str = "lensMagnification: no row is under the lens; \
     enlarging what is behind the box needs the pixels behind it, which are not drawn";

/// What a box asks of its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wheel {
    /// `wheelCurvature`, `None` for a flat list.
    pub(crate) ratio: Option<f64>,
    /// `wheelCompactness`: how much closer the rows are than on a wheel of 1.
    pub(crate) compactness: f64,
    /// `wheelOffAxis`: how far before the center the wheel is seen from, across the scroll
    /// axis, as a part of the viewport's size there.
    pub(crate) off_axis: f64,
    /// `wheelPerspective`: the inverse of the viewer's distance in pixels.
    pub(crate) perspective: f64,
    pub(crate) magnification: f64,
    /// Whether the rows run across, as they do when only the inline axis scrolls.
    pub(crate) across: bool,
    /// Whether the wheel scrolls, so it has only the rows of its viewport.
    pub(crate) bounded: bool,
}

impl Wheel {
    pub(crate) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        use sm::StyleProperty as P;
        let number = |property| match values.get(&property) {
            Some(sm::StyleValue::Number { value }) if value.is_finite() && *value > 0.0 => {
                Some(*value)
            }
            _ => None,
        };
        let ratio = number(P::WheelCurvature);
        let scrolls = |property| {
            matches!(
                values.get(&property),
                Some(sm::StyleValue::Keyword { value }) if value == "auto" || value == "scroll"
            )
        };
        // A lens over a box without rows enlarges what is behind it, which the painter draws.
        let magnification = number(P::LensMagnification)
            .filter(|_| ratio.is_some() || scrolls(P::OverflowX) || scrolls(P::OverflowY))
            .unwrap_or(1.0);
        if ratio.is_none() && magnification == 1.0 {
            return None;
        }
        let off_axis = match values.get(&P::WheelOffAxis) {
            Some(sm::StyleValue::Number { value }) if value.is_finite() => *value,
            _ => 0.0,
        };
        Some(Self {
            ratio,
            compactness: number(P::WheelCompactness).unwrap_or(1.0),
            off_axis,
            perspective: number(P::WheelPerspective).unwrap_or(PERSPECTIVE),
            magnification,
            across: scrolls(P::OverflowX) && !scrolls(P::OverflowY),
            bounded: scrolls(P::OverflowX) || scrolls(P::OverflowY),
        })
    }
}

/// The viewport of a wheel: its padding box less its scrollbar gutters, as the point it is
/// seen from and the size along the scroll axis.
fn viewport(
    node: &BoxNode,
    Wheel {
        across, off_axis, ..
    }: Wheel,
) -> ((f64, f64), f64) {
    let left = node.x + node.border.left + node.scrollbar.left;
    let top = node.y + node.border.top + node.scrollbar.top;
    let width = node.width
        - node.border.left
        - node.border.right
        - node.scrollbar.left
        - node.scrollbar.right;
    let height = node.height
        - node.border.top
        - node.border.bottom
        - node.scrollbar.top
        - node.scrollbar.bottom;
    if across {
        let center = (left + width / 2.0, top + height * (0.5 - off_axis));
        (center, width)
    } else {
        let center = (left + width * (0.5 - off_axis), top + height / 2.0);
        (center, height)
    }
}

/// How far a row turns whose center is `s` from the center of a viewport of `extent`.
fn turn(s: f64, extent: f64, ratio: f64, compactness: f64) -> f64 {
    let at_edge = if ratio < 1.0 {
        FRAC_PI_2
    } else {
        (1.0 / ratio).asin()
    };
    s / (extent / 2.0) * at_edge / compactness
}

/// The page matrix that puts a row whose center is `s` from the viewport center along the
/// scroll axis onto the cylinder, turned by `angle`.
fn projection(wheel: Wheel, center: (f64, f64), s: f64, angle: f64, radius: f64) -> Matrix4 {
    let (dx, dy) = if wheel.across { (s, 0.0) } else { (0.0, s) };
    // The row is moved to the viewport center, wrapped onto the cylinder there, and seen
    // from in front of the center.
    let flat = crate::transform::translation(-center.0 - dx, -center.1 - dy, 0.0);
    let onto = multiply(
        &crate::transform::translation(0.0, 0.0, -radius),
        &multiply(
            &tilt(angle, !wheel.across),
            &crate::transform::translation(0.0, 0.0, radius),
        ),
    );
    let seen = multiply(
        &crate::transform::translation(center.0, center.1, 0.0),
        &perspective(1.0 / wheel.perspective),
    );
    multiply(&seen, &multiply(&onto, &flat))
}

/// Project the rows of every wheel in the tree and enlarge the rows under their lenses.
pub(crate) fn apply(node: &mut BoxNode, wheels: &BTreeMap<String, Wheel>) {
    if wheels.is_empty() {
        return;
    }
    if let Some(wheel) = wheels.get(&node.id) {
        place_rows(node, *wheel);
    }
    for child in &mut node.children {
        apply(child, wheels);
    }
}

fn place_rows(node: &mut BoxNode, wheel: Wheel) {
    let (center, extent) = viewport(node, wheel);
    let scrolled = node.scroll_shift.unwrap_or_default();
    let mut lens = (wheel.magnification != 1.0).then_some(false);
    let mut problems = Vec::new();
    for row in &mut node.children {
        // The wheel stands still while its rows scroll past its center.
        let shift = row.scroll_shift.unwrap_or_default();
        let (left, top) = (row.x + shift.x - scrolled.x, row.y + shift.y - scrolled.y);
        let (row_x, row_y) = (left + row.width / 2.0, top + row.height / 2.0);
        let (s, start, length) = if wheel.across {
            (row_x - center.0, left - center.0, row.width)
        } else {
            (row_y - center.1, top - center.1, row.height)
        };
        let mut page = IDENTITY;
        if let Some(found) = lens.as_mut()
            && start <= 0.0
            && start + length > 0.0
        {
            if s.abs() <= CENTERED {
                let from = if wheel.across {
                    (row_x, center.1)
                } else {
                    (center.0, row_y)
                };
                page = around(&scaling(wheel.magnification), from.0, from.1, 0.0);
            } else {
                problems.push(LENS_ACROSS_ROWS.to_owned());
            }
            *found = true;
        }
        if let Some(ratio) = wheel.ratio {
            let angle = turn(s, extent, ratio, wheel.compactness);
            // A wheel that scrolls has only the rows that a flat list of its size would show.
            let shown = extent * wheel.compactness / 2.0;
            let outside = wheel.bounded && (start >= shown || start + length <= -shown);
            if outside || angle.abs() > FRAC_PI_2 {
                row.placement_hidden = true;
                continue;
            }
            let radius = ratio * extent / 2.0;
            page = multiply(&projection(wheel, center, s, angle, radius), &page);
        }
        if page != IDENTITY {
            let local = around(&page, -left, -top, 0.0);
            row.placed_transform = Some(Box::new(match &row.placed_transform {
                Some(placed) => multiply(&local, placed),
                None => local,
            }));
        }
    }
    if lens == Some(false) {
        problems.push(LENS_WITHOUT_ROWS.to_owned());
    }
    node.unresolved.extend(problems);
}
