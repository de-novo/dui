//! Columns preserve the original JS measurements until homogeneity and
//! addition have been resolved. Repeated tracks use one shared model object.
use super::*;
fn converted(widths: Js) -> Outcome {
    let out = array();
    for v in entries(widths) {
        append(out, measure(v)?)
    }
    Ok(out)
}
fn tracks(count: Js) -> Outcome {
    let result = select("measure", object([("op", text("tracks"))]))?;
    let columns = result.field("columns");
    let value = columns.field("value");
    let first = at(value.field("tracks"), 0);
    put(value, "tracks", pair(port("repeated"), count, first)?);
    let out = array();
    for model in [result.field("display"), columns] {
        append(out, like(rule("gives"), NONE, object([("model", model)]))?)
    }
    Ok(gives(out))
}
fn fitting() -> Outcome {
    let count = given("columns")?;
    if as_number(count) > 0. {
        return tracks(count);
    }
    let limits = array();
    for name in entries(rule("limits")) {
        let v = single(field("given"), name)?;
        append(
            limits,
            if absent(v) {
                single(field("near"), name)?
            } else {
                v
            },
        )
    }
    let least = measure(fallback(at(limits, 0), numeric(1.)))?;
    let most = measure(fallback(
        at(limits, 1),
        fallback(rule("usual"), numeric(f64::INFINITY)),
    ))?;
    let input = object([("least", least), ("most", most)]);
    let fixed = select("columns", input)?;
    if !null(fixed) {
        return tracks(coerce(fixed)?);
    }
    let room = number(around("room", "the width of the box")?, rule("room"))?;
    let widths = around("children", "the natural widths of the children")?;
    if !is_array(widths) || length(widths) == 0 {
        return Ok(missing(rule("children"), "widths"));
    }
    if !yes(given("homogeneous")?)
        && truth(rule("even"))
        && !truth(single(port("uniform"), widths)?)
    {
        return Ok(issue(
            "Children of different widths make columns whose widths the documentation does not say",
        ));
    }
    let gap = fallback(single(field("near"), rule("gap"))?, numeric(0.));
    put(input, "room", room);
    if is_number(gap) {
        put(input, "widths", converted(widths)?);
        put(input, "gap", measure(gap)?)
    } else {
        let span = add(room, gap);
        let widest = coerce(select("column", converted(widths)?)?)?;
        put(input, "span", measure(span)?);
        put(input, "pitch", measure(add(widest, gap))?)
    }
    tracks(coerce(select("columns", input)?)?)
}
fn column() -> Outcome {
    let fixed = fallback(near("fixed-width")?, numeric(-1.));
    let mode = js_string(fallback(given("sizing")?, text("")));
    let n = as_number(fixed);
    let name = select(
        "measure",
        object([
            ("op", rule("by")),
            ("rule", field("rule")),
            ("mode", mode),
            ("present", boolean(n.is_nan() || n >= 0.)),
        ]),
    )?;
    if null(name) {
        return one(rule("gives"), fixed, dp());
    }
    let widths = pair(
        field("around"),
        name,
        text("the widths of the cells of the column"),
    )?;
    if !is_array(widths) || length(widths) == 0 {
        return Ok(missing(name, "widths"));
    }
    one(
        rule("gives"),
        coerce(select("column", converted(widths)?)?)?,
        dp(),
    )
}
fn wrap_cell() -> Outcome {
    let width = fallback(given("wrap-width")?, numeric(-1.));
    let measured = measure(width)?;
    let present =
        entries(field("read")).any(|f| equal(last_name(f.field("path")), text("wrap-width")));
    let mode = select(
        "measure",
        object([
            ("op", rule("by")),
            ("width", measured),
            ("present", boolean(present)),
            (
                "mode",
                js_string(fallback(given("wrap-mode")?, text("char"))),
            ),
        ]),
    )?;
    if null(mode) {
        return Ok(fresh());
    }
    let cell = number(around("cell", "the width of the cell")?, rule("cell"))?;
    let path = rule("gives");
    let first = pair(field("like"), path.field("wrap"), boolean(true))?;
    let second = pair(field("like"), path.field("mode"), mode)?;
    let size = select("wrap", object([("width", coerce(width)?), ("cell", cell)]))?;
    Ok(gives(list(&[
        first,
        second,
        like(path.field("width"), fallback(size, numeric(f64::NAN)), dp())?,
    ])))
}
pub(super) fn apply(k: &str) -> Outcome {
    Ok(match k {
        "fittingColumns" => fitting()?,
        "columnWidth" => column()?,
        "cellWrap" => wrap_cell()?,
        _ => super::desktop::apply(k)?,
    })
}
