//! Compose shader stops are ordered, including coincident edges. Decal
//! adds clear edges and Mirror repeats a forward and a backward interval.
use super::*;

fn faded(color: &F, alpha: f64) -> Option<F> {
    let mut rgba = byte_color(color)?;
    rgba[3] = (f64::from(rgba[3]) * alpha).round() as u8;
    Some(text(hex(rgba)))
}

fn stops(v: &F, tile: &str, alpha: f64, line: Option<(f64, f64)>) -> Option<F> {
    let pairs = v.field("colorStops").filter(|s| **s != F::Null);
    let colors = pairs.unwrap_or(v.at("colors")).items();
    if !(2..=256).contains(&colors.len()) {
        return None;
    }
    let mut out = Vec::new();
    let mut last = 0.;
    for (i, entry) in colors.iter().enumerate() {
        let (offset, color) = if pairs.is_some() {
            let [at, color] = entry.items() else {
                return None;
            };
            (at.number()?, color)
        } else {
            (i as f64 / (colors.len() - 1) as f64, entry)
        };
        if !(last..=1.).contains(&offset) {
            return None;
        }
        last = offset;
        out.push((offset, faded(color, alpha)?));
    }
    if tile != "Clamp" {
        if out[0].0 > 0. {
            out.insert(0, (0., out[0].1.clone()))
        }
        if last < 1. {
            out.push((1., out.last()?.1.clone()))
        }
    }
    if tile == "Mirror" {
        for i in (0..out.len()).rev() {
            out.push((2. - out[i].0, out[i].1.clone()))
        }
    } else if tile == "Decal" {
        out.insert(0, (0., text(CLEAR)));
        out.push((1., text(CLEAR)))
    }
    Some(F::List(
        out.into_iter()
            .map(|(t, color)| {
                let start = if let Some((a, b)) = line {
                    size(round(a + t * (b - a)), "px")
                } else {
                    size(round(t * 100.), "percent")
                };
                obj([("color", color), ("start", start)])
            })
            .collect(),
    ))
}

fn center(v: &F) -> Option<F> {
    if *v == F::Null {
        return Some(both(alignment(0.5)));
    }
    only(v, &["x", "y"])?;
    let axis = |p: f64| obj([("alignment", n(0.)), ("offset", size(p, "px"))]);
    Some(point(axis(v.at("x").number()?), axis(v.at("y").number()?)))
}

fn pixel(v: &F) -> Option<Option<f64>> {
    if *v == F::Null {
        Some(None)
    } else {
        Some(Some(v.number()?))
    }
}

type GradientLine = (f64, Option<(f64, f64)>);

fn linear(v: &F, kind: &str) -> Option<GradientLine> {
    let (angle, a, b) = if kind == "linearGradient" {
        only(
            v,
            &["brush", "colors", "colorStops", "start", "end", "tileMode"],
        )?;
        let xy = |v: &F, default: Option<f64>| {
            if *v == F::Null {
                return Some([default; 2]);
            }
            only(v, &["x", "y"])?;
            Some([pixel(v.field("x")?)?, pixel(v.field("y")?)?])
        };
        let [x, y] = xy(v.at("start"), Some(0.))?;
        let [ex, ey] = xy(v.at("end"), None)?;
        if x == ex && x.is_some() {
            (180., y, ey)
        } else if y == ey && y.is_some() {
            (90., x, ex)
        } else {
            return None;
        }
    } else {
        let (angle, start, end) = if kind == "horizontalGradient" {
            (90., "startX", "endX")
        } else {
            (180., "startY", "endY")
        };
        only(
            v,
            &["brush", "colors", "colorStops", start, end, "tileMode"],
        )?;
        (
            angle,
            Some(pixel(v.at(start))?.unwrap_or(0.)),
            pixel(v.at(end))?,
        )
    };
    match b {
        None if a == Some(0.) => Some((angle, None)),
        Some(b) if b > a.unwrap_or(0.) => Some((angle, Some((a.unwrap_or(0.), b)))),
        _ => None,
    }
}

