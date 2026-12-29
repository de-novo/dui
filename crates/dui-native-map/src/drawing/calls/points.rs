//! Points drawn by a point mode (Compose and Flutter `Canvas.drawPoints` and
//! `drawRawPoints`) and triangle meshes (`drawVertices`).
//!
//! Both document the same point modes, ignoring the paint's style: `points` draws each point
//! alone, a circle of the stroke width's diameter when the cap is round, else a square with
//! sides of the stroke width; `lines` each pair as a line, an odd last point ignored; and
//! `polygon` the whole sequence as one line. A width of 0 is a hairline of one device pixel.
//!
//! The color inside a triangle is the vertex colors weighted by the barycentric coordinates
//! of the point. The paint is the source and the vertex colors the destination, combined by
//! `colorBlend`; `dst` keeps only the vertex colors and `src` only the paint. Texture
//! coordinates say which point of the paint's shader each vertex shows, so every triangle is
//! filled in the shader's space under its own transform and the fills add up along shared
//! edges.
use super::paint::{filled, painted};
use super::read::*;
use super::space::*;
use crate::FactValue as V;
use crate::drawing::geometry::Point as P;
use crate::drawing::shapes::Rect;
use dui_core::source_model::{DrawFillRule as Rule, DrawSegment as S};
use std::f64::consts::TAU;

/// A square with sides twice `half` around a point.
fn around_point([x, y]: [f64; 2], half: f64) -> Rect {
    Rect {
        left: x - half,
        top: y - half,
        right: x + half,
        bottom: y + half,
    }
}
fn dot([cx, cy]: [f64; 2], radius: f64) -> Vec<S> {
    let arc = S::Arc {
        cx,
        cy,
        rx: radius,
        ry: radius,
        rotation: 0.,
        start: 0.,
        end: TAU,
        counterclockwise: false,
    };
    vec![arc, S::Close]
}

pub fn drawn(v: &V) -> Read<Steps> {
    let refuse = |reason: String| Ok(vec![unsupported("drawPoints", reason)]);
    let paint = part(v, "paint");
    let width = number_or(paint, "strokeWidth", 0.);
    if width.is_nan() || width <= 0. {
        return refuse("a hairline point (width 0) is not modeled".into());
    }
    let mut points = points(v.field("points"));
    points.retain(|p| p.iter().all(|n| n.is_finite()));
    if points.is_empty() {
        return Ok(vec![]);
    }
    let lines = |segments: Vec<S>| {
        let paint = with(paint, [("style", word("stroke"))]);
        painted(segments, &paint, Rule::Nonzero, true)
    };
    match text_or(v, "mode", "points") {
        "points" => {
            let round = text(paint, "cap") == Some("round");
            let shape = |p| {
                if round {
                    dot(p, width / 2.)
                } else {
                    around_point(p, width / 2.).outline(None)
                }
            };
            let segments = points.into_iter().flat_map(shape).collect();
            filled(segments, &with(paint, [("style", word("fill"))]))
        }
        "lines" if points.len() < 2 => Ok(vec![]),
        "lines" => lines(
            points
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|[from, to]| [start(*from), line(*to)])
                .collect(),
        ),
        "polygon" => {
            let mut segments: Vec<_> = points.iter().copied().map(line).collect();
            segments[0] = start(points[0]);
            lines(segments)
        }
        mode => refuse(format!("the point mode {mode} is not modeled")),
    }
}

const MAX_TRIANGLES: usize = 4096;
type Corners = [P; 3];
struct Triangle {
    points: Corners,
    colors: Option<[V; 3]>,
    textures: Option<Corners>,
}

/// The vertex index triples of a mode.
pub fn triangles(mode: &str, count: usize) -> Read<Vec<[usize; 3]>> {
    let last = count.saturating_sub(2);
    Ok(match mode {
        "triangles" => (0..last).step_by(3).map(|k| [k, k + 1, k + 2]).collect(),
        "triangleStrip" => (0..last).map(|k| [k, k + 1, k + 2]).collect(),
        "triangleFan" => (0..last).map(|k| [0, k + 1, k + 2]).collect(),
        _ => return unmodeled(format!("the vertex mode {mode} is not modeled")),
    })
}

fn cross([o, a, b]: Corners) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}
/// Whether the insides of two triangles overlap: no side of either separates them.
fn overlap(a: Corners, b: Corners) -> bool {
    [(a, b), (b, a)].iter().all(|(p, q)| {
        let turn = cross(*p).signum();
        (0..3).all(|k| {
            q.iter()
                .any(|v| turn * cross([p[k], p[(k + 1) % 3], *v]) > 1e-9)
        })
    })
}
/// A triangle's sides, always the same way around so that neighbors never cancel.
fn sides(t: Corners) -> [S; 4] {
    let [a, b, c] = t;
    let (second, third) = if cross(t) > 0. { (b, c) } else { (c, b) };
    [a.start(), second.line(), third.line(), S::Close]
}
fn together(mesh: &[Triangle]) -> Vec<S> {
    mesh.iter().flat_map(|t| sides(t.points)).collect()
}

/// The affine matrix that takes the points `from` to the points `to`.
fn mapping(from: Corners, to: Corners) -> Option<Matrix> {
    let area = cross(from);
    if area.abs() < 1e-12 {
        return None;
    }
    let [p, q, r] = from;
    let (one, two) = (q.delta(p), r.delta(p));
    let column = |of: fn(P) -> f64| {
        let first = of(to[0]);
        let (u, v) = (of(to[1]) - first, of(to[2]) - first);
        let across = (u * two.y - v * one.y) / area;
        let down = (v * one.x - u * two.x) / area;
        [across, down, first - across * p.x - down * p.y]
    };
    let (x, y) = (column(|p| p.x), column(|p| p.y));
    Some([x[0], y[0], x[1], y[1], x[2], y[2]])
}

