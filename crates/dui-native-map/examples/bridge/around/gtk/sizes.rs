//! GTK character metrics, overlay sizes and pane positions.
use super::*;
fn widths(c: Context, input: Js) -> Outcome {
    let align = single(c.field("near"), c.rule("align"))?;
    put(input, "align", js_string(or(align, text("fill"))));
    let rows = array();
    for row in entries(measured(c, "measure", input)?) {
        append(rows, c.write(row.field("path"), row.field("value"), dp())?)
    }
    Ok(gives(rows))
}
fn height(c: Context, input: Js) -> Outcome {
    let v = measured(c, "measure", input)?;
    Ok(if null(v) {
        fresh()
    } else {
        one(c, c.rule("gives"), v, dp())?
    })
}
fn limit(v: Js) -> Outcome {
    Ok(if absent(v) { NONE } else { measure(v)? })
}
fn same_size(c: Context) -> Outcome {
    let name = last_name(at(c.field("read"), 0).field("path"));
    let mode = word(c.given("mode")?, text("size-group"))?;
    if truth(c.rule("sides")) && !yes(single(c.field("given"), name)?) {
        return Ok(fresh());
    }
    let input = object([("sides", c.rule("sides")), ("mode", mode)]);
    if !truth(select("group", input)?) {
        return Ok(fresh());
    }
    let sizes = c.around("widgets", "the natural sizes of the widgets that share it")?;
    if !is_array(sizes) || length(sizes) == 0 {
        return Err(no_list(c.rule("widgets"), "sizes"));
    }
    put(input, "sizes", sizes);
    let largest = select("group", input)?;
    let each = c.rule("each");
    let rows = array();
    for i in 0..if truth(each) { length(sizes) } else { 1 } {
        for side in largest.fields() {
            let v = get(largest, side);
            if v.yes("error") {
                return Err(missing(v.field("error")));
            }
            let target = if truth(each) {
                on(field_name(each, "-", numeric(f64::from(i + 1))))
            } else {
                dp()
            };
            append(rows, c.write(get(c.rule("gives"), side), v, target)?)
        }
    }
    Ok(gives(rows))
}
fn cells(c: Context) -> Outcome {
    let views = c.around(
        "views",
        "the widths of the cells of every view of the context",
    )?;
    if !is_array(views) || length(views) == 0 {
        return Err(no_list(c.rule("views"), "sizes"));
    }
    let rows = array();
    for row in entries(views) {
        if !is_array(row) {
            append(rows, builtins::nil());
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
    let widths = select(
        "cells",
        object([("views", rows), ("name", c.rule("views"))]),
    )?;
    let out = array();
    for (i, v) in entries(widths).enumerate() {
        if v.yes("error") {
            return Err(missing(v.field("error")));
        }
        append(
            out,
            c.write(c.rule("gives"), v, on(text(&format!("cell-{}", i + 1))))?,
        )
    }
    Ok(gives(out))
}
fn center(c: Context) -> Outcome {
    let parts = array();
    let names = ["start", "center", "end"];
    for name in names {
        let sizes = c.around(
            "children",
            "the least and natural widths of the three children",
        )?;
        append(
            parts,
            or(
                sizes.field(name),
                object([("least", numeric(0.)), ("natural", numeric(0.))]),
            ),
        )
    }
    let room = number(c.around("room", "the width of the box")?, c.rule("room"))?;
    let first = equal(c.given("shrink-center-last")?, boolean(false));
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
            c.write(c.rule("gives"), at(widths, i as u32), on(text(name)))?,
        )
    }
    Ok(gives(out))
}
fn pane(c: Context) -> Outcome {
    let start = or(c.given("resize-start-child")?, boolean(true));
    let end = or(c.given("resize-end-child")?, boolean(true));
    let position = c.near("position")?;
    if position == NONE {
        return Err(issue(
            "The facts do not include the position of the divider",
        ));
    }
    let width = |k| -> Outcome {
        number(
            c.around(k, "the width of the widget now and before the change")?,
            c.rule(k),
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
    single(c.field("take"), text("position"))?;
    one(
        c,
        c.rule("gives"),
        if null(result) {
            position
        } else {
            coerce(result)
        },
        dp(),
    )
}
fn overlay(c: Context, clip: bool) -> Outcome {
    if !yes(c.given(if clip { "clip-overlay" } else { "measure" })?) {
        return Ok(fresh());
    }
    if clip {
        let parent = c.around("parent", "the size of the overlay")?;
        let child = c.around("child", "the place of the child in the overlay")?;
        let value = select("clip", object([("parent", parent), ("child", child)]))?;
        let model = object([("property", text("clipShape")), ("value", value)]);
        return one(c, c.rule("gives"), NONE, object([("model", model)]));
    }
    let size = c.around("child", "the natural size of the child")?;
    let rows = array();
    for k in ["width", "height"] {
        append(
            rows,
            c.write(
                c.rule("gives").field(k),
                number(size.field(k), text(k))?,
                on(text("overlay")),
            )?,
        )
    }
    Ok(gives(rows))
}
fn child_ratio(c: Context) -> Outcome {
    let own = c.near("ratio")?;
    if own != NONE {
        single(c.field("take"), text("ratio"))?;
    }
    let input = if yes(c.given("obey-child")?) {
        let child = c.around("child", "the natural size of the child")?;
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
        put(ratio, "value", coerce(ratio.field("value")))
    }
    one(
        c,
        text("model"),
        NONE,
        object([("on", text("child")), ("model", model)]),
    )
}
pub(super) fn apply(c: Context, k: &str) -> Outcome {
    Ok(match k {
        "characters" => {
            let one = number(
                c.around("character", "the width of a character of the font")?,
                c.rule("character"),
            )?;
            widths(
                c,
                object([
                    ("width", limit(c.given("width-chars")?)?),
                    ("min", limit(c.given("min-chars")?)?),
                    ("max", limit(c.given("max-width-chars")?)?),
                    ("natural", limit(c.given("nat-chars")?)?),
                    ("one", one),
                    ("ellipsis", word(c.near("ellipsize")?, text(""))?),
                ]),
            )?
        }
        "lines" => height(
            c,
            object([
                ("single", c.given("single-line-mode")?),
                ("min", coerce(or(c.given("min-lines")?, numeric(0.)))),
                ("natural", coerce(or(c.given("nat-lines")?, numeric(0.)))),
            ]),
        )?,
        "lineFactor" => height(c, object([("factor", c.given("line-height")?)]))?,
        "sameSize" => same_size(c)?,
        "sharedCells" => cells(c)?,
        "contentSize" => {
            let side = string_value(c.rule("side"));
            let edge = |prefix: &str| -> Outcome {
                let name = format!("{prefix}-content-{side}");
                let v = c.near(&name)?;
                limit(if absent(v) { c.given(&name)? } else { v })
            };
            height(
                c,
                object([
                    ("least", edge("min")?),
                    ("most", edge("max")?),
                    ("propagate", c.given(&format!("propagate-natural-{side}"))?),
                ]),
            )?
        }
        "givesWay" => center(c)?,
        "panedChange" => pane(c)?,
        "clippedInParent" | "measuredOverlay" => overlay(c, k == "clippedInParent")?,
        "childRatio" => child_ratio(c)?,
        "naturalWrap" => widths(
            c,
            object([(
                "mode",
                js_string(or(c.given("natural-wrap-mode")?, text(""))),
            )]),
        )?,
        _ => columns::apply(c, k)?,
    })
}
