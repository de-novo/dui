//! The same painted trough is used horizontally, vertically and with
//! labels. Only horizontal sliders can have pointed knobs and marks.
use super::*;
const SLIDER: &str = "slider";
const VERTICAL: &str = "slider-vertical";
const UP: &str = "variant:vertical";
const AFTER: &str = "slider-marks";
const BEFORE: &str = "slider-marks-before";
const BOTH: &str = "slider-marks-both";
const MARK_A: &str = "has:mark-after-1";
const MARK_B: &str = "has:mark-before-1";
const SLOT_B: &str = "slot:each:mark-before";
const ANY: &str = "has:mark-after-1|mark-before-1";
const WORDS: &str = "slot:each:mark-after|each:mark-before";
const CORNERS: [([&str; 2], &str, &str); 2] = [
    (
        [MARK_A, "!has:mark-before-1"],
        "borderBottomRightRadius",
        AFTER,
    ),
    ([MARK_B, "!has:mark-after-1"], "borderTopLeftRadius", BEFORE),
];
const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];
const EDGE: &str = "0px 0px 0px 1px #0000001a";
const ABS: &str = "absolute";
const DISABLED: &str = "disabled";
fn height(p: Js) -> f64 {
    p.field("height").n()
}
fn width(p: Js) -> f64 {
    p.field("width").n()
}
fn trough(f: Js, id: &'static str) -> Reply {
    frame(f, id, "trough", 0)
}
fn knob(f: Js) -> Reply {
    frame(f, SLIDER, SLIDER, 0)
}
fn rule(terms: Js, style: Js) -> Js {
    object([("if", terms), ("style", style)])
}
fn point(f: Js, corner: &'static str, id: &'static str) -> Reply {
    let seen = probe(f, id, "pointed", "light")?;
    let top = if id == BEFORE {
        seen.at(n(1.)).n() - 18.
    } else {
        seen.at(n(0.)).n()
    };
    let track = trough(f, id)?;
    let p = knob(f)?;
    let plain = y(track) + (height(track) - height(p)) / 2.;
    let beside = (width(p) - 18.) / 2.;
    let down = round(std::f64::consts::FRAC_1_SQRT_2);
    paint(f, AFTER, "indicator", "$text/0.55")?;
    let stop = |token, at| {
        object([
            ("color", t(token)),
            ("start", object([("value", n(at)), ("unit", t("percent"))])),
        ])
    };
    let gradient = object([
        ("kind", t("linearGradient")),
        ("angle", n(135.)),
        (
            "stops",
            list([stop("$knobTop", 26.), stop("$knobLow", 74.)]),
        ),
    ]);
    let layers = object([
        ("kind", t("fillLayers")),
        ("layers", list([object([("paint", gradient)])])),
    ]);
    Ok(object([
        ("square", n(18.)),
        ("margin", list([n(top - plain), n(0.), n(0.), n(beside)])),
        (corner, n(0.)),
        ("transform", object([("rotate", n(45.))])),
        ("borderColor", t("$knobLine")),
        ("background", t("$knobLow")),
        ("fillLayers", layers),
        (
            "boxShadow",
            Js::str(&format!("{down}px {down}px 1px 0px #00000011")),
        ),
    ]))
}
struct Paint {
    track: Js,
    track_when: Js,
    level: Js,
    level_when: Js,
    fill: Js,
    fill_when: Js,
    knob: Js,
    knob_when: Js,
    pointed: Js,
    ring: Option<Js>,
}
fn gtk_paint(f: Js) -> Result<Paint, String> {
    trough(f, SLIDER)?;
    let surface = |id, edge, fill| {
        boxes::style(
            f,
            t(id),
            object([
                ("edge", t(edge)),
                ("fill", t(fill)),
                ("at", t("knobColumn")),
                ("round", Js::TRUE),
            ]),
        )
    };
    let off = "slider-disabled";
    for (key, token) in [
        ("column.edge.0", "$dimLine"),
        ("column.fill.1", "$dim"),
        ("highlight", "$dim"),
    ] {
        paint(f, off, key, token)?;
    }
    for id in ["slider-hovered", "slider-pressed"] {
        surface(id, "$line", "$raised")?;
    }
    let track = bg(paint(f, SLIDER, "trough", "$trough")?);
    let track_when = list([condition(
        DISABLED,
        object([
            ("background", t("$dim")),
            ("border", n(1.)),
            ("borderColor", t("$dimLine")),
        ]),
    )]);
    let level = bg(paint(f, "slider-fill", "level", "$trough")?);
    let fill = bg(paint(f, SLIDER, "highlight", "$accent")?);
    let clear = list([condition(DISABLED, bg(t("#00000000")))]);
    let knob = object([("border", n(1.))]);
    merge(knob, surface(SLIDER, "$line", "$raised")?);
    let knob_when = list([condition(DISABLED, surface(off, "$dimLine", "$dim")?)]);
    let pointed = Js::array();
    for ([first, second], corner, id) in CORNERS {
        push(
            knob_when,
            shown(
                [DISABLED, first, second],
                object([("borderColor", t("$knobDimLine"))]),
            ),
        );
        push(pointed, shown([first, second], point(f, corner, id)?))
    }
    Ok(Paint {
        track,
        track_when,
        level,
        level_when: clear,
        fill,
        fill_when: clear,
        knob,
        knob_when,
        pointed,
        ring: None,
    })
}
fn moved(mut read: impl FnMut(&'static str) -> Reply) -> Reply {
    Ok(list([
        condition("hovered", bg(read("slider-hovered")?)),
        condition("pressed", bg(read("slider-pressed")?)),
    ]))
}
fn plain_paint(f: Js) -> Result<Paint, String> {
    let r = width(knob(f)?) / 2.;
    let track = bg(share(f, SLIDER, "trough")?);
    let track_when = moved(|id| share(f, id, "trough"))?;
    let level = bg(facts::paint(
        f,
        "slider-fill",
        "level",
        t("$text/0.15"),
        object([("ground", track.field("background"))]),
    )?);
    let fill = bg(paint(f, SLIDER, "highlight", "$accent")?);
    let fill_when = moved(|id| paint(f, id, "highlight", "#ffffff/0.1 over $accent"))?;
    let knob = bg(paint(f, SLIDER, "knob", "$knob")?);
    knob.write(
        "boxShadow",
        Js::str(&format!("{EDGE}, 0px 2px 4px 0px #00000033")),
    );
    let knob_when = moved(|id| paint(f, id, "knob", "#ffffff"))?;
    push(
        knob_when,
        condition(DISABLED, object([("boxShadow", t(EDGE))])),
    );
    let pointed = Js::array();
    let edges = Js::array();
    let shift = round(2. * std::f64::consts::FRAC_1_SQRT_2);
    for (states, corner, _) in CORNERS {
        let style = object([
            (corner, n(0.)),
            ("transform", object([("rotate", n(45.))])),
            (
                "boxShadow",
                Js::str(&format!("{EDGE}, {shift}px {shift}px 4px 0px #00000033")),
            ),
        ]);
        push(pointed, shown(states, style));
        push(edges, shown(states, object([(corner, n(0.))])))
    }
    let ring = boxes::ring(
        t("$accentText/0.5"),
        n(r + 2.),
        NONE,
        object([("inset", n(-2.))]),
    );
    ring.write("when", edges);
    Ok(Paint {
        track,
        track_when,
        level,
        level_when: Js::array(),
        fill,
        fill_when,
        knob,
        knob_when,
        pointed,
        ring: Some(ring),
    })
}
fn along(inset: f64, each: bool, less: f64) -> Js {
    let out = percent(if each { "each" } else { "value" });
    let (by, plus) = crate::gtk::slider_offset(inset, less);
    out.write("by", n(by));
    out.write("plus", n(plus));
    if !each {
        out.write("floor", Js::TRUE)
    }
    out
}
fn swapped(vertical: bool, value: Js) -> Js {
    let (side, opposite) = if vertical {
        ("top", "bottom")
    } else {
        ("left", "right")
    };
    condition(INVERTED, object([(side, t("auto")), (opposite, value)]))
}
fn track_parts(p: &Paint, bar: Js, thumb: Js, inset: f64, top: Option<f64>) -> Js {
    let vertical = top.is_none();
    let (end, length) = if vertical {
        ("bottom", "height")
    } else {
        ("right", "width")
    };
    let base = bar.copy();
    base.write(end, n(0.));
    merge(base, p.track);
    let track = part("track", base);
    track.write("when", p.track_when);
    let layer = |name, len, style, rules| {
        let main = bar.copy();
        main.write(length, len);
        merge(main, style);
        let out = if name == "level" {
            only(name, list([t("has:secondary")]), main)
        } else {
            part(name, main)
        };
        let changes = copied(rules);
        push(changes, swapped(vertical, n(0.)));
        out.write("when", changes);
        out
    };
    let level = layer("level", percent("secondaryShare"), p.level, p.level_when);
    let fill = layer("fill", along(inset, false, 0.), p.fill, p.fill_when);
    let half = width(thumb) / 2.;
    let middle = along(inset, false, half);
    let style = object([("position", t(ABS))]);
    if let Some(top) = top {
        style.write("top", n(top + (height(bar) - height(thumb)) / 2.));
        style.write("left", middle)
    } else {
        style.write("left", thumb.field("x"));
        style.write("top", middle)
    }
    style.write("square", thumb.field("width"));
    style.write("borderRadius", n(half));
    merge(style, p.knob);
    let knob = part("knob", style);
    let changes = if vertical {
        Js::array()
    } else {
        copied(p.pointed)
    };
    for state in p.knob_when.items() {
        push(changes, state)
    }
    push(changes, swapped(vertical, middle));
    knob.write("when", changes);
    knob.write("parts", p.ring.map(|ring| list([ring])).unwrap_or(NONE));
    let children = list([track, level, fill, knob]);
    if let Some(top) = top.filter(|_| p.ring.is_none()) {
        let style = object([
            ("inset", NONE),
            ("position", t(ABS)),
            ("left", n(-12.)),
            ("right", n(-12.)),
            ("top", n(top - 12.)),
            ("height", n(height(bar) + 24.)),
        ]);
        push(
            children,
            boxes::ring(t("$ring"), n(13.), list([t("focused")]), style),
        )
    }
    children
}
fn marks(f: Js, before: bool, above: f64, inset: &mut f64) -> Reply {
    let (plain, worded, name, state) = if before {
        (BEFORE, "slider-marks-before-labels", "mark-before", MARK_B)
    } else {
        (AFTER, "slider-marks-labels", "mark-after", MARK_A)
    };
    let track = trough(f, plain)?;
    let line = frame(f, plain, "indicator", 0)?;
    let label = label(f, worded, 0.)?;
    let mark = frame(f, worded, "indicator", 0)?;
    let last = facts::node(f, t(BOTH), t("indicator"), n(-1.))?;
    let after = frame(f, AFTER, "indicator", 0)?;
    let lower = y(last) - y(after);
    if !before {
        *inset = x(after) - x(track)
    }
    let style = object([
        ("position", t(ABS)),
        ("left", n(0.)),
        ("top", n(y(label) - y(mark))),
        ("height", label.field("height")),
        ("width", n(0.)),
        ("justifyContent", t("center")),
        ("whiteSpace", t("nowrap")),
        ("opacity", n(0.55)),
    ]);
    let words = object([
        ("name", t("words")),
        ("only", list([t("slot:each")])),
        ("type", t("body")),
        ("style", style),
        ("slot", t("each")),
    ]);
    let root = only(
        name,
        list([t(state), t("!variant:vertical")]),
        object([
            ("position", t(ABS)),
            ("left", track.field("x")),
            ("right", track.field("x")),
            ("top", line.field("y")),
        ]),
    );
    let rules = Js::array();
    let down = y(line) + if before { 0. } else { lower };
    if !before && lower != 0. {
        push(rules, condition(MARK_B, object([("top", n(down))])))
    }
    push(rules, condition(SLOT_B, object([("top", n(down + above))])));
    root.write("when", rules);
    let style = object([
        ("position", t(ABS)),
        ("left", along(*inset, true, 0.)),
        ("width", line.field("width")),
        ("height", line.field("height")),
    ]);
    let ink = part(
        "line",
        object([
            ("inset", n(0.)),
            ("background", t("$text")),
            ("opacity", n(0.55)),
        ]),
    );
    let child = object([
        ("name", t("mark")),
        ("repeat", Js::str(&format!("each:{name}"))),
        ("style", style),
        ("parts", list([ink, words])),
    ]);
    root.write("parts", list([child]));
    Ok(root)
}
fn value_case(side: &str) -> String {
    format!("slider-value-{side}-value-{side}-1")
}
fn variant(side: &str) -> Js {
    Js::str(&format!("variant:value-{side}"))
}
fn value_node(f: Js, side: &str, key: &'static str) -> Reply {
    facts::node(f, Js::str(&value_case(side)), t(key), n(0.))
}
fn value(f: Js, side: &str, track: Js, inset: f64) -> Reply {
    let name = Js::str(&format!("value-{side}"));
    let value = value_node(f, side, "value")?;
    let only = list([variant(side)]);
    let text = object([("whiteSpace", t("nowrap")), ("opacity", n(0.55))]);
    if matches!(side, "left" | "right") {
        let bar = value_node(f, side, "trough")?;
        if side == "left" {
            text.write("marginEnd", n(x(bar) - x(value) - width(value)))
        } else {
            text.write("marginStart", n(x(value) - x(bar) - width(bar)))
        }
        text.write("alignSelf", t("center"));
        return Ok(object([
            ("name", name),
            ("only", only),
            ("type", t("body")),
            ("style", text),
            ("slot", t("value")),
        ]));
    }
    text.write("pixelSnapping", t("text-nearest-point"));
    let word = object([
        ("name", t("value")),
        ("type", t("body")),
        ("style", text),
        ("slot", t("value")),
    ]);
    let middle = along(inset, false, 0.);
    let at = part(
        "at",
        object([
            ("position", t(ABS)),
            ("left", middle),
            ("width", n(0.)),
            ("justifyContent", t("center")),
        ]),
    );
    at.write("when", list([swapped(false, middle)]));
    at.write("parts", list([word]));
    let style = object([
        ("position", t(ABS)),
        ("left", track.field("x")),
        ("right", track.field("x")),
        ("top", value.field("y")),
    ]);
    Ok(object([
        ("name", name),
        ("only", only),
        ("style", style),
        ("parts", list([at])),
    ]))
}
fn vertical(f: Js, p: &Paint, inset: f64) -> Reply {
    let track = trough(f, VERTICAL)?;
    let thumb = frame(f, VERTICAL, SLIDER, 0)?;
    let bar = object([
        ("position", t(ABS)),
        ("top", n(0.)),
        ("left", track.field("x")),
        ("width", track.field("width")),
        ("borderRadius", n(width(track) / 2.)),
    ]);
    let root = only(
        "upright",
        list([t(UP)]),
        object([
            ("position", t(ABS)),
            ("left", n(0.)),
            ("right", n(0.)),
            ("top", track.field("y")),
            ("bottom", track.field("y")),
        ]),
    );
    root.write("parts", track_parts(p, bar, thumb, inset, None));
    Ok(root)
}
pub(super) fn slider(f: Js, gtk: bool) -> Reply {
    let p = if gtk { gtk_paint(f)? } else { plain_paint(f)? };
    let area = size(f, SLIDER)?;
    let track = trough(f, SLIDER)?;
    let after = y(trough(f, AFTER)?);
    let before = y(trough(f, BEFORE)?);
    let above = y(trough(f, "slider-marks-before-labels")?) - before;
    let margin = |top| object([("marginTop", n(top - y(track)))]);
    let moves = list([condition(ANY, margin(after))]);
    if before != after {
        push(moves, condition(MARK_B, margin(before)))
    }
    push(moves, condition(SLOT_B, margin(before + above)));
    let one = height(size(f, AFTER)?);
    let both = height(size(f, BOTH)?);
    let mut tops = [0.; 4];
    for (index, side) in SIDES.iter().enumerate() {
        tops[index] = y(value_node(f, side, "trough")?)
    }
    let root = part(
        "root",
        object([
            ("height", area.field("height")),
            ("width", t("fill")),
            ("minWidth", n(100.)),
            ("paddingX", track.field("x")),
            ("color", t("$text")),
        ]),
    );
    let rules = Js::array();
    if !gtk {
        push(rules, dim())
    }
    for side in SIDES {
        let style = object([("height", size(f, &value_case(side))?.field("height"))]);
        if matches!(side, "left" | "right") {
            style.write("alignItems", t("stretch"))
        }
        push(rules, rule(list([variant(side)]), style))
    }
    let tall = |v| object([("height", n(v))]);
    push(rules, condition(ANY, tall(one)));
    if both != one {
        push(rules, shown([MARK_A, MARK_B], tall(both)))
    }
    push(rules, condition(WORDS, tall(one + above)));
    if both != one {
        push(rules, shown([MARK_A, MARK_B, WORDS], tall(both + above)))
    }
    push(
        rules,
        shown(["slot:each:mark-after", SLOT_B], tall(both + 2. * above)),
    );
    push(
        rules,
        condition(
            UP,
            object([
                ("width", size(f, VERTICAL)?.field("width")),
                ("minWidth", n(0.)),
                ("height", t("fill")),
                ("minHeight", n(100.)),
                ("paddingX", n(0.)),
            ]),
        ),
    );
    root.write("when", rules);
    let mut inset = 0.;
    let children = list([
        marks(f, false, above, &mut inset)?,
        marks(f, true, above, &mut inset)?,
        value(f, "left", track, inset)?,
    ]);
    let thumb = knob(f)?;
    let horizontal = |state, top| {
        let bar = object([
            ("position", t(ABS)),
            ("left", n(0.)),
            ("top", n(top)),
            ("height", track.field("height")),
            ("borderRadius", n(height(track) / 2.)),
        ]);
        let out = only("area", list([state]), object([("grow", n(1.))]));
        out.write("parts", track_parts(&p, bar, thumb, inset, Some(top)));
        out
    };
    let plain = horizontal(
        t("!variant:vertical|value-top|value-bottom|value-left|value-right"),
        y(track),
    );
    plain.write("when", moves);
    push(children, plain);
    for (side, top) in SIDES.into_iter().zip(tops) {
        push(children, horizontal(variant(side), top))
    }
    for side in ["right", "top", "bottom"] {
        push(children, value(f, side, track, inset)?)
    }
    push(children, vertical(f, &p, inset)?);
    root.write("parts", children);
    let out = measured(root, Js::array());
    out.write("defaults", object([("value", n(0.))]));
    Ok(out)
}
