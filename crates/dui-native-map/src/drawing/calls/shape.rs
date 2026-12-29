//! Paths computed from other paths: Compose `Path.op`, `reverse` and `PathMeasure`,
//! SwiftUI boolean operations, `trimmedPath` and `strokedPath`, AppKit flattening.
//! Reversing, trimming and flattening change the outline and are computed. The others are
//! painted from their operands, which is exact: a filled combination is its operands in a
//! layer with the Porter-Duff operators that keep or remove the overlap, and a filled
//! stroke outline is the stroke. What that cannot express is reported by name.
use super::paint::painted;
use super::read::*;
use super::space::*;
use crate::FactValue as V;
use crate::drawing::{geometry, shapes};
use dui_core::source_model::{DrawFillRule as Rule, DrawPath, DrawSegment as S};

#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Union,
    Intersect,
    Difference,
    ReverseDifference,
    Xor,
}
impl Operation {
    const ALL: [(&str, Self); 5] = [
        ("union", Self::Union),
        ("intersect", Self::Intersect),
        ("difference", Self::Difference),
        ("reverseDifference", Self::ReverseDifference),
        ("xor", Self::Xor),
    ];
    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, o)| *o == self)
            .map_or("", |(n, _)| *n)
    }
}

#[derive(Clone)]
pub struct Plain {
    pub segments: Vec<S>,
    pub rule: Rule,
    /// Whether a stroke follows this outline.
    strokable: bool,
}
pub enum Shape {
    Plain(Plain),
    Combined(Operation, Box<[Shape; 2]>),
    StrokeOutline(Plain, V),
    CutLines {
        lines: Plain,
        by: Plain,
        inside: bool,
    },
}

/// A recorded path as it is, by the angle unit of the call.
pub fn path(v: &V, degrees: bool) -> Read<(Vec<S>, Rule)> {
    let mut complete = true;
    let read = shapes::trace(v, degrees, |_, _| {
        complete = false;
        true
    });
    match read {
        Err(reason) => unmodeled(reason),
        Ok(_) if !complete => invalid("a rectangle of a path was not recorded"),
        Ok(outline) => Ok((outline.path.segments, outline.fill_rule)),
    }
}

fn even_odd(v: &V) -> Rule {
    if flag(v, "evenOdd") {
        Rule::Evenodd
    } else {
        Rule::Nonzero
    }
}
fn plain(v: &V, degrees: bool, reason: &str) -> Read<Plain> {
    if let Shape::Plain(plain) = shape(v, degrees)? {
        Ok(plain)
    } else {
        unmodeled(reason)
    }
}

pub fn shape(v: &V, degrees: bool) -> Read<Shape> {
    if flag(v, "combine") {
        let v = part(v, "combine");
        let name = said(v.field("operation"));
        let Some((_, operation)) = Operation::ALL.iter().find(|(n, _)| *n == name) else {
            return unmodeled(format!("the path operation {name} is not modeled"));
        };
        let first = shape(part(v, "first"), degrees)?;
        let second = shape(part(v, "second"), degrees)?;
        return Ok(Shape::Combined(*operation, Box::new([first, second])));
    }
    if let Some(key) = ["reverse", "trim", "flatten"]
        .into_iter()
        .find(|key| flag(v, key))
    {
        let own = part(v, key);
        let inner = if key == "reverse" {
            own
        } else {
            part(own, "path")
        };
        let mut plain = plain(
            inner,
            degrees,
            &format!("the {key} of a computed path is not modeled"),
        )?;
        let numbers = match key {
            "trim" => [number_or(own, "from", 0.), number_or(own, "to", 1.)],
            "flatten" => [number_or(own, "flatness", 0.6), 0.],
            _ => [0.; 2],
        };
        if numbers.iter().any(|n| !n.is_finite()) {
            return invalid(format!("the {key} of a path was not recorded"));
        }
        let [a, b] = numbers;
        plain.segments = match key {
            "trim" => geometry::trim(&plain.segments, a, b),
            "flatten" => geometry::flatten(&plain.segments, a),
            _ => geometry::reverse(&plain.segments),
        };
        return Ok(Shape::Plain(plain));
    }
    if flag(v, "strokeOutline") {
        let v = part(v, "strokeOutline");
        let inner = plain(
            part(v, "path"),
            degrees,
            "the stroke outline of a computed path is not modeled",
        )?;
        return Ok(Shape::StrokeOutline(inner, part(v, "stroke").clone()));
    }
    if flag(v, "normalize") {
        let v = part(v, "normalize");
        let inner = plain(
            part(v, "path"),
            degrees,
            "a normalized computed path is not modeled",
        )?;
        return Ok(Shape::Plain(Plain {
            rule: even_odd(v),
            strokable: false,
            ..inner
        }));
    }
    if flag(v, "lineClip") {
        let v = part(v, "lineClip");
        let lines = shape(part(v, "path"), degrees)?;
        let area = shape(part(v, "by"), degrees)?;
        let (Shape::Plain(lines), Shape::Plain(by)) = (lines, area) else {
            return unmodeled("the lines of a computed path are not modeled");
        };
        return Ok(Shape::CutLines {
            lines,
            by: Plain {
                rule: even_odd(v),
                ..by
            },
            inside: v.field("inside") != Some(&V::Bool(false)),
        });
    }
    let (segments, rule) = path(v, degrees)?;
    Ok(Shape::plain(segments, rule))
}

