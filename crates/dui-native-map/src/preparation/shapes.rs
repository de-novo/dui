//! Insets and shape constructors from the resolved lengths of the SDK.
//! A reference in a constructed member denotes an original host argument.
use super::*;

const LOGICAL: [&str; 4] = [
    "topLeading",
    "topTrailing",
    "bottomTrailing",
    "bottomLeading",
];
const PHYSICAL: [&str; 4] = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
const SIDES: [(&str, usize, usize, &str); 4] = [
    ("top", 0, 1, "height"),
    ("leading", 0, 3, "width"),
    ("bottom", 3, 2, "height"),
    ("trailing", 1, 2, "width"),
];

fn plain(mut v: &F) -> &F {
    while let Some(next) = v.field("value") {
        v = next;
    }
    v
}

fn size(sizes: &F, at: usize, key: &str) -> Option<f64> {
    let Some(corner) = sizes.field(LOGICAL[at]) else {
        return Some(0.);
    };
    plain(plain(corner).at(key)).number()
}

pub(super) fn clear(v: &F) -> Option<F> {
    let given = plain(v.at("by"));
    let sizes = given
        .field("args")
        .filter(|s| s.is_object())
        .unwrap_or(given);
    if !sizes.is_object() {
        return None;
    }
    let mut included = [false; 4];
    if let Some(edges) = v.field("edges") {
        let edges = plain(edges);
        if edges == &F::Null {
            return None;
        }
        for edge in list(edges) {
            let key = plain(edge);
            match last(key.text().or_else(|| key.string("api"))?) {
                "all" => included.fill(true),
                "horizontal" => {
                    included[1] = true;
                    included[3] = true;
                }
                "vertical" => {
                    included[0] = true;
                    included[2] = true;
                }
                side => included[SIDES.iter().position(|s| s.0 == side)?] = true,
            }
        }
    } else {
        included.fill(true);
    }
    let mut out = F::object([]);
    for (i, (side, a, b, key)) in SIDES.iter().enumerate() {
        let value = if included[i] {
            size(sizes, *a, key)?.max(size(sizes, *b, key)?)
        } else {
            0.
        };
        out.put(side, num(value));
    }
    Some(out)
}

fn dp(amount: f64) -> F {
    F::object([("value", num(amount)), ("unit", text("dp"))])
}
fn value(key: &str) -> F {
    F::object([("value", text(key))])
}
fn typed(kind: &str, result: F) -> F {
    F::object([("kind", text(kind)), ("value", result)])
}
fn reason(message: &str) -> F {
    F::object([("reason", text(message))])
}
fn source(path: &[&str]) -> F {
    F::object([(
        "source",
        F::List(path.iter().map(|key| text(key)).collect()),
    )])
}

pub(super) fn insets(v: &F) -> Option<F> {
    let sides = plain(v.at("self"));
    if !sides.is_object() {
        return None;
    }
    let mut out = F::object([]);
    for (name, extra) in clear(v)?.pairs() {
        let base = if sides.at(name) == &F::Null {
            0.
        } else {
            plain(sides.at(name)).number()?
        };
        out.put(name, dp(base + extra.number()?));
    }
    Some(typed("insets", out))
}

pub(super) fn shape(v: &F) -> Option<F> {
    let shape = v.string("shape")?;
    let args = v.at("args");
    let mut result = F::object([("kind", value(shape))]);
    for (key, _) in args.pairs() {
        if !matches!(key.as_str(), "cornerSize" | "cornerRadii") {
            result.put(key, source(&[key]));
        }
    }
    if let Some(size) = args.field("cornerSize") {
        let size = size.at("value");
        let width = size.at("width");
        let height = size.at("height");
        if !width.is_object()
            || width.field("value") != height.field("value")
            || width.field("unit") != height.field("unit")
        {
            return Some(reason(
                "A corner with two different radii has no recorded curve",
            ));
        }
        result.put("cornerRadius", source(&["cornerSize", "value", "width"]));
    }
    if let Some(radii) = args.field("cornerRadii") {
        if !flag(v, "radii") {
            return None;
        }
        for key in LOGICAL {
            let radius = if radii.at("value").at(key) == &F::Null {
                dp(0.)
            } else {
                source(&["cornerRadii", "value", key])
            };
            result.put(&format!("{key}Radius"), radius);
        }
    }
    Some(typed(
        if matches!(shape, "circle" | "ellipse") {
            "inscribed"
        } else {
            "box"
        },
        result,
    ))
}

