//! `wheelCurvature` and `lensMagnification`: the rows of a wheel picker drawn as if they
//! were wrapped around a cylinder and seen from in front of it (Flutter
//! `ListWheelScrollView`), and the row under the picker's lens enlarged.
//!
//! The rule, as Flutter's API reference documents it:
//! - the cylinder's diameter is `wheelCurvature` times the viewport's size along the scroll
//!   axis (`diameterRatio`); its front touches the screen at the viewport's center line;
//! - the rows keep their laid-out size along the cylinder's surface, so a row whose center
//!   is `s` from the viewport's center along the scroll axis turns by `s / radius`;
//! - the cylinder is seen in perspective from the viewport's center, with Flutter's default
//!   `perspective` of 0.003 (the inverse of the viewer's distance in pixels);
//! - a row turned a quarter turn or more faces away and is not drawn.
//!
//! `lensMagnification` enlarges the row whose center is at the center of the viewport by
//! that factor, around its center (Flutter `magnification`): a picker at rest has its chosen
//! row there. A lens across two rows, and a lens with no rows under it (which would enlarge
//! what is behind it), are reported.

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
    pub(crate) magnification: f64,
    /// Whether the rows run across, as they do when only the inline axis scrolls.
    pub(crate) across: bool,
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
        let magnification = number(P::LensMagnification).unwrap_or(1.0);
        if ratio.is_none() && magnification == 1.0 {
            return None;
        }
        let scrolls = |property| {
            matches!(
                values.get(&property),
                Some(sm::StyleValue::Keyword { value }) if value == "auto" || value == "scroll"
            )
        };
        Some(Self {
            ratio,
            magnification,
            across: scrolls(P::OverflowX) && !scrolls(P::OverflowY),
        })
    }
}

/// The viewport of a wheel: its padding box less its scrollbar gutters, as the center on
/// each axis and the size along the scroll axis.
fn viewport(node: &BoxNode, across: bool) -> ((f64, f64), f64) {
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
    let center = (left + width / 2.0, top + height / 2.0);
    (center, if across { width } else { height })
}

/// The page matrix that puts a row whose center is `s` from the viewport center along the
/// scroll axis onto the cylinder, or `None` when it faces away.
fn projection(center: (f64, f64), s: f64, radius: f64, across: bool) -> Option<Matrix4> {
    let angle = s / radius;
    if angle.abs() >= FRAC_PI_2 {
        return None;
    }
    let (dx, dy) = if across { (s, 0.0) } else { (0.0, s) };
    // The row is moved to the viewport center, wrapped onto the cylinder there, and seen
    // from in front of the center.
    let flat = crate::transform::translation(-center.0 - dx, -center.1 - dy, 0.0);
    let onto = multiply(
        &crate::transform::translation(0.0, 0.0, -radius),
        &multiply(
            &tilt(angle, !across),
            &crate::transform::translation(0.0, 0.0, radius),
        ),
    );
    let seen = multiply(
        &crate::transform::translation(center.0, center.1, 0.0),
        &perspective(1.0 / PERSPECTIVE),
    );
    Some(multiply(&seen, &multiply(&onto, &flat)))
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
    let (center, extent) = viewport(node, wheel.across);
    let mut lens = (wheel.magnification != 1.0).then_some(false);
    let mut problems = Vec::new();
    for row in &mut node.children {
        let (row_x, row_y) = (row.x + row.width / 2.0, row.y + row.height / 2.0);
        let (s, start, length) = if wheel.across {
            (row_x - center.0, row.x - center.0, row.width)
        } else {
            (row_y - center.1, row.y - center.1, row.height)
        };
        let mut page = IDENTITY;
        if let Some(found) = lens.as_mut()
            && start <= 0.0
            && start + length > 0.0
        {
            if s.abs() <= CENTERED {
                page = around(&scaling(wheel.magnification), row_x, row_y, 0.0);
            } else {
                problems.push(LENS_ACROSS_ROWS.to_owned());
            }
            *found = true;
        }
        if let Some(ratio) = wheel.ratio {
            match projection(center, s, ratio * extent / 2.0, wheel.across) {
                Some(projected) => page = multiply(&projected, &page),
                None => {
                    row.placement_hidden = true;
                    continue;
                }
            }
        }
        if page != IDENTITY {
            let local = around(&page, -row.x, -row.y, 0.0);
            row.placed_transform = Some(match row.placed_transform {
                Some(placed) => multiply(&local, &placed),
                None => local,
            });
        }
    }
    if lens == Some(false) {
        problems.push(LENS_WITHOUT_ROWS.to_owned());
    }
    node.unresolved.extend(problems);
}
