//! Blending fill layers and gradients (CSS Backgrounds 3 §3, CSS Images 4 §4).

use super::color;
use super::length::{mix, optional, sum};
use super::ripple;
use super::{Blend, Rules};
use crate::source_model::animation::{ColorBlend, ImageBlend};
use crate::source_model::{
    FillAxisPosition, FillColorStop, FillLayer, FillMeshGradient, FillMeshHandle, FillMeshPoint,
    FillPaint, FillPosition, FillSize, LengthSum,
};

const IMAGES: &str = "two different images cross-fade, which a fill layer cannot hold";

/// Layers are in painter order while both lists meet at their top layer, so equal lists are
/// needed; a list without layers has nothing to blend with.
pub(super) fn blend(
    from: &[FillLayer],
    to: &[FillLayer],
    p: f64,
    rules: Rules,
) -> Blend<Vec<FillLayer>> {
    if from.len() != to.len() {
        return Blend::Discrete;
    }
    let mut out = Vec::new();
    for (a, b) in from.iter().zip(to) {
        match layer(a, b, p, rules) {
            Blend::Value(layers) => out.extend(layers),
            Blend::Discrete => return Blend::Discrete,
            Blend::Unsupported(reason) => return Blend::Unsupported(reason),
        }
    }
    Blend::Value(out)
}

/// The blended layer, or two layers whose mix is the cross-fade of both.
fn layer(a: &FillLayer, b: &FillLayer, p: f64, rules: Rules) -> Blend<Vec<FillLayer>> {
    let (size, position) = (size(&a.size, &b.size, p), optional_position(a, b, p));
    // Keywords swap halfway.
    let near = if p < 0.5 { a } else { b };
    let with = |paint: FillPaint| FillLayer {
        paint,
        size: size.clone(),
        position: position.clone(),
        ..near.clone()
    };
    if a.paint == b.paint {
        return Blend::Value(vec![with(a.paint.clone())]);
    }
    if !blends(rules.images, &a.paint, &b.paint) {
        return Blend::Value(vec![with(near.paint.clone())]);
    }
    if let Some(paint) = gradient(&a.paint, &b.paint, p, rules.color) {
        return Blend::Value(vec![with(paint)]);
    }
    let sized_alike = a.size == b.size && a.position == b.position && a.repeat == b.repeat;
    if sized_alike
        && opaque(&a.paint)
        && let Some(over) = faded(&b.paint, p)
    {
        return Blend::Value(vec![with(a.paint.clone()), with(over)]);
    }
    Blend::Unsupported(IMAGES)
}

fn blends(images: Option<ImageBlend>, a: &FillPaint, b: &FillPaint) -> bool {
    let picture = |paint: &FillPaint| matches!(paint, FillPaint::Image { .. });
    match images {
        None => true,
        Some(ImageBlend::Pictures) => picture(a) && picture(b),
        Some(ImageBlend::None) => false,
    }
}

