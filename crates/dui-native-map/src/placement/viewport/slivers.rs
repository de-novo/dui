//! Slivers consume the viewport in sequence. A pinned header can displace
//! the following clip, while a collapsing bar moves only its background.
use super::*;

pub(super) fn remaining(v: &F) -> Result<F> {
    let viewport = number(v.at("viewport"), "viewport")?;
    let left = (viewport - number(v.at("before"), "before")?).max(0.);
    Ok(if v.at("scrollBody") == &F::Bool(false) {
        obj([("least", obj([("minHeight", dp(six_decimals(left)))]))])
    } else {
        obj([("fixed", n(left))])
    })
}

pub(super) fn header(v: &F) -> Result<F> {
    let min = number(v.at("least"), "minExtent")?;
    let max = number(v.at("most"), "maxExtent")?;
    Ok(scalar(min.max(max - number(v.at("offset"), "offset")?)))
}

fn corners(radius: &F) -> Result<Vec<F>> {
    ["topLeft", "topRight", "bottomRight", "bottomLeft"]
        .into_iter()
        .map(|corner| {
            let length = |axis| {
                radius
                    .field(&format!("{corner}.{axis}"))
                    .map(|x| number(x, "borderRadius"))
                    .transpose()
                    .map(|x| n(x.unwrap_or(0.)))
            };
            Ok(obj([("x", length("x")?), ("y", length("y")?)]))
        })
        .collect()
}

pub(super) fn clip(v: &F) -> Result<F> {
    let width = number(v.at("width"), "width")?;
    let extent = number(v.at("extent"), "extent")?;
    let scrolled = number(v.at("offset"), "offset")?;
    let covered = number(v.at("overlap"), "overlap")?.max(0.);
    let radii = v.field("radius").map(corners).transpose()?;
    let rounded = match radii.as_deref() {
        Some([tl, tr, br, bl]) if v.string("mode") == Some("preserveShape") => {
            val(tl, "y").max(val(tr, "y")) + val(bl, "y").max(val(br, "y"))
        }
        _ => 0.,
    };
    let free = (extent - rounded).max(0.);
    let shift = (free - scrolled).max(-free.min(scrolled)).min(covered);
    let top = (shift + scrolled).max(0.);
    if top == 0. {
        return Ok(F::Null);
    }
    let rect = obj([
        ("left", n(0.)),
        ("top", n(six_decimals(top))),
        ("right", n(width)),
        ("bottom", n(extent)),
    ]);
    Ok(match radii {
        Some(r) => obj([("roundRect", obj([("rect", rect), ("radii", F::List(r))]))]),
        None => obj([("rect", rect)]),
    })
}

pub(super) fn background(v: &F) -> Result<F> {
    let now = number(v.at("now"), "now")?;
    let least = number(v.at("least"), "least")?;
    let most = number(v.at("most"), "most")?;
    let share = if most > least {
        (1. - (now - least) / (most - least)).clamp(0., 1.)
    } else {
        0.
    };
    let top = if v.string("mode") == Some("pin") {
        now - most
    } else {
        -share * (most - least) / 4.
    };
    Ok(scalar(six_decimals(top)))
}

pub(super) fn title(v: &F) -> Result<F> {
    let least = number(v.at("least"), "least")?;
    let most = number(v.at("most"), "most")?;
    let offset = number(v.at("offset"), "offset")?;
    Ok(if offset < most - least - number(v.at("early"), "early")? {
        n(0.)
    } else {
        F::Null
    })
}

pub(super) fn row(v: &F) -> Result<F> {
    let height = number(v.at("height"), "height")?;
    Ok(n((height - number(v.at("offset"), "offset")?)
        .max(0.)
        .min(height)))
}

pub(super) fn stack(v: &F) -> Result<F> {
    let count = number(v.at("count"), "count")?;
    let first = v.string("order") == Some("firstIsTop");
    let each = v.string("each").ok_or("Missing sliver name")?;
    Ok(batch(v, count, |at| {
        let value = if first {
            count - at as f64
        } else {
            (at + 1) as f64
        };
        Some(obj([
            ("on", text(format!("{each}-{}", at + 1))),
            ("value", n(value)),
        ]))
    }))
}
