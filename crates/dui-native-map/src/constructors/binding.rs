use super::*;

// Renaming can move an argument later in the written order. Look up
// sources in the original declarations even after an earlier rename.
pub(super) fn bind(v: &F) -> Option<F> {
    let mut out = F::object([]);
    let given = v.at("given");
    for key in given.items() {
        out.put(key.text()?, F::object([("source", key.clone())]));
    }
    for (key, source) in v.at("names").pairs() {
        out.assign(source.text()?, None);
        if given.items().contains(source) {
            out.put(key, F::object([("source", source.clone())]));
        }
    }
    for (key, default) in v.at("defaults").pairs() {
        if !out.has(key) {
            let item = if default.has("value") {
                default.clone()
            } else {
                arg(default.clone())
            };
            out.put(key, F::object([("item", item)]));
        }
    }
    for key in v.at("points").items() {
        let name = key.text()?;
        let mut member = out.at(name).clone();
        if member
            .field("source")
            .is_some_and(|k| v.at("scalars").items().contains(k))
            || scalar(member.at("item")).is_some()
        {
            member.put("points", F::Bool(true));
            out.put(name, member);
        }
    }
    Some(out)
}
pub(super) fn defaults(v: &F) -> Option<F> {
    let mut left = vec![];
    for key in v.at("declared").items() {
        let prefix = format!("{}.", key.text()?);
        if !v
            .at("given")
            .items()
            .iter()
            .any(|k| k == key || k.text().is_some_and(|s| s.starts_with(&prefix)))
        {
            left.push(key.clone());
        }
    }
    (!left.is_empty()).then_some(F::List(left))
}
