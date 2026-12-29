//! The final point of a graded GTK fill has its own stop. Preserve declaration
//! order when a control overlays a change of fill or a focus ring.
use super::*;
use facts::{check_box, paint};
fn object<const N: usize>(fields: [(&'static str, Js); N]) -> Js {
    let out = Js::object();
    for (key, value) in fields {
        out.write(key, value)
    }
    out
}
fn list<const N: usize>(items: [Js; N]) -> Js {
    let out = Js::array();
    for (i, item) in items.into_iter().enumerate() {
        out.set(Js::num(i as f64), item)
    }
    out
}
fn fill(color: Js, layers: Js) -> Js {
    object([
        ("background", color),
        (
            "fillLayers",
            object([("kind", Js::literal("fillLayers")), ("layers", layers)]),
        ),
    ])
}
fn flat(color: Js) -> Js {
    fill(color, Js::array())
}
fn graded(name: &str) -> Js {
    let stop = |suffix: &str| Js::str(&format!("${name}{suffix}"));
    let length = |value, unit| object([("value", Js::num(value)), ("unit", Js::literal(unit))]);
    let start = object([("sum", list([length(100., "percent"), length(-1., "dp")]))]);
    let low = stop("Low");
    let stops = list([
        object([("color", stop(""))]),
        object([("color", low), ("start", start)]),
        object([("color", stop("End"))]),
    ]);
    let gradient = object([
        ("kind", Js::literal("linearGradient")),
        ("angle", Js::num(180.)),
        ("stops", stops),
    ]);
    fill(low, list([object([("paint", gradient)])]))
}
fn style(facts: Js, id: Js, spec: Js) -> Reply {
    let edge = spec.field("edge");
    let color = spec.field("fill");
    let below = spec.field("below");
    let shadow = if below == Js::UNDEFINED {
        Js::literal("0px 1px 0px 0px #00000011")
    } else {
        below
    };
    let sample = object([("edge", edge), ("at", spec.field("at"))]);
    // A rounded corner mixes the outermost pixels with the border.
    if !spec.field("round").yes() {
        sample.write("fill", color)
    }
    if !spec.field("inactive").yes() {
        let value = shadow.text();
        sample.write(
            "below",
            if value == "none" {
                Js::literal("#00000000")
            } else {
                Js::str(value.rsplit(' ').next().unwrap_or_default())
            },
        );
    }
    check_box(facts, id, sample, spec)?;
    let out = fill_of(facts, color);
    out.write("borderColor", edge);
    out.write("boxShadow", shadow);
    Ok(out)
}
fn fill_of(facts: Js, color: Js) -> Js {
    let name = color.text();
    let name = name.get(1..).unwrap_or_default();
    if facts
        .field("colors")
        .at(Js::str(&format!("{name}End")))
        .yes()
    {
        graded(name)
    } else {
        flat(color)
    }
}
operation!(gtk_fill_of, |facts, color| Ok(fill_of(facts, color)));
fn ring(color: Js, radius: Js, conditions: Js, more: Js) -> Js {
    let style = object([
        ("inset", Js::num(-1.)),
        ("border", Js::num(2.)),
        ("borderColor", color),
        ("borderRadius", radius),
    ]);
    if more.yes() {
        for key in more.keys() {
            style.set(key, more.at(key))
        }
    }
    let only = if unsafe { equal(conditions, Js::UNDEFINED) } {
        list([Js::literal("focused")])
    } else {
        conditions
    };
    object([
        ("name", Js::literal("ring")),
        ("only", only),
        ("style", style),
    ])
}
operation!(gtk_flat, |color| Ok(flat(color)));
operation!(gtk_graded, |name| Ok(graded(&name.text())));
operation!(gtk_box_style, |facts, id, spec| style(facts, id, spec));
operation!(gtk_ring, |color, radius, conditions, more| Ok(ring(
    color, radius, conditions, more
)));
operation!(gtk_inner_ring, |facts, id| paint(
    facts,
    &id.text(),
    "ring",
    Js::literal("$ring"),
    Js::UNDEFINED
)
.map(|_| object([(
    "boxShadow",
    Js::literal("inset 0px 0px 0px 2px $ring")
)])));

// Both words occupy the same slot. The hidden one still contributes its width.
fn with_lock(facts: Js, entry: Js, id: Js) -> Reply {
    let image = facts::node(facts, id, Js::literal("image"), Js::num(0.))?;
    let label = required(
        case(facts, id)?
            .field("parts")
            .field("labels")
            .at(Js::num(0.)),
        Js::literal("frame"),
    );
    let root = entry.field("root").copy();
    let lock = Js::literal("variant:lock");
    let held = list([lock, Js::literal("has:held")]);
    let asked = list([lock, Js::literal("!has:held")]);
    let word = |name, text, other| {
        let name = Js::literal(name);
        let hidden = object([("height", Js::num(0.)), ("overflow", Js::literal("hidden"))]);
        object([
            ("name", name),
            ("style", object([("whiteSpace", Js::literal("nowrap"))])),
            ("when", list([object([("if", other), ("style", hidden)])])),
            ("slot", name),
            ("text", Js::literal(text)),
        ])
    };
    let words = object([
        ("name", Js::literal("words")),
        ("only", list([lock])),
        ("style", object([("direction", Js::literal("column"))])),
        (
            "parts",
            list([word("lock", "Lock", asked), word("unlock", "Unlock", held)]),
        ),
    ]);
    let icon = |name, only| {
        object([
            ("name", Js::literal(name)),
            ("style", object([("square", Js::num(16.))])),
            ("glyph", Js::literal(name)),
            ("only", only),
        ])
    };
    let parts = list([icon("locked", held), icon("unlocked", asked), words]);
    for (i, part) in root.field("parts").items().enumerate() {
        parts.set(Js::num((3 + i) as f64), part)
    }
    root.write("parts", parts);
    let x = image.field("x").n();
    let border = root.field("style").field("border");
    let style = object([
        (
            "gap",
            Js::num(label.field("x").n() - x - image.field("width").n()),
        ),
        (
            "paddingX",
            Js::num(
                x - if border == Js::UNDEFINED {
                    0.
                } else {
                    border.n()
                },
            ),
        ),
    ]);
    let when = Js::array();
    let old = root.field("when");
    for (i, item) in old.items().enumerate() {
        when.set(Js::num(i as f64), item)
    }
    when.set(
        old.field("length"),
        object([("if", list([lock])), ("style", style)]),
    );
    root.write("when", when);
    let out = entry.copy();
    out.write("root", root);
    Ok(out)
}
operation!(gtk_with_lock, |facts, entry, id| with_lock(
    facts, entry, id
));
