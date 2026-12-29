//! The color panel with its wheel. AppKit paints the wheel from the hue, the saturation and the
//! brightness of the color, in the color space of the display; here that is sRGB.
use super::colors::{line, radial, see_through};
use super::*;
use fills::{layers, middle, percent, stop};

const PANEL: &str = "color-picker-white";
const ONE: &str = "has:single";
const OPAQUE: &str = "has:opaque";
/// What the platform's faint line lets through of the things it lies on.
const RIM: &str = "$tertiaryLabel";

/// The pure color of a hue, as `#rrggbb`.
fn pure(hue: f64) -> String {
    let channel = |from: f64| {
        let at = (from + hue / 60.) % 6.;
        nearest((1. - at.min(4. - at).clamp(0., 1.)) * 255.) as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(5.), channel(3.), channel(1.))
}
/// The hues of the wheel, clockwise from the top. Between two of the six pure colors AppKit turns
/// slowly near each and fast in the middle: by 3t² - 2t³ of the way at the share t.
fn around() -> F {
    let step = 5;
    let hue = |at: i32| {
        let angle = f64::from((450 - at * step) % 360);
        let share = (angle % 60.) / 60.;
        let turned = angle - angle % 60. + 60. * share * share * (3. - 2. * share);
        stop(
            &pure(turned),
            percent(round(f64::from(at * step) * 100. / 360.)),
        )
    };
    let stops: Vec<_> = (0..=360 / step).map(hue).collect();
    obj! { kind: "conicGradient", fromAngle: 0, center: middle(), stops: stops }
}
fn within(corner: i32) -> F {
    obj! { position: "absolute", left: 1, top: 1, right: 1, bottom: 1, borderRadius: corner }
}
fn plain_part(name: &str, style: F) -> F {
    obj! { name: name, style: style }
}
fn measured_part(name: &str, style: F) -> F {
    obj! { name: name, source: "measured", style: style }
}

/// The wheel in its box, which is a point wider on each side.
fn wheel(f: &Facts) -> Read<F> {
    let white = radial(vec![
        stop("#ffffff", percent(0.)),
        stop("#ffffff00", percent(100.)),
    ]);
    // Two arms of 15 points and a ring of 11, a point wide.
    f.draw(
        "color-cross",
        obj! {
            viewBox: "0 0 15 15", d: "M7.5 0V15M0 7.5H15M7.5 2.5A5 5 0 0 1 7.5 12.5A5 5 0 0 1 7.5 2.5", source: "drawn", stroke: 1,
        },
    )?;
    // Its offset from the middle of the wheel is cut to whole points. On the dark half of the
    // brightness it adds to what is behind it, and takes from it on the bright half.
    let nearer = |edge: &str, other: &str| {
        let place = |edge: &str| {
            let offset = obj! { times: format!("wheel-{edge}"), percent: 100, dp: -2, plus: -6.5, floor: true };
            obj! { [edge]: offset }
        };
        [
            rule([format!("less:wheel-{edge}=0.5")], place(other)),
            rule([format!("!less:wheel-{edge}=0.5")], place(edge)),
        ]
    };
    let cross = obj! {
        name: "cross",
        source: "measured",
        glyph: "color-cross",
        style: obj! { position: "absolute", width: 15, height: 15, color: "#7b7b7b", blendMode: "plus-darker" },
        when: arr![
            Each(nearer("left", "right")),
            Each(nearer("top", "bottom")),
            rule(["less:brightness=0.5"], obj! { blendMode: "plus-lighter" }),
        ],
    };
    let shade = obj! { times: "brightness", by: -1, plus: 1 };
    Ok(obj! {
        name: "wheel",
        source: "measured",
        style: obj! { position: "relative", height: "fill", aspectRatio: 1 },
        parts: [
            measured_part("hues", obj! { _: within(999), fillLayers: layers([around(), white]) }),
            plain_part("shade", obj! { _: within(999), background: "#000000", opacity: shade }),
            plain_part("edge", obj! { _: within(999), border: 1, borderColor: RIM }),
            cross,
        ],
    })
}

