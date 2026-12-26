//! Ordered children, presentation layers and the bars around them.
use super::*;

pub(super) fn append(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let values = items(i.value)?;
    let kind = i.rule.at("item");
    out.children = if truthy(kind) {
        values.into_iter().map(|v| part(v, kind, vec![])).collect()
    } else {
        values
    };
    Some(())
}

pub(super) fn paragraph(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let value = i.value.text()?;
    let paragraph = if i.arg("paragraph") == Some(&F::Bool(true)) {
        F::Text(
            value
                .replace("\r\n", "↵")
                .replace(['\r', '\n', '\u{2029}'], "↵"),
        )
    } else {
        i.value.clone()
    };
    out.children.push(paragraph);
    Some(())
}

fn relative() -> F {
    pair("position", text("relative"))
}

pub(super) fn overlay(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let mut shown = items(i.value)?;
    if let Some(flag) = i.rule.string("covers")
        && let Some(start) = shown.iter().rposition(|v| yes(v.at("arguments"), flag))
    {
        shown.drain(..start);
    }
    if shown.is_empty() {
        return Some(());
    }
    if let Some(kind) = i.rule.string("draws") {
        shown = vec![F::object([
            ("control", F::object([("kind", text(kind))])),
            ("content", F::List(shown)),
        ])]
    }
    let place = i.rule.string("overlay")?;
    if yes(i.rule, "each") {
        out.children.extend(
            shown
                .iter()
                .map(|v| placement::layer(place, std::slice::from_ref(v))),
        )
    } else {
        out.children.push(placement::layer(place, &shown))
    }
    if placement::anchored(place) {
        out.style.push(relative())
    }
    Some(())
}

pub(super) fn position(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    let k = i.rule.string("standsIn")?;
    if i.prior.items().is_empty() {
        return None;
    }
    let values = i
        .prior
        .items()
        .iter()
        .map(|v| placement::standing(v, word(i.value)))
        .collect::<Option<_>>()?;
    out.reset_slot = Some(k.to_owned());
    out.put(k, values);
    Some(())
}

pub(super) fn behind(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    class(i.value)?;
    out.children
        .push(placement::layer("filled", std::slice::from_ref(i.value)));
    out.children.push(F::object([
        ("type", text("content")),
        ("declares", F::List(vec![relative()])),
        ("children", i.prior.clone()),
    ]));
    out.reset_children = true;
    out.style.push(relative());
    Some(())
}

pub(super) fn bar(i: &Input<'_>, out: &mut Writes) -> Option<()> {
    class(i.value)?;
    let name = i.arg("by").filter(present).map_or("default", word);
    let edge = i.rule.at("barAt").string(name)?;
    let shown = if let [only] = i.prior.items() {
        only.clone()
    } else {
        F::object([("type", text("content")), ("children", i.prior.clone())])
    };
    out.children.push(placement::beside(
        &shown,
        std::slice::from_ref(i.value),
        edge,
        "fill",
        &index(0),
    )?);
    out.reset_children = true;
    Some(())
}
