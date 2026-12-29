//! The corners and the outlines the host recorded, written as the styles of a look, and the
//! caret of a field being typed into.
use super::*;

/// Four corners, clockwise from the top left. Corners that are the same need one style only.
pub(super) fn corners(all: Js) -> Outcome {
    Ok(js!({
        borderTopLeftRadius: taken(all, 0)?,
        borderTopRightRadius: taken(all, 1)?,
        borderBottomRightRadius: taken(all, 2)?,
        borderBottomLeftRadius: taken(all, 3)?,
    }))
}

/// The path of a closed shape of cubic curves, whose unit square becomes a square of `size`
/// in the middle of a box of `box_size`.
pub(super) fn outline(curves: Js, size: f64, box_size: f64) -> String {
    let place = |curve: Js, at: u32| {
        let value = as_number(strict_get(curve, numeric(f64::from(at))));
        shown(rounded((value - 0.5) * size + box_size / 2., 1000.))
    };
    let point = |curve: Js, at: u32| format!("{} {}", place(curve, at), place(curve, at + 1));
    let mut out = format!("M{}", point(strict_get(curves, numeric(0.)), 0));
    for curve in each(curves, "map") {
        out += &format!("C{}", [2, 4, 6].map(|at| point(curve, at)).join(" "));
    }
    out + "Z"
}

/// A caret is this wide (text-field-compose-label-focused-light@2x, columns 48 and 49).
const WIDTH: i32 = 1;

/// A caret `height` dp tall, `top` dp under the top of the line it stands in, as Compose draws
/// it in the picture taken while it is on: a line in the color of the focus. It takes no room,
/// so the text keeps its place.
pub(super) fn caret(color: Js, height: impl Written, top: f64, only: Js) -> Js {
    js!({
        name: "caret-place",
        style: { width: 0, height: 0, alignSelf: "start" },
        parts: [{
            name: "caret",
            style: {
                position: "absolute",
                left: 0,
                top: top,
                width: WIDTH,
                height: height,
                background: color,
            },
        }],
        only: only,
    })
}