fn paint(v: &F, alpha: f64) -> Option<F> {
    let kind = v.string("brush")?;
    let mut tile = allowed(
        word(v, "tileMode", "Clamp")?,
        &["Clamp", "Repeated", "Mirror", "Decal"],
    )?;
    let mut paint = match kind {
        "solidColor" => {
            only(v, &["brush", "color"])?;
            return Some(obj([
                ("kind", text("solid")),
                ("color", faded(v.at("color"), alpha)?),
            ]));
        }
        "horizontalGradient" | "verticalGradient" | "linearGradient" => {
            let (angle, line) = linear(v, kind)?;
            if line.is_none() {
                tile = "Clamp"
            }
            obj([
                ("kind", text("linearGradient")),
                ("angle", n(angle)),
                ("stops", stops(v, tile, alpha, line)?),
            ])
        }
        "radialGradient" => {
            only(
                v,
                &[
                    "brush",
                    "colors",
                    "colorStops",
                    "center",
                    "radius",
                    "tileMode",
                ],
            )?;
            let mut p = obj([
                ("kind", text(kind)),
                ("shape", text("circle")),
                ("extent", text("closestSide")),
                ("center", center(v.at("center"))?),
                ("stops", stops(v, tile, alpha, None)?),
            ]);
            if let Some(radius) = pixel(v.at("radius"))? {
                if radius <= 0. {
                    return None;
                }
                p.put("radius", both(size(radius, "px")))
            } else if *v.at("center") != F::Null {
                return None;
            }
            p
        }
        "sweepGradient" => {
            only(v, &["brush", "colors", "colorStops", "center"])?;
            obj([
                ("kind", text("conicGradient")),
                ("fromAngle", n(90.)),
                ("center", center(v.at("center"))?),
                ("stops", stops(v, tile, alpha, None)?),
            ])
        }
        _ => return None,
    };
    if matches!(tile, "Repeated" | "Mirror") {
        paint.put("repeating", F::Bool(true))
    }
    Some(paint)
}

fn paints(v: &F, alpha: f64) -> Option<Vec<F>> {
    if v.string("brush") != Some("composite") {
        return Some(vec![paint(v, alpha)?]);
    }
    only(v, &["brush", "dst", "src", "blendMode"])?;
    if v.string("blendMode") != Some("SrcOver") {
        return None;
    }
    Some(vec![paint(v.at("src"), alpha)?, paint(v.at("dst"), alpha)?])
}

pub(super) fn read(kind: Kind, v: &F, o: &F) -> Option<F> {
    if kind == Kind::ComposeBrushColor {
        if let Some(c) = color(v) {
            return Some(c);
        }
        return Some(typed("color", paint(v, 1.)?.field("color")?.clone()));
    }
    let text_fill = kind != Kind::ComposeBrush;
    let (v, alpha) = if text_fill && v.at("brush").is_object() {
        if v.at("alpha").has("unit") {
            return None;
        }
        let alpha = v
            .at("alpha")
            .at("value")
            .number()
            .filter(|a| (0.0..=1.).contains(a))?;
        (v.at("brush").field("value")?, alpha)
    } else {
        (v, 1.)
    };
    if text_fill && *v == F::Null {
        return skip();
    }
    let values = if text_fill && byte_color(v).is_some() {
        vec![obj([("kind", text("solid")), ("color", faded(v, alpha)?)])]
    } else {
        paints(v, alpha)?
    };
    if text_fill {
        if let [p] = values.as_slice()
            && let Some(color) = p.field("color")
        {
            return if o.string("aspect") == Some("color") {
                Some(typed("color", color.clone()))
            } else {
                skip()
            };
        }
        if o.string("aspect") == Some("color") {
            return skip();
        }
        if kind == Kind::ComposeTextBrush {
            match o.string("aspect")? {
                "ink" => return Some(typed("color", text(CLEAR))),
                "clip" => return Some(keyword("text")),
                "fill" => (),
                _ => return None,
            }
        }
    }
    Some(layers(
        values.into_iter().map(|p| obj([("paint", p)])).collect(),
    ))
}
