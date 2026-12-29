//! A binding plan uses the caller's index for each written value. This lets
//! callbacks and explicitly undefined overrides stay with the host.
use super::*;
use std::collections::BTreeSet;

fn names<'a>(v: &'a F, out: &mut BTreeSet<&'a str>) {
    if let Some(s) = v.text() {
        out.insert(
            s.trim_start_matches('$')
                .split('.')
                .next()
                .unwrap_or_default(),
        );
    }
    for item in v.items() {
        names(item, out)
    }
    for (_, item) in v.pairs() {
        names(item, out)
    }
}

fn validate(rule: &F, written: &[&str]) -> Read<()> {
    for key in written {
        if let Some(reason) = rule.at("open").string(key) {
            return Err(gap(reason, key));
        }
    }
    let mut known = BTreeSet::new();
    for (k, v) in rule.pairs() {
        if !matches!(k.as_str(), "ignore" | "fixed" | "kind" | "type") {
            names(v, &mut known)
        }
    }
    for k in ["defaults", "switches"] {
        known.extend(rule.at(k).pairs().iter().map(|(name, _)| name.as_str()))
    }
    known.extend(rule.at("ignore").items().iter().filter_map(F::text));
    let extra = written
        .iter()
        .copied()
        .filter(|k| !known.contains(k))
        .collect::<Vec<_>>();
    if !extra.is_empty() {
        return Err(gap(
            "The motion rule does not read an argument",
            &extra.join(", "),
        ));
    }
    Ok(())
}

fn defaults(rule: &F, written: &[&str]) -> F {
    let forms = rule.at("forms").items();
    let base = rule.at("defaults");
    let form = forms
        .iter()
        .find(|form| {
            form.at("when")
                .items()
                .iter()
                .filter_map(F::text)
                .any(|k| written.contains(&k))
        })
        .or_else(|| {
            if written.iter().any(|k| base.has(k)) {
                None
            } else {
                forms.iter().find(|f| f.at("when").items().is_empty())
            }
        });
    let Some(form) = form else {
        return F::Record(base.pairs().to_vec());
    };
    let mut result = F::Record(form.at("defaults").pairs().to_vec());
    let spring = rule.string("kind") == Some("spring");
    let fields = [
        "duration",
        "bounce",
        "response",
        "ratio",
        "mass",
        "stiffness",
        "damping",
    ];
    for (name, v) in base.pairs() {
        if spring && fields.iter().any(|k| rule.string(k) == Some(name)) {
            continue;
        }
        if result.at(name) == &F::Null {
            result.put(name, v.clone())
        }
    }
    result
}

fn bind(rule: &F, given: &F, flags: bool) -> Read<(F, F)> {
    let mut renamed = F::Record(vec![]);
    let mut indices = F::Record(vec![]);
    for (i, (name, value)) in given.pairs().iter().enumerate() {
        let key = rule.at("rename").string(name).unwrap_or(name);
        renamed.put(key, value.clone());
        indices.put(key, number(i as f64))
    }
    let written = renamed
        .pairs()
        .iter()
        .filter(|(_, v)| !flags || *v != F::Null)
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>();
    validate(rule, &written)?;
    let mut values = overlay(&defaults(rule, &written), &renamed);
    for (name, chosen) in rule.at("switches").pairs() {
        if values.at(name) == &F::Bool(true) {
            values = overlay(&overlay(&values, chosen), &renamed)
        }
    }
    Ok((values, indices))
}
pub(super) fn plan(input: &F) -> Read<F> {
    let (values, indices) = bind(input.at("rule"), input.at("given"), true)?;
    Ok(F::object([("values", values), ("indices", indices)]))
}
/// Arguments without names go by their places, so that a rule can refuse them. A function in
/// place of all of them names none.
pub(super) fn by_name(given: &F) -> F {
    let places = |values: Vec<F>| {
        let named = values.into_iter().enumerate();
        F::Record(named.map(|(i, v)| (i.to_string(), v)).collect())
    };
    match given {
        F::List(items) => places(items.clone()),
        F::Text(text) => places(text.encode_utf16().map(|_| F::Text(text.clone())).collect()),
        F::Record(fields) if fields.iter().any(|(name, _)| name == native::HANDLE) => {
            F::Record(vec![])
        }
        F::Record(_) | F::Null | F::Bool(_) | F::Number(_) => given.clone(),
    }
}
pub(super) fn resolve(rule: &F, given: &F) -> Read<F> {
    Ok(bind(rule, &by_name(given), false)?.0)
}
