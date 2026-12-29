//! What an inactive window changes.
use super::*;
use crate::inactive::substitute;

fn twin(value: &F, twins: &F) -> F {
    match value {
        F::Text(source) => F::Text(substitute(source, |key| {
            twins.string(key).map(str::to_owned)
        })),
        F::List(items) => F::List(items.iter().map(|item| twin(item, twins)).collect()),
        F::Record(fields) => {
            let own = |key: &str| substitute(key, |name| twins.string(name).map(str::to_owned));
            F::Record(
                fields
                    .iter()
                    .map(|(key, value)| (own(key), twin(value, twins)))
                    .collect(),
            )
        }
        F::Null | F::Bool(_) | F::Number(_) => value.clone(),
    }
}
/// The fields of a style that change with the window.
fn changed(style: &F, twins: &F) -> Option<F> {
    let mut out = obj! {};
    for (key, original) in style.pairs() {
        let reflection = style.at("surfaceReflection");
        let next = if key != "surfaceLighting" || twin(reflection, twins) != *reflection {
            twin(original, twins)
        } else {
            // Without a reflection that changes the light goes out.
            text("none")
        };
        if next != *original {
            out.put(key, next);
        }
    }
    (!out.pairs().is_empty()).then_some(out)
}
fn with(conditions: &F, flag: &str) -> F {
    arr![Each(conditions), flag]
}
fn motion(one: &F, twins: &F) -> Vec<F> {
    if twin(one, twins) == *one {
        return vec![one.clone()];
    }
    let body = without(one, &["only"]);
    [
        ("!inactive", body.clone()),
        ("inactive", twin(&body, twins)),
    ]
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
    let moves = out.at("moves").items();
    assert_eq!(moves.len(), 3);
    assert_eq!(
        moves[1],
        obj! { only: ["open", "inactive"], to: "$fillInactive" }
    );
}
