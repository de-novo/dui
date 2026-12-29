//! The bar below a page that paints its own shadow, and the cut it has for a floating button. The
//! outline is that of `BottomAppBarTopEdgeTreatment`: an arc around the button, or two with a
//! line between them for a button with corners, and a small arc on each side up to the edge.
//! https://github.com/material-components/material-components-android/blob/1.14.0/lib/java/com/google/android/material/bottomappbar/BottomAppBarTopEdgeTreatment.java
use super::*;

fn round(value: f64) -> f64 {
    rounded(value, 1000.)
}
/// Half the width of the piece of the bar that holds the cut.
const HALF: f64 = 48.;
/// With `fabAlignmentMode="end"` the middle of the button is this far from the end of the bar.
const FROM_END: f64 = 60.;
const BUTTON: &str = "slot:floating-button";
const NO_BUTTON: &str = "!slot:floating-button";
const END: &str = "is:button-end=1";

/// A cut: the radius of its large arcs, half the line between them, the radius of the small
/// ones, where these begin and where they meet the large ones, and the place of the button.
pub(in super::super) struct Cut {
    radius: f64,
    line: f64,
    edge: f64,
    start: f64,
    side: f64,
    down: f64,
    top: f64,
    size: f64,
}
impl Cut {
    /// The cut for a button of `size` with `room` around it and small arcs of `edge`. `lift` is
    /// how far the middle of the button stands above the edge of the bar.
    pub(in super::super) fn new(size: f64, corner: f64, room: f64, edge: f64, lift: f64) -> Self {
        let radius = corner + room;
        let line = size / 2. - corner;
        let reach = radius + edge;
        let across = (reach * reach - edge * edge).sqrt();
        Self {
            radius,
            line,
            edge,
            start: line + across,
            side: line + across * (1. - edge / reach),
            down: (edge * radius) / reach,
            top: -lift - size / 2.,
            size,
        }
    }

    /// The top of the bar with the cut, as a picture that is as high as the cut is deep.
    pub(in super::super) fn glyph(&self) -> Js {
        let place = |x: f64, y: f64| format!("{} {}", shown(round(HALF + x)), shown(round(y)));
        let (edge, radius) = (shown(self.edge), shown(self.radius));
        let small = |x, y| format!("A{edge} {edge} 0 0 1 {}", place(x, y));
        let large = |x, y| format!("A{radius} {radius} 0 0 0 {}", place(x, y));
        let width = shown(2. * HALF);
        let path = [
            format!("M0 0H{}", shown(round(HALF - self.start))),
            small(-self.side, self.down),
            large(-self.line, self.radius),
            format!("H{}", shown(HALF + self.line)),
            large(self.side, self.down),
            small(self.start, 0.),
            format!("H{width}V{radius}H0Z"),
        ];
        js!({ viewBox: format!("0 0 {width} {radius}"), d: path.concat(), source: "drawn" })
    }
}

/// The room before the actions, which stand at the start of the bar when the button is at its end.
pub(in super::super) fn before_actions(only: Js) -> Js {
    js!({ name: "space", only: [..only, format!("!{END}")], style: { grow: 1 } })
}
/// A part whose sides follow the middle of the button, which stands in the middle of the bar or
/// at its end; `sides` gives how far they are from it.
fn following(one: Js, sides: &[(&str, f64)]) -> Js {
    let style = |percent: i32, less: f64| {
        let out = fresh();
        for &(side, shift) in sides {
            put(
                out,
                side,
                js!({ percent: percent, dp: round(shift - less) }),
            )
        }
        out
    };
    js!({
        ..one,
        style: { ..one.need("style"), ..style(50, 0.) },
        when: [..listed(one.need("when")), rule(js!([END]), style(100, FROM_END))],
    })
}

/// The library's own shadow is black, lower than the bar and fainter over its reach.
const SHADE: [(&str, f64); 3] = [("#00000044", 0.), ("#00000014", 0.5), ("#00000000", 1.)];
fn stops_of(place: impl Fn(f64) -> f64) -> Js {
    let out = array();
    for (color, share) in SHADE {
        let start = round(100. * place(share));
        append(
            out,
            js!({ color: color, start: { value: start, unit: "percent" } }),
        )
    }
    out
}
fn painted(style: Js, paint: Js) -> Js {
    js!({
        name: "shade",
        style: {
            position: "absolute",
            ..style,
            fillLayers: { kind: "fillLayers", layers: [{ paint: paint }] },
        },
    })
}
fn strip(angle: i32, style: Js) -> Js {
    let stops = stops_of(|share| share);
    painted(
        style,
        js!({ kind: "linearGradient", angle: angle, stops: stops }),
    )
}
/// A piece of a disc of `radius` around the corner `x`, `y` of its box.
fn disc(style: Js, x: i32, y: i32, radius: f64, stops: Js) -> Js {
    let paint = js!({
        kind: "radialGradient",
        shape: "circle",
        extent: "farthestSide",
        radius: { x: { value: radius, unit: "dp" }, y: { value: radius, unit: "dp" } },
        center: { x: { alignment: x }, y: { alignment: y } },
        stops: stops,
    });
    painted(style, paint)
}

