//! `edgeCutout`: a round notch cut into one edge of a box, the cradle a bottom app bar
//! leaves around a docked floating action button.
//!
//! The cut is a circle of the cutout radius plus its margin, centred on the edge at
//! `edgeCutoutCenter` and moved `edgeCutoutOffset` out of the box. Where the circle meets
//! the edge, a fillet of `edgeCutoutFilletRadius` rounds each side of the notch: a circle
//! tangent to the edge inside the box and to the cut circle from outside. This is plane
//! geometry, not a copy of any toolkit's code: Material Components' `BottomAppBar` documents
//! the cradle by `fabCradleMargin`, `fabCradleRoundedCornerRadius` and
//! `fabCradleVerticalOffset`, and Flutter's `BottomAppBar` by `notchMargin` around the
//! button's shape; neither publishes the curve's equation, so a converted native input is
//! approximate.
//!
//! The notch stays on the straight part of the edge, between its corner radii. A fillet that
//! does not fit there shrinks until it does. A notch that does not fit even without fillets,
//! or that reaches the opposite side of the box, is not cut, and the box says why. A cut
//! radius of zero, the edge `none`, or a circle moved out until it no longer meets the box,
//! cut nothing. dui-layout decides the notch; the painter only draws it.

use std::collections::BTreeMap;

use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};

use crate::BoxNode;
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};

/// A notch that is wider than the straight part of its edge.
pub(crate) const WIDER_THAN_EDGE: &str =
    "edgeCutout: the cutout is wider than the straight part of its edge, so it is not cut";
/// A notch at least as deep as the box.
pub(crate) const THROUGH_BOX: &str =
    "edgeCutout: the cutout reaches the opposite side of the box, so it is not cut";
/// A circle that lies inside the box without meeting its edge.
pub(crate) const INSIDE_BOX: &str =
    "edgeCutout: the cutout circle lies inside the box and does not meet its edge";
/// A length or corner radius the layout could not resolve.
pub(crate) const UNRESOLVED: &str = "edgeCutout: a cutout length or corner radius is unresolved";

/// The edge a notch is cut into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutoutEdge {
    Top,
    Right,
    Bottom,
    Left,
}

/// A notch in one edge of a box, in CSS pixels relative to its border box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeCutout {
    pub edge: CutoutEdge,
    /// Where the circle's centre lies along the edge: from the left end of a top or bottom
    /// edge, from the top end of a left or right edge.
    pub center: f64,
    /// The radius of the cut circle: the cutout radius plus its margin.
    pub radius: f64,
    /// The radius of the fillets at each side of the notch, after fitting.
    pub fillet: f64,
    /// How far the circle's centre lies outside the edge; negative is into the box.
    pub offset: f64,
}

impl EdgeCutout {
    /// Half the notch's width where it leaves the edge, fillets included.
    pub fn half_width(&self) -> f64 {
        half_width(self.radius, self.offset, self.fillet)
    }

    /// The notch's outline from the edge at `center - half_width` to the edge at
    /// `center + half_width`, as `(along, depth)` pairs: `along` the edge as `center`
    /// measures it, `depth` into the box from the edge. `steps` points per quarter turn.
    pub fn notch(&self, steps: usize) -> Vec<(f64, f64)> {
        let (c, r, f, o) = (self.center, self.radius, self.fillet, self.offset);
        let d = self.half_width();
        let steps = steps.max(1);
        let mut left = vec![(c - d, 0.0)];
        // The left fillet turns from the edge toward the circle's centre.
        if f > 0.0 {
            let end = (-(o + f)).atan2(d);
            let start = -std::f64::consts::FRAC_PI_2;
            let count = arc_steps(end - start, steps);
            for step in 1..=count {
                let angle = start + (end - start) * step as f64 / count as f64;
                left.push((c - d + f * angle.cos(), f + f * angle.sin()));
            }
        }
        // The circle runs from the fillet to its deepest point.
        let mut from = (f + o).atan2(-d);
        if from < std::f64::consts::FRAC_PI_2 {
            from += std::f64::consts::TAU;
        }
        let to = std::f64::consts::FRAC_PI_2;
        let count = arc_steps(from - to, steps);
        for step in 1..=count {
            let angle = from + (to - from) * step as f64 / count as f64;
            left.push((c + r * angle.cos(), -o + r * angle.sin()));
        }
        let right: Vec<_> = left
            .iter()
            .rev()
            .skip(1)
            .map(|&(along, depth)| (2.0 * c - along, depth))
            .collect();
        left.extend(right);
        left
    }

