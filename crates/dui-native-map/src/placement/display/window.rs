//! A window uses the measured display axes. Android applies the maximum
//! aspect ratio before the minimum, and a declared orientation takes priority.
use super::*;

fn display(v: &F) -> Result<(f64, f64)> {
    let size = v.at("display");
    Ok((
        number(size.at("width"), "width")?,
        number(size.at("height"), "height")?,
    ))
}

fn length_on(fact: &F, side: f64) -> Result<f64> {
    if fact.string("unit") == Some("percent") {
        Ok(side * coerced(fact.at("value"))? / 100.)
    } else {
        number(fact.at("value"), path(fact, "path")?)
    }
}

pub(super) fn least(v: &F) -> Result<F> {
    let (w, h) = display(v)?;
    let suffix = if w < h { "Minor" } else { "Major" };
    let selected = v
        .at("read")
        .items()
        .iter()
        .rfind(|x| x.string("path").is_some_and(|key| key.ends_with(suffix)));
    let Some(fact) = selected else {
        return Ok(F::Null);
    };
    Ok(F::List(vec![on(
        length(path(v, "gives")?, length_on(fact, w)?),
        "window",
    )]))
}

pub(super) fn floating(v: &F) -> Result<F> {
    let gives = v.at("gives");
    let floating = yes(v, "floating");
    let size = if floating {
        "wrap_content"
    } else {
        "match_parent"
    };
    let mut facts = vec![];
    for side in ["width", "height"] {
        facts.push(on(write(path(gives, side)?, text(size)), "window"));
    }
    if floating {
        let mut gravity = on(write(path(gives, "place")?, text("center")), "window");
        gravity.put("container", obj([("tag", text("FrameLayout"))]));
        facts.push(gravity);
    }
    Ok(F::List(facts))
}

fn size_writes(gives: &F, width: f64, height: f64) -> Result<F> {
    Ok(F::List(vec![
        on(length(path(gives, "width")?, width), "window"),
        on(length(path(gives, "height")?, height), "window"),
    ]))
}

pub(super) fn bounds(v: &F) -> Result<F> {
    let (w, h) = display(v)?;
    let gives = v.at("gives");
    let (mut long, mut short) = (w.max(h), w.min(h));
    if let Some(orientation) = v.string("orientation") {
        let name = orientation.to_ascii_lowercase();
        let upright = name.contains("portrait");
        if (!upright && !name.contains("landscape")) || upright == (h >= w) {
            return Ok(F::Null);
        }
        let strip = short * short / long;
        return if upright {
            size_writes(gives, strip, short)
        } else {
            size_writes(gives, short, strip)
        };
    }
    if let Some(max) = v.field("most").map(coerced).transpose()?
        && long / short > max
    {
        long = short * max;
    }
    if let Some(min) = v.field("least").map(coerced).transpose()?
        && long / short < min
    {
        short = long / min;
    }
    if w < h {
        size_writes(gives, short, long)
    } else {
        size_writes(gives, long, short)
    }
}

pub(super) fn free(v: &F) -> Result<F> {
    if !yes(v, "enabled") {
        return Ok(F::Null);
    }
    let (w, h) = display(v)?;
    let mut facts = vec![];
    for fact in v.at("read").items() {
        let (axis, room) = if path(fact, "path")?.ends_with("Width") {
            ("width", w)
        } else {
            ("height", h)
        };
        facts.push(on(
            length(path(v.at("gives"), axis)?, length_on(fact, room)?),
            "window",
        ));
    }
    Ok(F::List(facts))
}

pub(super) fn cells(v: &F) -> Result<F> {
    let mut facts = vec![];
    for (key, axis) in [("targetCellWidth", "width"), ("targetCellHeight", "height")] {
        if let Some(count) = v.field(key) {
            let size = number(count, key)? * number(v.at("cell").at(axis), axis)?;
            facts.push(length(path(v.at("gives"), axis)?, size));
        }
    }
    Ok(F::List(facts))
}

fn inset(value: &F, edge: &str) -> Result<f64> {
    value.field(edge).map_or(Ok(0.), |x| number(x, edge))
}

pub(super) fn cutout(v: &F) -> Result<F> {
    let mode = v.string("mode");
    if mode == Some("always") {
        return Ok(F::Null);
    }
    let (w, h) = display(v)?;
    let mut facts = vec![];
    for (edge, suffix) in [
        ("left", "Left"),
        ("top", "Top"),
        ("right", "Right"),
        ("bottom", "Bottom"),
    ] {
        let size = inset(v.at("cut"), edge)?;
        if size <= 0. {
            continue;
        }
        let keep = match mode {
            Some("shortEdges") => (h >= w) != matches!(edge, "top" | "bottom"),
            Some("never") => true,
            Some("default") => size > inset(v.at("bars"), edge)?,
            _ => true,
        };
        if keep {
            let key = format!("{}{suffix}", path(v, "gives")?);
            facts.push(on(length(&key, size), "behindWindow"));
        }
    }
    Ok(F::List(facts))
}

pub(super) fn bars(v: &F) -> Result<F> {
    if !yes(v, "enabled") {
        return Ok(F::Null);
    }
    let mut facts = vec![];
    for (edge, suffix) in [("top", "Top"), ("bottom", "Bottom")] {
        let key = format!("{}{suffix}", path(v, "gives")?);
        facts.push(on(length(&key, inset(v.at("bars"), edge)?), "window"));
    }
    Ok(F::List(facts))
}