fn opaque(paint: &V, blend: &str) -> V {
    with(paint, [("alpha", num(1.)), ("blend", word(blend))])
}
fn plain_layer(steps: Steps) -> Steps {
    scope(layered(Layer::plain(), steps))
}

impl Shape {
    pub fn plain(segments: Vec<S>, rule: Rule) -> Self {
        Self::Plain(Plain {
            segments,
            rule,
            strokable: true,
        })
    }

    /// The steps that paint the shape.
    pub fn painted(&self, paint: &V) -> Read<Steps> {
        let style = text_or(paint, "style", "fill");
        let stroked = matches!(style, "stroke" | "fillAndStroke");
        let whole = |steps| -> Read<Steps> {
            let layer = Layer::new(
                number_or(paint, "alpha", 1.),
                choice(paint, "blend", "source-over")?,
            );
            Ok(scope(layered(layer, steps)))
        };
        match self {
            Self::Plain(p) if stroked && !p.strokable => {
                unmodeled("the stroke of a normalized path follows an outline that is not computed")
            }
            Self::Plain(p) => painted(p.segments.clone(), paint, p.rule, false),
            Self::StrokeOutline(..) if stroked => {
                unmodeled("the stroke of a stroke outline is not modeled")
            }
            Self::StrokeOutline(p, stroke) => {
                let paint = with(&over(paint, stroke), [("style", word("stroke"))]);
                painted(p.segments.clone(), &paint, Rule::Nonzero, false)
            }
            Self::CutLines { .. } if style != "stroke" => {
                unmodeled("filling the lines of a path inside another is not modeled")
            }
            Self::CutLines { .. } if text_or(paint, "cap", "butt") != "butt" => {
                unmodeled("cut lines with caps other than butt are not modeled")
            }
            Self::CutLines {
                lines,
                by,
                inside: true,
            } => {
                let mut steps = vec![clip(by.segments.clone(), by.rule)];
                steps.extend(painted(lines.segments.clone(), paint, lines.rule, true)?);
                Ok(scope(steps))
            }
            Self::CutLines {
                lines,
                by,
                inside: false,
            } => {
                let line = opaque(paint, "source-over");
                let area = with(&opaque(paint, "destination-out"), [("style", word("fill"))]);
                let mut steps = painted(lines.segments.clone(), &line, Rule::Nonzero, true)?;
                steps.extend(painted(by.segments.clone(), &area, by.rule, false)?);
                whole(steps)
            }
            Self::Combined(..) if stroked => {
                unmodeled("the stroke of a boolean path combination is not modeled")
            }
            Self::Combined(operation, operands) => {
                let paint = opaque(paint, "source-over");
                let steps = combined(*operation, operands, &paint)?;
                steps.map_or_else(|| unmodeled("a path combination as the second operand of an operator other than union is not modeled"), whole)
            }
        }
    }

    /// The steps that fill the area with `blend`, where that is possible.
    fn region(&self, paint: &V, blend: &str) -> Read<Option<Steps>> {
        let own = with(paint, [("blend", word(blend))]);
        Ok(match self {
            Self::Plain(p) => Some(painted(p.segments.clone(), &own, p.rule, false)?),
            Self::StrokeOutline(p, stroke) => {
                let own = with(
                    &over(paint, stroke),
                    [("style", word("stroke")), ("blend", word(blend))],
                );
                Some(painted(p.segments.clone(), &own, Rule::Nonzero, false)?)
            }
            Self::Combined(operation, operands) if blend == "source-over" => {
                combined(*operation, operands, paint)?.map(plain_layer)
            }
            Self::Combined(..) | Self::CutLines { .. } => None,
        })
    }

