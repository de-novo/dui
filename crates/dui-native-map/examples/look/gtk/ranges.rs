//! Progress, continuous and discrete gauges, spinners and scroll thumbs.
#[path = "slider.rs"]
mod slider;
use super::*;
use parts::*;
const NONE: Js = Js::UNDEFINED;
const INVERTED: &str = "has:inverted";
const PLAIN: &str = "!variant:cell";
const PROGRESS: &str = "progress-bar";
const GAUGE: &str = "gauge-20";
const FULL: &str = "is:value=1";
fn bg(color: Js) -> Js {
    object([("background", color)])
}
fn shown<const N: usize>(states: [&'static str; N], style: Js) -> Js {
    object([("if", list(states.map(t))), ("style", style)])
}
fn only(name: &'static str, states: Js, style: Js) -> Js {
    object([("name", t(name)), ("only", states), ("style", style)])
}
fn gap(terms: Js, what: &'static str) -> Js {
    object([("if", terms), ("what", t(what))])
}
fn dim() -> Js {
    condition("disabled", object([("opacity", n(0.5))]))
}
fn size(f: Js, id: &str) -> Reply {
    Ok(case(f, Js::str(id))?.field("geometry").field("frame"))
}
fn label(f: Js, id: &str, at: f64) -> Reply {
    required(
        case(f, Js::str(id))?
            .field("parts")
            .field("labels")
            .at(n(at)),
        t("frame"),
    )
}
fn paint(f: Js, id: &str, key: &str, token: &'static str) -> Reply {
    facts::paint(f, id, key, t(token), NONE)
}
fn share(f: Js, id: &'static str, key: &'static str) -> Reply {
    facts::share(f, t(id), t(key), t("text"))
}
fn radius(f: Js, id: &'static str) -> Reply {
    facts::radius(f, t(id), t("radius"), f.field("radiusScale"))
}
fn percent(key: &'static str) -> Js {
    object([("times", t(key)), ("percent", n(100.))])
}
fn from_end() -> Js {
    condition(INVERTED, object([("justifyContent", t("end"))]))
}
fn base(gauge: bool) -> Js {
    let style = object([
        ("direction", t("column")),
        ("width", t("fill")),
        ("minWidth", n(150.)),
    ]);
    if gauge {
        style.write("gap", n(4.))
    }
    style.write("color", t("$text"));
    part("box", style)
}
fn track(f: Js, gtk: bool, height: Js, r: Js, full: Option<Js>) -> Reply {
    let id = if full.is_some() { GAUGE } else { PROGRESS };
    let token = if full.is_some() {
        "$gaugeTrough"
    } else {
        "$trough"
    };
    let background = if gtk {
        paint(f, id, "track", token)?
    } else {
        share(f, id, "track")?
    };
    let style = object([
        ("height", height),
        ("borderRadius", r),
        ("background", background),
    ]);
    let rules = Js::array();
    let states = Js::array();
    if gtk && full.is_none() {
        push(
            rules,
            condition(
                "disabled",
                object([
                    ("background", t("$dim")),
                    ("boxShadow", t("inset 0px 0px 0px 1px $dimLine")),
                ]),
            ),
        );
        push(states, condition("disabled", bg(t("$dimText"))))
    } else {
        style.write("overflow", t("hidden"))
    }
    push(rules, from_end());
    let root = only(
        "track",
        list([t(if full.is_some() {
            "!variant:discrete"
        } else {
            PLAIN
        })]),
        style,
    );
    root.write("when", rules);
    let visible = list([t("has:value")]);
    if !gtk || full.is_none() {
        push(visible, t("!indeterminate"))
    }
    let fill = object([("height", height), ("width", percent("value"))]);
    if gtk {
        fill.write("borderRadius", r)
    }
    fill.write("background", paint(f, id, "fill", "$accent")?);
    if !gtk {
        fill.write("borderRadius", r)
    }
    if let Some(full) = full {
        push(states, condition(FULL, full))
    }
    let bar = only("fill", visible, fill);
    bar.write("when", states);
    root.write("parts", list([bar]));
    Ok(root)
}
fn progress(f: Js, gtk: bool) -> Reply {
    let id = "progress-bar-text";
    let word = label(f, id, 0.)?;
    let mut height = NONE;
    if gtk {
        height = frame(f, PROGRESS, "trough", 0)?.field("height");
        for (key, token) in [
            ("column.edge.0", "$dimLine"),
            ("column.fill.1", "$dim"),
            ("fill", "$dimText"),
        ] {
            paint(f, "progress-bar-disabled", key, token)?;
        }
    }
    let root = base(false);
    let cell = object([
        ("width", t("auto")),
        ("grow", n(1.)),
        ("minWidth", n(0.)),
        ("minHeight", label(f, "tree", 0.)?.field("height")),
    ]);
    if gtk {
        cell.write("color", t("$viewText"))
    }
    let start = probe(f, "tree-progress-natural", "bar.start", "light")?.n();
    cell.write(
        "marginX",
        n(start - if gtk { 4. } else { x(label(f, "tree", 1.)?) }),
    );
    let rules = Js::array();
    if !gtk {
        push(rules, dim())
    }
    push(rules, condition("variant:cell", cell));
    root.write("when", rules);
    let style = object([
        ("justifyContent", t("center")),
        ("height", word.field("height")),
    ]);
    if gtk {
        style.write(
            "color",
            facts::ink(f, t(id), t("text"), t("$text/0.4"), n(0.), n(0.))?,
        )
    } else {
        style.write("opacity", n(0.55))
    }
    let text = object([
        ("name", t("text")),
        ("only", list([t(PLAIN)])),
        ("type", t("small")),
        ("style", style),
        ("slot", t("text")),
    ]);
    let r = if gtk {
        n(height.n() / 2.)
    } else {
        height = frame(f, PROGRESS, "trough", 0)?.field("height");
        radius(f, PROGRESS)?
    };
    let children = list([text, track(f, gtk, height, r, None)?]);
    for child in cell_bar(f)?.items() {
        push(children, child)
    }
    root.write("parts", children);
    let out = measured(
        root,
        list([gap(
            list([t("indeterminate")]),
            "The moving block of an unknown progress is motion",
        )]),
    );
    out.write(
        "defaults",
        object([("maximum", n(1.)), ("textX", n(0.5)), ("textY", n(0.5))]),
    );
    Ok(out)
}
fn blocks(f: Js, gtk: bool, full: Js) -> Reply {
    let id = "gauge-discrete";
    let trough = if gtk {
        frame(f, id, "trough", 0)?
    } else {
        NONE
    };
    let first = frame(f, id, "block", 0)?;
    let later = object([("times", t("later"))]);
    let width = percent("unit");
    width.write("plus", later);
    width.write("floor", Js::TRUE);
    let rules = Js::array();
    let (container, style) = if gtk {
        let fill = paint(f, id, "track", "$gaugeTrough")?;
        (
            object([("height", trough.field("height"))]),
            object([("height", first.field("height")), ("background", fill)]),
        )
    } else {
        let second = frame(f, id, "block", 1)?;
        let gap = x(second) - x(first) - first.field("width").n();
        later.write("plus", n(-gap));
        let right = object([("width", t("auto")), ("grow", n(1.))]);
        push(rules, shown(["last", "!has:inverted"], right));
        push(rules, shown(["first", INVERTED], right));
        (
            object([("height", first.field("height")), ("gap", n(gap))]),
            object([("width", width), ("background", share(f, id, "track")?)]),
        )
    };
    push(
        rules,
        condition("filled", bg(paint(f, id, "fill", "$accent")?)),
    );
    push(rules, shown(["filled", FULL], full));
    let block = part("block", style);
    block.write("when", rules);
    let child = if gtk {
        let step = part(
            "step",
            object([
                ("width", width),
                ("padding", first.field("y")),
                ("direction", t("column")),
            ]),
        );
        step.write("repeat", t("maximum"));
        step.write("parts", list([block]));
        step
    } else {
        block.write("repeat", t("maximum"));
        container.write("borderRadius", radius(f, id)?);
        container.write("overflow", t("hidden"));
        block
    };
    let root = only("blocks", list([t("variant:discrete")]), container);
    root.write(
        "when",
        list([condition(
            INVERTED,
            object([("direction", t("row-reverse"))]),
        )]),
    );
    root.write("parts", list([child]));
    Ok(root)
}
fn gauge(f: Js, gtk: bool) -> Reply {
    let geometry = || -> Result<_, String> {
        Ok((
            frame(f, GAUGE, "trough", 0)?.field("height"),
            radius(f, GAUGE)?,
        ))
    };
    let earlier = if gtk { Some(geometry()?) } else { None };
    let full = bg(paint(f, "gauge-100", "fill", "$success")?);
    let (height, r) = if let Some(pair) = earlier {
        pair
    } else {
        geometry()?
    };
    let root = base(true);
    if !gtk {
        root.write("when", list([dim()]))
    }
    let label = object([
        ("name", t("text")),
        ("type", t("body")),
        ("style", object([("justifyContent", t("center"))])),
        ("slot", t("text")),
    ]);
    root.write(
        "parts",
        list([
            label,
            track(f, gtk, height, r, Some(full))?,
            blocks(f, gtk, full)?,
        ]),
    );
    Ok(measured(
        root,
        list([gap(list([t("!has:value")]), "The level is not known")]),
    ))
}
fn spinner(f: Js, gtk: bool) -> Reply {
    let width = size(f, "progress-ring")?.field("width");
    let arc = |start, end| {
        object([
            ("size", width),
            ("stroke", n(2.)),
            ("from", n(start)),
            ("to", n(end)),
        ])
    };
    let root = part("ring", object([("square", width), ("color", t("$text"))]));
    root.write("when", list([dim()]));
    let turning = list([t(PLAIN), t("!has:off")]);
    let track = only(
        "track",
        turning,
        object([
            ("inset", n(0.)),
            ("color", t(if gtk { "$text/0.2" } else { "$text/0.15" })),
        ]),
    );
    track.write("arc", arc(0., 1.));
    let segment = only("arc", turning, object([("inset", n(0.))]));
    let active = if gtk { arc(0.5, 0.75) } else { arc(0.72, 0.97) };
    active.write("round", if gtk { Js::FALSE } else { Js::TRUE });
    segment.write("arc", active);
    root.write("parts", list([track, segment, cell_wheel(f)?]));
    Ok(measured(
        root,
        list([gap(
            turning,
            "The turning of the spinner is motion; one moment is drawn",
        )]),
    ))
}
fn scroll(f: Js, gtk: bool) -> Reply {
    let id = "scrollbar";
    let area = size(f, id)?;
    let node = case(f, t(id))?
        .field("parts")
        .field("nodes")
        .items()
        .find(|p| p.field("name").text() == "slider")
        .unwrap_or(NONE);
    let thumb = required(node, t("content"))?;
    let inside = Js::object();
    let extent = percent("extent");
    let (style, what) = if gtk {
        let bg = paint(f, id, "trough", "$scrollTrough")?;
        merge(
            inside,
            object([
                ("position", t("absolute")),
                ("left", thumb.field("x")),
                ("top", thumb.field("y")),
            ]),
        );
        extent.write("plus", n(-2. * y(thumb)));
        (
            object([
                ("position", t("absolute")),
                ("right", n(0.)),
                ("top", n(0.)),
                ("bottom", n(0.)),
                ("width", area.field("width")),
                ("background", bg),
            ]),
            "Where the thumb stands follows the scroll position",
        )
    } else {
        let trough = frame(f, id, "trough", 0)?;
        (
            object([
                ("position", t("absolute")),
                (
                    "right",
                    n(area.field("width").n() - x(thumb) - thumb.field("width").n()),
                ),
                ("top", trough.field("y")),
                (
                    "bottom",
                    n(area.field("height").n() - y(trough) - trough.field("height").n()),
                ),
                ("width", thumb.field("width")),
            ]),
            "Where the thumb stands follows the scroll position; the thumb fades away when nothing scrolls",
        )
    };
    merge(
        inside,
        object([
            ("width", thumb.field("width")),
            ("minHeight", n(40.)),
            ("height", extent),
            ("borderRadius", radius(f, id)?),
            (
                "background",
                if gtk {
                    paint(f, id, "thumb", "$thumb")?
                } else {
                    share(f, id, "thumb")?
                },
            ),
        ]),
    );
    let track = only("trough", list([t("has:extent")]), style);
    track.write("parts", list([part("thumb", inside)]));
    let root = part(
        "box",
        object([("width", t("fill")), ("direction", t("column"))]),
    );
    let content = part("content", object([("direction", t("column"))]));
    content.write("slot", t("content"));
    root.write("parts", list([content, track]));
    Ok(measured(root, list([t(what)])))
}
pub(super) fn build_range(f: Js, gtk: bool, kind: &str) -> Reply {
    match kind {
        "progress-bar" => progress(f, gtk),
        "progress-ring" => spinner(f, gtk),
        "gauge" => gauge(f, gtk),
        "scrollbar" => scroll(f, gtk),
        "slider" => slider::slider(f, gtk),
        other => Err(format!("unknown GTK range {other}")),
    }
}
