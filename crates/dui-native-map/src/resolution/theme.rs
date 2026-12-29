//! Theme arguments are handles, including explicit null and undefined.
//! Defaults come from the rule table, never a reconstructed host value.
use super::*;
fn supplied(item: &F) -> bool {
    !flag(item, "absent")
}
fn filled(base: &F, source: &F) -> F {
    let mut out = F::object([]);
    merge(&mut out, base);
    for (key, item) in source.pairs() {
        if supplied(item) {
            out.put(key, item.clone());
        }
    }
    out
}
pub(super) fn root(v: &F) -> Option<F> {
    let root = v.at("root");
    let mode = v.string("mode").map(last);
    let dark = flag(v, "dark");
    let key = if dark && mode == Some("dark") && root.has("mode") {
        "dark"
    } else {
        "data"
    };
    Some(F::object([
        ("name", root.at(key).clone()),
        (
            "other",
            F::Bool(dark && !matches!(mode, Some("dark" | "light"))),
        ),
    ]))
}
pub(super) fn part(v: &F) -> Option<F> {
    let mut out = if let Some(name) = v.string("as") {
        let mut record = F::object([]);
        merge(&mut record, v.at("outer"));
        record.put(name, v.at("node").clone());
        return Some(record);
    } else if flag(v, "merge") {
        filled(v.at("outer"), v.at("said"))
    } else {
        v.at("said").clone()
    };
    let theme = out.clone();
    for (name, rule) in v.at("defaults").pairs() {
        let by = theme
            .at(rule.string("by")?)
            .string("word")
            .map(last)
            .unwrap_or("undefined");
        let item = theme.at(name);
        if let Some(usual) = rule.at("of").field(by)
            && (!theme.has(name)
                || !supplied(item)
                || item.string("word").map(last) == rule.string("same"))
        {
            out.put(name, F::object([("usual", usual.clone())]));
        }
    }
    Some(out)
}
fn take_from(out: &mut F, source: &F, keys: &F) {
    for k in names(keys) {
        if !out.has(k)
            && let Some(item) = source.field(k).filter(|x| supplied(x))
        {
            out.put(k, item.clone());
        }
    }
}
pub(super) fn take(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let mut out = F::object([]);
    for part in v.at("parts").items() {
        take_from(
            &mut out,
            part.at("near"),
            given(rule, "takes").unwrap_or_else(|| part.at("gives")),
        );
        take_from(&mut out, part.at("far"), rule.at("behind"));
    }
    take_from(&mut out, v.at("theme"), rule.at("app"));
    for (name, of) in rule.at("beside").pairs() {
        if let Some(item) = v.at("beside").field(of.text()?).filter(|x| supplied(x)) {
            out.put(name, item.clone());
        }
    }
    if out.pairs().is_empty() {
        return None;
    }
    let args = v.at("args");
    if let Some(holder) = v.field("holder") {
        for (name, item) in args.pairs() {
            if supplied(item) {
                out.assign(name, None);
            }
        }
        return Some(filled(&out, holder));
    }
    Some(filled(&out, args))
}
pub(super) fn unread(v: &F) -> Option<F> {
    let mut unknown = vec![];
    let name = v.string("name").unwrap_or("undefined");
    let argument = v.string("argument");
    for (k, item) in v.at("theme").pairs() {
        if v.at("read").items().contains(&text(k))
            || v.at("known").items().contains(&text(k))
            || flag(item, "usual")
            || argument == Some(k)
        {
            continue;
        }
        unknown.push(if v.string("as") == Some(k) {
            text(name)
        } else {
            text(&format!("{name}.{k}"))
        });
    }
    for key in names(v.at("unread")) {
        if !v.at("taken").items().contains(&text(key)) {
            unknown.push(text(&format!(
                "{name}.{}.{key}",
                argument.unwrap_or("undefined")
            )));
        }
    }
    Some(F::List(unknown))
}
