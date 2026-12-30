//! A round notch cut into one edge of a box (Material `BottomAppBar`'s cradle, Flutter
//! `BottomAppBar.notchMargin`), which CSS has no property for. Its meaning is plain geometry:
//! - a circle of the cutout radius plus its margin, centred on the edge at the cutout centre (a
//!   percentage is of the edge's length) and moved the offset out of the box;
//! - at each side a fillet circle of the fillet radius, tangent to the edge inside the box and
//!   to the cut circle from outside, so that the outline turns smoothly into the notch;
//! - a fillet wider than the straight edge beside the notch shrinks until it fits.
//!
//! The reference writes that outline as a CSS Shapes 2 `shape()` of lines and true circular
//! arcs that clips the box. Its lengths stay in the declared units; the browser resolves them
//! on the element (CSS Values 4 typed arithmetic turns each into a number of pixels).
use super::{Case, Table, is_screen_unit, row, small_length};
use crate::{
    css::{amount, js, scalar},
    scene::{Decl, SceneNode, div, length},
    scenes::{over, stage},
    style, table,
};

const WIDTH: f64 = 120.0;

/// The custom properties of the notch's numbers, each a CSS number of pixels.
fn notch_numbers(case: &Case, along: f64) -> Option<Vec<String>> {
    // A length of the element as a CSS number of pixels, or `absent`.
    let pixels = |property: &str, absent: &str| match case.own(property) {
        None => Some(absent.to_owned()),
        Some(own) => scalar(Some(own)).map(|text| format!("({text} / 1px)")),
    };
    let share = case
        .own("edgeCutoutCenter")
        .filter(|own| own["kind"] == "length" && own["unit"] == "percent");
    let center = match share {
        Some(own) => js((amount(own) / 100.0) * along),
        None => pixels("edgeCutoutCenter", &js(along / 2.0))?,
    };
    let radius = pixels("edgeCutoutRadius", "0")?;
    let margin = pixels("edgeCutoutMargin", "0")?;
    let fillet = pixels("edgeCutoutFilletRadius", "0")?;
    let offset = pixels("edgeCutoutOffset", "0")?;
    let along = js(along);
    Some(vec![
        format!("--n-c: calc({center})"),
        format!("--n-r: calc(max({radius}, 0) + max({margin}, 0))"),
        format!("--n-o: calc({offset})"),
        format!("--n-room: min(var(--n-c), {along} - var(--n-c))"),
        // The widest fillet whose tangent point on the edge stays on the edge.
        format!(
            "--n-f: max(min(max({fillet}, 0), var(--n-room) * var(--n-room) / \
             (var(--n-r) - var(--n-o)) / 2 - (var(--n-r) + var(--n-o)) / 2), 0)"
        ),
        // How far along the edge a fillet's centre lies from the cut circle's centre.
        "--n-d: sqrt(max(pow(var(--n-r) + var(--n-f), 2) - pow(var(--n-f) + var(--n-o), 2), 0))"
            .to_owned(),
        // The point where a fillet touches the cut circle, on the line between their centres.
        "--n-k: calc(var(--n-r) / (var(--n-r) + var(--n-f)))".to_owned(),
        "--n-ta: calc(var(--n-d) * var(--n-k))".to_owned(),
        "--n-tb: calc((var(--n-f) + var(--n-o)) * var(--n-k) - var(--n-o))".to_owned(),
    ])
}

/// A number of pixels as a length on a grid of 1/1024 px (CSS Values 4 `round()`, which rounds
/// a half up). Chrome snaps the edges of a shape to a finer grid of its own, so the pixels of a
/// curve jump when a point crosses a snap by any amount; on the grid, two computations of the
/// same point draw the same pixels, and no point moves by 0.0005 px.
fn on_grid(number: &str) -> String {
    format!("round(nearest, calc(({number}) * 1px), calc(1px / 1024))")
}

