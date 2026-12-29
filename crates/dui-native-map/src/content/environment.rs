//! Values inherited by a view. A nearer declaration wins. Values pulled
//! out of a holder retain its original path if the rule does not know them.
use super::{
    F,
    bindings::{key, last, list},
    overlay,
};

impl super::Catalog {
    pub fn environment(&self, platform: &str) -> &F {
        self.tables
            .get(platform)
            .map_or(&F::Null, |table| table.at("environment"))
    }
}

fn known(values: &F, name: &str, value: &F) -> bool {
    values.field(name).is_some_and(|rule| {
        rule.field("states")
            .is_none_or(|states| states.has(last(&key(value))))
    })
}

pub fn handed_down(rule: &F, given: &F, values: &F) -> Option<F> {
    let mut told = F::object([]);
    if let Some(k) = rule.string("key") {
        let name = last(given.string(k)?);
        told.put(name, given.field(rule.string("value")?)?.clone());
    }
    for (name, mapping) in rule.pairs() {
        if matches!(name.as_str(), "key" | "value") {
            continue;
        }
        let value = given
            .field(mapping.string("of")?)
            .map(key)
            .unwrap_or_else(|| "undefined".into());
        let result = mapping.at("values").field(last(&value))?;
        if *result != F::Null {
            told.put(name, result.clone())
        }
    }
    told.pairs()
        .iter()
        .all(|(k, v)| known(values, k, v))
        .then_some(told)
}

fn remove(args: &mut F, name: &str, member: Option<&str>) {
    let mut node = args.at(name).clone();
    let mut inner = node.at("arguments").clone();
    if let Some(member) = member {
        inner.assign(member, None);
        if !inner.pairs().is_empty() {
            node.put("arguments", inner);
            args.put(name, node);
            return;
        }
    }
    args.assign(name, None)
}

pub fn place(node: &F, outer: &F, rules: &F) -> F {
    let mut args = F::Record(node.at("arguments").pairs().to_vec());
    let mut held = F::object([]);
    let mut paths = vec![];
    for (name, inner) in rules.at("holders").pairs() {
        let value = args.at(name);
        let holder = inner.text().map_or(value, |k| value.at("arguments").at(k));
        if let Some(given) = holder.field("arguments") {
            for (k, v) in given.pairs() {
                let path = inner.text().map_or_else(
                    || format!("{name}.{k}"),
                    |field| format!("{name}.{field}.{k}"),
                );
                paths.push((k.clone(), path));
                held.put(k, v.clone())
            }
            remove(&mut args, name, inner.text());
        }
    }
    let class = node.string("type").unwrap_or_default();
    let values = rules.at("values");
    let mut unread = node.at("unread").items().to_vec();
    for (key, path) in paths {
        if !known(values, &key, held.at(&key)) {
            unread.push(F::Text(path))
        }
    }
    for (path, shown) in rules.at("passes").at(class).pairs() {
        let (name, member) = path
            .split_once('.')
            .map_or((path.as_str(), None), |(k, m)| (k, Some(m)));
        let key = member.unwrap_or(name);
        let holder = if member.is_some() {
            args.at(name).at("arguments")
        } else {
            &args
        };
        // An explicit callback without a result is still an argument.
        // It cannot override the enclosing value or be consumed as one.
        if let Some(value) = holder.field(key).filter(|v| !v.has("\0undefined")) {
            if *shown == F::Bool(true) {
                held.put(key, value.clone())
            }
            remove(&mut args, name, member)
        }
    }
    let env = overlay(&overlay(outer, &held), node.at("environment"));
    let mut defaults = F::object([]);
    for (name, value) in env.pairs() {
        let rule = values.at(name);
        if rule
            .at("argument")
            .items()
            .iter()
            .any(|v| v.text() == Some(class))
            && rule.string("unless").is_none_or(|k| {
                let other = args.at(k);
                other == &F::Null || other.has("\0undefined")
            })
        {
            defaults.put(name, value.clone())
        }
    }
    let mut out = F::object([]);
    if !env.pairs().is_empty() || node.has("environment") {
        out.put("environment", env)
    }
    if node.has("arguments") || !defaults.pairs().is_empty() {
        out.put("arguments", overlay(&defaults, &args))
    }
    if !unread.is_empty() || node.has("unread") {
        out.put("unread", F::List(unread))
    }
    out
}

pub fn states(env: &F, values: &F, control: &F) -> Vec<F> {
    let kind = control.string("kind").unwrap_or_default();
    let variant = format!(
        "{kind}:{}",
        control.string("variant").unwrap_or("undefined")
    );
    let mut out = Vec::new();
    for (name, value) in env.pairs() {
        let rule = values.at(name);
        if let Some(on) = rule.field("on")
            && !on
                .items()
                .iter()
                .any(|v| v.text() == Some(kind) || v.text() == Some(&variant))
        {
            continue;
        }
        if let Some(states) = rule
            .at("states")
            .field(last(&key(value)))
            .filter(|v| **v != F::Null)
        {
            out.extend_from_slice(list(states))
        }
    }
    out
}
