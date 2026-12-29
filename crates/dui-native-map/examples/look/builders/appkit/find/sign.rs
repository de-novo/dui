//! The 64-point caution sign uses measured geometry from the critical
//! alert. Paths use hundredths of a point and angles use ten-thousandths.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> F {
    let angle = |a: f64| number(nearest(a * 10000.) / 10000.);
    F::object([
        ("kind", text("arc")),
        ("cx", number(round(x))),
        ("cy", number(round(y))),
        ("rx", number(round(radius))),
        ("ry", number(round(radius))),
        ("rotation", number(0.)),
        ("start", angle(start)),
        ("end", angle(end)),
        ("counterclockwise", F::Bool(false)),
    ])
}
fn close() -> F {
    F::object([("kind", text("close"))])
}
fn triangle(rim: f64) -> F {
    let slope = 0.571_f64;
    let half = slope.atan();
    let corner = 4.5 + rim;
    let base = 55.5 + rim;
    let top = 4.2 - rim / half.sin();
    let foot = slope * (base - corner - top) - corner / half.cos();
    list([
        arc(32., top + corner / half.sin(), corner, -PI + half, -half),
        arc(32. + foot, base - corner, corner, -half, FRAC_PI_2),
        arc(32. - foot, base - corner, corner, FRAC_PI_2, PI + half),
        close(),
    ])
}
fn fill(segments: F, from: (f64, &str), to: (f64, &str), blur: Option<f64>) -> F {
    let stop = |offset, color| F::object([("offset", number(offset)), ("color", text(color))]);
    let gradient = F::object([
        ("kind", text("linearGradient")),
        ("x0", number(0.)),
        ("y0", number(from.0)),
        ("x1", number(0.)),
        ("y1", number(to.0)),
        ("stops", list([stop(0., from.1), stop(1., to.1)])),
    ]);
    let mut paint = F::object([
        ("source", gradient),
        ("opacity", number(1.)),
        ("blend", text("source-over")),
    ]);
    if let Some(blur) = blur {
        paint.put(
            "shadow",
            F::object([
                ("color", text("#0000004a")),
                ("blur", number(blur)),
                ("offsetX", number(0.)),
                ("offsetY", number(1.)),
            ]),
        );
    }
    F::object([
        ("op", text("fill")),
        ("path", F::object([("segments", segments)])),
        ("fillRule", text("nonzero")),
        ("paint", paint),
    ])
}
pub(super) fn caution() -> F {
    let bar = list([
        arc(32., 22.7, 2.5, -PI, 0.),
        arc(32., 37.4, 2., 0., PI),
        close(),
    ]);
    let dot = list([
        F::object([
            ("kind", text("move")),
            ("x", number(34.85)),
            ("y", number(45.6)),
        ]),
        arc(32., 45.6, 2.85, 0., TAU),
        close(),
    ]);
    let commands = list([
        fill(
            triangle(3.05),
            (6., "#fdfdfd"),
            (54., "#e7e7e7"),
            Some(0.74),
        ),
        fill(triangle(0.), (9.3, "#fde441"), (54.5, "#e2ab03"), None),
        fill(bar, (36., "#f4f4f4"), (39.4, "#dcd8c4"), Some(0.5)),
        fill(dot, (44., "#f8f8f8"), (48.5, "#d0cab0"), Some(0.5)),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("square", number(64.)),
    ]);
    let drawing = F::object([
        ("source", text("core-graphics")),
        ("width", number(64.)),
        ("height", number(64.)),
        ("commands", commands),
    ]);
    F::object([
        ("name", text("caution")),
        ("source", text("drawn")),
        ("only", words(&["variant:critical"])),
        ("style", style),
        ("drawing", drawing),
    ])
}
