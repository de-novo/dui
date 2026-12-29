//! Visibility, replacement and stacking on named surfaces. A dropped path
//! applies to the original siblings only, never to its own replacement.
use super::{writes::*, *};

fn replacing(fact: F, paths: F) -> F {
    obj([("facts", one(fact)), ("drop", paths)])
}

pub(super) fn outline(v: &F) -> Option<F> {
    match v.string("provider") {
        Some("background") => Some(obj([])),
        Some("none") => Some(replacing(
            dp(v.string("gives")?, n(0.)),
            v.at("shadows").clone(),
        )),
        _ => read(Kind::Outline, v),
    }
}

pub(super) fn bar_parts(v: &F) -> Option<F> {
    let parts = v.at("parts").pairs();
    let keys = F::List(parts.iter().map(|(flag, _)| text(flag)).collect());
    let states = read(
        Kind::Bar,
        &obj([("flags", v.at("flags").clone()), ("flagsOf", keys)]),
    )?;
    let path = v.string("gives")?;
    let facts = parts
        .iter()
        .zip(states.items())
        .map(|((_, part), state)| Some(on(attr(path, state.clone()), part.text()?)))
        .collect::<Option<_>>()?;
    Some(F::List(facts))
}

pub(super) fn fade(v: &F) -> Option<F> {
    if yes(v, "scrolling") {
        return Some(obj([]));
    }
    let path = v.string("gives")?;
    let drop = if yes(v, "hasBars") {
        one(text(path))
    } else {
        F::List(vec![])
    };
    Some(replacing(attr(path, text("none")), drop))
}

pub(super) fn rows(v: &F) -> Option<F> {
    if v.string("drawable") != Some("shape") {
        return Some(error("The facts do not include the divider of the list"));
    }
    let mut fact = on(observed(v.string("gives")?, 0), v.string("on")?);
    fact.put("owner", text("ListView"));
    fact.put("solid", rgba([0; 4]));
    Some(one(fact))
}

fn rgba(bytes: [u8; 4]) -> F {
    F::List(bytes.map(|b| n(f64::from(b))).into())
}

pub(super) fn background(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let path = rule.string("gives")?;
    let half = || {
        let [r, g, b] = v.at("dark").items() else {
            return obj([("needDark", F::Bool(true))]);
        };
        attr(
            path,
            F::List(vec![r.clone(), g.clone(), b.clone(), n(128.)]),
        )
    };
    let fact = if yes(v, "translucent") {
        half()
    } else if v.at("draws") == &F::Bool(false) {
        attr(path, rgba([0, 0, 0, 255]))
    } else if yes(v, "contrast") && v.at("alpha").number() == Some(0.) {
        if v.at("light") == present(rule, "lightWhen").unwrap_or(&F::Bool(true)) {
            attr(path, rgba([255, 255, 255, 230]))
        } else {
            half()
        }
    } else {
        return Some(obj([]));
    };
    if fact.has("needDark") {
        return Some(fact);
    }
    Some(replacing(
        on(fact, rule.string("on")?),
        one(rule.at("color").clone()),
    ))
}

pub(super) fn divider(v: &F) -> Option<F> {
    let target = "navigationBar/divider";
    Some(F::List(vec![
        on(observed(v.string("color")?, 0), target),
        on(dp(v.string("height")?, n(1.)), target),
    ]))
}

pub(super) fn behind(v: &F) -> Option<F> {
    let path = v.string("gives")?;
    let fact = if yes(v, "wallpaper") {
        observed(path, 0)
    } else if v.at("translucent") == &F::Bool(false) {
        attr(path, rgba([0, 0, 0, 255]))
    } else {
        return Some(obj([]));
    };
    Some(one(on(fact, "behindWindow")))
}