    /// The clips to the shape: an intersection is two of them.
    pub fn clips(&self) -> Read<Steps> {
        let kind = match self {
            Self::Plain(p) => return Ok(vec![clip(p.segments.clone(), p.rule)]),
            Self::Combined(Operation::Intersect, operands) => {
                let [a, b] = operands.as_ref();
                return Ok([a.clips()?, b.clips()?].concat());
            }
            Self::Combined(operation, _) => format!("{} of paths", operation.name()),
            Self::StrokeOutline(..) | Self::CutLines { .. } => "computed path".into(),
        };
        Ok(vec![unsupported(
            "clipPath",
            format!("a clip to a {kind} is not modeled"),
        )])
    }

    /// The clips to the outside of the shape. That of a union is where both outsides meet.
    pub fn outsides(&self) -> Steps {
        match self {
            Self::Plain(p) => vec![Step::Outside {
                path: DrawPath {
                    segments: p.segments.clone(),
                },
                fill_rule: p.rule,
            }],
            Self::Combined(Operation::Union, operands) => {
                operands.iter().flat_map(Self::outsides).collect()
            }
            Self::Combined(..) | Self::StrokeOutline(..) | Self::CutLines { .. } => {
                vec![unsupported(
                    "clipPath",
                    "an inverse clip of a computed path other than a union is not modeled",
                )]
            }
        }
    }
}

/// A combination in a layer of its own: the destination operand, then the source operand
/// with the operator that keeps or removes their overlap.
fn combined(operation: Operation, [first, second]: &[Shape; 2], paint: &V) -> Read<Option<Steps>> {
    let pair = |a: &Shape, b: &Shape, blend| -> Read<Option<Steps>> {
        let (a, b) = (a.region(paint, "source-over")?, b.region(paint, blend)?);
        Ok(a.zip(b).map(|(a, b)| [a, b].concat()))
    };
    match operation {
        Operation::Union => pair(first, second, "source-over"),
        Operation::Intersect => pair(first, second, "destination-in"),
        Operation::Difference => pair(first, second, "destination-out"),
        Operation::ReverseDifference => pair(second, first, "destination-out"),
        Operation::Xor => {
            let left = pair(first, second, "destination-out")?;
            let right = pair(second, first, "destination-out")?;
            Ok(left
                .zip(right)
                .map(|(a, b)| [plain_layer(a), plain_layer(b)].concat()))
        }
    }
}

/// More windings than this make too many clips; such an inverse clip is reported.
const MOST_WINDINGS: f64 = 32.;

/// How many times at most a ray crosses the path, so how often it can wind.
pub fn winding_bound(segments: &[S]) -> f64 {
    segments
        .iter()
        .map(|s| match s {
            // The closing line a fill adds to the subpath before it.
            S::Move { .. } | S::Line { .. } | S::Close => 1.,
            S::Quad { .. } => 2.,
            S::Cubic { .. } => 3.,
            S::Arc { start, end, .. } => {
                2. * ((end - start).abs() / std::f64::consts::PI).ceil() + 2.
            }
        })
        .sum()
}

/// The clips that keep the outside of a path. With the even-odd rule that is the inside of
/// the path together with a rectangle around the drawing. With the nonzero rule it is where
/// the path winds 0 times: the rectangle wound k times winds k + w where the path winds w,
/// so the nonzero insides for every k but 0 together leave where w is 0. Near an edge of
/// the path only one of them has that edge, so it is smoothed once.
fn outside(path: &DrawPath, rule: Rule, matrix: Matrix, size: Size) -> Result<Steps, &'static str> {
    let times = if rule == Rule::Evenodd {
        vec![1]
    } else {
        let bound = winding_bound(&path.segments);
        if bound > MOST_WINDINGS {
            return Err("an inverse clip of a path this long is not modeled");
        }
        (1..=bound as i32).flat_map(|k| [k, -k]).collect()
    };
    times
        .into_iter()
        .map(|k| {
            let around = around(size, matrix, k)?;
            Some(clip([around, path.segments.clone()].concat(), rule))
        })
        .collect::<Option<_>>()
        .ok_or("an inverse clip under a transform without an inverse")
}
pub fn place_outsides(steps: Steps, size: Size) -> Steps {
    in_space(steps, |step, matrix| {
        if let Step::Outside { path, fill_rule } = &step {
            outside(path, *fill_rule, matrix, size)
                .unwrap_or_else(|reason| vec![unsupported("clip", reason)])
        } else {
            vec![step]
        }
    })
}
