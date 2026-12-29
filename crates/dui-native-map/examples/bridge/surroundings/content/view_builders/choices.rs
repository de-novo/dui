//! On/off marks use measurements from the same theme as the label.
use super::*;
use buttons::{background, centered, when};
use facts::call;
fn lit(rules: Js, focus: Js) -> Js {
    for (state, color) in [
        ("hovered", text("$accent/0.04")),
        ("focused", focus),
        ("pressed", text("$accent/0.16")),
    ] {
        append(rules, when(["checked", state], background(color)))
    }
    rules
}
fn words(name: &str, style: Js) -> Outcome {
    views::apply("view-text", text(name), text("body1"), style)
}
fn row(facts: Js, id: &str, parts: Js, more: Js) -> Outcome {
    let frame = call(facts, "size", &[text(id)])?;
    let color = |key, token| call(facts, "textColor", &[text(key), text(token)]);
    let style = spread(
        object([
            ("alignItems", text("center")),
            ("minHeight", frame.field("height")),
            ("color", color(id, "$label")?),
        ]),
        more,
    );
    let disabled = color(&format!("{id}-disabled"), "$disabled")?;
    let states = list(&[when(["disabled"], object([("color", disabled)]))]);
    let root = object([
        ("name", text("root")),
        ("style", style),
        ("when", states),
        ("parts", parts),
    ]);
    views::apply("view-look", root, NONE, NONE)
}
fn paint(key: &str) -> Js {
    list(&[
        when(["checked"], keyed(text(key), text("$accent"))),
        when(["disabled"], keyed(text(key), text("$controlDisabled"))),
    ])
}
fn target(facts: Js, id: &str, name: Js, mark: Js) -> Outcome {
    let width = call(facts, "drawable", &[text(id), name, text("button")])?.field("width");
    let reach = as_number(views::apply("view-reach", NONE, NONE, NONE)?);
    let position = numeric(as_number(width) / 2. - reach);
    let spot = object([("left", position), ("top", position)]);
    let halo = |state, token| {
        call(
            facts,
            "paint",
            &[text(&format!("{id}-{state}")), text("halo"), text(token)],
        )
    };
    halo("focused", "$highlight")?;
    let style = spread(
        centered()?,
        object([("square", width), ("color", text("$control"))]),
    );
    let more = lit(array(), halo("checked-focused", "$accent/0.12")?);
    let highlight = views::apply("view-halo", numeric(2. * reach), spot, more)?;
    let target = object([
        ("name", text("target")),
        ("style", style),
        ("when", paint("color")),
        ("parts", list(&[highlight, mark])),
    ]);
    row(
        facts,
        id,
        list(&[target, words("label", NONE)?, words("content", NONE)?]),
        fresh(),
    )
}
fn column(facts: Js, id: &str, token: &str) -> Outcome {
    call(facts, "run", &[text(id), text("column"), text(token)])
}
fn edge(run: Js) -> Js {
    at(at(run.field("parts"), 0), 1)
}
fn checkbox(facts: Js) -> Outcome {
    let run = column(facts, "checkbox", "$control")?;
    let node = facts::node(facts, text("checkbox"), text("CheckBox"), numeric(0.))?;
    let name = strict_get(node, text("name"));
    let radius = numeric(2.);
    let style = spread(
        centered()?,
        object([("square", run.field("length")), ("borderRadius", radius)]),
    );
    let absolute = || object([("position", text("absolute")), ("inset", numeric(0.))]);
    let border = spread(
        absolute(),
        object([
            ("borderRadius", radius),
            ("border", edge(run)),
            ("borderColor", text("$control")),
        ]),
    );
    let disabled = when(
        ["disabled"],
        object([("borderColor", text("$controlDisabled"))]),
    );
    let ring = object([
        ("name", text("ring")),
        ("only", list(&[text("!checked")])),
        ("style", border),
        ("when", list(&[disabled])),
    ]);
    let fill = object([
        ("name", text("fill")),
        ("only", list(&[text("checked")])),
        ("style", absolute()),
        ("glyph", text("checkedBox")),
    ]);
    target(
        facts,
        "checkbox",
        name,
        object([
            ("name", text("box")),
            ("style", style),
            ("parts", list(&[ring, fill])),
        ]),
    )
}
fn radio(facts: Js) -> Outcome {
    let run = column(facts, "radio-button", "$control")?;
    let checked = column(facts, "radio-button-checked", "$accent")?.field("parts");
    let mut inside = numeric(0.);
    for i in 1..length(checked).saturating_sub(1) {
        inside = add(inside, at(at(checked, i), 1))
    }
    let diameter = facts::whole(as_number(inside)) + 1.;
    let size = run.field("length");
    let style = spread(
        centered()?,
        object([
            ("square", size),
            ("borderRadius", numeric(as_number(size) / 2.)),
            ("border", edge(run)),
            ("borderColor", text("$control")),
        ]),
    );
    let dot_style = object([
        ("square", numeric(diameter)),
        ("borderRadius", numeric(diameter / 2.)),
        ("background", text("$accent")),
    ]);
    let disabled = when(["disabled"], background(text("$controlDisabled")));
    let dot = object([
        ("name", text("dot")),
        ("only", list(&[text("checked")])),
        ("style", dot_style),
        ("when", list(&[disabled])),
    ]);
    let ring = object([
        ("name", text("ring")),
        ("style", style),
        ("when", paint("borderColor")),
        ("parts", list(&[dot])),
    ]);
    target(facts, "radio-button", text("RadioButton"), ring)
}
fn track(bounds: Js, line: Js) -> Outcome {
    let tint = |color| views::apply("view-tinted", text("Track"), text(color), numeric(0.26));
    let height = line.field("length");
    let inset = as_number(fallback(line.field("inset"), || numeric(3.5)));
    let style = object([
        ("position", text("absolute")),
        ("left", add(bounds.field("x"), numeric(inset))),
        (
            "width",
            numeric(as_number(bounds.field("width")) - 2. * inset),
        ),
        ("top", line.field("start")),
        ("height", height),
        ("borderRadius", numeric(as_number(height) / 2.)),
        ("background", tint("$switchTrack")?),
    ]);
    let states = list(&[
        when(["checked"], background(tint("$accentFaint")?)),
        when(["disabled"], background(text("$foreground/0.07"))),
    ]);
    Ok(object([
        ("name", text("track")),
        ("style", style),
        ("when", states),
    ]))
}
fn thumb(inside: f64, travel: f64) -> Outcome {
    let tint = |color| views::apply("view-tinted", text("Thumb"), text(color), NONE);
    let style = object([
        ("position", text("absolute")),
        ("left", numeric(inside)),
        ("top", numeric(inside)),
        ("square", numeric(20.)),
        ("borderRadius", numeric(10.)),
        ("background", tint("$thumb")?),
        ("boxShadow", text("0px 1px 3px 0px #00000066")),
    ]);
    let states = list(&[
        when(
            ["checked"],
            object([
                ("left", numeric(inside + travel)),
                ("background", tint("$accent")?),
            ]),
        ),
        when(["disabled"], background(text("$thumbDisabled"))),
    ]);
    Ok(object([
        ("name", text("thumb")),
        ("style", style),
        ("when", states),
    ]))
}
fn toggle(facts: Js) -> Outcome {
    let bare = call(facts, "size", &[text("switch-bare")])?;
    let drawable = |id, key| call(facts, "drawable", &[text(id), text("Switch"), text(key)]);
    let bounds = drawable("switch-bare", "track")?;
    let off = drawable("switch-bare", "thumb")?;
    let on = drawable("switch-bare-checked", "thumb")?;
    let line = column(facts, "switch-bare", "$switchTrack")?;
    let width = as_number(off.field("width"));
    let travel = as_number(on.field("x")) - as_number(off.field("x"));
    let label = call(facts, "label", &[text("switch")])?.field("frame");
    let gap = as_number(drawable("switch", "thumb")?.field("x"))
        - as_number(label.field("x"))
        - as_number(label.field("width"));
    let word = |name| {
        words(
            name,
            object([("grow", numeric(1.)), ("paddingEnd", numeric(gap))]),
        )
    };
    let reach = as_number(views::apply("view-reach", NONE, NONE, NONE)?);
    let left = width / 2. - reach;
    let position = object([
        ("left", numeric(left)),
        ("top", numeric(as_number(off.field("height")) / 2. - reach)),
    ]);
    let moved = when(["checked"], object([("left", numeric(left + travel))]));
    let halo = views::apply(
        "view-halo",
        numeric(2. * reach),
        position,
        lit(list(&[moved]), text("$accent/0.12")),
    )?;
    let style = object([
        ("width", bare.field("width")),
        ("height", bare.field("height")),
    ]);
    let parts = list(&[
        halo,
        track(bounds, line)?,
        thumb((width - 20.) / 2., travel)?,
    ]);
    let container = object([("name", text("box")), ("style", style), ("parts", parts)]);
    row(
        facts,
        "switch",
        list(&[word("label")?, word("content")?, container]),
        object([("gap", numeric(0.))]),
    )
}
pub(super) fn apply(op: &str, facts: Js) -> Outcome {
    match op {
        "choice-check" => checkbox(facts),
        "choice-radio" => radio(facts),
        "choice-switch" => toggle(facts),
        _ => unreachable!(),
    }
}
