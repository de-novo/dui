//! Strokes CSS has no property for, each drawn as the plain geometry it means on a scene whose
//! outline the row knows:
//! - a trimmed outline (Core Animation `strokeStart` and `strokeEnd`, Android `trimPath*`) is
//!   the part of the polyline between the two fractions of its length, moved by the offset;
//! - a stroke on one side of a box (SVG Strokes `stroke-alignment`) is a centred stroke on the
//!   box grown or shrunk by half the stroke width;
//! - a wavy stroke on a straight line is a sine of the amplitude and wavelength along it, drawn
//!   as a sine of unit size scaled by the two lengths, which the browser resolves in any unit
//!   (CSS Values 4 typed arithmetic), with a stroke width the scale leaves alone.
use super::{Case, Row, Table, is_screen_unit, row, vector::shape};
use crate::{
    css::{amount, js},
    scene::{Decl, SceneNode, el},
    scenes::{over, stage},
    style, table,
};

/// A path on an SVG canvas of the whole 160x100 page in user units of a pixel.
fn drawn(width: &str, own: Vec<Decl>, data: &str) -> SceneNode {
    let line = style! { fillPaint: "none", strokePaint: "#2050c0", strokeWidth: width };
    let path = shape("path", over(line, own), &[("d", data)]).target();
    let size = style! { display: "block", width: "160px", height: "100px" };
    let canvas = el("svg", size).prop("viewBox", "0 0 160 100");
    stage([canvas.with([path])])
}

type Point = [f64; 2];
/// The trimmed outline: down the left side, then along the top.
const ELBOW: [Point; 3] = [[20.0, 80.0], [20.0, 20.0], [140.0, 20.0]];

fn path_data(points: &[Point]) -> String {
    let point = |(index, [x, y]): (usize, &Point)| {
        let letter = if index == 0 { "M" } else { "L" };
        format!("{letter}{} {}", js(*x), js(*y))
    };
    let points: Vec<String> = points.iter().enumerate().map(point).collect();
    points.join(" ")
}

fn distance([x0, y0]: Point, [x1, y1]: Point) -> f64 {
    (x1 - x0).hypot(y1 - y0)
}

/// The part of a polyline between two distances along it.
fn polyline_part(points: &[Point], from: f64, to: f64) -> Vec<Point> {
    let mut out = Vec::new();
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        let length = distance(pair[0], pair[1]);
        let at = |distance: f64| {
            let share = (distance - walked) / length;
            [x0 + (x1 - x0) * share, y0 + (y1 - y0) * share]
        };
        if to >= walked && from <= walked + length {
            if out.is_empty() {
                out.push(at(from.max(walked)));
            }
            out.push(at(to.min(walked + length)));
        }
        walked += length;
    }
    out
}

/// The elbow's `d`: its part between the trim fractions, moved by the offset.
fn trim_css(case: &Case) -> Option<String> {
    let fraction = |property: &str, absent: f64| match case.own(property) {
        None => Some(absent),
        Some(own) => (own["kind"] == "number").then(|| amount(own)),
    };
    let offset = fraction("pathTrimOffset", 0.0)?;
    let start = fraction("pathTrimStart", 0.0)? + offset;
    let end = fraction("pathTrimEnd", 1.0)? + offset;
    if case.tag != "path" || start < 0.0 || end > 1.0 {
        return None;
    }
    if end <= start {
        return Some("stroke: none".to_owned());
    }
    let total: f64 = ELBOW
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum();
    let part = polyline_part(&ELBOW, start * total, end * total);
    Some(format!("d: path(\"{}\")", path_data(&part)))
}

/// The box with the stroke, whose edges lie on whole pixels, where a clip, a mask and a stroke
/// edge cover pixels alike: on a curve Chrome antialiases a clip or mask edge unlike a stroke
/// edge, by up to 46 of 255 levels.
const BOX: [f64; 4] = [40.0, 20.0, 80.0, 60.0];

/// The box's outline, `grow` larger per side, as a path clockwise from its top left corner. Its
/// mitred corners stay square.
fn box_path(grow: f64) -> String {
    let [x, y, width, height] = BOX;
    let (left, top) = (x - grow, y - grow);
    let (right, bottom) = (left + (width + 2.0 * grow), top + (height + 2.0 * grow));
    let [left, top, right, bottom] = [left, top, right, bottom].map(js);
    format!("M{left} {top} H{right} V{bottom} H{left} Z")
}

