//! Core Animation cases have no glyphs. Count every pixel.
use super::*;
fn layer(kind: &str, frame: [f64; 4], facts: &[Js], extra: Js) -> Js {
    framed(
        "QuartzCore.CALayer.frame",
        text(kind),
        frame.map(numeric),
        list(facts),
        extra,
    )
}
fn case(width: f64, height: f64, root: Js) -> Js {
    object([
        ("size", size(width, height)),
        ("root", root),
        ("exact", boolean(true)),
    ])
}
fn fill(color: Js) -> Js {
    fact("QuartzCore.CALayer.backgroundColor", color)
}
fn matrix(x: f64, y: f64, turn: f64, scale: f64) -> Js {
    let (sin, cos) = crate::host_sin_cos((turn * std::f64::consts::PI) / 180.);
    let (s, c) = (sin * scale, cos * scale);
    list(&[c, s, 0., 0., -s, c, 0., 0., 0., 0., 1., 0., x, y, 0., 1.].map(numeric))
}
fn copies(color: Js, transform: Js, count: f64, extra: Option<Js>, w: f64, h: f64) -> Js {
    let mut facts = vec![
        fact("QuartzCore.CAReplicatorLayer.instanceCount", numeric(count)),
        fact("QuartzCore.CAReplicatorLayer.instanceTransform", transform),
    ];
    facts.extend(extra);
    let child = layer("CALayer", [4., 4., 24., 16.], &[fill(color)], NONE);
    case(
        w,
        h,
        layer(
            "CAReplicatorLayer",
            [0., 0., w, h],
            &facts,
            children(&[child]),
        ),
    )
}
fn shadow(data: &str) -> Js {
    let path = object([("data", text(data)), ("fillType", text("nonzero"))]);
    let offset = object([("width", dp(numeric(0.))), ("height", dp(numeric(8.)))]);
    let facts = [
        fill(rgba([0, 96, 224, 96])),
        fact("QuartzCore.CALayer.shadowColor", rgba([0, 0, 0, 255])),
        fact("QuartzCore.CALayer.shadowOpacity", numeric(0.6)),
        distance("QuartzCore.CALayer.shadowRadius", 3.),
        fact("QuartzCore.CALayer.shadowOffset", offset),
        fact("QuartzCore.CALayer.shadowPath", path),
    ];
    case(
        80.,
        64.,
        layer("CALayer", [16., 12., 48., 32.], &facts, NONE),
    )
}
fn edges(green: Js, enabled: bool, mask: Option<&str>) -> Js {
    let mut facts = vec![
        fill(green),
        fact(
            "QuartzCore.CALayer.allowsEdgeAntialiasing",
            boolean(enabled),
        ),
    ];
    if let Some(side) = mask {
        let names = array();
        if !side.is_empty() {
            append(names, text(&format!("layer{side}Edge")))
        }
        facts.push(fact("QuartzCore.CALayer.edgeAntialiasingMask", names))
    }
    case(
        48.,
        40.,
        layer("CALayer", [6.25, 5.25, 32.5, 24.5], &facts, NONE),
    )
}
fn small(filter: &str, bias: Option<f64>) -> Js {
    let mut facts = vec![fact("QuartzCore.CALayer.minificationFilter", text(filter))];
    if let Some(v) = bias {
        facts.push(fact(
            "QuartzCore.CALayer.minificationFilterBias",
            numeric(v),
        ))
    }
    // Avoid a nearest-neighbor tie at exactly half the source width.
    let side = if filter == "nearest" { 44. } else { 45. };
    case(
        64.,
        64.,
        layer(
            "CALayer",
            [8., 8., side, side],
            &facts,
            object([("picture", text("stripes"))]),
        ),
    )
}
pub(super) fn cases(colors: Js) -> Js {
    let (blue, white, green) = (
        colors.field("BLUE"),
        colors.field("WHITE"),
        colors.field("GREEN"),
    );
    let shifted = |color, extra| copies(color, matrix(32., 0., 0., 1.), 4., Some(extra), 160., 48.);
    let offset = |channel: &str| {
        shifted(
            white,
            fact(
                &format!("QuartzCore.CAReplicatorLayer.instance{channel}Offset"),
                numeric(-0.25),
            ),
        )
    };
    object([
        (
            "copies-moved",
            copies(blue, matrix(32., 6., 0., 1.), 4., None, 160., 48.),
        ),
        (
            "copies-turned",
            copies(blue, matrix(0., 0., 90., 1.), 4., None, 80., 80.),
        ),
        (
            "copies-scaled",
            copies(blue, matrix(0., 0., 0., 0.5), 3., None, 80., 80.),
        ),
        (
            "copies-coloured",
            shifted(
                white,
                fact(
                    "QuartzCore.CAReplicatorLayer.instanceColor",
                    colors.field("RED"),
                ),
            ),
        ),
        ("copies-red", offset("Red")),
        ("copies-green", offset("Green")),
        ("copies-blue", offset("Blue")),
        (
            "copies-fading",
            shifted(
                blue,
                fact(
                    "QuartzCore.CAReplicatorLayer.instanceAlphaOffset",
                    numeric(-0.25),
                ),
            ),
        ),
        ("shadow-triangle", shadow("M0 0H48L24 32Z")),
        ("shadow-ring", shadow("M-8 -8H56V40H-8ZM8 8V24H40V8Z")),
        ("edges-smooth", edges(green, true, None)),
        ("edges-hard", edges(green, false, None)),
        ("edges-none", edges(green, true, Some(""))),
        ("edges-left", edges(green, true, Some("Left"))),
        ("edges-right", edges(green, true, Some("Right"))),
        // MinY is the bottom edge in the layer's own coordinate system.
        ("edges-top", edges(green, true, Some("Bottom"))),
        ("edges-bottom", edges(green, true, Some("Top"))),
        ("small-smooth", small("linear", None)),
        ("small-pixelated", small("nearest", None)),
        ("small-levels", small("trilinear", None)),
        ("small-levels-sharper", small("trilinear", Some(-1.))),
        ("small-levels-softer", small("trilinear", Some(1.))),
    ])
}

// The evidence tools also build transforms with their own offsets.
#[unsafe(no_mangle)]
pub extern "C" fn case_matrix() -> u32 {
    let input = Js(1);
    let read = |key: &str, fallback: f64| {
        let v = strict_get(input, text(key));
        if v == NONE { numeric(fallback) } else { v }
    };
    let (x, y) = (read("x", 0.), read("y", 0.));
    let turn = collection::as_number(read("turn", 0.));
    let scale = collection::as_number(read("scale", 1.));
    let values = matrix(0., 0., turn, scale);
    set(values, numeric(12.), x);
    set(values, numeric(13.), y);
    values.0
}
