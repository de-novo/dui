//! Recorded drawing calls of a native element as the model's `drawing`
//! (docs/en/source-model.md, Drawings). A recorder writes one fact per call, in call order:
//!   { platform, path, value }
//! `path` is the API symbol; `rules/input/drawing.v1.json` names the operation it performs
//! and the platform's conventions (angle unit, a blend mode of its own). `value` holds the
//! call's arguments in the element's top-left, y-down space, in the drawing's units:
//!   rect      { left, top, right, bottom }            point { x, y }
//!   color     [r, g, b, a] (0-255) or "#rrggbb[aa]"
//!   paint     { color, alpha, style: fill|stroke|fillAndStroke, strokeWidth, cap, join,
//!               miter, dash: { intervals, phase }, pathEffect, maskFilter, blend, shader,
//!               antialias, dither }
//!   path      { fillType: nonzero|evenodd, segments: [{ op, ... }] | data: "<SVG path>" }
//!             or a path computed from others (`shape`)
//! Scopes (`withSave`, `withTransform`, SwiftUI context copies, layer closures) are written
//! as the facts `save` and `restore` around their calls. A call or value the model cannot
//! express becomes an `unsupported` command with its name.
pub mod bitmap;
mod bounded;
mod check;
mod context;
mod effects;
mod filters;
mod image;
mod layer;
mod paint;
mod points;
mod project;
mod read;
mod shape;
mod space;
mod text;
mod vector;

pub use space::Size;

use crate::FactValue as V;
use crate::drawing::shapes::{Rect, radians};
use dui_core::source_model::{
    DrawBlend, DrawColorSpace, DrawFillRule as Rule, DrawFilter, DrawSegment as S, Drawing,
    DrawingSource as Source,
};
use paint::{filled, painted};
use read::*;
use serde::Deserialize;
use shape::{Shape, shape};
use space::*;
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::LazyLock;

/// The operation of an API, and its conventions.
#[derive(Clone, Default, Deserialize)]
struct Operation {
    op: String,
    angles: Option<String>,
    blend: Option<String>,
}
#[derive(Deserialize)]
struct Entry {
    input: String,
    #[serde(flatten)]
    rule: Operation,
}
#[derive(Deserialize)]
struct Rules {
    entries: Vec<Entry>,
}
static RULES: LazyLock<BTreeMap<String, Operation>> = LazyLock::new(|| {
    let text = include_str!("../../../../../rules/input/drawing.v1.json");
    let rules: Rules = serde_json::from_str(text).unwrap_or(Rules { entries: vec![] });
    let named = rules.entries.into_iter().map(|e| (e.input, e.rule));
    // Facts a recorder writes that no single API names: the scopes around calls, and a
    // picture that is part of another.
    let own = [
        ("save", "save"),
        ("restore", "restore"),
        ("dui.picture", "image"),
    ]
    .map(|(input, op)| {
        let op = op.to_owned();
        (
            input.to_owned(),
            Operation {
                op,
                ..Operation::default()
            },
        )
    });
    named.chain(own).collect()
});

/// The API symbol without Kotlin's mangled overload suffix and `$default`.
pub fn symbol(path: &str) -> &str {
    let path = path.strip_suffix("$default").unwrap_or(path);
    let mangled = |rest: &str| {
        (4..=10).contains(&rest.len())
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    path.match_indices('-')
        .find(|(at, _)| mangled(&path[at + 1..]))
        .map_or(path, |(at, _)| &path[..at])
}

struct Call<'a> {
    platform: Option<&'a str>,
    path: &'a str,
    value: &'a V,
}
impl<'a> Call<'a> {
    fn read(fact: &'a V) -> Read<Self> {
        let Some(path) = text(fact, "path") else {
            return invalid("a drawing fact names its API");
        };
        Ok(Self {
            platform: text(fact, "platform"),
            path,
            value: part(fact, "value"),
        })
    }
    fn named(&self) -> Option<&'static Operation> {
        let platform = self.platform.unwrap_or("undefined");
        RULES.get(&format!("{platform}/{}", symbol(self.path)))
    }
    fn rule(&self) -> Option<&'static Operation> {
        self.named().or_else(|| RULES.get(self.path))
    }
}

/// The operation that an API performs, or none when it has no drawing rule.
pub fn operation(platform: &str, path: &str) -> Option<&'static str> {
    let call = Call {
        platform: Some(platform),
        path,
        value: &NOTHING,
    };
    call.rule().map(|rule| rule.op.as_str())
}

