//! Validate the entire drawable before returning any requested part.
//! A bad stroke must not silently leave a plausible fill behind.
use super::*;
pub(super) mod fields;
mod geometry;
use geometry::Insets;

pub(super) fn full() -> F {
    obj([
        ("kind", text("explicit")),
        ("width", size(100., "percent")),
        ("height", size(100., "percent")),
    ])
}

pub(super) fn image(v: &F) -> Option<F> {
    only(
        v,
        &["drawable", "path", "tileMode", "tileModeX", "tileModeY"],
    )?;
    let path = v.string("path")?;
    if path.is_empty() || path.starts_with('/') || path.split('/').any(|s| s == "..") {
        return None;
    }
    let mode = word(v, "tileMode", "disabled")?;
    let x = word(v, "tileModeX", mode)?;
    if word(v, "tileModeY", mode)? != x {
        return None;
    }
    let repeat = match x {
        "disabled" => "noRepeat",
        "repeat" => "repeat",
        _ => return None,
    };
    let reference = obj([("kind", text("project")), ("path", text(path))]);
    let mut layer = obj([(
        "paint",
        obj([("kind", text("image")), ("reference", reference)]),
    )]);
    if repeat == "noRepeat" {
        layer.put("size", full())
    }
    layer.put("repeat", both(text(repeat)));
    Some(layer)
}

fn gradient(v: &F) -> Option<F> {
    only(
        v,
        &[
            "type",
            "angle",
            "startColor",
            "centerColor",
            "endColor",
            "centerX",
            "centerY",
            "gradientRadius",
            "useLevel",
        ],
    )?;
    if yes(v, "useLevel") {
        return None;
    }
    let angle = scalar(v, "angle", 0.)?.rem_euclid(360.);
    let x = scalar(v, "centerX", 0.5)?;
    let y = scalar(v, "centerY", 0.5)?;
    let center = point(alignment(x), alignment(y));
    let mut paint = match word(v, "type", "linear")? {
        "linear" => {
            if angle % 90. != 0. || v.has("centerColor") && (x != 0.5 || y != 0.5) {
                return None;
            }
            obj([
                ("kind", text("linearGradient")),
                ("angle", n((450. - angle) % 360.)),
            ])
        }
        "radial" => {
            let (radius, u) = dim(v.at("gradientRadius"), SCREEN)?;
            if radius == 0. {
                return None;
            }
            obj([
                ("kind", text("radialGradient")),
                ("shape", text("circle")),
                ("extent", text("closestSide")),
                ("radius", both(size(radius, u))),
                ("center", center),
            ])
        }
        "sweep" => obj([
            ("kind", text("conicGradient")),
            ("fromAngle", n(90.)),
            ("center", center),
        ]),
        _ => return None,
    };
    let mut stops = vec![];
    for k in ["startColor", "centerColor", "endColor"] {
        if k != "centerColor" || v.has(k) {
            stops.push(obj([("color", ink(v.at(k))?)]))
        }
    }
    paint.put("stops", F::List(stops));
    Some(paint)
}

fn solid(color: F) -> F {
    obj([("kind", text("solid")), ("color", color)])
}
fn painted(paint: F) -> F {
    obj([("paint", paint)])
}

#[derive(Default)]
struct Parts<'a> {
    color: Option<F>,
    layer: Option<F>,
    outline: Option<F>,
    corners: Option<F>,
    stroke: Option<&'a F>,
}

fn stroke(v: &F) -> Option<Option<&F>> {
    let Some(s) = v.field("stroke") else {
        return Some(None);
    };
    only(s, &["width", "color", "dashWidth", "dashGap"])?;
    let (width, unit) = dim(s.at("width"), UNITS)?;
    byte_color(s.at("color"))?;
    for key in ["dashWidth", "dashGap"] {
        if let Some(d) = s.field(key) {
            dim(d, SCREEN)?;
        }
    }
    if width > 0. {
        allowed(unit, SCREEN)?;
    }
    Some((width != 0.).then_some(s))
}

fn dashed(stroke: &F) -> bool {
    stroke
        .at("dashWidth")
        .at("value")
        .number()
        .is_some_and(|n| n > 0.)
}

fn radii(v: &F, stroke: Option<&F>, oval: bool) -> Option<F> {
    let mut result = obj([]);
    for key in CORNERS {
        let specific = format!("{key}Radius");
        let (mut x, u) = match v.field(&specific).or_else(|| v.field("radius")) {
            Some(r) => dim(r, UNITS)?,
            None => (0., "dp"),
        };
        if let Some(s) = stroke
            && x != 0.
        {
            let (w, unit) = dim(s.at("width"), SCREEN)?;
            if unit != u {
                return None;
            }
            x += w / 2.
        }
        result.put(
            key,
            if oval {
                size(50., "percent")
            } else {
                size(x, u)
            },
        )
    }
    Some(result)
}

fn validate(v: &F) -> Option<&str> {
    only(
        v,
        &[
            "drawable",
            "shape",
            "solid",
            "gradient",
            "corners",
            "stroke",
            "padding",
            "size",
            "innerRadius",
            "innerRadiusRatio",
            "thickness",
            "thicknessRatio",
            "useLevel",
            "level",
        ],
    )?;
    if v.string("drawable") != Some("shape") {
        return None;
    }
    if let Some(c) = v.field("solid") {
        byte_color(c)?;
    }
    if let Some(r) = v.field("corners") {
        only(
            r,
            &[
                "radius",
                "topLeftRadius",
                "topRightRadius",
                "bottomRightRadius",
                "bottomLeftRadius",
            ],
        )?;
        for (_, value) in r.pairs() {
            dim(value, UNITS)?;
        }
    }
    allowed(
        word(v, "shape", "rectangle")?,
        &["rectangle", "oval", "ring"],
    )
}