    /// The notch's outline in border box coordinates, ordered as [`EdgeCutout::notch`].
    pub fn points(&self, width: f64, height: f64, steps: usize) -> Vec<(f64, f64)> {
        self.notch(steps)
            .into_iter()
            .map(|(along, depth)| match self.edge {
                CutoutEdge::Top => (along, depth),
                CutoutEdge::Bottom => (along, height - depth),
                CutoutEdge::Left => (depth, along),
                CutoutEdge::Right => (width - depth, along),
            })
            .collect()
    }
}

fn half_width(radius: f64, offset: f64, fillet: f64) -> f64 {
    ((radius - offset) * (radius + offset + 2.0 * fillet))
        .max(0.0)
        .sqrt()
}

fn arc_steps(sweep: f64, steps: usize) -> usize {
    ((sweep.abs() / std::f64::consts::FRAC_PI_2 * steps as f64).ceil() as usize).max(1)
}

/// The inputs of a box's notch, kept from its style until its size is known.
#[derive(Clone, Debug)]
pub(crate) struct Spec {
    edge: CutoutEdge,
    values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
}

const INPUTS: [sm::StyleProperty; 11] = [
    sm::StyleProperty::EdgeCutoutCenter,
    sm::StyleProperty::EdgeCutoutRadius,
    sm::StyleProperty::EdgeCutoutMargin,
    sm::StyleProperty::EdgeCutoutFilletRadius,
    sm::StyleProperty::EdgeCutoutOffset,
    sm::StyleProperty::BorderRadius,
    sm::StyleProperty::BorderTopLeftRadius,
    sm::StyleProperty::BorderTopRightRadius,
    sm::StyleProperty::BorderBottomRightRadius,
    sm::StyleProperty::BorderBottomLeftRadius,
    sm::StyleProperty::EdgeCutoutEdge,
];

/// The notch a style asks for, or `None` without one.
pub(crate) fn spec(style: &ComputedStyle, env: LayoutEnvironment, font_size: f64) -> Option<Spec> {
    let edge = match style.values.get(&sm::StyleProperty::EdgeCutoutEdge) {
        Some(sm::StyleValue::Keyword { value }) => match value.as_str() {
            "top" => CutoutEdge::Top,
            "right" => CutoutEdge::Right,
            "bottom" => CutoutEdge::Bottom,
            "left" => CutoutEdge::Left,
            _ => return None,
        },
        _ => return None,
    };
    let values = INPUTS
        .iter()
        .filter_map(|property| Some((*property, style.values.get(property)?.clone())))
        .collect();
    Some(Spec {
        edge,
        values,
        env,
        font_size,
    })
}

impl Spec {
    fn length(&self, property: sm::StyleProperty, basis: f64, absent: f64) -> Option<f64> {
        match self.values.get(&property) {
            None => Some(absent),
            Some(value) => value_length_px(value, self.env, self.font_size, basis)
                .filter(|value| value.is_finite()),
        }
    }

    /// The corner radii along the edge: at its start (left or top) and at its end.
    fn corners(&self, width: f64, height: f64) -> Option<(f64, f64)> {
        let uniform = self.values.get(&sm::StyleProperty::BorderRadius);
        let corner = |property: sm::StyleProperty| -> Option<(f64, f64)> {
            let Some(value) = self.values.get(&property).or(uniform) else {
                return Some((0.0, 0.0));
            };
            let x = value_length_px(value, self.env, self.font_size, width)?;
            let y = value_length_px(value, self.env, self.font_size, height)?;
            Some((x.max(0.0), y.max(0.0)))
        };
        let radii = crate::motion::scale_radii(
            [
                corner(sm::StyleProperty::BorderTopLeftRadius)?,
                corner(sm::StyleProperty::BorderTopRightRadius)?,
                corner(sm::StyleProperty::BorderBottomRightRadius)?,
                corner(sm::StyleProperty::BorderBottomLeftRadius)?,
            ],
            width,
            height,
        );
        let [top_left, top_right, bottom_right, bottom_left] = radii;
        Some(match self.edge {
            CutoutEdge::Top => (top_left.0, top_right.0),
            CutoutEdge::Bottom => (bottom_left.0, bottom_right.0),
            CutoutEdge::Left => (top_left.1, bottom_left.1),
            CutoutEdge::Right => (top_right.1, bottom_right.1),
        })
    }