/// The API family that recorded the calls, from the platform and the first symbol.
fn source_of(platform: Option<&str>, path: &str) -> Source {
    if path.starts_with("SwiftUICore.") {
        return Source::SwiftuiGraphicsContext;
    }
    match platform.unwrap_or_default() {
        "Compose" => Source::ComposeDrawScope,
        "Android" => Source::AndroidCanvas,
        "Flutter" => Source::FlutterCanvas,
        "GTK" => Source::GtkSnapshot,
        "WinUI" => Source::Win2d,
        _ => Source::CoreGraphics,
    }
}

fn pivoted(matrix: Matrix, v: &V) -> Steps {
    let [x, y] = pair_or(v, "pivot", 0.);
    vec![moved(x, y), transform(matrix), moved(-x, -y)]
}

/// The conversion of one list of calls. `scopes` holds what closes each open scope, the
/// first of them the drawing's own.
struct Converter {
    size: Size,
    scopes: Vec<Steps>,
}

/// The steps of recorded calls, with every scope left open closed at the end.
fn calls(facts: &[V], size: Size) -> Read<Steps> {
    let mut converter = Converter {
        size,
        scopes: vec![vec![]],
    };
    let mut out = vec![];
    for fact in facts {
        let call = Call::read(fact)?;
        out.extend(match call.rule() {
            Some(rule) => converter.steps(&rule.op, call.value, rule)?,
            None => vec![unsupported(
                symbol(call.path),
                "this API has no drawing rule",
            )],
        })
    }
    out.extend(converter.scopes.into_iter().rev().flatten());
    Ok(out)
}

impl Converter {
    fn steps(&mut self, op: &str, v: &V, rule: &Operation) -> Read<Steps> {
        let degrees = rule.angles.as_deref() == Some("degrees");
        let named = |steps| reported(op, steps);
        let size = self.size;
        let convert = |facts: &[V]| calls(facts, size);
        match op {
            "save" => {
                self.scopes.push(vec![restore()]);
                Ok(vec![save()])
            }
            "saveLayer" => {
                self.scopes.push(vec![end(), restore()]);
                layer::saved(v)
            }
            "restore" => Ok(if self.scopes.len() > 1 {
                self.scopes.pop().unwrap_or_default()
            } else {
                vec![]
            }),
            "addFilter" => named(filters::added(v)),
            "dropShadow" => reported("shadow", layer::shadow(v, false)),
            "innerShadow" => reported("shadow", layer::shadow(v, true)),
            // Read as a property of the whole drawing (`convert`).
            "colorMode" if flag(v, "holdsContent") => Ok(vec![content()]),
            "colorMode" | "contentsFormat" => Ok(vec![]),

            "translate" => Ok(vec![moved(number(v, "x"), number(v, "y"))]),
            "inset" => Ok(vec![moved(
                number_or(v, "left", 0.),
                number_or(v, "top", 0.),
            )]),
            "scale" => {
                let x = number(v, "x");
                Ok(pivoted([x, 0., 0., number_or(v, "y", x), 0., 0.], v))
            }
            "rotate" => {
                let (sin, cos) = radians(number(v, "angle"), degrees).sin_cos();
                Ok(pivoted([cos, sin, -sin, cos, 0., 0.], v))
            }
            "skew" => {
                // Android takes the tangents; Compose takes angles.
                let factor = |key| {
                    let n = number(v, key);
                    if rule.angles.is_some() {
                        radians(n, degrees).tan()
                    } else {
                        n
                    }
                };
                Ok(vec![transform([1., factor("y"), factor("x"), 1., 0., 0.])])
            }
            "concat" => named(self.concat(v)),

            "clipToLayer" => Ok(vec![Step::Mask {
                steps: convert(list(v, "facts").unwrap_or_default())?,
                opacity: number_or(v, "opacity", 1.),
                inverse: has_option(v, "inverse"),
            }]),
            "clipRect" | "clipPath" => named(clipped(op, v, degrees)),

            "content" => Ok(vec![content()]),
            "background" => {
                let mut out = named(inside(v, &convert))?;
                out.push(Step::Content(Unless::Later));
                Ok(out)
            }
            "foreground" => {
                let mut out = vec![Step::Content(Unless::Before)];
                out.extend(named(inside(v, &convert))?);
                Ok(out)
            }
            "calls" => named(inside(v, &convert)),
            "contentMask" => {
                let blend = given(v, "blend").cloned();
                let paint = record([
                    ("shader", part(v, "shader").clone()),
                    ("blend", blend.unwrap_or_else(|| word("modulate"))),
                ]);
                let mut steps = vec![content()];
                steps.extend(filled(rect(part(v, "rect")).outline(None), &paint)?);
                Ok(layered(Layer::plain(), steps))
            }
            "drawLayer" => named(layer::replayed(v, &convert)),

            "points" => points::drawn(v).map(bounded::bounded),
            "vertices" => points::vertices(v).map(bounded::bounded),
            "vectorImage" => named(vector::drawn(v, degrees)).map(bounded::bounded),
            // SwiftUI draws a `Text` and an image with the same `draw(_:in:)`.
            "image" if text(v, "text").is_some() => text::block(v).map(bounded::bounded),
            "image" => image::image(v).map(bounded::bounded),
            "particles" => image::particles(v).map(bounded::bounded),
            "pattern" => image::pattern(v).map(bounded::bounded),
            "text" => text::line(v).map(bounded::bounded),
            "textBox" => text::block(v).map(bounded::bounded),
            "glyphs" => text::glyphs(v).map(bounded::bounded),

            _ => {
                // The call itself can name the blend.
                let own = rule.blend.as_deref().map(|blend| {
                    let paint = with(part(v, "paint"), [("blend", word(blend))]);
                    with(v, [("paint", paint)])
                });
                let v = own.as_ref().unwrap_or(v);
                if op == "outline" {
                    let outline = part(v, "outline");
                    let kind = match text(outline, "kind").unwrap_or_default() {
                        "rectangle" => "rect",
                        "rounded" => "roundRect",
                        "generic" => "path",
                        _ => {
                            let reason = "the outline kind was not recorded";
                            return Ok(vec![unsupported(op, reason)]);
                        }
                    };
                    let shape = with(outline, [("paint", part(v, "paint").clone())]);
                    return drawn(kind, &shape, degrees, size).map(bounded::bounded);
                }
                drawn(op, v, degrees, size).map(bounded::bounded)
            }
        }
    }