/// The outline of the box with its notch, as `shape()` commands along and into the edge.
fn notched_shape(edge: &str, along: f64, depth: f64) -> String {
    let (along, depth) = (js(along), js(depth));
    let place = |a: &str, b: &str| {
        let far = || on_grid(&format!("{depth} - {b}"));
        match edge {
            "top" => format!("{} {}", on_grid(a), on_grid(b)),
            "bottom" => format!("{} {}", on_grid(a), far()),
            "left" => format!("{} {}", on_grid(b), on_grid(a)),
            _ => format!("{} {}", far(), on_grid(a)),
        }
    };
    // Reflected outlines (bottom, left) turn the other way round.
    let reflected = matches!(edge, "bottom" | "left");
    let arc = |a: &str, b: &str, radius: &str, clockwise: bool| {
        let turn = if clockwise == reflected { "ccw" } else { "cw" };
        format!("arc to {} of {} {turn} small", place(a, b), on_grid(radius))
    };
    let (f, r) = ("var(--n-f)", "var(--n-r)");
    let commands = [
        format!("from {}", place("0", "0")),
        format!("line to {}", place("var(--n-c) - var(--n-d)", "0")),
        arc("var(--n-c) - var(--n-ta)", "var(--n-tb)", f, true),
        // The cut circle in two halves, each less than a half turn, through its deepest point.
        arc("var(--n-c)", "var(--n-r) - var(--n-o)", r, false),
        arc("var(--n-c) + var(--n-ta)", "var(--n-tb)", r, false),
        arc("var(--n-c) + var(--n-d)", "0", f, true),
        format!("line to {}", place(&along, "0")),
        format!("line to {}", place(&along, &depth)),
        format!("line to {}", place("0", &depth)),
        "close".to_owned(),
    ];
    format!("shape({})", commands.join(", "))
}

/// The notch of the box's winning values, written once, by the row of its edge. The boxes of
/// these scenes are sized in pixels and have no border or corner radius. A box without a cut
/// circle gets the shape of the whole box, which clips nothing.
fn notch_css(case: &Case) -> Option<Vec<String>> {
    let (width, height) = (case.px("width")?, case.px("height")?);
    let edge = case.word("edgeCutoutEdge")?;
    let (along, depth) = match edge {
        "top" | "bottom" => (width, height),
        "left" | "right" => (height, width),
        _ => return None,
    };
    let mut css = notch_numbers(case, along)?;
    css.push(format!("clip-path: {}", notched_shape(edge, along, depth)));
    Some(css)
}

/// Lengths of about `target` CSS pixels in every unit, in both views.
fn about(target: f64, unit: &str) -> f64 {
    if unit == "percent" {
        (target / WIDTH) * 100.0
    } else {
        (small_length(unit) * target) / 6.0
    }
}

fn notched(own: Vec<Decl>) -> SceneNode {
    let bar = style! {
        marginTop: "20px", marginStart: "20px", width: length(WIDTH, "px"), height: "60px",
        background: "#2050c0", edgeCutoutEdge: "top", edgeCutoutRadius: "14px",
        edgeCutoutMargin: "4px", edgeCutoutFilletRadius: "6px",
    };
    stage([div(over(bar, own)).target()])
}

pub fn rows() -> Table {
    // The edge's row reads the values of the others.
    let part = |target: f64, factor: f64, own: Vec<Decl>| {
        let value = |amount: f64| length(amount, "px");
        row(value(target), value(target * factor), notched(own))
            .amounts(move |unit| Some(about(target, unit)))
            .times(factor)
    };
    let rows: Table = table! {
        edgeCutoutEdge: row("top", "none", notched(Vec::new()))
            .unless("none", "top")
            .draw(|case| notch_css(case).unwrap_or_default()),
        // A centre in a viewport or container unit is 25 to 94 pixels in the narrow and wide
        // views, so that the notch stays on the edge at its value and its contrast in both.
        edgeCutoutCenter: part(40.0, 0.8, Vec::new()).amounts(|unit| {
            Some(if is_screen_unit(unit) { 6.5 } else { about(40.0, unit) })
        }),
        edgeCutoutRadius: part(12.0, 2.0, Vec::new()),
        edgeCutoutMargin: part(6.0, 3.0, Vec::new()),
        edgeCutoutFilletRadius: part(6.0, 2.5, style! { edgeCutoutCenter: "30px" }),
        // A cut circle of 30px, so that the shared clamp cell's 24px still cuts the edge.
        edgeCutoutOffset: part(6.0, 2.0, style! { edgeCutoutRadius: "26px" }),
    };
    let named = |row: super::Row| {
        row.named("notch of the cut circle and its fillets, as the box's border shape")
    };
    rows.into_iter()
        .map(|(property, row)| (property, named(row)))
        .collect()
}
