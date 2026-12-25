//! Boxes for overlays, bars and aligned layers. Placement names and
//! declaration order are data shared with the tool contract checks.
use super::{F, boxed, name, pair, text};
use std::sync::LazyLock;

pub static PLACES: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../rules/native-overlays.v1.json"))
});

fn table() -> &'static F {
    PLACES.as_ref().unwrap_or(&F::Null)
}

pub fn anchored(place: &str) -> bool {
    table()
        .at("places")
        .at(place)
        .items()
        .first()
        .and_then(|p| p.items().get(1))
        .and_then(F::text)
        == Some("absolute")
}

pub fn layer(place: &str, items: &[F]) -> F {
    boxed(
        "overlay",
        table().at("places").at(place).items().to_vec(),
        items.to_vec(),
    )
}

fn length(value: &F, unit: &str) -> F {
    F::object([
        ("kind", text("length")),
        ("value", value.clone()),
        ("unit", text(unit)),
    ])
}

pub fn menu(rule: &F) -> F {
    let wide = rule.at("asWide") == &F::Bool(true);
    let (area, flips) = if wide {
        ("block-end center", "flip-block")
    } else {
        (
            "block-end span-inline-end",
            "flip-inline, flip-block, flip-block flip-inline",
        )
    };
    let mut style = vec![
        pair("position", text("fixed")),
        pair("topLayer", text("painted")),
        pair("placementAnchor", rule.at("anchor").clone()),
        pair("placementArea", text(area)),
        pair("placementFallbacks", text(flips)),
    ];
    if wide {
        style.push(pair("width", length(&F::numeric(100.), "percent")))
    }
    for (key, value) in rule.at("margins").pairs() {
        style.push(pair(&format!("placementMargin{key}"), length(value, "px")))
    }
    F::object([("type", text("overlay")), ("declares", F::List(style))])
}

fn room(node: &F, min: &str) -> F {
    boxed(
        "room",
        vec![
            pair("grow", F::numeric(1.)),
            pair("shrink", F::numeric(1.)),
            pair(min, F::numeric(0.)),
        ],
        vec![node.clone()],
    )
}

pub fn beside(view: &F, bar: &[F], edge: &str, alignment: &str, gap: &F) -> Option<F> {
    let [direction, first] = table().at("edges").at(edge).items() else {
        return None;
    };
    let across = table().at("alignments").field(alignment)?;
    gap.number()?;
    let least = if direction.text() == Some("row") {
        "minWidth"
    } else {
        "minHeight"
    };
    let held = boxed("bar", vec![pair("alignSelf", across.clone())], bar.to_vec());
    let mut children = vec![room(view, least), held];
    if *first == F::Bool(true) {
        children.reverse()
    }
    Some(boxed(
        "beside",
        vec![
            pair("display", text("flex")),
            pair("direction", direction.clone()),
            pair("gap", gap.clone()),
        ],
        children,
    ))
}

pub fn between(view: &F, top: &[F], bottom: &[F], rule: &F) -> F {
    let inset = rule.at("inset").items();
    let bar = |item: &F| {
        let mut style = vec![pair("alignSelf", text("stretch"))];
        if rule
            .string("insetBy")
            .is_none_or(|key| item.at("arguments").at(key) != &F::Bool(false))
            && let [above, aside] = inset
        {
            for (k, v) in [
                ("paddingTop", above),
                ("paddingBottom", above),
                ("paddingStart", aside),
                ("paddingEnd", aside),
            ] {
                style.push(pair(k, v.clone()))
            }
        }
        boxed("bar", style, vec![item.clone()])
    };
    let children = top
        .iter()
        .map(bar)
        .chain([room(view, "minHeight")])
        .chain(bottom.iter().map(bar))
        .collect();
    boxed(
        "beside",
        vec![
            pair("display", text("flex")),
            pair("direction", text("column")),
            pair("grow", F::numeric(1.)),
        ],
        children,
    )
}

fn align(style: &mut Vec<F>, alignment: &str) -> Option<()> {
    let [justify, across] = table().at("corners").at(alignment).items() else {
        return None;
    };
    style.push(pair("justifyContent", justify.clone()));
    style.push(pair("alignItems", across.clone()));
    Some(())
}

fn full(style: &mut Vec<F>) {
    for key in ["width", "height"] {
        style.push(pair(key, text("100%")))
    }
}

pub fn standing(view: &F, alignment: &str) -> Option<F> {
    let mut style = vec![pair("display", text("flex"))];
    full(&mut style);
    align(&mut style, alignment)?;
    Some(boxed("place", style, vec![view.clone()]))
}

pub fn aligned(items: &[F], alignment: &str, screen: bool, types: &F) -> Option<F> {
    let mut style = vec![pair(
        "position",
        text(if screen { "fixed" } else { "absolute" }),
    )];
    for key in ["top", "right", "bottom", "left"] {
        style.push(pair(key, F::numeric(0.)))
    }
    style.push(pair("display", text("flex")));
    align(&mut style, alignment)?;
    let children = if items.len() > 1 {
        let mut middle = vec![pair("direction", text("overlay"))];
        align(&mut middle, "center")?;
        if items
            .iter()
            .any(|v| types.at(name(v)).at("$style").string("width") == Some("100%"))
        {
            full(&mut middle)
        }
        vec![boxed("stack", middle, items.to_vec())]
    } else {
        items.to_vec()
    };
    Some(boxed("overlay", style, children))
}

pub fn layered(view: &F, items: &[F], place: &str, alignment: &str, types: &F) -> Option<F> {
    let layer = aligned(items, alignment, place == "screen", types)?;
    let relative = pair("position", text("relative"));
    let own = if place == "screen" {
        vec![]
    } else {
        vec![relative.clone()]
    };
    let children = if place == "front" {
        vec![view.clone(), layer]
    } else {
        vec![layer, boxed("content", vec![relative], vec![view.clone()])]
    };
    Some(F::object([
        ("declares", F::List(own)),
        ("children", F::List(children)),
    ]))
}
