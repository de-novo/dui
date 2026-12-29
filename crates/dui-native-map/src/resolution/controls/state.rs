//! Compose can establish a state, its inverse or only that one specific
//! value is absent. An unchecked box does not distinguish Off from Indeterminate.
use super::*;

fn record(out: &mut F, rule: &F, value: &F) {
    let Some(state) = rule.string("state") else {
        return;
    };
    let observation = if flag(rule, "not") {
        F::object([("value", F::Bool(!truth(value)))])
    } else if let Some(is) = rule.field("is") {
        F::object([(if truth(value) { "value" } else { "other" }, is.clone())])
    } else {
        F::object([(
            "value",
            value
                .text()
                .map_or_else(|| value.clone(), |s| text(last(s))),
        )])
    };
    out.put(state, observation);
}
fn truth(value: &F) -> bool {
    match value {
        F::Null => false,
        F::Bool(b) => *b,
        F::Number(n) => n.value != 0.,
        F::Text(s) => !s.is_empty(),
        F::Record(_) | F::List(_) => true,
    }
}

pub(super) fn states(v: &F) -> Option<F> {
    let facts = v.at("facts");
    let mut known = F::object([]);
    for item in v.at("around").items() {
        let path = item.string("path")?;
        record(&mut known, facts.at(path), item.at("value"));
        for pair in item.at("members").items() {
            let [name, value] = pair.items() else {
                return None;
            };
            if names(v.at("members")).any(|k| k == path)
                && let Some((_, rule)) = facts
                    .pairs()
                    .iter()
                    .find(|(k, _)| Some(last(k)) == name.text())
            {
                record(&mut known, rule, value);
            }
            if names(v.at("custom")).any(|k| k == path) {
                known.put(name.text()?, F::object([("value", value.clone())]));
            }
        }
    }
    Some(known)
}

pub(super) fn block(v: &F) -> Option<F> {
    if let Some(active) = v.field("active") {
        return Some(F::Bool(truth(active)));
    }
    let mut rule = v.at("rule");
    if flag(rule, "byKey") {
        let Some(key) = v.string("keyName") else {
            return Some(problem(
                "The block holds in one state, and its facts do not include the key of the state",
            ));
        };
        rule = v.at("keys").at(key);
    }
    let state = rule.string("state").or_else(|| v.string("key"))?;
    let target = rule.field("is").unwrap_or(&F::Bool(true));
    let found = v.at("known").at(state);
    if found == &F::Null || found.field("other").is_some_and(|other| other != target) {
        let name = v
            .at("facts")
            .pairs()
            .iter()
            .find(|(_, r)| r.string("state") == Some(state))
            .map_or(state, |(path, _)| path);
        return Some(problem(format!(
            "The block holds in one state of the element, and the facts around it do not include {name}"
        )));
    }
    Some(F::Bool(found.field("value") == Some(target)))
}
