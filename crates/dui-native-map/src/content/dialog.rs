//! A dialog decides which actions are buttons, supplies omitted buttons,
//! and distinguishes the default action from the destructive action.
use super::{
    F,
    bindings::{last, list},
    overlay,
};

fn role<'a>(item: &'a F, rule: &F) -> Option<&'a str> {
    let args = item.at("arguments");
    if rule.has("cancelTitle") && rule.at("cancelTitle") == args.at("title") {
        return Some("cancel");
    }
    if args.at("hasDestructiveAction") == &F::Bool(true) {
        return Some("destructive");
    }
    args.string("role")
        .or_else(|| item.string("type"))
        .map(last)
}

fn button(rule: &F, args: F) -> F {
    F::object([("type", rule.at("type").clone()), ("arguments", args)])
}

fn titled(rule: &F, title: &F) -> F {
    button(rule, F::object([("title", title.clone())]))
}

fn action(item: &F, rule: &F) -> F {
    if item.text().is_some() {
        return titled(rule, item);
    }
    let given = item.at("arguments");
    let mut args = F::object([]);
    args.assign(
        "title",
        given
            .field("_")
            .filter(|v| **v != F::Null)
            .or_else(|| given.field("label"))
            .or(Some(&F::object([("\0undefined", F::Bool(true))]))),
    );
    if let Some(style @ ("cancel" | "destructive")) = role(item, rule) {
        args.put("style", F::Text(style.into()));
    }
    if given.at("disabled") == &F::Bool(true) {
        args.put("isEnabled", F::Bool(false))
    }
    button(rule, args)
}

fn default_index(items: &[F], rule: &F) -> Option<usize> {
    if let Some(i) = items.iter().position(|b| {
        b.at("arguments").string("keyboardShortcut").map(last) == Some("defaultAction")
    }) {
        return Some(i);
    }
    // AppKit takes the very first button. SwiftUI skips a leading cancel.
    let i = items
        .iter()
        .position(|b| rule.has("cancelTitle") || role(b, rule) != Some("cancel"))?;
    let item = &items[i];
    (!matches!(role(item, rule), Some("cancel" | "destructive"))
        && !item.at("arguments").has("keyEquivalent"))
    .then_some(i)
}

fn arranged(items: Vec<&F>, rule: &F) -> Vec<F> {
    let mut buttons = items
        .into_iter()
        .map(|b| {
            if b.text().is_some() {
                titled(rule, b)
            } else {
                b.clone()
            }
        })
        .collect::<Vec<_>>();
    let cancel = rule.at("cancel");
    let has = |name: &str| buttons.iter().any(|b| role(b, rule) == Some(name));
    if buttons.is_empty() {
        buttons.push(titled(rule, rule.at("ok")))
    } else if !has("cancel")
        && cancel
            .string("when")
            .is_some_and(|when| when == "always" || has(when))
    {
        buttons.push(button(
            rule,
            F::object([
                ("title", cancel.at("title").clone()),
                ("role", F::Text("cancel".into())),
            ]),
        ));
    }
    let chosen = default_index(&buttons, rule);
    let mut first = vec![];
    let mut last = vec![];
    for (i, mut item) in buttons.into_iter().enumerate() {
        let role = role(&item, rule);
        let mut args = overlay(
            &F::object([("controlSize", rule.at("size").clone())]),
            item.at("arguments"),
        );
        args.assign("role", None);
        args.assign("keyboardShortcut", None);
        if chosen == Some(i) {
            args.put("dialogRole", F::Text("default".into()))
        } else if role == Some("destructive") {
            args.put("dialogRole", F::Text("destructive".into()))
        }
        let group = if role == Some("cancel") {
            &mut last
        } else {
            &mut first
        };
        item.put("arguments", args);
        group.push(item);
    }
    first.extend(last);
    first
}

pub fn slots(slots: &F, rule: &F, buttons: &[bool]) -> F {
    let mut out = slots.clone();
    let mut content = slots.at("content").items().to_vec();
    let actions = slots.at("actions").items();
    out.assign("actions", None);
    out.assign("content", None);
    let shown = if rule.has("labels") {
        actions
            .iter()
            .flat_map(|item| {
                let args = item.at("arguments");
                let label = ["title", "_", "label"]
                    .iter()
                    .find_map(|key| args.field(key).filter(|v| **v != F::Null));
                list(label.unwrap_or(item)).iter().cloned()
            })
            .collect::<Vec<_>>()
    } else {
        let mut own = vec![];
        for (i, item) in actions.iter().enumerate() {
            if item.text().is_none() && buttons.get(i) != Some(&true) {
                content.push(item.clone())
            } else if item.text().is_some()
                || !rule.has("hides")
                || rule.string("hides") != role(item, rule)
            {
                own.push(item)
            }
        }
        if rule.has("size") {
            arranged(own, rule)
        } else {
            if own.is_empty() && rule.string("ok").is_some() {
                own.push(rule.at("ok"))
            }
            own.into_iter().map(|item| action(item, rule)).collect()
        }
    };
    if !shown.is_empty() {
        out.put("actions", F::List(shown))
    }
    if !content.is_empty() {
        out.put("content", F::List(content))
    }
    out
}