fn size(a: &Option<FillSize>, b: &Option<FillSize>, p: f64) -> Option<FillSize> {
    let (
        Some(FillSize::Explicit { width, height }),
        Some(FillSize::Explicit {
            width: to_width,
            height: to_height,
        }),
    ) = (a, b)
    else {
        return if p < 0.5 { a.clone() } else { b.clone() };
    };
    // An absent axis is `auto`, which has nothing between it and a length.
    let axis = |a: &Option<LengthSum>, b: &Option<LengthSum>| match (a, b) {
        (Some(a), Some(b)) => Some(sum(a, b, p)),
        (a, b) => {
            if p < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
    };
    Some(FillSize::Explicit {
        width: axis(width, to_width),
        height: axis(height, to_height),
    })
}

fn optional_position(a: &FillLayer, b: &FillLayer, p: f64) -> Option<FillPosition> {
    if a.position.is_none() && b.position.is_none() {
        return None;
    }
    let start = || FillAxisPosition {
        alignment: 0.0,
        offset: None,
    };
    let origin = || FillPosition {
        x: start(),
        y: start(),
    };
    let (a, b) = (
        a.position.clone().unwrap_or_else(origin),
        b.position.clone().unwrap_or_else(origin),
    );
    Some(blend_position(&a, &b, p))
}

pub(super) fn blend_position(a: &FillPosition, b: &FillPosition, p: f64) -> FillPosition {
    FillPosition {
        x: axis(&a.x, &b.x, p),
        y: axis(&a.y, &b.y, p),
    }
}

pub(super) fn axis(a: &FillAxisPosition, b: &FillAxisPosition, p: f64) -> FillAxisPosition {
    FillAxisPosition {
        alignment: mix(a.alignment, b.alignment, p),
        offset: optional(&a.offset, &b.offset, p),
    }
}

/// Two gradients of one shape blend stop by stop, which equals their cross-fade when only
/// the colors differ.
fn gradient(a: &FillPaint, b: &FillPaint, p: f64, how: Option<ColorBlend>) -> Option<FillPaint> {
    match (a, b) {
        (FillPaint::Solid { color: a }, FillPaint::Solid { color: b }) => Some(FillPaint::Solid {
            color: blend_color(a, b, p, how)?,
        }),
        (
            FillPaint::LinearGradient {
                angle,
                corner,
                stops,
                repeating,
                interpolation,
            },
            FillPaint::LinearGradient {
                angle: to_angle,
                corner: to_corner,
                stops: to_stops,
                repeating: to_repeating,
                interpolation: to_interpolation,
            },
        ) if (angle, corner, repeating, interpolation)
            == (to_angle, to_corner, to_repeating, to_interpolation) =>
        {
            Some(FillPaint::LinearGradient {
                angle: *angle,
                corner: *corner,
                stops: blend_stops(stops, to_stops, p, how)?,
                repeating: *repeating,
                interpolation: *interpolation,
            })
        }
        (
            FillPaint::RadialGradient {
                shape,
                extent,
                radius,
                center,
                stops,
                repeating,
                interpolation,
            },
            FillPaint::RadialGradient {
                shape: to_shape,
                extent: to_extent,
                radius: to_radius,
                center: to_center,
                stops: to_stops,
                repeating: to_repeating,
                interpolation: to_interpolation,
            },
        ) if (shape, extent, radius, center, repeating, interpolation)
            == (
                to_shape,
                to_extent,
                to_radius,
                to_center,
                to_repeating,
                to_interpolation,
            ) =>
        {
            Some(FillPaint::RadialGradient {
                shape: *shape,
                extent: *extent,
                radius: radius.clone(),
                center: center.clone(),
                stops: blend_stops(stops, to_stops, p, how)?,
                repeating: *repeating,
                interpolation: *interpolation,
            })
        }
        (
            FillPaint::ConicGradient {
                from_angle,
                center,
                stops,
                repeating,
                interpolation,
            },
            FillPaint::ConicGradient {
                from_angle: to_angle,
                center: to_center,
                stops: to_stops,
                repeating: to_repeating,
                interpolation: to_interpolation,
            },
        ) if (from_angle, center, repeating, interpolation)
            == (to_angle, to_center, to_repeating, to_interpolation) =>
        {
            Some(FillPaint::ConicGradient {
                from_angle: *from_angle,
                center: center.clone(),
                stops: blend_stops(stops, to_stops, p, how)?,
                repeating: *repeating,
                interpolation: *interpolation,
            })
        }
        (FillPaint::MeshGradient(a), FillPaint::MeshGradient(b)) => {
            let points = blend_points(&a.points, &b.points, p, how)?;
            let mixed = FillMeshGradient {
                points,
                ..a.as_ref().clone()
            };
            let kept = FillMeshGradient {
                points: Vec::new(),
                ..mixed.clone()
            };
            let other = FillMeshGradient {
                points: Vec::new(),
                ..b.as_ref().clone()
            };
            (kept == other).then(|| FillPaint::MeshGradient(Box::new(mixed)))
        }
        (FillPaint::Ripple(a), FillPaint::Ripple(b)) => {
            ripple::blend(a, b, p, how).map(|ripple| FillPaint::Ripple(Box::new(ripple)))
        }
        _ => None,
    }
}

/// `None` when a handle is given on one side only.
fn blend_points(
    a: &[FillMeshPoint],
    b: &[FillMeshPoint],
    p: f64,
    how: Option<ColorBlend>,
) -> Option<Vec<FillMeshPoint>> {
    let mix = |a: f64, b: f64| a + (b - a) * p;
    let handle = |a: Option<FillMeshHandle>, b: Option<FillMeshHandle>| match (a, b) {
        (None, None) => Some(None),
        (Some(a), Some(b)) => Some(Some(FillMeshHandle {
            x: mix(a.x, b.x),
            y: mix(a.y, b.y),
        })),
        (Some(_), None) | (None, Some(_)) => None,
    };
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            Some(FillMeshPoint {
                x: mix(a.x, b.x),
                y: mix(a.y, b.y),
                color: blend_color(&a.color, &b.color, p, how)?,
                left: handle(a.left, b.left)?,
                top: handle(a.top, b.top)?,
                right: handle(a.right, b.right)?,
                bottom: handle(a.bottom, b.bottom)?,
            })
        })
        .collect()
}

