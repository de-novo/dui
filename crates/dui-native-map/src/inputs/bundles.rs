use super::{F, Inputs};

mod desktop;

pub(super) fn join(fact: &mut F, key: &str, extra: Option<&str>) {
    let name = [fact.string(key), extra]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    fact.assign(key, (!name.is_empty()).then_some(&F::Text(name)));
}

fn names(value: &F) -> Option<String> {
    let list = if matches!(value, F::List(_)) {
        value.items()
    } else {
        std::slice::from_ref(value)
    };
    if list.is_empty() {
        return None;
    }
    let parts = list
        .iter()
        .map(|v| v.text().filter(|s| !s.is_empty()))
        .collect::<Option<Vec<_>>>()?;
    Some(
        parts
            .into_iter()
            .filter(|s| !matches!(*s, "normal" | "default" | "automatic" | "any"))
            .collect::<Vec<_>>()
            .join("+"),
    )
}

fn arguments(value: &F, form: &F, fact: &mut F) -> Option<F> {
    let only = form.at("only");
    for (k, allowed) in only.pairs() {
        if let Some(arg) = value.field(k)
            && !allowed.items().contains(arg.at("value"))
        {
            return None;
        }
    }
    let extracted = [form.string("stateFrom"), form.string("onFrom")];
    for (field, source) in ["state", "inner"].into_iter().zip(extracted) {
        if let Some(key) = source {
            join(fact, field, Some(&names(value.at(key).at("value"))?))
        }
    }
    let mut out = F::object([]);
    for (k, v) in value.pairs() {
        if extracted.contains(&Some(k))
            || only.has(k)
            || form.at("drop").items().iter().any(|s| s.text() == Some(k))
        {
            continue;
        }
        out.put(form.at("rename").string(k).unwrap_or(k), v.clone())
    }
    for (k, v) in form.at("given").pairs() {
        if out.at(k) == &F::Null {
            out.put(k, F::object([("value", v.clone())]))
        }
    }
    Some(out)
}

fn adapt(input: &F, form: &F) -> Option<F> {
    let mut fact = input.clone();
    if let Some(v) = form.field("is") {
        fact.put("value", v.clone());
        fact.assign("unit", None);
        return Some(fact);
    }
    let mut v = fact.at("value").clone();
    if let Some(arg) = form.string("arg") {
        if form.has("given") && v == F::Null {
            v = F::object([])
        }
        let plain = fact.has("unit")
            || !v.is_object()
            || v.has("\0ref")
            || v.pairs().iter().any(|(_, item)| !item.has("value"));
        if plain {
            let mut node = F::object([]);
            node.assign("value", fact.field("value"));
            node.assign("unit", fact.field("unit"));
            v = F::object([(arg, node)]);
            fact.assign("unit", None);
        }
    }
    if !fact.has("unit")
        && v.is_object()
        && ["stateFrom", "given", "onFrom", "drop", "only", "rename"]
            .iter()
            .any(|k| form.has(k))
    {
        v = arguments(&v, form, &mut fact)?;
    }
    if let Some(take) = form.string("take") {
        if v.pairs().len() != 1 || !v.at(take).is_object() {
            return None;
        }
        fact.assign("unit", v.at(take).field("unit"));
        fact.assign("value", v.at(take).field("value"));
    } else {
        fact.put("value", v)
    }
    Some(fact)
}

impl Inputs {
    pub fn expand(&self, facts: &[F]) -> Vec<F> {
        let mut out = vec![];
        for fact in facts {
            self.expand_at(fact, 0, &mut out)
        }
        out
    }

    fn expand_at(&self, input: &F, depth: u8, out: &mut Vec<F>) {
        let platform = input.string("platform").unwrap_or_default();
        let path = input.string("path").unwrap_or_default();
        let key = self.family(&format!("{platform}/{path}"));
        let bundle = self.bundles.get(&key);
        let entry = self.aliases.get(&key).or(bundle).unwrap_or(&F::Null);
        let own = self
            .registry
            .rule(entry.string("as").unwrap_or(&key))
            .and_then(|r| r.rest.get("on"))
            .and_then(F::text);
        let mut fact = entry
            .field("value")
            .and_then(|form| adapt(input, form))
            .unwrap_or_else(|| input.clone());
        if platform == "ReactNative" && !fact.has("unit") && !fact.has("problem") {
            super::react_native::prepare(&key, &mut fact);
        }
        if let Some(part) = entry.string("part") {
            join(&mut fact, "on", Some(part))
        } else {
            join(&mut fact, "on", entry.string("on"));
            join(&mut fact, "on", own)
        }
        let inner = fact.string("inner").map(str::to_owned);
        join(&mut fact, "on", inner.as_deref());
        fact.assign("inner", None);
        join(&mut fact, "state", entry.string("state"));
        if !fact.has("unit") && !fact.has("problem") {
            desktop::prepare(
                &mut fact,
                entry.string("as").unwrap_or(&key),
                entry.string("type"),
            );
        }
        let ty = bundle
            .and_then(|b| b.string("type"))
            .and_then(|name| name.split_once('/'));
        let Some((_, base)) =
            ty.filter(|_| depth <= 8 && fact.at("value").is_object() && !fact.has("unit"))
        else {
            out.push(fact);
            return;
        };
        if entry.at("style") == &F::Bool(true) {
            fact.put("styled", F::Bool(true))
        }
        let members = fact.at("value").clone();
        let problem = fact.field("problem").cloned();
        for (name, member) in members.pairs() {
            // Absolute Pango sizes are pixels and must bypass desktop point scaling.
            let path = if entry.string("type") == Some("GTK/TextTag")
                && name == "size"
                && member.string("unit") == Some("px")
            {
                "Gtk.font-size".to_owned()
            } else {
                format!("{base}.{name}")
            };
            if member.field("value") == Some(&F::Null) {
                let defining = self.lookup(&format!("{platform}/{path}")).2;
                let needs_null = self.registry.rule(&defining).is_some_and(|rule| {
                    ["nullResets", "groupUnresolved"]
                        .iter()
                        .any(|key| rule.rest.get(*key) == Some(&F::Bool(true)))
                });
                if !needs_null {
                    continue;
                }
            }
            fact.put("path", F::Text(path));
            fact.assign("value", member.field("value"));
            fact.assign("unit", member.field("unit"));
            fact.assign(
                "problem",
                problem.as_ref().or_else(|| member.field("problem")),
            );
            self.expand_at(&fact, depth + 1, out)
        }
    }
}