fn shape<'a>(v: &'a F, width: &F, insets: Option<&Insets>, foreground: bool) -> Option<Parts<'a>> {
    let kind = validate(v)?;
    let stroke = stroke(v)?;
    let dash = stroke.is_some_and(dashed);
    let mut parts = Parts {
        stroke,
        ..Parts::default()
    };
    let corners = v.at("corners");
    if foreground {
        if kind != "rectangle"
            || stroke.is_some()
            || corners
                .pairs()
                .iter()
                .any(|(_, r)| r.at("value").number() != Some(0.))
        {
            return None;
        }
    } else if kind == "ring" {
        let turn = geometry::turn(v)?;
        if turn == 0. {
            return Some(Parts {
                color: Some(text(CLEAR)),
                ..Parts::default()
            });
        }
        if dash || stroke.is_some() && turn < 1. {
            return None;
        }
        parts.outline = Some(geometry::ring(v, width, insets, stroke, turn)?);
    } else {
        if dash && insets.is_some() {
            return None;
        }
        let oval = kind == "oval";
        let radii = radii(corners, stroke, oval)?;
        if let Some(sides) = insets {
            parts.outline = Some(if oval {
                sides.oval()
            } else {
                sides.rectangle(Some(&radii))
            })
        } else {
            parts.corners = Some(radii)
        }
    }
    let color = if v.has("solid") {
        ink(v.at("solid"))?
    } else {
        text(CLEAR)
    };
    let paint = if let Some(g) = v.field("gradient").filter(|g| **g != F::Null) {
        gradient(g)?
    } else if foreground || dash && v.has("solid") {
        solid(color)
    } else {
        parts.color = Some(color);
        return Some(parts);
    };
    let mut layer = painted(paint);
    if dash {
        layer = Insets::stroke(stroke?.at("width"))?.layer(layer)
    } else if let Some(sides) = insets {
        layer = sides.layer(layer)
    }
    parts.layer = Some(layer);
    Some(parts)
}

fn parts<'a>(v: &'a F, width: &F, foreground: bool) -> Option<Parts<'a>> {
    if *v == F::Null {
        return Some(Parts {
            color: Some(text(CLEAR)),
            ..Parts::default()
        });
    }
    let (v, sides) = geometry::unwrap(v)?;
    let mut parts = Parts::default();
    if v.string("drawable") == Some("image") {
        let mut layer = image(v)?;
        if let Some(s) = sides {
            if !layer.has("size") {
                return None;
            }
            layer = s.layer(layer)
        }
        parts.layer = Some(layer)
    } else if v.string("drawable") == Some("color") || byte_color(v).is_some() {
        let color = if v.is_object() {
            only(v, &["drawable", "color"])?;
            ink(v.at("color"))?
        } else {
            ink(v)?
        };
        if foreground {
            let layer = painted(solid(color));
            parts.layer = Some(if let Some(s) = sides {
                s.layer(layer)
            } else {
                layer
            });
        } else {
            parts.color = Some(color);
            parts.outline = sides.map(|s| s.rectangle(None))
        }
    } else {
        return shape(v, width, sides.as_ref(), foreground);
    }
    Some(parts)
}

fn dash(s: &F, o: &F) -> Option<F> {
    match o.string("part")? {
        "style" => Some(keyword("dashed")),
        "width" => length_of(s.at("width"), SCREEN),
        "color" => color(s.at("color")),
        "length" => length_of(s.at("dashWidth"), SCREEN),
        "gap" => s
            .field("dashGap")
            .map_or_else(|| Some(length(0., "dp")), |v| length_of(v, SCREEN)),
        _ => None,
    }
}

pub(super) fn read(v: &F, o: &F, width: &F) -> Option<F> {
    let aspect = o.string("aspect")?;
    let foreground = aspect == "foreground";
    if foreground && *v == F::Null {
        return Some(keyword("none"));
    }
    let p = parts(v, width, foreground)?;
    match aspect {
        "color" => p.color.map(|c| typed("color", c)).or_else(skip),
        "foreground" | "fill" => p.layer.map(|layer| layers(vec![layer])).or_else(skip),
        "corner" => {
            if let Some(c) = p.corners {
                length_of(c.at(o.string("corner")?), &["dp", "px", "sp", "percent"])
            } else {
                skip()
            }
        }
        "outline" => p.outline.or_else(skip),
        "stroke" => {
            if let Some(s) = p.stroke.filter(|s| !dashed(s)) {
                Some(keyword(format!(
                    "inset 0px 0px 0px {}px {}",
                    js_text(s.at("width").at("value").number()?),
                    hex(byte_color(s.at("color"))?)
                )))
            } else {
                skip()
            }
        }
        "dashes" => {
            if let Some(s) = p.stroke.filter(|s| dashed(s)) {
                dash(s, o)
            } else {
                skip()
            }
        }
        _ => None,
    }
}