/// The bar from the color at its brightest to black.
fn brightness(f: &Facts) -> Read<F> {
    let hue = obj! { author: "accentColor", as: "hue", else: "#ffffff" };
    let share = |name: &str, by: i32| obj! { times: name, by: -by, plus: by };
    let knob = obj! {
        position: "absolute", left: share("brightness", 200), top: -2, width: 8, height: 16, borderRadius: 4,
        background: f.color("colorKnob", PANEL, "knob")?, boxShadow: "0px 0.5px 1px 0px #0000004d",
    };
    Ok(obj! {
        name: "brightness",
        source: "measured",
        style: obj! {
            position: "relative", width: 208, height: 13, borderRadius: 4, marginStart: 11, marginTop: 13, marginBottom: 9, shrink: 0,
        },
        when: [rule([OPAQUE], obj! { marginBottom: 16 })],
        parts: [
            plain_part("hue", obj! { _: within(3), background: hue }),
            plain_part("white", obj! { _: within(3), background: "#ffffff", opacity: share("saturation", 1) }),
            plain_part("black", obj! { _: within(3), fillLayers: layers([line(90, &["#00000000", "#000000"])]) }),
            plain_part("edge", obj! { _: cover(), borderRadius: 4, border: 1, borderColor: RIM }),
            measured_part("middle", obj! { position: "absolute", left: 103, top: 0, width: 2, height: 3, background: "$label" }),
            measured_part("knob", knob),
        ],
    })
}

fn opacity() -> F {
    let label = obj! {
        position: "absolute", left: 10, top: 0.5, fontSize: 11, lineHeight: 14, whiteSpace: "nowrap", color: "$label",
    };
    let share = obj! {
        position: "absolute", left: 170, top: 16, width: 50, height: 22, alignItems: "center", justifyContent: "center",
        fontSize: 11, color: "$label", whiteSpace: "nowrap",
    };
    let numbers = obj! { minimum: 0, maximum: 1, value: obj! { times: "opacity" }, tickMarks: 3 };
    let slider = obj! { kind: "slider", variant: "ticks", size: "small", numbers: numbers, inherit: ["inactive"] };
    obj! {
        name: "opacity",
        source: "measured",
        only: [format!("!{OPAQUE}")],
        style: obj! { position: "relative", height: 48, shrink: 0 },
        parts: [
            obj! { _: measured_part("label", label), text: "Opacity" },
            obj! { _: plain_part("slider", obj! { position: "absolute", left: 10, top: 18, width: 152 }), use: slider },
            obj! {
                _: plain_part("field", obj! { position: "absolute", left: 170, top: 16, width: 50 }),
                use: obj! { kind: "text-field", size: "small", inherit: ["inactive"] },
            },
            obj! { _: measured_part("share", share), text: "{opacity}%" },
        ],
    }
}

/// The color, the button that picks one from the screen, and the colors that the user keeps.
fn kept(f: &Facts) -> Read<F> {
    // A bulb on a collar, and the tube below them as an outline with a filled tip.
    f.draw(
        "color-pipette",
        obj! {
            viewBox: "0 0 14 15",
            d: "M6.4 5.1L6.9 4.7L8.4 4.6L9.2 3A2.15 2.15 0 1 1 12.3 5.7L10.7 6.9L10.5 8.3L9.9 8.8L9.3 8.7L6.4 5.8ZM6.7 6.7L.7 12.7L0 14.2L.3 14.7L2 14.3L2.8 14L8.4 8.4L7.9 7.9L2.6 13.2L1.5 12.9L7.2 7.2Z",
            source: "drawn",
        },
    )?;
    let under = see_through(33. / 31.);
    let under = obj! { _: &under, style: obj! { _: under.at("style"), borderRadius: 6 } };
    let color = obj! {
        _: cover(), borderRadius: 6, background: obj! { author: "accentColor", else: "#ffffff" }, border: 1, borderColor: RIM,
    };
    let well =
        obj! { position: "absolute", left: 17, top: 6, width: 33, height: 31, borderRadius: 6 };
    let pipette = obj! { position: "absolute", left: 57, top: 13, width: 14, height: 15, color: "$secondaryLabel" };
    let place = |at: i32| {
        let style = obj! {
            position: "absolute", width: 13, height: 13, border: 1, borderColor: RIM, borderRadius: 2.5,
            left: 80 + 14 * (at % 10), top: 8 + 14 * (at / 10),
        };
        measured_part("place", style)
    };
    Ok(obj! {
        name: "kept",
        source: "measured",
        style: obj! { position: "relative", height: 77, shrink: 0 },
        parts: arr![
            obj! { _: measured_part("well", well), parts: [under, plain_part("color", color)] },
            obj! { name: "pipette", source: "measured", glyph: "color-pipette", style: pipette },
            Each((0..30).map(place).collect::<Vec<_>>()),
        ],
    })
}

