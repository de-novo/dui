//! What a recorded paint puts on the pixels. A picture is an archive asset, a child
//! of the element, a recorded drawing of its own or an atlas of such pictures.
use super::read::*;
use super::space::{Size, Step, Steps, fill, reported, unsupported};
use super::{effects, filters};
use crate::FactValue as V;
use crate::drawing::swift_mesh;
use crate::foundation::color::color;
use dui_core::source_model::{
    DrawColorSpace, DrawCommand as C, DrawFillRule, DrawImagePaint, DrawImageSource,
    DrawInterpolation, DrawMesh, DrawPaint, DrawPaintSource as Source, DrawPath, DrawSegment as S,
    DrawSpread, DrawStop, DrawStroke, DrawTile,
};
use serde::de::DeserializeOwned;

/// The model's name of a tile mode of Compose, Flutter and Skia.
pub fn tile<T: DeserializeOwned>(mode: &str) -> Option<T> {
    named(match mode {
        "clamp" => "pad",
        "repeated" => "repeat",
        "mirror" => "reflect",
        "decal" => "decal",
        _ => return None,
    })
}

fn stops(shader: &V) -> Option<Vec<DrawStop>> {
    let colors = list(shader, "colors")?
        .iter()
        .map(color)
        .collect::<Option<Vec<_>>>()?;
    let last = colors.len().checked_sub(1).filter(|n| *n > 0)? as f64;
    let at: Vec<f64> = match given(shader, "stops") {
        Some(v) => items(v)?
            .iter()
            .map(|n| n.number().unwrap_or(f64::NAN))
            .collect(),
        None => (0..colors.len()).map(|k| k as f64 / last).collect(),
    };
    (at.len() == colors.len()).then(|| {
        at.into_iter()
            .zip(colors)
            .map(|(offset, color)| DrawStop { offset, color })
            .collect()
    })
}

fn gradient(shader: &V, kind: &str) -> Read<Source> {
    let Some(stops) = stops(shader) else {
        return unmodeled("its gradient colors and stops do not match");
    };
    // SwiftUI says in its options what the tile mode says elsewhere.
    let mode = given(shader, "tileMode").map_or_else(
        || {
            if has_option(shader, "mirror") {
                "mirror".into()
            } else if has_option(shader, "repeat") {
                "repeated".into()
            } else {
                "clamp".into()
            }
        },
        |v| said(Some(v)),
    );
    let Some(spread) = tile::<DrawSpread>(&mode) else {
        return unmodeled(format!("the {mode} tile mode of a gradient is not modeled"));
    };
    if kind == "sweep" && spread != DrawSpread::Pad {
        return unmodeled("a sweep gradient that repeats is not modeled");
    }
    let color_space = if has_option(shader, "linearColor") {
        DrawColorSpace::SrgbLinear
    } else {
        DrawColorSpace::Srgb
    };
    if kind == "linear" {
        let (from, to) = (part(shader, "from"), part(shader, "to"));
        return Ok(Source::LinearGradient {
            x0: number(from, "x"),
            y0: number(from, "y"),
            x1: number(to, "x"),
            y1: number(to, "y"),
            stops,
            spread,
            color_space,
        });
    }
    let center = part(shader, "center");
    let (x, y) = (number(center, "x"), number(center, "y"));
    Ok(if kind == "radial" {
        Source::RadialGradient {
            x0: x,
            y0: y,
            r0: number_or(shader, "startRadius", 0.),
            x1: x,
            y1: y,
            r1: number(shader, "radius"),
            stops,
            spread,
            color_space,
        }
    } else {
        Source::ConicGradient {
            angle: number_or(shader, "angle", 0.),
            x,
            y,
            stops,
            color_space,
        }
    })
}

pub fn quality(v: &V) -> Read<DrawInterpolation> {
    let name = v.field("filterQuality");
    if name.is_none() {
        return Ok(DrawInterpolation::Low);
    }
    match name.and_then(V::text) {
        Some("none") => Ok(DrawInterpolation::None),
        Some("low") => Ok(DrawInterpolation::Low),
        Some("medium") => Ok(DrawInterpolation::Medium),
        Some("high") => Ok(DrawInterpolation::High),
        Some(_) | None => unmodeled(format!("the filter quality {} is not modeled", said(name))),
    }
}

/// A recorded drawing inside another.
fn nested(v: &V, source: Option<&str>) -> Read<DrawImageSource> {
    let size = Size {
        width: number(v, "width"),
        height: number(v, "height"),
    };
    let facts = list(v, "facts").unwrap_or_default();
    let drawing = super::convert(facts, size, source).map_err(Halt::Invalid)?;
    Ok(DrawImageSource::Drawing {
        drawing: Box::new(drawing),
        pixels_per_unit: None,
    })
}

