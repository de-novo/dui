use super::{
    F, Tree, arguments, has, list, mapped, merge, name, node, pair, placement, pushed, take, tell,
    text, with_args, without, word,
};
use crate::content::environment;

pub fn style_word(modifier: &str, value: &F) -> F {
    if modifier.ends_with("Style")
        && value.at("arguments").pairs().is_empty()
        && let Some(class) = value.string("type")
        && let Some(ch) = modifier.chars().next()
    {
        let kind = format!("{}{}", ch.to_uppercase(), &modifier[ch.len_utf8()..]);
        if let Some(stem) = super::last(class).strip_suffix(&kind)
            && let Some(first) = stem.chars().next()
        {
            let word = format!("{}{}", first.to_lowercase(), &stem[first.len_utf8()..]);
            return text(if word == "default" {
                "automatic"
            } else {
                &word
            });
        }
    }
    value.clone()
}

fn known(rule: &F, given: &F) -> bool {
    let explained = |label: &str| {
        label == "content"
            || rule.at("gives").has(label)
            || has(rule.at("shown"), label)
            || has(rule.at("silent"), label)
            || (rule.has("named")
                && [rule.string("named"), rule.string("value")].contains(&Some(label)))
            || (rule.has("beside")
                && (rule.string("beside") == Some(label)
                    || matches!(label, "spacing" | "alignment")))
            || (rule.has("layer") && matches!(label, "_" | "alignment"))
            || rule
                .at("environment")
                .pairs()
                .iter()
                .any(|(_, r)| r.string("of").or_else(|| r.text()) == Some(label))
    };
    rule.is_object()
        && given.pairs().iter().all(|(k, _)| explained(k))
        && rule
            .string("named")
            .is_none_or(|k| rule.at("of").has(word(given.at(k))))
}

fn made(rule: &F, given: &F) -> F {
    let taken = take(rule.at("gives"), given);
    let mut args = F::Record(rule.at("sets").pairs().to_vec());
    if let Some(label) = rule.string("named") {
        if let Some(k) = rule.at("of").string(word(given.at(label))) {
            args.assign(k, rule.string("value").and_then(|key| given.field(key)));
        }
    } else if let Some(class) = rule.string("makes") {
        args.put(
            rule.string("as").unwrap_or_default(),
            node(class, merge(rule.at("with"), &taken)),
        )
    } else {
        args = merge(&args, &taken)
    }
    args
}

fn within(view: &F, types: &F, value: &F, replace: bool) -> F {
    if has(types, name(view)) {
        return if replace {
            value.clone()
        } else {
            with_args(view, merge(value, view.at("arguments")))
        };
    }
    let mut changed = view.clone();
    let mut inner = |v: &F| within(v, types, value, replace);
    if let Some(args) = view.field("arguments") {
        changed.put("arguments", arguments(args, &mut inner))
    }
    for k in ["children", "content"] {
        if let Some(v) = view.field(k) {
            changed.put(k, mapped(v, &mut inner))
        }
    }
    changed
}

fn style(view: &F, rule: &F, given: &F) -> Option<F> {
    let (key, body) = rule.at("gives").pairs().first()?;
    let item = given.at(key);
    if word(item) == "automatic" {
        return Some(view.clone());
    }
    let value = item.at("arguments").at(body.text()?);
    value.string("type")?;
    let changed = within(view, rule.at("bodyOf"), value, true);
    let mut output = merge(&F::object([("arguments", F::object([]))]), &changed);
    output.assign("unread", view.field("unread"));
    Some(output)
}

fn visible(rule: &F, args: &F) -> bool {
    rule.at("shown")
        .items()
        .iter()
        .filter_map(F::text)
        .all(|k| !matches!(args.field(k), Some(F::Bool(false) | F::Null)))
}

fn modified(children: Vec<F>) -> F {
    let mut v = node("modified", F::object([]));
    v.put("children", F::List(children));
    v
}

fn present(view: &F, rule: &F, args: &F, said: &F) -> Option<F> {
    let mut child = if let Some(kind) = rule.string("makes")
        && !(rule.has("ready") && args.at("content").has("type"))
    {
        node(kind, merge(rule.at("with"), &take(rule.at("gives"), args)))
    } else {
        args.field("content")?.clone()
    };
    if !visible(rule, args) {
        return Some(view.clone());
    }
    tell(&mut child, said.items().to_vec());
    let places = rule.at("places");
    let place = places
        .string("by")
        .and_then(|k| places.at("of").string(word(args.at(k))))
        .or_else(|| rule.string("over"))?;
    let mut output = modified(vec![view.clone(), placement::layer(place, list(&child))]);
    if placement::anchored(place) {
        output.put(
            "declares",
            F::List(vec![pair("position", text("relative"))]),
        )
    }
    Some(output)
}

