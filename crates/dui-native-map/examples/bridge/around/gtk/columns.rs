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
fn tracks(c: Context, count: Js) -> Outcome {
    let result = select("measure", object([("op", text("tracks"))]))?;
    let columns = result.field("columns");
    let value = columns.field("value");
    let first = at(value.field("tracks"), 0);
    put(value, "tracks", repeated(count, first)?);
    let out = array();
    for model in [result.field("display"), columns] {
        append(
            out,
            c.write(c.rule("gives"), NONE, object([("model", model)]))?,
        )
    }
    Ok(gives(out))
}
fn fitting(c: Context) -> Outcome {
    let count = c.given("columns")?;
    if as_number(count) > 0. {
        return tracks(c, count);
    }
    let limits = array();
    for name in entries(c.rule("limits")) {
        let v = single(c.field("given"), name)?;
        append(
            limits,
            if absent(v) {
                single(c.field("near"), name)?
            } else {
                v
            },
        )
    }
    let least = measure(or(at(limits, 0), numeric(1.)))?;
    let most = measure(or(
        at(limits, 1),
        or(c.rule("usual"), numeric(f64::INFINITY)),
    ))?;
    let input = object([("least", least), ("most", most)]);
    let fixed = select("columns", input)?;
    if !null(fixed) {
        return tracks(c, coerce(fixed));
    }
    let room = number(c.around("room", "the width of the box")?, c.rule("room"))?;
    let widths = c.around("children", "the natural widths of the children")?;
    if !is_array(widths) || length(widths) == 0 {
        return Err(no_list(c.rule("children"), "widths"));
    }
    if !yes(c.given("homogeneous")?) && truth(c.rule("even")) && !uniform(widths) {
        return Err(issue(
            "Children of different widths make columns whose widths the documentation does not say",
        ));
    }
    let gap = or(single(c.field("near"), c.rule("gap"))?, numeric(0.));
    put(input, "room", room);
    if is_number(gap) {
        put(input, "widths", converted(widths)?);
        put(input, "gap", measure(gap)?)
    } else {
        let span = add(room, gap);
        let widest = coerce(select("column", converted(widths)?)?);
        put(input, "span", measure(span)?);
        put(input, "pitch", measure(add(widest, gap))?)
    }
    tracks(c, coerce(select("columns", input)?))
}
fn column(c: Context) -> Outcome {
    let fixed = or(c.near("fixed-width")?, numeric(-1.));
    let mode = js_string(or(c.given("sizing")?, text("")));
    let n = as_number(fixed);
    let name = select(
        "measure",
        object([
            ("op", c.rule("by")),
            ("rule", c.field("rule")),
            ("mode", mode),
            ("present", boolean(n.is_nan() || n >= 0.)),
        ]),
    )?;
    if null(name) {
        return one(c, c.rule("gives"), fixed, dp());
    }
    let widths = pair(
        c.field("around"),
        name,
        text("the widths of the cells of the column"),
    )?;
    if !is_array(widths) || length(widths) == 0 {
        return Err(no_list(name, "widths"));
    }
    one(
        c,
        c.rule("gives"),
        coerce(select("column", converted(widths)?)?),
        dp(),
    )
}
fn wrap_cell(c: Context) -> Outcome {
    let width = or(c.given("wrap-width")?, numeric(-1.));
    let measured = measure(width)?;
    let present =
        entries(c.field("read")).any(|f| equal(last_name(f.field("path")), text("wrap-width")));
    let mode = select(
        "measure",
        object([
            ("op", c.rule("by")),
            ("width", measured),
            ("present", boolean(present)),
            ("mode", js_string(or(c.given("wrap-mode")?, text("char")))),
        ]),
    )?;
    if null(mode) {
        return Ok(fresh());
    }
    let cell = number(c.around("cell", "the width of the cell")?, c.rule("cell"))?;
    let path = c.rule("gives");
    let first = pair(c.field("like"), path.field("wrap"), boolean(true))?;
    let second = pair(c.field("like"), path.field("mode"), mode)?;
    let size = select("wrap", object([("width", coerce(width)), ("cell", cell)]))?;
    Ok(gives(list(&[
        first,
        second,
        c.write(path.field("width"), or(size, numeric(f64::NAN)), dp())?,
    ])))
}
pub(super) fn apply(c: Context, k: &str) -> Outcome {
    Ok(match k {
        "fittingColumns" => fitting(c)?,
        "columnWidth" => column(c)?,
        "cellWrap" => wrap_cell(c)?,
        _ => super::desktop::apply(c, k)?,
    })
}
/// Every width is the same one, where NaN equals itself.
fn uniform(widths: Js) -> bool {
    let first = at(widths, 0);
    let nan = |v: Js| is_number(v) && as_number(v).is_nan();
    length(widths) > 0 && entries(widths).all(|v| equal(v, first) || nan(v) && nan(first))
}
