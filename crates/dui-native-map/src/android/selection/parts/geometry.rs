//! The drawable level uses physical pixels for a clip and density-independent
//! dimensions for the layout of the scaled child.
use super::{writes::*, *};

pub(super) fn ratio(v: &F) -> Option<F> {
    let height = if v.string("height") == Some("-0") {
        -0.
    } else {
        v.at("height").number()?
    };
    let ratio = v.at("width").number()? / height;
    let value = if ratio.is_finite() {
        n(round(ratio))
    } else {
        text(js_text(ratio))
    };
    Some(one(model("aspectRatio", typed("number", value))))
}

fn inset(values: &F, unit: &str) -> F {
    let mut lengths = obj([]);
    for (edge, value) in values.pairs() {
        lengths.put(edge, obj([("value", value.clone()), ("unit", text(unit))]));
    }
    model("clipShape", clipped(obj([("inset", lengths)]), false))
}

pub(super) fn clip(v: &F) -> Option<F> {
    Some(one(inset(&drawable(v, true)?, "px")))
}

pub(super) fn child_clip() -> F {
    inset(
        &obj(["top", "right", "bottom", "left"].map(|key| (key, n(0.)))),
        "dp",
    )
}

fn layout(values: F, part: &str) -> F {
    F::List(
        values
            .pairs()
            .iter()
            .map(|(name, value)| on(dp(&format!("R.attr.{name}"), value.clone()), part))
            .collect(),
    )
}

pub(super) fn scale(v: &F) -> Option<F> {
    let mut input = v.clone();
    if !input.has("least") {
        input.put("least", obj([("width", n(0.)), ("height", n(0.))]));
    }
    for side in ["width", "height"] {
        let share = match v.field(side) {
            None => 0.,
            Some(x) if x.has("percent") => x.at("percent").number()? / 100.,
            Some(x) => x.number()?,
        };
        input.put(side, n(share));
    }
    Some(layout(drawable(&input, false)?, "drawable"))
}

pub(super) fn anchor(v: &F) -> Option<F> {
    Some(layout(read(Kind::Popup, v)?, "popup"))
}

pub(super) fn edges(v: &F, optical: bool) -> Option<F> {
    let rows = padding(v, optical)?;
    if rows.has("error") {
        return Some(rows);
    }
    let prefix = if optical { "layout_margin" } else { "padding" };
    let mut facts = vec![];
    for (index, row) in rows.items().iter().enumerate() {
        for (side, value) in row.pairs() {
            let mut fact = dp(&format!("R.attr.{prefix}{side}"), value.clone());
            fact.put("direction", text("ltr"));
            if optical {
                fact.put("on", text("child"));
            } else if yes(v, "variable") {
                let state = v.at("names").items().get(index)?;
                if state.text() != Some("default") {
                    fact.put("state", state.clone());
                }
            }
            facts.push(fact);
        }
    }
    Some(F::List(facts))
}

pub(super) fn track(v: &F) -> Option<F> {
    let half = v.at("height").number()? / 2.;
    let facts = v
        .at("gives")
        .items()
        .iter()
        .map(|path| Some(on(dp(path.text()?, n(half)), "fastScroll/track")))
        .collect::<Option<_>>()?;
    Some(F::List(facts))
}
