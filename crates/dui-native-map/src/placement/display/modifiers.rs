//! Compose placement computes the geometry once. The writes here bind it
//! to the rule's axis and part, including the reset on a fixed-size page.
use super::{compose::Kind as Geometry, *};

// An offset can overflow when two finite positions are far apart.
fn offset(mut point: F) -> F {
    for axis in ["x", "y"] {
        if let Some(x) = point.at(axis).at("value").number()
            && !x.is_finite()
        {
            point.put(axis, obj([("value", quantity(x)), ("unit", text("dp"))]));
        }
    }
    point
}

fn fill(target: &str) -> F {
    write(target, obj([("fraction", obj([("value", n(1.))]))]))
}

pub(super) fn fit(v: &F, outside: bool) -> Result<F> {
    number(v.at("width"), "width")?;
    number(v.at("height"), "height")?;
    let kind = if outside {
        Geometry::Outside
    } else {
        Geometry::Inside
    };
    let gives = v.at("gives");
    let mut padding = write(path(gives, "padding")?, compose::read(kind, v)?);
    padding.put("direction", text("ltr"));
    Ok(F::List(vec![fill(path(gives, "fill")?), padding]))
}

pub(super) fn align(v: &F) -> Result<F> {
    for side in ["width", "height"] {
        if let Some(pair) = v.field(side) {
            number(pair.at("room"), side)?;
            number(pair.at("own"), side)?;
        }
    }
    let value = compose::read(Geometry::Align, v)?;
    if value.has("measure") {
        return Ok(value);
    }
    Ok(F::List(vec![on(
        write(path(v, "gives")?, offset(value)),
        "content",
    )]))
}

pub(super) fn pages(v: &F) -> Result<F> {
    let gives = v.at("gives");
    let mut rows = vec![obj([
        ("path", text(path(v, "path")?)),
        ("original", F::Bool(true)),
    ])];
    let page = compose::read(Geometry::Page, v)?;
    if let Some(size) = page.number() {
        rows.push(on(length(path(gives, "size")?, size), "page"));
        rows.push(on(write(path(gives, "shrink")?, n(0.)), "page"));
    } else {
        rows.push(on(fill(path(gives, "fill")?), "page"));
    }
    Ok(F::List(rows))
}

pub(super) fn width(v: &F) -> Result<F> {
    if !yes(v, "enabled") {
        return Ok(F::Null);
    }
    let max = number(v.at("widest"), path(v, "name")?)?;
    Ok(F::List(vec![on(
        write(path(v, "gives")?, obj([("max", dp(max))])),
        path(v, "on")?,
    )]))
}

pub(super) fn popup(v: &F) -> Result<F> {
    number(v.at("x"), "x")?;
    number(v.at("y"), "y")?;
    if v.has("screen") {
        for axis in ["width", "height"] {
            number(v.at("screen").at(axis), axis)?;
            number(v.at("popup").at(axis), axis)?;
        }
    }
    Ok(F::List(vec![write(
        path(v, "gives")?,
        compose::read(Geometry::Popup, v)?,
    )]))
}

pub(super) fn layout(v: &F) -> Result<F> {
    let result = compose::read(Geometry::Layout, v)?;
    let mut rows = vec![];
    for key in ["size", "offset"] {
        let mut row = write(path(v.at("gives"), key)?, result.at(key).clone());
        if let Some(target) = v.string("on").filter(|s| !s.is_empty()) {
            row = on(row, target);
        }
        rows.push(row);
    }
    Ok(F::List(rows))
}

pub(super) fn tab(v: &F) -> Result<F> {
    if !v.has("tab") {
        let index = number(v.at("index"), "selectedTabIndex")?;
        return Ok(obj([(
            "measure",
            text(format!("{}@tab-{}", path(v, "name")?, js_text(index + 1.))),
        )]));
    }
    let result = compose::read(Geometry::Tab, v)?;
    let gives = v.at("gives");
    Ok(F::List(vec![
        length(path(gives, "width")?, number(result.at("width"), "width")?),
        write(path(gives, "offset")?, offset(result.at("offset").clone())),
    ]))
}
