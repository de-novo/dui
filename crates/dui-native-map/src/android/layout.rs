//! Compose positions, grid tracks and painters. Physical sides are only
//! resolved with a known layout direction, except for symmetric values.
use super::*;

fn rtl(o: &F) -> Option<bool> {
    match o.string("direction")? {
        "ltr" => Some(false),
        "rtl" => Some(true),
        _ => None,
    }
}

fn place(v: &F, horizontal: bool, o: &F) -> Option<&'static str> {
    if v.is_object() {
        only(v, &["bias", "horizontalBias", "verticalBias", "absolute"])?;
        let key = if horizontal {
            "horizontalBias"
        } else {
            "verticalBias"
        };
        let bias = v.at("bias").number().or_else(|| v.at(key).number())?;
        if bias == 0. {
            return Some("center");
        }
        if bias.abs() != 1. {
            return None;
        }
        let flip = horizontal && yes(v, "absolute") && rtl(o)?;
        return Some(if (bias < 0.) != flip { "start" } else { "end" });
    }
    let name = v.text()?;
    if name == "Center" {
        return Some("center");
    }
    let pair = ["Top", "Center", "Bottom"].into_iter().find_map(|y| {
        let x = allowed(
            name.strip_prefix(y)?,
            &["Start", "Center", "End", "Left", "Right"],
        )?;
        Some((x, y))
    });
    let name = pair.map_or(name, |(x, y)| if horizontal { x } else { y });
    match (horizontal, name) {
        (true, "Start") | (false, "Top") => Some("start"),
        (true, "End") | (false, "Bottom") => Some("end"),
        (true, "CenterHorizontally") | (false, "CenterVertically") | (_, "Center") => {
            Some("center")
        }
        (true, "Left" | "Right") => Some(if (name == "Left") != rtl(o)? {
            "start"
        } else {
            "end"
        }),
        _ => None,
    }
}
pub(super) fn align(v: &F, o: &F, arrange: bool) -> Option<F> {
    let short;
    let mut value = v;
    if arrange && let Some(s) = v.text() {
        let name = s.strip_prefix("Absolute.").unwrap_or(s);
        match name {
            "SpaceBetween" => return Some(keyword("spaceBetween")),
            "SpaceAround" => return Some(keyword("spaceAround")),
            "SpaceEvenly" => return Some(keyword("spaceEvenly")),
            _ => (),
        }
        short = text(name);
        value = &short;
    }
    Some(keyword(place(
        value,
        o.string("axis") == Some("horizontal"),
        o,
    )?))
}

pub(super) fn position(v: &F, o: &F) -> Option<F> {
    let (mut x, y) = if only(v, &["horizontalBias", "verticalBias"]).is_some() {
        (
            v.at("horizontalBias").number()?,
            v.at("verticalBias").number()?,
        )
    } else {
        let bias = |axis| {
            Some(match place(v, axis, o)? {
                "start" => -1.,
                "end" => 1.,
                _ => 0.,
            })
        };
        (bias(true)?, bias(false)?)
    };
    if x != 0. && rtl(o)? {
        x = -x
    }
    Some(obj([
        ("kind", text("position")),
        ("x", alignment((x + 1.) / 2.)),
        ("y", alignment((y + 1.) / 2.)),
    ]))
}

pub(super) fn painter(v: &F, o: &F) -> Option<F> {
    let mut layer = drawable::image(v.at("painter").at("value"))?;
    let position = position(v.at("alignment").at("value"), o)?;
    let scale = match v.at("scale").string("value")? {
        "Fit" => obj([("kind", text("contain"))]),
        "Crop" => obj([("kind", text("cover"))]),
        "FillBounds" => drawable::full(),
        _ => return None,
    };
    layer.put("size", scale);
    layer.put(
        "position",
        point(position.at("x").clone(), position.at("y").clone()),
    );
    Some(layers(vec![layer]))
}

pub(super) fn inset(v: &F, o: &F) -> Option<F> {
    let left = dim(v.at("left"), UNITS)?;
    let right = dim(v.at("right"), UNITS)?;
    let flip = if left.0 == right.0 {
        rtl(o).unwrap_or(false)
    } else {
        rtl(o)?
    };
    let (x, u) = if (o.string("side") == Some("start")) != flip {
        left
    } else {
        right
    };
    Some(length(x, u))
}

pub(super) fn fraction(v: &F, o: &F) -> Option<F> {
    let f = v.number().filter(|x| (0.0..=1.).contains(x))?;
    if f == 1. {
        return Some(keyword("fill"));
    }
    (o.field("parent")? != o.at("axis")).then(|| length(round(f * 100.), "percent"))
}

pub(super) fn gap(v: &F, u: Option<&str>, o: &F) -> Option<F> {
    if let Some(u) = u {
        return Some(length(nonnegative(v)?, allowed(u, &["dp"])?));
    }
    only(v, &["all", "row", "column"])?;
    let arg = v
        .field("all")
        .filter(|x| **x != F::Null)
        .or_else(|| v.field(o.string("axis")?))?;
    length_of(arg, &["dp"])
}

fn grid(tracks: Vec<F>) -> Option<F> {
    (!tracks.is_empty()).then(|| obj([("kind", text("tracks")), ("tracks", F::List(tracks))]))
}

pub(super) fn cells(v: &F) -> Option<F> {
    match v.string("cells")? {
        "Sizes" => {
            only(v, &["cells", "sizes"])?;
            let sizes = v.at("sizes").items();
            for item in sizes {
                dim(item, SCREEN)?;
            }
            grid(sizes.to_vec())
        }
        "Fixed" => {
            only(v, &["cells", "count"])?;
            let count = v
                .at("count")
                .number()
                .filter(|n| n.fract() == 0. && (1.0..=1000.).contains(n))?;
            grid(vec![
                obj([
                    ("min", size(0., "px")),
                    ("max", obj([("fr", n(1.))]))
                ]);
                count as usize
            ])
        }
        _ => None,
    }
}

fn track(item: &F) -> Option<F> {
    if matches!(item.text(), Some("auto" | "min-content" | "max-content")) {
        return Some(item.clone());
    }
    if only(item, &["fr"]).is_some() {
        return Some(obj([("fr", n(nonnegative(item.at("fr"))?))]));
    }
    if only(item, &["share"]).is_some() {
        return Some(size(
            round(nonnegative(item.at("share"))? * 100.),
            "percent",
        ));
    }
    if only(item, &["min", "max"]).is_some() {
        dim(item.at("min"), SCREEN)?;
        let fr = nonnegative(item.at("max").at("fr"))?;
        return Some(obj([
            ("min", item.at("min").clone()),
            ("max", obj([("fr", n(fr))])),
        ]));
    }
    let (x, u) = dim(item, SCREEN)?;
    Some(size(x, u))
}

pub(super) fn tracks(v: &F, u: Option<&str>) -> Option<F> {
    if let Some(u) = u {
        return grid(vec![size(nonnegative(v)?, allowed(u, SCREEN)?)]);
    }
    grid(list(v).iter().map(track).collect::<Option<_>>()?)
}
