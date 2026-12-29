//! Apply drawing plans to the original results. A plan holds positions and
//! new values, so an unchanged item or list keeps its identity.
use super::*;
pub(super) fn operation(name: &str, args: &[Js]) -> Outcome {
    answer(object([("drawing", text(name)), ("value", list(args))]))
}
pub(super) fn fades(platform: Js, items: Js) -> Outcome {
    let changes = operation("withFadeCuts", &[platform, items])?;
    if length(changes) == 0 {
        return Ok(items);
    }
    let out = slice(items, 0., f64::INFINITY);
    for change in entries(changes) {
        let index = change.field("index");
        let item = get(items, index);
        let geometry = change.field("geometry");
        let next = if truth(geometry) {
            write(item, "geometry", spread(item.field("geometry"), geometry))
        } else {
            let tracks = array();
            extend_array(tracks, item.field("tracks"));
            append(tracks, change.field("track"));
            write(item, "tracks", tracks)
        };
        set(out, index, next)
    }
    Ok(out)
}
pub(super) fn layers(items: Js, pass: Js) -> Outcome {
    if !populated(items).any(|(_, item)| names::may_have_layer(item.field("input"))) {
        return Ok(items);
    }
    let inputs = mapped(items, |_, item| {
        let style = item.field("style");
        let style = if truth(style) {
            object([
                ("property", style.field("property")),
                ("value", style.field("value")),
            ])
        } else {
            style
        };
        Ok(object([
            ("index", item.field("index")),
            ("input", item.field("input")),
            ("style", style),
        ]))
    })?;
    let pass = if pass == NONE {
        text("withLayers")
    } else {
        pass
    };
    let additions = operation(&string_value(pass), &[inputs])?;
    if length(additions) == 0 {
        return Ok(items);
    }
    let extra = entries(additions)
        .map(|v| {
            let original = get(items, v.field("after"));
            let change = object([
                ("property", v.field("property")),
                ("value", v.field("value")),
            ]);
            let style = spread(original.field("style"), change);
            (as_number(v.field("after")), write(original, "style", style))
        })
        .collect::<Vec<_>>();
    let out = array();
    for (i, item) in populated(items) {
        append(out, item);
        for (_, added) in extra.iter().filter(|(after, _)| *after == f64::from(i)) {
            append(out, *added)
        }
    }
    Ok(out)
}
/// An Android foreground resolves its drawable before the group is combined.
pub(super) fn combine(name: Js, items: Js) -> Outcome {
    let name = string_value(name);
    if name != "androidForeground" {
        return operation(&name, &[items]);
    }
    let items = mapped(items, |_, item| {
        if !item.field("rule").is("part", "drawable") {
            return Ok(item);
        }
        let fact = item.field("fact");
        let value = android::convert(
            text("androidDrawable"),
            fact.field("value"),
            NONE,
            object([("aspect", text("foreground"))]),
            NONE,
        )?;
        Ok(write(item, "fact", write(fact, "value", value)))
    })?;
    operation(&name, &[items])
}
/// `false` leaves the content rule unresolved.
pub(super) fn update(action: Js, found: Js, value: Js, context: Js) -> Outcome {
    let result = operation(
        &string_value(action),
        &[object([("value", value)]), context.field("rule")],
    )?;
    if !truth(result) {
        return Ok(boolean(false));
    }
    assign(found.field("slots"), result.field("slots"));
    assign(found.field("numbers"), result.field("numbers"));
    Ok(NONE)
}
