//! Merge slot contributions in read order. Replacing a slot removes its
//! position too. Defaults come before the two prepended content lists.
use super::*;

fn contribute(out: &mut F, slots: &F, default: bool) {
    for (k, row) in slots.pairs() {
        let old = out.at(k).items();
        if !default || old.is_empty() {
            out.put(k, F::List([old, row.items()].concat()));
        }
    }
}
pub(super) fn slots(v: &F) -> F {
    let mut out = F::object([]);
    for group in v.at("groups").items() {
        for key in names(group.at("replaced")) {
            out.assign(key, None)
        }
        contribute(&mut out, group.at("slots"), false);
    }
    contribute(&mut out, v.at("defaults"), true);
    for row in v.at("first").items() {
        if !row.items().is_empty() {
            out.put(
                "content",
                F::List([row.items(), out.at("content").items()].concat()),
            );
        }
    }
    for key in names(v.at("hidden")) {
        out.assign(key, None)
    }
    out
}

pub(super) fn empty_text(v: &F) -> F {
    let field = matches!(
        v.string("kind"),
        Some(
            "text-field"
                | "text-area"
                | "number-field"
                | "password-field"
                | "search-field"
                | "search-view"
                | "autocomplete-field"
        )
    );
    F::Bool(field && v.has("empty") && v.at("empty").items().iter().all(|b| *b == F::Bool(true)))
}
pub(super) fn order(v: &F) -> F {
    let mut keys: Vec<_> = names(v).collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    F::List(keys.into_iter().map(text).collect())
}

pub(super) fn problems(v: &F) -> F {
    let kind = v.string("type").unwrap_or("undefined");
    let mut out = vec![];
    let mut push = |reason: String| out.push(F::Text(reason));
    for slot in names(v.at("places")) {
        push(format!("The {slot} of {kind} has no control to show it"));
    }
    for _ in v.at("rows").items() {
        push("A list row has no widget type or text".into());
    }
    for name in names(v.at("unread")) {
        push(format!("What {name} does to {kind} is not converted"));
    }
    for reason in names(v.at("missing")) {
        push(reason.to_owned())
    }
    let what = if flag(v, "read") {
        "a known part of the control"
    } else {
        "converted"
    };
    for name in names(v.at("unresolved")) {
        if names(v.at("uncalled")).any(|n| n == name) {
            push(format!(
                "What the code in {name} of {kind} returns is not known"
            ));
        } else {
            push(format!("The argument {name} of {kind} is not {what}"));
        }
    }
    if let Some(reason) = v.string("unknown").filter(|s| !s.is_empty()) {
        push(reason.to_owned());
    }
    F::List(out)
}

pub(super) fn selection(v: &F) -> Option<F> {
    let items = v.at("items").items();
    if flag(v, "array") && items.iter().all(|x| x.text() == Some("boolean")) {
        return Some(text("flags"));
    }
    if flag(v, "index") || flag(v, "none") {
        return Some(text("index"));
    }
    items
        .iter()
        .all(|x| x.text() == Some("node"))
        .then(|| text("nodes"))
}
pub(super) fn mark(v: &F) -> F {
    let part = flag(v, "part") && !flag(v, "control");
    text(if part && !flag(v, "same") {
        "wrap"
    } else if !flag(v, "chosen") {
        "keep"
    } else if part {
        "give"
    } else if flag(v, "control") {
        "control"
    } else if flag(v, "node") {
        "argument"
    } else {
        "keep"
    })
}
