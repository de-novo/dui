//! A modifier wraps the preceding view. Join only combinations that a
//! single model element can draw in its fixed paint order.
use super::*;
const PAINTS: [&str; 4] = [
    "background",
    "fillLayers",
    "outlineStyle",
    "surfaceMaterial",
];
const OUTSIDE: &str = "A later modifier paints outside this effect, which needs a wrapper node";
const ALONE: &str =
    "It blends the paint of the background and not what lies on it, which needs a wrapper node";
const TURNED: &str = "Its lengths follow an earlier rotation or scale, which needs a wrapper node";
const FADED: &str = "Its shadow falls from an already transparent view, which needs a wrapper node";
const CLIPPED: &str = "Its shadow falls from an already clipped view, which needs a wrapper node";

fn index(x: &F) -> f64 {
    x.at("index").number().unwrap_or(f64::NAN)
}
fn property(x: &F) -> &str {
    x.string("property").unwrap_or_default()
}
fn value(x: &F) -> &F {
    x.at("value")
}
fn operations(x: &F) -> &[F] {
    value(x).at("operations").items()
}
fn shadow(x: &F) -> bool {
    operations(x)
        .iter()
        .any(|o| o.string("kind") == Some("dropShadow"))
}
fn write(name: &str, v: F) -> F {
    F::object([("property", text(name)), ("value", v)])
}
fn keyword(name: &str, word: &str) -> F {
    write(
        name,
        F::object([("kind", text("keyword")), ("value", text(word))]),
    )
}
fn of(items: &[F], name: &str) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (property(x) == name).then_some(i))
        .collect()
}
// A full-box rounded clip can use a border radius and hidden overflow,
// allowing the following shadow to fall outside it.
fn rounded(v: &F) -> Option<F> {
    let [clip] = v.at("clips").items() else {
        return None;
    };
    if v.string("kind") != Some("clipShape") || given(clip, "referenceBox").is_some() {
        return None;
    }
    let inset = clip.at("shape").field("inset")?;
    if ["top", "right", "bottom", "left"]
        .iter()
        .any(|s| inset.at(s).at("value").number() != Some(0.))
    {
        return None;
    }
    let mut writes = vec![];
    if let Some(round) = given(inset, "round") {
        let radius = round.at("topLeft").at("x");
        for key in ["topLeft", "topRight", "bottomRight", "bottomLeft"] {
            let x = round.at(key).at("x");
            let y = round.at(key).at("y");
            if x.at("value") != radius.at("value")
                || y.at("value") != radius.at("value")
                || x.at("unit") != y.at("unit")
            {
                return None;
            }
        }
        if radius.has("unit") {
            let mut length = F::object([("kind", text("length"))]);
            merge(&mut length, radius);
            writes.push(write("borderRadius", length));
        }
    }
    writes.extend([keyword("overflowX", "clip"), keyword("overflowY", "clip")]);
    Some(F::List(writes))
}
fn traits(items: &[F], out: &mut [F]) {
    for (key, order) in [
        (
            "fontWeight",
            &["fontWeight(_:)", "bold(_:)", "font(_:)"][..],
        ),
        ("fontVariationAxes", &["fontWidth(_:)", "font(_:)"]),
        ("fontStyle", &["italic(_:)", "font(_:)"]),
        ("fontFamily", &["monospaced(_:)", "font(_:)"]),
    ] {
        let list = of(items, key);
        if list.len() < 2 {
            continue;
        }
        let ranks = list
            .iter()
            .map(|&i| {
                let x = &items[i];
                let name = x.string("defining")?.split_once("/SwiftUICore.View.")?.1;
                let strength = order.iter().position(|s| *s == name)?;
                let plain = key == "fontStyle"
                    && strength == 0
                    && value(x).string("value") == Some("normal");
                Some((plain, strength, index(x), i))
            })
            .collect::<Option<Vec<_>>>();
        let Some(mut ranks) = ranks else { continue };
        ranks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)));
        for (_, _, _, i) in ranks.into_iter().skip(1) {
            out[i] = F::List(vec![]);
        }
    }
}
fn conflict(x: &F, items: &[F]) -> Option<&'static str> {
    let paints = || items.iter().filter(|y| PAINTS.contains(&property(y)));
    if paints().any(|y| index(y) > index(x)) {
        return Some(OUTSIDE);
    }
    if x.string("input")?
        .ends_with("SwiftUICore.ShapeStyle.blendMode(_:)")
        && paints().next().is_some()
    {
        return Some(ALONE);
    }
    if property(x) != "filter" {
        return None;
    }
    let before = |key: &str| {
        items
            .iter()
            .any(|y| property(y) == key && index(y) < index(x))
    };
    if operations(x)
        .iter()
        .any(|o| matches!(o.string("kind"), Some("dropShadow" | "blur")))
        && items.iter().any(|y| {
            property(y) == "transform"
                && index(y) < index(x)
                && (!value(y).has("operations")
                    || operations(y).iter().any(|o| !o.has("translate")))
        })
    {
        return Some(TURNED);
    }
    (shadow(x) && before("opacity")).then_some(FADED)
}
fn join(items: &[F], out: &mut [F], key: &str) {
    let list = of(items, key);
    if list.len() < 2
        || list.iter().any(|&i| out[i] != F::Null)
        || list
            .windows(2)
            .any(|p| index(&items[p[0]]) + 1. != index(&items[p[1]]))
    {
        return;
    }
    let mut ops = vec![];
    let mut depth = false;
    for &i in &list {
        let more = operations(&items[i]);
        let turns = more.iter().any(|o| o.has("rotate3d"));
        if depth && turns {
            // Successive 3D rotations act on a flattened, nonsingular plane.
            ops.push(F::object([(
                "scale",
                F::object([
                    ("x", F::numeric(1.)),
                    ("y", F::numeric(1.)),
                    ("z", F::numeric(1e-6)),
                ]),
            )]));
        }
        depth |= turns;
        ops.extend_from_slice(more);
        out[i] = F::List(vec![]);
    }
    if let Some(&last) = list.last() {
        let mut v = value(&items[last]).clone();
        v.put("operations", F::List(ops));
        out[last] = F::List(vec![write(key, v)]);
    }
}
fn decorations(items: &[F], out: &mut [F]) {
    let lines = of(items, "textDecorationLine");
    if lines.len() < 2
        || lines.iter().enumerate().any(|(i, &k)| {
            lines[..i]
                .iter()
                .any(|&j| items[j].at("input") == items[k].at("input"))
        })
    {
        return;
    }
    let words = ["underline", "line-through"]
        .into_iter()
        .filter(|w| {
            lines
                .iter()
                .any(|&i| value(&items[i]).string("value") == Some(*w))
        })
        .collect::<Vec<_>>()
        .join(" ");
    for &i in &lines {
        out[i] = F::List(vec![]);
    }
    if let Some(&last) = lines.last() {
        out[last] = F::List(vec![keyword(
            "textDecorationLine",
            if words.is_empty() { "none" } else { &words },
        )]);
    }
}
pub(super) fn compose(v: &F) -> Option<F> {
    let items = v.items();
    let mut out = vec![F::Null; items.len()];
    traits(items, &mut out);
    for i in of(items, "filter")
        .into_iter()
        .filter(|&i| shadow(&items[i]))
    {
        let before = |name: &str| {
            of(items, name)
                .into_iter()
                .filter(|&k| index(&items[k]) < index(&items[i]))
        };
        if before("maskLayers").next().is_some() {
            out[i] = text(CLIPPED);
        }
        for k in before("clipShape") {
            if out[k] != F::Null {
                continue;
            }
            if let Some(writes) = rounded(value(&items[k])) {
                out[k] = writes;
            } else {
                out[i] = text(CLIPPED);
            }
        }
    }
    for (i, x) in items.iter().enumerate() {
        if out[i] == F::Null
            && flag(x, "effect")
            && let Some(reason) = conflict(x, items)
        {
            out[i] = text(reason);
        }
    }
    for key in ["filter", "transform"] {
        join(items, &mut out, key);
    }
    let fades = of(items, "opacityCompositing");
    let group = |i: usize| value(&items[i]).string("value") == Some("group");
    for &i in &fades {
        let grouped = fades.iter().any(|&j| {
            if group(i) {
                !group(j) && index(&items[i]) < index(&items[j])
            } else {
                group(j) && index(&items[j]) < index(&items[i])
            }
        });
        if grouped != group(i) {
            out[i] = F::List(vec![]);
        }
    }
    decorations(items, &mut out);
    Some(F::List(out))
}
