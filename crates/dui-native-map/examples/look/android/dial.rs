//! The hand of a dial, which the Android library and Compose turn alike.
use super::writing::*;
use super::*;

/// How far something is turned: by an angle, or by a number of the control.
#[derive(Clone, Copy)]
pub(super) enum Turn {
    Fixed(f64),
    By(&'static str, f64),
}
impl Turn {
    fn js(self) -> Js {
        match self {
            Turn::Fixed(angle) => numeric(angle),
            Turn::By(number, by) => js!({ times: number, by: by }),
        }
    }
    fn back(self) -> Self {
        match self {
            Turn::Fixed(angle) => Turn::Fixed(0. - angle),
            Turn::By(number, by) => Turn::By(number, -by),
        }
    }
    fn number(self) -> &'static str {
        match self {
            Turn::Fixed(_) => "hour",
            Turn::By(number, _) => number,
        }
    }
}
/// The place of a number, from the corner of its dial.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: Js,
}

/// The hand of the dial and the disc at its end, turned by `rotate`. The disc shows what lies
/// under it a second time in its own color, `under`: a copy of the dial, turned back by the
/// same angle and cut off at the disc.
pub(super) fn selector(ink: Js, only: Js, dial: Js, spot: Spot, rotate: Turn, under: Js) -> Js {
    let (hand, centre) = (2., 8.);
    let middle = as_number(dial) / 2.;
    let width = as_number(spot.width);
    let disc = middle - width / 2.;
    let turned = |rotate: Turn| {
        js!({
            transformOriginX: "50%",
            transformOriginY: "50%",
            transform: { rotate: rotate.js() },
        })
    };
    let end = js!({
        name: "disc",
        style: {
            position: "absolute",
            left: disc,
            top: spot.y,
            square: spot.width,
            borderRadius: width / 2.,
            overflow: "hidden",
            background: ink,
        },
    });
    if length(under) > 0 {
        let copy = js!({
            name: "under",
            style: {
                position: "absolute",
                left: -disc,
                top: -spot.y,
                square: dial,
                ..turned(rotate.back()),
            },
            parts: under,
        });
        put(end, "parts", js!([copy]))
    }
    js!({
        name: "selector",
        only: [..only, format!("has:{}", rotate.number())],
        style: { inset: 0, ..turned(rotate) },
        parts: [
            {
                name: "hand",
                style: {
                    position: "absolute",
                    left: middle - hand / 2.,
                    top: spot.y + width / 2.,
                    width: hand,
                    height: middle - spot.y - width / 2.,
                    background: ink,
                },
            },
            {
                name: "centre",
                style: {
                    position: "absolute",
                    left: middle - centre / 2.,
                    top: middle - centre / 2.,
                    square: centre,
                    borderRadius: centre / 2.,
                    background: ink,
                },
            },
            end,
        ],
    })
}
