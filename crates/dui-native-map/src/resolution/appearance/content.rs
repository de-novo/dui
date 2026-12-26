//! Decide admission from summaries of nested widgets. Selected values
//! and the markup reader stay on the host.
use super::*;

pub(super) fn resolve(v: &F) -> Option<F> {
    match v.string("action")? {
        "first" => {
            let mut first = None;
            for (i, item) in v.at("items").items().iter().enumerate() {
                if flag(item, "null") {
                    continue;
                }
                if !item.has("text") && !flag(item, "node") && !flag(item, "control") {
                    return None;
                }
                if first.is_none() {
                    first = pos(i)
                }
            }
            first
        }
        "inline" => (!["unresolved", "picture", "slots", "rest"]
            .iter()
            .any(|k| flag(v, k)))
        .then_some(F::Bool(true)),
        "image" => {
            if !flag(v, "picture") {
                return None;
            }
            let styles = v
                .at("properties")
                .items()
                .iter()
                .enumerate()
                .filter(|(_, p)| !flag(v, "icon") || p.text() != Some("fontSize"))
                .map(|(i, _)| pos(i))
                .collect::<Option<_>>()?;
            Some(F::List(styles))
        }
        "ticks" => ticks(v),
        _ => None,
    }
}
// A malformed later mark does not undo earlier numbers or labels.
fn ticks(v: &F) -> Option<F> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut names = vec![];
    for item in v.at("items").items() {
        let Some(side) = v
            .at("sides")
            .string(item.string("key")?)
            .filter(|s| !s.is_empty())
        else {
            break;
        };
        if !flag(item, "valid") {
            break;
        }
        let count = counts.entry(side).or_default();
        *count += 1;
        names.push(text(&format!("{side}-{count}")))
    }
    Some(F::List(names))
}