/// A shadow that lies `down` lower than the bar and reaches `reach` around it.
#[derive(Clone, Copy)]
pub(in super::super) struct Shadow {
    pub(in super::super) reach: f64,
    pub(in super::super) down: f64,
}
/// The shadow around the cut: outside the small arcs, and inside the large ones.
fn cut_shadow(Shadow { reach, down }: Shadow, cut: &Cut) -> Js {
    let (radius, edge) = (cut.radius, cut.edge);
    let out = edge + reach;
    let outside = || stops_of(|share| (edge + share * reach) / out);
    let inside = || {
        let stops = array();
        let shades = entries(stops_of(|share| (radius - share * reach) / radius));
        for stop in shades.rev() {
            append(stops, stop)
        }
        stops
    };
    let parts = array();
    for side in ["left", "right"] {
        let at_left = side == "left";
        append(
            parts,
            js!({
                name: "clip",
                style: {
                    position: "absolute",
                    top: down - reach,
                    height: reach + cut.down,
                    width: out,
                    overflow: "hidden",
                    [side]: round(HALF - cut.start),
                },
                parts: [disc(
                    js!({ top: 0, left: 0, square: out }),
                    i32::from(!at_left),
                    1,
                    out,
                    outside(),
                )],
            }),
        );
        append(
            parts,
            js!({
                name: "clip",
                style: {
                    position: "absolute",
                    top: down + cut.down,
                    height: radius - cut.down,
                    width: radius,
                    overflow: "hidden",
                    [side]: HALF - cut.line - radius,
                },
                parts: [disc(
                    js!({ top: -cut.down, left: 0, square: radius }),
                    i32::from(at_left),
                    0,
                    radius,
                    inside(),
                )],
            }),
        );
    }
    if cut.line != 0. {
        let beside = HALF - cut.line;
        let top = down + radius - reach;
        append(
            parts,
            strip(
                0,
                js!({ left: beside, right: beside, top: top, height: reach }),
            ),
        );
    }
    let around = js!({
        name: "cut",
        only: [BUTTON],
        style: { position: "absolute", top: 0, bottom: 0, width: 2. * HALF },
        parts: parts,
    });
    following(around, &[("left", -HALF)])
}

/// The shadow of the bar, the same on all sides, and around its cut.
pub(in super::super) fn bar_shadow(shadow: Shadow, cut: &Cut, only: Js) -> Js {
    let Shadow { reach, down } = shadow;
    let above = || js!({ top: down - reach, height: reach });
    let below = || js!({ bottom: -down - reach, height: reach });
    let upright = js!({ width: reach, top: down, bottom: -down });
    let corner = |style: Js, x, y| {
        let stops = stops_of(|share| share);
        disc(js!({ ..style, width: reach }), x, y, reach, stops)
    };
    let over = strip(0, js!({ left: 0, right: 0, ..above() }));
    let beside = |side: &str| {
        let one = strip(0, above());
        js!({ ..one, only: [BUTTON], style: { ..one.need("style"), [side]: 0 } })
    };
    js!({
        name: "shadow",
        only: only,
        style: { inset: 0 },
        parts: [
            { ..over, only: [NO_BUTTON] },
            following(beside("left"), &[("width", -cut.start)]),
            following(beside("right"), &[("left", cut.start)]),
            cut_shadow(shadow, cut),
            strip(180, js!({ left: 0, right: 0, ..below() })),
            strip(270, js!({ left: -reach, ..upright })),
            strip(90, js!({ right: -reach, ..upright })),
            corner(js!({ left: -reach, ..above() }), 1, 1),
            corner(js!({ right: -reach, ..above() }), 0, 1),
            corner(js!({ left: -reach, ..below() }), 1, 0),
            corner(js!({ right: -reach, ..below() }), 0, 0),
            {
                name: "shade",
                style: {
                    position: "absolute",
                    left: 0,
                    right: 0,
                    bottom: -down,
                    height: down,
                    background: SHADE[0].0,
                },
            },
        ],
    })
}

/// The ground of the bar in `paint`, whole or in pieces around the cut that `glyph` draws.
/// `others` are the colors of its other forms, by their conditions.
pub(in super::super) fn bar_ground(
    paint: Js,
    others: &[(Js, Js)],
    cut: &Cut,
    glyph: &str,
    only: Js,
) -> Js {
    let filled = |one: Js, property: &str| {
        let when = array();
        for &(conditions, color) in others {
            append(when, rule(conditions, js!({ [property]: color })))
        }
        js!({ ..one, style: { ..one.need("style"), [property]: paint }, when: when })
    };
    let piece = |style: Js| {
        let place = js!({ position: "absolute", top: 0, bottom: 0, ..style });
        filled(js!({ name: "piece", style: place }), "background")
    };
    let picture = js!({
        name: "cut",
        style: { position: "absolute", top: 0, left: 0, width: 2. * HALF, height: cut.radius },
        glyph: glyph,
    });
    let middle = js!({
        name: "piece",
        style: { position: "absolute", top: 0, bottom: 0, width: 2. * HALF },
        parts: [
            filled(picture, "color"),
            piece(js!({ left: 0, right: 0, top: cut.radius })),
        ],
    });
    let whole = js!({ name: "ground", only: [..only, NO_BUTTON], style: { inset: 0 } });
    js!([
        filled(whole, "background"),
        {
            name: "ground",
            only: [..only, BUTTON],
            style: { inset: 0 },
            parts: [
                following(piece(js!({ left: 0 })), &[("width", -HALF)]),
                following(middle, &[("left", -HALF)]),
                following(piece(js!({ right: 0 })), &[("left", HALF)]),
            ],
        },
    ])
}

/// The button in the cut.
pub(in super::super) fn button_in_cut(cut: &Cut, only: Js) -> Js {
    let button = js!({
        name: "floating-button",
        only: [..only, BUTTON],
        style: { position: "absolute", top: cut.top },
        slot: "floating-button",
    });
    following(button, &[("left", -cut.size / 2.)])
}
