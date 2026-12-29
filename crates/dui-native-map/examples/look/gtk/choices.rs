//! Switch tracks and thumbs are measured separately. The optional signs
//! are sorted by their horizontal positions, independent of node order.
use super::*;
use parts::*;
const SWITCH: &str = "switch";
const CHECKED: &str = "switch-checked";
const FOCUS: &str = "switch-focused";
const NONE: Js = Js::UNDEFINED;
fn bg(color: Js) -> Js {
    object([("background", color)])
}
fn disabled() -> Js {
    condition("disabled", object([("opacity", n(0.5))]))
}
fn signs(f: Js, gtk: bool) -> Reply {
    let faint = if gtk {
        let color = facts::ink(
            f,
            t("switch-shapes-disabled"),
            t("image"),
            t("$dimText"),
            n(0.),
            n(0.),
        )?;
        object([("color", color), ("opacity", n(0.5))])
    } else {
        NONE
    };
    let id = "switch-shapes";
    let mut on = frame(f, id, "image", 1)?;
    let mut off = frame(f, id, "image", 0)?;
    if x(on) > x(off) {
        std::mem::swap(&mut on, &mut off)
    }
    let edge = f64::from(gtk);
    let sign = |name, p, color, state| {
        let style = object([
            ("square", n(16.)),
            ("position", t("absolute")),
            ("left", n(x(p) - edge)),
            ("top", n(y(p) - edge)),
            ("color", color),
        ]);
        let out = object([
            ("name", t(name)),
            ("style", style),
            ("glyph", t(name)),
            ("only", list([t("has:shapes"), t(state)])),
        ]);
        if gtk {
            out.write("when", list([condition("disabled", faint)]))
        }
        out
    };
    let color = facts::ink(f, t(id), t("image"), t("$text"), n(0.), n(0.))?;
    Ok(list([
        sign("on", on, t("$onAccent"), "checked"),
        sign("off", off, color, "!checked"),
    ]))
}
fn track(f: Js, gtk: bool, style: Js, radius: Js) -> Reply {
    if gtk {
        facts::paint(f, FOCUS, "ringOutside", t("$ring"), NONE)?;
        let groove = |id, edge, fill| -> Reply {
            facts::paint(f, id, "column.fill.1", t(fill), NONE)?;
            Ok(object([("background", t(fill)), ("borderColor", t(edge))]))
        };
        style.write("border", n(1.));
        style.write("borderRadius", radius);
        merge(style, groove(SWITCH, "$line", "$trough")?);
        Ok(list([
            condition("checked", groove(CHECKED, "$accentLine", "$accent")?),
            condition("disabled", groove("switch-disabled", "$line", "$dim")?),
        ]))
    } else {
        style.write("borderRadius", radius);
        let share = |id| facts::share(f, t(id), t("track"), t("text")).map(bg);
        merge(style, share(SWITCH)?);
        let rules = list([
            condition("hovered", share("switch-hovered")?),
            condition("pressed", share("switch-pressed")?),
        ]);
        for (id, state, color) in [
            (CHECKED, None, "$accent"),
            (
                "switch-checked-hovered",
                Some("hovered"),
                "#ffffff/0.1 over $accent",
            ),
            (
                "switch-checked-pressed",
                Some("pressed"),
                "#000000/0.2 over $accent",
            ),
        ] {
            let when = list([t("checked")]);
            if let Some(state) = state {
                push(when, t(state))
            }
            push(
                rules,
                object([
                    ("if", when),
                    ("style", bg(facts::paint(f, id, "track", t(color), NONE)?)),
                ]),
            )
        }
        push(rules, disabled());
        Ok(rules)
    }
}
fn knob(f: Js, gtk: bool, off: Js, on: Js, radius: Js) -> Reply {
    let edge = f64::from(gtk);
    let style = object([
        ("position", t("absolute")),
        ("left", n(x(off) - edge)),
        ("top", n(y(off) - edge)),
        ("square", off.field("width")),
    ]);
    let rules = if gtk {
        let surface = |id, edge, fill| {
            boxes::style(
                f,
                t(id),
                object([
                    ("edge", t(edge)),
                    ("fill", t(fill)),
                    ("at", t("knobColumn")),
                    ("round", Js(2)),
                ]),
            )
        };
        style.write("border", n(1.));
        style.write("borderRadius", radius);
        merge(style, surface(SWITCH, "$line", "$raised")?);
        list([
            condition("hovered", surface("switch-hovered", "$line", "$moved")?),
            condition("pressed", surface("switch-pressed", "$line", "$moved")?),
            condition(
                "checked",
                object([("left", n(x(on) - edge)), ("borderColor", t("$accentLine"))]),
            ),
            condition("disabled", surface("switch-disabled", "$dimLine", "$dim")?),
        ])
    } else {
        let paint = |id, color| facts::paint(f, id, "knob", t(color), NONE);
        style.write("borderRadius", n(off.field("width").n() / 2.));
        style.write("background", paint(SWITCH, "$knob")?);
        style.write("boxShadow", t("0px 2px 4px 0px #00000033"));
        list([
            condition("hovered", bg(paint("switch-hovered", "#ffffff")?)),
            condition("pressed", bg(paint("switch-pressed", "#ffffff")?)),
            condition(
                "checked",
                object([
                    ("left", on.field("x")),
                    ("background", paint(CHECKED, "#ffffff")?),
                ]),
            ),
            condition("disabled", object([("boxShadow", t("none"))])),
        ])
    };
    let out = part("knob", style);
    out.write("when", rules);
    Ok(out)
}
fn toggle(f: Js, gtk: bool) -> Reply {
    let style = case(f, t(SWITCH))?.field("geometry").field("frame").copy();
    let off = frame(f, SWITCH, "slider", 0)?;
    let on = frame(f, CHECKED, "slider", 0)?;
    let radius = n(style.field("height").n() / 2.);
    let root = part("track", style);
    root.write("when", track(f, gtk, style, radius)?);
    let children = signs(f, gtk)?;
    push(children, knob(f, gtk, off, on, radius)?);
    let ring = if gtk {
        boxes::ring(
            t("$ring"),
            n(radius.n() + 2.),
            list([t("focused")]),
            object([("inset", n(-3.))]),
        )
    } else {
        outside(
            facts::paint(f, FOCUS, "ringOutside", t("$accentText/0.5"), NONE)?,
            radius,
            NONE,
        )
    };
    push(children, ring);
    root.write("parts", children);
    Ok(measured(root, Js::array()))
}
pub(super) fn build_toggle(f: Js, gtk: bool) -> Reply {
    toggle(f, gtk)
}
fn mark(f: Js, gtk: bool, check: bool) -> Reply {
    if check {
        let width = frame(f, "checkbox", "check", 0)?.field("width");
        let edge = n(if gtk { -1. } else { -2. });
        let style = object([
            ("position", t("absolute")),
            ("left", edge),
            ("top", edge),
            ("square", width),
        ]);
        let sign = |name, only, glyph| {
            object([
                ("name", t(name)),
                ("only", only),
                ("style", style),
                ("glyph", t(glyph)),
            ])
        };
        Ok(list([
            sign("mark", list([t("checked"), t("!mixed")]), "check"),
            sign("dash", list([t("mixed")]), "dash"),
        ]))
    } else {
        let seen = probe(f, "radio-button-checked", "mark", "light")?;
        let size = if gtk {
            n(crate::nearest(
                2. * (seen.field("area").n() / std::f64::consts::PI).sqrt(),
            ))
        } else {
            seen.field("width")
        };
        let style = object([
            ("square", size),
            ("borderRadius", n(size.n() / 2.)),
            ("background", t("$onAccent")),
        ]);
        let dot = object([
            ("name", t("dot")),
            ("only", list([t("checked")])),
            ("style", style),
        ]);
        if gtk {
            dot.write(
                "when",
                list([condition("disabled", bg(t("$onAccent/0.7")))]),
            )
        }
        Ok(list([dot]))
    }
}
fn choice_box(f: Js, gtk: bool, id: &'static str, width: Js, marks: Js) -> Reply {
    let check = id == "checkbox";
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("square", width),
    ]);
    let radius = || facts::radius(f, t(id), t("radius"), f.field("radiusScale"));
    let share =
        |suffix: &str, key| facts::share(f, Js::str(&format!("{id}{suffix}")), t(key), t("text"));
    let fill = |suffix: &str, edge, token, plain, pressed: bool| -> Reply {
        let name = format!("{id}{suffix}");
        if gtk {
            if pressed && check {
                facts::paint(
                    f,
                    &name,
                    "edge",
                    Js::str(&format!("$pressShade over {token}")),
                    NONE,
                )?;
            }
            let shadow = "0px 1px 0px 0px #0000000c";
            let options = object([
                ("edge", t(edge)),
                ("fill", t(token)),
                ("below", t(if pressed { "none" } else { shadow })),
                ("round", Js(2)),
            ]);
            let s = boxes::style(f, Js::str(&name), options)?;
            s.write(
                "boxShadow",
                t(if pressed {
                    "inset 0px 1px 0px 0px $pressShade"
                } else {
                    shadow
                }),
            );
            Ok(s)
        } else {
            let color = if suffix == "-pressed" {
                share(suffix, "fill")?
            } else {
                facts::paint(f, &name, "fill", t(plain), NONE)?
            };
            Ok(object([
                ("background", color),
                ("borderColor", t("#00000000")),
            ]))
        }
    };
    let hover = if gtk {
        style.write("border", n(1.));
        style.write(
            "borderRadius",
            if check { radius()? } else { n(width.n() / 2.) },
        );
        merge(style, fill("", "$checkLine", "$check", "", false)?);
        fill("-hovered", "$checkLine", "$checkMoved", "", false)?
    } else {
        style.write("borderRadius", radius()?);
        style.write("border", n(2.));
        style.write("borderColor", share("", "edge")?);
        object([("borderColor", share("-hovered", "edge")?)])
    };
    style.write("color", t("$onAccent"));
    let rules = list([
        condition("hovered", hover),
        condition(
            "pressed",
            fill("-pressed", "$checkLine", "$checkPressed", "", true)?,
        ),
    ]);
    for state in ["checked", "mixed"] {
        if !check && state == "mixed" {
            continue;
        }
        for (suffix, extra, token, plain) in [
            ("-checked", None, "$checked", "$accent"),
            (
                "-checked-hovered",
                Some("hovered"),
                "$checkedMoved",
                "#ffffff/0.1 over $accent",
            ),
            (
                "-checked-pressed",
                Some("pressed"),
                "$checkedPressed",
                "#000000/0.2 over $accent",
            ),
        ] {
            let terms = list([t(state)]);
            if let Some(extra) = extra {
                push(terms, t(extra))
            }
            push(
                rules,
                object([
                    ("if", terms),
                    (
                        "style",
                        fill(
                            suffix,
                            "$checkedLine",
                            token,
                            plain,
                            extra == Some("pressed"),
                        )?,
                    ),
                ]),
            )
        }
    }
    if gtk {
        push(
            rules,
            condition(
                "disabled",
                object([("boxShadow", t("none")), ("color", t("$onAccent/0.7"))]),
            ),
        )
    }
    Ok(object([
        ("name", t("box")),
        ("style", style),
        ("when", rules),
        ("parts", marks),
    ]))
}
fn choice(f: Js, gtk: bool, check: bool) -> Reply {
    let marks = mark(f, gtk, check)?;
    let (id, node) = if check {
        ("checkbox", "check")
    } else {
        ("radio-button", "radio")
    };
    let size = case(f, t(id))?.field("geometry").field("frame");
    let shape = frame(f, id, node, 0)?;
    let label = frame(f, id, "label", 0)?;
    let ink = |name, color| facts::ink(f, name, t("label"), t(color), n(0.), n(0.));
    if gtk {
        ink(Js::str(&format!("{id}-disabled")), "$dimText")?;
    }
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", size.field("height")),
        ("paddingX", shape.field("x")),
        ("gap", n(x(label) - x(shape) - shape.field("width").n())),
        ("color", ink(t(id), "$text")?),
    ]);
    let focus = format!("{id}-focused");
    let token = if gtk { "$ring" } else { "$accentText/0.5" };
    facts::paint(f, &focus, "ring", t(token), NONE)?;
    let ring = object([
        (
            "boxShadow",
            Js::str(&format!("inset 0px 0px 0px 2px {token}")),
        ),
        (
            "borderRadius",
            facts::radius(f, Js::str(&focus), t("ringRadius"), f.field("radiusScale"))?,
        ),
    ]);
    let dim = if gtk {
        condition("disabled", object([("color", t("$dimText"))]))
    } else {
        disabled()
    };
    let text = |name| {
        object([
            ("name", t(name)),
            ("style", object([("whiteSpace", t("nowrap"))])),
            ("slot", t(name)),
        ])
    };
    let parts = list([
        choice_box(f, gtk, id, shape.field("width"), marks)?,
        text("label"),
        text("content"),
    ]);
    let root = object([
        ("name", t("root")),
        ("type", t("body")),
        ("style", style),
        ("when", list([condition("focused", ring), dim])),
        ("parts", parts),
    ]);
    Ok(measured(root, Js::array()))
}
pub(super) fn build_checkbox(f: Js, gtk: bool) -> Reply {
    choice(f, gtk, true)
}
pub(super) fn build_radio(f: Js, gtk: bool) -> Reply {
    choice(f, gtk, false)
}
const SEG: &str = "segmented-control";
fn segments(f: Js, gtk: bool) -> Reply {
    let first = frame(f, SEG, "button", 0)?;
    let style = object([("height", first.field("height"))]);
    let group = part("group", style);
    let base = object([
        ("grow", n(1.)),
        ("shrink", n(1.)),
        ("flexBasis", n(0.)),
        ("direction", t("column")),
    ]);
    let item = part("item", base);
    let gaps = Js::array();
    if gtk {
        facts::paint(f, SEG, "joints.0", t("$line"), NONE)?;
        style.write("border", n(1.));
        style.write("borderColor", t("$line"))
    } else {
        let second = frame(f, SEG, "button", 1)?;
        item.write(
            "when",
            list([condition(
                "!first",
                object([("marginStart", n(x(second) - first.field("width").n()))]),
            )]),
        )
    }
    style.write(
        "borderRadius",
        facts::radius(f, t(SEG), t("radius"), f.field("radiusScale"))?,
    );
    style.write("overflow", t("hidden"));
    if gtk {
        style.write("boxShadow", t("0px 1px 0px 0px #00000011"));
        let line = facts::paint(
            f,
            "segmented-control-disabled",
            "joints.0",
            t("$dimLine"),
            NONE,
        )?;
        group.write(
            "when",
            list([
                condition(
                    "inactive",
                    object([("borderColor", t("$dimLine")), ("boxShadow", t("none"))]),
                ),
                condition("disabled", object([("borderColor", line)])),
            ]),
        );
        merge(
            base,
            object([
                ("borderLeftWidth", n(1.)),
                ("borderLeftStyle", t("solid")),
                ("borderLeftColor", t("$line")),
            ]),
        );
        let dim = object([("borderLeftColor", t("$dimLine"))]);
        item.write(
            "when",
            list([
                condition("inactive", dim),
                condition("disabled", dim),
                condition(
                    "first",
                    object([("marginStart", n(-1.)), ("borderLeftColor", t("#00000000"))]),
                ),
            ]),
        );
        push(
            gaps,
            t("The line below the selected button, which GTK leaves out"),
        )
    }
    style.write("color", t("$text"));
    item.write("repeat", t("slot:content"));
    item.write("slot", t("item"));
    item.write("stretch", Js(2));
    group.write("parts", list([item]));
    Ok(measured(group, gaps))
}
// A segment gets only the interior of a plain button. Its group owns
// both the outer border and the divider between successive buttons.
fn interior(style: Js) -> Js {
    let out = Js::object();
    for key in style.keys() {
        if !matches!(key.text().as_str(), "borderColor" | "boxShadow") {
            out.set(key, style.at(key))
        }
    }
    out
}
pub(super) fn states(f: Js, segment: bool) -> Reply {
    let rules = Js::array();
    let selected = if segment { "selected" } else { "checked" };
    let rule = |terms: &[&'static str],
                id,
                fill,
                shadow: bool,
                ink: Option<&'static str>|
     -> Result<(), String> {
        let inactive = terms.contains(&"inactive");
        let edge = if inactive || terms.contains(&"disabled") {
            "$dimLine"
        } else {
            "$line"
        };
        let spec = object([("edge", t(edge)), ("fill", t(fill))]);
        if !shadow {
            spec.write("below", t("none"))
        }
        if inactive {
            spec.write("inactive", Js(2))
        }
        let style = boxes::style(f, t(id), spec)?;
        if let Some(token) = ink {
            style.write(
                "color",
                facts::ink(
                    f,
                    t(id),
                    t("label"),
                    t(token),
                    n(0.),
                    n(f64::from(inactive)),
                )?,
            )
        }
        let when = Js::array();
        for term in terms {
            push(when, t(term))
        }
        push(
            rules,
            object([
                ("if", when),
                ("style", if segment { interior(style) } else { style }),
            ]),
        );
        Ok(())
    };
    rule(&["hovered"], "button-hovered", "$moved", true, None)?;
    rule(&["pressed"], "button-pressed", "$pressed", false, None)?;
    rule(&[selected], "toggle-button-checked", "$on", false, None)?;
    rule(
        &[selected, "hovered"],
        "toggle-button-checked-hovered",
        "$onMoved",
        false,
        None,
    )?;
    rule(
        &[selected, "pressed"],
        "toggle-button-checked-pressed",
        "$onPressed",
        false,
        None,
    )?;
    rule(&["inactive"], "button", "$window", false, Some("$dimText"))?;
    rule(
        &["inactive", "pressed"],
        "button-pressed",
        "$onInactive",
        false,
        None,
    )?;
    rule(
        &["inactive", selected],
        "toggle-button-checked",
        "$onInactive",
        false,
        None,
    )?;
    rule(
        &["disabled"],
        "button-disabled",
        "$dim",
        true,
        Some("$dimText"),
    )?;
    rule(
        &["disabled", selected],
        "toggle-button-checked-disabled",
        "$onDim",
        false,
        None,
    )?;
    rule(
        &["disabled", "inactive"],
        "button-disabled",
        "$dim",
        false,
        Some("$inactiveDimText"),
    )?;
    rule(
        &["disabled", "inactive", selected],
        "toggle-button-checked-disabled",
        "$onInactive",
        false,
        None,
    )?;
    Ok(rules)
}
fn segment(f: Js, gtk: bool) -> Reply {
    let id = "segmented-control-attention";
    let button = frame(f, id, "button", 0)?;
    let around = frame(f, id, "label", 1)?;
    let parts = case(f, t(id))?.field("parts");
    let word = required(parts.field("labels").at(n(1.)), t("frame"));
    let dot = probe(f, id, "dot", "light")?;
    let size = if gtk {
        crate::nearest(dot.field("width").n())
    } else {
        6.
    };
    let edge = 2. * f64::from(gtk);
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("height", n(button.field("height").n() - edge)),
    ]);
    let rules = if gtk {
        merge(
            style,
            interior(boxes::style(
                f,
                t("button"),
                object([("edge", t("$line")), ("fill", t("$raised"))]),
            )?),
        );
        states(f, true)?
    } else {
        let first = parts
            .field("nodes")
            .items()
            .find(|p| p.field("name").text() == "button")
            .unwrap_or(NONE);
        style.write("paddingX", required(required(first, t("content")), t("x")));
        let share = |id, key| facts::share(f, t(id), t(key), t("text"));
        style.write("background", share(SEG, "fills.1")?);
        list([
            condition(
                "hovered",
                bg(share("segmented-control-second-hovered", "fills.1")?),
            ),
            condition("selected", bg(share(SEG, "fills.0")?)),
            disabled(),
        ])
    };
    style.write("color", t("$text"));
    let width = frame(f, SEG, "button", 0)?.field("width").n();
    push(
        rules,
        condition("slot:label", object([("minWidth", n(width - edge))])),
    );
    let words = part(
        "words",
        object([
            ("alignItems", t("center")),
            ("height", around.field("height")),
            ("paddingX", n(x(word) - x(around))),
            ("gap", n(6.)),
        ]),
    );
    let signal = object([
        ("position", t("absolute")),
        ("right", n(0.)),
        ("top", n(y(dot) - y(around))),
        ("square", n(size)),
        ("borderRadius", n(size / 2.)),
        (
            "background",
            t(if gtk { "$attention" } else { "$accentText" }),
        ),
    ]);
    if !gtk {
        signal.write("pixelSnapping", t("half-down"))
    }
    let attention = object([
        ("name", t("attention")),
        ("only", list([t("has:attention"), t("!is:attention=0")])),
        ("style", signal),
    ]);
    let slot = |name, style| object([("name", t(name)), ("style", style), ("slot", t(name))]);
    let text = object([("whiteSpace", t("nowrap"))]);
    words.write(
        "parts",
        list([
            slot("icon", object([("square", n(16.))])),
            slot("label", text),
            slot("content", text),
            attention,
        ]),
    );
    let root = object([
        ("name", t("segment")),
        ("type", t(if gtk { "body" } else { "bold" })),
        ("style", style),
        ("when", rules),
        ("parts", list([words])),
    ]);
    Ok(measured(root, Js::array()))
}
pub(super) fn build_segment(f: Js, gtk: bool) -> Reply {
    segment(f, gtk)
}
pub(super) fn build_segments(f: Js, gtk: bool) -> Reply {
    segments(f, gtk)
}