    fn concat(&mut self, v: &V) -> Read<Steps> {
        let Some(matrix) = project::flat(part(v, "matrix")) else {
            return unmodeled("the matrix was not recorded");
        };
        if let Some(plain) = project::affine(matrix) {
            return Ok(vec![transform(plain)]);
        }
        // What follows in this scope is a layer seen through the matrix.
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(0, end())
        }
        let mut layer = Layer::plain();
        layer.projection = Some(matrix);
        Ok(vec![layer.into()])
    }
}

fn clipped(op: &str, v: &V, degrees: bool) -> Read<Steps> {
    // Android's ClipOp.Difference and SwiftUI's inverse option keep the outside.
    let kind = text_or(v, "op", "intersect");
    let inverse = kind == "difference" || has_option(v, "inverse");
    if !inverse && kind != "intersect" {
        return unmodeled(format!("the clip operation {kind} is not modeled"));
    }
    let shape = if op == "clipRect" {
        Shape::plain(rect(part(v, "rect")).outline(None), Rule::Nonzero)
    } else {
        shape(part(v, "path"), degrees)?
    };
    if inverse {
        Ok(shape.outsides())
    } else {
        shape.clips()
    }
}

/// Recorded calls of their own, drawn in each of the boxes when there are any.
fn inside(v: &V, convert: &dyn Fn(&[V]) -> Read<Steps>) -> Read<Steps> {
    let Some(facts) = list(v, "facts") else {
        return unmodeled("the calls inside it were not recorded");
    };
    if !flag(v, "bounds") {
        return convert(facts).map(scope);
    }
    let lines = list(v, "lines").unwrap_or_default();
    let mut out = vec![];
    for (line, box_) in list(v, "bounds").unwrap_or_default().iter().enumerate() {
        let own = lines.get(line).and_then(items).unwrap_or(facts);
        let mut steps = vec![moved(number(box_, "left"), number(box_, "top"))];
        steps.extend(convert(own)?);
        out.extend(scope(steps));
    }
    Ok(out)
}

