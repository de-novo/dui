//! Pictures composited as one: a saved layer, a replayed Compose `GraphicsLayer` and the
//! shadow painters of Compose.
//!
//! As Compose documents the properties, a graphics layer is placed at `topLeft`, moved by
//! `translation` and rotated and scaled about `pivot` (its center when it was not set), with
//! its content clipped to its outline, or to its size without one, when `clip` is set, and
//! composited with its alpha and blend mode.
//!
//! Compose documents the parts of a shadow, not how the outline grows or how wide the blur
//! is. Measured with Compose Multiplatform 1.13
//! (rules/controls/measured/compose-drawing.v1.json):
//! - the blur's standard deviation is that of a `BlurEffect` of the radius;
//! - a spread moves every edge of the outline outward (inward for an inner shadow) by its
//!   length. Round corners keep their radius, and the corners of a path are cut at the path's
//!   own rectangle, moved by the spread as well;
//! - a drop shadow lies under the whole shape and ends one radius outside its outline's
//!   rectangle, where the blur has not faded out yet;
//! - an inner shadow is what the blurred inner outline leaves of the shape.
use super::bounded::black;
use super::filters::{self, blur, blur_sigma};
use super::paint::checked;
use super::read::*;
use super::space::*;
use super::{shape, vector::placement};
use crate::FactValue as V;
use crate::drawing::shapes::Rect;
use dui_core::source_model::{
    DrawBlend, DrawCommand as C, DrawFillRule as Rule, DrawFilter, DrawLineCap, DrawLineJoin,
    DrawPaint, DrawPath, DrawSegment as S, DrawStroke,
};

pub fn saved(v: &V) -> Read<Steps> {
    let layer = Layer::new(
        number_or(v, "alpha", 1.),
        choice(v, "blend", "source-over")?,
    );
    let filters = filters::layer(part(v, "imageFilter"), part(v, "colorFilter"), None);
    Ok(match filters {
        Err(Halt::Unmodeled(reason)) => {
            vec![unsupported("saveLayer", reason), save(), layer.into()]
        }
        filters => vec![save(), layer.filtered(filters?).into()],
    })
}

/// What a clipping layer keeps: its own outline, or its size when it has none.
fn kept(layer: &V) -> Read<Option<Vec<S>>> {
    let (outline, size) = (part(layer, "outline"), part(layer, "size"));
    if !flag(layer, "clip") || !(truth(outline) || truth(size)) {
        return Ok(None);
    }
    if *outline == V::Null {
        let own = sized(number(size, "width"), number(size, "height"));
        return Ok(Some(own.outline(None)));
    }
    let box_ = rect(part(outline, "rect"));
    let unread = "the outline of a graphics layer is not modeled";
    Ok(Some(match text(outline, "kind").unwrap_or_default() {
        "rectangle" => box_.outline(None),
        "rounded" => box_.outline(Some(corners(box_, outline)?)),
        "generic" => match shape::path(part(outline, "path"), false) {
            Err(Halt::Unmodeled(_)) => return unmodeled(unread),
            path => path?.0,
        },
        _ => return unmodeled(unread),
    }))
}
pub fn corners(r: Rect, v: &V) -> Read<[crate::drawing::shapes::Radius; 4]> {
    r.radii(v)
        .map_or_else(|| invalid("a corner was not recorded"), Ok)
}

pub fn replayed(v: &V, convert: &dyn Fn(&[V]) -> Read<Steps>) -> Read<Steps> {
    let layer = part(v, "layer");
    let blend = blend(layer, "blendMode")?;
    let Some(facts) = list(layer, "facts") else {
        return unmodeled("the layer's recorded commands were not recorded");
    };
    if ["rotationX", "rotationY"].map(|key| number_or(layer, key, 0.)) != [0.; 2] {
        return unmodeled("a graphics layer rotated about x or y needs a perspective transform");
    }
    if number_or(layer, "shadowElevation", 0.) > 0. {
        return unmodeled("a graphics layer's elevation shadow is not modeled");
    }
    let size = part(layer, "size");
    let area = truth(size).then(|| Size {
        width: number(size, "width"),
        height: number(size, "height"),
    });
    let filters = filters::layer(
        part(layer, "renderEffect"),
        part(layer, "colorFilter"),
        area,
    );
    let filters = match filters {
        Err(Halt::Unmodeled(reason)) => {
            return unmodeled(format!("a graphics layer's {reason}"));
        }
        filters => filters?,
    };
    let clipped = kept(layer)?;
    let pivot = part(layer, "pivot");
    let half = |key, side| {
        given(pivot, key).map_or_else(
            || number_or(size, side, 0.) / 2.,
            |n| n.number().unwrap_or(f64::NAN),
        )
    };
    let [[x, y], [tx, ty]] = ["topLeft", "translation"].map(|key| pair_or(layer, key, 0.));
    let mut steps = vec![transform(placement(
        number_or(layer, "rotation", 0.),
        pair_or(layer, "scale", 1.),
        [half("x", "width"), half("y", "height")],
        [x + tx, y + ty],
    ))];
    steps.extend(clipped.map(|s| clip(s, Rule::Nonzero)));
    steps.extend(layered(
        Layer::new(number_or(layer, "alpha", 1.), blend).filtered(filters),
        convert(facts)?,
    ));
    Ok(scope(steps))
}

