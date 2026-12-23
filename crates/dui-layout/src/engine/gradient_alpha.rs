//! The alpha of a gradient at the centre of each pixel of a box (CSS Images 3 §3), for a
//! float area from a gradient (CSS Shapes 1 §6.1).
//!
//! Only alpha matters to a float area, and alpha interpolates linearly between stops in
//! every interpolation colour space, so colours are never mixed here. Each alpha is rounded
//! to a byte, as in a raster of the gradient.

use dui_core::source_model as sm;

/// Resolves a length of the gradient against a percentage basis.
pub(super) type Lengths<'a> = &'a dyn Fn(&sm::LengthSum, f64) -> Option<f64>;

const UNRESOLVED: &str = "wrapShape: a gradient length is unresolved";

/// Gives the distance along the gradient for a point of the box.
type Place = Box<dyn Fn(f64, f64) -> f64>;

/// A gradient laid over a box: where each point falls, its stops, and their basis.
struct Layout<'a> {
    place: Place,
    stops: &'a [sm::FillColorStop],
    repeating: bool,
    basis: f64,
}

fn layout<'a>(
    paint: &'a sm::FillPaint,
    (w, h): (f64, f64),
    lengths: Lengths,
) -> Result<Layout<'a>, String> {
    Ok(match paint {
        sm::FillPaint::LinearGradient {
            angle,
            corner,
            stops,
            repeating,
            ..
        } => {
            let (place, basis) = linear(*angle, *corner, w, h);
            Layout {
                place,
                stops,
                repeating: *repeating,
                basis,
            }
        }
        sm::FillPaint::RadialGradient {
            shape,
            extent,
            radius,
            center,
            stops,
            repeating,
            ..
        } => {
            let (place, basis) = radial(*shape, *extent, radius.as_ref(), center, (w, h), lengths)?;
            Layout {
                place,
                stops,
                repeating: *repeating,
                basis,
            }
        }
        sm::FillPaint::ConicGradient {
            from_angle,
            center,
            stops,
            repeating,
            ..
        } => Layout {
            place: conic(*from_angle, center, (w, h), lengths)?,
            stops,
            repeating: *repeating,
            basis: 360.0,
        },
        sm::FillPaint::MeshGradient(_) | sm::FillPaint::Ripple(_) => {
            return Err(
                "wrapShape: the alpha of a mesh gradient or a ripple is not modeled".to_owned(),
            );
        }
        sm::FillPaint::Solid { .. } | sm::FillPaint::Image { .. } => {
            return Err("wrapShape: the paint is not a gradient".to_owned());
        }
    })
}