fn barred(view: &F, rule: &F, args: &F, label: &str) -> Option<F> {
    let bar = list(args.field("content")?);
    let edge = word(args.at(rule.string("beside")?));
    let gap = rule.at("gap");
    let texts = rule.field("texts").unwrap_or(gap);
    let count = if matches!(edge, "top" | "bottom") && gap != texts {
        [view, bar.first()?]
            .into_iter()
            .filter(|v| v.text().is_some() || name(v).ends_with(".Text"))
            .count()
    } else {
        0
    };
    let explicit = args.field("spacing").filter(|v| **v != F::Null);
    let space = explicit.unwrap_or(if count == 2 { texts } else { gap });
    let alignment = args
        .string("alignment")
        .map(super::last)
        .unwrap_or("center");
    let mut output = modified(vec![placement::beside(view, bar, edge, alignment, space)?]);
    if count == 1 && explicit.is_none() {
        pushed(
            &mut output,
            "unread",
            text(&format!("{label} without spacing")),
        )
    }
    Some(output)
}

impl Tree<'_> {
    pub(super) fn modifier(&self, item: &F) -> &F {
        let rules = self.rules.at("modifiers");
        let name = item.string("name").unwrap_or_default();
        let labels = item
            .at("arguments")
            .pairs()
            .iter()
            .map(|(k, _)| format!("{k}:"))
            .collect::<String>();
        rules
            .field(&format!("{name}({labels})"))
            .unwrap_or(rules.at(name))
    }

    fn change(&self, view: &F, item: &F, up: &mut Vec<F>) -> Option<F> {
        let rule = self.modifier(item);
        let label = item.string("name")?;
        let args = F::Record(
            item.at("arguments")
                .pairs()
                .iter()
                .map(|(k, v)| (k.clone(), style_word(label, v)))
                .collect(),
        );
        if !known(rule, &args) {
            return None;
        }
        if let Some(kind) = rule.string("around") {
            if !visible(rule, &args) {
                return Some(view.clone());
            }
            let taken = take(rule.at("gives"), &args);
            if name(view) == kind {
                return Some(with_args(view, merge(view.at("arguments"), &taken)));
            }
            let base = F::object([(rule.string("as")?, view.clone())]);
            return Some(node(kind, merge(&base, &taken)));
        }
        if rule.has("beside") {
            return barred(view, rule, &args, label);
        }
        if let Some(place) = rule.string("layer") {
            let value = args
                .field("content")
                .filter(|v| **v != F::Null)
                .or_else(|| args.field("_"))?;
            let items = list(value);
            if !items
                .iter()
                .all(|v| *v == F::Null || v.string("type").is_some())
            {
                return None;
            }
            let shown = items
                .iter()
                .filter(|v| **v != F::Null && name(v) != "SwiftUICore.EmptyView")
                .cloned()
                .collect::<Vec<_>>();
            if shown.is_empty() {
                return Some(view.clone());
            }
            let alignment = args
                .string("alignment")
                .map(super::last)
                .unwrap_or("center");
            let layer = placement::layered(view, &shown, place, alignment, self.rules.at("types"))?;
            return Some(merge(&modified(Vec::new()), &layer));
        }
        if rule.has("over") {
            return present(view, rule, &args, item.at("said"));
        }
        if rule.has("bodyOf") {
            return style(view, rule, &args);
        }
        if let Some(environment) = rule.field("environment") {
            let given = environment::handed_down(
                environment,
                &args,
                self.rules.at("environment").at("values"),
            )?;
            let mut output = view.clone();
            output.put("environment", merge(&given, view.at("environment")));
            return Some(output);
        }
        let data = made(rule, &args);
        if let Some(on) = rule.field("on") {
            let mut fact = F::object([
                ("on", on.clone()),
                ("name", text(label)),
                ("arguments", data),
            ]);
            fact.assign("belongs", rule.field("belongs"));
            up.push(fact);
            return Some(view.clone());
        }
        if let Some(classes) = rule.field("within") {
            return Some(within(view, classes, &data, false));
        }
        Some(with_args(view, merge(view.at("arguments"), &data)))
    }

    pub(super) fn modify(&self, view: F) -> (F, Vec<F>) {
        let mut up = vec![];
        let mut result = without(&view, &["modifiers"]);
        for item in view.at("modifiers").items() {
            // A wrapper captures the current view before the outer tidy pass.
            if !result.has("unread") {
                result.put("unread", F::List(vec![]))
            }
            if let Some(next) = self.change(&result, item, &mut up) {
                result = next
            } else {
                pushed(&mut result, "unread", item.at("name").clone())
            }
        }
        (result, up)
    }
}