pub fn picture(v: &V) -> Read<DrawImageSource> {
    if let Some(asset) = text(v, "asset") {
        return Ok(DrawImageSource::Asset {
            asset: asset.into(),
            execution: None,
        });
    }
    if let Some(element) = text(v, "element") {
        return Ok(DrawImageSource::Element {
            element: element.into(),
        });
    }
    if flag(v, "drawing") {
        let own = part(v, "drawing");
        let mut image = nested(own, text(own, "source"))?;
        if flag(own, "pixelsPerUnit")
            && let DrawImageSource::Drawing {
                pixels_per_unit, ..
            } = &mut image
        {
            *pixels_per_unit = Some(number(own, "pixelsPerUnit"))
        }
        return Ok(image);
    }
    if flag(v, "atlas") {
        // Every sprite where it was packed. One added as an image fills its bounds;
        // one added by its drawing is that drawing at the scale of its bounds.
        let atlas = part(v, "atlas");
        let sprites = list(atlas, "sprites").unwrap_or_default();
        let facts = sprites
            .iter()
            .map(|s| record([("path", word("dui.picture")), ("value", s.clone())]))
            .collect();
        return nested(&with(atlas, [("facts", V::List(facts))]), Some("Compose"));
    }
    unmodeled("the picture was not recorded")
}

fn image_shader(shader: &V) -> Read<Source> {
    let image = picture(part(shader, "image"))?;
    let mode = |key| {
        tile::<DrawTile>(text_or(shader, key, "clamp"))
            .map_or_else(|| unmodeled("the tile mode of an image is not modeled"), Ok)
    };
    let (tile_x, tile_y) = (mode("tileX")?, mode("tileY")?);
    Ok(Source::Image(Box::new(DrawImagePaint {
        image,
        x: 0.,
        y: 0.,
        width: None,
        height: None,
        pixels_per_unit: 1.,
        source_rect: None,
        interpolation: quality(shader)?,
        matrix: if flag(shader, "matrix") {
            Some(numbers(part(shader, "matrix"))?)
        } else {
            None
        },
        tile_x,
        tile_y,
    })))
}

/// SwiftUI's tiled image. Measured on macOS 26 (docs/en/source-model.md, Drawings): the
/// origin is where the corner of the whole image would lie in the drawing, and the part
/// that is tiled keeps its own place in it.
fn tiled_image(shader: &V) -> Read<Source> {
    let given_image = part(shader, "image");
    let image = picture(given_image)?;
    if !flag(given_image, "size") {
        return unmodeled("the size of a tiled image was not recorded");
    }
    let size = part(given_image, "size");
    let (w, h) = (number(size, "width"), number(size, "height"));
    let unit = given(shader, "unitRect").map_or(sized(1., 1.), edges);
    let [left, top, wide, high] = place(unit);
    let scale = number_or(shader, "scale", 1.);
    let pixels = number_or(given_image, "scale", 1.);
    let [x, y] = pair_or(shader, "origin", 0.);
    let (width, height) = (wide * w, high * h);
    Ok(Source::Image(Box::new(DrawImagePaint {
        image,
        x: x + left * w * scale,
        y: y + top * h * scale,
        width: Some(width * scale),
        height: Some(height * scale),
        pixels_per_unit: 1.,
        source_rect: Some([
            left * w * pixels,
            top * h * pixels,
            width * pixels,
            height * pixels,
        ]),
        matrix: None,
        tile_x: DrawTile::Repeat,
        tile_y: DrawTile::Repeat,
        interpolation: DrawInterpolation::Low,
    })))
}

/// The triangles of a `drawVertices` call as a paint.
fn triangles(shader: &V) -> Read<Source> {
    let all = |key| list(shader, key).unwrap_or_default().iter();
    let index = |n: &f64| n.fract() == 0. && *n >= 0. && *n <= f64::from(u32::MAX);
    Ok(Source::Mesh(Box::new(DrawMesh {
        points: all("points").map(numbers).collect::<Read<_>>()?,
        colors: all("colors").map(ink).collect::<Read<_>>()?,
        triangles: all("triangles")
            .map(|t| {
                let t = numbers::<3>(t)?;
                if t.iter().all(index) {
                    Ok(t.map(|n| n as u32))
                } else {
                    invalid("a triangle names its points by index")
                }
            })
            .collect::<Read<_>>()?,
    })))
}