/// One alpha byte for each pixel of a `width × height` box, rows from the top.
pub(super) fn gradient_alpha(
    paint: &sm::FillPaint,
    width: usize,
    height: usize,
    lengths: Lengths,
) -> Result<Vec<u8>, String> {
    let gradient = layout(paint, (width as f64, height as f64), lengths)?;
    let ramp = Ramp::new(gradient.stops, gradient.basis, gradient.repeating, lengths)?;
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let alpha = ramp.alpha((gradient.place)(x as f64 + 0.5, y as f64 + 0.5));
            out.push((alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    Ok(out)
}

/// The angle of a linear gradient, in degrees clockwise from upward. A corner direction
/// makes the halfway line cross the two neighbouring corners (CSS Images 3 §3.1.1).
fn linear_angle(angle: f64, corner: Option<sm::FillCorner>, w: f64, h: f64) -> f64 {
    let toward = h.atan2(w).to_degrees();
    match corner {
        None => angle,
        Some(sm::FillCorner::TopRight) => toward,
        Some(sm::FillCorner::BottomRight) => 180.0 - toward,
        Some(sm::FillCorner::BottomLeft) => 180.0 + toward,
        Some(sm::FillCorner::TopLeft) => 360.0 - toward,
    }
}

/// The distance along the gradient line from its start, for a point of the box.
/// The length of the line is the percentage basis of the stops.
fn linear(angle: f64, corner: Option<sm::FillCorner>, w: f64, h: f64) -> (Place, f64) {
    let radians = linear_angle(angle, corner, w, h).to_radians();
    let (dx, dy) = (radians.sin(), -radians.cos());
    let length = (w * dx).abs() + (h * dy).abs();
    let place = Box::new(move |x, y| (x - w / 2.0) * dx + (y - h / 2.0) * dy + length / 2.0);
    (place, length)
}

fn center_of(
    center: &sm::FillPosition,
    (w, h): (f64, f64),
    lengths: Lengths,
) -> Result<(f64, f64), String> {
    let axis = |axis: &sm::FillAxisPosition, size: f64| -> Result<f64, String> {
        let offset = match &axis.offset {
            None => 0.0,
            Some(offset) => lengths(offset, size).ok_or(UNRESOLVED)?,
        };
        Ok(axis.alignment * size + offset)
    };
    Ok((axis(&center.x, w)?, axis(&center.y, h)?))
}

/// The radii of a radial gradient's ending shape (CSS Images 3 §3.2.1).
fn radii(
    shape: sm::FillRadialShape,
    extent: sm::FillRadialExtent,
    radius: Option<&sm::FillRadius>,
    (cx, cy): (f64, f64),
    (w, h): (f64, f64),
    lengths: Lengths,
) -> Result<(f64, f64), String> {
    let circle = matches!(shape, sm::FillRadialShape::Circle);
    if let Some(radius) = radius {
        let rx = lengths(&radius.x, w).ok_or(UNRESOLVED)?;
        let ry = if circle {
            rx
        } else {
            lengths(&radius.y, h).ok_or(UNRESOLVED)?
        };
        return Ok((rx, ry));
    }
    let (near_x, far_x) = (cx.abs().min((w - cx).abs()), cx.abs().max((w - cx).abs()));
    let (near_y, far_y) = (cy.abs().min((h - cy).abs()), cy.abs().max((h - cy).abs()));
    Ok(match (extent, circle) {
        (sm::FillRadialExtent::ClosestSide, true) => (near_x.min(near_y), near_x.min(near_y)),
        (sm::FillRadialExtent::FarthestSide, true) => (far_x.max(far_y), far_x.max(far_y)),
        (sm::FillRadialExtent::ClosestCorner, true) => (near_x.hypot(near_y), near_x.hypot(near_y)),
        (sm::FillRadialExtent::FarthestCorner, true) => (far_x.hypot(far_y), far_x.hypot(far_y)),
        (sm::FillRadialExtent::ClosestSide, false) => (near_x, near_y),
        (sm::FillRadialExtent::FarthestSide, false) => (far_x, far_y),
        // The corner keeps the aspect ratio of the matching side ellipse.
        (sm::FillRadialExtent::ClosestCorner, false) => {
            (near_x * 2f64.sqrt(), near_y * 2f64.sqrt())
        }
        (sm::FillRadialExtent::FarthestCorner, false) => (far_x * 2f64.sqrt(), far_y * 2f64.sqrt()),
    })
}

/// The distance along the gradient ray, whose length, the horizontal radius, is the
/// percentage basis of the stops.
fn radial(
    shape: sm::FillRadialShape,
    extent: sm::FillRadialExtent,
    radius: Option<&sm::FillRadius>,
    center: &sm::FillPosition,
    size: (f64, f64),
    lengths: Lengths,
) -> Result<(Place, f64), String> {
    let (cx, cy) = center_of(center, size, lengths)?;
    let (rx, ry) = radii(shape, extent, radius, (cx, cy), size, lengths)?;
    if !(rx > 0.0 && ry > 0.0 && rx.is_finite() && ry.is_finite()) {
        return Err("wrapShape: a radial gradient with a zero radius is not modeled".to_owned());
    }
    let place = Box::new(move |x: f64, y: f64| ((x - cx) / rx).hypot((y - cy) / ry) * rx);
    Ok((place, rx))
}

/// The angle in degrees around the centre, from the start angle.
fn conic(
    from_angle: f64,
    center: &sm::FillPosition,
    size: (f64, f64),
    lengths: Lengths,
) -> Result<Place, String> {
    let (cx, cy) = center_of(center, size, lengths)?;
    Ok(Box::new(move |x, y| {
        ((x - cx).atan2(cy - y).to_degrees() - from_angle).rem_euclid(360.0)
    }))
}

/// The resolved stops of a gradient: positions along the line and alpha.
struct Ramp {
    stops: Vec<(f64, f64)>,
    /// The hint after each stop, as a position.
    hints: Vec<Option<f64>>,
    repeating: bool,
}

/// The alpha of a `#rrggbb` or `#rrggbbaa` colour.
fn color_alpha(color: &str) -> Result<f64, String> {
    let hex = color.strip_prefix('#').unwrap_or(color);
    match hex.len() {
        6 => Ok(1.0),
        8 => u8::from_str_radix(&hex[6..8], 16)
            .map(|alpha| f64::from(alpha) / 255.0)
            .map_err(|_| "wrapShape: a gradient colour is not a hex colour".to_owned()),
        _ => Err("wrapShape: a gradient colour is not a hex colour".to_owned()),
    }
}

impl Ramp {
    fn new(
        given: &[sm::FillColorStop],
        basis: f64,
        repeating: bool,
        lengths: Lengths,
    ) -> Result<Ramp, String> {
        let at = |length: &Option<sm::LengthSum>| -> Result<Option<f64>, String> {
            length
                .as_ref()
                .map(|length| lengths(length, basis).ok_or_else(|| UNRESOLVED.to_owned()))
                .transpose()
        };
        // A stop with two positions is two stops of one colour.
        let mut positions = Vec::new();
        let mut alphas = Vec::new();
        let mut hints = Vec::new();
        for stop in given {
            let alpha = color_alpha(&stop.color)?;
            let start = at(&stop.start)?;
            positions.push(start);
            alphas.push(alpha);
            hints.push(None);
            if let Some(end) = at(&stop.end)? {
                positions.push(Some(end));
                alphas.push(alpha);
                hints.push(None);
            }
            if let Some(last) = hints.last_mut() {
                *last = at(&stop.hint)?;
            }
        }
        if positions.is_empty() {
            return Err("wrapShape: a gradient has no stops".to_owned());
        }
        let positions = fix_positions(positions, basis);
        Ok(Ramp {
            stops: positions.into_iter().zip(alphas).collect(),
            hints,
            repeating,
        })
    }

    fn alpha(&self, position: f64) -> f64 {
        let (first, last) = (self.stops[0].0, self.stops[self.stops.len() - 1].0);
        let position = if self.repeating && last > first {
            first + (position - first).rem_euclid(last - first)
        } else {
            position
        };
        if position < first {
            return self.stops[0].1;
        }
        for (index, pair) in self.stops.windows(2).enumerate() {
            let ((low, from), (high, to)) = (pair[0], pair[1]);
            if position >= low && position < high {
                let ratio = (position - low) / (high - low);
                return from + (to - from) * hinted(ratio, self.hints[index], low, high);
            }
        }
        self.stops[self.stops.len() - 1].1
    }
}

/// CSS Images 4 §3.5.3: the first and last positions default to the ends, a position is
/// never before an earlier one, and missing positions are spread evenly.
fn fix_positions(positions: Vec<Option<f64>>, basis: f64) -> Vec<f64> {
    let last_index = positions.len() - 1;
    let mut fixed: Vec<Option<f64>> = positions;
    if fixed[0].is_none() {
        fixed[0] = Some(0.0);
    }
    if fixed[last_index].is_none() {
        fixed[last_index] = Some(basis);
    }
    let mut highest = f64::NEG_INFINITY;
    for slot in fixed.iter_mut().flatten() {
        highest = highest.max(*slot);
        *slot = highest;
    }
    let mut out = vec![0.0; fixed.len()];
    let mut index = 0;
    while index < fixed.len() {
        if let Some(value) = fixed[index] {
            out[index] = value;
            index += 1;
            continue;
        }
        let start = index - 1;
        let end = (index..fixed.len())
            .find(|i| fixed[*i].is_some())
            .unwrap_or(last_index);
        let (low, high) = (out[start], fixed[end].unwrap_or(basis));
        for (step, slot) in out.iter_mut().enumerate().take(end).skip(index) {
            *slot = low + (high - low) * (step - start) as f64 / (end - start) as f64;
        }
        index = end;
    }
    out
}

/// The share of the way from one stop to the next with a colour hint (CSS Images 4 §3.5.3).
fn hinted(ratio: f64, hint: Option<f64>, low: f64, high: f64) -> f64 {
    let Some(hint) = hint else {
        return ratio;
    };
    let middle = (hint - low) / (high - low);
    if middle <= 0.0 {
        return 1.0;
    }
    if middle >= 1.0 {
        return 0.0;
    }
    ratio.powf(0.5f64.ln() / middle.ln())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn percent(value: f64) -> sm::LengthSum {
        sm::LengthSum::Length(sm::Length {
            value,
            unit: sm::LengthUnit::Percent,
        })
    }

    fn stop(color: &str, start: Option<f64>) -> sm::FillColorStop {
        sm::FillColorStop {
            color: color.into(),
            start: start.map(percent),
            end: None,
            hint: None,
        }
    }

    fn lengths(length: &sm::LengthSum, basis: f64) -> Option<f64> {
        match length {
            sm::LengthSum::Length(sm::Length {
                value,
                unit: sm::LengthUnit::Percent,
            }) => Some(value / 100.0 * basis),
            _ => None,
        }
    }

    fn linear_paint(angle: f64, stops: Vec<sm::FillColorStop>) -> sm::FillPaint {
        sm::FillPaint::LinearGradient {
            angle,
            corner: None,
            stops,
            repeating: false,
            interpolation: None,
        }
    }

    #[test]
    fn a_hard_stop_cuts_the_box_at_the_centres_of_the_pixels() {
        // Measured in Chrome 161: `linear-gradient(to right, black 30%, transparent 30%)` in
        // a 90px box keeps 27 columns; at 135deg a half keeps `x < 89 - y`.
        let paint = linear_paint(
            90.0,
            vec![stop("#000000", Some(30.0)), stop("#00000000", Some(30.0))],
        );
        let alpha = gradient_alpha(&paint, 90, 2, &lengths).expect("alpha");
        assert_eq!(alpha.iter().take(90).filter(|a| **a == 255).count(), 27);
        let paint = linear_paint(
            135.0,
            vec![stop("#000000", Some(50.0)), stop("#00000000", Some(50.0))],
        );
        let alpha = gradient_alpha(&paint, 90, 90, &lengths).expect("alpha");
        assert_eq!(alpha[..90].iter().rposition(|a| *a == 255), Some(88));
        assert_eq!(
            alpha[90 * 10..90 * 11].iter().rposition(|a| *a == 255),
            Some(78)
        );
    }

    #[test]
    fn a_smooth_ramp_rounds_its_alpha_to_a_byte() {
        let paint = linear_paint(90.0, vec![stop("#000000", None), stop("#00000000", None)]);
        let alpha = gradient_alpha(&paint, 90, 1, &lengths).expect("alpha");
        // 1 - 67.5 / 90 = 0.25, which is 63.75 and rounds to 64.
        assert_eq!(alpha[67], 64);
        assert_eq!(alpha[0], 254);
    }

    #[test]
    fn missing_positions_spread_and_hints_bend_the_ramp() {
        assert_eq!(
            fix_positions(vec![None, None, Some(40.0), None, None], 100.0),
            vec![0.0, 20.0, 40.0, 70.0, 100.0]
        );
        assert_eq!(
            fix_positions(vec![Some(50.0), Some(20.0)], 100.0),
            vec![50.0, 50.0]
        );
        assert!((hinted(0.25, Some(25.0), 0.0, 100.0) - 0.5).abs() < 1e-12);
        assert_eq!(hinted(0.5, None, 0.0, 100.0), 0.5);
    }

    #[test]
    fn radial_and_conic_gradients_place_their_stops_around_the_centre() {
        let center = sm::FillPosition {
            x: sm::FillAxisPosition {
                alignment: 0.5,
                offset: None,
            },
            y: sm::FillAxisPosition {
                alignment: 0.5,
                offset: None,
            },
        };
        let stops = vec![stop("#000000", Some(99.0)), stop("#00000000", Some(100.0))];
        let radial = sm::FillPaint::RadialGradient {
            shape: sm::FillRadialShape::Circle,
            extent: sm::FillRadialExtent::ClosestSide,
            radius: None,
            center: center.clone(),
            stops: stops.clone(),
            repeating: false,
            interpolation: None,
        };
        let alpha = gradient_alpha(&radial, 90, 90, &lengths).expect("alpha");
        // Row 9: the circle of radius 45 reaches x = 72.66 at y = 9.5.
        assert_eq!(
            alpha[90 * 9..90 * 10].iter().rposition(|a| *a > 0),
            Some(72)
        );
        let conic = sm::FillPaint::ConicGradient {
            from_angle: 0.0,
            center,
            stops: vec![stop("#000000", Some(25.0)), stop("#00000000", Some(25.0))],
            repeating: false,
            interpolation: None,
        };
        let alpha = gradient_alpha(&conic, 10, 10, &lengths).expect("alpha");
        // Only the quarter from up to right is opaque.
        assert_eq!(alpha[2 * 10 + 7], 255);
        assert_eq!(alpha[7 * 10 + 7], 0);
        assert_eq!(alpha[2 * 10 + 2], 0);
    }
}