/// `None` when the stops do not lie at the same places.
fn blend_stops(
    a: &[FillColorStop],
    b: &[FillColorStop],
    p: f64,
    how: Option<ColorBlend>,
) -> Option<Vec<FillColorStop>> {
    if a.len() != b.len() {
        return None;
    }
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            let same = (&a.start, &a.end, &a.hint) == (&b.start, &b.end, &b.hint);
            let color = blend_color(&a.color, &b.color, p, how)?;
            same.then(|| FillColorStop { color, ..a.clone() })
        })
        .collect()
}

pub(super) fn blend_color(a: &str, b: &str, p: f64, how: Option<ColorBlend>) -> Option<String> {
    color::blend(color::parse(a)?, color::parse(b)?, p, how).map(color::print)
}

fn stops_of(paint: &FillPaint) -> Option<&Vec<FillColorStop>> {
    match paint {
        FillPaint::LinearGradient { stops, .. }
        | FillPaint::RadialGradient { stops, .. }
        | FillPaint::ConicGradient { stops, .. } => Some(stops),
        FillPaint::Solid { .. }
        | FillPaint::MeshGradient(_)
        | FillPaint::Ripple(_)
        | FillPaint::Image { .. } => None,
    }
}

fn opaque(paint: &FillPaint) -> bool {
    let full = |color: &str| color::parse(color).is_some_and(|color| color[3] == 1.0);
    match paint {
        FillPaint::Solid { color } => full(color),
        // A bent mesh may leave a part of its tile without paint.
        FillPaint::MeshGradient(_) | FillPaint::Ripple(_) | FillPaint::Image { .. } => false,
        FillPaint::LinearGradient { .. }
        | FillPaint::RadialGradient { .. }
        | FillPaint::ConicGradient { .. } => {
            stops_of(paint).is_some_and(|stops| stops.iter().all(|stop| full(&stop.color)))
        }
    }
}

/// The paint with its opacity multiplied. An image has no opacity of its own.
fn faded(paint: &FillPaint, opacity: f64) -> Option<FillPaint> {
    let fade = |color: &str| {
        let [red, green, blue, alpha] = color::parse(color)?;
        Some(color::print([red, green, blue, alpha * opacity]))
    };
    let mut paint = paint.clone();
    match &mut paint {
        FillPaint::Solid { color } => *color = fade(color)?,
        FillPaint::Ripple(own) => **own = ripple::faded(own, opacity, fade)?,
        FillPaint::Image { .. } => return None,
        FillPaint::MeshGradient(mesh) => {
            for point in &mut mesh.points {
                point.color = fade(&point.color)?;
            }
        }
        FillPaint::LinearGradient { stops, .. }
        | FillPaint::RadialGradient { stops, .. }
        | FillPaint::ConicGradient { stops, .. } => {
            for stop in stops {
                stop.color = fade(&stop.color)?;
            }
        }
    }
    Some(paint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn layers(value: Value) -> Vec<FillLayer> {
        serde_json::from_value(json!([value])).expect("layers")
    }

    fn sweep(angle: i32, first: &str) -> Value {
        json!({"kind": "linearGradient", "angle": angle, "stops": [{"color": first}, {"color": "#0000ff"}]})
    }

    fn half(a: Value, b: Value) -> Value {
        let Blend::Value(out) = blend(&layers(a), &layers(b), 0.5, Rules::default()) else {
            panic!("a value");
        };
        serde_json::to_value(out).expect("json")
    }

    #[test]
    fn a_position_moves_and_a_gradient_changes_its_colors() {
        let at = |x: f64| {
            json!({"paint": sweep(90, "#ff0000"),
                "position": {"x": {"alignment": x}, "y": {"alignment": 0}}})
        };
        assert_eq!(half(at(0.0), at(1.0))[0]["position"]["x"]["alignment"], 0.5);
        let mixed = half(
            json!({"paint": sweep(90, "#ff0000")}),
            json!({"paint": sweep(90, "#0000ff")}),
        );
        assert_eq!(mixed[0]["paint"]["stops"][0]["color"], "#800080");
    }

    #[test]
    fn other_gradients_cross_fade_and_images_are_reported() {
        let faded = half(
            json!({"paint": sweep(90, "#ff0000")}),
            json!({"paint": sweep(0, "#ff0000")}),
        );
        assert_eq!(faded.as_array().map(Vec::len), Some(2));
        assert_eq!(faded[1]["paint"]["stops"][0]["color"], "#ff000080");
        let image =
            json!({"paint": {"kind": "image", "reference": {"kind": "project", "path": "a.png"}}});
        let result = blend(
            &layers(image),
            &layers(json!({"paint": sweep(0, "#ff0000")})),
            0.5,
            Rules::default(),
        );
        assert!(matches!(result, Blend::Unsupported(IMAGES)));
    }
}
