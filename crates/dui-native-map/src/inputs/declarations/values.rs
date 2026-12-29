//! Compound arguments have their own units. Never inherit one from the
//! outside of a call or silently default a missing coordinate.
use super::*;

fn axes(kind: &str, v: &F) -> Option<F> {
    only(v, &["x", "y"])?;
    let read = |k| {
        let axis = v.at(k);
        let valid = if kind == "translate" {
            axis.string("unit") == Some("dp")
        } else {
            !axis.has("unit")
        };
        valid.then_some(number(axis.at("value"))?)
    };
    let (x, y) = (read("x")?, read("y")?);
    Some(match kind {
        "scale" => transform(vec![scale(x, y)]),
        "translate" => transform(vec![F::object([(
            "translate",
            pair(length(x, "dp"), length(y, "dp")),
        )])]),
        "alignmentPosition" => {
            let alignment = |n: f64| F::object([("alignment", F::numeric((n + 1.) / 2.))]);
            F::object([
                ("kind", text("position")),
                ("x", alignment(x)),
                ("y", alignment(y)),
            ])
        }
        _ => return None,
    })
}

fn clip(v: &F, uniform: Option<f64>) -> Option<F> {
    const CORNERS: [&str; 4] = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
    if uniform.is_none() && v.pairs().len() != CORNERS.len() * 2 {
        return None;
    }
    let mut round = F::object([]);
    for corner in CORNERS {
        let radius = |axis: &str| {
            if let Some(n) = uniform {
                return Some(length(n, "dp"));
            }
            let arg = v.at(&format!("{corner}{axis}"));
            let n = number(arg.at("value"))?;
            (arg.string("unit") == Some("dp") && n >= 0.).then(|| length(n, "dp"))
        };
        round.put(corner, pair(radius("X")?, radius("Y")?));
    }
    let zero = || length(0., "dp");
    let inset = F::object([
        ("top", zero()),
        ("right", zero()),
        ("bottom", zero()),
        ("left", zero()),
        ("round", round),
    ]);
    let shape = F::object([("shape", F::object([("inset", inset)]))]);
    Some(F::object([
        ("kind", text("clipShape")),
        ("clips", F::List(vec![shape])),
    ]))
}

fn dashes(v: &F, unit: Option<&str>) -> Option<F> {
    if v == &F::Null || matches!(v,F::List(a) if a.is_empty()) {
        return Some(F::object([
            ("kind", text("keyword")),
            ("value", text("none")),
        ]));
    }
    if unit != Some("dp") {
        return None;
    }
    let mut dashes = Vec::new();
    let mut visible = false;
    for item in v.items() {
        let n = number(item).filter(|n| *n >= 0.)?;
        visible |= n > 0.;
        dashes.push(length(n, "dp"))
    }
    visible.then(|| F::object([("kind", text("dashPattern")), ("dashes", F::List(dashes))]))
}

pub(super) fn convert(input: &F) -> Option<F> {
    bound(input.string("kind")?, input)
}

pub(super) fn bound(kind: &str, input: &F) -> Option<F> {
    if kind == "dashes" && yes(input, "invalid") {
        return None;
    }
    read(kind, input.field("value")?, input.string("unit"))
}

pub(super) fn read(kind: &str, v: &F, unit: Option<&str>) -> Option<F> {
    match kind {
        "cssShadows" | "flutterShadows" | "composeShadow" | "attributedShadow" => {
            shadows::direct(kind, v, unit?)
        }
        "translate" | "scale" | "alignmentPosition" => axes(kind, v),
        "cornerClip" => clip(v, None),
        "roundedClip" if unit == Some("dp") => clip(v, Some(number(v).filter(|n| *n >= 0.)?)),
        "dashes" => dashes(v, unit),
        "flutterBlurRadius" if unit == Some("dp") => {
            let n = number(v).filter(|n| *n >= 0.)?;
            // Flutter converts a positive radius to sigma. The model stores twice sigma.
            let blur = if n > 0. { 2. * (n * 0.57735 + 0.5) } else { 0. };
            if !blur.is_finite() {
                return None;
            }
            Some(F::object([
                ("kind", text("length")),
                ("value", F::numeric(blur)),
                ("unit", text("dp")),
            ]))
        }
        _ => None,
    }
}