/// A sine of unit amplitude and period, `periods` long, as straight segments of 1/96 of a
/// period: the wavy stroke's meaning on every platform is a polyline of the sine at that
/// resolution, whose chords stay within 0.0005 amplitudes of it. Chrome strokes a polyline by
/// its points, so the points are the ones the meaning gives, and Chrome would flatten a curve
/// after the scale by up to a tenth of a pixel.
fn unit_sine(periods: u32) -> String {
    const STEPS: u32 = 96;
    let fixed = |value: f64| {
        let text = format!("{value:.6}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        match text {
            "0" | "-0" => "0".to_owned(),
            _ => match text.strip_prefix("-0.") {
                Some(rest) => format!("-.{rest}"),
                None => text.strip_prefix('0').unwrap_or(text).to_owned(),
            },
        }
    };
    let point = |index| {
        let u = f64::from(index) / f64::from(STEPS);
        let sine = (2.0 * std::f64::consts::PI * u).sin();
        format!("{} {}", fixed(u), fixed(sine))
    };
    let points: Vec<String> = (0..=periods * STEPS).map(point).collect();
    format!("M{}", points.join("L"))
}

/// The wavy line as the unit sine scaled by the amplitude and wavelength. `periods` of it
/// reach past the canvas edge at the row's shortest wavelength, so that the line's ends, which
/// differ, stay out of sight.
fn waved(row: Row, periods: u32) -> Row {
    let wave = unit_sine(periods);
    row.named("outline moved along its normal by a sine")
        .draw(move |case| {
            let lengths = (
                case.text("strokeWaveAmplitude"),
                case.text("strokeWaveLength"),
            );
            let (Some(high), Some(long), "path") = (lengths.0, lengths.1, case.tag) else {
                return Vec::new();
            };
            vec![
                format!("d: path(\"{wave}\")"),
                format!(
                    "transform: translate(-10px, 50px) \
                     scale(calc({long} / 1px), calc({high} / 1px))"
                ),
                "vector-effect: non-scaling-stroke".to_owned(),
            ]
        })
}

/// Wavelengths of about 40 CSS pixels in every unit and both views, so that the unit sine
/// covers the line at the contrast of 0.6 times as long.
fn wave_length(unit: &str) -> f64 {
    match unit {
        "vw" | "svw" | "lvw" | "dvw" | "vmin" | "cqw" | "cqi" | "cqmin" => 10.0,
        _ if is_screen_unit(unit) => 5.0,
        "em" | "ic" => 2.0,
        "rem" | "ric" => 2.5,
        "ex" => 4.5,
        "ch" => 4.0,
        "cap" => 3.0,
        "lh" => 1.7,
        "rlh" => 2.2,
        "rex" => 5.5,
        "rch" => 5.0,
        "rcap" => 3.5,
        "pt" => 30.0,
        "sp" => 27.0,
        _ => 40.0,
    }
}

pub fn rows() -> Table {
    let elbow = |own: Vec<Decl>| drawn("6px", own, &path_data(&ELBOW));
    let trim = |value: f64, contrast: f64, scene: SceneNode| {
        row(value, contrast, scene)
            .numbers(value, contrast)
            .draw(|case| trim_css(case).into_iter().collect())
            .named("dash of the outline's trimmed part")
    };
    let wavy = |own: Vec<Decl>| drawn("3px", own, "M-10 50 L170 50");
    table! {
        pathTrimStart: trim(0.2, 0.0, elbow(Vec::new())),
        pathTrimEnd: trim(0.8, 1.0, elbow(Vec::new())),
        pathTrimOffset: trim(0.1, 0.0, elbow(style! { pathTrimStart: 0.2, pathTrimEnd: 0.6 })),
        // A stroke outside a box, against one centred on it.
        strokeAlignment: row(1, 0, drawn("8px", Vec::new(), &box_path(0.0)))
            .numbers(1.0, 0.0)
            .draw(|case| {
                let own = case.own("strokeAlignment");
                let own = own.filter(|own| case.tag == "path" && own["kind"] == "number");
                own.map(|own| format!("d: path(\"{}\")", box_path(amount(own) * 8.0 / 2.0)))
                    .into_iter()
                    .collect()
            })
            .named("stroke twice as wide, clipped or masked by the outline"),
        strokeWaveAmplitude: waved(
            row("6px", "12px", wavy(style! { strokeWaveLength: "40px" })).small_lengths(), 5,
        ),
        strokeWaveLength: waved(
            row("40px", "24px", wavy(style! { strokeWaveAmplitude: "6px" }))
                .amounts(|unit| Some(wave_length(unit)))
                .times(0.6),
            9,
        ),
    }
}