/// The steps of a call that paints one shape.
fn drawn(op: &str, v: &V, degrees: bool, size: Size) -> Read<Steps> {
    let paint = part(v, "paint");
    let own = part(v, "rect");
    let ellipse = |r: Rect| filled(vec![r.arc(0., TAU), S::Close], paint);
    match op {
        "rect" => filled(rect(own).outline(None), paint),
        "rectFrame" => {
            // UIKit `UIRectFrame`: a frame inside the rectangle's edge, one point wide where
            // the call names no width, in the current stroke color and blend mode.
            let outer = edges(own);
            let inner = grown(outer, -number_or(v, "width", 1.), [0.; 2]);
            let mut segments = outer.outline(None);
            if inner.right > inner.left && inner.bottom > inner.top {
                segments.extend(inner.outline(None))
            }
            let paint = with(paint, [("style", word("fill"))]);
            painted(segments, &paint, Rule::Evenodd, false)
        }
        "roundRect" => {
            let own = rect(own);
            filled(own.outline(Some(layer::corners(own, v)?)), paint)
        }
        "oval" => ellipse(rect(own)),
        "circle" => {
            let center = part(v, "center");
            let at = Rect {
                left: number(center, "x"),
                top: number(center, "y"),
                right: number(center, "x"),
                bottom: number(center, "y"),
            };
            ellipse(grown(at, number(v, "radius"), [0.; 2]))
        }
        "arc" => {
            let own = rect(own);
            let angle = |key| radians(number(v, key), degrees);
            let arc = own.arc(angle("start"), angle("sweep"));
            let mut segments = vec![arc];
            if flag(v, "useCenter") {
                let center = [(own.left + own.right) / 2., (own.top + own.bottom) / 2.];
                segments.insert(0, start(center));
                segments.push(S::Close)
            } else if text(paint, "style") != Some("stroke") {
                segments.push(S::Close)
            }
            filled(segments, paint)
        }
        "line" => {
            let at = |key| [number(part(v, key), "x"), number(part(v, key), "y")];
            let segments = vec![start(at("from")), line(at("to"))];
            painted(segments, paint, Rule::Nonzero, true)
        }
        "path" | "strokePath" => {
            let stroke = with(paint, [("style", word("stroke"))]);
            let paint = if op == "path" { paint } else { &stroke };
            let path = part(v, "path");
            // The outlines of a part of a text (Compose `fillPathForRange`).
            if flag(path, "textRange") {
                let range = with(part(path, "textRange"), [("paint", paint.clone())]);
                return text::block(&range);
            }
            reported(
                "path",
                shape(path, degrees).and_then(|shape| shape.painted(paint)),
            )
        }
        "color" => {
            let color = given(v, "color").or_else(|| paint.field("color"));
            let ink = with(paint, [("color", color.cloned().unwrap_or(V::Null))]);
            filled(sized(size.width, size.height).outline(None), &ink)
        }
        _ => Ok(vec![unsupported(
            op,
            "this drawing operation is not modeled",
        )]),
    }
}

// What Core Animation keeps of a layer's own drawing (`CALayer.contentsFormat`). Measured by
// scripts/platforms/appkit-pictures.swift: `gray8Uint` keeps the light of each color, weighed
// as in the sRGB primaries under the white of a gray profile (D50), and `RGBA8Uint` and
// `RGBA16Float` keep every color that the facts can name.
const LIGHT: [f64; 5] = [0.22249, 0.7169, 0.06061, 0., 0.];

fn kept_by_format(steps: Steps, calls: &[Call]) -> Steps {
    let format = calls
        .iter()
        .find_map(|c| c.path.split("CALayerContentsFormat.").nth(1))
        .filter(|name| !name.is_empty());
    if format != Some("gray8Uint") {
        return steps;
    }
    let alpha = [0., 0., 0., 1., 0.];
    let mut layer = Layer::new(1., DrawBlend::SourceOver);
    layer.space = DrawColorSpace::SrgbLinear;
    layer.filters = vec![DrawFilter::ColorMatrix {
        values: [LIGHT, LIGHT, LIGHT, alpha].concat(),
    }];
    layered(layer, steps)
}

/// The drawing of an element's recorded calls. `source` is the platform of a drawing whose
/// facts name none.
pub fn convert(facts: &[V], size: Size, source: Option<&str>) -> Result<Drawing, String> {
    drawing(facts, size, source).map_err(|halt| match halt {
        Halt::Unmodeled(reason) | Halt::Invalid(reason) => reason,
    })
}
fn drawing(facts: &[V], size: Size, source: Option<&str>) -> Read<Drawing> {
    let all = facts.iter().map(Call::read).collect::<Read<Vec<_>>>()?;
    let Some(first) = all.iter().find(|c| c.named().is_some()).or(all.first()) else {
        return invalid("Expected recorded drawing facts");
    };
    // What depends on the finished list: the content, the state and the space of steps.
    let steps = context::place_context(context::place_content(calls(facts, size)?))?;
    let steps = filters::place_filters(project::place_projections(steps), size);
    let steps = place_wholes(shape::place_outsides(steps, size), size);
    let mode = all
        .iter()
        .find(|c| c.rule().is_some_and(|rule| rule.op == "colorMode"))
        .and_then(|c| text(c.value, "mode"));
    let drawing = Drawing {
        source: source_of(first.platform.or(source), symbol(first.path)),
        width: size.width,
        height: size.height,
        commands: finished(kept_by_format(steps, &all))?,
        color_space: if matches!(mode, Some("linear" | "extendedLinear")) {
            DrawColorSpace::SrgbLinear
        } else {
            DrawColorSpace::Srgb
        },
        replaces_element: None,
    };
    check::check(&drawing)?;
    Ok(drawing)
}