enum Edge {
    Corners(Option<V>),
    Path(Vec<S>, Rule),
}
struct Outline {
    rect: Rect,
    edge: Edge,
}
impl Outline {
    fn read(v: &V) -> Read<Self> {
        if !flag(v, "rect") {
            return unmodeled("the outline of the shadow was not recorded");
        }
        let edge = match text(v, "kind").unwrap_or_default() {
            "rectangle" => Edge::Corners(None),
            "rounded" => {
                let all = list(v, "radii").unwrap_or_default();
                let size = |r: &V| [number(r, "x"), number(r, "y")];
                let Some(first) = all
                    .first()
                    .filter(|first| all.iter().skip(1).all(|r| size(r) == size(first)))
                else {
                    return unmodeled("a shadow of corners of different sizes is not modeled");
                };
                if size(first).iter().any(|n| n.is_nan()) {
                    return invalid("a corner was not recorded");
                }
                Edge::Corners(Some(record([("radii", V::List(vec![first.clone()]))])))
            }
            _ => {
                let (segments, rule) = shape::path(part(v, "path"), false)?;
                Edge::Path(segments, rule)
            }
        };
        Ok(Self {
            rect: edges(part(v, "rect")),
            edge,
        })
    }
    /// The outline moved out or in by the spread, in opaque black.
    fn spread(&self, by: f64) -> Read<Steps> {
        let black = DrawPaint {
            source: black(),
            opacity: 1.,
            blend: DrawBlend::SourceOver,
            shadow: None,
            antialias: true,
            dither: false,
        };
        let to = grown(self.rect, by, [0.; 2]);
        let (path, rule) = match &self.edge {
            Edge::Corners(radii) => {
                return Ok(vec![fill(rounded(to, radii)?, black, Rule::Nonzero)]);
            }
            Edge::Path(path, rule) => (path, *rule),
        };
        let shape = fill(path.clone(), black.clone(), rule);
        if by == 0. {
            return Ok(vec![shape]);
        }
        let blend = if by > 0. {
            DrawBlend::SourceOver
        } else {
            DrawBlend::DestinationOut
        };
        let band = C::Stroke {
            path: DrawPath {
                segments: path.clone(),
            },
            paint: DrawPaint { blend, ..black },
            stroke: DrawStroke {
                width: 2. * by.abs(),
                cap: DrawLineCap::Butt,
                join: DrawLineJoin::Miter,
                miter_limit: 4.,
                dash: vec![],
                dash_offset: 0.,
            },
        };
        Ok(vec![
            clip(to.outline(None), Rule::Nonzero),
            shape,
            band.into(),
        ])
    }
}
fn rounded(to: Rect, radii: &Option<V>) -> Read<Vec<S>> {
    let radii = radii.as_ref().map(|r| corners(to, r)).transpose()?;
    Ok(to.outline(radii))
}

/// The steps of a shadow painter; `inner` for the shadow inside the shape.
pub fn shadow(v: &V, inner: bool) -> Read<Steps> {
    let shadow = part(v, "shadow");
    let outline = Outline::read(part(v, "outline"))?;
    let paint = checked(&without(&without(shadow, "antialias"), "dither"))?;
    let radius = number_or(shadow, "radius", 0.);
    let deviation = blur_sigma(radius);
    let [x, y] = pair_or(shadow, "offset", 0.);
    let by = number_or(shadow, "spread", 0.);
    let whole = match &outline.edge {
        _ if !inner => {
            let reach = grown(outline.rect, by + radius, [x, y]);
            clip(reach.outline(None), Rule::Nonzero)
        }
        Edge::Path(path, rule) => clip(path.clone(), *rule),
        Edge::Corners(radii) => clip(rounded(outline.rect, radii)?, Rule::Nonzero),
    };
    let filter = if inner {
        Some(DrawFilter::Shadow {
            color: "#000000ff".into(),
            std_deviation: deviation,
            dx: 0.,
            dy: 0.,
            above: false,
            only: true,
            inverted: true,
        })
    } else {
        (deviation != 0.).then(|| blur(deviation, deviation))
    };
    let mut shape = vec![moved(x, y)];
    shape.extend(outline.spread(if inner { -by } else { by })?);
    let (opacity, blend) = (paint.opacity, paint.blend);
    let mut steps = layered(
        Layer::plain().filtered(filter.map(Local::from)),
        scope(shape),
    );
    // The shadow's color or brush in place of the black of what is drawn before it.
    steps.push(Step::Whole {
        paint: DrawPaint {
            opacity: 1.,
            blend: DrawBlend::SourceIn,
            ..paint
        },
        fill_rule: Rule::Nonzero,
    });
    let mut out = vec![whole];
    out.extend(layered(Layer::new(opacity, blend), steps));
    Ok(scope(out))
}
