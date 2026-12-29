//! Bind Android group plans to the measured children, keeping replacement
//! decisions keyed by the original fact objects.
use super::*;

#[unsafe(no_mangle)]
pub extern "C" fn parent_view() -> u32 {
    result(run_parent(&string_value(Js(1)), Js(2)))
}
fn child(i: u32) -> Js {
    text(&format!("child-{}", i + 1))
}
fn column(i: u32) -> Js {
    text(&format!("column-{}", i + 1))
}
fn run_parent(name: &str, c: Js) -> Outcome {
    let rule = c.field("rule");
    let facts = c.field("facts");
    let read = c.field("read");
    let like = |args: &[Js]| call(c.field("like"), args);
    let given = |key: &str| call(c.field("given"), &[text(key)]);
    let around = |key: &str, why: &str| call(c.field("around"), &[rule.field(key), text(why)]);
    let measure = |key: &str, why: &str| number(around(key, why)?, rule.field(key));
    let select = |kind: &str, value: Js| call(Js(3), &[text(kind), value]);
    let path = || rule.field("gives");
    let rows = array();
    let change = |kind: &str, items: Js, shares: Js| call(Js(5), &[text(kind), items, shares]);
    let weights = || {
        let out = array();
        for fact in each(facts) {
            if equal(fact.field("path"), rule.field("weight")) {
                append(out, fact)
            }
        }
        out
    };
    let values = |entries: Js| {
        let numbers = array();
        for f in each(entries) {
            append(numbers, numeric(as_number(f.field("value"))))
        }
        numbers
    };
    match name {
        "tableColumns" => {
            let cols = |key: Js| -> Outcome {
                let v = call(c.field("given"), &[key])?;
                Ok(or(call(Js(4), &[v])?, array()))
            };
            let hidden = select("columns", cols(text("collapseColumns"))?)?;
            let skip = |i: u32| each(hidden).any(|k| equal(k, numeric(f64::from(i))));
            for index in each(hidden) {
                let on = text(&format!(
                    "column-{}",
                    dui_native_map::foundation::number::js_text(as_number(index) + 1.)
                ));
                append(
                    rows,
                    like(&[
                        path().field("visibility"),
                        text("gone"),
                        object([("on", on)]),
                    ])?,
                );
            }
            if given("stretchColumns")? == NONE && given("shrinkColumns")? == NONE {
                return Ok(object([("gives", rows)]));
            }
            let natural = around("columns", "the widths of the columns by their content")?;
            if !is_array(natural) {
                return Err(missing(&format!(
                    "{} is not a list of widths",
                    string_value(rule.field("columns"))
                )));
            }
            let room = measure("width", "the width of the table")?;
            let widths = array();
            for i in 0..length(natural) {
                append(
                    widths,
                    if skip(i) {
                        numeric(0.)
                    } else {
                        number(at(natural, i), rule.field("columns"))?
                    },
                );
            }
            let input = object([("widths", widths), ("room", room)]);
            let choice = select("widths", input)?;
            set(input, text("columns"), cols(choice)?);
            let shared = select("widths", input)?;
            for i in 0..length(shared) {
                if !skip(i) {
                    append(
                        rows,
                        like(&[path().field("width"), at(shared, i), dp(column(i))])?,
                    )
                }
            }
        }
        "usualMargins" => {
            if !equal(given("useDefaultMargins")?, boolean(true)) {
                return Ok(fresh());
            }
            append(
                rows,
                like(&[path(), rule.field("usual"), dp(text("child"))])?,
            )
        }
        "groupMargins" => {
            if !equal(given("alignmentMode")?, text("alignBounds")) {
                return Ok(fresh());
            }
            let children = around("children", "the places and margins of the children")?;
            let input = call(Js(7), &[children, NONE, NONE])?;
            let margins = select("margins", input)?;
            for i in 0..length(margins) {
                let row = at(margins, i);
                for side in row.fields() {
                    let key = text(&format!("{}{}", string_value(path()), string_value(side)));
                    append(rows, like(&[key, get(row, side), dp(child(i))])?)
                }
            }
        }
        "gridLines" => {
            let (axis, span, weight, order, size, place, extent) = if rule.is("axis", "column") {
                (
                    "column",
                    "columnSpan",
                    "layout_columnWeight",
                    "columnOrderPreserved",
                    "width",
                    "layout_x",
                    "layout_width",
                )
            } else {
                (
                    "row",
                    "rowSpan",
                    "layout_rowWeight",
                    "rowOrderPreserved",
                    "height",
                    "layout_y",
                    "layout_height",
                )
            };
            let children = around("children", "the places and sizes of the children")?;
            let spec = object([
                ("axis", text(axis)),
                ("span", text(span)),
                ("weight", text(weight)),
                ("size", text(size)),
            ]);
            let list = call(Js(7), &[children, spec, facts])?;
            let ordered = each(read)
                .rev()
                .find(|f| string_value(f.field("path")).rsplit('.').next() == Some(order))
                .is_none_or(|f| !equal(f.field("value"), boolean(false)));
            let room = if each(list).any(|c| as_number(c.field("weight")) > 0.) {
                measure("room", "the room for the grid")?
            } else {
                numeric(0.)
            };
            let places = select(
                "grid",
                object([
                    ("children", list),
                    ("ordered", boolean(ordered)),
                    ("room", room),
                ]),
            )?;
            if !truth(places) || length(places) == 0 {
                return Err(object([("invalidLength", boolean(true))]));
            }
            for i in 0..length(places) {
                for (key, suffix) in [("place", place), ("extent", extent)] {
                    let k = text(&format!("{}.{suffix}", string_value(path())));
                    append(rows, like(&[k, at(places, i).field(key), dp(child(i))])?)
                }
            }
        }
        "weightSum" => {
            let whole = number(given("weightSum")?, text("weightSum"))?;
            let weights = weights();
            let shares = select(
                "weights",
                object([("whole", whole), ("weights", values(weights))]),
            )?
            .field("shares");
            if !truth(shares) {
                return Ok(fresh());
            }
            return Ok(object([("change", change("weight", weights, shares)?)]));
        }
        "largestChild" => {
            if !equal(given("measureWithLargestChild")?, boolean(true)) {
                return Ok(fresh());
            }
            let last = each(facts)
                .rev()
                .find(|f| equal(f.field("path"), rule.field("orientation")))
                .unwrap_or(NONE);
            let orientation = or(last.field("value"), text("horizontal"));
            let weights = weights();
            let selected = select(
                "largest",
                object([("orientation", orientation), ("weights", values(weights))]),
            )?;
            let side = selected.field("side");
            let longest = number(
                get(around("child", "the size of the longest child")?, side),
                side,
            )?;
            for i in each(selected.field("ids")) {
                append(
                    rows,
                    like(&[get(path(), side), longest, dp(get(weights, i).field("on"))])?,
                )
            }
        }
        "goneChildren" => {
            if !equal(given("measureAllChildren")?, boolean(true)) {
                return Ok(fresh());
            }
            let size = around("child", "the size of the largest child that is gone")?;
            for key in ["width", "height"] {
                append(
                    rows,
                    like(&[
                        path().field(key),
                        number(size.field(key), text(key))?,
                        Js(6),
                    ])?,
                )
            }
        }
        "ignoredGravity" => {
            let gravity = or(call(c.field("near"), &[text("gravity")])?, text(""));
            let gravity = text(&string_value(gravity));
            let reason = "the size of the group and of its content";
            let room = around("room", reason)?;
            let content = around("content", reason)?;
            let sizes = object([
                ("gravity", gravity),
                ("room", fresh()),
                ("content", fresh()),
            ]);
            for key in ["width", "height"] {
                for (name, v) in [("room", room), ("content", content)] {
                    set(
                        sizes.field(name),
                        text(key),
                        number(v.field(key), text(key))?,
                    )
                }
            }
            let moves = select("gravity", sizes)?;
            for side in moves.fields() {
                append(
                    rows,
                    like(&[
                        get(path(), side),
                        get(moves, side),
                        dp(text("otherChildren")),
                    ])?,
                )
            }
            return Ok(object([
                ("gives", rows),
                ("change", change("gravity", rule, NONE)?),
            ]));
        }
        "goneSibling" => {
            if !equal(given("layout_alignWithParentIfMissing")?, boolean(true)) {
                return Ok(fresh());
            }
            let paths = array();
            for fact in each(facts) {
                append(paths, fact.field("path"))
            }
            let replaced = array();
            for edge in each(select("edges", paths)?) {
                let id = get(facts, edge.field("at")).field("value").field("id");
                if !truth(id) {
                    continue;
                }
                let id = string_value(id);
                let key = text(&format!("{}@{id}", string_value(rule.field("visibility"))));
                let reason = text(&format!("whether the view {id} is gone"));
                if equal(call(c.field("around"), &[key, reason])?, text("gone")) {
                    append(replaced, edge)
                }
            }
            for edge in each(replaced) {
                let key = text(&format!(
                    "{}{}",
                    string_value(path()),
                    string_value(edge.field("edge"))
                ));
                append(rows, like(&[key, boolean(true)])?)
            }
            return Ok(object([
                ("gives", rows),
                ("change", change("sibling", facts, replaced)?),
            ]));
        }
        _ => return Err(missing("Unknown parent placement")),
    }
    Ok(object([("gives", rows)]))
}

