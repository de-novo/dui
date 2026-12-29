//! Ordered variant and state overrides for both button themes.
use super::*;
use parts::*;
#[path = "combo.rs"]
pub(super) mod combo;
const BUTTON: &str = "button";
const NONE: Js = Js::UNDEFINED;
const CLEAR: &str = "#00000000";
const DISABLED: &str = "disabled";
const FOCUSED: &str = "focused";
const ICON: &str = "slot:icon";
const FLAT: &str = "variant:flat";
fn terms<const N: usize>(names: [&'static str; N]) -> Js {
    list(names.map(t))
}
fn rule<const N: usize>(names: [&'static str; N], style: Js) -> Js {
    object([("if", terms(names)), ("style", style)])
}
fn center() -> Js {
    object([("alignItems", t("center")), ("justifyContent", t("center"))])
}
fn bg(color: Js) -> Js {
    object([("background", color)])
}
fn color(ink: Js) -> Js {
    object([("color", ink)])
}
fn dim() -> Js {
    condition(DISABLED, object([("opacity", n(0.5))]))
}
fn slot(name: &'static str, style: Js) -> Js {
    object([("name", t(name)), ("style", style), ("slot", t(name))])
}
fn text(name: &'static str) -> Js {
    slot(name, object([("whiteSpace", t("nowrap"))]))
}
fn square() -> Js {
    object([("square", n(16.))])
}
fn mark(name: &'static str, glyph: &'static str) -> Js {
    object([("name", t(name)), ("style", square()), ("glyph", t(glyph))])
}
fn size(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?.field("geometry").field("frame"))
}
fn label(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?.field("parts").field("labels").at(n(0.)))
}
fn radius(f: Js, id: &'static str) -> Reply {
    facts::radius(f, t(id), t("radius"), f.field("radiusScale"))
}
fn ink(f: Js, id: &str, token: &'static str, inactive: bool) -> Reply {
    facts::ink(
        f,
        Js::str(id),
        t("label"),
        t(token),
        n(0.),
        n(f64::from(inactive)),
    )
}
fn share(f: Js, id: &str, token: &'static str) -> Reply {
    facts::share(f, Js::str(id), t("fill"), t(token))
}
fn paint(f: Js, id: &str, token: &'static str) -> Reply {
    facts::paint(f, id, "fill", t(token), NONE)
}
fn inside(token: &str) -> Js {
    object([(
        "boxShadow",
        Js::str(&format!("inset 0px 0px 0px 2px {token}")),
    )])
}
fn focus(f: Js, gtk: bool, id: &'static str) -> Reply {
    let token = if gtk { "$ring" } else { "$accentText/0.5" };
    facts::paint(f, id, "ring", t(token), NONE)?;
    Ok(condition(FOCUSED, inside(token)))
}
fn surface(f: Js, id: &'static str) -> Reply {
    boxes::style(
        f,
        t(id),
        object([("edge", t("$line")), ("fill", t("$raised"))]),
    )
}
fn base(f: Js, gtk: bool, id: &'static str) -> Reply {
    let frame = size(f, id)?;
    let first = label(f, id)?;
    let style = center();
    style.write("height", frame.field("height"));
    style.write(
        "paddingX",
        n(if first.yes() {
            x(first.field("frame")) - f64::from(gtk)
        } else {
            0.
        }),
    );
    if gtk {
        style.write("border", n(1.))
    }
    style.write("borderRadius", radius(f, id)?);
    if gtk {
        merge(style, surface(f, id)?);
        style.write("color", t("$text"))
    } else {
        style.write("background", share(f, id, "text")?);
        style.write("color", ink(f, BUTTON, "$text", false)?)
    }
    Ok(style)
}
fn fills(f: Js, id: &'static str) -> Reply {
    let out = Js::array();
    for state in ["hovered", "pressed"] {
        push(
            out,
            condition(state, bg(share(f, &format!("{id}-{state}"), "text")?)),
        )
    }
    Ok(out)
}
fn flat_disabled(f: Js, id: &'static str) -> Reply {
    let opacity = facts::dims(f, t(id), t("$text"), n(0.3))?;
    Ok(condition(DISABLED, object([("opacity", opacity)])))
}
fn adwaita(f: Js) -> Reply {
    let rules = fills(f, BUTTON)?;
    let base = "toggle-button-checked";
    push(rules, condition("checked", bg(share(f, base, "text")?)));
    for state in ["hovered", "pressed"] {
        push(
            rules,
            rule(
                ["checked", state],
                bg(share(f, &format!("{base}-{state}"), "text")?),
            ),
        )
    }
    push(rules, focus(f, false, "button-flat-focused")?);
    let suggested = "variant:suggested";
    let first = bg(paint(f, "button-suggested", "$accent")?);
    first.write("color", ink(f, "button-suggested", "$onAccent", false)?);
    push(rules, condition(suggested, first));
    for (state, token) in [
        ("hovered", "#ffffff/0.1 over $accent"),
        ("pressed", "#000000/0.2 over $accent"),
    ] {
        push(
            rules,
            rule(
                [suggested, state],
                bg(paint(f, &format!("button-suggested-{state}"), token)?),
            ),
        )
    }
    push(
        rules,
        rule([suggested, FOCUSED], object([("boxShadow", t("none"))])),
    );
    let destructive = "variant:destructive";
    let second = bg(share(f, "button-destructive", "errorText")?);
    second.write("color", ink(f, "button-destructive", "$errorText", false)?);
    push(rules, condition(destructive, second));
    for state in ["hovered", "pressed"] {
        push(
            rules,
            rule(
                [destructive, state],
                bg(share(
                    f,
                    &format!("button-destructive-{state}"),
                    "errorText",
                )?),
            ),
        )
    }
    push(
        rules,
        rule([destructive, FOCUSED], inside("$errorText/0.5")),
    );
    push(rules, dim());
    push(rules, condition(FLAT, bg(paint(f, "button-flat", CLEAR)?)));
    for state in ["hovered", "pressed"] {
        push(
            rules,
            rule(
                [FLAT, state],
                bg(share(f, &format!("button-flat-{state}"), "text")?),
            ),
        )
    }
    push(
        rules,
        rule(
            [FLAT, DISABLED],
            flat_disabled(f, "button-flat-disabled")?.field("style"),
        ),
    );
    Ok(rules)
}
fn gtk_rules(f: Js) -> Reply {
    let rules = choices::states(f, false)?;
    for (name, variant) in [
        ("suggested", "variant:suggested"),
        ("destructive", "variant:destructive"),
    ] {
        let base = format!("button-{name}");
        let text = ink(f, &base, "$onAccent", false)?;
        for (state, suffix, edge, fill) in [
            ("!disabled", "", "Line", ""),
            ("hovered", "-hovered", "MovedLine", "Moved"),
            ("pressed", "-pressed", "MovedLine", "Pressed"),
        ] {
            let spec = object([
                ("edge", Js::str(&format!("${name}{edge}"))),
                ("fill", Js::str(&format!("${name}{fill}"))),
            ]);
            if state == "pressed" {
                spec.write("below", t("none"))
            }
            let style = boxes::style(f, Js::str(&format!("{base}{suffix}")), spec)?;
            style.write("color", text);
            push(rules, rule([variant, state], style))
        }
        push(
            rules,
            rule(
                [variant, DISABLED, "inactive"],
                color(ink(f, &format!("{base}-disabled"), "$dimText", true)?),
            ),
        )
    }
    let bare = boxes::flat(t(CLEAR));
    bare.write("borderColor", t(CLEAR));
    bare.write("boxShadow", t("none"));
    push(rules, condition(FLAT, bare));
    for (state, token) in [("hovered", "$flatMoved"), ("pressed", "$flatPressed")] {
        let style = bare.copy();
        style.write(
            "background",
            paint(f, &format!("button-flat-{state}"), token)?,
        );
        push(rules, rule([FLAT, state], style))
    }
    push(rules, rule([FLAT, "inactive"], bare));
    let spec = object([
        ("edge", t("$dimLine")),
        ("fill", t("$onInactive")),
        ("below", t("none")),
        ("inactive", Js::TRUE),
    ]);
    push(
        rules,
        rule(
            [FLAT, "inactive", "pressed"],
            boxes::style(f, t("button-flat-pressed"), spec)?,
        ),
    );
    Ok(rules)
}
pub(super) fn button(f: Js, gtk: bool, id: &'static str) -> Reply {
    let r = if !gtk { radius(f, BUTTON)? } else { NONE };
    let style = base(f, gtk, id)?;
    style.write("gap", n(6.));
    let rules = if gtk { gtk_rules(f)? } else { adwaita(f)? };
    push(
        rules,
        rule(
            [ICON, "!slot:label|content"],
            object([
                ("paddingX", n(0.)),
                ("width", size(f, "icon-button")?.field("width")),
            ]),
        ),
    );
    let icon = slot("icon", square());
    if gtk {
        icon.write("when", list([dim()]))
    }
    let children = list([icon, text("label"), text("content")]);
    let rings = Js::array();
    if gtk {
        let r = radius(f, BUTTON)?;
        for (name, token) in [
            ("button-focused", "$ring over $raised"),
            ("button-suggested-focused", "$ringOnColor over $suggested"),
            (
                "button-destructive-focused",
                "$ringOnColor over $destructive",
            ),
        ] {
            facts::paint(f, name, "ring", t(token), NONE)?;
        }
        push(
            rings,
            boxes::ring(
                t("$ring"),
                r,
                terms([FOCUSED, "!variant:suggested|destructive"]),
                NONE,
            ),
        );
        let ring = boxes::ring(
            t("$ringOnColor"),
            r,
            terms([FOCUSED, "variant:suggested|destructive"]),
            NONE,
        );
        ring.write("name", t("ring-on-color"));
        push(rings, ring)
    } else {
        let color = facts::paint(
            f,
            "button-suggested-focused",
            "ringOutside",
            t("$accentText/0.5"),
            NONE,
        )?;
        push(
            rings,
            outside(color, r, terms([FOCUSED, "variant:suggested"])),
        )
    }
    if id == "menu-button" {
        let word = required(label(f, id)?, t("frame"))?;
        let arrow = frame(f, id, "arrow", 0)?;
        style.write("gap", n(x(arrow) - x(word) - word.field("width").n()));
        let arrow = mark("arrow", "down");
        arrow.write("only", terms(["!slot:icon"]));
        push(children, arrow)
    }
    for p in rings.items() {
        push(children, p)
    }
    let root = object([
        ("name", t("button")),
        ("type", t(if gtk { "body" } else { "bold" })),
        ("style", style),
        ("when", rules),
        ("parts", children),
    ]);
    Ok(measured(root, Js::array()))
}
fn dialog(f: Js, gtk: bool) -> Reply {
    if gtk {
        facts::paint(f, "alert-dialog-info", "action", t("$raised"), NONE)?;
        button(f, true, BUTTON)
    } else {
        overlays::action(f, button(f, false, BUTTON)?)
    }
}
pub(super) fn build_dialog_action(f: Js, gtk: bool) -> Reply {
    dialog(f, gtk)
}
pub(super) fn build_button(f: Js, gtk: bool) -> Reply {
    button(f, gtk, BUTTON)
}
pub(super) fn build_menu_button(f: Js, gtk: bool) -> Reply {
    button(f, gtk, "menu-button")
}
fn color_button(f: Js, gtk: bool) -> Reply {
    let id = "color-button";
    let area = size(f, id)?;
    let inner = if gtk {
        frame(f, id, "colorswatch", 0)?
    } else {
        required(
            case(f, t(id))?.field("parts").field("nodes").at(n(1.)),
            t("content"),
        )?
    };
    let accent = || -> Reply {
        Ok(object([
            ("author", t("accentColor")),
            ("else", probe(f, id, "swatch", "light")?),
        ]))
    };
    let swatch = if gtk {
        let fill = accent()?;
        let token = format!("$swatchLine over {}", fill.field("else").text());
        facts::paint(f, id, "swatchColumn.edge.0", Js::str(&token), NONE)?;
        fill
    } else {
        NONE
    };
    let style = base(f, gtk, id)?;
    if gtk {
        style.write("paddingX", n(0.))
    }
    style.write("width", area.field("width"));
    let rules = if gtk {
        choices::states(f, false)?
    } else {
        let rules = fills(f, BUTTON)?;
        push(rules, focus(f, false, "button-flat-focused")?);
        push(rules, dim());
        rules
    };
    let shape = object([
        ("width", inner.field("width")),
        ("height", inner.field("height")),
    ]);
    let part = part("swatch", shape);
    let children = list([part]);
    if gtk {
        shape.write("background", swatch);
        shape.write(
            "boxShadow",
            t("inset 0px 0px 0px 1px $swatchLine, 0px 1px 0px 0px $swatchLight"),
        );
        part.write(
            "when",
            list([condition(
                DISABLED,
                object([
                    ("opacity", n(0.5)),
                    ("boxShadow", t("inset 0px 0px 0px 1px #00000099")),
                ]),
            )]),
        );
        push(
            children,
            boxes::ring(t("$ring"), radius(f, BUTTON)?, NONE, NONE),
        )
    } else {
        shape.write(
            "borderRadius",
            facts::radius(f, t(id), t("swatchRadius"), f.field("radiusScale"))?,
        );
        shape.write("background", accent()?)
    }
    let root = object([
        ("name", t("button")),
        ("style", style),
        ("when", rules),
        ("parts", children),
    ]);
    Ok(measured(
        root,
        terms(["The chosen color unless the app gives one as its accent color"]),
    ))
}
fn volume(f: Js, gtk: bool) -> Reply {
    let id = "volume-button";
    let area = size(f, id)?;
    let style = center();
    if gtk {
        style.write("width", area.field("width"));
        style.write("height", area.field("height"))
    } else {
        style.write("square", area.field("width"))
    }
    style.write("borderRadius", radius(f, "volume-button-hovered")?);
    style.write("color", t("$text"));
    let rules = if gtk {
        let image =
            |id, token, inactive| facts::ink(f, t(id), t("image"), t(token), n(0.), n(inactive));
        let off = "volume-button-disabled";
        list([
            condition(
                "hovered",
                bg(paint(f, "volume-button-hovered", "$flatMoved")?),
            ),
            condition("pressed", bg(t("$flatPressed"))),
            condition(
                "inactive",
                object([
                    ("background", t(CLEAR)),
                    ("color", image(id, "$dimText", 1.)?),
                ]),
            ),
            condition(DISABLED, color(image(off, "$dimText", 0.)?)),
            rule(
                [DISABLED, "inactive"],
                color(image(off, "$inactiveDimText", 1.)?),
            ),
            focus(f, true, "button-flat-focused")?,
        ])
    } else {
        let rules = fills(f, "button-flat")?;
        push(rules, focus(f, false, "button-flat-focused")?);
        push(rules, flat_disabled(f, "volume-button-disabled")?);
        rules
    };
    let icon = slot("icon", square());
    icon.write("only", terms([ICON]));
    let speaker = mark("speaker", "volume");
    speaker.write("only", terms(["!slot:icon"]));
    if gtk {
        for p in [icon, speaker] {
            p.write("when", list([dim()]))
        }
    }
    let root = object([
        ("name", t("button")),
        ("style", style),
        ("when", rules),
        ("parts", list([icon, speaker])),
    ]);
    let open = object([
        ("if", terms(["!slot:icon"])),
        (
            "what",
            t("The outline of the symbolic icon; an equivalent simple shape is drawn"),
        ),
    ]);
    Ok(measured(root, list([open])))
}
fn link(f: Js, gtk: bool) -> Reply {
    let style = center();
    style.write("minHeight", size(f, "link")?.field("height"));
    style.write(
        "paddingX",
        required(label(f, "link")?, t("frame"))?.field("x"),
    );
    style.write("borderRadius", radius(f, BUTTON)?);
    style.write(
        "color",
        ink(f, "link", if gtk { "$link" } else { "$accentText" }, false)?,
    );
    let rules = Js::array();
    if gtk {
        push(
            rules,
            condition("inactive", color(ink(f, "link", "$dimText", true)?)),
        );
        let fill = facts::paint(
            f,
            "link-pressed",
            "fill",
            t("$onInactive"),
            object([("inactive", Js::TRUE)]),
        )?;
        push(
            rules,
            rule(
                ["pressed", "inactive"],
                object([
                    ("background", fill),
                    ("boxShadow", t("inset 0px 0px 0px 1px $dimLine")),
                ]),
            ),
        )
    }
    push(
        rules,
        condition(
            "is:visited=1",
            color(ink(f, "link-visited", "$visited", false)?),
        ),
    );
    push(
        rules,
        condition(
            "hovered",
            color(ink(
                f,
                "link-hovered",
                if gtk {
                    "$linkMoved"
                } else {
                    "$accentTextHovered"
                },
                false,
            )?),
        ),
    );
    let off = color(ink(
        f,
        "link-disabled",
        if gtk { "$linkDim" } else { "$text/0.5" },
        false,
    )?);
    if !gtk {
        off.write(
            "opacity",
            facts::dims(f, t("link-disabled"), t("$text/0.5"), n(0.3))?,
        )
    }
    push(rules, condition(DISABLED, off));
    if gtk {
        push(
            rules,
            rule(
                [DISABLED, "inactive"],
                color(ink(f, "link-disabled", "$inactiveDimText", true)?),
            ),
        )
    }
    push(
        rules,
        focus(
            f,
            gtk,
            if gtk {
                "link-focused"
            } else {
                "button-flat-focused"
            },
        )?,
    );
    let words = object([
        ("whiteSpace", t("nowrap")),
        ("textDecorationLine", t("underline")),
    ]);
    let children = list([slot("label", words), slot("content", words)]);
    Ok(measured(
        object([
            ("name", t("link")),
            ("type", t("body")),
            ("style", style),
            ("when", rules),
            ("parts", children),
        ]),
        Js::array(),
    ))
}
pub(super) fn build_color_button(f: Js, gtk: bool) -> Reply {
    color_button(f, gtk)
}
pub(super) fn build_volume_button(f: Js, gtk: bool) -> Reply {
    volume(f, gtk)
}
pub(super) fn build_link(f: Js, gtk: bool) -> Reply {
    link(f, gtk)
}