/// The close, minimize and zoom buttons of a window of tools.
fn tool_lights(f: &Facts) -> Read<F> {
    Ok(obj! {
        name: "window-buttons",
        style: obj! { position: "absolute", left: 8, top: 8, gap: 7 },
        parts: window_lights(f, "tool-button", 10., "Tool", PANEL)?,
    })
}

/// The buttons of the pickers, each with the picture its picker gives. The first one is chosen.
fn pickers(f: &Facts) -> Read<F> {
    let own = bars::glass(f)?;
    let seen = f.probe_in("color-picker-bare-pickers", "shape", "dark")?;
    let plate = place(&seen)?;
    let side = 24.;
    let style = obj! {
        position: "absolute", left: (side - plate.width) / 2., top: plate.y - 26., width: plate.width, height: plate.height,
        borderRadius: radius(&seen)?, background: own.fill, _: own.light, boxShadow: own.shadow,
    };
    let plate = obj! {
        name: "plate", source: "measured", only: ["first"], style: style, when: [rule(["inactive"], obj! { boxShadow: "none" })],
    };
    let picker = obj! {
        name: "picker",
        style: obj! { position: "relative", width: side, height: side, alignItems: "center", justifyContent: "center" },
        repeat: "slot:pickers",
        parts: [plate, obj! { name: "picture", style: obj! { position: "relative" }, slot: "item" }],
    };
    Ok(obj! {
        name: "pickers",
        source: "measured",
        only: [format!("!{ONE}")],
        style: obj! { position: "absolute", left: 0, right: 0, top: 26, justifyContent: "center", gap: 20 },
        parts: [picker],
    })
}

pub(super) fn color_panel(f: &Facts) -> Read<F> {
    let frame = f.frame(PANEL)?;
    let tall = f.frame("color-picker-pickers")?.height;
    f.draw("tool-button", light_disc(10.))?;
    let title = obj! {
        position: "absolute", left: 0, right: 0, top: 5, justifyContent: "center", fontSize: 11, lineHeight: 14,
        whiteSpace: "nowrap", color: f.color_of("toolTitle", PANEL, "title")?,
    };
    let bar = obj! {
        name: "bar",
        source: "measured",
        style: obj! { position: "relative", height: 24. + tall - frame.height, shrink: 0 },
        when: [rule([ONE], obj! { height: 24 })],
        parts: [tool_lights(f)?, obj! { _: measured_part("title", title), text: "Colors" }, pickers(f)?],
    };
    // A wheel of odd width stands half a point left of the middle.
    let space = obj! {
        name: "space",
        style: obj! { grow: 1, height: 0, marginTop: 10, marginEnd: 1, justifyContent: "center", alignItems: "start" },
        when: [rule([OPAQUE], obj! { marginEnd: 0 })],
        parts: [wheel(f)?],
    };
    let accessory = obj! {
        name: "accessory", only: ["slot:accessory"], style: obj! { shrink: 0, justifyContent: "center" }, slot: "accessory",
    };
    let line = obj! { height: 1, shrink: 0, background: f.color("panelLine", PANEL, "line")? };
    let content = obj! {
        name: "content",
        style: obj! { direction: "column", alignItems: "stretch", grow: 1, height: 0, paddingX: 10 },
        parts: [space, brightness(f)?, opacity(), accessory, measured_part("line", line)],
    };
    let half = 0.5;
    Ok(obj! {
        source: "colorPanel",
        defaults: obj! {
            saturation: 0, brightness: 1, "wheel-left": half, "wheel-right": half, "wheel-top": half, "wheel-bottom": half, opacity: 1,
        },
        open: [
            obj! { if: ["!accent:any"], what: "The chosen color unless the app gives one: a new panel starts with white" },
            obj! {
                if: arr![format!("!{ONE}"), "!slot:pickers"],
                what: "The pictures on the buttons of the system's pickers are Apple's own artwork, and no public API names them",
            },
            note("The colors that the user keeps in the panel, and a picker other than the wheel"),
            drawn("The pipette"),
        ],
        root: obj! {
            name: "panel",
            source: "measured",
            style: obj! {
                position: "relative", direction: "column", alignItems: "stretch", width: frame.width, height: tall, color: "$label",
            },
            when: [rule([ONE], obj! { height: frame.height })],
            parts: [bar, content, kept(f)?],
        },
    })
}
