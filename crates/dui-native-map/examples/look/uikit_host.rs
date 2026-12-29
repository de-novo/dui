//! UIKit label, selection and glass rules used by the remaining live controls.
use super::*;

fn implicit(value: Js) -> bool {
    unsafe { equal(value, Js::UNDEFINED) }
}
fn reference(token: Js) -> Js {
    Js::str(&format!("${}", token.text()))
}
fn label(f: Js, id: Js, words: Js) -> Reply {
    let labels = required_field(case(f, id)?.field("parts"), "labels");
    labels
        .items()
        .find(|one| unsafe { equal(one.field("text"), words) })
        .ok_or_else(|| format!("{} has no label {}", id.text(), words.text()))
}
operation!(uikit_label, |f, id, words| label(f, id, words));
operation!(uikit_weight, |name| match builders::weight(&name.text()) {
    Ok(weight) => transfer(&weight),
    Err(_) => Ok(Js::UNDEFINED),
});
fn font(one: Js) -> Reply {
    let face = required_field(one, "font");
    let size = required_field(face, "pointSize");
    let weight = builders::weight(&face.field("drawn").text())?;
    let style = Js::object();
    style.write("fontSize", size);
    style.write("fontWeight", transfer(&weight)?);
    Ok(style)
}
operation!(uikit_font, |one| font(one));
fn ink(f: Js, token: Js, one: Js, options: Js) -> Reply {
    let color = one.field("color");
    let system = required_field(f.field("system"), "tokens");
    if let Some(key) = system.keys().find(|key| {
        required_field(color, "light");
        system.at(*key).same_colors(color)
    }) && !options.field("own").yes()
    {
        return Ok(reference(key));
    }
    let entry = if color.yes() {
        color.copy()
    } else {
        Js::object()
    };
    entry.write("source", Js::literal("measured"));
    let author = options.field("author");
    if author.yes() {
        entry.write("author", author);
    }
    apple::add(f, token, entry)?;
    Ok(reference(token))
}
operation!(uikit_ink, |f, token, one, options| ink(
    f, token, one, options
));
operation!(uikit_type, |f, token, one| font(one).and_then(|style| {
    style.write("color", ink(f, token, one, Js::UNDEFINED)?);
    Ok(style)
}));
operation!(uikit_text, |name, slot, style| {
    let part = Js::object();
    part.write("name", name);
    let line = Js::object();
    line.write("whiteSpace", Js::literal("nowrap"));
    if style.yes() {
        for key in style.keys() {
            line.set(key, style.at(key));
        }
    }
    part.write("style", line);
    part.write("slot", slot);
    Ok(part)
});
operation!(uikit_open, |what, flags| {
    let out = Js::object();
    if flags.field("length").yes() {
        out.write("if", flags);
    }
    out.write(
        "what",
        Js::str(&format!(
            "{}, which the UIKit host has not measured",
            what.text()
        )),
    );
    Ok(out)
});
operation!(uikit_chosen, |author, color| {
    let out = Js::object();
    out.write("author", author);
    out.write("else", color);
    Ok(out)
});
fn selection(f: Js, part: Js) -> Reply {
    let tint = pair([Js::literal("#0054a6"); 2]);
    tint.write("source", Js::literal("selection"));
    tint.write("author", Js::literal("accentColor"));
    apple::add(f, Js::literal("selectionTint"), tint)?;
    let color = pair([
        Js::literal("$selectionTint/0.2"),
        Js::literal("$selectionTint/0.35"),
    ]);
    color.write("source", Js::literal("selection"));
    apple::add(f, Js::literal("selectedText"), color)?;
    let out = part.copy();
    let when = Js::array();
    for rule in part.field("when").items() {
        when.set(when.field("length"), rule);
    }
    let rule = Js::object();
    rule.write("if", array_of([Js::literal("focused")]));
    let style = Js::object();
    style.write("background", Js::literal("$selectedText"));
    rule.write("selection", style);
    when.set(when.field("length"), rule);
    out.write("when", when);
    Ok(out)
}
operation!(uikit_selectable, |f, part| selection(f, part));
fn placed(f: Js, name: Js, m: Js, shape: Js, from: Js) -> Reply {
    if !f.field("glyphs").at(name).yes() {
        apple::glyph(f, name, shape)?;
    }
    let part = Js::object();
    part.write("name", name);
    part.write("glyph", name);
    let origin = if implicit(from) {
        sized::origin()
    } else {
        from
    };
    part.write(
        "style",
        mark_position_of(m, origin, Js::UNDEFINED, false).field("style"),
    );
    Ok(part)
}
operation!(uikit_placed, |f, name, m, shape, from| placed(
    f, name, m, shape, from
));
fn seen(f: Js, id: Js, key: Js, scheme: Js) -> Reply {
    let scheme = if implicit(scheme) {
        Js::literal("light")
    } else {
        scheme
    };
    Ok(required(
        required_field(case(f, id)?.field("scenes").at(scheme), "measured"),
        key,
    ))
}
operation!(uikit_seen, |f, id, key, scheme| seen(f, id, key, scheme));
operation!(uikit_pair, |f, id, key| seen(
    f,
    id,
    key,
    Js::literal("light")
)
.and_then(|light| Ok(pair([
    light,
    seen(f, id, key, Js::literal("dark"))?
]))));
fn apart(f: Js, token: Js, args: Js) -> Reply {
    let system = f.field("system");
    f.write("system", Js::NULL);
    let [id, key, field, under, opts] = [0., 1., 2., 3., 4.].map(|i| args.at(Js::num(i)));
    let result = apple::color(f, token, id, key, field, under, opts)?;
    f.write("system", system);
    Ok(result)
}
operation!(uikit_apart, |f, token, args| apart(f, token, args));
operation!(uikit_tinted, |f, token, args| apart(f, token, args)
    .inspect(|_| f
        .field("tokens")
        .at(token)
        .write("author", Js::literal("accentColor"))));
operation!(uikit_steady, |f| {
    let entry = f.field("system").field("tokens").field("tint").copy();
    entry.write("source", Js::literal("elementColors"));
    apple::add(f, Js::literal("steadyTint"), entry).map(|_| Js::literal("$steadyTint"))
});
fn glass(f: Js, token: Js, edge: Js, fill: Js) -> Reply {
    let out = add_light(f, token, edge, fill)?;
    for (name, light, dark) in [
        ("glassShadow", "#00000014", "#0000000a"),
        ("glassShadowInactive", "#00000000", "#00000000"),
    ] {
        let entry = pair([Js::literal(light), Js::literal(dark)]);
        entry.write("source", Js::literal("measured"));
        apple::add(f, Js::literal(name), entry)?;
    }
    f.field("inactive")
        .write("glassShadow", Js::literal("glassShadowInactive"));
    out.write("boxShadow", Js::literal("0px 8px 32px 0px $glassShadow"));
    Ok(out)
}
operation!(uikit_glass, |f, token, edge, fill| glass(
    f, token, edge, fill
));