fn source(paint: &V) -> Read<Source> {
    if !flag(paint, "shader") {
        let black = V::List([0., 0., 0., 255.].map(num).into());
        let own = given(paint, "color").unwrap_or(&black);
        return color(own).map_or_else(
            || unmodeled("its color is not a recorded color"),
            |color| Ok(Source::Color { color }),
        );
    }
    let shader = part(paint, "shader");
    let kind = shader.field("kind");
    match kind.and_then(V::text).unwrap_or_default() {
        kind @ ("linear" | "radial" | "sweep") => gradient(shader, kind),
        "image" => image_shader(shader),
        "tiledImage" => tiled_image(shader),
        "mesh" => {
            let mesh = swift_mesh::mesh(&shader.to_json(), true)
                .map_err(|reason| Halt::Unmodeled(reason.into()))?;
            serde_json::from_value(mesh).map_err(|e| Halt::Invalid(e.to_string()))
        }
        "triangles" => triangles(shader),
        "backdrop" => Ok(Source::Backdrop),
        "composite" => {
            let name = said(shader.field("blend"));
            let Some(blend) = named(&name) else {
                return unmodeled(format!("the blend {name} is not modeled"));
            };
            let of = |key| source(&record([("shader", part(shader, key).clone())])).map(Box::new);
            Ok(Source::Composite {
                destination: of("dst")?,
                source: of("src")?,
                blend,
            })
        }
        _ => unmodeled(format!("the shader {} is not modeled", said(kind))),
    }
}

/// The model paint of a recorded paint.
pub fn model(paint: &V) -> Read<DrawPaint> {
    Ok(DrawPaint {
        source: source(paint)?,
        opacity: number_or(paint, "alpha", 1.),
        blend: choice(paint, "blend", "source-over")?,
        shadow: None,
        antialias: paint.field("antialias") != Some(&V::Bool(false)),
        dither: flag(paint, "dither"),
    })
}
/// The same, with a blend the model lacks reported before anything else.
pub fn checked(paint: &V) -> Read<DrawPaint> {
    blend(paint, "blend")?;
    model(paint)
}

/// How a recorded paint strokes.
pub fn stroke(paint: &V) -> Read<DrawStroke> {
    let dash = part(paint, "dash");
    let intervals = match dash.field("intervals") {
        None => &[][..],
        Some(v) => {
            items(v).map_or_else(|| invalid("the intervals of a dash were not recorded"), Ok)?
        }
    };
    Ok(DrawStroke {
        width: number_or(paint, "strokeWidth", 0.),
        cap: choice(paint, "cap", "butt")?,
        join: choice(paint, "join", "miter")?,
        miter_limit: number_or(paint, "miter", 4.),
        dash: intervals
            .iter()
            .map(|n| n.number().unwrap_or(f64::NAN))
            .collect(),
        dash_offset: number_or(dash, "phase", 0.),
    })
}

/// The steps that paint `segments` with `paint`, by its style. `line` for a shape that is
/// stroked whatever the style says.
pub fn painted(segments: Vec<S>, paint: &V, fill_rule: DrawFillRule, line: bool) -> Read<Steps> {
    if flag(paint, "pathEffect") {
        let made = match effects::made(segments, part(paint, "pathEffect")) {
            Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("pathEffect", reason)]),
            made => made?,
        };
        let mut rest = without(paint, "pathEffect");
        if let Some(dash) = made.dash {
            rest = with(&rest, [("dash", dash)])
        }
        if made.filled {
            rest = with(&rest, [("style", word("fill"))])
        }
        let line = line && !made.filled;
        return painted(made.segments, &rest, DrawFillRule::Nonzero, line);
    }
    let style = if line {
        "stroke"
    } else {
        text_or(paint, "style", "fill")
    };
    let stroked = matches!(style, "stroke" | "fillAndStroke");
    let stroke = stroked.then(|| stroke(paint)).transpose()?;
    let shape = |paint: DrawPaint| {
        let mut out = vec![];
        if matches!(style, "fill" | "fillAndStroke") {
            out.push(fill(segments.clone(), paint.clone(), fill_rule))
        }
        if let Some(stroke) = &stroke {
            let path = DrawPath {
                segments: segments.clone(),
            };
            out.push(Step::from(C::Stroke {
                path,
                paint,
                stroke: stroke.clone(),
            }))
        }
        out
    };
    let look = match checked(paint) {
        Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("paint", reason)]),
        look => look?,
    };
    if flag(paint, "maskFilter") {
        return reported(
            "maskFilter",
            filters::masked(part(paint, "maskFilter"), &look, &shape),
        );
    }
    Ok(shape(look))
}
/// A filled rectangle or other shape by the nonzero rule.
pub fn filled(segments: Vec<S>, paint: &V) -> Read<Steps> {
    painted(segments, paint, DrawFillRule::Nonzero, false)
}
