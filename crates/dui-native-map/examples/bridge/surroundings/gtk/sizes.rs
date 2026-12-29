//! GTK character metrics, overlay sizes and pane positions.
use super::*;
fn widths(input: Js) -> Outcome {
    let align = single(field("near"), rule("align"))?;
    put(input, "align", js_string(fallback(align, text("fill"))));
    let rows = array();
    for row in entries(measured("measure", input)?) {
        append(rows, like(row.field("path"), row.field("value"), dp())?)
    }
    Ok(gives(rows))
}
fn height(input: Js) -> Outcome {
    let v = measured("measure", input)?;
    Ok(if null(v) {
        fresh()
    } else {
        one(rule("gives"), v, dp())?
    })
}
fn limit(v: Js) -> Outcome {
    Ok(if absent(v) { NONE } else { measure(v)? })
}
fn same_size() -> Outcome {
    let name = last_name(at(field("read"), 0).field("path"));
    let mode = word(given("mode")?, text("size-group"))?;
    if truth(rule("sides")) && !yes(single(field("given"), name)?) {
        return Ok(fresh());
    }
    let input = object([("sides", rule("sides")), ("mode", mode)]);
    if !truth(select("group", input)?) {
        return Ok(fresh());
    }
    let sizes = around("widgets", "the natural sizes of the widgets that share it")?;
    if !is_array(sizes) || length(sizes) == 0 {
        return Ok(missing(rule("widgets"), "sizes"));
    }
    put(input, "sizes", sizes);
    let largest = select("group", input)?;
    let each = rule("each");
    let rows = array();
    for i in 0..if truth(each) { length(sizes) } else { 1 } {
        for side in largest.fields() {
            let v = get(largest, side);
            if v.yes("error") {
                return Ok(object([("error", v.field("error"))]));
            }
            let target = if truth(each) {
                on(field_name(each, "-", numeric(f64::from(i + 1))))
            } else {
                dp()
            };
            append(rows, like(get(rule("gives"), side), v, target)?)
        }
    }
    Ok(gives(rows))
}
fn cells() -> Outcome {
    let views = around(
        "views",
        "the widths of the cells of every view of the context",
    )?;
    if !is_array(views) || length(views) == 0 {
        return Ok(missing(rule("views"), "sizes"));
    }
    let rows = array();
    for row in entries(views) {
        if !is_array(row) {
            append(rows, Js(4));
            continue;
        }
        let items = array();
        for v in entries(row) {
            append(
                items,
                if is_number(v) && !finite(v) {
                    js_string(v)
                } else {
                    v
                },
            )
        }
        append(rows, items)
    }
    let widths = select("cells", object([("views", rows), ("name", rule("views"))]))?;
    let out = array();
    for (i, v) in entries(widths).enumerate() {
        if v.yes("error") {
            return Ok(object([("error", v.field("error"))]));
        }
        append(
            out,
            like(rule("gives"), v, on(text(&format!("cell-{}", i + 1))))?,
        )
    }
    Ok(gives(out))
}
fn center() -> Outcome {
    let parts = array();
    let names = ["start", "center", "end"];
    for name in names {
        let sizes = around(
            "children",
            "the least and natural widths of the three children",
        )?;
        append(
            parts,
            fallback(
                sizes.field(name),
                object([("least", numeric(0.)), ("natural", numeric(0.))]),
            ),
        )
    }
    let room = number(around("room", "the width of the box")?, rule("room"))?;
    let first = equal(given("shrink-center-last")?, boolean(false));
    let widths = select(
        "center",
        object([
            ("parts", parts),
            ("room", room),
            ("centerFirst", boolean(first)),
        ]),
    )?;
    if null(widths) {
        return Ok(fresh());
    }
    let out = array();
    for (i, name) in names.iter().enumerate() {
        append(
            out,
            like(rule("gives"), at(widths, i as u32), on(text(name)))?,
        )
    }
    Ok(gives(out))
}
fn pane() -> Outcome {
    let start = fallback(given("resize-start-child")?, boolean(true));
    let end = fallback(given("resize-end-child")?, boolean(true));
    let position = near("position")?;
    if position == NONE {
        return Ok(issue(
            "The facts do not include the position of the divider",
        ));
    }
    let width = |k| -> Outcome {
        number(
            around(k, "the width of the widget now and before the change")?,
            rule(k),
        )
    };
    let (before, now) = (width("before")?, width("now")?);
    let same = equal(start, end);
    let input = object([("before", before), ("now", now)]);
    if !truth(end) && (!same || equal(before, now)) {
        if is_number(position) {
            put(input, "position", measure(position)?)
        } else {
            put(input, "sum", measure(add(position, now))?)
        }
    }
    put(input, "same", boolean(same));
    put(input, "end", boolean(truth(end)));
    let result = select("pane", input)?;
    single(field("take"), text("position"))?;
    one(
        rule("gives"),
        if null(result) {
            position
        } else {
            coerce(result)?
        },
        dp(),
    )
}
fn overlay(clip: bool) -> Outcome {
    if !yes(given(if clip { "clip-overlay" } else { "measure" })?) {
        return Ok(fresh());
    }
    if clip {
        let parent = around("parent", "the size of the overlay")?;
        let child = around("child", "the place of the child in the overlay")?;
        let value = select("clip", object([("parent", parent), ("child", child)]))?;
        let model = object([("property", text("clipShape")), ("value", value)]);
        return one(rule("gives"), NONE, object([("model", model)]));
    }
    let size = around("child", "the natural size of the child")?;
    let rows = array();
    for k in ["width", "height"] {
        append(
            rows,
            like(
                rule("gives").field(k),
                number(size.field(k), text(k))?,
                on(text("overlay")),
            )?,
        )
    }
    Ok(gives(rows))
}
fn child_ratio() -> Outcome {
    let own = near("ratio")?;
    if own != NONE {
        single(field("take"), text("ratio"))?;
    }
    let input = if yes(given("obey-child")?) {
        let child = around("child", "the natural size of the child")?;
        object([
            ("width", number(child.field("width"), text("width"))?),
            ("height", number(child.field("height"), text("height"))?),
        ])
    } else if own == NONE {
        return Ok(fresh());
    } else {
        object([("own", measure(own)?)])
    };
    let model = select("childRatio", input)?;
    let ratio = model.field("value");
    if is_string(ratio.field("value")) {
        put(ratio, "value", coerce(ratio.field("value"))?)
    }
    one(
        text("model"),
        NONE,
        object([("on", text("child")), ("model", model)]),
    )
}
pub(super) fn apply(k: &str) -> Outcome {
    Ok(match k {
        "characters" => {
            let one = number(
                around("character", "the width of a character of the font")?,
                rule("character"),
            )?;
            widths(object([
                ("width", limit(given("width-chars")?)?),
                ("min", limit(given("min-chars")?)?),
                ("max", limit(given("max-width-chars")?)?),
                ("natural", limit(given("nat-chars")?)?),
                ("one", one),
                ("ellipsis", word(near("ellipsize")?, text(""))?),
            ]))?
        }
        "lines" => height(object([
            ("single", given("single-line-mode")?),
            ("min", coerce(fallback(given("min-lines")?, numeric(0.)))?),
            (
                "natural",
                coerce(fallback(given("nat-lines")?, numeric(0.)))?,
            ),
        ]))?,
        "lineFactor" => height(object([("factor", given("line-height")?)]))?,
        "sameSize" => same_size()?,
        "sharedCells" => cells()?,
        "contentSize" => {
            let side = string_value(rule("side"));
            let edge = |prefix: &str| -> Outcome {
                let name = format!("{prefix}-content-{side}");
                let v = near(&name)?;
                limit(if absent(v) { given(&name)? } else { v })
            };
            height(object([
                ("least", edge("min")?),
                ("most", edge("max")?),
                ("propagate", given(&format!("propagate-natural-{side}"))?),
            ]))?
        }
        "givesWay" => center()?,
        "panedChange" => pane()?,
        "clippedInParent" | "measuredOverlay" => overlay(k == "clippedInParent")?,
        "childRatio" => child_ratio()?,
        "naturalWrap" => widths(object([(
            "mode",
            js_string(fallback(given("natural-wrap-mode")?, text(""))),
        )]))?,
        _ => columns::apply(k)?,
    })
}