/// The paint over the triangles.
fn over_mesh(mesh: &[Triangle], paint: &V, blend: &str) -> Read<Steps> {
    let own = with(paint, [("style", word("fill")), ("blend", word(blend))]);
    if mesh[0].textures.is_none() {
        return filled(together(mesh), &own);
    }
    let own = with(&own, [("alpha", num(1.)), ("blend", word("lighter"))]);
    let mut parts = vec![];
    for t in mesh {
        let Some(textures) = t.textures else { continue };
        if let Some(matrix) = mapping(textures, t.points) {
            let mut steps = vec![transform(matrix)];
            steps.extend(filled(sides(textures).into(), &own)?);
            parts.extend(scope(steps));
        }
    }
    let Some(blend) = named(blend) else {
        return invalid(format!("the color blend is {blend}"));
    };
    Ok(layered(
        Layer::new(number_or(paint, "alpha", 1.), blend),
        parts,
    ))
}

fn mesh(v: &V) -> Read<Vec<Triangle>> {
    let read = |key| -> Vec<P> {
        let points = points(v.field(key)).into_iter();
        points.map(|[x, y]| P { x, y }).collect()
    };
    let positions = read("positions");
    if positions
        .iter()
        .any(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return unmodeled("a vertex position was not recorded");
    }
    let textures = read("textureCoordinates");
    if !textures.is_empty() && textures.len() != positions.len() {
        return unmodeled("a vertex has no texture coordinate");
    }
    let colors = list(v, "colors").unwrap_or_default();
    let order: Vec<usize> = match list(v, "indices").filter(|l| !l.is_empty()) {
        None => (0..positions.len()).collect(),
        Some(indices) => {
            let index = |n: &V| {
                n.number()
                    .filter(|n| *n >= 0. && n.fract() == 0. && *n < positions.len() as f64)
                    .map(|n| n as usize)
            };
            let Some(order) = indices.iter().map(index).collect() else {
                return unmodeled("an index points past the vertices");
            };
            order
        }
    };
    let triples = triangles(text_or(v, "mode", "triangles"), order.len())?;
    if triples.len() > MAX_TRIANGLES {
        return unmodeled(format!("more than {MAX_TRIANGLES} triangles are not drawn"));
    }
    let mesh: Vec<_> = triples
        .into_iter()
        .map(|t| t.map(|k| order[k]))
        .map(|t| {
            let color = |k: usize| colors.get(k).cloned();
            let own = t.map(color);
            Triangle {
                points: t.map(|k| positions[k]),
                colors: if let [Some(a), Some(b), Some(c)] = own {
                    Some([a, b, c])
                } else {
                    None
                },
                textures: (!textures.is_empty()).then(|| t.map(|k| textures[k])),
            }
        })
        .filter(|t| cross(t.points).abs() > 1e-9)
        .collect();
    let piled = || {
        mesh.iter().enumerate().any(|(at, t)| {
            mesh[at + 1..]
                .iter()
                .any(|later| overlap(t.points, later.points))
        })
    };
    if !textures.is_empty() && piled() {
        return unmodeled(
            "textured triangles that overlap are painted one over another, which a sum does not draw",
        );
    }
    Ok(mesh)
}

fn opaque(color: &V) -> bool {
    items(color).map_or_else(
        || {
            color
                .text()
                .is_some_and(|c| c.len() == 7 || c.to_ascii_lowercase().ends_with("ff"))
        },
        |l| l.get(3).and_then(V::number) == Some(255.),
    )
}

pub fn vertices(v: &V) -> Read<Steps> {
    let mesh = match mesh(v) {
        Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("drawVertices", reason)]),
        mesh => mesh?,
    };
    if mesh.is_empty() {
        return Ok(vec![]);
    }
    let paint = part(v, "paint");
    let blend = match blend(paint, "blend") {
        Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("blend", reason)]),
        blend => blend?,
    };
    let name = text_or(paint, "blend", "source-over");
    let color_blend = text_or(v, "colorBlend", "dst");
    if color_blend == "src" {
        return over_mesh(&mesh, paint, name);
    }
    let own: Option<Vec<_>> = mesh
        .iter()
        .map(|t| t.colors.as_ref().filter(|c| c.iter().all(opaque)))
        .collect();
    let Some(own) = own else {
        let reason =
            "vertex colors with alpha are interpolated in a form the platforms do not document";
        return Ok(vec![unsupported("drawVertices", reason)]);
    };
    let numbers = |l: &[f64]| V::List(l.iter().copied().map(num).collect());
    let points = mesh.iter().flat_map(|t| t.points);
    let shader = record([
        ("kind", word("triangles")),
        (
            "points",
            V::List(points.map(|p| numbers(&[p.x, p.y])).collect()),
        ),
        (
            "colors",
            V::List(own.into_iter().flatten().cloned().collect()),
        ),
        (
            "triangles",
            V::List(
                (0..mesh.len())
                    .map(|at| numbers(&[0, 1, 2].map(|k| (3 * at + k) as f64)))
                    .collect(),
            ),
        ),
    ]);
    let colors = record([("shader", shader), ("style", word("fill"))]);
    if color_blend == "dst" {
        return filled(together(&mesh), &with(&colors, [("blend", word(name))]));
    }
    // The paint over the colors with `colorBlend`, inside the triangles only.
    let mut body = filled(together(&mesh), &colors)?;
    body.extend(over_mesh(&mesh, paint, color_blend)?);
    Ok(layered(Layer::new(1., blend), body))
}