    /// The notch of a box of `width` by `height`, `Ok(None)` when nothing is cut, or why it
    /// is not cut.
    pub(crate) fn resolve(
        &self,
        width: f64,
        height: f64,
    ) -> Result<Option<EdgeCutout>, &'static str> {
        let (length, depth) = match self.edge {
            CutoutEdge::Top | CutoutEdge::Bottom => (width, height),
            CutoutEdge::Left | CutoutEdge::Right => (height, width),
        };
        let lengths = (|| {
            Some((
                self.length(sm::StyleProperty::EdgeCutoutCenter, length, length / 2.0)?,
                self.length(sm::StyleProperty::EdgeCutoutRadius, length, 0.0)?,
                self.length(sm::StyleProperty::EdgeCutoutMargin, length, 0.0)?,
                self.length(sm::StyleProperty::EdgeCutoutFilletRadius, length, 0.0)?,
                self.length(sm::StyleProperty::EdgeCutoutOffset, length, 0.0)?,
                self.corners(width, height)?,
            ))
        })();
        let Some((center, radius, margin, fillet, offset, (start, end))) = lengths else {
            return Err(UNRESOLVED);
        };
        let radius = radius.max(0.0) + margin.max(0.0);
        if radius <= 0.0 || offset >= radius {
            return Ok(None);
        }
        if offset <= -radius {
            return Err(INSIDE_BOX);
        }
        if radius - offset >= depth {
            return Err(THROUGH_BOX);
        }
        let room = (center - start).min(length - end - center);
        if room <= 0.0 || half_width(radius, offset, 0.0) > room {
            return Err(WIDER_THAN_EDGE);
        }
        // The widest fillet whose notch still fits: half_width² = (r - o)(r + o + 2f).
        let fits = (room * room / (radius - offset) - radius - offset) / 2.0;
        Ok(Some(EdgeCutout {
            edge: self.edge,
            center,
            radius,
            fillet: fillet.max(0.0).min(fits.max(0.0)),
            offset,
        }))
    }
}

