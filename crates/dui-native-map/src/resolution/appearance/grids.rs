//! Track sizing and cell placement. Repeated tracks cross as one template
//! and a count. The host materializes copies beside the original views.
use super::*;
fn size(v: &F) -> Option<(f64, f64)> {
    let side = |i: usize, k: &str| {
        v.items()
            .get(i)
            .or_else(|| v.field(k))
            .map_or(Some(0.), F::number)
    };
    Some((side(0, "width")?, side(1, "height")?))
}
fn lines(key: &str, n: f64, track: F) -> F {
    pair(key, F::object([("count", num(n)), ("track", track)]))
}
fn line(min: f64, max: f64) -> F {
    let end = if max > 0. {
        length(max, "px")
    } else {
        F::object([("fr", num(1.))])
    };
    F::object([("min", length(min, "px")), ("max", end)])
}
fn spaces(style: &mut Vec<F>, layout: &F, key: &str, usual: f64) {
    let inset = layout.at(key);
    for (property, value) in [
        (
            "columnGap",
            given(layout, "minimumInteritemSpacing")
                .cloned()
                .unwrap_or_else(|| num(usual)),
        ),
        (
            "rowGap",
            given(layout, "minimumLineSpacing")
                .cloned()
                .unwrap_or_else(|| num(usual)),
        ),
        ("paddingTop", inset.at("top").clone()),
        ("paddingLeft", inset.at("left").clone()),
        ("paddingBottom", inset.at("bottom").clone()),
        ("paddingRight", inset.at("right").clone()),
    ] {
        if truthy(&value) {
            style.push(pair(
                property,
                F::object([
                    ("kind", text("length")),
                    ("value", value),
                    ("unit", text("px")),
                ]),
            ))
        }
    }
}
fn shared(a: &F, n: f64) -> Option<Vec<F>> {
    let (w, h) = size(a.at("minimumItemSize"))?;
    let (max_w, max_h) = size(a.at("maximumItemSize"))?;
    if !truthy(a.at("maximumNumberOfColumns")) && w != 0. {
        return None;
    }
    let limit = |key: &str, full: f64| {
        if !truthy(a.at(key)) {
            return full;
        }
        let count = measure(a, key);
        if count.is_nan() || full.is_nan() {
            0.
        } else {
            count.min(full)
        }
    };
    let cols = limit("maximumNumberOfColumns", n);
    let rows = if cols == 0. {
        0.
    } else {
        limit("maximumNumberOfRows", (n / cols).ceil())
    };
    let mut style = vec![
        pair("display", text("grid")),
        lines("gridTemplateColumns", cols, line(w, max_w)),
        lines("gridTemplateRows", rows, line(h, max_h)),
    ];
    spaces(&mut style, a, "margins", 0.);
    Some(style)
}
fn flow(a: &F, width: f64) -> Option<Vec<F>> {
    let (w, h) = size(a.at("estimatedItemSize"))
        .filter(|(x, y)| *x != 0. && *y != 0.)
        .or_else(|| size(a.at("itemSize")))?;
    if w == 0.
        || width == 0.
        || given(a, "scrollDirection").is_some_and(|d| d.text().map(last) != Some("vertical"))
    {
        return None;
    }
    let inset = a.at("sectionInset");
    let room = width - number(inset.at("left")) - number(inset.at("right"));
    let sum = |n: f64| match a.field("minimumInteritemSpacing") {
        None => n + 10.,
        Some(arg @ (F::Text(_) | F::Record(_) | F::List(_))) => {
            number(&text(&format!("{n}{}", js(Some(arg)))))
        }
        Some(arg) => n + number(arg),
    };
    let cols = (sum(room) / sum(w)).floor();
    let cols = if cols.is_nan() { 0. } else { cols.max(1.) };
    let mut style = vec![
        pair("display", text("grid")),
        lines("gridTemplateColumns", cols, length(w, "px")),
        lines("gridAutoRows", 1., length(h, "px")),
        pair(
            "justifyContent",
            text(if cols > 1. { "spaceBetween" } else { "center" }),
        ),
        pair("alignContent", text("start")),
    ];
    spaces(&mut style, a, "sectionInset", 10.);
    Some(style)
}
pub(super) fn collection(v: &F) -> Option<F> {
    let (w, h) = size(v.at("frame")).unwrap_or_default();
    if flag(v, "own") {
        return (w != 0. && h != 0.)
            .then(|| F::List(vec![pair("width", num(w)), pair("height", num(h))]));
    }
    let n = v.at("count").number()?;
    let skip = || Some(F::object([]));
    if n == 0. {
        return None;
    }
    if flag(v, "framed") {
        return skip();
    }
    let a = v.at("args");
    let (style, key) = match v.string("type").map(last)? {
        "NSCollectionViewCompositionalLayout" => {
            return Some(F::object([(
                "view",
                F::object([("width", num(w)), ("height", num(h))]),
            )]));
        }
        "NSCollectionViewGridLayout" => (shared(a, n)?, "margins"),
        "NSCollectionViewFlowLayout" => match flow(a, w) {
            Some(style) => (style, "sectionInset"),
            None => return skip(),
        },
        _ => return skip(),
    };
    if a.field(key) == Some(&F::Null) {
        return Some(F::object([("invalidInset", F::Bool(true))]));
    }
    Some(F::object([
        ("style", F::List(style)),
        ("wrap", F::Bool(flag(v, "background"))),
    ]))
}
fn direction(axis: &str, space: &F) -> Vec<F> {
    vec![
        pair("display", text("flex")),
        pair("direction", text(axis)),
        pair("gap", space.clone()),
    ]
}
pub(super) fn grid(v: &F) -> Option<F> {
    let cols = v.at("columns").number().filter(|n| *n > 0.)?;
    let rule = v.at("rule");
    let fill = flag(v, "fill");
    let mark = given(rule.at("on"), v.string("mode").map(last).unwrap_or(""))
        .unwrap_or_else(|| rule.at("on").at("default"));
    let share = vec![pair("grow", num(1.)), pair("flexBasis", num(0.))];
    let mut row = if fill { share.clone() } else { vec![] };
    row.extend(direction("row", v.at("across")));
    let mut base = vec![];
    if fill {
        base = share
    } else if v.has("width") {
        base.extend([
            pair("width", v.at("width").clone()),
            pair("height", v.at("height").clone()),
        ])
    }
    let mut cells = Vec::new();
    for (i, cell) in v.at("cells").items().iter().enumerate() {
        let index = i as f64;
        let chosen = flag(cell, "equal")
            || v.at("row").number() == Some((index / cols).floor())
                && v.at("column").number() == Some(index % cols);
        let highlighted = if chosen && mark.has("isHighlighted") {
            truthy(mark.at("isHighlighted"))
        } else {
            flag(cell, "highlighted")
        };
        let mut declares = base.clone();
        if !highlighted
            && flag(v, "draw")
            && let Some(color) = v.string("color")
        {
            declares.push(pair(
                "background",
                F::object([
                    ("kind", text("color")),
                    ("value", text(&color.to_lowercase())),
                ]),
            ))
        }
        declares.extend([
            pair("display", text("flex")),
            pair("alignItems", text("center")),
        ]);
        let mut item = F::object([("declares", F::List(declares))]);
        if chosen {
            item.put("mark", mark.clone())
        }
        cells.push(item)
    }
    Some(F::object([
        ("style", F::List(direction("column", v.at("down")))),
        ("row", F::List(row)),
        ("count", num((cells.len() as f64 / cols).ceil())),
        ("cells", F::List(cells)),
    ]))
}
