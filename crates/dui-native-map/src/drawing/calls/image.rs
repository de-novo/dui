//! Pictures drawn by a call: Compose `drawImage` and `drawImageRect` and its particles, UIKit
//! `UIImage.draw` and `drawAsPattern(in:)`, and SwiftUI's `draw` of an image or a symbol.
use super::paint::{filled, model, picture, quality};
use super::read::*;
use super::space::*;
use crate::FactValue as V;
use crate::drawing::shapes::Rect;
use dui_core::source_model::{
    DrawBlend, DrawCommand as C, DrawFillRule, DrawImagePaint, DrawPaint,
    DrawPaintSource as Source, DrawTile,
};

/// Where a picture stands: its rectangle, or a point and its own size.
struct Place {
    x: f64,
    y: f64,
    size: Option<[f64; 2]>,
    anchor: [f64; 2],
}
fn placed(v: &V) -> Option<Place> {
    if flag(v, "rect") {
        let [x, y, w, h] = place(edges(part(v, "rect")));
        return [x, y, w, h].iter().all(|n| n.is_finite()).then_some(Place {
            x,
            y,
            size: Some([w, h]),
            anchor: [0., 0.],
        });
    }
    let point = part(v, "point");
    let (x, y) = (number(point, "x"), number(point, "y"));
    let size = part(v, "size");
    (x.is_finite() && y.is_finite()).then(|| Place {
        x,
        y,
        size: truth(size).then(|| [number(size, "width"), number(size, "height")]),
        anchor: pair_or(v, "anchor", 0.),
    })
}