/// Cut the notch `spec` asks for into the laid-out box `out`.
pub(crate) fn place(out: &mut BoxNode, spec: &Spec) {
    match spec.resolve(out.width, out.height) {
        Ok(cutout) => out.edge_cutout = cutout,
        Err(reason) => {
            out.edge_cutout = None;
            if !out.unresolved.iter().any(|known| known == reason) {
                out.unresolved.push(reason.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cutout(radius: f64, fillet: f64, offset: f64) -> EdgeCutout {
        EdgeCutout {
            edge: CutoutEdge::Top,
            center: 100.0,
            radius,
            fillet,
            offset,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_fillet_touches_the_edge_and_the_circle() {
        // Plane geometry of two externally tangent circles: the fillet's centre lies `fillet`
        // inside the edge and `radius + fillet` from the cut circle's centre. With a 32px cut,
        // 8px fillets and the centre on the edge, the notch leaves the edge
        // sqrt(40² - 8²) = 39.19 either side of the centre.
        let notch = cutout(32.0, 8.0, 0.0);
        assert!(close(notch.half_width(), (40.0f64 * 40.0 - 64.0).sqrt()));
        let points = notch.notch(16);
        let first = points[0];
        let last = points[points.len() - 1];
        assert!(close(first.0, 100.0 - notch.half_width()) && close(first.1, 0.0));
        assert!(close(last.0, 100.0 + notch.half_width()) && close(last.1, 0.0));
        // Its deepest point is the circle's bottom, 32 below the edge.
        let deepest = points.iter().fold(0.0f64, |most, point| most.max(point.1));
        assert!(close(deepest, 32.0));
        // Every point is on the fillet or on the cut circle, never inside the circle.
        for &(x, y) in &points {
            assert!(
                (x - 100.0).hypot(y) >= 32.0 - 1e-9,
                "{x},{y} cuts into the circle"
            );
        }
        // Mirror images either side of the centre.
        for (a, b) in points.iter().zip(points.iter().rev()) {
            assert!(close(a.0 + b.0, 200.0) && close(a.1, b.1));
        }
    }

    #[test]
    fn without_fillets_the_notch_is_the_circle_below_the_edge() {
        // A circle of radius 30 centred 10 above the edge meets it sqrt(30² - 10²) away.
        let notch = cutout(30.0, 0.0, 10.0);
        assert!(close(notch.half_width(), 800.0f64.sqrt()));
        for &(x, y) in &notch.notch(8) {
            assert!(close((x - 100.0).hypot(y + 10.0), 30.0));
        }
    }

    fn spec(values: &[(sm::StyleProperty, sm::StyleValue)]) -> Spec {
        Spec {
            edge: CutoutEdge::Top,
            values: values.iter().cloned().collect(),
            env: LayoutEnvironment {
                width: 500.0,
                height: 500.0,
                viewport_gutter: 0.0,
                root_font_size: 16.0,
                font_scale: 1.0,
                zoom: 1.0,
                dark: false,
                font: crate::style::FontUnitMetrics::default(),
            },
            font_size: 16.0,
        }
    }

    fn px(value: f64) -> sm::StyleValue {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }
    }

    #[test]
    fn the_clamped_cases_cut_nothing_or_say_why() {
        use sm::StyleProperty as P;
        // No radius: nothing is cut.
        assert_eq!(spec(&[]).resolve(200.0, 60.0), Ok(None));
        // A circle moved out until it no longer meets the box cuts nothing.
        let away = spec(&[
            (P::EdgeCutoutRadius, px(20.0)),
            (P::EdgeCutoutOffset, px(20.0)),
        ]);
        assert_eq!(away.resolve(200.0, 60.0), Ok(None));
        // A circle inside the box.
        let inside = spec(&[
            (P::EdgeCutoutRadius, px(20.0)),
            (P::EdgeCutoutOffset, px(-20.0)),
        ]);
        assert_eq!(inside.resolve(200.0, 60.0), Err(INSIDE_BOX));
        // A notch as deep as the box.
        let deep = spec(&[(P::EdgeCutoutRadius, px(60.0))]);
        assert_eq!(deep.resolve(200.0, 60.0), Err(THROUGH_BOX));
        // A notch wider than the edge between its 40px corners: 200 - 2 × 40 leaves 60 either
        // side of the middle, less than the 28 + 40 = 68 cut.
        let wide = spec(&[
            (P::EdgeCutoutRadius, px(28.0)),
            (P::EdgeCutoutMargin, px(40.0)),
            (P::BorderRadius, px(40.0)),
        ]);
        assert_eq!(wide.resolve(200.0, 80.0), Err(WIDER_THAN_EDGE));
    }

    #[test]
    fn a_fillet_near_a_rounded_corner_shrinks_until_the_notch_fits() {
        use sm::StyleProperty as P;
        // A 20px cut at 60px along a 200px edge with a 20px corner: 40px of straight edge
        // before the centre. A 16px fillet would leave the edge sqrt(20 × 52) = 32.2 out,
        // so it fits; a 40px one would need sqrt(20 × 100) = 44.7 and shrinks to the fillet
        // whose notch is exactly 40 wide: (40² / 20 - 20) / 2 = 30.
        let notch = |fillet: f64| {
            spec(&[
                (P::EdgeCutoutRadius, px(20.0)),
                (P::EdgeCutoutCenter, px(60.0)),
                (P::EdgeCutoutFilletRadius, px(fillet)),
                (P::BorderTopLeftRadius, px(20.0)),
            ])
            .resolve(200.0, 80.0)
        };
        assert_eq!(
            notch(16.0).map(|cut| cut.map(|cut| cut.fillet)),
            Ok(Some(16.0))
        );
        let shrunk = notch(40.0).ok().flatten().map(|cut| cut.fillet);
        assert_eq!(shrunk, Some(30.0));
        let width = notch(40.0).ok().flatten().map(|cut| cut.half_width());
        assert!(width.is_some_and(|width| close(width, 40.0)));
        // Percentages of the centre are of the edge's length.
        let percent = spec(&[
            (P::EdgeCutoutRadius, px(10.0)),
            (
                P::EdgeCutoutCenter,
                sm::StyleValue::Length {
                    value: 25.0,
                    unit: sm::LengthUnit::Percent,
                },
            ),
        ]);
        let center = percent
            .resolve(200.0, 80.0)
            .ok()
            .flatten()
            .map(|cut| cut.center);
        assert_eq!(center, Some(50.0));
    }
}