pub(super) fn container(v: &F) -> Option<F> {
    let Some(base) = v.field("container") else {
        return Some(reason(
            "The shape depends on the environment: containerShape",
        ));
    };
    if base == &F::Null {
        return Some(typed("box", F::object([("kind", value("rectangle"))])));
    }
    let len = |key| {
        let part = base.at(key);
        part.at("value")
            .number()
            .filter(|_| part.string("unit") == Some("dp"))
    };
    let radius = (len("cornerRadius")? - len("distance")?).max(0.);
    let mut out = F::object([
        ("kind", value("roundedRectangle")),
        ("cornerRadius", dp(radius)),
    ]);
    if let Some(style) = base.field("style") {
        out.put("style", F::object([("value", style.clone())]));
    }
    Some(typed("box", out))
}

pub(super) fn capsule(v: &F) -> Option<F> {
    let radius = v.at("maximumRadius");
    let radius = if !v.has("maximumRadius") || radius.field("value") == Some(&F::Null) {
        dp(9999.)
    } else if radius.string("unit") == Some("dp")
        && radius.at("value").number().is_none_or(|x| x >= 0.)
    {
        source(&["maximumRadius"])
    } else {
        return None;
    };
    Some(typed(
        "box",
        F::object([
            ("kind", value("roundedRectangle")),
            ("cornerRadius", radius),
        ]),
    ))
}

fn minimum(v: &F, key: &str) -> Option<(F, F)> {
    let part = v.at("args").at(key).at("value").at("minimum");
    if part.at("value") == &F::Null {
        return Some((num(0.), dp(0.)));
    }
    let (item, reference) = if flag(v.at("styles"), key) {
        (
            part.at("value").at("fixed"),
            source(&[key, "value", "minimum", "value", "fixed"]),
        )
    } else {
        (part, source(&[key, "value", "minimum"]))
    };
    (item.string("unit") == Some("dp")).then(|| (item.at("value").clone(), reference))
}

pub(super) fn corners(v: &F) -> Option<F> {
    let args = v.at("args");
    let physical = flag(v, "physical");
    let names = if physical { PHYSICAL } else { LOGICAL };
    let mut keys = [None; 4];
    for (key, targets) in v.at("corners").pairs() {
        if !args.has(key) {
            continue;
        }
        for target in targets.items() {
            if let Some(at) = names.iter().position(|s| target.text() == Some(*s)) {
                keys[at] = Some(key.as_str());
            }
        }
    }
    let mut out = F::object([("kind", value("unevenRoundedRectangle"))]);
    if physical {
        out.put("physical", F::object([("value", F::Bool(true))]));
    }
    let mut concentric = true;
    let mut fixed = true;
    for (name, key) in names.iter().zip(keys) {
        let Some(key) = key else {
            if physical {
                return None;
            }
            fixed = false;
            continue;
        };
        let style = args.at(key).at("value");
        if !style.is_object() {
            return None;
        }
        concentric &= flag(style.at("concentric"), "value");
        fixed &= style.at("fixed").string("unit") == Some("dp");
        out.put(&format!("{name}Radius"), source(&[key, "value", "fixed"]));
    }
    if concentric {
        let mut first = None;
        for key in keys {
            let (amount, reference) = if let Some(key) = key {
                minimum(v, key)?
            } else {
                (num(0.), dp(0.))
            };
            let (initial, _) = first.get_or_insert((amount.clone(), reference));
            if *initial != amount {
                return None;
            }
        }
        if flag(args.at("isUniform"), "value") {
            return Some(reason(
                "Uniform concentric corners need the container's shape",
            ));
        }
        return Some(typed("concentricShape", F::object([("minimum", first?.1)])));
    }
    if !fixed {
        return Some(reason(
            "Fixed and concentric corners do not combine in the model",
        ));
    }
    Some(typed("box", out))
}