#[unsafe(no_mangle)]
pub extern "C" fn change_parent() -> u32 {
    let (mode, entries, values, fact) = (Js(1), Js(2), Js(3), Js(4));
    if equal(mode, text("weight")) {
        let Some(i) = (0..length(entries))
            .rev()
            .find(|&i| equal(at(entries, i), fact))
        else {
            return fact.0;
        };
        let value = or(at(values, i), numeric(f64::NAN));
        let out = copy(fact);
        set(out, text("unit"), NONE);
        let extra = model("grow", "number", value, NONE, NONE);
        set(out, text("model"), extra.field("model"));
        set(out, text("path"), text("model"));
        set(out, text("value"), NONE);
        return out.0;
    }
    let drop = if equal(mode, text("gravity")) {
        equal(fact.field("path"), entries.field("gravity"))
    } else {
        each(values).any(|edge| equal(get(entries, edge.field("at")), fact))
    };
    if drop {
        spread(fact, object([("dropped", boolean(true))])).0
    } else {
        fact.0
    }
}

// JS map supplies each present child and its original index. This preserves
// sparse arrays and rejects invalid collections before reading any child.
#[unsafe(no_mangle)]
pub extern "C" fn parent_child() -> u32 {
    let (item, index, spec, facts) = (Js(1), Js(2), Js(3), Js(4));
    if equal(spec, NONE) {
        let input = object([
            ("column", strict_get(item, text("column"))),
            ("row", item.field("row")),
        ]);
        for key in ["left", "right", "top", "bottom"] {
            let v = or(item.field(key), numeric(0.));
            set(
                input,
                text(key),
                if is_object(v) { v.field("value") } else { v },
            );
        }
        return input.0;
    }
    let from = strict_get(item, spec.field("axis"));
    let span = or(get(item, spec.field("span")), numeric(1.));
    let key = spec.field("size");
    let size = match number(get(item, key), key) {
        Ok(v) => v,
        Err(e) => return e.0,
    };
    let suffix = string_value(spec.field("weight"));
    let on = child(as_number(index) as u32);
    let own = each(facts)
        .rev()
        .find(|f| string_value(f.field("path")).ends_with(&suffix) && equal(f.field("on"), on))
        .unwrap_or(NONE);
    object([
        ("from", from),
        ("span", span),
        ("size", size),
        ("weight", or(own.field("value"), numeric(0.))),
    ])
    .0
}
