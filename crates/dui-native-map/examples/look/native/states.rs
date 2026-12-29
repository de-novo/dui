//! What an inactive window changes.
use super::*;
use crate::inactive::substitute;

/// The value with the twin of every token that has one, or nothing where it names none.
fn twin(value: &F, twins: &F) -> Option<F> {
    let swap = |source: &str| {
        let next = substitute(source, |key| twins.string(key).map(str::to_owned));
        (next != source).then_some(next)
    };
    match value {
        F::Text(source) => swap(source).map(F::Text),
        F::List(items) => {
            let next: Vec<_> = items.iter().map(|item| twin(item, twins)).collect();
            let or_own = |(next, own): (Option<F>, &F)| next.unwrap_or_else(|| own.clone());
            let changes = next.iter().any(Option::is_some);
            changes.then(|| F::List(next.into_iter().zip(items).map(or_own).collect()))
        }
        F::Record(fields) => {
            let mut changes = false;
            let mut next = Vec::new();
            for (key, value) in fields {
                let (name, inner) = (swap(key), twin(value, twins));
                changes |= name.is_some() || inner.is_some();
                next.push((
                    name.unwrap_or_else(|| key.clone()),
                    inner.unwrap_or_else(|| value.clone()),
                ));
            }
            changes.then_some(F::Record(next))
        }
        F::Null | F::Bool(_) | F::Number(_) => None,
    }
}
/// The fields of a style that change with the window.
fn changed(style: &F, twins: &F) -> Option<F> {
    let mut out = obj! {};
    let reflects = twin(style.at("surfaceReflection"), twins).is_some();
    for (key, original) in style.pairs() {
        let next = if key != "surfaceLighting" || reflects {
            twin(original, twins)
        } else {
            // Without a reflection that changes the light goes out.
            (original.text() != Some("none")).then(|| text("none"))
        };
        if let Some(next) = next {
            out.put(key, next);
        }
    }
    (!out.pairs().is_empty()).then_some(out)
}
fn with(conditions: &F, flag: &str) -> F {
    arr![Each(conditions), flag]
}
fn motion(one: &F, twins: &F) -> Vec<F> {
    if twin(one, twins).is_none() {
        return vec![one.clone()];
    }
    let body = without(one, &["only"]);
    let inactive = twin(&body, twins).unwrap_or_else(|| body.clone());
    [("!inactive", body), ("inactive", inactive)]
        .map(|(flag, fields)| obj! { only: with(one.at("only"), flag), _: fields })
        .into()
}

/// The part with an entry of `when` for each style that an inactive window changes.
pub(crate) fn expand(part: &F, twins: &F) -> F {
    let mut when = Vec::new();
    if let Some(style) = changed(part.at("style"), twins) {
        when.push(rule(["inactive"], style));
    }
    for entry in part.at("when").items() {
        when.push(entry.clone());
        let conditions = entry.at("if");
        if let Some(style) = changed(entry.at("style"), twins)
            && !conditions
                .items()
                .iter()
                .any(|item| item.text() == Some("inactive"))
        {
            when.push(rule(with(conditions, "inactive"), style));
        }
    }
    let mut out = part.clone();
    if !when.is_empty() {
        out.put("when", F::List(when));
    }
    if part.has("moves") {
        out.put(
            "moves",
            F::List(
                part.at("moves")
                    .items()
                    .iter()
                    .flat_map(|one| motion(one, twins))
                    .collect(),
            ),
        );
    }
    if part.has("parts") {
        out.put(
            "parts",
            F::List(
                part.at("parts")
                    .items()
                    .iter()
                    .map(|child| expand(child, twins))
                    .collect(),
            ),
        );
    }
    out
}

/// The control with the rounding of its title's width.
pub(crate) fn rounded(kind: &str, look: F) -> F {
    let Some((width, center)) = crate::inactive::width_rule(kind) else {
        return look;
    };
    let align = center.then_some("center");
    let root = look.at("root");
    let style = obj! { _: root.at("style"), textWidthRounding: width, textAlign: align };
    obj! { _: look, root: obj! { _: root, style: style } }
}

#[test]
fn an_inactive_window_changes_only_what_has_a_twin() {
    let twins = obj! { fill: "fillInactive", light: "lightInactive" };
    let glass = |reflection: &str| obj! { background: "$fill", surfaceLighting: "lamp", surfaceReflection: reflection };
    let part = obj! {
        style: glass("$light"),
        when: [rule(["pressed"], glass("$other")), rule(["inactive"], obj! { color: "$fill" })],
        moves: [obj! { only: ["open"], to: "$fill" }, obj! { to: "$other" }],
    };
    let out = expand(&part, &twins);
    let when = out.at("when").items();
    assert_eq!(when.len(), 4);
    assert_eq!(
        when[0].at("style"),
        &obj! { background: "$fillInactive", surfaceReflection: "$lightInactive" }
    );
    assert_eq!(
        when[2],
        rule(
            ["pressed", "inactive"],
            obj! { background: "$fillInactive", surfaceLighting: "none" }
        )
    );
    // A number that is none is not another one in an inactive window.
    let part = obj! { style: obj! { width: f64::NAN } };
    assert!(!expand(&part, &twins).has("when"));
    let moves = out.at("moves").items();
    assert_eq!(moves.len(), 3);
    assert_eq!(
        moves[1],
        obj! { only: ["open", "inactive"], to: "$fillInactive" }
    );
}