/// The steps that draw a picture (Compose `drawImage`, UIKit `UIImage.draw`, SwiftUI
/// `draw` of an image or a symbol).
pub fn image(v: &V) -> Read<Steps> {
    reported("image", drawn(v))
}
fn drawn(v: &V) -> Read<Steps> {
    let image = picture(v)?;
    let Some(at) = placed(v) else {
        return unmodeled("the picture's rectangle or point was not recorded");
    };
    let paint = part(v, "paint");
    let interpolation = quality(paint)?;
    let source_rect = flag(v, "sourceRect").then(|| place(edges(part(v, "sourceRect"))));
    let pixels_per_unit = if flag(v, "scale") {
        number(v, "scale")
    } else {
        1.
    };
    let opacity = number_or(paint, "alpha", 1.);
    let blend: DrawBlend = choice(paint, "blend", "source-over")?;
    if part(v, "style").field("antialiased") == Some(&V::Bool(false)) {
        // Edges that are not smoothed: the picture's rectangle filled with it.
        let Some([w, h]) = at.size else {
            return unmodeled("the size of a picture with hard edges was not recorded");
        };
        let (x, y) = (at.x - at.anchor[0] * w, at.y - at.anchor[1] * h);
        let source = Source::Image(Box::new(DrawImagePaint {
            image,
            x,
            y,
            width: Some(w),
            height: Some(h),
            pixels_per_unit,
            source_rect,
            matrix: None,
            tile_x: DrawTile::Pad,
            tile_y: DrawTile::Pad,
            interpolation,
        }));
        let box_ = Rect {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let paint = DrawPaint {
            source,
            opacity,
            blend,
            shadow: None,
            antialias: false,
            dither: false,
        };
        return Ok(vec![fill(box_.outline(None), paint, DrawFillRule::Nonzero)]);
    }
    let draw = |opacity, blend| {
        Step::from(C::Image {
            image: image.clone(),
            x: at.x,
            y: at.y,
            width: at.size.map(|s| s[0]),
            height: at.size.map(|s| s[1]),
            anchor: at.anchor,
            pixels_per_unit,
            source_rect,
            interpolation,
            opacity,
            blend,
        })
    };
    if !flag(v, "shading") {
        return Ok(vec![draw(opacity, blend)]);
    }
    // The picture's alpha in the colors of the shading.
    let shading = with(part(v, "shading"), [("blend", word("source-in"))]);
    let steps = model(&shading).map(|paint| {
        let ink = Step::Whole {
            paint,
            fill_rule: DrawFillRule::Nonzero,
        };
        layered(
            Layer::new(opacity, blend),
            vec![draw(1., DrawBlend::SourceOver), ink],
        )
    });
    reported("paint", steps)
}

/// A rectangle filled with copies of a picture (UIKit `drawAsPattern(in:)`). Measured under
/// Mac Catalyst (rules/controls/measured/uikit-drawing.v1.json): the copies start at the
/// origin of the context, not of the rectangle, and no transform moves or scales them.
pub fn pattern(v: &V) -> Read<Steps> {
    let paint = part(v, "paint");
    let shader = record([("kind", word("tiledImage")), ("image", v.clone())]);
    let steps = model(&with(paint, [("shader", shader)])).map(|made| {
        scope(vec![
            clip(rect(part(v, "rect")).outline(None), DrawFillRule::Nonzero),
            C::SetTransform { matrix: IDENTITY }.into(),
            Step::Whole {
                paint: DrawPaint {
                    antialias: true,
                    dither: false,
                    ..made
                },
                fill_rule: DrawFillRule::Nonzero,
            },
        ])
    });
    reported("paint", steps)
}

const DEGREES: f64 = std::f64::consts::PI / 180.;

/// The particles of a Compose `Modifier.particles` at one moment, as the app's own code
/// has moved them, in the order they were spawned: each a turned sprite of the atlas
/// multiplied by its color. An emitter has spawned as many as its rate gives.
pub fn particles(v: &V) -> Read<Steps> {
    let refuse = |reason: String| Ok(vec![unsupported("particles", reason)]);
    let Some(all) = list(v, "particles") else {
        return refuse(
            "the app's own code moves the particles, and what it made was not recorded".into(),
        );
    };
    let spawned = if flag(v, "emitter") {
        (number(part(v, "emitter"), "particlesPerSecond") * number(v, "seconds")).floor()
    } else {
        all.len() as f64
    };
    let most = v.field("maxParticles").map_or(f64::INFINITY, |n| {
        if *n == V::Null {
            0.
        } else {
            n.number().unwrap_or(f64::NAN)
        }
    });
    if spawned.is_nan() || most.is_nan() || spawned.min(most) == f64::NEG_INFINITY {
        return refuse("the rate or the time of the emitter was not recorded".into());
    }
    let count = (all.len() as f64).min(spawned).min(most);
    // A negative count leaves out that many from the end.
    let count = if count < 0. {
        all.len().saturating_sub(count.trunc().abs() as usize)
    } else {
        count as usize
    };
    let atlas = part(v, "atlas");
    let sprites = list(atlas, "sprites").unwrap_or_default();
    let mut out = vec![];
    for one in &all[..count] {
        let index = one.field("spriteIndex");
        let at = index.map_or(0., |n| n.number().unwrap_or(f64::NAN));
        let sprite = (at >= 0. && at.fract() == 0.)
            .then(|| sprites.get(at as usize))
            .flatten();
        let Some(sprite) = sprite.filter(|s| truth(s)) else {
            let name = index.map_or_else(|| "0".into(), |v| said(Some(v)));
            out.extend(refuse(format!("the atlas has no sprite {name}"))?);
            continue;
        };
        let or = |key, default| {
            one.field(key)
                .map_or(default, |n| n.number().unwrap_or(f64::NAN))
        };
        let (x, y) = (number(one, "centerX"), number(one, "centerY"));
        let (w, h) = (number(one, "width"), number(one, "height"));
        let (angle, alpha) = (or("rotationDegrees", 0.), or("alpha", 1.));
        if ![x, y, w, h, angle, alpha].iter().all(|n| n.is_finite()) {
            out.extend(refuse(
                "the place or the size of a particle was not recorded".into(),
            )?);
            continue;
        }
        let (sin, cos) = (angle * DEGREES).sin_cos();
        let own = [
            ("left", num(-w / 2.)),
            ("top", num(-h / 2.)),
            ("right", num(w / 2.)),
            ("bottom", num(h / 2.)),
        ];
        let own = record(own);
        let tint = one
            .field("color")
            .filter(|c| !c.text().is_some_and(|c| c.eq_ignore_ascii_case("#ffffff")));
        let mut steps = image(&record([
            ("atlas", atlas.clone()),
            ("sourceRect", part(sprite, "rect").clone()),
            ("rect", own.clone()),
        ]))?;
        if let Some(color) = tint {
            let paint = record([("color", color.clone()), ("blend", word("modulate"))]);
            steps.extend(filled(rect(&own).outline(None), &paint)?);
        }
        let layer = Layer::new(alpha, choice(v, "blend", "source-over")?);
        let mut turned = vec![transform([cos, sin, -sin, cos, x, y])];
        turned.extend(layered(layer, steps));
        out.extend(scope(turned));
    }
    Ok(out)
}
